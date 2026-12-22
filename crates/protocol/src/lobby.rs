//! Finding a game: the list of lobbies and the passwords some of them have.

use serde::{Deserialize, Serialize};

use crate::{
    Error, LOBBY_NAME_LENGTH, MAX_PLAYERS, Mode, after_header, clean_code, decode, tidy,
    with_header,
};

/// Lobbies in one list. If there are more, the list only says how many.
pub const MAX_LISTED: usize = 100;
/// Largest list, in bytes.
pub const MAX_LIST: usize = 16 * 1024;
/// In characters.
pub const PASSWORD_LENGTH: usize = 32;
/// In place of the host of a lobby that has none.
pub const NOBODY: u8 = u8::MAX;

/// Empty means that there is none. Never shows up in logs.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Password(pub String);

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_empty() { "no password" } else { "a password" })
    }
}

impl Password {
    pub fn is_valid(&self) -> bool {
        self.0.chars().count() <= PASSWORD_LENGTH && !self.0.chars().any(char::is_control)
    }
}

/// What everyone may know about a lobby without entering it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lobby {
    pub code: String,
    pub name: String,
    pub mode: Mode,
    /// `sim::Road::index`.
    pub road: u8,
    pub players: u8,
    /// A match is running. Whoever joins waits for the next one.
    pub playing: bool,
    /// Needs a password.
    pub locked: bool,
    /// Always there, set up by whoever runs the server.
    pub permanent: bool,
}

/// Sent to those who are looking for a game, at once and whenever it changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lobbies {
    pub lobbies: Vec<Lobby>,
    /// This many didn't fit.
    pub more: u16,
    /// Players may open their own, and there is room for another.
    pub may_create: bool,
}

pub fn encode_lobbies(lobbies: &Lobbies) -> Vec<u8> {
    with_header(lobbies)
}

pub fn decode_lobbies(bytes: &[u8]) -> Result<Lobbies, Error> {
    let list: Lobbies = decode(after_header(bytes)?, MAX_LIST)?;
    let sane = |l: &Lobby| {
        clean_code(&l.code).as_deref() == Some(&l.code)
            && (l.road as usize) < sim::Road::ALL.len()
            && l.players as usize <= MAX_PLAYERS
            && clean_lobby_name(&l.name).as_deref() == Some(&l.name)
    };
    if list.lobbies.len() <= MAX_LISTED && list.lobbies.iter().all(sane) {
        Ok(list)
    } else {
        Err(Error::Malformed)
    }
}

/// The same rules as for players' names. None if nothing is left.
pub fn clean_lobby_name(name: &str) -> Option<String> {
    tidy(name, LOBBY_NAME_LENGTH)
}

/// For lobbies whose maker didn't think of a name.
pub fn default_lobby_name(player: &str) -> String {
    format!("{}'s lobby", crate::clean_name(player))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lobby() -> Lobby {
        Lobby {
            code: "ACDE3".into(),
            name: "Å".repeat(LOBBY_NAME_LENGTH),
            mode: Mode::Race,
            road: 1,
            players: 4,
            playing: true,
            locked: true,
            permanent: true,
        }
    }

    #[test]
    fn a_full_list_fits_and_strange_ones_are_refused() {
        let list = Lobbies { lobbies: vec![lobby(); MAX_LISTED], more: 9, may_create: true };
        let bytes = encode_lobbies(&list);
        assert!(bytes.len() < MAX_LIST, "{}", bytes.len());
        assert_eq!(decode_lobbies(&bytes), Ok(list));
        for bad in [
            Lobby { code: "abc".into(), ..lobby() },
            Lobby { name: "a\nb".into(), ..lobby() },
            Lobby { name: String::new(), ..lobby() },
            Lobby { road: 200, ..lobby() },
            Lobby { players: 5, ..lobby() },
        ] {
            let list = Lobbies { lobbies: vec![bad], ..Default::default() };
            assert_eq!(decode_lobbies(&encode_lobbies(&list)), Err(Error::Malformed));
        }
        let many = Lobbies { lobbies: vec![lobby(); MAX_LISTED + 1], ..Default::default() };
        assert_eq!(decode_lobbies(&encode_lobbies(&many)), Err(Error::Malformed));
    }

    #[test]
    fn names_fit_and_passwords_stay_hidden() {
        let longest = default_lobby_name(&"W".repeat(99));
        assert_eq!(clean_lobby_name(&longest).as_ref(), Some(&longest));
        assert_eq!(clean_lobby_name(" \u{200b}\n"), None);
        let hello = crate::Enter::Join { code: "ACDE3".into(), password: Password("hunter2".into()) };
        assert!(!format!("{hello:?}").contains("hunter2"));
        assert!(!Password("x".repeat(PASSWORD_LENGTH + 1)).is_valid());
        assert!(Password("ü ß 🙂".into()).is_valid() && !Password("a\0".into()).is_valid());
    }
}
