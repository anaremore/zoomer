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
const BROKEN: u8 = 70;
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

    /// The car takes damage from a hit.
    pub(crate) fn wear(&mut self, blow: Blow, events: &mut Vec<Event>) {
        if self.harm == Harm::Off {
            return;
        }
        let before = self.car.damage;
        self.car.damage.take(&blow, self.car.kind.spec().crash_speed, self.harm);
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

    /// What the player on foot can repair from here: what matters first, and then
    /// whatever is nearest.
    pub fn work_at_hand(&self) -> Option<Part> {
        let w = self.foot.as_ref().filter(|w| w.act == Act::Free && w.y < 0.2)?;
        let damage = &self.car.damage;
        if damage.is_whole() {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A car alone on a straight road.
    fn alone(kind: CarKind) -> World {
        let mut w = World::with_mode(3, 50.0, Mode::Race).with_car(kind);
        w.phase = Phase::Playing;
        w.invulnerable = 0.0;
        w.loose.clear();
        w.renumber();
        w.taken.fill(true);
        (w.car.x, w.car.s) = (lane_x(3), 1000.0);
        w
    }

    fn blow(at: (f32, f32), from: (f32, f32), share: f32) -> Blow {
        Blow { lost: share * CarKind::Coupe.spec().crash_speed, at, from }
    }

    fn after(blows: &[Blow]) -> Damage {
        let mut d = Damage::default();
        for b in blows {
            d.take(b, CarKind::Coupe.spec().crash_speed, Harm::Normal);
        }
        d
    }

    #[test]
    fn where_a_hit_lands_decides_what_breaks() {
        for (at, from, panel, part) in [
            ((0.1, 1.0), (0.0, 1.0), Part::Nose, Part::Engine),
            ((-0.8, 1.0), (0.0, 1.0), Part::Nose, Part::Steering),
            ((0.0, -1.0), (0.0, -1.0), Part::Tail, Part::Drivetrain),
            ((-1.0, 0.7), (-1.0, 0.0), Part::Left, Part::FrontLeft),
            ((1.0, 0.7), (1.0, 0.0), Part::Right, Part::FrontRight),
            ((-1.0, -0.7), (-1.0, 0.0), Part::Left, Part::RearLeft),
            ((1.0, -0.7), (1.0, 0.0), Part::Right, Part::RearRight),
        ] {
            let d = after(&[blow(at, from, 0.99)]);
            for p in Part::ALL {
                assert_eq!(d.level(p) > 0, p == panel || p == part, "{at:?}: {p:?} {d:?}");
            }
            assert!(d.step(part) == 1 && d.step(panel) == 2, "{d:?}");
        }
    }

    #[test]
    fn small_hits_are_forgiven_and_big_ones_break_one_thing() {
        let nose = |share| blow((0.0, 1.0), (0.0, 1.0), share);
        assert!(after(&[nose(0.15); 50]).is_whole());
        let scuffed = after(&[nose(0.3); 3]);
        assert!(scuffed.step(Part::Engine) == 0 && scuffed.step(Part::Nose) == 1, "{scuffed:?}");
        // The worst there is breaks the engine, but doesn't stop the car, and nor does
        // the next one.
        let d = after(&[nose(9.0)]);
        assert!(d.broken() == 1 && !d.is_stuck(), "{d:?}");
        assert!(after(&[nose(1.2), nose(9.0)]).step(Part::Engine) == 2);
        assert!(!after(&[nose(1.2), nose(9.0)]).is_stuck());
        assert!(after(&[nose(9.0); 2]).is_stuck());
    }

    #[test]
    fn a_heavy_car_takes_more_than_a_light_one() {
        // The same car in front of each, standing still.
        let level = |kind: CarKind| {
            let mut w = alone(kind);
            w.car.speed = 32.0;
            let own = w.own(1);
            let body = Body { s: w.car.s + 12.0, vs: 0.0, vx: 0.0, mass: 1.4, half_length: 2.2, half_width: 0.95, ..w.car.body() };
            w.abandon(own, body, Damage::default());
            for _ in 0..TICK_RATE {
                w.step(Input { throttle: 1.0, ..Input::default() }, &mut Vec::new());
            }
            w.car.damage.level(Part::Nose) + w.car.damage.level(Part::Engine)
        };
        let (cart, coupe, bus) = (level(CarKind::GolfCart), level(CarKind::Coupe), level(CarKind::Bus));
        assert!(bus == 0 && coupe > 20 && cart > coupe, "{cart} {coupe} {bus}");
    }

    #[test]
    fn walls_take_a_tire_and_golf_takes_nothing() {
        let mut w = alone(CarKind::Coupe);
        (w.car.speed, w.car.yaw, w.car.x) = (45.0, 0.45, 8.0);
        let mut events = Vec::new();
        for _ in 0..TICK_RATE {
            w.step(Input::default(), &mut events);
        }
        assert!(w.car.damage.level(Part::FrontRight) + w.car.damage.level(Part::Steering) > 0, "{:?}", w.car.damage);
        assert!(events.iter().any(|e| matches!(e, Event::Struck(b) if b.at.0 > 0.8 && b.at.1 > 0.8)), "{events:?}");

        let mut w = World::new(3, 50.0);
        w.phase = Phase::Playing;
        w.taken.fill(true);
        w.loose.clear();
        w.renumber();
        (w.invulnerable, w.car.speed) = (0.0, 70.0);
        w.ball = Ball::resting_at(w.car.x, w.car.s + 30.0);
        let mut events = Vec::new();
        for _ in 0..TICK_RATE {
            w.step(Input { throttle: 1.0, ..Input::default() }, &mut events);
        }
        assert!(events.iter().any(|e| matches!(e, Event::Hit(v) if *v > 50.0)), "{events:?}");
        assert!(w.car.damage.is_whole());
    }

    /// Full gas for a while, keeping to the lane or not: the speed and how far it strayed.
    fn drive(kind: CarKind, parts: &[(Part, u8)], steer: bool) -> (f32, f32) {
        let mut w = alone(kind);
        for &(part, level) in parts {
            w.car.damage.set(part, level);
        }
        w.car.speed = 30.0;
        for i in 0..TICK_RATE * if steer { 25 } else { 1 } {
            w.car.s = 1000.0;
            let off = ((lane_x(3) - w.car.x) * 0.02 - w.car.heading()) * 3.0;
            let input = Input {
                throttle: 1.0,
                steer: if steer { w.car.steer_for(off) } else { 0.0 },
                ..Input::default()
            };
            w.step(input, &mut Vec::new());
            assert!(!steer || i < 480 || (w.car.x - lane_x(3)).abs() < 2.0, "{kind:?} {parts:?} leaves the lane: {:.2}", w.car.x - lane_x(3));
        }
        (w.car.speed, w.car.x - lane_x(3))
    }

    #[test]
    fn each_part_changes_the_driving_in_its_own_way() {
        let (whole, straight) = (drive(CarKind::Coupe, &[], true).0, drive(CarKind::Coupe, &[], false).1);
        assert!(straight.abs() < 0.05, "{straight}");
        for (part, level, at_least, at_most) in [
            (Part::FrontLeft, 80, 0.84, 0.95),
            (Part::RearRight, 80, 0.84, 0.95),
            (Part::Engine, 40, 0.86, 0.96),
            (Part::Engine, 90, 0.7, 0.86),
            (Part::Drivetrain, 80, 0.6, 0.8),
            (Part::Steering, 80, 0.97, 1.01),
            (Part::Nose, 100, 0.999, 1.001),
        ] {
            let share = drive(CarKind::Coupe, &[(part, level)], true).0 / whole;
            println!("{part:?} at {level}: {:.0}% of {whole:.0} m/s", share * 100.0);
            assert!((at_least..at_most).contains(&share), "{part:?} at {level} does {share:.2}");
        }
        for (part, way) in [(Part::FrontLeft, -1.0), (Part::FrontRight, 1.0), (Part::RearLeft, -1.0), (Part::RearRight, 1.0), (Part::Steering, 1.0)] {
            let off = drive(CarKind::Coupe, &[(part, 80)], false).1 * way;
            println!("{part:?} strays {off:.2} m in a second");
            assert!((0.25..2.5).contains(&off), "{part:?} strays {off:.2} m");
        }
        let mut d = Damage::default();
        d.set(Part::Steering, 80);
        d.bent_left = true;
        assert!(d.tug(Harm::Normal) < 0.0);
        d.set(Part::Steering, 0);
        assert!(d.is_whole());
    }

    #[test]
    fn any_two_broken_parts_leave_a_car_that_drives() {
        for kind in CarKind::EVERY {
            for (i, &a) in Part::ALL.iter().enumerate() {
                for &b in &Part::ALL[i..] {
                    let (speed, _) = drive(kind, &[(a, 95), (b, 95)], true);
                    assert!(speed > 0.38 * kind.spec().top_speed, "{kind:?} with {a:?} and {b:?}: {speed:.0} m/s");
                }
            }
        }
        let mut d = Damage::default();
        for part in [Part::FrontLeft, Part::RearLeft, Part::Steering] {
            d.set(part, 100);
        }
        assert!(!d.is_stuck());
        d.set(Part::Drivetrain, 100);
        assert!(d.is_stuck(), "that is a pile");
        let mut d = Damage::default();
        d.set(Part::Engine, 100);
        assert!(d.is_stuck());
    }

    #[test]
    fn the_round_decides_how_easily_cars_break() {
        let crash = |harm: Harm| {
            let mut w = alone(CarKind::Coupe).with_harm(harm);
            let own = w.own(1);
            w.car.speed = 45.0;
            let body = Body { s: w.car.s + 12.0, vs: 0.0, vx: 0.0, mass: 4.0, half_length: 2.2, half_width: 0.95, ..w.car.body() };
            w.abandon(own, body, Damage::default());
            for _ in 0..TICK_RATE {
                w.step(Input { throttle: 1.0, ..Input::default() }, &mut Vec::new());
            }
            (w.crashes, w.car.damage)
        };
        let [off, normal, brutal] = Harm::ALL.map(crash);
        assert!(off.0 == 1 && normal.0 == 1 && brutal.0 == 1, "a crash is a crash: {off:?} {normal:?} {brutal:?}");
        assert!(off.1.is_whole());
        assert!(brutal.1.level(Part::Engine) > normal.1.level(Part::Engine) + 15, "{normal:?} {brutal:?}");
        let mut flat = Damage::default();
        flat.set(Part::FrontLeft, 80);
        assert!(flat.tug(Harm::Brutal) < flat.tug(Harm::Normal) && flat.tug(Harm::Off) == 0.0);
        assert!(flat.limp(1.0, Harm::Brutal).drag > flat.limp(1.0, Harm::Normal).drag);
        for (i, harm) in Harm::ALL.into_iter().enumerate() {
            assert!(harm.index() == i as u8 && Harm::from_index(i as u8) == harm);
        }
        assert_eq!(Harm::from_index(200), Harm::Normal);
    }

    #[test]
    fn the_same_drive_breaks_the_same_things() {
        let play = || {
            let mut w = World::with_mode(9, 50.0, Mode::Race);
            let mut events = Vec::new();
            for i in 0..TICK_RATE * 60 {
                // Badly, on purpose.
                let steer = ((i / 200) as f32 * 1.7).sin();
                w.step(Input { throttle: 1.0, steer, ..Input::default() }, &mut events);
            }
            (w.car.damage, w.car.x.to_bits(), w.car.s.to_bits(), w.car.speed.to_bits(), events.len())
        };
        let first = play();
        assert!(!first.0.is_whole());
        assert_eq!(first, play());
    }
}
