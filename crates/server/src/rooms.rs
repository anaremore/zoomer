//! Rooms and the rules for who may do what. No sockets and no clock: time
//! comes in as microseconds, so tests can play through hours in an instant.

use std::{collections::HashMap, sync::Arc};

use protocol::{
    Act, BOOSTING, Body, CODE_ALPHABET, CODE_LENGTH, COLORS, CRASHED, Car, Enter, Finish, Greeting, HORN,
    Hello, Hit, Look, MAX_PLAYERS, Mode, Notice, Phase, Play, Player, Refusal, Report, Room, SIREN, Score,
    Setup, State, ToServer, Token, clean_code, clean_name,
};
use sim::{COURSE_LENGTH, CarKind, GO_TICK, TICK_RATE};

use crate::{
    Config,
    outbox::Outbox,
    traffic::{News, Traffic},
};

/// Between pressing start and the introduction, so everyone hears about it first.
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
/// Sent flying, or thrown out of the fastest car.
const MAX_FOOT_SPEED: i64 = 45_00;
const MAX_CAR_SPEED: i64 = 110_00;
/// Hits on others' balls older than this are ignored.
const TOO_LATE: u32 = 3 * TICK_RATE;
/// Traffic no longer watches out for players we haven't heard from for this long.
const SILENT: u32 = 2 * TICK_RATE;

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
    look: Look,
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
    /// Their ball, as far as we know, and who hit it last if not the owner.
    ball: Report,
    hit_by: Option<u8>,
    strikes: u32,
    /// The last of their shoves and hits that we have dealt with.
    heard: u16,
    /// Their place on the grid, by which traffic knows them.
    slot: u8,
    /// The vehicle they drive or drove last, and what it drives like.
    ride: u16,
    driving: CarKind,
    /// The one they are trying to get into.
    wants: Option<u16>,
    /// How far they are ahead of what legs can do, in cm.
    lead: i64,
}

struct Party {
    code: String,
    host: u8,
    setup: Setup,
    phase: Phase,
    seats: Vec<Seat>,
    matches: u32,
    /// Of the current match.
    traffic: Option<Traffic>,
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
                    setup: Setup { mode: Mode::Golf, road: 0, seed, density: 1 },
                    phase: Phase::Lobby,
                    seats: Vec::new(),
                    matches: 0,
                    traffic: None,
                    next_id: 0,
                    touched: now,
                };
                let player = party.sit(&hello.name, car, hello.look, outbox, connection);
                self.rooms.insert(code.clone(), party);
                (code, player)
            }
            Enter::Join(code) => {
                let code = clean_code(&code).ok_or(Refusal::NoSuchRoom)?;
                let party = self.rooms.get_mut(&code).ok_or(Refusal::NoSuchRoom)?;
                if party.seats.len() >= MAX_PLAYERS {
                    return Err(Refusal::RoomFull);
                }
                (code, party.sit(&hello.name, car, hello.look, outbox, connection))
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
        party.catch_up(player);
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
            ToServer::Play(play) => {
                seat.outbox.confirm(play.seen);
                return party.play(key.player, play, now);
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
            ToServer::Look(look) => {
                seat.look = look;
                None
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
            | ToServer::Play(_) => None,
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

    /// Runs everything that depends on time. Call many times per second.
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
            party.drive_traffic(now);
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

    fn sit(&mut self, name: &str, car: CarKind, look: Look, outbox: Arc<Outbox>, connection: u64) -> u8 {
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
            look,
            ready: false,
            playing: false,
            result: None,
            token: random(),
            outbox,
            connection,
            lost: None,
            gone: false,
            last: State::default(),
            ball: Report::default(),
            hit_by: None,
            strikes: 0,
            heard: 0,
            slot: 0,
            ride: 0,
            driving: car,
            wants: None,
            lead: 0,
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
                look: s.look.clone(),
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
        let mut traffic = Traffic::new(&self.setup);
        self.phase = Phase::Playing { number: self.matches, start: now + LEAD, deadline: None };
        for (slot, seat) in self.seats.iter_mut().enumerate() {
            seat.playing = true;
            seat.result = None;
            let car = sim::World::new(0, 1000.0).with_car(seat.car).with_slot(slot).car;
            if slot < sim::PLAYERS {
                traffic = traffic.with_player(slot, seat.car, seat.color as u32);
                (seat.slot, seat.ride) = (slot as u8, traffic.own(slot));
            }
            (seat.driving, seat.wants, seat.lead) = (seat.car, None, 0);
            seat.last = State {
                tick: 0,
                ride: seat.ride,
                damage: 0,
                body: Body::Driving(Car::of(&car, 0.0, 0.0)),
            };
            let ball = protocol::Ball::of(&sim::Ball::resting_at(sim::TEE_X, 0.0));
            seat.ball = Report { ball, ..Report::default() };
            seat.hit_by = None;
            seat.strikes = 0;
        }
        self.traffic = Some(traffic);
        None
    }

    fn lobby(&mut self) {
        self.phase = Phase::Lobby;
        self.traffic = None;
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

    /// Everyone in the match who is there to hear about it.
    fn players(&self) -> impl Iterator<Item = &Seat> {
        self.seats.iter().filter(|s| s.playing && !s.gone && s.lost.is_none())
    }

    fn tell(&self, news: &[News]) {
        self.players().for_each(|s| s.outbox.moves(news));
    }

    /// Everything a player missed while they were away.
    fn catch_up(&mut self, id: u8) {
        let Some(seat) = self.seats.iter().find(|s| s.id == id && s.playing) else { return };
        let Some(traffic) = &self.traffic else { return };
        seat.outbox.moves(&traffic.all());
        for other in self.seats.iter().filter(|s| s.playing && s.result.is_none()) {
            if self.setup.mode == Mode::Golf {
                seat.outbox.ball(other.id, other.ball);
            }
            if other.id != id {
                seat.outbox.state(other.id, other.last);
            }
        }
        seat.outbox.heard(seat.heard);
    }

    fn drive_traffic(&mut self, now: u64) {
        let Phase::Playing { start, .. } = self.phase else {
            self.traffic = None;
            return;
        };
        let Some(mut traffic) = self.traffic.take() else { return };
        let tick = tick_at(start, now);
        let cars = self.seats.iter().filter_map(|s| s.obstacle(traffic.road(), tick)).collect();
        self.tell(&traffic.advance(tick, cars));
        self.traffic = Some(traffic);
    }

    fn play(&mut self, id: u8, play: Play, now: u64) -> Result<(), Refusal> {
        let Phase::Playing { start, .. } = self.phase else { return Ok(()) };
        let tick = tick_at(start, now);
        let Some(seat) = self.seat(id).filter(|s| s.playing) else { return Ok(()) };
        let mut heard = seat.heard;
        let fresh = |mark: u16| (mark.wrapping_sub(seat.heard) as i16) > 0;
        let shoves: Vec<_> = play.shoves.iter().filter(|s| fresh(s.mark)).collect();
        let hits: Vec<_> = play.hits.iter().filter(|h| fresh(h.mark)).collect();
        if let Some(state) = play.state {
            self.state(id, state, tick)?;
        }
        if let Some(ball) = play.ball {
            self.ball(id, ball, tick)?;
        }
        if shoves.is_empty() && hits.is_empty() {
            return Ok(());
        }
        let mut later = |mark: u16| {
            if (mark.wrapping_sub(heard) as i16) > 0 {
                heard = mark;
            }
        };
        self.drive_traffic(now);
        for shove in shoves {
            later(shove.mark);
            self.shove(id, shove);
        }
        for hit in hits {
            later(hit.mark);
            self.hit(id, hit, tick);
        }
        if let Some(seat) = self.seat(id) {
            seat.heard = heard;
            seat.outbox.heard(heard);
        }
        Ok(())
    }

    fn shove(&mut self, id: u8, shove: &protocol::Shove) {
        let Some(seat) = self.seats.iter().find(|s| s.id == id) else { return };
        let Some(traffic) = &mut self.traffic else { return };
        let able = seat.result.is_none() && seat.sits() && seat.near(shove.loose.s, shove.tick);
        // A vehicle far from the car is pushed by nobody, so only say how it is.
        let far = protocol::Shove { tick: 0, ..*shove };
        let (taken, news) = traffic.shove(if able { shove } else { &far });
        let Some(news) = news else { return };
        if taken {
            self.tell(&[news]);
        } else {
            seat.outbox.moves(&[news]);
        }
    }

    fn state(&mut self, id: u8, mut state: State, now: u32) -> Result<(), Refusal> {
        let Some(seat) = self.seat(id) else { return Ok(()) };
        if !seat.believes(&state, now) || !self.changes_places(id, &mut state) {
            let seat = self.seat(id).expect("found above");
            return seat.strike();
        }
        let seat = self.seat(id).expect("found above");
        if let Body::Driving(car) = &mut state.body {
            car.flags &= BOOSTING | CRASHED | HORN | SIREN;
            if seat.driving != CarKind::Police {
                car.flags &= !SIREN;
            }
        }
        seat.last = state;
        self.players().filter(|s| s.id != id).for_each(|s| s.outbox.state(id, state));
        Ok(())
    }

    /// Works out what a player's getting out, wanting in and driving off means for the
    /// vehicle. False if they can't have done that.
    fn changes_places(&mut self, id: u8, state: &mut State) -> bool {
        let Some(seat) = self.seats.iter_mut().find(|s| s.id == id) else { return false };
        let Some(traffic) = &mut self.traffic else { return true };
        let mut news = None;
        let mut only = None;
        match (seat.sits(), state.body) {
            (true, Body::Driving(_)) if state.ride != seat.ride => return false,
            (true, Body::Driving(_)) => {}
            (false, Body::Driving(_)) => {
                // Only in what we let them have, and nobody can take that from them.
                let kind = traffic.kind(state.ride);
                let Some(kind) = kind.filter(|_| traffic.keeper(state.ride) == Some(seat.slot)) else {
                    return false;
                };
                (seat.ride, seat.driving, seat.wants, seat.lead) = (state.ride, kind, None, 0);
                news = Some(traffic.drive_off(state.ride));
            }
            (sat, Body::OnFoot(foot)) => {
                state.ride = seat.ride;
                if sat {
                    if let Some(body) = seat.body(traffic.road(), state.tick) {
                        news = traffic.abandon(seat.ride, body, state.damage);
                    }
                } else if state.damage != seat.last.damage && seat.beside(traffic, foot) {
                    traffic.mend(seat.ride, state.damage);
                } else {
                    state.damage = seat.last.damage;
                }
                let wants = if let Act::Entering(vehicle) = foot.act { Some(vehicle) } else { None };
                if let Some(old) = seat.wants.filter(|_| seat.wants != wants) {
                    traffic.let_be(old, seat.slot);
                }
                let asked = seat.wants == wants;
                seat.wants = wants;
                if let Some(vehicle) = wants.filter(|v| traffic.keeper(*v) != Some(seat.slot)) {
                    let (got, now) = traffic.grab(vehicle, seat.slot, &foot.walker());
                    if got {
                        news = now;
                    } else if !asked {
                        only = now;
                    }
                }
            }
        }
        if let Some(now) = only {
            seat.outbox.moves(&[now]);
        }
        if let Some(news) = news {
            self.tell(&[news]);
        }
        true
    }

    /// A player says where their own ball is.
    fn ball(&mut self, id: u8, report: Report, now: u32) -> Result<(), Refusal> {
        let golf = self.setup.mode == Mode::Golf;
        let Some(seat) = self.seat(id).filter(|s| s.result.is_none()) else { return Ok(()) };
        // They haven't heard yet that somebody hit it, or are a moment behind that.
        let old = report.number != seat.ball.number || report.tick <= seat.ball.tick;
        if golf && old {
            return Ok(());
        }
        let steps = (report.tick - seat.ball.tick.min(report.tick)) as i64;
        let moved = (report.ball.s as i64 - seat.ball.ball.s as i64).abs();
        if !golf
            || report.tick > now.saturating_add(EARLY_TICKS)
            || report.strokes < seat.ball.strokes
            || !ball_in_bounds(&report.ball)
            || moved > MAX_BALL_SPEED * steps / TICK_RATE as i64 + 20_00
        {
            return seat.strike();
        }
        if report.strokes > seat.ball.strokes {
            seat.hit_by = None;
        }
        seat.ball = report;
        self.players().filter(|s| s.id != id).for_each(|s| s.outbox.ball(id, report));
        Ok(())
    }

    /// Somebody hit another player's ball. Whoever got to it first counts: a hit
    /// on a ball that had already been sent elsewhere is undone.
    fn hit(&mut self, id: u8, hit: &Hit, now: u32) {
        let golf = self.setup.mode == Mode::Golf;
        let (ball, tick) = (&hit.report.ball, hit.report.tick);
        let on_time = tick <= now.saturating_add(EARLY_TICKS) && tick + TOO_LATE >= now && tick >= GO_TICK;
        let able = self.seats.iter().any(|s| {
            s.id == id && s.result.is_none() && s.sits() && s.near(ball.s, tick)
        });
        let Some(owner) = self.seat(hit.owner).filter(|s| s.playing && s.result.is_none()) else {
            return;
        };
        let known = hit.report.strokes == owner.ball.strokes
            && (hit.report.number == owner.ball.number || owner.hit_by == Some(id));
        let fair = golf && id != hit.owner && !owner.ball.ball.teed && !ball.teed;
        if !(able && on_time && known && fair && ball_in_bounds(ball)) {
            let truth = owner.ball;
            if let Some(seat) = self.seat(id) {
                seat.outbox.ball(hit.owner, truth);
            }
            return;
        }
        let number = owner.ball.number.wrapping_add(1);
        owner.ball = Report { tick, number, strokes: owner.ball.strokes, ball: *ball };
        owner.hit_by = Some(id);
        let report = owner.ball;
        self.players().for_each(|s| s.outbox.ball(hit.owner, report));
    }

    fn finish(&mut self, id: u8, f: Finish, now: u32, config: &Config) -> Result<(), Refusal> {
        let mode = self.setup.mode;
        let Phase::Playing { number, start, deadline } = self.phase else { return Ok(()) };
        let Some(seat) = self.seat(id).filter(|s| s.playing && s.result.is_none()) else {
            return Ok(());
        };
        let finished_at = GO_TICK.saturating_add(f.ticks);
        if deadline.is_some_and(|d| finished_at > d) {
            return Ok(());
        }
        // The last position we saw must be close enough to the end.
        let reach = |s: i32, tick: u32, speed: i64| {
            let steps = finished_at.saturating_sub(tick) as i64;
            s as i64 + speed * steps / TICK_RATE as i64 + 20_00 >= COURSE_LENGTH as i64 * 100
        };
        // Someone else may have hit the ball in, or hit it just as it dropped.
        let (ball, helped) = (seat.ball, seat.ball.number > 0);
        let scored = match mode {
            Mode::Race => {
                f.strokes == 0
                    && f.style_strokes == 0
                    && reach(seat.position() as i32, seat.last.tick, seat.top_speed())
            }
            Mode::Golf => {
                f.strokes >= ball.strokes.max(u16::from(!helped))
                    && f.style_strokes as u32 <= sim::MAX_STYLE_STROKES
                    && (helped || reach(ball.ball.s, ball.tick, MAX_BALL_SPEED))
            }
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
        let longest = GO_TICK + (micros(config.match_limit) * TICK_RATE as u64 / 1_000_000) as u32;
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
        self.last.position() as i64
    }

    fn sits(&self) -> bool {
        matches!(self.last.body, Body::Driving(_))
    }

    /// On foot next to their own last car, which nobody else is getting into.
    fn beside(&self, traffic: &Traffic, foot: protocol::Foot) -> bool {
        traffic.gap(self.ride, &foot.walker()).is_some_and(|gap| gap < 2.0 * sim::REACH)
            && traffic.keeper(self.ride).is_none()
    }

    /// Whether the game could have got them from their last position to this one.
    fn believes(&mut self, new: &State, now: u32) -> bool {
        let Body::OnFoot(to) = new.body else {
            // What they get into may be faster than what they had.
            let top = if self.sits() { self.top_speed() } else { MAX_CAR_SPEED };
            return plausible(&self.last, new, now, top);
        };
        let before = match self.last.body {
            Body::Driving(car) => (car.speed as i64).abs(),
            Body::OnFoot(foot) => foot.pace(),
        };
        let limit = to.limit(before);
        let steps = new.tick.saturating_sub(self.last.tick) as i64;
        let moved = (to.s as i64 - self.position()).abs();
        // Small steps too far add up, so running faster than possible doesn't work.
        let lead = (self.lead + moved - limit.max(before) * steps / TICK_RATE as i64).max(0);
        let fine = new.tick > self.last.tick
            && new.tick <= now.saturating_add(EARLY_TICKS)
            && new.tick >= GO_TICK
            && to.x.unsigned_abs() <= 13_00
            && (-3_00..=30_00).contains(&to.y)
            && (-265_00..=3500_00).contains(&to.s)
            && to.pace() <= limit
            && lead <= 12_00;
        if fine {
            self.lead = lead;
        }
        fine
    }

    fn top_speed(&self) -> i64 {
        if !self.sits() {
            return MAX_FOOT_SPEED;
        }
        (self.driving.spec().boost_top_speed * 100.0) as i64 + SPARE_SPEED
    }

    /// Whether they could have touched something there, at `tick`.
    fn near(&self, s: i32, tick: u32) -> bool {
        let steps = tick.abs_diff(self.last.tick) as i64;
        // Up to half a bus and half a truck between their middles.
        (s as i64 - self.position()).abs() <= self.top_speed() * steps / TICK_RATE as i64 + 25_00
    }

    /// Counts something impossible. An error means it was once too often.
    fn strike(&mut self) -> Result<(), Refusal> {
        self.strikes += 1;
        if self.strikes > MAX_STRIKES { Err(Refusal::Kicked) } else { Ok(()) }
    }

    /// The car as traffic sees it at a step of the match.
    fn obstacle(&self, road: sim::Road, tick: u32) -> Option<sim::Body> {
        let late = tick.saturating_sub(self.last.tick);
        if !self.playing || self.gone || self.result.is_some() || (late > SILENT && tick > GO_TICK + SILENT) {
            return None;
        }
        self.body(road, tick)
    }

    /// Their car, or they themselves, at a step not long after the last we heard.
    fn body(&self, road: sim::Road, tick: u32) -> Option<sim::Body> {
        let late = tick.saturating_sub(self.last.tick) as f32 * sim::DT;
        let car = match self.last.body {
            Body::Driving(car) => car,
            Body::OnFoot(foot) => return Some(foot.ahead(late).body()),
        };
        let p = car.ahead(road, late);
        let mut car = sim::Car::new(self.driving);
        (car.x, car.s, car.speed, car.yaw) = (p.x, p.s, p.speed, p.yaw);
        car.drift = sim::wrap(p.heading - p.yaw);
        Some(car.body())
    }

    /// Out of time, or left: scored on what they had, but not holed.
    fn give_up(&mut self, tick: u32) {
        let ticks = tick.saturating_sub(GO_TICK);
        let finish = Finish { ticks, strokes: self.ball.strokes, style_strokes: 0 };
        self.result.get_or_insert(Score { finish, holed: false });
    }
}

fn ball_in_bounds(b: &protocol::Ball) -> bool {
    b.x.unsigned_abs() <= 13_00
        && (0..=200_00).contains(&b.y)
        && (-195_00..=3035_00).contains(&b.s)
        && b.curl.unsigned_abs() <= 10_00
        && [b.vx, b.vy, b.vs].iter().all(|v| (*v as i64).abs() <= MAX_BALL_SPEED)
}

/// Whether the game could have got from one position to the other.
fn plausible(last: &State, new: &State, now: u32, top_speed: i64) -> bool {
    if new.tick <= last.tick || new.tick > now.saturating_add(EARLY_TICKS) {
        return false;
    }
    let steps = (new.tick - last.tick) as i64;
    let Body::Driving(to) = new.body else { return false };
    let moved = (to.s as i64 - last.position() as i64).abs();
    // Nobody leaves the grid before the start.
    let most = if new.tick < GO_TICK { 50 } else { top_speed * steps / TICK_RATE as i64 + 10_00 };
    // Out of the hole, and back a little to go round it.
    let from_end = |s: i64| (s - COURSE_LENGTH as i64 * 100).abs();
    let pulled_out = from_end(last.position() as i64) <= 4_00 && from_end(to.s as i64) <= 50_00;
    to.x.unsigned_abs() <= 13_00
        && (to.speed as i64).abs() <= top_speed
        && (-265_00..=3500_00).contains(&to.s)
        && (moved <= most || pulled_out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    const SECOND: u64 = 1_000_000;

    fn play(state: State) -> ToServer {
        ToServer::Play(Play { state: Some(state), ..Play::default() })
    }

    fn moved(mut state: State, change: fn(&mut Car)) -> State {
        let Body::Driving(car) = &mut state.body else { panic!("on foot") };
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
            let hello = Hello { name: name.into(), car: 0, look: Look::default(), enter };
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
            self.say(0, ToServer::Setup(Setup { mode, road: 0, seed: 3, density: 2 })).unwrap();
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
                let ds = 60_00 * (tick - last.tick.max(GO_TICK).min(tick)) as i32 / TICK_RATE as i32;
                let Body::Driving(car) = last.body else { panic!("on foot") };
                let s = (car.s + ds).min(2995_00);
                let ball = protocol::Ball { y: 80, s: (s + 50_00).min(2990_00), ..Default::default() };
                let report = Report { tick, ball, ..self.ball(who) };
                let state = State { tick, body: Body::Driving(Car { s, speed: 60_00, ..car }), ..last };
                let ball = (!race && tick > GO_TICK).then_some(report);
                self.say(who, ToServer::Play(Play { state: Some(state), ball, ..Play::default() }))?;
            }
            Ok(())
        }

        fn ball(&self, who: usize) -> Report {
            self.seat(who).ball
        }

        fn seat(&self, who: usize) -> &Seat {
            let key = &self.seats[who].0;
            self.rooms.rooms[&key.code].seats.iter().find(|s| s.id == key.player).unwrap()
        }

        /// Everything about play that is waiting for a player.
        fn news(&self, who: usize) -> Vec<protocol::News> {
            let mut all = Vec::new();
            loop {
                match self.seats[who].1.next(Instant::now()) {
                    crate::outbox::Next::Send(bytes) => {
                        if let Ok(protocol::ToClient::News(n)) = protocol::decode_to_client(&bytes) {
                            self.seats[who].1.confirm(n.number);
                            all.push(n);
                        }
                    }
                    crate::outbox::Next::Wait(Some(time)) => std::thread::sleep(time),
                    _ => break,
                }
            }
            all
        }

        fn last(&self, who: usize) -> State {
            self.seat(who).last
        }

        /// Reports a finish `late` seconds after the player's last position.
        fn finish(&mut self, who: usize, strokes: u16) -> Result<(), Refusal> {
            let ticks = self.last(who).tick - GO_TICK + 24;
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
            ToServer::Setup(Setup { mode: Mode::Race, road: 1, seed: 9, density: 0 }),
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
        for (road, density) in [(0, 3), (2, 1)] {
            let bad = Setup { mode: Mode::Golf, road, seed: 1, density };
            assert_eq!(t.say(0, ToServer::Setup(bad)), Err(Refusal::Kicked));
        }

        let mut alone = Table::new(1);
        alone.say(0, ToServer::Start).unwrap();
        assert_eq!(alone.notice(0), Some(Notice::NeedPlayers));
    }

    #[test]
    fn others_get_sixty_seconds_after_the_first_finish() {
        let mut t = Table::new(3);
        t.start();
        t.drive(0, 65).unwrap();
        t.finish(0, 6).unwrap();
        let Phase::Playing { deadline: Some(deadline), .. } = t.room().phase else { panic!() };
        let first = t.room().players[0].result.unwrap();
        assert_eq!(deadline, GO_TICK + first.finish.ticks + 60 * TICK_RATE);
        t.drive(1, 58).unwrap();
        t.finish(1, 4).unwrap();
        assert!(matches!(t.room().phase, Phase::Playing { .. }));
        t.wait(8.0);
        assert_eq!(t.room().phase, Phase::Results);
        let results: Vec<Score> = t.room().players.iter().map(|p| p.result.unwrap()).collect();
        assert_eq!(results.iter().map(|r| r.holed).collect::<Vec<_>>(), [true, true, false]);
        assert_eq!(results[2].finish.ticks, deadline - GO_TICK);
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
        t.drive(0, 68).unwrap();
        let mut early = State { ride: t.last(1).ride, ..t.last(0) };
        // Player 1 crossed first, but the message arrives last.
        early.tick -= 240;
        t.say(1, play(moved(State { tick: GO_TICK + 1000, ..early }, |c| c.s = 100_00))).unwrap();
        t.say(1, play(early)).unwrap();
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
        t.drive(0, 68).unwrap();
        assert_eq!(t.finish(0, 3), Err(Refusal::Kicked));
    }

    #[test]
    fn impossible_play_is_refused() {
        let mut t = Table::new(2);
        t.start();
        // Nobody leaves the grid early.
        t.now += SECOND * 5;
        let jump = moved(State { tick: 600, ..t.last(0) }, |c| c.s += 5_00);
        t.say(0, play(jump)).unwrap();
        assert_eq!(t.last(0).tick, 0);
        t.drive(0, 20).unwrap();
        let good = t.last(0);
        let car = |change: fn(&mut Car)| moved(State { tick: good.tick + 10, ..good }, change);
        t.now += SECOND;
        for bad in [
            car(|c| c.s += 100_00),
            car(|c| c.s -= 500_00),
            car(|c| c.speed = 200_00),
            car(|c| c.speed = -200_00),
            car(|c| c.x = 50_00),
            State { tick: 0, ..good },
            State { tick: u32::MAX, ..good },
        ] {
            t.say(0, play(bad)).unwrap();
            assert_eq!(t.last(0), good, "{bad:?}");
        }
        t.say(0, play(car(|c| c.s -= 2_00))).unwrap();
        assert_ne!(t.last(0), good, "driving back is fine");

        let good = t.ball(0);
        let ball = |change: fn(&mut Report)| {
            let mut b = Report { tick: good.tick + 10, ..good };
            change(&mut b);
            ToServer::Play(Play { ball: Some(b), ..Play::default() })
        };
        for bad in [
            ball(|b| b.ball.s += 900_00),
            ball(|b| b.ball.vs = i16::MAX),
            ball(|b| b.ball.y = -500),
            ball(|b| b.tick = u32::MAX),
            ball(|b| b.number = 1),
        ] {
            t.say(0, bad.clone()).unwrap();
            assert_eq!(t.ball(0), good, "{bad:?}");
        }
        t.say(0, ball(|b| b.strokes = 4)).unwrap();
        assert_eq!(t.ball(0).strokes, 4);
        t.say(0, ball(|b| (b.tick, b.strokes) = (b.tick + 10, 3))).unwrap();
        assert_eq!(t.ball(0).strokes, 4, "strokes never go down");
        // Finishing from the middle of the course.
        assert_eq!(t.finish(0, 4), Err(Refusal::Kicked));
        // Cheating on and on ends the connection.
        let bad = moved(State { tick: t.last(0).tick + 1, ..t.last(0) }, |c| c.s += 1000_00);
        assert!((0..100).any(|_| t.say(0, play(bad)) == Err(Refusal::Kicked)));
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
            t.drive(who, 13).unwrap();
            let before = t.last(who);
            let fast = moved(State { tick: before.tick + 1, ..before }, |c| c.speed = 95_00);
            t.say(who, play(fast)).unwrap();
            assert_eq!(t.last(who) == fast, who == 0);
        }
        // Unknown cars on the way in become the default.
        let hello = Hello { name: "X".into(), car: 200, look: Look::default(), enter: Enter::Create };
        let key = t.rooms.enter(t.now, hello, Arc::default()).unwrap();
        assert_eq!(t.rooms.rooms[&key.code].seats[0].car, CarKind::default());
    }

    #[test]
    fn everyone_gets_their_own_place_on_the_grid() {
        let mut t = Table::new(4);
        t.start();
        let places: Vec<(i16, i32)> = (0..4)
            .map(|i| {
                let Body::Driving(car) = t.last(i).body else { panic!("on foot") };
                (car.x, car.s)
            })
            .collect();
        for (i, &(x, s)) in places.iter().enumerate() {
            let (gx, gs) = sim::grid(i);
            assert_eq!((x, s), ((gx * 100.0).round() as i16, (gs * 100.0).round() as i32));
            assert!(places[..i].iter().all(|p| *p != (x, s)));
        }
    }

    #[test]
    fn shoves_need_a_car_near_the_vehicle_and_reach_everyone() {
        let mut t = Table::new(3);
        t.setup(Mode::Race);
        t.start();
        t.drive(0, 31).unwrap();
        t.now += SECOND / 100;
        let last = t.last(0);
        let Body::Driving(car) = last.body else { panic!("on foot") };
        let road = sim::Traffic::new(3, protocol::SPACINGS[2]);
        let time = last.tick as f32 / TICK_RATE as f32;
        let index = (0..road.vehicles.len())
            .min_by(|&a, &b| {
                let far = |i: usize| (road.position(i, time) * 100.0 - car.s as f32).abs();
                far(a).total_cmp(&far(b))
            })
            .unwrap();
        let hit = sim::Loose {
            vehicle: index as u32,
            body: sim::Body { vx: 3.0, vs: 50.0, ..road.body(index, time) },
            rise: 0.0,
            roll: 0.0,
            roll_speed: 0.0,
            wrecked: Some(0.0),
            accel: 0.0,
            aim: 0.0,
            empty: None,
        };
        let (vehicle, loose) = (index as u16, protocol::Loose::of(&hit));
        let good = protocol::Shove { mark: 0, tick: last.tick, vehicle, loose };
        for i in 0..3 {
            t.news(i);
        }
        let shove = |t: &mut Table, who: usize, s: protocol::Shove| {
            t.say(who, ToServer::Play(Play { shoves: vec![s], ..Play::default() })).unwrap();
            let about = |n: &protocol::News| {
                n.moves.iter().rfind(|m| m.vehicle == vehicle).map(|m| m.now)
            };
            (0..3).map(|i| t.news(i).iter().rev().find_map(about)).collect::<Vec<_>>()
        };
        // Player 1 is still at the start.
        t.say(1, play(State { tick: last.tick, ..t.last(1) })).unwrap();
        let told = shove(&mut t, 1, protocol::Shove { mark: 1, ..good });
        assert!(matches!(told[..], [None, Some(protocol::Now::Rails(_)), None]), "{told:?}");
        let far = protocol::Loose { s: loose.s + 300_00, ..loose };
        let told = shove(&mut t, 0, protocol::Shove { mark: 1, loose: far, ..good });
        assert!(matches!(told[..], [Some(protocol::Now::Rails(_)), None, None]), "{told:?}");
        let told = shove(&mut t, 0, protocol::Shove { mark: 2, ..good });
        for now in &told {
            let Some(protocol::Now::Loose(l)) = now else { panic!("{told:?}") };
            assert!(l.wrecked.is_some() && l.vs > 40_00, "{l:?}");
        }
        // The same one again is nothing new.
        t.say(0, ToServer::Play(Play { shoves: vec![protocol::Shove { mark: 2, ..good }], ..Play::default() }))
            .unwrap();
        assert!(t.news(1).is_empty());
        assert_eq!((t.seat(0).heard, t.seat(1).heard), (2, 1));
    }

    fn foot(last: &State, tick: u32, x: i16, s: i32, act: Act) -> State {
        let foot = protocol::Foot { x, s, act, ..Default::default() };
        State { tick, body: Body::OnFoot(foot), ..*last }
    }

    /// Three players on foot around a vehicle that stands still. Returns its number
    /// and where it is, in cm.
    fn around_a_car() -> (Table, u16, i16, i32) {
        let mut t = Table::new(3);
        t.setup(Mode::Race);
        t.start();
        for who in 0..3 {
            t.drive(who, 1).unwrap();
        }
        while t.last(0).tick < GO_TICK + 2000 {
            for who in 0..3 {
                t.drive(who, 1).unwrap();
            }
        }
        // The first two line up with player 2, whose car is the one to fight over.
        let Body::Driving(car) = t.last(2).body else { panic!() };
        t.now += SECOND;
        for who in 0..2 {
            let mut last = t.last(who);
            while last.position() != car.s {
                let step = (car.s - last.position()).clamp(-9_00, 9_00);
                let Body::Driving(mine) = last.body else { panic!() };
                let body = Body::Driving(Car { s: mine.s + step, speed: 0, ..mine });
                last = State { tick: last.tick + 1, body, ..last };
                t.say(who, play(last)).unwrap();
                assert_eq!(t.last(who), last);
            }
        }
        let last = t.last(2);
        let still = State { tick: last.tick + 1, body: Body::Driving(Car { speed: 0, ..car }), ..last };
        t.say(2, play(still)).unwrap();
        for (who, side) in [(2, -150), (0, -160), (1, 160)] {
            let last = t.last(who);
            let out = foot(&last, last.tick + 1, car.x + side, car.s, Act::Free);
            t.say(who, play(out)).unwrap();
            assert_eq!(t.last(who), out);
        }
        let ride = t.last(2).ride;
        (t, ride, car.x, car.s)
    }

    fn keeper(t: &Table, vehicle: u16) -> Option<u8> {
        t.rooms.rooms.values().next().unwrap().traffic.as_ref().unwrap().keeper(vehicle)
    }

    /// What each player last heard about a vehicle.
    fn heard(t: &Table, vehicle: u16) -> Vec<Option<protocol::Now>> {
        let about = |n: &protocol::News| n.moves.iter().rfind(|m| m.vehicle == vehicle).map(|m| m.now);
        (0..3).map(|i| t.news(i).iter().rev().find_map(about)).collect()
    }

    #[test]
    fn two_who_grab_one_car_at_once_get_one_answer() {
        let (mut t, vehicle, _, _) = around_a_car();
        heard(&t, vehicle);
        let ask = |t: &mut Table, who: usize| {
            let last = t.last(who);
            let Body::OnFoot(f) = last.body else { panic!() };
            t.say(who, play(foot(&last, last.tick + 1, f.x, f.s, Act::Entering(vehicle)))).unwrap();
        };
        // Player 1 is there a moment before player 0.
        ask(&mut t, 1);
        ask(&mut t, 0);
        assert_eq!(keeper(&t, vehicle), Some(1));
        for now in heard(&t, vehicle) {
            let Some(protocol::Now::Loose(l)) = now else { panic!("everyone hears the same: {now:?}") };
            assert_eq!(l.empty.unwrap().keeper, Some(1));
        }
        // The loser drives off anyway, which counts for nothing.
        let drive = |t: &Table, who: usize| {
            let last = t.last(who);
            let Body::OnFoot(f) = last.body else { panic!() };
            let car = Car { x: f.x, s: f.s, ..Car::default() };
            State { tick: last.tick + 1, ride: vehicle, body: Body::Driving(car), ..last }
        };
        let (before, strikes, cheat) = (t.last(0), t.seat(0).strikes, drive(&t, 0));
        t.say(0, play(cheat)).unwrap();
        assert_eq!((t.last(0), t.seat(0).strikes), (before, strikes + 1));
        let fair = drive(&t, 1);
        t.say(1, play(fair)).unwrap();
        assert_eq!((t.last(1), t.seat(1).ride), (fair, vehicle));
        assert!(heard(&t, vehicle).iter().all(|n| *n == Some(protocol::Now::Driven)));
        // Nobody is thrown out of a car by another player.
        ask(&mut t, 0);
        assert_eq!(keeper(&t, vehicle), None);
        assert_eq!(t.seat(1).ride, vehicle);
        // Its old owner can no longer say how damaged it is, and drives nothing.
        assert!(!t.seat(2).sits());
        // Someone who comes back later hears of it too.
        let news = t.rooms.rooms.values().next().unwrap().traffic.as_ref().unwrap().all();
        assert!(news.iter().any(|n| n.0 == vehicle && n.2 == protocol::Now::Driven));
    }

    #[test]
    fn letting_go_of_the_door_leaves_the_car_to_others() {
        let (mut t, vehicle, x, s) = around_a_car();
        let step = |t: &mut Table, who: usize, side: i16, act: Act| {
            let last = t.last(who);
            t.say(who, play(foot(&last, last.tick + 1, x + side, s, act))).unwrap();
        };
        step(&mut t, 0, -160, Act::Entering(vehicle));
        step(&mut t, 1, 160, Act::Entering(vehicle));
        assert_eq!(keeper(&t, vehicle), Some(0));
        step(&mut t, 0, -160, Act::Free);
        assert_eq!(keeper(&t, vehicle), None);
        step(&mut t, 1, 160, Act::Entering(vehicle));
        assert_eq!(keeper(&t, vehicle), Some(1));
    }

    #[test]
    fn cheating_on_foot_is_refused() {
        let (mut t, vehicle, x, s) = around_a_car();
        let good = t.last(0);
        let refused = |t: &mut Table, state: State| {
            let before = (t.last(0), t.seat(0).strikes);
            t.say(0, play(state)).unwrap();
            assert_eq!((t.last(0), t.seat(0).strikes), (before.0, before.1 + 1), "{state:?}");
        };
        t.now += SECOND;
        // Too far, too fast, through the wall, into the sky, and without getting in.
        refused(&mut t, foot(&good, good.tick + 10, x, s + 40_00, Act::Free));
        refused(&mut t, foot(&good, good.tick + 10, 14_00, s, Act::Free));
        let mut fast = foot(&good, good.tick + 10, x, s, Act::Free);
        let Body::OnFoot(f) = &mut fast.body else { panic!() };
        f.vs = 30_00;
        refused(&mut t, fast);
        let Body::OnFoot(f) = &mut fast.body else { panic!() };
        (f.vs, f.y) = (0, 90_00);
        refused(&mut t, fast);
        let car = Body::Driving(Car { x, s, ..Car::default() });
        refused(&mut t, State { tick: good.tick + 10, ride: 5, body: car, ..good });
        refused(&mut t, State { tick: good.tick + 10, ride: u16::MAX, body: car, ..good });
        // A little too fast all the time doesn't work either.
        let mut far = 0;
        for i in 1..=120 {
            let at = foot(&good, good.tick + 10 + i * 4, x - 150, s + i as i32 * 50, Act::Free);
            // Trying this for long gets them thrown out, which is fine too.
            let _ = t.say(0, play(at));
            far = far.max(t.last(0).position() - s);
        }
        assert!(far < 20_00 + 22_00, "ran {far} cm in 2 s");
        // Vehicles that are out of reach, or that don't exist.
        for wrong in [vehicle, u16::MAX, 60_000] {
            let last = t.last(0);
            let at = foot(&last, last.tick + 1, x, last.position(), Act::Entering(wrong));
            t.say(0, play(at)).unwrap();
            assert_eq!(keeper(&t, vehicle), None);
        }
        // Nobody can shove traffic about while on foot, however near.
        let loose = protocol::Loose { x, s, vs: 40_00, ..Default::default() };
        let shove = protocol::Shove { mark: 1, tick: t.last(1).tick, vehicle, loose };
        t.say(1, ToServer::Play(Play { shoves: vec![shove], ..Play::default() })).unwrap();
        let about = heard(&t, vehicle);
        assert!(!matches!(about[1], Some(protocol::Now::Loose(l)) if l.vs > 1_00), "{about:?}");
    }

    #[test]
    fn whoever_hits_a_ball_first_decides_where_it_goes() {
        let mut t = Table::new(3);
        t.start();
        t.drive(0, 20).unwrap();
        t.drive(1, 1).unwrap();
        t.drive(2, 1).unwrap();
        let hit = |t: &mut Table, who: usize, mark, owner: u8, known: Report, vs| {
            let Body::Driving(car) = t.last(who).body else { panic!("on foot") };
            let ball = protocol::Ball { x: 0, y: 80, s: car.s + 3_00, vs, ..Default::default() };
            let report = Report { tick: t.last(who).tick, ball, ..known };
            let hits = vec![Hit { mark, owner, report }];
            t.say(who, ToServer::Play(Play { hits, ..Play::default() })).unwrap();
        };
        // Still on its tee.
        let teed = protocol::Ball { teed: true, ..t.ball(0).ball };
        let party = t.rooms.rooms.values_mut().next().unwrap();
        party.seats[0].ball.ball = teed;
        let before = t.ball(0);
        hit(&mut t, 1, 1, 0, before, 50_00);
        assert_eq!(t.ball(0), before);
        t.drive(0, 1).unwrap();
        let before = t.ball(0);
        for i in 0..3 {
            t.news(i);
        }
        hit(&mut t, 1, 2, 0, before, 50_00);
        let after = t.ball(0);
        assert_eq!((after.number, after.strokes, after.ball.vs), (1, before.strokes, 50_00));
        for i in 0..3 {
            let news = t.news(i);
            assert_eq!(news.last().unwrap().balls, [(0, after)], "player {i}");
            assert_eq!(news.last().unwrap().heard, if i == 1 { 2 } else { 0 });
        }
        // Player 2 hadn't heard, so gets told where the ball really is.
        hit(&mut t, 2, 1, 0, before, 70_00);
        assert_eq!(t.ball(0), after);
        assert_eq!(t.news(2).last().unwrap().balls, [(0, after)]);
        assert!(t.news(0).is_empty());
        // Neither had the owner, whose own shot is too late.
        let own = Report { tick: before.tick + 5, strokes: 9, ..before };
        t.say(0, ToServer::Play(Play { ball: Some(own), ..Play::default() })).unwrap();
        assert_eq!(t.ball(0), after);
        // Whoever hit it last may push on without waiting for an answer.
        hit(&mut t, 1, 3, 0, before, 55_00);
        assert_eq!((t.ball(0).number, t.ball(0).ball.vs), (2, 55_00));
        // Not your own, nor out of reach.
        let truth = t.ball(0);
        hit(&mut t, 0, 1, 0, truth, 80_00);
        t.drive(0, 5).unwrap();
        let ball = protocol::Ball { y: 80, s: 2900_00, ..Default::default() };
        let hits = vec![Hit { mark: 9, owner: 0, report: Report { ball, ..t.ball(0) } }];
        t.say(2, ToServer::Play(Play { hits, ..Play::default() })).unwrap();
        assert_ne!(t.ball(0).ball.s, 2900_00);
        assert_eq!(t.seat(2).heard, 9);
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
        t.say(late, play(State { tick: 5, ..State::default() })).unwrap();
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
        t.wait(Duration::from_secs(615).as_secs_f64());
        assert_eq!(t.room().phase, Phase::Results);
    }
}
