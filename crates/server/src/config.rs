//! What whoever runs the server can choose. The same JSON works as an
//! environment variable and as a file, see docs/SERVER.md.

use std::{path::PathBuf, sync::Arc, time::Duration};

use protocol::{
    Bots, Evening, Hear, House, LOBBY_NAME_LENGTH, MAX_BOTS, MAX_LISTED, MAX_PLAYERS, Mode, NAME_LENGTH, PASSWORD_LENGTH, Password, SPACINGS,
    Skill, WELCOME_LENGTH, clean_lobby_name, clean_welcome,
};
use serde::{Deserialize, Deserializer};
use sim::{Forecast, Harm, Road};

use crate::{discord::Hook, limits::Range};

#[derive(Clone, Debug)]
pub struct Config {
    /// Read the player's address from `X-Forwarded-For`. Only safe when every
    /// connection comes through our own proxy.
    pub trust_proxy: bool,
    /// Who may connect, or everybody if there is nothing here. Behind our own proxy it is whoever connects to that.
    pub only_from: Vec<Range>,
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
    /// To read what players report, see `reports`. Empty if nobody wants to know, and then they can't.
    pub reports: Password,
    /// Hours that the owner's clock is ahead of UTC, in seconds. The days that are counted begin at their midnight.
    pub utc_offset: i64,
    /// Where a word goes when something needs the owner. None if they don't want any.
    pub discord: Option<Hook>,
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
            only_from: Vec::new(),
            house: House::default(),
            password: Password::default(),
            reports: Password::default(),
            utc_offset: 0,
            discord: None,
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
    /// Whether golf shows where the ball would go.
    pub aim_line: bool,
    /// Whether it is Party Night, whatever the course.
    pub evening: Evening,
    pub hear: Hear,
    pub seats: u8,
    pub bots: Bots,
}

const TRAFFIC: [&str; SPACINGS.len()] = ["light", "medium", "heavy", "none"];
const MODES: [&str; 7] = ["golf", "race", "cut up", "getaway", "party night", "downhill", "car meet"];
const OFF_ON: [&str; 2] = ["off", "on"];
const CARS: [&str; 2] = ["any car", "golf carts"];

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Written {
    name: Option<String>,
    welcome: Option<String>,
    #[serde(deserialize_with = "secret")]
    password: Option<String>,
    #[serde(deserialize_with = "secret")]
    reports_password: Option<String>,
    #[serde(deserialize_with = "secret")]
    discord_webhook: Option<String>,
    utc_offset: Option<f64>,
    only_from: Vec<String>,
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
    /// Which way round, on a course with more than one.
    route: Option<String>,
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
    aiming_line: Option<String>,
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
fn bits(key: &str, what: &str, words: Option<Vec<String>>, options: &[&str]) -> Result<u16, String> {
    let Some(words) = words else { return Ok(u16::MAX) };
    if words.is_empty() {
        return Err(format!("\"{key}\" is empty, so nothing could be played. Leave it out to allow everything"));
    }
    words.iter().try_fold(0, |all, word| Ok(all | 1 << choose(what, word, options)?))
}

/// The same for lists that will never be longer than eight.
fn few(key: &str, what: &str, words: Option<Vec<String>>, options: &[&str]) -> Result<u8, String> {
    Ok(bits(key, what, words, options)? as u8)
}

/// A bit for the number of each course, from one for its place in `Road::EVERY`.
fn by_number(places: u16) -> u32 {
    let chosen = Road::EVERY.into_iter().enumerate().filter(|(i, _)| places >> i & 1 == 1);
    if places == u16::MAX { u32::MAX } else { chosen.fold(0, |all, (_, road)| all | 1 << road.index()) }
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
        // "everyone" is what "natural" was called at first.
        let hears = ["natural", "nearby", "off", "everyone", "all talk"];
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
        let party = mode == 4;
        let road = if mode == 2 {
            // It has a road of its own.
            Road::CutUp
        } else if mode == 5 {
            Road::Downhill
        } else if mode == 6 {
            // At the mall, unless it says where.
            let at = self.course.as_ref().map(|c| choose("course", c, &Road::MEETS.map(Road::name))).transpose()?;
            Road::MEETS[at.unwrap_or(0)]
        } else if party {
            // A bit of everything.
            Road::default()
        } else {
            let course = self.course.as_ref().ok_or("missing field `course`")?;
            Road::EVERY[choose("course", course, &courses)?]
        };
        let routes = road.routes();
        let road = match &self.route {
            Some(_) if routes.is_empty() => return Err(format!("only {} has a \"route\"", Road::DivotDowns.name())),
            Some(way) => routes[choose("route", way, &routes.iter().map(|r| r.0).collect::<Vec<_>>())?].1,
            None => road,
        };
        let word = |what, word: &Option<String>, words: &[&str]| word.as_ref().map(|w| choose(what, w, words)).transpose();
        let contact = word("contact", &self.contact, &OFF_ON)?;
        let mode = [Mode::Golf, Mode::Race, Mode::Race, Mode::Getaway, Mode::Golf, Mode::Race, Mode::Race][mode];
        if road == Road::PuttPalace && mode != Mode::Golf {
            return Err(format!("{} is only for golf", road.name()));
        }
        if road.is_dirt() && mode != Mode::Race {
            return Err(format!("{} is only for races. Write \"mode\": \"race\"", road.name()));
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
            contact: contact.map_or(!party && road.contact(), |c| c == 1),
            balls: word("hit_balls", &self.hit_balls, &OFF_ON)? != Some(0),
            carts: word("putt_cars", &self.putt_cars, &CARS)? != Some(0),
            aim_line: word("aiming_line", &self.aiming_line, &OFF_ON)? != Some(0),
            evening: if party { Evening::Whole } else { Evening::None },
            hear: [Hear::Natural, Hear::Nearby, Hear::Off, Hear::Natural, Hear::All][hear.unwrap_or(if voice { 0 } else { 2 })],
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
            courses: by_number(bits("courses", "course", written.courses, &courses)?),
            modes: few("modes", "mode", written.modes, &MODES)?,
            traffic: few("traffic", "traffic", written.traffic, &TRAFFIC)?,
            damage: few("damage", "damage", written.damage, &Harm::ALL.map(Harm::name))?,
            weather: few("weather", "weather", written.weather, &Forecast::ALL.map(Forecast::name))?,
            contact: few("contact", "contact", written.contact, &OFF_ON)?,
            balls: few("hit_balls", "hit_balls", written.hit_balls, &OFF_ON)?,
            cars: few("putt_cars", "putt_cars", written.putt_cars, &CARS)?,
            ..self.house
        };
        self.password = password(written.password).map_err(|e| format!("\"password\": {e}"))?;
        if let Some(written) = written.reports_password {
            self = self.reports_password(written).map_err(|e| format!("\"reports_password\": {e}"))?;
        }
        if let Some(written) = written.discord_webhook {
            self = self.discord_webhook(&written);
        }
        // Some places are half an hour or a quarter off.
        self.utc_offset = match written.utc_offset {
            Some(hours) if !(-12.0..=14.0).contains(&hours) || (hours * 4.0).fract() != 0.0 => {
                return Err(format!("\"utc_offset\" is how many hours your clock is ahead of UTC, from -12 to 14, such as -6 or 5.5, not {hours}"));
            }
            Some(hours) => (hours * 3600.0) as i64,
            None => 0,
        };
        self.only_from = written.only_from.iter().map(|t| Range::read(t).ok_or(t)).collect::<Result<_, _>>().map_err(|t| {
            format!("\"only_from\": \"{t}\" is no address. Write \"cloudflare\", or one like \"203.0.113.7\" or \"203.0.113.0/24\"")
        })?;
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

    /// The password for the page with the reports. It can come by itself, so that it can be kept secret and the rest read.
    pub fn reports_password(mut self, written: String) -> Result<Self, String> {
        self.reports = password(Some(written))?;
        if self.reports.0.chars().count() < 12 {
            return Err("this needs at least 12 characters, as anybody can try to guess it".into());
        }
        Ok(self)
    }

    /// The address of a webhook of Discord, for a word when something needs the owner. Nothing here says no to it out
    /// loud with the address: whoever reads the log could write to the channel. One that can't be used is no reason
    /// not to start, so there are no notes then.
    pub fn discord_webhook(mut self, written: &str) -> Self {
        self.discord = Hook::read(written.trim());
        if self.discord.is_none() && !written.trim().is_empty() {
            eprintln!("The address for Discord can't be used, so there are no notes. It begins with https://discord.com/api/webhooks/ and has a number and a key after it.");
        }
        self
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
    fn the_owners_clock_and_discord_are_read_and_a_wrong_address_stops_nothing() {
        let c = read(r#"{"utc_offset": -6, "discord_webhook": "https://discord.com/api/webhooks/123/abc_DEF-4"}"#).unwrap();
        assert!(c.utc_offset == -6 * 3600 && c.discord.is_some() && !format!("{c:?}").contains("abc_DEF"));
        assert_eq!(read(r#"{"utc_offset": 5.75}"#).unwrap().utc_offset, 20_700);
        for wrong in ["15", "-13", "0.1", "\"-6\""] {
            assert!(read(&format!(r#"{{"utc_offset": {wrong}}}"#)).is_err(), "{wrong}");
        }
        for wrong in ["", "https://example.com/api/webhooks/1/secret", "https://discord.com/api/webhooks/1/secret?wait=true"] {
            assert!(read(&format!(r#"{{"discord_webhook": "{wrong}"}}"#)).unwrap().discord.is_none(), "{wrong}");
        }
        let said = read(r#"{"discord_webhook": 5}"#).unwrap_err();
        assert!(said.contains("in quotes"), "{said}");
    }

    #[test]
    fn a_lobby_on_the_oval_can_say_which_way_round() {
        let road = |course: &str, more: &str| {
            let c = read(&format!(r#"{{"lobbies": [{{"name": "A", "course": "{course}", "mode": "race"{more}}}]}}"#))?;
            Ok::<_, String>(c.lobbies[0].road)
        };
        assert_eq!(road("Divot Downs", "").unwrap(), Road::DivotDowns.index());
        assert_eq!(road("Divot Downs", r#", "route": "Short Game""#).unwrap(), Road::ShortGame.index());
        assert!(road("Divot Downs", r#", "route": "Back Nine""#).is_err() && road("Long Drive", r#", "route": "Short Game""#).is_err());
    }

    #[test]
    fn passwords_are_never_shown() {
        let c = read(r#"{"password": "open sesame", "listed": false}"#).unwrap();
        assert!(c.password.0 == "open sesame" && !format!("{c:?}").contains("sesame"));
        for wrong in ["12345", "\"12345678901234567890123456789012345\""] {
            let lobby = format!(r#"{{"lobbies": [{{"name": "A", "course": "Long Drive", "password": {wrong}}}]}}"#);
            for text in [lobby, format!(r#"{{"password": {wrong}}}"#)] {
                assert!(!read(&text).unwrap_err().contains("12345"), "{text}");
            }
        }
    }
}
