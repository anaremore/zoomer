//! The jet that shares the runway with the cars, in plain shapes but in its true size.
//!
//! Its middle is on the ground between the main wheels, and its nose points along -z. Where the wheels are is only
//! written down in `sim::airport`; this puts the rest of the plane on top of them.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;
use sim::{
    TICK_RATE, World,
    airport::{BELLY, LANDS, LIFTS_OFF, NOSE, ROUND, TRACK, since_touch, wheels},
};

use super::{BLUE, CREAM, DARK, YELLOW, slab, there, v};
use crate::art::Shape;

/// From the main wheels to the tip of the nose and to the end of the tail.
const LONG: (f32, f32) = (28.0, 16.0);
/// Half as thick as its body, and half its span.
const THICK: f32 = 2.6;
const SPAN: f32 = 22.0;
/// The engines: how far out, how high their undersides are, and half as thick.
const ENGINE: (f32, f32, f32) = (8.5, 5.9, 1.5);

/// The time in steps, with what has passed since the last one: pictures lie between two steps.
pub fn clock(w: &World) -> (u32, f32) {
    let steps = w.time * TICK_RATE as f32;
    let whole = steps.floor();
    (whole as u32, steps - whole)
}

/// Seconds since each of the two jets touched down. One of them is always far away, and they take turns. Each stays
/// the same one until it is out of sight.
pub fn times(w: &World) -> [f32; 2] {
    let (tick, part) = clock(w);
    let since = since_touch(tick);
    let t = since + part / TICK_RATE as f32;
    let landed = ((tick as f32 - since * TICK_RATE as f32 - LANDS as f32) / ROUND as f32).round() as i32;
    let every = ROUND as f32 / TICK_RATE as f32;
    let other = if t < -4.0 { t + every } else { t - every };
    if landed.rem_euclid(2) == 0 { [t, other] } else { [other, t] }
}

/// The whole plane so many seconds after it touched down. Always on the line of the runway, also where that has not
/// begun yet.
pub fn place(t: f32) -> Transform {
    let [main, _, nose] = wheels(t);
    let up = ((nose.y - main.y) / NOSE).asin();
    there(0.0, 0.0, LIFTS_OFF) * Transform::from_xyz(0.0, main.y, LIFTS_OFF - main.s).with_rotation(Quat::from_rotation_x(up))
}

/// How high a camera may be here without being in the belly or in an engine. It comes down before they arrive.
pub fn headroom(w: &World, eye: Vec3) -> f32 {
    let least = |t: f32| {
        let on = place(t);
        let p = on.compute_affine().inverse().transform_point3(eye);
        let below = |beside: f32, (front, back): (f32, f32), high: f32| {
            let away = beside.max(-front - p.z).max(p.z - back).max(0.0);
            (on * v(p.x, high - 0.3 + away * 0.6, p.z)).y
        };
        below(p.x.abs() - THICK, LONG, BELLY).min(below((p.x.abs() - ENGINE.0).abs() - ENGINE.2, (7.0, -1.0), ENGINE.1))
    };
    times(w).map(least).into_iter().fold(f32::MAX, f32::min)
}

/// A round body along -z from radius and place, its end first.
fn round(m: &mut Shape, at: Vec3, profile: &[(f32, f32)], sides: usize, color: impl Fn(usize) -> crate::art::Rgb) {
    let mut it = Shape::new();
    it.lathe(Vec3::ZERO, profile, sides, color);
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
}

pub fn jet() -> Shape {
    let mut body = Shape::new();
    let middle = BELLY + THICK;
    let r = THICK;
    let profile = [(0.0, 0.0), (0.45, 0.2), (1.3, 4.0), (2.1, 8.0), (r, 12.5), (r, 36.0), (2.35, 39.0), (1.7, 41.6), (0.85, 43.4), (0.0, 44.0)];
    round(&mut body, v(0.0, middle, LONG.1), &profile, 12, |i| if i < 3 { BLUE } else { CREAM });
    // Its tail goes up, so that it doesn't scrape along the runway.
    let mut m = body.moved(|p| p + Vec3::Y * ((p.z - 3.0) / 13.0).max(0.0).powi(2) * 1.6);
    m.cube(v(0.0, middle + 0.9, -26.1), v(2.3, 0.6, 1.5), DARK);
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * (THICK - 0.06), middle + 0.35, -8.0), v(0.16, 0.4, 30.0), BLUE);
    }

    let mut half = Shape::new();
    let top = 2.0 * THICK + BELLY;
    // Seen from above, counter-clockwise from the leading edge at the body.
    let wing = [v(0.0, top + 0.1, -6.0), v(0.0, top + 0.1, 2.6), v(SPAN, top - 0.5, 4.4), v(SPAN, top - 0.5, 1.6)];
    slab(&mut half, wing, Vec3::NEG_Y * 0.45, CREAM);
    let out = v(ENGINE.0, ENGINE.1 + ENGINE.2, 0.0);
    round(&mut half, out + Vec3::Z * -1.2, &[(0.0, 0.0), (0.8, 0.0), (1.2, 1.2), (ENGINE.2, 3.0), (ENGINE.2, 5.0), (1.3, 5.6)], 12, |i| if i < 2 { DARK } else { BLUE });
    half.add(Shape::new().disc(Vec3::ZERO, 1.3, DARK), Transform::from_translation(out + Vec3::Z * -6.79).with_rotation(Quat::from_rotation_y(TAU / 2.0)));
    half.cube(v(ENGINE.0, top - 0.45, -2.6), v(0.4, 0.7, 3.4), CREAM);
    // The small wing on top of the fin.
    slab(&mut half, [v(0.0, 14.0, 11.6), v(0.0, 14.0, 15.4), v(6.5, 14.0, 16.0), v(6.5, 14.0, 14.2)], Vec3::NEG_Y * 0.3, CREAM);
    // Two wheels one behind the other on each side, and two beside each other at the nose.
    for z in [-0.82, 0.82] {
        half.wheel(v(TRACK, 0.78, z), 0.78, 0.8, YELLOW);
    }
    half.rod(v(TRACK, 0.78, -0.82), v(TRACK, 0.78, 0.82), 0.14, 5, DARK);
    half.rod(v(TRACK, 0.78, 0.0), v(1.5, BELLY + 0.8, 0.0), 0.2, 6, CREAM);
    half.wheel(v(0.27, 0.72, -NOSE), 0.72, 0.42, YELLOW);
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
    m.rod(v(0.0, 0.72, -NOSE), v(0.0, BELLY + 0.6, -NOSE), 0.18, 6, CREAM);

    let fin = [v(0.25, top - 0.4, 14.6), v(0.25, top - 0.4, 7.0), v(0.25, 13.8, 12.0), v(0.25, 13.8, 15.4)];
    slab(&mut m, fin, Vec3::NEG_X * 0.5, BLUE);
    // Its lights, which are seen in the mirror long before it.
    m.glowing();
    for (x, y, z) in [(-1.0, BELLY + 0.6, -24.6), (1.0, BELLY + 0.6, -24.6), (-5.5, top - 0.5, -4.7), (5.5, top - 0.5, -4.7)] {
        m.sphere(v(x, y, z), Vec3::splat(0.34), (4, 6), |_, _| 0xFFF3C8);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Mode, Road};

    /// A world at this step, or a part of one later.
    fn at_step(tick: f32) -> World {
        let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(Road::FinalApproach);
        w.time = tick / TICK_RATE as f32;
        w
    }

    /// The picture agrees with the rules: every wheel is drawn where cars are pushed aside.
    #[test]
    fn wheels_are_where_the_rules_say() {
        for i in -40..80 {
            let t = i as f32 * 0.1;
            for (wheel, x, z) in wheels(t).into_iter().zip([-TRACK, TRACK, 0.0]).map(|(w, x)| (w, x, if x == 0.0 { -NOSE } else { 0.0 })) {
                let (across, s) = crate::track::on_road(Road::FinalApproach, place(t) * v(x, 0.0, z), wheel.s);
                let y = (place(t) * v(x, 0.0, z)).y;
                // Before the runway it is not over the road at all. In a climb the nose is a little further back.
                let on = wheel.s > 2210.0;
                assert!((y - wheel.y).abs() < 0.05, "{t} s: {y} and not {}", wheel.y);
                assert!(!on || (across - wheel.x).abs() < 0.05 && (s - wheel.s).abs() < 1.1, "{t} s: {across}, {s} and not {wheel:?}");
            }
        }
    }

    /// It is as big as the plan says, and nothing but wheels and legs hangs below its belly.
    #[test]
    fn it_has_its_true_size() {
        let (low, high) = jet().bounds();
        assert!((high.z - low.z - 44.0).abs() < 0.3 && (high.x - low.x - 44.0).abs() < 0.1 && (high.y - 14.0).abs() < 0.1 && low.y.abs() < 0.05, "{low} {high}");
        assert!(jet().points().all(|p| p.y > BELLY - 0.05 || p.x.abs() < TRACK + 0.45 && (p.z.abs() < 1.65 || (p.z + NOSE).abs() < 1.05)));
        assert!(jet().triangles() < 6000);
    }

    /// Neither of the two is ever put somewhere else while anybody could see it.
    #[test]
    fn jets_come_and_go_far_away() {
        let mut before = times(&at_step(0.0)).map(place);
        for step in 1..3 * ROUND * 2 {
            let now = times(&at_step(step as f32 / 2.0)).map(place);
            for (a, b) in before.iter().zip(&now) {
                let (near, far) = (a.translation.distance(b.translation), (b.translation.y).min(a.translation.y));
                assert!(near < 0.5 || far > 60.0, "step {step}: {} to {}", a.translation, b.translation);
            }
            before = now;
        }
    }

    /// The camera is under it when it is overhead, and is left alone otherwise.
    #[test]
    fn the_camera_stays_below_the_belly() {
        let under = |tick: f32, x: f32, s: f32| {
            let w = at_step(tick);
            headroom(&w, crate::track::at(Road::FinalApproach, x, 3.5, s)) - w.road.elevation(s)
        };
        let main = wheels(since_touch(LANDS + 480))[0].s;
        let tick = (LANDS + 480) as f32;
        assert!((under(tick, 0.0, main + 10.0) - 3.9).abs() < 0.05);
        assert!(under(tick, 0.0, main - 60.0) > 20.0 && under(tick, 0.0, main + 80.0) > 20.0);
        assert!(under(tick, 5.5, main + 10.0) > 5.0);
    }
}
