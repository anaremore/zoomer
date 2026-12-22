//! Turns the player's requests into messages, and the server's messages into
//! a [`Session`]. Knows nothing about the engine, so tests can run it headless.

use std::{
    collections::{HashMap, VecDeque},
    time::Instant,
};

use protocol::{
    Ball, Enter, Finish, Hello, Hit, Look, Loose, News, Now, Password, Phase, Play, Refusal, Report, Shove, ToClient, ToServer,
};
use sim::{CarKind, Mode, Road, TICK_RATE, Vec3, World};

use super::{
    CHAT_KEPT, Player, PlayerResult, Request, Room, Said, Session, Status,
    clock::Clock,
    link::{Event, Link},
    track::{Motion, Track},
};
use crate::{
    epic::bobbles,
    people::{self, Character},
    plate::{self, Plate},
    settings::{MatchSetup, Settings},
    shop::{self, Wear},
};

/// Steps between updates: 60 per second, and fewer while waiting on the grid.
const SEND_EVERY: u32 = TICK_RATE / 60;
const SEND_WAITING: u32 = TICK_RATE / 15;
/// Our ball flies by itself, so others need to hear about it less often.
const BALL_EVERY: u32 = TICK_RATE / 10;
/// Keep sending for a moment after finishing, so others see where we ended up.
const SEND_AFTER_END: u32 = TICK_RATE / 2;
/// Give up on an answer after this long, on top of the round trip.
const NO_ANSWER: u32 = 2 * TICK_RATE;

/// Something of the server's that our own car touched.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Touched {
    Vehicle(u16),
    Ball(u8),
}

pub struct Client {
    link: Option<Link>,
    /// Code of the room we want to join.
    asked: Option<String>,
    token: Option<protocol::Token>,
    /// Password of a whole server, and its address.
    pass: Option<(String, Password)>,
    base: Instant,
    clock: Clock,
    you: u8,
    room: Option<protocol::Room>,
    /// Our driver as the server knows them.
    look: Look,
    tracks: HashMap<u8, Track>,
    playing: Option<Match>,
    /// Not yet in our world.
    news: VecDeque<News>,
    /// Counts our shoves and hits.
    mark: u16,
    /// We may have missed something about any vehicle.
    doubt: bool,
    /// Extra bits for `protocol::Car::flags`: horn and siren.
    pub signals: u8,
    /// The computer drove for some of this match.
    pub helped: bool,
    updated: Option<Instant>,
    /// How old what we show of others is, in steps. Averaged.
    age: f64,
    /// What the others drive at the moment, and where that is.
    kinds: HashMap<u8, CarKind>,
    bodies: Vec<sim::Body>,
    driven: Vec<sim::Driven>,
}

/// The match our world belongs to. Lasts until everyone is back in the lobby.
struct Match {
    number: u32,
    /// Server time of step 0, in seconds.
    start: f64,
    deadline: Option<u32>,
    over: bool,
    /// The last step our world has made.
    seen: u32,
    finish: Option<(u32, Finish)>,
    last_sent: u32,
    /// Our place on the grid, and who else plays.
    slot: usize,
    others: Vec<u8>,
    /// Everyone's own car and color, by place on the grid.
    cars: Vec<(CarKind, u8)>,
    /// Our world has been told that it isn't alone.
    guided: bool,
    motion: Motion,
    /// Our ball as last sent, and whether to mention it soon.
    ball: Report,
    ball_news: bool,
    /// Hits by others on our ball that are in our world.
    taken: u16,
    /// Strokes and hits on the others' balls that are in our world.
    known: HashMap<u8, (u16, u16)>,
    /// What we touched and the server hasn't answered yet: mark and step. Until
    /// then, what it says about these is out of date.
    unanswered: HashMap<Touched, (u16, u32)>,
    /// The others' balls as they were in the last frame.
    shown: Vec<(u8, Vec3, f32)>,
}

impl Match {
    fn tick(&self, server_time: f64) -> f64 {
        (server_time - self.start) * TICK_RATE as f64
    }

    /// Whether to believe news about something we may have touched since.
    fn believes(&self, about: Touched) -> bool {
        !self.unanswered.contains_key(&about)
    }

    /// Changes our world to match. False if it is about a step we haven't reached.
    fn settle(&mut self, news: &News, you: u8, world: &mut World) -> bool {
        let latest = news.balls.iter().map(|b| b.1.tick).max().unwrap_or(0).max(news.tick);
        if latest > world.tick && latest - world.tick < TICK_RATE {
            return false;
        }
        let ago = |tick: u32| world.tick.saturating_sub(tick);
        let (now, tick) = (ago(news.tick), world.tick);
        self.unanswered.retain(|_, (mark, at)| {
            (mark.wrapping_sub(news.heard) as i16) > 0 && tick - *at < NO_ANSWER + world.patience
        });
        for m in &news.moves {
            if !self.believes(Touched::Vehicle(m.vehicle)) {
                continue;
            }
            match m.now {
                Now::Loose(loose) => {
                    if let Some(state) = loose.on(&world.traffic, m.vehicle) {
                        world.settle(state, now.saturating_add(m.ago));
                    }
                }
                Now::Rails(start) => world.rail(m.vehicle as u32, start as i64),
                Now::Driven => world.drive_off(m.vehicle as u32),
            }
        }
        for &(owner, report) in &news.balls {
            let steps = world.tick.saturating_sub(report.tick);
            if owner == you {
                if (report.number.wrapping_sub(self.taken) as i16) > 0 {
                    self.taken = report.number;
                    self.ball_news = true;
                    world.settle_ball(report.ball.into(), steps);
                }
            } else if self.believes(Touched::Ball(owner)) {
                self.known.insert(owner, (report.number, report.strokes));
                world.settle_guest(owner, report.ball.into(), steps);
            }
        }
        true
    }

    /// Our own news, if it is time for some.
    fn play(&mut self, world: &mut World, mark: &mut u16, signals: u8, hit: bool) -> Option<Play> {
        let every = if world.tick < sim::GO_TICK { SEND_WAITING } else { SEND_EVERY };
        // The first touch goes out at once.
        let fresh = |t: Touched| self.unanswered.get(&t).is_none_or(|u| world.tick - u.1 > TICK_RATE / 10);
        let urgent = hit
            || world.shoved.iter().any(|&v| fresh(Touched::Vehicle(v as u16)))
            || world.struck.iter().any(|&id| fresh(Touched::Ball(id)));
        if world.tick - self.last_sent < every && !urgent {
            return None;
        }
        self.last_sent = world.tick;
        let tick = world.tick;
        let mut touch = |about: Touched| {
            *mark = mark.wrapping_add(1);
            self.unanswered.insert(about, (*mark, tick));
            *mark
        };
        let mut shoves = Vec::new();
        for v in std::mem::take(&mut world.shoved) {
            if let Some(l) = world.loose_at(v as usize) {
                let vehicle = v as u16;
                let mark = touch(Touched::Vehicle(vehicle));
                shoves.push(Shove { mark, tick, vehicle, loose: Loose::of(l) });
            }
        }
        let mut hits = Vec::new();
        for owner in std::mem::take(&mut world.struck) {
            if let Some(guest) = world.guests.iter().find(|g| g.id == owner) {
                let (number, strokes) = self.known.get(&owner).copied().unwrap_or_default();
                let report = Report { tick, number, strokes, ball: Ball::of(&guest.ball) };
                hits.push(Hit { mark: touch(Touched::Ball(owner)), owner, report });
            }
        }
        let report = Report {
            tick,
            number: self.taken,
            strokes: world.strokes.min(u16::MAX as u32) as u16,
            ball: Ball::of(&world.ball),
        };
        let due = self.ball_news || hit || tick - self.ball.tick >= BALL_EVERY;
        let new = (report.ball, report.number, report.strokes)
            != (self.ball.ball, self.ball.number, self.ball.strokes);
        let ball = (world.mode == Mode::Golf && !report.ball.teed && due && new).then_some(report);
        if let Some(ball) = ball {
            (self.ball, self.ball_news) = (ball, false);
        }
        let state = Some(self.motion.state(world, signals));
        Some(Play { seen: 0, state, ball, shoves, hits })
    }
}

/// As the server knows it.
pub fn to_wire(setup: &MatchSetup) -> protocol::Setup {
    protocol::Setup {
        mode: setup.mode.into(),
        road: setup.road.index(),
        seed: setup.seed,
        density: setup.density.min(protocol::SPACINGS.len() - 1) as u8,
        damage: setup.harm.index(),
        weather: setup.weather.index(),
    }
}

/// Some bytes of a look, or as many of them as there are.
fn part(look: &Look, from: usize, count: usize) -> &[u8] {
    let rest = look.0.get(from..).unwrap_or_default();
    &rest[..count.min(rest.len())]
}

/// Where the part of a look begins that only some of the bobble heads need.
const EXTRA: usize = people::BYTES + plate::LENGTH + shop::BYTES;

fn look(me: &Settings) -> Look {
    // First the driver and the license plate, always as long, and then what was bought.
    let mut look = [&me.driver.to_bytes()[..], me.plate.bytes(), me.wear.bytes()].concat();
    // How many holes in one, and how the last one looked who was beaten. Nobody gets to know
    // either of them from somebody who doesn't show it on the dashboard.
    let bobble = me.wear.bobble();
    let shows = |doll| bobble.is_some_and(|b| std::ptr::eq(b, doll));
    look.push(if shows(&bobbles::FLAG) { me.aces.min(99) as u8 } else { 0 });
    if let Some(rival) = me.rival.filter(|_| shows(&bobbles::RIVAL)) {
        look.extend(rival.to_bytes());
    }
    Look(look)
}

impl Default for Client {
    fn default() -> Self {
        let base = Instant::now();
        Self {
            link: None,
            asked: None,
            token: None,
            pass: None,
            look: Look::default(),
            base,
            clock: Clock::new(base),
            you: 0,
            room: None,
            tracks: HashMap::new(),
            playing: None,
            news: VecDeque::new(),
            mark: 0,
            doubt: false,
            signals: 0,
            helped: false,
            updated: None,
            age: 0.0,
            kinds: HashMap::new(),
            bodies: Vec::new(),
            driven: Vec::new(),
        }
    }
}

impl Client {
    pub fn request(&mut self, request: &Request, me: &Settings, session: &mut Session) {
        session.error = None;
        let enter = match request {
            Request::Create => Enter::Create { name: String::new(), password: Password::default() },
            Request::Open { name, password } => {
                Enter::Create { name: name.clone(), password: password.clone() }
            }
            Request::Invited { code, pass } => Enter::Invited { code: code.clone(), pass: *pass },
            Request::Join(code) | Request::Unlock { code, .. } => match protocol::clean_code(code) {
                Some(code) => {
                    let password = match request {
                        Request::Unlock { password, .. } => password.clone(),
                        _ => Password::default(),
                    };
                    Enter::Join { code, password }
                }
                None => {
                    session.error = Some("A room code has 5 letters and numbers.".into());
                    return;
                }
            },
            Request::Knock(password) => {
                self.pass = Some((me.server.clone(), password.clone()));
                return;
            }
            Request::Leave => {
                self.reset(session);
                return;
            }
            Request::SetReady(ready) => return self.send(ToServer::Ready(*ready)),
            Request::SetColor(color) => return self.send(ToServer::Color(*color)),
            Request::SetCar(car) => return self.send(ToServer::Car(car.index())),
            Request::SetSetup(setup) => {
                return self.send(ToServer::Setup(to_wire(setup)));
            }
            Request::Start => return self.send(ToServer::Start),
            Request::Rematch => return self.send(ToServer::Rematch),
            Request::Say(say) => return self.send(ToServer::Say(say.clone())),
            Request::SetHear(hear) => return self.send(ToServer::Hear(*hear)),
        };
        self.reset(session);
        self.asked = if let Enter::Join { code, .. } = &enter { Some(code.clone()) } else { None };
        let hello = Hello {
            name: protocol::clean_name(&me.player_name),
            car: me.car.index(),
            look: look(me),
            password: self.password(&me.server).unwrap_or_default(),
            enter,
        };
        self.link = Some(Link::open(&me.server, hello, self.base));
        session.status = Status::Connecting;
    }

    fn reset(&mut self, session: &mut Session) {
        // Dropping the old link leaves its room.
        *self = Self { pass: self.pass.take(), ..Self::default() };
        *session = Session {
            error: session.error.take(),
            listing: std::mem::take(&mut session.listing),
            ..Session::default()
        };
    }

    /// What the player said to get into this server.
    pub fn password(&self, server: &str) -> Option<Password> {
        self.pass.as_ref().filter(|p| p.0 == server).map(|p| p.1.clone())
    }

    pub fn forget_password(&mut self) {
        self.pass = None;
    }

    /// For when the program is about to exit.
    pub fn close(&mut self) {
        if let Some(link) = self.link.take() {
            link.close();
        }
    }

    /// Tells the others when our driver has changed clothes or plates.
    pub fn dress(&mut self, me: &Settings) {
        let look = look(me);
        if self.room.is_some() && look != self.look {
            self.look = look.clone();
            self.send(ToServer::Look(look));
        }
    }

    fn send(&self, message: ToServer) {
        if let Some(link) = &self.link {
            link.send(message);
        }
    }

    /// Takes in everything that has arrived. Returns the setup when a match
    /// starts and the world must be built anew.
    pub fn update(&mut self, now: Instant, session: &mut Session) -> Option<MatchSetup> {
        let dt = self.updated.replace(now).map_or(0.0, |t| (now - t).as_secs_f32());
        let mut begin = None;
        let events = self.link.as_ref().map(Link::events);
        for event in events.into_iter().flatten() {
            match event {
                Event::Welcome { you, token, room, house } => {
                    session.house = house;
                    self.you = you;
                    self.token = Some(token);
                    // Changes made while we were away are sent again.
                    let me = room.players.iter().find(|p| p.id == you);
                    self.look = me.map(|p| p.look.clone()).unwrap_or_default();
                    session.reconnecting = false;
                    session.error = None;
                    begin = self.enter(room, session).or(begin);
                    // Whatever was on its way is lost. The server now says how
                    // everything is.
                    self.link.iter().for_each(Link::forget);
                    if let Some(m) = &mut self.playing {
                        m.unanswered.clear();
                        m.ball_news = true;
                        self.doubt = true;
                    }
                    // The finish may have been lost with the old connection.
                    let me = self.me().is_some_and(|p| p.playing && p.result.is_none());
                    if let Some((_, finish)) = self.playing.as_ref().and_then(|m| m.finish)
                        && me
                    {
                        self.send(ToServer::Finish(finish));
                    }
                }
                Event::Message(message, at) => match message {
                    ToClient::Pong { sent, server } => {
                        self.clock.sample(sent, server, at);
                        session.ping_ms = self.clock.ping_ms();
                    }
                    ToClient::Room(room) => begin = self.enter(room, session).or(begin),
                    ToClient::News(mut news) => {
                        if let Some(tick) = self.tick(at) {
                            let road = self.road();
                            for (id, state) in news.cars.drain(..) {
                                if let Some(track) = self.tracks.get_mut(&id) {
                                    track.push(state, tick, road);
                                }
                            }
                            self.news.push_back(news);
                        }
                    }
                    ToClient::Notice(notice) => session.error = Some(notice.text().into()),
                    ToClient::Closed(_) => {}
                    ToClient::Chat(line) => {
                        // After a lost connection the server repeats the last lines.
                        let last = session.chat.last().map(|l| l.number);
                        if last.is_none_or(|n| line.number.wrapping_sub(n) as i32 > 0) {
                            if session.chat.len() >= CHAT_KEPT {
                                session.chat.remove(0);
                            }
                            session.chat.push(Said {
                                number: line.number,
                                from: line.from,
                                text: line.say.text().into(),
                                phrase: matches!(line.say, protocol::Say::Phrase(_)),
                                name: line.name,
                                color: line.color,
                                at,
                            });
                        }
                    }
                },
                Event::Lost => {
                    session.reconnecting = true;
                    session.error = Some("Connection lost. Reconnecting...".into());
                }
                Event::Ended(reason) => {
                    session.error = Some(reason);
                    self.reset(session);
                    return None;
                }
                Event::Refused(why) => {
                    session.error = Some(why.text().into());
                    let asked = self.asked.take();
                    self.reset(session);
                    if why == Refusal::ServerLocked {
                        self.pass = None;
                    }
                    if matches!(why, Refusal::NeedsPassword | Refusal::WrongPassword | Refusal::TooManyGuesses) {
                        session.locked = asked;
                    }
                    return None;
                }
            }
        }

        self.bodies.clear();
        self.driven.clear();
        session.remotes.clear();
        session.time_left = None;
        // Never during a match, when the clock may only change gradually.
        let starts = self.room.as_ref().and_then(|r| r.starts);
        session.starts_in = starts.and_then(|at| {
            Some((at as f64 / 1e6 - self.clock.server_time(now, false)?).max(0.0) as f32)
        });
        if self.playing.as_ref().is_none_or(|m| m.over) {
            return begin;
        }
        let Some(tick) = self.tick(now) else { return begin };
        if let Some(m) = &self.playing {
            let left = |d: u32| ((d as f64 - tick) / TICK_RATE as f64).max(0.0) as f32;
            session.time_left = m.deadline.map(left);
        }
        let road = self.road();
        let (mut oldest, mut count) = (0.0, 0.0);
        if let Some(room) = &self.room {
            // Their places on the grid count up like this too.
            let playing = room.players.iter().filter(|p| p.playing).enumerate();
            for (slot, p) in playing.filter(|(_, p)| p.id != self.you) {
                let Some(track) = self.tracks.get_mut(&p.id) else { continue };
                let finished = p.result.is_some_and(|r| r.holed);
                let Some(mut remote) = track.at(tick, dt, road, finished) else { continue };
                let own = CarKind::from_index(p.car);
                (remote.id, remote.slot) = (p.id, slot as u8);
                remote.kind = self.kinds.get(&p.id).copied().unwrap_or(own);
                let ball = self.playing.iter().flat_map(|m| &m.shown).find(|b| b.0 == p.id);
                if let Some(&(_, place, speed)) = ball {
                    (remote.ball, remote.ball_speed) = (place, speed);
                }
                if !finished {
                    (oldest, count) = (oldest + track.age(tick), count + 1.0);
                }
                if remote.foot.is_none() {
                    let mut car = sim::Car::new(remote.kind);
                    (car.x, car.s, car.speed) = (remote.car.x, remote.car.s, remote.car_speed);
                    (car.yaw, car.drift) = (remote.yaw, remote.drift);
                    self.bodies.push(car.body());
                    self.driven.push(sim::Driven { vehicle: remote.ride, slot: slot as u8, body: car.body() });
                }
                session.remotes.push(remote);
            }
        }
        if count > 0.0 {
            self.age += (oldest / count - self.age) * 0.05;
        }
        session.remote_age_ms = (self.age * 1000.0 / TICK_RATE as f64) as f32;
        begin
    }

    /// Room code and secret token, which open the voice connection.
    pub fn place(&self) -> Option<(String, protocol::Token)> {
        Some((self.room.as_ref()?.code.clone(), self.token?))
    }

    fn road(&self) -> Road {
        self.room.as_ref().map_or(Road::default(), |r| Road::from_index(r.setup.road))
    }

    /// Our place on the start grid.
    pub fn slot(&self) -> usize {
        self.playing.as_ref().map_or(0, |m| m.slot)
    }

    fn me(&self) -> Option<&protocol::Player> {
        self.room.as_ref()?.players.iter().find(|p| p.id == self.you)
    }

    /// The car we are driving in this match.
    pub fn car(&self) -> CarKind {
        self.me().map_or(CarKind::default(), |p| CarKind::from_index(p.car))
    }

    fn enter(&mut self, room: protocol::Room, session: &mut Session) -> Option<MatchSetup> {
        let setup = MatchSetup {
            mode: room.setup.mode.into(),
            road: Road::from_index(room.setup.road),
            seed: room.setup.seed,
            density: room.setup.density as usize,
            harm: sim::Harm::from_index(room.setup.damage),
            weather: sim::Forecast::from_index(room.setup.weather),
        };
        session.room = Some(Room {
            code: room.code.clone(),
            name: room.name.clone(),
            locked: room.locked,
            seats: room.seats,
            you: self.you,
            host: room.host,
            hear: room.hear,
            setup,
            players: room
                .players
                .iter()
                .map(|p| Player {
                    id: p.id,
                    who: p.who.map(identity::friends::Code),
                    name: p.name.clone(),
                    color: p.color,
                    car: CarKind::from_index(p.car),
                    driver: Character::from_bytes(&p.look.0),
                    plate: Plate::from_bytes(part(&p.look, people::BYTES, plate::LENGTH)),
                    wear: Wear::from_bytes(part(&p.look, people::BYTES + plate::LENGTH, shop::BYTES)),
                    aces: part(&p.look, EXTRA, 1).first().map_or(0, |n| (*n).min(99)),
                    rival: Some(part(&p.look, EXTRA + 1, people::BYTES)).filter(|b| b.len() == people::BYTES).map(Character::from_bytes),
                    ready: p.ready,
                    connected: p.connected,
                    deaths: p.deaths,
                    result: p.result.map(|r| PlayerResult {
                        time: r.seconds(),
                        strokes: r.finish.strokes as u32,
                        style_strokes: r.finish.style_strokes as u32,
                        score: r.total(),
                        holed: r.holed,
                        won: r.won.map(CarKind::from_index),
                    }),
                })
                .collect(),
        });
        let phase = room.phase;
        self.room = Some(room);
        let in_match = self.me().is_some_and(|p| p.playing);
        session.waiting = false;
        match phase {
            Phase::Lobby => {
                session.status = Status::Lobby;
                self.playing = None;
                self.tracks.clear();
                None
            }
            Phase::Playing { number, start, deadline } if in_match => {
                session.status = Status::Playing;
                if let Some(m) = self.playing.as_mut().filter(|m| m.number == number) {
                    m.deadline = deadline;
                    return None;
                }
                self.tracks.clear();
                self.kinds.clear();
                self.news.clear();
                let playing = self.room.iter().flat_map(|r| &r.players).filter(|p| p.playing);
                let players: Vec<(u8, CarKind)> =
                    playing.map(|p| (p.id, CarKind::from_index(p.car))).collect();
                for (slot, &(id, kind)) in players.iter().enumerate() {
                    self.tracks.insert(id, Track::waiting(kind, slot));
                }
                let playing = self.room.iter().flat_map(|r| &r.players).filter(|p| p.playing);
                let cars = playing.map(|p| (CarKind::from_index(p.car), p.color)).collect();
                self.playing = Some(Match {
                    cars,
                    number,
                    start: start as f64 / 1e6,
                    deadline,
                    over: false,
                    seen: 0,
                    finish: None,
                    last_sent: 0,
                    slot: players.iter().position(|p| p.0 == self.you).unwrap_or(0),
                    others: players.iter().map(|p| p.0).filter(|&id| id != self.you).collect(),
                    guided: false,
                    motion: Motion::default(),
                    ball: Report::default(),
                    ball_news: false,
                    taken: 0,
                    known: HashMap::new(),
                    unanswered: HashMap::new(),
                    shown: Vec::new(),
                });
                Some(setup)
            }
            Phase::Playing { .. } => {
                session.status = Status::Lobby;
                session.waiting = true;
                None
            }
            Phase::Results => {
                session.status = Status::Results;
                if let Some(m) = &mut self.playing {
                    m.over = true;
                }
                None
            }
        }
    }

    /// The step of the match everyone is at. None outside a match.
    pub fn tick(&mut self, now: Instant) -> Option<f64> {
        let m = self.playing.as_ref()?;
        let time = self.clock.server_time(now, true).unwrap_or(m.start);
        Some(m.tick(time).max(0.0))
    }

    /// Whether a world at this step can be the one of the running match.
    pub fn owns(&self, tick: u32) -> bool {
        self.playing.as_ref().is_some_and(|m| !m.over && tick >= m.seen)
    }

    /// Whether driving still counts: false once time is up or all are done.
    pub fn in_play(&self, tick: u32) -> bool {
        self.playing.as_ref().is_some_and(|m| !m.over && m.deadline.is_none_or(|d| tick < d))
    }

    /// Brings what the server has said into our world. Call before stepping it.
    pub fn settle(&mut self, world: &mut World, events: &mut Vec<sim::Event>) {
        // The server counts deaths, and knows best.
        let deaths = self.me().map_or(0, |p| p.deaths);
        let Some(m) = &mut self.playing else { return };
        if !m.guided {
            m.guided = true;
            let golf = world.mode == Mode::Golf;
            world.guide(if golf { &m.others } else { &[] });
            for (slot, (car, color)) in m.cars.iter().enumerate().take(sim::PLAYERS) {
                world.set_player(slot, *car, *color as u32 + 1);
            }
        }
        world.cars.clone_from(&self.bodies);
        world.driven.clone_from(&self.driven);
        world.be_dead(deaths, events);
        if std::mem::take(&mut self.doubt) {
            world.doubt();
        }
        world.patience = ((0.4 + 2.0 * self.clock.ping_ms() / 1000.0) * TICK_RATE as f32) as u32;
        // The balls of those who are done are gone.
        let players = self.room.as_ref().map_or(&[][..], |r| &r.players);
        world.guests.retain(|g| players.iter().any(|p| p.id == g.id && p.playing && p.result.is_none()));
        while let Some(news) = self.news.front() {
            if !m.settle(news, self.you, world) {
                break;
            }
            self.news.pop_front();
        }
        for (&id, track) in &self.tracks {
            let vehicle = track.ride().and_then(|r| world.traffic.vehicles.get(r as usize));
            if let Some(v) = vehicle {
                self.kinds.insert(id, v.kind.car());
            }
        }
        let speed = |v: Vec3| v.s.hypot(v.x).hypot(v.y);
        m.shown = world.guests.iter().map(|g| (g.id, g.shown(), speed(g.ball.vel))).collect();
    }

    /// Call after every step of the world.
    pub fn stepped(&mut self, world: &mut World, events: &[sim::Event]) {
        let counts = self.in_play(world.tick);
        if let Some(m) = &mut self.playing {
            m.seen = world.tick;
            m.motion.step(&world.car, world.road);
        }
        let (Some(link), Some(m)) = (&self.link, &mut self.playing) else { return };
        if !counts {
            return;
        }
        let hit = events.iter().any(|e| matches!(e, sim::Event::Hit(_)));
        m.ball_news |= events.iter().any(|e| matches!(e, sim::Event::BallTraffic(_)));
        let done = events.iter().any(|e| matches!(e, sim::Event::Holed | sim::Event::Finished));
        let ended = m.finish.is_some_and(|(tick, _)| world.tick > tick + SEND_AFTER_END);
        if !ended && let Some(play) = m.play(world, &mut self.mark, self.signals, hit || done) {
            link.play(play);
        }
        if done {
            let finish = Finish {
                ticks: world.played,
                strokes: world.strokes as u16,
                style_strokes: world.style_strokes() as u8,
                helped: self.helped,
            };
            m.finish = Some((world.tick, finish));
            link.send(ToServer::Finish(finish));
        }
    }
}
