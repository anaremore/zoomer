//! Bunker Hill: twice round a motocross track, and only on the dirt bike.
//!
//! As on the oval `s` goes on through both laps, and there is one way round. It is narrow, so everybody starts side by side.
//! All heights are here, also those of the hill itself: `Road::elevation` is for what a whole road does, with everything
//! on it, and here one rides up the hill and flies off it with the same wheels.

use std::sync::OnceLock;

use crate::{CarKind, GRAVITY, Ground, dirt, exact::Exact, quarry};

/// Once round, along the middle.
pub const LAP: f32 = 1500.0;
/// Half as wide as the track is.
pub const HALF: f32 = 5.5;
/// Everybody waits here, before the line.
pub const GRID: f32 = -22.0;
/// From one of them to the next.
const APART: f32 = 1.6;
/// Bends tighten and open out over this distance. Both ends of the lap meet only with exactly these numbers.
const EASE: f32 = 12.0;
pub const BENDS: [(f32, f32, f32); 14] = [
    // The bowl.
    (203.9283, 248.6559, -26.0), (254.1066, 316.7038, -26.0),
    // The flat hairpin.
    (402.8798, 439.5942, 19.0), (445.0443, 493.9325, 20.0),
    // Up the hill.
    (571.7258, 603.9836, -25.0), (626.1134, 688.4209, -29.0),
    // The one that falls away, and the one below The Drop.
    (721.2725, 757.5046, -33.0), (853.4109, 907.4659, -29.0),
    // Through the sand.
    (960.84, 992.867, 18.0), (1003.9891, 1050.4295, 18.0),
    // Over the small hill, and home.
    (1131.9586, 1181.2634, -25.0), (1195.0234, 1238.8707, -25.0), (1304.7266, 1339.721, -38.0), (1400.0899, 1450.0, -33.0),
];

/// One place on the way up and down: where it is, how high, and how steep before and after it.
type Knot = (f32, f32, f32, f32);

const fn knot(s: f32, high: f32, before: f32, after: f32) -> Knot {
    (s, high, before, after)
}

/// The hills and the jumps on them. Between two of these the ground follows a smooth curve.
pub const KNOTS: &[Knot] = &[
    knot(0.0, 0.0, 0.0, 0.0),
    // A small table after the line.
    knot(16.0, 0.0, 0.0, 0.0),
    knot(27.0, 2.0, 0.22, 0.0),
    knot(36.0, 2.0, 0.0, -0.2),
    knot(48.0, 0.0, 0.0, 0.0),
    // The table.
    knot(333.0, 0.0, 0.0, 0.0),
    knot(347.0, 3.0, 0.28, 0.0),
    knot(367.0, 3.0, 0.0, -0.3),
    knot(381.0, 0.0, 0.0, 0.0),
    // The rhythm lane: six of them, each a little higher up than the last.
    knot(497.0, 0.0, 0.0, 0.0),
    knot(503.5, 1.5, 0.3, -0.3),
    knot(509.5, 0.3, 0.0, 0.0),
    knot(515.5, 1.8, 0.3, -0.3),
    knot(521.5, 0.6, 0.0, 0.0),
    knot(527.5, 2.6, 0.34, -0.34),
    knot(533.5, 0.9, 0.0, 0.0),
    knot(539.5, 2.4, 0.3, -0.3),
    knot(545.5, 1.2, 0.0, 0.0),
    knot(551.5, 2.7, 0.3, -0.3),
    knot(557.5, 1.5, 0.0, 0.0),
    knot(563.5, 3.5, 0.34, -0.3),
    knot(571.0, 2.0, 0.0, 0.0),
    // Up the hill, and up a step on it.
    knot(606.0, 4.7, 0.1, 0.1),
    knot(613.0, 5.6, 0.2, 0.2),
    knot(621.0, 8.8, 0.46, 0.06),
    knot(636.0, 9.7, 0.06, 0.06),
    knot(686.0, 13.0, 0.05, 0.05),
    knot(735.0, 14.0, 0.0, 0.0),
    // The Drop.
    knot(763.0, 14.0, 0.0, 0.0),
    knot(772.0, 14.8, 0.15, -0.1),
    knot(786.0, 12.2, -0.26, -0.26),
    knot(814.0, 5.0, -0.25, -0.25),
    knot(838.0, 2.9, -0.03, -0.03),
    knot(907.0, 1.6, -0.01, -0.01),
    knot(970.0, 1.0, 0.0, 0.0),
    // Out of the sand and up over the double.
    knot(1050.0, 1.0, 0.0, 0.0),
    knot(1064.0, 1.8, 0.07, 0.07),
    knot(1073.0, 3.9, 0.32, -0.25),
    knot(1080.0, 2.7, 0.0, 0.0),
    knot(1088.0, 4.5, 0.3, -0.2),
    knot(1100.0, 3.9, 0.03, 0.03),
    knot(1124.0, 5.6, 0.07, 0.07),
    knot(1152.0, 7.0, 0.02, 0.02),
    knot(1244.0, 7.5, 0.0, 0.0),
    // The big line, down off the small hill.
    knot(1254.0, 9.0, 0.28, -0.3),
    knot(1260.0, 7.5, 0.0, 0.0),
    knot(1266.0, 8.2, 0.24, -0.3),
    knot(1272.0, 6.5, 0.0, 0.0),
    knot(1278.0, 7.2, 0.24, -0.26),
    knot(1296.0, 2.4, -0.22, -0.22),
    knot(1316.0, 0.5, -0.03, -0.03),
    knot(1340.0, 0.0, 0.0, 0.0),
    knot(LAP, 0.0, 0.0, 0.0),
];
/// Up from here a lip is as steep as that, and after it that much less steep. A hill on its own is no lip.
const KICKS: f32 = 0.1;
/// How far one may fly from each lip: the lip, and where there is something else again.
const LANDS: [(f32, f32); 14] = [
    (27.0, 78.0), (347.0, 390.0),
    (503.5, 569.0), (515.5, 569.0), (527.5, 569.0), (539.5, 569.0), (551.5, 569.0), (563.5, 580.0),
    (621.0, 640.0), (772.0, 836.0), (1073.0, 1112.0), (1088.0, 1112.0),
    (1254.0, 1297.0), (1266.0, 1297.0),
];
/// The whoops: where they are, how many, and how high.
pub const WHOOPS: (f32, f32) = (80.0, 138.0);
const MANY: f32 = 9.0;
const WHOOP: f32 = 0.75;

/// The bends with a bank on the outside: from where to where, on which side, and how high it gets.
pub const BERMS: [(f32, f32, f32, f32); 7] = [
    (196.0, 325.0, 1.0, 2.2), (564.0, 612.0, 1.0, 1.0), (622.0, 696.0, 1.0, 1.6), (845.0, 916.0, 1.0, 1.8),
    (1124.0, 1247.0, 1.0, 1.6), (1298.0, 1346.0, 1.0, 1.0), (1393.0, 1457.0, 1.0, 1.6),
];
/// It begins here across the track, seen from the middle towards the outside.
const FOOT: f32 = -1.0;
/// The one turn that falls away to the outside instead: from where to where, and how much with every meter.
pub const FALLS: (f32, f32, f32) = (712.0, 764.0, 0.07);
/// It takes this long to get there.
const RISES: f32 = 16.0;

/// Deep sand, from one side to the other.
pub const SANDY: (f32, f32) = (912.0, 1049.0);
/// Half as wide as the packed line is, and how far up on a bank or to the inside of a flat bend it runs.
const NARROW: f32 = 3.0;
const ASIDE: f32 = 2.2;

/// See `Road::curvature`.
pub(crate) fn curvature(s: f32) -> f32 {
    let s = s.wrapped(LAP);
    let on = BENDS.iter().find(|b| s > b.0 && s < b.1);
    on.map_or(0.0, |&(start, end, radius)| {
        let t = ((s - start).min(end - s) / EASE).min(1.0);
        t * t * (3.0 - 2.0 * t) / radius
    })
}

/// How high the middle is there, and how steep.
fn hill(s: f32) -> (f32, f32) {
    if s > WHOOPS.0 && s < WHOOPS.1 {
        let each = std::f32::consts::TAU * MANY / (WHOOPS.1 - WHOOPS.0);
        let (sin, cos) = ((s - WHOOPS.0) * each).sine_cosine();
        return (WHOOP / 2.0 * (1.0 - cos), WHOOP / 2.0 * each * sin);
    }
    let i = KNOTS.iter().position(|k| s <= k.0).unwrap_or(0).max(1);
    let ((from, low, _, up), (to, high, down, _)) = (KNOTS[i - 1], KNOTS[i]);
    let long = to - from;
    let u = (s - from) / long;
    let (up, down, rise) = (up * long, down * long, high - low);
    // The cubic curve with these heights and slopes at both ends.
    let (b, c) = (3.0 * rise - 2.0 * up - down, up + down - 2.0 * rise);
    (low + u * (up + u * (b + u * c)), (up + u * (2.0 * b + u * 3.0 * c)) / long)
}

/// How much there is of something that begins and ends there, 0..1, and how much more with every meter.
fn eased(s: f32, start: f32, end: f32) -> (f32, f32) {
    let (from, left) = ((s - start) / RISES, (end - s) / RISES);
    let u = from.min(left).clamp(0.0, 1.0);
    (u * u * (3.0 - 2.0 * u), 6.0 * u * (1.0 - u) / RISES * if from < left { 1.0 } else { -1.0 })
}

/// How much higher or lower it is there than in the middle, how steep across, and how steep along.
fn tilted(x: f32, s: f32) -> (f32, f32, f32) {
    if s > FALLS.0 && s < FALLS.1 {
        // That bend goes left, so the outside is on the right.
        let ((share, turns), x) = (eased(s, FALLS.0, FALLS.1), x.clamp(-HALF, HALF));
        return (-FALLS.2 * x * share, -FALLS.2 * share, -FALLS.2 * x * turns);
    }
    let Some(&(start, end, side, high)) = BERMS.iter().find(|b| s > b.0 && s < b.1) else { return (0.0, 0.0, 0.0) };
    let ((share, turns), wide) = (eased(s, start, end), HALF - FOOT);
    let up = ((x * side).min(HALF) - FOOT) / wide;
    if up <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    (high * up * up * share, 2.0 * high * up / wide * share * side, high * up * up * turns)
}

pub(crate) fn floor(x: f32, s: f32) -> f32 {
    let s = s.wrapped(LAP);
    hill(s).0 + tilted(x, s).0
}

/// How steep that is, across and along.
pub(crate) fn slope(x: f32, s: f32) -> (f32, f32) {
    let s = s.wrapped(LAP);
    let (_, across, along) = tilted(x, s);
    (across, along + hill(s).1)
}

/// The lip that whatever went from one of these places to the other has just left.
pub(crate) fn over_lip(from: f32, to: f32) -> Option<f32> {
    let a = from.wrapped(LAP);
    let b = a + (to - from);
    KNOTS.iter().find(|k| k.2 > KICKS && k.3 < k.2 - KICKS && a <= k.0 && b > k.0).map(|k| from + (k.0 - a))
}

/// Both edges of the packed line there.
pub fn packed(s: f32) -> (f32, f32) {
    let s = s.wrapped(LAP);
    let middle = if let Some(b) = BERMS.iter().find(|b| s > b.0 && s < b.1) {
        // Up on the bank.
        b.2 * ASIDE * eased(s, b.0, b.1).0
    } else {
        // Flat bends are quickest on the inside.
        let bend = curvature(s);
        bend.sign() * ASIDE * (bend.abs() * 20.0).min(1.0)
    };
    (middle - NARROW, middle + NARROW)
}

pub(crate) fn ground(x: f32, s: f32) -> Ground {
    if (SANDY.0..SANDY.1).contains(&s.wrapped(LAP)) {
        return Ground::Sand;
    }
    let (from, to) = packed(s);
    if x > from && x < to { Ground::Packed } else { Ground::Loose }
}

/// Side by side, the first two in the middle.
pub(crate) fn grid(slot: usize) -> (f32, f32) {
    let out = APART * ((slot / 2) as f32 + 0.5);
    (if slot % 2 == 0 { -out } else { out }, GRID)
}

/// Where somebody comes down who goes over that lip at this speed, and how hard.
fn comes_down(lip: f32, speed: f32, springy: f32) -> (f32, f32) {
    const DT: f32 = 1.0 / 60.0;
    let (mut s, mut y) = (lip, hill(lip).0);
    let kick = KNOTS.iter().find(|k| k.0 == lip).map_or(0.0, |k| k.2);
    let mut rise = kick * speed * quarry::hop(springy, 0.0);
    loop {
        rise -= GRAVITY * DT;
        (s, y) = (s + speed * DT, y + rise * DT);
        let (ground, steep) = hill(s.wrapped(LAP));
        if y <= ground {
            return (s, steep * speed - rise);
        }
    }
}

/// How fast somebody on the dirt bike should be for the jumps ahead, if they brake from now on: as fast as lands well.
pub(crate) fn dares(s: f32) -> f32 {
    const SEES: f32 = 130.0;
    const BRAKES: f32 = 6.0;
    const MINDS: f32 = 1.0;
    static MOST: OnceLock<[f32; LANDS.len()]> = OnceLock::new();
    let most = MOST.get_or_init(|| {
        let spec = CarKind::DirtBike.spec();
        LANDS.map(|(lip, end)| {
            // What a hard landing takes has to be made up for over some way.
            let worth = |speed: f32| {
                let (there, met) = comes_down(lip, speed, spec.springy());
                let left = dirt::sinks_in(speed, met * (1.0 - quarry::SPRINGS.2 * spec.springy()), spec.springy());
                if there < end - 2.0 { speed - MINDS * (speed - left) } else { 0.0 }
            };
            (0..32).map(|i| 42.0 - i as f32).fold(10.0, |best, v| if worth(v) > worth(best) { v } else { best })
        })
    });
    let s = s.wrapped(LAP);
    let ahead = LANDS.iter().zip(most).filter(|((lip, _), _)| (0.0..SEES).contains(&(lip - s)));
    ahead.map(|((lip, _), most)| (most * most + 2.0 * BRAKES * (lip - s)).sqrt()).fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{COURSE_LENGTH, Event, Input, Mode, Phase, Road, World, bot};

    #[test]
    fn both_ends_of_the_lap_meet() {
        let (mut x, mut y, mut way) = (0.0_f64, 0.0_f64, 0.0_f64);
        const STEP: f64 = 1.0 / 40.0;
        for i in 0..(f64::from(LAP) / STEP) as usize {
            let turn = f64::from(curvature(((i as f64 + 0.5) * STEP) as f32)) * STEP;
            (x, y) = (x + (way + turn / 2.0).sin() * STEP, y + (way + turn / 2.0).cos() * STEP);
            way += turn;
        }
        assert!(x.hypot(y) < 0.02 && (way + std::f64::consts::TAU).abs() < 1e-3, "{x} {y} {way}");
        // The ground has no steps in it, and is as steep as it says.
        for i in 0..(LAP * 20.0) as usize {
            let s = i as f32 * 0.05;
            for x in [-5.0, -2.0, 0.0, 3.0, 5.4] {
                let more = floor(x, s + 0.05) - floor(x, s);
                let says = (slope(x, s).1 + slope(x, s + 0.05).1) * 0.025;
                assert!((more - says).abs() < 0.03, "{x} {s}: {more} {says}");
            }
        }
        assert!(LAP * 2.0 == COURSE_LENGTH && hill(0.0) == hill(LAP));
    }

    /// Everybody who starts there gets to the end, from every place on the grid, and whoever falls off on the way too.
    #[test]
    fn the_dirt_bike_gets_round() {
        let places = [60.0, 110.0, 250.0, 347.0, 440.0, 527.0, 618.0, 700.0, 740.0, 790.0, 880.0, 1000.0, 1080.0, 1210.0, 1262.0];
        let all: Vec<_> = (0..6).map(|slot| (slot, None)).chain(places.map(|s| (0, Some(s)))).collect();
        bot::in_parallel(&all, |&(slot, falls)| {
            let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(Road::BunkerHill).with_car(CarKind::DirtBike).with_slot(slot);
            let (mut input, mut events, mut crashes) = (Input::default(), Vec::new(), 0);
            if let Some(s) = falls {
                w.phase = Phase::Playing;
                (w.car.x, w.car.s, w.car.fall.y, w.car.speed, w.crashed) = (0.0, s, floor(0.0, s), 12.0, 1.0);
            }
            while w.phase != Phase::Done && w.clock < 300.0 {
                if w.tick % 8 == 0 {
                    input = bot::drive(&w);
                }
                w.step(input, &mut events);
                input = input.spent();
                crashes += events.drain(..).filter(|e| matches!(e, Event::Crash)).count();
            }
            assert!(w.phase == Phase::Done && crashes < 3, "{slot} {falls:?}: {} {} {crashes}", w.clock, w.car.s);
        });
    }
}
