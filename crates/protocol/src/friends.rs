//! Friends, on a connection of their own that stays while the game runs, so that nothing
//! about them ever waits in front of a match.
//!
//! The server says `Porch` first. The game proves who it is with `Wish::Meet`, and then
//! both say whatever there is to say. The server learns no list of friends: for each of
//! them it gets a `Tie`, which means something only when the other one brings it too.

use serde::{Deserialize, Serialize};

use crate::{Error, LOBBY_NAME_LENGTH, MAX_PLAYERS, MAX_PROOF, PASSWORD_LENGTH, Password, Token, after_header, clean_code, clean_lobby_name, clean_name, decode, with_header};

/// Friends that one player can have.
pub const MAX_FRIENDS: usize = 100;
/// Ties that a game can show. Two who asked each other at the same time have two.
pub const MAX_TIES: usize = 2 * MAX_FRIENDS;
/// Largest message, each way: a signed letter.
pub const MAX_WISH: usize = MAX_PROOF + 200;
pub const MAX_WORD: usize = MAX_PROOF + 200;
/// Seconds in which an invitation has to be taken.
pub const INVITED_FOR: u64 = 5 * 60;

/// Who somebody is, as in `identity::friends::Code`.
pub type Who = [u8; 16];
/// What only two friends know, see `identity::friends::tie`.
pub type Tie = [u8; 16];

/// The server's first message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Porch {
    /// Whether friends can meet here at all.
    pub open: bool,
    /// The whole server has a password, which `Wish::Knock` has to bring first.
    pub locked: bool,
    /// To be signed for `Wish::Meet`. Good for one answer.
    pub challenge: [u8; 32],
}

/// From the game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    Knock(Password),
    /// A signed `identity::friends::greeting`.
    Meet(Vec<u8>),
    /// All friends, instead of those from before. `hidden` is for hearing from them without
    /// being heard of.
    Ties { name: String, hidden: bool, ties: Vec<Tie> },
    At(At),
    /// A signed `identity::friends::Letter`, for whoever it is addressed to.
    Post(Vec<u8>),
    /// This letter arrived and needs to be kept no longer.
    Had { from: Who, number: [u8; 16] },
    /// Whatever still waits for them from this player.
    TakeBack(Who),
    /// To the lobby this player is in.
    Invite(Tie),
    /// Says yes to an invitation, by its number.
    Accept(u32),
}

/// Where the player is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum At {
    Menu,
    /// In a match without others.
    Alone,
    /// In a lobby or a match here. The token proves that it is their seat.
    Seat { code: String, token: Token },
}

/// From the server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Word {
    /// Whether it was the right password.
    Knocked(bool),
    /// Whether the greeting was right. Nothing else is said before.
    Met(bool),
    Here { tie: Tie, who: Who, name: String, place: Spot },
    /// Whether they left, hide or are no friend any more is not for the other to know.
    Gone(Tie),
    Letter(Vec<u8>),
    /// Whether a letter was taken. Says nothing about whom it is for. False is for too many.
    Posted(bool),
    /// Whether an invitation is on its way.
    Asked { tie: Tie, sent: bool },
    Invited(Invitation),
    /// The way into the lobby of an invitation.
    Go { number: u32, way: Result<Way, NoWay> },
    /// The same player is here with another game, which gets everything from now on.
    Elsewhere,
    /// The server's owner banned them, so there is no use in going to a lobby. Nothing comes after it. Games before
    /// 0.5.3 don't understand it and hear of it in the lobby.
    Banned(crate::Refusal),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spot {
    Menu,
    Alone,
    Room { code: String, name: String, playing: bool, locked: bool, players: u8, seats: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invitation {
    pub number: u32,
    pub from: Tie,
    pub lobby: String,
    /// The lobby has a password, and this invitation doesn't come from its host.
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Way {
    pub code: String,
    /// For `Enter::Invited`. Without it, the way in is the usual one.
    pub pass: Option<Token>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoWay {
    /// Too late, used, taken back, or never there.
    Over,
    Full,
}

impl NoWay {
    pub fn text(self) -> &'static str {
        match self {
            NoWay::Over => "That invitation is over.",
            NoWay::Full => "That lobby is full right now.",
        }
    }
}

impl Spot {
    fn is_sane(&self) -> bool {
        match self {
            Spot::Menu | Spot::Alone => true,
            Spot::Room { code, name, seats, players, .. } => {
                clean_code(code).as_ref() == Some(code) && is_lobby(name) && usize::from(*seats.max(players)) <= MAX_PLAYERS
            }
        }
    }
}

fn is_lobby(name: &str) -> bool {
    name.chars().count() <= LOBBY_NAME_LENGTH && clean_lobby_name(name).as_deref() == Some(name)
}

pub fn encode_porch(porch: &Porch) -> Vec<u8> {
    with_header(porch)
}

pub fn decode_porch(bytes: &[u8]) -> Result<Porch, Error> {
    decode(after_header(bytes)?, MAX_WORD)
}

pub fn encode_wish(wish: &Wish) -> Vec<u8> {
    with_header(wish)
}

pub fn decode_wish(bytes: &[u8]) -> Result<Wish, Error> {
    let wish = decode(after_header(bytes)?, MAX_WISH)?;
    let sane = match &wish {
        Wish::Knock(password) => password.0.chars().count() <= PASSWORD_LENGTH,
        Wish::Meet(proof) => proof.len() <= MAX_PROOF,
        Wish::Ties { name, ties, .. } => ties.len() <= MAX_TIES && clean_name(name) == *name,
        Wish::At(At::Seat { code, .. }) => clean_code(code).as_ref() == Some(code),
        _ => true,
    };
    if sane { Ok(wish) } else { Err(Error::Malformed) }
}

pub fn encode_word(word: &Word) -> Vec<u8> {
    crate::encode(word)
}

pub fn decode_word(bytes: &[u8]) -> Result<Word, Error> {
    let word = decode(bytes, MAX_WORD)?;
    let sane = match &word {
        Word::Here { name, place, .. } => clean_name(name) == *name && place.is_sane(),
        Word::Invited(i) => is_lobby(&i.lobby),
        Word::Go { way: Ok(way), .. } => clean_code(&way.code).as_ref() == Some(&way.code),
        _ => true,
    };
    if sane { Ok(word) } else { Err(Error::Malformed) }
}
