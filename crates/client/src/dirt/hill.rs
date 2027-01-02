//! Bunker Hill: a motocross track of red clay over the hill of a golf course, late on a summer afternoon. Its one star is
//! the pin on top of that hill, as high as a house, and the deep sand is the bunker below it. The rules are in
//! `sim/src/motocross.rs`.
//!
//! The track is laid along its floor, and its sides fall off to the land around it. That is a mesh of its own, which lies
//! lower under the track, so the two only meet beside it.

use std::sync::LazyLock;

use bevy::prelude::*;
use sim::{LANE_WIDTH, Mode, Road, motocross::{BENDS, HALF, LAP, SANDY, packed}};

use super::{THICK, barrier};
use crate::{
    art::{Ink, Palette, Rgb, Shape, Surface, build_all, scatter, tone},
    courses::{CourseLook, Piece},
    crowd::{Rows, Seat, Way},
    people::folk::COUNTRY,
    scene,
    track::{at, facing},
};

const ROAD: Road = Road::BunkerHill;
const PACKED: [Rgb; 2] = [0xA9583A, 0xAF5E3E];
const LOOSE: [Rgb; 2] = [0xC57A50, 0xCB8157];
const SAND: [Rgb; 2] = [0xEBD6A4, 0xEFDCAE];
/// What flies off the clay and the sand: see `dirt::flies`.
pub const FLIES: [(Rgb, Rgb); 2] = [(0xE0AC88, 0x8F4A31), (0xF6EACB, 0xD8BC84)];
/// Mown in stripes around the track, and left to grow further out.
const MOWN: [Rgb; 2] = [0x86AE50, 0x95BA5B];
const ROUGH: [Rgb; 2] = [0x6F9A4A, 0x76A04E];
/// The boards along the track: cream, and the green of old golf clubs.
const WALL: [Rgb; 2] = [0xF3E7CB, 0x2F5F49];
const TIMBER: Rgb = 0x8C5B3C;
const FLAG: Rgb = 0xF6C62F;
/// Where the pin stands.
const PIN: (f32, f32) = (30.0, 716.0);
/// Meters of the track in one step of its shape, and in one piece.
const STEP: f32 = 1.0;
const PIECE: f32 = 100.0;
/// The edges are low. Boards and posts stand outside of them.
const EDGE: f32 = 0.35;
/// From the middle of the track to where its side has reached the land, and to where it has gone into it.
const SIDE: f32 = 11.7;
const GONE: f32 = 18.5;

/// The land without the jumps: where along the track, and how high. Straight from each to the next.
const LIES: &[(f32, f32)] = &[
    (0.0, 0.0), (497.0, 0.0), (571.0, 1.9), (606.0, 4.5), (614.0, 5.6), (622.0, 8.4), (636.0, 9.6), (686.0, 12.9), (735.0, 13.8),
    (772.0, 13.8), (786.0, 12.0), (814.0, 4.9), (838.0, 2.8), (907.0, 1.5), (970.0, 0.9), (1050.0, 0.9), (1064.0, 1.6),
    (1124.0, 5.4), (1152.0, 6.8), (1254.0, 7.2), (1296.0, 2.2), (1330.0, 0.0),
];
/// Far from the track there is only a field, this low. The land goes down to it from so far outside of all of the track.
const LOW: f32 = -2.0;
const AROUND: f32 = 130.0;
/// Meters between two corners of the land.
const CELL: f32 = 4.0;

/// The middle of the track every few meters: where it is, and how high the land is there.
static MIDDLE: LazyLock<Vec<(Vec2, f32)>> = LazyLock::new(|| {
    const EVERY: f32 = 5.0;
    (0..(LAP / EVERY) as usize).map(|i| i as f32 * EVERY).map(|s| {
        let k = LIES.iter().rposition(|l| l.0 <= s).unwrap_or(0);
        let (a, b) = (LIES[k], LIES.get(k + 1).copied().unwrap_or((LAP, 0.0)));
        (at(ROAD, 0.0, 0.0, s).xz(), a.1 + (b.1 - a.1) * (s - a.0) / (b.0 - a.0))
    }).collect()
});

/// From one corner of the land to the other.
fn bounds() -> (Vec2, Vec2) {
    let (low, high) = MIDDLE.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), m| (low.min(m.0), high.max(m.0)));
    (low - AROUND, high + AROUND)
}

/// How high the land is at a place, and how far that is from the middle of the track.
fn land(p: Vec2) -> (f32, f32) {
    let (mut sum, mut all, mut near) = (0.0, 0.0, f32::MAX);
    for (m, high) in MIDDLE.iter() {
        let far = m.distance_squared(p);
        near = near.min(far);
        let counts = (far + 4.0).powi(-2);
        (sum, all) = (sum + high * counts, all + counts);
    }
    let near = near.sqrt();
    let out = ((near - 30.0) / (AROUND - 45.0)).clamp(0.0, 1.0);
    let out = out * out * (3.0 - 2.0 * out);
    (sum / all * (1.0 - out) + (LOW - 0.1) * out, near)
}

/// How high the side of the track is there, or the land behind it.
fn beside(x: f32, s: f32) -> f32 {
    let (edge, low) = (ROAD.floor(HALF.copysign(x), s), land(at(ROAD, SIDE.copysign(x), 0.0, s).xz()).0);
    edge + (low - edge) * ((x.abs() - HALF - THICK) / (SIDE - HALF - THICK)).clamp(0.0, 1.0)
}

/// The track, its edges and both sides from there on.
fn track(from: f32) -> Shape {
    let mut m = Shape::new();
    let floor = |x: f32, s: f32| at(ROAD, x, ROAD.floor(x, s), s);
    for i in 0..(PIECE / STEP) as usize {
        let (a, b) = (from + i as f32 * STEP, from + (i + 1) as f32 * STEP);
        // Finer where a bank is.
        let across = |s: f32| {
            let ((left, right), edge) = (packed(s), HALF + 0.2);
            let (left, right) = (left.max(0.1 - edge), right.min(edge - 0.1));
            let on = |share: f32| left + (right - left) * share;
            [-edge, left, on(0.25), on(0.5), on(0.75), right, edge]
        };
        let (xs_a, xs_b) = (across(a), across(b));
        let tone = (a / 2.0) as usize % 2;
        let sandy = a >= SANDY.0 && b <= SANDY.1;
        for k in 0..6 {
            let color = if sandy { SAND[tone] } else if (1..5).contains(&k) { PACKED[tone] } else { LOOSE[tone] };
            m.quad(floor(xs_a[k], a), floor(xs_a[k + 1], a), floor(xs_b[k + 1], b), floor(xs_b[k], b), color);
        }
        let color = WALL[(a / 4.0) as usize % 2];
        for side in [-1.0, 1.0] {
            barrier(&mut m, ROAD, side, EDGE, [a, b].map(|s| (s, HALF, ROAD.floor(side * HALF, s), THICK)), color);
            // Behind the edge down to just above the land, and on into it.
            let down = |s: f32| {
                let on = |x: f32, under: f32| {
                    let p = at(ROAD, side * x, 0.0, s);
                    Vec3::new(p.x, land(p.xz()).0 - under, p.z)
                };
                let (top, foot) = (at(ROAD, side * (HALF + THICK), ROAD.floor(side * HALF, s) + 0.02, s), on(SIDE, -0.12));
                // Some clay lies over the edge, and from there on it is grass.
                let spills = 0.16 + 0.10 * scatter((s * 0.5) as i32, 3 + side as i32);
                [top, top.lerp(foot, spills), foot, on(GONE, 0.6)]
            };
            let (from, to) = (down(a), down(b));
            for k in 0..3 {
                let q = [from[k], from[k + 1], to[k + 1], to[k]];
                let color = if k > 0 { MOWN[0] } else if sandy { SAND[tone] } else { LOOSE[tone] };
                if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], color) } else { m.quad(q[1], q[0], q[3], q[2], color) };
            }
        }
    }
    m
}

/// The land in strips, for which its heights are only worked out once.
fn ground() -> Shape {
    let mut m = Shape::new();
    let (low, high) = bounds();
    let (wide, long) = (((high.x - low.x) / CELL).ceil() as usize, ((high.y - low.y) / CELL).ceil() as usize);
    let corner = |i: usize, k: usize| {
        let p = low + Vec2::new(i as f32, k as f32) * CELL;
        let (high, near) = land(p);
        // Out of the way of the track. No cell that is lower on one side gets out from under its sides, or they would end in teeth.
        Vec3::new(p.x, if near < SIDE - 1.42 * CELL { high - 2.5 } else { high }, p.y)
    };
    let all: Vec<Vec3> = (0..=long).flat_map(|k| (0..=wide).map(move |i| (i, k))).map(|(i, k)| corner(i, k)).collect();
    for k in 0..long {
        for i in 0..wide {
            let on = |i: usize, k: usize| all[k * (wide + 1) + i];
            let q = [on(i, k), on(i, k + 1), on(i + 1, k + 1), on(i + 1, k)];
            let middle = (q[0] + q[2]) / 2.0;
            let near = MIDDLE.iter().map(|m| m.0.distance_squared(middle.xz())).fold(f32::MAX, f32::min).sqrt();
            let color = if near < 34.0 { MOWN[(near / 7.0) as usize % 2] } else { ROUGH[(scatter(i as i32 / 2, k as i32 / 2) > 0.5) as usize] };
            m.quad(q[0], q[1], q[2], q[3], color);
        }
    }
    let (from, to) = (low - 2600.0, high + 2600.0);
    m.floor((from.x, to.x), (from.y, to.y), LOW, ROUGH[0]);
    m.as_ground();
    m
}

/// A board with arrows on two posts, and what it is made of.
pub(super) fn arrows(right: bool, back: Rgb, posts: Rgb) -> Shape {
    let mut m = Shape::new();
    for x in [-0.8, 0.8] {
        m.rod(Vec3::new(x, -0.8, -0.1), Vec3::new(x, 1.9, -0.1), 0.07, 6, posts);
    }
    m.cube(Vec3::new(0.0, 1.6, -0.1), Vec3::new(2.3, 1.2, 0.1), back);
    crate::signs::bend(&mut m, Vec3::Y * 1.6, (2.4, 1.3), right);
    m
}

/// Boards with arrows on the outside of each bend, and a pair of posts where a jump goes up that one may want to fly.
fn signs() -> Shape {
    let mut m = Shape::new();
    let mut stands = |shape: &Shape, x: f32, s: f32, turned: f32| {
        let p = at(ROAD, x, 0.0, s);
        m.add(shape, Transform::from_xyz(p.x, beside(x, s), p.z).with_rotation(facing(ROAD, s, turned)));
    };
    let [left, right] = [false, true].map(|right| arrows(right, WALL[1], TIMBER));
    for (start, end, radius) in BENDS {
        let out = -radius.signum();
        for share in [0.3, 0.7] {
            let s = start + (end - start) * share;
            stands(if radius < 0.0 { &left } else { &right }, out * (HALF + 4.0), s, -0.5 * out);
        }
    }
    let mut post = Shape::new();
    post.rod(Vec3::NEG_Y, Vec3::Y * 2.2, 0.09, 8, WALL[0]).rod(Vec3::Y * 2.2, Vec3::Y * 3.0, 0.12, 8, FLAG);
    for lip in [347.0, 503.5, 621.0, 772.0, 1073.0, 1254.0] {
        for side in [-1.0, 1.0] {
            stands(&post, side * (HALF + 1.6), lip, 0.0);
        }
    }
    m
}

/// On top of the hill, with its cup. It can be seen from nearly everywhere.
fn pin() -> Shape {
    let mut m = Shape::new();
    let p = at(ROAD, PIN.0, 0.0, PIN.1);
    let foot = Vec3::new(p.x, land(p.xz()).0, p.z);
    const HIGH: f32 = 30.0;
    m.column(foot - Vec3::Y * 2.0, 2.6, (2.6, 2.25), 24, WALL[0]);
    for i in 0..6 {
        let (from, to) = (i as f32 / 6.0 * HIGH, (i + 1) as f32 / 6.0 * HIGH);
        m.rod(foot + Vec3::Y * from, foot + Vec3::Y * to, 0.42, 12, if i % 2 == 0 { WALL[0] } else { WALL[1] });
    }
    m.sphere(foot + Vec3::Y * (HIGH + 0.3), Vec3::splat(0.75), (6, 12), |_, _| WALL[0]);
    // It waves, as if for good: two sheets with the same bends, so it has both sides.
    const LONG: f32 = 12.0;
    let on = |u: f32, v: f32, out: f32| {
        // Narrower towards its end.
        let high = HIGH - 0.6 - 3.6 + (v - 0.5) * 7.2 * (1.0 - u * 0.9);
        foot + facing(ROAD, PIN.1, 0.0) * Vec3::new(0.3 + u * LONG * 0.97, high - u * u * 0.8, (u * 6.5).sin() * 0.9 * u + out)
    };
    for out in [0.07, -0.07] {
        let rows: Vec<Vec<Vec3>> = (0..=4).map(|j| (0..=12).map(|i| on(i as f32 / 12.0, j as f32 / 4.0, out)).collect()).collect();
        let rows = if out > 0.0 { rows } else { rows.into_iter().map(|r| r.into_iter().rev().collect()).collect() };
        m.skin(&rows, |_, _| Some(FLAG));
    }
    m
}

const LEAVES: [[Rgb; 3]; 2] = [[0x5E8F43, 0x6E9E49, 0x86B254], [0x6C8E3C, 0x819F43, 0x9BB350]];

/// An old tree of a park: a short trunk and a round crown of a few large balls.
pub(super) fn tree(m: &mut Shape, p: Vec3, size: f32, seed: i32, leaves: &[[Rgb; 3]; 2], trunk: Rgb) {
    let r = |i: i32| scatter(seed, 20 + i);
    m.rod(p - Vec3::Y, p + Vec3::Y * 3.4 * size, 0.34 * size, 7, trunk);
    let colors = leaves[(r(0) > 0.6) as usize];
    for (i, (x, y, z, wide)) in [(-1.3, 4.3, 0.5, 2.1), (1.4, 4.5, -0.4, 2.0), (0.1, 4.2, -1.4, 1.9), (0.0, 5.9, 0.2, 2.2)].into_iter().enumerate() {
        let c = p + Quat::from_rotation_y(r(1) * 6.3) * Vec3::new(x + (r(2 + i as i32) - 0.5) * 0.6, y, z) * size;
        let from = m.count();
        m.surface(Surface::Leaves).sphere(c, Vec3::new(wide, wide * 0.82, wide) * size, (6, 10), |row, _| colors[(row / 2).min(2)]);
        m.bend(from, |q| q - (p + Vec3::Y * 4.4 * size));
        m.lit();
    }
}

/// A few more where the lawn between two parts of the track is wide: how far to the side of it, where along it, and how many.
const GROVES: [(f32, f32, i32); 5] = [(-28.0, 655.0, 3), (34.0, 585.0, 5), (-44.0, 900.0, 4), (33.0, 925.0, 3), (38.0, 1090.0, 4)];

/// In groups on the rough, and none where somebody rides or stands.
fn park() -> Shape {
    let mut m = Shape::new();
    let (low, high) = bounds();
    for group in 0..70 {
        let r = |i: i32| scatter(group, i + 60);
        let middle = low - 60.0 + (high - low + 120.0) * Vec2::new(r(0), r(1));
        for i in 0..3 + (r(2) * 4.0) as i32 {
            let q = middle + Vec2::from_angle(i as f32 * 2.4 + r(3) * 6.0) * (3.0 + i as f32 * 2.4);
            let inside = q.cmpgt(low + CELL).all() && q.cmplt(high - CELL).all();
            let (high, near) = land(q);
            let pin = at(ROAD, PIN.0, 0.0, PIN.1).xz();
            if near > 36.0 && q.distance(pin) > 34.0 {
                tree(&mut m, Vec3::new(q.x, if inside { high } else { LOW }, q.y), 1.0 + scatter(group, i + 80) * 0.9, group * 8 + i, &LEAVES, TIMBER);
            }
        }
    }
    for (group, (x, s, count)) in GROVES.into_iter().enumerate() {
        let middle = at(ROAD, x, 0.0, s).xz();
        for i in 0..count {
            let q = middle + Vec2::from_angle(i as f32 * 2.4 + group as f32) * (2.0 + i as f32 * 2.2);
            let (high, near) = land(q);
            if near > 20.0 {
                let seed = 700 + group as i32 * 8 + i;
                tree(&mut m, Vec3::new(q.x, high, q.y), 1.0 + scatter(seed, 80) * 0.6, seed, &LEAVES, TIMBER);
            }
        }
    }
    m
}

/// Where people stand: which side, from where on, and how many.
const PLACES: [(f32, f32, u32); 10] = [
    (-1.0, 3.0, 18), (1.0, 5.0, 18), (1.0, 352.0, 14), (-1.0, 520.0, 16), (1.0, 628.0, 10), (1.0, 796.0, 16), (-1.0, 922.0, 16), (1.0, 538.0, 12), (-1.0, 1076.0, 14), (1.0, 1262.0, 16),
];
const STANDS: f32 = 13.2;

pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 6] = [Way::Wave, Way::Any, Way::Film, Way::Wave, Way::Any, Way::Dance];
    let rows = Rows { road: ROAD, x: STANDS, y: 0.0, deep: 1.1, apart: 1.3, ways: &WAYS, clothes: &COUNTRY };
    PLACES.iter().enumerate().map(|(i, &(side, s, count))| rows.over(|x, s| land(at(ROAD, x, 0.0, s).xz()).0, side, s, count, 900 + i as u32)).collect()
}

/// A rope before them.
fn ropes() -> Shape {
    let mut m = Shape::new();
    for (side, from, count) in PLACES {
        let (x, long) = (side * (STANDS - 1.0), count as f32 * 0.8 * 1.3 + 2.0);
        let post = |i: usize| {
            let s = from - 1.5 + long * i as f32 / 5.0;
            let p = at(ROAD, x, 0.0, s);
            Vec3::new(p.x, beside(x, s), p.z)
        };
        for i in 0..6 {
            m.rod(post(i) - Vec3::Y * 0.5, post(i) + Vec3::Y, 0.06, 6, WALL[1]);
            if i < 5 {
                let (a, b) = (post(i) + Vec3::Y * 0.92, post(i + 1) + Vec3::Y * 0.92);
                let mid = (a + b) / 2.0 - Vec3::Y * 0.14;
                m.rod(a, mid, 0.03, 5, WALL[0]).rod(mid, b, 0.03, 5, WALL[0]);
            }
        }
    }
    m
}

/// Late on a summer afternoon: the sun is low and warm, and the shadows are long enough to show every bump.
pub fn look() -> CourseLook {
    let palette = Palette {
        haze: tone(0xEFE3C6, 2300.0),
        haze_sun: tone(0xFBE7B4, 0.35),
        light: Vec4::new(1.12, 1.03, 0.86, 0.0),
        shade: Vec4::new(0.50, 0.50, 0.72, 0.0),
        bounce: Vec4::new(1.3, 1.05, 0.7, 0.0),
        bands: [tone(0xF8E9BE, 0.0), tone(0xEFE6CC, 0.05), tone(0xC5DCDC, 0.15), tone(0x93C2DC, 0.30), tone(0x6CA6D2, 0.52)],
        cloud: tone(0xFFF6DF, 1.0),
        cloud_under: tone(0xE3CDB8, 0.045),
        hills: [tone(0xBCCBB4, 0.9), tone(0xA3BD8C, 0.7), tone(0x8DAE70, 0.5)],
        ..crate::quarry::look().palette
    }
    .with_sun(-2.47, 0.42, 1.0, 0.0);
    CourseLook { palette, light_from: Vec3::new(-6.0, 5.2, 5.0), ..crate::quarry::look() }
}

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![Box::new(ground), Box::new(signs), Box::new(pin), Box::new(park), Box::new(ropes)];
    for i in 0..(LAP / PIECE) as usize {
        jobs.push(Box::new(move || track(i as f32 * PIECE)));
    }
    build_all(jobs).into_iter().map(Piece::from).collect()
}

/// The line, and a beam over it that is as wide as the track. The lamps of the start hang from that.
pub fn finish(_: Mode) -> Shape {
    let mut m = Shape::new();
    let size = 2.0 * HALF / 12.0;
    for (i, row) in (0..12).flat_map(|i| [(i, 0), (i, 1)]) {
        let (x, z) = (i as f32 * size - HALF, row as f32 * size);
        m.floor((x, x + size), (z, z + size), 0.02, WALL[(i + row) % 2]);
    }
    let side = HALF + 1.1;
    for x in [-side, side] {
        m.cube(Vec3::new(x, 3.6, 0.0), Vec3::new(0.5, 7.8, 0.5), WALL[1]);
    }
    m.cube(Vec3::new(0.0, 7.1, 0.0), Vec3::new(2.0 * side + 0.9, 0.7, 0.55), WALL[1]);
    for (z, turn) in [(0.14, 0.0), (-0.14, std::f32::consts::PI)] {
        let mut words = Shape::new();
        words.cube(Vec3::Z * -0.05, Vec3::new(5.0, 1.5, 0.14), WALL[0]);
        m.add(&words, Transform::from_xyz(LANE_WIDTH - side, 5.9, z).with_rotation(Quat::from_rotation_y(turn)));
    }
    scene::lamp_box(&mut m);
    m
}

/// The letters on the board under the beam, on both of its sides.
fn words(says: &str) -> Shape {
    let mut letters = Shape::new();
    crate::lettering::letters_in(&mut letters, crate::signs::Face::Slab, says, 1.05, WALL[1]);
    let mut m = Shape::new();
    for (z, turn) in [(0.17, 0.0), (-0.17, std::f32::consts::PI)] {
        m.add(&letters, Transform::from_xyz(LANE_WIDTH - HALF - 1.1, 5.9, z).with_rotation(Quat::from_rotation_y(turn)));
    }
    m
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: scene::Ground) {
    super::speaks(commands, meshes, ink, tag, (ROAD, 0.0), ["START", "FINISH"], words);
}
