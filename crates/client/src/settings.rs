//! Player settings and match options. Shared by the menus, audio, input and
//! networking, so change the shape of these types with care.
//!
//! `Settings` is the only place these values live. It is saved to a small TOML
//! file in the user's config folder shortly after every change.

use std::{
    fs, io,
    path::{Path, PathBuf},
    thread::JoinHandle,
    time::Duration,
};

use bevy::{app::AppExit, prelude::*};
use identity::{boards::Shown, friends::Code};
use sim::{CarKind, Help};
use wheel::limiter::MAX_FORCE;

use crate::{
    lot::casino::table::Evening,
    Effects,
    audio::VoiceEffects,
    bests::Bests,
    binds::Binds,
    daily::Done,
    earned, emotes,
    input::Device,
    feats::{self, Beaten, Counts},
    people::Character,
    plate::Plate,
    shop::{self, Item, Looks, Make, Outfit, Wear},
};

/// Which screen is up. The world keeps rendering behind the menus.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen {
    #[default]
    MainMenu,
    /// Options for a solo round.
    Setup,
    /// Dressing the driver.
    Driver,
    /// Spending style points on looks.
    Shop,
    /// Multiplayer: create or join a room, then wait for players.
    Lobby,
    /// The leaderboards.
    Records,
    Settings,
    Playing,
}

/// How speeds and distances are written. The game itself always works in meters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Units {
    /// Miles per hour, yards and miles.
    #[default]
    Standard,
    Metric,
}

impl Units {
    /// As written in the settings file.
    fn key(self) -> &'static str {
        match self {
            Units::Standard => "standard",
            Units::Metric => "metric",
        }
    }

    /// What a speedometer shows, from meters per second.
    pub fn per(self, speed: f32) -> f32 {
        match self {
            Units::Standard => speed * 2.236_94,
            Units::Metric => speed * 3.6,
        }
    }

    /// From meters per second.
    pub fn speed(self, speed: f32) -> String {
        let unit = match self {
            Units::Standard => "mph",
            Units::Metric => "km/h",
        };
        format!("{:.0} {unit}", self.per(speed))
    }

    /// From meters.
    pub fn distance(self, meters: f32) -> String {
        match self {
            Units::Standard if meters > 914.4 => self.course(meters),
            Units::Standard => format!("{:.0} yd", meters * 1.093_61),
            Units::Metric => format!("{meters:.0} m"),
        }
    }

    /// How much lower a car is and the like, from meters.
    pub fn small(self, meters: f32) -> String {
        let (much, unit) = match self {
            Units::Standard => (meters * 39.37, "inches"),
            Units::Metric => (meters * 100.0, "cm"),
        };
        let text = format!("{much:.1}");
        format!("{} {unit}", text.trim_end_matches(".0"))
    }

    /// How long a course is, from meters.
    pub fn course(self, meters: f32) -> String {
        match self {
            Units::Standard => format!("{:.1} miles", meters / 1609.34),
            Units::Metric => format!("{:.1} km", meters / 1000.0),
        }
    }

    /// How far ahead of here something is, or how far behind.
    pub fn gap(self, meters: f32) -> String {
        let far = meters.abs();
        let way = if meters < 0.0 { "behind" } else { "ahead" };
        if far < 15.0 {
            return "beside".into();
        }
        match self {
            Units::Standard if far < 400.0 => format!("{:.0} ft {way}", (far * 3.2808 / 50.0).round() * 50.0),
            Units::Metric if far < 995.0 => format!("{:.0} m {way}", (far / 10.0).round() * 10.0),
            _ => format!("{} {way}", self.course(far)),
        }
    }
}

/// Where the camera sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Chase,
    /// Further back and higher up.
    Far,
    /// In the driver's seat, with the steering wheel and the driver's arms.
    Cockpit,
    /// Close to the windscreen, just over the dashboard.
    Dash,
    /// On the nose of the car.
    Hood,
}

impl View {
    pub const ALL: [View; 5] = [View::Chase, View::Far, View::Cockpit, View::Dash, View::Hood];

    pub fn name(self) -> &'static str {
        match self {
            View::Chase => "Behind the car",
            View::Far => "Further back",
            View::Cockpit => "Cockpit",
            View::Dash => "Dashboard",
            View::Hood => "Hood",
        }
    }

    /// As written in the settings file.
    fn key(self) -> &'static str {
        match self {
            View::Chase => "chase",
            View::Far => "far",
            View::Cockpit => "cockpit",
            View::Dash => "dash",
            View::Hood => "hood",
        }
    }

    pub fn step(self, by: i32) -> Self {
        let at = Self::ALL.iter().position(|v| *v == self).unwrap_or(0) as i32;
        Self::ALL[(at + by).rem_euclid(Self::ALL.len() as i32) as usize]
    }

    /// Fixed to the car instead of following it.
    pub fn on_board(self) -> bool {
        !matches!(self, View::Chase | View::Far)
    }
}

/// What was wrong with the settings file at the start. The main page says it.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// Not all of it could be read. The old file goes by this name now, next to the new one.
    Kept(String),
    /// Points or something else that is earned was changed in the file, and is back to what it was. The changed file goes by
    /// this name now.
    Changed(String),
    /// It couldn't be read, or was damaged and couldn't be kept under another name. It stays as it is, and nothing is saved
    /// this time.
    Locked,
}

#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Settings {
    /// The player has said who they are, which the game asks when it first opens.
    pub introduced: bool,
    pub player_name: String,
    pub car: sim::CarKind,
    /// Special cars that the player has won.
    pub unlocked: Vec<CarKind>,
    /// Earned by finishing rounds, to spend on looks.
    pub style_points: u32,
    /// How many of them lie on a table in the casino, which the shop can't have. Never saved.
    pub on_table: u32,
    /// And how many DJ Mulligan is offered while he hasn't said yes. Never saved either.
    pub tipping: u32,
    /// How it goes in the casino, and whether there are cards in it at all.
    pub evening: Evening,
    pub cards: bool,
    /// The day of the last odd job at the mall that was paid. See `lot::jobs`.
    pub odd_job: u32,
    /// Keys of what has been bought, also of things this version doesn't know.
    pub bought: Vec<String>,
    /// What is where on the wheel of emotes.
    pub emotes: [emotes::Choice; emotes::PLACES],
    /// What is on every car and on the ball. Ask `outfit_in` what shows in one of them.
    pub looks: Looks,
    pub driver: Character,
    /// Holes in one so far.
    pub aces: u32,
    /// Points of the best run of Cut Up.
    pub cut_up_best: u32,
    /// How far they are with what is earned: see `feats`.
    pub counts: Counts,
    /// The best of their rounds on every course.
    pub bests: Bests,
    /// What they did of today's drive, which has a best of its own.
    pub daily: Done,
    /// Real players who finished behind them.
    pub beaten: Beaten,
    /// Keys of what was earned and not looked at in the shop yet.
    pub fresh: Vec<String>,
    /// How the last player looked who was beaten in a match.
    pub rival: Option<Character>,
    /// Key of what is only tried on for one round. Never saved.
    pub trial: Option<&'static str>,
    /// Never saved either.
    pub trouble: Option<Trouble>,
    pub plate: Plate,
    /// Captions with what people say.
    pub drivers_talk: bool,
    /// Friends don't see that this player is here.
    pub hidden: bool,
    /// Small notices in the menus about friends.
    pub friend_notices: bool,
    pub commentator: bool,
    /// 0..1 each. `master` multiplies the others.
    pub master: f32,
    pub music: f32,
    pub engine: f32,
    pub sfx: f32,
    /// Id of the device that plays the game. Empty is the system's choice.
    pub speakers: String,
    /// Hear the others, and talk to them.
    pub voice: bool,
    /// Without having to hold a button.
    pub open_mic: bool,
    /// An open microphone sends nothing below this level, 0..1.
    pub noise_gate: f32,
    /// Id of the device, empty for the system's choice, or `voice::NO_MIC`.
    pub microphone: String,
    pub mic_volume: f32,
    /// How loud the others are.
    pub voice_volume: f32,
    /// What voices sound like from afar, in a tunnel and so on.
    pub voice_effects: VoiceEffects,
    /// Cars full of speakers can be heard and felt.
    pub big_bass: bool,
    pub effects: Effects,
    /// Added to the camera's field of view, in degrees.
    pub fov_offset: f32,
    pub units: Units,
    pub fullscreen: bool,
    pub vsync: bool,
    /// Shorter and coarser shadows and a slower mirror, for slow computers.
    pub lighter: bool,
    /// Pictures don't wait in line, which takes a computer with time to spare.
    pub quick: bool,
    /// The stick of a gamepad that doesn't steer moves the rider of a bike, and not the view.
    pub rider_stick: bool,
    /// How many pictures a second there are, in the corner.
    pub fps: bool,
    /// In golf, the start of the way the ball would take.
    pub aim_line: bool,
    /// Fraction of full motor strength. The wheel crate still enforces its limit.
    pub wheel_strength: f32,
    /// How hard a real wheel goes back to straight by itself, at any speed. 0 leaves it to the tires.
    pub wheel_centering: f32,
    /// How far the real wheel turns for full steering, in degrees.
    pub wheel_range: f32,
    pub swap_pedals: bool,
    /// Which key or button does what.
    pub binds: Binds,
    /// How strongly a gamepad shakes, 0..1.
    pub vibration: f32,
    /// How fast the view turns with a stick or the mouse, 1 is the usual.
    pub look_speed: f32,
    pub view: View,
    /// The driver changes gear.
    pub manual: bool,
    /// How much the game helps to steer and to hold a slide.
    pub handling: Help,
    /// Address of the multiplayer server, e.g. `ws://127.0.0.1:8080/play`.
    pub server: String,
    /// The last round set up for playing solo.
    pub solo: MatchSetup,
    /// Who else is in it when Getaway is played alone.
    pub rivals: protocol::Bots,
    /// What was played last, alone or with others. The latest is first.
    pub recent: Vec<MatchSetup>,
    /// Those of whom the player wants to hear and read nothing, in any lobby.
    pub muted: Vec<Code>,
    /// Solo rounds have the traffic of the week, which everybody meets, so they count for the
    /// leaderboards. If not, they have traffic of their own.
    pub weekly: bool,
    /// Rounds repeat the traffic of the one before.
    pub same_traffic: bool,
    /// On the leaderboards.
    pub shown: Shown,
    /// Look for a newer version of the game.
    pub updates: bool,
    /// The version that the player didn't want yet when asked.
    pub not_now: String,
    /// Lines of the file that this version doesn't know. A newer one was here before, and finds them again.
    pub later: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            introduced: false,
            player_name: "Player".into(),
            car: sim::CarKind::Coupe,
            unlocked: Vec::new(),
            style_points: 0,
            on_table: 0,
            tipping: 0,
            evening: Evening::default(),
            odd_job: 0,
            cards: true,
            bought: Vec::new(),
            emotes: emotes::USUAL,
            looks: Looks::default(),
            driver: Character::default(),
            aces: 0,
            cut_up_best: 0,
            counts: default(),
            bests: default(),
            daily: default(),
            beaten: default(),
            fresh: Vec::new(),
            rival: None,
            trial: None,
            trouble: None,
            plate: Plate::default(),
            drivers_talk: true,
            hidden: false,
            friend_notices: true,
            commentator: true,
            master: 0.8,
            music: 0.6,
            engine: 0.7,
            sfx: 0.9,
            speakers: String::new(),
            voice: false,
            open_mic: false,
            noise_gate: 0.35,
            microphone: String::new(),
            mic_volume: 1.0,
            voice_volume: 0.9,
            voice_effects: VoiceEffects::default(),
            big_bass: true,
            effects: Effects::Full,
            fov_offset: 0.0,
            units: Units::Standard,
            fullscreen: false,
            vsync: true,
            lighter: false,
            quick: false,
            rider_stick: true,
            fps: false,
            aim_line: true,
            wheel_strength: 0.5,
            wheel_centering: 0.4,
            wheel_range: 180.0,
            vibration: 0.8,
            look_speed: 1.0,
            swap_pedals: false,
            binds: Binds::default(),
            view: View::Chase,
            manual: false,
            handling: Help::Normal,
            server: String::new(),
            solo: MatchSetup::default(),
            rivals: protocol::Bots { count: 3, skill: protocol::Skill::Normal },
            recent: Vec::new(),
            muted: Vec::new(),
            weekly: true,
            same_traffic: false,
            shown: Shown::Name,
            updates: true,
            not_now: String::new(),
            later: Vec::new(),
        }
    }
}

/// How this is written in the settings file.
const SHOWN: [(Shown, &str); 3] = [(Shown::Name, "name"), (Shown::Hidden, "hidden"), (Shown::Off, "off")];

/// Some microphones are very quiet.
pub const MIC_VOLUME: f32 = 4.0;
pub const FOV_OFFSET: (f32, f32) = (-10.0, 25.0);
pub const LOOK_SPEED: (f32, f32) = (0.25, 3.0);
pub const WHEEL_RANGE: (f32, f32) = (45.0, 450.0);
/// The default when the steering went by the speed of the car.
const OLD_WHEEL_RANGE: f32 = 110.0;
/// Whoever was muted before them is heard again.
pub const MOST_MUTED: usize = 200;
pub const NAME_LENGTH: usize = 16;
pub const SERVER_LENGTH: usize = 80;
/// A default that every old settings file has, without anybody having chosen it.
const OLD_SERVER: &str = "ws://127.0.0.1:8080/play";

/// Everything needed to build the same course on every machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchSetup {
    pub mode: sim::Mode,
    pub road: sim::Road,
    pub seed: u64,
    /// Index into `SPACINGS`.
    pub density: usize,
    pub harm: sim::Harm,
    pub weather: sim::Forecast,
    /// Whether the cars of players push each other. Means nothing alone.
    pub contact: bool,
    /// Whether players hit each other's balls in golf. Means nothing alone either.
    pub balls: bool,
    /// Whether everybody is in a golf cart, which is for mini golf only.
    pub carts: bool,
    /// A whole Party Night, or one event of it.
    pub evening: protocol::Evening,
    /// The rule that makes such an event sillier. Only the server says so.
    pub silly: Option<protocol::Silly>,
    /// Getaway: a race for one, with all the others after them. `mode` is that of a race.
    pub chase: bool,
    /// Cut Up and a Getaway there: the scenery of the first lap, see `highway::SCENERIES`.
    pub begins: u8,
    /// Whether golf shows where the ball would go, for those who want that. Means nothing alone.
    pub aim_line: bool,
}

impl MatchSetup {
    /// Like a round on the leaderboards, with its traffic.
    pub fn of(s: &sim::Setup) -> Self {
        let weather = match s.weather {
            sim::Weather::Clear => sim::Forecast::Clear,
            sim::Weather::Rain => sim::Forecast::Rain,
            // Never on the leaderboards.
            sim::Weather::Ice => sim::Forecast::Clear,
        };
        Self { mode: s.mode, road: s.road, seed: s.seed, density: s.density.into(), harm: s.harm, weather, contact: false, carts: false, ..default() }
    }

    /// How many may play it together.
    pub fn seats(&self) -> u8 {
        crate::net::to_wire(self).seats()
    }

    /// Party Night: five events, of which nobody knows yet what they are.
    pub fn is_party(&self) -> bool {
        self.evening == protocol::Evening::Whole
    }

    pub fn is_putt(&self) -> bool {
        self.road == sim::Road::PuttPalace
    }

    pub fn is_cut_up(&self) -> bool {
        self.road == sim::Road::CutUp && !self.chase
    }

    /// On that road, for its points or for a chase.
    pub fn is_on_highway(&self) -> bool {
        self.road == sim::Road::CutUp
    }

    pub fn is_getaway(&self) -> bool {
        self.chase
    }

    /// Four rounds down a hill, without engines.
    pub fn is_downhill(&self) -> bool {
        self.road == sim::Road::Downhill
    }

    /// A parking lot to drive around and to talk, with nothing to win.
    pub fn is_meet(&self) -> bool {
        self.road.is_meet()
    }

    /// Has rules of its own, which mean nothing anywhere else.
    pub fn is_apart(&self) -> bool {
        self.is_cut_up() || self.chase || self.is_downhill() || self.is_meet()
    }

    /// As the menus know it, where Cut Up is a road for races.
    pub fn kind(&self) -> protocol::Mode {
        if self.chase { protocol::Mode::Getaway } else { self.mode.into() }
    }

    /// Without what makes no sense where it is played.
    pub fn tidy(self) -> Self {
        if self.is_apart() || self.is_party() { crate::net::from_wire(&crate::net::to_wire(&self).tidy()) } else { self }
    }

    /// For the settings file: everything but the traffic, which is another one each time.
    fn to_text(self) -> String {
        let race = self.mode_key();
        let bits = [self.contact, self.balls, self.carts].map(u8::from);
        let all = [self.road.index(), self.density as u8, self.harm.index(), self.weather.index(), bits[0], bits[1], bits[2]];
        let text = all.iter().fold(race.into(), |text, n| format!("{text}-{n}"));
        // Only if it says something, so that files from before read the same.
        match self.aim_line {
            false => format!("{text}-{}-0", self.begins),
            true if self.begins > 0 => format!("{text}-{}", self.begins),
            true => text,
        }
    }

    fn mode_key(&self) -> &'static str {
        match self.mode {
            _ if self.is_party() => "party",
            _ if self.chase => "getaway",
            sim::Mode::Race => "race",
            sim::Mode::Golf => "golf",
        }
    }

    fn from_text(text: &str) -> Option<Self> {
        let (mode, rest) = text.split_once('-')?;
        let evening = if mode == "party" { protocol::Evening::Whole } else { default() };
        let mode = match mode {
            "race" => protocol::Mode::Race,
            "golf" | "party" => protocol::Mode::Golf,
            "getaway" => protocol::Mode::Getaway,
            _ => return None,
        };
        let numbers: Vec<u8> = rest.split('-').map(|n| n.parse().ok()).collect::<Option<_>>()?;
        let &[road, density, damage, weather, contact, balls, carts] = numbers.first_chunk::<7>()?;
        // Where the highway begins came later, and then the aiming line. They are left out where they say nothing.
        let (begins, aim_line) = match numbers[7..] {
            [] => (0, 1),
            [begins] => (begins, 1),
            [begins, line] => (begins, line),
            _ => return None,
        };
        let on = |n: u8| n != 0;
        let setup = protocol::Setup { mode, road, seed: 1, density, damage, weather, contact: on(contact), balls: on(balls), carts: on(carts), evening, silly: None, begins, aim_line: on(aim_line) };
        setup.is_valid().then(|| crate::net::from_wire(&setup))
    }

    /// What somebody who has chosen this car drives here. The choice itself stays as it is.
    pub fn car(&self, chosen: CarKind) -> CarKind {
        if self.is_putt() && self.carts { CarKind::GolfCart } else { self.road.only().unwrap_or(chosen) }
    }
}

impl Default for MatchSetup {
    fn default() -> Self {
        Self { mode: sim::Mode::Golf, road: sim::Road::LongDrive, seed: 1, density: 1, harm: sim::Harm::Normal, weather: default(), contact: false, balls: true, carts: true, evening: default(), silly: None, chase: false, begins: 0, aim_line: true }
    }
}

/// `net::Player::color` is an index into this list.
pub const PLAYER_COLORS: [(&str, u32); protocol::COLORS as usize] =
    [("pink", 0xFF1E8C), ("yellow", 0xFFC928), ("turquoise", 0x22D3C5), ("white", 0xFFF6E4), ("violet", 0x8A5CFF), ("green", 0x5FD35A)];

/// How a car is written in the settings file. Never change these.
pub fn car_key(car: CarKind) -> &'static str {
    match car {
        CarKind::Coupe => "coupe",
        CarKind::Muscle => "muscle",
        CarKind::Pickup => "pickup",
        CarKind::GolfCart => "golf_cart",
        CarKind::IceCream => "ice_cream",
        CarKind::Bus => "bus",
        CarKind::Police => "police",
        CarKind::Taxi => "taxi",
        CarKind::Dogleg => "dogleg",
        CarKind::Woodie => "woodie",
        CarKind::Albatross => "albatross",
        CarKind::Bogetta => "bogetta",
        CarKind::ShotCaller => "shot_caller",
        CarKind::Scooter => "scooter",
        CarKind::Cruiser => "cruiser",
        CarKind::Rocket => "rocket",
        CarKind::DirtBike => "dirt_bike",
        // These can't be picked, only driven.
        CarKind::Sedan => "sedan",
        CarKind::Van => "van",
        CarKind::Truck => "truck",
    }
}

/// Paint of one color that is for sale.
fn is_plain(item: &Item) -> bool {
    matches!(item.make, Make::Paint(_)) && item.price > 0
}

impl Settings {
    /// Whether this car can be picked: most always can, special ones have to be won.
    /// Down the hill with nobody else: one run in their own car, for the leaderboards.
    pub fn against_clock(&self) -> bool {
        self.solo.is_downhill() && self.rivals.count == 0
    }

    pub fn owns(&self, car: CarKind) -> bool {
        CarKind::GARAGE.contains(&car) && (!car.spec().special || self.unlocked.contains(&car))
    }

    /// Returns false if they had it already.
    pub fn unlock(&mut self, car: CarKind) -> bool {
        let new = car.spec().special && !self.owns(car);
        if new {
            self.unlocked.push(car);
        }
        new
    }

    /// Style points that don't lie on a table.
    pub fn spendable(&self) -> u32 {
        self.style_points.saturating_sub(self.on_table).saturating_sub(self.tipping)
    }

    /// Pays for a car with style points. Returns false, and takes nothing, if they can't.
    pub fn pay_for(&mut self, car: CarKind) -> bool {
        let Some(price) = shop::price(car).filter(|p| *p <= self.spendable() && !self.owns(car)) else { return false };
        self.style_points -= price;
        self.unlock(car)
    }

    /// Whether something from the shop is theirs.
    pub fn has(&self, item: &Item) -> bool {
        let bought = |item: &Item| self.bought.iter().any(|b| b == item.key);
        // Any plain paint that is for sale can be mixed on the wheel.
        bought(item) || is_plain(item) && bought(shop::wheel())
    }

    /// What they would pay for it now. What they have paid for plain paints comes off the price of the wheel.
    pub fn price(&self, item: &Item) -> u32 {
        if !matches!(item.make, Make::Own) {
            return item.price;
        }
        item.price.saturating_sub(shop::ITEMS.iter().filter(|i| is_plain(i) && self.has(i)).map(|i| i.price).sum())
    }

    /// The car that has to be won before this can be bought.
    pub fn waits_for(&self, item: &Item) -> Option<CarKind> {
        item.after().filter(|car| !self.has(item) && !self.owns(*car))
    }

    /// Returns false, and takes nothing, if they have it already, can't pay for it or have to earn it.
    pub fn buy(&mut self, item: &Item) -> bool {
        let price = self.price(item);
        if self.has(item) || item.price == 0 || self.spendable() < price || self.waits_for(item).is_some() {
            return false;
        }
        self.style_points -= price;
        self.bought.push(item.key.into());
        true
    }

    /// What shows in this car: what was put on it, and what the player takes along into every one.
    pub fn outfit_in(&self, car: CarKind) -> Outfit {
        Outfit { driver: self.driver, wear: self.looks.of(car) }
    }

    /// The same for the car they have chosen.
    pub fn outfit(&self) -> Outfit {
        self.outfit_in(self.car)
    }

    /// With what is being tried on: what the world shows, and nobody else sees. A round may lend them another car than
    /// their own, so this goes by `World::own_kind`.
    pub fn worn(&self, car: CarKind) -> Outfit {
        let mut outfit = self.outfit_in(car);
        if let Some(item) = self.trial.and_then(shop::find) {
            outfit.put_on(item);
        }
        outfit
    }

    /// The car after this one among those they own, or the one before it.
    pub fn next_car(&self, by: i32) -> Option<CarKind> {
        let count = CarKind::GARAGE.len() as i32;
        let at = CarKind::GARAGE.iter().position(|c| *c == self.car).unwrap_or(0) as i32;
        (1..count).map(|i| CarKind::GARAGE[(at + by * i).rem_euclid(count) as usize]).find(|c| self.owns(*c))
    }

    /// The car for a round alone: a bike from the shop while that is being tried.
    pub fn drives(&self) -> CarKind {
        self.trial.and_then(|key| shop::BIKES.into_iter().find(|b| car_key(*b) == key)).unwrap_or(self.car)
    }

    /// Dresses the driver, the ball and the car they have chosen.
    pub fn set_outfit(&mut self, outfit: Outfit) {
        self.driver = outfit.driver;
        self.looks.put(self.car, outfit.wear);
    }

    /// Forces every value into its allowed range.
    pub fn clamp(&mut self) {
        let d = Self::default();
        let fix = |v: &mut f32, (low, high): (f32, f32), default: f32| {
            *v = if v.is_finite() { v.clamp(low, high) } else { default };
        };
        fix(&mut self.master, (0.0, 1.0), d.master);
        fix(&mut self.music, (0.0, 1.0), d.music);
        fix(&mut self.engine, (0.0, 1.0), d.engine);
        fix(&mut self.sfx, (0.0, 1.0), d.sfx);
        fix(&mut self.noise_gate, (0.0, 1.0), d.noise_gate);
        fix(&mut self.mic_volume, (0.0, MIC_VOLUME), d.mic_volume);
        fix(&mut self.voice_volume, (0.0, 1.0), d.voice_volume);
        fix(&mut self.fov_offset, FOV_OFFSET, d.fov_offset);
        fix(&mut self.wheel_strength, (0.0, MAX_FORCE), d.wheel_strength);
        fix(&mut self.wheel_centering, (0.0, 1.0), d.wheel_centering);
        fix(&mut self.wheel_range, WHEEL_RANGE, d.wheel_range);
        fix(&mut self.vibration, (0.0, 1.0), d.vibration);
        fix(&mut self.look_speed, LOOK_SPEED, d.look_speed);
        let tidy = |text: &mut String, length: usize, default: String| {
            let clean: String = text.chars().filter(|c| !c.is_control()).collect();
            *text = clean.trim().chars().take(length).collect::<String>().trim_end().into();
            if text.is_empty() {
                *text = default;
            }
        };
        if !self.owns(self.car) {
            self.car = d.car;
        }
        for car in CarKind::GARAGE {
            let mut outfit = self.outfit_in(car);
            outfit.only(|item| self.has(item));
            self.driver = outfit.driver;
            self.looks.put(car, outfit.wear);
        }
        tidy(&mut self.player_name, NAME_LENGTH, d.player_name);
        tidy(&mut self.server, SERVER_LENGTH, d.server);
    }

    /// With the seal on what was earned at the top.
    fn to_text(&self) -> String {
        let text = self.to_lines();
        format!("# Zoomer settings. Delete this file to start over.\n{}{text}", earned::seal(&text))
    }

    fn to_lines(&self) -> String {
        let quote = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        // One line for each car that has something on. `wearing` is what shows in the chosen one, which is all that versions
        // before 0.3.0 know.
        let looks: String = self.looks.cars().map(|(car, wear)| format!("wearing_{} = \"{}\"\n", car_key(car), wear.to_text())).collect();
        let later: String = self.later.iter().map(|l| format!("{l}\n")).collect();
        format!(
            "introduced = {}\nplayer_name = {}\nplate = {}\nserver_address = {}\ncar = \"{}\"\nunlocked = \"{}\"\nstyle_points = {}\ncasino = {}\ncasino_evening = \"{}\"\nodd_job = {}\n\
             bought = \"{}\"\nwearing = \"{}\"\n{looks}emotes = \"{}\"\nearning = \"{}\"\nbests = \"{}\"\ndaily = \"{}\"\nbeaten = \"{}\"\nunseen = \"{}\"\nholes_in_one = {}\ncut_up_best = {}\nrival = \"{}\"\n\
             master = {:.3}\nmusic = {:.3}\nengine = {:.3}\nsfx = {:.3}\n\
             speakers = {}\nvoice = {}\nopen_mic = {}\nnoise_gate = {:.3}\nmicrophone = {}\n\
             mic_volume = {:.3}\nvoice_volume = {:.3}\nvoice_effects = \"{}\"\nbig_bass = {}\n\
             effects = \"{}\"\nfov_offset = {:.1}\nunits = \"{}\"\nfullscreen = {}\nvsync = {}\nlighter_picture = {}\nquick_response = {}\nstick_moves_rider = {}\nshow_fps = {}\naiming_line = {}\n\
             wheel_strength = {:.3}\nwheel_centering = {:.3}\nwheel_range = {:.1}\nswap_pedals = {}\nvibration = {:.3}\nlook_speed = {:.3}\n\
             view = \"{}\"\nmanual = {}\nhandling = \"{}\"\n\
             driver = \"{}\"\ndrivers_talk = {}\nappear_offline = {}\nfriend_notices = {}\ncommentator = {}\n\
             solo_mode = \"{}\"\nsolo_course = {}\nsolo_traffic = {}\nsolo_damage = {}\nsolo_weather = {}\nsolo_seed = {}\nsolo_golf_carts = {}\nsolo_begins = {}\nsolo_rivals = {}\nsolo_skill = \"{}\"\nplayed_last = \"{}\"\nmuted = \"{}\"\nweekly_traffic = {}\nsame_traffic = {}\nleaderboards = \"{}\"\nlook_for_updates = {}\nupdate_not_now = {}\n\
             keys_keyboard = \"{}\"\nkeys_gamepad = \"{}\"\nkeys_wheel = \"{}\"\n{later}",
            self.introduced,
            quote(&self.player_name),
            quote(&self.plate.text()),
            quote(&self.server),
            car_key(self.car),
            self.unlocked.iter().map(|c| car_key(*c)).collect::<Vec<_>>().join(" "),
            self.style_points,
            self.cards,
            self.evening.to_text(),
            self.odd_job,
            self.bought.join(" "),
            self.outfit().wear.to_text(),
            emotes::to_text(&self.emotes),
            self.counts.to_text(),
            self.bests.to_text(),
            self.daily.to_text(),
            self.beaten.to_text(),
            self.fresh.join(" "),
            self.aces,
            self.cut_up_best,
            self.rival.map(Character::to_text).unwrap_or_default(),
            self.master,
            self.music,
            self.engine,
            self.sfx,
            quote(&self.speakers),
            self.voice,
            self.open_mic,
            self.noise_gate,
            quote(&self.microphone),
            self.mic_volume,
            self.voice_volume,
            self.voice_effects.name().to_lowercase(),
            self.big_bass,
            self.effects.name(),
            self.fov_offset,
            self.units.key(),
            self.fullscreen,
            self.vsync,
            self.lighter,
            self.quick,
            self.rider_stick,
            self.fps,
            self.aim_line,
            self.wheel_strength,
            self.wheel_centering,
            self.wheel_range,
            self.swap_pedals,
            self.vibration,
            self.look_speed,
            self.view.key(),
            self.manual,
            help_key(self.handling),
            self.driver.to_text(),
            self.drivers_talk,
            self.hidden,
            self.friend_notices,
            self.commentator,
            self.solo.mode_key(),
            self.solo.road.index(),
            self.solo.density,
            self.solo.harm.index(),
            self.solo.weather.index(),
            self.solo.seed,
            self.solo.carts,
            self.solo.begins,
            self.rivals.count,
            self.rivals.skill.name(),
            self.recent.iter().map(|s| s.to_text()).collect::<Vec<_>>().join(" "),
            self.muted.iter().map(Code::to_string).collect::<Vec<_>>().join(" "),
            self.weekly,
            self.same_traffic,
            SHOWN[self.shown as usize].1,
            self.updates,
            quote(&self.not_now),
            self.binds.to_text(Device::Keyboard),
            self.binds.to_text(Device::Gamepad),
            self.binds.to_text(Device::Wheel),
        )
    }

    /// Reads one line at a time, so a damaged line only loses its own value.
    /// Unknown names are ignored and missing ones keep their defaults.
    fn from_text(text: &str) -> Self {
        fn set<T>(field: &mut T, value: Option<T>) {
            if let Some(v) = value {
                *field = v;
            }
        }
        let mut s = Self::default();
        // The file is from before the cars were made anew.
        let mut before_handling = true;
        // What was on, and on which car. A file from before each had its own says it once for all of them.
        let (mut wearing, mut each, mut had_each) = (Wear::default(), Vec::new(), false);
        // It was last played on a course that this version does not have.
        let mut course_is_gone = false;
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            let plain = value.split('#').next().unwrap_or("").trim();
            let number = plain.parse::<f32>().ok().filter(|v| v.is_finite());
            let switch = plain.parse::<bool>().ok();
            match name.trim() {
                "introduced" => set(&mut s.introduced, switch),
                "player_name" => set(&mut s.player_name, unquote(value)),
                "plate" => set(&mut s.plate, unquote(value).map(|v| Plate::new(&v))),
                "server_address" => set(&mut s.server, unquote(value)),
                "server" => {
                    set(&mut s.server, unquote(value).filter(|v| v.trim() != OLD_SERVER));
                }
                "car" => set(
                    &mut s.car,
                    unquote(value).and_then(|v| CarKind::GARAGE.into_iter().find(|c| car_key(*c) == v)),
                ),
                "unlocked" => {
                    for key in unquote(value).unwrap_or_default().split_whitespace() {
                        if let Some(car) = CarKind::GARAGE.into_iter().find(|c| car_key(*c) == key) {
                            s.unlock(car);
                        }
                    }
                }
                "style_points" => set(&mut s.style_points, plain.parse().ok()),
                "casino" => set(&mut s.cards, plain.parse().ok()),
                "odd_job" => set(&mut s.odd_job, plain.parse().ok()),
                "casino_evening" => set(&mut s.evening, unquote(value).map(|v| Evening::from_text(&v))),
                "bought" => set(&mut s.bought, unquote(value).map(|v| shop::read_bought(&v))),
                "wearing" => set(&mut wearing, unquote(value).map(|v| Wear::from_text(&v))),
                "driver" => set(&mut s.driver, unquote(value).map(|v| Character::from_text(&v))),
                "earning" => set(&mut s.counts, unquote(value).map(|v| Counts::from_text(&v))),
                "bests" => set(&mut s.bests, unquote(value).map(|v| Bests::from_text(&v))),
                "daily" => set(&mut s.daily, unquote(value).map(|v| Done::from_text(&v))),
                "beaten" => set(&mut s.beaten, unquote(value).map(|v| Beaten::from_text(&v))),
                "emotes" => set(&mut s.emotes, unquote(value).map(|v| emotes::from_text(&v))),
                "unseen" => set(&mut s.fresh, unquote(value).map(|v| shop::read_bought(&v))),
                "played_last" => {
                    let all = unquote(value).unwrap_or_default();
                    s.recent = all.split_whitespace().filter_map(MatchSetup::from_text).take(crate::menu::events::KEPT).collect();
                }
                "muted" => {
                    let all = unquote(value).unwrap_or_default();
                    s.muted = all.split_whitespace().filter_map(Code::read).take(MOST_MUTED).collect();
                }
                "holes_in_one" => set(&mut s.aces, plain.parse().ok()),
                "cut_up_best" => set(&mut s.cut_up_best, plain.parse().ok()),
                "rival" => {
                    s.rival = unquote(value).filter(|v| !v.trim().is_empty()).map(|v| Character::from_text(&v));
                }
                "drivers_talk" => set(&mut s.drivers_talk, switch),
                "appear_offline" => set(&mut s.hidden, switch),
                "friend_notices" => set(&mut s.friend_notices, switch),
                "commentator" => set(&mut s.commentator, switch),
                "master" => set(&mut s.master, number),
                "music" => set(&mut s.music, number),
                "engine" => set(&mut s.engine, number),
                "sfx" => set(&mut s.sfx, number),
                "speakers" => set(&mut s.speakers, unquote(value)),
                "voice" => set(&mut s.voice, switch),
                "open_mic" => set(&mut s.open_mic, switch),
                "noise_gate" => set(&mut s.noise_gate, number),
                "microphone" => set(&mut s.microphone, unquote(value)),
                "mic_volume" => set(&mut s.mic_volume, number),
                "voice_volume" => set(&mut s.voice_volume, number),
                "voice_effects" => set(
                    &mut s.voice_effects,
                    unquote(value).and_then(|v| VoiceEffects::ALL.into_iter().find(|e| e.name().to_lowercase() == v)),
                ),
                "effects" => set(
                    &mut s.effects,
                    unquote(value).and_then(|v| {
                        [Effects::Full, Effects::Reduced, Effects::Off]
                            .into_iter()
                            .find(|e| e.name() == v)
                    }),
                ),
                "fov_offset" => set(&mut s.fov_offset, number),
                "units" => set(
                    &mut s.units,
                    unquote(value).and_then(|v| {
                        [Units::Standard, Units::Metric].into_iter().find(|u| u.key() == v)
                    }),
                ),
                "fullscreen" => set(&mut s.fullscreen, switch),
                "vsync" => set(&mut s.vsync, switch),
                "lighter_picture" => set(&mut s.lighter, switch),
                "quick_response" => set(&mut s.quick, switch),
                "stick_moves_rider" => set(&mut s.rider_stick, switch),
                "show_fps" => set(&mut s.fps, switch),
                "aiming_line" => set(&mut s.aim_line, switch),
                "wheel_strength" => set(&mut s.wheel_strength, number),
                "wheel_centering" => set(&mut s.wheel_centering, number),
                "wheel_range" => set(&mut s.wheel_range, number),
                "vibration" => set(&mut s.vibration, number),
                "look_speed" => set(&mut s.look_speed, number),
                "swap_pedals" => set(&mut s.swap_pedals, switch),
                "big_bass" => set(&mut s.big_bass, switch),
                "view" => set(
                    &mut s.view,
                    unquote(value).and_then(|v| View::ALL.into_iter().find(|w| w.key() == v)),
                ),
                "manual" => set(&mut s.manual, switch),
                "handling" => {
                    set(&mut s.handling, unquote(value).and_then(|v| Help::ALL.into_iter().find(|h| help_key(*h) == v)));
                    before_handling = false;
                }
                // What it was before there were three to choose from.
                "steering_help" => set(&mut s.handling, switch.map(|on| if on { Help::Normal } else { Help::Sim })),
                "solo_mode" => {
                    let mode = unquote(value).and_then(|v| match v.as_str() {
                        "race" => Some((sim::Mode::Race, false)),
                        "getaway" => Some((sim::Mode::Race, true)),
                        "golf" => Some((sim::Mode::Golf, false)),
                        _ => None,
                    });
                    if let Some(mode) = mode {
                        (s.solo.mode, s.solo.chase) = mode;
                    }
                }
                "solo_course" => {
                    let road = plain.parse().ok();
                    course_is_gone = road.is_some_and(|r| !sim::Road::is_known(r));
                    set(&mut s.solo.road, road.map(sim::Road::from_index));
                }
                "solo_traffic" => set(
                    &mut s.solo.density,
                    plain.parse().ok().filter(|d| *d < crate::SPACINGS.len()),
                ),
                "solo_damage" => set(&mut s.solo.harm, plain.parse().ok().map(sim::Harm::from_index)),
                "solo_weather" => set(&mut s.solo.weather, plain.parse().ok().map(sim::Forecast::from_index)),
                "solo_golf_carts" => set(&mut s.solo.carts, switch),
                "solo_begins" => set(&mut s.solo.begins, plain.parse().ok().filter(|b| *b < protocol::SCENERIES)),
                "solo_rivals" => set(&mut s.rivals.count, plain.parse().ok().filter(|n| (0..=protocol::MAX_BOTS).contains(n))),
                "solo_skill" => set(&mut s.rivals.skill, protocol::Skill::ALL.into_iter().find(|s| unquote(value).as_deref() == Some(s.name()))),
                "solo_seed" => set(&mut s.solo.seed, plain.parse().ok()),
                "weekly_traffic" => set(&mut s.weekly, switch),
                "leaderboards" => {
                    set(&mut s.shown, unquote(value).and_then(|v| Some(SHOWN.iter().find(|s| s.1 == v)?.0)));
                }
                "look_for_updates" => set(&mut s.updates, switch),
                "update_not_now" => set(&mut s.not_now, unquote(value)),
                "same_traffic" => set(&mut s.same_traffic, switch),
                "keys_keyboard" => s.binds.read(Device::Keyboard, &unquote(value).unwrap_or_default()),
                "keys_gamepad" => s.binds.read(Device::Gamepad, &unquote(value).unwrap_or_default()),
                "keys_wheel" => s.binds.read(Device::Wheel, &unquote(value).unwrap_or_default()),
                name if let Some(car) = name.strip_prefix("wearing_").and_then(|key| CarKind::GARAGE.into_iter().find(|c| car_key(*c) == key)) => {
                    had_each = true;
                    each.extend(unquote(value).map(|v| (car, Wear::from_text(&v))));
                }
                earned::SEAL => {}
                name if s.later.len() < 100 && shop::is_key(name) && !value.contains(char::is_control) => s.later.push(format!("{name} = {value}")),
                _ => {}
            }
        }
        // Cars of a newer version count too. If no car has a line of its own, there is nothing on any of them, or the file is
        // from before that, and then every car they have keeps what they saw on it.
        if !had_each && !s.later.iter().any(|l| l.starts_with("wearing_")) {
            each = CarKind::GARAGE.into_iter().filter(|c| s.owns(*c)).map(|c| (c, wearing)).collect();
        }
        for (car, wear) in each {
            s.looks.put(car, wear);
        }
        s.looks.put_on_ball(wearing);
        // A wheel went less far round then. Whoever chose something else keeps it.
        if before_handling && s.wheel_range == OLD_WHEEL_RANGE {
            s.wheel_range = Self::default().wheel_range;
        }
        // Its rules went with it, or an ordinary race would have the empty road of a meet.
        if course_is_gone {
            s.solo = MatchSetup { seed: s.solo.seed, ..default() };
        }
        feats::settle(&mut s);
        s.clamp();
        s
    }

    /// What is in the file. A damaged one is kept under another name before anything is written. One that can't be read may
    /// be fine, so it stays where it is, and the next start finds it.
    fn load(path: &Path) -> Self {
        let (found, trouble) = match read_patiently(path) {
            Ok(None) => return Self::default(),
            Ok(Some(bytes)) => {
                let text = String::from_utf8_lossy(&bytes);
                let restored = earned::restored(&text, path);
                let found = Self::from_text(restored.as_deref().unwrap_or(&text));
                let damaged = is_damaged(&bytes);
                if !damaged && restored.is_none() {
                    return found;
                }
                let what = if damaged { "damaged" } else { "changed" };
                let mut names = (1..1000).map(|n| format!("settings-{what}-{n}.toml")).map(|name| (path.with_file_name(&name), name));
                // The same one may have been here at the last start already.
                let free = names.find(|(to, _)| !to.exists() || fs::read(to).is_ok_and(|old| old == bytes));
                let kept = free.filter(|(to, _)| fs::write(to, &bytes).is_ok());
                (found, kept.map_or(Trouble::Locked, |(_, name)| if damaged { Trouble::Kept(name) } else { Trouble::Changed(name) }))
            }
            Err(e) => {
                eprintln!("Could not read {}: {e}", path.display());
                (Self::default(), Trouble::Locked)
            }
        };
        eprintln!("The settings were damaged, changed or could not be read: {trouble:?}");
        Self { trouble: Some(trouble), ..found }
    }
}

/// What is in a file, or nothing if there is none. Backups and virus scanners may hold it for a moment, so this tries
/// for about a second.
pub(crate) fn read_patiently(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut tries = 0;
    loop {
        match fs::read(path) {
            Ok(bytes) => return Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) if tries == 20 => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
        tries += 1;
    }
}

/// Whether there is something in it that the game never writes, or nothing that it does.
fn is_damaged(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else { return true };
    let name = |line: &str| line.split_once('=').map(|l| l.0.trim().to_string());
    let usual = Settings::default().to_text();
    let known: Vec<String> = usual.lines().filter_map(name).collect();
    let text = text.trim_start_matches('\u{feff}').trim();
    !text.is_empty() && (text.contains('\0') || !text.lines().filter_map(name).any(|n| known.contains(&n)))
}

/// As written in the settings file.
fn help_key(help: Help) -> &'static str {
    match help {
        Help::Relaxed => "relaxed",
        Help::Normal => "normal",
        Help::Sim => "sim",
    }
}

/// The text inside a quoted TOML string, or `None` if the quotes don't close.
fn unquote(value: &str) -> Option<String> {
    let mut chars = value.strip_prefix('"')?.chars();
    let mut text = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(text),
            '\\' => match chars.next()? {
                c @ ('"' | '\\') => text.push(c),
                _ => return None,
            },
            c => text.push(c),
        }
    }
}

/// What a player keeps, away from the game itself, which can be replaced by a newer one as a whole.
pub fn own_folder() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let folder = if cfg!(windows) {
        var("APPDATA")?.join("Zoomer")
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support/Zoomer")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?.join("zoomer")
    };
    Some(folder)
}

/// Writes a new file next to the old one and swaps them, so a crash or power cut
/// leaves either the old settings or the new ones.
pub(crate) fn write_file(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // The process id keeps two copies of the game out of each other's way.
    let fresh = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&fresh)?;
        io::Write::write_all(&mut file, text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&fresh, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    result
}

/// Wait this long after the last change, so dragging a slider saves once.
const SAVE_DELAY: f32 = 0.6;
/// And this long after a save that failed.
const TRY_AGAIN: f32 = 5.0;

#[derive(Resource)]
pub struct Store {
    /// Missing in automated runs, which must not touch the player's settings.
    path: Option<PathBuf>,
    /// See `Trouble::Locked`. The path stays, as everything else that a player keeps is next to it.
    locked: bool,
    /// What is in the file has no seal yet, or nothing to go back to, so it is saved without waiting for a change.
    open: bool,
    saved: Settings,
    seen: Settings,
    wait: f32,
    /// What is being written, and whether that worked.
    writer: Option<(Settings, JoinHandle<bool>)>,
}

impl Store {
    pub fn open(use_file: bool) -> (Self, Settings) {
        Self::at(if use_file { own_folder().map(|f| f.join("settings.toml")) } else { None })
    }

    fn at(path: Option<PathBuf>) -> (Self, Settings) {
        let settings = path.as_deref().map(Settings::load).unwrap_or_default();
        let locked = settings.trouble == Some(Trouble::Locked);
        let text = path.as_deref().filter(|_| !locked).and_then(|p| Some((fs::read(p).ok()?, p)));
        let open = text.is_some_and(|(bytes, p)| {
            let text = String::from_utf8_lossy(&bytes);
            !earned::is_sealed(&text) || !earned::is_kept(&text, p)
        });
        let store = Self {
            path,
            locked,
            open,
            saved: settings.clone(),
            seen: settings.clone(),
            wait: if open { SAVE_DELAY } else { 0.0 },
            writer: None,
        };
        (store, settings)
    }

    /// Where the settings are. Missing in automated runs.
    pub fn folder(&self) -> Option<&Path> {
        self.path.as_deref()?.parent()
    }

    /// Waits for what is being written. If it fails, it is tried again later.
    fn finish(&mut self) {
        let Some((settings, writer)) = self.writer.take() else { return };
        if writer.join().unwrap_or(false) {
            self.saved = settings;
            self.open = false;
        } else {
            self.wait = self.wait.max(TRY_AGAIN);
        }
    }

    /// Writes on another thread, so a slow disk never causes a stutter.
    fn save(&mut self, settings: &Settings) {
        self.finish();
        let Some(path) = self.path.clone().filter(|_| !self.locked) else {
            self.saved = settings.clone();
            return;
        };
        let mut clean = settings.clone();
        clean.clamp();
        let writer = std::thread::spawn(move || {
            let text = clean.to_text();
            let done = write_file(&path, &text);
            match &done {
                Ok(()) => earned::keep(&text, &path),
                Err(e) => eprintln!("Could not save {}: {e}", path.display()),
            }
            done.is_ok()
        });
        self.writer = Some((settings.clone(), writer));
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Last, save);
}

pub(crate) fn save(
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    mut store: ResMut<Store>,
    mut exit: MessageReader<AppExit>,
) {
    if settings.is_changed() && *settings != store.seen {
        store.seen = settings.clone();
        store.wait = SAVE_DELAY;
    }
    let quitting = exit.read().next().is_some();
    let busy = store.writer.as_ref().is_some_and(|w| !w.1.is_finished());
    if !busy || quitting {
        store.finish();
    }
    if quitting {
        // Also right after a save that failed, as this is the last chance.
        if store.open || *settings != store.saved {
            store.save(&settings);
            store.finish();
        }
    } else if store.wait > 0.0 {
        store.wait -= time.delta_secs();
        // Never waits for a slow disk: this also happens in the middle of a drive.
        if busy {
            store.wait = store.wait.max(0.05);
        }
        if store.wait <= 0.0 && (store.open || *settings != store.saved) {
            store.save(&settings);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unusual() -> Settings {
        Settings {
            introduced: true,
            // The last one is the highway from another place than the first, which files from before never say.
            recent: vec![MatchSetup { mode: sim::Mode::Race, density: 3, carts: false, ..default() }, MatchSetup { aim_line: false, ..default() }, MatchSetup { road: sim::Road::CutUp, begins: 5, ..default() }.tidy()],
            muted: vec![Code([7; 16]), Code([0xfe; 16])],
            player_name: "Zoë \"#1\" \\ =".into(),
            car: CarKind::IceCream,
            unlocked: vec![CarKind::Taxi],
            style_points: 20_000_001,
            on_table: 0,
            tipping: 0,
            evening: Evening::from_text("1798000000 1797000000 850"),
            odd_job: 20_813,
            cards: false,
            // One of these is from the future.
            bought: ["shark", "jetpack_9", "horn_goat"].map(String::from).to_vec(),
            emotes: emotes::from_text("fist dance:robot mine"),
            looks: {
                let mut looks = Looks::default();
                looks.put(CarKind::Taxi, Wear::from_text("horn_goat"));
                looks.put(CarKind::IceCream, Wear::from_text("shark horn_goat"));
                looks
            },
            driver: Character::random(77),
            aces: 12,
            cut_up_best: 45_210,
            counts: Counts::from_text("cuts=37 from_the_future=4"),
            bests: Bests::from_text("7-1-golf-2=48000 7-1-race-2=23616"),
            daily: Done::from_text("20812 11 51432 20811"),
            beaten: Beaten::from_text(&format!("{}=2", identity::friends::Code([7; 16]))),
            fresh: vec!["shark".into()],
            rival: Some(Character::random(5)),
            trial: None,
            trouble: None,
            plate: Plate::new("PUTT-88"),
            drivers_talk: false,
            hidden: true,
            friend_notices: false,
            commentator: false,
            master: 0.25,
            music: 0.0,
            engine: 1.0,
            sfx: 0.5,
            speakers: "wasapi:{0.0.0}.{a \\ \"b\"}".into(),
            voice: true,
            open_mic: true,
            noise_gate: 0.5,
            microphone: "none".into(),
            mic_volume: 2.5,
            voice_volume: 0.25,
            voice_effects: VoiceEffects::Off,
            big_bass: false,
            effects: Effects::Reduced,
            fov_offset: 12.0,
            units: Units::Metric,
            fullscreen: true,
            vsync: false,
            lighter: true,
            quick: true,
            rider_stick: false,
            fps: true,
            aim_line: false,
            wheel_strength: 0.35,
            wheel_centering: 0.65,
            wheel_range: 270.0,
            vibration: 0.45,
            look_speed: 1.75,
            swap_pedals: true,
            binds: {
                let mut binds = Binds::default();
                binds.read(Device::Keyboard, "horn=KeyK+none");
                binds.read(Device::Gamepad, "gas=button203+axis1down");
                binds.read(Device::Wheel, "brake=axis3up+none talk=none+none");
                binds
            },
            view: View::Cockpit,
            manual: true,
            handling: Help::Relaxed,
            server: "wss://golf.example/play".into(),
            solo: MatchSetup {
                evening: default(),
                silly: None,
                balls: true,
                carts: false,
                mode: sim::Mode::Race,
                road: sim::Road::CoastBends,
                seed: 4821,
                density: 2,
                harm: sim::Harm::Brutal,
                weather: sim::Forecast::Surprise,
                contact: false,
                chase: false,
                begins: 4,
                aim_line: true,
            },
            rivals: protocol::Bots { count: 2, skill: protocol::Skill::Hard },
            weekly: false,
            same_traffic: true,
            shown: Shown::Hidden,
            updates: false,
            not_now: "0.7.0".into(),
            later: vec!["hats_for_dogs = \"a = 3 # 4\"".into()],
        }
    }

    /// `settings-0.2.0.toml` was written by that version, for somebody who has everything.
    /// Everybody in a match has the first scenery of the highway from the room, and the menus have it from this file.
    #[test]
    fn where_the_highway_begins_is_kept() {
        for begins in 0..protocol::SCENERIES {
            let setup = MatchSetup { road: sim::Road::CutUp, begins, ..default() }.tidy();
            let wire = crate::net::to_wire(&setup);
            assert!(wire.is_valid());
            assert_eq!(crate::net::from_wire(&wire.tidy()).begins, begins);
            assert_eq!(MatchSetup::from_text(&setup.to_text()), Some(setup));
        }
        // No other road has it, whatever was chosen for the highway before.
        assert_eq!(crate::net::to_wire(&MatchSetup { begins: 3, ..default() }).tidy().begins, 0);
        // A file from before there was a choice.
        let old = format!("race-{}-2-0-0-0-1-1", sim::Road::CutUp.index());
        assert_eq!(MatchSetup::from_text(&old).map(|s| s.begins), Some(0));
        assert_eq!(MatchSetup::from_text(&format!("{old}-9")), None);
        assert_eq!(MatchSetup::from_text(&format!("{old}-1-0-1")), None);
    }

    #[test]
    fn nothing_of_0_2_0_is_lost() {
        let old = include_str!("settings-0.2.0.toml");
        let s = Settings::from_text(old);
        assert_eq!(s.bought.len(), 108);
        assert_eq!((s.car, s.style_points), (CarKind::DirtBike, 4_000_000_000));
        // All it says is said again, word for word. Only those keys are new that had to make way.
        let new = s.to_text();
        for line in old.lines().filter(|l| !l.starts_with("keys_")) {
            // A driver has a face and eyes to choose since then. They come after what there was.
            let longer = |l: &str| l.strip_prefix(line.trim_end_matches('"')).is_some_and(|more| more.starts_with("; shape="));
            assert!(new.lines().any(|l| l == line || longer(l)), "{line}");
        }
        for (line, device) in old.lines().filter(|l| l.starts_with("keys_")).zip(crate::binds::DEVICES) {
            let keys = s.binds.to_text(device);
            for one in line.split('"').nth(1).unwrap().split(' ') {
                // That is where everybody has it now.
                assert!(one == "lob=button7+none" || keys.split(' ').any(|k| k == one), "{one} is not in {keys}");
            }
        }
        // What is new since is as it is for everybody.
        let d = Settings::default();
        assert_eq!((s.cards, s.big_bass, s.evening, s.daily, s.later.len()), (d.cards, d.big_bass, d.evening, d.daily, 0));
    }

    #[test]
    fn a_bad_line_only_loses_itself() {
        let s = Settings::from_text(
            "\u{feff}master = 0.3\nmusic = loud\nplayer_name = \"no end\n\
             effects = \"wild\"\nvsync = 7\nserver\n\0\u{fffd}=\nengine = 0.2",
        );
        assert_eq!(s, Settings { master: 0.3, engine: 0.2, ..default() });
        // The traffic and damage of a course that is gone mean nothing without it.
        let s = Settings::from_text("solo_mode = \"race\"\nsolo_course = 12\nsolo_traffic = 2\nsolo_damage = 0\nsolo_seed = 7");
        assert_eq!(s.solo, MatchSetup { seed: 7, ..default() });
    }

    #[test]
    fn special_cars_have_to_be_won_and_stay_won() {
        let mut s = Settings::default();
        assert!(s.owns(CarKind::Bus) && !s.owns(CarKind::Taxi) && !s.owns(CarKind::Truck));
        // Nobody gets one by writing it into the file.
        assert_eq!(Settings::from_text("car = \"taxi\"").car, CarKind::Coupe);
        assert!(s.unlock(CarKind::Taxi) && !s.unlock(CarKind::Taxi) && !s.unlock(CarKind::Truck));
        s.car = CarKind::Taxi;
        let read = Settings::from_text(&s.to_text());
        assert_eq!(read, s);
        assert!(read.owns(CarKind::Taxi));
        for car in CarKind::GARAGE.into_iter().filter(|c| c.spec().special) {
            s.unlock(car);
            assert!(Settings::from_text(&s.to_text()).owns(car), "{car:?} is lost after a restart");
        }
        let odd = Settings::from_text("unlocked = \"spaceship taxi bus taxi\"");
        assert_eq!(odd.unlocked, [CarKind::Taxi]);
    }

    #[test]
    fn what_was_bought_is_remembered_and_the_rest_comes_off() {
        // A file from before the shop opened.
        let old = Settings::from_text("style_points = 5300\ncar = \"bus\"");
        assert_eq!((old.style_points, old.bought.len(), old.outfit().wear), (5300, 0, Wear::default()));
        // Nobody gets anything by writing that they wear it.
        let s = Settings::from_text(
            "wearing = \"gold shark nonsense\"\ndriver = \"hat=cone; top=hawaiian\"\nbought = \"shark jetpack_9 shark\"",
        );
        assert_eq!(s.outfit().wear, Wear::from_text("shark"));
        assert_eq!(s.bought, ["shark", "jetpack_9"]);
        assert_eq!(s.driver.part(crate::people::Slot::Hat).key, "none");
        assert_eq!(s.driver.part(crate::people::Slot::Top).key, "hawaiian");
        // A newer version's things survive being saved by this one.
        assert_eq!(Settings::from_text(&s.to_text()), s);
        for odd in ["bought = 7", "bought = \"BAD/key \u{1F697}\"", "wearing = \"\"", "wearing = \"no end"] {
            assert_eq!(Settings::from_text(odd), Settings::default(), "{odd}");
        }
    }

    #[test]
    fn each_car_remembers_how_it_stands() {
        let stock = Settings::from_text("car = \"bus\"\nunlocked = \"taxi\"\nbought = \"gold\"\nwearing_bus = \"gold\"\nwearing_taxi = \"tune_higher\"");
        assert!(CarKind::GARAGE.into_iter().all(|car| stock.looks.of(car).tune() == default()), "old files and unknown words are stock");
        let mut s = stock.clone();
        let tune = protocol::Tune { height: 2, camber: 1, tires: 2 };
        s.looks.put(CarKind::Bus, s.looks.of(CarKind::Bus).tuned(tune));
        let again = Settings::from_text(&s.to_text());
        assert_eq!(again, s);
        assert_eq!([CarKind::Bus, CarKind::Taxi].map(|car| again.looks.of(car).tune()), [tune, default()]);
        assert!(again.looks.of(CarKind::Bus).has("gold"));
        // Taking something off in the shop leaves it as low as it was.
        s.set_outfit(Outfit { wear: Wear::from_text("").tuned(s.outfit().wear.tune()), ..s.outfit() });
        assert_eq!(Settings::from_text(&s.to_text()).looks.of(CarKind::Bus).tune(), tune);
    }

    #[test]
    fn what_was_on_every_car_stays_there_and_then_each_has_its_own() {
        let old = "car = \"bus\"\nunlocked = \"taxi\"\nbought = \"flames gold ball_eight\"\nwearing = \"flames ball_eight\"";
        let mut s = Settings::from_text(old);
        let on = |s: &Settings, car| s.outfit_in(car).wear.to_text();
        assert_eq!([CarKind::Bus, CarKind::Taxi, CarKind::Scooter].map(|c| on(&s, c)), ["flames ball_eight"; 3]);
        // One that is won later comes as it is.
        s.unlock(CarKind::Dogleg);
        assert_eq!(on(&s, CarKind::Dogleg), "ball_eight");
        // Nothing comes back on that was taken off, also if that was everything.
        for car in CarKind::GARAGE {
            if !s.owns(car) {
                continue;
            }
            s.car = car;
            s.set_outfit(Outfit { wear: Wear::from_text("ball_eight"), ..s.outfit() });
            let again = Settings::from_text(&s.to_text());
            assert_eq!(on(&again, car), "ball_eight");
            assert_eq!(again, s);
        }
        // An older version finds what is on the chosen car, and a car from a newer one keeps its line.
        let text = "car = \"bus\"\nbought = \"flames\"\nwearing = \"flames\"\nwearing_hovercraft = \"flames\"\nwearing_taxi = \"gold odd_9";
        let s = Settings::from_text(text);
        assert_eq!((on(&s, CarKind::Bus), s.looks.cars().count()), (String::new(), 0));
        assert!(s.to_text().contains("\nwearing_hovercraft = \"flames\"\n"));
    }

    #[test]
    fn every_car_keeps_its_own_and_the_ball_goes_along() {
        let mut s = Settings::default();
        s.bought = ["flames", "cow", "ball_eight", "hat_top"].map(String::from).to_vec();
        let put_on = |s: &mut Settings, keys: &str| {
            let mut outfit = s.outfit();
            keys.split(' ').filter_map(shop::find).for_each(|i| outfit.put_on(i));
            s.set_outfit(outfit);
        };
        put_on(&mut s, "flames hat_top");
        s.car = CarKind::Bus;
        assert_eq!(s.outfit().wear, Wear::default());
        put_on(&mut s, "cow gold ball_eight");
        let s = Settings::from_text(&s.to_text());
        // Gold isn't theirs, so it comes off that car too.
        assert_eq!([CarKind::Coupe, CarKind::Bus].map(|c| s.outfit_in(c).wear.to_text()), ["flames ball_eight", "cow ball_eight"]);
        assert!(s.outfit().has_on(shop::find("hat_top").unwrap()));
        assert!(s.to_text().contains("\nwearing = \"cow ball_eight\"\nwearing_coupe = \"flames\"\nwearing_bus = \"cow\"\n"));
    }

    #[test]
    fn what_was_earned_is_never_lost() {
        // Bought when it was still for sale, and earned without the game having noticed.
        let s = Settings::from_text("bought = \"gold\"\nearning = \"cuts=100 cuts=x =4 combo wins=-1 BAD=3 thrown_out=9\"\nwearing = \"shark\"");
        assert_eq!(s.bought, ["gold", "shark"]);
        assert_eq!((s.outfit().wear, feats::cuts(&s)), (Wear::from_text("shark"), 100));
        assert_eq!(s.counts.to_text(), "cuts=100 thrown_out=9");
        assert_eq!(Settings::from_text(&s.to_text()), s);
        for odd in ["earning = 7", "bests = 7", "bests = \"no end", "daily = \"20812 11 x 20812\"", "earning = \"no end", "beaten = \"me=3 = x\"", "unseen = \"BAD\""] {
            assert_eq!(Settings::from_text(odd), Settings::default(), "{odd}");
        }
    }

    #[test]
    fn saves_shortly_after_a_change_and_when_quitting() {
        let folder = std::env::temp_dir().join(format!("zoomer-save-{}", std::process::id()));
        let path = folder.join("settings.toml");
        let (mut store, settings) = Store::open(false);
        store.path = Some(path.clone());
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .add_message::<AppExit>()
            .insert_resource(settings)
            .insert_resource(store)
            .add_plugins(plugin);
        let tick = |app: &mut App, seconds: f32| {
            let step = std::time::Duration::from_secs_f32(seconds);
            app.world_mut().resource_mut::<Time<Real>>().update_with_duration(step);
            app.update();
        };
        tick(&mut app, 0.1);
        app.world_mut().resource_mut::<Settings>().music = 0.1;
        tick(&mut app, 0.1);
        assert!(app.world().resource::<Store>().writer.is_none(), "saved too soon");
        tick(&mut app, SAVE_DELAY);
        app.world_mut().resource_mut::<Store>().finish();
        assert_eq!(Settings::load(&path).music, 0.1);

        app.world_mut().resource_mut::<Settings>().music = 0.9;
        app.world_mut().write_message(AppExit::Success);
        tick(&mut app, 0.01);
        assert_eq!(Settings::load(&path).music, 0.9);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn files_are_replaced_and_garbage_is_survived() {
        let folder = std::env::temp_dir().join(format!("zoomer-test-{}", std::process::id()));
        let path = folder.join("deeper/settings.toml");
        assert_eq!(Settings::load(&path), Settings::default());
        write_file(&path, &Settings::default().to_text()).unwrap();
        write_file(&path, &unusual().to_text()).unwrap();
        assert_eq!(Settings::load(&path), unusual());
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        // It is kept once, however often the game starts.
        let garbage = [0xff, 0xfe, 0, 1, 2, b'\n', b'=', 200];
        fs::write(&path, garbage).unwrap();
        for _ in 0..2 {
            assert_eq!(Settings::load(&path), Settings { trouble: Some(Trouble::Kept("settings-damaged-1.toml".into())), ..default() });
        }
        assert_eq!(fs::read(path.with_file_name("settings-damaged-1.toml")).unwrap(), garbage);
        // One that can't be read at all, which a folder never can, stays where it is.
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert_eq!(Settings::load(&path).trouble, Some(Trouble::Locked));
        assert!(path.is_dir() && !path.with_file_name("settings-damaged-2.toml").exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn points_come_from_the_game_and_nobody_honest_loses_any() {
        let folder = std::env::temp_dir().join(format!("zoomer-seal-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("settings.toml");
        let kept = folder.join(earned::FILE);
        let points = |found: &Settings| (found.style_points, found.trouble.is_some());
        let save = |s: &Settings| {
            let (mut store, _) = Store::open(false);
            store.path = Some(path.clone());
            store.save(s);
            store.finish();
        };
        // Written before there was a seal: all of it counts, and so it does on a new computer.
        let rich = Settings { style_points: 900, ..unusual() };
        fs::write(&path, rich.to_lines()).unwrap();
        assert_eq!(Settings::load(&path), rich);
        save(&rich);
        assert_eq!(Settings::load(&path), rich);
        let good = fs::read_to_string(&path).unwrap();
        // One from before the seal gets it as soon as the game starts, without anything else being changed.
        fs::write(&path, rich.to_lines()).unwrap();
        fs::remove_file(&kept).unwrap();
        for opens in [true, false] {
            let (store, settings) = Store::at(Some(path.clone()));
            assert_eq!(store.open, opens);
            let mut app = App::new();
            app.init_resource::<Time<Real>>().add_message::<AppExit>().insert_resource(settings).insert_resource(store).add_plugins(plugin);
            app.world_mut().write_message(AppExit::Success);
            app.update();
            assert!(earned::is_sealed(&fs::read_to_string(&path).unwrap()) && kept.exists());
        }
        // Typed in, with or without the seal, and as a second line. Everything else in the file is the player's to change.
        let typed = good.replace("style_points = 900", "style_points = 99999").replace("music = ", "music = 0");
        let bare: String = typed.lines().filter(|l| !l.starts_with("seal")).map(|l| format!("{l}\r\n")).collect();
        for text in [typed.clone(), bare, format!("{good}style_points = 99999\n"), good.replace("unlocked = \"", "unlocked = \"rocket ")] {
            fs::write(&path, text).unwrap();
            let found = Settings::load(&path);
            assert!(points(&found) == (900, true) && found.unlocked == rich.unlocked && found.bought == rich.bought && found.plate == rich.plate);
        }
        assert_eq!(fs::read_to_string(folder.join("settings-changed-1.toml")).unwrap(), typed);
        let louder = good.replace("master = ", "master = 0").replace('\n', "\r\n");
        fs::write(&path, louder).unwrap();
        assert_eq!(points(&Settings::load(&path)), (900, false));
        // Half of the file, or nothing but zeros after a power cut, still leaves what was earned.
        for text in [&good[..good.find("bought").unwrap()], "\0\0\0\0"] {
            fs::write(&path, text).unwrap();
            let found = Settings::load(&path);
            assert!(points(&found) == (900, true) && found.bought == rich.bought && found.bests == rich.bests);
        }
        // An older version has played on. It puts the line it doesn't know at the end.
        let line = good.lines().find(|l| l.starts_with("seal")).unwrap();
        let older = Settings { style_points: 1500, later: vec![line.into()], ..rich.clone() };
        fs::write(&path, older.to_lines()).unwrap();
        assert_eq!(points(&Settings::load(&path)), (1500, false));
        // An older backup, sealed as it is, and one that comes to a computer where the game has been started already.
        save(&Settings { style_points: 20, ..default() });
        fs::write(&path, &good).unwrap();
        assert_eq!(Settings::load(&path), rich);
        // The copy is gone or broken: nothing to go back to, so what is there counts.
        for copy in [None, Some("style_points = 5")] {
            let _ = fs::remove_file(&kept);
            copy.inspect(|c| fs::write(&kept, c).unwrap());
            fs::write(&path, rich.to_lines()).unwrap();
            assert_eq!(Settings::load(&path), rich);
        }
        // Whoever deletes the file starts over.
        save(&rich);
        fs::remove_file(&path).unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_locked_file_stays_and_a_failed_save_is_made_up_for() {
        let folder = std::env::temp_dir().join(format!("zoomer-locked-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("settings.toml");
        let rich = Settings { style_points: 9000, ..default() };
        write_file(&path, &rich.to_text()).unwrap();
        let (mut store, mut settings) = Store::open(false);
        (store.path, store.locked) = (Some(path.clone()), true);
        settings.music = 0.1;
        store.save(&settings);
        store.finish();
        assert_eq!(Settings::load(&path), rich);
        assert_eq!(store.folder(), Some(&*folder));

        // There is a file where a folder should be.
        let blocked = folder.join("deeper");
        fs::write(&blocked, "").unwrap();
        (store.path, store.locked, store.saved) = (Some(blocked.join("settings.toml")), false, default());
        store.save(&settings);
        store.finish();
        assert!(store.saved != settings && store.wait == TRY_AGAIN);
        fs::remove_file(&blocked).unwrap();
        store.save(&settings);
        store.finish();
        assert!(store.saved == settings && Settings::load(&blocked.join("settings.toml")) == settings);
        fs::remove_dir_all(folder).unwrap();
    }
}
