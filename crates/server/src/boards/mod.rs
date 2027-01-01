//! Leaderboards that last. Matches come first: they only ever leave a note in `Boards` and
//! go on. Everything else happens in two threads of our own that step back for them. The
//! clerk is the only one who touches the file, and the judge plays rounds again.

mod desk;
mod judge;
mod store;
#[cfg(test)]
pub mod tests;

use std::{
    collections::VecDeque,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use identity::{
    Id, Identity, PROOF, Purpose,
    boards::{Card, Shown, week_of},
    digest_of,
};
use protocol::{Board, Class, Query, Reply, Unfit, Verdict, Who, clean_name};
use rusqlite::ErrorCode;
use sim::{CarKind, Outcome, Recording, Setup};
use tokio::sync::{mpsc::UnboundedSender, oneshot};

use crate::friends::{Change, Kept};
pub use desk::serve;
use judge::{Case, Judge, Pulse};
pub use store::Held;
use store::{Added, PAGES, Proof, Run, Store, Trouble};

/// Questions that wait for the clerk. More are told to come back later.
const LINE: usize = 64;
/// Results of matches that wait for a disk that is full.
const MOST_RESULTS: usize = 1000;
/// A recording takes less than this, however wildly somebody steers.
const BYTES_AT_LEAST: usize = 24 * 1024;
const BYTES_PER_MINUTE: usize = 9 * 1024;
/// A clock may be this wrong, in seconds.
const CLOCKS: u64 = 24 * 60 * 60;
const CLEAN_EVERY: u64 = 6 * 60 * 60;
/// Until a disk that is full is tried again.
const FULL: Duration = Duration::from_secs(30);

/// How a player did in a match, on our own word.
#[derive(Clone, Debug)]
pub struct Played {
    pub player: Id,
    pub card: Card,
    pub board: Board,
    pub car: u8,
    pub claim: Outcome,
}

/// Where matches leave their results. Never waits for anything.
#[derive(Default)]
pub struct Tray(Mutex<VecDeque<Word>>);

enum Word {
    Played(Played),
    /// A round that was played again, and its trace if it was true.
    Judged(Box<Case>, Option<Vec<u8>>),
}

impl Tray {
    fn words(&self) -> MutexGuard<'_, VecDeque<Word>> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn put(&self, played: Played) {
        let mut words = self.words();
        // Judged rounds wait here too, and take no place away from matches.
        if words.iter().filter(|w| matches!(w, Word::Played(_))).count() < MOST_RESULTS {
            words.push_back(Word::Played(played));
        }
    }
}

#[cfg(test)]
impl Tray {
    pub fn take(&self) -> Vec<Played> {
        self.words().drain(..).filter_map(|w| if let Word::Played(p) = w { Some(p) } else { None }).collect()
    }
}

enum Job {
    Week(oneshot::Sender<Reply>),
    Board(Query, Vec<Who>, oneshot::Sender<Reply>),
    Watch(u64, oneshot::Sender<Reply>),
    Card(Vec<u8>, oneshot::Sender<Reply>),
    HandIn { from: IpAddr, round: Vec<u8>, card: Vec<u8>, tell: UnboundedSender<Verdict> },
    Prove { said: Vec<u8>, proof: Vec<u8>, card: Vec<u8>, tell: oneshot::Sender<Option<(Id, Card)>> },
    Letters(Vec<Change>),
    /// The owner takes a record down, or wants to see those of one player.
    Strike(u64, oneshot::Sender<bool>),
    Held(Who, oneshot::Sender<Vec<Held>>),
    /// There is something in the tray.
    Look,
    Close,
}

/// The leaderboards of a running server.
pub struct Boards {
    line: SyncSender<Job>,
    pub tray: Arc<Tray>,
    judge: Arc<Judge>,
    pub pulse: Arc<Pulse>,
    /// False if there is something wrong with the file.
    open: Arc<AtomicBool>,
    /// Nothing can be written right now, as with a full disk.
    stuck: Arc<AtomicBool>,
    /// Ours, as players sign it. Without it nobody can prove who they are, as they might be
    /// talking to somebody in between.
    address: Option<String>,
    /// Letters from the file, until somebody takes them.
    letters: Arc<Mutex<Vec<Kept>>>,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// On Linux, where every thread has a priority of its own, this one gets a lower one. 19 is
/// the lowest.
pub fn step_back(by: i32) {
    #[cfg(target_os = "linux")]
    let _ = rustix::process::setpriority_process(None, by);
    #[cfg(not(target_os = "linux"))]
    let _ = by;
}

impl Boards {
    /// Opens the file in the background. A server goes on without boards if that fails.
    pub fn open(path: &Path, address: Option<String>, strike: Vec<u64>) -> Self {
        Self::with_pages(path, address, strike, PAGES)
    }

    fn with_pages(path: &Path, address: Option<String>, strike: Vec<u64>, pages: u32) -> Self {
        let (line, jobs) = sync_channel(LINE);
        let boards = Self {
            line,
            tray: Arc::default(),
            judge: Arc::default(),
            pulse: Arc::default(),
            open: Arc::new(AtomicBool::new(true)),
            stuck: Arc::default(),
            address,
            letters: Arc::default(),
            threads: Mutex::default(),
        };
        let clerk = Clerk { jobs, tray: boards.tray.clone(), judge: boards.judge.clone(), open: boards.open.clone(), stuck: boards.stuck.clone(), letters: boards.letters.clone(), store: None, key: None, note: None, cleaned: 0, retry: None };
        let path = path.to_owned();
        let work = move || {
            step_back(19);
            clerk.run(&path, strike, pages);
        };
        let (judge, pulse, tray, line) = (boards.judge.clone(), boards.pulse.clone(), boards.tray.clone(), boards.line.clone());
        let judging = move || {
            step_back(19);
            judge.work(&pulse, |case, trace| {
                tray.words().push_back(Word::Judged(Box::new(case), trace));
                let _ = line.try_send(Job::Look);
            });
        };
        let start = |name: &str, work: Box<dyn FnOnce() + Send>| std::thread::Builder::new().name(name.into()).spawn(work).ok();
        let threads = [start("clerk", Box::new(work)), start("judge", Box::new(judging))];
        *boards.threads.lock().expect("nobody else has it yet") = threads.into_iter().flatten().collect();
        boards
    }

    pub fn is_open(&self) -> bool {
        self.open.load(Relaxed)
    }

    pub fn is_stuck(&self) -> bool {
        self.stuck.load(Relaxed)
    }

    /// For the owner's pages: one board, as players see it. Nothing comes back if the clerk is too busy.
    pub fn board(&self, query: Query) -> oneshot::Receiver<Reply> {
        let (tell, told) = oneshot::channel();
        self.ask(Job::Board(query, Vec::new(), tell));
        told
    }

    /// Takes one record down. True if it was there.
    pub fn strike(&self, number: u64) -> oneshot::Receiver<bool> {
        let (tell, told) = oneshot::channel();
        self.ask(Job::Strike(number, tell));
        told
    }

    /// The records of whoever has this friend code.
    pub fn held(&self, who: Who) -> oneshot::Receiver<Vec<Held>> {
        let (tell, told) = oneshot::channel();
        self.ask(Job::Held(who, tell));
        told
    }

    /// The letters that were waiting when the server stopped. Only once.
    pub fn old_letters(&self) -> Vec<Kept> {
        std::mem::take(&mut *self.letters.lock().unwrap_or_else(|p| p.into_inner()))
    }

    /// If the clerk is too busy, a letter only lasts until the server stops.
    pub fn change_letters(&self, changes: Vec<Change>) {
        if !changes.is_empty() {
            self.ask(Job::Letters(changes));
        }
    }

    /// Whether there is room in the line.
    fn ask(&self, job: Job) -> bool {
        self.line.try_send(job).is_ok()
    }

    /// Finishes what is already here, for no longer than a moment.
    pub fn close(&self) {
        self.judge.close();
        let end = Instant::now() + Duration::from_secs(2);
        while !self.ask(Job::Close) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        let threads = std::mem::take(&mut *self.threads.lock().unwrap_or_else(|p| p.into_inner()));
        for thread in threads {
            while !thread.is_finished() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

struct Clerk {
    jobs: Receiver<Job>,
    tray: Arc<Tray>,
    judge: Arc<Judge>,
    open: Arc<AtomicBool>,
    stuck: Arc<AtomicBool>,
    letters: Arc<Mutex<Vec<Kept>>>,
    store: Option<Store>,
    /// The server's own, which signs the layout of the week.
    key: Option<Identity>,
    /// That of this week, signed.
    note: Option<(u32, Vec<u8>)>,
    cleaned: u64,
    /// The disk was full. Try again then.
    retry: Option<Instant>,
}

/// The key of the server is next to the file.
fn folder(path: &Path) -> PathBuf {
    path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_owned()
}

impl Clerk {
    fn run(mut self, path: &Path, strike: Vec<u64>, pages: u32) {
        let key = Identity::open(&folder(path)).map_err(|e| Trouble::Broken(format!("the server's key: {e}")));
        let opened = key.and_then(|key| Ok((key, Store::open(path, pages)?)));
        match opened {
            Ok((key, store)) => {
                println!("leaderboards in {}", path.display());
                (self.key, self.store) = (Some(key), Some(store));
            }
            Err(e) => {
                eprintln!("no leaderboards, {}: {e}", path.display());
                self.open.store(false, Relaxed);
            }
        }
        if let Some(kept) = self.with(|s| s.letters(now())) {
            *self.letters.lock().unwrap_or_else(|p| p.into_inner()) = kept;
        }
        for number in strike {
            self.with(|s| s.strike(number, now()).map(drop));
        }
        loop {
            if now() >= self.cleaned + CLEAN_EVERY {
                self.cleaned = now();
                self.with(|s| s.clean(now()));
            }
            self.empty_tray();
            self.stuck.store(self.retry.is_some(), Relaxed);
            match self.jobs.recv_timeout(Duration::from_secs(1)) {
                Ok(Job::Close) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(job) => {
                    // Whoever just finished a match wants to see it on the board.
                    self.empty_tray();
                    self.answer(job);
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        self.retry = None;
        self.empty_tray();
    }

    /// Does something with the file, if there is one and nothing goes wrong.
    fn with<T>(&mut self, work: impl FnOnce(&mut Store) -> Result<T, Trouble>) -> Option<T> {
        match work(self.store.as_mut()?) {
            Ok(done) => Some(done),
            Err(Trouble::Later(e)) => {
                eprintln!("leaderboards: {e}");
                // Rounds aren't played again for nothing meanwhile. Other trouble is about one round only, or over soon.
                if matches!(e.sqlite_error_code(), Some(ErrorCode::DiskFull | ErrorCode::SystemIoFailure)) {
                    self.retry = Some(Instant::now() + FULL);
                }
                None
            }
            Err(Trouble::Broken(what)) => {
                eprintln!("no more leaderboards, the file is damaged: {what}");
                self.store = None;
                self.open.store(false, Relaxed);
                None
            }
        }
    }

    /// Results come before questions, as they can't be asked for again.
    fn empty_tray(&mut self) {
        if self.retry.is_some_and(|at| Instant::now() < at) {
            return;
        }
        self.retry = None;
        loop {
            let Some(word) = self.tray.words().pop_front() else { return };
            match word {
                Word::Judged(case, trace) => self.judged(*case, trace),
                Word::Played(played) => {
                    let run = Run {
                        board: played.board,
                        week: week_of(now()),
                        car: played.car,
                        claim: played.claim,
                        player: played.player,
                        card: played.card.clone(),
                        at: now(),
                        proof: None,
                    };
                    if self.with(|s| s.add(&run)).is_none() && self.store.is_some() {
                        self.tray.words().push_front(Word::Played(played));
                        self.retry = Some(Instant::now() + FULL);
                        return;
                    }
                }
            }
        }
    }

    fn judged(&mut self, case: Case, trace: Option<Vec<u8>>) {
        let Some(trace) = trace else {
            self.judge.lied(case.from, Some(case.player), Instant::now());
            let _ = case.tell.send(Verdict::Refused(Unfit::Untrue));
            return;
        };
        let run = Run {
            board: case.board,
            week: case.week,
            car: case.recording.setup.car.index(),
            claim: case.recording.claim,
            player: case.player,
            card: case.card,
            at: now(),
            proof: Some(Proof { digest: case.digest, signed: case.signed, trace }),
        };
        let verdict = self.with(|s| s.add(&run)).map_or(Verdict::Later, said);
        if verdict == Verdict::Refused(Unfit::Copy) {
            // The player only loses this round, in case it was an accident after all.
            self.judge.lied(case.from, None, Instant::now());
        }
        let _ = case.tell.send(verdict);
    }

    fn answer(&mut self, job: Job) {
        match job {
            Job::Week(tell) => drop(tell.send(self.note().map_or(Reply::Later, Reply::Week))),
            Job::Board(query, friends, tell) => drop(tell.send(self.with(|s| s.listing(&query, &friends)).map_or(Reply::Later, Reply::Board))),
            Job::Watch(number, tell) => {
                // Who signed it stays here: a public key says more than the boards do.
                let round = self.with(|s| s.replay(number)).map(|r| r.map(|signed| signed[PROOF.min(signed.len())..].to_vec()));
                let _ = tell.send(round.map_or(Reply::Later, |r| Reply::Round(number, r)));
            }
            Job::Card(card, tell) => {
                // Otherwise the game tells it again. A result with an older card may still be on its way.
                let taken = open_card(&card).is_some_and(|(id, card)| self.with(|s| s.card(id, &card)) == Some(true));
                let _ = tell.send(Reply::Card(taken));
            }
            Job::HandIn { from, round, card, tell } => {
                let verdict = self.look_at(from, round, &card, &tell).map_or_else(|v| v, Verdict::Waiting);
                let _ = tell.send(verdict);
            }
            Job::Prove { said, proof, card, tell } => {
                let who = identity::check(Purpose::Enter, &proof, &said).ok();
                let card = open_card(&card).filter(|c| Some(c.0) == who);
                if let Some((id, card)) = &card {
                    self.with(|s| s.card(*id, card));
                }
                let _ = tell.send(card);
            }
            Job::Letters(changes) => drop(self.with(|s| s.change_letters(&changes))),
            Job::Strike(number, tell) => drop(tell.send(self.with(|s| s.strike(number, now())) == Some(true))),
            Job::Held(who, tell) => {
                if let Some(held) = self.with(|s| s.held(who)) {
                    let _ = tell.send(held);
                }
            }
            Job::Look | Job::Close => {}
        }
    }

    /// The signed layout of this week.
    fn note(&mut self) -> Option<Vec<u8>> {
        let number = week_of(now());
        if let Some((_, note)) = self.note.as_ref().filter(|n| n.0 == number) {
            return Some(note.clone());
        }
        let mut fresh = [0; 16];
        getrandom::fill(&mut fresh).ok()?;
        let week = self.with(|s| s.week(number, fresh))?;
        let note = week.sign(self.key.as_ref()?).ok()?;
        self.note = Some((number, note.clone()));
        Some(note)
    }

    /// Everything that can be said about a round without playing it, the cheapest first.
    fn look_at(&mut self, from: IpAddr, signed: Vec<u8>, card: &[u8], tell: &UnboundedSender<Verdict>) -> Result<u16, Verdict> {
        let refuse = |why| Err(Verdict::Refused(why));
        let start = Instant::now();
        // With a full disk it couldn't be kept, and would only wait in memory.
        if self.store.is_none() || self.retry.is_some() {
            return Err(Verdict::Later);
        }
        if !self.judge.admits(from, start) {
            return refuse(Unfit::TooMany);
        }
        // What it says about itself.
        let body = signed.get(PROOF..).unwrap_or_default();
        let Ok(head) = Recording::peek(body) else { return refuse(Unfit::Garbage) };
        let Setup { road, mode, density, car, harm, weather, tires, seed } = head.setup;
        if head.rules != sim::rules_of(car) {
            return refuse(Unfit::Rules);
        }
        if head.helped {
            return refuse(Unfit::Computer);
        }
        if tires != sim::Tires::Street {
            return refuse(Unfit::Tires);
        }
        let minutes = head.end() as usize / (60 * sim::TICK_RATE as usize);
        if body.len() > BYTES_AT_LEAST + minutes * BYTES_PER_MINUTE {
            return refuse(Unfit::Garbage);
        }
        let weeks = self.with(|s| s.open_weeks(week_of(now()))).ok_or(Verdict::Later)?;
        let week = weeks.iter().find(|w| w.has(road, mode, density, seed));
        // Everyone starts at the same moment, however long they watched the introduction.
        let Some(week) = week.filter(|_| head.go == head.setup.starts()) else { return refuse(Unfit::Layout) };
        // Who says so.
        let Ok((player, recording)) = identity::open_recording(&signed) else {
            self.judge.lied(from, None, start);
            return refuse(Unfit::Garbage);
        };
        let Some((_, card)) = open_card(card).filter(|c| c.0 == player) else { return refuse(Unfit::Garbage) };
        if card.shown == Shown::Off {
            return refuse(Unfit::Off);
        }
        if !self.judge.admits_player(player, start) {
            return refuse(Unfit::TooMany);
        }
        if recording.check().is_err() {
            self.judge.lied(from, Some(player), start);
            return refuse(Unfit::Untrue);
        }
        let board = Board {
            solo: true,
            rules: head.rules,
            road: road.index(),
            mode: mode.into(),
            density,
            damage: harm.index(),
            weather: weather.index(),
        };
        // In mini golf only the golf cart counts.
        if !board.is_valid() || road == sim::Road::PuttPalace && car != sim::CarKind::GolfCart {
            return refuse(Unfit::Garbage);
        }
        // On an empty road two players can really drive the same round, to the last input.
        let whose = if density == sim::NO_TRAFFIC { &player.0[..] } else { &[] };
        let digest = digest_of(&[body, whose]);
        let (number, score) = (week.number, board.score(&recording.claim));
        let known = self.with(|s| s.is_worth_it(&board, number, car.index(), player, score, &digest)).ok_or(Verdict::Later)?;
        if let Some(known) = known {
            // Even if the round changes nothing, the player may want to be shown in another way.
            self.with(|s| s.card(player, &card)).ok_or(Verdict::Later)?;
            return Err(said(known));
        }
        self.judge.take(Case { from, player, card, board, week: number, recording, signed, digest, tell: tell.clone() })
    }
}

fn said(added: Added) -> Verdict {
    match added {
        Added::Counts { best, week, always } => Verdict::Counts { best, week, always },
        Added::Copy => Verdict::Refused(Unfit::Copy),
        Added::Struck => Verdict::Refused(Unfit::Struck),
    }
}

/// A card that is properly signed, with a name as names are here. One from far in the future is
/// taken for one of right now: that clock is wrong, and later cards have to count again.
fn open_card(card: &[u8]) -> Option<(Id, Card)> {
    let (id, mut card) = Card::open(card).ok()?;
    let now = now();
    if card.at > now + CLOCKS {
        card.at = now;
    }
    (clean_name(&card.name) == card.name).then_some((id, card))
}

/// Whether a result of a match can be true, by any of the cars that were in it: others may
/// have hit the ball on.
pub fn is_possible(setup: Setup, claim: &Outcome, cars: impl IntoIterator<Item = CarKind>, changes_cars: bool) -> bool {
    cars.into_iter().any(|car| sim::possible(&Setup { car, ..setup }, claim, changes_cars).is_ok())
}

/// For whoever runs the server: `--boards FILE` and what to do. Works while it is running.
pub fn tend(args: &[String]) -> Result<String, String> {
    let usage = "zoomer-server --boards FILE list | strike NUMBER | strike-player NUMBER | backup NEW-FOLDER";
    let [path, what, rest @ ..] = args else { return Err(usage.into()) };
    let path = Path::new(path);
    if !path.is_file() {
        return Err(format!("there is no {}", path.display()));
    }
    let say = |e: Trouble| e.to_string();
    let mut store = Store::open(path, PAGES).map_err(say)?;
    let number = || rest.first().and_then(|n| n.parse().ok()).ok_or(usage);
    match what.as_str() {
        "list" => {
            let mut text = String::new();
            for (board, class, rows) in store.overview(10).map_err(say)? {
                let b = board;
                text += &format!(
                    "{}, {:?}, {}, {}, traffic {}, damage {}, {:?}, rules {}\n",
                    sim::Road::from_index(b.road).name(),
                    b.mode,
                    if b.solo { "solo" } else { "matches" },
                    if class == Class::Bikes { "motorcycles" } else { "cars" },
                    ["light", "medium", "heavy", "none"].get(usize::from(b.density)).unwrap_or(&"?"),
                    sim::Harm::from_index(b.damage).name(),
                    sim::Weather::ALL[usize::from(b.weather).min(1)],
                    b.rules,
                );
                for r in rows {
                    let tag: String = r.tag.iter().map(|b| format!("{b:02x}")).collect();
                    let end = Outcome { ticks: r.ticks, strokes: r.strokes, style_strokes: r.style_strokes };
                    let score = match sim::Road::from_index(b.road) {
                        sim::Road::CutUp => format!("{} points", end.points()),
                        sim::Road::PuttPalace => format!("{} strokes", end.strokes),
                        _ => format!("{:.2}", f64::from(b.score(&end)) / f64::from(sim::TICK_RATE)),
                    };
                    text += &format!("  {:>3}. {score:>8}  {:<16} #{tag}  record {}\n", r.rank, r.name, r.number);
                }
            }
            Ok(text)
        }
        "strike" | "strike-player" => {
            let number = number()?;
            let found = if what == "strike" { store.strike(number, now()) } else { store.strike_player(number) };
            if found.map_err(say)? { Ok(format!("record {number} is gone\n")) } else { Err(format!("there is no record {number}")) }
        }
        "backup" => {
            let to = Path::new(rest.first().ok_or(usage)?);
            // Never over an older one.
            std::fs::create_dir(to).map_err(|e| format!("{}: {e}", to.display()))?;
            store.back_up(&to.join(path.file_name().unwrap_or_default())).map_err(say)?;
            std::fs::copy(folder(path).join(identity::FILE), to.join(identity::FILE)).map_err(|e| e.to_string())?;
            Ok(format!("saved in {}. It holds the server's key, so keep it to yourself.\n", to.display()))
        }
        _ => Err(usage.into()),
    }
}
