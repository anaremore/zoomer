//! What whoever runs the server can choose. The same JSON works as an
//! environment variable and as a file, see the README.

use std::time::Duration;

use protocol::{Hear, MAX_LISTED, Mode, NAME_LENGTH, PASSWORD_LENGTH, Password, SPACINGS, clean_lobby_name};
use serde::{Deserialize, Deserializer};
use sim::Road;

#[derive(Clone, Debug)]
pub struct Config {
    /// Read the player's address from `X-Forwarded-For`. Only safe when every
    /// connection comes through our own proxy.
    pub trust_proxy: bool,
    /// Lobbies that are always there.
    pub lobbies: Vec<Preset>,
    /// Whether players may open their own lobbies, and how many there can be.
    pub may_create: bool,
    pub max_rooms: usize,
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
    /// How long they show the results, unless everyone wants to go on sooner.
    pub results: Duration,
    /// Whoever does nothing for this long between their matches has to go, or they
    /// would keep the others waiting.
    pub away: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trust_proxy: false,
            lobbies: Vec::new(),
            may_create: true,
            max_rooms: 200,
            max_connections: 1000,
            max_per_address: 16,
            finish_limit: Duration::from_secs(60),
            reconnect: Duration::from_secs(15),
            silence: Duration::from_secs(8),
            idle: Duration::from_secs(30 * 60),
            match_limit: Duration::from_secs(10 * 60),
            fastest: Duration::from_secs(25),
            countdown: Duration::from_secs(5),
            results: Duration::from_secs(30),
            away: Duration::from_secs(3 * 60),
        }
    }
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
    pub hear: Hear,
}

const TRAFFIC: [&str; SPACINGS.len()] = ["light", "medium", "heavy"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    #[serde(default = "yes")]
    players_may_create: bool,
    max_player_lobbies: Option<usize>,
    #[serde(default)]
    lobbies: Vec<WrittenLobby>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenLobby {
    name: String,
    course: String,
    #[serde(default = "golf")]
    mode: String,
    #[serde(default = "medium")]
    traffic: String,
    #[serde(default = "everyone")]
    voice: String,
    #[serde(default, deserialize_with = "secret")]
    password: Option<String>,
    #[serde(default = "one")]
    count: usize,
}

fn yes() -> bool {
    true
}
fn golf() -> String {
    "golf".into()
}
fn medium() -> String {
    "medium".into()
}
fn everyone() -> String {
    "everyone".into()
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
fn choose(lobby: &str, what: &str, word: &str, options: &[&str]) -> Result<usize, String> {
    options.iter().position(|o| o.eq_ignore_ascii_case(word.trim())).ok_or_else(|| {
        let known = options.iter().map(|o| format!("\"{o}\"")).collect::<Vec<_>>().join(", ");
        format!("lobby \"{lobby}\": there is no {what} \"{word}\". Choose from {known}")
    })
}

impl Config {
    /// Takes over what `text` says. An error says what to fix, and never a password.
    pub fn read(mut self, text: &str) -> Result<Self, String> {
        let written: Written = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("this is not valid: {e}"))?;
        self.may_create = written.players_may_create;
        self.max_rooms = written.max_player_lobbies.unwrap_or(self.max_rooms);
        self.lobbies = Vec::new();
        for l in written.lobbies {
            let courses = Road::ALL.map(Road::name);
            let preset = Preset {
                name: String::new(),
                road: choose(&l.name, "course", &l.course, &courses)? as u8,
                mode: [Mode::Golf, Mode::Race][choose(&l.name, "mode", &l.mode, &["golf", "race"])?],
                density: choose(&l.name, "traffic", &l.traffic, &TRAFFIC)? as u8,
                hear: [Hear::Everyone, Hear::Nearby, Hear::Off]
                    [choose(&l.name, "voice", &l.voice, &["everyone", "nearby", "off"])?],
                password: Password(l.password.clone().unwrap_or_default()),
            };
            if l.password.as_ref().is_some_and(String::is_empty) || !preset.password.is_valid() {
                return Err(format!(
                    "lobby \"{}\": a password has 1 to {PASSWORD_LENGTH} characters. \
                     Leave it out for a lobby anyone can enter",
                    l.name
                ));
            }
            if l.count == 0 || l.count > MAX_LISTED {
                return Err(format!("lobby \"{}\": count must be from 1 to {MAX_LISTED}", l.name));
            }
            for i in 1..=l.count {
                let name = if l.count == 1 { l.name.clone() } else { format!("{} {i}", l.name) };
                if clean_lobby_name(&name).as_ref() != Some(&name) {
                    return Err(format!(
                        "lobby \"{name}\": a name has 1 to {} characters, only letters, digits, \
                         plain punctuation and single spaces",
                        protocol::LOBBY_NAME_LENGTH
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

const _: () = assert!(NAME_LENGTH + "'s lobby".len() <= protocol::LOBBY_NAME_LENGTH);

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Config, String> {
        Config::default().load(text)
    }

    #[test]
    fn lobbies_are_read_from_one_line_or_a_file() {
        let text = r#"{"players_may_create": false, "max_player_lobbies": 7, "lobbies": [
            {"name": "Coast race", "course": "Coast Bends", "mode": "race", "traffic": "light",
             "voice": "nearby", "count": 2},
            {"name": "Friends", "course": "long drive", "password": "tea time"}]}"#;
        let config = read(&text.replace('\n', " ")).unwrap();
        assert!(!config.may_create && config.max_rooms == 7);
        let names: Vec<_> = config.lobbies.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Coast race 1", "Coast race 2", "Friends"]);
        let (race, friends) = (&config.lobbies[1], &config.lobbies[2]);
        assert_eq!((race.mode, race.road, race.density, race.hear), (Mode::Race, 1, 0, Hear::Nearby));
        assert_eq!((friends.mode, friends.road, friends.density), (Mode::Golf, 0, 1));
        assert!(friends.password.0 == "tea time" && race.password.0.is_empty());

        let path = std::env::temp_dir().join(format!("zoomer-config-{}.json", std::process::id()));
        std::fs::write(&path, text).unwrap();
        let from_file = read(path.to_str().unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(from_file.lobbies, config.lobbies);
        assert!(read("  ").unwrap().may_create && read("{}").unwrap().lobbies.is_empty());
    }

    #[test]
    fn mistakes_are_explained_without_giving_passwords_away() {
        let lobby = |rest: &str| format!(r#"{{"lobbies": [{{"name": "A", "course": "Long Drive"{rest}}}]}}"#);
        for (text, hint) in [
            ("{".into(), "not valid"),
            (r#"{"lobys": []}"#.into(), "unknown field `lobys`"),
            (r#"{"lobbies": [{"name": "A"}]}"#.into(), "missing field `course`"),
            (r#"{"lobbies": [{"name": "A", "course": "Moon"}]}"#.into(), "\"Coast Bends\""),
            (lobby(r#", "mode": "polo""#), "\"golf\", \"race\""),
            (lobby(r#", "traffic": "none""#), "\"heavy\""),
            (lobby(r#", "count": 0"#), "count must be"),
            (lobby(r#", "count": 500"#), "count must be"),
            (lobby(r#", "password": """#), "1 to 32 characters"),
            (lobby(r#", "password": 12345"#), "in quotes"),
            (lobby(r#", "password": "12345678901234567890123456789012345""#), "1 to 32 characters"),
            (lobby("").replace("\"A\"", "\"  A\""), "a name has"),
            (lobby("").replace("\"A\"", "\"An extremely long lobby name\""), "a name has"),
            (r#"{"lobbies": [{"name": "A", "course": "Long Drive"}, {"name": "A", "course": "Long Drive"}]}"#.into(), "two lobbies"),
            (r#"{"players_may_create": false}"#.into(), "nobody could play"),
            ("nowhere/at-all.json".into(), "can't be read"),
        ] {
            let error = read(&text).unwrap_err();
            assert!(error.contains(hint), "{text}: {error}");
            assert!(!error.contains("12345"), "{error}");
        }
    }
}
