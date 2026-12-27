//! Hard Drive: over the green board of an old computer, onto its spinning disk, and off that towards the fan.
//!
//! The disk is a floor that moves. Whatever is on it rides along, and whoever leaves it at its end keeps the speed. It
//! depends on nothing but the place, see `Road::carry`, and so it is the same for everybody and needs no clock.

use crate::{studio::Ramp, *};

/// Half as wide as the middle of the road that is kept clear of traffic.
const MIDDLE: f32 = 3.7;

/// One turns half round on the disk. Behind it the road is straight to the end, or a bend would eat up what the disk gives.
pub(crate) const BENDS: [(f32, f32, f32); 4] =
    [(150.0, 340.0, 220.0), (640.0, 800.0, -130.0), (1120.0, 1290.0, 150.0), (1390.0, 2060.0, -200.0)];
/// Up a hill, from which the whole disk can be seen, and down to it.
pub(crate) const CLIMBS: [(f32, f32, f32); 3] = [(830.0, 1130.0, 34.0), (1180.0, 1395.0, -26.0), (2085.0, 2330.0, -8.0)];

pub const RAMPS: [Ramp; 2] =
    [Ramp { lip: 440.0, long: 28.0, kick: 0.10, back: 9.0 }, Ramp { lip: 2400.0, long: 28.0, kick: 0.10, back: 9.0 }];
/// Loose stuff behind the first ramp. Whoever takes that fast enough flies over it.
pub const CRUMBS: (f32, f32) = (452.0, 492.0);
/// What stands across the road behind the second one.
pub const BUG: Deck = Deck { from: 2425.0, to: 2467.0, under: 9.5, top: 24.0 };
pub(crate) const DECKS: [Deck; 1] = [BUG];

// --------------------------------------------------------------------- Disk

/// The middle of the disk is `HUB.0` to the left of the road at `HUB.1`.
pub const HUB: (f32, f32) = (200.0, 1725.0);
pub const RADIUS: f32 = 203.7;
/// It turns once in so many steps.
pub const TURN: u32 = 48 * TICK_RATE;
/// How fast that is under the middle of the road (m/s).
pub const SPEED: f32 = 26.18;
/// Where it begins to take along what drives onto it, where it does so for good, where it begins to let go, and its end.
pub const ON: (f32, f32) = (1376.0, 1436.0);
pub const OFF: (f32, f32) = (2034.0, 2074.0);
/// Its edge, across the road: up to the first it carries for good, and behind the second not at all.
pub const RIM: (f32, f32) = (2.6, 4.1);
/// It never carries less than this share, or a ball that lies still would never get to the end.
const LEAST: f32 = 0.3;
/// Up to here an engine doesn't mind that the car is faster than it should be in this gear.
const GETS_USED: f32 = 90.0;

/// How well it carries at `s`, 0..1.
fn along(s: f32) -> f32 {
    if s <= ON.0 || s >= OFF.1 {
        return 0.0;
    }
    let share = ((s - ON.0) / (ON.1 - ON.0)).min((OFF.1 - s) / (OFF.1 - OFF.0)).min(1.0);
    LEAST + (1.0 - LEAST) * share * share * (3.0 - 2.0 * share)
}

fn rim(x: f32) -> f32 {
    ((RIM.1 - x) / (RIM.1 - RIM.0)).clamp(0.0, 1.0)
}

/// See `Road::carry`.
pub(crate) fn carry(x: f32, s: f32) -> Option<f32> {
    (s > ON.0 && s < OFF.1 && x < RIM.1).then(|| SPEED * along(s) * rim(x))
}

/// The disk lets go of something that rode from one place to another, both along the road. What it no longer carries
/// is now its own speed `vs`, unless that is more than `most`. Tells how much.
pub(crate) fn sling(x: f32, (from, to): (f32, f32), vs: f32, most: f32) -> Option<f32> {
    if to <= OFF.0 || from >= OFF.1 || to <= from || x >= RIM.1 {
        return None;
    }
    let lost = SPEED * rim(x) * (along(from.max(OFF.0)) - along(to));
    let more = lost.min(most - vs);
    (more > 0.0).then_some(more)
}

/// Whether a car is being thrown here, or just was. Then it goes faster than its gear can.
pub(crate) fn throws(road: Road, s: f32) -> bool {
    road == Road::HardDrive && s > OFF.0 && s < OFF.1 + GETS_USED
}

/// Balls slower than this stay on the disk (m/s).
pub(crate) const SLOW: f32 = 10.0;

// --------------------------------------------------------------------- Road

pub(crate) fn ground(x: f32, s: f32) -> Ground {
    if x.abs() > ROUGH || x.abs() < MIDDLE && s > CRUMBS.0 && s < CRUMBS.1 { Ground::Gravel } else { Ground::Road }
}

impl Car {
    /// Takes the car along after a step that began at `from`, and throws it at the end.
    pub(crate) fn ride_disk(&mut self, road: Road, from: f32, dt: f32) {
        if let Some(c) = road.carry(self.x, self.s) {
            self.s += c * dt;
        }
        let mut b = self.body();
        if let Some(more) = sling(b.x, (from, b.s), b.vs, self.kind.spec().boost_top_speed) {
            b.vs += more;
            self.take(&b);
        }
    }
}

/// How wide the part in the middle is that traffic keeps out of, to each side. Nothing on any other road.
pub(crate) fn middle(road: Road) -> f32 {
    if road == Road::HardDrive { MIDDLE } else { 0.0 }
}

impl World {
    /// Takes the traffic out of the middle of the road.
    pub(crate) fn open_harddrive(&mut self) {
        self.keep_traffic(|v| v.x.abs() > MIDDLE);
        self.traffic.invite(Road::HardDrive);
        self.quarry = Some(quarry::Flight::default());
        self.hold_traffic(GRID + 30.0, GRID - ROW - 14.0);
        self.refresh_ahead();
    }

    /// How fast the ground under a vehicle moves. Those who drive in the traffic are on rails, also across the disk.
    pub(crate) fn carried(&self, index: usize, b: &Body) -> Option<f32> {
        let c = self.road.carry(b.x, b.s)?;
        let rides = self.loose_at(index).is_some_and(|l| l.wrecked.is_some() || l.empty.is_some());
        rides.then_some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alone(car: CarKind, x: f32, s: f32) -> World {
        let mut w = World::new(1, 50.0).with_car(car).with_road(Road::HardDrive);
        w.traffic.vehicles.iter().for_each(|v| assert!(v.x.abs() > MIDDLE || matches!(v.kind, Kind::Own(_))));
        (w.car.x, w.car.s) = (x, s);
        w
    }

    fn step(car: &mut Car, input: Input) {
        car.step(input, false, Road::HardDrive, Harm::Off, Weather::Clear, DT);
    }

    #[test]
    fn whatever_stands_on_the_disk_is_taken_along_and_thrown() {
        for kind in [CarKind::Coupe, CarKind::Bus, CarKind::GolfCart, CarKind::Rocket] {
            for x in [-5.0, 0.0, 2.0] {
                let mut car = alone(kind, x, 1450.0).car;
                let mut steps = 0;
                while car.s < OFF.0 {
                    step(&mut car, Input::default());
                    steps += 1;
                    assert!(car.speed.abs() < 0.5, "{kind:?} rolls at {} at {}", car.speed, car.s);
                    assert!(steps < 30 * TICK_RATE);
                }
                while car.s < OFF.1 {
                    step(&mut car, Input::default());
                }
                assert!((22.0..27.0).contains(&car.speed), "{kind:?} at {x} leaves with {}", car.speed);
                assert!(car.heading().abs() < 0.1, "{kind:?} at {x} leaves at an angle of {}", car.heading());
            }
        }
    }

    #[test]
    fn nobody_is_thrown_faster_than_with_a_boost() {
        let top = CarKind::Coupe.spec().boost_top_speed;
        let mut car = alone(CarKind::Coupe, 0.0, 2030.0).car;
        car.speed = top - 5.0;
        while car.s < OFF.1 + 1.0 {
            step(&mut car, Input { throttle: 1.0, ..Input::default() });
            assert!(car.speed <= top + 0.3, "{} at {}", car.speed, car.s);
        }
        assert!(car.speed > top - 1.0, "{}", car.speed);
    }

    #[test]
    fn every_ball_gets_off_the_disk() {
        for s in (1380..2070).step_by(20) {
            for x in [-9.0, 0.0, 3.4, 6.0, GUTTER] {
                let mut ball = Ball { teed: false, ..Ball::resting_at(x, s as f32) };
                for _ in 0..40 * TICK_RATE {
                    ball.step(Road::HardDrive, DT);
                }
                let there = (ball.pos.x, ball.pos.s);
                assert!(Road::HardDrive.carry(there.0, there.1).is_none(), "from {x}, {s} it is still at {there:?}");
                assert!(ball.vel.s.abs() < 0.2, "from {x}, {s} it still rolls at {} at {there:?}", ball.vel.s);
            }
        }
    }

    #[test]
    fn a_truck_in_the_next_lane_hardly_moves_as_seen_from_the_disk() {
        let mut w = alone(CarKind::Coupe, 0.0, 1700.0);
        w.phase = Phase::Playing;
        let trucks = |w: &World| -> Vec<(usize, f32)> {
            let near = (0..w.traffic.vehicles.len()).filter_map(|i| Some((i, w.vehicle(i)?)));
            near.filter(|(_, b)| b.x > 0.0 && b.x < 13.0 && b.vs > 0.0 && (b.s - w.car.s).abs() < 60.0).map(|(i, b)| (i, b.s - w.car.s)).collect()
        };
        let before = trucks(&w);
        let mut events = Vec::new();
        for _ in 0..3 * TICK_RATE {
            w.step(Input::default(), &mut events);
        }
        assert!(events.iter().all(|e| !matches!(e, Event::NearMiss(..) | Event::Crash)), "{events:?}");
        let after = trucks(&w);
        for (i, gap) in before {
            if let Some(now) = after.iter().find(|a| a.0 == i) {
                assert!((now.1 - gap).abs() < 45.0, "vehicle {i} went from {gap} to {}", now.1);
            }
        }
    }
}
