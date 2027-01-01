//! The game's side of the leaderboards: the layout of the week, handing in rounds, also
//! those from when there was no connection, and what the page and the results show.
//!
//! The rules of who may see what are the server's. Nothing here ever waits: `net::Office`
//! does the talking on a thread of its own.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use bevy::prelude::*;
use identity::{
    Identity, PROOF,
    boards::{Card, Shown, Week, week_of},
    digest_of,
};
use protocol::{Board, Class, Desk, Listing, Place, Query, Row, Token, Unfit, Verdict, When, clean_name};
use sim::{CarKind, Harm, Mode, Recording, Road, Weather};

use crate::{
    Game,
    badge::Honor,
    daily::{Daily, PATIENCE},
    friends::Friends,
    menu::Menu,
    net::{Job, News, Office, Online, Session, Status, known_as},
    settings::{MatchSetup, Screen, Settings},
};

/// The server takes rounds for this many weeks after their own.
const WEEKS: u32 = 8;
const NOWHERE: &str = "The leaderboards are on a server, and you haven't chosen one yet. You do that under Multiplayer.";
/// Rounds waiting for a server, at most.
const MOST_WAITING: usize = 300;
/// Seconds between tries to hand in what is left.
const AGAIN: f32 = 180.0;
/// Someone who steps through the choices sees the last one only.
const SETTLE: f32 = 0.25;

/// Which board is being looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub solo: bool,
    /// Only the player and their friends.
    pub friends: bool,
    /// This many weeks ago, or all time.
    pub ago: Option<u32>,
    pub road: Road,
    pub mode: Mode,
    pub density: usize,
    pub harm: Harm,
    pub weather: Weather,
    pub class: Class,
    /// The one that `Class::One` is about, or would be.
    pub car: CarKind,
    /// The course to go back to from mini golf, Cut Up and Downhill, which have only one.
    pub before: Road,
}

impl Choice {
    /// Cars or motorcycles, whichever this one is.
    fn among(self, car: CarKind) -> Self {
        Self { class: Class::of(car.index()), car, ..self }
    }

    pub fn only(self, car: CarKind) -> Self {
        Self { class: Class::One(car.index()), car, ..self }
    }

    /// Played in one way only, and ranked alone: see `Board::is_valid`.
    pub fn is_special(&self) -> bool {
        matches!(self.road, Road::PuttPalace | Road::CutUp | Road::Downhill)
    }

    /// What it really stands for, without what makes no sense there.
    pub fn plain(self) -> Self {
        let s = sim::Setup {
            road: self.road,
            mode: self.mode,
            density: self.density as u8,
            car: self.car,
            harm: self.harm,
            weather: self.weather,
            tires: default(),
            seed: 0,
        }
        .plain();
        let class = if self.road == Road::PuttPalace { Class::Cars } else { self.class };
        Self { solo: self.solo || self.is_special(), mode: s.mode, density: s.density.into(), harm: s.harm, weather: s.weather, class, ..self }
    }
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            solo: true,
            friends: false,
            ago: Some(0),
            road: default(),
            mode: Mode::Golf,
            density: 1,
            harm: default(),
            weather: default(),
            class: default(),
            car: default(),
            before: default(),
        }
    }
}

/// How the round that was just played did on the boards.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Fate {
    #[default]
    None,
    /// It was never meant for them, and why.
    JustForFun(&'static str),
    HandingIn,
    /// On this PC, until the server can be reached.
    Kept,
    /// The same, but it could not be written down, so it is gone when the game closes.
    Unsaved,
    Said(Verdict),
}

impl Fate {
    /// At most some 40 characters, as it stands beside a lot of other things. `rode` a motorcycle.
    pub fn text(self, rode: bool) -> String {
        match self {
            Fate::None => String::new(),
            Fate::JustForFun(why) => format!("Just for fun: {why}"),
            Fate::HandingIn => "On its way to the leaderboards".into(),
            Fate::Kept => "Will be sent when the server is back".into(),
            Fate::Unsaved => "Not saved, but still trying to send it".into(),
            Fate::Said(Verdict::Later | Verdict::Refused(Unfit::TooMany)) => "Will be sent a little later".into(),
            Fate::Said(Verdict::Waiting(0)) => "The server is checking it".into(),
            Fate::Said(Verdict::Waiting(n)) => format!("The server checks {n} others first"),
            Fate::Said(Verdict::Refused(why)) => refused(why).into(),
            Fate::Said(Verdict::Counts { best, week, always }) => {
                let places = places(week, always, rode);
                match best {
                    _ if places.is_empty() => "Not among the best of the week yet".into(),
                    true => places,
                    false => format!("Still {places}"),
                }
            }
        }
    }
}

/// `Unfit::text` in fewer words.
fn refused(why: Unfit) -> &'static str {
    match why {
        Unfit::Garbage => "Not counted: the record is damaged",
        Unfit::Rules => "Not counted: other version of the game",
        Unfit::Layout => "Not counted: its week is over",
        Unfit::Computer => "Not counted: the computer drove",
        Unfit::Untrue => "Not counted: the replay went differently",
        Unfit::Copy => "Not counted: somebody else drove this",
        Unfit::Struck => "Taken down by the owner of the server",
        Unfit::Off => "You are not on the leaderboards",
        Unfit::TooMany => "Too many at once. Will be sent later",
        Unfit::Tires => "Not counted: not on street tires",
    }
}

/// "#3 of 41 this week, #12 of 230 ever", or "of 41 riders", as those have boards of their own.
fn places(week: Place, always: Place, rode: bool) -> String {
    let one = |place: Place, when: &str| place.map(|(rank, of)| format!("#{rank} of {of} {when}"));
    let first = if rode { "riders this week" } else { "this week" };
    let all: Vec<String> = [one(week, first), one(always, "ever")].into_iter().flatten().collect();
    all.join(", ")
}

/// How many `few` shows.
const FEW: usize = 5;

/// The rows for a small list: the best, the player's own and their friends, and then the next
/// from the top. Whoever is blocked is left out, so a rank may be missing.
pub fn few<'a>(listing: &'a Listing, friends: &[[u8; 4]], blocked: &[[u8; 4]]) -> Vec<&'a Row> {
    // Those who hide their name have no tag.
    let among = |r: &Row, tags: &[[u8; 4]]| r.tag != [0; 4] && tags.contains(&r.tag);
    let mut all: Vec<&Row> = listing.rows.iter().filter(|r| r.you || !among(r, blocked)).collect();
    if !all.iter().any(|r| r.you) {
        // Further down than the server lists.
        all.extend(listing.you.iter());
    }
    let first = all.first().map(|r| r.rank);
    all.sort_by_key(|r| {
        let turn = if r.you { 0 } else if Some(r.rank) == first { 1 } else if among(r, friends) { 2 } else { 3 };
        (turn, r.rank)
    });
    all.truncate(FEW);
    all.sort_by_key(|r| r.rank);
    all
}

struct Ranked {
    board: Board,
    class: Class,
    /// This week and of all time, as far as they are known.
    places: [Option<Place>; 2],
    /// How long we took, in steps.
    ticks: u32,
    /// Whether the place of the week is that of this very match.
    best: bool,
}

#[derive(Resource, Default)]
pub struct Boards {
    /// Missing in automated runs. Then nothing can be signed.
    player: Option<Arc<Identity>>,
    /// Where rounds wait. Every server has a folder of its own in it.
    folder: Option<PathBuf>,
    server: Option<String>,
    office: Option<Office>,
    password: Option<protocol::Password>,
    desk: Option<Desk>,
    /// The latest layout that this server has told us.
    week: Option<Week>,
    /// Seconds until these are worth another try.
    week_again: f32,
    rounds_again: f32,
    seat_again: f32,
    /// How long to wait after the next try that fails.
    seat_pause: f32,
    pub choice: Choice,
    /// Since the choice changed.
    settled: f32,
    asked: Option<Query>,
    /// The answer to the choice, once it is there.
    pub listing: Option<Listing>,
    /// Why there is none, in plain words.
    pub problem: Option<String>,
    /// The replay that was asked for: whose it is.
    fetching: Option<String>,
    /// It is not to be watched but driven, in this car.
    drives: Option<CarKind>,
    pub fate: Fate,
    /// It was on a motorcycle.
    pub rode: bool,
    /// The file that `fate` is about.
    latest: Option<String>,
    /// The board that it is for, and once that is known, who is right above us there: the place,
    /// the name and the result in steps.
    near: Option<(Query, Option<(u32, String, u32)>)>,
    /// Our place there and how many there are, if it is only about one vehicle: see `finished`.
    pub among: Option<(u32, u32)>,
    /// Rounds that wait and could not be written to the disk, by the name of the file that they would have.
    unsaved: Vec<(String, Vec<u8>)>,
    /// The scores of rounds that are being handed in, by the name of their file.
    sent: HashMap<String, u32>,
    /// The seat that we proved is ours, and whether the server agreed.
    seat: Option<((String, Token), Option<bool>)>,
    /// After a match: the board it was for, and our places there.
    ranked: Option<Ranked>,
    /// Our place on the board of a week, whenever we hear of one. `feats` takes it.
    pub placed: Option<u32>,
    /// How this server shows us, as far as it told us: when that was signed, and what.
    card: Option<(u64, Shown, String)>,
    /// A card on its way.
    carding: Option<(u64, Shown, String)>,
    /// What a server that doesn't know us had no use for. Only something new is told again.
    unknown: Option<(Shown, String)>,
    /// So that two cards never have the same time.
    last_at: u64,
    /// Seconds since 1970 instead of the system's, so that pictures don't depend on the date.
    pub clock: Option<u64>,
}

impl Boards {
    pub fn new(folder: Option<&Path>, player: Option<Arc<Identity>>) -> Self {
        Self { folder: folder.map(|f| f.join("leaderboards")), player, ..default() }
    }

    fn me(&self) -> Option<[u8; 32]> {
        self.player.as_ref().map(|p| p.id().0)
    }

    /// Seconds since 1970.
    pub fn now(&self) -> u64 {
        self.clock.unwrap_or_else(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()))
    }

    /// The traffic of the week, if rounds with it can still be handed in.
    pub fn layout(&self) -> Option<Week> {
        self.week.filter(|w| w.number + WEEKS >= week_of(self.now()))
    }

    /// The traffic of exactly this week.
    pub fn layout_of(&self, week: u32) -> Option<Week> {
        self.week.filter(|w| w.number == week)
    }

    /// Whether a solo round counts if it starts now, or why not.
    pub fn verdict(&self, settings: &Settings, bot: bool) -> Result<&'static str, &'static str> {
        let closed = self.desk.is_some_and(|d| !d.open);
        let car = settings.solo.car(settings.car);
        let tires = crate::tuning::tires(car, settings.looks.of(car));
        match self.layout() {
            _ if settings.solo.is_putt() && !settings.solo.carts => Err("Just for fun: here only rounds in the golf cart count for the leaderboards"),
            _ if settings.server.is_empty() => Err("Just for fun: the leaderboards are on a server, and you have none yet"),
            _ if !settings.weekly && !settings.solo.is_putt() && !settings.solo.is_cut_up() && !settings.against_clock() => Err("Just for fun. To count, set Traffic pattern to Weekly leaderboard"),
            _ if settings.shown == Shown::Off => Err("Just for fun: you left the leaderboards in Settings"),
            _ if tires != sim::Tires::Street => Err("Just for fun: only rounds on street tires count for the leaderboards"),
            _ if bot => Err("Just for fun: the computer drives"),
            None if closed || self.problem.is_some() => Err("Just for fun: there is no word from the leaderboards, so no traffic of the week"),
            None => Err("Looking for this week's traffic..."),
            _ if self.player.is_none() => Err("Just for fun: the key that signs your rounds is missing"),
            Some(w) if w.number < week_of(self.now()) => Ok("Counts for the leaderboards, with the last traffic we know"),
            Some(_) => Ok("Counts for this week's leaderboards"),
        }
    }

    /// Whether today's drive counts if it starts now, or why not.
    pub fn today(&self, d: &Daily, settings: &Settings, bot: bool) -> Result<&'static str, &'static str> {
        match self.desk {
            _ if settings.server.is_empty() => Err("Just for fun: the leaderboards are on a server, and you have none yet"),
            _ if settings.shown == Shown::Off => Err("Just for fun: you left the leaderboards in Settings"),
            _ if bot => Err("Just for fun: the computer drives"),
            _ if self.player.is_none() => Err("Just for fun: the key that signs your rounds is missing"),
            _ if self.layout_of(d.week).is_some() => Ok("Counts for this week's leaderboards"),
            Some(desk) if desk.open && desk.week != d.week => Err("Just for fun: your PC and the server don't agree on the date"),
            _ if self.looking(d, settings) => Err("Looking for this week's traffic..."),
            _ => Err("Just for fun: no word from the leaderboards, so the traffic comes from the date"),
        }
    }

    /// The traffic for today's drive may still come, so a start had better wait.
    pub fn looking(&self, d: &Daily, settings: &Settings) -> bool {
        !settings.server.is_empty()
            && settings.shown != Shown::Off
            && self.player.is_some()
            && self.problem.is_none()
            && self.layout_of(d.week).is_none()
            && self.desk.is_none_or(|desk| desk.open && desk.week == d.week)
            && self.settled < PATIENCE
    }

    /// The number of the week as the server counts.
    fn this_week(&self) -> u32 {
        self.desk.map_or_else(|| week_of(self.now()), |d| d.week)
    }

    pub fn query(&self) -> Query {
        let c = self.choice.plain();
        let board = Board {
            solo: c.solo,
            rules: c.class.rules(),
            road: c.road.index(),
            mode: c.mode.into(),
            density: c.density as u8,
            damage: c.harm.index(),
            weather: c.weather.index(),
        };
        let when = c.ago.map_or(When::Always, |ago| When::Week(self.this_week().saturating_sub(ago)));
        Query { board, when, class: c.class, me: self.me(), friends: c.friends }
    }

    /// The page opens on what the player plays and drives.
    pub fn open(&mut self, settings: &Settings) {
        let s = settings.solo;
        self.choice = Choice {
            solo: self.choice.solo,
            road: if sim::Road::ALL.contains(&s.road) || s.is_putt() || s.is_cut_up() || s.is_downhill() { s.road } else { default() },
            mode: s.mode,
            density: s.density,
            harm: s.harm,
            weather: s.weather.decide(self.layout().map_or(0, |w| w.seed(s.road, s.mode, s.density as u8))),
            ..default()
        }
        .among(settings.drives());
        self.look();
    }

    /// The page opens on the board that a round is for.
    pub fn open_on(&mut self, w: &sim::World, density: usize, car: CarKind) {
        self.choice = Choice { road: w.road, mode: w.mode, density, harm: w.harm, weather: w.weather, ..default() }.among(car);
        self.look();
    }

    /// The board of today's drive, with its car.
    pub fn open_today(&mut self, d: &Daily) {
        // What it said before the week changed says nothing about the date.
        self.desk = self.desk.filter(|desk| desk.week >= week_of(self.now()));
        self.choice = Choice {
            ago: Some(self.this_week().saturating_sub(d.week)),
            road: d.road,
            mode: d.card.mode,
            density: usize::from(d.card.density),
            harm: Harm::Normal,
            weather: if d.card.rain { Weather::Rain } else { Weather::Clear },
            ..default()
        }
        .only(d.card.car);
        self.look();
        self.week_again = 0.0;
    }

    /// Something else was chosen.
    pub fn look(&mut self) {
        (self.asked, self.listing, self.problem, self.settled) = (None, None, None, 0.0);
    }

    pub fn rows(&self) -> &[Row] {
        self.listing.as_ref().map_or(&[], |l| &l.rows)
    }

    /// Whether matches get on the boards of this server. True until we know better.
    pub fn takes_matches(&self) -> bool {
        self.desk.is_none_or(|d| d.matches)
    }

    /// Whether this game can play the round behind this row.
    pub fn can_watch(&self, row: &Row) -> bool {
        self.choice.plain().solo && row.replay
    }

    pub fn is_fetching(&self) -> bool {
        self.fetching.is_some()
    }

    pub fn watch(&mut self, at: usize) {
        let Some(row) = self.rows().get(at).filter(|r| self.can_watch(r)).cloned() else { return };
        if self.fetching.is_none() {
            self.ask(Job::Watch(row.number));
            self.drives = None;
            self.fetching = Some(if row.name.is_empty() { "Somebody".into() } else { row.name });
        }
    }

    /// The round behind this row, for oneself: with the same traffic, whichever week that was.
    pub fn drive(&mut self, at: usize, car: CarKind) {
        if self.fetching.is_none() {
            self.watch(at);
            self.drives = self.fetching.is_some().then_some(car);
        }
    }

    /// The week whose traffic everybody on this board had, if we know it.
    pub fn week_shown(&self) -> Option<Week> {
        // Runs of Cut Up have different traffic in the same week, so there it comes with the run.
        let ago = self.choice.ago.filter(|_| self.choice.plain().solo && self.choice.road != Road::CutUp)?;
        self.layout_of(self.this_week().saturating_sub(ago))
    }

    /// A round like those on the board.
    pub fn setup(&self) -> MatchSetup {
        let c = self.choice.plain();
        let weather = if c.weather == Weather::Rain { sim::Forecast::Rain } else { sim::Forecast::Clear };
        MatchSetup { mode: c.mode, road: c.road, density: c.density, harm: c.harm, weather, contact: false, carts: false, ..default() }
    }

    /// The vehicle that the board is about, if they have it, and otherwise their own.
    pub fn car_for(&self, settings: &Settings) -> CarKind {
        let c = self.choice;
        if c.road == Road::PuttPalace {
            return CarKind::GolfCart;
        }
        if matches!(c.class, Class::One(_)) && settings.owns(c.car) { c.car } else { settings.car }
    }

    /// What the round that was just played alone has earned.
    pub fn honor(&self) -> Option<Honor> {
        match self.fate {
            Fate::Said(Verdict::Counts { best: true, week, always }) => Honor::new(week, always, self.rode),
            _ => None,
        }
    }

    /// Who is right above us on the board of the week, after a round played alone.
    pub fn above(&self) -> Option<(u32, &str, u32)> {
        let (rank, name, ticks) = self.near.as_ref()?.1.as_ref()?;
        Some((*rank, name, *ticks))
    }

    /// What is missing to that, if it is anything.
    pub fn goal(&self, w: &sim::World) -> Option<String> {
        let (rank, name, theirs) = self.above()?;
        let (query, _) = self.near.as_ref()?;
        let ours = query.board.score(&sim::Outcome::of(w));
        let less = ours.checked_sub(theirs).filter(|less| *less > 0)?;
        let name = if name.is_empty() { String::new() } else { format!(", {name}") };
        let less = match w.road {
            Road::CutUp => format!("{} points", crate::finale::thousands(less)),
            // Strokes first, and the time only between equals.
            Road::PuttPalace if ours / 1_000_000 > theirs / 1_000_000 => match ours / 1_000_000 - theirs / 1_000_000 {
                1 => "1 stroke".into(),
                n => format!("{n} strokes"),
            },
            _ => format!("{} s", crate::results::gap(less)),
        };
        Some(format!("{less} to #{rank}{name}"))
    }

    /// The same for a match, once both places are known.
    pub fn match_honor(&self) -> Option<Honor> {
        let ranked = self.ranked.as_ref().filter(|r| r.best)?;
        let [Some(week), Some(always)] = ranked.places else { return None };
        Honor::new(week, always, ranked.class == Class::Bikes)
    }

    /// Our places after a match that was not our best, for the results.
    pub fn match_line(&self) -> Option<String> {
        let ranked = self.ranked.as_ref().filter(|r| !r.best)?;
        let [week, always] = ranked.places;
        let text = places(week.flatten(), always.flatten(), ranked.class == Class::Bikes);
        (!text.is_empty()).then(|| format!("You have been better: {text}"))
    }

    /// For the pretend server: what is known of it, and whose round it should show.
    pub fn pretend(&mut self, listing: Option<Listing>) -> Option<String> {
        let desk = Desk { open: true, matches: true, locked: false, challenge: [0; 32], week: week_of(self.now()) };
        (self.desk, self.week, self.listing) = (Some(desk), Some(Week { number: desk.week, root: [7; 16] }), listing);
        // Nobody's key, and never kept.
        self.player = self.player.take().or_else(|| Identity::new().ok().map(Arc::new));
        self.fetching.take()
    }

    /// The end of a round for the walk through the menus: what became of it, and who is above.
    pub fn pretend_end(&mut self, fate: Fate, above: Option<(u32, String, u32)>) {
        let near = Query { board: self.query().board, when: When::Always, class: Class::Cars, me: None, friends: false };
        self.rode = false;
        (self.fate, self.near) = (fate, above.map(|a| (near, Some(a))));
    }

    // ----------------------------------------------------------------- On disk

    /// Of the server we have now.
    fn drawer(&self) -> Option<PathBuf> {
        let digest = digest_of(&[known_as(self.server.as_ref()?)?.as_bytes()]);
        let name: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
        Some(self.folder.as_ref()?.join(name))
    }

    /// All of it or nothing, so a crash never leaves half a file. Returns whether it is there now.
    fn write(&self, name: &str, data: &[u8]) -> bool {
        let Some(folder) = self.drawer() else { return false };
        let fresh = folder.join(format!("{name}.{}.tmp", std::process::id()));
        let done = std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&fresh, data))
            .and_then(|()| std::fs::rename(&fresh, folder.join(name)));
        if let Err(e) = &done {
            eprintln!("Could not save something for the leaderboards: {e}");
            let _ = std::fs::remove_file(fresh);
        }
        done.is_ok()
    }

    /// Makes sure that a power cut takes nothing of a file that was just written. A slow disk needs
    /// a moment for that, so nobody waits for it.
    fn secure(&self, name: &str) {
        let Some(path) = self.drawer().map(|f| f.join(name)) else { return };
        let work = move || std::fs::OpenOptions::new().write(true).open(path).and_then(|f| f.sync_all());
        let _ = std::thread::Builder::new().name("saving".into()).spawn(work);
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        if let Some((_, data)) = self.unsaved.iter().find(|u| u.0 == name) {
            return Some(data.clone());
        }
        std::fs::read(self.drawer()?.join(name)).ok()
    }

    /// Rounds that wait, the newest week first.
    fn waiting(&self) -> Vec<String> {
        let files = self.drawer().and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten();
        let names = files.filter_map(|f| f.file_name().into_string().ok());
        let mut names: Vec<String> = names.filter(|n| n.ends_with(".round")).chain(self.unsaved.iter().map(|u| u.0.clone())).collect();
        names.sort_by(|a, b| b.cmp(a));
        // An older one may be on the disk still.
        names.dedup();
        names
    }

    fn throw_away(&mut self, name: &str) {
        self.unsaved.retain(|u| u.0 != name);
        if let Some(folder) = self.drawer() {
            let _ = std::fs::remove_file(folder.join(name));
        }
    }

    fn score_of(&self, name: &str) -> Option<u32> {
        Recording::peek(self.read(name)?.get(PROOF..)?).ok().map(|r| r.setup.score(&r.claim))
    }

    // ---------------------------------------------------------------- Talking

    fn ask(&mut self, job: Job) {
        let Some(server) = &self.server else { return };
        if server.is_empty() {
            self.problem = Some(NOWHERE.into());
            return;
        }
        let open = || Office::open(server, self.player.clone(), self.password.clone());
        self.office.get_or_insert_with(open).ask(job);
    }

    /// Another server has other boards.
    fn move_to(&mut self, server: &str) {
        self.server = Some(server.to_owned());
        (self.office, self.desk, self.seat, self.ranked, self.fetching) = (None, None, None, None, None);
        (self.week_again, self.rounds_again) = (0.0, 5.0);
        // The round that just ended stays with the server it was for.
        (self.fate, self.latest, self.near, self.among) = (Fate::None, None, None, None);
        self.sent.clear();
        self.unsaved.clear();
        self.look();
        self.week = self.read("week.note").and_then(|n| Week::open(&n).ok()).map(|n| n.1);
        (self.carding, self.unknown) = (None, None);
        self.card = self.read("card").and_then(|c| String::from_utf8(c).ok()).and_then(|c| {
            let mut parts = c.splitn(3, ' ');
            let at = parts.next()?.parse().ok()?;
            let shown = *Shown::ALL.get(parts.next()?.parse::<usize>().ok()?)?;
            Some((at, shown, parts.next()?.to_owned()))
        });
        self.last_at = self.card.as_ref().map_or(0, |c| c.0);
    }

    /// How we want to be shown. A hidden name stays at home.
    fn wanted(settings: &Settings) -> (Shown, String) {
        let name = if settings.shown == Shown::Name { &*settings.player_name } else { "" };
        (settings.shown, clean_name(name))
    }

    fn new_card(&mut self, settings: &Settings) -> Card {
        self.last_at = self.now().max(self.last_at + 1);
        let (shown, name) = Self::wanted(settings);
        let card = Card { at: self.last_at, shown, name };
        // If another one is still on its way, only what that says is sure to get there. The rest is
        // told again: see `run`.
        if self.carding.as_ref().is_none_or(|c| (c.1, &c.2) == (card.shown, &card.name)) {
            self.carding = Some((card.at, card.shown, card.name.clone()));
        }
        card
    }

    /// The server has our latest card.
    fn carded(&mut self) {
        if let Some((at, shown, name)) = self.carding.take() {
            self.write("card", format!("{at} {} {name}", shown as usize).as_bytes());
            self.card = Some((at, shown, name));
        }
    }

    /// It may not have it. A round that waits for its verdict has brought one too, as has a seat
    /// that isn't proven yet, and they say so themselves.
    fn not_carded(&mut self) {
        if self.sent.is_empty() && self.seat.as_ref().is_none_or(|s| s.1.is_some()) {
            self.carding = None;
        }
    }

    /// The round that just ended.
    fn finished(&mut self, game: &mut Game, settings: &Settings) {
        let Some(recording) = game.recording.take() else { return };
        let why = match game.week {
            _ if recording.helped => Some("the computer drove"),
            _ if recording.setup.tires != sim::Tires::Street => Some("not on street tires"),
            None => Some("not this week's traffic"),
            _ if settings.shown == Shown::Off => Some("you left the boards"),
            Some(_) => None,
        };
        (self.latest, self.near, self.among) = (None, None, None);
        self.rode = recording.setup.car.is_bike();
        if let Some(why) = why {
            self.fate = Fate::JustForFun(why);
            return;
        }
        let (Some(week), Some(player)) = (game.week, &self.player) else {
            self.fate = Fate::JustForFun("your key is missing");
            return;
        };
        let signed = match player.sign_recording(&recording) {
            Ok(signed) => signed,
            Err(e) => {
                eprintln!("Could not sign the round: {e}");
                self.fate = Fate::JustForFun("it could not be signed");
                return;
            }
        };
        if signed.len() > PROOF + sim::MOST_BYTES {
            self.fate = Fate::JustForFun("it is too long to send");
            return;
        }
        let s = recording.setup;
        let board = Board {
            solo: true,
            rules: recording.rules,
            road: s.road.index(),
            mode: s.mode.into(),
            density: s.density,
            damage: s.harm.index(),
            weather: s.weather.index(),
        };
        // Everybody has the same car in today's drive, so the others don't matter there.
        let car = s.car.index();
        let class = if game.daily.is_some() { Class::One(car) } else { Class::of(car) };
        let query = Query { board, when: When::Week(week.number), class, me: None, friends: false };
        self.near = Some((query, None));
        // One file for each result that the boards keep apart. A round of older rules never keeps out a new one.
        let name = format!(
            "{:05}-{:03}-{}{}{}{}{}-{:02}.round",
            week.number,
            board.rules,
            s.road.index(),
            u8::from(s.mode == Mode::Race),
            s.density,
            s.harm.index(),
            s.weather.index(),
            s.car.index()
        );
        let better = self.score_of(&name).is_none_or(|old| s.score(&recording.claim) < old);
        if better {
            self.unsaved.retain(|u| u.0 != name);
            if self.write(&name, &signed) {
                self.secure(&name);
            } else {
                self.unsaved.push((name.clone(), signed));
            }
        }
        self.fate = Fate::HandingIn;
        self.latest = Some(name);
        self.hand_in(settings);
    }

    /// Gives the server a round that waits, the latest first. One at a time.
    fn hand_in(&mut self, settings: &Settings) {
        self.rounds_again = AGAIN;
        if !self.sent.is_empty() || self.player.is_none() {
            return;
        }
        let mut names = self.waiting();
        for old in names.split_off(names.len().min(MOST_WAITING)) {
            self.throw_away(&old);
        }
        if settings.shown == Shown::Off {
            names.iter().for_each(|n| self.throw_away(n));
            return;
        }
        let latest = names.iter().position(|n| Some(n) == self.latest.as_ref()).unwrap_or(0);
        let Some(name) = names.get(latest).cloned() else { return };
        let Some((round, score)) = self.read(&name).zip(self.score_of(&name)) else {
            // Damaged. The next one has its turn later.
            return self.throw_away(&name);
        };
        self.sent.insert(name.clone(), score);
        let card = self.new_card(settings);
        self.ask(Job::HandIn { name, round, card });
    }

    fn hear(&mut self, news: News, settings: &Settings) {
        match news {
            News::Desk(desk) => self.desk = Some(desk),
            News::Week(note, week) => {
                self.write("week.note", &note);
                self.week = Some(week);
                // It is always that of the server's own week. A connection says that by itself only once.
                let desk = self.desk.unwrap_or(Desk { open: true, matches: true, locked: false, challenge: [0; 32], week: week.number });
                self.desk = Some(Desk { week: week.number, ..desk });
                // The list failed with it, so that is worth another try too.
                if self.problem.take().is_some() {
                    self.asked = None;
                }
            }
            News::Board(listing) => {
                if let Some((query, above)) = &mut self.near
                    && *query == listing.query
                    && let Some(you) = &listing.you
                {
                    let next = listing.rows.iter().rev().find(|r| r.rank < you.rank);
                    let score = |r: &Row| query.board.score(&sim::Outcome { ticks: r.ticks, strokes: r.strokes, style_strokes: r.style_strokes });
                    *above = next.map(|r| (r.rank, r.name.clone(), score(r)));
                    if matches!(query.class, Class::One(_)) {
                        self.among = Some((you.rank, listing.total));
                    }
                }
                let wanted = Query { me: None, ..self.query() };
                if listing.query == wanted {
                    self.listing = Some(listing);
                } else if let Some(ranked) = &mut self.ranked
                    && (listing.query.board, listing.query.class) == (ranked.board, ranked.class)
                {
                    let at = usize::from(listing.query.when == When::Always);
                    if at == 0 {
                        ranked.best = listing.you.as_ref().is_some_and(|you| you.ticks == ranked.ticks);
                    }
                    if at == 0 && let Some(you) = &listing.you {
                        self.placed = Some(you.rank);
                    }
                    ranked.places[at] = Some(listing.you.map(|you| (you.rank, listing.total)));
                }
            }
            // The game takes the round itself: see `run`.
            News::Round(_) => {}
            News::HandedIn(name, verdict) => {
                if let Verdict::Counts { week: Some((rank, _)), .. } = verdict {
                    self.placed = Some(rank);
                }
                if self.latest.as_ref() == Some(&name) {
                    self.fate = Fate::Said(verdict);
                    // Now somebody may be right above us, and the place among those with one vehicle is only in the list.
                    if let Verdict::Counts { week, .. } = verdict
                        && let Some((query, _)) = self.near
                        && (matches!(query.class, Class::One(_)) || matches!(week, Some((2.., _))))
                    {
                        self.ask(Job::Board(Query { me: self.me(), ..query }, vec![]));
                    }
                }
                let later = matches!(verdict, Verdict::Later | Verdict::Refused(Unfit::TooMany));
                if matches!(verdict, Verdict::Waiting(_)) {
                    return;
                }
                let sent = self.sent.remove(&name);
                self.unknown = None;
                // For any other round the server may not even have looked at the card.
                if matches!(verdict, Verdict::Counts { .. }) {
                    self.carded();
                } else {
                    self.not_carded();
                }
                if verdict == Verdict::Refused(Unfit::Layout) && self.week.take().is_some() {
                    // Its week is over, or the server has lost its file and made up other traffic since.
                    self.week_again = 20.0;
                    self.ask(Job::Week);
                }
                if !later {
                    // Unless a better one took its place in the meantime.
                    if self.score_of(&name) == sent {
                        self.throw_away(&name);
                    }
                    self.hand_in(settings);
                } else if self.fate == Fate::HandingIn && self.latest.as_ref().is_some_and(|l| *l != name && self.waiting().contains(l)) {
                    // The latest one has waited for this one, and gets its try right away.
                    self.hand_in(settings);
                }
            }
            News::Card(true) => self.carded(),
            // It was sent alone, so a round on its way has another one.
            News::Card(false) => {
                let refused = self.carding.take().map(|c| (c.1, c.2));
                // What is under way there may still make us known.
                if self.sent.is_empty() && self.seat.is_none() {
                    self.unknown = refused;
                }
            }
            News::Proven(yes) => {
                if let Some(seat) = &mut self.seat {
                    seat.1 = Some(yes);
                }
                if yes {
                    self.carded();
                } else {
                    self.not_carded();
                }
            }
            News::Busy => {
                self.problem = Some("The leaderboards are busy. Try again in a moment.".into());
                self.fetching = None;
                self.not_carded();
            }
            News::Failed(why) => {
                self.problem = Some(why);
                (self.fetching, self.carding) = (None, None);
                self.sent.clear();
                if matches!(self.fate, Fate::HandingIn | Fate::Said(Verdict::Waiting(_))) {
                    let unsaved = self.unsaved.iter().any(|u| Some(&u.0) == self.latest.as_ref());
                    self.fate = if unsaved { Fate::Unsaved } else { Fate::Kept };
                }
                if let Some(seat) = self.seat.as_mut().filter(|s| s.1.is_none()) {
                    // Any other seat than ours, so that it is asked again.
                    seat.0.0.clear();
                }
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, run.after(crate::net::Receive).before(crate::clips::begin));
}

pub fn run(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    menu: Res<Menu>,
    screen: Res<State<Screen>>,
    session: Res<Session>,
    online: Res<Online>,
    friends: Res<Friends>,
    mut boards: ResMut<Boards>,
    mut game: ResMut<Game>,
    mut next: ResMut<NextState<Screen>>,
) {
    // Whoever only draws should not be woken up for nothing.
    let b = boards.bypass_change_detection();
    let dt = time.delta_secs();
    // Somebody may be typing another address or name right now.
    let editing = menu.shows_settings();
    if !editing {
        if b.server.as_ref() != Some(&settings.server) {
            b.move_to(&settings.server);
        }
        let password = online.password(&settings.server);
        if password.is_some() && password != b.password {
            (b.password, b.office, b.carding) = (password, None, None);
            b.sent.clear();
        }
    }
    for news in b.office.as_ref().map_or(vec![], Office::news) {
        if let News::Round(round) = news {
            let who = b.fetching.take();
            let drives = b.drives.take();
            let whole = round.filter(|r| r.rules == sim::rules_of(r.setup.car) && r.go == r.setup.starts());
            match whole.zip(who) {
                Some((round, who)) if *screen.get() == Screen::Records => {
                    if let Some(car) = drives {
                        let s = round.setup;
                        // It still counts if that is the traffic of this week.
                        let week = b.layout().filter(|w| w.has(s.road, s.mode, s.density, s.seed));
                        let setup = MatchSetup::of(&s);
                        game.begin_same(setup, week, car);
                    } else {
                        game.watch(&round, who);
                    }
                    next.set(Screen::Playing);
                }
                None => b.problem = Some("That round isn't kept any more.".into()),
                _ => {}
            }
            continue;
        }
        b.hear(news, &settings);
    }
    // If the server made up other traffic for the same week, starting over takes that.
    if let Some(week) = b.week
        && game.week.is_some_and(|w| w.number == week.number && w != week)
    {
        game.week = Some(week);
    }

    if game.recording.is_some() && !game.is_watching() {
        b.finished(&mut game, &settings);
    }
    if game.world.phase != sim::Phase::Done {
        (b.fate, b.latest, b.near, b.among) = (Fate::None, None, None, None);
    }

    // Only while somebody is about to play, so that a game that is just open says nothing.
    b.week_again -= dt;
    let today = menu.shows_today();
    let stale = b.week.is_none_or(|w| w.number < week_of(b.now()));
    if *screen.get() == Screen::Setup && stale && (settings.weekly || today) && b.week_again <= 0.0 {
        b.week_again = 20.0;
        b.ask(Job::Week);
    }

    let playing = session.status == Status::Playing;
    b.rounds_again -= dt;
    if b.rounds_again <= 0.0 && !playing {
        b.hand_in(&settings);
        // Only if this server knows us. Otherwise there is nothing to change there.
        let told = b.card.as_ref().filter(|c| c.1 != settings.shown || c.1 == Shown::Name && c.2 != clean_name(&settings.player_name));
        if told.is_some() && b.carding.is_none() && !editing && b.player.is_some() && b.unknown != Some(Boards::wanted(&settings)) {
            let card = b.new_card(&settings);
            b.ask(Job::Card(card));
        }
    }

    let records = *screen.get() == Screen::Records;
    if records || today {
        b.settled += dt;
        let query = b.query();
        if (records || !settings.server.is_empty()) && b.asked != Some(query) && b.settled > SETTLE {
            b.asked = Some(query);
            b.ask(Job::Board(query, if query.friends { friends.codes() } else { vec![] }));
        }
    }

    // Who we are, for the results of matches. Entering never waits for it.
    b.seat_again -= dt;
    // Another server than that of the room can't do anything with our seat there.
    let place = online.place().filter(|_| b.server.as_deref() == Some(online.server()));
    if place.is_none() {
        (b.seat, b.seat_again, b.seat_pause) = (None, 0.0, 15.0);
    }
    if let Some(place) = place
        && b.player.is_some()
        && settings.shown != Shown::Off
        && b.seat.as_ref().is_none_or(|s| s.0 != place)
        && b.seat_again <= 0.0
    {
        (b.seat_again, b.seat_pause) = (b.seat_pause, b.seat_pause * 4.0);
        (b.seat, b.unknown) = (Some((place.clone(), None)), None);
        let card = b.new_card(&settings);
        b.ask(Job::Prove { code: place.0, token: place.1, card });
    }
    let proven = b.seat.as_ref().is_some_and(|s| s.1 == Some(true));
    let room = session.played().filter(|r| session.status == Status::Results && proven && r.night.is_none());
    let done = room.and_then(|r| {
        let you = r.players.iter().find(|p| p.id == r.you)?;
        Some((r.setup, you.car, you.result?))
    });
    match done.filter(|(.., r)| r.holed) {
        Some((s, car, r)) if b.ranked.is_none() => {
            let board = Board {
                solo: false,
                rules: sim::rules_of(car),
                road: s.road.index(),
                mode: s.mode.into(),
                density: s.density as u8,
                damage: s.harm.index(),
                weather: s.weather.decide(s.seed).index(),
            };
            let ticks = (r.time * sim::TICK_RATE as f32).round() as u32;
            let class = Class::of(car.index());
            b.ranked = Some(Ranked { board, class, places: [None; 2], ticks, best: false });
            for when in [When::Week(b.this_week()), When::Always] {
                b.ask(Job::Board(Query { board, when, class, me: b.me(), friends: false }, vec![]));
            }
        }
        None => b.ranked = None,
        _ => {}
    }
}

/// After the settings: what changed there is told right away.
pub fn left_settings(boards: &mut Boards) {
    boards.rounds_again = boards.rounds_again.min(0.5);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        input::Controls,
        net::tests::{Line, Server},
    };
    use sim::Phase;
    use std::time::{Duration, Instant};

    /// The game without its pictures, at any speed.
    struct Player(App);

    impl Player {
        fn new(folder: &Path, server: String) -> Self {
            let identity = Arc::new(Identity::open(folder).unwrap());
            let mut app = App::new();
            app.add_plugins(bevy::state::app::StatesPlugin)
                .insert_state(Screen::Setup)
                .insert_resource(Boards::new(Some(folder), Some(identity)))
                .insert_resource(Settings { server, player_name: "Robin".into(), ..default() })
                .insert_resource(Controls::new(false))
                .insert_resource(Game::new(default(), default(), false))
                .insert_resource(Menu::for_tests())
                .init_resource::<Time<Real>>()
                .init_resource::<Session>()
                .init_resource::<Online>()
                .init_resource::<Friends>()
                .add_message::<crate::audio::GameEvent>()
                .add_systems(Update, (crate::advance, run).chain());
            Self(app)
        }

        fn boards(&mut self) -> Mut<'_, Boards> {
            self.0.world_mut().resource_mut()
        }

        fn game(&mut self) -> Mut<'_, Game> {
            self.0.world_mut().resource_mut()
        }

        fn frame(&mut self) {
            self.0.world_mut().resource_mut::<Time<Real>>().update_with_duration(Duration::from_millis(20));
            self.0.update();
        }

        fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
            let end = Instant::now() + Duration::from_secs(20);
            while !done(self) {
                assert!(Instant::now() < end, "never: {what}, {:?}", self.boards().problem);
                self.frame();
                std::thread::sleep(Duration::from_millis(1));
            }
        }

        /// To the end, by somebody who drives like the bot.
        fn play(&mut self) {
            while self.game().world.phase != Phase::Done {
                let drive = sim::bot::drive(&self.game().world);
                self.0.world_mut().resource_mut::<Controls>().drive = drive;
                self.frame();
            }
        }
    }

    #[test]
    fn a_round_played_offline_is_handed_in_later_and_can_be_watched() {
        let folder = std::env::temp_dir().join(format!("zoomer-offline-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("server")).unwrap();
        let config = server::Config { boards: Some(folder.join("server/boards.db")), ..Default::default() };
        let server = Server::start(config);
        let line = Line::new(server.address, 1);
        let mut p = Player::new(&folder, line.url());
        p.until("the layout", |p| p.boards().layout().is_some());
        let week = p.boards().layout().unwrap();

        line.down.store(true, std::sync::atomic::Ordering::Relaxed);
        line.cut();
        // As today's drive, which nothing else brings to the boards in a test.
        static CARD: crate::daily::Card = crate::daily::Card { name: "", line: "", mode: Mode::Race, car: CarKind::Coupe, density: 0, rain: false };
        let today = Daily { day: 20_812, week: week.number, road: Road::LongDrive, card: &CARD };
        let setup = today.setup();
        p.game().begin_daily(today, Some(week), false);
        p.play();
        p.until("it is kept", |p| p.boards().fate == Fate::Kept);
        assert_eq!(p.boards().waiting().len(), 1);
        let (ticks, seed) = (p.game().world.played, p.game().seed);
        assert_eq!(seed, week.seed(setup.road, setup.mode, 0));
        let bonus = |p: &mut Player| p.game().purse.items().iter().any(|i| i.1 == crate::daily::BONUS);
        assert!(bonus(&mut p));
        let saved = p.0.world().resource::<Settings>().clone();
        assert_eq!((saved.daily.best(20_812), saved.daily.paid), (Some(ticks), 20_812));
        // Those are for the player's own cars.
        assert_eq!(saved.bests, default());

        // The next day, after starting the game again.
        line.down.store(false, std::sync::atomic::Ordering::Relaxed);
        let mut p = Player::new(&folder, line.url());
        p.until("it is handed in", |p| p.boards().card.is_some());
        assert!(p.boards().waiting().is_empty());

        // Once more, now with a connection. It pays once a day.
        p.0.insert_resource(saved);
        p.game().begin_daily(today, Some(week), false);
        p.play();
        assert!(!bonus(&mut p));
        p.until("the place with this car", |p| p.boards().among == Some((1, 1)));
        let points = p.0.world().resource::<Settings>().style_points;
        p.0.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Records);
        let mut settings = p.0.world().resource::<Settings>().clone();
        settings.solo = setup;
        p.boards().open(&settings);
        p.until("it is on the board", |p| p.boards().listing.is_some());
        let row = p.boards().rows()[0].clone();
        assert_eq!((row.name.as_str(), row.you, row.ticks), ("Robin", true, ticks));

        // Watching it changes nothing for whoever watches.
        p.boards().watch(0);
        p.until("it is shown", |p| p.game().is_watching());
        while p.game().world.phase != Phase::Done {
            p.frame();
        }
        p.frame();
        assert_eq!(p.game().world.played, ticks);
        assert!(p.boards().fate == Fate::None && p.boards().waiting().is_empty());
        assert_eq!(p.0.world().resource::<Settings>().style_points, points);
        drop((p, server));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_round_that_cannot_be_saved_is_handed_in_all_the_same() {
        let folder = std::env::temp_dir().join(format!("zoomer-unsaved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("server")).unwrap();
        // A file is where the folder for the rounds should be.
        std::fs::write(folder.join("leaderboards"), "").unwrap();
        let config = server::Config { boards: Some(folder.join("server/boards.db")), ..Default::default() };
        let server = Server::start(config);
        let line = Line::new(server.address, 1);
        let mut p = Player::new(&folder, line.url());
        p.until("the layout", |p| p.boards().layout().is_some());
        let week = p.boards().layout().unwrap();
        static CARD: crate::daily::Card = crate::daily::Card { name: "", line: "", mode: Mode::Race, car: CarKind::Coupe, density: 0, rain: false };
        p.game().begin_daily(Daily { day: 20_812, week: week.number, road: Road::LongDrive, card: &CARD }, Some(week), false);
        p.play();
        p.until("it counts", |p| matches!(p.boards().fate, Fate::Said(Verdict::Counts { .. })));
        assert!(p.boards().waiting().is_empty());

        // The server loses its file and makes up other traffic for the same week. That costs one round, not all of them.
        let old = Week { root: [9; 16], ..week };
        p.boards().week = Some(old);
        p.game().begin_daily(Daily { day: 20_812, week: week.number, road: Road::LongDrive, card: &CARD }, Some(old), false);
        p.play();
        p.until("it is refused", |p| p.boards().fate == Fate::Said(Verdict::Refused(Unfit::Layout)));
        p.until("the new layout", |p| p.boards().layout() == Some(week));
        p.game().again(CarKind::Coupe);
        p.play();
        p.until("it counts again", |p| matches!(p.boards().fate, Fate::Said(Verdict::Counts { .. })));
        drop((p, server));
        let _ = std::fs::remove_dir_all(folder);
    }

    /// What the server says, one word after the other, without a server.
    #[test]
    fn a_new_name_and_the_latest_round_are_told_until_the_server_has_them() {
        let folder = std::env::temp_dir().join(format!("zoomer-told-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let player = Arc::new(Identity::new().unwrap());
        let setup = sim::Setup { road: Road::LongDrive, mode: Mode::Race, density: 0, car: CarKind::Coupe, harm: Harm::Normal, weather: Weather::Clear, tires: default(), seed: 1 };
        let (mut world, mut recorder) = (setup.world(), sim::Recorder::new(setup));
        while world.phase != Phase::Done {
            let input = recorder.take(sim::bot::drive(&world));
            world.step(input, &mut Vec::new());
        }
        let round = player.sign_recording(&recorder.finish(&world).unwrap()).unwrap();
        let mut b = Boards::new(Some(&folder), Some(player));
        b.move_to("ws://127.0.0.1:1/play");
        let public = Some((5, Shown::Name, "Robin".to_owned()));
        let hides = Settings { shown: Shown::Hidden, player_name: "Robin".into(), ..default() };
        let says = |b: &mut Boards, name: &str, verdict| b.hear(News::HandedIn(name.into(), verdict), &hides);
        let counts = Verdict::Counts { best: false, week: None, always: None };

        // Whoever hides stays public there until a round brings that along, or something else does.
        b.card = public.clone();
        for (verdict, told) in [(Verdict::Refused(Unfit::Rules), false), (Verdict::Later, false), (counts, true)] {
            assert!(b.write("a.round", &round));
            b.hand_in(&hides);
            // This says nothing about the card of the round.
            b.hear(News::Busy, &hides);
            assert!(b.carding.is_some());
            says(&mut b, "a.round", verdict);
            assert!(b.carding.is_none() && (b.card == public) != told, "{verdict:?}");
        }
        assert!(b.waiting().is_empty());

        // The server has no time for one, and the latest waits behind it.
        assert!(b.write("a.round", &round) && b.write("b.round", &round));
        b.latest = Some("a.round".into());
        b.hand_in(&hides);
        (b.latest, b.fate) = (Some("b.round".into()), Fate::HandingIn);
        says(&mut b, "a.round", Verdict::Later);
        assert!(b.sent.contains_key("b.round"));
        says(&mut b, "b.round", Verdict::Later);
        assert!(b.sent.is_empty() && b.waiting().len() == 2);
        // Without the latest, the others have time.
        b.hand_in(&hides);
        (b.latest, b.fate) = (Some("gone.round".into()), Fate::HandingIn);
        says(&mut b, "b.round", Verdict::Later);
        assert!(b.sent.is_empty());

        // A round whose card still has the name is with the judge when the server doesn't take the new one.
        (b.card, b.carding) = (public.clone(), None);
        b.sent.insert("a.round".into(), 1);
        b.new_card(&hides);
        b.hear(News::Card(false), &hides);
        says(&mut b, "a.round", counts);
        assert!(b.card == public);

        // A seat waits for the verdict of a round, which says nothing about the card of the seat.
        b.card = None;
        b.seat = Some((("ABCD".into(), Default::default()), None));
        b.new_card(&hides);
        b.sent.insert("b.round".into(), 1);
        says(&mut b, "b.round", Verdict::Later);
        b.hear(News::Proven(true), &hides);
        assert!(b.card.is_some());
        let _ = std::fs::remove_dir_all(folder);
    }
}
