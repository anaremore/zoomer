//! Rooms and the rules for who may do what. No sockets and no clock: time
//! comes in as microseconds, so tests can play through hours in an instant.

use std::{collections::HashMap, sync::Arc};

use protocol::{
    BOOSTING, Body, CODE_ALPHABET, CODE_LENGTH, COLORS, CRASHED, Car, Enter, Finish, Greeting, HORN, Hello, Hit, Knock, MAX_PLAYERS, Mode,
    Notice, Phase, Player, Refusal, Room, SIREN, Score, Setup, State, ToServer, Token, clean_code,
    clean_name,
};
use sim::{COUNTDOWN_TICKS, COURSE_LENGTH, CarKind, TICK_RATE, Traffic};

use crate::{Config, outbox::Outbox};

/// Between pressing start and the countdown, so everyone hears about it first.
const LEAD: u64 = 1_000_000;
/// How long to wait for finishes sent just before the time limit.
const GRACE_TICKS: u32 = 2 * TICK_RATE;
/// How far ahead of the server's clock a player may be.
const EARLY_TICKS: u32 = TICK_RATE / 2;
/// Impossible positions in one match before the player is thrown out.
const MAX_STRIKES: u32 = 40;

// Limits in cm and cm/s, a little above what the game can do.
const SPARE_SPEED: i64 = 4_00;
const MAX_BALL_SPEED: i64 = 230_00;
const START_S: i64 = -180_00;

/// One player's place in a room. `connection` tells an old, half-dead
/// connection apart from the one that replaced it.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub code: String,
    pub player: u8,
    connection: u64,
}

struct Seat {
    id: u8,
    name: String,
    color: u8,
    car: CarKind,
    ready: bool,
    playing: bool,
    result: Option<Score>,
    token: Token,
    outbox: Arc<Outbox>,
    connection: u64,
    /// When the connection was lost.
    lost: Option<u64>,
    /// Left for good, but still shown until the match is over.
    gone: bool,
    last: State,
    strokes: u16,
    strikes: u32,
    knocks: u32,
}

struct Party {
    code: String,
    host: u8,
    setup: Setup,
    phase: Phase,
    seats: Vec<Seat>,
    matches: u32,
    /// The road of the current match, and what has been knocked off it.
    traffic: Option<Traffic>,
    knocks: Vec<Knock>,
    next_id: u8,
    /// Last time somebody did something.
    touched: u64,
}

pub struct Rooms {
    config: Config,
    rooms: HashMap<String, Party>,
    connections: u64,
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("the system provides random numbers");
    bytes
}

fn new_code() -> String {
    // The slight bias from `%` doesn't matter here.
    random::<CODE_LENGTH>()
        .iter()
        .map(|b| CODE_ALPHABET[*b as usize % CODE_ALPHABET.len()] as char)
        .collect()
}

impl Rooms {
    pub fn new(config: Config) -> Self {
        Self { config, rooms: HashMap::new(), connections: 0 }
    }

    /// Rooms and seated players.
    pub fn count(&self) -> (usize, usize) {
        (self.rooms.len(), self.rooms.values().map(|r| r.seats.len()).sum())
    }

    /// Seats a player and queues their welcome.
    pub fn enter(&mut self, now: u64, hello: Hello, outbox: Arc<Outbox>) -> Result<Key, Refusal> {
        self.connections += 1;
        let connection = self.connections;
        let car = CarKind::from_index(hello.car);
        let (code, player) = match hello.enter {
            Enter::Create => {
                if self.rooms.len() >= self.config.max_rooms {
                    return Err(Refusal::ServerFull);
                }
                let code = loop {
                    let code = new_code();
                    if !self.rooms.contains_key(&code) {
                        break code;
                    }
                };
                let seed = 1 + u16::from_le_bytes(random()) as u64 % 9999;
                let mut party = Party {
                    code: code.clone(),
                    host: 0,
                    setup: Setup { mode: Mode::Golf, seed, density: 1 },
                    phase: Phase::Lobby,
                    seats: Vec::new(),
                    matches: 0,
                    traffic: None,
                    knocks: Vec::new(),
                    next_id: 0,
                    touched: now,
                };
                let player = party.sit(&hello.name, car, outbox, connection);
                self.rooms.insert(code.clone(), party);
                (code, player)
            }
            Enter::Join(code) => {
                let code = clean_code(&code).ok_or(Refusal::NoSuchRoom)?;
                let party = self.rooms.get_mut(&code).ok_or(Refusal::NoSuchRoom)?;
                if party.seats.len() >= MAX_PLAYERS {
                    return Err(Refusal::RoomFull);
                }
                (code, party.sit(&hello.name, car, outbox, connection))
            }
            Enter::Resume { code, token } => {
                let party = self.rooms.get_mut(&code).ok_or(Refusal::Expired)?;
                let seat = party
                    .seats
                    .iter_mut()
                    .find(|s| !s.gone && s.token == token)
                    .ok_or(Refusal::Expired)?;
                seat.outbox = outbox;
                seat.connection = connection;
                seat.lost = None;
                (code, seat.id)
            }
        };
        let party = self.rooms.get_mut(&code).expect("found above");
        party.touched = now;
        let room = party.view();
        let seat = party.seat(player).expect("seated above");
        let outbox = seat.outbox.clone();
        outbox.greeting(Greeting::Welcome { you: player, token: seat.token, room });
        outbox.knocks(&party.knocks);
        party.announce();
        Ok(Key { code, player, connection })
    }

    /// An error means the connection must be closed.
    pub fn receive(&mut self, now: u64, key: &Key, message: ToServer) -> Result<(), Refusal> {
        let party = self.rooms.get_mut(&key.code).ok_or(Refusal::Expired)?;
        let config = &self.config;
        let is_host = party.host == key.player;
        let phase = party.phase;
        let seat = party
            .seats
            .iter_mut()
            .find(|s| s.id == key.player && s.connection == key.connection && !s.gone)
            .ok_or(Refusal::Expired)?;
        match message {
            ToServer::Ping(sent) => {
                seat.outbox.pong(sent, now);
                return Ok(());
            }
            ToServer::Ack(number) => {
                seat.outbox.confirm(number);
                return Ok(());
            }
            ToServer::State(state) => {
                if let Phase::Playing { start, .. } = phase {
                    return party.state(key.player, state, tick_at(start, now));
                }
                return Ok(());
            }
            ToServer::Hit(hit) => {
                if matches!(phase, Phase::Playing { .. }) {
                    party.hit(key.player, hit);
                }
                return Ok(());
            }
            ToServer::Knock(knock) => {
                if let Phase::Playing { start, .. } = phase {
                    party.knock(key.player, knock, tick_at(start, now));
                }
                return Ok(());
            }
            _ => party.touched = now,
        }
        let refused = match message {
            ToServer::Ready(ready) => {
                if phase == Phase::Lobby {
                    seat.ready = ready;
                }
                None
            }
            ToServer::Color(color) => {
                if phase != Phase::Lobby {
                    Some(Notice::NotNow)
                } else if color >= COLORS {
                    return Err(Refusal::Kicked);
                } else if party.seats.iter().any(|s| s.color == color && s.id != key.player) {
                    Some(Notice::ColorTaken)
                } else {
                    party.seat(key.player).expect("checked above").color = color;
                    None
                }
            }
            ToServer::Car(car) => {
                if !protocol::is_car(car) {
                    return Err(Refusal::Kicked);
                } else if seat.playing && matches!(phase, Phase::Playing { .. }) {
                    Some(Notice::NotNow)
                } else {
                    seat.car = CarKind::from_index(car);
                    None
                }
            }
            ToServer::Setup(setup) => {
                if !setup.is_valid() {
                    return Err(Refusal::Kicked);
                } else if !is_host {
                    Some(Notice::HostOnly)
                } else if phase != Phase::Lobby {
                    Some(Notice::NotNow)
                } else {
                    party.setup = setup;
                    None
                }
            }
            ToServer::Start => {
                if !is_host {
                    Some(Notice::HostOnly)
                } else if phase != Phase::Lobby {
                    Some(Notice::NotNow)
                } else {
                    party.start(now)
                }
            }
            ToServer::Rematch => {
                if !is_host {
                    Some(Notice::HostOnly)
                } else if phase != Phase::Results {
                    Some(Notice::NotNow)
                } else {
                    party.lobby();
                    None
                }
            }
            ToServer::Finish(finish) => {
                if let Phase::Playing { start, .. } = phase {
                    party.finish(key.player, finish, tick_at(start, now), config)?;
                }
                None
            }
            ToServer::Leave => {
                party.leave(key.player, now);
                None
            }
            // Handled above.
            ToServer::Ping(_)
            | ToServer::Ack(_)
            | ToServer::State(_)
            | ToServer::Hit(_)
            | ToServer::Knock(_) => None,
        };
        if let Some(notice) = refused {
            if let Some(seat) = party.seat(key.player) {
                seat.outbox.notice(notice);
            }
        } else {
            party.announce();
            self.drop_empty();
        }
        Ok(())
    }

    /// The connection ended. The seat is kept for a while.
    pub fn disconnected(&mut self, now: u64, key: &Key) {
        let Some(party) = self.rooms.get_mut(&key.code) else { return };
        let seat = party.seats.iter_mut().find(|s| s.id == key.player);
        if let Some(seat) = seat.filter(|s| s.connection == key.connection && !s.gone) {
            seat.lost = Some(now);
            party.announce();
        }
    }

    /// Runs everything that depends on time. Call a few times per second.
    pub fn tick(&mut self, now: u64) {
        let config = self.config.clone();
        for party in self.rooms.values_mut() {
            let expired: Vec<u8> = party
                .seats
                .iter()
                .filter(|s| s.lost.is_some_and(|t| now.saturating_sub(t) >= micros(config.reconnect)))
                .map(|s| s.id)
                .collect();
            for &id in &expired {
                party.leave(id, now);
            }
            let ended = party.check_time(now, &config);
            if !expired.is_empty() || ended {
                party.announce();
            }
            let idle = now.saturating_sub(party.touched) >= micros(config.idle);
            if idle && !matches!(party.phase, Phase::Playing { .. }) {
                for seat in party.seats.drain(..) {
                    seat.outbox.close(Refusal::Idle);
                }
            }
        }
        self.drop_empty();
    }

    fn drop_empty(&mut self) {
        self.rooms.retain(|_, party| party.seats.iter().any(|s| !s.gone));
    }

    pub fn close_all(&mut self) {
        for party in self.rooms.values() {
            for seat in &party.seats {
                seat.outbox.close(Refusal::ShuttingDown);
            }
        }
        self.rooms.clear();
    }
}

fn micros(d: std::time::Duration) -> u64 {
    d.as_micros() as u64
}

fn tick_at(start: u64, now: u64) -> u32 {
    (now.saturating_sub(start) as u128 * TICK_RATE as u128 / 1_000_000) as u32
}

impl Party {
    fn seat(&mut self, id: u8) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|s| s.id == id)
    }

    fn sit(&mut self, name: &str, car: CarKind, outbox: Arc<Outbox>, connection: u64) -> u8 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let color = (0..COLORS).find(|c| self.seats.iter().all(|s| s.color != *c)).unwrap_or(0);
        // Two people with the same name get numbers.
        let base = clean_name(name);
        let mut name = base.clone();
        let mut number = 2;
        while self.seats.iter().any(|s| s.name == name) {
            let short: String = base.chars().take(protocol::NAME_LENGTH - 2).collect();
            name = format!("{} {number}", short.trim_end());
            number += 1;
        }
        self.seats.push(Seat {
            id,
            name,
            color,
            car,
            ready: false,
            playing: false,
            result: None,
            token: random(),
            outbox,
            connection,
            lost: None,
            gone: false,
            last: State::default(),
            strokes: 0,
            strikes: 0,
            knocks: 0,
        });
        id
    }

    fn view(&self) -> Room {
        let players = self
            .seats
            .iter()
            .map(|s| Player {
                id: s.id,
                name: s.name.clone(),
                color: s.color,
                car: s.car.index(),
                ready: s.ready,
                connected: s.lost.is_none() && !s.gone,
                playing: s.playing,
                result: s.result,
            })
            .collect();
        Room {
            code: self.code.clone(),
            host: self.host,
            setup: self.setup,
            phase: self.phase,
            players,
        }
    }

    fn announce(&self) {
        let view = self.view();
        for seat in self.seats.iter().filter(|s| !s.gone && s.lost.is_none()) {
            seat.outbox.room(view.clone());
        }
    }

    fn start(&mut self, now: u64) -> Option<Notice> {
        let present = || self.seats.iter().filter(|s| s.lost.is_none());
        if present().count() < 2 {
            return Some(Notice::NeedPlayers);
        }
        if present().any(|s| !s.ready && s.id != self.host) {
            return Some(Notice::NotReady);
        }
        self.matches += 1;
        let spacing = protocol::SPACINGS[self.setup.density as usize];
        self.traffic = Some(Traffic::new(self.setup.seed, spacing));
        self.knocks.clear();
        self.phase = Phase::Playing { number: self.matches, start: now + LEAD, deadline: None };
        for seat in &mut self.seats {
            seat.playing = true;
            seat.result = None;
            seat.last = State {
                body: Body::Driving(Car { s: START_S as i32, ..Car::default() }),
                ..State::default()
            };
            seat.strokes = 0;
            seat.strikes = 0;
            seat.knocks = 0;
        }
        None
    }

    fn lobby(&mut self) {
        self.phase = Phase::Lobby;
        self.traffic = None;
        self.knocks.clear();
        self.seats.retain(|s| !s.gone);
        for seat in &mut self.seats {
            seat.ready = false;
            seat.playing = false;
            seat.result = None;
        }
    }

    fn leave(&mut self, id: u8, now: u64) {
        let playing = matches!(self.phase, Phase::Playing { .. });
        let Some(at) = self.seats.iter().position(|s| s.id == id) else { return };
        if (playing || self.phase == Phase::Results) && self.seats[at].playing {
            // Keep them on the scorecard.
            self.seats[at].gone = true;
            if let Phase::Playing { start, .. } = self.phase {
                self.seats[at].give_up(tick_at(start, now));
            }
        } else {
            self.seats.remove(at);
        }
        if self.host == id {
            // The connected player who has been here longest, or else anyone.
            let here = |s: &&Seat| !s.gone && s.lost.is_none();
            let next = self.seats.iter().find(here).or(self.seats.iter().find(|s| !s.gone));
            if let Some(next) = next {
                self.host = next.id;
            }
        }
        self.end_if_done();
    }

    fn knock(&mut self, id: u8, k: Knock, now: u32) {
        if self.knocks.iter().any(|old| old.vehicle == k.vehicle) {
            return;
        }
        let road = self.traffic.as_ref();
        let vehicle = road.and_then(|t| t.vehicles.get(k.vehicle as usize)).copied();
        let place = road.filter(|_| vehicle.is_some()).map(|t| {
            (t.position(k.vehicle as usize, k.tick as f32 / TICK_RATE as f32) * 100.0) as i64
        });
        let Some(seat) = self.seats.iter_mut().find(|s| s.id == id && s.playing) else { return };
        let steps = k.tick.abs_diff(seat.last.tick) as i64;
        let near = place.is_some_and(|s| {
            // Up to half a bus and half a truck between their middles.
            (s - seat.position()).abs() <= seat.top_speed() * steps / TICK_RATE as i64 + 25_00
        });
        let able = vehicle.is_some_and(|v| seat.car.spec().can_ram(v.kind));
        let on_time = (COUNTDOWN_TICKS..=now.saturating_add(EARLY_TICKS)).contains(&k.tick)
            && steps <= 20 * TICK_RATE as i64;
        let sane = k.x.unsigned_abs() <= 40_00
            && (0..=20_00).contains(&k.y)
            && (-10_00..=130_00).contains(&k.s);
        // A few at once, and then four per second of play.
        let allowed = 10 + 4 * now.saturating_sub(COUNTDOWN_TICKS) / TICK_RATE;
        if !(near && able && on_time && sane) || seat.knocks >= allowed {
            seat.strikes += 1;
            return;
        }
        seat.knocks += 1;
        self.knocks.push(k);
        for other in self.seats.iter().filter(|s| s.id != id && !s.gone && s.lost.is_none()) {
            other.outbox.knocks(&[k]);
        }
    }

    fn state(&mut self, id: u8, mut state: State, now: u32) -> Result<(), Refusal> {
        let mode = self.setup.mode;
        let Some(seat) = self.seat(id).filter(|s| s.playing) else { return Ok(()) };
        if !plausible(&seat.last, &state, now, mode, seat.top_speed()) {
            seat.strikes += 1;
            return if seat.strikes > MAX_STRIKES { Err(Refusal::Kicked) } else { Ok(()) };
        }
        let Body::Driving(car) = &mut state.body;
        car.flags &= BOOSTING | CRASHED | HORN | SIREN;
        if seat.car != CarKind::Police {
            car.flags &= !SIREN;
        }
        seat.last = state;
        seat.strokes = seat.strokes.max(state.strokes);
        for other in self.seats.iter().filter(|s| s.id != id && !s.gone && s.lost.is_none()) {
            other.outbox.state(id, state);
        }
        Ok(())
    }

    fn hit(&mut self, id: u8, hit: Hit) {
        let golf = self.setup.mode == Mode::Golf;
        let Some(seat) = self.seat(id).filter(|s| s.playing && s.result.is_none()) else { return };
        // The ball starts at the car's nose, so check it like a position.
        let steps = hit.tick.abs_diff(seat.last.tick) as i64;
        let from_car = (hit.ball.s as i64 - seat.position()).abs();
        let near = from_car <= seat.top_speed() * steps / TICK_RATE as i64 + 20_00;
        if !golf || !near || steps > 10 * TICK_RATE as i64 || !ball_in_bounds(&hit.ball) {
            seat.strikes += 1;
            return;
        }
        seat.strokes = seat.strokes.max(hit.strokes);
        for other in self.seats.iter().filter(|s| s.id != id && !s.gone && s.lost.is_none()) {
            other.outbox.hit(id, hit);
        }
    }

    fn finish(&mut self, id: u8, f: Finish, now: u32, config: &Config) -> Result<(), Refusal> {
        let mode = self.setup.mode;
        let Phase::Playing { number, start, deadline } = self.phase else { return Ok(()) };
        let Some(seat) = self.seat(id).filter(|s| s.playing && s.result.is_none()) else {
            return Ok(());
        };
        let finished_at = COUNTDOWN_TICKS.saturating_add(f.ticks);
        if deadline.is_some_and(|d| finished_at > d) {
            return Ok(());
        }
        // The last position we saw must be close enough to the end.
        let steps = finished_at.saturating_sub(seat.last.tick) as i64;
        let reach = |s: i64, speed: i64| {
            s + speed * steps / TICK_RATE as i64 + 20_00 >= COURSE_LENGTH as i64 * 100
        };
        let scored = match (mode, seat.last.ball) {
            (Mode::Race, _) => {
                f.strokes == 0 && f.style_strokes == 0 && reach(seat.position(), seat.top_speed())
            }
            (Mode::Golf, Some(ball)) => {
                f.strokes >= seat.strokes.max(1)
                    && f.style_strokes as u32 <= sim::MAX_STYLE_STROKES
                    && reach(ball.s as i64, MAX_BALL_SPEED)
            }
            (Mode::Golf, None) => false,
        };
        let on_time = finished_at <= now.saturating_add(EARLY_TICKS)
            && finished_at.saturating_add(EARLY_TICKS) >= seat.last.tick
            && f.ticks >= config.fastest.as_secs() as u32 * TICK_RATE;
        if !scored || !on_time {
            return Err(Refusal::Kicked);
        }
        seat.result = Some(Score { finish: f, holed: true });
        if deadline.is_none() {
            let limit = (micros(config.finish_limit) * TICK_RATE as u64 / 1_000_000) as u32;
            let deadline = Some(finished_at.saturating_add(limit));
            self.phase = Phase::Playing { number, start, deadline };
        }
        self.end_if_done();
        Ok(())
    }

    /// Everyone who played has a result.
    fn end_if_done(&mut self) {
        let playing = matches!(self.phase, Phase::Playing { .. });
        if playing && self.seats.iter().all(|s| !s.playing || s.result.is_some()) {
            self.phase = Phase::Results;
        }
    }

    /// Ends the match when time is up. Returns whether it did.
    fn check_time(&mut self, now: u64, config: &Config) -> bool {
        let Phase::Playing { start, deadline, .. } = self.phase else { return false };
        let tick = tick_at(start, now);
        let longest = (micros(config.match_limit) * TICK_RATE as u64 / 1_000_000) as u32;
        let end = deadline.unwrap_or(longest);
        if tick < end.saturating_add(GRACE_TICKS) {
            return false;
        }
        for seat in self.seats.iter_mut().filter(|s| s.playing) {
            seat.give_up(end);
        }
        self.end_if_done();
        true
    }
}

impl Seat {
    /// Along the road, in cm.
    fn position(&self) -> i64 {
        let Body::Driving(car) = self.last.body;
        car.s as i64
    }

    fn top_speed(&self) -> i64 {
        (self.car.spec().boost_top_speed * 100.0) as i64 + SPARE_SPEED
    }

    /// Out of time, or left: scored on what they had, but not holed.
    fn give_up(&mut self, tick: u32) {
        let ticks = tick.saturating_sub(COUNTDOWN_TICKS);
        let finish = Finish { ticks, strokes: self.strokes, style_strokes: 0 };
        self.result.get_or_insert(Score { finish, holed: false });
    }
}

fn ball_in_bounds(b: &protocol::Ball) -> bool {
    b.x.unsigned_abs() <= 10_00
        && (0..=200_00).contains(&b.y)
        && (-100_00..=3100_00).contains(&b.s)
        && [b.vx, b.vy, b.vs].iter().all(|v| (*v as i64).abs() <= MAX_BALL_SPEED)
}

/// Whether the game could have got from one position to the other.
fn plausible(last: &State, new: &State, now: u32, mode: Mode, top_speed: i64) -> bool {
    if new.tick <= last.tick || new.tick > now.saturating_add(EARLY_TICKS) {
        return false;
    }
    let steps = (new.tick - last.tick) as i64;
    let (Body::Driving(from), Body::Driving(to)) = (last.body, new.body);
    let moved = to.s as i64 - from.s as i64;
    let car = to.x.unsigned_abs() <= 10_00
        && (to.speed as i64) <= top_speed
        && to.yaw.unsigned_abs() <= 7000
        && to.s <= 3300_00
        // Driving past the ball near the hole takes the car back a little.
        && (-400_00..=top_speed * steps / TICK_RATE as i64 + 10_00).contains(&moved);
    let ball = match (mode, new.ball) {
        (Mode::Race, ball) => ball.is_none(),
        (Mode::Golf, None) => false,
        (Mode::Golf, Some(b)) => {
            let from = last.ball.map_or(0, |b| b.s) as i64;
            // A passed ball drops in up to 160 m ahead of the car.
            let reach = MAX_BALL_SPEED * steps / TICK_RATE as i64 + 250_00;
            ball_in_bounds(&b) && (b.s as i64 - from).abs() <= reach
        }
    };
    car && ball
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    const SECOND: u64 = 1_000_000;

    fn moved(mut state: State, change: fn(&mut Car)) -> State {
        let Body::Driving(car) = &mut state.body;
        change(car);
        state
    }

    struct Table {
        rooms: Rooms,
        now: u64,
        seats: Vec<(Key, Arc<Outbox>)>,
    }

    impl Table {
        /// A room with this many players, who are called P0, P1...
        fn new(players: usize) -> Self {
            let mut t = Self { rooms: Rooms::new(Config::default()), now: SECOND, seats: vec![] };
            for i in 0..players {
                let enter = match t.seats.first() {
                    None => Enter::Create,
                    Some((key, _)) => Enter::Join(key.code.to_lowercase()),
                };
                t.enter(&format!("P{i}"), enter).unwrap();
            }
            t
        }

        fn enter(&mut self, name: &str, enter: Enter) -> Result<usize, Refusal> {
            let outbox = Arc::new(Outbox::default());
            let hello = Hello { name: name.into(), car: 0, enter };
            let key = self.rooms.enter(self.now, hello, outbox.clone())?;
            self.seats.push((key, outbox));
            Ok(self.seats.len() - 1)
        }

        fn say(&mut self, who: usize, message: ToServer) -> Result<(), Refusal> {
            self.rooms.receive(self.now, &self.seats[who].0, message)
        }

        fn wait(&mut self, seconds: f64) {
            for _ in 0..(seconds * 4.0).ceil() as u32 {
                self.now += SECOND / 4;
                self.rooms.tick(self.now);
            }
        }

        fn room(&self) -> Room {
            self.rooms.rooms[&self.seats[0].0.code].view()
        }

        fn start(&mut self) {
            for i in 0..self.seats.len() {
                self.say(i, ToServer::Ready(true)).unwrap();
            }
            self.say(0, ToServer::Start).unwrap();
            assert!(matches!(self.room().phase, Phase::Playing { .. }));
        }

        fn setup(&mut self, mode: Mode) {
            self.say(0, ToServer::Setup(Setup { mode, seed: 3, density: 2 })).unwrap();
        }

        /// Moves a player down the road at a believable speed, `seconds` long.
        fn drive(&mut self, who: usize, seconds: u32) -> Result<(), Refusal> {
            let race = self.room().setup.mode == Mode::Race;
            for _ in 0..seconds {
                self.now += SECOND;
                self.rooms.tick(self.now);
                let Phase::Playing { start, .. } = self.room().phase else { return Ok(()) };
                let last = self.last(who);
                let tick = tick_at(start, self.now);
                let ds = 60_00 * (tick - last.tick) as i32 / TICK_RATE as i32;
                let Body::Driving(car) = last.body;
                let s = (car.s + ds).min(2995_00);
                let ball = protocol::Ball { y: 80, s: (s + 50_00).min(2990_00), ..Default::default() };
                let state =
                    State {
                        tick,
                        ball: (!race).then_some(ball),
                        body: Body::Driving(Car { s, speed: 60_00, ..car }),
                        ..last
                    };
                self.say(who, ToServer::State(state))?;
            }
            Ok(())
        }

        fn last(&self, who: usize) -> State {
            let key = &self.seats[who].0;
            let party = &self.rooms.rooms[&key.code];
            party.seats.iter().find(|s| s.id == key.player).unwrap().last
        }

        /// Reports a finish `late` seconds after the player's last position.
        fn finish(&mut self, who: usize, strokes: u16) -> Result<(), Refusal> {
            let ticks = self.last(who).tick - COUNTDOWN_TICKS + 24;
            self.say(who, ToServer::Finish(Finish { ticks, strokes, style_strokes: 0 }))
        }

        fn notice(&self, who: usize) -> Option<Notice> {
            let mut found = None;
            while let crate::outbox::Next::Send(bytes) = self.seats[who].1.next(Instant::now()) {
                if let Ok(protocol::ToClient::Notice(n)) = protocol::decode_to_client(&bytes) {
                    found = Some(n);
                }
            }
            found
        }
    }

    #[test]
    fn rooms_seat_four_with_unique_colors_and_names() {
        let mut t = Table::new(4);
        let room = t.room();
        let mut colors: Vec<u8> = room.players.iter().map(|p| p.color).collect();
        colors.sort();
        assert_eq!(colors, [0, 1, 2, 3]);
        let code = room.code.clone();
        assert_eq!(t.enter("P5", Enter::Join(code.clone())), Err(Refusal::RoomFull));
        assert_eq!(t.enter("P5", Enter::Join("AAAAA".into())), Err(Refusal::NoSuchRoom));
        t.say(1, ToServer::Color(0)).unwrap();
        assert_eq!(t.notice(1), Some(Notice::ColorTaken));
        assert_eq!(t.say(1, ToServer::Color(200)), Err(Refusal::Kicked));

        t.say(3, ToServer::Leave).unwrap();
        t.enter("P0", Enter::Join(code)).unwrap();
        let room = t.room();
        assert_eq!(room.players.last().unwrap().name, "P0 2");
        assert_eq!(room.players.last().unwrap().color, 3);
    }

    #[test]
    fn only_the_host_controls_the_match() {
        let mut t = Table::new(2);
        let before = t.room().setup;
        for m in [
            ToServer::Setup(Setup { mode: Mode::Race, seed: 9, density: 0 }),
            ToServer::Start,
            ToServer::Rematch,
        ] {
            t.say(1, m).unwrap();
            assert_eq!(t.notice(1), Some(Notice::HostOnly));
        }
        assert_eq!((t.room().setup, t.room().phase), (before, Phase::Lobby));
        t.say(0, ToServer::Start).unwrap();
        assert_eq!(t.notice(0), Some(Notice::NotReady));
        t.setup(Mode::Race);
        assert_eq!(t.room().setup.mode, Mode::Race);
        let bad = Setup { mode: Mode::Golf, seed: 1, density: 3 };
        assert_eq!(t.say(0, ToServer::Setup(bad)), Err(Refusal::Kicked));

        let mut alone = Table::new(1);
        alone.say(0, ToServer::Start).unwrap();
        assert_eq!(alone.notice(0), Some(Notice::NeedPlayers));
    }

    #[test]
    fn others_get_sixty_seconds_after_the_first_finish() {
        let mut t = Table::new(3);
        t.start();
        t.drive(0, 55).unwrap();
        t.finish(0, 6).unwrap();
        let Phase::Playing { deadline: Some(deadline), .. } = t.room().phase else { panic!() };
        let first = t.room().players[0].result.unwrap();
        assert_eq!(deadline, COUNTDOWN_TICKS + first.finish.ticks + 60 * TICK_RATE);
        t.drive(1, 55).unwrap();
        t.finish(1, 4).unwrap();
        assert!(matches!(t.room().phase, Phase::Playing { .. }));
        t.wait(8.0);
        assert_eq!(t.room().phase, Phase::Results);
        let results: Vec<Score> = t.room().players.iter().map(|p| p.result.unwrap()).collect();
        assert_eq!(results.iter().map(|r| r.holed).collect::<Vec<_>>(), [true, true, false]);
        assert_eq!(results[2].finish.ticks, deadline - COUNTDOWN_TICKS);
        // Too late to change it.
        t.finish(1, 1).unwrap();
        assert_eq!(t.room().players[1].result.unwrap(), results[1]);

        t.say(0, ToServer::Rematch).unwrap();
        assert_eq!(t.room().phase, Phase::Lobby);
        assert!(t.room().players.iter().all(|p| p.result.is_none() && !p.ready));
        t.start();
        assert!(matches!(t.room().phase, Phase::Playing { number: 2, deadline: None, .. }));
    }

    #[test]
    fn races_go_by_race_time_not_by_who_reports_first() {
        let mut t = Table::new(2);
        t.setup(Mode::Race);
        t.start();
        t.drive(0, 57).unwrap();
        let mut early = t.last(0);
        // Player 1 crossed first, but the message arrives last.
        early.tick -= 240;
        t.say(1, ToServer::State(moved(State { tick: 1000, ..early }, |c| c.s = 100_00))).unwrap();
        t.say(1, ToServer::State(early)).unwrap();
        t.finish(0, 0).unwrap();
        t.finish(1, 0).unwrap();
        let room = t.room();
        assert_eq!(room.phase, Phase::Results);
        let time = |i: usize| room.players[i].result.unwrap().total();
        assert!(time(1) < time(0));
        assert!(room.players.iter().all(|p| p.result.unwrap().finish.strokes == 0));

        // Strokes make no sense in a race.
        let mut t = Table::new(2);
        t.setup(Mode::Race);
        t.start();
        t.drive(0, 57).unwrap();
        assert_eq!(t.finish(0, 3), Err(Refusal::Kicked));
    }

    #[test]
    fn impossible_play_is_refused() {
        let mut t = Table::new(2);
        t.start();
        t.drive(0, 10).unwrap();
        let good = t.last(0);
        let next = |change: fn(&mut State)| {
            let mut s = State { tick: good.tick + 10, ..good };
            change(&mut s);
            s
        };
        let car = |change: fn(&mut Car)| moved(next(|_| ()), change);
        t.now += SECOND;
        for bad in [
            car(|c| c.s += 100_00),
            car(|c| c.s -= 500_00),
            car(|c| c.speed = 200_00),
            car(|c| c.x = 50_00),
            next(|s| s.tick = 0),
            next(|s| s.tick = u32::MAX),
            next(|s| s.ball = None),
            next(|s| s.ball.as_mut().unwrap().s += 900_00),
            next(|s| s.ball.as_mut().unwrap().vs = i16::MAX),
            next(|s| s.ball.as_mut().unwrap().y = -500),
        ] {
            t.say(0, ToServer::State(bad)).unwrap();
            assert_eq!(t.last(0), good, "{bad:?}");
        }
        t.say(0, ToServer::State(car(|c| c.s += 2_00))).unwrap();
        assert_ne!(t.last(0), good);
        // Finishing from the middle of the course.
        assert_eq!(t.finish(0, 3), Err(Refusal::Kicked));
        // Cheating on and on ends the connection.
        let bad = car(|c| c.s += 1000_00);
        assert!((0..100).any(|_| t.say(0, ToServer::State(bad)) == Err(Refusal::Kicked)));
    }

    #[test]
    fn cars_are_chosen_between_matches_and_set_the_speed_limit() {
        let mut t = Table::new(2);
        let cart = CarKind::GolfCart;
        t.say(1, ToServer::Car(cart.index())).unwrap();
        t.say(0, ToServer::Car(cart.index())).unwrap();
        assert!(t.room().players.iter().all(|p| p.car == cart.index()), "sharing is fine");
        t.say(0, ToServer::Car(CarKind::Muscle.index())).unwrap();
        assert_eq!(t.say(1, ToServer::Car(77)), Err(Refusal::Kicked));
        t.start();
        t.say(1, ToServer::Car(0)).unwrap();
        assert_eq!(t.notice(1), Some(Notice::NotNow));
        assert_eq!(t.room().players[1].car, cart.index());
        // 95 m/s is fine for the muscle car, but not for a golf cart.
        for who in [0, 1] {
            t.drive(who, 5).unwrap();
            let before = t.last(who);
            let fast = moved(State { tick: before.tick + 1, ..before }, |c| c.speed = 95_00);
            t.say(who, ToServer::State(fast)).unwrap();
            assert_eq!(t.last(who) == fast, who == 0);
        }
        // Unknown cars on the way in become the default.
        let hello = Hello { name: "X".into(), car: 200, enter: Enter::Create };
        let key = t.rooms.enter(t.now, hello, Arc::default()).unwrap();
        assert_eq!(t.rooms.rooms[&key.code].seats[0].car, CarKind::default());
    }

    #[test]
    fn knocks_need_a_heavy_car_near_the_vehicle() {
        let mut t = Table::new(3);
        t.say(0, ToServer::Car(CarKind::Bus.index())).unwrap();
        t.start();
        t.drive(0, 20).unwrap();
        t.drive(1, 1).unwrap();
        let last = t.last(0);
        let road = Traffic::new(t.room().setup.seed, protocol::SPACINGS[t.room().setup.density as usize]);
        let place = |i: usize| road.position(i, last.tick as f32 / TICK_RATE as f32);
        let Body::Driving(bus) = last.body;
        let near = |i: &usize| (place(*i) - bus.position().s).abs();
        let mut light: Vec<usize> =
            (0..road.vehicles.len()).filter(|&i| road.vehicles[i].kind != sim::Kind::Truck).collect();
        light.sort_by(|a, b| near(a).total_cmp(&near(b)));
        let truck = (0..road.vehicles.len())
            .filter(|&i| road.vehicles[i].kind == sim::Kind::Truck)
            .min_by(|a, b| near(a).total_cmp(&near(b)))
            .unwrap();
        // Time passes, so the car may have got to any of these.
        t.now += SECOND * 5;
        let tick = last.tick + TICK_RATE * 4;
        let good = Knock { vehicle: light[0] as u16, tick, x: 1500, y: 700, s: 6000 };
        let count = |t: &Table| t.rooms.rooms[&t.seats[0].0.code].knocks.len();
        for bad in [
            Knock { vehicle: 9999, ..good },
            Knock { vehicle: truck as u16, ..good },
            Knock { vehicle: *light.last().unwrap() as u16, ..good },
            Knock { x: i16::MAX, ..good },
            Knock { y: -5, ..good },
            Knock { tick: tick + 100 * TICK_RATE, ..good },
            Knock { tick: 0, ..good },
        ] {
            t.say(0, ToServer::Knock(bad)).unwrap();
            assert_eq!(count(&t), 0, "{bad:?}");
        }
        t.say(1, ToServer::Knock(good)).unwrap();
        assert_eq!(count(&t), 0, "a coupe can't");
        t.say(0, ToServer::Knock(good)).unwrap();
        t.say(0, ToServer::Knock(Knock { x: -100, ..good })).unwrap();
        assert_eq!(count(&t), 1, "only the first counts");
        let heard = |outbox: &Outbox| {
            let mut all = Vec::new();
            while let crate::outbox::Next::Send(bytes) = outbox.next(Instant::now()) {
                if let Ok(protocol::ToClient::Knocks(k)) = protocol::decode_to_client(&bytes) {
                    all.extend(k);
                }
            }
            all
        };
        assert_eq!(heard(&t.seats[1].1), [good]);
        assert_eq!(heard(&t.seats[0].1), [], "not back to the sender");
        // Late joiners and returning players get the whole list.
        let late = t.enter("Late", Enter::Join(t.room().code)).unwrap();
        assert_eq!(heard(&t.seats[late].1), [good]);
        // No more than a person could manage.
        for &i in &light[1..] {
            t.say(0, ToServer::Knock(Knock { vehicle: i as u16, ..good })).unwrap();
        }
        assert!(count(&t) <= 10 + 4 * 26, "{}", count(&t));
    }

    #[test]
    fn lost_players_can_return_for_fifteen_seconds() {
        let mut t = Table::new(3);
        t.start();
        let Greeting::Welcome { token, .. } = welcome(&t.seats[1].1) else { panic!() };
        let key = t.seats[1].0.clone();
        t.rooms.disconnected(t.now, &key);
        assert!(!t.room().players[1].connected);
        t.wait(14.0);
        let resume = Enter::Resume { code: key.code.clone(), token };
        let wrong = Enter::Resume { code: key.code.clone(), token: [0; 16] };
        assert_eq!(t.enter("", wrong), Err(Refusal::Expired));
        let back = t.enter("", resume.clone()).unwrap();
        assert_eq!(t.seats[back].0.player, key.player);
        assert!(t.room().players[1].connected && t.room().players[1].name == "P1");
        // The old connection can no longer speak or drop the seat.
        assert_eq!(t.say(1, ToServer::Leave), Err(Refusal::Expired));
        t.rooms.disconnected(t.now, &key);
        assert!(t.room().players[1].connected);

        let new_key = t.seats[back].0.clone();
        t.rooms.disconnected(t.now, &new_key);
        t.wait(16.0);
        assert_eq!(t.enter("", resume), Err(Refusal::Expired));
        assert!(!t.room().players[1].result.unwrap().holed, "still on the scorecard");
    }

    fn welcome(outbox: &Outbox) -> Greeting {
        let crate::outbox::Next::Send(bytes) = outbox.next(Instant::now()) else { panic!() };
        protocol::decode_greeting(&bytes).unwrap()
    }

    #[test]
    fn the_host_role_moves_on() {
        let mut t = Table::new(3);
        // A dropped host keeps the role while they may still return.
        let host = t.seats[0].0.clone();
        t.rooms.disconnected(t.now, &host);
        t.wait(5.0);
        assert_eq!(t.room().host, 0);
        t.wait(11.0);
        let party = &t.rooms.rooms[&host.code];
        assert_eq!((party.host, party.seats.len()), (1, 2));
        t.say(1, ToServer::Leave).unwrap();
        assert_eq!(t.rooms.rooms[&host.code].host, 2);
        t.say(2, ToServer::Leave).unwrap();
        assert_eq!(t.rooms.count(), (0, 0));
    }

    #[test]
    fn late_joiners_wait_and_do_not_hold_up_the_match() {
        let mut t = Table::new(2);
        t.start();
        let late = t.enter("Late", Enter::Join(t.room().code)).unwrap();
        assert!(!t.room().players[2].playing);
        t.say(late, ToServer::State(State { tick: 5, ..State::default() })).unwrap();
        let finish = Finish { ticks: 9000, strokes: 1, style_strokes: 0 };
        t.say(late, ToServer::Finish(finish)).unwrap();
        assert_eq!(t.room().players[2].result, None);
        t.say(0, ToServer::Leave).unwrap();
        t.say(1, ToServer::Leave).unwrap();
        let party = &t.rooms.rooms[&t.seats[0].0.code];
        assert_eq!((party.phase, party.host), (Phase::Results, 2));
        t.say(late, ToServer::Rematch).unwrap();
        assert_eq!(t.rooms.count(), (1, 1));
    }

    #[test]
    fn unused_rooms_disappear() {
        let mut t = Table::new(2);
        t.wait(29.0 * 60.0);
        t.say(0, ToServer::Ready(true)).unwrap();
        t.wait(29.0 * 60.0);
        assert_eq!(t.rooms.count(), (1, 2));
        t.wait(2.0 * 60.0);
        assert_eq!(t.rooms.count(), (0, 0));

        let mut t = Table::new(2);
        t.start();
        for i in 0..2 {
            let key = t.seats[i].0.clone();
            t.rooms.disconnected(t.now, &key);
        }
        t.wait(16.0);
        assert_eq!(t.rooms.count(), (0, 0));
        // Nobody ever finishes.
        let mut t = Table::new(2);
        t.start();
        t.wait(Duration::from_secs(605).as_secs_f64());
        assert_eq!(t.room().phase, Phase::Results);
    }
}
