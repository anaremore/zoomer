//! Finding a game: the list of lobbies and the passwords some of them have.

use serde::{Deserialize, Serialize};

use crate::{
    Error, Evening, Event, LOBBY_NAME_LENGTH, MAX_PLAYERS, MAX_TO_SERVER, Mode, SPACINGS, Setup, after_header, clean_code,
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
    /// be played there. One bit for each mode, with Cut Up, Getaway, Party Night, Downhill and Car Meet after golf and races, course, amount of traffic, `sim::Harm`
    /// and `sim::Forecast`, and for contact off and on.
    pub passwords: bool,
    pub modes: u8,
    pub courses: u32,
    pub traffic: u8,
    pub damage: u8,
    pub weather: u8,
    pub contact: u8,
    /// Hitting others' balls off and on, and on the putting course any car and golf carts.
    pub balls: u8,
    pub cars: u8,
    /// Whether they can have computer opponents.
    pub bots: bool,
    /// Whether players can report each other to whoever runs it.
    pub reports: bool,
    /// Seconds to come back after losing the connection.
    pub reconnect: u8,
    /// Whether Divot Downs is open, although it isn't finished. Only at home, and never sent.
    #[serde(skip)]
    pub early: bool,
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
            courses: u32::MAX,
            traffic: u8::MAX,
            damage: u8::MAX,
            weather: u8::MAX,
            contact: u8::MAX,
            balls: u8::MAX,
            cars: u8::MAX,
            bots: true,
            reports: false,
            reconnect: 15,
            early: false,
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
        if setup.is_downhill() {
            return has(self.modes, DOWNHILL);
        }
        if setup.is_meet() {
            return has(self.modes, MEET) && has(self.weather, setup.weather) && has(self.contact, setup.contact.into());
        }
        if setup.is_party() {
            return self.offers(Event::PARTY)
                && has(self.traffic, setup.density)
                && has(self.damage, setup.damage)
                && has(self.weather, setup.weather)
                && has(self.contact, setup.contact.into())
                && has(self.balls, setup.balls.into());
        }
        has(self.modes, place(setup.mode))
            && self.runs_on(setup.mode, setup.road)
            && (putt || sim::Road::from_index(setup.road).is_dirt() || has(self.traffic, setup.density))
            && has(self.damage, setup.damage)
            && has(self.weather, setup.weather)
            && has(self.contact, setup.contact.into())
            && (setup.mode != Mode::Golf || has(self.balls, setup.balls.into()))
            && (!putt || has(self.cars, setup.carts.into()))
    }

    /// Whether there is any way to play it there.
    pub fn offers(&self, event: Event) -> bool {
        if event == Event::PARTY {
            return self.modes >> PARTY & 1 == 1 && !self.events().is_empty();
        }
        if event.road == sim::Road::CutUp.index() && event.mode != Mode::Getaway {
            return self.modes >> CUT_UP & 1 == 1;
        }
        if event.road == sim::Road::Downhill.index() {
            return self.modes >> DOWNHILL & 1 == 1;
        }
        if sim::Road::from_index(event.road).is_meet() {
            return self.modes >> MEET & 1 == 1;
        }
        let mode = if event.road == sim::Road::PuttPalace.index() { Mode::Golf } else { event.mode };
        self.modes >> place(mode) & 1 == 1 && self.runs_on(mode, event.road)
    }

    /// The highway is in no list of courses. There is Getaway on it wherever there is Cut Up.
    fn runs_on(&self, mode: Mode, road: u8) -> bool {
        let there = mode == Mode::Race || !sim::Road::from_index(road).is_dirt();
        there && self.plays(road) || mode == Mode::Getaway && road == sim::Road::CutUp.index() && self.modes >> CUT_UP & 1 == 1
    }

    /// Also not where nobody can choose to play yet, whatever the bits say.
    fn plays(&self, road: u8) -> bool {
        self.early && road == sim::Road::DivotDowns.index() || sim::Road::EVERY.iter().any(|r| r.index() == road) && self.courses.checked_shr(road.into()).is_some_and(|b| b & 1 == 1)
    }

    /// All there is to play, one after the other or as parts of Party Night.
    pub fn events(&self) -> Vec<Event> {
        let race = sim::Road::EVERY.into_iter().filter(|r| *r != sim::Road::PuttPalace).map(|r| (Mode::Race, r));
        let golf = sim::Road::EVERY.into_iter().map(|r| (Mode::Golf, r));
        let all = golf.chain(race).chain([(Mode::Race, sim::Road::CutUp)]);
        all.map(|(mode, road)| Event { mode, road: road.index() }).filter(|e| self.offers(*e)).collect()
    }

    /// What such a lobby starts with: the usual, or the first that is allowed.
    pub fn setup(&self, seed: u64) -> Setup {
        let usual = Setup { mode: Mode::Golf, road: 0, seed, density: 1, damage: 1, weather: 0, contact: sim::Road::default().contact(), balls: true, carts: true, evening: Evening::None, silly: None, begins: 0, aim_line: true };
        let modes = [Mode::Golf, Mode::Race, Mode::Getaway].into_iter();
        let mut all = modes.flat_map(|mode| {
            sim::Road::EVERY.into_iter().map(sim::Road::index).flat_map(move |road| {
                // The usual amounts first.
                [1, 0, 2, 3].into_iter().flat_map(move |density| {
                    [1, 0, 2].into_iter().flat_map(move |damage| {
                        [0, 1, 2].into_iter().flat_map(move |weather| {
                            (0..8).map(move |other| {
                                let contact = sim::Road::from_index(road).contact() != (other & 1 != 0);
                                let (balls, carts) = (other & 2 == 0, other & 4 == 0);
                                Setup { mode, road, seed, density, damage, weather, contact, balls, carts, evening: Evening::None, silly: None, begins: 0, aim_line: true }
                            })
                        })
                    })
                })
            })
        });
        let highway = [false, true].map(|contact| Setup { road: sim::Road::CutUp.index(), contact, ..usual });
        let hill = Setup { road: sim::Road::Downhill.index(), mode: Mode::Race, ..usual };
        let meet = [true, false].map(|contact| Setup { road: sim::Road::CarMeet.index(), contact, ..usual });
        all.find(|s| self.allows(s)).or(highway.into_iter().chain([hill]).chain(meet).find(|s| self.allows(s))).unwrap_or(usual).tidy()
    }

    pub(crate) fn is_sane(&self) -> bool {
        let text = |t: &String, clean: Option<String>| t.is_empty() || clean.as_ref() == Some(t);
        text(&self.name, clean_lobby_name(&self.name)) && text(&self.welcome, clean_welcome(&self.welcome))
    }
}

/// Its place among the modes in `House::modes`. In every other way it is a road.
const CUT_UP: u8 = 2;
const PARTY: u8 = 4;
/// Also a road, like Cut Up, but with and without a ball.
const DOWNHILL: u8 = 5;
/// A road as well.
const MEET: u8 = 6;

/// The same for the others.
fn place(mode: Mode) -> u8 {
    match mode {
        Mode::Golf => 0,
        Mode::Race => 1,
        Mode::Getaway => 3,
    }
}

const _: () = assert!(sim::Road::FinalApproach as u8 <= 15 && SPACINGS.len() == 4 && sim::Harm::ALL.len() == 3);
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
    /// `sim::Road::index`, or as in `Event::PARTY`.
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
            && Event { mode: l.mode, road: l.road }.is_valid()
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

        let longest = default_lobby_name(&"W".repeat(99));
        assert_eq!(clean_lobby_name(&longest).as_ref(), Some(&longest));
        assert_eq!(clean_lobby_name(" \u{200b}\n"), None);
        let hello = crate::Enter::Join { code: "ACDE3".into(), password: Password("hunter2".into()) };
        assert!(!format!("{hello:?}").contains("hunter2"));
        assert!(!Password("x".repeat(PASSWORD_LENGTH + 1)).is_valid());
        assert!(Password("ü ß 🙂".into()).is_valid() && !Password("a\0".into()).is_valid());
    }

    /// A course that isn't finished can't be opened, not even by a client that knows its number.
    #[test]
    fn only_open_courses_can_be_played() {
        let house = House::default();
        let usual = house.setup(1);
        // Two places for a meet are gone, and whoever still names one hears so.
        for road in [12, 13] {
            assert!(!sim::Road::is_known(road) && !house.offers(Event { mode: Mode::Race, road }));
            assert!(!Setup { road, ..usual }.is_valid() && !house.allows(&Setup { mode: Mode::Race, road, ..usual }));
        }
        for road in (0..=sim::Road::BunkerHill.index()).filter(|r| sim::Road::is_known(*r)) {
            let it = sim::Road::from_index(road);
            // These are modes of their own.
            if matches!(it, sim::Road::CutUp | sim::Road::Downhill) || it.is_meet() {
                continue;
            }
            let open = sim::Road::EVERY.contains(&it);
            // There is no hole on a dirt track.
            if it.is_dirt() {
                let on = |mode| (house.allows(&Setup { mode, road, ..usual }), house.offers(Event { mode, road }));
                assert_eq!((on(Mode::Golf), on(Mode::Race)), ((false, false), (open, open)), "{it:?}");
                continue;
            }
            for mode in [Mode::Golf, Mode::Race] {
                assert!(open || !house.allows(&Setup { mode, road, ..usual }), "{it:?}");
                assert_eq!(house.offers(Event { mode, road }), open, "{it:?}");
            }
            assert_eq!(house.allows(&Setup { road, ..usual }), open, "{it:?}");
        }
    }
}
