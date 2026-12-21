//! What the game and the server say to each other, as small binary messages.
//!
//! The first message in each direction starts with a fixed header holding the
//! version, so even very different versions can tell each other apart. Numbers
//! on the wire are integers, so NaN and infinity can't be sent at all.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sim::TICK_RATE;

/// Raise this whenever a message, the course or the rules change.
pub const VERSION: u16 = 1;

pub const MAX_PLAYERS: usize = 4;
pub const COLORS: u8 = 4;
/// Average distance between vehicles in a lane, for each `Setup::density`.
pub const SPACINGS: [f32; 3] = [130.0, 80.0, 50.0];
pub const NAME_LENGTH: usize = 16;
pub const CODE_LENGTH: usize = 5;
/// No characters that look alike: 0 O, 1 I L, 2 Z, 5 S, 8 B.
pub const CODE_ALPHABET: &[u8] = b"ACDEFGHJKMNPQRTUVWXY34679";

/// Knocks that fit in one message.
pub const KNOCKS_AT_ONCE: usize = 40;

/// Largest message either side accepts, in bytes.
pub const MAX_TO_SERVER: usize = 256;
pub const MAX_TO_CLIENT: usize = 1024;

const MAGIC: &[u8; 3] = b"ZMR";
const HEADER: usize = MAGIC.len() + 2;

// --------------------------------------------------------------- Messages

/// The first message from the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub name: String,
    /// `sim::CarKind::index`.
    pub car: u8,
    pub enter: Enter,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Enter {
    Create,
    Join(String),
    /// Back into a room after losing the connection.
    Resume { code: String, token: Token },
}

pub type Token = [u8; 16];

/// The server's first message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Greeting {
    Welcome { you: u8, token: Token, room: Room },
    Refused(Refusal),
}

/// Why the server ended the conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    NoSuchRoom,
    RoomFull,
    ServerFull,
    /// Too late to come back, or the room is gone.
    Expired,
    /// Nobody did anything for a long time.
    Idle,
    /// Broke the rules of the protocol.
    Kicked,
    ShuttingDown,
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Refusal::NoSuchRoom => "There is no room with that code.",
            Refusal::RoomFull => "That room is full.",
            Refusal::ServerFull => "The server is full. Try again later.",
            Refusal::Expired => "You were away too long and lost your place in the room.",
            Refusal::Idle => "The room was closed because nobody was playing.",
            Refusal::Kicked => "The server closed the connection because of invalid data.",
            Refusal::ShuttingDown => "The server is restarting. Try again in a minute.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToServer {
    /// Carries the sender's clock, which comes back in `Pong`.
    Ping(u64),
    Ready(bool),
    Color(u8),
    Car(u8),
    Setup(Setup),
    Start,
    Rematch,
    Leave,
    State(State),
    Hit(Hit),
    Finish(Finish),
    Knock(Knock),
    /// Number of the latest `States` received.
    Ack(u16),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToClient {
    Pong { sent: u64, server: u64 },
    Room(Room),
    States { number: u16, states: Vec<(u8, State)> },
    Hit(u8, Hit),
    /// Vehicles sent flying, whoever did it. Every one arrives, and all of
    /// them again after a reconnect.
    Knocks(Vec<Knock>),
    Notice(Notice),
    Closed(Refusal),
}

/// A request the server turned down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Notice {
    HostOnly,
    NotReady,
    NeedPlayers,
    ColorTaken,
    NotNow,
}

impl Notice {
    pub fn text(self) -> &'static str {
        match self {
            Notice::HostOnly => "Only the host can do that.",
            Notice::NotReady => "Not everyone is ready yet.",
            Notice::NeedPlayers => "You need at least two players.",
            Notice::ColorTaken => "Someone else has that color.",
            Notice::NotNow => "You can't do that right now.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Golf,
    Race,
}

impl From<sim::Mode> for Mode {
    fn from(mode: sim::Mode) -> Self {
        match mode {
            sim::Mode::Golf => Mode::Golf,
            sim::Mode::Race => Mode::Race,
        }
    }
}

impl From<Mode> for sim::Mode {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Golf => sim::Mode::Golf,
            Mode::Race => sim::Mode::Race,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    pub mode: Mode,
    pub seed: u64,
    pub density: u8,
}

/// The whole room, sent again whenever anything in it changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub code: String,
    pub host: u8,
    pub setup: Setup,
    pub phase: Phase,
    pub players: Vec<Player>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Lobby,
    Playing {
        /// Counts up with every match in the room.
        number: u32,
        /// Server time, in microseconds, of the world's step 0.
        start: u64,
        /// Step at which the match ends, once somebody has finished.
        deadline: Option<u32>,
    },
    Results,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub id: u8,
    pub name: String,
    pub color: u8,
    /// `sim::CarKind::index`. Fixed during a match.
    pub car: u8,
    pub ready: bool,
    pub connected: bool,
    /// Part of the current match, rather than waiting for the next one.
    pub playing: bool,
    pub result: Option<Score>,
}

/// What a player reports on finishing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finish {
    /// Steps since the start of play.
    pub ticks: u32,
    pub strokes: u16,
    pub style_strokes: u8,
}

/// A final result, announced by the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    pub finish: Finish,
    /// False for players who ran out of time or left.
    pub holed: bool,
}

impl Score {
    pub fn seconds(&self) -> f32 {
        self.finish.ticks as f32 / TICK_RATE as f32
    }

    /// Lowest wins. The same formula as `sim::World::score`.
    pub fn total(&self) -> f32 {
        let strokes = self.finish.strokes.saturating_sub(self.finish.style_strokes as u16);
        self.seconds() + strokes as f32 * sim::STROKE_SECONDS
    }
}

// ----------------------------------------------------------------- Motion

/// One player at one step of the match. Centimeters and cm/s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub tick: u32,
    pub strokes: u16,
    /// Missing in a race.
    pub ball: Option<Ball>,
    pub body: Body,
}

/// What the player is doing. Later versions can add other ways to get around.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    Driving(Car),
}

impl Default for Body {
    fn default() -> Self {
        Body::Driving(Car::default())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Car {
    pub x: i16,
    pub s: i32,
    pub speed: u16,
    /// Ten-thousandths of a radian.
    pub yaw: i16,
    /// `BOOSTING` and so on.
    pub flags: u8,
}

pub const BOOSTING: u8 = 1;
pub const CRASHED: u8 = 2;
pub const HORN: u8 = 4;
pub const SIREN: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ball {
    pub x: i16,
    pub y: i16,
    pub s: i32,
    pub vx: i16,
    pub vy: i16,
    pub vs: i16,
}

/// The ball just after being struck, so others see the shot from its exact start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hit {
    pub tick: u32,
    pub strokes: u16,
    pub ball: Ball,
}

/// `sim::Knock`, exact in time and rounded to cm/s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Knock {
    pub vehicle: u16,
    pub tick: u32,
    pub x: i16,
    pub y: i16,
    pub s: i16,
}

impl From<sim::Knock> for Knock {
    fn from(k: sim::Knock) -> Self {
        Self {
            vehicle: k.vehicle.min(u16::MAX as u32) as u16,
            tick: (k.time * TICK_RATE as f32).round() as u32,
            x: cm(k.push.x) as i16,
            y: cm(k.push.y) as i16,
            s: cm(k.push.s) as i16,
        }
    }
}

impl From<Knock> for sim::Knock {
    fn from(k: Knock) -> Self {
        let push = sim::Vec3 {
            x: k.x as f32 / 100.0,
            y: k.y as f32 / 100.0,
            s: k.s as f32 / 100.0,
        };
        Self { vehicle: k.vehicle as u32, time: k.tick as f32 / TICK_RATE as f32, push }
    }
}

/// Float to integer casts in Rust saturate, and NaN becomes 0.
fn cm(meters: f32) -> f32 {
    (meters * 100.0).round()
}

impl Ball {
    pub fn of(ball: &sim::Ball) -> Self {
        Self {
            x: cm(ball.pos.x) as i16,
            y: cm(ball.pos.y) as i16,
            s: cm(ball.pos.s) as i32,
            vx: cm(ball.vel.x) as i16,
            vy: cm(ball.vel.y) as i16,
            vs: cm(ball.vel.s) as i16,
        }
    }

    pub fn position(&self) -> sim::Vec3 {
        sim::Vec3 { x: self.x as f32 / 100.0, y: self.y as f32 / 100.0, s: self.s as f32 / 100.0 }
    }

    pub fn velocity(&self) -> sim::Vec3 {
        sim::Vec3 { x: self.vx as f32 / 100.0, y: self.vy as f32 / 100.0, s: self.vs as f32 / 100.0 }
    }
}

impl State {
    pub fn of(w: &sim::World) -> Self {
        // A finished player's world stands still.
        let done = w.phase == sim::Phase::Done;
        let mut ball = (w.mode == sim::Mode::Golf).then(|| Ball::of(&w.ball));
        if let (true, Some(b)) = (done, &mut ball) {
            (b.vx, b.vy, b.vs) = (0, 0, 0);
        }
        let car = Car {
            x: cm(w.car.x) as i16,
            s: cm(w.car.s) as i32,
            speed: if done { 0 } else { cm(w.car.speed) as u16 },
            yaw: (w.car.yaw * 10_000.0).round() as i16,
            flags: if w.car.boosting && !done { BOOSTING } else { 0 }
                | if w.crashed > 0.0 { CRASHED } else { 0 },
        };
        let strokes = w.strokes.min(u16::MAX as u32) as u16;
        Self { tick: w.tick, strokes, ball, body: Body::Driving(car) }
    }
}

impl Car {
    pub fn speed(&self) -> f32 {
        self.speed as f32 / 100.0
    }

    pub fn yaw(&self) -> f32 {
        self.yaw as f32 / 10_000.0
    }

    pub fn position(&self) -> sim::Vec3 {
        sim::Vec3 { x: self.x as f32 / 100.0, y: 0.0, s: self.s as f32 / 100.0 }
    }
}

// --------------------------------------------------------------- Encoding

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The other side speaks this version instead of ours.
    Version(u16),
    Malformed,
}

impl Error {
    /// For the player, when it is the server that didn't match.
    pub fn text(self) -> &'static str {
        match self {
            Error::Version(v) if v > VERSION => {
                "Update needed: the server has a newer version. Download the latest Zoomer."
            }
            Error::Version(_) => {
                "Update needed: this server runs an older version than your game."
            }
            Error::Malformed => "That address doesn't belong to a Zoomer server.",
        }
    }
}

pub fn encode<T: Serialize>(message: &T) -> Vec<u8> {
    postcard::to_stdvec(message).expect("messages always encode")
}

/// Never panics, whatever the bytes. Leftover bytes are an error too.
fn decode<T: DeserializeOwned>(bytes: &[u8], limit: usize) -> Result<T, Error> {
    if bytes.len() > limit {
        return Err(Error::Malformed);
    }
    match postcard::take_from_bytes(bytes) {
        Ok((message, [])) => Ok(message),
        _ => Err(Error::Malformed),
    }
}

fn with_header<T: Serialize>(message: &T) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(encode(message));
    bytes
}

fn after_header(bytes: &[u8]) -> Result<&[u8], Error> {
    if bytes.len() < HEADER || &bytes[..3] != MAGIC {
        return Err(Error::Malformed);
    }
    match u16::from_le_bytes([bytes[3], bytes[4]]) {
        VERSION => Ok(&bytes[HEADER..]),
        other => Err(Error::Version(other)),
    }
}

pub fn encode_hello(hello: &Hello) -> Vec<u8> {
    with_header(hello)
}

pub fn decode_hello(bytes: &[u8]) -> Result<Hello, Error> {
    decode(after_header(bytes)?, MAX_TO_SERVER)
}

pub fn encode_greeting(greeting: &Greeting) -> Vec<u8> {
    with_header(greeting)
}

/// A server that sees another version answers with just its own header.
pub fn version_reply() -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    bytes.extend(VERSION.to_le_bytes());
    bytes
}

pub fn decode_greeting(bytes: &[u8]) -> Result<Greeting, Error> {
    let greeting = decode(after_header(bytes)?, MAX_TO_CLIENT)?;
    match &greeting {
        Greeting::Welcome { room, .. } if !room.is_sane() => Err(Error::Malformed),
        _ => Ok(greeting),
    }
}

pub fn decode_to_server(bytes: &[u8]) -> Result<ToServer, Error> {
    decode(bytes, MAX_TO_SERVER)
}

pub fn decode_to_client(bytes: &[u8]) -> Result<ToClient, Error> {
    let message = decode(bytes, MAX_TO_CLIENT)?;
    match &message {
        ToClient::Room(room) if !room.is_sane() => Err(Error::Malformed),
        _ => Ok(message),
    }
}

impl Room {
    /// Safe to use as indexes and to put on the screen.
    fn is_sane(&self) -> bool {
        self.setup.is_valid()
            && self.players.len() <= MAX_PLAYERS
            && self.players.iter().all(|p| p.color < COLORS && is_car(p.car) && p.name == clean_name(&p.name))
            && clean_code(&self.code).as_deref() == Some(&self.code)
    }
}

impl Setup {
    pub fn is_valid(&self) -> bool {
        (self.density as usize) < SPACINGS.len()
    }
}

pub fn is_car(index: u8) -> bool {
    (index as usize) < sim::CarKind::ALL.len()
}

/// Keeps letters, digits, spaces and plain punctuation. Never empty.
pub fn clean_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .take(200)
        .filter(|c| c.is_alphanumeric() || c.is_ascii_punctuation() || *c == ' ')
        .collect();
    let words: Vec<&str> = kept.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(NAME_LENGTH).collect();
    if name.is_empty() { "Player".into() } else { name.trim_end().into() }
}

/// Accepts lower case, spaces and dashes. None if it can't be a room code.
pub fn clean_code(code: &str) -> Option<String> {
    let mut clean = String::new();
    for c in code.chars().take(40).filter(|c| !c.is_whitespace() && *c != '-') {
        let c = c.to_ascii_uppercase();
        if clean.len() == CODE_LENGTH || !c.is_ascii() || !CODE_ALPHABET.contains(&(c as u8)) {
            return None;
        }
        clean.push(c);
    }
    (clean.len() == CODE_LENGTH).then_some(clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> Room {
        Room {
            code: "ACDE3".into(),
            host: 0,
            setup: Setup { mode: Mode::Golf, seed: u64::MAX, density: 2 },
            phase: Phase::Playing { number: u32::MAX, start: u64::MAX, deadline: Some(u32::MAX) },
            players: (0..4)
                .map(|id| Player {
                    id,
                    name: "ÅÅÅÅÅÅÅÅÅÅÅÅÅÅÅÅ".into(),
                    color: id,
                    car: id + 2,
                    ready: true,
                    connected: true,
                    playing: true,
                    result: Some(Score {
                        finish: Finish { ticks: u32::MAX, strokes: u16::MAX, style_strokes: 3 },
                        holed: true,
                    }),
                })
                .collect(),
        }
    }

    fn state() -> State {
        let mut w = sim::World::new(1, 80.0);
        for _ in 0..5000 {
            w.step(sim::bot::drive(&w), &mut Vec::new());
        }
        State::of(&w)
    }

    #[test]
    fn messages_survive_the_trip_and_fit_the_limits() {
        let hello = Hello {
            name: "Å".repeat(16),
            car: 5,
            enter: Enter::Resume { code: "ACDE3".into(), token: [255; 16] },
        };
        let bytes = encode_hello(&hello);
        assert!(bytes.len() < MAX_TO_SERVER);
        assert_eq!(decode_hello(&bytes), Ok(hello));

        let greeting = Greeting::Welcome { you: 3, token: [9; 16], room: room() };
        let bytes = encode_greeting(&greeting);
        assert!(bytes.len() < MAX_TO_CLIENT / 2, "{}", bytes.len());
        assert_eq!(decode_greeting(&bytes), Ok(greeting));

        let hit = Hit { tick: 9000, strokes: 2, ball: state().ball.unwrap() };
        for m in [ToServer::State(state()), ToServer::Hit(hit), ToServer::Ping(u64::MAX)] {
            let bytes = encode(&m);
            assert!(bytes.len() < 40, "{} bytes", bytes.len());
            assert_eq!(decode_to_server(&bytes), Ok(m));
        }
        let m = ToClient::States { number: 7, states: (0..3).map(|i| (i, state())).collect() };
        let knock = Knock { vehicle: 431, tick: 140_000, x: -4000, y: 2000, s: 13000 };
        assert_eq!(Knock::from(sim::Knock::from(knock)), knock);
        let m2 = ToClient::Knocks(vec![Knock { tick: u32::MAX, ..knock }; KNOCKS_AT_ONCE]);
        assert_eq!(decode_to_client(&encode(&m2)), Ok(m2));
        println!("state {} B, three {} B", encode(&state()).len(), encode(&m).len());
        assert_eq!(decode_to_client(&encode(&m)), Ok(m));
    }

    #[test]
    fn other_versions_are_told_to_update() {
        let hello = Hello { name: "A".into(), car: 0, enter: Enter::Create };
        let mut bytes = encode_hello(&hello);
        bytes[3] = 99;
        assert_eq!(decode_hello(&bytes), Err(Error::Version(99)));
        let mut reply = version_reply();
        reply[3] = 99;
        let error = decode_greeting(&reply).unwrap_err();
        assert!(error.text().starts_with("Update needed"));
        assert!(Error::Version(0).text().starts_with("Update needed"));
    }

    /// Random bytes, and valid messages with bytes changed, added and removed.
    #[test]
    fn hostile_bytes_never_panic() {
        let mut seed = 1u64;
        let mut random = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let samples = [
            encode_hello(&Hello { name: "Bob".into(), car: 1, enter: Enter::Join("ACDE3".into()) }),
            encode_greeting(&Greeting::Welcome { you: 1, token: [1; 16], room: room() }),
            encode(&ToServer::State(state())),
            encode(&ToServer::Setup(Setup { mode: Mode::Race, seed: 5, density: 1 })),
            encode(&ToClient::Room(room())),
            encode(&ToClient::States { number: 1, states: vec![(1, state()); 3] }),
        ];
        let mut accepted = 0;
        for round in 0..400_000 {
            let mut bytes: Vec<u8>;
            if round % 3 == 0 {
                bytes = (0..random() % 300).map(|_| random() as u8).collect();
                if round % 2 == 0 {
                    bytes.splice(0..0, version_reply());
                }
            } else {
                bytes = samples[random() as usize % samples.len()].clone();
                for _ in 0..1 + random() % 4 {
                    let at = random() as usize % bytes.len();
                    match random() % 4 {
                        0 => bytes[at] = 255,
                        1 => bytes.truncate(at.max(1)),
                        2 => bytes.insert(at, random() as u8),
                        _ => bytes[at] = random() as u8,
                    }
                }
            }
            let _ = decode_hello(&bytes);
            let _ = decode_to_server(&bytes).map(|_| accepted += 1);
            for room in [
                decode_to_client(&bytes).ok().and_then(|m| match m {
                    ToClient::Room(room) => Some(room),
                    _ => None,
                }),
                decode_greeting(&bytes).ok().and_then(|g| match g {
                    Greeting::Welcome { room, .. } => Some(room),
                    _ => None,
                }),
            ]
            .into_iter()
            .flatten()
            {
                assert!(room.players.len() <= MAX_PLAYERS && room.setup.is_valid());
            }
        }
        assert!(accepted > 1000, "the fuzzer must also reach valid messages");
    }

    #[test]
    fn names_and_codes_are_cleaned() {
        assert_eq!(clean_name("  Ann \u{202e}\u{0}  Lee\n"), "Ann Lee");
        assert_eq!(clean_name("\u{200b}\t"), "Player");
        assert_eq!(clean_name(&"x".repeat(500)).len(), NAME_LENGTH);
        let once = clean_name("aaaaaaaaaaaaaaa bbb");
        assert_eq!(clean_name(&once), once);
        assert_eq!(clean_code(" acd-e3 ").as_deref(), Some("ACDE3"));
        for bad in ["", "ACDE", "ACDE33", "ACDE0", "ACDEÅ"] {
            assert_eq!(clean_code(bad), None, "{bad}");
        }
    }

    #[test]
    fn broken_numbers_become_harmless() {
        let mut w = sim::World::new(1, 80.0);
        w.car.x = f32::NAN;
        w.car.s = f32::INFINITY;
        w.ball.vel.s = f32::NEG_INFINITY;
        let state = State::of(&w);
        let Body::Driving(car) = state.body;
        assert_eq!((car.x, car.s), (0, i32::MAX));
        assert!(car.position().s.is_finite() && state.ball.unwrap().velocity().s.is_finite());
    }

    #[test]
    fn the_score_matches_the_game() {
        let mut w = sim::World::new(1, 80.0);
        (w.played, w.strokes, w.style) = (14_403, 7, 2600.0);
        w.clock = w.played as f32 / TICK_RATE as f32;
        let finish = Finish { ticks: w.played, strokes: 7, style_strokes: 1 };
        assert_eq!(Score { finish, holed: true }.total(), w.score());
    }
}
