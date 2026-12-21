//! Turns the player's requests into messages, and the server's messages into
//! a [`Session`]. Knows nothing about the engine, so tests can run it headless.

use std::{collections::HashMap, time::Instant};

use protocol::{Body, Enter, Finish, Hello, Hit, Knock, Phase, State, ToClient, ToServer};
use sim::{CarKind, TICK_RATE};

use super::{
    Player, PlayerResult, Request, Room, Session, Status,
    clock::Clock,
    link::{Event, Link},
    track::Track,
};
use crate::settings::{MatchSetup, Settings};

/// Steps between position updates: 24 per second.
const SEND_EVERY: u32 = TICK_RATE / 24;
/// Keep sending for a moment after finishing, so others see where we ended up.
const SEND_AFTER_END: u32 = TICK_RATE / 2;

pub struct Client {
    link: Option<Link>,
    base: Instant,
    clock: Clock,
    you: u8,
    room: Option<protocol::Room>,
    tracks: HashMap<u8, Track>,
    playing: Option<Match>,
    /// From others, not yet in our world.
    knocks: Vec<sim::Knock>,
    /// Extra bits for `protocol::Car::flags`: horn and siren.
    pub signals: u8,
    updated: Option<Instant>,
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
    /// How many of the world's knocks we have dealt with, and those we made.
    known: usize,
    ours: Vec<Knock>,
}

impl Match {
    fn tick(&self, server_time: f64) -> f64 {
        (server_time - self.start) * TICK_RATE as f64
    }
}

impl Default for Client {
    fn default() -> Self {
        let base = Instant::now();
        Self {
            link: None,
            base,
            clock: Clock::new(base),
            you: 0,
            room: None,
            tracks: HashMap::new(),
            playing: None,
            knocks: Vec::new(),
            signals: 0,
            updated: None,
        }
    }
}

impl Client {
    pub fn request(&mut self, request: &Request, me: &Settings, session: &mut Session) {
        session.error = None;
        let enter = match request {
            Request::Create => Enter::Create,
            Request::Join(code) => match protocol::clean_code(code) {
                Some(code) => Enter::Join(code),
                None => {
                    session.error = Some("A room code has 5 letters and numbers.".into());
                    return;
                }
            },
            Request::Leave => {
                self.reset(session);
                return;
            }
            Request::SetReady(ready) => return self.send(ToServer::Ready(*ready)),
            Request::SetColor(color) => return self.send(ToServer::Color(*color)),
            Request::SetCar(car) => return self.send(ToServer::Car(car.index())),
            Request::SetSetup(setup) => {
                return self.send(ToServer::Setup(protocol::Setup {
                    mode: setup.mode.into(),
                    seed: setup.seed,
                    density: setup.density as u8,
                }));
            }
            Request::Start => return self.send(ToServer::Start),
            Request::Rematch => return self.send(ToServer::Rematch),
        };
        self.reset(session);
        let hello = Hello { name: protocol::clean_name(&me.player_name), car: me.car.index(), enter };
        self.link = Some(Link::open(&me.server, hello, self.base));
        session.status = Status::Connecting;
    }

    fn reset(&mut self, session: &mut Session) {
        // Dropping the old link leaves its room.
        *self = Self::default();
        *session = Session { error: session.error.take(), ..Session::default() };
    }

    /// For when the program is about to exit.
    pub fn close(&mut self) {
        if let Some(link) = self.link.take() {
            link.close();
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
                Event::Welcome { you, room } => {
                    self.you = you;
                    session.reconnecting = false;
                    session.error = None;
                    begin = self.enter(room, session).or(begin);
                    for &knock in self.playing.iter().flat_map(|m| &m.ours) {
                        self.send(ToServer::Knock(knock));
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
                    ToClient::States { states, .. } => {
                        if let Some(tick) = self.tick(at) {
                            for (id, state) in states {
                                self.tracks.entry(id).or_default().push(state, tick);
                            }
                        }
                    }
                    ToClient::Knocks(knocks) => {
                        if self.playing.is_some() {
                            self.knocks.extend(knocks.into_iter().map(sim::Knock::from));
                        }
                    }
                    ToClient::Hit(id, hit) => self.tracks.entry(id).or_default().hit(hit),
                    ToClient::Notice(notice) => session.error = Some(notice.text().into()),
                    ToClient::Closed(_) => {}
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
            }
        }

        session.remotes.clear();
        session.time_left = None;
        if self.playing.as_ref().is_none_or(|m| m.over) {
            return begin;
        }
        let Some(tick) = self.tick(now) else { return begin };
        if let Some(m) = &self.playing {
            let left = |d: u32| ((d as f64 - tick) / TICK_RATE as f64).max(0.0) as f32;
            session.time_left = m.deadline.map(left);
        }
        if let Some(room) = &self.room {
            for p in room.players.iter().filter(|p| p.playing && p.id != self.you) {
                if let Some(track) = self.tracks.get_mut(&p.id) {
                    let finished = p.result.is_some_and(|r| r.holed);
                    let kind = CarKind::from_index(p.car);
                    session.remotes.extend(track.at((p.id, kind), tick, dt, finished));
                }
            }
        }
        begin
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
            seed: room.setup.seed,
            density: room.setup.density as usize,
        };
        session.room = Some(Room {
            code: room.code.clone(),
            you: self.you,
            host: room.host,
            setup,
            players: room
                .players
                .iter()
                .map(|p| Player {
                    id: p.id,
                    name: p.name.clone(),
                    color: p.color,
                    car: CarKind::from_index(p.car),
                    ready: p.ready,
                    connected: p.connected,
                    result: p.result.map(|r| PlayerResult {
                        time: r.seconds(),
                        strokes: r.finish.strokes as u32,
                        style_strokes: r.finish.style_strokes as u32,
                        score: r.total(),
                        holed: r.holed,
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
                self.knocks.clear();
                self.playing = Some(Match {
                    number,
                    start: start as f64 / 1e6,
                    deadline,
                    over: false,
                    seen: 0,
                    finish: None,
                    last_sent: 0,
                    known: 0,
                    ours: Vec::new(),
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

    /// Puts vehicles that others sent flying into our world.
    pub fn apply_knocks(&mut self, world: &mut sim::World) {
        let Some(m) = &mut self.playing else { return };
        for knock in self.knocks.drain(..) {
            world.knock(knock);
        }
        m.known = world.knocks.len();
    }

    /// Call after every step of the world.
    pub fn stepped(&mut self, world: &sim::World, events: &[sim::Event]) {
        let counts = self.in_play(world.tick);
        if let Some(m) = &mut self.playing {
            m.seen = world.tick;
        }
        let (Some(link), Some(m)) = (&self.link, &mut self.playing) else { return };
        if !counts {
            return;
        }
        for &knock in world.knocks.iter().skip(m.known) {
            m.ours.push(knock.into());
            link.send(ToServer::Knock(knock.into()));
        }
        m.known = world.knocks.len();
        let state = || {
            let mut state = State::of(world);
            let Body::Driving(car) = &mut state.body;
            car.flags |= self.signals;
            state
        };
        for event in events {
            match event {
                sim::Event::Hit(_) => link.send(ToServer::Hit(Hit {
                    tick: world.tick,
                    strokes: world.strokes as u16,
                    ball: protocol::Ball::of(&world.ball),
                })),
                sim::Event::Holed | sim::Event::Finished => {
                    let finish = Finish {
                        ticks: world.played,
                        strokes: world.strokes as u16,
                        style_strokes: world.style_strokes() as u8,
                    };
                    m.finish = Some((world.tick, finish));
                    link.send_state(state());
                    link.send(ToServer::Finish(finish));
                }
                _ => {}
            }
        }
        let ended = m.finish.is_some_and(|(tick, _)| world.tick > tick + SEND_AFTER_END);
        if world.tick - m.last_sent >= SEND_EVERY && !ended {
            m.last_sent = world.tick;
            link.send_state(state());
        }
    }
}
