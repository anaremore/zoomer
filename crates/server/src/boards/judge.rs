//! Plays rounds again that were handed in, one at a time, in the time that nobody needs.
//! Also keeps count of how much each address and each player asks for.

use std::{
    collections::HashMap,
    net::IpAddr,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Condvar, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use identity::{Id, boards::Card};
use protocol::{Board, Unfit, Verdict};
use sim::{Recording, TICK_RATE};
use tokio::sync::mpsc::UnboundedSender;

use super::store::{MARKS, mark};
use crate::limits::{Bucket, network};

/// Rounds that wait, and how much memory they may take.
const MOST: usize = 100;
const MOST_BYTES: usize = 4 << 20;
/// Of one address, and of one player.
const PER_ADDRESS: usize = 8;
const PER_PLAYER: usize = 3;
/// Rounds from one address: this many at once, then one every 20 seconds.
const BURST: f64 = 20.0;
const RATE: f64 = 1.0 / 20.0;
/// Rounds that turned out to be made up, until an address or a player has to wait.
const LIES: u32 = 3;
const PENALTY: Duration = Duration::from_secs(60 * 60);
/// Addresses and players to keep in mind.
const MOST_KNOWN: usize = 5000;

/// Works this long, and then looks whether a match needs the processor. While any runs,
/// it rests three times as long as it worked.
const SLICE: Duration = Duration::from_millis(2);
const REST: u32 = 3;
/// How long the server has to be calm before it goes on.
const CALM: Duration = Duration::from_millis(500);

/// How the matches are doing.
#[derive(Debug)]
pub struct Pulse {
    began: Instant,
    playing: AtomicBool,
    /// Until then, in ms since `began`, nothing is played again.
    strained: AtomicU64,
}

impl Default for Pulse {
    fn default() -> Self {
        Self { began: Instant::now(), playing: AtomicBool::new(false), strained: AtomicU64::new(0) }
    }
}

impl Pulse {
    /// Told after every round of the server's own clock: how much too late it came, how long
    /// it took, and whether any match is running.
    pub fn beat(&self, late: Duration, took: Duration, playing: bool) {
        self.playing.store(playing, Relaxed);
        if playing && (late > Duration::from_millis(8) || took > Duration::from_millis(4)) {
            self.strained.store((self.began.elapsed() + CALM).as_millis() as u64, Relaxed);
        }
    }

    fn is_strained(&self) -> bool {
        (self.began.elapsed().as_millis() as u64) < self.strained.load(Relaxed)
    }
}

/// A round that passed everything but the replay.
pub struct Case {
    pub from: IpAddr,
    pub player: Id,
    pub card: Card,
    pub board: Board,
    pub week: u32,
    pub recording: Recording,
    pub signed: Vec<u8>,
    pub digest: [u8; 32],
    pub tell: UnboundedSender<Verdict>,
}

/// What somebody has cost us.
struct Account {
    rounds: Bucket,
    /// Seconds of replays, which fade away.
    spent: f64,
    lies: u32,
    barred: Option<Instant>,
    seen: Instant,
}

impl Account {
    fn new(now: Instant) -> Self {
        Self { rounds: Bucket::new(RATE, BURST, now), spent: 0.0, lies: 0, barred: None, seen: now }
    }

    fn is_barred(&self, now: Instant) -> bool {
        self.barred.is_some_and(|until| now < until)
    }

    fn lied(&mut self, now: Instant, most: u32) {
        self.lies += 1;
        if self.lies >= most {
            (self.lies, self.barred) = (0, Some(now + PENALTY));
        }
    }
}

#[derive(Default)]
struct Docket {
    waiting: Vec<Case>,
    addresses: HashMap<IpAddr, Account>,
    players: HashMap<Id, Account>,
    /// What is being played right now.
    current: Option<[u8; 32]>,
}

fn account<K: std::hash::Hash + Eq>(all: &mut HashMap<K, Account>, key: K, now: Instant) -> &mut Account {
    if all.len() >= MOST_KNOWN && !all.contains_key(&key) {
        all.retain(|_, a| a.is_barred(now) || now - a.seen < Duration::from_secs(600));
        if all.len() >= MOST_KNOWN {
            // A flood from everywhere at once. Starting anew is better than growing.
            all.clear();
        }
    }
    let a = all.entry(key).or_insert_with(|| Account::new(now));
    a.seen = now;
    a
}

#[derive(Default)]
pub struct Judge {
    docket: Mutex<Docket>,
    more: Condvar,
    over: AtomicBool,
}

impl Judge {
    fn docket(&self) -> MutexGuard<'_, Docket> {
        self.docket.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether to look at anything from this address at all.
    pub fn admits(&self, from: IpAddr, now: Instant) -> bool {
        let mut docket = self.docket();
        let a = account(&mut docket.addresses, network(from), now);
        !a.is_barred(now) && a.rounds.take(now)
    }

    /// Whether this player may hand in another one. Only for signatures that were checked.
    pub fn admits_player(&self, player: Id, now: Instant) -> bool {
        let mut docket = self.docket();
        let a = account(&mut docket.players, player, now);
        !a.is_barred(now) && a.rounds.take(now)
    }

    /// Something that nobody hands in by accident.
    pub fn lied(&self, from: IpAddr, player: Option<Id>, now: Instant) {
        let mut docket = self.docket();
        account(&mut docket.addresses, network(from), now).lied(now, LIES);
        if let Some(player) = player {
            account(&mut docket.players, player, now).lied(now, 1);
        }
    }

    /// Puts a round in the queue, and says how many are before it.
    pub fn take(&self, case: Case) -> Result<u16, Verdict> {
        let mut docket = self.docket();
        let from = network(case.from);
        let all = &docket.waiting;
        if all.iter().any(|c| c.digest == case.digest) || docket.current == Some(case.digest) {
            return Err(Verdict::Later);
        }
        let of_address = all.iter().filter(|c| network(c.from) == from).count();
        let of_player = all.iter().filter(|c| c.player == case.player).count();
        if of_address >= PER_ADDRESS || of_player >= PER_PLAYER {
            return Err(Verdict::Refused(Unfit::TooMany));
        }
        let bytes: usize = all.iter().map(|c| c.signed.len()).sum();
        if all.len() >= MOST || bytes + case.signed.len() > MOST_BYTES {
            return Err(Verdict::Later);
        }
        docket.waiting.push(case);
        self.more.notify_one();
        Ok(docket.waiting.len() as u16 - 1)
    }

    /// The next one: from whoever has cost us the least so far, so that a flood from one
    /// place holds up nobody else.
    fn next(&self) -> Option<Case> {
        let mut docket = self.docket();
        loop {
            if self.over.load(Relaxed) {
                return None;
            }
            let spent = |c: &Case| docket.addresses.get(&network(c.from)).map_or(0.0, |a| a.spent);
            let first = (0..docket.waiting.len()).min_by(|a, b| spent(&docket.waiting[*a]).total_cmp(&spent(&docket.waiting[*b])));
            if let Some(first) = first {
                let case = docket.waiting.remove(first);
                docket.current = Some(case.digest);
                return Some(case);
            }
            docket = self.more.wait(docket).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    pub fn close(&self) {
        self.over.store(true, Relaxed);
        // Whoever is about to wait has looked already, so get in line behind them.
        drop(self.docket());
        self.more.notify_all();
    }

    /// Until `close`. Hands every round with its trace to `done`, or none if it wasn't true.
    pub fn work(&self, pulse: &Pulse, done: impl Fn(Case, Option<Vec<u8>>)) {
        while let Some(case) = self.next() {
            // The rules never saw such input before, and it may be made to break them.
            let played = catch_unwind(AssertUnwindSafe(|| self.play(&case.recording, pulse)));
            let (trace, took) = played.unwrap_or((Some(None), 1.0));
            {
                let mut docket = self.docket();
                docket.current = None;
                docket.addresses.values_mut().for_each(|a| a.spent *= 0.99);
                account(&mut docket.addresses, network(case.from), Instant::now()).spent += took;
            }
            // None at all when we are closing: the game will hand it in again.
            if let Some(trace) = trace {
                done(case, trace);
            }
        }
    }

    /// Where the car went if the round is true, and how long it took to find out.
    fn play(&self, recording: &Recording, pulse: &Pulse) -> (Option<Option<Vec<u8>>>, f64) {
        let Ok(mut playback) = recording.playback() else { return (Some(None), 0.0) };
        let (mut trace, mut took) = (Vec::new(), Duration::ZERO);
        loop {
            let start = Instant::now();
            while start.elapsed() < SLICE {
                for _ in 0..16 {
                    if playback.world.tick % (TICK_RATE / MARKS) == 0 {
                        trace.extend(mark(&playback.world.car));
                    }
                    if let Some(result) = playback.step() {
                        took += start.elapsed();
                        return (Some(result.is_ok().then_some(trace)), took.as_secs_f64());
                    }
                }
            }
            took += start.elapsed();
            if self.over.load(Relaxed) {
                return (None, 0.0);
            }
            if pulse.playing.load(Relaxed) {
                std::thread::sleep(start.elapsed() * REST);
            }
            while pulse.is_strained() && !self.over.load(Relaxed) {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}
