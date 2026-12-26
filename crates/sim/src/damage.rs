//! What breaks on a car, and what that does to how it drives. A hit breaks something in
//! particular, by where it was and how hard: see `Damage::take`. Everything here is
//! worked out from the car alone, so the same hits always give the same car.

use crate::*;

/// Something on a car that can break by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    FrontLeft,
    FrontRight,
    RearLeft,
    RearRight,
    Engine,
    Drivetrain,
    Steering,
    /// Panels, which only look bad.
    Nose,
    Tail,
    Left,
    Right,
}

/// How easily cars break in this match. The same for everyone in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Harm {
    /// Never. Crashes still spin and stop a car.
    Off,
    #[default]
    Normal,
    /// Hits break more, and what is broken is felt more.
    Brutal,
}

impl Harm {
    pub const ALL: [Self; 3] = [Self::Off, Self::Normal, Self::Brutal];

    pub fn index(self) -> u8 {
        self as u8
    }

    /// The usual for anything unknown.
    pub fn from_index(index: u8) -> Self {
        Self::ALL.get(index as usize).copied().unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        ["Off", "Normal", "Brutal"][self as usize]
    }

    /// How hard a hit counts.
    fn hits(self) -> f32 {
        [0.0, 1.0, 1.6][self as usize]
    }

    /// How much of a broken part there is to feel.
    fn felt(self) -> f32 {
        [0.0, 1.0, 1.35][self as usize]
    }
}

pub const PARTS: usize = 11;

/// Damage below these can't be seen or felt, and nobody has to repair it.
const HURT: u8 = 30;
pub(crate) const BROKEN: u8 = 70;
/// The same for panels: dented, hanging loose, gone.
const PANEL: [u8; 3] = [20, 50, 80];
/// Nothing gets worse than this.
pub const WORST: u8 = 100;
/// This many broken parts stop a car, whichever they are.
const PILE: usize = 4;

/// How long the slightest and the worst repair take, whatever the part.
pub const QUICKEST_FIX: f32 = 1.5;
pub const LONGEST_FIX: f32 = 5.0;

impl Part {
    pub const ALL: [Part; PARTS] = [
        Part::FrontLeft,
        Part::FrontRight,
        Part::RearLeft,
        Part::RearRight,
        Part::Engine,
        Part::Drivetrain,
        Part::Steering,
        Part::Nose,
        Part::Tail,
        Part::Left,
        Part::Right,
    ];
    /// In the order of the wheels everywhere else: front first, left before right.
    pub const TIRES: [Part; 4] = [Part::FrontLeft, Part::FrontRight, Part::RearLeft, Part::RearRight];
    pub const PANELS: [Part; 4] = [Part::Nose, Part::Tail, Part::Left, Part::Right];

    pub fn is_panel(self) -> bool {
        self as usize >= Part::Nose as usize
    }

    pub fn is_tire(self) -> bool {
        (self as usize) < Part::Engine as usize
    }

    /// Where it is, to the right and to the front, as shares of half the car's size.
    pub fn place(self) -> (f32, f32) {
        match self {
            Part::FrontLeft => (-1.0, 0.62),
            Part::FrontRight => (1.0, 0.62),
            Part::RearLeft => (-1.0, -0.62),
            Part::RearRight => (1.0, -0.62),
            Part::Engine | Part::Steering | Part::Nose => (0.0, 1.0),
            Part::Drivetrain | Part::Tail => (0.0, -1.0),
            Part::Left => (-1.0, 0.0),
            Part::Right => (1.0, 0.0),
        }
    }

    /// Meters from someone on foot to the part.
    pub fn distance(self, body: &Body, who: &Walker) -> f32 {
        let ((right, forward), at) = (who.from(body), self.place());
        (right - at.0 * body.half_width).long_side(forward - at.1 * body.half_length)
    }

    /// From this far it can be repaired. A long car against a wall has wheels that
    /// nobody can stand beside, so those are reached from the corner.
    pub fn reach(body: &Body) -> f32 {
        REACH.max(body.half_length * 0.5)
    }

    /// Seconds to repair it.
    pub fn fix_seconds(self, level: u8) -> f32 {
        let most = match self {
            Part::Engine => LONGEST_FIX,
            Part::Drivetrain => 4.5,
            Part::Steering => 4.0,
            _ if self.is_panel() => 2.5,
            _ => 3.5,
        };
        QUICKEST_FIX + (most - QUICKEST_FIX) * f32::from(level.min(WORST)) / f32::from(WORST)
    }
}

/// A hit, as seen from the car that took it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blow {
    /// How much speed it cost, m/s.
    pub lost: f32,
    /// Where it landed, to the right and to the front, as shares of half the car's size.
    pub at: (f32, f32),
    /// Which way whatever it hit was.
    pub from: (f32, f32),
}

impl Blow {
    /// `at` is a place on the road, and `from` a direction on it.
    pub(crate) fn on(body: &Body, lost: f32, at: (f32, f32), from: (f32, f32)) -> Self {
        let (sin, cos) = body.yaw.sine_cosine();
        let turn = |(x, s): (f32, f32)| (x * cos - s * sin, x * sin + s * cos);
        let at = turn((at.0 - body.x, at.1 - body.s));
        Self {
            lost,
            at: ((at.0 / body.half_width).clamp(-1.0, 1.0), (at.1 / body.half_length).clamp(-1.0, 1.0)),
            from: turn(from),
        }
    }

    /// The panel it landed on, what is behind that, and what goes next if it was a crash.
    fn parts(&self) -> (Part, Part, Part) {
        let (right, forward) = self.at;
        let tire = |right: bool, front: bool| match (front, right) {
            (true, false) => Part::FrontLeft,
            (true, true) => Part::FrontRight,
            (false, false) => Part::RearLeft,
            (false, true) => Part::RearRight,
        };
        if self.from.1.abs() < self.from.0.abs() {
            let right = self.from.0 > 0.0;
            let panel = if right { Part::Right } else { Part::Left };
            let front = forward >= 0.0;
            return (panel, tire(right, front), if front { Part::Steering } else { Part::Drivetrain });
        }
        if self.from.1 < 0.0 {
            return (Part::Tail, Part::Drivetrain, tire(right > 0.0, false));
        }
        if right.abs() < 0.45 {
            (Part::Nose, Part::Engine, Part::Steering)
        } else {
            (Part::Nose, Part::Steering, tire(right > 0.0, true))
        }
    }
}

/// How broken every part of a car is. Whole numbers, so that everyone who hears of a car
/// knows exactly the same one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Damage {
    /// By `Part`, up to `WORST`.
    levels: [u8; PARTS],
    /// Which way bent steering pulls.
    pub bent_left: bool,
}

impl Damage {
    /// Takes any numbers, and makes sense of them.
    pub fn from_levels(levels: [u8; PARTS], bent_left: bool) -> Self {
        let levels = levels.map(|l| l.min(WORST));
        Self { levels, bent_left: bent_left && levels[Part::Steering as usize] > 0 }
    }

    /// What is left of a vehicle that somebody else wrecked. It still goes, badly.
    pub fn wreck(vehicle: u32) -> Self {
        let mixed = vehicle.wrapping_mul(0x9e37_79b9) >> 7;
        let mut d = Self::default();
        d.set(Part::Engine, 45);
        d.set(Part::TIRES[mixed as usize % 4], 80);
        d.set(Part::PANELS[mixed as usize / 4 % 4], 85);
        d.set(Part::Nose, 55);
        d
    }

    pub fn is_whole(&self) -> bool {
        *self == Self::default()
    }

    pub fn level(&self, part: Part) -> u8 {
        self.levels[part as usize]
    }

    pub fn set(&mut self, part: Part, level: u8) {
        self.levels[part as usize] = level.min(WORST);
        if part == Part::Steering && level == 0 {
            self.bent_left = false;
        }
    }

    /// What there is to see and feel of a part: 0 is fine, 1 hurt and 2 broken. Panels
    /// go in three steps: dented, hanging loose, gone.
    pub fn step(&self, part: Part) -> u8 {
        let level = self.level(part);
        let steps: &[u8] = if part.is_panel() { &PANEL } else { &[HURT, BROKEN] };
        steps.iter().filter(|s| level >= **s).count() as u8
    }

    /// How much a part's own trouble is felt, 0..1.
    fn bad(&self, part: Part) -> f32 {
        [0.0, 0.4, 1.0][self.step(part).min(2) as usize]
    }

    /// Whether there is anything to repair.
    pub fn needs_work(&self) -> bool {
        Part::ALL.into_iter().any(|p| self.step(p) > 0)
    }

    /// Whether anything is hurt that changes how the car drives.
    pub fn needs_mechanic(&self) -> bool {
        Part::ALL.into_iter().any(|p| !p.is_panel() && self.step(p) > 0)
    }

    /// How many parts are broken, panels aside.
    pub fn broken(&self) -> usize {
        Part::ALL.into_iter().filter(|p| !p.is_panel() && self.step(*p) == 2).count()
    }

    /// The car won't go any further.
    pub fn is_stuck(&self) -> bool {
        self.level(Part::Engine) >= WORST || self.broken() >= PILE
    }

    /// Whether no part is in a better state than in `other`.
    pub fn covers(&self, other: &Self) -> bool {
        self.levels.iter().zip(&other.levels).all(|(a, b)| a >= b)
    }

    /// The worse of the two, part by part.
    pub fn worse_of(&self, other: &Self) -> Self {
        let levels = std::array::from_fn(|i| self.levels[i].max(other.levels[i]));
        let steering = Part::Steering as usize;
        let from = if self.levels[steering] >= other.levels[steering] { self } else { other };
        Self { levels, bent_left: from.bent_left }
    }

    /// Breaks whatever a hit lands on. A car that crashes at `tough` m/s hardly notices
    /// a quarter of that.
    pub fn take(&mut self, blow: &Blow, tough: f32, harm: Harm) {
        let share = blow.lost / tough * harm.hits();
        let (panel, part, next) = blow.parts();
        let straight = self.level(Part::Steering) == 0;
        let bump = (75.0 * (share - 0.15)).clamp(0.0, 90.0);
        let hit = (48.0 * (share - 0.35)).clamp(0.0, 70.0);
        self.add(panel, bump);
        self.add(part, hit);
        if share > 1.0 {
            self.add(next, hit * 0.5);
        }
        if straight {
            // It pulls to the side that was hit, for as long as it is bent.
            self.bent_left = self.level(Part::Steering) > 0 && blow.at.0 < 0.0;
        }
    }

    fn add(&mut self, part: Part, amount: f32) {
        let before = self.level(part);
        let mut level = (f32::from(before) + amount).min(f32::from(WORST)) as u8;
        if part == Part::Engine && before < BROKEN {
            // It gives fair warning before it dies.
            level = level.min(WORST - 5);
        }
        self.set(part, level);
    }

    /// The engine wears a little from turning too fast.
    pub(crate) fn overrev(&mut self, harm: Harm) {
        if harm != Harm::Off {
            self.add(Part::Engine, 1.0);
        }
    }

    /// What bent steering alone pulls to the right, m/s^2.
    pub(crate) fn bend(&self, harm: Harm) -> f32 {
        self.bad(Part::Steering) * if self.bent_left { -2.4 } else { 2.4 } * harm.felt()
    }

    /// How hard the car pulls to the right by itself, m/s^2.
    pub fn tug(&self, harm: Harm) -> f32 {
        if self.is_whole() {
            return 0.0;
        }
        let flat = |left, right| self.bad(right) - self.bad(left);
        let bent = self.bad(Part::Steering) * if self.bent_left { -2.4 } else { 2.4 };
        (flat(Part::FrontLeft, Part::FrontRight) * 2.0 + flat(Part::RearLeft, Part::RearRight) * 1.2 + bent)
            .clamp(-3.4, 3.4)
            * harm.felt()
    }

    /// What it all does to the driving. `age` is how long the car has been going like
    /// this, which is what misfires and slips go by.
    pub(crate) fn limp(&self, age: f32, harm: Harm) -> Limp {
        if self.is_whole() {
            return Limp::NONE;
        }
        let tires = |a, b| self.bad(a) + self.bad(b);
        let (front, rear) = (tires(Part::FrontLeft, Part::FrontRight), tires(Part::RearLeft, Part::RearRight));
        let (engine, drivetrain) = (self.step(Part::Engine), self.step(Part::Drivetrain));
        let moment = (age * 4.0) as u32;
        let felt = harm.felt();
        // The first half of every quarter of a second is a chance for something to go wrong.
        let trips = |salt: u32, chance: u32| {
            let mixed = (moment ^ salt).wrapping_mul(0x9e37_79b9);
            let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2c1b_3c6d);
            (age * 4.0).fract() < 0.5 && (((mixed >> 12) % 100) as f32) < chance as f32 * felt
        };
        Limp {
            power: 1.0 - [0.0, 0.2, 0.45][engine as usize] * felt,
            misfire: trips(0x51, [0, 10, 30][engine as usize]),
            slip: trips(0xa7, [0, 12, 25][drivetrain as usize]),
            shift: [1.0, 2.5, 4.0][drivetrain as usize],
            top_gear: if drivetrain == 2 { car::TOP_GEAR - 2 } else { car::TOP_GEAR },
            front: 1.0 - 0.16 * front * felt,
            rear: 1.0 - 0.13 * rear * felt,
            drag: 1.3 * (front + rear) * felt,
            tug: self.tug(harm),
            lock: 1.0 - 0.15 * self.bad(Part::Steering) * felt,
        }
    }
}

/// How a damaged car drives, compared to a whole one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Limp {
    pub power: f32,
    /// The engine misses a beat right now.
    pub misfire: bool,
    /// The drivetrain slips right now.
    pub slip: bool,
    /// Gear changes take this many times as long.
    pub shift: f32,
    pub top_gear: i8,
    /// Grip that is left at either end.
    pub front: f32,
    pub rear: f32,
    /// What rolling on the rims costs, m/s^2.
    pub drag: f32,
    /// See `Damage::tug`.
    pub tug: f32,
    /// How far the steering still turns.
    pub lock: f32,
}

impl Limp {
    pub const NONE: Self = Self {
        power: 1.0,
        misfire: false,
        slip: false,
        shift: 1.0,
        top_gear: car::TOP_GEAR,
        front: 1.0,
        rear: 1.0,
        drag: 0.0,
        tug: 0.0,
        lock: 1.0,
    };
}

impl World {
    /// Too badly damaged to go anywhere.
    pub fn disabled(&self) -> bool {
        self.car.damage.is_stuck()
    }

    /// After a crash the car goes nowhere until somebody repairs it, wherever they can get out for that. At a meet it
    /// limps on, unless the engine itself was hit that hard.
    pub(crate) fn break_down(&mut self, events: &mut Vec<Event>) {
        let waits = self.harm != Harm::Off && self.putt.is_none() && self.chase.is_none() && !self.is_meet() && !self.is_set_right();
        if waits && !self.disabled() {
            self.car.damage.set(Part::Engine, WORST);
            events.push(Event::Disabled);
        }
    }

    /// The car takes damage from a hit.
    pub(crate) fn wear(&mut self, blow: Blow, events: &mut Vec<Event>) {
        if self.harm == Harm::Off {
            if self.is_cut_up() {
                self.dent(blow, events);
            }
            return;
        }
        let before = self.car.damage;
        self.car.damage.take(&blow, self.car.kind.spec().crash_speed, self.harm);
        if self.car.kind.is_bike() {
            self.car.damage = self.car.damage.on_two_wheels();
        }
        if self.car.damage == before {
            return;
        }
        events.push(Event::Struck(blow));
        for part in Part::ALL {
            if self.car.damage.step(part) > before.step(part) {
                events.push(Event::Broke(part));
            }
        }
        if self.disabled() && !before.is_stuck() {
            events.push(Event::Disabled);
        }
    }

    /// Only for looks, where nothing breaks for real: the panel that was hit, so that one sees where it went wrong.
    fn dent(&mut self, blow: Blow, events: &mut Vec<Event>) {
        let mut all = self.car.damage;
        all.take(&blow, self.car.kind.spec().crash_speed, Harm::Brutal);
        let mut seen = self.car.damage;
        for panel in Part::PANELS {
            seen.set(panel, all.level(panel));
        }
        if seen != self.car.damage {
            self.car.damage = seen;
            events.push(Event::Struck(blow));
        }
    }

    /// What the player on foot can repair from here: what matters first, and then
    /// whatever is nearest.
    pub fn work_at_hand(&self) -> Option<Part> {
        let w = self.foot.as_ref().filter(|w| w.act == Act::Free && w.y - self.ground(w.x, w.s) < 0.2)?;
        let damage = &self.car.damage;
        if damage.is_whole() {
            return None;
        }
        // Nobody gets at anything while it lies on that.
        if self.is_overturned(self.ride) || self.to_heave(w).is_some() {
            return None;
        }
        let l = self.loose_at(self.ride as usize)?;
        if l.empty.is_none_or(|e| e.keeper.is_some()) || l.body.vx.long_side(l.body.vs) > 1.0 {
            return None;
        }
        let far = |p: Part| p.distance(&l.body, w);
        let order = |p: Part| (p.is_panel(), far(p), WORST - damage.level(p));
        Part::ALL
            .into_iter()
            .filter(|&p| damage.step(p) > 0 && far(p) < Part::reach(&l.body))
            .min_by(|&a, &b| {
                let (a, b) = (order(a), order(b));
                a.0.cmp(&b.0).then(a.1.order(&b.1)).then(a.2.cmp(&b.2))
            })
    }

    /// Carries on with a repair, or lets it slip.
    pub(crate) fn repair(&mut self, busy: bool, events: &mut Vec<Event>) -> bool {
        let part = if busy { self.work_at_hand() } else { None };
        let Some(part) = part else {
            self.fixing = (self.fixing - DT).max(0.0);
            return false;
        };
        if self.mending != Some(part) {
            (self.mending, self.fixing) = (Some(part), 0.0);
        }
        self.fixing += DT / part.fix_seconds(self.car.damage.level(part));
        if self.fixing >= 1.0 {
            (self.mending, self.fixing) = (None, 0.0);
            self.car.damage.set(part, 0);
            self.mend(self.ride, self.car.damage);
            self.mended = self.tick;
            events.push(Event::Mended(part));
            if !self.car.damage.needs_work() {
                events.push(Event::Repaired);
            }
        }
        true
    }
}
