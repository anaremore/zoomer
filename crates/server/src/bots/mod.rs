//! Computer opponents. Each one plays like somebody at home: in a `World` of its own, kept
//! in step by the same messages, with the same code for them as in the game (`Share`), and
//! `Rooms` checks what it says like anybody's. There is only no network in between.
//!
//! One thread drives them all, behind everything else the server does. It needs the lock
//! on the rooms only to hand over a message.

mod cast;
mod hands;
mod putt;

use std::{
    collections::{HashMap, VecDeque},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
    time::{Duration, Instant},
};

use protocol::{Body, CRASHED, Emote, Finish, HORN, News, Phase, Player, Refusal, Room, SIREN, Say, Share, Skill, State, ToClient, ToServer};
use sim::{CarKind, Event, GO_TICK, Mode, TICK_RATE, World};

pub use cast::CAST;
use hands::Hands;
use putt::Putter;

use crate::{
    outbox::{Due, Outbox},
    rooms::Key,
};

/// A seat for a bot to take.
pub struct Hired {
    pub key: Key,
    pub outbox: Arc<Outbox>,
    /// Its place in `CAST`.
    pub who: usize,
    pub skill: Skill,
}

/// How often the bots move: as often as a player's game sends something.
const FRAME: Duration = Duration::from_micros(1_000_000 / 60);
/// Between matches they only look now and then whether one starts.
const IDLE: Duration = Duration::from_millis(150);
/// Steps at once. Whoever is further behind catches up over several frames.
const STEPS: u32 = 60;
/// Too far behind to ever catch up: it sits out the rest of the match.
const LOST: u32 = 20 * TICK_RATE;
/// Steps from one plan to the next, the more the busier the server is.
const THINK: [u32; 5] = [24, 32, 44, 64, 90];
/// The part of one processor that all bots together may take before they think less.
const SHARE: f32 = 0.18;
/// A frame that comes this late means that others need the processor.
const LATE: Duration = Duration::from_millis(25);
/// How others are guessed ahead when nothing was heard for this long.
const STALE: u32 = 3 * TICK_RATE;
/// Between two things a bot says, at least.
const QUIET: u32 = 25 * TICK_RATE;
/// Steps from the end of a run in Cut Up to the next one.
const AGAIN: u32 = 5 * TICK_RATE / 2;
/// Keeps sending for a moment after finishing, like the game.
const SEND_AFTER_END: u32 = TICK_RATE / 2;

const NICE_SHOT: u8 = 0;
const SORRY: u8 = 1;
const WATCH_THIS: u8 = 2;
const OUT_OF_MY_WAY: u8 = 3;
const WAIT_FOR_ME: u8 = 4;
const HA_HA: u8 = 5;
/// The same of `protocol::GESTURES`, as the game shows them.
const WAVE: Emote = Emote::Gesture(0);
const CLAP: Emote = Emote::Gesture(2);

/// Everyone who drives, and how hard they may think.
pub struct Crew {
    drivers: Vec<Driver>,
    /// Into `THINK`.
    strain: usize,
    /// Time spent since the last look at it.
    busy: Duration,
    late: u32,
    looked: u64,
    calm: u32,
    /// The real time at the server's 0.
    zero: Instant,
}

impl Default for Crew {
    fn default() -> Self {
        Self { drivers: Vec::new(), strain: 0, busy: Duration::ZERO, late: 0, looked: 0, calm: 0, zero: Instant::now() }
    }
}

impl Crew {
    pub fn hire(&mut self, hired: Hired) {
        self.drivers.push(Driver::new(hired));
    }

    pub fn is_empty(&self) -> bool {
        self.drivers.is_empty()
    }

    /// One frame at this server time. `send` hands a message to the rooms, and `dismiss`
    /// gives up a seat. Returns how long there is nothing to do.
    pub fn work(
        &mut self,
        now: u64,
        mut send: impl FnMut(&Key, ToServer) -> Result<(), Refusal>,
        mut dismiss: impl FnMut(&Key),
    ) -> Duration {
        let began = Instant::now();
        let every = THINK[self.strain];
        let at = self.zero + Duration::from_micros(now);
        let mut playing = false;
        self.drivers.retain_mut(|driver| {
            // A bug in one of them must not end the others' matches.
            let work = catch_unwind(AssertUnwindSafe(|| driver.work(now, at, every, &mut send)));
            playing |= driver.game.is_some();
            match work {
                Ok(Ok(true)) => true,
                Ok(Ok(false)) => false,
                Ok(Err(_)) | Err(_) => {
                    dismiss(&driver.key);
                    false
                }
            }
        });
        let took = began.elapsed();
        self.busy += took;
        self.look(now);
        if playing { FRAME.saturating_sub(took).max(Duration::from_millis(1)) } else { IDLE }
    }

    /// The frame came this much later than it should have.
    pub fn overslept(&mut self, by: Duration) {
        self.late += u32::from(by > LATE);
    }

    /// Once a second: people come first, so bots think less often before anybody notices,
    /// and more often again after a few seconds of quiet.
    fn look(&mut self, now: u64) {
        let since = now.saturating_sub(self.looked);
        if since < 1_000_000 {
            return;
        }
        let share = self.busy.as_secs_f32() / (since as f32 / 1e6);
        let strained = share > SHARE || self.late > 6;
        self.calm = if strained || share > SHARE * 0.6 { 0 } else { self.calm + 1 };
        if strained {
            self.strain = (self.strain + 1).min(THINK.len() - 1);
        } else if self.calm >= 5 && self.strain > 0 {
            (self.strain, self.calm) = (self.strain - 1, 0);
        }
        (self.busy, self.late, self.looked) = (Duration::ZERO, 0, now);
    }
}

struct Driver {
    key: Key,
    outbox: Arc<Outbox>,
    who: usize,
    skill: Skill,
    room: Option<Room>,
    /// The match before, so that nobody starts the same one again.
    done: u32,
    /// Counts our shoves and hits, over all matches.
    mark: u16,
    seen: u16,
    states: HashMap<u8, State>,
    news: VecDeque<News>,
    game: Option<Game>,
}

struct Game {
    number: u32,
    start: u64,
    world: World,
    share: Share,
    hands: Hands,
    /// On the putting course instead of `hands`, and those on foot there who still play.
    putter: Option<Putter>,
    people: Vec<sim::Body>,
    mouth: Mouth,
    events: Vec<Event>,
    finished: Option<u32>,
    /// The step at which the run in Cut Up ended.
    wrecked: Option<u32>,
}

impl Driver {
    fn new(Hired { key, outbox, who, skill }: Hired) -> Self {
        Self {
            key,
            outbox,
            who,
            skill,
            room: None,
            done: 0,
            mark: 0,
            seen: 0,
            states: HashMap::new(),
            news: VecDeque::new(),
            game: None,
        }
    }

    /// False once the seat is gone.
    fn work(&mut self, now: u64, at: Instant, every: u32, send: &mut impl FnMut(&Key, ToServer) -> Result<(), Refusal>) -> Result<bool, Refusal> {
        loop {
            match self.outbox.due(at) {
                Due::Closed(_) => return Ok(false),
                Due::Wait(_) => break,
                Due::Message(ToClient::Room(room)) => {
                    let number = |r: &Room| if let Phase::Playing { number, .. } = r.phase { Some(number) } else { None };
                    if self.room.as_ref().and_then(number) != number(&room) {
                        // What was heard before this is about another match, or another round.
                        self.news.clear();
                        self.states.clear();
                    }
                    self.room = Some(room);
                }
                Due::Message(ToClient::News(mut news)) => {
                    self.seen = news.number;
                    self.states.extend(news.cars.drain(..));
                    self.news.push_back(news);
                }
                Due::Message(ToClient::Emote { from, emote: Some(WAVE) }) => {
                    self.game.iter_mut().for_each(|g| g.mouth.waved = Some(from));
                }
                Due::Greeting(_) | Due::Message(_) => {}
            }
        }
        let Some(room) = &self.room else { return Ok(true) };
        let you = self.key.player;
        let me = room.players.iter().find(|p| p.id == you && p.playing);
        let (Some(me), Phase::Playing { number, start, .. }) = (me, room.phase) else {
            self.game = None;
            self.news.clear();
            self.states.clear();
            return Ok(true);
        };
        if self.game.as_ref().is_none_or(|g| g.number != number) {
            if self.done == number {
                return Ok(true);
            }
            self.done = number;
            self.game = Some(Game::new(room, me, number, start, self.who, self.skill));
            // This may have taken a while, so the first steps come next time.
            return Ok(true);
        }
        let Some(game) = &mut self.game else { return Ok(true) };
        let tick = (now.saturating_sub(game.start) as u128 * TICK_RATE as u128 / 1_000_000) as u32;
        let behind = tick.saturating_sub(game.world.tick);
        let over = game.finished.is_some_and(|at| game.world.tick > at + SEND_AFTER_END);
        if over || behind > LOST || me.result.is_some() && game.finished.is_none() {
            self.game = None;
            return Ok(true);
        }
        if behind == 0 {
            return Ok(true);
        }
        game.settle(room, me, tick, &self.states, &mut self.news);
        // Far behind, moving on matters more than thinking.
        let every = if behind > 2 * STEPS { every * 2 } else { every };
        for _ in 0..behind.min(STEPS) {
            for message in game.step(room, you, &self.states, every, &mut self.mark, self.seen) {
                send(&self.key, message)?;
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
thread_local! {
    /// Every so many steps whoever rides jumps off. Never if it is zero.
    pub(crate) static JUMPS_OFF: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

impl Game {
    fn new(room: &Room, me: &Player, number: u32, start: u64, who: usize, skill: Skill) -> Self {
        let s = &room.setup;
        let road = sim::Road::from_index(s.road);
        let world = World::with_mode(s.seed, s.spacing(), s.mode.into());
        let mut world = match &room.heist {
            Some(heist) => world.with_chase_on(road, heist.robber),
            None => world.with_road(road),
        }
            .with_harm(sim::Harm::from_index(s.damage))
            .with_weather(s.sky())
            .with_car(CarKind::from_index(me.car))
            .with_slot(me.slot.into())
            .with_twist(s.silly.and_then(|silly| silly.twist(me.id)));
        world.show_intro();
        let playing = || room.players.iter().filter(|p| p.playing);
        let others: Vec<u8> = playing().map(|p| p.id).filter(|&id| id != me.id).collect();
        world.guide(if world.mode == Mode::Golf { &others } else { &[] });
        for p in playing() {
            world.set_player(p.slot.into(), CarKind::from_index(p.car), p.color as u32 + 1);
        }
        Share::line_up(room, me.id, &mut world);
        world.patience = 2 * TICK_RATE / 5;
        let seed = (s.seed as u32).wrapping_mul(2_654_435_761) ^ number.wrapping_mul(977) ^ me.id as u32 * 7919;
        let golf = world.mode == Mode::Golf;
        let putter = world.putt.map(|_| Putter::new(skill, world.car.kind, seed));
        Self {
            number,
            start,
            world,
            share: Share::default(),
            hands: Hands::new(skill, golf, seed, me.slot as u32 * 7),
            putter,
            people: Vec::new(),
            mouth: Mouth::new(who, seed),
            events: Vec::new(),
            finished: None,
            wrecked: None,
        }
    }

    /// Goes on behind whoever is nearest, once it has had a look at its wreck.
    fn go_again(&mut self, room: &Room, you: u8, states: &HashMap<u8, State>) {
        let world = &mut self.world;
        let Phase::Playing { deadline: Some(end), .. } = room.phase else { return };
        if !world.is_cut_up() || world.phase != sim::Phase::Done || world.tick >= end {
            return;
        }
        if world.tick < *self.wrecked.get_or_insert(world.tick) + AGAIN {
            return;
        }
        self.wrecked = None;
        let place = |state: &State| match state.body {
            Body::Driving(car) if car.flags & CRASHED == 0 && world.tick.saturating_sub(state.tick) < STALE => {
                Some(car.ahead(world.road, world.tick.saturating_sub(state.tick) as f32 * sim::DT).s - world.base() as f32)
            }
            _ => None,
        };
        let friends = room.players.iter().filter(|p| p.playing && p.id != you && p.connected && p.result.is_none());
        let near = friends.filter_map(|p| place(states.get(&p.id)?)).min_by(|a, b| {
            (a - world.car.s).abs().total_cmp(&(b - world.car.s).abs())
        });
        world.go_again(near);
    }

    /// Takes over what the server and the others say, at step `tick`.
    fn settle(&mut self, room: &Room, me: &Player, tick: u32, states: &HashMap<u8, State>, news: &mut VecDeque<News>) {
        let (world, share) = (&mut self.world, &self.share);
        world.cars.clear();
        world.driven.clear();
        world.heavers.clear();
        let mut rivals = Vec::new();
        self.people.clear();
        for p in room.players.iter().filter(|p| p.playing && p.id != me.id) {
            let Some(state) = states.get(&p.id) else { continue };
            let late = tick.saturating_sub(state.tick);
            let watches = room.green.is_some_and(|g| p.card.holes > g.hole);
            if let Body::OnFoot(foot) = state.body && self.putter.is_some() && !watches {
                self.people.push(foot.ahead(world.road, late as f32 * sim::DT).body());
            }
            if let Body::OnFoot(foot) = state.body {
                world.heavers.extend(Some(foot.walker()).filter(|w| w.fixing));
            }
            let Body::Driving(data) = state.body else { continue };
            if late > STALE {
                continue;
            }
            let mut pose = data.ahead(world.road, late as f32 * sim::DT);
            (pose.x, pose.s) = world.road.near(pose.x, pose.s - world.base() as f32, world.car.s);
            let kind = world.traffic.vehicles.get(state.ride as usize).map_or(CarKind::from_index(p.car), |v| v.kind.car());
            let mut car = sim::Car::new(kind);
            (car.x, car.s, car.speed, car.yaw) = (pose.x, pose.s, pose.speed, pose.yaw);
            car.drift = sim::wrap(pose.heading - pose.yaw);
            let mut car = car.leaning(pose.lean, pose.pitch);
            car.fall.y = pose.y;
            let solid = share.is_solid(p.slot) && data.flags & CRASHED == 0 && Share::is_certain(late.into());
            rivals.push(sim::Rival { id: p.id, body: car.body(), kind, lean: pose.lean, late: late as f32 * sim::DT, solid });
            world.cars.push(car.body());
            world.driven.push(sim::Driven { vehicle: state.ride as u32, slot: p.slot, body: car.body(), seat: false });
        }
        world.see_rivals(tick.into(), &rivals);
        world.be_dead(me.deaths, &mut self.events);
        share.follow(room, me.id, world);
        world.guests.retain(|g| room.players.iter().any(|p| p.id == g.id && p.playing && p.result.is_none()));
        while news.front().is_some_and(|n| self.share.settle(n, me.id, world)) {
            news.pop_front();
        }
    }

    /// One step, and what there is to say about it.
    fn step(&mut self, room: &Room, you: u8, states: &HashMap<u8, State>, every: u32, mark: &mut u16, seen: u16) -> Vec<ToServer> {
        let world = &mut self.world;
        let me = world.road.progress(world.car.s);
        let people = room.players.iter().filter(|p| p.playing && !p.bot && p.connected && p.result.is_none());
        let first = people.filter_map(|p| states.get(&p.id)).map(|s| world.road.progress((s.position() - world.base() * 100) as f32 / 100.0)).reduce(f32::max);
        #[allow(unused_mut)]
        let mut input = match &mut self.putter {
            Some(putter) => {
                // Whoever is done waits for them.
                let done = |p: &Player| p.playing && !p.bot && p.connected && room.green.is_some_and(|g| p.card.holes > g.hole);
                putter.hurry = room.players.iter().any(done);
                putter.press(world, &self.people, every)
            }
            None => self.hands.press(world, every, first.map(|s| me - s)).0,
        };
        #[cfg(test)]
        {
            input.door |= JUMPS_OFF.get() > 0 && self.world.foot.is_none() && self.world.tick % JUMPS_OFF.get() == 0;
        }
        self.events.clear();
        self.go_again(room, you, states);
        let world = &mut self.world;
        world.step(input, &mut self.events);
        self.share.motion.step(&world.car, world.road);
        let is = |test: fn(&Event) -> bool| self.events.iter().any(test);
        let hit = is(|e| matches!(e, Event::Hit(_)));
        let spikes = input.lob && world.chase.is_some_and(|c| c.can_spike) && world.tick % 60 == 0;
        let done = is(|e| matches!(e, Event::Holed | Event::RoundOver | Event::Finished));
        self.share.ball_news |= is(|e| matches!(e, Event::BallTraffic(_)));
        let (say, honks) = match &self.putter {
            Some(putter) => self.mouth.look_putt(room, you, world, putter, &self.events),
            None => self.mouth.look(room, you, world, states, &self.events),
        };
        // First, as it is what puts them beside the last cup right away.
        let mut out: Vec<ToServer> = self.share.putted(world, &self.events, true).map(ToServer::Putted).into_iter().collect();
        let end = if let Phase::Playing { deadline, .. } = room.phase { deadline } else { None };
        // Nobody forgets it who is after somebody.
        let siren = world.chase.is_some() && world.car.kind == CarKind::Police && !world.is_robber();
        let signals = if honks { HORN } else { 0 } | if siren { SIREN } else { 0 };
        if let Some(mut play) = self.share.play(world, mark, signals, hit || done, end) {
            play.seen = seen;
            out.push(ToServer::Play(play));
        }
        out.extend(spikes.then_some(ToServer::Spikes));
        if done && self.finished.is_none() {
            self.finished = Some(world.tick);
            // The server adds up the cards of mini golf itself.
            if self.putter.is_none() {
                out.push(ToServer::Finish(Finish {
                    ticks: world.played,
                    strokes: world.strokes as u16,
                    style_strokes: world.style_strokes() as u8,
                    helped: true,
                }));
            }
        }
        out.extend(say.map(|phrase| ToServer::Say(Say::Phrase(phrase))));
        out.extend(self.mouth.nod(room, you, world, states).map(|e| ToServer::Emote(Some(e))));
        out
    }
}

/// When a bot says something, and when it honks. Only ever ready-made phrases.
struct Mouth {
    chatty: f32,
    noisy: f32,
    dice: u32,
    last: Option<u8>,
    /// Quiet until this step.
    quiet: u32,
    /// Honks until the first step, and not again before the second.
    horn: (u32, u32),
    /// Who was ahead of us at the last look.
    ahead: HashMap<u8, bool>,
    /// How many holes of mini golf everybody was done with.
    holes: HashMap<u8, u8>,
    /// Somebody has just waved.
    waved: Option<u8>,
    /// How many balls everybody has holed, in golf of either kind.
    holed: HashMap<u8, u8>,
    /// The wave or applause that is on its way, and the step at which it comes.
    nod: Option<(u32, Emote)>,
    /// None before this step.
    calm: u32,
}

impl Mouth {
    fn new(who: usize, seed: u32) -> Self {
        let actor = &CAST[who];
        let dice = seed.rotate_left(9) | 1;
        Self {
            chatty: actor.chatty,
            noisy: actor.noisy,
            dice,
            last: None,
            quiet: GO_TICK,
            horn: (0, 0),
            ahead: HashMap::new(),
            holes: HashMap::new(),
            waved: None,
            holed: HashMap::new(),
            nod: None,
            calm: 0,
        }
    }

    fn chance(&mut self, of: f32) -> bool {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        ((self.dice >> 8) as f32) < of * (1 << 24) as f32
    }

    fn look(&mut self, room: &Room, you: u8, w: &World, states: &HashMap<u8, State>, events: &[Event]) -> (Option<u8>, bool) {
        let mut say = None;
        if w.tick < GO_TICK || w.foot.is_some() {
            return (None, false);
        }
        for event in events {
            match event {
                Event::HitOther(_) => say = Some(if self.chance(0.5) { SORRY } else { HA_HA }),
                Event::Rammed(speed) if *speed > 9.0 => say = Some(OUT_OF_MY_WAY),
                Event::Hit(speed) if *speed > 45.0 && w.strokes == 1 => say = Some(WATCH_THIS),
                _ => {}
            }
        }
        // The rest a few times per second.
        if w.tick % 60 == you as u32 % 60 {
            for p in room.players.iter().filter(|p| p.playing && p.id != you && p.result.is_none()) {
                let Some(state) = states.get(&p.id) else { continue };
                let gap = w.road.progress((state.position() - w.base() * 100) as f32 / 100.0) - w.road.progress(w.car.s);
                let crashed = matches!(state.body, Body::Driving(car) if car.flags & CRASHED != 0);
                let was = self.ahead.insert(p.id, gap > 0.0);
                if was == Some(true) && gap < 0.0 && !crashed && w.tick > GO_TICK + 10 * TICK_RATE {
                    say = say.or(Some(if self.chance(0.6) { WATCH_THIS } else { HA_HA }));
                } else if gap > 350.0 && !p.bot {
                    say = say.or(Some(WAIT_FOR_ME));
                } else if crashed && gap.abs() < 60.0 {
                    say = say.or(Some(HA_HA));
                }
                if w.guests.iter().any(|g| g.id == p.id && g.ball.vel.s > 65.0 && (g.ball.pos.s - w.car.s).abs() < 150.0) {
                    say = say.or(Some(NICE_SHOT));
                }
            }
            let slow = |i: usize| {
                w.vehicle(i).is_some_and(|b| (5.0..35.0).contains(&(b.s - w.car.s)) && (b.x - w.car.x).abs() < 1.5 && w.car.speed - b.vs > 12.0)
            };
            if w.tick >= self.horn.1 && self.chance(self.noisy * 0.6) && (0..w.traffic.vehicles.len()).any(slow) {
                let long = if self.chance(0.3) { 150 } else { 60 };
                self.horn = (w.tick + long, w.tick + 6 * TICK_RATE);
            }
        }
        (self.speak(w, say), w.tick < self.horn.0)
    }

    /// The same for mini golf.
    fn look_putt(&mut self, room: &Room, you: u8, w: &World, putter: &Putter, events: &[Event]) -> (Option<u8>, bool) {
        let mut say = None;
        if w.tick < GO_TICK {
            return (None, false);
        }
        for event in events {
            match event {
                Event::Sunk(_, 1) => say = Some(WATCH_THIS),
                Event::HitOther(_) => say = Some(if putter.joke || self.chance(0.3) { HA_HA } else { SORRY }),
                Event::Shoved(speed) if *speed > 3.0 => say = Some(OUT_OF_MY_WAY),
                _ => {}
            }
        }
        if w.tick % 60 == you as u32 % 60 {
            let round = w.putt.filter(|r| !r.done);
            let playing = || room.players.iter().filter(|p| p.playing && p.id != you && p.result.is_none());
            for p in playing() {
                let (now, was) = (p.card.holes, self.holes.insert(p.id, p.card.holes));
                let Some(hole) = now.checked_sub(1).map(usize::from).filter(|_| was.is_some_and(|w| w < now)) else { continue };
                if p.card.sunk && u32::from(p.card.strokes[hole]) < sim::putt::holes()[hole].par {
                    say = say.or(Some(NICE_SHOT));
                } else if !p.card.sunk && self.chance(0.5) {
                    say = say.or(Some(HA_HA));
                }
            }
            // The last one on the hole.
            if round.is_some_and(|r| r.ticks(w.tick) > 30 * TICK_RATE && playing().all(|p| usize::from(p.card.holes) > r.hole)) {
                say = say.or(Some(WAIT_FOR_ME));
            }
            if putter.is_blocked(w) && w.tick >= self.horn.1 && self.chance(self.noisy * 0.5) {
                self.horn = (w.tick + 60, w.tick + 8 * TICK_RATE);
                say = say.or(Some(OUT_OF_MY_WAY));
            }
        }
        (self.speak(w, say), w.tick < self.horn.0 && w.foot.is_none())
    }

    /// Waves back at whoever is close, and sometimes claps when somebody has holed out. It takes
    /// a moment, as it does with people, and not all of them do it at once.
    fn nod(&mut self, room: &Room, you: u8, w: &World, states: &HashMap<u8, State>) -> Option<Emote> {
        let me = w.foot.as_ref().map_or(w.car.s, |f| f.s);
        let near = |id: u8, reach: f32| states.get(&id).is_some_and(|s| w.road.between((s.position() - w.base() * 100) as f32 / 100.0, me) < reach);
        let mut what = None;
        if self.waved.take().is_some_and(|from| near(from, 35.0)) && self.chance(0.75) {
            what = Some(WAVE);
        }
        if w.tick % 60 == you as u32 % 60 {
            for p in room.players.iter().filter(|p| p.playing && p.id != you) {
                let balls = if p.card.sunk { p.card.holes } else { u8::from(p.result.is_some_and(|r| r.holed)) };
                let was = self.holed.insert(p.id, balls);
                if was.is_some_and(|was| was < balls) && near(p.id, 60.0) && self.chance(0.35) {
                    what = Some(CLAP);
                }
            }
        }
        if let Some(what) = what.filter(|_| w.tick >= self.calm) {
            let wait = if self.chance(0.5) { TICK_RATE / 2 } else { TICK_RATE };
            self.nod = Some((w.tick + wait, what));
            self.calm = w.tick + 15 * TICK_RATE;
        }
        self.nod.take_if(|n| w.tick >= n.0).map(|n| n.1)
    }

    /// Mostly it keeps its thoughts to itself, and then for a while.
    fn speak(&mut self, w: &World, say: Option<u8>) -> Option<u8> {
        let say = say.filter(|s| w.tick >= self.quiet && self.last != Some(*s));
        if say.is_some() {
            self.last = say;
            let speaks = self.chance(self.chatty * 0.6);
            self.quiet = w.tick + if speaks { QUIET } else { QUIET / 3 };
            return say.filter(|_| speaks);
        }
        None
    }
}
