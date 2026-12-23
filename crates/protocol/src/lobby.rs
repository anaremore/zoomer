//! Finding a game: the list of lobbies and the passwords some of them have.

use serde::{Deserialize, Serialize};

use crate::{
    Error, Event, LOBBY_NAME_LENGTH, MAX_PLAYERS, MAX_TO_SERVER, Mode, SPACINGS, Setup, after_header, clean_code,
    decode, tidy, with_header,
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

/// Longest greeting of a server, in characters.
pub const WELCOME_LENGTH: usize = 100;

/// What the server is called and what goes there, chosen by whoever runs it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct House {
    /// Empty if it has none, like `welcome`.
    pub name: String,
    pub welcome: String,
    /// Whether players can talk and write to each other at all.
    pub voice: bool,
    pub chat: bool,
    /// For lobbies that players open: whether they can have a password, and what can
    /// be played there. One bit for each mode with Cut Up as the third, course, amount of traffic, `sim::Harm`
    /// and `sim::Forecast`, and for contact off and on.
    pub passwords: bool,
    pub modes: u8,
    pub courses: u8,
    pub traffic: u8,
    pub damage: u8,
    pub weather: u8,
    pub contact: u8,
    /// Hitting others' balls off and on, and on the putting course any car and golf carts.
    pub balls: u8,
    pub cars: u8,
    /// Whether they can have computer opponents.
    pub bots: bool,
    /// Seconds to come back after losing the connection.
    pub reconnect: u8,
}

impl Default for House {
    fn default() -> Self {
        Self {
            name: String::new(),
            welcome: String::new(),
            voice: true,
            chat: true,
            passwords: true,
            modes: u8::MAX,
            courses: u8::MAX,
            traffic: u8::MAX,
            damage: u8::MAX,
            weather: u8::MAX,
            contact: u8::MAX,
            balls: u8::MAX,
            cars: u8::MAX,
            bots: true,
            reconnect: 15,
        }
    }
}

impl House {
    /// Whether a lobby that a player opened may be set up like this.
    pub fn allows(&self, setup: &Setup) -> bool {
        let (setup, putt) = (&setup.tidy(), setup.is_putt());
        let has = |bits: u8, index: u8| bits.checked_shr(index.into()).is_some_and(|b| b & 1 == 1);
        if setup.is_cut_up() {
            return has(self.modes, CUT_UP) && has(self.contact, setup.contact.into());
        }
        has(self.modes, setup.mode as u8)
            && has(self.courses, setup.road)
            && (putt || has(self.traffic, setup.density))
            && has(self.damage, setup.damage)
            && has(self.weather, setup.weather)
            && has(self.contact, setup.contact.into())
            && (setup.mode == Mode::Race || has(self.balls, setup.balls.into()))
            && (!putt || has(self.cars, setup.carts.into()))
    }

    /// Whether there is any way to play it there.
    pub fn offers(&self, event: Event) -> bool {
        if event.road == sim::Road::CutUp.index() {
            return self.modes >> CUT_UP & 1 == 1;
        }
        let mode = if event.road == sim::Road::PuttPalace.index() { Mode::Golf } else { event.mode };
        self.modes >> mode as u8 & 1 == 1 && self.courses.checked_shr(event.road.into()).is_some_and(|b| b & 1 == 1)
    }

    /// What such a lobby starts with: the usual, or the first that is allowed.
    pub fn setup(&self, seed: u64) -> Setup {
        let usual = Setup { mode: Mode::Golf, road: 0, seed, density: 1, damage: 1, weather: 0, contact: sim::Road::default().contact(), balls: true, carts: true };
        let modes = [Mode::Golf, Mode::Race].into_iter();
        let mut all = modes.flat_map(|mode| {
            (0..sim::Road::EVERY.len() as u8).flat_map(move |road| {
                // The usual amounts first.
                [1, 0, 2, 3].into_iter().flat_map(move |density| {
                    [1, 0, 2].into_iter().flat_map(move |damage| {
                        [0, 1, 2].into_iter().flat_map(move |weather| {
                            (0..8).map(move |other| {
                                let contact = sim::Road::from_index(road).contact() != (other & 1 != 0);
                                let (balls, carts) = (other & 2 == 0, other & 4 == 0);
                                Setup { mode, road, seed, density, damage, weather, contact, balls, carts }
                            })
                        })
                    })
                })
            })
        });
        let highway = [false, true].map(|contact| Setup { road: sim::Road::CutUp.index(), contact, ..usual });
        all.find(|s| self.allows(s)).or(highway.into_iter().find(|s| self.allows(s))).unwrap_or(usual).tidy()
    }

    pub(crate) fn is_sane(&self) -> bool {
        let text = |t: &String, clean: Option<String>| t.is_empty() || clean.as_ref() == Some(t);
        text(&self.name, clean_lobby_name(&self.name)) && text(&self.welcome, clean_welcome(&self.welcome))
    }
}

/// Its place among the modes in `House::modes`. In every other way it is a road.
const CUT_UP: u8 = 2;

const _: () = assert!(sim::Road::EVERY.len() <= 8 && SPACINGS.len() == 4 && sim::Harm::ALL.len() == 3);
const _: () = assert!(sim::Forecast::ALL.len() == 3);

/// Whether somebody who looks at the list may see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gate {
    #[default]
    Open,
    /// The whole server needs a password. Nothing but its name is told without it.
    Locked,
    /// Said once after each wrong password.
    Wrong,
    /// Said instead if there were too many of them from the same address.
    TooMany,
}

/// The password of the server, from somebody who wants to see its lobbies.
pub fn encode_knock(password: &Password) -> Vec<u8> {
    with_header(password)
}

pub fn decode_knock(bytes: &[u8]) -> Result<Password, Error> {
    let password: Password = decode(after_header(bytes)?, MAX_TO_SERVER)?;
    if password.is_valid() { Ok(password) } else { Err(Error::Malformed) }
}

/// What everyone may know about a lobby without entering it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lobby {
    pub code: String,
    pub name: String,
    pub mode: Mode,
    /// `sim::Road::index`.
    pub road: u8,
    /// People, without the bots.
    pub players: u8,
    /// Computer opponents. They make room for people, so theirs are free seats.
    pub bots: u8,
    /// How many fit in.
    pub seats: u8,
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
    pub gate: Gate,
    pub house: House,
    /// Everyone who is in a lobby on this server, and how many there can be.
    pub players: u16,
    pub max_players: u16,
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
            && sim::Road::is_known(l.road)
            && l.seats as usize <= MAX_PLAYERS
            && l.players.saturating_add(l.bots) <= l.seats
            && clean_lobby_name(&l.name).as_deref() == Some(&l.name)
    };
    if list.house.is_sane() && list.lobbies.len() <= MAX_LISTED && list.lobbies.iter().all(sane) {
        Ok(list)
    } else {
        Err(Error::Malformed)
    }
}

/// The same rules as for players' names. None if nothing is left.
pub fn clean_lobby_name(name: &str) -> Option<String> {
    tidy(name, LOBBY_NAME_LENGTH)
}

/// One line with the same characters as in names. None if nothing is left.
pub fn clean_welcome(text: &str) -> Option<String> {
    tidy(text, WELCOME_LENGTH)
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
            players: 3,
            bots: 1,
            seats: 4,
            playing: true,
            locked: true,
            permanent: true,
        }
    }

    #[test]
    fn a_full_list_fits_and_strange_ones_are_refused() {
        let house = House { name: "𠀀".repeat(LOBBY_NAME_LENGTH), welcome: "𠀀".repeat(WELCOME_LENGTH), ..House::default() };
        let list = Lobbies {
            house,
            players: 9999,
            max_players: 9999,
            lobbies: vec![lobby(); MAX_LISTED],
            more: 9,
            may_create: true,
            ..Default::default()
        };
        let bytes = encode_lobbies(&list);
        assert!(bytes.len() < MAX_LIST, "{}", bytes.len());
        assert_eq!(decode_lobbies(&bytes), Ok(list));
        for bad in [
            Lobby { code: "abc".into(), ..lobby() },
            Lobby { name: "a\nb".into(), ..lobby() },
            Lobby { name: String::new(), ..lobby() },
            Lobby { road: 200, ..lobby() },
            Lobby { players: 5, seats: 5, ..lobby() },
            Lobby { players: 3, bots: 1, seats: 3, ..lobby() },
            Lobby { bots: 255, ..lobby() },
        ] {
            let list = Lobbies { lobbies: vec![bad], ..Default::default() };
            assert_eq!(decode_lobbies(&encode_lobbies(&list)), Err(Error::Malformed));
        }
        for house in [
            House { name: "a\nb".into(), ..House::default() },
            House { welcome: "x".repeat(WELCOME_LENGTH + 1), ..House::default() },
        ] {
            let list = Lobbies { house, ..Default::default() };
            assert_eq!(decode_lobbies(&encode_lobbies(&list)), Err(Error::Malformed));
        }
        let many = Lobbies { lobbies: vec![lobby(); MAX_LISTED + 1], ..Default::default() };
        assert_eq!(decode_lobbies(&encode_lobbies(&many)), Err(Error::Malformed));
    }

    #[test]
    fn servers_can_leave_things_out() {
        let any = House::default();
        assert_eq!(any.setup(7), Setup { mode: Mode::Golf, road: 0, seed: 7, density: 1, damage: 1, weather: 0, contact: false, balls: true, carts: true });
        let house = House { modes: 0b10, courses: 0b10, traffic: 0b101, damage: 0b101, weather: 0b110, contact: 0b10, ..House::default() };
        let setup = house.setup(7);
        assert_eq!(setup, Setup { mode: Mode::Race, road: 1, seed: 7, density: 0, damage: 0, weather: 1, contact: true, balls: true, carts: true });
        assert!(house.allows(&setup) && any.allows(&setup));
        for no in [
            Setup { mode: Mode::Golf, ..setup },
            Setup { road: 0, ..setup },
            Setup { density: 1, ..setup },
            Setup { weather: 0, ..setup },
            Setup { contact: false, ..setup },
            Setup { road: 250, ..setup },
        ] {
            assert!(!house.allows(&no), "{no:?}");
        }
        // Mini golf takes what it needs, and is no way around the rules.
        let road = sim::Road::PuttPalace.index();
        let house = House { traffic: 0b10, balls: 0b01, cars: 0b01, courses: 1 << road, ..House::default() };
        let setup = house.setup(7);
        assert_eq!((setup.mode, setup.density, setup.contact, setup.balls, setup.carts), (Mode::Golf, 3, true, false, false));
        assert!(house.allows(&setup) && !house.allows(&Setup { carts: true, ..setup }) && !house.allows(&Setup { balls: true, ..setup }));
        assert!(!House { modes: 0b10, ..house.clone() }.allows(&setup));
        let (putt, race) = (Event { mode: Mode::Race, road }, Event { mode: Mode::Race, road: 0 });
        assert!(house.offers(putt) && !house.offers(race) && any.offers(race) && !House { modes: 0b10, ..house }.offers(putt));
        let password = Password("ü beer".into());
        assert_eq!(decode_knock(&encode_knock(&password)), Ok(password));
        assert!(decode_knock(&encode_knock(&Password("x".repeat(99)))).is_err() && decode_knock(b"ZOO").is_err());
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
