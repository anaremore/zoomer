//! The shape of each course.
//!
//! Everything in the game is placed by distance along the road and across it, so
//! a bend is only a number here: how sharply the road turns at each point. Cars
//! have to steer to stay on it, and the ball flies straight on towards the
//! outside. Traffic follows its lane, so it needs no knowledge of bends.
//!
//! Height is a number for each distance too. A road that passes over itself is no
//! special case: heights are measured from the road's own surface, and only a
//! `ceiling` tells the ball that there is another deck above it.
//!
//! The barriers stand `HALF_ROAD` from the middle, except where a course opens up:
//! see `wall`. What lies between the edge line and the barrier is up to `ground`.

use std::sync::OnceLock;

use crate::{COURSE_LENGTH, CarKind, GRAVITY, GRID, HALF_ROAD, ROAD_START, ROUGH as SHOULDER, cutup::LAP, dirt, downhill, exact::Exact, meet, motocross, putt, quarry, studio, airport, grid};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Road {
    #[default]
    LongDrive,
    CoastBends,
    RoughSide,
    MidnightSpiral,
    BeachBoulevard,
    /// Nine small holes on felt: see `putt.rs`. Never with traffic, and never a race.
    PuttPalace,
    /// The endless highway: see `cutup.rs`. Not in `EVERY`, as it is chosen as a mode.
    CutUp,
    /// Ledges and jumps down into a quarry: see `quarry.rs`.
    QuarryDrop,
    /// From one film set into the next: see `studio.rs`.
    MovieStudio,
    /// Steep, and without engines: see `downhill.rs`. Not in `EVERY`, as it is chosen as a mode.
    Downhill,
    /// The parking lot of a mall, to hang out in: see `meet.rs`. Not in `EVERY`, as nothing is played there.
    CarMeet,
    /// Another place for that, where one can also go inside: see `casino.rs`.
    Casino,
    /// Across an airport, onto a runway in use: see `airport.rs`. 12 and 13 were places that are gone. Numbers are saved and
    /// sent, so nothing moves up, and nothing else gets those two.
    FinalApproach = 14,
    /// Three laps of a dirt oval: see `dirt.rs`.
    DivotDowns,
    /// Two laps of a motocross track: see `motocross.rs`.
    BunkerHill,
    /// Divot Downs again, and every lap goes through the middle of it. Not in `EVERY`, as it is a choice there: see `routes`.
    ShortGame,
}

/// What is under the wheels, from the best to the worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ground {
    Road,
    /// The boardwalk.
    Planks,
    /// What a film studio takes for snow.
    Snow,
    /// Gravel beside the road.
    Gravel,
    Sand,
    /// Clay that many wheels have pressed hard. No course has this beside any of those above, only after them.
    Packed,
    /// Clay beside that.
    Loose,
}

/// Start, end (m) and radius (m, positive turns right).
type Bend = (f32, f32, f32);

const COAST: [Bend; 7] = [
    (250.0, 500.0, 300.0),
    (600.0, 800.0, -170.0),
    (860.0, 1040.0, 170.0),
    (1180.0, 1640.0, -400.0),
    (1740.0, 1890.0, 120.0),
    (1990.0, 2240.0, -260.0),
    (2340.0, 2520.0, 280.0),
];
/// City blocks: long straights, and corners that come in pairs.
const ROUGH: [Bend; 6] = [
    (380.0, 520.0, 110.0),
    (640.0, 780.0, -110.0),
    (1240.0, 1420.0, -130.0),
    (1760.0, 1890.0, 100.0),
    (1960.0, 2090.0, -100.0),
    (2300.0, 2480.0, 130.0),
];
/// Two street corners, twice round the spiral, and seven bends down the mountain.
const SPIRAL: [Bend; 9] = [
    (150.0, 312.8, 90.0),
    (422.8, 586.5, -85.0),
    (686.5, 1460.3, -58.0),
    (1530.3, 1737.7, 62.0),
    (1777.7, 1985.0, -60.0),
    (2025.0, 2227.1, 60.0),
    (2272.1, 2400.8, -80.0),
    (2420.8, 2595.7, 62.0),
    (2635.7, 2784.5, -85.0),
];
/// One lap of the endless highway: wide sweeps that add up to no turn at all, as its end has
/// to fit its start.
const HIGHWAY: [Bend; 5] = [
    (300.0, 900.0, 1400.0),
    (1100.0, 1800.0, -1200.0),
    (2000.0, 2500.0, 1500.0),
    (2700.0, 3300.0, -1300.0),
    (3400.0, 3850.0, HIGHWAY_LAST),
];
const HIGHWAY_LAST: f32 = 1483.5463;
/// Start, end and how much higher the end is (m).
type Climb = (f32, f32, f32);
const SPIRAL_CLIMBS: [Climb; 2] = [(664.0, 1484.0, 29.0), (1545.0, 2830.0, -86.0)];
/// These add up to nothing too.
const HIGHWAY_CLIMBS: [Climb; 4] =
    [(150.0, 950.0, 7.0), (1000.0, 1900.0, -9.0), (2100.0, 2900.0, 6.0), (3000.0, 3800.0, -4.0)];
/// Where the ball runs on the smooth concrete of the spiral.
const SMOOTH: (f32, f32) = (690.0, 1460.0);
/// Where the upper deck of the spiral hangs over the lower one, and how high.
const UNDER: (f32, f32) = (636.0, 1128.0);
const HEADROOM: f32 = 10.4;
/// Along the sea front, round the cove and back to it. The turns add up to nothing, so the
/// sea stays on the right.
const BEACH: [Bend; 8] = [
    (320.0, 560.0, 420.0),
    (640.0, 1020.0, -460.0),
    (COVE, COVE + 150.0, -200.0),
    (COVE + 150.0, COVE + 405.0, 200.0),
    (COVE + 405.0, COVE_END, -200.0),
    (1760.0, 1960.0, 250.0),
    (2020.0, 2230.0, -260.0),
    (2300.0, 2480.0, 484.0),
];
/// Here the road swings inland around a cove, with nothing but sand in between. A
/// boardwalk runs dead straight across.
pub const COVE: f32 = 1110.0;
pub const COVE_END: f32 = COVE + 555.0;
/// Where the boardwalk leaves the road and joins it again, across the road.
const FORK: f64 = 10.0;
/// Meters of planks on the land side of its line, and on the side of the sea, where
/// there is a railing.
pub const PLANKS: (f32, f32) = (1.8, 3.0);
/// Bends tighten and open out over this distance.
const EASE: f32 = 45.0;

impl Road {
    /// Those to choose from.
    pub const ALL: [Road; 8] = [
        Road::LongDrive, Road::CoastBends, Road::RoughSide, Road::MidnightSpiral, Road::BeachBoulevard, Road::QuarryDrop,
        Road::MovieStudio, Road::FinalApproach,
    ];
    /// Those with ordinary traffic, and a legendary car of their own in it. Their numbers are 0 to 4.
    pub const LEGENDARY: [Road; 5] =
        [Road::LongDrive, Road::CoastBends, Road::RoughSide, Road::MidnightSpiral, Road::BeachBoulevard];
    /// Where there is Getaway: that takes a road with traffic on all of it, and room to turn round.
    pub const CHASES: [Road; 6] =
        [Road::LongDrive, Road::CoastBends, Road::RoughSide, Road::MidnightSpiral, Road::BeachBoulevard, Road::CutUp];
    /// Also the putting course, which is only for mini golf and has a card of its own, and the tracks that are only for races:
    /// see `plays`. The order is that of the menus.
    pub const EVERY: [Road; 11] = [
        Road::LongDrive, Road::CoastBends, Road::RoughSide, Road::MidnightSpiral, Road::BeachBoulevard, Road::PuttPalace,
        Road::QuarryDrop, Road::MovieStudio, Road::FinalApproach, Road::DivotDowns, Road::BunkerHill,
    ];

    /// Whether there is golf there, or a race. The roads that are a mode of their own are not asked.
    pub fn plays(self, mode: crate::Mode) -> bool {
        match mode {
            crate::Mode::Golf => !self.is_dirt(),
            crate::Mode::Race => self != Road::PuttPalace,
        }
    }

    /// Its number, for saving and sending. Not always its place in `EVERY`: see `place`.
    pub fn index(self) -> u8 {
        self as u8
    }

    pub fn is_known(index: u8) -> bool {
        Self::from_index(index).index() == index
    }

    /// Unknown numbers become the default road.
    pub fn from_index(index: u8) -> Self {
        if let Some(own) = [Road::CutUp, Road::Downhill, Road::CarMeet, Road::Casino, Road::ShortGame].into_iter().find(|r| r.index() == index) {
            return own;
        }
        Self::EVERY.into_iter().find(|r| r.index() == index).unwrap_or_default()
    }

    /// All places for a Car Meet, in the order of the menu.
    pub const MEETS: [Road; 2] = [Road::CarMeet, Road::Casino];

    pub fn is_meet(self) -> bool {
        Self::MEETS.contains(&self)
    }

    /// The ways to race at the same place, if there is more than one: what each is called, and its road.
    pub fn routes(self) -> &'static [(&'static str, Road)] {
        if self.is_downs() { &[("Long Game", Road::DivotDowns), ("Short Game", Road::ShortGame)] } else { &[] }
    }

    /// Which of these this is.
    pub fn route(self) -> Option<&'static str> {
        self.routes().iter().find(|r| r.1 == self).map(|r| r.0)
    }

    /// The one of them that stands for the place in lists of courses.
    pub fn listed(self) -> Self {
        self.routes().first().map_or(self, |r| r.1)
    }

    /// Whether this is Divot Downs, on either way round.
    pub fn is_downs(self) -> bool {
        matches!(self, Road::DivotDowns | Road::ShortGame)
    }

    /// Position in `EVERY`, for lists of courses. The endless highway is in none.
    pub fn place(self) -> usize {
        Self::EVERY.iter().position(|r| *r == self.listed()).unwrap_or(0)
    }

    /// The legendary car that turns up in the traffic here on some nights, and nowhere else.
    pub fn legend(self) -> CarKind {
        match self {
            Road::LongDrive => CarKind::Albatross,
            Road::CoastBends => CarKind::Bogetta,
            Road::RoughSide => CarKind::ShotCaller,
            Road::MidnightSpiral => CarKind::Dogleg,
            Road::BeachBoulevard => CarKind::Woodie,
            // None turns up here, so it is one that everybody has anyway.
            Road::PuttPalace | Road::CutUp | Road::QuarryDrop | Road::MovieStudio | Road::Downhill | Road::CarMeet | Road::Casino | Road::FinalApproach | Road::DivotDowns | Road::ShortGame | Road::BunkerHill => CarKind::Coupe,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Road::LongDrive => "Long Drive",
            Road::CoastBends => "Coast Bends",
            Road::RoughSide => "Rough Side",
            Road::MidnightSpiral => "Midnight Spiral",
            Road::BeachBoulevard => "Beach Boulevard",
            Road::PuttPalace => "Putt Palace",
            Road::CutUp => "The Highway",
            Road::QuarryDrop => "Quarry Drop",
            Road::MovieStudio => "Movie Studio",
            Road::Downhill => "Downhill Lie",
            Road::CarMeet => "Fairway Mall",
            Road::Casino => "The Lucky Lie",
            Road::FinalApproach => "Final Approach",
            Road::DivotDowns | Road::ShortGame => "Divot Downs",
            Road::BunkerHill => "Bunker Hill",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Road::LongDrive => "Dead straight and flat out",
            Road::CoastBends => "Seven bends to drift through",
            Road::RoughSide => "City blocks by night. Bounce it off the plates",
            Road::MidnightSpiral => "Up the spiral, sideways down the mountain",
            Road::BeachBoulevard => "Round the cove, or straight over the boardwalk",
            Road::PuttPalace => "Nine holes of mini golf. Fewest strokes wins",
            Road::CutUp => "From coast to city and on, with ever more traffic",
            Road::QuarryDrop => "Seven jumps down to the pond. Land on your wheels",
            Road::MovieStudio => "Six film sets in a row. Mind the falling scenery",
            Road::Downhill => "No engines. Only gravity, steering and brakes",
            Road::CarMeet => "Show off your car, talk and look around. Nobody wins",
            Road::Casino => "Park in front, walk in and play cards for style points",
            Road::FinalApproach => "Runway 18 is also hole 18, and a jet needs it too",
            Road::DivotDowns => "Three laps of loose dirt, and nobody goes straight",
            Road::ShortGame => "Three laps over the jumps in the middle",
            Road::BunkerHill => "Two laps of motocross. Dirt bikes only",
        }
    }

    /// Whether the cars of players push each other here, unless whoever sets up the match
    /// says otherwise.
    pub fn contact(self) -> bool {
        matches!(self, Road::PuttPalace | Road::Downhill | Road::CarMeet | Road::Casino)
    }

    /// Strokes for a good round, after style. In half of its rounds the bot needs more.
    pub fn par(self) -> u32 {
        match self {
            Road::LongDrive => 14,
            Road::MidnightSpiral => 17,
            Road::CoastBends | Road::RoughSide => 21,
            Road::BeachBoulevard => 25,
            Road::PuttPalace => putt::par(),
            Road::CutUp | Road::CarMeet | Road::Casino | Road::DivotDowns | Road::ShortGame | Road::BunkerHill => 0,
            Road::QuarryDrop => 13,
            Road::MovieStudio => 21,
            Road::Downhill => 9,
            Road::FinalApproach => 20,
        }
    }

    /// Seconds for a good round of golf, before strokes are added.
    pub fn par_time(self) -> f32 {
        match self {
            Road::LongDrive => 135.0,
            Road::MidnightSpiral => 195.0,
            Road::CoastBends | Road::RoughSide => 200.0,
            Road::BeachBoulevard => 220.0,
            Road::PuttPalace | Road::CutUp | Road::CarMeet | Road::Casino => 360.0,
            Road::QuarryDrop => 150.0,
            Road::MovieStudio => 205.0,
            Road::Downhill => 85.0,
            Road::FinalApproach => 180.0,
            Road::DivotDowns | Road::ShortGame => 120.0,
            Road::BunkerHill => 180.0,
        }
    }

    /// One over the radius at a distance along the road. Positive turns right.
    pub fn curvature(self, s: f32) -> f32 {
        if self == Road::ShortGame && let Some((_, t)) = dirt::short(s) {
            return dirt::curvature(t);
        }
        if self == Road::BunkerHill {
            return motocross::curvature(s);
        }
        let bends: &[Bend] = match self {
            Road::LongDrive | Road::PuttPalace | Road::CarMeet | Road::Casino => &[],
            Road::CoastBends => &COAST,
            Road::RoughSide => &ROUGH,
            Road::MidnightSpiral => &SPIRAL,
            Road::BeachBoulevard => &BEACH,
            Road::CutUp => &HIGHWAY,
            Road::QuarryDrop => &quarry::BENDS,
            Road::MovieStudio => &studio::BENDS,
            Road::Downhill => &downhill::BENDS,
            Road::FinalApproach => &airport::BENDS,
            Road::DivotDowns | Road::ShortGame => &dirt::BENDS,
            Road::BunkerHill => &motocross::BENDS,
        };
        let s = self.lap(s);
        for &(start, end, radius) in bends {
            if s > start && s < end {
                let t = ((s - start).min(end - s) / EASE).min(1.0);
                return t * t * (3.0 - 2.0 * t) / radius;
            }
        }
        0.0
    }

    fn climbs(self) -> &'static [Climb] {
        match self {
            Road::LongDrive | Road::CoastBends | Road::RoughSide | Road::BeachBoulevard | Road::PuttPalace | Road::MovieStudio | Road::CarMeet | Road::Casino | Road::FinalApproach | Road::DivotDowns | Road::ShortGame | Road::BunkerHill => &[],
            Road::MidnightSpiral => &SPIRAL_CLIMBS,
            Road::CutUp => &HIGHWAY_CLIMBS,
            Road::QuarryDrop => &quarry::CLIMBS,
            Road::Downhill => &downhill::CLIMBS,
        }
    }

    /// The endless road starts over after every lap, and so do both dirt tracks.
    fn lap(self, s: f32) -> f32 {
        match self {
            Road::CutUp => s.wrapped(LAP),
            Road::DivotDowns | Road::ShortGame => s.wrapped(dirt::LAP),
            Road::BunkerHill => s.wrapped(motocross::LAP),
            _ => s,
        }
    }

    /// Where something at `(x, s)` is as seen from `to`. The same nearly everywhere, but whoever is a lap ahead on the oval may
    /// be right beside us, and so may somebody who is just about to take the other way. It is the same place in the world.
    pub fn near(self, x: f32, s: f32, to: f32) -> (f32, f32) {
        match self {
            Road::DivotDowns | Road::ShortGame => dirt::near(x, s, to),
            Road::BunkerHill => (x, to + (s - to + motocross::LAP / 2.0).wrapped(motocross::LAP) - motocross::LAP / 2.0),
            _ => (x, s),
        }
    }

    /// Whether this is one of the dirt tracks, which are driven round more than once.
    pub fn is_dirt(self) -> bool {
        self.is_downs() || self == Road::BunkerHill
    }

    /// Whether there is only one lane there.
    pub(crate) fn is_narrow(self, s: f32) -> bool {
        self == Road::BunkerHill || self == Road::ShortGame && dirt::short(s).is_some()
    }

    /// The only vehicle that gets in here, whatever anybody has chosen.
    pub fn only(self) -> Option<CarKind> {
        (self == Road::BunkerHill).then_some(CarKind::DirtBike)
    }

    /// How long one lap is, if this is driven round more than once.
    pub fn round(self) -> Option<f32> {
        match self {
            Road::DivotDowns | Road::ShortGame => Some(dirt::LAP),
            Road::BunkerHill => Some(motocross::LAP),
            _ => None,
        }
    }

    /// Which time round this is, from 1, and how many there are.
    pub fn laps(self, s: f32) -> Option<(u32, u32)> {
        let long = self.round()?;
        let all = (COURSE_LENGTH / long) as u32;
        Some((((self.progress(s).max(0.0) / long) as u32 + 1).min(all), all))
    }

    /// Both edges of the packed line on a dirt track.
    pub fn packed(self, s: f32) -> (f32, f32) {
        if self == Road::BunkerHill { motocross::packed(s) } else { dirt::packed(self, s) }
    }

    /// The same place in the numbers of the way that it is on. Only at both ends of the Short Game a place has
    /// two, and there something may go on this much further in its old ones. Nothing turns by this.
    pub fn settle(self, x: f32, s: f32, late: f32) -> (f32, f32) {
        if self == Road::ShortGame { dirt::settle(x, s, late) } else { (x, s) }
    }

    /// How far somebody at `s` has really come. That is `s`, except where there is a shorter way.
    pub fn progress(self, s: f32) -> f32 {
        if self == Road::ShortGame { dirt::progress(s) } else { s }
    }

    /// No further than whoever has come this far, on the way that they are on.
    pub(crate) fn no_further(self, s: f32, progress: f32) -> f32 {
        if self != Road::ShortGame {
            return s.min(progress);
        }
        if dirt::progress(s) > progress { dirt::back_to(progress, s) } else { s }
    }

    /// How far it is along the road from one place to another.
    pub fn between(self, a: f32, b: f32) -> f32 {
        if self == Road::ShortGame { dirt::between(a, b) } else { (a - b).abs() }
    }

    /// Whether there is any road at `s`, for anybody.
    pub fn has(self, s: f32) -> bool {
        (ROAD_START..=self.end()).contains(&s) || self == Road::ShortGame && dirt::is_short(s)
    }

    /// Keeps `s` between the ends of the road.
    pub(crate) fn hold(self, s: f32) -> f32 {
        if self == Road::ShortGame { dirt::hold(s) } else { s.clamp(ROAD_START, self.end()) }
    }

    /// Where the front row of the grid is.
    pub fn front_row(self) -> f32 {
        match self {
            Road::DivotDowns | Road::ShortGame => dirt::GRID,
            Road::BunkerHill => motocross::GRID,
            _ => GRID,
        }
    }

    /// `grid` on this road.
    pub fn grid(self, slot: usize) -> (f32, f32) {
        if self == Road::BunkerHill {
            return motocross::grid(slot);
        }
        let (x, s) = grid(slot);
        (x, if self.is_downs() { s - GRID + dirt::GRID } else { s })
    }

    /// Nothing gets any further than this.
    pub fn end(self) -> f32 {
        match self {
            Road::CarMeet => meet::END,
            Road::Casino => crate::casino::BACK + 2.0,
            Road::CutUp => COURSE_LENGTH + LAP,
            _ => COURSE_LENGTH + 500.0,
        }
    }

    /// Height of the road above the start, in meters.
    pub fn elevation(self, s: f32) -> f32 {
        let s = self.lap(s);
        // How far into an easing the climb has come, as a share of `EASE`.
        let eased = |t: f32| t * t * t - t * t * t * t / 2.0;
        let mut height = 0.0;
        for &(start, end, rise) in self.climbs() {
            let run = end - start - EASE;
            let into = ((s - start) / EASE).clamp(0.0, 1.0);
            let left = ((end - s) / EASE).clamp(0.0, 1.0);
            let steady = s.clamp(start + EASE, end - EASE) - start - EASE;
            let last = if s > end - EASE { 0.5 - eased(left) } else { 0.0 };
            height += rise / run * (EASE * eased(into) + steady + EASE * last);
        }
        height
    }

    /// Slope: meters up for each meter along.
    pub fn climb(self, s: f32) -> f32 {
        let s = self.lap(s);
        for &(start, end, rise) in self.climbs() {
            if s > start && s < end {
                let t = ((s - start).min(end - s) / EASE).min(1.0);
                return rise / (end - start - EASE) * t * t * (3.0 - 2.0 * t);
            }
        }
        0.0
    }

    /// How fast the slope changes: positive in a dip, negative over a crest.
    pub fn crest(self, s: f32) -> f32 {
        let s = self.lap(s);
        for &(start, end, rise) in self.climbs() {
            if s > start && s < end {
                let (from, to) = (s - start, end - s);
                let t = (from.min(to) / EASE).min(1.0);
                let way = if from < to { 1.0 } else { -1.0 };
                return way * rise / (end - start - EASE) * 6.0 * t * (1.0 - t) / EASE;
            }
        }
        0.0
    }

    /// Free height above the road where something hangs over it.
    pub fn ceiling(self, s: f32) -> Option<f32> {
        match self {
            Road::MidnightSpiral => (s > UNDER.0 && s < UNDER.1).then_some(HEADROOM),
            Road::FinalApproach => airport::ceiling(s),
            _ => None,
        }
    }

    /// How much the ground slows a rolling ball, as a share of ordinary asphalt. The
    /// smooth deck of the spiral carries a well-hit ball all the way round.
    pub fn drag(self, s: f32) -> f32 {
        match self {
            Road::MidnightSpiral if s > SMOOTH.0 && s < SMOOTH.1 => 0.55,
            Road::Downhill if s < downhill::GREEN => 0.5,
            _ => 1.0,
        }
    }

    /// The rain gutter of a bend: slow balls roll on at this speed until the road is
    /// straight again, where there is room for a good swing at them.
    pub fn flow(self, s: f32) -> Option<f32> {
        if self.coasts() {
            // The ball rolls down as well as any car.
            return (s < COURSE_LENGTH).then_some(downhill::FLOW);
        }
        (self == Road::MidnightSpiral && s < COURSE_LENGTH && self.curvature(s).abs() > 0.001).then_some(17.0)
    }

    /// Smooth walls that turn the ball along the road instead of stopping it.
    pub fn guides(self) -> bool {
        matches!(self, Road::MidnightSpiral | Road::Downhill)
    }

    /// Whether there are no engines here, and only the hill makes anybody go.
    pub fn coasts(self) -> bool {
        self == Road::Downhill
    }

    /// Ramps in the middle of the road.
    pub fn ramps(self) -> &'static [studio::Ramp] {
        match self {
            Road::MovieStudio => &studio::RAMPS,
            Road::Downhill => &downhill::RAMPS,
            Road::FinalApproach => &airport::RAMPS,
            _ => &[],
        }
    }

    /// Whether the two lanes in the middle belong to the course, and have no traffic.
    pub(crate) fn keeps_middle(self) -> bool {
        matches!(self, Road::MovieStudio | Road::FinalApproach)
    }

    /// What a clean drift is worth here, and whether sliding along a wall pays too.
    pub fn drift_style(self) -> (f32, bool) {
        if self == Road::MidnightSpiral { (1.5, true) } else { (1.0, false) }
    }

    /// The boardwalk at a distance along the road: how far to the right it is, and which
    /// way it runs as seen from the road, in radians.
    pub fn boardwalk(self, s: f32) -> Option<(f32, f32)> {
        if self != Road::BeachBoulevard || !(COVE..COVE_END).contains(&s) {
            return None;
        }
        static LINE: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
        let line = LINE.get_or_init(|| {
            // Follows a straight line while the road turns away underneath it.
            const PARTS: usize = 16;
            let step = 1.0 / PARTS as f64;
            let (mut x, mut way) = (FORK, 0.0_f64);
            let mut line = Vec::new();
            for i in 0..=(COVE_END - COVE) as usize * PARTS {
                if i % PARTS == 0 {
                    line.push((x as f32, way as f32));
                }
                let bend = self.curvature(COVE + (i as f64 * step) as f32) as f64;
                x += f64::from((way as f32).tangent()) * (1.0 - bend * x) * step;
                way -= bend * step;
            }
            line
        });
        let at = s - COVE;
        let i = (at as usize).min(line.len() - 2);
        let (a, b, t) = (line[i], line[i + 1], at - i as f32);
        Some((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
    }

    /// The barrier on one side (-1 or 1): how far from the middle it is, and which way it
    /// runs as seen from the road, in radians.
    pub fn wall(self, side: f32, s: f32) -> (f32, f32) {
        if self == Road::PuttPalace {
            // As far as anything of the hole goes. The walls in it are up to `putt.rs`.
            let (left, right) = putt::hole_at(s).across;
            return (if side > 0.0 { right } else { -left }, 0.0);
        }
        if self.is_meet() {
            return (meet::HALF, 0.0);
        }
        if self == Road::QuarryDrop && side > 0.0 {
            return (quarry::EDGE, 0.0);
        }
        if self == Road::ShortGame {
            let (edge, widens) = dirt::wall(side, s);
            return (edge, (widens * side.sign()).arctangent());
        }
        if self == Road::BunkerHill {
            return (motocross::HALF, 0.0);
        }
        if side > 0.0 {
            if let Some((x, way)) = self.boardwalk(s) {
                let edge = x + PLANKS.1 / way.cosine();
                if edge > HALF_ROAD {
                    return (edge, way);
                }
            }
        }
        (HALF_ROAD, 0.0)
    }

    /// On which side the nearer barrier is, -1 or 1. In the Short Game both can be on the same side of the middle, where they
    /// lead off the oval.
    pub fn side(self, x: f32, s: f32) -> f32 {
        if self == Road::ShortGame { (x - (self.wall(1.0, s).0 - self.wall(-1.0, s).0) / 2.0).sign() } else { x.sign() }
    }

    /// Keeps a place this far away from the barriers.
    pub fn keep_in(self, x: f32, s: f32, room: f32) -> f32 {
        let (at, on) = self.settle(x, s, 0.0);
        if on != s {
            return x + (self.keep_in(at, on, room) - at);
        }
        x.clamp(room - self.wall(-1.0, s).0, self.wall(1.0, s).0 - room)
    }

    /// Whether the sides of the road are sand.
    pub fn is_sandy(self) -> bool {
        self == Road::BeachBoulevard
    }

    pub fn ground(self, x: f32, s: f32) -> Ground {
        if self == Road::QuarryDrop {
            return quarry::ground(x, s);
        }
        if self == Road::MovieStudio {
            return studio::ground(x, s);
        }
        if self == Road::FinalApproach {
            return airport::ground(x, s);
        }
        if self.is_downs() {
            return dirt::ground(self, x, s);
        }
        if self == Road::BunkerHill {
            return motocross::ground(x, s);
        }
        // Felt holds a tire as well as a road does.
        if x.abs() <= SHOULDER || self == Road::PuttPalace || self.is_meet() {
            return Ground::Road;
        }
        if x > 0.0 {
            if let Some((line, way)) = self.boardwalk(s) {
                if (x - line) * way.cosine() > -PLANKS.0 {
                    return Ground::Planks;
                }
            }
        }
        if self.is_sandy() { Ground::Sand } else { Ground::Gravel }
    }

    /// The worst of what is under a car's wheels.
    pub fn under(self, x: f32, s: f32, half_width: f32) -> Ground {
        let half = half_width * 0.5;
        self.ground(x - half, s).max(self.ground(x + half, s))
    }

    /// How high the ground is there, above the surface that everything is measured from.
    pub fn floor(self, x: f32, s: f32) -> f32 {
        match self {
            Road::QuarryDrop => quarry::floor(x, s),
            Road::MovieStudio | Road::Downhill | Road::FinalApproach => studio::floor(self, x, s),
            Road::DivotDowns | Road::ShortGame => dirt::floor(x, s),
            Road::BunkerHill => motocross::floor(x, s),
            _ => 0.0,
        }
    }

    /// How steep that is, across and along.
    pub fn slope(self, x: f32, s: f32) -> (f32, f32) {
        match self {
            Road::QuarryDrop => quarry::slope(x, s),
            Road::MovieStudio | Road::Downhill | Road::FinalApproach => studio::slope(self, x, s),
            Road::DivotDowns | Road::ShortGame => dirt::slope(x, s),
            Road::BunkerHill => motocross::slope(x, s),
            _ => (0.0, 0.0),
        }
    }

    /// Whether cars and balls can leave the ground here, because it is not the same height everywhere.
    pub fn hilly(self) -> bool {
        matches!(self, Road::QuarryDrop | Road::MovieStudio | Road::Downhill | Road::FinalApproach | Road::DivotDowns | Road::ShortGame | Road::BunkerHill)
    }

    /// Whether cars can be turned over here. On felt they are too slow for that, and only lean.
    pub fn tumbles(self) -> bool {
        self != Road::PuttPalace
    }

    /// Whether the ground closer than this is anything but level with the road.
    pub(crate) fn is_uneven(self, x: f32, s: f32, reach: f32) -> bool {
        match self {
            Road::QuarryDrop => x < quarry::SIDE + reach && quarry::JUMPS.iter().any(|j| s > j.from - reach && s < j.land + reach),
            Road::DivotDowns | Road::ShortGame => dirt::is_uneven(s, reach),
            Road::BunkerHill => true,
            _ => self.ramps().iter().any(|r| x.abs() < studio::SIDES.1 + reach && s > r.lip - r.long - reach && s < r.lip + r.back + reach),
        }
    }

    /// The end of the ledge or ramp that whatever went from one of these places to the other has just left.
    pub fn over_lip(self, x: f32, from: f32, to: f32) -> Option<f32> {
        match self {
            Road::QuarryDrop => quarry::over_lip(x, from, to).map(|j| j.lip),
            Road::MovieStudio | Road::Downhill | Road::FinalApproach => studio::over_lip(self, x, from, to),
            Road::DivotDowns | Road::ShortGame => dirt::over_lip(from, to),
            Road::BunkerHill => motocross::over_lip(from, to),
            _ => None,
        }
    }

    /// Whether there is a row of bumps, one right after the other.
    pub(crate) fn has_whoops(self, s: f32) -> bool {
        self == Road::BunkerHill && (motocross::WHOOPS.0..motocross::WHOOPS.1).contains(&self.lap(s))
    }

    /// What pulls down whatever is in the air there, m/s^2.
    pub fn gravity(self, s: f32) -> f32 {
        if self == Road::MovieStudio { studio::gravity(s) } else { GRAVITY }
    }

    /// How much faster something there gets along the road than it moves: on the inside of
    /// a bend there is less way to go.
    pub fn gain(self, x: f32, s: f32) -> f32 {
        1.0 / (1.0 - self.curvature(s) * x).max(0.2)
    }
}

impl Ground {
    /// Share of the grip of dry asphalt.
    pub fn grip(self) -> f32 {
        match self {
            Ground::Road => 1.0,
            Ground::Planks => 0.92,
            Ground::Snow => 0.84,
            Ground::Gravel => 0.8,
            Ground::Sand => 0.66,
            Ground::Packed => 0.8,
            Ground::Loose => 0.68,
        }
    }

    /// How hard it slows down a car at this speed, m/s^2.
    pub fn drag(self, speed: f32) -> f32 {
        match self {
            Ground::Road | Ground::Snow | Ground::Packed => 0.0,
            // They rattle and give.
            Ground::Planks => (speed - 45.0).max(0.0) * 0.12,
            Ground::Gravel => (speed - 18.0).max(0.0) * 1.2,
            Ground::Sand => (speed - 13.0).max(0.0) * 1.7,
            // It takes something to push it aside, but nobody gets stuck.
            Ground::Loose => 0.5,
        }
    }
}
