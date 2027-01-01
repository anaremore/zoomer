//! How far a car or a bike gives on its springs: it sinks when it lands, comes up where the road falls away, and a bike
//! dives on its brakes. Every one of them has springs of its own, from a dirt bike that swallows a jump to a slammed
//! car that hardly moves. Only for looks: `crates/sim` has its own, and everybody drives the same.
//!
//! The wheels stay on the road and the rest moves. On a bike the lower half of the fork goes up and down with the front
//! wheel, and the arm of the back wheel turns. Those two are `bikes::legs` and `bikes::arm`.

use bevy::prelude::*;
use sim::{CarKind, Road};

use crate::{bikes, shop::Wear, track::on_road, tuning};

const G: f32 = 9.81;
const STEP: f32 = 1.0 / 240.0;
/// No landing is harder than this for a spring, in m/s. Whatever is went to another place.
const HARD: f32 = 20.0;
/// And none presses it together faster than so many times what would take it all the way down.
const FAST: f32 = 3.2;
/// With a wheel further up than this, in radians, it hangs on its spring.
const UP: f32 = 0.03;

/// What springs are like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    /// How quickly they swing, rad/s. Soft ones are slow.
    quick: f32,
    /// How soon that is over: 1 would be without swinging over.
    settles: f32,
    /// How far they give, and how far the wheel drops when nothing is on it, in meters.
    gives: f32,
    drops: f32,
    /// How far the front goes down and the back comes up for every m/s^2 on the brakes.
    dives: f32,
    /// How far a rider gets up from the seat in the air.
    rises: f32,
}

impl Feel {
    pub fn of(kind: CarKind, wear: Wear) -> Self {
        let it = |quick, settles, gives, drops, dives, rises| Self { quick, settles, gives, drops, dives, rises };
        match kind {
            // As soft as they come, with a lot of room.
            CarKind::DirtBike => it(8.0, 0.50, 0.120, 0.090, 0.0085, 0.085),
            CarKind::Cruiser => it(8.5, 0.38, 0.040, 0.035, 0.0045, 0.015),
            CarKind::Scooter => it(12.0, 0.50, 0.035, 0.030, 0.0040, 0.020),
            // It tells the rider about every stone.
            CarKind::Rocket => it(18.0, 0.75, 0.022, 0.022, 0.0025, 0.030),
            _ => Self::four(kind, wear),
        }
    }

    /// A car. Its rules know already how soft it is, and a low one has less room over its wheels.
    fn four(kind: CarKind, wear: Wear) -> Self {
        let springs = kind.spec().springs;
        let soft = (10.0 / springs).clamp(0.7, 1.7);
        let low = tuning::Sits::of(kind, wear).drop;
        let room = tuning::fit(kind).map_or(0.05, |fit| (fit.slam - low.max(0.0)).max(0.0) * 0.85);
        let (quick, settles) = (springs.max(5.5), 0.75 - 0.22 * soft);
        if low < 0.0 {
            // Long ones, and large tires.
            return Self { quick: quick * 0.8, settles: 0.36, gives: 0.13, drops: 0.10, dives: 0.0, rises: 0.0 };
        }
        let short = (low / 0.08).clamp(0.0, 1.0);
        Self {
            quick: quick * (1.0 + 0.9 * short),
            settles: settles + 0.25 * short,
            gives: (0.045 * soft).min(room).max(0.008),
            drops: 0.035 * soft * (1.0 - 0.75 * short),
            dives: 0.0,
            rises: 0.0,
        }
    }
}

/// What happens to a car or a bike at the moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Felt {
    /// How fast it goes up, m/s, and what the road adds to its weight by going up and down itself, m/s^2.
    pub rise: f32,
    pub presses: f32,
    /// How a bike leans and tips.
    pub lean: f32,
    pub pitch: f32,
    pub flying: bool,
    /// How hard it speeds up, m/s^2.
    pub pull: f32,
}

impl Felt {
    pub fn of(road: Road, car: &sim::Car) -> Self {
        let b = car.balance();
        // In the hole there is nothing to feel.
        let rise = if car.fall.y < -0.05 { 0.0 } else { car.fall.rise };
        Self { rise, presses: road.crest(car.s) * car.speed * car.speed, lean: b.lean, pitch: b.pitch, flying: b.flying, pull: car.pull.0 }
    }
}

/// Something heavy on a spring: how far that is pressed together, and how fast.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spring(f32, f32);

impl Spring {
    /// `push` is what the road does to it, in m/s^2, and `hit` the same in an instant, in m/s.
    fn step(&mut self, (quick, settles): (f32, f32), push: f32, hit: f32, most: (f32, f32), dt: f32) {
        self.1 += hit;
        let steps = (dt / STEP).round().max(1.0);
        let dt = dt / steps;
        for _ in 0..steps as u32 {
            self.1 += (push - quick * (quick * self.0 + 2.0 * settles * self.1)) * dt;
            self.0 += self.1 * dt;
        }
        // It doesn't wait at either end.
        self.0 = self.0.clamp(-most.1 * 1.8, most.0 * 2.2);
    }

    /// Harder and harder towards both ends.
    fn within(&self, gives: f32, drops: f32) -> f32 {
        let most = if self.0 > 0.0 { gives } else { drops };
        most * (self.0 / most.max(1e-4)).tanh()
    }
}

/// How one car or bike stands on its springs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ride {
    kind: Option<CarKind>,
    wheels: [Spring; 2],
    rider: Spring,
    was: Felt,
    /// How fast the wheel that is in the air comes down.
    falls: f32,
    /// How high somebody else was, and how fast they drove.
    last: (f32, f32),
    /// How far up both wheels of a bike are, which is not the same where the ground below them isn't flat.
    pub reach: [f32; 2],
    /// How far the front and the back have given, in meters.
    pub gives: [f32; 2],
    /// How far the rider is up from the seat.
    pub rises: f32,
}

impl Ride {
    pub fn step(&mut self, kind: CarKind, wear: Wear, felt: Felt, dt: f32) {
        if self.kind != Some(kind) {
            *self = Self { kind: Some(kind), was: felt, ..Self::default() };
        }
        if dt <= 0.0 {
            return;
        }
        let feel = Feel::of(kind, wear);
        let was = std::mem::replace(&mut self.was, felt);
        let hit = felt.rise - was.rise;
        // However hard it is, one has to see it go down.
        let most = FAST * feel.quick * feel.gives;
        let hit = if hit.abs() > HARD { 0.0 } else { most * (hit / most).tanh() };
        // A bike in a bend weighs more.
        let bend = if felt.flying { 0.0 } else { G * (1.0 / felt.lean.cos().max(0.6) - 1.0) };
        let (push, dive) = (felt.presses.clamp(-G, 2.0 * G) + bend, -felt.pull.clamp(-12.0, 12.0) * feel.dives * feel.quick * feel.quick);
        let up = |f: &Felt, way: f32| !f.flying && f.pitch * way > UP;
        if up(&felt, felt.pitch.signum()) {
            self.falls = (was.pitch.abs() - felt.pitch.abs()).max(0.0) / dt;
        }
        for (i, way) in [1.0, -1.0].into_iter().enumerate() {
            // The one in the air, and the other one that has all of it.
            let alone = if up(&felt, way) { -G } else if up(&felt, -way) { 0.5 * G } else { dive * way };
            let comes = if up(&was, way) && !up(&felt, way) && !felt.flying { (self.falls * 1.3).min(5.0) } else { 0.0 };
            self.wheels[i].step((feel.quick, feel.settles), push + alone, hit + comes, (feel.gives, feel.drops), dt);
            self.gives[i] = self.wheels[i].within(feel.gives, feel.drops);
        }
        self.rider.step((7.0, 0.65), push, hit, (feel.rises, feel.rises), dt);
        self.rises = if feel.rises > 0.0 { (-self.rider.within(feel.rises, feel.rises)).max(0.0) } else { 0.0 };
    }

    /// Has both wheels of a bike follow the ground, with its body at `place`.
    pub fn follow(&mut self, road: Road, place: &Transform, s: f32) {
        self.reach = self.gives;
        let Some(kind) = self.kind.filter(|k| k.is_bike() && road.hilly()) else { return };
        let (feel, level) = (Feel::of(kind, Wear::default()), bikes::hubs(kind, [0.0; 2]));
        for (i, hub) in bikes::hubs(kind, self.gives).into_iter().enumerate() {
            let p = place.transform_point(hub);
            let (x, s) = on_road(road, p, s);
            let (across, along) = road.slope(x, s);
            // A round tire on a slope touches it a little before or behind.
            let high = road.elevation(s) + road.floor(x, s) + level[i].y * (1.0 + across * across + along * along).sqrt();
            let hangs = self.was.flying || self.was.pitch.abs() > UP;
            let more = if hangs { (high - p.y).max(0.0) } else { high - p.y };
            self.reach[i] = (self.gives[i] + more).clamp(-feel.drops, feel.gives * 1.25);
        }
    }

    /// What somebody else's feels. Only where they are is known, so how fast they rise and brake follows from that, without
    /// the small steps in it.
    pub fn from_afar(&mut self, road: Road, car: &sim::Car, dt: f32) -> Felt {
        let before = std::mem::replace(&mut self.last, (car.fall.y, car.speed));
        let mut felt = Felt::of(road, car);
        if dt > 0.0 {
            let ((rise, pull), share) = (((car.fall.y - before.0) / dt, (car.speed - before.1) / dt), (dt * 18.0).min(1.0));
            felt.rise = self.was.rise + (if rise.abs() > 40.0 { 0.0 } else { rise } - self.was.rise) * share;
            felt.pull = self.was.pull + (pull.clamp(-12.0, 12.0) - self.was.pull) * share * 0.5;
        }
        felt
    }

    /// How much lower all of it is.
    pub fn low(&self) -> f32 {
        (self.gives[0] + self.gives[1]) / 2.0
    }

    /// Where the body of a bike is, seen from where it stands when nothing moves.
    pub fn body(&self, kind: CarKind) -> Transform {
        bikes::sinks(kind, self.gives)
    }
}

/// The player's own, and those of everybody else.
#[derive(Resource, Default)]
pub struct Springs {
    pub own: Ride,
    pub others: [Ride; sim::PLAYERS],
}

/// What goes up and down with a wheel of the player's own bike: the front one, or the back one.
#[derive(Component)]
pub struct Unsprung(pub bool);

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::Tune;

    const BIKES: [CarKind; 4] = [CarKind::Scooter, CarKind::Cruiser, CarKind::Rocket, CarKind::DirtBike];

    /// How far it goes down after a fall, and how long until it is at rest.
    fn lands(kind: CarKind, wear: Wear, fell: f32) -> (f32, f32) {
        let (mut ride, mut most, mut still) = (Ride::default(), 0.0_f32, 0.0);
        ride.step(kind, wear, Felt { rise: -fell, ..default() }, 1.0 / 60.0);
        for i in 0..240 {
            ride.step(kind, wear, Felt::default(), 1.0 / 60.0);
            most = most.max(ride.low());
            if ride.low().abs() > 0.002 {
                still = i as f32 / 60.0;
            }
        }
        (most, still)
    }

    #[test]
    fn soft_ones_give_more_than_stiff_ones() {
        let plain = Wear::default();
        let tuned = |height| plain.tuned(Tune { height, ..Tune::default() });
        let give = |kind, wear| lands(kind, wear, 3.0);
        for kind in CarKind::EVERY {
            println!("{kind:?}: {:.3} m, {:.2} s", give(kind, plain).0, give(kind, plain).1);
        }
        let dirt = give(CarKind::DirtBike, plain).0;
        assert!(dirt > 0.09 && BIKES.iter().all(|k| *k == CarKind::DirtBike || give(*k, plain).0 < dirt * 0.5));
        assert!(give(CarKind::Rocket, plain).1 < give(CarKind::Cruiser, plain).1);
        let (lifted, usual, slammed) = (give(CarKind::Pickup, tuned(Tune::LIFTED)), give(CarKind::Pickup, plain), give(CarKind::Pickup, tuned(2)));
        println!("lifted {lifted:?}, usual {usual:?}, slammed {slammed:?}");
        assert!(lifted.0 > usual.0 * 1.5 && slammed.0 < usual.0 * 0.4 && slammed.1 < usual.1);
    }

    /// However far they give, both tires are on the road.
    #[test]
    fn the_wheels_stay_on_the_road() {
        for kind in BIKES {
            let feel = Feel::of(kind, Wear::default());
            for front in [-feel.drops, 0.0, feel.gives] {
                for back in [-feel.drops, 0.0, feel.gives] {
                    let body = bikes::sinks(kind, [front, back]);
                    for (wheel, radius) in bikes::hubs(kind, [front, back]).into_iter().zip(bikes::hubs(kind, [0.0; 2]).map(|h| h.y)) {
                        let y = body.transform_point(wheel).y;
                        assert!((y - radius).abs() < 0.001, "{kind:?} {front} {back}: {y} {radius}");
                    }
                }
            }
        }
    }

    /// By hand: how far they give on the way round Divot Downs over the jumps, as the bot drives.
    #[test]
    #[ignore]
    fn round_the_jumps() {
        for (kind, height) in BIKES.map(|k| (k, 0)).into_iter().chain([(CarKind::Dogleg, 0), (CarKind::Dogleg, 2), (CarKind::Pickup, 0), (CarKind::Pickup, 2), (CarKind::Pickup, 3)]) {
            let wear = Wear::default().tuned(Tune { height, ..Tune::default() });
            let mut w = sim::World::with_mode(1, 100_000.0, sim::Mode::Race).with_road(Road::DivotDowns).with_car(kind);
            let (mut ride, mut input, mut events) = (Ride::default(), sim::Input::default(), Vec::new());
            let (mut at, mut ends, mut line, mut hits) = (vec![0; 9], [0.0_f32; 2], String::new(), (0.0_f32, 0.0));
            for i in 0..240 * 60 {
                if i % 8 == 0 {
                    input = sim::bot::drive_by(&w, true);
                }
                w.step(input, &mut events);
                input = input.spent();
                if i % 4 == 0 {
                    let felt = Felt::of(w.road, &w.car);
                    let hit = felt.rise - ride.was.rise;
                    hits.0 = hits.0.max(hit);
                    ride.step(kind, wear, felt, 1.0 / 60.0);
                    let low = ride.low();
                    ends = [ends[0].min(low), ends[1].max(low)];
                    let feel = Feel::of(kind, wear);
                    at[((low / if low > 0.0 { feel.gives } else { feel.drops } * 4.0).round() + 4.0) as usize] += 1;
                    if sim::dirt::short(w.car.s).is_some() && i % 24 == 0 && line.len() < 900 {
                        line += &format!("{:.0}/{:.0} ", ride.gives[0] * 1000.0, ride.gives[1] * 1000.0);
                    }
                }
            }
            println!("{kind:?} {height}: {:.3} to {:.3} m, hardest {:.1}, from hanging to all the way down {at:?}\n{line}", ends[0], ends[1], hits.0);
        }
    }
}
