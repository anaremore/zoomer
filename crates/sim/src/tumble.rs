//! Cars that leave the ground crooked: how they turn in the air, what they come down on, and how they get back on
//! their wheels.
//!
//! On the hilly roads a car has a `Tumble` while it is anything but flat on level ground. It is one stiff body on four
//! springs. Whatever touches first pushes back there, and everything else follows from that: which way it turns
//! over a ramp's side, whether it falls back onto its wheels or goes over, and where it comes to rest. Nothing turns it
//! upright by itself. In the air there is only what a driver can really do: turning the wheels and stopping them
//! turns the car a little the other way.
//!
//! `Tilt` and `Tilt::fly` know nothing of cars, and `Hull` is only a list of places that can touch the ground.

use crate::{damage::Blow, exact::Exact, quarry, *};
use std::f32::consts::{FRAC_PI_2, PI};

/// How anything is tilted, and how fast that changes. Without counting how steep the road itself is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tilt {
    /// To the right, and with the nose up. Radians.
    pub roll: f32,
    pub pitch: f32,
    pub rolling: f32,
    pub pitching: f32,
}

impl Tilt {
    /// 1 on its wheels, 0 on its side and -1 on its roof.
    pub fn up(&self) -> f32 {
        self.roll.cosine() * self.pitch.cosine()
    }

    /// Goes on turning as it does. `under` is how fast the road below turns away, by the same two axes.
    pub(crate) fn fly(&mut self, under: (f32, f32), dt: f32) {
        self.roll = wrap(self.roll + (self.rolling - under.0) * dt);
        self.pitch += (self.pitching - under.1) * dt;
    }

    /// As the ground lies there.
    pub fn on(road: Road, x: f32, s: f32, yaw: f32) -> Self {
        let ((dx, ds), (sin, cos)) = (road.slope(x, s), yaw.sine_cosine());
        Self { roll: -(dx * cos - ds * sin).arctangent(), pitch: (dx * sin + ds * cos).arctangent(), ..Self::default() }
    }

    /// Where a place on the body is once that is tilted: to the right, up and ahead. The last is its arm for rolling.
    fn turned(&self, (right, up, ahead): (f32, f32, f32)) -> (f32, f32, f32, f32) {
        let ((sr, cr), (sp, cp)) = (self.roll.sine_cosine(), self.pitch.sine_cosine());
        let (r, u) = (right * cr + up * sr, up * cr - right * sr);
        (r, u * cp + ahead * sp, ahead * cp - u * sp, r * cp)
    }
}

/// What a car does off the level ground.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tumble {
    pub tilt: Tilt,
    /// How high the middle of its weight is, by the road's own surface.
    pub high: f32,
    /// How much of its weight the wheels carry, 0..1.
    pub load: f32,
    /// Its bodywork is on the ground.
    pub scrapes: bool,
    /// Where the front wheels were turned, and how fast the wheels ran as a share of the road's speed. Changing
    /// that in the air turns the car.
    held: (f32, f32),
    /// What its bodywork hit the ground with in the last step.
    pub(crate) hit: Option<Blow>,
}

/// How a car swings on its springs, 1/s, how soon that is over, and how far they give before it hits the stops (m).
const SPRING: f32 = 15.0;
const SETTLES: f32 = 0.55;
const TRAVEL: f32 = 0.10;
/// How much of the speed it comes down with it bounces up again: on its wheels, and on bare metal.
const BOUNCE: (f32, f32) = (0.12, 0.18);
/// Metal on the road. Where nothing weighs much it bites as well as anywhere, or a slide would never end there.
const SCRAPE: f32 = 0.78;
/// How soon a car stops going round on its bodywork: what it loses at any rate, rad/s^2, and more the faster it is, 1/s.
const GRINDS: (f32, f32) = (1.2, 1.2);
/// How much of what drags at a corner turns the car round. With all of it, one corner after the other would keep it going.
const LEVERS: f32 = 0.2;
/// More tilted than this no wheel springs or grips any more, and it is only something to lie on.
const WHEELS: f32 = 0.45;
/// How hard one that stands on an edge starts to go over the way it leans, rad/s^2.
const TOPPLES: f32 = 1.5;
/// Up to here somebody could still balance it on two wheels.
const BALANCED: f32 = 0.66;
/// How slow one that stands on the edge below its doors is when it comes back down onto its wheels, m/s, how hard that
/// starts, rad/s^2, and how fast it gets, rad/s.
const RIGHTS: (f32, f32, f32) = (6.0, 9.0, 1.6);
/// How soon a car stops rocking on its bodywork, 1/s.
const ROCKS: f32 = 1.6;
/// Bodywork gives way, so that only this share of a hit turns the car over, and never faster than this, rad/s.
const DENTS: f32 = 0.34;
const HURLED: f32 = 4.5;
/// Tires that are shoved aside dig in, which tips the car the way it is shoved: radians for each meter. In a head-on
/// crash the tail comes up by the second.
const TRIPS: (f32, f32) = (0.085, 0.055);
/// How high barriers are.
pub(crate) const BARRIER: f32 = 0.9;
/// Leaning no further than this, radians, and no faster than that, rad/s, all four wheels stay down.
const CALM: (f32, f32) = (0.08, 0.7);
/// Pulled less than this, m/s^2, nobody sees it lean.
const GENTLE: f32 = 0.5;
/// What the hands on the wheel and the feet on the pedals can change in the air, rad/s, and how quickly.
const HANDS: (f32, f32) = (0.40, 0.45);
const QUICK: f32 = 5.0;
/// The wind lifts or lowers the nose towards where the car is going, as it turns it sideways: how hard, how soon that is
/// over, how far it gets (radians), and the speed from which it is this strong. It does nothing about rolling over.
const WIND: (f32, f32, f32, f32) = (5.0, 2.6, 0.14, 20.0);
/// How fast a slow car slides off a ledge that part of it still hangs over, m/s.
const SLIDES: f32 = 7.0;
/// Below this share of the usual weight a crest lets go of the car.
const FLOATS: f32 = 0.15;
/// A police car that lies there and slides no faster than this is as good as crashed, m/s.
const SLOW: f32 = 6.0;
/// Hitting the ground any slower than this (m/s) breaks nothing.
const HARMLESS: f32 = 2.5;

/// The places of a car that can touch the ground, from the middle of its weight, and how hard it is to turn.
struct Hull {
    /// How high the middle of its weight is on its wheels.
    middle: f32,
    /// To the right and ahead, and the share of the weight on it.
    wheels: [(f32, f32, f32); 4],
    /// To the right, up and ahead.
    corners: [(f32, f32, f32); 8],
    /// Rolling, pitching and spinning, for each tonne.
    heavy: (f32, f32, f32),
}

impl Hull {
    fn of(spec: &CarSpec) -> Self {
        let (wide, long, middle) = (spec.half_width, spec.half_length, middle(spec));
        let base = long * 1.24;
        let (front, rear, track) = (base * (1.0 - spec.front), -base * spec.front, wide * 0.88);
        let (sill, roof) = (0.25 * spec.height - middle, spec.height - middle);
        let square = (spec.height * 0.5).squared();
        let corner = |x: f32, up: f32, ahead: f32| (x * wide, up, ahead * long);
        Self {
            middle,
            wheels: [
                (-track, front, spec.front / 2.0),
                (track, front, spec.front / 2.0),
                (-track, rear, (1.0 - spec.front) / 2.0),
                (track, rear, (1.0 - spec.front) / 2.0),
            ],
            corners: [
                corner(-1.0, sill, 0.95), corner(1.0, sill, 0.95), corner(-1.0, sill, -0.95), corner(1.0, sill, -0.95),
                corner(-0.92, roof, 0.35), corner(0.92, roof, 0.35), corner(-0.92, roof, -0.6), corner(0.92, roof, -0.6),
            ],
            heavy: ((wide * wide + square) / 3.0, (long * long + square) / 3.0, (wide * wide + long * long) / 3.0),
        }
    }
}

/// How high the middle of a car's weight is on its wheels. What is heavy in a tall one is down at its floor.
pub fn middle(spec: &CarSpec) -> f32 {
    (spec.height * car::MIDDLE).min(spec.half_width * 0.55)
}

/// How high the middle of a car's weight is over whatever it lies on, however it lies.
pub fn rests(spec: &CarSpec, up: f32) -> f32 {
    let (middle, flat) = (middle(spec), up.abs());
    (if up > 0.0 { middle } else { spec.height - middle }) * flat + spec.half_width * (1.0 - flat).squared()
}

/// Something that touches the ground: where it is from the middle, its arm for rolling, how fast the ground
/// rises there, how steep that is across the road, and how fast it should leave.
#[derive(Clone, Copy, Default)]
struct Touch {
    at: (f32, f32, f32),
    arm: f32,
    climb: f32,
    steep: f32,
    leaves: f32,
    metal: bool,
    /// A wheel or the sill above it.
    low: bool,
    came: f32,
    push: f32,
}

/// How far to the right and ahead the ground that a car lies on begins, from under the middle of its weight. Nothing if
/// that is in between.
fn off_support(on: &[Touch]) -> (f32, f32) {
    let n = on.len().max(1) as f32;
    let mut p = on.iter().fold((0.0, 0.0), |p, c| (p.0 + c.at.0 / n, p.1 + c.at.2 / n));
    for _ in 0..8 {
        let toward = |c: &Touch| c.at.0 * p.0 + c.at.2 * p.1;
        let Some(c) = on.iter().min_by(|a, b| toward(a).order(&toward(b))) else { break };
        let d = (c.at.0 - p.0, c.at.2 - p.1);
        let share = (-(p.0 * d.0 + p.1 * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-6)).clamp(0.0, 1.0);
        p = (p.0 + d.0 * share, p.1 + d.1 * share);
    }
    p
}

/// Everything that moves in a step.
struct Motion {
    side: f32,
    forward: f32,
    rise: f32,
    /// Against the road below.
    rolling: f32,
    pitching: f32,
    spin: f32,
}

impl Motion {
    /// How fast a place goes up.
    fn lifts(&self, at: (f32, f32, f32), arm: f32) -> f32 {
        self.rise + self.pitching * at.2 - self.rolling * arm
    }

    /// Pushed up at a place, and to the right and ahead there. For each tonne.
    fn push(&mut self, at: (f32, f32, f32), arm: f32, up: f32, (right, ahead): (f32, f32), heavy: (f32, f32, f32)) {
        self.rise += up;
        self.side += right;
        self.forward += ahead;
        self.rolling += (right * at.1 - up * arm) / heavy.0;
        self.pitching += (up * at.2 - ahead * at.1) / heavy.1;
        self.spin += (right * at.2 - ahead * at.0) / heavy.2;
    }
}

impl Tumble {
    /// Only leaning on its springs, with all four wheels down.
    pub fn is_calm(&self) -> bool {
        self.load >= 1.0 && !self.scrapes && self.tilt.roll.abs().max(self.tilt.pitch.abs()) < CALM.0
    }
}

impl Car {
    /// Somebody else's, of which only its height and tilt are known.
    pub fn tilted(mut self, y: f32, tilt: Tilt) -> Self {
        self.fall.y = y;
        let high = y + rests(&self.kind.spec(), tilt.up());
        self.tumble = Some(Tumble { tilt, high, scrapes: tilt.up() < 0.5, ..Tumble::default() });
        self
    }

    /// Whether it lies on its side or roof, so that no wheel does anything.
    pub fn is_overturned(&self) -> bool {
        self.tumble.is_some_and(|t| t.scrapes && t.tilt.up() < 0.5)
    }

    /// How much of the car its wheels carry, 0..1.
    pub fn grounded(&self) -> f32 {
        self.tumble.map_or(1.0, |t| t.load)
    }

    /// Up in the air at this height, going up this fast, as it was.
    pub(crate) fn thrown_up(&mut self, y: f32, rise: f32) {
        if let Some(t) = &mut self.tumble {
            t.high += y - self.fall.y;
        }
        self.fall = Fall { y, rise };
    }

    /// A hit at this height that changed how fast it goes to its right and ahead also turns it over: from the side it
    /// tips, and head-on its tail comes up.
    pub(crate) fn jolt(&mut self, (side, ahead): (f32, f32), high: f32) {
        let spec = self.kind.spec();
        if self.kind.is_bike() || self.fall.y < 0.0 {
            return;
        }
        let hull = Hull::of(&spec);
        // Nothing meets it higher than it reaches itself, and hardly ever at the very top.
        let up = high.min(spec.height) * 0.6 - hull.middle;
        let trips = if self.grounded() > 0.3 { TRIPS } else { (0.0, 0.0) };
        let rolling = side * (up / hull.heavy.0 * DENTS + trips.0);
        let pitching = -ahead * up / hull.heavy.1 * DENTS - ahead.min(0.0).abs() * trips.1;
        if rolling.abs().max(pitching.abs()) < 0.02 {
            return;
        }
        let up = self.tumble.map_or(1.0, |t| t.tilt.up());
        let high = self.fall.y + rests(&spec, up);
        let t = self.tumble.get_or_insert(Tumble { high, load: 1.0, held: (0.0, 1.0), ..Tumble::default() });
        t.tilt.rolling = (t.tilt.rolling + rolling).clamp(-HURLED, HURLED);
        t.tilt.pitching = (t.tilt.pitching + pitching).clamp(-HURLED, HURLED);
    }

    /// The same for a change across and along the road.
    pub(crate) fn jolt_on_road(&mut self, (x, s): (f32, f32), high: f32) {
        let (sin, cos) = self.heading().sine_cosine();
        self.jolt((x * cos - s * sin, x * sin + s * cos), high);
    }

    /// What its turning over adds to the speed of whoever falls out of it: across, along and up.
    pub(crate) fn flings(&self) -> (f32, f32, f32) {
        let Some(t) = self.tumble else { return (0.0, 0.0, 0.0) };
        let (sin, cos) = self.heading().sine_cosine();
        let (side, ahead) = (t.tilt.rolling.clamp(-6.0, 6.0) * 0.9, -t.tilt.pitching.clamp(-6.0, 6.0) * 0.9);
        (side * cos + ahead * sin, ahead * cos - side * sin, (t.tilt.rolling.abs() + t.tilt.pitching.abs()).min(5.0) * 0.5)
    }

    /// `Car::roll` with all four wheels on level ground, where the body only leans on its springs. They do the same as in
    /// `tumble`, for next to nothing, and change nothing about how the car drives.
    fn sway(&mut self, under: (f32, f32), input: Input, boosting: bool, road: Road, harm: Harm, weather: Weather, dt: f32) -> Option<Blow> {
        let was = self.body();
        let blow = self.roll(input, boosting, road, harm, weather, dt);
        let on = self.body();
        let turns = road.curvature(was.s) * was.vs / (1.0 - road.curvature(was.s) * was.x);
        // What the tires did. A barrier isn't at the bottom of the car.
        let pull = if blow.is_some() { (0.0, 0.0) } else { (on.vx - was.vx + turns * was.vs * dt, on.vs - was.vs - turns * was.vx * dt) };
        let gentle = pull.0.abs().max(pull.1.abs()) < GENTLE * dt;
        if gentle && self.tumble.is_none() {
            return blow;
        }
        let spec = self.kind.spec();
        let (wide, long, middle) = (spec.half_width, spec.half_length, middle(&spec));
        let square = (spec.height * 0.5).squared();
        let heavy = ((wide * wide + square) / 3.0, (long * long + square) / 3.0);
        let stands = ((wide * 0.88).squared() / heavy.0, (long * 1.24).squared() * spec.front * (1.0 - spec.front) / heavy.1);
        let level = Tilt { rolling: under.0, pitching: under.1, ..Tilt::default() };
        let mut t = self.tumble.unwrap_or(Tumble { tilt: level, held: (0.0, 1.0), ..Tumble::default() });
        let (sin, cos) = was.yaw.sine_cosine();
        let (mut rolling, mut pitching) = (t.tilt.rolling - under.0, t.tilt.pitching - under.1);
        rolling -= (pull.0 * cos - pull.1 * sin) * middle / heavy.0;
        pitching += (pull.0 * sin + pull.1 * cos) * middle / heavy.1;
        rolling -= SPRING * (SPRING * t.tilt.roll + 2.0 * SETTLES * rolling) * stands.0 * dt;
        pitching -= SPRING * (SPRING * t.tilt.pitch + 2.0 * SETTLES * pitching) * stands.1 * dt;
        (t.tilt.rolling, t.tilt.pitching) = (rolling + under.0, pitching + under.1);
        t.tilt.fly(under, dt);
        (t.high, t.load, t.scrapes, t.hit) = (middle, 1.0, false, None);
        let still = t.tilt.roll.abs().max(t.tilt.pitch.abs()) < 0.002 && rolling.abs().max(pitching.abs()) < 0.02;
        self.tumble = if gentle && still { None } else { Some(t) };
        blow
    }

    /// `Car::roll` for a car on ground that goes up and down, in the air, and on whatever side it comes down.
    pub(crate) fn tumble(&mut self, input: Input, boosting: bool, road: Road, harm: Harm, weather: Weather, dt: f32) -> Option<Blow> {
        let (was, before) = (self.body(), self.fall);
        let bend = road.curvature(was.s);
        let along = was.vs / (1.0 - bend * was.x);
        let weight = road.gravity(was.s) + road.crest(was.s) * along * along;
        let usual = road.gravity(was.s);
        let reach = was.half_length + 1.0;
        let (sin, cos) = was.yaw.sine_cosine();
        // The road turns below a car that goes over a crest.
        let turns = road.crest(was.s) * along;
        let under = (turns * sin, turns * cos);
        let spec = self.kind.spec();
        let calm = self.tumble.is_none_or(|t| {
            let fast = (t.tilt.rolling - under.0).abs().max((t.tilt.pitching - under.1).abs());
            t.is_calm() && fast < CALM.1 && (t.high - middle(&spec)).abs() < 0.01 && before.rise.abs() < 0.08
        });
        // On felt that knows itself how high the car is, and slow as it is nothing turns it over there.
        let felt = !road.tumbles();
        if felt || calm && before.y < 0.05 && weight > FLOATS * usual && !road.is_uneven(was.x, was.s, reach) {
            if !felt {
                self.fall = Fall::default();
            }
            return self.sway(under, input, boosting, road, harm, weather, dt);
        }
        let hull = Hull::of(&spec);
        let mut t = match self.tumble {
            Some(t) => t,
            None => {
                let tilt = if before.y > road.floor(was.x, was.s) + 0.06 { Tilt::default() } else { Tilt::on(road, was.x, was.s, was.yaw) };
                let tilt = Tilt { rolling: under.0, pitching: under.1, ..tilt };
                Tumble { tilt, high: before.y + rests(&spec, tilt.up()), load: 1.0, scrapes: false, held: (0.0, 1.0), hit: None }
            }
        };

        // What the tires would do with all of the weight on them, and what happens without any.
        let mut blow = self.roll(input, boosting, road, harm, weather, dt);
        let on = self.body();
        let load = t.load;
        let mut b = Body {
            vx: was.vx - bend * was.vs * along * dt,
            vs: was.vs + bend * was.vx * along * dt,
            yaw: wrap(was.yaw + (was.spin - bend * along) * dt),
            ..was
        };
        // A barrier isn't at the bottom of the car.
        let load_on = if blow.is_some() { 0.0 } else { load };
        let tires = ((on.vx - b.vx) * load_on, (on.vs - b.vs) * load_on);
        let free = if t.scrapes { 0.0 } else { 1.0 - load };
        if blow.is_some() {
            b = on;
        } else {
            // In the air the driver can lean a little, and the car turns its nose to where it is going.
            b.vx += tires.0 + input.steer.clamp(-1.0, 1.0) * quarry::LEAN * free * dt;
            b.vs += tires.1;
            let off = wrap(was.yaw - b.vx.angle_over(b.vs)).sine();
            let home = if was.vs > 8.0 { off * 7.0 } else { 0.0 };
            b.spin += (on.spin - was.spin) * load - (was.spin * 3.0 + home) * free * dt;
            b.yaw = wrap(b.yaw + wrap(on.yaw - b.yaw) * load);
            b.x = was.x + b.vx * dt;
            b.s = (was.s + b.vs / (1.0 - bend * b.x) * dt).clamp(ROAD_START, road.end());
        }
        let moves = self.speed.abs() > 0.3 || input.throttle.max(input.brake) > 0.02 && !input.handbrake;
        if moves {
            // `roll` only knows how steep the road itself is.
            b.vs -= car::G * road.slope(b.x, b.s).1 * load * dt;
        }
        if t.scrapes {
            b.vs -= car::G * road.climb(b.s) * (1.0 - load) * dt;
        }
        if road == Road::QuarryDrop
            && let Some((n, over)) = quarry::cliff(b.x, before.y, b.s, (b.reach((1.0, 0.0)), b.reach((0.0, 1.0))))
        {
            let (lost, at) = b.off_plane((-n.0, -n.1), (n.1, n.0), over.min(if was.vs.long_side(was.vx) < 8.0 { SLIDES * dt } else { quarry::AWAY }));
            if blow.is_none_or(|b| b.lost < lost) {
                blow = Some(Blow::on(&b, lost, at, (-n.0, -n.1)));
            }
        }
        if t.load < 1.0 && road == Road::QuarryDrop && let Some(n) = quarry::edge(b.x, before.y, b.s, was.half_length) {
            // Its middle is still over the ledge, but most of it hangs over the edge, and it slides off.
            (b.x, b.s) = (b.x + n.0 * SLIDES * dt, b.s + n.1 * SLIDES * dt);
            (b.vx, b.vs) = (if n.0 > 0.0 { b.vx.max(1.0) } else { b.vx }, if n.1 > 0.0 { b.vs.max(1.0) } else { b.vs });
        } else if road.floor(b.x, b.s) > before.y + 2.0 * quarry::STEP {
            // Into the rock faster than it was pushed out of it.
            (b.x, b.s) = (was.x, was.s);
        }

        // Hands and feet.
        let feet = if input.brake > 0.1 || input.handbrake { 0.0 } else if input.throttle > 0.1 { 1.0 } else { t.held.1 };
        let hands = input.steer.clamp(-1.0, 1.0);
        if free < 0.5 {
            t.held = (hands, 0.6 + 0.4 * input.throttle.clamp(0.0, 1.0));
        } else {
            let share = (QUICK * dt).min(1.0);
            let change = ((hands - t.held.0) * share, (feet - t.held.1) * share);
            t.held = (t.held.0 + change.0, t.held.1 + change.1);
            t.tilt.rolling += change.0 * HANDS.0;
            t.tilt.pitching += change.1 * HANDS.1;
        }

        if load <= 0.0 && !t.scrapes {
            let pace = b.vx.long_side(b.vs);
            let blows = (pace / WIND.3).squared().min(1.0) * dt;
            let to = before.rise.angle_over(pace.max(1.0)).clamp(-WIND.2, WIND.2);
            t.tilt.pitching += ((to - t.tilt.pitch).sine() * WIND.0 - (t.tilt.pitching - under.1) * WIND.1) * blows;
        }

        let (sin, cos) = b.yaw.sine_cosine();
        let along = b.vs / (1.0 - bend * b.x);
        let mut m = Motion {
            side: b.vx * cos - b.vs * sin,
            forward: b.vx * sin + b.vs * cos,
            rise: before.rise - weight * dt,
            rolling: t.tilt.rolling - under.0,
            pitching: t.tilt.pitching - under.1,
            spin: b.spin,
        };
        // Tires pull at the bottom of the car.
        let low = (0.0, -hull.middle * t.tilt.up(), 0.0);
        m.rolling += (tires.0 * cos - tires.1 * sin) * low.1 / hull.heavy.0;
        m.pitching -= (tires.0 * sin + tires.1 * cos) * low.1 / hull.heavy.1;

        // What is below a place on the car.
        let below = |at: (f32, f32, f32), high: f32| {
            let (x, s) = (b.x + at.0 * cos + at.2 * sin, b.s - at.0 * sin + at.2 * cos);
            let floor = road.floor(x, s);
            if floor > high + at.1 + quarry::STEP {
                // The face of a ledge, which `cliff` knows about.
                return (road.floor(b.x, b.s).min(high + at.1), (0.0, 0.0));
            }
            (floor, road.slope(x, s))
        };
        let up = t.tilt.up();
        let (mut touches, mut lying, mut lie) = ([Touch::default(); 12], [Touch::default(); 4], 0);
        let (mut count, mut deep, mut carried) = (0, 0.0_f32, 0.0);
        let sag = weight.max(0.0) / (SPRING * SPRING);
        if up > 0.0 {
            for (right, ahead, share) in hull.wheels {
                let (r, u, f, arm) = t.tilt.turned((right, -hull.middle, ahead));
                let at = (r, u, f);
                let (floor, steep) = below(at, t.high);
                let gap = t.high + u - floor;
                if gap >= if up > WHEELS { sag } else { 0.0 } {
                    continue;
                }
                if up <= WHEELS {
                    let climb = steep.0 * b.vx + steep.1 * along;
                    let came = m.lifts(at, arm) - climb;
                    deep = deep.max(-gap);
                    lying[lie] = Touch { at, arm, climb, steep: steep.0, leaves: 0.0, metal: true, low: true, came, push: 0.0 };
                    lie += 1;
                    continue;
                }
                let climb = steep.0 * b.vx + steep.1 * along;
                let came = m.lifts(at, arm) - climb;
                let force = (SPRING * SPRING * (sag - gap) - 2.0 * SETTLES * SPRING * came).max(0.0) * share;
                carried += force;
                let aside = if moves { -steep.0 * force * dt } else { 0.0 };
                m.push(at, arm, force * dt, (aside * cos, aside * sin), hull.heavy);
                if gap < -TRAVEL {
                    deep = deep.max(-TRAVEL - gap);
                    let leaves = if came < -1.0 { -came * BOUNCE.0 } else { 0.0 };
                    touches[count] = Touch { at, arm, climb, steep: steep.0, leaves, metal: false, low: true, came, push: 0.0 };
                    count += 1;
                }
            }
        }
        let on_wheels = count;
        touches[count..count + lie].copy_from_slice(&lying[..lie]);
        count += lie;
        if up < 0.93 {
            for (i, corner) in hull.corners.into_iter().enumerate() {
                let (r, u, f, arm) = t.tilt.turned(corner);
                let at = (r, u, f);
                if t.high + u > 12.0 {
                    continue;
                }
                let (floor, steep) = below(at, t.high);
                let gap = t.high + u - floor;
                if gap >= 0.0 {
                    continue;
                }
                deep = deep.max(-gap);
                let climb = steep.0 * b.vx + steep.1 * along;
                let came = m.lifts(at, arm) - climb;
                let leaves = if came < -1.0 { -came * BOUNCE.1 } else { 0.0 };
                touches[count] = Touch { at, arm, climb, steep: steep.0, leaves, metal: true, low: i < 4, came, push: 0.0 };
                count += 1;
            }
        }
        if count > 1 {
            // First all of them at once, or whichever comes first would tip over a car that lands squarely.
            let hits = touches[..count].iter().filter(|c| c.climb + c.leaves > m.lifts(c.at, c.arm));
            let (n, sum) = hits.fold((0.0, Touch::default()), |(n, a), c| {
                let at = (a.at.0 + c.at.0, a.at.1 + c.at.1, a.at.2 + c.at.2);
                (n + 1.0, Touch { at, arm: a.arm + c.arm, climb: a.climb + c.climb + c.leaves, steep: a.steep + c.steep, ..a })
            });
            if n > 1.0 {
                let (at, arm) = ((sum.at.0 / n, sum.at.1 / n, sum.at.2 / n), sum.arm / n);
                let short = (sum.climb / n - m.lifts(at, arm)).max(0.0);
                let push = short / (1.0 + at.2 * at.2 / hull.heavy.1 + arm * arm / hull.heavy.0);
                let aside = -sum.steep / n * push;
                m.push(at, arm, push, (aside * cos, aside * sin), hull.heavy);
                touches[..count].iter_mut().filter(|c| c.came < c.climb + c.leaves).for_each(|c| c.push += push / n);
            }
        }
        let mut rubbed = 0.0;
        for _ in 0..4 {
            for c in &mut touches[..count] {
                let short = c.climb + c.leaves - m.lifts(c.at, c.arm);
                if short <= 0.0 {
                    continue;
                }
                let push = short / (1.0 + c.at.2 * c.at.2 / hull.heavy.1 + c.arm * c.arm / hull.heavy.0);
                c.push += push;
                let aside = -c.steep * push;
                m.push(c.at, c.arm, push, (aside * cos, aside * sin), hull.heavy);
                if !c.metal {
                    continue;
                }
                // Never more than it takes to stop that place.
                let (r, u, f) = c.at;
                let slides = (m.side + m.rolling * u + m.spin * f, m.forward - m.pitching * u - m.spin * r);
                let stops = (
                    -slides.0 / (1.0 + u * u / hull.heavy.0 + f * f / hull.heavy.2),
                    -slides.1 / (1.0 + u * u / hull.heavy.1 + r * r / hull.heavy.2),
                );
                let most = SCRAPE * push;
                let share = (most / stops.0.long_side(stops.1).max(most).max(1e-6)).min(1.0);
                let spin = m.spin;
                m.push(c.at, c.arm, 0.0, (stops.0 * share, stops.1 * share), hull.heavy);
                m.spin = spin + (m.spin - spin) * LEVERS;
                rubbed += (stops.0 * share).long_side(stops.1 * share);
            }
        }
        t.hit = None;
        let metal = &touches[on_wheels..count];
        if let Some(worst) = metal.iter().filter(|c| c.came < -HARMLESS).max_by(|a, b| a.push.order(&b.push)) {
            let lost = metal.iter().map(|c| c.push).sum::<f32>();
            let (r, _, f) = worst.at;
            // The nose or tail, if it stands on that, and otherwise a side.
            let nose = t.tilt.pitch.sine().abs() > 0.6;
            let side = if t.tilt.roll.sine().abs() > 0.3 { t.tilt.roll.sign() } else { r.sign() };
            let from = if nose { (0.0, f.sign()) } else { (side, 0.0) };
            t.hit = Some(Blow { lost, at: ((r / b.half_width).clamp(-1.0, 1.0), (f / b.half_length).clamp(-1.0, 1.0)), from });
        }
        // It trembles a little, and leans on more than one thing when it has come to rest.
        let near = if m.side.long_side(m.forward) < 0.5 { 0.4 } else { 0.12 };
        t.scrapes = !metal.is_empty() || t.scrapes && up < 0.8 && carried <= 0.0 && t.high < road.floor(b.x, b.s) + rests(&spec, up) + near;
        t.load = if weight > 0.01 { (1.15 * carried / weight).min(1.0) } else if carried > 0.0 { 1.0 } else { 0.0 };

        if !metal.is_empty() {
            (m.rolling, m.pitching) = (m.rolling * (1.0 - ROCKS * dt), m.pitching * (1.0 - ROCKS * dt));
        }
        if t.scrapes {
            // The corners only get a part of the friction. The rest slows down all of the car, which doesn't trip it.
            // Nor does it hold the middle of one that tips over a corner.
            let high = t.high - road.floor(b.x, b.s);
            let slides = (m.side - m.rolling * high, m.forward + m.pitching * high);
            let rest = (SCRAPE * car::G * dt - rubbed).max(0.0);
            let share = (rest / slides.0.long_side(slides.1).max(0.01)).min(1.0);
            (m.side, m.forward) = (m.side - slides.0 * share, m.forward - slides.1 * share);
            let spin = m.spin.abs();
            m.spin = (spin - (GRINDS.0 + GRINDS.1 * spin) * dt).max(0.0) * m.spin.sign();
        }

        // On nothing but its tires and the sill above them a box could stand there for good, half on its side. A car
        // comes back down onto its wheels, unless it is about to go over.
        let (over, rolls) = (t.tilt.roll.sign(), m.rolling * t.tilt.roll.sign());
        let edge = up > 0.0 && up < BALANCED && t.tilt.pitch.sine().abs() < 0.5 && (carried > 0.0 || !metal.is_empty()) && metal.iter().all(|c| c.low);
        if edge && m.side.long_side(m.forward) < RIGHTS.0 && rolls < 0.3 && rolls > -RIGHTS.2 {
            m.rolling -= over * RIGHTS.1 * dt;
        }

        let slow = m.side.long_side(m.forward) < 0.35 && m.rolling.abs().max(m.pitching.abs()) < 0.4 && m.spin.abs() < 0.4;
        if up < 0.6 && slow && !edge && !metal.is_empty() {
            let off = off_support(metal);
            if metal.len() > 2 && off.0.long_side(off.1) < 0.04 {
                m = Motion { side: 0.0, forward: 0.0, rise: 0.0, rolling: 0.0, pitching: 0.0, spin: 0.0 };
            } else {
                // Nothing balances on an edge for long.
                m.rolling -= (off.0 / 0.01).clamp(-1.0, 1.0) * t.tilt.pitch.cosine() * TOPPLES * dt;
                m.pitching += off.1.sign() * TOPPLES * dt;
                let (sin, cos) = t.tilt.pitch.sine_cosine();
                if cos < 0.2 {
                    // Straight up on its nose or tail, rolling and turning are the same. So that it can fall whichever
                    // way it leans, one takes the place of the other until it leans that way by its pitch alone.
                    let flat = if t.tilt.roll.cosine() > 0.0 { 0.0 } else { PI };
                    let turn = wrap(flat - t.tilt.roll).clamp(-2.0 * dt, 2.0 * dt);
                    t.tilt.roll = wrap(t.tilt.roll + turn);
                    b.yaw = wrap(b.yaw + turn * sin.sign());
                }
            }
        }

        t.high += deep * 0.4 + m.rise * dt;
        (t.tilt.rolling, t.tilt.pitching) = (m.rolling + under.0, m.pitching + under.1);
        t.tilt.fly(under, dt);
        (b.vx, b.vs) = (m.forward * sin + m.side * cos, m.forward * cos - m.side * sin);
        b.spin = m.spin.clamp(-7.0, 7.0);
        if t.tilt.pitch.abs() > FRAC_PI_2 {
            // Over its nose or tail. The same car can be told as rolled over and facing the other way.
            b.yaw = wrap(b.yaw + PI);
            t.tilt.roll = wrap(t.tilt.roll + PI);
            t.tilt.pitch = PI.signed_like(t.tilt.pitch) - t.tilt.pitch;
            t.tilt.pitching = -t.tilt.pitching;
        }

        (self.x, self.s, self.spin) = (b.x, b.s, b.spin);
        let (sin, cos) = b.yaw.sine_cosine();
        self.set_motion(b.yaw, b.vx * sin + b.vs * cos, b.vx * cos - b.vs * sin);
        self.align *= t.load;
        // Not below the road, where the hole is.
        self.fall = Fall { y: (t.high - rests(&spec, t.tilt.up())).max(0.0), rise: m.rise };
        self.tumble = Some(t);
        blow
    }
}

// ----------------------------------------------------------- By hand

/// Whoever pushes gets a car of 1.4 tonnes over this fast, rad/s, and nothing slower than the second.
const HEAVE: (f32, f32) = (0.55, 0.26);
/// How hard a car that nobody sits in falls back onto its nearest side, rad/s^2.
const FALLS: f32 = 7.0;
/// It stands on its wheels or lies on a side or its roof by the nearest of these. Tilted by more than this
/// from its wheels it falls onto its side.
const OVER: f32 = 1.25;

/// How an empty car comes to rest that is tilted by this much, for one step on the ground.
pub(crate) fn rock(roll: &mut f32, speed: &mut f32, dt: f32) {
    let tilted = wrap(*roll);
    let rest = if tilted.abs() < OVER { 0.0 } else if tilted.abs() < 0.75 * PI { FRAC_PI_2.signed_like(tilted) } else { PI.signed_like(tilted) };
    let off = tilted - rest;
    if off.abs() < 0.02 && speed.abs() < 0.2 {
        (*roll, *speed) = (rest, 0.0);
        return;
    }
    *speed -= FALLS * off.sign() * dt;
    let next = off + *speed * dt;
    if next * off < 0.0 {
        // Down with a thump.
        *speed *= -0.22;
        *roll = rest;
    } else {
        *roll = rest + next;
    }
}

impl World {
    /// Whether this is an empty car that lies on its side or roof, where somebody could turn it over.
    pub fn is_overturned(&self, vehicle: u32) -> bool {
        !self.is_bike(vehicle)
            && self.loose_at(vehicle as usize).is_some_and(|l| l.empty.is_some() && wrap(l.roll).abs() > 0.3 && l.body.y > -LIP)
    }

    /// The car that somebody here can turn back onto its wheels.
    pub fn to_heave(&self, w: &Walker) -> Option<u32> {
        if w.act != Act::Free || w.y - self.ground(w.x, w.s) > 0.2 {
            return None;
        }
        let near = |l: &&Loose| {
            self.is_overturned(l.vehicle) && w.gap(&l.body) < foot::REACH && l.body.vx.long_side(l.body.vs) < 1.0
                && l.empty.is_some_and(|e| e.keeper.is_none())
        };
        self.loose.iter().filter(near).min_by(|a, b| w.gap(&a.body).order(&w.gap(&b.body))).map(|l| l.vehicle)
    }

    /// Everybody who pushes gets the car over a little further. More of them are quicker.
    pub(crate) fn heave(&mut self) {
        let mine = self.foot.filter(|w| w.fixing);
        if mine.is_none() && self.heavers.is_empty() {
            return;
        }
        let who = |w: &Self, i: usize| if i == 0 { mine } else { Some(w.heavers[i - 1]) }.and_then(|h| w.to_heave(&h));
        for i in 0..=self.heavers.len() {
            let Some(vehicle) = who(self, i) else { continue };
            // How many, and on which side of it.
            let (mut all, mut right) = (0_u32, 0.0);
            let Some(b) = self.loose_at(vehicle as usize).map(|l| l.body) else { continue };
            let (sin, cos) = b.yaw.sine_cosine();
            for k in (0..=self.heavers.len()).filter(|&k| who(self, k) == Some(vehicle)) {
                let Some(w) = (if k == 0 { mine } else { Some(self.heavers[k - 1]) }) else { continue };
                (all, right) = (all + 1, right + ((w.x - b.x) * cos - (w.s - b.s) * sin).sign());
            }
            let slot = self.wake(vehicle as usize);
            let l = &mut self.loose[slot];
            let strong = (HEAVE.0 * (1.4 / l.body.mass).sqrt()).clamp(HEAVE.1, HEAVE.0 * 1.3) * all.min(4) as f32;
            // A little of it is lost to the weight of the car in every step.
            let rolled = wrap(l.roll);
            // From its roof away from whoever pushes, and from a side always back onto the wheels.
            let way = if rolled.abs() > PI - 0.1 { -right.sign() } else { -rolled.sign() };
            l.roll_speed = way * (l.roll_speed * way).max(strong);
        }
    }

    /// After a step of the car: what it broke on the ground, and whoever fell out of it.
    pub(crate) fn mind_tumble(&mut self, events: &mut Vec<Event>) {
        let Some(t) = self.car.tumble else { return };
        if t.scrapes {
            self.drop_drift();
            self.end_combo();
            self.touched = self.touched.max(0.3);
        }
        if self.crashed <= 0.0 && self.phase == Phase::Playing && self.car.is_overturned() {
            // On the endless road it ends the run, and the police are needed again soon.
            let over = self.is_cut_up() || self.is_set_right() && !self.is_downhill() && self.car.speed.abs() < SLOW;
            if over {
                return self.crash(events);
            }
        }
        let Some(hit) = t.hit else { return };
        self.wear(hit, events);
        events.push(Event::Bump(hit.lost));
        if self.phase == Phase::Playing && self.crashed <= 0.0 && self.is_deadly(hit.lost, ghost::DEADLY) {
            self.fly_out(Blow { lost: 0.0, ..hit }, events);
        }
    }

    /// Whether a car that lies there is put back onto the road as after any crash, because nobody can get out or because
    /// others wait for them. A robber on the roof has to see how to get away.
    pub fn is_set_right(&self) -> bool {
        self.is_downhill() || self.is_cut_up() || self.is_meet() || self.chase.is_some() && !self.is_robber()
    }

    /// How a car goes on lying there without its driver.
    pub fn leave_tumbling(&mut self, vehicle: u32, y: f32, rise: f32, tilt: Tilt) {
        let slot = self.slots.get(vehicle as usize).copied().unwrap_or(0) as usize;
        if let Some(l) = slot.checked_sub(1).and_then(|s| self.loose.get_mut(s)) {
            l.body.y = y.max(self.road.floor(l.body.x, l.body.s));
            // Without what the ground does to it.
            let on = if l.body.y < self.road.floor(l.body.x, l.body.s) + 0.3 { Tilt::on(self.road, l.body.x, l.body.s, l.body.yaw).roll } else { 0.0 };
            (l.roll, l.roll_speed, l.rise) = (wrap(tilt.roll - on), tilt.rolling, rise);
        }
    }

    /// Whether an empty car has just come down on another side.
    pub(crate) fn mind_heave(&mut self, slot: usize, before: f32, events: &mut Vec<Event>) {
        let l = &self.loose[slot];
        let now = wrap(l.roll).abs();
        let rests = (now / FRAC_PI_2 + 0.02).floor() * FRAC_PI_2;
        if l.empty.is_some() && !self.is_bike(l.vehicle) && (now - rests).abs() < 1e-4 && wrap(before).abs() - rests > 1e-4 {
            events.push(Event::Heaved(l.vehicle, rests == 0.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cars() -> impl Iterator<Item = CarKind> {
        CarKind::GARAGE.into_iter().filter(|k| !k.is_bike())
    }

    fn step(car: &mut Car, road: Road) {
        car.step(Input { handbrake: true, ..Input::default() }, false, road, Harm::Off, Weather::Clear, DT);
    }

    /// However it is dropped, a car comes to rest on something, neither in the ground nor above it, and then lies still.
    #[test]
    fn every_car_comes_to_rest() {
        let road = Road::QuarryDrop;
        for kind in cars() {
            for i in 0..12 {
                let turn = i as f32 * 0.55;
                let tilt = Tilt { roll: wrap(turn), pitch: (turn * 0.7).sine(), rolling: 3.0 - turn, pitching: turn - 2.0 };
                let mut car = Car { x: 0.0, s: 1350.0, speed: 14.0, fall: Fall { y: 3.0, rise: 0.0 }, ..Car::new(kind) };
                car.tumble = Some(Tumble { tilt, high: 3.0 + rests(&kind.spec(), tilt.up()), ..Tumble::default() });
                (0..10 * TICK_RATE).for_each(|_| step(&mut car, road));
                let was = (car.x, car.s, car.fall.y, car.tumble.map(|t| t.tilt.roll));
                assert!(car.speed.abs() < 0.3 && car.fall.y.abs() < 0.8, "{kind:?} dropped at {turn}: {was:?} at {} m/s, {:?}", car.speed, car.tumble);
                (0..TICK_RATE).for_each(|_| step(&mut car, road));
                let off = wrap(was.3.unwrap_or(0.0) - car.tumble.map_or(0.0, |t| t.tilt.roll)).abs();
                // One that leans against a ledge may still creep.
                assert!(off < 0.03 && (was.2 - car.fall.y).abs() < 0.02, "{kind:?} dropped at {turn} still moves: {off}");
            }
        }
    }

    /// However it falls, on a level road a car ends on its wheels, its roof, or all the way on its side. Never halfway.
    #[test]
    fn no_car_stays_halfway_over() {
        for kind in cars() {
            for i in 0..80 {
                let r = |share: f32| ((i as f32 + 1.0) * share).fract() * 2.0 - 1.0;
                let tilt = Tilt { roll: r(0.618034) * PI, pitch: r(0.754878) * 0.7, rolling: r(0.569840) * 3.5, pitching: r(0.438579) * 2.0 };
                let mut car = Car { x: 0.0, s: 700.0, speed: 14.0 + r(0.819173) * 12.0, fall: Fall { y: 1.5, rise: 0.0 }, ..Car::new(kind) };
                car.tumble = Some(Tumble { tilt, high: 1.5 + rests(&kind.spec(), tilt.up()), ..Tumble::default() });
                (0..14 * TICK_RATE).for_each(|_| step(&mut car, Road::LongDrive));
                let lies = car.tumble.map_or(Tilt::default(), |t| t.tilt);
                let halfway = (15.0..86.0).contains(&lies.roll.abs().to_degrees()) && lies.pitch.abs() < 0.5;
                assert!(!halfway, "{kind:?} dropped {i} lies at {lies:?}");
            }
        }
    }

    /// Straight over the ramp every car lands on its wheels.
    #[test]
    fn a_straight_jump_ends_on_the_wheels() {
        for kind in cars() {
            for speed in [15.0, 25.0, 35.0, 45.0] {
                let mut car = Car { x: 0.0, s: 830.0, speed, gear: 3, ..Car::new(kind) };
                let mut flew = false;
                for _ in 0..4 * TICK_RATE {
                    car.step(Input::default(), false, Road::Downhill, Harm::Off, Weather::Clear, DT);
                    flew |= car.grounded() <= 0.0;
                    assert!(car.tumble.is_none_or(|t| t.tilt.up() > 0.8 && !t.scrapes), "{kind:?} at {speed}: {:?}", car.tumble);
                }
                assert!(flew, "{kind:?} at {speed} never left the ground");
            }
        }
    }

    /// On its roof or side it slides for a while, but doesn't go round and round, not even on the moon.
    #[test]
    fn metal_stops_a_car() {
        for kind in cars() {
            for (road, s) in [(Road::MovieStudio, 600.0), (Road::MovieStudio, 880.0)] {
                for roll in [FRAC_PI_2, PI] {
                    let mut car = Car { x: 6.0, s, speed: 47.0, spin: 3.0, ..Car::new(kind) }.tilted(0.05, Tilt { roll, ..Tilt::default() });
                    let (mut spins, mut slides) = (0.0, 0.0);
                    for i in 0..15 * TICK_RATE {
                        step(&mut car, road);
                        spins += DT * f32::from(car.is_overturned() && car.spin.abs() > 0.4);
                        slides = if car.speed.abs() > 0.5 { i as f32 * DT } else { slides };
                    }
                    assert!(spins < 2.0 && (4.0..9.0).contains(&slides), "{kind:?} at {s}, {roll}: spins {spins} s, slides {slides} s");
                }
            }
        }
    }

    /// On level ground the body leans, but the car goes exactly where it would without springs, also on a putting green.
    #[test]
    fn springs_change_nothing_about_driving() {
        for kind in cars() {
            for road in [Road::LongDrive, Road::PuttPalace] {
                let start = Car { x: 0.0, s: 300.0, speed: 25.0, gear: 3, ..Car::new(kind) };
                let (mut car, mut stiff, mut leans) = (start.clone(), start, (0.0_f32, 0.0_f32));
                for i in 0..6 * TICK_RATE {
                    let turn = [0.0, 0.4, -0.4, 0.0][(i / 200) as usize % 4];
                    let input = Input { steer: turn, throttle: f32::from(i < 900), brake: f32::from(i >= 900), ..Input::default() };
                    car.step(input, false, road, Harm::Off, Weather::Clear, DT);
                    stiff.roll(input, false, road, Harm::Off, Weather::Clear, DT);
                    assert_eq!((car.x, car.s, car.yaw, car.speed, car.spin), (stiff.x, stiff.s, stiff.yaw, stiff.speed, stiff.spin), "{kind:?}");
                    let tilt = car.tumble.map_or(Tilt::default(), |t| t.tilt);
                    leans = (leans.0.max(tilt.roll.abs()), leans.1.max(-tilt.pitch));
                }
                assert!((0.01..CALM.0).contains(&leans.0) && (0.003..CALM.0).contains(&leans.1), "{kind:?} leans {leans:?}");
            }
        }
    }

    /// Whatever is played, nobody stays on the roof for good: they turn the car over, are put back, or it is over.
    #[test]
    fn nobody_is_left_lying() {
        let upside_down = |mut w: World| {
            while w.phase != Phase::Playing || w.clock < 4.0 {
                w.step(Input::default(), &mut Vec::new());
            }
            w.car = Car { speed: 15.0, ..w.car.clone() }.tilted(0.05, Tilt { roll: PI, ..Tilt::default() });
            let mut fast = 0.0_f32;
            let mut input = Input::default();
            for i in 0..40 * TICK_RATE {
                input = if i % 24 == 0 { crate::bot::drive(&w) } else { Input { door: false, ..input } };
                w.step(input, &mut Vec::new());
                fast = if w.foot.is_some() || w.car.is_overturned() { 0.0 } else { fast.max(w.car.speed) };
            }
            (w, fast)
        };
        let flat = |kind| World::with_mode(3, 100_000.0, Mode::Race).with_car(kind);
        for kind in cars() {
            for (name, w) in [
                ("race", flat(kind)),
                ("golf", World::new(3, 100_000.0).with_car(kind)),
                ("robber", flat(kind).with_chase(0).with_slot(0)),
                ("police", flat(kind).with_chase(0).with_slot(1)),
                ("downhill", World::with_mode(3, 100_000.0, Mode::Race).with_road(Road::Downhill).with_car(kind)),
            ] {
                let (w, fast) = upside_down(w);
                assert!(!w.car.is_overturned() && !w.is_overturned(w.ride) && fast > 8.0, "{kind:?}, {name}: {:?} {:?}", w.car, w.foot);
            }
            let (w, _) = upside_down(flat(kind).with_road(Road::CutUp));
            assert_eq!(w.phase, Phase::Done, "{kind:?}");
        }
    }

    /// Anybody gets any car back onto its wheels, and two of them sooner.
    #[test]
    fn a_car_on_its_roof_can_be_turned_over() {
        for kind in cars() {
            let seconds = |friends: usize| {
                let mut w = World::new(1, 100_000.0).with_road(Road::QuarryDrop).with_car(kind);
                w.phase = Phase::Playing;
                let body = Body { x: 0.0, s: 1350.0, yaw: 0.4, ..w.car.body() };
                w.foot = Some(Walker::at(0.0, 1350.0 - body.half_length - 0.9, 0.0));
                w.abandon(w.ride, body, Damage::default());
                w.leave_tumbling(w.ride, 0.0, 0.0, Tilt { roll: PI, ..Tilt::default() });
                assert!(w.at_hand() != Some(w.ride) && w.is_overturned(w.ride));
                w.heavers = vec![Walker { fixing: true, ..w.foot.unwrap() }; friends];
                let done = (0..20 * TICK_RATE).find(|_| {
                    w.step(Input { fix: true, ..Input::default() }, &mut Vec::new());
                    !w.is_overturned(w.ride)
                });
                done.unwrap_or_else(|| panic!("{kind:?} stays on its roof")) as f32 / TICK_RATE as f32
            };
            let (alone, together) = (seconds(0), seconds(1));
            assert!((1.0..12.0).contains(&alone) && together < alone * 0.75, "{kind:?}: {alone} s alone, {together} s together");
        }
    }
}
