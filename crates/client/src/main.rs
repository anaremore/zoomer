//! The game: its window, its options, and what happens to a round from one frame to the next.
//!
//! `--bot` lets the computer play. `--race` starts in race mode and
//! `--car <n>` picks the car, `--driver <0-5>` who drives it, `--road <n>` the road, `--view <0-4>` the camera, and `--practice` starts
//! on an empty road. `--screenshots <dir>` saves a few pictures, from `--intro` on if given, while the
//! bot plays, then exits. With `--clip <n>` as well it saves n of them 24 times a second of play, for a video. `--menu-shots <dir>` walks through every
//! menu with the keyboard and mouse, checks it and saves a picture of each.
//! `--at <meters>` starts there, and `--look x,y,s,x,y,s,degrees` holds the camera at the
//! first place looking at the second, for pictures.
//! `--rain` makes it rain.
//! `--time` measures how long a frame takes, running as fast as it can. `--steady` moves
//! the world the same amount every frame, so two builds draw the same pictures.
//! `--along` has the bot drive the whole course and prints how long frames
//! take on each part of the road, then exits. Best with `--race --steady`.
//! `--until <meters>` ends it there.
//! `--clips <dir>` saves a clip of a hidden run there: see `clips::rehearsal`.
//! `--offscreen` draws into a picture instead of the window, for a screen that is asleep.
//! `--stroll` with `--screenshots` or `--net-shots` has a bot get out, walk, steal and repair,
//! and with `--doom` as well it has the worst of crashes.
//! `--prompts <dir>` takes pictures of the keys and buttons to press, and `--hands xbox` has a hidden run
//! believe in a gamepad: see `prompts::rehearsal`.
//! `--trial-update`, in a copy built for it, looks for a pretend update, takes it and starts again.
//! `--player <dir>` keeps a player's key and rounds for the leaderboards there, which
//! automated runs otherwise do without.
//! `--calm` reduces the effects, and `--wear "gold cow"` puts on things from the shop. `--size 1280x720` sets the window size. `--fake-lobby` pretends to be a server.

#![cfg_attr(feature = "player", windows_subsystem = "windows")]

mod airport;
mod art;
mod audio;
#[cfg(target_os = "macos")]
mod awake;
mod beach;
mod badge;
mod bass;
mod bests;
mod bikes;
mod boards;
mod binds;
mod bodywork;
mod brakes;
mod caddie;
mod callouts;
mod card;
mod cabins;
mod cargo;
mod cart;
mod losses;
mod chat;
mod cliffs;
mod clips;
mod cluster;
mod coast;
mod connection;
mod fps;
mod country;
mod courses;
mod crowd;
mod cup;
mod daily;
mod diagram;
mod dirt;
mod film;
#[cfg(test)]
mod flat;
mod doors;
mod earned;
mod drifter;
mod emotes;
mod epic;
mod exact;
mod fairway;
mod feats;
mod finale;
mod fleet;
mod flame;
#[cfg(test)]
mod flicker;
mod flyover;
mod font;
mod foot;
mod friends;
mod garage;
mod getaway;
mod glide;
mod hexed;
mod highway;
mod hill;
mod hud;
mod hurry;
#[cfg(any(windows, target_os = "macos"))]
mod icon;
mod input;
mod legends;
mod lift;
mod speakers;
mod lettering;
mod livery;
mod logo;
mod lot;
#[cfg(feature = "player")]
mod log_file;
mod mend;
mod menu;
mod mirror;
mod net;
mod offscreen;
mod palace;
mod panels;
mod parts;
mod people;
mod photo;
mod postcards;
mod place;
mod plate;
mod podium;
mod preview;
mod prompts;
mod purse;
mod quarry;
#[cfg(target_os = "macos")]
mod quit;
mod ragdoll;
mod rain;
mod results;
mod rides;
mod riviera;
mod rough;
mod scene;
mod settings;
mod shade;
mod shop;
mod signals;
mod signs;
mod siren;
mod skids;
mod spiral;
mod springs;
mod spun;
mod steel;
mod stroll;
mod studio;
mod threads;
mod timing;
mod tires;
mod track;
mod trim;
mod tumbling;
mod tread;
mod tuning;
mod update;
mod voice;
mod warm;
mod wear;

/// Many threads at once ask it for a lot when a course is made.
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

use bevy::{
    app::AppExit,
    prelude::*,
    render::{RenderPlugin, settings::{InstanceFlags, WgpuSettings}},
    window::{PrimaryWindow, WindowResolution},
};
use sim::{CarKind, Event, Mode, Move, Part, Phase, Road, World as Course, studio::Trick};

use binds::Action;
use callouts::{Callout, Kind};
use settings::{MatchSetup, Screen, Settings};

/// The engine has every draw checked on the way, because DirectX needs that. Elsewhere there is none, and it only takes time.
fn graphics() -> WgpuSettings {
    let mut settings = WgpuSettings::default();
    if cfg!(not(any(windows, debug_assertions))) {
        settings.instance_flags.remove(InstanceFlags::VALIDATION_INDIRECT_CALL);
    }
    settings
}

pub const SPACINGS: [(f32, &str); 4] = [
    (sim::SPACINGS[0], "light"),
    (sim::SPACINGS[1], "medium"),
    (sim::SPACINGS[2], "heavy"),
    (sim::SPACINGS[3], "none"),
];
/// Index of the empty road.
pub const NO_TRAFFIC: usize = sim::NO_TRAFFIC as usize;

#[derive(Resource)]
pub struct Game {
    pub world: Course,
    pub seed: u64,
    pub density: usize,
    pub mode: Mode,
    pub road: Road,
    harm: sim::Harm,
    /// What was asked for. `world.weather` is what it turned out to be.
    weather: sim::Forecast,
    /// Everybody is in a golf cart on the putting course.
    carts: bool,
    /// Whether the lobby shows where the ball would go.
    pub aim_line: bool,
    /// Whether it is an event of Party Night, and the silly rule there.
    pub evening: protocol::Evening,
    pub silly: Option<protocol::Silly>,
    /// On the highway of Cut Up: the scenery that the first lap goes through.
    pub begins: u8,
    /// Getaway, and who runs in this round of it.
    pub chase: bool,
    pub robber: u8,
    /// The button for spikes is still down.
    called: bool,
    /// Whom we watch in mini golf after our own ball is in, and where the camera is for that.
    pub spectates: Option<u8>,
    pub spectated: Option<(u8, Vec3, Vec3)>,
    /// The match goes on without us, and we only watch: our car is wherever the one is that we look at.
    pub onlooker: bool,
    /// How this round did next to the player's best, once it is over and if it counts.
    pub mark: Option<results::Mark>,
    /// What it has unlocked at the end.
    pub earned: Vec<&'static shop::Item>,
    /// Time to mention the car that can be won here.
    pub tip: bool,
    pub bot: bool,
    pub paused: bool,
    /// Nobody is at the wheel, and it goes on all the same: for pictures and measurements.
    pub adrift: bool,
    /// Nobody is driving: a menu is up, the game is paused or the window is not
    /// in front. The car gets no input and the wheel gets no force.
    pub hands_off: bool,
    /// The words that come up over the road.
    pub callouts: callouts::Board,
    /// Happens in the next frame, for pictures.
    pub staged: Vec<Event>,
    /// Camera shake, 0..1.
    pub shake: f32,
    pub scraping: f32,
    /// Things for the scene to throw into the air, consumed every frame.
    pub bursts: Vec<Burst>,
    pub kick_id: u32,
    pub kick: f32,
    /// Rounds start this far along the road, already moving, to try one place out.
    pub at: Option<f32>,
    /// Rounds start with this broken, to see and feel it.
    pub hurt: sim::Damage,
    /// A special car that this round has won.
    pub prize: Option<CarKind>,
    /// A bot that gets out of its car, for pictures.
    pub actor: Option<stroll::Actor>,
    /// How far the gas and the brake are pressed that the player's car goes by, whoever does that.
    pub pressed: (f32, f32),
    /// What the controls do in a picture that somebody asked for: see `postcards`.
    pub script: Option<sim::Input>,
    /// Drives instead of the usual bot in mini golf.
    caddie: caddie::Caddie,
    /// The end of the round in slow motion.
    pub finale: Option<finale::Finale>,
    /// The end of a run of Cut Up, instead of that.
    pub wreck: Option<highway::Wreck>,
    /// Crashes don't end those runs, for measurements and pictures.
    endless: bool,
    /// We are done and wait, and somebody else sets something off at the hole: seconds
    /// since then. The camera has a look.
    pub guest: Option<f32>,
    /// The last seconds, to show a deadly crash again.
    pub film: film::Film,
    /// What lies between two steps, for the picture.
    glide: glide::Glide,
    /// How black and white the world is, 0..1, as a ghost sees it.
    pub gray: f32,
    pub tally: finale::Tally,
    /// What the mode itself pays, on top of that.
    pub purse: purse::Purse,
    pub chain: finale::Chain,
    /// The bot had the wheel for a while, so the points are not the player's.
    helped: bool,
    /// The bot drives around behind a menu.
    backdrop: bool,
    /// Only the last seconds of a good round, to try on what goes off then.
    encore: bool,
    /// Somebody put the ball back in front of the car, to practice.
    dropped: bool,
    leftover: f32,
    /// What the bot at our wheel wants, and in how many steps it thinks again. Thinking is dear.
    pub thought: sim::Input,
    thinks_in: u32,
    /// Writes down what the player does, while they play alone. A round that was tampered
    /// with, such as for practice, has none.
    recorder: Option<sim::Recorder>,
    /// The round that just ended, until the leaderboards take it, and until `--record` does.
    pub recording: Option<sim::Recording>,
    filed: Option<sim::Recording>,
    /// The traffic is that of this week's leaderboards.
    pub week: Option<identity::boards::Week>,
    /// The drive of a day that is on. It stays that of its day, also past midnight.
    pub daily: Option<daily::Daily>,
    /// What each car of the player's is on, by `CarKind::index`: see `know_tires`.
    fits: [sim::Tires; CarKind::EVERY.len()],
    /// Not their own car, such as that of the day, which comes with the usual ones.
    given: bool,
    /// The vehicle of a round like one on the leaderboards. It stays that one, as does the traffic.
    pub same: Option<CarKind>,
    /// Everyone on the leaderboards starts in the same world, however long they watched the
    /// introduction. So it is made anew as soon as that is over.
    fixed_start: bool,
    /// Somebody's round from the leaderboards is on instead of our own.
    watching: Option<Watching>,
    /// Time to go back there.
    pub seen: bool,
    /// The same for slow motion.
    rolled: f32,
}

/// The world that this setup asks for, like the one of the server.
fn course(setup: &MatchSetup, car: CarKind, robber: u8) -> Course {
    let known = net::to_wire(setup);
    let world = Course::with_mode(setup.seed, known.spacing(), setup.mode);
    let world = if setup.chase { world.with_chase_on(setup.road, robber) } else { world.with_road(setup.road) };
    world
        .with_harm(setup.harm)
        .with_weather(known.sky())
        .with_car(car)
}

impl Game {
    fn new(setup: MatchSetup, car: CarKind, bot: bool) -> Self {
        let MatchSetup { mode, road, seed, density, harm, weather, carts, evening, silly, chase, begins, aim_line, .. } = setup;
        Self {
            world: course(&setup, setup.car(car), protocol::NOBODY),
            seed,
            density,
            mode,
            road,
            harm,
            weather,
            carts,
            aim_line,
            evening,
            silly,
            begins,
            chase,
            robber: protocol::NOBODY,
            called: false,
            spectates: None,
            spectated: None,
            onlooker: false,
            mark: None,
            earned: Vec::new(),
            tip: false,
            bot,
            paused: false,
            adrift: false,
            hands_off: true,
            callouts: default(),
            staged: Vec::new(),
            shake: 0.0,
            scraping: 0.0,
            bursts: Vec::new(),
            kick_id: 0,
            kick: 0.0,
            at: None,
            hurt: default(),
            prize: None,
            actor: None,
            pressed: (0.0, 0.0),
            script: None,
            caddie: default(),
            finale: None,
            wreck: None,
            endless: false,
            guest: None,
            film: default(),
            glide: default(),
            gray: 0.0,
            tally: default(),
            purse: default(),
            chain: default(),
            helped: false,
            backdrop: false,
            encore: false,
            dropped: false,
            leftover: 0.0,
            thought: default(),
            thinks_in: 0,
            recorder: None,
            recording: None,
            filed: None,
            week: None,
            daily: None,
            fits: [sim::Tires::Street; CarKind::EVERY.len()],
            given: false,
            same: None,
            fixed_start: false,
            watching: None,
            seen: false,
            rolled: 0.0,
        }
    }

    /// The holes of mini golf that are played: the first, and the one after the last.
    pub fn holes(&self) -> (usize, usize) {
        net::to_wire(&MatchSetup { seed: self.seed, evening: self.evening, ..default() }).holes()
    }

    /// The slow motion at the end has the camera. In a match only until it is over, so
    /// that the others can be watched after it.
    pub fn ending(&self) -> Option<&finale::Finale> {
        let solo = !self.world.is_guided();
        self.finale.as_ref().filter(|f| solo || !f.is_over())
    }

    /// The player has just come to the end of a match and still sees that in slow motion.
    pub fn is_finishing(&self) -> bool {
        let ends = self.world.phase == Phase::Done && !self.world.is_cut_up() && !self.world.is_out();
        ends && !self.backdrop && !self.onlooker && self.finale.is_none_or(|f| !f.is_over())
    }

    /// The camera is showing off the cars before the countdown.
    pub fn intro(&self) -> Option<f32> {
        self.world.intro_left()
    }

    /// The car is only ever changed here, never in the middle of a round.
    /// On the putting course that may be the golf cart, whatever was chosen.
    fn restart(&mut self, car: CarKind) {
        let car = self.daily.map(|d| d.card.car).or(self.same).unwrap_or(car);
        (self.spectates, self.spectated, self.onlooker) = (None, None, false);
        if let Some(week) = self.week {
            if !week.has(self.road, self.mode, self.density as u8, self.seed) {
                let cut_up = self.road == Road::CutUp;
                self.seed = if cut_up { week.next_run(self.seed) } else { week.seed(self.road, self.mode, self.density as u8) };
            }
        }
        (self.watching, self.fixed_start, self.dropped) = (None, false, false);
        let &mut Self { mode, road, seed, density, harm, weather, carts, evening, silly, chase, begins, .. } = self;
        let setup = MatchSetup { mode, road, seed, density, harm, weather, carts, evening, silly, chase, begins, ..default() };
        let car = setup.car(car);
        let tires = if self.given || self.backdrop { sim::Tires::Street } else { self.fits[usize::from(car.index())] };
        self.world = course(&setup, car, self.robber).with_tires(tires);
        self.callouts.clear();
        self.prize = None;
        (self.mark, self.tip) = (None, false);
        self.earned.clear();
        self.leftover = 0.0;
        (self.thought, self.thinks_in) = default();
        (self.finale, self.wreck, self.tally, self.helped, self.guest) = (None, None, default(), false, None);
        self.purse = default();
        (self.film, self.gray) = (default(), 0.0);
        let setup = sim::Setup {
            road: self.road,
            mode: self.mode,
            density: self.density as u8,
            car,
            harm: self.harm,
            weather: self.world.weather,
            tires,
            seed: self.seed,
        };
        let counts = !self.chase && self.at.is_none() && self.hurt.is_whole() && self.actor.is_none() && !self.backdrop;
        // The meets have no leaderboards, and that of mini golf is only for golf carts. Down the hill it is one run alone.
        let carts = self.road == Road::PuttPalace && car == CarKind::GolfCart;
        let counts = counts && (Road::ALL.contains(&self.road) || carts || self.world.is_downhill() && self.mode == Mode::Race || self.world.is_cut_up() && !self.endless);
        self.recorder = counts.then(|| sim::Recorder::new(setup));
        if let Some(run) = &mut self.world.cut {
            run.practice = self.endless;
        }
        if let Some(s) = self.at {
            if self.world.is_cut_up() {
                self.world.car.s = s;
            } else if self.road == Road::PuttPalace {
                // Every hole begins at its tee.
                let hole = sim::putt::holes().iter().position(|h| s < h.to).unwrap_or(0);
                self.world.go_to_hole(hole, 0);
            } else {
                self.world.car.s = s;
                self.world.drop_ball(70.0);
            }
        }
        self.world.car.damage = self.hurt;
        if self.encore {
            self.nearly_there();
        }
    }

    /// Another run in the same match of Cut Up.
    fn go_again(&mut self, near: Option<f32>) {
        self.world.go_again(near);
        (self.wreck, self.spectates, self.spectated, self.rolled) = (None, None, None, 0.0);
        self.tally = default();
        self.callouts.clear();
        self.glide.mark(&self.world);
    }

    /// Once more. On the endless road the traffic is another one every time.
    pub fn again(&mut self, car: CarKind) {
        if self.world.is_cut_up() && self.same.is_none() {
            self.seed = match self.week {
                Some(week) => week.next_run(self.seed),
                None => self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407) >> 1,
            };
        }
        self.restart(car);
    }

    /// Fast along an empty road, with a ball in front that is sure to drop.
    fn nearly_there(&mut self) {
        let w = &mut self.world;
        (w.car.s, w.car.speed) = (sim::COURSE_LENGTH - 135.0, 36.0);
        w.drop_ball(72.0);
        for quick in 0..120 {
            let mut ball = w.ball;
            (ball.teed, ball.vel.s) = (false, 12.0 + quick as f32 * 0.25);
            if sim::predict(ball, w.road, 8.0).1 == sim::BallEvent::Holed {
                w.ball = ball;
                break;
            }
        }
        // Nothing was earned here.
        (self.helped, self.recorder) = (true, None);
    }

    /// A round on the way to the hole, for whoever tries something on.
    pub fn begin_encore(&mut self, setup: MatchSetup, car: CarKind) {
        self.begin(MatchSetup { mode: Mode::Golf, density: NO_TRAFFIC, ..setup }, car, false);
        self.encore = true;
        self.restart(car);
    }

    /// Starts a round, or the bot's drive behind the menus.
    pub fn begin(&mut self, setup: MatchSetup, car: CarKind, bot: bool) {
        self.start(setup, None, car, bot, false);
    }

    /// With the traffic of a week, for its leaderboards.
    pub fn begin_week(&mut self, setup: MatchSetup, week: identity::boards::Week, car: CarKind, bot: bool) {
        // Its traffic is taken in `restart`.
        self.start(setup, Some(week), car, bot, false);
    }

    /// A round like one on the leaderboards. It counts if its traffic is that of this week.
    pub fn begin_same(&mut self, setup: MatchSetup, week: Option<identity::boards::Week>, car: CarKind) {
        self.start(setup, week, car, false, true);
        self.same = Some(car);
        self.fixed_start = self.intro().is_some();
    }

    /// The drive of the day: with the traffic of its week, or that from the date if nobody could tell us.
    pub fn begin_daily(&mut self, d: daily::Daily, week: Option<identity::boards::Week>, bot: bool) {
        let set = d.setup();
        let seed = week.unwrap_or(d.made_up()).seed(set.road, set.mode, set.density as u8);
        self.start(MatchSetup { seed, ..set }, week, d.card.car, bot, true);
        self.daily = (!bot).then_some(d);
        // Also with the traffic from the date: everybody starts in the same world.
        self.fixed_start = self.intro().is_some();
    }

    /// Shows a round that somebody else drove.
    pub fn watch(&mut self, round: &sim::Recording, who: String) {
        let s = round.setup;
        self.start(MatchSetup::of(&s), None, s.car, false, true);
        // From the start of the countdown, like the round itself.
        self.restart(s.car);
        self.world.set_tires(s.tires);
        self.recorder = None;
        self.watching = Some(Watching { who, inputs: round.inputs() });
    }

    pub fn is_watching(&self) -> bool {
        self.watching.is_some()
    }

    /// Whose round this is, if it isn't our own.
    pub fn shows(&self) -> Option<&str> {
        self.watching.as_ref().map(|w| &*w.who)
    }

    fn start(&mut self, setup: MatchSetup, week: Option<identity::boards::Week>, car: CarKind, bot: bool, given: bool) {
        let setup = setup.tidy();
        let density = setup.density.min(SPACINGS.len() - 1);
        self.mode = setup.mode;
        self.road = setup.road;
        self.harm = setup.harm;
        self.weather = setup.weather;
        self.aim_line = setup.aim_line;
        (self.carts, self.chase, self.evening, self.silly, self.begins) = (setup.carts, setup.chase, setup.evening, setup.silly, setup.begins);
        self.seed = setup.seed;
        self.density = density;
        (self.week, self.daily, self.same) = (week, None, None);
        (self.seen, self.encore) = (false, false);
        (self.bot, self.given) = (bot, given);
        self.backdrop = bot;
        self.restart(car);
        // Only the first time: nobody wants to watch it again after a restart.
        if !bot && density != NO_TRAFFIC && !setup.is_cut_up() {
            self.world.show_intro();
            self.fixed_start = self.week.is_some();
        }
    }

    /// Gives the player what this round has earned them, once.
    fn pay(&mut self, settings: &mut Settings) {
        if std::mem::replace(&mut self.purse.paid, true) || self.helped || self.is_watching() {
            return;
        }
        let style = self.world.style + self.purse.total();
        settings.style_points = settings.style_points.saturating_add(style as u32);
    }

    /// The match is over for everybody, wherever our own world is. `best`: of our runs of Cut Up before this one.
    fn settle_up(&mut self, settings: &mut Settings, best: u32) {
        if self.backdrop || self.onlooker || self.world.is_meet() {
            return;
        }
        if self.world.is_cut_up() {
            if self.wreck.is_none() {
                let counts = !self.helped && !self.is_watching() && !self.endless && self.at.is_none();
                self.wreck = Some(highway::Wreck::new(&self.world, settings, counts, Some(best)));
            }
            return;
        }
        // An event has only some of the nine holes. Its last one ends the round like the ninth does.
        let end = self.holes().1;
        if !self.purse.paid && self.world.phase != Phase::Done && self.world.putt.is_some_and(|r| r.done && r.hole + 1 == end) {
            _ = self.purse.hears(&self.world, &Event::RoundOver);
        }
        self.pay(settings);
    }

    /// How fast time goes by in the world: slower at the end, and not at all in a pause.
    pub fn pace(&self) -> f32 {
        match &self.finale {
            _ if self.paused => 0.0,
            // The traffic of a match doesn't slow down for anybody.
            _ if self.wreck.is_some() && self.world.is_guided() => if self.spectates.is_some() { 0.0 } else { 1.0 },
            _ if let Some(wreck) = self.wreck => highway::pace(wreck.age),
            Some(f) if self.world.phase == Phase::Done => f.pace(self.world.mode),
            _ => 1.0,
        }
    }

    /// Takes a place on the grid of a match, before the introduction.
    pub fn line_up(&mut self, slot: usize) {
        self.world.take_place(slot);
        self.world.show_intro();
        // Also when the bot plays it, for a test.
        self.backdrop = false;
        // The server says how a match went.
        self.recorder = None;
    }

    fn say(&mut self, text: impl Into<String>, seconds: f32) {
        self.tell(Kind::News, text, seconds);
    }

    fn tell(&mut self, kind: Kind, text: impl Into<String>, seconds: f32) {
        self.callouts.push(Callout::new(kind, text, seconds));
    }

    fn jolt(&mut self, size: f32) {
        self.kick_id = self.kick_id.wrapping_add(1);
        self.kick = size;
        self.shake = self.shake.max(size);
    }
}

/// Steps between two thoughts of the bot, as in the proof of the simulation.
const THINKS: u32 = 8;

/// The bot of the menus and of tests knows which way its wheel turns.
fn mirrored(input: sim::Input, w: &Course) -> sim::Input {
    if w.twist == Some(sim::Twist::Mirror) { sim::Input { steer: -input.steer, ..input } } else { input }
}

struct Watching {
    who: String,
    inputs: sim::Inputs,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Burst {
    BallHit(f32),
    BallTraffic,
    Crash,
    Bump,
    /// Where on our car a hit landed, right and forward in half sizes, and how hard.
    Struck(f32, f32, f32),
    /// A bumper or door flies off.
    LostPanel(Part),
    /// Dust where somebody was knocked over.
    Thrown,
    /// Two other vehicles hit each other: where, and how hard.
    Pileup(f32, f32, f32),
}

/// Motion blur and speed lines, for comfort.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effects {
    Full,
    Reduced,
    Off,
}

impl Effects {
    pub fn strength(self) -> f32 {
        match self {
            Effects::Full => 1.0,
            Effects::Reduced => 0.4,
            Effects::Off => 0.0,
        }
    }

    /// Whether paper flies when there is something to celebrate.
    pub fn throws_paper(self) -> bool {
        self != Effects::Off
    }

    pub fn name(self) -> &'static str {
        match self {
            Effects::Full => "full",
            Effects::Reduced => "reduced",
            Effects::Off => "off",
        }
    }
}

#[derive(Resource)]
struct Screenshots(Option<String>, Option<u32>);

/// Gives memory back after a millisecond instead of ten. Making a course uses a lot for a moment, and
/// with ten it took half as much again.
fn tidy_memory() {
    unsafe extern "C" {
        fn mi_option_set(option: std::ffi::c_int, value: std::ffi::c_long);
    }
    // `mi_option_purge_delay` in mimalloc.h.
    const PURGE_DELAY: std::ffi::c_int = 15;
    // SAFETY: it only stores a number, and that is what it takes.
    unsafe { mi_option_set(PURGE_DELAY, 1) };
}

/// Returns an error to the shell when `--menu-shots` finds a problem.
fn main() -> AppExit {
    tidy_memory();
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
    };
    let flag = |name: &str| args.iter().any(|a| a == name);
    // Before anything is opened, so that this works without a graphics card too.
    if flag("--version") {
        #[cfg(feature = "player")]
        log_file::start(None);
        println!("{}", ::update::about("Zoomer"));
        return AppExit::Success;
    }
    if let Some(folder) = value("--diagrams") {
        return diagram::all(&folder).map_or(AppExit::error(), |()| AppExit::Success);
    }
    let screenshots = value("--screenshots");
    let menu_shots = value("--menu-shots");
    let reel = value("--reel");
    let road = value("--road").and_then(|r| r.parse().ok()).map_or(Road::default(), Road::from_index);
    let mode = if flag("--race") || road == Road::DivotDowns { Mode::Race } else { Mode::Golf };
    // An empty road and a key that brings the ball back.
    let density = if flag("--practice") { NO_TRAFFIC } else { MatchSetup::default().density };
    let weather = if flag("--rain") { sim::Forecast::Rain } else { default() };
    let setup = MatchSetup { mode, road, density, weather, ..default() }.tidy();
    let intro = flag("--intro");
    let along = flag("--along");
    let postcards = value("--postcards");
    let auto = net::Auto::new(&args);
    let bot = screenshots.is_some() || postcards.is_some() || (along && !auto.on) || flag("--bot") || flag("--emotes") || flag("--doors") || flag("--repairs") || flag("--prompts");
    // Unattended runs leave the wheel, the saved settings and the keyboard focus
    // alone, because someone may be playing in another window.
    let showroom = value("--showroom");
    #[cfg(feature = "trial")]
    let trial = flag("--trial-update");
    #[cfg(not(feature = "trial"))]
    let trial = false;
    let clips = clips::rehearsal_folder();
    let automated = trial || flag("--offscreen") || clips.is_some() || showroom.is_some() || screenshots.is_some() || postcards.is_some() || menu_shots.is_some() || reel.is_some() || along || auto.on || flag("--party") || flag("--emotes") || flag("--doors") || flag("--repairs") || flag("--repairs-of-others") || flag("--prompts") || flag("--hands");
    let hidden = automated && !flag("--show");
    #[cfg(target_os = "macos")]
    if hidden {
        awake::stay();
    }
    let size = value("--size")
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1600_u32, 900_u32));
    let (store, mut settings) = settings::Store::open(!automated);
    #[cfg(feature = "player")]
    log_file::start(store.folder());
    // An update that has just been made, or didn't work out.
    let Some(updates) = update::Updates::begin(value("--player").map(Into::into).or(store.folder().map(Into::into)), !automated || trial) else {
        return AppExit::Success;
    };
    let after = updates.after();
    // Who we are, made on the first start. The leaderboards need it.
    let own = value("--player").map(std::path::PathBuf::from);
    let folder = own.as_deref().or(store.folder());
    let player = folder.and_then(|folder| {
        identity::Identity::open(folder).inspect_err(|e| eprintln!("Could not read or make the player's key: {e}")).ok()
    });
    let player = player.map(std::sync::Arc::new);
    let leaderboards = boards::Boards::new(folder, player.clone());
    let friends = friends::Friends::new(folder, player.clone());
    let records = Records { file: value("--record").map(Into::into), player };
    if flag("--race") {
        settings.solo.mode = mode;
    }
    if let Some(car) = value("--car").and_then(|c| c.parse().ok()) {
        settings.car = CarKind::from_index(car);
    }
    // In hidden runs, to photograph things from the shop: `--wear "gold flames cow"`.
    if automated && let Some(keys) = value("--wear") {
        let mut outfit = settings.outfit();
        keys.split_whitespace().filter_map(shop::find).for_each(|i| outfit.put_on(i));
        settings.set_outfit(outfit);
    }
    if let Some(who) = value("--driver").and_then(|d| d.parse().ok()) {
        settings.driver = people::cast::look(who);
    }
    if let Some(wear) = value("--wear") {
        // On all of them, as a round may be one in a cart.
        let wear = shop::Wear::from_text(&wear);
        CarKind::GARAGE.into_iter().for_each(|car| settings.looks.put(car, wear));
    }
    if let Some(view) = value("--view").and_then(|v| v.parse().ok()) {
        settings.view = settings::View::Chase.step(view);
    }
    if flag("--calm") {
        settings.effects = Effects::Reduced;
    }
    if flag("--no-effects") {
        settings.effects = Effects::Off;
    }
    if flag("--time") || along {
        // The menus keep the window as the settings say.
        settings.vsync = false;
    }
    let hurt = value("--hurt").map_or(default(), |h| wear::parse(&h));
    let mut game = Game::new(setup, settings.car, bot);
    game.actor = flag("--stroll").then(|| if flag("--doom") { stroll::Actor::doomed() } else { default() });
    game.endless = flag("--endless");
    game.at = value("--at").and_then(|s| s.parse().ok());
    game.hurt = hurt;
    if game.at.is_some() || game.endless || records.file.is_some() || !hurt.is_whole() {
        game.restart(settings.car);
    }
    let still = value("--look").and_then(|v| {
        let numbers: Vec<f32> = v.split(',').filter_map(|n| n.parse().ok()).collect();
        numbers.try_into().ok()
    });
    if intro {
        game.world.show_intro();
    }
    let resolution = WindowResolution::from(size);
    let offscreen = automated && (flag("--offscreen") || flag("--film"));
    let album = menu_shots.as_ref().map(|dir| std::path::Path::new(dir).join("pictures"));
    let only = value("--car").and(Some(settings.car));

    let wear = settings.outfit().wear;
    let mut app = App::new();
    app
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Zoomer".into(),
                        // Exact pixels for pictures, normal scaling for players.
                        resolution: if automated {
                            resolution.with_scale_factor_override(1.0)
                        } else {
                            resolution
                        },
                        focused: !automated,
                        // Drawn as always, but not put on the desktop.
                        visible: !hidden,
                        skip_taskbar: hidden,
                        mode: menu::window_mode(&settings),
                        present_mode: menu::present_mode(&settings),
                        desired_maximum_frame_latency: settings.quick.then_some(std::num::NonZero::<u32>::MIN),
                        ..default()
                    }),
                    ..default()
                })
                .set(RenderPlugin { render_creation: graphics().into(), ..default() })
                // SDL must be the only library that opens the wheel.
                .disable::<bevy::gilrs::GilrsPlugin>(),
        )
        .insert_resource(if flag("--time") || hidden {
            bevy::winit::WinitSettings::continuous()
        } else {
            bevy::winit::WinitSettings::default()
        })
        .insert_resource(game)
        .insert_state(if bot || flag("--practice") { Screen::Playing } else { Screen::MainMenu })
        .insert_resource(settings)
        .insert_resource(store)
        .insert_resource(records)
        .insert_resource(leaderboards)
        .insert_resource(friends)
        .insert_resource(updates)
        .insert_resource(input::Controls::new(!automated))
        .insert_resource(binds::Labels::new())
        .insert_resource(stroll::Album(flag("--stroll").then(|| screenshots.clone().or(value("--net-shots"))).flatten()))
        .insert_resource(Screenshots(screenshots.filter(|_| !flag("--stroll")), value("--clip").and_then(|n| n.parse().ok())))
        .insert_resource(scene::Still(still))
        .insert_resource(auto)
        .init_resource::<net::Online>()
        .add_plugins((
            art::plugin,
            audio::plugin,
            (scene::plugin, lift::plugin, skids::plugin, shade::plugin, brakes::plugin, flame::plugin, rain::plugin),
            (cargo::plugin, bass::plugin, lot::casino::table::plugin, lot::jobs::plugin, lot::dj::plugin),
            mirror::plugin,
            ((hud::plugin, hurry::plugin), badge::plugin, feats::plugin, callouts::plugin, (parts::plugin, hexed::plugin), chat::plugin, (voice::plugin, connection::plugin, fps::plugin), prompts::plugin, friends::notices, card::plugin, results::plugin),
            (people::plugin, podium::plugin),
            preview::plugin,
            flyover::plugin,
            (foot::plugin, doors::swing::plugin, doors::rehearsal::plugin, mend::plugin, legends::plugin, epic::plugin, palace::plugin, crowd::plugin, emotes::plugin),
            settings::plugin,
            (signals::plugin, siren::plugin),
            (threads::plugin, update::plugin, highway::plugin, getaway::plugin),
            (
                timing::plugin,
                warm::plugin,
                logo::plugin,
                #[cfg(target_os = "macos")]
                quit::plugin,
            ),
            #[cfg(any(windows, target_os = "macos"))]
            icon::plugin,
        ))
        // The pretend server stands in for the real networking.
        .add_plugins(if flag("--fake-lobby") || menu_shots.is_some() {
            menu::fake::plugin as fn(&mut App)
        } else {
            |app: &mut App| {
                app.add_plugins((net::plugin, boards::plugin, friends::plugin));
            }
        })
        .add_plugins(move |app: &mut App| {
            offscreen::plugin(app, offscreen.then_some(size));
            if let Some(folder) = &reel {
                menu::reel::add(app, folder.clone(), setup);
            }
            photo::plugin(app, automated, album.clone());
            clips::plugin(app, automated, clips.clone().or(album.clone()));
        })
        .add_plugins(menu::MenuPlugin { bot, busy: automated || bot || flag("--practice"), shots: menu_shots })
        .add_systems(
            Update,
            (pay_out, menu::drive, menu_keys, input::read, (input::look_around, lot::casino::table::play, lot::jobs::talk, lot::dj::ask).chain(), (advance, highway::watch).chain(), input::feedback, menu::draw, clips::keep, film::show, glide::show, clips::begin)
                .chain()
                .after(net::Receive)
                .before(scene::Draw),
        )
        .add_systems(Last, (film::put_back, glide::put_back))
        .add_systems(PreUpdate, know_tires)
        .add_systems(PreUpdate, binds::Labels::learn.after(bevy::input::InputSystems))
        .add_systems(Update, (take_screenshots, stroll::pictures.after(scene::Draw), keep_recording.after(advance)));
    if !automated || flag("--page") {
        app.add_plugins(warm::page);
    }
    if let Some(file) = showroom {
        app.add_plugins(preview::Showroom(file, only, wear, hurt));
    }
    if let Some(list) = postcards {
        postcards::plugin(&mut app, &list, value("--into").unwrap_or("pictures".into()), &value("--only").unwrap_or_default(), flag("--film"));
    }
    let exit = app.run();
    after.act(exit.is_success());
    exit
}

/// The server often ends a match before our own world gets there: time is up, or an event has only some of the holes.
/// What was earned until then is paid before the menus put another world there. Whoever leaves gets nothing.
fn pay_out(
    session: Res<net::Session>,
    online: Res<net::Online>,
    mut game: ResMut<Game>,
    mut settings: ResMut<Settings>,
    mut before: Local<net::Status>,
) {
    let was = std::mem::replace(&mut *before, session.status);
    let over = match session.status {
        net::Status::Between | net::Status::Results => true,
        // It ended while the connection was gone. If it still goes on, it does so without us.
        net::Status::Lobby => !session.waiting,
        _ => false,
    };
    if was == net::Status::Playing && over {
        game.settle_up(&mut settings, online.best());
    }
}

/// Why the player can't have another of their cars at a meet right now, if so: see `World::can_swap`.
fn keeps_car(w: &Course) -> Option<&'static str> {
    match w.foot {
        _ if w.can_swap() => None,
        None if w.ride != w.own(w.me.into()) => Some("GET OUT FIRST"),
        None => Some("STOP FIRST"),
        Some(_) => Some("SOMEBODY IS USING YOUR CAR"),
    }
}

/// The car that was chosen last at a meet, and for how many seconds.
#[derive(Default)]
struct Swap {
    car: CarKind,
    age: f32,
    /// The menu was open.
    open: bool,
}

/// It has to be built, so whoever goes through all of theirs gets the one they stop at.
const CHOSEN: f32 = 0.2;

/// At a car meet everybody can have another of their cars at any time: with the key for it, in the menu or from the shop.
/// It stands where the last one stood.
fn change_cars(menu: &menu::Menu, controls: &input::Controls, settings: &mut Settings, game: &mut Game, session: &net::Session, requests: &mut MessageWriter<net::Request>, doors: &doors::swing::Doors, swap: &mut Swap) {
    let keeps = keeps_car(&game.world);
    if !menu.open && controls.newly(Action::Car) {
        match (settings.next_car(1), keeps) {
            (None, _) => game.say("THE SHOP HAS MORE CARS", 1.5),
            (_, Some(why)) => game.say(why, 1.5),
            (Some(car), None) => {
                settings.car = car;
                game.say(car.spec().name, 1.5);
            }
        }
    }
    if swap.car != settings.car {
        (swap.car, swap.age) = (settings.car, 0.0);
    }
    let own = game.world.own_kind();
    let closed = std::mem::replace(&mut swap.open, menu.open) && !menu.open;
    if own != settings.car {
        match keeps {
            // Not while they get in or out: the door they hold would be gone.
            None if swap.age >= CHOSEN && !doors.in_use(game.world.own(game.world.me.into())) => {
                game.world.swap_car(settings.car);
                game.say(settings.car.spec().name, 1.5);
            }
            // Chosen in the menu. They get it later, so they have to know what it waits for.
            Some(why) if closed => game.say(why, 1.5),
            _ => {}
        }
    // The others see the one that the room says. News of it may have been lost with the connection, so it is said again.
    } else if session.status == net::Status::Playing
        && !session.reconnecting
        && let Some(me) = session.room.as_ref().and_then(|r| r.players.iter().find(|p| p.id == r.you))
        && me.car != own
    {
        requests.write(net::Request::SetCar(own));
    }
}

/// What the player has picked for each of their cars counts from the next round on. At a meet nothing is at stake, so it does
/// at once. In a match the server says what is on: see `net::receive`.
fn know_tires(settings: Res<Settings>, mut game: ResMut<Game>) {
    if settings.is_changed() {
        for car in CarKind::GARAGE {
            let tires = tuning::tires(car, settings.looks.of(car));
            if game.fits[usize::from(car.index())] != tires {
                game.fits[usize::from(car.index())] = tires;
            }
        }
    }
    let now = game.fits[usize::from(game.world.own_kind().index())];
    if game.world.is_meet() && !game.world.is_guided() && !game.backdrop && game.world.tires() != now {
        game.world.set_tires(now);
    }
}

/// Shortcuts while driving. The ones that change the round only work solo.
fn menu_keys(
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    menu: Res<menu::Menu>,
    session: Res<net::Session>,
    mut controls: ResMut<input::Controls>,
    time: Res<Time<Real>>,
    (mut finished, mut swap): (Local<f32>, Local<Swap>),
    doors: Res<doors::swing::Doors>,
    mut settings: ResMut<Settings>,
    mut game: ResMut<Game>,
    mut requests: MessageWriter<net::Request>,
) {
    swap.age += time.delta_secs();
    if game.world.is_meet() && !game.backdrop && !session.watching && game.world.phase == Phase::Playing {
        change_cars(&menu, &controls, &mut settings, &mut game, &session, &mut requests, &doors, &mut swap);
    }
    let focused = menu.automated || window.single().is_ok_and(|w| w.focused || !w.visible);
    // Seconds on the finish screen. The same button is the handbrake or the horn, so one
    // pressed while crossing the line must not start over.
    let done = !menu.open && game.world.phase == Phase::Done;
    *finished = if done { *finished + time.delta_secs() } else { 0.0 };
    let endless = game.world.is_cut_up();
    let keyed = endless && keys.just_pressed(KeyCode::Enter);
    let again = focused && (controls.confirm || keyed) && *finished > if endless { highway::AGAIN } else { 0.8 };
    let solo = session.status != net::Status::Playing;
    // Against bots in our own game the time can stand still too.
    let pausable = solo || session.alone;
    if game.is_watching() {
        // Nothing of it can be changed. Any of the usual buttons leads back at the end.
        let restarts = [KeyCode::Enter, KeyCode::Space];
        if !menu.open && *finished > 0.4 && (again || controls.newly(Action::Again) || keys.any_just_pressed(restarts)) || *finished > 10.8 {
            game.seen = true;
        }
    } else if !menu.open && solo {
        // The press that chose Start must not skip it as well.
        let settled = game.intro().is_some_and(|left| left < sim::INTRO - 0.4);
        if settled && (keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]) || controls.confirm) {
            game.world.skip_intro();
        }
        let rolling = game.finale.is_some_and(|f| !f.is_over());
        // Once the buttons are there, these presses are for them: see `menu::drive`.
        if rolling && !results::is_ready(&game) && *finished > 0.4 && (again || keys.just_pressed(KeyCode::Enter)) {
            if let Some(f) = &mut game.finale {
                f.age = f.length();
            }
        } else if controls.newly(Action::Again) || endless && again && !menu.chooses {
            game.again(settings.drives());
        }
        // There is no traffic on the putting course, and only golf. On the endless road nothing can be changed.
        let putts = game.world.putt.is_some();
        // Nor is there anything of that at a meet, and starting over would put them back into their car.
        let fixed = endless || game.world.is_meet();
        let free = game.daily.is_none();
        let newly = |a: Action| free && controls.newly(a);
        // That makes another round of it, which the drive of the day can't have.
        if !free && controls.newly(Action::Car) {
            game.say("SAME FOR EVERYBODY TODAY", 1.5);
        }
        if controls.newly(Action::NewBall) && game.density == NO_TRAFFIC && !putts && !fixed {
            game.world.drop_ball(70.0);
            (game.recorder, game.dropped) = (None, true);
        }
        if newly(Action::Car) && putts && game.carts {
            game.say("ONLY GOLF CARTS HERE", 1.5);
        } else if newly(Action::Car) && !game.world.is_meet() {
            settings.car = settings.next_car(1).unwrap_or(settings.car);
            game.restart(settings.car);
            game.say(settings.car.spec().name, 1.5);
        }
        if controls.newly(Action::Bot) {
            game.bot = !game.bot;
        }
    } else if !menu.open && highway::may_go_again(&game, &session) && (controls.newly(Action::Again) || again && !menu.chooses) {
        let near = highway::nearest(&game, &session);
        game.go_again(near);
    }
    // The rules know when this ends the replay. In a match Enter opens the chat.
    let skips = !game.is_watching() && (controls.confirm || solo && keys.just_pressed(KeyCode::Enter));
    if skips && matches!(game.world.life, sim::Life::Dying(_)) {
        controls.drive.jump = true;
    }
    // The bot keeps going in the background so it can be watched or captured, and
    // an online match never waits for one player.
    game.paused = pausable && (menu.pauses() || (!menu.open && !focused && !game.bot && !game.adrift));
    game.hands_off = menu.open || game.paused || game.adrift || !focused || game.is_watching();
}

fn advance(
    time: Res<Time<Real>>,
    mut controls: ResMut<input::Controls>,
    mut settings: ResMut<settings::Settings>,
    mut online: ResMut<net::Online>,
    mut game: ResMut<Game>,
    mut forward: MessageWriter<audio::GameEvent>,
) {
    let game = &mut *game;
    // After a long hitch the game slows down instead of leaping ahead.
    let dt = time.delta_secs().min(0.05);
    game.shake = (game.shake - dt * 3.0).max(0.0);
    online.pause(game.paused);
    game.scraping = (game.scraping - dt * 6.0).max(0.0);
    if game.world.car.is_overturned() {
        game.scraping = game.scraping.max((game.world.car.speed.abs() / 20.0).min(0.7));
    }
    if game.paused {
        return;
    }
    game.callouts.tick(dt);
    // Slowly, so that it never flashes.
    let gray = if game.world.is_ghost() { 1.0 } else { 0.0 };
    game.gray += (gray - game.gray).clamp(-dt / 0.9, dt / 0.9);
    if game.fixed_start && game.intro().is_none() {
        game.restart(game.world.car.kind);
    }
    // In a match the server's clock decides.
    let frame = time.last_update().unwrap_or_else(std::time::Instant::now);
    let shared = online.due(frame, &mut game.world);
    game.helped |= game.bot;
    online.helped(game.helped);
    let mut events = std::mem::take(&mut game.staged);
    if game.world.phase == Phase::Done && !game.backdrop && !game.onlooker {
        if game.world.is_cut_up() {
            let counts = !game.helped && !game.is_watching() && !game.endless && game.at.is_none();
            let best = game.world.is_guided().then(|| online.best());
            let world = &game.world;
            let wreck = game.wreck.get_or_insert_with(|| highway::Wreck::new(world, &mut settings, counts, best));
            wreck.age += dt;
            game.rolled += dt * game.pace();
        } else if game.finale.is_none() {
            let counts = !game.helped && !game.is_watching();
            let before = settings.style_points;
            // Saved at once, so skipping or quitting loses nothing.
            game.pay(&mut settings);
            game.finale = Some(finale::Finale::new(
                &game.world,
                game.tally,
                &game.purse,
                counts.then_some(before),
                settings.worn(game.world.own_kind()).wear.blast().is_some() && !game.world.is_out() && game.world.putt.is_none(),
            ));
            game.leftover = 0.0;
        }
        let mode = game.world.mode;
        if let Some(f) = &mut game.finale {
            if f.pays(dt) {
                forward.write(audio::GameEvent(Event::StyleStroke));
            }
            game.rolled += dt * f.pace(mode);
            f.age += dt;
        }
        while game.rolled >= sim::DT {
            game.rolled -= sim::DT;
            if game.rolled < sim::DT {
                game.glide.mark(&game.world);
            }
            let drive = finale::coast(&game.world);
            game.world.roll_on(drive, &mut events);
        }
        game.glide.part = game.rolled / sim::DT;
        // Whatever bumps into each other now is only for show.
        events.clear();
    }
    if shared.is_some() {
        game.leftover = 0.0;
        online.settle(&mut game.world, &mut events);
    }
    let due = shared.unwrap_or_else(|| {
        game.leftover += dt;
        let steps = (game.leftover / sim::DT) as u32;
        game.leftover -= steps as f32 * sim::DT;
        net::Due { steps, steered: steps, part: game.leftover / sim::DT }
    });
    if game.world.combo == 0 {
        game.chain = default();
    }
    let g = &mut *game;
    let putter = (g.bot && g.world.putt.is_some()).then(|| mirrored(g.caddie.press(&g.world), &g.world));
    // Everything goes on for whoever only watches, and for whoever is out in Cut Up and looks at the others.
    let glides = game.world.phase != Phase::Done || game.onlooker || game.spectates.is_some() && game.world.is_cut_up();
    if glides {
        game.glide.part = due.part;
    }
    for i in 0..due.steps {
        let before = events.len();
        if i + 1 == due.steps && glides {
            game.glide.mark(&game.world);
        }
        if game.bot && putter.is_none() && game.script.is_none() {
            if game.thinks_in == 0 {
                // It knows roads. Behind the menus a car that is at a meet stays where it is parked.
                let parks = game.backdrop && game.world.is_meet();
                let thought = if parks { sim::Input { handbrake: true, ..default() } } else { sim::bot::drive(&game.world) };
                (game.thought, game.thinks_in) = (thought, THINKS);
            }
            game.thinks_in -= 1;
        }
        let bot = game.bot.then(|| putter.unwrap_or(game.thought));
        let drive = match &mut game.actor {
            _ if i >= due.steered => sim::Input { help: controls.drive.help, ..default() },
            Some(actor) => actor.drive(&mut game.world),
            None => match &mut game.watching {
                Some(w) => w.inputs.take(),
                None => game.script.or(bot).unwrap_or(controls.drive),
            },
        };
        let drive = game.recorder.as_mut().map_or(drive, |r| r.take(drive));
        game.pressed = (drive.throttle, drive.brake);
        game.world.step(drive, &mut events);
        if game.world.phase == Phase::Done && let Some(mut recorder) = game.recorder.take() {
            recorder.helped = game.helped;
            game.recording = recorder.finish(&game.world);
            game.filed.clone_from(&game.recording);
        }
        controls.drive = controls.drive.spent();
        game.thought = game.thought.spent();
        if drive.lob && !game.onlooker && game.world.chase.is_some_and(|c| c.can_spike) && !game.world.is_robber() && !std::mem::replace(&mut game.called, true) {
            online.spikes();
        }
        if !drive.lob {
            game.called = false;
        }
        if shared.is_some() {
            online.stepped(&mut game.world, &events[before..]);
        }
    }
    let said = game.purse.sees(&game.world, dt);
    if let Some((text, seconds)) = said {
        game.say(text, seconds);
    }
    // Nobody crosses a line at the end of a chase, so it is paid out as soon as it is over.
    if game.world.chase.is_some_and(|c| c.ending.is_some()) && !game.purse.paid && !game.backdrop && !game.onlooker {
        game.pay(&mut settings);
    }
    for event in events {
        forward.write(audio::GameEvent(event));
        if !game.purse.paid {
            let g = &mut *game;
            _ = g.purse.hears(&g.world, &event);
        }
        match event {
            Event::Hit(speed) => {
                game.jolt((speed / 75.0).clamp(0.2, 1.0));
                game.bursts.push(Burst::BallHit(speed));
                game.tell(Kind::Golf, settings.units.speed(speed), 1.0);
            }
            Event::HitOther(speed) => {
                game.jolt((speed / 75.0).clamp(0.2, 1.0));
                game.bursts.push(Burst::Bump);
                game.tell(Kind::Golf, "NOT YOUR BALL!", 1.0);
            }
            Event::Drift(seconds, points) => {
                game.tally.drift += points;
                game.chain.drift = true;
                if points > 60.0 {
                    game.callouts.push(Callout::new(Kind::Drift, "DRIFT", 1.4).worth(points).took(seconds));
                }
            }
            Event::Flew(seconds, points, clean) => {
                game.chain.drift = true;
                game.tally.air += points;
                let how = if clean { "CLEAN LANDING" } else { "AIR" };
                game.callouts.push(Callout::new(Kind::Air, how, 1.4).worth(points).took(seconds));
            }
            Event::Stunt(trick, points) => {
                game.tally.stunts += points;
                game.chain.stunt = true;
                let what = match trick {
                    Trick::Door if points > 400.0 => "JUST IN TIME",
                    Trick::Door => "THROUGH THE DOOR",
                    Trick::Foot => "UNDER THE FOOT",
                    Trick::Star => "STAR",
                    Trick::CarryOn => "CARRY-ON",
                    Trick::Wingman => "WINGMAN",
                };
                game.callouts.push(Callout::new(Kind::Stunt, what, 1.2).worth(points));
            }
            Event::Trick(what, much, points) => {
                game.tally.stunts += points;
                game.chain.stunt = true;
                let (what, took) = match (what, much > 1.5) {
                    (Move::Wheelie, _) => ("WHEELIE", much),
                    (Move::Endo, _) => ("ENDO", much),
                    (Move::Backflip, false) => ("BACKFLIP", 0.0),
                    (Move::Frontflip, false) => ("FRONT FLIP", 0.0),
                    (Move::Backflip, true) => ("DOUBLE BACKFLIP", 0.0),
                    (Move::Frontflip, true) => ("DOUBLE FRONT FLIP", 0.0),
                };
                // One that nobody wanted to see again is not worth a word.
                if points >= 10.0 {
                    game.callouts.push(Callout::new(Kind::Stunt, what, 1.2).worth(points).took(took));
                }
            }
            Event::WallPass(_, points) if points > 40.0 => {
                game.callouts.push(Callout::new(Kind::Wall, "WALL PASS", 1.2).worth(points));
            }
            Event::BallTraffic(speed) if game.world.putt.is_some() => {
                if speed > 1.0 {
                    game.bursts.push(Burst::BallTraffic);
                    game.tell(Kind::Golf, "CLACK!", 0.8);
                }
            }
            Event::BallTraffic(force) if force > 8.0 => {
                game.bursts.push(Burst::BallTraffic);
                game.tell(Kind::Golf, "BALL HIT TRAFFIC", 0.9);
            }
            Event::TooFast => game.tell(Kind::Golf, "TOO FAST FOR THE HOLE", 1.5),
            Event::Crash => {
                game.jolt(1.0);
                game.bursts.push(Burst::Crash);
                game.tell(Kind::Trouble, "CRASH", 0.9);
            }
            Event::FellIn => {
                const HOLE: [&str; 4] =
                    ["THAT'S FOR THE BALL", "HOLE IN ONE CAR", "WRONG SIZE BALL", "MIND THE HOLE"];
                const WATER: [&str; 4] = ["SPLASH!", "WATER HAZARD", "NOT A BOAT", "ANYONE GOT A TOWEL?"];
                let w = &game.world;
                let wet = w.putt.is_some_and(|r| r.map().pits.iter().any(|p| p.has(w.car.x, w.car.s)));
                // Nothing counts as a crash on the putting course, so there the clock picks.
                let pick = if w.putt.is_some() { w.tick } else { w.crashes } as usize;
                game.tell(Kind::Trouble, if wet { WATER } else { HOLE }[pick % 4], 1.6);
                if game.world.road == Road::PuttPalace {
                    game.jolt(0.8);
                }
            }
            Event::Struck(blow) => {
                game.bursts.push(Burst::Struck(blow.at.0, blow.at.1, blow.lost));
            }
            Event::Broke(part) => {
                let worst = game.world.car.damage.step(part);
                if part.is_panel() && worst == 3 {
                    game.bursts.push(Burst::LostPanel(part));
                }
                let news = match part {
                    _ if worst < 2 || part.is_panel() => None,
                    Part::Engine => Some("ENGINE FAILING"),
                    Part::Drivetrain => Some("GEARS SLIPPING"),
                    Part::Steering => Some("STEERING BENT"),
                    _ => Some("FLAT TIRE"),
                };
                if let Some(news) = news {
                    game.tell(Kind::Trouble, news, 1.4);
                }
            }
            Event::Bump(speed) => {
                game.jolt((speed / 40.0).clamp(0.15, 0.6));
                game.scraping = 1.0;
                game.bursts.push(Burst::Bump);
            }
            Event::Rammed(speed) => {
                game.jolt((speed / 60.0).clamp(0.2, 0.8));
                game.bursts.push(Burst::Bump);
            }
            Event::Shoved(speed) => {
                game.jolt((speed / 40.0).clamp(0.06, 0.2));
                game.scraping = game.scraping.max(0.4);
                if speed > 1.5 {
                    game.bursts.push(Burst::Bump);
                }
            }
            Event::Rub(speed) => game.scraping = game.scraping.max((speed / 20.0).clamp(0.08, 0.4)),
            Event::Pileup(vehicle, force) => {
                if let Some(b) = game.world.vehicle(vehicle as usize) {
                    game.bursts.push(Burst::Pileup(b.x, b.s, force));
                }
            }
            Event::Scrape => game.scraping = 1.0,
            Event::GotOut(true) => {
                game.jolt(0.6);
                game.tell(Kind::Trouble, "BAIL OUT!", 1.0);
            }
            Event::GotIn => {
                let kind = game.world.car.kind;
                let w = &game.world;
                if w.chase.is_some() {
                    // The board says that nobody knows this car.
                } else if w.earned().is_some() {
                    game.say(format!("{}!\nFinish in it to keep it", kind.spec().name.to_uppercase()), 2.5);
                } else if w.prize(w.ride).is_some() {
                    game.say(legends::DEAD, 2.2);
                } else if (w.ride as usize) < w.own(0) as usize {
                    game.say("JUST BORROWED", 1.4);
                }
            }
            Event::Refused => game.say("TOO LATE", 0.9),
            Event::Punched(true) => game.jolt(0.25),
            Event::Floored => {
                game.jolt(0.5);
                game.tell(Kind::Trouble, "KNOCKED DOWN", 1.0);
            }
            Event::Thrown(speed) => {
                game.jolt((speed / 25.0).clamp(0.3, 1.0));
                game.bursts.push(Burst::Thrown);
                if !matches!(game.world.life, sim::Life::Dying(_)) {
                    game.tell(Kind::Trouble, "OOF!", 1.0);
                }
            }
            Event::Disabled if game.world.prize(game.world.ride).is_some() => game.tell(Kind::Trouble, legends::DEAD, 2.2),
            Event::Died => {
                game.tell(Kind::Trouble, if game.world.is_out() { "OUT OF LIVES" } else { "THROWN OUT!" }, 2.0);
            }
            Event::CameBack if game.world.is_guided() => game.say("BACK ON THE ROAD", 1.6),
            Event::CameBack => game.say("BACK TO THE START", 1.6),
            Event::Disabled => game.tell(Kind::Trouble, "BROKEN DOWN", 1.4),
            Event::Repaired => game.say("GOOD AS NEW", 1.2),
            Event::NearMiss(_, points) => {
                game.tally.near += points;
                game.chain.near = true;
            }
            Event::CutUp(left, tight, points) => {
                game.tally.cut += points;
                game.chain.cut = true;
                // An ordinary one has no word, like any other near miss.
                if tight || left < 0.4 {
                    let what = if tight { "SQUEEZED IN" } else { "LAST SECOND" };
                    game.callouts.push(Callout::new(Kind::Cut, what, 1.0).worth(points));
                }
            }
            Event::Sunk(hole, strokes) => {
                let par = sim::putt::holes()[usize::from(hole)].par;
                game.tell(Kind::Golf, card::called(strokes, par), 2.2);
                if strokes == 1 && !game.helped && !game.bot && game.watching.is_none() {
                    settings.aces = settings.aces.saturating_add(1);
                }
                game.jolt(0.3);
            }
            Event::GaveUp(_) => game.tell(Kind::Golf, "LET'S CALL IT TEN", 2.2),
            Event::NextHole(hole) => {
                let map = &sim::putt::holes()[usize::from(hole)];
                game.say(format!("HOLE {}\n{}", hole + 1, map.name.to_uppercase()), 2.6);
            }
            Event::BallLost => {
                const LINES: [&str; 3] = ["BALL OVERBOARD", "THAT IS A PIT", "ONCE MORE, WITH A BRIDGE"];
                game.tell(Kind::Golf, LINES[game.world.strokes as usize % LINES.len()], 1.6);
            }
            Event::StyleStroke => game.callouts.push(Callout::new(Kind::Golf, "STYLE!", 1.8).wins("-1 STROKE")),
            Event::Holed | Event::RoundOver | Event::Finished => {
                let putts = game.world.putt.is_some();
                // In a match the server says what is won: see `legends::claim`.
                let alone = shared.is_none() && !game.bot && game.watching.is_none();
                if alone && let Some(car) = game.world.earned() && settings.unlock(car) {
                    game.prize = Some(car);
                }
                // The whole round, as it is, and driven by the player.
                if !putts && !game.dropped && feats::counts(game, &settings) {
                    game.tip = feats::mention(&mut settings, game.world.road);
                    if shared.is_none() {
                        let (kind, ticks) = (bests::Kind::of(&game.world, game.density), bests::ticks(&game.world));
                        if let Some(d) = game.daily {
                            // A best of its own: the others know neither car nor weather.
                            game.mark = Some(results::Mark { before: settings.daily.best(d.day), older: None });
                            if settings.daily.finish(d.day, ticks) {
                                game.purse.today();
                            }
                        } else if game.world.tires() == sim::Tires::Street {
                            // Their own best goes by the usual tires, as the leaderboards do.
                            game.mark = Some(results::Mark { before: settings.bests.get(kind), older: settings.bests.older(kind) });
                            settings.bests.note(kind, ticks);
                        }
                    }
                }
                let own = !game.helped && !game.bot && game.watching.is_none();
                if own && matches!(event, Event::Holed) && game.world.strokes == 1 {
                    settings.aces = settings.aces.saturating_add(1);
                }
                // The last ball went off when it dropped.
                if !putts {
                    game.jolt(0.5);
                }
            }
            _ => {}
        }
    }
    if game.world.is_cut_up() && game.wreck.is_none() {
        // It has a line of its own for all this.
        game.callouts.only_fed();
    }
    debug_assert!(
        game.world.phase != Phase::Done || game.onlooker || game.mode == Mode::Race || game.world.ball.pos.s > 0.0
    );
}

/// Where `--record` puts rounds played alone, and who signs them. Automated runs have
/// nobody to sign.
#[derive(Resource)]
struct Records {
    file: Option<std::path::PathBuf>,
    player: Option<std::sync::Arc<identity::Identity>>,
}

fn keep_recording(records: Res<Records>, mut game: ResMut<Game>) {
    if game.filed.is_none() {
        return;
    }
    let Some((file, recording)) = records.file.as_ref().zip(game.filed.take()) else { return };
    let signed = records.player.as_ref().map_or_else(|| Ok(recording.encode()), |p| p.sign_recording(&recording));
    if let Err(e) = signed.and_then(|data| std::fs::write(file, data)) {
        eprintln!("Could not save the round: {e}");
    }
}

fn take_screenshots(
    mut commands: Commands,
    shots: Res<Screenshots>,
    canvas: Res<offscreen::Canvas>,
    game: Res<Game>,
    time: Res<Time<Real>>,
    mut taken: Local<usize>,
    mut last: Local<f32>,
    mut late: Local<u32>,
    warming: Res<warm::Warming>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::save_to_disk;
    const COUNT: usize = 8;
    let Some(dir) = &shots.0 else { return };
    if warming.is_on() {
        return;
    }
    if let Some(count) = shots.1 {
        // With `--steady` there are 120 frames in a second.
        *late += u32::from(game.at.is_none() || time.elapsed_secs() > 3.0);
        let (n, between) = (*late / 5, *late % 5);
        if n < count && *late > 0 && between == 0 {
            commands.spawn(canvas.shot()).observe(save_to_disk(format!("{dir}/shot{n}.png")));
        } else if n > count + 20 {
            exit.write(AppExit::Success);
        }
        return;
    }
    let now = time.elapsed_secs();
    // Frames since the last picture, which is when `--time` starts to measure.
    *late = if *taken < COUNT { 0 } else { *late + 1 };
    if *taken < COUNT {
        // Catch the car lined up with the ball, when there is most to see.
        let w = &game.world;
        let aligned = game.at.is_some() && now > 5.0
            || w.mode == Mode::Race && now > 6.0 && now - *last > 5.0
            || (w.ball.pos.x - w.car.x).abs() < 1.2
            && (8.0..70.0).contains(&(w.ball.pos.s - w.car.s));
        // One picture of each part of the introduction, and of the lights going out.
        let intro = game.intro().is_some()
            || matches!(w.phase, Phase::Ready(left) if left < 1.0 && now - *last > 1.5);
        let ram = w.loose.iter().any(|l| {
            l.wrecked.is_some_and(|t| (0.25..0.6).contains(&t)) && (l.body.s - w.car.s).abs() < 40.0
        });
        if now - *last > if intro { 1.3 } else { 1.0 } && (ram || aligned || intro || now > 40.0) {
            *last = now;
            commands
                .spawn(canvas.shot())
                .observe(save_to_disk(format!("{dir}/shot{}.png", *taken)));
            *taken += 1;
        }
    } else if *late == 30 {
        // The last picture is out of the way.
        timing::run_free();
    } else if *late == 90 {
        timing::restart();
    } else if now > *last + 12.0 {
        timing::report();
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Plays through the game's own loop, with pictures that take longer or shorter.
    #[test]
    fn a_round_played_alone_can_be_played_again_from_its_record() {
        let file = std::env::temp_dir().join(format!("zoomer-round-{}", std::process::id()));
        let player = identity::Identity::new().unwrap();
        let id = player.id();
        let mut app = App::new();
        app.insert_resource(Records { file: Some(file.clone()), player: Some(player.into()) })
            .add_message::<audio::GameEvent>()
            .init_resource::<Time<Real>>()
            .init_resource::<Settings>()
            .init_resource::<net::Online>()
            .insert_resource(input::Controls::new(false))
            .insert_resource(Game::new(default(), default(), false))
            .add_systems(Update, (advance, keep_recording).chain());
        let setup = MatchSetup { mode: Mode::Race, road: Road::CoastBends, seed: 6, density: 1, harm: default(), weather: sim::Forecast::Rain, ..default() };
        app.world_mut().resource_mut::<Game>().fits = [sim::Tires::OffRoad; CarKind::EVERY.len()];
        app.world_mut().resource_mut::<Game>().begin(setup, CarKind::Pickup, false);
        for i in 0..30_000 {
            let mut game = app.world_mut().resource_mut::<Game>();
            if game.world.phase == Phase::Done {
                break;
            }
            // Somebody presses a key in the introduction, and later lets the bot drive.
            if i == 100 {
                game.world.skip_intro();
            }
            game.bot = i > 200;
            app.world_mut().resource_mut::<Time<Real>>().update_with_duration(Duration::from_micros(3000 + i * 7919 % 21_000));
            app.update();
        }
        let data = std::fs::read(&file).expect("the round ends and is saved");
        std::fs::remove_file(file).unwrap();
        let (who, recording) = identity::open_recording(&data).unwrap();
        assert!(who == id && recording.helped && recording.setup.tires == sim::Tires::OffRoad);
        assert_eq!(recording.check(), Ok(()));
        assert_eq!(recording.replay(), Ok(recording.claim));

        // What can't be played again isn't recorded.
        let mut game = app.world_mut().resource_mut::<Game>();
        assert!(game.recorder.is_none());
        game.begin(setup, CarKind::Pickup, true);
        assert!(game.recorder.is_none(), "behind a menu");
        game.begin(setup, CarKind::Pickup, false);
        assert!(game.recorder.is_some());
        game.line_up(2);
        assert!(game.recorder.is_none(), "a match");
    }

    /// What somebody drives on goes into the round, and one from the leaderboards has the usual ones.
    #[test]
    fn each_car_drives_on_the_tires_picked_for_it() {
        use sim::Tires;
        let car = CarKind::Pickup;
        let mut settings = Settings { car, server: "somewhere".into(), weekly: true, ..default() };
        let slick = tuning::Tune { tires: Tires::Slick.index(), ..default() };
        settings.looks.put(car, settings.looks.of(car).tuned(slick));
        let why = boards::Boards::new(None, None).verdict(&settings, false).unwrap_err();
        assert!(why.contains("street tires"), "said before the start: {why}");
        let mut app = App::new();
        app.insert_resource(settings).insert_resource(Game::new(default(), default(), false)).add_systems(Update, know_tires);
        app.update();
        let mut game = app.world_mut().resource_mut::<Game>();
        let setup = MatchSetup { mode: Mode::Race, ..default() };
        game.begin(setup, car, false);
        assert_eq!(game.world.tires(), Tires::Slick);
        game.restart(car);
        assert_eq!(game.world.tires(), Tires::Slick, "and again");
        game.begin(setup, CarKind::Coupe, false);
        assert_eq!(game.world.tires(), Tires::Street, "each car has its own");
        game.begin_same(setup, None, car);
        assert_eq!(game.world.tires(), Tires::Street, "as on the board");
    }

    #[test]
    fn a_match_that_the_server_ends_is_paid_once() {
        let earned = |setup: MatchSetup, change: fn(&mut Game)| {
            let (mut game, mut settings) = (Game::new(default(), default(), false), Settings::default());
            game.begin(setup, default(), false);
            game.line_up(0);
            change(&mut game);
            for _ in 0..2 {
                game.settle_up(&mut settings, 0);
            }
            settings.style_points
        };
        let race = MatchSetup { mode: Mode::Race, ..default() };
        assert_eq!(earned(race, |g| g.world.style = 240.0), 240, "still on the road");
        assert_eq!(earned(race, |g| (g.world.style, g.purse.paid) = (240.0, true)), 0, "paid at the line");
        assert_eq!(earned(race, |g| (g.world.style, g.helped) = (240.0, true)), 0, "driven by the bot");
        let highway = MatchSetup { road: Road::CutUp, ..race };
        assert_eq!(earned(highway, |g| g.world.style = 1000.0), 200, "a run without a crash");
        // Three holes of the nine: getting through the last one counts as getting to the end.
        let holes = MatchSetup { road: Road::PuttPalace, evening: protocol::Evening::Part, ..default() };
        let through = |g: &mut Game| {
            let end = g.holes().1;
            assert!(end < sim::putt::HOLES);
            let round = g.world.putt.as_mut().unwrap();
            (round.hole, round.done) = (end - 1, true);
        };
        assert_eq!(earned(holes, through), 150);
        assert_eq!(earned(holes, |_| {}), 0);
    }
}
