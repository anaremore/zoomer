//! What the game and the server say to each other, as small binary messages.
//!
//! The first message in each direction starts with a fixed header holding the
//! version, so even very different versions can tell each other apart. Numbers
//! on the wire are integers, so NaN and infinity can't be sent at all.

#![forbid(unsafe_code)]

mod boards;
pub mod cards;
pub mod dj;
pub mod poker;
pub mod slots;
mod chase;
mod damage;
pub mod dye;
mod foot;
mod friends;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sim::TICK_RATE;

pub use boards::{
    Ask, Board, Class, Desk, Listing, MAX_ASK, MAX_PROOF, MAX_REPLY, MAX_ROWS, Place, Query, Reply, Row, Unfit, Verdict, When,
    clean_address, decode_ask, decode_desk, decode_reply, encode_ask, encode_desk, encode_reply,
};
pub use chase::{Heist, Pursuit, Strip};
pub use damage::Damage;
pub use foot::{Act, Foot, Haunt, Wreck};
pub use friends::{
    At, INVITED_FOR, Invitation, MAX_FRIENDS, MAX_TIES, MAX_WISH, MAX_WORD, NoWay, Porch, Spot, Tie, Way, Who, Wish, Word,
    decode_porch, decode_wish, decode_word, encode_porch, encode_wish, encode_word,
};
mod lobby;
mod party;
mod putt;
mod share;
mod social;
mod tilt;
mod voice;
pub use dye::{Dyes, MAX_DYES};
pub use lobby::{
    Gate, House, WELCOME_LENGTH, clean_welcome, decode_knock, encode_knock,
    Lobbies, Lobby, MAX_LIST, MAX_LISTED, NOBODY, PASSWORD_LENGTH, Password, clean_lobby_name,
    decode_lobbies, default_lobby_name, encode_lobbies,
};
pub use party::{EVENTS, HILL_ROUNDS, Night, hill_points, OFFERS, PARTY_CUT_UP, PARTY_HOLES, Rule, Silly, Stage, points, standing, standings, total};
pub use putt::{Card, Green, Putted};
pub use share::Share;
pub use tilt::Tilt;
pub use social::{DANCES, Emote, GESTURES, Hear, LOUD, LOUD_LASTS, LOUDSPEAKER, Line, MAX_SAY, PHRASES, Say, Why, clean_say};
pub use voice::{
    EARSHOT, Flow, Listen, MAX_SPOKEN, MAX_VOICE, SPOKEN_AT_ONCE, Spoken, VOICE_FRAME, VOICE_RATE,
    Voice, decode_listen, decode_voice, encode_listen, encode_voice,
};

/// Raise this whenever a message, the course or the rules change.
pub const VERSION: u16 = 59;

/// The tag of the release this copy was built for, by GitHub. Nobody else sets it, so what is
/// built from the source has none.
pub const RELEASE: Option<&str> = option_env!("ZOOMER_RELEASE");

/// One line that tells builds apart, for `--version`. Whoever makes downloads sets ZOOMER_COMMIT.
pub fn about(program: &str) -> String {
    let commit = option_env!("ZOOMER_COMMIT").unwrap_or("unknown");
    let release = RELEASE.unwrap_or("none");
    format!("{program} {}, protocol {VERSION}, rules {}, commit {commit}, release {release}", env!("CARGO_PKG_VERSION"), sim::RULES)
}

/// The most in one lobby. How many may play together depends on what they play: see `Setup::seats`.
pub const MAX_PLAYERS: usize = sim::PLAYERS;
pub const COLORS: u8 = MAX_PLAYERS as u8;
/// By `Setup::density`.
pub use sim::SPACINGS;
/// How long a match on the endless highway goes on, in steps.
pub const CUT_UP: u32 = 5 * 60 * TICK_RATE;
/// So many sceneries the endless highway goes through, one a lap. A run can begin in any of them.
pub const SCENERIES: u8 = 6;
pub const NAME_LENGTH: usize = 16;
pub const LOBBY_NAME_LENGTH: usize = 24;
pub const CODE_LENGTH: usize = 5;
/// No characters that look alike: 0 O, 1 I L, 2 Z, 5 S, 8 B.
pub const CODE_ALPHABET: &[u8] = b"ACDEFGHJKMNPQRTUVWXY34679";

/// Vehicles and balls that fit in one message, each way. More have to wait a moment.
pub const SHOVES_AT_ONCE: usize = 8;
pub const MOVES_AT_ONCE: usize = 20;

/// Largest message either side accepts, in bytes.
pub const MAX_TO_SERVER: usize = 768;
pub const MAX_TO_CLIENT: usize = 5600;

const MAGIC: &[u8; 3] = b"ZMR";
const HEADER: usize = MAGIC.len() + 2;

// --------------------------------------------------------------- Messages

/// The first message from the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub name: String,
    /// `sim::CarKind::index`.
    pub car: u8,
    pub look: Look,
    /// Of the whole server. Not needed to come back.
    pub password: Password,
    pub enter: Enter,
}

/// What a player's driver looks like. Only the game knows what the bytes mean,
/// and it accepts any. The server just passes them on. It only looks after the colors that somebody mixed, and how their car
/// stands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look(pub Vec<u8>, pub Dyes, pub Tune);

pub const MAX_LOOK: usize = 112;

impl Look {
    pub fn is_valid(&self) -> bool {
        self.0.len() <= MAX_LOOK && self.1.0.len() <= MAX_DYES
    }

    /// Without colors that nobody may have, and with a way to stand that there is.
    pub fn tidy(mut self) -> Self {
        self.1.tidy();
        self.2 = self.2.clamped();
        self
    }
}

/// How somebody's car is set up, and 0 is how it left the factory. How it stands is only for looks, in steps. What it is
/// on is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Tune {
    /// Low, as low as that car goes, or `LIFTED`.
    pub height: u8,
    /// How far the wheels lean in at the top: a little, or lots.
    pub camber: u8,
    /// `sim::Tires::index`. In a match the server sends what counts there, whatever they have picked since it began.
    pub tires: u8,
}

impl Tune {
    /// The last step of the camber.
    pub const MOST: u8 = 2;
    /// The last step of the height: up on larger tires, for those that `lifts` names.
    pub const LIFTED: u8 = 3;

    pub fn lifts(car: sim::CarKind) -> bool {
        matches!(car, sim::CarKind::Pickup | sim::CarKind::GolfCart)
    }

    /// As it is on this car. One that can't be lifted is as high as it comes from the factory.
    pub fn on(self, car: sim::CarKind) -> Self {
        let it = self.clamped();
        Self { height: if it.height == Self::LIFTED && !Self::lifts(car) { 0 } else { it.height }, ..it }
    }

    /// The usual ones for any that there are not.
    pub fn tires(self) -> sim::Tires {
        sim::Tires::from_index(self.tires)
    }

    /// Anybody can send any number.
    pub fn clamped(self) -> Self {
        Self { height: self.height.min(Self::LIFTED), camber: self.camber.min(Self::MOST), tires: self.tires().index() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Enter {
    /// Opens a lobby that everyone on the server can see.
    Create { name: String, password: Password },
    Join { code: String, password: Password },
    /// Back into a room after losing the connection. Needs no password.
    Resume { code: String, token: Token },
    /// With the pass from a `Way`, which is good for one player, once, for a moment. Needs
    /// no password.
    Invited { code: String, pass: Token },
}

pub type Token = [u8; 16];

/// The server's first message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Greeting {
    Welcome { you: u8, token: Token, room: Room, house: House },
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
    /// This lobby is locked, and no password came along.
    NeedsPassword,
    WrongPassword,
    /// Too many wrong passwords from the same address.
    TooManyGuesses,
    /// This server only has its own lobbies.
    NoCreating,
    /// The whole server needs a password, and this wasn't it.
    ServerLocked,
    /// Lobbies here can't have a password.
    NoPasswords,
    /// An invitation that was used before, or too late.
    InvitationOver,
    /// The host asked them to go.
    LetGo,
    /// Not wanted there. It doesn't say why, or by whom.
    NoEntry,
    /// By whoever runs the server.
    Banned,
    /// The same, with why and until when: a place in `Why::ALL`, and the month from 1 and the day where the
    /// server's owner lives. Anything else is no reason, and for good. Older games don't know it, so a server
    /// only says it to a game that came in by `KNOWS`, and `Banned` to the others.
    BannedFor { why: u8, month: u8, day: u8 },
}

/// What a game adds to the address of `/play` since it knows `Refusal::BannedFor`. Older servers don't mind.
pub const KNOWS: &str = "knows=1";

pub const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

impl Refusal {
    /// As games knew it before there were reasons.
    pub fn plain(self) -> Self {
        if let Refusal::BannedFor { .. } = self { Refusal::Banned } else { self }
    }

    /// The same as `text`, with what only this one refusal knows: "Banned for insults until Jan 4."
    pub fn says(self) -> String {
        let Refusal::BannedFor { why, month, day } = self else { return self.text().into() };
        let why = Why::ALL.get(usize::from(why)).map(|w| format!(" for {}", w.name().to_lowercase())).unwrap_or_default();
        let month = MONTHS.get(usize::from(month).wrapping_sub(1)).filter(|_| (1..=31).contains(&day));
        let until = month.map(|month| format!(" until {month} {day}")).unwrap_or_default();
        format!("Banned{why}{until}. Solo still works.")
    }

    pub fn text(self) -> &'static str {
        match self {
            Refusal::NoSuchRoom => "There is no room with that code.",
            Refusal::RoomFull => "That room is full.",
            Refusal::ServerFull => "The server is full. Try again later.",
            Refusal::Expired => "You were away too long and lost your place in the room.",
            Refusal::Idle => "You were let go because nothing happened for a long time.",
            Refusal::Kicked => "The server closed the connection because of invalid data.",
            Refusal::ShuttingDown => "The server is restarting. Try again in a minute.",
            Refusal::NeedsPassword => "This lobby needs a password.",
            Refusal::WrongPassword => "That is not the password.",
            Refusal::TooManyGuesses => "Too many wrong passwords. Wait a few minutes.",
            Refusal::NoCreating => "On this server you can only join the lobbies that are there.",
            Refusal::ServerLocked => "This server needs a password.",
            Refusal::NoPasswords => "Lobbies on this server can't have a password.",
            Refusal::InvitationOver => "That invitation is over.",
            Refusal::LetGo => "You are no longer in this lobby.",
            Refusal::NoEntry => "You can't join this lobby right now.",
            Refusal::Banned | Refusal::BannedFor { .. } => "You are banned from this server. Solo still works.",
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
    Look(Look),
    Setup(Setup),
    Start,
    /// Done with the results, and back in the lobby.
    Back,
    Leave,
    Finish(Finish),
    /// Instead of that, for every hole of mini golf.
    Putted(Putted),
    /// Done with this hole, and ready for the next. In other matches: done, and in no mood to wait for bots.
    GoOn(u8),
    Play(Play),
    Say(Say),
    /// Host only: who hears whom during the match.
    Hear(Hear),
    /// Host only: computer opponents.
    Bots(Bots),
    /// Waves, dances, and so on. None ends it early.
    Emote(Option<Emote>),
    /// What somebody who isn't the host would like to play next, or nothing any more.
    Suggest(Option<Event>),
    /// Host only: begin in a moment, ready or not, or don't after all.
    Countdown(bool),
    /// Host only: out of the lobby, and not back for a while.
    Remove(u8),
    /// Host only: somebody else is the host from now on.
    MakeHost(u8),
    /// Shows the match that is running to somebody who isn't in it, or no more of it.
    Watch(bool),
    /// Everybody the player has blocked, instead of those from before. See `identity::friends::shade`.
    Shun(Vec<Shade>),
    /// The police want spikes on the road.
    Spikes,
    /// Of the rules on offer for the next event of Party Night, from whoever is asked.
    PickRule(u8),
    /// Host only: everybody goes back to the lobby. Only at a car meet, which has no end otherwise.
    CloseMeet,
    /// At the table in the casino.
    Table(cards::Wish),
    Poker(poker::Wish),
    /// At a machine.
    Slots(slots::Wish),
    /// To hear this one of `dj::SONGS` at the mall.
    Song(u8),
    /// The same with a tip, so that he does it at once. Whoever gives it pays once `Room::dj` says that he took it.
    Tip(dj::Favor),
    /// `Pong::server`, sent back at once. So the server measures by its own clock how good a connection is. Made-up
    /// ones don't count, and whoever sends none has a poor one.
    Echo(u64),
    /// Tells whoever runs the server about another player here. `Notice::Reported` is the answer.
    Complain { about: u8, why: Why },
}

/// Somebody who is blocked, so that only a server that meets them can tell who that is: it learns
/// no list of names. Different for every seat.
pub type Shade = [u8; 8];
/// So many of them can be told.
pub const MAX_SHUNNED: usize = 90;

/// What is played, without the details.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Event {
    pub mode: Mode,
    /// `sim::Road::index`.
    pub road: u8,
}

impl Event {
    /// Party Night, which has a bit of everything. No road has this number.
    pub const PARTY: Event = Event { mode: Mode::Golf, road: u8::MAX };

    pub fn is_valid(&self) -> bool {
        sim::Road::is_known(self.road) || *self == Self::PARTY
    }
}

/// What a player did, many times per second. Everything in it replaces what was
/// said before, so nothing old ever waits in a queue.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Play {
    /// Number of the latest `News` received.
    pub seen: u16,
    pub state: Option<State>,
    pub ball: Option<Report>,
    pub shoves: Vec<Shove>,
    pub hits: Vec<Hit>,
    /// Each with its mark, like the others.
    pub bumps: Vec<(u16, Bump)>,
}

/// A vehicle the player ran into, as it was right after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shove {
    /// Counts up over all of a player's shoves and hits. See `News::heard`.
    pub mark: u16,
    pub tick: u32,
    pub vehicle: u16,
    pub loose: Loose,
}

/// The player struck somebody else's ball.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hit {
    pub mark: u16,
    pub owner: u8,
    /// The ball right after. `number` and `strokes` are the latest the player had
    /// heard of: the server only takes hits on a ball nobody else got to first.
    pub report: Report,
}

/// Two players' cars ran into each other: what the one who tells it did to the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bump {
    pub tick: u32,
    /// The other player. In `News` the one who hit you.
    pub with: u8,
    /// To the right and down the road, in tens of kg m/s.
    pub push: (i16, i16),
}

impl Bump {
    pub fn of(knock: &sim::Knock) -> Self {
        let small = |v: f32| (v * 100.0).round().clamp(-32_000.0, 32_000.0) as i16;
        Self { tick: knock.tick, with: knock.on, push: (small(knock.push.0), small(knock.push.1)) }
    }

    /// In tonnes times m/s.
    pub fn push(&self) -> (f32, f32) {
        (self.push.0 as f32 / 100.0, self.push.1 as f32 / 100.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToClient {
    Pong { sent: u64, server: u64 },
    Room(Room),
    /// The match is over, and this is how everything was at the end of it. It never changes
    /// again, while the room goes on.
    Results(Room),
    News(News),
    Notice(Notice),
    Closed(Refusal),
    Chat(Line),
    /// What another player shows with their body from now on.
    Emote { from: u8, emote: Option<Emote> },
    /// How good the connection of everybody is who has been measured, the player's own too. Only when it has changed.
    Signals(Vec<(u8, Signal)>),
}

/// How good somebody's connection to the server is. For the icon beside their name, and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Signal {
    Good,
    Fair,
    /// Only then others learn how long it takes there and back, in hundredths of a second: `Signal::MOST` at most.
    Poor { tens: u8 },
}

impl Signal {
    /// A second or more, or no answer at all.
    pub const MOST: u8 = 100;
}

/// What the others did and what traffic is up to. Like `Play`, the latest only.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct News {
    pub number: u16,
    /// The latest of the player's own shoves and hits that the server has dealt
    /// with. What it says about something shoved after that is out of date.
    pub heard: u16,
    pub cars: Vec<(u8, State)>,
    /// By owner. Includes the player's own ball when somebody else hit it.
    pub balls: Vec<(u8, Report)>,
    /// The newest step in `moves`.
    pub tick: u32,
    pub moves: Vec<Move>,
    /// Whose cars are solid for the player now: a bit for each `Player::slot`.
    pub solid: u8,
    /// The same for those whose connection is as good as the player's own. On the putting course
    /// only their balls can be hit.
    pub quick: u8,
    /// The same for those in whose cars there is a seat for the player, at a meet.
    pub seats: u8,
    /// Hits by others on the player's car.
    pub bumps: Vec<Bump>,
    /// How the chase stands, if that has changed.
    pub pursuit: Option<Pursuit>,
}

/// What the server decided about a vehicle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub vehicle: u16,
    /// This many steps before `News::tick`.
    pub ago: u32,
    pub now: Now,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Now {
    Loose(Loose),
    /// Back on the rails, with this `sim::Vehicle::start`, counted from the very start of the road.
    Rails(i64),
    /// Some player drives it, so it is wherever that player is.
    Driven,
}

/// A request the server turned down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Notice {
    HostOnly,
    NotReady,
    NeedPlayers,
    ColorTaken,
    NotNow,
    /// Too many lines of chat in a short time.
    TooChatty,
    /// Whoever runs the server doesn't want it.
    NotHere,
    /// DJ Mulligan didn't take a tip.
    NoTip,
    /// There are more people in the lobby than can play it.
    TooMany,
    /// Not turned down: what was said about this player is written down.
    Reported(u8),
}

impl Notice {
    pub fn text(self) -> &'static str {
        match self {
            Notice::HostOnly => "Only the host can do that.",
            Notice::NotReady => "Not everyone is ready yet.",
            Notice::NeedPlayers => "You need at least two players.",
            Notice::ColorTaken => "Someone else has that color.",
            Notice::NotNow => "You can't do that right now.",
            Notice::NotHere => "That is not possible on this server.",
            Notice::NoTip => "He didn't take the tip. You keep your points.",
            Notice::TooMany => "Up to four can play that together.",
            Notice::Reported(_) => "Reported.",
            Notice::TooChatty => "That was a lot at once. Wait a moment.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    Golf,
    Race,
    /// One against all the others, on any course that has traffic. For the simulation it is a race.
    Getaway,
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
            Mode::Race | Mode::Getaway => sim::Mode::Race,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    pub mode: Mode,
    /// `sim::Road::index`.
    pub road: u8,
    pub seed: u64,
    pub density: u8,
    /// `sim::Harm::index`.
    pub damage: u8,
    /// `sim::Forecast::index`.
    pub weather: u8,
    /// Whether the cars of players push each other.
    pub contact: bool,
    /// Whether players can hit each other's balls in golf.
    pub balls: bool,
    /// Whether everybody drives a golf cart. Only on the putting course.
    pub carts: bool,
    pub evening: Evening,
    /// In such an event. Only the server says so.
    pub silly: Option<Silly>,
    /// Which of its sceneries the endless highway begins in, of `SCENERIES`. 0 everywhere else.
    pub begins: u8,
    /// Whether golf shows the start of the way the ball would take, to those who want to see it.
    pub aim_line: bool,
}

/// What it has to do with Party Night.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Evening {
    #[default]
    None,
    /// It is a whole one, for which the rest of the setup counts wherever it can.
    Whole,
    /// It is one event of it, and shorter than usual. Only the server says so.
    Part,
}

/// How well a computer opponent drives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Skill {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Skill {
    pub const ALL: [Skill; 3] = [Skill::Easy, Skill::Normal, Skill::Hard];

    pub fn name(self) -> &'static str {
        ["easy", "normal", "hard"][self as usize]
    }
}

/// The computer opponents that a lobby asks for. They make room for people, so there may
/// be fewer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bots {
    pub count: u8,
    pub skill: Skill,
}

/// One seat is always left for a person.
pub const MAX_BOTS: u8 = MAX_PLAYERS as u8 - 1;

/// The whole room, sent again whenever anything in it changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub code: String,
    pub name: String,
    pub locked: bool,
    /// `NOBODY` in a lobby that starts by itself.
    pub host: u8,
    pub setup: Setup,
    pub phase: Phase,
    pub players: Vec<Player>,
    pub hear: Hear,
    /// How many players fit in.
    pub seats: u8,
    pub bots: Bots,
    /// Server time, in microseconds, at which the next match starts by itself, or because the
    /// host counts down.
    pub starts: Option<u64>,
    /// During a match on the putting course.
    pub green: Option<Green>,
    /// During a match of Getaway.
    pub heist: Option<Heist>,
    /// During Party Night, and on the card at its end.
    pub night: Option<Night>,
    /// In the casino, once somebody has sat down.
    pub table: Option<cards::Table>,
    /// The other one there.
    pub poker: Option<poker::Table>,
    /// What the player this is sent to holds at it. Nobody else is told.
    pub hole: Option<[cards::Card; 2]>,
    /// How their last hands at both tables ended before the host closed a meet, the newest last. They stay, so that they also
    /// reach whoever wasn't connected just then. Each game knows which of them it has paid.
    pub settled: Vec<cards::Settled>,
    /// Whoever sits at a machine there.
    pub slots: Vec<slots::Play>,
    /// What plays at the mall.
    pub dj: Option<dj::Show>,
    /// The host closes the meet, and it ends with the hands in the casino that are on.
    pub closes: bool,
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
    /// Only in `ToClient::Results`.
    Results,
    /// After an event of Party Night, with another to come.
    Between,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub id: u8,
    /// Once they have proven it. For friends, and for muting somebody for good.
    pub who: Option<Who>,
    pub name: String,
    pub color: u8,
    /// `sim::CarKind::index`. Fixed during a match.
    pub car: u8,
    pub look: Look,
    pub ready: bool,
    pub connected: bool,
    /// Lost for more than a moment, or nothing was heard of them for minutes. A countdown
    /// goes on without them.
    pub away: bool,
    /// Still looks at the results of the last match. They are not ready before they are back.
    pub reading: bool,
    /// What they would like to play next.
    pub suggests: Option<Event>,
    /// Part of the current match, rather than waiting for the next one.
    pub playing: bool,
    /// Sees that match without being in it.
    pub watching: bool,
    /// Matches they have won since they came to this lobby.
    pub wins: u8,
    /// Their place on the grid in this match, which nobody else gets.
    pub slot: u8,
    /// The computer plays them.
    pub bot: bool,
    /// In this match, as counted by the server. With `sim::LIVES` of them they are out.
    pub deaths: u8,
    /// Of mini golf. Empty on the other courses.
    pub card: Card,
    /// Of Cut Up: the best run so far, without the one that is still going. In Getaway the points of
    /// all rounds before this one.
    pub best: u32,
    /// Of Party Night, for each event so far.
    pub points: [u8; EVENTS],
    pub result: Option<Score>,
}

/// What a player reports on finishing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finish {
    /// Steps since the start of play.
    pub ticks: u32,
    pub strokes: u16,
    pub style_strokes: u8,
    /// The computer drove for some of the time, so it is for no leaderboard.
    pub helped: bool,
}

/// A final result, announced by the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    pub finish: Finish,
    /// False for players who ran out of time or lives, or left.
    pub holed: bool,
    /// `sim::CarKind::index` of the special car they finished in, which is theirs now.
    pub won: Option<u8>,
    /// Of the best run in Cut Up, or of all rounds of Getaway. Nothing anywhere else.
    pub points: u32,
}

impl Player {
    /// Out of the match for good, and only on its card.
    pub fn has_left(&self) -> bool {
        self.playing && !self.connected && self.result.is_some()
    }
}

impl Score {
    pub fn seconds(&self) -> f32 {
        self.finish.ticks as f32 / TICK_RATE as f32
    }

    /// Whoever comes first in this order has won.
    pub fn order(&self, other: &Self, mode: Mode, road: sim::Road) -> std::cmp::Ordering {
        let score = match mode {
            // Of all the races only Cut Up and Getaway go by points.
            _ if matches!(mode, Mode::Golf | Mode::Getaway) || road == sim::Road::CutUp => self.total(road).total_cmp(&other.total(road)),
            _ => std::cmp::Ordering::Equal,
        };
        other.holed.cmp(&self.holed).then(score).then(self.finish.ticks.cmp(&other.finish.ticks))
    }

    /// Lowest wins. The same formula as `sim::World::score`.
    /// Points win wherever there are any.
    pub fn total(&self, road: sim::Road) -> f32 {
        if road == sim::Road::PuttPalace {
            // Nobody has a hundred strokes or a thousand seconds.
            return self.finish.strokes as f32 * 1000.0 + self.seconds();
        }
        if road == sim::Road::CutUp || self.points > 0 {
            return -(self.points as f32);
        }
        let strokes = self.finish.strokes.saturating_sub(self.finish.style_strokes as u16);
        self.seconds() + strokes as f32 * sim::STROKE_SECONDS
    }
}

// ----------------------------------------------------------------- Motion

/// Where a player is at one step of the match. Centimeters, cm/s and
/// thousandths of a radian throughout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub tick: u32,
    /// The vehicle they drive, or drove last: its number in `sim::World`.
    pub ride: u16,
    /// Of that vehicle.
    pub damage: Damage,
    /// How many times they have died in this match.
    pub deaths: u8,
    pub run: Run,
    pub gaze: Gaze,
    pub body: Body,
}

/// Which way somebody turns their view, compared to their car, or to how they stand: to the right and up, in fortieths
/// of a radian. A number of that size reaches all the way round.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gaze {
    pub side: i8,
    pub up: i8,
}

impl Gaze {
    const STEPS: f32 = 40.0;

    pub fn of((side, up): (f32, f32)) -> Self {
        let step = |v: f32| (v * Self::STEPS).round() as i8;
        Self { side: step(sim::wrap(side)), up: step(up) }
    }

    pub fn angles(self) -> (f32, f32) {
        (f32::from(self.side) / Self::STEPS, f32::from(self.up) / Self::STEPS)
    }
}

/// How it goes in Cut Up. Nothing anywhere else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// Counts up whenever they go again.
    pub number: u8,
    pub points: u32,
}

impl State {
    /// Along the road, in cm.
    pub fn position(&self) -> i32 {
        match self.body {
            Body::Driving(car) => car.s,
            Body::OnFoot(foot) | Body::Dying(foot, _) => foot.s,
            Body::Ghost(ghost) => ghost.foot.s,
        }
    }
}

/// What the player is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    Driving(Car),
    OnFoot(Foot),
    /// Flying out of a deadly crash, and what they drove.
    Dying(Foot, Wreck),
    Ghost(Haunt),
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
    /// Negative when rolling backwards.
    pub speed: i16,
    pub yaw: i16,
    pub drift: i16,
    /// How fast the direction of travel turns, on the map rather than compared
    /// to the road, per second.
    pub turn: i16,
    /// The same for the way the car points, which differs in a slide.
    pub spin: i16,
    /// Quarters of a m/s^2.
    pub accel: i8,
    /// Hundredths of a radian: the front wheels.
    pub steered: i8,
    /// `BOOSTING` and so on.
    pub flags: u8,
    /// Only on a bike, which otherwise nobody could tell from how it moves.
    pub stands: Option<Stands>,
    /// Only on a car that is not flat on level ground.
    pub tilt: Option<Tilt>,
}

/// How a bike stands, in hundredths of a radian.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stands {
    /// To the right.
    pub lean: i8,
    /// The front wheel in the air, or the back one below zero.
    pub pitch: i8,
}

pub const BOOSTING: u8 = 1;
pub const CRASHED: u8 = 2;
pub const HORN: u8 = 4;
pub const SIREN: u8 = 8;

/// A ball at one step of the match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub tick: u32,
    /// How many times other players have hit it, as decided by the server.
    pub number: u16,
    /// Its owner's.
    pub strokes: u16,
    pub ball: Ball,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ball {
    pub x: i16,
    pub y: i16,
    pub s: i32,
    pub vx: i16,
    pub vy: i16,
    pub vs: i16,
    pub curl: i16,
    pub teed: bool,
}

/// `sim::Loose`. Its size and weight follow from what kind of vehicle it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loose {
    pub x: i16,
    pub s: i32,
    pub yaw: i16,
    pub vx: i16,
    pub vs: i16,
    pub spin: i16,
    /// Tenths of a m/s^2.
    pub accel: i8,
    /// Twentieths of a second.
    pub wrecked: Option<u8>,
    pub air: Option<Air>,
    /// Where the driver wants to be across the road.
    pub aim: i16,
    pub empty: Option<Empty>,
}

/// Nobody sits in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Empty {
    pub damage: Damage,
    /// The place on the grid of whoever is getting in.
    pub keeper: Option<u8>,
}

/// Off the ground, or not on its wheels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Air {
    pub y: i16,
    pub rise: i16,
    pub roll: i16,
    pub roll_speed: i16,
}

/// Float to integer casts in Rust saturate, and NaN becomes 0.
fn cm(meters: f32) -> f32 {
    (meters * 100.0).round()
}

fn mrad(angle: f32) -> i16 {
    (angle * 1000.0).round() as i16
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
            curl: cm(ball.curl) as i16,
            teed: ball.teed,
        }
    }
}

impl From<Ball> for sim::Ball {
    fn from(b: Ball) -> Self {
        let m = |cm: i16| cm as f32 / 100.0;
        Self {
            pos: sim::Vec3 { x: m(b.x), y: m(b.y), s: b.s as f32 / 100.0 },
            vel: sim::Vec3 { x: m(b.vx), y: m(b.vy), s: m(b.vs) },
            curl: m(b.curl),
            teed: b.teed,
            moon: false,
        }
    }
}

impl Loose {
    /// The same with what everybody calls it, and where that is from the very start of the road.
    pub fn told(l: &sim::Loose, world: &sim::World) -> (u16, Self) {
        let loose = Self::of(l);
        (world.tag(l.vehicle as usize), Self { s: loose.s + world.base() * 100, ..loose })
    }

    /// Back from that. None if there is no such vehicle around here.
    pub fn heard(&self, tag: u16, world: &sim::World) -> Option<sim::Loose> {
        let here = Self { s: self.s.checked_sub(world.base() * 100)?, ..*self };
        here.on(&world.traffic, world.tagged(tag)? as u16)
    }

    pub fn of(l: &sim::Loose) -> Self {
        let air = Air {
            y: cm(l.body.y) as i16,
            rise: cm(l.rise) as i16,
            roll: mrad(l.roll),
            roll_speed: mrad(l.roll_speed),
        };
        Self {
            x: cm(l.body.x) as i16,
            s: cm(l.body.s) as i32,
            yaw: mrad(l.body.yaw),
            vx: cm(l.body.vx) as i16,
            vs: cm(l.body.vs) as i16,
            spin: mrad(l.body.spin),
            accel: (l.accel * 10.0).round() as i8,
            wrecked: l.wrecked.map(|t| (t * 20.0).ceil() as u8),
            air: (air != Air::default()).then_some(air),
            aim: cm(l.aim) as i16,
            empty: l.empty.map(|e| Empty { damage: Damage(e.damage), keeper: e.keeper }),
        }
    }

    /// None if there is no such vehicle.
    pub fn on(&self, traffic: &sim::Traffic, vehicle: u16) -> Option<sim::Loose> {
        let kind = traffic.vehicles.get(vehicle as usize)?.kind;
        let (half_width, _, half_length) = kind.size();
        let (m, rad) = (|cm: i16| cm as f32 / 100.0, |mrad: i16| mrad as f32 / 1000.0);
        let air = self.air.unwrap_or_default();
        Some(sim::Loose {
            vehicle: vehicle as u32,
            body: sim::Body {
                x: m(self.x),
                y: m(air.y),
                s: self.s as f32 / 100.0,
                yaw: rad(self.yaw),
                vx: m(self.vx),
                vs: m(self.vs),
                spin: rad(self.spin),
                half_width,
                half_length,
                mass: kind.mass(),
            },
            rise: m(air.rise),
            roll: rad(air.roll),
            roll_speed: rad(air.roll_speed),
            wrecked: self.wrecked.map(|t| t as f32 / 20.0),
            accel: self.accel as f32 / 10.0,
            aim: m(self.aim),
            empty: self.empty.map(|e| sim::Empty { damage: e.damage.0, keeper: e.keeper }),
        })
    }
}

impl Car {
    /// `turn` is in rad/s and `accel` in m/s^2: how it is moving right now.
    pub fn of(car: &sim::Car, turn: f32, accel: f32) -> Self {
        Self {
            x: cm(car.x) as i16,
            s: cm(car.s) as i32,
            speed: cm(car.speed) as i16,
            yaw: mrad(sim::wrap(car.yaw)),
            drift: mrad(sim::wrap(car.drift)),
            turn: mrad(turn),
            spin: mrad(car.spin),
            accel: (accel * 4.0).round() as i8,
            steered: (car.steered * 100.0).round() as i8,
            flags: if car.boosting { BOOSTING } else { 0 },
            stands: car.kind.is_bike().then(|| {
                let (b, small) = (car.balance(), |v: f32| (v * 100.0).round() as i8);
                Stands { lean: small(b.lean), pitch: small(b.pitch) }
            }),
            tilt: Tilt::of(car),
        }
    }

    /// Where it is some time later if the driver keeps doing the same, more or less.
    pub fn ahead(&self, road: sim::Road, seconds: f32) -> Pose {
        let mut p = Pose {
            x: self.x as f32 / 100.0,
            s: self.s as f32 / 100.0,
            speed: self.speed as f32 / 100.0,
            yaw: self.yaw as f32 / 1000.0,
            heading: (self.yaw as f32 + self.drift as f32) / 1000.0,
            steered: self.steered as f32 / 100.0,
            lean: self.stands.map_or(0.0, |s| s.lean as f32 / 100.0),
            pitch: self.stands.map_or(0.0, |s| s.pitch as f32 / 100.0),
            y: 0.0,
            lies: false,
            flies: false,
        };
        let (mut turn, mut accel) = (self.turn as f32 / 1000.0, self.accel as f32 / 4.0);
        let mut spin = self.spin as f32 / 1000.0;
        let forward = p.speed > 0.0;
        let mut left = seconds.clamp(0.0, MOST_AHEAD);
        while left > 0.0 {
            let dt = left.min(1.0 / 60.0);
            left -= dt;
            // Nobody turns or brakes for long, so count on it less and less.
            let keep = 1.0 - 2.5 * dt;
            (turn, spin, accel) = (turn * keep, spin * keep, accel * keep);
            p.speed += accel * dt;
            if forward != (p.speed > 0.0) {
                (p.speed, accel) = (0.0, 0.0);
            }
            let bend = road.curvature(p.s);
            let along = p.speed * p.yaw.cos() / (1.0 - bend * p.x);
            p.yaw += (turn - bend * along) * dt;
            p.heading += (spin - bend * along) * dt;
            p.x = road.keep_in(p.x + p.speed * p.yaw.sin() * dt, p.s, 0.0);
            p.s += along * dt;
        }
        (p.yaw, p.heading) = (sim::wrap(p.yaw), sim::wrap(p.heading));
        if road.tumbles() && self.stands.is_none() {
            let floor = road.floor(p.x, p.s);
            let (y, tilt) = match self.tilt {
                Some(t) => t.ahead(floor, seconds.clamp(0.0, MOST_AHEAD), false),
                None => {
                    let (on, leans) = (sim::Tilt::on(road, p.x, p.s, p.heading), tilt::leaning(turn * p.speed, accel));
                    (floor, sim::Tilt { roll: on.roll + leans.0, pitch: on.pitch + leans.1, ..on })
                }
            };
            (p.y, p.lean, p.pitch, p.lies) = (y, tilt.roll, tilt.pitch, self.tilt.is_some() && tilt.up() < 0.5);
        } else if road.tumbles() {
            p.y = road.floor(p.x, p.s);
            if let Some(t) = self.tilt {
                let (y, tilt) = t.ahead(p.y, seconds.clamp(0.0, MOST_AHEAD), true);
                p.flies = y > p.y;
                // Once it is down, all that is known is that it is on both wheels or its rider off it.
                (p.y, p.pitch) = (y, if p.flies { tilt.pitch } else { 0.0 });
            }
        }
        p
    }
}

/// Guesses further than this make no sense.
const MOST_AHEAD: f32 = 1.5;

/// A car's place and motion, in meters and radians. `heading` is the way it
/// points, the others are as in `sim::Car`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub x: f32,
    pub s: f32,
    pub speed: f32,
    pub yaw: f32,
    pub heading: f32,
    pub steered: f32,
    /// To the right, and with the nose or front wheel up.
    pub lean: f32,
    pub pitch: f32,
    /// How high a car is over the road.
    pub y: f32,
    /// On its side or roof, or about to be.
    pub lies: bool,
    /// A bike with both wheels in the air. Its `pitch` is measured from the road then, and goes all the way round.
    pub flies: bool,
}

// --------------------------------------------------------------- Encoding

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The other side speaks this version instead of ours.
    Version(u16),
    Malformed,
}

/// What the player hears then. The game offers the update next to it.
pub const NEWER: &str = "This server has a newer version than your game, so you need the update to play on it.";

impl Error {
    /// For the player, when it is the server that didn't match.
    pub fn text(self) -> &'static str {
        match self {
            Error::Version(v) if v > VERSION => NEWER,
            // Whether it does so by itself is not for us to know.
            Error::Version(_) => {
                "This server still has an older version than your game. Most update by themselves while nobody plays, so try again soon. If it stays like this, only its owner can update it."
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
    let hello: Hello = decode(after_header(bytes)?, MAX_TO_SERVER)?;
    let password = match &hello.enter {
        Enter::Create { password, .. } | Enter::Join { password, .. } => password.is_valid(),
        Enter::Resume { .. } | Enter::Invited { .. } => true,
    };
    if hello.look.is_valid() && hello.password.is_valid() && password { Ok(hello) } else { Err(Error::Malformed) }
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
        Greeting::Welcome { room, house, .. } if !room.is_sane() || !house.is_sane() => Err(Error::Malformed),
        _ => Ok(greeting),
    }
}

pub fn decode_to_server(bytes: &[u8]) -> Result<ToServer, Error> {
    let message = decode(bytes, MAX_TO_SERVER)?;
    match &message {
        ToServer::Play(p) if p.shoves.len().max(p.hits.len()).max(p.bumps.len()) > SHOVES_AT_ONCE => {
            Err(Error::Malformed)
        }
        ToServer::Look(look) if !look.is_valid() => Err(Error::Malformed),
        ToServer::Bots(bots) if bots.count > MAX_BOTS => Err(Error::Malformed),
        ToServer::Suggest(Some(event)) if !event.is_valid() => Err(Error::Malformed),
        ToServer::Shun(list) if list.len() > MAX_SHUNNED => Err(Error::Malformed),
        _ => Ok(message),
    }
}

pub fn decode_to_client(bytes: &[u8]) -> Result<ToClient, Error> {
    let message = decode(bytes, MAX_TO_CLIENT)?;
    match &message {
        ToClient::Room(room) | ToClient::Results(room) if !room.is_sane() => Err(Error::Malformed),
        ToClient::Chat(line) if !line.is_sane() => Err(Error::Malformed),
        ToClient::Emote { emote: Some(emote), .. } if !emote.is_known() => Err(Error::Malformed),
        ToClient::Signals(all) if all.len() > MAX_PLAYERS => Err(Error::Malformed),
        _ => Ok(message),
    }
}

impl Room {
    /// Whether they are at a table or a machine in the casino.
    pub fn is_seated(&self, id: u8) -> bool {
        self.table.as_ref().is_some_and(|t| t.chair_of(id).is_some()) || self.poker.as_ref().is_some_and(|t| t.seat_of(id).is_some()) || self.slots.iter().any(|p| p.player == id)
    }

    /// Safe to use as indexes and to put on the screen. A game leaves a server that sends anything else.
    pub fn is_sane(&self) -> bool {
        self.setup.is_valid()
            && self.seats as usize <= MAX_PLAYERS
            // Those who left during a match stay on its card, and others may have their seats already.
            && self.players.len() <= 2 * MAX_PLAYERS
            && self.bots.count <= MAX_BOTS
            && self.green.is_none_or(|g| usize::from(g.hole) < sim::putt::HOLES)
            && self.night.is_none_or(|n| n.is_sane())
            && self.table.as_ref().is_none_or(cards::Table::is_sane)
            && self.poker.as_ref().is_none_or(poker::Table::is_sane)
            && self.settled.len() <= cards::SETTLED && self.settled.iter().all(cards::Settled::is_sane)
            && self.slots.len() <= MAX_PLAYERS && self.slots.iter().all(slots::Play::is_sane)
            && self.dj.as_ref().is_none_or(dj::Show::is_sane)
            && self.players.iter().all(|p| p.card.is_sane() && p.suggests.is_none_or(|e| e.is_valid()))
            && self.players.iter().all(|p| p.color < COLORS && (p.slot as usize) < MAX_PLAYERS && is_car(p.car) && p.look.is_valid() && p.name == clean_name(&p.name))
            && clean_code(&self.code).as_deref() == Some(&self.code)
            && clean_lobby_name(&self.name).as_deref() == Some(&self.name)
    }
}

impl Setup {
    pub fn event(&self) -> Event {
        if self.is_party() { Event::PARTY } else { Event { mode: self.mode, road: self.road } }
    }

    pub fn is_valid(&self) -> bool {
        (self.density as usize) < SPACINGS.len()
            && sim::Road::is_known(self.road)
            && (self.damage as usize) < sim::Harm::ALL.len()
            && (self.weather as usize) < sim::Forecast::ALL.len()
            && self.begins < SCENERIES
    }

    /// A whole evening of Party Night.
    pub fn is_party(&self) -> bool {
        self.evening == Evening::Whole
    }

    /// The holes of mini golf that are played: the first, and the one after the last. As a part of an evening it
    /// is a third of them.
    pub fn holes(&self) -> (usize, usize) {
        let first = self.seed as usize % (sim::putt::HOLES / PARTY_HOLES) * PARTY_HOLES;
        if self.evening == Evening::Part { (first, first + PARTY_HOLES) } else { (0, sim::putt::HOLES) }
    }

    /// How long Cut Up goes on, in steps.
    pub fn cut_up(&self) -> u32 {
        if self.evening == Evening::Part { PARTY_CUT_UP } else { CUT_UP }
    }

    /// On the putting course.
    pub fn is_putt(&self) -> bool {
        self.road == sim::Road::PuttPalace.index()
    }

    /// On the endless highway, where whoever has the best run wins.
    pub fn is_cut_up(&self) -> bool {
        self.road == sim::Road::CutUp.index() && self.mode != Mode::Getaway
    }

    /// On that road, for its points or for a chase.
    pub fn is_on_highway(&self) -> bool {
        self.road == sim::Road::CutUp.index()
    }

    /// Without an engine, a few rounds in a row, in whatever the server draws.
    pub fn is_downhill(&self) -> bool {
        self.road == sim::Road::Downhill.index()
    }

    /// In front of the mall or the casino, where nobody wins, nothing ends and people come and go.
    pub fn is_meet(&self) -> bool {
        sim::Road::from_index(self.road).is_meet()
    }

    /// Whether there is a table to play cards at.
    pub fn has_table(&self) -> bool {
        self.road == sim::Road::Casino.index()
    }

    /// How many may play it together. Six cars fill two rows of a race. Everything else is made for four: the tees, the
    /// robber's odds, the tables, and what a meet has room for.
    pub fn seats(&self) -> u8 {
        let plain = self.mode == Mode::Race && self.evening == Evening::None && !self.is_putt() && !self.is_cut_up() && !self.is_meet();
        if plain || self.is_downhill() { MAX_PLAYERS as u8 } else { 4 }
    }

    /// One robber, and everybody else is the police. That works on the endless highway as well, between two
    /// places where it is closed.
    pub fn is_getaway(&self) -> bool {
        self.mode == Mode::Getaway && sim::Road::CHASES.iter().any(|r| r.index() == self.road)
    }

    /// Whether everybody gets a golf cart, whatever they chose.
    pub fn in_carts(&self) -> bool {
        self.is_putt() && self.carts
    }

    /// What everybody gets to drive, if it isn't what they chose.
    pub fn hands_out(&self) -> Option<sim::CarKind> {
        if self.in_carts() { Some(sim::CarKind::GolfCart) } else { sim::Road::from_index(self.road).only() }
    }

    /// Meters between vehicles in a lane.
    pub fn spacing(&self) -> f32 {
        self.silly.and_then(Silly::spacing).unwrap_or(SPACINGS[usize::from(self.density).min(SPACINGS.len() - 1)])
    }

    /// What it turns out to be like out there.
    pub fn sky(&self) -> sim::Weather {
        if self.silly.is_some_and(|s| s.rule == Rule::Ice) {
            return sim::Weather::Ice;
        }
        sim::Forecast::from_index(self.weather).decide(self.seed)
    }

    /// Who has which place on the tees of a match of so many, on the putting course.
    pub fn row(&self, players: usize) -> sim::putt::Row {
        sim::putt::Row::new(self.seed, players, self.in_carts())
    }

    /// The same without what makes no sense: mini golf is never a race, and has no traffic. The
    /// endless highway has the traffic it has, in clear weather, and there one crash is enough.
    pub fn tidy(mut self) -> Self {
        // Only the highway has more than one place to begin in, and an evening always takes the first.
        if !self.is_on_highway() || self.evening != Evening::None {
            self.begins = 0;
        }
        if self.is_party() {
            return Self { mode: Mode::Golf, road: 0, silly: None, ..self };
        }
        if self.is_cut_up() {
            return Self { mode: Mode::Race, density: 2, damage: sim::Harm::Off.index(), weather: 0, balls: true, carts: true, aim_line: true, ..self };
        }
        if self.is_downhill() {
            // Bumping into each other is half of it, and there is no time to mend anything.
            let mode = if self.mode == Mode::Golf { Mode::Golf } else { Mode::Race };
            return Self { mode, density: SPACINGS.len() as u8 - 1, damage: sim::Harm::Off.index(), weather: 0, contact: true, balls: true, carts: true, ..self };
        }
        if self.is_meet() {
            return Self { mode: Mode::Race, density: SPACINGS.len() as u8 - 1, damage: sim::Harm::Normal.index(), balls: true, carts: true, aim_line: true, ..self };
        }
        if self.is_getaway() {
            // Without anybody in the way, or with cars that go through each other, there is nothing to it.
            return Self { density: self.density.min(2), damage: sim::Harm::Normal.index(), contact: true, balls: true, carts: true, aim_line: true, ..self };
        }
        if !self.is_putt() {
            // Down a quarry nobody can turn round.
            return Self { mode: if self.mode == Mode::Getaway { Mode::Race } else { self.mode }, ..self };
        }
        Self { mode: Mode::Golf, density: SPACINGS.len() as u8 - 1, ..self }
    }
}

pub fn is_car(index: u8) -> bool {
    sim::CarKind::EVERY.get(index as usize).is_some_and(|car| car.spot().is_some())
}

/// Keeps letters, digits, spaces and plain punctuation. Never empty.
pub fn clean_name(name: &str) -> String {
    tidy(name, NAME_LENGTH).unwrap_or("Player".into())
}

fn tidy(name: &str, length: usize) -> Option<String> {
    let kept: String = name
        .chars()
        .take(200)
        .filter(|c| c.is_alphanumeric() || c.is_ascii_punctuation() || *c == ' ')
        .collect();
    let words: Vec<&str> = kept.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(length).collect();
    (!name.is_empty()).then(|| name.trim_end().into())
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
            name: "Å".repeat(LOBBY_NAME_LENGTH),
            locked: true,
            host: 0,
            setup: Setup { mode: Mode::Golf, road: 1, seed: u64::MAX, density: 2, damage: 2, weather: 2, contact: true, balls: true, carts: true, evening: Evening::Part, silly: Some(Silly { rule: Rule::IceCream, leader: 255 }), begins: 0, aim_line: true },
            phase: Phase::Playing { number: u32::MAX, start: u64::MAX, deadline: Some(u32::MAX) },
            // Four who play and leave, and as many who take their seats.
            players: (0..2 * MAX_PLAYERS as u8)
                .map(|id| Player {
                    id,
                    who: Some([255; 16]),
                    name: "ÅÅÅÅÅÅÅÅÅÅÅÅÅÅÅÅ".into(),
                    color: id % COLORS,
                    car: id % 4 + 2,
                    look: Look(vec![255; MAX_LOOK], Dyes(vec![(255, [255; 3]); MAX_DYES]), Tune { height: 255, camber: 255, tires: 255 }),
                    ready: true,
                    connected: true,
                    away: true,
                    reading: true,
                    suggests: Some(Event { mode: Mode::Race, road: 1 }),
                    playing: true,
                    watching: true,
                    wins: 255,
                    slot: id % MAX_PLAYERS as u8,
                    bot: true,
                    deaths: 255,
                    card: Card { holes: 9, strokes: [10; 9], sunk: true, spent: u32::MAX, eager: true },
                    best: u32::MAX,
                    points: [255; EVENTS],
                    result: Some(Score {
                        finish: Finish { ticks: u32::MAX, strokes: u16::MAX, style_strokes: 3, helped: true },
                        holed: true,
                        won: None,
                        points: u32::MAX,
                    }),
                })
                .collect(),
            hear: Hear::Nearby,
            seats: MAX_PLAYERS as u8,
            bots: Bots { count: 3, skill: Skill::Hard },
            starts: Some(u64::MAX),
            green: Some(Green { hole: 8, since: u32::MAX, until: u32::MAX }),
            heist: Some(Heist { round: 7, of: 8, robber: 3 }),
            hole: Some([cards::Card(51); 2]),
            settled: vec![cards::Settled { round: u32::MAX, paid: -(poker::TOP as i32) }; cards::SETTLED],
            slots: vec![slots::Play { player: u8::MAX, machine: sim::casino::DOLLAH as u8, pull: u32::MAX, stops: [u8::MAX; 3], bunker: Some(slots::Bunker { dig: 2, won: 36, picked: Some((2, [slots::Find::Ball; 3])), until: u32::MAX }), last: Some((u32::MAX, 36)), roll: Some(slots::Roll { hits: 2, at: 9, from: 8, hard: true, until: u32::MAX }) }; MAX_PLAYERS],
            dj: Some(dj::Show { now: dj::Wish { song: 9, player: u8::MAX }, quiet: true, since: u32::MAX, tip: Some(dj::Tip { player: u8::MAX, favor: dj::Favor::Play(9), at: u32::MAX }), woke: Some(u32::MAX), next: vec![dj::Wish { song: 9, player: u8::MAX }; MAX_PLAYERS] }),
            closes: true,
            poker: Some(poker::Table {
                last: vec![(u8::MAX, cards::Settled { round: u32::MAX, paid: -(poker::TOP as i32) }); 3 * MAX_PLAYERS],
                round: u32::MAX,
                stage: poker::Stage::Bets { turn: Some(3) },
                until: u32::MAX,
                board: vec![cards::Card(51); 5],
                dead: poker::TOP,
                button: 3,
                raises: 3,
                step: poker::TOP,
                seats: [Some(poker::Seat {
                    player: 255,
                    bot: true,
                    stack: poker::TOP,
                    bet: poker::TOP,
                    put: poker::TOP,
                    plays: true,
                    did: poker::Did::AllIn,
                    shown: Some([cards::Card(51); 2]),
                    paid: i32::try_from(poker::TOP).unwrap(),
                }); 4],
            }),
            table: Some(cards::Table {
                last: vec![(u8::MAX, cards::Settled { round: u32::MAX, paid: -(poker::TOP as i32) }); 3 * MAX_PLAYERS],
                round: u32::MAX,
                stage: cards::Stage::Turn { chair: 3, hand: 1 },
                until: u32::MAX,
                dealer: vec![cards::Card(51); 12],
                hidden: true,
                chairs: std::array::from_fn(|i| {
                    let hand = cards::Hand { cards: vec![cards::Card(51); 12], stake: 1000, done: true };
                    Some(cards::Chair { player: i as u8, bet: 500, hands: vec![hand; 2], paid: -2000 })
                }),
            }),
            night: Some(Night {
                event: 4,
                events: EVENTS as u8,
                plan: [Event { mode: Mode::Race, road: 7 }; EVENTS],
                stage: Stage::Picking { until: u64::MAX, picker: 255, offers: [Some(Rule::IceCream); OFFERS] },
            }),
        }
    }

    fn house() -> House {
        House { name: "𠀀".repeat(LOBBY_NAME_LENGTH), welcome: "𠀀".repeat(WELCOME_LENGTH), ..House::default() }
    }

    fn spot() -> Spot {
        Spot::Room { code: "ACDE3".into(), name: "𠀀".repeat(LOBBY_NAME_LENGTH), playing: true, locked: true, players: 4, seats: 4 }
    }

    fn line() -> Line {
        Line { number: u32::MAX, from: 3, name: "Å".repeat(16), color: 3, say: Say::Text("🙂".repeat(MAX_SAY)) }
    }

    fn gaze() -> Gaze {
        Gaze { side: i8::MIN, up: i8::MIN }
    }

    /// A car in the middle of a drive.
    fn state() -> State {
        static ONCE: std::sync::OnceLock<State> = std::sync::OnceLock::new();
        ONCE.get_or_init(|| {
            let mut w = sim::World::new(1, 80.0);
            for _ in 0..5000 {
                w.step(sim::bot::drive(&w), &mut Vec::new());
            }
            State { tick: w.tick, ride: 400, damage: Damage(w.car.damage), deaths: 0, run: Run { number: 255, points: u32::MAX }, gaze: gaze(), body: Body::Driving(Car::of(&w.car, 0.4, -9.0)) }
        })
        .clone()
    }

    /// Everything broken as badly as can be.
    fn ruin() -> Damage {
        Damage(sim::Damage::from_levels([sim::WORST; sim::PARTS], true))
    }

    /// The largest there can be.
    fn on_foot() -> State {
        let foot = Foot {
            x: i16::MIN,
            y: i16::MIN,
            s: i32::MIN,
            yaw: i16::MIN,
            vx: i16::MIN,
            vy: i16::MIN,
            vs: i16::MIN,
            act: Act::Entering(u16::MAX),
            since: 255,
        };
        State { tick: u32::MAX, ride: u16::MAX, damage: ruin(), deaths: 255, run: Run { number: 255, points: u32::MAX }, gaze: gaze(), body: Body::Ghost(Haunt { foot, since: u32::MAX, on: Some(u16::MAX) }) }
    }

    fn report() -> Report {
        let ball = Ball { x: -900, y: 80, s: 2500_00, vx: 700, vy: -300, vs: 9000, curl: 300, teed: false };
        Report { tick: 40_000, number: 3, strokes: 5, ball }
    }

    /// The largest there can be.
    fn loose() -> Loose {
        let air = Air { y: i16::MIN, rise: i16::MIN, roll: i16::MIN, roll_speed: i16::MIN };
        Loose {
            x: i16::MIN,
            s: i32::MIN,
            yaw: i16::MIN,
            vx: i16::MIN,
            vs: i16::MIN,
            spin: i16::MIN,
            accel: -80,
            wrecked: Some(255),
            air: Some(air),
            aim: i16::MIN,
            empty: Some(Empty { damage: ruin(), keeper: Some(3) }),
        }
    }

    fn play() -> Play {
        let shove = Shove { mark: u16::MAX, tick: u32::MAX, vehicle: 400, loose: loose() };
        let hit = Hit { mark: u16::MAX, owner: 3, report: report() };
        Play {
            seen: u16::MAX,
            state: Some(state()),
            ball: Some(report()),
            shoves: vec![shove; SHOVES_AT_ONCE],
            hits: vec![hit; 3],
            bumps: vec![(u16::MAX, bump()); 3],
        }
    }

    fn news() -> News {
        News {
            number: u16::MAX,
            heard: u16::MAX,
            cars: (0..3).map(|i| (i, if i == 1 { on_foot() } else { state() })).collect(),
            balls: (0..4).map(|i| (i, report())).collect(),
            tick: u32::MAX,
            moves: vec![Move { vehicle: 400, ago: 300, now: Now::Loose(loose()) }; MOVES_AT_ONCE],
            solid: u8::MAX,
            quick: u8::MAX,
            seats: u8::MAX,
            bumps: vec![bump(); 6],
            pursuit: Some(Pursuit {
                van: Some(i32::MIN),
                spikes: Some(Strip { s: i32::MIN, left: true, since: u32::MAX, used: true }),
                place: (i16::MIN, i32::MIN),
                unknown: u32::MAX,
                points: [u16::MAX; sim::PLAYERS],
                ..Pursuit::default()
            }),
        }
    }

    fn bump() -> Bump {
        Bump { tick: u32::MAX, with: 200, push: (i16::MIN, i16::MIN) }
    }

    /// Everybody in a match is told where the highway begins, so only what it has may be said, and only there.
    #[test]
    fn only_the_highway_begins_somewhere_else() {
        let highway = Setup { mode: Mode::Race, road: sim::Road::CutUp.index(), seed: 5, density: 1, damage: 0, weather: 0, contact: false, balls: true, carts: true, evening: Evening::None, silly: None, begins: SCENERIES - 1, aim_line: true };
        assert!(highway.is_valid() && highway.tidy().begins == SCENERIES - 1);
        assert!(!Setup { begins: SCENERIES, ..highway }.is_valid());
        assert_eq!(Setup { mode: Mode::Getaway, ..highway }.tidy().begins, SCENERIES - 1);
        assert_eq!(Setup { road: 0, ..highway }.tidy().begins, 0);
        // As one event of an evening it is the same for every room.
        assert_eq!(Setup { evening: Evening::Part, ..highway }.tidy().begins, 0);
        assert_eq!(decode::<Setup>(&encode(&highway), 64).ok(), Some(highway));
    }

    /// A game of 0.5.1 reads every refusal it knew as before, and never gets the new one.
    #[test]
    fn a_ban_says_why_and_until_when_to_games_that_know_how() {
        assert_eq!(encode(&ToClient::Closed(Refusal::Banned)), [5, 16]);
        let why = Refusal::BannedFor { why: 1, month: 1, day: 4 };
        assert_eq!((encode(&ToClient::Closed(why)), why.plain(), Refusal::LetGo.plain()), (vec![5, 17, 1, 1, 4], Refusal::Banned, Refusal::LetGo));
        assert_eq!(why.says(), "Banned for insults until Jan 4. Solo still works.");
        assert_eq!(Refusal::BannedFor { why: 4, month: 0, day: 0 }.says(), "Banned for spoiling the game. Solo still works.");
        // Whatever a server makes up, it is a sentence.
        assert_eq!(Refusal::BannedFor { why: 200, month: 13, day: 40 }.says(), "Banned. Solo still works.");
        assert_eq!(Refusal::Banned.says(), Refusal::Banned.text());
    }

    #[test]
    fn messages_survive_the_trip_and_fit_the_limits() {
        let hello = Hello {
            name: "Å".repeat(16),
            car: 5,
            look: Look(vec![255; MAX_LOOK], Dyes(vec![(255, [255; 3]); MAX_DYES]), Tune { height: 255, camber: 255, tires: 255 }),
            password: Password("🙂".repeat(PASSWORD_LENGTH)),
            enter: Enter::Resume { code: "ACDE3".into(), token: [255; 16] },
        };
        let bytes = encode_hello(&hello);
        assert!(bytes.len() < MAX_TO_SERVER);
        assert_eq!(decode_hello(&bytes), Ok(hello.clone()));
        let password = Password("Å".repeat(PASSWORD_LENGTH));
        let hello = Hello { enter: Enter::Create { name: "Å".repeat(LOBBY_NAME_LENGTH), password }, ..hello };
        let bytes = encode_hello(&hello);
        assert!(bytes.len() < MAX_TO_SERVER, "{}", bytes.len());
        assert_eq!(decode_hello(&bytes), Ok(hello));

        let greeting = Greeting::Welcome { you: 3, token: [9; 16], room: room(), house: house() };
        let bytes = encode_greeting(&greeting);
        assert!(bytes.len() < MAX_TO_CLIENT - 100, "{}", bytes.len());
        assert_eq!(decode_greeting(&bytes), Ok(greeting));

        let ill = |change: fn(&mut slots::Play)| {
            let mut room = room();
            change(&mut room.slots[0]);
            decode_to_client(&encode(&ToClient::Room(room))) == Err(Error::Malformed)
        };
        assert!(ill(|p| p.roll.as_mut().unwrap().at = 10) && ill(|p| p.last = Some((1, 1000))) && ill(|p| p.machine = u8::MAX) && ill(|p| p.bunker.as_mut().unwrap().dig = 3));

        let wild = ToServer::Suggest(Some(Event { mode: Mode::Race, road: 200 }));
        assert_eq!(decode_to_server(&encode(&wild)), Err(Error::Malformed));
        for m in [ToServer::Play(play()), ToServer::Ping(u64::MAX), ToServer::Echo(u64::MAX), ToServer::Look(Look(vec![9; MAX_LOOK], Dyes(vec![(1, [9; 3]); MAX_DYES]), Tune::default())), ToServer::Say(line().say)] {
            assert_eq!(decode_to_server(&encode(&m)), Ok(m));
        }
        let many = Look(vec![], Dyes(vec![(1, [9; 3]); MAX_DYES + 1]), Tune::default());
        assert_eq!(decode_to_server(&encode(&ToServer::Look(many))), Err(Error::Malformed));
        let much = Look(vec![9; MAX_LOOK + 1], Dyes::default(), Tune::default());
        assert_eq!(decode_to_server(&encode(&ToServer::Look(much.clone()))), Err(Error::Malformed));
        let hello = Hello { name: "A".into(), car: 0, look: much, password: Password::default(), enter: Enter::Join { code: String::new(), password: Password::default() } };
        assert_eq!(decode_hello(&encode_hello(&hello)), Err(Error::Malformed));
        let m = ToClient::News(news());
        assert_eq!(decode_to_client(&encode(&m)), Ok(m));
        let m = ToClient::Chat(line());
        assert_eq!(decode_to_client(&encode(&m)), Ok(m));
        let signals = |count: usize| ToClient::Signals(vec![(3, Signal::Poor { tens: Signal::MOST }); count]);
        assert_eq!(decode_to_client(&encode(&signals(MAX_PLAYERS))), Ok(signals(MAX_PLAYERS)));
        assert_eq!(decode_to_client(&encode(&signals(MAX_PLAYERS + 1))), Err(Error::Malformed));
        for say in [Say::Text("a\nb".into()), Say::Text("x".repeat(MAX_SAY + 1)), Say::Phrase(99)] {
            let m = ToClient::Chat(Line { say, ..line() });
            assert_eq!(decode_to_client(&encode(&m)), Err(Error::Malformed));
        }
        let usual = Play { state: Some(state()), ..Play::default() };
        let size = encode(&ToServer::Play(usual)).len();
        println!("usual update {size} B, ball {} B", encode(&report()).len());
        // Two dented parts are 3 of these, the run of Cut Up and where somebody looks are 2 each, and that a car is not
        // tilted is 1.
        assert!(size < 40, "{size}");
        let many = Play { shoves: vec![play().shoves[0]; SHOVES_AT_ONCE + 1], ..Play::default() };
        assert!(decode_to_server(&encode(&ToServer::Play(many))).is_err());

        // The whole list of friends and the largest letter have to get through.
        for wish in [
            Wish::Ties { name: "Å".repeat(NAME_LENGTH), hidden: true, ties: vec![[255; 16]; MAX_TIES] },
            Wish::Meet(vec![9; MAX_PROOF]),
            Wish::Post(vec![9; MAX_PROOF + 100]),
        ] {
            assert_eq!(decode_wish(&encode_wish(&wish)), Ok(wish));
        }
        let many = Wish::Ties { name: "A".into(), hidden: true, ties: vec![[255; 16]; MAX_TIES + 1] };
        assert!(decode_wish(&encode_wish(&many)).is_err());
        let place = spot();
        for word in [Word::Letter(vec![9; MAX_PROOF + 100]), Word::Here { tie: [1; 16], who: [2; 16], name: "Å".repeat(NAME_LENGTH), place }] {
            assert_eq!(decode_word(&encode_word(&word)), Ok(word));
        }

        // Other versions hear who is behind.
        let hello = Hello { name: "A".into(), car: 0, look: Look::default(), password: Password::default(), enter: Enter::Join { code: String::new(), password: Password::default() } };
        let mut bytes = encode_hello(&hello);
        bytes[3] = 99;
        assert_eq!(decode_hello(&bytes), Err(Error::Version(99)));
        let mut reply = version_reply();
        reply[3] = 99;
        let error = decode_greeting(&reply).unwrap_err();
        assert_eq!(error.text(), NEWER);
        assert!(Error::Version(0).text().contains("older version than your game"));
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
            encode_hello(&Hello { name: "Bob".into(), car: 1, look: Look(vec![7; 35], Dyes(vec![(0, [7; 3])]), Tune { height: 2, camber: 1, tires: 3 }), password: Password("abc".into()), enter: Enter::Join { code: "ACDE3".into(), password: Password("abc".into()) } }),
            encode_greeting(&Greeting::Welcome { you: 1, token: [1; 16], room: room(), house: house() }),
            encode_knock(&Password("abc".into())),
            encode_lobbies(&Lobbies { lobbies: vec![Lobby { code: "ACDE3".into(), name: "Coast".into(), mode: Mode::Golf, road: 1, players: 2, bots: 1, seats: 3, playing: false, locked: true, permanent: false }; 3], house: house(), may_create: true, ..Lobbies::default() }),
            encode(&ToServer::Play(play())),
            encode(&ToServer::Setup(Setup { mode: Mode::Race, road: 0, seed: 5, density: 1, damage: 0, weather: 0, contact: false, balls: true, carts: true, evening: Evening::None, silly: None, begins: 0, aim_line: true })),
            encode(&ToClient::Room(room())),
            encode(&ToClient::Results(room())),
            encode(&ToServer::Suggest(Some(Event { mode: Mode::Race, road: 1 }))),
            encode(&ToClient::News(news())),
            encode(&ToClient::Chat(Line { say: Say::Text("Zoë: 你好 🙂".into()), ..line() })),
            encode(&ToServer::Say(Say::Text("Zoë: 你好 🙂".into()))),
            encode(&ToClient::Emote { from: 1, emote: Some(Emote::Dance(4)) }),
            encode(&ToClient::Signals(vec![(0, Signal::Good), (1, Signal::Fair), (2, Signal::Poor { tens: 24 })])),
            encode_wish(&Wish::Ties { name: "Bob".into(), hidden: false, ties: vec![[7; 16]; 3] }),
            encode_wish(&Wish::At(At::Seat { code: "ACDE3".into(), token: [1; 16] })),
            encode_word(&Word::Here { tie: [7; 16], who: [8; 16], name: "Zoë".into(), place: spot() }),
        ];
        let mut accepted = 0;
        for round in 0..40_000 {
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
            let _ = decode_lobbies(&bytes);
            let _ = decode_wish(&bytes);
            if let Ok(Word::Here { name, place: Spot::Room { code, seats, .. }, .. }) = decode_word(&bytes) {
                assert!(name == clean_name(&name) && clean_code(&code) == Some(code) && usize::from(seats) <= MAX_PLAYERS);
            }
            let _ = decode_to_server(&bytes).map(|_| accepted += 1);
            for room in [
                decode_to_client(&bytes).ok().and_then(|m| match m {
                    ToClient::Room(room) | ToClient::Results(room) => Some(room),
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
                assert!(room.players.len() <= 2 * MAX_PLAYERS && room.setup.is_valid());
            }
        }
        assert!(accepted > 100, "the fuzzer must also reach valid messages");
    }

    #[test]
    fn the_score_matches_the_game() {
        let mut w = sim::World::new(1, 80.0);
        (w.played, w.strokes, w.style) = (14_403, 7, 2600.0);
        w.clock = w.played as f32 / TICK_RATE as f32;
        let finish = Finish { ticks: w.played, strokes: 7, style_strokes: 1, helped: false };
        assert_eq!(Score { finish, holed: true, won: None, points: 0 }.total(w.road), w.score());
        let mut w = w.with_road(sim::Road::PuttPalace);
        let round = w.putt.as_mut().unwrap();
        (round.card, round.spent) = ([2; 9], 9000);
        let finish = Finish { ticks: 9000, strokes: 18, style_strokes: 0, helped: false };
        assert_eq!(Score { finish, holed: true, won: None, points: 0 }.total(w.road), w.score());
    }
}
