//! The leaderboards, on a connection of their own, so that nothing about them ever waits
//! in front of a match.
//!
//! The server says `Desk` first. After that it answers every `Ask` with one `Reply`, except
//! that a round handed in may get two: that it waits for its turn, and how that went.

use serde::{Deserialize, Serialize};

use crate::{Error, MAX_FRIENDS, Mode, PASSWORD_LENGTH, Password, SPACINGS, Token, Who, after_header, clean_code, clean_name, decode, with_header};

/// Room for one signature with its public key.
pub const MAX_PROOF: usize = 5300;
/// Largest question: a round and a card, both signed.
pub const MAX_ASK: usize = sim::MOST_BYTES + 2 * MAX_PROOF + 200;
/// Largest answer: a round.
pub const MAX_REPLY: usize = sim::MOST_BYTES + 200;
/// Rows in one answer.
pub const MAX_ROWS: usize = 100;

/// Results that can be compared with each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Board {
    /// Played alone and proven by its replay. If not, it is on the word of the server that
    /// ran the match.
    pub solo: bool,
    /// `sim::rules_of` the vehicle at the time.
    pub rules: u16,
    /// `sim::Road::index`.
    pub road: u8,
    pub mode: Mode,
    /// Index into `SPACINGS`.
    pub density: u8,
    /// `sim::Harm::index`.
    pub damage: u8,
    /// `sim::Weather::index`: what it was, not what was asked for.
    pub weather: u8,
}

impl Board {
    pub fn is_valid(&self) -> bool {
        // Getaway is not among these yet: this is what keeps it off the boards.
        let known = match sim::Road::from_index(self.road) {
            // These only alone, and there is one way to play each.
            sim::Road::PuttPalace => self.solo && self.mode == Mode::Golf && self.density == sim::NO_TRAFFIC,
            sim::Road::CutUp => self.solo && self.mode == Mode::Race && (self.density, self.damage, self.weather) == (2, sim::Harm::Off.index(), 0),
            sim::Road::Downhill => self.solo && self.mode == Mode::Race && (self.density, self.damage, self.weather) == (sim::NO_TRAFFIC, sim::Harm::Off.index(), 0),
            road => sim::Road::ALL.contains(&road) && road.index() == self.road,
        };
        self.mode != Mode::Getaway
            && known
            && (self.density as usize) < SPACINGS.len()
            && (self.damage as usize) < sim::Harm::ALL.len()
            && (self.weather as usize) < sim::Weather::ALL.len()
    }

    /// What ranks a round on it, the lowest is best.
    pub fn score(&self, claim: &sim::Outcome) -> u32 {
        let road = sim::Road::from_index(self.road);
        // Nothing else about it matters for that.
        sim::Setup { road, mode: self.mode.into(), density: 0, car: Default::default(), harm: Default::default(), weather: Default::default(), tires: Default::default(), seed: 0 }.score(claim)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum When {
    Always,
    /// See `identity::boards::week_of`.
    Week(u32),
}

/// Who is ranked against whom. Motorcycles fit between two lanes, so they never stand among cars.
/// Vehicles by `sim::CarKind::index`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Class {
    #[default]
    Cars,
    Bikes,
    /// Only results with this one vehicle.
    One(u8),
}

impl Class {
    /// Every result is in one of these.
    pub const BOTH: [Self; 2] = [Self::Cars, Self::Bikes];

    /// The one of `BOTH` that this vehicle is in.
    pub fn of(car: u8) -> Self {
        if sim::CarKind::from_index(car).is_bike() { Self::Bikes } else { Self::Cars }
    }

    /// The version of the rules that counts for it now.
    pub fn rules(self) -> u16 {
        let bikes = self == Self::Bikes || matches!(self, Self::One(car) if Self::of(car) == Self::Bikes);
        if bikes { sim::BIKE_RULES } else { sim::RULES }
    }

    pub fn has(self, car: u8) -> bool {
        self == Self::One(car) || self == Self::of(car)
    }

    fn is_valid(self) -> bool {
        if let Self::One(car) = self { crate::is_car(car) } else { true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    pub board: Board,
    pub when: When,
    pub class: Class,
    /// The whole ID of whoever asks, to find their own row. Never shown to anybody.
    pub me: Option<[u8; 32]>,
    /// Only those in `Ask::Board`, and whoever asks.
    pub friends: bool,
}

/// The best result of one player.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub rank: u32,
    /// Of the record, for watching it or for striking it.
    pub number: u64,
    /// Empty for those who hide it, and then `tag` is zero.
    pub name: String,
    /// The start of the player's ID, to tell namesakes apart.
    pub tag: [u8; 4],
    pub car: u8,
    pub ticks: u32,
    pub strokes: u16,
    pub style_strokes: u8,
    /// The server still has the round, to watch.
    pub replay: bool,
    pub you: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    /// What this answers.
    pub query: Query,
    /// The best, up to `MAX_ROWS`.
    pub rows: Vec<Row>,
    /// The row of whoever asked, wherever it is.
    pub you: Option<Row>,
    /// How many players are on this board.
    pub total: u32,
    /// Versions of the rules that anything is kept from, the newest first.
    pub rules: Vec<u16>,
}

/// The server's first message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Desk {
    /// Whether it has leaderboards at all, and whether matches get on them.
    pub open: bool,
    pub matches: bool,
    /// The whole server has a password, which `Ask::Knock` has to bring first.
    pub locked: bool,
    /// To be signed for `Ask::Prove`. Good for one answer.
    pub challenge: [u8; 32],
    /// The number of this week.
    pub week: u32,
}

/// Everything signed is as `identity` makes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ask {
    Knock(Password),
    /// For the signed layout of the week.
    Week,
    /// With friends if the query is about them. Those who hide their name are left out.
    Board(Query, Vec<Who>),
    /// For the round behind a record, by its number.
    Watch(u64),
    HandIn { round: Vec<u8>, card: Vec<u8> },
    /// How the player wants to be shown from now on.
    Card(Vec<u8>),
    /// Who sits in this seat.
    Prove { code: String, token: Token, proof: Vec<u8>, card: Vec<u8> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply {
    /// Whether it was the right password.
    Knocked(bool),
    Week(Vec<u8>),
    Board(Listing),
    /// `sim::Recording::encode`, without who signed it. None if it isn't kept any more.
    Round(u64, Option<Vec<u8>>),
    HandedIn(Verdict),
    /// Whether it was taken.
    Card(bool),
    Proven(bool),
    /// Too much going on, or something is wrong with the storage. Worth another try later.
    Later,
}

/// What became of a round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    /// Waits to be played again, after this many others.
    Waiting(u16),
    /// It is on the boards, or a better one of the same player already was.
    Counts { best: bool, week: Place, always: Place },
    Refused(Unfit),
    Later,
}

/// Among cars or among motorcycles, whichever it was. None if it isn't among those that are kept.
pub type Place = Option<(u32, u32)>;

/// Why a round doesn't count. It never will, except for `TooMany`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unfit {
    /// Damaged, or signed by nobody we could make out.
    Garbage,
    /// Another version of the rules.
    Rules,
    /// Not the traffic of any week that is still open.
    Layout,
    /// The computer drove.
    Computer,
    /// Nobody can do that, or it ends differently when played again.
    Untrue,
    /// Somebody else's round.
    Copy,
    /// Whoever runs the server took it down.
    Struck,
    /// The player doesn't want to be on the boards.
    Off,
    /// From this player or address, for now.
    TooMany,
    /// Not on street tires.
    Tires,
}

impl Unfit {
    pub fn text(self) -> &'static str {
        match self {
            Unfit::Garbage => "the record is damaged",
            Unfit::Rules => "it was played with another version of the game",
            Unfit::Layout => "its week is over",
            Unfit::Computer => "the computer drove",
            Unfit::Untrue => "it ends differently when the server plays it again",
            Unfit::Copy => "somebody else drove exactly this round",
            Unfit::Struck => "whoever runs the server took it down",
            Unfit::Off => "you are not on the leaderboards",
            Unfit::TooMany => "too many rounds at once, it will be handed in later",
            Unfit::Tires => "only rounds on street tires count",
        }
    }
}

pub fn encode_desk(desk: &Desk) -> Vec<u8> {
    with_header(desk)
}

pub fn decode_desk(bytes: &[u8]) -> Result<Desk, Error> {
    decode(after_header(bytes)?, MAX_REPLY)
}

pub fn encode_ask(ask: &Ask) -> Vec<u8> {
    with_header(ask)
}

pub fn decode_ask(bytes: &[u8]) -> Result<Ask, Error> {
    let ask = decode(after_header(bytes)?, MAX_ASK)?;
    let sane = match &ask {
        Ask::Board(q, friends) => q.board.is_valid() && q.class.is_valid() && friends.len() <= MAX_FRIENDS,
        Ask::HandIn { round, card } => round.len() <= sim::MOST_BYTES + MAX_PROOF && card.len() <= MAX_PROOF + 200,
        Ask::Prove { code, proof, card, .. } => {
            clean_code(code).as_ref() == Some(code) && proof.len() <= MAX_PROOF && card.len() <= MAX_PROOF + 200
        }
        Ask::Card(card) => card.len() <= MAX_PROOF + 200,
        Ask::Knock(password) => password.0.chars().count() <= PASSWORD_LENGTH,
        Ask::Week | Ask::Watch(_) => true,
    };
    if sane { Ok(ask) } else { Err(Error::Malformed) }
}

pub fn encode_reply(reply: &Reply) -> Vec<u8> {
    crate::encode(reply)
}

pub fn decode_reply(bytes: &[u8]) -> Result<Reply, Error> {
    let reply = decode(bytes, MAX_REPLY)?;
    let fine = |r: &Row| (r.name.is_empty() || clean_name(&r.name) == r.name) && crate::is_car(r.car);
    match &reply {
        Reply::Board(l) if l.rows.len() > MAX_ROWS || !l.rows.iter().chain(&l.you).all(|r| fine(r) && l.query.class.has(r.car)) => Err(Error::Malformed),
        _ => Ok(reply),
    }
}

/// The address of a server as players sign it: a name in small letters, and always a port.
/// `secure` is whether the usual port is that of a secure connection.
pub fn clean_address(host: &str, port: Option<u16>, secure: bool) -> String {
    let host = host.trim().trim_matches(['[', ']']).trim_end_matches('.').to_ascii_lowercase();
    format!("{host}:{}", port.unwrap_or(if secure { 443 } else { 80 }))
}
