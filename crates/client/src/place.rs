//! Porto Bogey: a harbor town on the long left-hander of Coast Bends, and the first
//! stretch of road built to final quality. Everything here is placed by distance along
//! the road, in real meters, and turned to face it.

use bevy::prelude::*;
use sim::{HALF_ROAD, LANE_WIDTH, LANES, Road, lane_x};
use std::f32::consts::{PI, TAU};

use crate::{
    Game,
    art::{Ink, Palette, Rgb, Shape, Surface, scatter, tone},
    courses::{CourseLook, Less, Piece},
    crowd::{Holds, Seat, Way, beside},
    lettering::{Face, letters_in},
    signs::{self, Ad, Corner, Icon},
    people::Character,
    scene::{ACCENT, CHROME, DARK, GLASS, Ground, LAMP, PAINT, TEAL, ground},
    track::{at, facing},
};

/// The stretch replaces the ordinary road between these distances.
pub const FROM: f32 = 1200.0;
pub const TO: f32 = 1700.0;
const PIECE: f32 = 50.0;
const ROAD: Road = Road::CoastBends;

const ASPHALT: [Rgb; 3] = [0x4A4160, 0x463D5C, 0x4E4565];
const WORN: Rgb = 0x40375A;
const TAR: Rgb = 0x352D4E;
const STONE: [Rgb; 4] = [0xDDB48C, 0xCFA07C, 0xE8C6A0, 0xC4926F];
const COPING: Rgb = 0xF1D9B8;
const TILE: [Rgb; 3] = [0xC65A3A, 0xB64E35, 0xD26B44];
const PLASTER: [Rgb; 7] = [0xF7E3C6, 0xF2C89A, 0xE9A777, 0xF5D7A6, 0xDDB9A6, 0xEFE9DA, 0xE5946B];
const SHUTTER: [Rgb; 5] = [0x4F7F62, 0x5C8FB8, 0x8C5F86, 0x2F6F78, 0xB65A3C];
const EARTH: Rgb = 0xB98554;
const GRASS: [Rgb; 3] = [0x9A8A3C, 0x86803A, 0xAD9844];
const PINE: Rgb = 0x2F5B4C;
const PINE_LIGHT: Rgb = 0x46795C;
const OLIVE: Rgb = 0x7D8F68;
const CYPRESS: Rgb = 0x2A5246;
const VINE: Rgb = 0x5C7A3E;
const TRUNK: Rgb = 0x6B3F45;
const ROCK: [Rgb; 3] = [0xB97A62, 0xA66A58, 0xCB8D70];
const LIT: Rgb = 0xFFD58A;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rand(a: i32, b: i32) -> f32 {
    scatter(a * 7 + 13, b * 3 + 5)
}

fn any<T: Copy>(from: &[T], r: f32) -> T {
    from[((r * from.len() as f32) as usize).min(from.len() - 1)]
}

/// The same coast as on the long drive, but early in the day: a low sun in a sky that is blue again.
pub fn morning() -> CourseLook {
    let evening = CourseLook::sunset();
    let palette = Palette {
        haze: tone(0xD9EBE4, 1200.0),
        haze_sun: tone(0xFFF0C9, 0.45),
        light: Vec4::new(1.05, 1.02, 0.94, 0.0),
        shade: Vec4::new(0.42, 0.48, 0.74, 0.0),
        deep: Vec4::new(0.010, 0.016, 0.050, 0.0),
        bounce: Vec4::new(1.15, 1.0, 0.85, 0.0),
        leaf_shade: Vec4::new(0.36, 0.52, 0.62, 0.0),
        leaf_deep: Vec4::new(0.006, 0.018, 0.030, 0.0),
        leaf_glow: tone(0xD9D95C, 0.7),
        rim: tone(0xFFF3CF, 0.6),
        shine: tone(0xFFF8E2, 0.0),
        gloss: tone(0x4C9AD0, 0.0),
        foam: tone(0xD8F2EC, 0.0),
        glitter: tone(0xFFF4CE, 0.7),
        bands: [tone(0xFFEBBB, 0.0), tone(0xD9EBD0, 0.07), tone(0x9FDBE0, 0.17), tone(0x66BCE2, 0.32), tone(0x4394D3, 0.54)],
        rings: [tone(0xFFF0C4, 0.45), tone(0xFFF5D6, 0.65), tone(0xFFFDF0, 1.0)],
        cloud: tone(0xFFFDF4, 0.95),
        cloud_under: tone(0xAFCBE6, 0.0),
        hills: [tone(0x9CC7D3, 0.9), tone(0x74A9B4, 0.9), tone(0x4F8B92, 0.9)],
        ..evening.palette
    };
    CourseLook { palette, water: 0x2C94A8, ..evening }
}

/// How much of the special shape of the land there is: none where it meets the rest.
fn share(s: f32) -> f32 {
    smooth(FROM, FROM + 45.0, s) * (1.0 - smooth(TO - 45.0, TO, s))
}

/// The quay runs along the water here, and rocks take over after it.
fn quay(s: f32) -> f32 {
    smooth(FROM + 14.0, FROM + 24.0, s) * (1.0 - smooth(1452.0, 1462.0, s))
}

const QUAY_EDGE: f32 = -25.0;

/// Height of the land to the right of the road.
fn hill(x: f32, s: f32) -> f32 {
    let bump = 0.45 + 0.55 * smooth(1290.0, 1440.0, s) * (1.0 - smooth(1570.0, 1690.0, s));
    let steps = 2.6 * f32::from(x > 15.4) + 2.8 * f32::from(x > 26.2) + 3.2 * f32::from(x > 40.2);
    let slope = smooth(56.0, 175.0, x) * 46.0 * bump + (x - 175.0).max(0.0) * 0.06;
    let rough = (scatter((x * 0.1) as i32, (s * 0.05) as i32) - 0.5) * smooth(60.0, 90.0, x) * 2.4;
    mix(ground(x), steps + slope + rough, share(s))
}

/// Collects shapes for one piece of the stretch, in world space.
struct Plot {
    pieces: Vec<Shape>,
}

impl Plot {
    fn at(&mut self, s: f32) -> &mut Shape {
        let i = ((s - FROM) / PIECE).floor().clamp(0.0, self.pieces.len() as f32 - 1.0);
        &mut self.pieces[i as usize]
    }

    /// Stands a shape beside the road. Its -z points along the road, and `turn` turns it
    /// to the left.
    fn put(&mut self, shape: &Shape, x: f32, y: f32, s: f32, turn: f32) {
        self.put_scaled(shape, x, y, s, turn, 1.0);
    }

    fn put_scaled(&mut self, shape: &Shape, x: f32, y: f32, s: f32, turn: f32, size: f32) {
        let place = Transform::from_translation(at(ROAD, x, y, s))
            .with_rotation(facing(ROAD, s, 0.0) * Quat::from_rotation_y(turn))
            .with_scale(Vec3::splat(size));
        self.at(s).add(shape, place);
    }

    /// A flat strip that follows the road.
    fn strip(&mut self, x: (f32, f32), y: (f32, f32), s: (f32, f32), color: Rgb) {
        let p = |x: f32, y: f32, s: f32| at(ROAD, x, y, s);
        let quad = [p(x.0, y.0, s.0), p(x.1, y.1, s.0), p(x.1, y.1, s.1), p(x.0, y.0, s.1)];
        self.at((s.0 + s.1) / 2.0).quad(quad[0], quad[1], quad[2], quad[3], color);
    }

    /// Paint on the road, cut up so it bends along.
    fn line(&mut self, x: (f32, f32), y: f32, s: (f32, f32), color: Rgb) {
        let steps = ((s.1 - s.0) / 4.0).ceil().max(1.0) as i32;
        for i in 0..steps {
            let p = |i: i32| mix(s.0, s.1, i as f32 / steps as f32);
            self.strip(x, (y, y), (p(i), p(i + 1)), color);
        }
    }
}

// ----------------------------------------------------------------------- Plants

pub fn umbrella_pine(m: &mut Shape, size: f32, seed: i32) {
    let r = |i: i32| rand(seed, i);
    let lean = v((r(0) - 0.5) * 1.6, 0.0, (r(1) - 0.5) * 1.2) * size;
    let (a, b) = (v(0.0, -0.6, 0.0), v(0.0, 3.2 * size, 0.0) + lean * 0.35);
    let c = v(0.0, 6.2 * size, 0.0) + lean;
    m.surface(Surface::Lit);
    m.rod(a, b, 0.24 * size, 7, TRUNK);
    m.rod(b, c, 0.19 * size, 7, TRUNK);
    for i in 0..4 {
        let way = Quat::from_rotation_y(i as f32 * 1.7 + r(2) * 3.0) * Vec3::X;
        m.rod(c - Vec3::Y * 1.0 * size, c + (way * 1.9 + Vec3::Y * 0.7) * size, 0.08 * size, 5, TRUNK);
    }
    m.surface(Surface::Leaves);
    for i in 0..7 {
        let way = Quat::from_rotation_y(i as f32 / 6.0 * TAU + r(3)) * Vec3::X;
        let out = if i == 6 { 0.0 } else { 1.9 + r(10 + i) * 0.6 };
        let at = c + (way * out + Vec3::Y * (0.9 + 0.35 * r(20 + i) + if i == 6 { 0.55 } else { 0.0 })) * size;
        let wide = 1.55 + r(30 + i) * 0.5;
        let color = if i % 3 == 0 { PINE_LIGHT } else { PINE };
        m.blob(at, v(wide, 0.68 + 0.2 * r(40 + i), wide) * size, 0.16, seed * 9 + i, color);
    }
    m.surface(Surface::Lit);
}

pub fn cypress(m: &mut Shape, size: f32, seed: i32) {
    m.surface(Surface::Lit);
    m.rod(v(0.0, -0.5, 0.0), v(0.0, 1.0, 0.0), 0.16 * size, 6, TRUNK);
    m.surface(Surface::Leaves);
    let w = |i: i32| 0.9 + 0.2 * rand(seed, i);
    m.lathe(
        Vec3::ZERO,
        &[(0.15, 0.5), (0.72 * w(1), 1.2), (0.98 * w(2), 2.6), (0.95 * w(3), 4.4), (0.72 * w(4), 6.4), (0.42 * w(5), 8.2), (0.0, 10.2)]
            .map(|(r, y)| (r * size, y * size)),
        9,
        |_| CYPRESS,
    );
    m.surface(Surface::Lit);
}

pub fn olive(m: &mut Shape, size: f32, seed: i32) {
    let r = |i: i32| rand(seed, i);
    m.surface(Surface::Lit);
    let fork = v(0.15, 1.3, 0.0) * size;
    m.rod(v(0.0, -0.4, 0.0), fork, 0.2 * size, 6, TRUNK);
    m.rod(fork, v(-0.7, 2.3, 0.2) * size, 0.12 * size, 5, TRUNK);
    m.rod(fork, v(0.8, 2.4, -0.2) * size, 0.12 * size, 5, TRUNK);
    m.surface(Surface::Leaves);
    for i in 0..4 {
        let c = v(r(i) * 2.2 - 1.1, 2.5 + r(i + 5) * 0.8, r(i + 9) * 1.8 - 0.9) * size;
        m.blob(c, v(1.05, 0.8, 1.0) * size, 0.28, seed * 5 + i, OLIVE);
    }
    m.surface(Surface::Lit);
}

pub fn bush(m: &mut Shape, at: Vec3, size: f32, seed: i32, color: Rgb) {
    m.surface(Surface::Leaves);
    m.sphere(at, v(1.0, 0.75, 1.0) * size * (0.8 + 0.4 * rand(seed, 0)), (5, 7), |_, _| color);
    m.surface(Surface::Lit);
}

/// A cushion of leaves with small flowers all over it.
pub fn flowers(m: &mut Shape, at: Vec3, size: f32, seed: i32, color: Rgb) {
    m.surface(Surface::Leaves);
    for k in 0..3 {
        let r = |i: i32| rand(seed * 3 + k, i);
        let c = at + v(r(1) - 0.5, (r(2) - 0.6) * 0.7, r(3) * 2.0 - 1.0) * size;
        m.blob(c, v(0.7, 0.5, 0.8) * size, 0.45, seed * 3 + k, if k == 1 { VINE } else { PINE_LIGHT });
        for i in 0..7 {
            // Only where the road can see them.
            let way = v(r(10 + i) * 2.0 - 1.0, r(20 + i) * 1.4 - 0.3, r(30 + i) * 2.0 - 1.0).normalize_or(Vec3::Y);
            m.sphere(c + way * v(0.7, 0.5, 0.8) * size * 0.95, Vec3::splat(size * 0.13), (3, 5), |_, _| color);
        }
    }
    m.surface(Surface::Lit);
}

pub fn palm(m: &mut Shape, size: f32, seed: i32) {
    let lean = (rand(seed, 0) - 0.5) * 1.4;
    let point = |t: f32| v(lean * t * t, 8.2 * t, 0.0) * size;
    m.surface(Surface::Lit);
    for i in 0..7 {
        let (a, b) = (point(i as f32 / 7.0), point((i + 1) as f32 / 7.0));
        m.rod(a, b, (0.25 - i as f32 * 0.012) * size, 7, if i % 2 == 0 { 0x8A5A4A } else { 0x7A4C42 });
    }
    let top = point(1.0);
    m.surface(Surface::Leaves);
    for i in 0..11 {
        let turn = Quat::from_rotation_y(i as f32 / 11.0 * TAU + rand(seed, i) * 0.4);
        let droop = 0.5 + rand(seed, i + 20) * 0.8;
        let spine = |t: f32| top + turn * v(3.3 * t, 1.1 * t - (1.9 + droop) * t * t, 0.0) * size;
        for k in 0..5 {
            let (t, u) = (k as f32 / 5.0, (k + 1) as f32 / 5.0);
            let wide = |t: f32| 0.46 * (t * (1.0 - t) * 4.0).sqrt().max(0.12) * size;
            let (a, b) = (spine(t), spine(u));
            // A ridge along the middle, seen from both sides.
            for side in [-1.0, 1.0] {
                let out = |p: Vec3, w: f32| p + turn * v(0.0, -0.45 * w, side * w);
                let (c, d) = (out(a, wide(t)), out(b, wide(u)));
                let color = if (i + k) % 2 == 0 { PINE_LIGHT } else { 0x3B6B52 };
                m.quad(a, b, d, c, color).quad(c, d, b, a, color);
            }
        }
    }
    m.surface(Surface::Lit);
    m.blob(top - Vec3::Y * 0.2 * size, Vec3::splat(0.36 * size), 0.1, seed, 0xC98B3A);
}

pub fn agave(m: &mut Shape, size: f32, seed: i32) {
    m.surface(Surface::Leaves);
    for i in 0..9 {
        let turn = Quat::from_rotation_y(i as f32 / 9.0 * TAU + rand(seed, i));
        let tip = turn * v(0.9, 0.7 + 0.4 * rand(seed, i + 9), 0.0) * size;
        let side = turn * v(0.0, 0.0, 0.13) * size;
        let mid = tip * 0.45 - Vec3::Y * 0.02;
        m.quad(side * 0.6, mid + side, tip, mid - side, 0x7FA08A).quad(mid - side, tip, mid + side, side * 0.6, 0x6A8D7C);
    }
    m.surface(Surface::Lit);
}

pub fn rock(m: &mut Shape, at: Vec3, size: Vec3, seed: i32) {
    m.blob(at, size, 0.55, seed, any(&ROCK, rand(seed, 3)));
}

// -------------------------------------------------------------------- Buildings

/// A house facing +z, standing on y = 0 with a deep base for sloping ground.
pub fn house(m: &mut Shape, (w, d, floors): (f32, f32, usize), seed: i32) {
    let r = |i: i32| rand(seed, i);
    let (wall, shutter, tile) = (any(&PLASTER, r(0)), any(&SHUTTER, r(1)), any(&TILE, r(2)));
    let h = floors as f32 * 2.7 + 0.5;
    m.cube(v(0.0, h / 2.0 - 3.0, 0.0), v(w, h + 6.0, d), wall);
    m.cube(v(0.0, -2.6, 0.0), v(w + 0.16, 6.2, d + 0.16), any(&STONE, r(3)));
    // Roof: ridge from side to side, with rows of tiles.
    let (over, rise) = (0.45, w.min(d) * 0.24);
    let (hw, hd) = (w / 2.0 + over, d / 2.0 + over);
    for side in [-1.0, 1.0] {
        let p = |x: f32, t: f32, up: f32| v(x, h - 0.12 + rise * t + up, side * hd * (1.0 - t));
        let slab = [p(-hw * side, 0.0, 0.16), p(hw * side, 0.0, 0.16), p(hw * side, 1.0, 0.16), p(-hw * side, 1.0, 0.16)];
        m.quad(slab[0], slab[1], slab[2], slab[3], tile);
        m.quad(p(-hw * side, 0.0, 0.0), p(hw * side, 0.0, 0.0), slab[1], slab[0], COPING);
        m.quad(p(hw * side, 0.0, 0.0), p(-hw * side, 0.0, 0.0), p(-hw * side, 1.0, 0.0), p(hw * side, 1.0, 0.0), 0x9C6A55);
        let ribs = (w / 0.62) as i32;
        for i in 0..=ribs {
            let x = mix(-hw + 0.1, hw - 0.1, i as f32 / ribs as f32);
            m.rod(p(x, 0.0, 0.17), p(x, 1.0, 0.17), 0.075, 4, if i % 3 == 0 { TILE[1] } else { TILE[2] });
        }
        // Gables.
        let x = side * w / 2.0;
        let (a, b, c) = (v(x, h - 0.05, side * d / 2.0), v(x, h - 0.05, -side * d / 2.0), v(x, h + rise * 0.9, 0.0));
        m.tri(a, b, c, wall);
        for z in [-1.0, 1.0] {
            let e = |t: f32, up: f32| v(side * hw, h - 0.12 + rise * t + up, z * hd * (1.0 - t));
            let q = [e(0.0, 0.0), e(1.0, 0.0), e(1.0, 0.18), e(0.0, 0.18)];
            if side * z > 0.0 { m.quad(q[0], q[1], q[2], q[3], COPING) } else { m.quad(q[3], q[2], q[1], q[0], COPING) };
        }
    }
    m.rod(v(-hw, h + rise + 0.08, 0.0), v(hw, h + rise + 0.08, 0.0), 0.12, 5, TILE[1]);
    if r(4) > 0.3 {
        let x = w * (r(5) - 0.5) * 0.6;
        m.cube(v(x, h + rise + 0.25, d * 0.12), v(0.7, 1.5, 0.6), wall);
        m.cube(v(x, h + rise + 1.05, d * 0.12), v(0.86, 0.14, 0.76), COPING);
        m.block_at(x, (h + rise + 1.12, h + rise + 1.4), (0.3, d * 0.12 - 0.25, d * 0.12 + 0.25), (0.05, d * 0.12 - 0.25, d * 0.12 + 0.25), tile);
    }
    // Windows on three sides, with shutters. Some have the light on.
    let window = |m: &mut Shape, at: Vec3, turn: f32, n: i32, tall: f32| {
        let mut it = Shape::new();
        it.cube(Vec3::ZERO, v(0.98, tall + 0.2, 0.08), COPING);
        if r(40 + n) > 0.66 {
            it.glowing().cube(v(0.0, 0.0, 0.03), v(0.78, tall, 0.06), LIT).surface(Surface::Lit);
        } else {
            it.surface(Surface::Glass).cube(v(0.0, 0.0, 0.03), v(0.78, tall, 0.06), GLASS).surface(Surface::Lit);
        }
        it.cube(v(0.0, 0.0, 0.065), v(0.05, tall, 0.02), COPING);
        it.cube(v(0.0, tall * 0.1, 0.065), v(0.78, 0.05, 0.02), COPING);
        it.cube(v(0.0, -tall / 2.0 - 0.12, 0.08), v(1.1, 0.09, 0.24), COPING);
        for side in [-1.0, 1.0] {
            let open = r(60 + n) > 0.25;
            let x = if open { 0.72 } else { 0.2 };
            it.cube(v(side * x, 0.0, if open { 0.05 } else { 0.09 }), v(0.42, tall + 0.04, 0.05), shutter);
        }
        if r(80 + n) > 0.7 {
            it.cube(v(0.0, -tall / 2.0 - 0.02, 0.24), v(0.84, 0.2, 0.2), TILE[0]);
            for i in 0..3 {
                bush(&mut it, v(-0.27 + i as f32 * 0.27, -tall / 2.0 + 0.16, 0.24), 0.17, seed + i, if i == 1 { 0xF2A03C } else { PINE_LIGHT });
            }
        }
        m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)));
    };
    let across = ((w - 0.8) / 2.0).floor().max(1.0) as i32;
    let mut n = 0;
    for floor in 0..floors {
        let y = 1.65 + floor as f32 * 2.7;
        for i in 0..across {
            n += 1;
            let x = (i as f32 - (across as f32 - 1.0) / 2.0) * 2.05;
            if floor == 0 && i == across / 2 {
                // The front door.
                m.cube(v(x, 1.05, d / 2.0), v(1.3, 2.3, 0.1), COPING);
                m.cube(v(x, 1.0, d / 2.0 + 0.03), v(1.02, 2.1, 0.13), shutter);
                m.cube(v(x + 0.32, 1.0, d / 2.0 + 0.1), v(0.07, 0.07, 0.06), ACCENT);
                m.cube(v(x, -0.1, d / 2.0 + 0.4), v(1.6, 0.24, 0.8), COPING);
                continue;
            }
            window(m, v(x, y, d / 2.0), 0.0, n, 1.3);
        }
        for side in [-1.0, 1.0] {
            n += 1;
            window(m, v(side * w / 2.0, y, (r(90 + n) - 0.5) * d * 0.4), side * PI / 2.0, n, 1.2);
        }
    }
    if floors > 1 && r(6) > 0.45 {
        // A balcony with a railing.
        let y = 2.95;
        m.cube(v(0.0, y, d / 2.0 + 0.55), v(2.6, 0.14, 1.1), COPING);
        for i in 0..=8 {
            let x = -1.25 + i as f32 * 0.3125;
            m.rod(v(x, y, d / 2.0 + 1.05), v(x, y + 0.9, d / 2.0 + 1.05), 0.02, 4, DARK);
        }
        m.rod(v(-1.28, y + 0.92, d / 2.0 + 1.05), v(1.28, y + 0.92, d / 2.0 + 1.05), 0.035, 5, DARK);
    }
    if r(7) > 0.55 {
        awning(m, v(-w * 0.18, 2.5, d / 2.0), 2.4, shutter);
    }
}

/// A striped cloth on the front of a shop, reaching out along +z.
pub fn awning(m: &mut Shape, at: Vec3, wide: f32, color: Rgb) {
    let strips = (wide / 0.3).round() as i32;
    for i in 0..strips {
        let x = |i: i32| at.x - wide / 2.0 + wide * i as f32 / strips as f32;
        let c = if i % 2 == 0 { color } else { PAINT };
        let (y, z) = (at.y, at.z);
        let q = [v(x(i), y - 0.5, z + 1.15), v(x(i + 1), y - 0.5, z + 1.15), v(x(i + 1), y, z), v(x(i), y, z)];
        m.quad(q[0], q[1], q[2], q[3], c).quad(q[3], q[2], q[1], q[0], c);
        m.quad(q[0] - Vec3::Y * 0.2, q[1] - Vec3::Y * 0.2, q[1], q[0], c);
    }
}

/// The church with its bell tower, facing +z.
fn church(m: &mut Shape) {
    let wall = PLASTER[0];
    m.cube(v(0.0, 1.0, -4.0), v(9.0, 14.0, 17.0), wall);
    for side in [-1.0, 1.0] {
        let p = |t: f32, z: f32| v(side * 5.0 * (1.0 - t), 7.8 + 3.0 * t, z);
        let q = [p(0.0, 5.0), p(0.0, -13.0), p(1.0, -13.0), p(1.0, 5.0)];
        if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], TILE[0]) } else { m.quad(q[3], q[2], q[1], q[0], TILE[0]) };
        for i in 0..22 {
            let z = -12.8 + i as f32 * 0.84;
            m.rod(p(0.0, z), p(1.0, z), 0.1, 4, TILE[2]);
        }
    }
    m.tri(v(-4.7, 7.9, 4.52), v(4.7, 7.9, 4.52), v(0.0, 11.2, 4.52), wall);
    // Door, rose window and corner stones.
    m.cube(v(0.0, 1.7, 4.55), v(2.6, 3.6, 0.2), COPING);
    m.cube(v(0.0, 1.5, 4.62), v(2.0, 3.0, 0.2), 0x6F4238);
    m.disc(v(0.0, 6.9, 4.56), 1.15, COPING);
    m.glowing().disc(v(0.0, 6.9, 4.6), 0.88, LIT).surface(Surface::Lit);
    for i in 0..4 {
        let a = i as f32 * PI / 4.0;
        let arm = v(a.cos(), a.sin(), 0.0) * 0.9;
        m.rod(v(0.0, 6.9, 4.62) - arm, v(0.0, 6.9, 4.62) + arm, 0.05, 4, COPING);
    }
    // The tower.
    let (x, z) = (-7.4, 1.6);
    m.cube(v(x, 8.0, z), v(5.0, 28.0, 5.0), any(&PLASTER, 0.2));
    for y in [7.5, 15.5, 22.0] {
        m.cube(v(x, y, z), v(5.5, 0.45, 5.5), COPING);
    }
    for corner in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.cube(v(x + corner.0 * 2.0, 24.4, z + corner.1 * 2.0), v(1.0, 5.0, 1.0), any(&PLASTER, 0.2));
    }
    m.cube(v(x, 27.1, z), v(5.6, 0.7, 5.6), COPING);
    m.lathe(v(x, 21.9 + 1.0, z), &[(1.0, 0.0), (0.86, 0.25), (0.62, 0.9), (0.45, 1.5), (0.0, 1.7)], 14, |_| 0xC98B3A);
    // A clock on two sides, always four minutes late.
    for turn in [0.0, PI / 2.0, -PI / 2.0] {
        let mut clock = Shape::new();
        clock.disc(v(0.0, 0.0, 0.02), 1.35, DARK).glowing().disc(v(0.0, 0.0, 0.05), 1.18, LAMP);
        clock.surface(Surface::Lit);
        for i in 0..12 {
            let a = i as f32 / 12.0 * TAU;
            clock.cube(v(a.sin(), a.cos(), 0.07), v(0.1, 0.1, 0.02), DARK);
        }
        clock.rod(v(0.0, 0.0, 0.08), v(0.35, 0.86, 0.08), 0.05, 4, DARK);
        clock.rod(v(0.0, 0.0, 0.08), v(-0.55, -0.2, 0.08), 0.06, 4, DARK);
        let turn = Quat::from_rotation_y(turn);
        m.add(&clock, Transform::from_translation(v(x, 18.7, z) + turn * v(0.0, 0.0, 2.5)).with_rotation(turn));
    }
    // Copper dome, gone green.
    m.lathe(v(x, 27.4, z), &[(2.7, 0.0), (2.62, 0.7), (2.2, 1.7), (1.4, 2.6), (0.5, 3.1), (0.35, 3.3), (0.35, 4.0), (0.0, 4.6)], 18, |_| 0x6FA08C);
    m.rod(v(x, 31.8, z), v(x, 33.6, z), 0.07, 5, ACCENT);
}

/// The old aqueduct. It spans the whole road with one arch, climbs into the hill on the
/// right and ends in a ruin over the sea.
pub fn aqueduct(m: &mut Shape, floor: impl Fn(f32) -> f32) {
    const DEPTH: f32 = 1.9;
    let deck = 19.5;
    // Middle, half width, and where the curve starts, for each opening.
    let arches = [
        (0.0, 15.6, 3.2),
        (-22.2, 4.8, 9.5),
        (-33.6, 4.8, 9.5),
        (22.2, 4.8, 9.5),
        (33.6, 4.8, 9.5),
        (45.0, 4.8, 9.5),
    ];
    let small = |x: f32| {
        // A row of little arches along the top.
        let t = (x / 4.4).rem_euclid(1.0) - 0.5;
        (t.abs() < 0.34).then(|| 22.5 + ((0.34f32.powi(2) - t * t).max(0.0)).sqrt() * 4.4)
    };
    // Where the ruined end has fallen away.
    let top = |x: f32| {
        let whole = 25.4;
        if x < -26.0 { (whole - (-26.0 - x) * 1.05 - 1.2 * scatter((x * 1.3) as i32, 7)).max(deck - 9.0) } else { whole }
    };
    let under = |x: f32| -> Option<f32> {
        arches.iter().find(|(c, w, _)| (x - c).abs() < *w).map(|(c, w, spring)| {
            let d = (x - c) / w;
            let rise = if *w > 10.0 { 12.6 } else { *w };
            spring + rise * (1.0 - d * d).max(0.0).sqrt()
        })
    };
    let step = 0.4;
    let (from, to) = (-39.6, 64.0);
    let count = ((to - from) / step) as i32;
    let mut wall = |x: (f32, f32), y0: (f32, f32), y1: (f32, f32), seed: i32| {
        // One upright slice, front and back.
        let color = STONE[(scatter(seed / 4, (y1.0 * 0.4) as i32) * 3.0) as usize];
        for side in [-1.0, 1.0] {
            let p = |x: f32, y: f32| v(x, y, side * DEPTH);
            let q = [p(x.0, y0.0), p(x.1, y0.1), p(x.1, y1.1), p(x.0, y1.0)];
            if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], color) } else { m.quad(q[3], q[2], q[1], q[0], color) };
        }
    };
    for i in 0..count {
        let (a, b) = (from + i as f32 * step, from + (i + 1) as f32 * step);
        let mid = (a + b) / 2.0;
        let edge = |x: f32| if under(mid).is_some() { under(x).unwrap_or(under(mid).unwrap()) } else { floor(x) - 4.0 };
        // Courses of stone, so the wall is not one flat tone.
        let (low, tops) = ((edge(a), edge(b)), (top(a), top(b)));
        let mut from = low;
        let mut y: f32 = 0.0;
        let open = small(mid).filter(|_| tops.0.min(tops.1) > 24.6);
        let limit = if open.is_some() { (21.2, 21.2) } else { tops };
        while y < 30.0 {
            y += 1.5;
            let to = (y.clamp(from.0, limit.0.max(from.0)), y.clamp(from.1, limit.1.max(from.1)));
            if to.0 - from.0 + to.1 - from.1 > 0.01 {
                wall((a, b), from, to, i + (y * 2.0) as i32 * 7);
            }
            from = to;
        }
        if open.is_some() {
            let e = |x: f32| small(x).unwrap_or(21.2);
            wall((a, b), (e(a), e(b)), tops, i);
        }
    }
    // Undersides and tops.
    for i in 0..count {
        let (a, b) = (from + i as f32 * step, from + (i + 1) as f32 * step);
        let mid = (a + b) / 2.0;
        if let Some(u) = under(mid) {
            let (ya, yb) = (under(a).unwrap_or(u), under(b).unwrap_or(u));
            m.quad(v(a, ya, -DEPTH), v(b, yb, -DEPTH), v(b, yb, DEPTH), v(a, ya, DEPTH), STONE[1]);
        }
        if small(mid).is_some() && top(a).min(top(b)) > 24.6 {
            m.quad(v(a, 21.2, DEPTH), v(b, 21.2, DEPTH), v(b, 21.2, -DEPTH), v(a, 21.2, -DEPTH), STONE[1]);
            let e = |x: f32| small(x).unwrap_or(21.2);
            m.quad(v(a, e(a), -DEPTH), v(b, e(b), -DEPTH), v(b, e(b), DEPTH), v(a, e(a), DEPTH), STONE[1]);
        }
        m.quad(v(a, top(a), DEPTH), v(b, top(b), DEPTH), v(b, top(b), -DEPTH), v(a, top(a), -DEPTH), STONE[2]);
    }
    // The sides of the piers.
    for (c, w, spring) in arches {
        for side in [-1.0, 1.0] {
            let x = c + side * w;
            let (low, high) = (floor(x) - 4.0, spring + 0.05);
            let q = [v(x, low, -side * DEPTH), v(x, low, side * DEPTH), v(x, high, side * DEPTH), v(x, high, -side * DEPTH)];
            m.quad(q[3], q[2], q[1], q[0], STONE[3]);
            // A ledge where the curve begins.
            m.cube(v(x + side * 0.1, spring, 0.0), v(0.8, 0.5, DEPTH * 2.0 + 0.5), COPING);
        }
        // Wedge stones around the opening.
        let n = if w > 10.0 { 35 } else { 13 };
        let rise = if w > 10.0 { 12.6 } else { w };
        for i in 0..n {
            let p = |i: i32, out: f32| {
                let a = PI - i as f32 / n as f32 * PI;
                v(c + a.cos() * (w + out), spring + a.sin() * (rise + out), 0.0)
            };
            let deep = if i == n / 2 { 1.7 } else { 1.15 };
            let color = if i == n / 2 { COPING } else { STONE[if i % 2 == 0 { 2 } else { 1 }] };
            for side in [-1.0, 1.0] {
                let z = Vec3::Z * side * (DEPTH + 0.09);
                let q = [p(i, 0.0) + z, p(i, deep) + z, p(i + 1, deep) + z, p(i + 1, 0.0) + z];
                if side > 0.0 { m.quad(q[3], q[2], q[1], q[0], color) } else { m.quad(q[0], q[1], q[2], q[3], color) };
            }
        }
    }
    let left = -26.0;
    for y in [deck + 1.2, 25.4] {
        m.cube(v((left + to) / 2.0, y, 0.0), v(to - left, 0.36, DEPTH * 2.0 + 0.6), COPING);
    }
    // Ivy hanging off it, and a tree that has made itself at home on the ruin.
    for i in 0..26 {
        let x = mix(-37.0, 48.0, rand(i, 90));
        let y = top(x).min(20.9) - rand(i, 91) * 2.0;
        for k in 0..4 {
            let at = v(x + (rand(i, k) - 0.5) * 1.6, y - k as f32 * 0.7, DEPTH + 0.1);
            bush(m, at, 0.62 - k as f32 * 0.1, i * 5 + k, if k % 2 == 0 { PINE_LIGHT } else { VINE });
        }
    }
    let mut tree = Shape::new();
    olive(&mut tree, 0.9, 3);
    m.add(&tree, Transform::from_xyz(-29.5, top(-29.5), 0.0));
}

pub fn lighthouse(m: &mut Shape) {
    for i in 0..15 {
        let a = i as f32 / 15.0 * TAU;
        let out = 5.0 + rand(i, 5) * 4.0;
        rock(m, v(a.cos() * out, -3.0, a.sin() * out), v(2.8, 2.2, 2.6) * (0.8 + rand(i, 6) * 0.7), i);
    }
    m.lathe(v(0.0, -3.4, 0.0), &[(6.4, 0.0), (6.0, 3.6), (0.0, 3.7)], 14, |_| STONE[0]);
    let r = |y: f32| 2.7 - y * 0.055;
    for band in 0..5 {
        let (a, b) = (band as f32 * 3.6, (band + 1) as f32 * 3.6);
        m.lathe(v(0.0, 0.2, 0.0), &[(r(a), a), (r(b), b)], 22, |_| if band % 2 == 0 { PAINT } else { 0x2F6F78 });
    }
    let top = 18.2;
    m.lathe(v(0.0, top, 0.0), &[(1.7, 0.0), (2.6, 0.5), (2.6, 0.75), (0.0, 0.76)], 18, |_| COPING);
    for i in 0..14 {
        let a = i as f32 / 14.0 * TAU;
        let p = v(a.cos() * 2.45, top + 0.7, a.sin() * 2.45);
        m.rod(p, p + Vec3::Y * 0.9, 0.035, 4, DARK);
    }
    m.glowing().lathe(v(0.0, top + 0.75, 0.0), &[(1.15, 0.0), (1.15, 2.0)], 12, |_| 0xFFE9A8);
    m.surface(Surface::Lit);
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        let p = v(a.cos() * 1.2, top + 0.7, a.sin() * 1.2);
        m.rod(p, p + Vec3::Y * 2.1, 0.05, 4, DARK);
    }
    m.lathe(v(0.0, top + 2.75, 0.0), &[(1.6, 0.0), (1.5, 0.2), (0.9, 1.0), (0.2, 1.4), (0.12, 2.0), (0.0, 2.1)], 16, |_| 0xB65A3C);
}

// ------------------------------------------------------------------------ Quay

/// A boat pointing along -z, floating at y = 0.
fn boat(m: &mut Shape, color: Rgb, seed: i32) {
    let l = 3.4;
    let half = |z: f32, y: f32| {
        let t = (z + l) / (2.0 * l);
        // Pointed at the bow, square at the stern.
        1.35 * (t * 2.2).min(1.0).powf(0.62) * (0.62 + 0.38 * y) * (1.0 - 0.12 * smooth(0.75, 1.0, t))
    };
    let sheer = |z: f32| 0.75 + 0.55 * ((z - 0.8) / (l + 0.8)).powi(2);
    let rows: Vec<Vec<Vec3>> = [0.0, 0.4, 0.78, 0.8, 1.0]
        .iter()
        .map(|&t| {
            (0..=14)
                .map(|i| {
                    let z = l - 2.0 * l * i as f32 / 14.0;
                    let rake = if i == 14 { -0.35 * t } else { 0.0 };
                    v(half(z, t), mix(-0.5, sheer(z), t), z + rake)
                })
                .collect()
        })
        .collect();
    m.skin(&rows, |i, _| Some(if i < 1 { 0xB65A3C } else if i < 3 { PAINT } else { color }));
    let rim: Vec<Vec<Vec3>> = [(1.0, 0.0), (1.02, 0.07), (0.9, 0.07), (0.88, -0.35)]
        .iter()
        .map(|(k, up)| rows[4].iter().map(|p| v(p.x * k, p.y + up, p.z)).collect())
        .collect();
    m.skin(&rim, |_, _| Some(0x9C6A55));
    m.mirrored();
    let back = rows[4][0];
    m.quad(v(-back.x, -0.5, l), v(back.x, -0.5, l), v(back.x, back.y, l), v(-back.x, back.y, l), PAINT);
    m.floor((-1.1, 1.1), (-l * 0.7, l), 0.32, 0xC98B5A);
    if seed % 3 != 1 {
        // A little wheelhouse.
        m.cube(v(0.0, 1.25, 0.7), v(1.4, 1.8, 1.6), PAINT);
        m.surface(Surface::Glass).cube(v(0.0, 1.62, 0.7), v(1.43, 0.55, 1.35), GLASS).surface(Surface::Lit);
        m.cube(v(0.0, 2.2, 0.65), v(1.7, 0.12, 2.0), color);
        m.rod(v(0.0, 2.2, 0.9), v(0.0, 4.4, 0.9), 0.05, 5, TRUNK);
        m.rod(v(0.0, 4.2, 0.9), v(0.0, 1.2, -3.2), 0.014, 3, DARK);
        m.rod(v(0.0, 4.2, 0.9), v(0.0, 1.0, 3.3), 0.014, 3, DARK);
    } else {
        for z in [-1.2, 0.2, 1.6] {
            m.cube(v(0.0, 0.7, z), v(2.0, 0.08, 0.4), 0x9C6A55);
        }
        m.rod(v(0.9, 0.8, -1.5), v(1.0, 0.86, 2.2), 0.04, 4, 0xC98B5A);
    }
    // Fenders, nets and floats.
    for z in [-1.0, 0.6, 2.2] {
        for side in [-1.0, 1.0] {
            m.blob(v(side * 1.38, 0.32, z), v(0.13, 0.24, 0.13), 0.0, 1, if seed % 2 == 0 { ACCENT } else { TEAL });
        }
    }
    m.blob(v(0.2, 0.55, 2.5), v(0.7, 0.34, 0.5), 0.4, seed, 0x4F7F62);
}

pub fn sailboat(m: &mut Shape, color: Rgb) {
    let mut hull = Shape::new();
    boat(&mut hull, color, 1);
    m.add(&hull, Transform::from_scale(v(1.0, 1.0, 1.4)));
    m.rod(v(0.0, 0.3, -0.4), v(0.0, 10.0, -0.4), 0.07, 6, PAINT);
    m.rod(v(0.0, 1.5, -0.3), v(0.0, 1.4, 3.9), 0.05, 5, TRUNK);
    for (a, b, c, tint) in [
        (v(0.0, 1.6, -0.3), v(0.5, 1.5, 3.8), v(0.0, 9.7, -0.35), PAINT),
        (v(0.0, 1.2, -4.8), v(0.45, 1.4, -0.7), v(0.0, 8.8, -0.5), color),
    ] {
        m.tri(a, b, c, tint).tri(c, b, a, tint);
    }
}

pub fn lamp_post(m: &mut Shape) {
    m.lathe(Vec3::ZERO, &[(0.2, 0.0), (0.18, 0.4), (0.08, 0.6), (0.06, 3.9), (0.1, 4.0), (0.05, 4.1)], 8, |_| 0x2F4A4A);
    m.rod(v(-0.75, 3.95, 0.0), v(0.75, 3.95, 0.0), 0.04, 5, 0x2F4A4A);
    for x in [-0.72, 0.72] {
        m.glowing().sphere(v(x, 4.25, 0.0), Vec3::splat(0.23), (6, 9), |_, _| 0xFFE9B8).surface(Surface::Lit);
        m.lathe(v(x, 4.42, 0.0), &[(0.2, 0.0), (0.05, 0.12), (0.0, 0.2)], 8, |_| 0x2F4A4A);
    }
}

/// A cafe table under a parasol, with two chairs.
pub fn table(m: &mut Shape, color: Rgb) {
    m.rod(Vec3::ZERO, v(0.0, 2.5, 0.0), 0.035, 5, PAINT);
    for i in 0..10 {
        let p = |i: i32, r: f32, y: f32| {
            let a = i as f32 / 10.0 * TAU;
            v(a.cos() * r, y, -a.sin() * r)
        };
        let c = if i % 2 == 0 { color } else { PAINT };
        let (a, b, top) = (p(i, 1.45, 2.05), p(i + 1, 1.45, 2.05), v(0.0, 2.6, 0.0));
        m.tri(a, b, top, c).tri(top, b, a, c);
        let drop = Vec3::Y * 0.16;
        m.quad(a - drop, b - drop, b, a, c);
    }
    m.lathe(Vec3::ZERO, &[(0.5, 0.72), (0.5, 0.77), (0.0, 0.77)], 12, |_| PAINT);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.85, 0.45, 0.1), v(0.42, 0.05, 0.42), color);
        m.cube(v(side * 1.05, 0.75, 0.1), v(0.04, 0.55, 0.42), color);
        for (dx, dz) in [(-0.17, -0.07), (0.17, -0.07), (-0.17, 0.27), (0.17, 0.27)] {
            m.rod(v(side * 0.85 + dx, 0.0, dz), v(side * 0.85 + dx, 0.45, dz), 0.02, 4, DARK);
        }
    }
}

/// A billboard on legs, facing +z, with two floodlights. `way` is one of those of `signs::poster`.
pub fn billboard(m: &mut Shape, ad: &Ad, way: usize) {
    let (w, h, y) = (9.6, 4.3, 4.4);
    signs::board(m, v(0.0, y, 0.08), (w + 0.5, h + 0.5), Corner::Round(0.35), (0.24, 0.24), PAINT, ad.colors[0]);
    signs::poster(m, v(0.0, y, 0.10), (w, h), ad, way);
    for x in [-3.2, 0.0, 3.2] {
        m.rod(v(x, -1.0, -0.3), v(x, y + h * 0.4, -0.3), 0.14, 6, TRUNK);
        m.rod(v(x, 0.0, -2.0), v(x, y, -0.3), 0.08, 5, TRUNK);
    }
    // A walk for whoever pastes the next one, with a rail of slats under it.
    m.cube(v(0.0, y - h / 2.0 - 0.45, 0.45), v(w, 0.08, 0.7), 0x9C6A55);
    for i in 0..12 {
        m.cube(v(-w / 2.0 + 0.5 + i as f32 * (w - 1.0) / 11.0, y - h / 2.0 - 0.95, 0.0), v(0.34, 0.9, 0.05), 0x9C6A55);
    }
    for x in [-2.8, 2.8] {
        m.rod(v(x, y - h / 2.0 - 0.4, 0.7), v(x, y - h / 2.0, 1.2), 0.04, 4, DARK);
        m.glowing().cube(v(x, y - h / 2.0 + 0.05, 1.15), v(0.5, 0.14, 0.2), LAMP).surface(Surface::Lit);
    }
}

/// Warns of the bend: arrows to the left on a dark board, facing +z.
fn chevrons(m: &mut Shape) {
    for x in [-0.9, 0.9] {
        m.rod(v(x, -0.5, -0.06), v(x, 1.9, -0.06), 0.05, 5, CHROME);
    }
    signs::board(m, v(0.0, 1.35, 0.045), (2.6, 1.1), Corner::Round(0.2), (0.08, 0.07), PAINT, DARK);
    m.glowing();
    for i in 0..3 {
        let c = v(-0.72 + i as f32 * 0.74, 1.35, 0.06);
        let p = |x: f32, y: f32| c + v(x, y, 0.0);
        m.quad(p(-0.26, 0.0), p(0.06, 0.0), p(0.30, 0.34), p(-0.02, 0.34), ACCENT);
        m.quad(p(-0.02, -0.34), p(0.30, -0.34), p(0.06, 0.0), p(-0.26, 0.0), ACCENT);
    }
    m.surface(Surface::Lit);
}

/// A wire hanging between two places, with something on it every so often.
pub fn hang(m: &mut Shape, a: Vec3, b: Vec3, sag: f32, thick: f32, every: f32, mut each: impl FnMut(&mut Shape, Vec3, i32)) {
    let point = |t: f32| a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
    for i in 0..10 {
        m.rod(point(i as f32 / 10.0), point((i + 1) as f32 / 10.0), thick, 3, DARK);
    }
    if every > 0.0 {
        let n = (a.distance(b) / every) as i32;
        for i in 1..n {
            each(m, point(i as f32 / n as f32), i);
        }
    }
}

// ----------------------------------------------------------------- The stretch

fn road(plot: &mut Plot) {
    let edge = LANES as f32 * LANE_WIDTH / 2.0 + 0.15;
    let steps = ((TO - FROM) / 5.0) as i32;
    for i in 0..steps {
        let s = (FROM + i as f32 * 5.0, FROM + (i + 1) as f32 * 5.0);
        for lane in 0..LANES {
            let x = lane_x(lane);
            // Each lane was laid in its own long slabs, of slightly different ages.
            let color = any(&ASPHALT, rand((i + lane as i32 * 3) / 7, lane as i32));
            plot.strip((x - LANE_WIDTH / 2.0, x + LANE_WIDTH / 2.0), (0.0, 0.0), s, color);
            for side in [-0.85, 0.85] {
                plot.strip((x + side - 0.33, x + side + 0.33), (0.005, 0.005), s, WORN);
            }
        }
        for side in [-1.0, 1.0] {
            let (a, b) = (side * LANES as f32 * LANE_WIDTH / 2.0, side * (HALF_ROAD + 0.4));
            plot.strip((a.min(b), a.max(b)), (0.0, 0.0), s, 0x443A56);
            let (a, b) = (side * (edge + 0.2), side * HALF_ROAD);
            plot.strip((a.min(b), a.max(b)), (0.008, 0.008), s, if i % 2 == 0 { 0x8C7065 } else { 0x826660 });
        }
        for x in [-0.22, 0.22] {
            plot.strip((x - 0.08, x + 0.08), (0.014, 0.014), s, ACCENT);
        }
        for side in [-1.0, 1.0] {
            plot.strip((side * edge - 0.11, side * edge + 0.11), (0.014, 0.014), s, PAINT);
        }
    }
    for i in 0..(steps * 6) {
        // Pebbles and tufts of grass on the shoulders.
        let r = |k: i32| rand(i, k);
        let s = mix(FROM + 1.0, TO - 1.0, r(1));
        let side = if r(2) < 0.5 { -1.0 } else { 1.0 };
        let p = at(ROAD, side * mix(edge + 0.4, HALF_ROAD - 0.1, r(3)), 0.0, s);
        if r(4) < 0.8 {
            plot.at(s).sphere(p, v(0.10, 0.07, 0.08) * (0.5 + r(5)), (3, 5), |_, _| any(&[0xB59484, 0x7A5F5C, 0xC9A893], r(6)));
        } else {
            bush(plot.at(s), p, 0.16, i, GRASS[2]);
        }
    }
    let mut s = FROM;
    while s < TO {
        for line in (1..LANES).filter(|l| *l != LANES / 2) {
            let x = (line as f32 - LANES as f32 / 2.0) * LANE_WIDTH;
            plot.line((x - 0.09, x + 0.09), 0.014, (s + 4.0, s + 11.0), PAINT);
            // A reflector in each gap.
            let c = at(ROAD, x, 0.02, s + 17.0);
            let m = plot.at(s + 10.0);
            m.cube(c, v(0.2, 0.05, 0.2), CHROME);
            m.glowing().cube(c + facing(ROAD, s, 0.0) * v(0.0, 0.01, 0.1), v(0.14, 0.04, 0.03), LIT).surface(Surface::Lit);
        }
        s += 20.0;
    }
    // Old cracks, filled with tar.
    for i in 0..60 {
        let r = |k: i32| rand(i + 400, k);
        let (mut x, mut s) = (mix(-10.5, 10.5, r(1)), mix(FROM + 5.0, TO - 40.0, r(2)));
        for k in 0..(4 + (r(3) * 7.0) as i32) {
            let to = (x + (r(10 + k) - 0.5) * 1.5, s + 1.0 + r(30 + k) * 2.2);
            let (a, b) = (at(ROAD, x, 0.009, s), at(ROAD, to.0, 0.009, to.1));
            let wide = facing(ROAD, s, 0.0) * v(0.045, 0.0, 0.0);
            plot.at(s).quad(a - wide, a + wide, b + wide, b - wide, TAR);
            (x, s) = to;
        }
    }
    // Drains, patches where somebody dug, and words for people who read the road.
    for i in 0..10 {
        let s = FROM + 25.0 + i as f32 * 47.0;
        let m = plot.at(s);
        let c = at(ROAD, 10.6, 0.012, s);
        m.cube(c, v(0.7, 0.012, 0.7), 0x2C2440);
        for k in 0..4 {
            m.cube(c + v(-0.24 + k as f32 * 0.16, 0.012, 0.0), v(0.06, 0.012, 0.6), 0x6B6080);
        }
    }
    for (text, x, s) in [("SLOW", 5.5, 1255.0), ("SLOWER", 5.5, 1330.0), ("FORE!", 5.5, 1545.0)] {
        let mut words = Shape::new();
        letters_in(&mut words, Face::Road, text, 3.2, PAINT);
        let lie = Transform::from_translation(at(ROAD, x, 0.016, s))
            .with_rotation(facing(ROAD, s, 0.0) * Quat::from_rotation_x(-PI / 2.0))
            .with_scale(v(1.0, 3.2, 1.0));
        plot.at(s).add(&words, lie);
    }
}

fn land(plot: &mut Plot) {
    let columns = [
        13.4, 15.3, 15.45, 20.0, 26.1, 26.25, 33.0, 40.1, 40.25, 48.0, 56.0, 66.0, 78.0, 92.0, 108.0, 126.0, 146.0, 175.0, 230.0,
        310.0, 420.0,
    ];
    let steps = ((TO - FROM) / 5.0) as i32;
    for i in 0..steps {
        let (a, b) = (FROM + i as f32 * 5.0, FROM + (i + 1) as f32 * 5.0);
        for (k, x) in columns.windows(2).enumerate() {
            let p = |x: f32, s: f32| {
                let mut y = hill(x, s);
                if x < 24.0 && share(s) < 1.0 {
                    y = y.max(-0.05);
                }
                at(ROAD, x, y, s)
            };
            let color = match k {
                1 | 4 | 7 => any(&STONE, rand(i / 2, k as i32)),
                0 => GRASS[0],
                2 | 3 => EARTH,
                5 | 6 => 0xA6763F,
                8 | 9 => GRASS[1],
                _ => any(&GRASS, rand(i / 3, k as i32)),
            };
            plot.at((a + b) / 2.0).quad(p(x[0], a), p(x[1], a), p(x[1], b), p(x[0], b), color);
        }
    }
    // Stones standing out of the terrace walls, and a coping along the top.
    for (row, (x, wall)) in [(15.3, 2.6), (26.1, 2.8), (40.1, 3.2)].into_iter().enumerate() {
        let mut s = FROM + 6.0;
        while s < TO - 6.0 {
            let k = share(s);
            let base = hill(x, s);
            for j in 0..(5 - row as i32) {
                let r = |n: i32| rand((s * 3.0) as i32 + j * 91, n + row as i32 * 40);
                let mut stone = Shape::new();
                let size = v(0.16, 0.22 + 0.16 * r(1), 0.5 + 0.5 * r(2));
                stone.cube(Vec3::ZERO, size, any(&STONE, r(3)));
                let y = base + (0.2 + r(4) * (wall - 0.5)) * k;
                plot.put(&stone, x - 0.07 * r(6), y, s + r(5) * 2.0, 0.0);
            }
            let (top, next) = (hill(x + 0.2, s), hill(x + 0.2, s + 2.0));
            let q = |x: f32, y: f32, s: f32| at(ROAD, x, y, s);
            if k > 0.1 {
                let (o, i) = (x - 0.12, x + 0.42);
                let m = plot.at(s);
                m.quad(q(o, top + 0.16, s), q(i, top + 0.16, s), q(i, next + 0.16, s + 2.0), q(o, next + 0.16, s + 2.0), COPING);
                m.quad(q(o, top - 0.08, s + 0.0), q(o, top + 0.16, s), q(o, next + 0.16, s + 2.0), q(o, next - 0.08, s + 2.0), COPING);
            }
            s += 2.0;
        }
    }
    // What grows on the terraces: flowers over the first wall, then vines, then olives.
    for i in 0..230 {
        let r = |k: i32| rand(i + 900, k);
        let s = mix(FROM + 30.0, TO - 30.0, r(1));
        let color = any(&[0xF2A03C, PAINT, 0x9A6AA0], r(2));
        let hangs = r(3) > 0.45;
        let (x, y) = if hangs { (15.2, hill(15.6, s) - r(4) * 0.9) } else { (mix(15.9, 18.0, r(4)), hill(16.0, s) + 0.2) };
        flowers(plot.at(s), at(ROAD, x, y, s), 0.5 + r(5) * 0.45, i, color);
    }
    let mut s = FROM + 40.0;
    while s < TO - 45.0 {
        for (row, x) in [28.0, 30.4, 32.8, 35.2, 37.6].into_iter().enumerate() {
            let y = hill(x, s);
            let c = at(ROAD, x, y + 0.85, s);
            bush(plot.at(s), c, 0.72, (s * 2.0) as i32 + row as i32, if row % 2 == 0 { VINE } else { 0x6F8A42 });
            if (s as i32) % 4 == 0 {
                plot.at(s).rod(c - Vec3::Y * 1.2, c + Vec3::Y * 0.9, 0.05, 4, TRUNK);
            }
        }
        s += 1.45;
    }
    for i in 0..26 {
        let r = |k: i32| rand(i + 77, k);
        let s = FROM + 38.0 + i as f32 * 16.2 + r(1) * 6.0;
        let mut tree = Shape::new();
        olive(&mut tree, 1.0 + r(2) * 0.5, i);
        let x = mix(43.0, 53.0, r(3));
        plot.put(&tree, x, hill(x, s), s, r(4) * TAU);
    }
    // Pines and cypresses along the road and up the hill.
    for i in 0..64 {
        let r = |k: i32| rand(i + 300, k);
        let s = mix(FROM + 12.0, TO - 8.0, r(1));
        let by_road = i < 16;
        let x = if by_road { mix(19.0, 24.5, r(2)) } else { 62.0 + r(2) * 130.0 };
        let village = (1375.0..1585.0).contains(&s) && x > 56.0 && x < 150.0;
        let mut tree = Shape::new();
        if r(3) < 0.5 && !(by_road && i % 2 == 0) {
            cypress(&mut tree, 0.8 + r(4) * 0.5, i);
        } else {
            umbrella_pine(&mut tree, if village { 0.7 } else { 0.9 + r(4) * 0.5 }, i);
        }
        plot.put(&tree, x, hill(x, s) - 0.1, s, r(5) * TAU);
    }
}

fn village(plot: &mut Plot) {
    let mut n = 0;
    for (row, x) in [61.0, 76.0, 91.0, 107.0, 124.0, 142.0].into_iter().enumerate() {
        let mut s = 1384.0 + row as f32 * 7.0;
        while s < 1580.0 - row as f32 * 5.0 {
            n += 1;
            let r = |k: i32| rand(n + 2000, k);
            let (w, d) = (6.0 + r(1) * 4.0, 6.5 + r(2) * 2.5);
            // The square in front of the church stays open.
            let square = (row == 1 || row == 2) && (1474.0..1508.0).contains(&s);
            if !square && r(3) > 0.08 {
                let mut it = Shape::new();
                house(&mut it, (w, d, 1 + (r(4) * 2.6) as usize), n);
                let x = x + (r(5) - 0.5) * 4.0;
                plot.put(&it, x, hill(x, s) + 0.3, s, -0.62 - (r(6) - 0.5) * 0.5);
            }
            s += w + 3.0 + r(7) * 5.0;
        }
    }
    let mut it = Shape::new();
    church(&mut it);
    plot.put(&it, 88.0, hill(82.0, 1492.0) + 1.0, 1492.0, -0.75);
    // Steps from the road up to the church.
    let mut x = 13.6;
    let mut y: f32 = 0.0;
    while x < 74.0 {
        let next = hill(x + 1.6, 1478.0) + 0.25;
        while y < next {
            y += 0.4;
            let m = plot.at(1478.0);
            let c = at(ROAD, x, y - 0.6, 1478.0);
            let mut step = Shape::new();
            // Every other step is a little narrower: their sides would lie in the same plane.
            let (wide, color) = if (y * 2.5).round() as i32 % 2 == 0 { (3.4, COPING) } else { (3.36, STONE[2]) };
            step.cube(Vec3::ZERO, v(1.4, 1.6, wide), color);
            m.add(&step, Transform::from_translation(c - Vec3::Y * 0.2).with_rotation(facing(ROAD, 1478.0, 0.0)));
            x += 0.42;
        }
        x += 1.0;
        let c = at(ROAD, x, y - 0.79, 1478.0);
        let mut step = Shape::new();
        step.cube(Vec3::ZERO, v(2.2, 1.6, 3.4), COPING);
        plot.at(1478.0).add(&step, Transform::from_translation(c).with_rotation(facing(ROAD, 1478.0, 0.0)));
    }
}

fn water_side(plot: &mut Plot) {
    let steps = ((TO - FROM) / 5.0) as i32;
    for i in 0..steps {
        let (a, b) = (FROM + i as f32 * 5.0, FROM + (i + 1) as f32 * 5.0);
        let p = |x: f32, y: f32, s: f32| at(ROAD, x, y, s);
        // Beach at both ends, a paved quay in the first half and rocks in the second.
        let shape = |s: f32| -> [(f32, f32); 6] {
            let (q, k) = (quay(s), share(s));
            let rocky = k * (1.0 - q);
            let edge = mix(-19.0, QUAY_EDGE, q);
            [
                (-13.4, 0.0),
                (-13.6, mix(-0.05, 0.12, q)),
                (edge, mix(-0.05, 0.12, q) + rocky * 0.9),
                (mix(-34.0, QUAY_EDGE - 0.1, q) + rocky * 5.0, mix(-3.2, -5.0, q)),
                (-40.0, -3.7 - q * 1.6),
                (-52.0, -5.0),
            ]
        };
        let (from, to) = (shape(a), shape(b));
        let paved = quay((a + b) / 2.0) > 0.5;
        let rocky = share((a + b) / 2.0) > 0.5 && !paved;
        for k in 0..5 {
            let color = match k {
                0 => COPING,
                1 if paved => continue,
                1 => GRASS[0],
                2 if paved => STONE[(i % 3) as usize],
                2 if rocky => ROCK[(i % 3) as usize],
                _ => 0xEDB878,
            };
            let q = [p(from[k + 1].0, from[k + 1].1, a), p(from[k].0, from[k].1, a), p(to[k].0, to[k].1, b), p(to[k + 1].0, to[k + 1].1, b)];
            plot.at((a + b) / 2.0).quad(q[0], q[1], q[2], q[3], color);
        }
        if paved {
            // Big slabs in two tones.
            for t in 0..6 {
                let x = |t: i32| mix(QUAY_EDGE, -13.6, t as f32 / 6.0);
                for h in 0..2 {
                    let s = |h: i32| a + h as f32 * 2.5;
                    let color = if (t + h + i) % 2 == 0 { 0xEBCFAE } else { 0xDDBD9C };
                    plot.strip((x(t), x(t + 1)), (0.12, 0.12), (s(h), s(h + 1)), color);
                }
            }
            plot.strip((QUAY_EDGE - 0.1, QUAY_EDGE + 0.6), (0.18, 0.18), (a, b), COPING);
        }
    }
    // The balustrade between road and sea: low enough to see the water over it.
    let x = -(HALF_ROAD + 0.25);
    let mut post = Shape::new();
    post.lathe(v(0.0, 0.18, 0.0), &[(0.07, 0.0), (0.05, 0.08), (0.10, 0.2), (0.04, 0.4), (0.07, 0.46)], 6, |_| PAINT);
    let mut s = FROM;
    while s < TO {
        plot.put(&post, x, 0.0, s + 0.35, 0.0);
        s += 0.7;
    }
    let mut rail = Shape::new();
    rail.cube(v(0.0, 0.09, -2.5), v(0.40, 0.2, 5.02), STONE[2]);
    rail.cube(v(0.0, 0.71, -2.5), v(0.36, 0.14, 5.02), COPING);
    let mut pillar = Shape::new();
    pillar.cube(v(0.0, 0.42, 0.0), v(0.52, 0.84, 0.52), COPING);
    pillar.lathe(v(0.0, 0.84, 0.0), &[(0.14, 0.0), (0.2, 0.14), (0.16, 0.3), (0.0, 0.36)], 9, |_| PAINT);
    // On the land side, a plain wall with a coping, and arrows for the bend.
    let mut wall = Shape::new();
    wall.cube(v(0.0, 0.34, -2.5), v(0.44, 0.7, 5.02), STONE[0]);
    wall.cube(v(0.0, 0.74, -2.5), v(0.56, 0.12, 5.02), COPING);
    for i in 0..9 {
        let r = |k: i32| rand(i, k + 60);
        wall.cube(v(-0.22 - i as f32 * 0.003, 0.15 + r(1) * 0.4, -r(2) * 4.4 - 0.3), v(0.05, 0.16, 0.42), any(&STONE, r(3)));
    }
    for i in 0..steps {
        let s = FROM + i as f32 * 5.0;
        plot.put(&rail, x, 0.0, s, 0.0);
        plot.put(&pillar, x, 0.0, s, 0.0);
        if !(1475.0..1480.0).contains(&s) {
            plot.put(&wall, -x, 0.0, s, 0.0);
        }
    }
    let mut arrows = Shape::new();
    chevrons(&mut arrows);
    for i in 0..19 {
        let s = 1222.0 + i as f32 * 22.0;
        plot.put(&arrows, 14.2, 0.0, s, 0.1);
    }

    // The promenade: palms, lamps with bulbs and flags between them, cafe tables.
    let mut lamp = Shape::new();
    lamp_post(&mut lamp);
    let flags = [ACCENT, PAINT, TEAL, 0xE0733C, 0x8C5F86];
    for i in 0..15 {
        let s = 1228.0 + i as f32 * 15.6;
        plot.put(&lamp, -15.2, 0.12, s, PI / 2.0);
        if i < 14 {
            let (a, b) = (at(ROAD, -15.2, 4.0, s), at(ROAD, -15.2, 4.0, s + 15.6));
            hang(plot.at(s + 7.0), a, b, 0.55, 0.012, 0.75, |m, p, k| {
                if k % 2 == 0 {
                    m.glowing().sphere(p - Vec3::Y * 0.08, Vec3::splat(0.075), (4, 6), |_, _| 0xFFE9B8).surface(Surface::Lit);
                } else {
                    let side = (b - a).normalize() * 0.2;
                    let color = flags[(k / 2) as usize % flags.len()];
                    let tip = p - Vec3::Y * 0.5;
                    m.tri(p - side, tip, p + side, color).tri(p + side, tip, p - side, color);
                }
            });
        }
        let mut tree = Shape::new();
        palm(&mut tree, 0.85 + rand(i, 1) * 0.3, i);
        plot.put(&tree, -18.6, 0.1, s + 7.8, rand(i, 2) * TAU);
        if i % 3 == 1 {
            for k in 0..2 {
                let mut it = Shape::new();
                table(&mut it, flags[(i + k) as usize % flags.len()]);
                plot.put(&it, -21.0 - k as f32 * 0.8, 0.12, s + 2.0 + k as f32 * 3.4, rand(i, k));
            }
        }
        // Bollards and crates along the edge.
        let mut it = Shape::new();
        it.lathe(Vec3::ZERO, &[(0.22, 0.0), (0.16, 0.12), (0.15, 0.5), (0.25, 0.6), (0.2, 0.74), (0.0, 0.78)], 9, |_| 0x2F4A4A);
        if i % 4 == 2 {
            for k in 0..5 {
                let r = |n: i32| rand(i * 9 + k, n);
                it.cube(v(1.2 + r(1) * 1.6, 0.3 + if k > 2 { 0.55 } else { 0.0 }, r(2) * 2.6), v(0.8, 0.55, 0.6), any(&[0xC98B5A, TEAL, 0xE0733C], r(3)));
            }
        }
        plot.put(&it, QUAY_EDGE + 0.8, 0.15, s, 0.0);
    }
    // A jetty.
    for (s, long) in [(1290.0, 24.0), (1405.0, 17.0)] {
        let mut it = Shape::new();
        let planks = (long / 0.45) as i32;
        for i in 0..planks {
            it.cube(v(-(i as f32) * 0.45, 0.0, 0.0), v(0.40, 0.12, 2.6), any(&[0xB9775A, 0xA66A50, 0xC98B5A], rand(i, 4)));
        }
        for i in 0..=(long / 4.0) as i32 {
            for z in [-1.25, 1.25] {
                it.rod(v(-(i as f32) * 4.0, -5.0, z), v(-(i as f32) * 4.0, 0.9, z), 0.13, 6, TRUNK);
            }
        }
        plot.put(&it, QUAY_EDGE, -0.5, s, 0.0);
    }

    // Rocks and wind-bent pines where the quay ends.
    for i in 0..95 {
        let r = |k: i32| rand(i + 600, k);
        let s = mix(1458.0, TO - 10.0, r(1));
        let x = mix(-19.0, -38.0, r(2).powf(0.8));
        let y = mix(0.4, -3.9, ((-19.0 - x) / 14.0).clamp(0.0, 1.0));
        rock(plot.at(s), at(ROAD, x, y, s), v(1.7, 1.2, 1.5) * (0.5 + 1.2 * r(3)), i);
    }
    for i in 0..9 {
        let s = 1470.0 + i as f32 * 24.0 + rand(i, 31) * 9.0;
        // Leaves the view through the arch open.
        if (1570.0..1610.0).contains(&s) {
            continue;
        }
        let mut tree = Shape::new();
        umbrella_pine(&mut tree, 0.95 + rand(i, 32) * 0.35, i + 50);
        plot.put(&tree, -17.0 - rand(i, 33) * 1.6, 0.3, s, rand(i, 34) * TAU);
    }
    for i in 0..34 {
        let s = mix(1460.0, TO - 14.0, rand(i, 41));
        let mut it = Shape::new();
        agave(&mut it, 0.8 + rand(i, 42) * 0.7, i);
        plot.put(&it, mix(-14.4, -18.4, rand(i, 43)), 0.3, s, 0.0);
    }
}

/// The golf gallery on the quay, guests of the café, and the families at both ends of the road.
pub fn crowd() -> Vec<Vec<Seat>> {
    let gallery = |k: i32| {
        (0..6)
            .map(|i| {
                let n = i * 4 + k;
                let s = [1262.0, 1318.0, 1391.0, 1436.0][k as usize] + (i / 2) as f32 * 1.25 + (i % 2) as f32 * 0.5;
                // They look at the road, and a little towards whoever is coming.
                let place = beside(ROAD, -14.5 - (i % 2) as f32 * 0.95 - rand(n, 8) * 0.3, 0.12, s, 0.5 * rand(n, 9));
                let way = [Way::Wave, Way::Any, Way::Film, Way::Wave, Way::Any][(i + k) as usize % 5];
                let holds = [Holds::Nothing, Holds::Nothing, Holds::Cup][(n % 3) as usize];
                Seat::new(Character::random(n as u32 * 37 + 5), place, way).with(holds)
            })
            .collect()
    };
    let mut all = crate::country::crowd(ROAD, 29);
    all.extend((0..4).map(gallery));
    all.push(crate::riviera::bathers());
    all
}

fn signs(plot: &mut Plot) {
    let mut it = Shape::new();
    for x in [-1.9, 1.9] {
        it.rod(v(x, -0.5, 0.0), v(x, 3.1, 0.0), 0.07, 6, CHROME);
    }
    // Tiles, as on every other wall in town.
    const BLUE: Rgb = 0x2F5E9E;
    let c = v(0.0, 2.3, 0.1);
    signs::board(&mut it, c, (6.2, 2.3), Corner::Notch(0.32), (0.12, 0.1), BLUE, PAINT);
    signs::rim(&mut it, c + Vec3::Z * 0.015, (6.2, 2.3), Corner::Notch(0.32), 0.17, 0.05, BLUE);
    signs::shaded(&mut it, Face::Script, "Porto Bogey", c + v(0.0, 0.24, 0.02), 1.5, 5.0, (BLUE, 0xB9CBE0));
    signs::write(&mut it, Face::Deco, "ONE OVER PAR SINCE 1452", c + v(0.0, -0.72, 0.02), 0.42, 4.0, 0xB65A3C);
    for side in [-1.0, 1.0] {
        signs::icon(&mut it, Icon::Sun, c + v(side * 2.58, -0.7, 0.02), 0.5, (ACCENT, PAINT));
    }
    // Clear of the wall and the first arrow, on the ground behind them.
    plot.put(&it, 19.2, hill(19.2, FROM + 12.0) + 0.35, FROM + 12.0, -0.2);

    let ads = [
        (1300.0, Ad { icon: Icon::Car, face: Face::Slab, big: "HIT A BUS?", mid: "Call Gus.", small: "GUS & SONS: DENTS AND REGRETS", colors: [0x2F6F78, ACCENT, PAINT, 0xE0733C] }, 1),
        (1425.0, Ad { icon: Icon::Star, face: Face::Fat, big: "New Bumpers", mid: "BY FRIDAY", small: "PLEASE NOTE: IT IS ALREADY FRIDAY", colors: [0xD96A3B, 0xE68350, PAINT, ACCENT] }, 2),
    ];
    for (s, ad, way) in ads {
        let mut it = Shape::new();
        billboard(&mut it, &ad, way);
        plot.put(&it, 21.5, hill(21.5, s), s, -0.42);
    }

    // Wires on tall poles, all along the second terrace.
    let mut last: Option<Vec3> = None;
    for i in 0..11 {
        let s = FROM + 36.0 + i as f32 * 41.0;
        if (1570.0..1612.0).contains(&s) {
            last = None;
            continue;
        }
        let base = at(ROAD, 25.2, hill(25.2, s), s);
        let across = facing(ROAD, s, 0.0) * Vec3::X;
        let m = plot.at(s);
        m.rod(base - Vec3::Y, base + Vec3::Y * 9.4, 0.15, 7, TRUNK);
        for y in [8.0, 8.9] {
            m.rod(base + Vec3::Y * y - across * 1.3, base + Vec3::Y * y + across * 1.3, 0.07, 5, TRUNK);
            for x in [-1.2, 1.2] {
                m.cube(base + Vec3::Y * (y + 0.16) + across * x, Vec3::splat(0.17), PAINT);
            }
        }
        if let Some(from) = last {
            for (y, x) in [(8.2, -1.2), (8.2, 1.2), (9.1, -1.2), (9.1, 1.2)] {
                let up = Vec3::Y * y + across * x;
                hang(m, from + up, base + up, 1.1, 0.025, 0.0, |_, _, _| {});
            }
        }
        last = Some(base);
    }
}

/// The town is in sight from 400 m before it, all of it at once, and most of its 700,000
/// faces are leaves and petals. So from afar there are less of them, always by so little that
/// nothing moves by more than about a pixel.
pub const AFAR: [(f32, Less); 3] = [(110.0, Less::Merged(0.08)), (220.0, Less::Merged(0.16)), (450.0, Less::Merged(0.32))];

/// All of the stretch that stands still, in pieces of 50 m so what is out of sight can
/// be skipped. In world space.
pub fn build() -> Vec<Piece> {
    let mut plot = Plot { pieces: vec![Shape::new(); ((TO - FROM) / PIECE) as usize] };
    road(&mut plot);
    land(&mut plot);
    village(&mut plot);
    water_side(&mut plot);
    signs(&mut plot);
    let mut it = Shape::new();
    aqueduct(&mut it, |x| if x > 13.0 { hill(x, 1590.0) } else { -1.0 });
    plot.put(&it, 0.0, 0.0, 1590.0, 0.0);
    let mut it = Shape::new();
    lighthouse(&mut it);
    plot.put_scaled(&it, -78.0, 0.0, 1860.0, 0.4, 1.25);
    let mut pieces = Vec::new();
    for (i, shape) in plot.pieces.into_iter().enumerate() {
        // How far away a piece is goes by its middle, so the road, the village on the hill and
        // the land behind it each have their own.
        let middle = at(ROAD, 0.0, 0.0, FROM + (i as f32 + 0.5) * PIECE);
        let (road, rest) = shape.split(|p| p.distance(middle) < 50.0);
        let (hill, land) = rest.split(|p| p.distance(middle) < 170.0);
        pieces.extend([road, hill].map(|shape| Piece { afar: &AFAR, ..shape.into() }));
        pieces.push(land.into());
    }
    pieces.retain(|piece| !piece.shape.is_empty());
    pieces.extend(crate::coast::build(ROAD));
    pieces.extend(crate::cliffs::build().into_iter().map(|shape| Piece { afar: &AFAR, ..shape.into() }));
    pieces
}

// --------------------------------------------------------------- What moves here

/// Things that never stop moving, like boats on the swell.
#[derive(Component)]
pub enum Drift {
    Bob { home: Transform, phase: f32 },
    Glide { middle: Vec3, wide: f32, phase: f32 },
    /// Around its own z axis, radians per second.
    Turn { home: Transform, speed: f32 },
    /// From one place to the other and back again, `RIDE` seconds each way. Two whose `phase` is 1 apart meet halfway.
    Ride { a: Vec3, b: Vec3, phase: f32 },
}

const RIDE: f32 = 40.0;

pub fn gull() -> Shape {
    let mut gull = Shape::new();
    gull.glowing();
    for side in [-1.0, 1.0] {
        let (a, b, c) = (v(0.0, 0.0, -0.12), v(side * 0.55, 0.24, -0.02), v(side * 1.25, 0.05, 0.25));
        let back = Vec3::Z * 0.26;
        for q in [[a, b, b + back, a + back], [b, c, c + back * 0.3, b + back]] {
            gull.quad(q[0], q[1], q[2], q[3], PAINT).quad(q[3], q[2], q[1], q[0], 0xD8C4BE);
        }
    }
    gull.block((-0.09, 0.09), (0.08, -0.4, 0.45), (0.03, -0.3, 0.4), PAINT);
    gull
}

/// Boats and gulls. Everything here belongs to the course, so mark it with `tag`.
pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    crate::coast::sails(ROAD, commands, meshes, ink, tag.clone());
    crate::riviera::liven(commands, meshes, ink, tag.clone());
    let paints = [TEAL, 0xE0733C, 0x5C8FB8, ACCENT, 0x8C5F86];
    let hulls: Vec<Handle<Mesh>> = paints
        .iter()
        .enumerate()
        .map(|(i, &paint)| {
            let mut m = Shape::new();
            boat(&mut m, paint, i as i32);
            meshes.add(m.build())
        })
        .collect();
    for i in 0..15 {
        let s = 1236.0 + i as f32 * 14.4 + rand(i, 51) * 4.0;
        if (1284.0..1296.0).contains(&s) || (1400.0..1410.0).contains(&s) {
            continue;
        }
        let x = QUAY_EDGE - 3.2 - f32::from(i % 4 == 3) * 9.0;
        let home = Transform::from_translation(at(ROAD, x, -3.0, s))
            .with_rotation(facing(ROAD, s, (rand(i, 52) - 0.5) * 0.3))
            .with_scale(Vec3::splat(1.15));
        commands.spawn((
            tag.clone(),
            Mesh3d(hulls[i as usize % hulls.len()].clone()),
            MeshMaterial3d(ink.clone()),
            home,
            Drift::Bob { home, phase: i as f32 * 1.3 },
        ));
    }
    for (i, (x, s, turn)) in [(-120.0, 1430.0, 0.6), (-210.0, 1610.0, -0.9), (-150.0, 1760.0, 1.9), (-330.0, 1540.0, 0.2)].into_iter().enumerate() {
        let mut m = Shape::new();
        sailboat(&mut m, paints[(i + 1) % paints.len()]);
        let home = Transform::from_translation(at(ROAD, x, -3.1, s)).with_rotation(facing(ROAD, s, turn)).with_scale(Vec3::splat(1.6));
        commands.spawn((tag.clone(), Mesh3d(meshes.add(m.build())), MeshMaterial3d(ink.clone()), home, Drift::Bob { home, phase: i as f32 }));
    }
    let gull = meshes.add(gull().build());
    for i in 0..12 {
        let s = 1270.0 + rand(i, 61) * 330.0;
        let middle = at(ROAD, -34.0 - rand(i, 62) * 30.0, 9.0 + rand(i, 63) * 12.0, s);
        commands.spawn((
            tag.clone(),
            Mesh3d(gull.clone()),
            MeshMaterial3d(ink.clone()),
            Transform::default(),
            Drift::Glide { middle, wide: 9.0 + rand(i, 64) * 14.0, phase: i as f32 * 2.1 },
        ));
    }
}

pub fn drift(time: Res<Time>, game: Res<Game>, mut things: Query<(&Drift, &mut Transform)>) {
    if game.paused {
        return;
    }
    let now = time.elapsed_secs();
    for (drift, mut t) in &mut things {
        match drift {
            Drift::Bob { home, phase } => {
                let (a, b) = ((now * 0.9 + phase).sin(), (now * 0.7 + phase * 2.0).sin());
                t.translation = home.translation + Vec3::Y * a * 0.12;
                t.rotation = home.rotation * Quat::from_rotation_z(b * 0.05) * Quat::from_rotation_x(a * 0.025);
            }
            Drift::Glide { middle, wide, phase } => {
                let a = now * 5.0 / wide + phase;
                t.translation = middle + v(a.cos() * wide, (now * 0.6 + phase).sin() * 1.2, -a.sin() * wide);
                t.rotation = Quat::from_rotation_y(a) * Quat::from_rotation_z(0.35 + (now * 2.0 + phase).sin().max(0.4) * 0.3);
                t.scale = Vec3::splat(1.5);
            }
            Drift::Turn { home, speed } => t.rotation = home.rotation * Quat::from_rotation_z(now * speed),
            Drift::Ride { a, b, phase } => {
                let way = (now / RIDE + phase).rem_euclid(2.0);
                t.translation = a.lerp(*b, smooth(0.04, 0.96, if way > 1.0 { 2.0 - way } else { way }));
            }
        }
    }
}
