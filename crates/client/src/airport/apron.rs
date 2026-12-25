//! Out on the apron: s 880 to 1465, with an engine on test that blows across the road. From there on the ground belongs to
//! the cargo plane, see `hull`.
//!
//! It is wide and open, so it is filled in rows: paint and lamps beside the road, planes and those who look after them behind
//! that, and buildings with light in them at the end. On the right nothing is high from the engine on, or it would hide the
//! face of the cargo plane. `places` is what stands around here.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::airport::BLAST;

use super::{
    AMBER, BLUE, CONCRETE, CREAM, DARK, EDGE_LAMP, Job, LINE, MINT, ORANGE, PATCH, Paint, ROAD, SEAM, STEEL, YELLOW, hall,
    jet::{Airline, parked},
    job, props, rand,
    shows::Stagehand,
    slab, there, turned, v, vehicles,
};
use crate::{
    art::{Rgb, Shape},
    crowd::{Holds, Seat, Way, beside},
    lettering::Face,
    people::{Character, rig::Joint},
    signs::{Icon, write},
    track::at,
};

mod places;

pub const TAXIWAY: Paint = Paint { lane: [0x59627A, 0x565F77], middle: [0x626B84, 0x5F6881], line: LINE, verge: 0x4A5268, barrier: [CREAM, 0x1E4F9C] };

/// The mouth of the engine on test, and how high its middle is.
pub const MOUTH: (f32, f32, f32) = (-21.0, 3.0, (BLAST.0 + BLAST.1) / 2.0);
/// How far the windsocks are from the middle of the road, how high they hang, and where.
pub const SOCK: (f32, f32) = (14.5, 7.0);
pub const SOCKS: [f32; 2] = [1050.0, 1105.0];

/// Sheets of paint lie on the concrete at these heights, above its joints: stains, tracks, lines along the road, those of the
/// planes, bars across them, and words.
const STAIN: f32 = -0.002;
const TRACK: f32 = 0.010;
const EDGE: f32 = 0.016;
const MARK: f32 = 0.022;
const BAR: f32 = 0.028;
const WORD: f32 = 0.034;

/// From here everything far from the road is measured, as that runs straight here: x to the right of it, z back along it.
const MIDDLE: f32 = 1130.0;

fn field(x: f32, y: f32, z: f32, turn: f32) -> Transform {
    there(0.0, 0.0, MIDDLE) * Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(turn))
}

/// Where planes stand: across, along, how far they are turned to the left, and whose they are. The ones that point at the road
/// also look back a little at whoever comes, and the ones in the bend show their tails.
const STANDS: [(f32, f32, f32, Airline); 9] = [
    (42.6, 950.0, 1.98, Airline::Bogey),
    (42.6, 1005.0, 1.98, Airline::Mulligan),
    (42.6, 1060.0, 1.98, Airline::Divot),
    (-42.8, 1082.0, -1.98, Airline::Wedge),
    (-42.8, 1197.0, -1.98, Airline::Bogey),
    (-31.6, 1253.0, 1.25, Airline::Divot),
    (-31.6, 1302.0, 1.25, Airline::Mulligan),
    (-31.6, 1351.0, 1.25, Airline::Wedge),
    (-31.6, 1400.0, 1.25, Airline::Bogey),
];

fn stand(i: usize) -> Transform {
    let (x, s, turn, _) = STANDS[i];
    turned(x, 0.0, s, turn)
}

pub fn build() -> Vec<Job> {
    let mut jobs = vec![
        job(test),
        job(|| Shape::new().add(&engine(), there(MOUTH.0, 0.0, MOUTH.2)).clone()),
        job(blown),
        job(gates),
        job(|| hangars(0)),
        job(|| hangars(1)),
        job(|| hangars(2)),
        job(tanks),
        job(pavement),
        job(horizon),
        job(yard),
        job(corner),
    ];
    for i in 0..STANDS.len() {
        jobs.push(job(move || Shape::new().add(&parked(STANDS[i].3), stand(i)).clone()));
        jobs.push(job(move || service(i)));
    }
    for i in 0..6 {
        jobs.push(job(move || beside_road(870.0 + i as f32 * 100.0)));
    }
    jobs
}

// ----------------------------------------------------------------- Ground

/// A line of paint through these points, all as high as they are.
fn trail(m: &mut Shape, points: &[Vec3], wide: f32, color: Rgb) {
    let side = |i: usize| {
        let (a, b) = (points[i.max(1) - 1], points[(i + 1).min(points.len() - 1)]);
        (b - a).cross(Vec3::Y).normalize_or_zero() * wide / 2.0
    };
    for i in 0..points.len() - 1 {
        let (a, b) = (side(i), side(i + 1));
        m.quad(points[i] - a, points[i] + a, points[i + 1] + b, points[i + 1] - b, color);
    }
}

/// A stain or a patch with an uneven edge. Seen from above.
fn blot(m: &mut Shape, place: Transform, (wide, long): (f32, f32), seed: i32, color: Rgb) {
    let count = 11;
    let p = |i: i32| {
        let (s, c) = ((i % count) as f32 / count as f32 * TAU).sin_cos();
        let r = 0.72 + 0.4 * rand(seed, i % count);
        place * v(c * wide * r, 0.0, -s * long * r)
    };
    for i in 0..count {
        m.tri(place * Vec3::ZERO, p(i), p(i + 1), color);
    }
}

/// Words on the ground, to be read on the way in the direction of the road.
fn words(m: &mut Shape, text: &str, place: Transform, size: f32, most: f32, color: Rgb) {
    let mut it = Shape::new();
    write(&mut it, Face::Stencil, text, Vec3::ZERO, size, most, color);
    m.add(&it, place * Transform::from_rotation(places::lying()));
}

/// What is painted around a plane, and everything that has to do with it.
fn service(i: usize) -> Shape {
    let mut m = Shape::new();
    let on = stand(i);
    let (x, s, _, _) = STANDS[i];
    let tail = x.abs() < 40.0;
    let p = |x: f32, z: f32, y: f32| on * v(x, y, z);
    // The line it came in on, and where its nose wheel has to stop. Nobody has ever hit it.
    let line = |m: &mut Shape, points: &[(f32, f32)], wide: f32, y: f32, color: Rgb| trail(m, &points.iter().map(|&(x, z)| p(x, z, y)).collect::<Vec<_>>(), wide, color);
    line(&mut m, &[(0.0, 8.0), (0.0, if tail { -30.0 } else { -25.0 })], 0.34, MARK, YELLOW);
    for (k, z) in [-23.4, -21.0, -18.6].into_iter().enumerate() {
        line(&mut m, &[(-1.6 - k as f32 * 0.3, z), (1.6 + k as f32 * 0.3, z)], 0.3, BAR, if k == 1 { DARK } else { YELLOW });
    }
    // Nobody may stand in here while it moves.
    let edge = [(3.4, if tail { -29.4 } else { -22.3 }), (22.6, -7.0), (22.8, 6.0), (4.5, 17.0)];
    for side in [-1.0f32, 1.0] {
        let points: Vec<(f32, f32)> = edge.iter().map(|&(x, z)| (x * side, z)).collect();
        line(&mut m, &points, 0.36, MARK, CREAM);
    }
    for (k, (x, z, w, l)) in [(-8.4, 0.6, 1.5, 2.4), (8.6, -1.0, 1.1, 1.6), (1.8, 4.0, 1.0, 2.6), (0.4, -17.0, 0.8, 1.4)].into_iter().enumerate() {
        let r = rand(i as i32 * 7, k as i32);
        blot(&mut m, on * Transform::from_xyz(x + r, STAIN + 0.006, z), (w * (0.8 + r * 0.6), l), i as i32 * 9 + k as i32, [0x8E93A6, 0x9CA0B0][k % 2]);
    }
    let mut put = |it: &Shape, x: f32, z: f32, turn: f32| {
        m.add(it, on * Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(turn)));
    };
    for (x, z) in [(-22.3, 6.6), (22.3, 6.6), (-8.5, -7.6), (8.5, -7.6), (-3.4, if tail { -29.6 } else { -22.3 }), (3.4, if tail { -29.6 } else { -22.3 })] {
        put(&props::cone(), x, z, 0.0);
    }
    // Stairs to its door on the left: they are climbed towards the plane.
    let stairs = vehicles::stairs(vehicles::DOOR, BLUE);
    let container = |k: usize| props::container([MINT, CREAM, BLUE, ORANGE][(i + k) % 4]);
    if i % 3 != 2 {
        put(&stairs, -8.0, -22.6, FRAC_PI_2);
    } else {
        put(&vehicles::caterer(2.6), -7.8, -21.0, -FRAC_PI_2);
    }
    match i % 4 {
        0 => {
            put(&vehicles::tanker(MINT, "HOT AIR"), 14.6, 8.4, -0.4);
            put(&vehicles::loader(), -6.9, 10.6, -FRAC_PI_2);
        }
        1 => {
            put(&vehicles::caterer(2.6), 7.6, 9.6, FRAC_PI_2);
            put(&props::train(2, i as i32 * 3), -11.4, -15.0, 0.1);
        }
        2 => {
            put(&vehicles::tanker(BLUE, "COLD AIR"), -14.0, 9.4, 0.5);
            put(&vehicles::generator(), 4.2, -19.0, 0.3);
        }
        _ => {
            put(&vehicles::loader(), 6.9, 10.6, FRAC_PI_2);
            put(&props::dolly(), 13.0, 11.0, 0.9);
            put(&props::dolly(), 16.0, 8.6, 1.4);
        }
    }
    put(&vehicles::pusher(), if i % 2 == 0 { 5.6 } else { -5.2 }, if tail { -31.0 } else { -14.5 }, 0.35);
    for k in 0..2 {
        put(&container(k), -17.5 + k as f32 * 3.6, 12.5 + rand(i as i32, k as i32), 0.2 * k as f32);
    }
    // What the gate is called, for whoever comes by.
    let side = x.signum();
    let name = ["GATE 4", "GATE 5", "GATE 5B", "GATE 9", "GATE 9 AGAIN"][i.min(4)];
    if !tail {
        words(&mut m, name, there(side * 23.0, WORD, s - 19.0), 3.4, 8.0, YELLOW);
    }
    m
}

/// Along the barriers: lamps, lines, joints that were filled again, and signs that send everybody somewhere else.
fn beside_road(from: f32) -> Shape {
    let mut m = Shape::new();
    let to = (from + 100.0).min(1450.0);
    let steps = ((to - from) / 5.0) as usize;
    for side in [-1.0f32, 1.0] {
        let line = |m: &mut Shape, x: f32, wide: f32, color: Rgb| {
            let points: Vec<Vec3> = (0..=steps).map(|i| at(ROAD, side * x, EDGE, from + i as f32 * 5.0)).collect();
            trail(m, &points, wide, color);
        };
        // The lane for tugs, and the one planes would use if there were no road in the way.
        line(&mut m, 17.3, 0.16, CREAM);
        for i in 0..steps * 2 {
            let s = from + i as f32 * 2.5;
            if i % 2 == 0 {
                trail(&mut m, &[at(ROAD, side * 20.9, EDGE, s), at(ROAD, side * 20.9, EDGE, s + 1.5)], 0.16, CREAM);
            }
        }
        for i in 0..steps / 2 {
            let s = from + i as f32 * 10.0 + 5.0;
            places::edge_lamp(&mut m, at(ROAD, side * 14.45, 0.0, s), EDGE_LAMP);
        }
        for i in 0..7 {
            let r = |k: i32| rand((from * 0.1) as i32 + i, k + if side > 0.0 { 40 } else { 0 });
            let (x, s) = (side * (19.6 + 41.0 * r(1)), from + 8.0 + 13.0 * i as f32);
            let (wide, color) = if r(2) > 0.5 { (0.7 + 1.6 * r(3), 0x9CA0B0) } else { (2.0 + 2.4 * r(3), PATCH) };
            blot(&mut m, there(x, STAIN, s), (wide, wide * (0.7 + r(5))), i + from as i32, color);
        }
        // Where the wheels of a plane went once.
        for i in 0..2 {
            let r = |k: i32| rand((from * 0.3) as i32 + i, k + if side > 0.0 { 70 } else { 0 });
            let (s, bend) = (from + 20.0 + 50.0 * i as f32, 14.0 * r(1));
            for off in [0.0, 4.0] {
                let points: Vec<Vec3> = (0..=8).map(|k| k as f32 / 8.0).map(|k| at(ROAD, side * (22.0 + 40.0 * k), TRACK, s + off + bend * k * k)).collect();
                trail(&mut m, &points, 0.5, 0xA3A7B7);
            }
        }
    }
    let signs: [(f32, f32, &str, Option<f32>, bool); 12] = [
        (17.4, 893.0, "TEE 1", Some(PI), false),
        (-16.8, 925.0, "EXIT", Some(FRAC_PI_2), false),
        (15.7, 978.0, "B 4", None, true),
        (17.4, 1192.0, "SAND", Some(0.0), false),
        (-17.6, 1040.0, "GATES 1-17", Some(PI), false),
        (16.8, 1176.0, "NOT HERE", None, true),
        (-17.0, 1168.0, "A 19", None, true),
        (17.6, 1272.0, "HOLE 18", Some(FRAC_PI_2), false),
        (-16.9, 1226.0, "ROUGH", Some(PI), false),
        (17.0, 1330.0, "C 7", None, true),
        (-17.0, 1328.0, "OTHER GATE", Some(-FRAC_PI_2), false),
        (17.6, 1412.0, "FAT SHOT", Some(FRAC_PI_2), false),
    ];
    for (x, s, text, way, dark) in signs.into_iter().filter(|sign| sign.1 >= from && sign.1 < from + 100.0) {
        m.add(&places::guide(text, way, dark), turned(x, 0.0, s, -x.signum() * 0.16));
    }
    m
}

/// The way around the hangars, as `(half as wide, half as long)`, where its middle is, and how round its corners are.
const ROUND: ((f32, f32), (f32, f32), f32) = ((112.0, 170.0), (208.0, 30.0), 46.0);
/// The same for the train on the right, but across and along the road.
const LANE: ((f32, f32), (f32, f32), f32) = ((22.9, 96.5), (41.6, 1001.5), 7.0);
/// So high is what planes roll on far from the road, in the grass.
const FAR: f32 = -0.24;

/// Where one is after so many meters along a rectangle with round corners, first ahead on its left side and then clockwise, and
/// how far one is turned to the left.
fn around((wide, long): (f32, f32), r: f32, far: f32) -> (f32, f32, f32) {
    let bend = FRAC_PI_2 * r;
    let mut left = far.rem_euclid(4.0 * bend + 4.0 * (wide + long - 2.0 * r));
    let (mut x, mut z, mut turn) = (-wide, long - r, 0.0f32);
    for i in 0..4 {
        let straight = 2.0 * (if i % 2 == 0 { long } else { wide } - r);
        let on = left.min(straight);
        (x, z) = (x - turn.sin() * on, z - turn.cos() * on);
        left -= on;
        if left <= 0.0 {
            break;
        }
        let a = left.min(bend) / r;
        // The middle of the corner is to the right.
        let (cx, cz) = (x + turn.cos() * r, z - turn.sin() * r);
        turn -= a;
        (x, z) = (cx - turn.cos() * r, cz + turn.sin() * r);
        left -= a * r;
        if left <= 0.0 {
            break;
        }
    }
    (x, z, turn)
}

fn round_hangars(far: f32) -> Transform {
    let (size, middle, r) = ROUND;
    let (x, z, turn) = around(size, r, far);
    field(middle.0 + x, FAR, middle.1 + z, turn)
}

fn round_stands(far: f32) -> Transform {
    let (size, middle, r) = LANE;
    let (x, z, turn) = around(size, r, far);
    turned(middle.0 + x, 0.0, middle.1 - z, turn)
}

/// What the planes far out roll on, and the ground around the buildings.
fn pavement() -> Shape {
    let mut m = Shape::new();
    let count = 96;
    let whole = TAU * ROUND.2 + 4.0 * (ROUND.0.0 + ROUND.0.1 - 2.0 * ROUND.2);
    let points = |up: f32| -> Vec<Vec3> { (0..=count).map(|i| round_hangars(whole * i as f32 / count as f32).translation + Vec3::Y * up).collect() };
    trail(&mut m, &points(0.0), 24.0, CONCRETE);
    trail(&mut m, &points(0.03), 0.6, YELLOW);
    let flat = |m: &mut Shape, x: (f32, f32), z: (f32, f32), y: f32, color: Rgb| {
        let p = |x: f32, z: f32| field(x, y, z, 0.0).translation;
        m.quad(p(x.0, z.1), p(x.1, z.1), p(x.1, z.0), p(x.0, z.0), color);
    };
    // To the hangars, to the road, and in front of the pier.
    flat(&mut m, (106.0, 172.0), (-96.0, 156.0), FAR - 0.02, CONCRETE);
    for z in [-70.0, -14.0, 42.0, 98.0] {
        flat(&mut m, (106.0, 172.0), (z - 0.2, z + 0.2), FAR + 0.01, SEAM);
    }
    for z in [-52.0, 56.0] {
        flat(&mut m, (60.0, 86.0), (z - 11.0, z + 11.0), FAR - 0.02, CONCRETE);
        flat(&mut m, (66.5, 95.0), (z - 0.3, z + 0.3), FAR + 0.03, YELLOW);
    }
    flat(&mut m, (-100.0, -60.0), (-100.0, 100.0), -0.12, PATCH);
    flat(&mut m, (-71.0, -70.6), (-100.0, 100.0), -0.09, YELLOW);
    m.as_ground();
    // Lamps along it, only on the side that one sees.
    for i in 0..26 {
        for x in [83.6, 107.6] {
            m.glowing().cube(field(x, FAR + 0.4, 150.0 - i as f32 * 11.0, 0.0).translation, Vec3::splat(0.5), EDGE_LAMP).lit();
        }
    }
    m
}

/// Where the grass ends: a few low hills with trees on them, so that it isn't one straight line.
fn horizon() -> Shape {
    let mut m = Shape::new();
    for (i, (x, z, wide, high)) in [
        (462.0, 262.0, 150.0, 13.0), (520.0, 40.0, 170.0, 17.0), (560.0, -190.0, 160.0, 12.0),
        (-330.0, 60.0, 140.0, 14.0), (-300.0, -170.0, 150.0, 11.0), (-250.0, -400.0, 170.0, 16.0), (-90.0, -590.0, 130.0, 12.0),
    ].into_iter().enumerate() {
        m.lathe(field(x, -1.0, z, 0.0).translation, &[(wide, 0.0), (wide * 0.72, high * 0.5), (wide * 0.4, high * 0.86), (0.0, high)], 18, |k| [0x47794C, 0x4C8050, 0x528857][k]);
        let away = v(-x, 0.0, -z).normalize();
        let turn = away.x.atan2(away.z);
        let near = field(x, 0.0, z, turn);
        m.add(&places::trees(16, i as i32), near * Transform::from_xyz(-20.0, high * 0.42, wide * 0.64));
        m.add(&places::trees(7, i as i32 + 30), near * Transform::from_xyz(wide * 0.3, high * 0.8, wide * 0.3));
    }
    m
}

// ----------------------------------------------------------------- Places

/// The frame around the engine, and the sign over it.
fn test() -> Shape {
    let mut m = poles();
    let sign = props::sign((15.6, 3.0), Icon::Bell, "ENGINE TEST", "IT IS ONLY CLEARING ITS THROAT");
    m.add(&places::test_stand(&sign, 13.5, 17.0), there(-20.0, 0.0, MOUTH.2));
    m.add(&places::plate("DO NOT FEED"), there(MOUTH.0 - 3.6, 1.45, MOUTH.2 - 1.9 + 3.76));
    m.add(&vehicles::generator(), turned(-31.0, 0.0, 1147.0, 0.3));
    // A thick cable from it to the engine.
    let cable: Vec<Vec3> = [(-31.0, 1145.4), (-30.2, 1143.0), (-31.4, 1141.6), (-28.4, 1140.6)].iter().map(|&(x, s)| at(ROAD, x, 0.1, s)).collect();
    for w in cable.windows(2) {
        m.rod(w[0], w[1], 0.11, 5, DARK);
    }
    // This is where it blows, up to the barrier.
    for k in 0..2 {
        let s = [BLAST.0 + 4.0, BLAST.1 - 4.0][k];
        trail(&mut m, &[at(ROAD, -20.5, MARK, 1140.0 + (s - 1140.0) * 0.3), at(ROAD, -14.6, MARK, s)], 0.5, ORANGE);
    }
    m
}

/// On the other side: a fence that sends the wind up, and what has got stuck on it so far.
fn blown() -> Shape {
    let mut m = Shape::new();
    m.add(&places::fence(56.0), there(22.0, 0.0, MOUTH.2));
    let outline = [(-0.45, -0.7), (0.45, -0.7), (0.45, 0.2), (0.85, 0.0), (1.05, 0.4), (0.45, 0.75), (-0.45, 0.75), (-1.05, 0.4), (-0.85, 0.0), (-0.45, 0.2)];
    let cut = |m: &mut Shape, color: Rgb| {
        let p = |i: usize| v(outline[i].0, outline[i].1, 0.0);
        m.quad(p(0), p(1), p(5), p(6), color).tri(p(2), p(3), p(4), color).tri(p(2), p(4), p(5), color).tri(p(9), p(6), p(7), color).tri(p(9), p(7), p(8), color);
    };
    for (i, (z, high, turn, color)) in [(-19.0, 2.2, 0.5, MINT), (-8.0, 3.2, -0.6, BLUE), (3.0, 2.0, 2.6, YELLOW), (15.0, 3.0, 0.2, 0xFFFDF2), (22.0, 2.0, -1.2, MINT)].into_iter().enumerate() {
        let mut shirt = Shape::new();
        cut(&mut shirt, color);
        let lean = 0.2 + 0.1 * (3.2 - high as f32).max(0.0);
        m.add(&shirt, there(21.55 - 0.35 * (3.2 - high as f32).max(0.0), high, MOUTH.2 - z) * Transform::from_rotation(Quat::from_rotation_y(-FRAC_PI_2) * Quat::from_rotation_x(-lean) * Quat::from_rotation_z(turn)).with_scale(Vec3::splat(1.3 + 0.1 * i as f32)));
    }
    // An umbrella that came all the way from the hole on the other side.
    let mut umbrella = Shape::new();
    for k in 0..8 {
        let p = |k: i32, r: f32, y: f32| v((k as f32 / 8.0 * TAU).cos() * r, y, -(k as f32 / 8.0 * TAU).sin() * r);
        let color = if k % 2 == 0 { ORANGE } else { CREAM };
        umbrella.tri(p(k, 1.6, 0.0), p(k + 1, 1.6, 0.0), v(0.0, 0.8, 0.0), color).tri(p(k + 1, 1.6, 0.0), p(k, 1.6, 0.0), v(0.0, 0.7, 0.0), color);
    }
    umbrella.rod(v(0.0, -1.5, 0.0), v(0.0, 0.8, 0.0), 0.05, 4, DARK);
    m.add(&umbrella, there(20.4, 2.6, MOUTH.2 + 13.0) * Transform::from_rotation(Quat::from_rotation_z(-1.1)));
    m.add(&props::cone(), there(21.0, 3.0, MOUTH.2 - 17.0) * Transform::from_rotation(Quat::from_rotation_z(-1.4)));
    for i in 0..3 {
        m.add(&hall::suitcase(hall::COLORS[i]), turned(19.0 + 0.4 * i as f32, 0.72, MOUTH.2 - 24.0 + i as f32 * 17.0, i as f32 * 1.1) * Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2)).with_scale(Vec3::splat(0.7)));
    }
    m
}

/// The pier on the left. Its plane has just left, or has not come yet.
fn gates() -> Shape {
    let mut m = Shape::new();
    m.add(&places::pier(176.0), field(-98.0, 0.0, -4.0, FRAC_PI_2));
    // On its near end, as planes stand in front of the rest.
    let sign = field(-100.0, 0.0, 82.0, 0.42);
    m.add(&props::sign((36.0, 8.6), Icon::Plane, "YOU ARE HERE", "YOUR BAG IS NOT"), sign * Transform::from_xyz(0.0, 18.2, 0.0));
    for x in [-14.0, -5.0, 5.0, 14.0] {
        m.rod(sign * v(x, 10.0, -0.7), sign * v(x, 22.0, -0.7), 0.24, 6, STEEL);
    }
    for (i, z) in [66.0, 0.0, -52.0].into_iter().enumerate() {
        m.add(&places::bridge(15.0, ["17", "18", "19"][i]), field(-98.0, 0.0, z, FRAC_PI_2 + 0.12));
    }
    m.add(&vehicles::bus(), field(-78.0, -0.12, -78.0, 0.1));
    m.add(&props::train(3, 40), field(-74.0, -0.12, 74.0, PI));
    m
}

fn hangars(i: usize) -> Shape {
    let mut m = Shape::new();
    let z = [118.0, 46.0, -26.0][i];
    // Turned a little to whoever comes out of the baggage hall.
    let on = field(172.0, FAR, z, -FRAC_PI_2 + 0.28);
    match i {
        0 => {
            m.add(&places::hangar("HANGAR 19", BLUE, false), on);
            m.add(&parked(Airline::Divot).merged(0.12), on * Transform::from_xyz(0.0, 0.0, -20.0).with_rotation(Quat::from_rotation_y(PI)));
        }
        1 => {
            m.add(&places::hangar("SPARE PARTS", 0x2F7F78, false), on);
            // All that was left over the last time.
            for k in 0..9 {
                let r = |n: i32| rand(k + 3, n);
                let place = Transform::from_xyz(-17.0 + (k % 5) as f32 * 8.4, 0.0, -8.0 - 9.0 * (k / 5) as f32).with_rotation(Quat::from_rotation_y(r(1) * TAU));
                match k % 3 {
                    0 => m.add(&engine(), on * place),
                    1 => m.add(&props::crate_(v(5.0, 4.4, 4.0), 0xC39A63, "LEFT\nOVER"), on * place.with_rotation(Quat::from_rotation_y(r(1) * 0.6 - 0.3))),
                    _ => m.add(Shape::new().wheel(v(0.0, 2.4, 0.0), 2.4, 1.6, YELLOW), on * place),
                };
            }
        }
        _ => {
            m.add(&places::hangar("HANGAR 20", 0xC88A2E, true), on);
        }
    }
    m
}

fn tanks() -> Shape {
    let mut m = Shape::new();
    for (i, (x, z, says, color)) in [(146.0, -92.0, "HOT AIR", ORANGE), (172.0, -104.0, "COLD AIR", BLUE), (196.0, -84.0, "STALE", MINT)].into_iter().enumerate() {
        m.add(&places::tank(says, color), field(x, FAR, z, -1.1 + 0.1 * i as f32));
    }
    for i in 0..9 {
        m.add(&places::closed(), field(128.0 + i as f32 * 0.4, FAR, -84.0 - i as f32 * 4.4, -1.2));
    }
    m
}

/// Inside the first bend: where everything stands that is not needed, which is most of it.
fn yard() -> Shape {
    let mut m = Shape::new();
    let mut put = |it: &Shape, x: f32, s: f32, turn: f32| {
        m.add(it, turned(x, 0.0, s, turn));
    };
    for i in 0..4 {
        put(&vehicles::stairs(vehicles::DOOR, BLUE), -25.0 - i as f32 * 4.4, 915.0 + i as f32 * 1.4, PI + 0.18);
    }
    for i in 0..3 {
        put(&vehicles::bus(), -25.5 - i as f32 * 5.0, 948.0 + i as f32 * 3.0, 0.5);
    }
    // Containers, two or three high.
    for i in 0..5 {
        for k in 0..2 + usize::from(rand(i, 4) > 0.5) {
            let color = [MINT, ORANGE, CREAM, BLUE, YELLOW][(i as usize * 2 + k * 3) % 5];
            let mut it = Shape::new();
            it.add(&props::container(color), Transform::from_xyz(0.0, k as f32 * 2.62, 0.0));
            put(&it, -24.0 - i as f32 * 3.9, 980.0, 0.06 * (k as f32 - 0.5));
        }
    }
    put(&vehicles::hut(), -26.0, 1007.0, 0.35);
    put(&vehicles::follow(), -20.0, 1003.0, 0.2);
    put(&vehicles::caterer(0.0), -39.0, 1000.0, 0.9);
    put(&places::island(9.0, 16.0, false, 5), -52.0, 1022.0, 0.0);
    put(&places::island(7.0, 12.0, false, 8), -52.0, 962.0, 0.0);
    put(&props::mast(15.0), -47.0, 935.0, 0.6);
    put(&props::mast(15.0), -39.0, 1030.0, 0.4);
    // On the other side of the road, between the planes.
    for s in [979.0, 1034.0, 1094.0] {
        put(&props::mast(15.0), 57.0, s, -0.5);
    }
    put(&props::heap(16, 5.0, 3), 34.0, 915.0, 0.0);
    put(&props::train(4, 11), 37.0, 921.0, 1.3);
    put(&places::island(7.5, 10.0, false, 12), 50.0, 893.0, 0.0);
    for i in 0..7 {
        put(&props::cone(), 23.0 + i as f32 * 1.7, 908.0 + i as f32 * 0.5, 0.0);
    }
    m
}

/// Inside the second bend. All of it is low, as the cargo plane looks over it.
fn corner() -> Shape {
    let mut m = Shape::new();
    let mut put = |it: &Shape, x: f32, s: f32, turn: f32| {
        m.add(it, turned(x, 0.0, s, turn));
    };
    // The best hole of the airport, and the only one.
    put(&places::island(13.0, 20.0, true, 2), 38.0, 1212.0, 0.0);
    put(&vehicles::bus(), 24.0, 1249.0, -0.3);
    put(&vehicles::bus(), 31.0, 1252.0, -0.3);
    for i in 0..2 {
        put(&vehicles::fire_truck(), 25.0 + i as f32 * 6.0, 1296.0 + i as f32 * 1.5, 2.7);
    }
    for i in 0..6 {
        put(&props::dolly(), 24.0 + (i % 3) as f32 * 3.6, 1318.0 + (i / 3) as f32 * 7.0, 0.1 * i as f32);
    }
    put(&props::train(4, 17), 26.0, 1352.0, PI + 0.1);
    put(&places::island(9.0, 17.0, false, 14), 50.0, 1300.0, 0.0);
    put(&places::island(8.0, 15.0, false, 19), 48.0, 1372.0, 0.0);
    put(&vehicles::tanker(MINT, "HOT AIR"), 29.0, 1392.0, 0.5);
    put(&vehicles::generator(), 21.0, 1384.0, 0.8);
    for i in 0..4 {
        put(&props::container([CREAM, BLUE, ORANGE, MINT][i]), 34.0 + i as f32 * 4.0, 1420.0 + i as f32 * 1.0, 0.2 * i as f32);
    }
    // Between the tails on the left.
    for s in [1226.0, 1277.0, 1327.0, 1376.0, 1427.0] {
        put(&props::mast(15.0), -58.0, s, 0.5);
    }
    put(&vehicles::hut(), -30.0, 1434.0, 0.5);
    put(&vehicles::follow(), -21.0, 1428.0, 0.4);
    for i in 0..5 {
        put(&places::closed(), 62.0 - i as f32 * 1.4, 1232.0 + i as f32 * 40.0, 0.1);
    }
    m
}

// ----------------------------------------------------------------- People

/// Those who work here, those who say so, and those whose bus has not come.
pub fn crowd() -> Vec<Vec<Seat>> {
    let guest = |i: u32, x: f32, s: f32, turn: f32, way: Way| Seat::new(Character::random(i * 37 + 5), beside(ROAD, x, 0.0, s, turn), way);
    let crew = |i: usize, x: f32, s: f32, turn: f32, way: Way| Seat::new(props::crew(i), beside(ROAD, x, 0.0, s, turn), way);
    let mut putter = Shape::new();
    putter.rod(v(0.0, 0.0, 0.0), v(0.0, -0.85, -0.12), 0.02, 5, STEEL).cube(v(0.0, -0.86, -0.18), v(0.05, 0.07, 0.2), DARK);
    vec![
        // The queue for a bus that stands on the other side.
        (0..9).map(|i| guest(i, 15.2 + 0.5 * rand(i as i32, 2), 1016.0 + i as f32 * 1.5, 0.35, [Way::Film, Way::Any, Way::Call, Way::Wave][i as usize % 4])).collect(),
        vec![
            props::marshal(0, beside(ROAD, 15.4, 0.0, 938.0, 0.6)),
            props::marshal(3, beside(ROAD, -15.6, 0.0, 1064.0, 0.6)),
            crew(1, -15.5, 1002.0, 0.5, Way::Nod).with(Holds::Cup),
            crew(2, -16.8, 1003.4, 0.5, Way::Nod).with(Holds::Cup),
            crew(4, -16.2, 1005.0, 0.4, Way::Call),
        ],
        // They hold on to nothing, and the engine will start any second.
        vec![crew(5, -15.6, 1166.0, 0.4, Way::Film), crew(0, -16.6, 1167.0, 0.6, Way::Any), crew(3, 15.6, 1176.0, 0.5, Way::Wave)],
        // One plays, and the rest know better.
        vec![
            Seat::new(props::crew(1), beside(ROAD, 34.6, 0.25, 1206.0, 0.2), Way::Any).wearing(Joint::HandR, putter),
            Seat::new(props::crew(3), beside(ROAD, 30.5, 0.25, 1210.0, 0.2), Way::Nod),
            Seat::new(props::crew(5), beside(ROAD, 31.5, 0.25, 1212.0, 0.0), Way::Nod).with(Holds::Cup),
            guest(20, 15.6, 1246.0, 0.5, Way::Fan),
            guest(21, 16.4, 1247.5, 0.5, Way::Film),
            guest(22, 15.4, 1249.0, 0.5, Way::Wave),
        ],
        vec![
            props::marshal(2, beside(ROAD, -15.4, 0.0, 1276.0, 0.7)),
            crew(4, 16.0, 1300.0, 0.5, Way::Lean),
            crew(0, 15.6, 1302.0, 0.5, Way::Nod),
            props::marshal(5, beside(ROAD, 15.4, 0.0, 1376.0, 0.7)),
            crew(2, -15.6, 1426.0, 0.6, Way::Wave),
            crew(3, -16.6, 1427.4, 0.6, Way::Film),
        ],
    ]
}

// ----------------------------------------------------------------- Moving

/// How fast tugs and planes go here (m/s).
const TOWS: f32 = 6.5;
const ROLLS: f32 = 8.5;

/// What moves here, next to the engine and the windsocks, which are in `shows`: a train of luggage around the planes on the
/// right, a car that shows a plane the way around the hangars and has done so since yesterday, and a dish.
pub fn liven(hand: &mut Stagehand) {
    hand.add(&props::tug(YELLOW), 2, true, |i, beat| round_stands(beat.now * TOWS + i as f32 * 235.0));
    let mut cart = props::dolly();
    cart.add(&props::container(ORANGE), Transform::from_xyz(0.0, 0.65, 0.0));
    hand.add(&cart, 6, true, |i, beat| round_stands(beat.now * TOWS + (i / 3) as f32 * 235.0 - 4.9 - (i % 3) as f32 * 4.6));
    hand.add(&parked(Airline::Wedge).merged(0.06), 1, true, |_, beat| round_hangars(beat.now * ROLLS + 60.0));
    hand.add(&vehicles::follow(), 1, false, |_, beat| round_hangars(beat.now * ROLLS + 104.0));
    hand.add(&props::dish(), 1, false, |_, beat| field(192.0, 21.0, 46.0, beat.now * 0.7));
    // On the roofs, on for a second and off for the next.
    let mut lamp = Shape::new();
    lamp.glowing().sphere(Vec3::ZERO, v(0.8, 0.7, 0.8), (4, 7), |_, _| AMBER);
    hand.add(&lamp, 3, false, |i, beat| {
        let on = ((beat.tick % 480) as f32 + beat.part - 160.0 * i as f32).rem_euclid(480.0) < 240.0;
        field([174.0, 174.0, -100.0][i], [21.6, 21.6, 14.2][i], [118.0, -26.0, 82.0][i], 0.0).with_scale(Vec3::splat(if on { 1.0 } else { 0.0 }))
    });
}

// ------------------------------------------------------------------ Blast

/// The engine on its trailer, from the road. Its mouth is `MOUTH` and it blows along +x.
pub fn engine() -> Shape {
    let mut m = Shape::new();
    let mut tube = Shape::new();
    // On the outside to the mouth, and back again on the inside.
    tube.lathe(Vec3::ZERO, &[(1.3, 0.0), (1.9, 1.4), (1.95, 5.0), (1.7, 7.0), (1.5, 7.0), (1.5, 5.6), (0.0, 5.6)], 14, |i| if i < 3 { CREAM } else { DARK });
    tube.lathe(Vec3::ZERO, &[(1.72, 6.7), (1.86, 6.7), (1.86, 7.1), (1.6, 7.1)], 14, |_| ORANGE);
    m.add(&tube, Transform::from_xyz(-7.0, MOUTH.1, 0.0).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)));
    m.cube(v(-3.7, 0.95, 0.0), v(7.4, 0.35, 3.6), YELLOW);
    for x in [-6.0, -1.4] {
        for z in [-1.0, 1.0] {
            m.rod(v(x, 1.1, z), v(x, 2.0, z * 0.7), 0.16, 5, DARK);
        }
        for side in [-1.0f32, 1.0] {
            m.add(Shape::new().wheel(Vec3::ZERO, 0.5, 0.4, CREAM), Transform::from_xyz(x, 0.5, side * 1.7).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
        }
    }
    m
}

/// Turns around the x axis, just inside the mouth.
pub fn fan() -> Shape {
    let mut m = Shape::new();
    let blades = 9;
    for k in 0..blades {
        let turn = Transform::from_rotation(Quat::from_rotation_x(k as f32 / blades as f32 * TAU));
        let mut one = Shape::new();
        slab(&mut one, [v(0.1, 0.3, 0.12), v(-0.05, 0.3, -0.2), v(-0.05, 1.42, -0.36), v(0.1, 1.42, 0.3)], Vec3::NEG_X * 0.05, PATCH);
        m.add(&one, turn);
    }
    m.sphere(Vec3::ZERO, v(0.5, 0.36, 0.36), (4, 8), |_, _| YELLOW);
    m
}

/// What glows behind the fan while it runs, facing the road.
pub fn glow() -> Shape {
    let mut disc = Shape::new();
    disc.glowing().disc(Vec3::ZERO, 1.4, AMBER);
    Shape::new().add(&disc, Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2))).clone()
}

pub fn poles() -> Shape {
    let mut m = Shape::new();
    for s in SOCKS {
        m.add(Shape::new().rod(Vec3::ZERO, v(0.0, SOCK.1 + 0.3, 0.0), 0.12, 6, CREAM), there(SOCK.0, 0.0, s));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The way around has no gaps, and ends where it begins.
    #[test]
    fn the_way_around_is_closed() {
        for ((wide, long), _, r) in [ROUND, LANE] {
            let whole = TAU * r + 4.0 * (wide + long - 2.0 * r);
            let steps = 2000;
            let p = |i: i32| {
                let (x, z, _) = around((wide, long), r, whole * i as f32 / steps as f32);
                Vec2::new(x, z)
            };
            for i in 0..steps {
                assert!((p(i).distance(p(i + 1)) - whole / steps as f32).abs() < 0.02, "{i}");
            }
        }
    }

    /// Nothing that stands or drives here is on the road, but for the arms of windsocks, and nothing on the right hides the
    /// face of the cargo plane.
    #[test]
    fn the_road_stays_clear() {
        let mut total = 0;
        let tugs: Vec<_> = (0..480).map(|i| round_stands(i as f32).compute_affine().inverse()).collect();
        let around = at(ROAD, LANE.1.0, 0.0, LANE.1.1);
        let rolls: Vec<_> = (0..300).map(|i| round_hangars(i as f32 * 4.0).compute_affine().inverse()).collect();
        let hangars = field(ROUND.1.0, 0.0, ROUND.1.1, 0.0).translation;
        for piece in build() {
            let shape = piece().shape;
            total += shape.triangles();
            for p in shape.points().filter(|p| p.y > 0.1) {
                let near = (85..150).map(|i| i as f32 * 10.0).min_by(|a, b| at(ROAD, 0.0, 0.0, *a).distance(*p).total_cmp(&at(ROAD, 0.0, 0.0, *b).distance(*p))).unwrap();
                let (x, s) = crate::track::on_road(ROAD, *p, near);
                assert!(x.abs() > 13.9 || !(870.0..1470.0).contains(&s), "{x} {} {s}", p.y);
                assert!(!(14.0..60.0).contains(&x) || !(1190.0..1460.0).contains(&s) || p.y < 8.5, "{x} {} {s}", p.y);
                // The plane that goes around the hangars has room for its wings.
                if p.y > 4.8 && p.y < 11.0 && p.distance(hangars) < 240.0 {
                    assert!(!rolls.iter().map(|t| t.transform_point3(*p)).any(|q| q.x.abs() < 22.5 && q.z > -6.0 && q.z < 5.0), "wing at {:?}", field(0.0, 0.0, 0.0, 0.0).to_matrix().inverse().transform_point3(*p));
                }
                // And tugs don't drive through anything.
                if p.y > 0.3 && p.y < 2.3 && p.distance(around) < 125.0 {
                    assert!(!tugs.iter().map(|t| t.transform_point3(*p)).any(|q| q.x.abs() < 1.05 && q.z.abs() < 1.0), "tug at {x} {} {s}", p.y);
                }
            }
        }
        println!("{total} triangles");
        for i in 0..400 {
            let s = i as f32 * 1.3;
            let p = round_stands(s).translation;
            let near = (85..115).map(|i| i as f32 * 10.0).min_by(|a, b| at(ROAD, 0.0, 0.0, *a).distance(p).total_cmp(&at(ROAD, 0.0, 0.0, *b).distance(p))).unwrap();
            assert!(crate::track::on_road(ROAD, p, near).0 > 17.0);
        }
    }

    /// How much there is to draw, for the budget: `cargo test -p zoomer apron -- --ignored --nocapture`
    #[test]
    #[ignore = "only prints a list"]
    fn triangles() {
        println!("one plane {}", parked(Airline::Bogey).triangles());
        let mut by = std::collections::BTreeMap::<i32, [usize; 3]>::new();
        for (i, make) in build().into_iter().enumerate() {
            let shape = make().shape;
            let all = [shape.triangles(), shape.from_afar(0.05).triangles(), shape.from_afar(0.6).triangles()];
            let (low, high) = shape.bounds();
            let middle = (low + high) / 2.0;
            let s = (85..150).map(|i| i * 10).min_by(|a, b| at(ROAD, 0.0, 0.0, *a as f32).distance(middle).total_cmp(&at(ROAD, 0.0, 0.0, *b as f32).distance(middle))).unwrap();
            println!("piece {i:2} at {s:4}: {all:?}");
            let sum = by.entry(s / 100 * 100).or_default();
            (0..3).for_each(|k| sum[k] += all[k]);
        }
        println!("{by:#?}");
    }
}
