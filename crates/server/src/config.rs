//! What whoever runs the server can choose. The same JSON works as an
//! environment variable and as a file, see docs/SERVER.md.

use std::{path::PathBuf, sync::Arc, time::Duration};

use protocol::{
    Bots, Hear, House, LOBBY_NAME_LENGTH, MAX_BOTS, MAX_LISTED, MAX_PLAYERS, Mode, NAME_LENGTH, PASSWORD_LENGTH, Password, SPACINGS,
    Skill, WELCOME_LENGTH, clean_lobby_name, clean_welcome,
};
use serde::{Deserialize, Deserializer};
use sim::{Forecast, Harm, Road};

#[derive(Clone, Debug)]
pub struct Config {
    /// Read the player's address from `X-Forwarded-For`. Only safe when every
    /// connection comes through our own proxy.
    pub trust_proxy: bool,
    /// What players are told: name, welcome and what they can do here.
    pub house: House,
    /// For the whole server. Empty if there is none.
    pub password: Password,
    /// Other servers and players may be told about this one, once there is a way.
    pub listed: bool,
    /// Where the leaderboards are kept. There are none without it.
    pub boards: Option<PathBuf>,
    /// How players reach this server, as `protocol::clean_address` writes it. Without it
    /// they can't prove who they are, so matches get on no leaderboard.
    pub address: Option<String>,
    /// Records that whoever runs the server takes down, by number.
    pub strike: Vec<u64>,
    /// Lobbies that are always there.
    pub lobbies: Vec<Preset>,
    /// Whether players may open their own lobbies, and how many there can be.
    pub may_create: bool,
    pub max_rooms: usize,
    /// Everyone in all lobbies together, and in each lobby that a player opens.
    pub max_players: usize,
    pub seats: u8,
    /// Computer opponents on the whole server. Lobbies of players get half of them at most.
    pub max_bots: usize,
    /// All open connections, and those from one address.
    pub max_connections: usize,
    pub max_per_address: usize,
    /// For the others, once the first player has finished.
    pub finish_limit: Duration,
    /// How long a lost player's place is kept.
    pub reconnect: Duration,
    /// A connection that says nothing for this long is treated as lost.
    pub silence: Duration,
    /// Rooms where nobody does anything are closed.
    pub idle: Duration,
    /// A match nobody finishes ends after this.
    pub match_limit: Duration,
    /// No honest result can be quicker.
    pub fastest: Duration,
    /// Lobbies without a host start this long after everyone is ready.
    pub countdown: Duration,
    /// Whoever does nothing for this long between their matches has to go, or they
    /// would keep the others waiting.
    pub away: Duration,
    /// Lets an update stop the server, once nobody is there.
    pub door: Option<Arc<crate::Door>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trust_proxy: false,
            house: House::default(),
            password: Password::default(),
            listed: true,
            boards: None,
            address: None,
            strike: Vec::new(),
            lobbies: Vec::new(),
            may_create: true,
            max_rooms: 200,
            max_players: 1000,
            seats: MAX_PLAYERS as u8,
            max_bots: 8,
            max_connections: connections(1000),
            max_per_address: 16,
            finish_limit: Duration::from_secs(60),
            reconnect: Duration::from_secs(15),
            silence: Duration::from_secs(8),
            idle: Duration::from_secs(30 * 60),
            match_limit: Duration::from_secs(10 * 60),
            fastest: Duration::from_secs(25),
            countdown: Duration::from_secs(5),
            away: Duration::from_secs(3 * 60),
            door: None,
        }
    }
}

/// Every player may have one for the game and one for voice. The rest is for those
/// who are still looking for a lobby, so that a full server can say that it is.
fn connections(players: usize) -> usize {
    2 * players + 500
}

/// A lobby that is always there. It has no host.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub password: Password,
    pub mode: Mode,
    /// `sim::Road::index`.
    pub road: u8,
    /// Index into `protocol::SPACINGS`.
    pub density: u8,
    /// `sim::Harm::index`.
    pub damage: u8,
    /// `sim::Forecast::index`.
    pub weather: u8,
    pub contact: bool,
    pub balls: bool,
    /// Golf carts for everybody, on the putting course.
    pub carts: bool,
    pub hear: Hear,
    pub seats: u8,
    pub bots: Bots,
}

const TRAFFIC: [&str; SPACINGS.len()] = ["light", "medium", "heavy", "none"];
const MODES: [&str; 3] = ["golf", "race", "cut up"];
const OFF_ON: [&str; 2] = ["off", "on"];
const CARS: [&str; 2] = ["any car", "golf carts"];

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Written {
    name: Option<String>,
    welcome: Option<String>,
    #[serde(deserialize_with = "secret")]
    password: Option<String>,
    listed: Option<bool>,
    address: Option<String>,
    strike: Vec<u64>,
    max_players: Option<u64>,
    max_player_lobbies: Option<u64>,
    players_per_lobby: Option<u64>,
    max_per_address: Option<u64>,
    players_may_create: Option<bool>,
    max_bots: Option<u64>,
    player_bots: Option<bool>,
    player_passwords: Option<bool>,
    courses: Option<Vec<String>>,
    modes: Option<Vec<String>>,
    traffic: Option<Vec<String>>,
    damage: Option<Vec<String>>,
    weather: Option<Vec<String>>,
    contact: Option<Vec<String>>,
    hit_balls: Option<Vec<String>>,
    putt_cars: Option<Vec<String>>,
    voice: Option<bool>,
    chat: Option<bool>,
    idle_minutes: Option<u64>,
    reconnect_seconds: Option<u64>,
    match_minutes: Option<u64>,
    results_seconds: Option<u64>,
    lobbies: Vec<WrittenLobby>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenLobby {
    name: String,
    course: Option<String>,
    #[serde(default = "golf")]
    mode: String,
    #[serde(default = "medium")]
    traffic: String,
    #[serde(default = "normal")]
    damage: String,
    #[serde(default = "clear")]
    weather: String,
    /// Up to the course, unless it is said.
    contact: Option<String>,
    hit_balls: Option<String>,
    putt_cars: Option<String>,
    voice: Option<String>,
    #[serde(default, deserialize_with = "secret")]
    password: Option<String>,
    players_per_lobby: Option<u64>,
    #[serde(default)]
    bots: u64,
    skill: Option<String>,
    #[serde(default = "one")]
    count: usize,
}

fn golf() -> String {
    "golf".into()
}
fn medium() -> String {
    "medium".into()
}
fn normal() -> String {
    "normal".into()
}
fn clear() -> String {
    "clear".into()
}
fn one() -> usize {
    1
}

/// The usual error for a wrong type would print the password.
fn secret<'de, D: Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    match serde_json::Value::deserialize(from) {
        Ok(serde_json::Value::String(text)) => Ok(Some(text)),
        Ok(serde_json::Value::Null) => Ok(None),
        _ => Err(serde::de::Error::custom("a password must be text in quotes")),
    }
}

/// The place of `word` among `options`, however it is capitalized.
fn choose(what: &str, word: &str, options: &[&str]) -> Result<usize, String> {
    options.iter().position(|o| o.eq_ignore_ascii_case(word.trim())).ok_or_else(|| {
        let known = options.iter().map(|o| format!("\"{o}\"")).collect::<Vec<_>>().join(", ");
        format!("there is no {what} \"{word}\". Choose from {known}")
    })
}

/// A bit for each of the `words`, or all of them if nothing is said.
fn bits(key: &str, what: &str, words: Option<Vec<String>>, options: &[&str]) -> Result<u8, String> {
    let Some(words) = words else { return Ok(u8::MAX) };
    if words.is_empty() {
        return Err(format!("\"{key}\" is empty, so nothing could be played. Leave it out to allow everything"));
    }
    words.iter().try_fold(0, |all, word| Ok(all | 1 << choose(what, word, options)?))
}

/// Puts what was written in place of `value`, if it makes sense.
fn number(key: &str, written: Option<u64>, from: u64, to: u64, value: &mut usize) -> Result<(), String> {
    match written {
        Some(n) if !(from..=to).contains(&n) => Err(format!("\"{key}\" must be from {from} to {to}, not {n}")),
        Some(n) => {
            *value = n as usize;
            Ok(())
        }
        None => Ok(()),
    }
}

fn time(
    key: &str,
    written: Option<u64>,
    (from, to): (u64, u64),
    unit: u64,
    value: &mut Duration,
) -> Result<(), String> {
    let mut n = 0;
    number(key, written, from, to, &mut n)?;
    if written.is_some() {
        *value = Duration::from_secs(n as u64 * unit);
    }
    Ok(())
}

/// Text that players see, as it was written or not at all.
fn text(
    key: &str,
    written: Option<String>,
    length: usize,
    clean: fn(&str) -> Option<String>,
) -> Result<String, String> {
    let Some(text) = written.filter(|t| !t.is_empty()) else { return Ok(String::new()) };
    if clean(&text).as_ref() != Some(&text) {
        return Err(format!(
            "\"{key}\" can have up to {length} characters, only letters, digits, plain punctuation and \
             single spaces"
        ));
    }
    Ok(text)
}

fn password(written: Option<String>) -> Result<Password, String> {
    let empty = written.as_ref().is_some_and(String::is_empty);
    let password = Password(written.unwrap_or_default());
    if empty || !password.is_valid() {
        return Err(format!("a password has 1 to {PASSWORD_LENGTH} characters. Leave it out to have none"));
    }
    Ok(password)
}

/// `zoomer.example`, `zoomer.example:8080` or a whole `wss://zoomer.example/play`.
fn address(written: &str) -> Result<String, String> {
    let (scheme, rest) = written.trim().split_once("://").unwrap_or(("wss", written.trim()));
    let host = rest.split('/').next().unwrap_or_default();
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !name.ends_with(':') && port.chars().all(|c| c.is_ascii_digit()) => (name, port.parse().ok()),
        _ => (host, None),
    };
    let fine = !name.is_empty() && !name.contains(char::is_whitespace) && (port.is_some() || name == host);
    fine.then(|| protocol::clean_address(name, port, scheme != "ws"))
        .ok_or_else(|| format!("\"address\" is how players reach the server, such as \"zoomer.example\", not \"{written}\""))
}

impl WrittenLobby {
    fn read(&self, voice: bool, seats: usize) -> Result<Preset, String> {
        let courses = Road::EVERY.map(Road::name);
        let hears = ["everyone", "nearby", "off"];
        let hear = self.voice.as_ref().map(|v| choose("voice", v, &hears)).transpose()?;
        if !voice && hear.is_some_and(|h| h != 2) {
            return Err("it has voice, but \"voice\" is false for the whole server".into());
        }
        let mut players = seats;
        number("players_per_lobby", self.players_per_lobby, 2, MAX_PLAYERS as u64, &mut players)?;
        let most = u64::from(MAX_BOTS).min(players as u64 - 1);
        if self.bots > most {
            return Err(format!("\"bots\" must be from 0 to {most}, not {}. One seat is for a person", self.bots));
        }
        let skill = self.skill.as_deref().unwrap_or(Skill::default().name());
        let skill = Skill::ALL[choose("skill", skill, &Skill::ALL.map(Skill::name))?];
        if self.count == 0 || self.count > MAX_LISTED {
            return Err(format!("count must be from 1 to {MAX_LISTED}"));
        }
        let mode = choose("mode", &self.mode, &MODES)?;
        let road = if mode == 2 {
            // It has a road of its own.
            Road::CutUp
        } else {
            let course = self.course.as_ref().ok_or("missing field `course`")?;
            Road::EVERY[choose("course", course, &courses)?]
        };
        let word = |what, word: &Option<String>, words: &[&str]| word.as_ref().map(|w| choose(what, w, words)).transpose();
        let contact = word("contact", &self.contact, &OFF_ON)?;
        let mode = if mode == 0 { Mode::Golf } else { Mode::Race };
        if road == Road::PuttPalace && mode == Mode::Race {
            return Err(format!("{} is only for golf", road.name()));
        }
        let traffic = choose("traffic", &self.traffic, &TRAFFIC)?;
        Ok(Preset {
            name: String::new(),
            road: road.index(),
            mode,
            // Mini golf never has any.
            density: if road == Road::PuttPalace { TRAFFIC.len() - 1 } else { traffic } as u8,
            damage: choose("damage", &self.damage, &Harm::ALL.map(Harm::name))? as u8,
            weather: choose("weather", &self.weather, &Forecast::ALL.map(Forecast::name))? as u8,
            contact: contact.map_or(road.contact(), |c| c == 1),
            balls: word("hit_balls", &self.hit_balls, &OFF_ON)? != Some(0),
            carts: word("putt_cars", &self.putt_cars, &CARS)? != Some(0),
            hear: [Hear::Everyone, Hear::Nearby, Hear::Off][hear.unwrap_or(if voice { 0 } else { 2 })],
            password: password(self.password.clone())?,
            seats: players as u8,
            bots: Bots { count: self.bots as u8, skill },
        })
    }
}

impl Config {
    /// Takes over what `text` says. An error says what to fix, and never a password.
    pub fn read(mut self, json: &str) -> Result<Self, String> {
        let written: Written = serde_json::from_str(json.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("this is not valid: {e}"))?;
        let courses = Road::EVERY.map(Road::name);
        self.house = House {
            name: text("name", written.name, LOBBY_NAME_LENGTH, clean_lobby_name)?,
            welcome: text("welcome", written.welcome, WELCOME_LENGTH, clean_welcome)?,
            voice: written.voice.unwrap_or(true),
            chat: written.chat.unwrap_or(true),
            passwords: written.player_passwords.unwrap_or(true),
            bots: written.player_bots.unwrap_or(true) && written.max_bots != Some(0),
            courses: bits("courses", "course", written.courses, &courses)?,
            modes: bits("modes", "mode", written.modes, &MODES)?,
            traffic: bits("traffic", "traffic", written.traffic, &TRAFFIC)?,
            damage: bits("damage", "damage", written.damage, &Harm::ALL.map(Harm::name))?,
            weather: bits("weather", "weather", written.weather, &Forecast::ALL.map(Forecast::name))?,
            contact: bits("contact", "contact", written.contact, &OFF_ON)?,
            balls: bits("hit_balls", "hit_balls", written.hit_balls, &OFF_ON)?,
            cars: bits("putt_cars", "putt_cars", written.putt_cars, &CARS)?,
            ..self.house
        };
        self.password = password(written.password).map_err(|e| format!("\"password\": {e}"))?;
        self.listed = written.listed.unwrap_or(true);
        self.address = written.address.map(|a| address(&a)).transpose()?;
        self.strike = written.strike;
        self.may_create = written.players_may_create.unwrap_or(true);
        number("max_players", written.max_players, 2, 10_000, &mut self.max_players)?;
        number("max_player_lobbies", written.max_player_lobbies, 0, 5_000, &mut self.max_rooms)?;
        number("max_bots", written.max_bots, 0, 1_000, &mut self.max_bots)?;
        // One player needs one for the game, one for voice, and one more when changing lobbies.
        number("max_per_address", written.max_per_address, 3, 10_000, &mut self.max_per_address)?;
        let mut seats = self.seats as usize;
        number("players_per_lobby", written.players_per_lobby, 2, MAX_PLAYERS as u64, &mut seats)?;
        self.seats = seats as u8;
        self.max_connections = connections(self.max_players);
        time("idle_minutes", written.idle_minutes, (1, 24 * 60), 60, &mut self.idle)?;
        time("reconnect_seconds", written.reconnect_seconds, (5, 120), 1, &mut self.reconnect)?;
        time("match_minutes", written.match_minutes, (2, 60), 60, &mut self.match_limit)?;
        // From when lobbies went back by themselves. Everybody does so when they like now.
        time("results_seconds", written.results_seconds, (5, 600), 1, &mut Duration::default())?;
        self.lobbies = Vec::new();
        for l in written.lobbies {
            let preset =
                l.read(self.house.voice, seats).map_err(|e| format!("lobby \"{}\": {e}", l.name))?;
            for i in 1..=l.count {
                let name = if l.count == 1 { l.name.clone() } else { format!("{} {i}", l.name) };
                if clean_lobby_name(&name).as_ref() != Some(&name) {
                    return Err(format!(
                        "lobby \"{name}\": a name has 1 to {LOBBY_NAME_LENGTH} characters, only letters, \
                         digits, plain punctuation and single spaces"
                    ));
                }
                if self.lobbies.iter().any(|o| o.name == name) {
                    return Err(format!("two lobbies are called \"{name}\""));
                }
                self.lobbies.push(Preset { name, ..preset.clone() });
            }
        }
        if self.lobbies.len() > MAX_LISTED {
            return Err(format!("there can be at most {MAX_LISTED} lobbies"));
        }
        if self.lobbies.is_empty() && (!self.may_create || self.max_rooms == 0) {
            return Err("there are no lobbies and players may not create any, so nobody could play".into());
        }
        Ok(self)
    }

    /// What players are told about this server.
    pub fn house(&self) -> House {
        let reconnect = self.reconnect.as_secs_f32().ceil() as u8;
        House { reconnect, ..self.house.clone() }
    }

    /// `value` is the configuration itself, or the path of a file that holds it.
    pub fn load(self, value: &str) -> Result<Self, String> {
        let value = value.trim();
        if value.is_empty() {
            return Ok(self);
        }
        if value.starts_with('{') {
            return self.read(value);
        }
        let text = std::fs::read_to_string(value)
            .map_err(|e| format!("the file \"{value}\" can't be read: {e}"))?;
        self.read(&text).map_err(|e| format!("in \"{value}\", {e}"))
    }
}

const _: () = assert!(NAME_LENGTH + "'s lobby".len() <= LOBBY_NAME_LENGTH);

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Config, String> {
        Config::default().load(text)
    }

    #[test]
    fn everything_can_be_set_and_nothing_has_to_be() {
        let usual = read("{}").unwrap();
        assert_eq!(format!("{usual:?}"), format!("{:?}", Config::default()));
        assert_eq!(usual.house(), House::default());

        let c = read(
            r#"{"name": "Bruno's garage", "welcome": "Be nice. Race on Fridays!", "password": "open sesame",
                "listed": false, "max_players": 40, "max_player_lobbies": 5, "players_per_lobby": 3,
                "max_per_address": 6, "player_passwords": false, "courses": ["coast bends"],
                "modes": ["race"], "traffic": ["Light", "heavy"], "damage": ["off", "normal"], "weather": ["clear", "surprise me"], "contact": ["off"], "hit_balls": ["on"], "putt_cars": ["golf carts"], "voice": false, "chat": false,
                "idle_minutes": 10, "reconnect_seconds": 60, "match_minutes": 5, "results_seconds": 20,
                "lobbies": [{"name": "Two", "course": "Long Drive", "players_per_lobby": 2, "voice": "off", "contact": "on"},
                            {"name": "Three", "course": "putt palace", "traffic": "heavy", "hit_balls": "off", "putt_cars": "any car"}]}"#,
        )
        .unwrap();
        let house = House {
            name: "Bruno's garage".into(),
            welcome: "Be nice. Race on Fridays!".into(),
            voice: false,
            chat: false,
            passwords: false,
            modes: 0b10,
            courses: 0b10,
            traffic: 0b101,
            damage: 0b011,
            weather: 0b101,
            contact: 0b01,
            balls: 0b10,
            cars: 0b10,
            bots: true,
            reconnect: 60,
        };
        assert_eq!(c.house(), house);
        assert!(c.password.0 == "open sesame" && !c.listed && !format!("{c:?}").contains("sesame"));
        assert_eq!((c.max_players, c.max_rooms, c.seats, c.max_per_address), (40, 5, 3, 6));
        assert!(c.max_connections > 2 * 40);
        assert_eq!([c.idle, c.reconnect, c.match_limit].map(|d| d.as_secs()), [600, 60, 300]);
        assert!(c.lobbies.iter().all(|l| l.hear == Hear::Off));
        assert_eq!([c.lobbies[0].seats, c.lobbies[1].seats], [2, 3]);
        assert_eq!([c.lobbies[0].contact, c.lobbies[1].contact], [true, true]);
        let of = |i: usize| (c.lobbies[i].density, c.lobbies[i].balls, c.lobbies[i].carts);
        assert_eq!([of(0), of(1)], [(1, true, true), (3, false, false)]);
    }

    #[test]
    fn mistakes_are_explained_without_giving_passwords_away() {
        let lobby = |rest: &str| format!(r#"{{"lobbies": [{{"name": "A", "course": "Long Drive"{rest}}}]}}"#);
        for (text, hint) in [
            ("{".into(), "not valid"),
            (r#"{"lobys": []}"#.into(), "unknown field `lobys`"),
            (r#"{"lobbies": [{"name": "A"}]}"#.into(), "missing field `course`"),
            (r#"{"lobbies": [{"name": "A", "course": "Moon"}]}"#.into(), "\"Coast Bends\""),
            (lobby(r#", "mode": "polo""#), "\"golf\", \"race\", \"cut up\""),
            (lobby(r#", "traffic": "some""#), "\"heavy\""),
            (lobby(r#", "count": 0"#), "count must be"),
            (lobby(r#", "count": 500"#), "count must be"),
            (lobby(r#", "password": """#), "1 to 32 characters"),
            (lobby(r#", "password": 12345"#), "in quotes"),
            (lobby(r#", "password": "12345678901234567890123456789012345""#), "1 to 32 characters"),
            (lobby("").replace("\"A\"", "\"  A\""), "a name has"),
            (lobby("").replace("\"A\"", "\"An extremely long lobby name\""), "a name has"),
            (r#"{"lobbies": [{"name": "A", "course": "Long Drive"}, {"name": "A", "course": "Long Drive"}]}"#.into(), "two lobbies"),
            (r#"{"players_may_create": false}"#.into(), "nobody could play"),
            (r#"{"name": "a\tb"}"#.into(), "\"name\" can have"),
            (r#"{"welcome": "So  much space"}"#.into(), "\"welcome\" can have"),
            (r#"{"password": 12345}"#.into(), "in quotes"),
            (r#"{"password": ""}"#.into(), "\"password\": a password has"),
            (r#"{"max_players": 1}"#.into(), "\"max_players\" must be from 2"),
            (r#"{"max_players": -5}"#.into(), "not valid"),
            (r#"{"max_player_lobbies": 100000}"#.into(), "must be from 0 to 5000"),
            (r#"{"players_per_lobby": 5}"#.into(), "must be from 2 to 4, not 5"),
            (r#"{"max_per_address": 2}"#.into(), "must be from 3"),
            (r#"{"idle_minutes": 0}"#.into(), "must be from 1"),
            (r#"{"reconnect_seconds": 1000}"#.into(), "must be from 5 to 120"),
            (r#"{"match_minutes": 1}"#.into(), "must be from 2 to 60"),
            (r#"{"results_seconds": 1}"#.into(), "must be from 5"),
            (r#"{"courses": []}"#.into(), "\"courses\" is empty"),
            (r#"{"modes": ["polo"]}"#.into(), "\"golf\", \"race\", \"cut up\""),
            (r#"{"traffic": ["some"]}"#.into(), "\"heavy\""),
            (r#"{"damage": ["some"]}"#.into(), "\"Brutal\""),
            (lobby(r#", "damage": "some""#), "\"Brutal\""),
            (lobby(r#", "weather": "snow""#), "\"Surprise me\""),
            (r#"{"voice": "nearby"}"#.into(), "expected a boolean"),
            (lobby(r#", "players_per_lobby": 9"#), "lobby \"A\": \"players_per_lobby\" must be"),
            (lobby(r#", "voice": "nearby""#).replacen('{', r#"{"voice": false, "#, 1), "false for the whole server"),
            ("nowhere/at-all.json".into(), "can't be read"),
        ] {
            let error = read(&text).unwrap_err();
            assert!(error.contains(hint), "{text}: {error}");
            assert!(!error.contains("12345"), "{error}");
        }
    }
}
