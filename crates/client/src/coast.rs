//! What people have put along the sunny coast road: vineyards, stalls, places to stop and
//! look at the sea. Long Drive, Coast Bends and the coast of the endless road share it.
//!
//! Shapes face +z, which is whoever comes along the road.

use std::f32::consts::TAU;

use bevy::prelude::*;
use sim::{COURSE_LENGTH, Road};

use crate::{
    art::{Ink, Rgb, Shape, Surface, build_all, scatter},
    country::sign,
    courses::Piece,
    lettering::Face,
    place::{AFAR, Drift, awning, billboard, flowers, rock, sailboat},
    scene::{DARK, Ground, PAINT, ground},
    signs::{Ad, Corner, Icon, board, write},
    track::{at, facing},
};

const STONE: [Rgb; 3] = [0xDDB48C, 0xCFA07C, 0xC4926F];
const COPING: Rgb = 0xF1D9B8;
const TILE: [Rgb; 2] = [0xC65A3A, 0xA94A32];
const EARTH: Rgb = 0xA6763F;
const GRASS: Rgb = 0x86803A;
const VINES: [Rgb; 3] = [0x5C7A3E, 0x6F8A42, 0x4F6E3C];
const PINES: [Rgb; 2] = [0x2F5B4C, 0x46795C];
const TRUNK: Rgb = 0x6B3F45;
const TEAL: Rgb = 0x2F6F78;
const BLOSSOM: Rgb = 0xC44876;
const SHADE: Rgb = 0x362C48;
const BRONZE: Rgb = 0xC98B3A;
/// What walls are painted with.
pub const PLASTER: [Rgb; 5] = [0xF7E3C6, 0xF2C89A, 0xE9A777, 0xF5D7A6, 0xDDB9A6];
/// Where the water is.
const SEA: f32 = -3.2;
/// How long a parking bay with a view is.
const BAY: f32 = 16.0;

pub const ADS: [Ad; 3] = [
    Ad { icon: Icon::Car, face: Face::Slab, big: "DRIVE IT", mid: "Like you stole the cart", small: "PLEASE RETURN THE CART", colors: [TEAL, 0x3F8790, PAINT, 0xF5B82E] },
    Ad { icon: Icon::Ball, face: Face::Fat, big: "FORE!", mid: "LANES OF TRAFFIC", small: "AND TWO MORE, IF YOU ARE BRAVE", colors: [0xD96A3B, 0x5E2414, PAINT, 0xF5B82E] },
    Ad { icon: Icon::Flag, face: Face::Script, big: "Coastal Links", mid: "WIND: YES", small: "BALLS LOST AT SEA ARE FISH NOW", colors: [0x2A3A66, 0x3C5088, PAINT, 0xF5B82E] },
];

/// What the stalls sell, and the boards ahead of them.
const STALLS: [(&str, [&str; 2], Icon); 3] = [
    ("BALLS & SONS", ["FRESH RANGE BALLS", "100 M"], Icon::Ball),
    ("OLIVE OR PAR", ["LOCAL OLIVES", "AND MULLIGANS"], Icon::Sun),
    ("MAIN SQUEEZE", ["COLD LEMONADE", "WARM PUTTERS"], Icon::Cup),
];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn any<T: Copy>(from: &[T], r: f32) -> T {
    from[((r * from.len() as f32) as usize).min(from.len() - 1)]
}

// ----------------------------------------------------------------------- Vineyards

/// The steps of a vineyard: from where to where across the road, and how high.
const STEPS: [(f32, f32, f32); 3] = [(23.5, 29.3, 1.4), (29.3, 35.0, 2.6), (35.0, 40.5, 3.8)];

/// One vine and the leaves around it, as part of a row along z.
fn vine(m: &mut Shape, long: f32, size: f32, color: Rgb) {
    const ROUND: [(f32, f32); 6] = [(-0.42, 0.15), (-0.56, 0.62), (-0.24, 1.08), (0.24, 1.08), (0.56, 0.62), (0.42, 0.15)];
    let from = m.count();
    let p = |k: usize, i: usize| {
        let (z, wide) = [(long / 2.0, 0.5), (0.0, 1.0), (-long / 2.0, 0.5)][k];
        v(ROUND[i].0 * wide, 0.6 + (ROUND[i].1 - 0.6) * wide, z / size) * size
    };
    m.surface(Surface::Leaves);
    for k in 0..2 {
        for i in 0..5 {
            m.quad(p(k, i), p(k, i + 1), p(k + 1, i + 1), p(k + 1, i), color);
        }
    }
    for i in 1..5 {
        m.tri(p(0, 0), p(0, i + 1), p(0, i), color).tri(p(2, 0), p(2, i), p(2, i + 1), color);
    }
    m.bend(from, |p| p - v(0.0, 0.45 * size, p.z * 0.6));
    m.surface(Surface::Lit);
}

/// Three steps of vines on walls of dry stone, right of the road. In world space.
pub fn vineyard(m: &mut Shape, road: Road, land: impl Fn(f32, f32) -> f32, (from, to): (f32, f32), seed: i32) {
    let r = |i: i32, k: i32| scatter(seed * 31 + i, k);
    let floor = |s: f32| land(22.0, s);
    let strip = |m: &mut Shape, x: (f32, f32), y: [(f32, f32); 2], s: (f32, f32), color: Rgb| {
        m.quad(at(road, x.0, y[0].0, s.0), at(road, x.1, y[0].1, s.0), at(road, x.1, y[1].1, s.1), at(road, x.0, y[1].0, s.1), color);
    };
    let n = ((to - from) / 5.0).round() as i32;
    let long = (to - from) / n as f32;
    for i in 0..n {
        let s = (from + i as f32 * long, from + (i + 1) as f32 * long);
        let base = [floor(s.0), floor(s.1)];
        let mut low = -0.3;
        for (k, &(x0, x1, high)) in STEPS.iter().enumerate() {
            let y = |a: f32, b: f32| base.map(|f| (f + a, f + b));
            strip(m, (x0, x0), y(low, high), s, any(&STONE, r(i, k as i32)));
            // What lies on top of the wall juts out.
            strip(m, (x0 - 0.14, x0 - 0.14), y(high - 0.06, high + 0.16), s, COPING);
            strip(m, (x0 - 0.14, x0 + 0.5), y(high + 0.16, high + 0.16), s, COPING);
            strip(m, (x0 + 0.5, x1), y(high + 0.04, high + 0.04), s, EARTH);
            // Bigger stones stand out of it.
            for j in 0..2 {
                let q = |c: i32| r(i * 7 + j, c + 20 * k as i32);
                let along = s.0 + (j as f32 + 0.2 + 0.6 * q(5)) * long / 2.0;
                let y = floor(along) + high - 0.95 + q(6) * 0.55;
                let mut stone = Shape::new();
                stone.cube(Vec3::ZERO, v(0.2, 0.24 + 0.16 * q(7), 0.6 + 0.6 * q(8)), any(&STONE, q(9)));
                m.add(&stone, Transform::from_translation(at(road, x0, y, along)).with_rotation(facing(road, along, 0.0)));
            }
            low = high - 0.1;
        }
        // Down again behind the last of them.
        let ends = [(base[0] + 3.84, land(45.0, s.0)), (base[1] + 3.84, land(45.0, s.1))];
        strip(m, (40.5, 45.0), ends, s, GRASS);
    }
    for (s, front) in [(from, true), (to, false)] {
        let p = |x: f32, y: f32| at(road, x, floor(s) + y, s);
        for (x0, x1, high) in STEPS {
            let q = [p(x0, -0.3), p(x1, -0.3), p(x1, high + 0.04), p(x0, high + 0.04)];
            if front { m.quad(q[0], q[1], q[2], q[3], STONE[1]) } else { m.quad(q[3], q[2], q[1], q[0], STONE[1]) };
        }
        let q = [p(40.5, -0.3), at(road, 45.0, land(45.0, s) - 0.1, s), p(40.5, 3.84)];
        if front { m.tri(q[0], q[1], q[2], STONE[1]) } else { m.tri(q[2], q[1], q[0], STONE[1]) };
    }
    let every = 2.35;
    for (row, x) in STEPS.iter().flat_map(|step| [step.0 + 1.75, step.0 + 4.1]).enumerate() {
        let high = STEPS[row / 2].2;
        for i in 0..((to - from - 2.0) / every) as i32 {
            let q = |c: i32| r(i + row as i32 * 101, c + 300);
            // Here and there one is missing.
            if q(0) > 0.95 {
                continue;
            }
            let s = from + 1.0 + (i as f32 + 0.5) * every;
            let place = Transform::from_translation(at(road, x, floor(s) + high, s)).with_rotation(facing(road, s, 0.0));
            let mut it = Shape::new();
            vine(&mut it, every * 1.02, 1.05 + 0.3 * q(1), any(&VINES, q(2)));
            if i % 4 == 0 {
                it.rod(v(0.0, 0.0, every / 2.0), v(0.0, 1.75, every / 2.0), 0.06, 4, TRUNK);
            }
            m.add(&it, place);
        }
    }
}

// ----------------------------------------------------------------------- Buildings

/// A stall under a tiled roof. The first sells golf balls by the crate, the others olives and lemonade.
pub fn stall(m: &mut Shape, which: usize) {
    let which = which % STALLS.len();
    let wall = [PLASTER[1], PLASTER[4], PLASTER[2]][which];
    let (w, d, h) = (3.2, 1.9, 3.3);
    // Three walls, a counter and a beam, so that there is a dark room behind them.
    m.cube(v(0.0, h / 2.0 - 0.4, -d + 0.15), v(w * 2.0, h + 0.8, 0.3), wall);
    for side in [-1.0, 1.0] {
        m.cube(v(side * (w - 0.2), h / 2.0 - 0.4, 0.15), v(0.4, h + 0.8, d * 2.0 - 0.3), wall);
        m.tri(v(side * w, h - 0.02, side * d), v(side * w, h - 0.02, -side * d), v(side * w, h + 1.25, 0.0), wall);
    }
    m.cube(v(0.0, 0.25, d - 0.22), v(w * 2.0 - 0.8, 1.6, 0.36), wall);
    m.cube(v(0.0, h - 0.33, d - 0.22), v(w * 2.0 - 0.8, 0.66, 0.36), wall);
    m.cube(v(0.0, 1.5, -d + 0.34), v(w * 2.0 - 0.8, 3.4, 0.1), SHADE);
    m.cube(v(0.0, -0.1, 0.0), v(w * 2.0 + 0.14, 0.9, d * 2.0 + 0.14), STONE[1]);
    m.cube(v(0.0, 1.13, d - 0.05), v(w * 2.0 - 0.7, 0.14, 0.95), COPING);
    // The roof.
    let (hw, hd) = (w + 0.5, d + 0.6);
    m.block((h - 0.05, h + 1.45), (hw, -hd, hd), (hw, -0.08, 0.08), TILE[0]);
    for i in 0..9 {
        let x = (i as f32 / 4.0 - 1.0) * (hw - 0.14);
        m.rod(v(x, h - 0.02, hd), v(x, h + 1.46, 0.08), 0.11, 4, TILE[1]);
    }
    m.rod(v(-hw - 0.05, h + 1.48, 0.0), v(hw + 0.05, h + 1.48, 0.0), 0.15, 5, TILE[1]);
    awning(m, v(0.0, h - 0.2, d - 0.02), w * 2.0 - 0.5, [TEAL, 0x4F7F62, 0xE0733C][which]);
    // Its name, over the edge of the roof.
    let c = v(0.0, h + 0.85, hd - 0.35);
    for x in [-1.9, 1.9] {
        m.rod(v(x, h + 0.2, hd - 0.75), v(x, h + 1.2, hd - 0.42), 0.05, 4, DARK);
    }
    board(m, c, (4.9, 0.95), Corner::Round(0.16), (0.1, 0.09), PAINT, 0x2A3A66);
    write(m, Face::Slab, STALLS[which].0, c + Vec3::Z * 0.02, 0.62, 4.4, PAINT);
    // The goods: crates that lean towards whoever comes to look.
    for i in 0..4 {
        let color = match which {
            0 => PAINT,
            1 => [0x7D8F68, 0x4E5A3A][i % 2],
            _ => 0xF5C93A,
        };
        let mut crate_ = Shape::new();
        crate_.cube(Vec3::ZERO, v(1.05, 0.36, 0.7), if i % 2 == 0 { 0xB9793F } else { 0xA0673A });
        crate_.cube(v(0.0, 0.0, 0.36), v(0.98, 0.09, 0.03), 0x7A4C2E);
        for k in 0..8 {
            let at = v((k % 4) as f32 * 0.25 - 0.375, 0.2 + (k / 4) as f32 * 0.05, 0.16 - (k / 4) as f32 * 0.3);
            crate_.sphere(at, Vec3::splat(0.15), (3, 6), |_, _| color);
        }
        let x = i as f32 * 1.35 - 2.03;
        m.add(&crate_, Transform::from_xyz(x, 1.42, d - 0.05).with_rotation(Quat::from_rotation_x(0.28)));
    }
    // More of the same on the ground, and what climbs up one corner.
    for (x, y, turn) in [(3.95, 0.0, 0.2), (3.85, 0.62, -0.15), (5.0, 0.0, -0.3)] {
        let mut it = Shape::new();
        it.cube(v(0.0, 0.3, 0.0), v(0.95, 0.6, 0.75), 0xB9793F).cube(v(0.0, 0.3, 0.385), v(0.8, 0.14, 0.03), 0x7A4C2E);
        m.add(&it, Transform::from_xyz(x, y, 1.0).with_rotation(Quat::from_rotation_y(turn)));
    }
    flowers(m, v(-w - 0.1, 2.9, d - 0.2), 0.75, 40 + which as i32, BLOSSOM);
    flowers(m, v(-w - 0.15, 1.7, d - 0.5), 0.55, 50 + which as i32, BLOSSOM);
    m.surface(Surface::Leaves);
    for (i, (at, size)) in [(v(-w + 0.25, 3.15, d + 0.45), 0.5), (v(-w - 0.45, 2.5, d + 0.2), 0.42), (v(-w - 0.1, 1.45, d - 0.1), 0.36)].into_iter().enumerate() {
        m.blob(at, v(1.0, 0.8, 0.8) * size, 0.4, 60 + i as i32, BLOSSOM);
    }
    m.surface(Surface::Lit);
}

/// A bell tower, as on a hill with a club house.
pub fn bell_tower(m: &mut Shape, base: Vec3, seed: i32) {
    let wall = any(&PLASTER, scatter(seed, 3));
    let at = |x: f32, y: f32, z: f32| base + v(x, y, z);
    m.cube(at(0.0, 4.4, 0.0), v(4.0, 12.8, 4.0), wall);
    m.cube(at(0.0, -0.4, 0.0), v(4.3, 3.2, 4.3), STONE[1]);
    for y in [6.3, 10.8] {
        m.cube(at(0.0, y, 0.0), v(4.4, 0.36, 4.4), COPING);
    }
    // The bell hangs between four posts.
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.cube(at(x * 1.55, 12.4, z * 1.55), v(0.8, 3.0, 0.8), wall);
    }
    m.lathe(at(0.0, 11.7, 0.0), &[(0.95, 0.0), (0.8, 0.25), (0.6, 0.8), (0.45, 1.3), (0.0, 1.5)], 10, |_| BRONZE);
    m.rod(at(0.0, 13.1, 0.0), at(0.0, 14.0, 0.0), 0.08, 4, DARK);
    m.cube(at(0.0, 14.1, 0.0), v(4.5, 0.5, 4.5), COPING);
    m.block_at(base.x, (base.y + 14.35, base.y + 17.2), (2.6, base.z - 2.6, base.z + 2.6), (0.06, base.z - 0.06, base.z + 0.06), TILE[0]);
    m.sphere(at(0.0, 17.4, 0.0), Vec3::splat(0.32), (4, 6), |_, _| BRONZE);
    // Narrow windows up the two sides that are seen.
    for y in [4.2, 8.4] {
        m.cube(at(0.0, y, 2.0), v(0.9, 1.7, 0.14), COPING).cube(at(0.0, y, 2.05), v(0.5, 1.3, 0.14), SHADE);
        m.cube(at(-2.0, y, 0.0), v(0.14, 1.7, 0.9), COPING).cube(at(-2.05, y, 0.0), v(0.14, 1.3, 0.5), SHADE);
    }
}

/// An old round tower on rocks in the sea. y = 0 is the water.
pub fn watchtower(m: &mut Shape, seed: i32) {
    for i in 0..7 {
        let r = |k: i32| scatter(seed * 11 + i, k);
        let way = Quat::from_rotation_y(i as f32 / 7.0 * TAU) * Vec3::X;
        rock(m, way * (4.0 + 2.5 * r(1)) + Vec3::Y * 0.2, v(3.4, 2.0 + 1.4 * r(2), 3.0), seed * 11 + i);
    }
    m.lathe(v(0.0, 0.5, 0.0), &[(4.3, 0.0), (3.6, 4.0), (3.1, 9.6)], 12, |i| STONE[1 + i % 2]);
    m.lathe(v(0.0, 10.0, 0.0), &[(3.1, 0.0), (3.7, 0.7), (3.7, 1.2)], 12, |_| COPING);
    for i in 0..10 {
        let turn = Quat::from_rotation_y((i as f32 + 0.5) / 10.0 * TAU);
        let mut it = Shape::new();
        it.cube(v(3.4, 11.7, 0.0), v(0.6, 1.1, 1.15), TILE[0]);
        m.add(&it, Transform::from_rotation(turn));
    }
    m.lathe(v(0.0, 11.1, 0.0), &[(3.6, 0.0), (0.0, 0.05)], 12, |_| STONE[0]);
    for turn in [0.3, 1.5, 2.6] {
        let mut it = Shape::new();
        it.cube(v(3.35, 6.6, 0.0), v(0.5, 1.7, 0.8), SHADE);
        m.add(&it, Transform::from_rotation(Quat::from_rotation_y(turn)));
    }
    m.rod(v(0.0, 11.0, 0.0), v(0.0, 16.5, 0.0), 0.09, 5, TRUNK);
    // A flag that shows which way the wind goes: away from the sea.
    let (a, b, c) = (v(0.0, 16.4, 0.0), v(0.0, 14.7, 0.0), v(3.0, 15.5, 0.3));
    m.tri(a, b, c, 0xF5B82E).tri(c, b, a, 0xF5B82E);
}

// ----------------------------------------------------------------------- By the sea

/// A pine that has stood in the wind from the sea all its life.
pub fn wind_pine(m: &mut Shape, size: f32, seed: i32) {
    let r = |i: i32| scatter(seed, i + 60);
    let (knee, fork) = (v(0.35, 1.9, 0.0) * size, v(1.2, 4.1, 0.2) * size);
    m.rod(v(0.0, -0.8, 0.0), knee, 0.27 * size, 6, TRUNK).rod(knee, fork, 0.2 * size, 6, TRUNK);
    for i in 0..3 {
        let c = fork + v(0.1 + i as f32 * 1.1, 0.65 + i as f32 * 0.42 + r(i) * 0.3, (r(i + 5) - 0.5) * 1.8) * size;
        m.rod(fork - v(0.1, 0.15, 0.0) * size, c, 0.09 * size, 4, TRUNK);
        let from = m.count();
        let wide = v(1.95 - i as f32 * 0.2, 0.62, 1.7) * size;
        m.surface(Surface::Leaves).sphere(c, wide, (4, 8), |row, _| PINES[usize::from(row >= 2)]);
        m.bend(from, |p| (p - c) * v(1.0, 3.0, 1.0));
        m.lit();
    }
}

/// A stone at the side of the road that says how far it still is.
pub fn milestone(m: &mut Shape, left: &str) {
    m.cube(v(0.0, 0.6, 0.0), v(1.0, 1.9, 0.5), PAINT);
    m.block((1.5, 1.95), (0.56, -0.3, 0.3), (0.42, -0.2, 0.2), TILE[0]);
    write(m, Face::Deco, left, v(0.0, 1.2, 0.262), 0.42, 0.86, 0x2A3A66);
}

/// Room to stop at the water, with a wall to lean on. x counts from the middle of the road, z = 0 is its middle.
pub fn overlook(m: &mut Shape) {
    let (near, far, half, floor) = (-14.1, -19.7, BAY / 2.0, 0.35);
    let middle = (near + far) / 2.0;
    m.cube(v(middle, floor - 2.0, 0.0), v(near - far, 4.0, BAY), STONE[0]);
    let wall = |m: &mut Shape, c: Vec3, size: Vec3| {
        m.cube(c, size, STONE[1]);
        m.cube(c + Vec3::Y * (size.y / 2.0 + 0.07), size * v(1.0, 0.0, 1.0) + v(0.2, 0.2, 0.2), COPING);
    };
    wall(m, v(far + 0.3, floor + 0.5, 0.0), v(0.5, 1.1, BAY - 0.6));
    for end in [-1.0, 1.0] {
        wall(m, v(middle - 0.45, floor + 0.5, end * (half - 0.3)), v(near - far - 1.5, 1.1, 0.5));
    }
    for i in 0..5 {
        let c = v(far + 0.3, floor + 0.75, (i as f32 / 4.0 * 2.0 - 1.0) * (half - 0.4));
        m.cube(c, v(0.85, 1.7, 0.85), STONE[2]);
        m.cube(c + Vec3::Y * 0.92, v(1.05, 0.2, 1.05), COPING);
        if i % 2 == 0 {
            m.sphere(c + Vec3::Y * 1.35, Vec3::splat(0.42), (6, 9), |_, _| PAINT);
        }
    }
    // Two chairs under an umbrella, and nobody in them.
    let c = v(-17.2, floor, 2.4);
    m.rod(c, c + Vec3::Y * 3.0, 0.07, 5, PAINT);
    for i in 0..10 {
        let edge = |i: i32| c + Quat::from_rotation_y(i as f32 / 10.0 * TAU) * v(2.1, 2.45, 0.0);
        let (a, b, top) = (edge(i), edge(i + 1), c + Vec3::Y * 3.35);
        let color = if i % 2 == 0 { TEAL } else { PAINT };
        m.tri(a, b, top, color).tri(b, a, top, color);
        m.quad(a - Vec3::Y * 0.25, b - Vec3::Y * 0.25, b, a, color).quad(a, b, b - Vec3::Y * 0.25, a - Vec3::Y * 0.25, color);
    }
    m.cube(c + v(0.0, 0.72, 0.0), v(1.0, 0.08, 1.0), COPING);
    for z in [-1.15, 1.15] {
        m.cube(c + v(0.0, 0.42, z), v(0.8, 0.1, 0.7), 0xE0733C);
        m.cube(c + v(0.0, 0.8, z * 1.3), v(0.8, 0.8, 0.1), 0xE0733C);
        m.cube(c + v(0.0, 0.2, z), v(0.6, 0.4, 0.5), TRUNK);
    }
    // A telescope that wants a coin.
    let c = v(-18.3, floor, -3.0);
    m.rod(c, c + Vec3::Y * 1.35, 0.13, 6, DARK);
    m.rod(c + v(0.55, 1.42, 0.0), c + v(-0.75, 1.72, 0.0), 0.24, 8, 0xE0733C);
    m.rod(c + v(-0.7, 1.7, 0.0), c + v(-0.85, 1.74, 0.0), 0.3, 8, DARK);
}

// ----------------------------------------------------------------------- The two courses

enum What {
    Vineyard(f32),
    Stall(usize),
    /// What the board ahead of a stall says.
    Soon(usize),
    Ad(usize),
    Overlook,
    Watchtower,
}
use What::*;

/// What stands where. The shared scenery leaves room on the right from 12 to 33, 45 to 66 and 78 to
/// 100 m of every hundred, and on the left around every full hundred.
fn plan(road: Road) -> &'static [(f32, What)] {
    match road {
        // Farmers and what they sell.
        Road::LongDrive => &[
            (-90.0, Vineyard(80.0)), (103.0, Overlook), (155.0, Soon(0)), (180.0, Vineyard(55.0)), (255.0, Stall(0)), (330.0, Vineyard(100.0)),
            (555.0, Ad(0)), (640.0, Vineyard(110.0)), (955.0, Soon(1)), (980.0, Watchtower), (1055.0, Stall(1)), (1100.0, Vineyard(120.0)),
            (1355.0, Ad(1)), (1603.0, Overlook), (1640.0, Vineyard(110.0)), (1855.0, Soon(2)), (1955.0, Stall(2)), (2010.0, Vineyard(120.0)),
            (2255.0, Ad(2)), (2330.0, Vineyard(110.0)), (2403.0, Overlook), (2560.0, Watchtower), (2620.0, Vineyard(100.0)), (2855.0, Stall(0)),
        ],
        // Places to stop, and the sea.
        Road::CoastBends => &[
            (103.0, Overlook), (155.0, Ad(2)), (330.0, Watchtower), (355.0, Soon(2)), (455.0, Stall(2)), (553.0, Overlook), (660.0, Vineyard(80.0)),
            (955.0, Ad(1)), (1050.0, Vineyard(90.0)), (1100.0, Watchtower), (1953.0, Overlook), (2070.0, Vineyard(110.0)), (2303.0, Overlook), (2280.0, Watchtower),
            (2555.0, Soon(1)), (2655.0, Stall(1)), (2700.0, Vineyard(80.0)), (2803.0, Overlook), (2855.0, Ad(0)),
        ],
        _ => &[],
    }
}

/// A board ahead of a stall.
pub fn soon(which: usize) -> Shape {
    let (_, lines, icon) = &STALLS[which % STALLS.len()];
    sign(lines, 6.6, 0.8, *icon)
}

/// Everything of the plan that stands still.
pub fn build(road: Road) -> Vec<Piece> {
    let own = crate::courses::stage(road).own;
    let jobs = plan(road).iter().enumerate().map(|(i, (s, what))| {
        move || {
            let s = *s;
            let seed = i as i32 + 40 * road.index() as i32;
            let mut m = Shape::new();
            let mut put = |it: &Shape, x: f32, y: f32, turn: f32| {
                m.add(it, Transform::from_translation(at(road, x, y, s)).with_rotation(facing(road, s, 0.0) * Quat::from_rotation_y(turn)));
            };
            let mut it = Shape::new();
            match what {
                Vineyard(long) => {
                    vineyard(&mut m, road, |x, _| ground(x), (s, s + long), seed);
                    return m;
                }
                Stall(which) => {
                    stall(&mut it, *which);
                    put(&it, 21.0, -0.05, -0.62);
                }
                Soon(which) => put(&soon(*which), 18.4, -0.05, -0.45),
                Ad(which) => {
                    billboard(&mut it, &ADS[*which], *which);
                    put(&it, 21.5, -0.05, -0.38);
                }
                Overlook => {
                    overlook(&mut it);
                    put(&it, 0.0, 0.0, 0.0);
                }
                Watchtower => {
                    watchtower(&mut it, seed);
                    put(&it, -74.0, SEA, 0.0);
                }
            }
            m
        }
    });
    let mut all = build_all(jobs.collect::<Vec<_>>());
    // Pines and milestones on the side of the sea, by the half kilometer.
    let free = |s: f32| !own.contains(&s) && !plan(road).iter().any(|(at, what)| matches!(what, Overlook) && (at - s).abs() < BAY / 2.0 + 4.0);
    all.extend((0..6).map(|part| {
        let mut m = Shape::new();
        for i in 0..5 {
            let s = (part * 5 + i) as f32 * 100.0 + 50.0;
            let r = |k: i32| scatter(part * 5 + i, k + 900);
            let mut put = |it: &Shape, x: f32, s: f32| {
                if free(s) {
                    m.add(it, Transform::from_translation(at(road, x, -0.05, s)).with_rotation(facing(road, s, 0.0)));
                }
            };
            let mut it = Shape::new();
            milestone(&mut it, &format!("{:.0}", COURSE_LENGTH - s));
            put(&it, -14.5, s);
            if r(0) < 0.75 {
                let mut it = Shape::new();
                wind_pine(&mut it, 1.05 + r(1) * 0.4, part * 5 + i);
                put(&it, -18.7, s + 12.0 + r(2) * 26.0);
            }
        }
        m
    }));
    all.retain(|shape| !shape.is_empty());
    all.into_iter().map(|shape| Piece { afar: &AFAR, ..shape.into() }).collect()
}

/// Sails on the sea, all the way along.
pub fn sails(road: Road, commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let boats = [PAINT, 0xE0733C, 0x5C8FB8].map(|color| {
        let mut m = Shape::new();
        sailboat(&mut m, color);
        meshes.add(m.build())
    });
    let own = crate::courses::stage(road).own;
    let every = if road == Road::CoastBends { 210.0 } else { 330.0 };
    for i in 0..(COURSE_LENGTH / every) as i32 {
        let r = |k: i32| scatter(i, k + 700);
        // They like to go in twos.
        for k in 0..2 {
            let s = 160.0 + i as f32 * every + k as f32 * 34.0;
            if own.contains(&s) {
                continue;
            }
            let x = -(82.0 + r(1) * 110.0 + k as f32 * 22.0);
            let home = Transform::from_translation(at(road, x, SEA + 0.1, s)).with_rotation(facing(road, s, r(2) * TAU)).with_scale(Vec3::splat(1.5));
            let boat = Mesh3d(boats[(i + k) as usize % 3].clone());
            commands.spawn((tag.clone(), boat, MeshMaterial3d(ink.clone()), home, Drift::Bob { home, phase: (i * 2 + k) as f32 }));
        }
    }
}
