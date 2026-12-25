//! The jet that shares the runway with the cars, and those like it that only stand around: see `parked`.
//!
//! Its middle is on the ground between the main wheels, and its nose points along -z. Where the wheels are is only
//! written down in `sim::airport`; this puts the rest of the plane on top of them.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::{
    TICK_RATE, World,
    airport::{BELLY, LANDS, LIFTS_OFF, NOSE, ROUND, TRACK, since_touch, wheels},
};

use super::{AMBER, BLUE, CREAM, DARK, EDGE_LAMP, MINT, ORANGE, STEEL, YELLOW, slab, there, v};
use crate::{
    art::{Rgb, Shape},
    lettering::Face,
    signs::{Corner, board, disk, sheet, write},
};

/// From the main wheels to the tip of the nose and to the end of the tail.
const LONG: (f32, f32) = (28.0, 16.0);
/// Half as thick as its body, and half its span.
const THICK: f32 = 2.6;
const SPAN: f32 = 22.0;
/// The engines: how far out, how high their undersides are, and half as thick.
const ENGINE: (f32, f32, f32) = (8.5, 5.9, 1.5);

/// The time in steps as the rules here count them, with what has passed since the last one: pictures lie between two steps.
pub fn clock(w: &World) -> (u32, f32) {
    let steps = w.time * TICK_RATE as f32;
    let whole = steps.floor();
    (w.beat(whole as u32), steps - whole)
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
pub fn round(m: &mut Shape, at: Vec3, profile: &[(f32, f32)], sides: usize, color: impl Fn(usize) -> Rgb) {
    let mut it = Shape::new();
    it.lathe(Vec3::ZERO, profile, sides, color);
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
}

// ---------------------------------------------------------------- Airlines

/// Who flies here. Each has its picture on the tail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Airline {
    /// Tries again: a ball and an arrow that goes around it.
    Mulligan,
    /// Goes up steeply: a club.
    Wedge,
    /// One stripe more than it needs.
    Bogey,
    /// A piece of turf that flies further than the ball.
    Divot,
}

impl Airline {
    pub fn name(self) -> &'static str {
        ["AIR MULLIGAN", "WEDGE JET", "BOGEY AIR", "FLYING DIVOT"][self as usize]
    }

    /// Its belly, its tail and engines, and the line between belly and body.
    fn colors(self) -> [Rgb; 3] {
        [[BLUE, BLUE, YELLOW], [0x2F7F78, 0x2F7F78, MINT], [DARK, YELLOW, ORANGE], [0x8A5A3A, 0x3F7A46, 0x8FC06A]][self as usize]
    }
}

/// A flat outline, counter-clockwise and seen whole from its first corner.
fn flat(m: &mut Shape, z: f32, color: Rgb, points: &[(f32, f32)]) {
    let p = |i: usize| v(points[i].0, points[i].1, z);
    for i in 1..points.len() - 1 {
        m.tri(p(0), p(i), p(i + 1), color);
    }
}

/// The picture on the tail, facing +z, about 1.7 to each side.
pub fn emblem(line: Airline) -> Shape {
    let mut m = Shape::new();
    match line {
        Airline::Mulligan => {
            let p = |a: f32, r: f32| v(a.cos() * r, a.sin() * r, 0.0);
            let steps = 18;
            let a = |i: usize| 0.95 + i as f32 / steps as f32 * 4.9;
            for i in 0..steps {
                m.quad(p(a(i), 1.05), p(a(i), 1.6), p(a(i + 1), 1.6), p(a(i + 1), 1.05), YELLOW);
            }
            m.tri(p(a(steps), 0.62), p(a(steps), 2.05), p(a(steps) + 0.68, 1.36), YELLOW);
            disk(&mut m, Vec3::Z * 0.02, 0.68, 0xFFFDF2);
        }
        Airline::Wedge => {
            flat(&mut m, 0.0, CREAM, &[(0.72, -0.5), (1.12, -0.42), (0.62, 1.9), (0.3, 1.9)]);
            flat(&mut m, 0.02, YELLOW, &[(-1.7, -1.5), (0.9, -1.5), (1.25, -1.1), (1.15, -0.3), (0.7, -0.25), (-1.6, -0.75)]);
            for k in 0..3 {
                let x = -0.9 + k as f32 * 0.5;
                flat(&mut m, 0.04, DARK, &[(x, -1.32), (x + 0.16, -1.32), (x + 0.16, -0.76 + 0.1 * k as f32), (x, -0.8 + 0.1 * k as f32)]);
            }
        }
        Airline::Bogey => {
            for k in 0..3 {
                let y = -1.75 + k as f32 * 1.0;
                flat(&mut m, 0.0, DARK, &[(-1.75, y), (1.55, y + 0.35), (1.55, y + 0.85), (-1.75, y + 0.5)]);
            }
        }
        Airline::Divot => {
            // What flies, the hole it left, and the ball, which is still there.
            let mut turf = Shape::new();
            flat(&mut turf, 0.0, 0xB07A4A, &[(-1.2, 0.05), (-0.8, -0.6), (0.1, -0.85), (0.9, -0.5), (1.25, 0.05)]);
            flat(&mut turf, 0.02, 0xA9D77C, &[(-1.3, 0.0), (1.35, 0.0), (1.2, 0.5), (0.7, 0.3), (0.4, 0.62), (0.0, 0.32), (-0.4, 0.62), (-0.8, 0.3), (-1.15, 0.5)]);
            m.add(&turf, Transform::from_xyz(0.2, 0.75, 0.0).with_rotation(Quat::from_rotation_z(0.42)));
            flat(&mut m, 0.0, 0xA9D77C, &[(-1.7, -1.75), (1.7, -1.75), (1.7, -1.4), (-1.7, -1.4)]);
            disk(&mut m, v(-0.95, -0.97, 0.02), 0.42, 0xFFFDF2);
        }
    }
    m
}

// -------------------------------------------------------------- The plane

/// Its wing so far from the middle: front and back edge, underside and how thick it is.
fn wing(x: f32) -> [f32; 4] {
    let t = x / SPAN;
    [(-6.0, 1.7), (2.7, 4.5), (8.75, 8.25), (1.0, 0.34)].map(|(a, b)| a + (b - a) * t)
}

/// The body from its nose to its tail: how far back, how thick, and how much higher than its middle.
const BODY: [(f32, f32, f32); 17] = [
    (0.0, 0.0, -0.62), (0.12, 0.5, -0.61), (0.5, 0.98, -0.56), (1.2, 1.46, -0.46), (2.0, 1.8, -0.33), (3.3, 2.2, -0.16), (4.8, 2.45, -0.05), (7.0, THICK, 0.0), (14.0, THICK, 0.0),
    (23.0, THICK, 0.0), (32.0, THICK, 0.05), (35.0, 2.45, 0.28), (38.0, 2.05, 0.72), (40.5, 1.5, 1.22), (42.6, 0.85, 1.62), (43.6, 0.42, 1.8), (44.0, 0.0, 1.85),
];

/// The jet that lands, and the only one that is not sure how. Without further ado it would be taken for a real one.
pub fn jet() -> Shape {
    let mut m = plane(Airline::Mulligan, "STUDENT PILOT");
    // A sign on its roof, as on every car one learns to drive in.
    m.cube(v(0.0, 9.5, -9.4), v(3.4, 0.5, 0.7), DARK);
    for turn in [0.0, PI] {
        let mut sign = Shape::new();
        board(&mut sign, v(0.0, 0.0, 0.2), (5.6, 1.7), Corner::Round(0.25), (0.2, 0.12), DARK, YELLOW);
        write(&mut sign, Face::Road, "STUDENT PILOT", v(0.0, 0.0, 0.24), 2.1, 5.0, DARK);
        m.add(&sign, Transform::from_xyz(0.0, 10.55, -9.4).with_rotation(Quat::from_rotation_y(turn)));
    }
    // And under its wings, for whoever it flies over: read from behind and below.
    for (side, word) in [(-1.0f32, "STUDENT"), (1.0, "PILOT")] {
        let x = 15.2;
        let [a, b, y, _] = wing(x);
        let turn = Quat::from_rotation_z(-side * 0.023) * Quat::from_rotation_y(-side * 0.2) * Quat::from_rotation_x(FRAC_PI_2);
        let mut words = Shape::new();
        write(&mut words, Face::Road, word, Vec3::ZERO, 4.4, 9.4, BLUE);
        m.add(&words, Transform::from_xyz(side * x, y - 0.05, (a + b) / 2.0).with_rotation(turn));
    }
    for (i, word) in ["MIND", "YOUR", "HEAD"].into_iter().enumerate() {
        let mut words = Shape::new();
        write(&mut words, Face::Road, word, Vec3::ZERO, 4.6, 2.9, CREAM);
        m.add(&words, Transform::from_xyz(0.0, BELLY - 0.04, -8.5 - i as f32 * 2.9).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    }
    m
}

/// One that stands around: the same plane, with its engines off and its stairs somewhere else. Its middle is on the ground
/// between the main wheels, its nose points along -z and is 28 m away, its tail 16 m. It is 44 m wide and 15.4 m high.
pub fn parked(line: Airline) -> Shape {
    let mut m = plane(line, line.name());
    for side in [-1.0f32, 1.0] {
        for z in [-1.95, 1.95] {
            m.block_at(side * TRACK, (0.0, 0.42), (0.5, z - 0.35, z + 0.35), (0.5, z - 0.1, z + 0.1), ORANGE);
        }
    }
    m
}

fn plane(line: Airline, says: &str) -> Shape {
    let [belly, trim, band] = line.colors();
    let middle = BELLY + THICK;
    let mut m = Shape::new();
    // Around it from below, over its right side.
    let around = 20;
    let rows: Vec<Vec<Vec3>> = BODY
        .iter()
        .map(|&(d, r, up)| (0..=around).map(|j| ((j % around) as f32 / around as f32 * TAU - FRAC_PI_2).sin_cos()).map(|(s, c)| v(c * r, middle + up + s * r, d - LONG.0)).collect())
        .collect();
    m.skin(&rows, |i, j| {
        Some(match (i, j.min(around - 1 - j)) {
            // The front windows go around its face, with a post between them that is put on below.
            (3 | 4, 7..=9) | (5, 6..=7) => 0x24406B,
            (0..=1, _) => band,
            (_, 0..=2) => belly,
            (_, 3) => band,
            _ => CREAM,
        })
    });
    let on = |d: f32, turn: f32| {
        let k = BODY.windows(2).find(|w| d <= w[1].0).unwrap();
        let t = (d - k[0].0) / (k[1].0 - k[0].0);
        let (r, up) = (k[0].1 + (k[1].1 - k[0].1) * t, k[0].2 + (k[1].2 - k[0].2) * t);
        v(turn.sin() * r, middle + up + turn.cos() * r, d - LONG.0)
    };
    for turn in [-0.92, 0.0, 0.92] {
        m.rod(on(1.2, turn), on(3.3, turn), 0.09, 5, CREAM);
    }
    for side in [-1.0f32, 1.0] {
        let turn = Quat::from_rotation_y(side * FRAC_PI_2);
        for i in 0..15 {
            let z = -21.0 + i as f32 * 1.8;
            let mut pane = Shape::new();
            sheet(&mut pane, Vec3::ZERO, (0.62, 0.78), Corner::Cut(0.2), 0x2B4A78);
            m.add(&pane, Transform::from_xyz(side * 2.37, middle + 1.17, z).with_rotation(turn * Quat::from_rotation_x(-0.45)));
        }
        let mut words = Shape::new();
        write(&mut words, Face::Road, says, Vec3::ZERO, 3.1, 14.6, DARK);
        m.add(&words, Transform::from_xyz(side * (THICK + 0.04), middle, -13.4).with_rotation(turn));
        // A door in the front, a little open in case somebody changes his mind.
        m.cube(v(side * 2.52, middle - 0.1, -22.6), v(0.22, 2.0, 1.1), trim);
    }

    let mut half = Shape::new();
    // From its back edge under it to the front, and back over it.
    let row = |x: f32| {
        let [a, b, y, t] = wing(x);
        [(1.0, 0.1), (0.35, 0.0), (0.06, 0.08), (0.0, 0.42), (0.08, 0.84), (0.3, 1.0), (0.72, 0.84), (1.0, 0.4), (1.0, 0.1)].map(|(d, up)| v(x, y + t * up, a + (b - a) * d)).to_vec()
    };
    let rows: Vec<Vec<Vec3>> = [0.0, 8.5, 19.6, SPAN].map(row).to_vec();
    half.skin(&rows, |i, j| Some(match (i, j) { (2, _) => trim, (_, 2 | 3) => STEEL, _ => CREAM }));
    let tip = &rows[3];
    for i in 1..tip.len() - 2 {
        half.tri(tip[0], tip[i], tip[i + 1], trim);
    }
    // Its tips are bent up, in another color than the tail, as from the side one sees them in front of it.
    slab(&mut half, [v(SPAN - 0.03, 8.3, 4.5), v(SPAN - 0.03, 8.3, 2.0), v(SPAN - 0.03, 10.3, 4.0), v(SPAN - 0.03, 10.3, 5.0)], Vec3::NEG_X * 0.22, band);
    // Flaps, as far down as they go.
    for (x0, x1) in [(3.0, 11.0), (11.5, 18.5)] {
        let p = |x: f32, back: f32, down: f32| {
            let [_, b, y, t] = wing(x);
            v(x, y + t * 0.4 - down, b + back)
        };
        slab(&mut half, [p(x0, 1.7, 1.15), p(x1, 1.3, 0.9), p(x1, -0.3, 0.0), p(x0, -0.3, 0.0)], v(0.0, -0.16, -0.08), STEEL);
    }
    let out = v(ENGINE.0, ENGINE.1 + ENGINE.2, 0.0);
    round(&mut half, out - Vec3::Z * 0.6, &[(0.0, -0.4), (0.5, 0.7)], 10, |_| STEEL);
    let shell = [(0.0, 1.5), (0.98, 1.5), (0.98, 0.9), (1.32, 1.6), (ENGINE.2, 3.1), (ENGINE.2, 5.4), (1.36, 5.95), (1.16, 5.95), (1.08, 5.4), (1.08, 4.9), (0.0, 4.9)];
    round(&mut half, out, &shell, 14, |i| match i { 3 | 4 => trim, 5 | 6 => 0xC9CFDA, 2 => STEEL, _ => DARK });
    round(&mut half, out, &[(0.36, 4.9), (0.28, 5.3), (0.0, 5.55)], 8, |_| CREAM);
    for k in 0..8 {
        let turn = Quat::from_rotation_z(k as f32 / 8.0 * TAU);
        let p = |x: f32, y: f32, z: f32| out + turn * v(x, y, -4.93 - z);
        half.quad(p(0.1, 0.33, 0.0), p(-0.1, 0.33, 0.12), p(-0.16, 1.03, 0.16), p(0.2, 1.03, 0.0), STEEL);
    }
    half.cube(v(ENGINE.0, 8.72, -2.4), v(0.42, 0.7, 4.2), CREAM);
    // The small wing on top of the fin.
    slab(&mut half, [v(0.0, 15.4, 11.6), v(0.0, 15.4, 15.8), v(6.6, 15.2, 16.0), v(6.6, 15.2, 14.0)], Vec3::NEG_Y * 0.34, trim);
    // Two wheels one behind the other on each side, and two beside each other at the nose.
    for z in [-0.82, 0.82] {
        half.wheel(v(TRACK, 0.78, z), 0.78, 0.8, YELLOW);
    }
    half.rod(v(TRACK, 0.78, -0.82), v(TRACK, 0.78, 0.82), 0.14, 5, DARK);
    half.rod(v(TRACK, 0.78, 0.0), v(1.5, BELLY + 0.8, 0.0), 0.2, 6, CREAM);
    half.wheel(v(0.27, 0.72, -NOSE), 0.72, 0.42, YELLOW);
    // Where the legs go once it flies.
    round(&mut half, v(1.75, BELLY + 1.12, 4.6), &[(0.0, 0.0), (0.6, 1.0), (1.05, 2.8), (1.05, 6.2), (0.6, 8.2), (0.0, 9.2)], 10, |_| belly);
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
    m.rod(v(0.0, 0.72, -NOSE), v(0.0, BELLY + 0.6, -NOSE), 0.18, 6, CREAM);

    let (low, high) = (8.6, 15.1);
    slab(&mut m, [v(0.27, low, 15.0), v(0.27, low, 5.2), v(0.27, high, 11.3), v(0.27, high, 15.9)], Vec3::NEG_X * 0.54, trim);
    if line == Airline::Bogey {
        // The one it can't afford. There was no room for it on the tail.
        slab(&mut m, [v(0.34, 13.05, 18.3), v(0.34, 13.4, 11.3), v(0.34, 13.95, 11.3), v(0.34, 13.6, 18.3)], Vec3::NEG_X * 0.68, ORANGE);
    }
    for side in [-1.0f32, 1.0] {
        let place = Transform::from_xyz(side * 0.31, 11.75, 12.4).with_rotation(Quat::from_rotation_y(side * FRAC_PI_2)).with_scale(Vec3::splat(1.08));
        m.add(&emblem(line), place);
    }
    // Its lights, which are seen in the mirror long before it.
    m.glowing();
    for (x, y, z) in [(-1.0, BELLY + 0.6, -24.6), (1.0, BELLY + 0.6, -24.6), (-5.5, 9.0, -4.7), (5.5, 9.0, -4.7)] {
        m.sphere(v(x, y, z), Vec3::splat(0.34), (4, 6), |_, _| 0xFFF3C8);
    }
    for (x, color) in [(-SPAN + 0.2, AMBER), (SPAN - 0.2, EDGE_LAMP)] {
        m.sphere(v(x, 10.45, 4.5), Vec3::splat(0.2), (4, 6), |_, _| color);
    }
    m.lit();
    m
}

/// The jet up close and two simpler ones, with from how far away on each is drawn (m).
pub fn versions() -> [(f32, Shape); 3] {
    let whole = jet();
    [(0.0, whole.clone()), (130.0, whole.merged(0.12)), (450.0, whole.merged(0.45))]
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Mode, Road};

    /// A world at this step, or a part of one later.
    fn at_step(tick: f32) -> World {
        let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(Road::FinalApproach);
        w.show_intro();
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
        assert!((high.z - low.z - 44.0).abs() < 0.3 && (high.x - low.x - 44.0).abs() < 0.1 && (high.y - 15.4).abs() < 0.1 && low.y.abs() < 0.05, "{low} {high}");
        assert!(jet().points().all(|p| p.y > BELLY - 0.05 || p.x.abs() < TRACK + 0.45 && (p.z.abs() < 1.65 || (p.z + NOSE).abs() < 1.05)));
        assert!(jet().triangles() < 6000, "{}", jet().triangles());
        for line in [Airline::Mulligan, Airline::Wedge, Airline::Bogey, Airline::Divot] {
            assert!(parked(line).triangles() < 6000);
        }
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
