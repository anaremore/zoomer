//! What people have put up beside the road: the start, banners, chalets, the lift and the village. The front of
//! everything is +z.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::{COURSE_LENGTH, HALF_ROAD};

use super::{AMBER, BEAM, BLUE, CREAM, DARK, ORANGE, ROAD, STRAW, WOOD, ground::{self, bale, stand}, rand, there, v};
use crate::{
    art::{Rgb, Shape, build_all},
    courses::Piece,
    signs::{self, Corner, Face, Icon},
    track::at,
};

const WHITE: Rgb = 0xFBF6EA;
const STONE: Rgb = 0xC9C2BC;
const RED: Rgb = 0xC4573C;

/// Looks at the road from the side, turned that much towards whoever comes.
fn aside(x: f32, s: f32, turn: f32) -> Transform {
    stand(x, s, -x.signum() * (FRAC_PI_2 - turn))
}

/// Chalets: across, along, how wide, and turned how far towards the start.
const CHALETS: [(f32, f32, f32, f32); 15] = [
    (27.0, 40.0, 8.0, 0.5),
    (-31.0, 246.0, 9.0, 0.6),
    (30.0, 640.0, 8.5, 0.4),
    (-29.0, 1035.0, 9.0, 0.5),
    (31.0, 1590.0, 8.5, 0.5),
    (-30.0, 1830.0, 8.0, 0.5),
    (29.0, 2110.0, 9.0, 0.5),
    (24.0, 2790.0, 8.0, 0.4),
    (-24.0, 2806.0, 9.0, 0.4),
    (27.0, 2836.0, 9.5, 0.5),
    (-26.0, 2850.0, 8.0, 0.3),
    (25.0, 2885.0, 8.0, 0.4),
    (-25.0, 2900.0, 9.0, 0.5),
    (26.0, 2932.0, 8.5, 0.4),
    (-27.0, 3040.0, 9.0, 0.3),
];

/// Where the lift stands, across and along.
const PYLONS: [(f32, f32); 7] = [(36.0, -150.0), (36.0, 60.0), (36.0, 250.0), (60.0, 440.0), (36.0, 650.0), (36.0, 850.0), (36.0, 1050.0)];
pub const CABLE: f32 = 17.0;

/// The top of a pylon.
fn hook(i: usize) -> Vec3 {
    let (x, s) = PYLONS[i];
    at(ROAD, x, ground::beside(x, s) + CABLE, s)
}

/// A place on the cable, `t` from 0 at the bottom to 1 at the top, and which way it goes there.
pub fn on_cable(t: f32, side: f32) -> Transform {
    let on = (1.0 - t).clamp(0.0, 0.9999) * (PYLONS.len() - 1) as f32;
    let (i, k) = (on as usize, on.fract());
    let (a, b) = (hook(i), hook(i + 1));
    let sag = -3.0 * 4.0 * k * (1.0 - k);
    let way = (b - a).with_y(0.0).normalize();
    let right = v(-way.z, 0.0, way.x);
    Transform::from_translation(a.lerp(b, k) + Vec3::Y * sag + right * side * 2.2).looking_to(way, Vec3::Y)
}

/// Whether something stands there that no tree should grow through.
pub fn is_taken(x: f32, s: f32) -> bool {
    let near = |px: f32, ps: f32, r: f32| (x - px).hypot(s - ps) < r;
    CHALETS.iter().any(|c| near(c.0, c.1, c.2 + 5.0))
        || PYLONS.iter().any(|p| near(p.0, p.1, 5.0))
        || COWS.iter().any(|c| near(c.0, c.1, 3.5))
        || s < -110.0
        || s > 2770.0 && x.abs() < 40.0
        // Where people look over each other's shoulders, and boards.
        || x.abs() < 19.5
}

// ----------------------------------------------------------------- Houses

/// A house of wood on a white ground floor, under a wide roof. Its gable looks at +z.
fn chalet(half: f32, seed: i32) -> Shape {
    let mut m = Shape::new();
    let (low, high, deep) = (3.0, 6.0, half * 1.15);
    let wood = [0xB4713F, 0xA5663C, 0xC38350][(rand(seed, 1) * 2.99) as usize];
    let paint = [RED, 0x3E8A72, BLUE][(rand(seed, 2) * 2.99) as usize];
    // The ground falls away under it.
    m.cube(v(0.0, low / 2.0 - 4.0, 0.0), v(half * 1.84, low + 8.0, deep * 1.84), WHITE);
    m.cube(v(0.0, -3.0, 0.0), v(half * 1.9, 7.0, deep * 1.9), STONE);
    m.cube(v(0.0, (low + high) / 2.0, 0.0), v(half * 2.0, high - low, deep * 2.0), wood);
    // The gable.
    let (top, wide) = (high + half * 0.62, half * 1.0);
    for z in [deep, -deep] {
        let (a, b, c) = (v(-wide, high, z), v(wide, high, z), v(0.0, top, z));
        if z > 0.0 { m.tri(a, b, c, wood) } else { m.tri(b, a, c, wood) };
    }
    for i in 0..5 {
        m.cube(v(0.0, low + 0.35 + i as f32 * 0.6, deep + 0.03), v(half * 2.02, 0.07, 0.08), BEAM);
    }
    // The roof hangs over on all sides, with stones on it against the wind.
    let (over, front) = (half + 1.8, deep + 1.7);
    let fall = (top - high) / wide;
    let edge = top - fall * over;
    for side in [-1.0f32, 1.0] {
        for (up, color) in [(0.42, 0x8C5A44), (0.0, BEAM)] {
            let (a, b) = (v(side * over, edge + up, front), v(side * over, edge + up, -front));
            let (c, d) = (v(0.0, top + up, -front), v(0.0, top + up, front));
            if (side > 0.0) == (up > 0.0) { m.quad(a, b, c, d, color) } else { m.quad(b, a, d, c, color) };
        }
        for z in [front, -front] {
            let (a, b) = (v(side * over, edge, z), v(0.0, top, z));
            let q = [a, b, b + Vec3::Y * 0.42, a + Vec3::Y * 0.42];
            if (side < 0.0) == (z > 0.0) { m.quad(q[0], q[1], q[2], q[3], CREAM) } else { m.quad(q[1], q[0], q[3], q[2], CREAM) };
        }
        let (a, b) = (v(side * over, edge, front), v(side * over, edge, -front));
        let q = [a, b, b + Vec3::Y * 0.42, a + Vec3::Y * 0.42];
        if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], BEAM) } else { m.quad(q[1], q[0], q[3], q[2], BEAM) };
        for i in 0..4 {
            let z = -front + 1.2 + i as f32 * (front * 2.0 - 2.4) / 3.0;
            m.blob(v(side * over * 0.72, top - fall * over * 0.72 + 0.6, z), v(0.38, 0.26, 0.38), 0.2, seed + i, STONE);
        }
        // A balcony with more flowers than anybody can water.
        m.cube(v(side * half * 0.5, low + 0.1, deep + 0.75), v(half * 0.98, 0.2, 1.5), BEAM);
        m.cube(v(side * half * 0.5, low + 1.0, deep + 1.45), v(half * 0.98, 0.16, 0.12), BEAM);
        m.cube(v(side * half * 0.5, low + 0.62, deep + 1.55), v(half * 0.86, 0.34, 0.34), BEAM);
        for i in 0..6 {
            let x = side * (0.5 + i as f32 * (half - 1.0) / 5.5);
            m.blob(v(x, low + 0.92, deep + 1.6), v(0.4, 0.26, 0.28), 0.25, i, [0xE8608A, 0xF7D65A, 0xE8608A][i as usize % 3]);
        }
        for (y, w) in [(low + 1.75, 1.15), (1.5, 1.05)] {
            let x = side * half * 0.52;
            m.cube(v(x, y, deep * if y > low { 1.0 } else { 0.92 } + 0.05), v(w + 0.3, 1.5, 0.14), WHITE);
            m.cube(v(x, y, deep * if y > low { 1.0 } else { 0.92 } + 0.1), v(w, 1.2, 0.12), 0x5F86A6);
            for k in [-1.0, 1.0] {
                m.cube(v(x + k * (w * 0.5 + 0.42), y, deep * if y > low { 1.0 } else { 0.92 } + 0.08), v(0.5, 1.45, 0.12), paint);
            }
        }
    }
    m.cube(v(0.0, 1.15, deep * 0.92 + 0.08), v(1.5, 2.3, 0.14), paint);
    m.cube(v(half * 0.45, top + 0.2, -deep * 0.3), v(0.9, 2.6, 0.9), STONE);
    m
}

/// The church of the village, with a golf ball where others have a cross.
fn church() -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 9.0, 0.0), v(6.4, 24.0, 6.4), WHITE);
    m.cube(v(0.0, 21.3, 0.0), v(7.2, 0.7, 7.2), STONE);
    m.lathe(v(0.0, 21.6, 0.0), &[(4.3, 0.0), (3.4, 1.6), (3.7, 3.4), (2.0, 5.6), (0.6, 7.6), (0.0, 13.0)], 8, |_| 0x4C8C7C);
    m.sphere(v(0.0, 35.0, 0.0), Vec3::splat(0.95), (6, 9), |_, _| CREAM);
    for turn in 0..4 {
        let mut side = Shape::new();
        side.disc(v(0.0, 17.5, 3.24), 2.1, DARK).disc(v(0.0, 17.5, 3.27), 1.85, CREAM);
        // It is always half past the last tee time.
        side.cube(v(0.0, 17.0, 3.3), v(0.22, 1.5, 0.05), DARK).cube(v(0.45, 17.5, 3.3), v(1.1, 0.24, 0.05), DARK);
        side.cube(v(0.0, 13.0, 3.22), v(1.4, 2.8, 0.1), DARK);
        m.add(&side, Transform::from_rotation(Quat::from_rotation_y(turn as f32 * FRAC_PI_2)));
    }
    // The nave behind it.
    m.cube(v(0.0, 2.0, -12.0), v(11.0, 10.0, 18.0), WHITE);
    for side in [-1.0f32, 1.0] {
        let q = [v(side * 6.4, 6.4, -2.6), v(side * 6.4, 6.4, -21.6), v(0.0, 12.4, -21.6), v(0.0, 12.4, -2.6)];
        if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], RED) } else { m.quad(q[1], q[0], q[3], q[2], RED) };
        for i in 0..3 {
            m.cube(v(side * 5.52, 3.4, -6.5 - i as f32 * 5.2), v(0.1, 3.4, 1.5), 0x5F86A6);
        }
    }
    m.tri(v(-6.4, 6.4, -2.6), v(6.4, 6.4, -2.6), v(0.0, 12.4, -2.6), WHITE);
    m.tri(v(6.4, 6.4, -21.6), v(-6.4, 6.4, -21.6), v(0.0, 12.4, -21.6), WHITE);
    m
}

// -------------------------------------------------------------- Signs and flags

/// A row of small flags between two points.
fn bunting(m: &mut Shape, a: Vec3, b: Vec3, sag: f32) {
    let count = (a.distance(b) / 1.25) as i32;
    let p = |k: f32| {
        let t = k / count as f32;
        a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t)
    };
    for i in 0..count {
        let (q, r) = (p(i as f32), p(i as f32 + 1.0));
        m.rod(q, r, 0.025, 3, CREAM);
        let (c, d, e) = (q.lerp(r, 0.15), q.lerp(r, 0.85), q.lerp(r, 0.5) - Vec3::Y * 0.85);
        let color = [ORANGE, CREAM, BLUE, AMBER][i as usize % 4];
        m.tri(c, e, d, color).tri(d, e, c, color);
    }
}

/// A banner over the whole road, on two posts wrapped in cloth.
fn banner(line: &str, color: Rgb, what: Icon) -> Shape {
    let mut m = Shape::new();
    let half = HALF_ROAD + 1.4;
    for side in [-1.0f32, 1.0] {
        let x = side * half;
        m.rod(v(x, -1.5, 0.0), v(x, 10.6, 0.0), 0.3, 8, WOOD);
        for i in 0..4 {
            m.rod(v(x, 0.6 + i as f32 * 1.4, 0.0), v(x, 1.3 + i as f32 * 1.4, 0.0), 0.36, 8, if i % 2 == 0 { color } else { CREAM });
        }
        m.sphere(v(x, 11.1, 0.0), Vec3::splat(0.62), (6, 9), |_, _| CREAM);
        bale(&mut m, v(x + side * 0.3, 0.0, 1.1), (1.9, 1.0, 1.0));
    }
    m.cube(v(0.0, 8.7, 0.0), v(half * 2.0 - 0.6, 2.7, 0.16), color);
    for y in [7.42, 9.98] {
        m.cube(v(0.0, y, 0.0), v(half * 2.0 - 0.6, 0.2, 0.24), CREAM);
    }
    signs::shaded(&mut m, Face::Slab, line, v(0.0, 8.7, 0.1), 2.5, half * 2.0 - 6.4, (CREAM, signs::fade(color, DARK, 0.6)));
    for side in [-1.0, 1.0] {
        signs::icon(&mut m, what, v(side * (half - 1.9), 8.7, 0.12), 1.9, (AMBER, color));
    }
    // Little flags along the lower edge.
    let count = 24;
    let wide = (half * 2.0 - 0.6) / count as f32;
    for i in 0..count {
        let x = -half + 0.3 + i as f32 * wide;
        let p = [v(x, 7.34, 0.0), v(x + wide / 2.0, 6.7, 0.0), v(x + wide, 7.34, 0.0)];
        let color = [CREAM, color, AMBER][i % 3];
        m.tri(p[0], p[1], p[2], color).tri(p[2], p[1], p[0], color);
    }
    m
}

const BANNERS: [(f32, &str, Rgb, Icon); 6] = [
    (34.0, "NO ENGINES BEYOND THIS POINT", BLUE, Icon::Mountain),
    (655.0, "THIS IS A DOWNHILL LIE", ORANGE, Icon::Flag),
    (1148.0, "GRAVITY: STILL FREE", 0x3E8A72, Icon::Ball),
    (1612.0, "BRAKES ARE FOR QUITTERS", BLUE, Icon::Tire),
    (2128.0, "KEEP YOUR HEAD DOWN", 0x3E8A72, Icon::Eye),
    (2592.0, "ALMOST PAR FOR THE CURSE", ORANGE, Icon::Star),
];

/// Everybody who paid for a board. None of them exist.
const SPONSORS: [(Icon, Face, &str, &str, [Rgb; 3]); 10] = [
    (Icon::Soda, Face::Fat, "19TH HOLE", "SODA", [0x8A3F6A, CREAM, AMBER]),
    (Icon::Tire, Face::Slab, "BOGEY BRAKES", "ALMOST STOP", [DARK, AMBER, ORANGE]),
    (Icon::Shovel, Face::Script, "Divot & Sons", "TURF REPAIR", [0x3E8A72, CREAM, AMBER]),
    (Icon::Pizza, Face::Fat, "Slice", "PIZZA", [ORANGE, CREAM, AMBER]),
    (Icon::Umbrella, Face::Slab, "MULLIGAN", "INSURANCE  TRY AGAIN", [BLUE, CREAM, AMBER]),
    (Icon::Bale, Face::West, "Shank's", "HAY", [AMBER, DARK, CREAM]),
    (Icon::Phone, Face::Block, "LOST BALL", "HOTLINE", [CREAM, DARK, ORANGE]),
    (Icon::Plane, Face::Deco, "PAR AVION", "ALMOST ALWAYS ON COURSE", [0x5B9BD0, CREAM, DARK]),
    (Icon::Bed, Face::Cinema, "Bunker", "BED & BREAKFAST", [0xD9B277, DARK, CREAM]),
    (Icon::Cloud, Face::Deco, "FORE CAST", "WEATHER", [CREAM, BLUE, ORANGE]),
];

fn board(i: usize) -> Shape {
    let (what, face, line, small, [color, ink, spot]) = SPONSORS[i % SPONSORS.len()];
    let mut m = Shape::new();
    let c = v(0.0, 2.4, 0.07);
    signs::board(&mut m, c, (8.6, 2.1), Corner::Round(0.22), (0.14, 0.1), WOOD, color);
    // The picture is on ground of its own that ends in a slant.
    let p = |x: f32, y: f32| c + v(x, y, 0.015);
    m.quad(p(-4.1, -0.93), p(-2.3, -0.93), p(-1.85, 0.93), p(-4.1, 0.93), spot);
    signs::icon(&mut m, what, c + v(-3.1, 0.0, 0.03), 1.5, (color, spot));
    signs::write(&mut m, face, line, c + v(1.0, 0.26, 0.02), 1.6, 5.4, ink);
    signs::write(&mut m, Face::Deco, small, c + v(1.0, -0.55, 0.02), 0.72, 5.2, ink);
    for x in [-3.4, 0.0, 3.4] {
        m.rod(v(x, -1.8, -0.2), v(x, 3.2, -0.2), 0.09, 5, WOOD);
    }
    m
}

/// Points into the bend.
fn chevron(right: bool) -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 2.0, 0.0), v(2.7, 2.0, 0.12), ORANGE);
    for x in [-1.0, 1.0] {
        m.rod(v(x, -1.8, -0.12), v(x, 2.8, -0.12), 0.07, 5, WOOD);
    }
    let way = if right { 1.0 } else { -1.0 };
    for k in 0..2 {
        let x0 = way * (k as f32 * 1.0 - 0.95);
        for up in [-1.0f32, 1.0] {
            let p = |x: f32, y: f32| v(x0 + way * x, 2.0 + up * y, 0.09);
            let q = [p(0.0, 0.8), p(0.5, 0.8), p(1.0, 0.0), p(0.5, 0.0)];
            if (up > 0.0) == right { m.quad(q[3], q[2], q[1], q[0], CREAM) } else { m.quad(q[0], q[1], q[2], q[3], CREAM) };
        }
    }
    m
}

// ------------------------------------------------------------------ The start

/// A golf ball as big as a house on its tee, on the edge of the mountain.
fn tee() -> Shape {
    let mut m = Shape::new();
    m.lathe(v(0.0, -6.0, 0.0), &[(0.4, 0.0), (1.1, 5.0), (1.2, 12.0), (1.8, 15.0), (4.4, 17.0), (4.6, 17.8), (3.6, 17.5)], 14, |i| if i == 4 { CREAM } else { ORANGE });
    m.add(&golf_ball(6.2, CREAM, 0xDDD6C6), Transform::from_xyz(0.0, 16.6, 0.0));
    m
}

/// With dimples, so that it can be seen to roll.
pub fn golf_ball(radius: f32, color: Rgb, dimple: Rgb) -> Shape {
    let mut m = Shape::new();
    m.sphere(Vec3::ZERO, Vec3::splat(radius), (10, 16), |_, _| color);
    m.bend(0, |p| p);
    let count = 64;
    for i in 0..count {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
        let a = i as f32 * 2.399_963;
        let way = v((1.0 - y * y).sqrt() * a.cos(), y, (1.0 - y * y).sqrt() * a.sin());
        let place = Transform::from_translation(way * radius * 0.995).with_rotation(Quat::from_rotation_arc(Vec3::Z, way));
        let mut spot = Shape::new();
        let p = |k: usize| {
            let a = k as f32 / 6.0 * TAU;
            v(a.cos(), a.sin(), 0.0) * radius * 0.125
        };
        for k in 1..5 {
            spot.tri(p(0), p(k), p(k + 1), dimple);
        }
        m.add(&spot, place);
    }
    m
}

/// Where the soapboxes are pushed off: a stage over the road's edge with a hut on it.
fn hut() -> Shape {
    let mut m = Shape::new();
    m.add(&chalet(6.0, 4), Transform::default());
    signs::board(&mut m, v(0.0, 8.0, 8.0), (9.8, 2.3), Corner::Notch(0.4), (0.2, 0.16), WOOD, BLUE);
    signs::shaded(&mut m, Face::Slab, "THE FIRST TEE", v(0.0, 8.0, 8.05), 1.9, 6.6, (CREAM, DARK));
    for side in [-1.0, 1.0] {
        signs::icon(&mut m, Icon::Flag, v(side * 4.0, 8.0, 8.05), 1.2, (AMBER, BLUE));
    }
    m
}

/// Trolleys nobody is allowed to take along: the engines that were taken out.
fn engines() -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 0.5, 0.0), v(7.4, 1.0, 2.6), WOOD);
    for i in 0..4 {
        let x = -2.7 + i as f32 * 1.8;
        let color = [0x7D869C, 0x6B748A, ORANGE, 0x7D869C][i as usize];
        m.cube(v(x, 1.45, 0.0), v(1.15, 0.9, 1.5), color);
        m.cube(v(x, 2.0, 0.0), v(0.7, 0.3, 1.3), DARK);
        for k in 0..3 {
            m.rod(v(x + 0.55, 1.6, -0.45 + k as f32 * 0.45), v(x + 0.95, 1.2, -0.45 + k as f32 * 0.45), 0.08, 5, STONE);
        }
    }
    m.cube(v(0.0, 3.6, -1.2), v(7.0, 1.3, 0.12), CREAM);
    for x in [-3.2, 3.2] {
        m.rod(v(x, -1.5, -1.3), v(x, 4.2, -1.3), 0.1, 5, WOOD);
    }
    signs::write(&mut m, Face::Hand, "LEAVE ENGINES HERE", v(0.0, 3.6, -1.12), 1.3, 6.4, DARK);
    m
}

// -------------------------------------------------------------------- The meadow

/// Across, along, and which way they look.
const COWS: [(f32, f32, f32); 14] = [
    (24.0, -60.0, 0.4), (27.5, -52.0, 2.0), (-23.0, 160.0, 1.0), (-26.0, 169.0, 4.0), (24.0, 700.0, 0.2), (27.0, 709.0, 2.6),
    (-24.0, 1120.0, 5.0), (22.0, 1200.0, 1.4), (25.0, 1212.0, 3.4), (-22.0, 1660.0, 0.8), (-25.0, 1668.0, 2.2), (23.0, 2010.0, 4.0),
    (-23.0, 2640.0, 1.0), (-26.5, 2648.0, 3.0),
];

/// Eats what is there. One of them has found a flag.
fn cow(seed: i32, flag: bool) -> Shape {
    let mut m = Shape::new();
    let coat = [0x9A6A48, 0xF6F0E4, 0xB98557][seed as usize % 3];
    let spots = if coat == 0xF6F0E4 { DARK } else { CREAM };
    m.blob(v(0.0, 1.35, 0.0), v(0.62, 0.66, 1.25), 0.05, seed, coat);
    m.blob(v(0.36, 1.55, -0.35), v(0.32, 0.36, 0.45), 0.1, seed + 1, spots);
    m.blob(v(-0.36, 1.45, 0.4), v(0.32, 0.36, 0.38), 0.1, seed + 2, spots);
    for (x, z) in [(-0.36, -0.85), (0.36, -0.85), (-0.36, 0.85), (0.36, 0.85)] {
        m.rod(v(x, -0.4, z), v(x, 1.1, z), 0.13, 5, coat);
        m.rod(v(x, -0.4, z), v(x, 0.16, z), 0.15, 5, DARK);
    }
    let head = if flag { v(0.0, 1.85, 1.75) } else { v(0.0, 0.75, 1.8) };
    m.rod(v(0.0, 1.6, 1.0), head, 0.3, 6, coat);
    m.blob(head + v(0.0, 0.0, 0.2), v(0.27, 0.3, 0.46), 0.0, seed, coat);
    m.blob(head + v(0.0, -0.06, 0.56), v(0.24, 0.2, 0.2), 0.0, seed, 0xF0B9A4);
    for side in [-1.0f32, 1.0] {
        m.rod(head + v(side * 0.16, 0.22, 0.0), head + v(side * 0.34, 0.5, 0.05), 0.05, 4, CREAM);
        m.blob(head + v(side * 0.4, 0.12, -0.05), v(0.2, 0.09, 0.1), 0.0, seed, coat);
    }
    // Its bell.
    m.column(v(0.0, head.y - 0.62, 1.38), 0.34, (0.2, 0.11), 7, AMBER);
    if flag {
        let q = head + v(0.0, -0.1, 0.7);
        m.rod(q + v(-0.9, 0.0, 0.0), q + v(1.5, 0.1, 0.0), 0.035, 4, CREAM);
        let (a, b, c) = (q + v(1.45, 0.1, 0.0), q + v(0.75, 0.07, 0.0), q + v(1.15, -0.75, 0.0));
        m.tri(a, b, c, ORANGE).tri(b, a, c, ORANGE);
    }
    m
}

fn pylon() -> Shape {
    let mut m = Shape::new();
    m.column(v(0.0, -4.0, 0.0), CABLE + 3.6, (0.75, 0.42), 8, 0x5E8FA8);
    m.cube(v(0.0, CABLE - 0.1, 0.0), v(5.2, 0.5, 0.7), 0x5E8FA8);
    for x in [-2.2, 2.2] {
        m.rod(v(x, CABLE + 0.05, -0.9), v(x, CABLE + 0.05, 0.9), 0.2, 6, DARK);
    }
    m
}

fn lift() -> Shape {
    let mut m = Shape::new();
    for (i, &(x, s)) in PYLONS.iter().enumerate() {
        let to = if i + 1 < PYLONS.len() { hook(i + 1) - hook(i) } else { hook(i) - hook(i - 1) };
        let turn = Quat::from_rotation_arc(Vec3::NEG_Z, to.with_y(0.0).normalize());
        m.add(&pylon(), Transform::from_translation(at(ROAD, x, ground::beside(x, s), s)).with_rotation(turn));
    }
    let parts = 60;
    for side in [-1.0, 1.0] {
        for i in 0..parts {
            let p = |i: i32| on_cable(i as f32 / parts as f32, side).translation;
            m.rod(p(i), p(i + 1), 0.05, 3, DARK);
        }
    }
    m
}

fn haystack() -> Shape {
    let mut m = Shape::new();
    m.lathe(Vec3::ZERO, &[(1.9, -0.5), (2.1, 0.6), (1.7, 1.9), (0.7, 3.0), (0.0, 3.4)], 9, |i| if i % 2 == 0 { STRAW } else { 0xE4B853 });
    m
}

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = Vec::new();
    let mut put = |place: Transform, shape: Box<dyn FnOnce() -> Shape + Send>| {
        jobs.push(Box::new(move || {
            let mut m = Shape::new();
            m.add(&shape(), place);
            m
        }));
    };
    for (i, &(x, s, half, turn)) in CHALETS.iter().enumerate() {
        put(aside(x, s, turn), Box::new(move || chalet(half * 0.72, i as i32 + 10)));
    }
    put(aside(-52.0, 2965.0, 0.7), Box::new(church));
    put(stand(-26.0, -118.0, 0.0), Box::new(tee));
    put(aside(26.0, -196.0, 0.3), Box::new(hut));
    put(aside(18.6, -160.0, 0.6), Box::new(engines));
    for (s, line, color, what) in BANNERS {
        put(there(0.0, 0.0, s), Box::new(move || banner(line, color, what)));
    }
    for (i, &(x, s, turn)) in COWS.iter().enumerate() {
        put(stand(x, s, turn), Box::new(move || cow(i as i32, i == 5)));
    }
    let mut all = Shape::new();
    // Boards on the straights, where there is time to read them.
    let mut n = 0;
    for from in [-95.0, 665.0, 905.0, 1630.0, 1965.0, 2600.0, 2700.0] {
        for k in 0..4 {
            let s = from + k as f32 * 26.0;
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            all.add(&board(n), aside(side * 15.4, s, 0.85));
            n += 1;
        }
    }
    let mut s = 0.0;
    while s < COURSE_LENGTH {
        let bend = ROAD.curvature(s);
        if bend.abs() > 0.006 {
            all.add(&chevron(bend > 0.0), stand(-bend.signum() * 15.6, s, bend.signum() * 0.5));
        }
        s += 17.0;
    }
    for (i, s) in [-132.0f32, -70.0, 840.0, 1905.0, 2830.0, 2870.0, 2910.0, 2950.0].into_iter().enumerate() {
        let sag = 1.2 + 0.3 * (i % 2) as f32;
        for (x, ds) in [(-14.8, 0.0), (14.8, 6.0)] {
            all.rod(at(ROAD, x, -1.0, s + ds), at(ROAD, x, 8.4, s + ds), 0.12, 5, WOOD);
        }
        bunting(&mut all, at(ROAD, -14.8, 8.2, s), at(ROAD, 14.8, 8.2, s + 6.0), sag);
    }
    for (x, s) in [(21.0, 90.0), (25.0, 96.0), (-21.0, 700.0), (-24.0, 712.0), (22.0, 1640.0), (-23.0, 2050.0), (26.0, 2060.0), (22.0, 2660.0)] {
        all.add(&haystack(), stand(x, s, x));
    }
    let mut pieces: Vec<Piece> = build_all(jobs).into_iter().map(|shape| Piece { afar: ground::FAR, ..Piece::from(shape) }).collect();
    pieces.extend([lift(), all].map(Piece::from));
    pieces
}

/// A cabin of the lift, hung from the cable at the origin.
pub fn cabin(color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.rod(Vec3::ZERO, v(0.0, -2.2, 0.0), 0.07, 5, DARK);
    m.add(&golf_ball(1.55, CREAM, 0xE2DBCB), Transform::from_xyz(0.0, -3.6, 0.0));
    m.lathe(v(0.0, -4.0, 0.0), &[(1.60, 0.0), (1.62, 0.9)], 14, |_| color);
    m
}

/// A balloon the shape of a ball on its tee, and under it a basket.
pub fn balloon(color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.add(&golf_ball(9.0, CREAM, color), Transform::from_xyz(0.0, 22.0, 0.0));
    m.lathe(v(0.0, 6.0, 0.0), &[(1.2, 0.0), (1.7, 4.0), (4.6, 8.6), (6.6, 10.2)], 14, |_| color);
    for k in 0..4 {
        let (sin, cos) = (k as f32 * FRAC_PI_2 + PI / 4.0).sin_cos();
        m.rod(v(cos * 0.9, 2.4, sin * 0.9), v(cos * 1.2, 6.2, sin * 1.2), 0.05, 4, DARK);
    }
    m.cube(v(0.0, 1.6, 0.0), v(1.9, 1.7, 1.9), WOOD);
    m.cube(v(0.0, 2.45, 0.0), v(2.1, 0.22, 2.1), BEAM);
    m
}
