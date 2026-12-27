//! Hard Drive: through an old computer and over its spinning disk.
//!
//! Everything in here is made of data: towers are stacks of bits, clouds and the bug are made of pixels, and what lies on
//! the ground are the tracks that it all runs along. It is the hour in which the power goes on: cobalt with light of mint,
//! and amber for what matters. Where everything is stands in `sim::harddrive`.
//!
//! `place` is where a round begins and ends, the boards beside the road and the people, `shows` what is said and heard.

use std::{f32::consts::{PI, TAU}, sync::OnceLock};

use bevy::{light::NotShadowCaster, prelude::*};
use sim::{
    Body, COURSE_LENGTH, HALF_ROAD, Mode, Phase, Road, TICK_RATE, World, lane_x,
    harddrive::{BLOCK, BLOCK_HIGH, BUG, Block, CRUMBS, HUB, OFF, ON, PORTS, RADIUS, RAMPS, SPEED, TURN, blocks},
    studio::{SIDES, floor},
};

use crate::{
    Game,
    airport::jet::clock,
    art::{Ink, Palette, Rgb, Shape, build_all, scatter, tone},
    audio::{Play, shots},
    courses::{CourseLook, Piece},
    epic::puffs::{self, Puff, Puffs},
    film::Aside,
    lettering::{Face, letters_in},
    scene::Ground,
    signs::write,
    track::{at, facing, heading},
};

mod place;
mod shows;

pub use place::{crowd, finish};
pub use shows::warn;

const ROAD: Road = Road::HardDrive;
/// Everything between these is made here.
pub const OWN: std::ops::Range<f32> = -2000.0..9000.0;
const FIRST: f32 = -700.0;
const LAST: f32 = 3900.0;

const TAR: [Rgb; 2] = [0x3F4C78, 0x3A4670];
const LINE: Rgb = 0xE9FBF0;
const VERGE: Rgb = 0x2B3A6B;
const BANK: Rgb = 0x24386E;
const FIELD: Rgb = 0x1F4272;
const WALL: Rgb = 0x5667A8;
const DARK: Rgb = 0x1E2450;
const STEEL: Rgb = 0x8FA3DC;
/// The light in here: of what runs, of what matters, and of what is in the way.
const MINT: Rgb = 0x7DF0C8;
const AMBER: Rgb = 0xFFBE55;
const CORAL: Rgb = 0xFF7F5E;
const CREAM: Rgb = 0xFFF3CF;
/// Tracks on the ground, which are not as bright as the lines of the road.
const TRACK: [Rgb; 2] = [0x3FB3A6, 0x2F7F9C];
const TOWER: [Rgb; 3] = [0x3B55A0, 0x2F468C, 0x496BB8];
/// The disk, in two tones by turns, and its edge.
const DISK: [Rgb; 2] = [0x34407F, 0x2B3670];
const EDGE: Rgb = AMBER;

/// How high the disk lies over the road below it, and how thick it is.
const OVER: f32 = 0.04;
const THICK: f32 = 3.0;
/// The field lies so far below the lowest road.
const FIELD_Y: f32 = -4.0;

fn strip(m: &mut Shape, x: (f32, f32), y: f32, (a, b): (f32, f32), color: Rgb) {
    let p = |x: f32, s: f32| at(ROAD, x, y, s);
    m.quad(p(x.0, a), p(x.1, a), p(x.1, b), p(x.0, b), color);
}

fn road(from: f32) -> Shape {
    let mut m = Shape::new();
    for i in 0..20 {
        let ab = (from + i as f32 * 5.0, from + i as f32 * 5.0 + 5.0);
        let (mid, tar) = (ab.0 + 2.5, TAR[i % 2]);
        // On the disk there is no other ground, and nothing hides the rest of it.
        let on_disk = mid > ON.0 + 30.0 && mid < OFF.1 - 30.0;
        for side in [-1.0f32, 1.0] {
            if on_disk && side < 0.0 {
                continue;
            }
            let mut on = |x0: f32, x1: f32, color: Rgb| strip(&mut m, if side > 0.0 { (x0, x1) } else { (-x1, -x0) }, 0.0, ab, color);
            on(3.55, 3.85, LINE);
            on(3.85, 7.3, tar);
            on(7.3, 7.5, if i % 2 == 0 { LINE } else { tar });
            on(7.5, 11.0, tar);
            on(11.0, 11.3, LINE);
            on(11.3, HALF_ROAD + 0.8, VERGE);
            // Down to the field, as the road is up on a bank.
            let p = |x: f32, y: f32, s: f32| at(ROAD, side * x, y, s);
            let foot = |s: f32| p(HALF_ROAD + 0.8, FIELD_Y - 8.0 - ROAD.elevation(s), s);
            let (a, b) = (p(HALF_ROAD + 0.8, 0.0, ab.0), p(HALF_ROAD + 0.8, 0.0, ab.1));
            if side > 0.0 { m.quad(foot(ab.0), foot(ab.1), b, a, BANK) } else { m.quad(foot(ab.1), foot(ab.0), a, b, BANK) };
            let wall = Transform::from_translation(at(ROAD, side * (HALF_ROAD + 0.2), 0.45, mid)).with_rotation(facing(ROAD, mid, 0.0));
            let mut block = Shape::new();
            block.cube(Vec3::ZERO, Vec3::new(0.4, 0.9, 5.05), WALL);
            // A line of light along its top, in dashes.
            if i % 2 == 0 {
                block.glowing().cube(Vec3::Y * 0.52, Vec3::new(0.22, 0.12, 5.0), MINT);
            }
            m.add(&block, wall);
        }
        if !on_disk {
            let crumbs = mid > CRUMBS.0 && mid < CRUMBS.1;
            strip(&mut m, (-3.55, 3.55), 0.0, ab, if crumbs { DARK } else { tar });
            // Loose bits, one beside the other.
            for k in 0..if crumbs { 14 } else { 0 } {
                let n = |j: i32| scatter(i as i32 * 31 + k, from as i32 + j);
                let (x, s) = (n(1) * 6.4 - 3.2, ab.0 + n(2) * 5.0);
                let one = n(3) > 0.5;
                m.glowing();
                strip(&mut m, (x - if one { 0.08 } else { 0.22 }, x + if one { 0.08 } else { 0.22 }), 0.02, (s, s + 0.7), if one { AMBER } else { MINT });
                m.lit();
                if !one {
                    strip(&mut m, (x - 0.09, x + 0.09), 0.03, (s + 0.17, s + 0.53), DARK);
                }
            }
        }
    }
    m
}

fn field() -> Shape {
    let mut m = Shape::new();
    let (a, b) = (at(ROAD, 0.0, 0.0, 0.0), at(ROAD, 0.0, 0.0, 3000.0));
    let (low, high) = (a.min(b) - 2600.0, a.max(b) + 2600.0);
    m.floor((low.x, high.x), (low.z, high.z), FIELD_Y - 8.0, FIELD);
    m
}

fn ramps() -> Shape {
    let mut m = Shape::new();
    let across = [-SIDES.1, -3.3, -SIDES.0, 0.0, SIDES.0, 3.3, SIDES.1];
    for r in &RAMPS {
        let mut along: Vec<f32> = (0..=14).map(|k| r.lip - r.long + r.long * k as f32 / 14.0).collect();
        along.extend((1..=5).map(|k| r.lip + r.back * k as f32 / 5.0));
        for (n, w) in along.windows(2).enumerate() {
            for c in across.windows(2) {
                let p = |x: f32, s: f32| at(ROAD, x, floor(ROAD, x, s) + 0.02, s);
                m.quad(p(c[0], w[0]), p(c[1], w[0]), p(c[1], w[1]), p(c[0], w[1]), if n < 14 && n % 2 == 0 { AMBER } else { DARK });
            }
        }
    }
    m
}

/// Puts something made around its own middle beside the road, with its front to whoever comes.
fn stand(all: &mut Shape, it: &Shape, x: f32, y: f32, s: f32) {
    let place = Vec3 { y, ..at(ROAD, x, 0.0, s) };
    all.add(it, Transform::from_translation(place).with_rotation(facing(ROAD, s, 0.0)));
}

/// The ground far below.
const LOW: f32 = FIELD_Y - 8.0;

/// The tracks along the road, from one bend to the next.
fn lanes() -> &'static [Vec<Vec2>] {
    static LANES: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
    LANES.get_or_init(|| {
        let flat = |x: f32, s: f32| {
            let p = at(ROAD, x, 0.0, s);
            Vec2::new(p.x, p.z)
        };
        let mut all = Vec::new();
        // The disk has the land on its left for itself.
        for (side, from, to) in [(-1.0f32, 0, 90), (-1.0, 133, 190), (1.0, 0, 190)] {
            for k in 0..6 {
                let near = 30.0 + k as f32 * 5.0;
                let mut out = near;
                let mut lane = Vec::new();
                for i in 0..to {
                    if i >= from {
                        lane.push(flat(side * out, -500.0 + i as f32 * 20.0));
                    }
                    if i % 9 == 4 {
                        out = (out + (scatter(i / 9, side as i32) - 0.5).signum() * 20.0).clamp(near, near + 45.0);
                    }
                }
                lane.push(flat(side * out, -500.0 + to as f32 * 20.0));
                all.push(lane);
            }
        }
        all
    })
}

/// What runs along them: its head, and what it draws behind it.
fn packet() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    m.cube(Vec3::X * 2.0, Vec3::new(6.0, 1.4, 2.6), CREAM);
    m.cube(Vec3::X * -3.6, Vec3::new(3.0, 1.0, 2.2), MINT);
    m.cube(Vec3::X * -7.4, Vec3::new(2.0, 0.8, 1.8), MINT);
    m
}

/// Where one of them is after so many seconds. It is small where its track begins and ends.
fn packet_at(lane: usize, phase: f32, t: f32) -> Transform {
    let points = &lanes()[lane];
    // Two tracks of three lead away from the start.
    let (long, speed) = ((points.len() - 1) as f32, 3.4 + (lane % 6) as f32 * 0.35);
    let along = (phase + t * speed / long).fract() * long;
    let back = lane % 3 == 2;
    let place = if back { long - along } else { along };
    let i = (place as usize).min(points.len() - 2);
    let (a, b) = (points[i], points[i + 1]);
    let (p, way) = (a.lerp(b, place - i as f32), if back { a - b } else { b - a });
    Transform::from_xyz(p.x, LOW + 0.9, p.y).with_rotation(Quat::from_rotation_y(-way.to_angle())).with_scale(Vec3::splat(along.min(long - along).clamp(0.01, 1.0)))
}

/// Tracks along the road and across the country, that only ever bend by an eighth of a turn, and end in a ring.
fn tracks() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let mut run = |a: Vec2, b: Vec2, wide: f32, color: Rgb| {
        let side = (b - a).normalize_or_zero().perp() * wide / 2.0;
        let p = |v: Vec2| Vec3::new(v.x, LOW + 0.1, v.y);
        m.quad(p(a + side), p(a - side), p(b - side), p(b + side), color);
        m.quad(p(b + side), p(b - side), p(a - side), p(a + side), color);
    };
    for (k, lane) in lanes().iter().enumerate() {
        for w in lane.windows(2) {
            run(w[0], w[1], 1.3, TRACK[usize::from(k % 3 == 2)]);
        }
    }
    let hub = at(ROAD, -HUB.0, 0.0, HUB.1);
    for i in 0..150 {
        let n = |j: i32| scatter(i, 40 + j);
        let road = at(ROAD, 0.0, 0.0, n(0) * 3600.0 - 200.0);
        let mut from = Vec2::new(road.x + (n(1) - 0.5) * 1800.0, road.z + (n(2) - 0.5) * 1800.0);
        let mut way = (n(3) * 8.0).floor() * TAU / 8.0;
        for leg in 0..4 {
            let to = from + Vec2::from_angle(way) * (60.0 + 160.0 * n(4 + leg));
            for line in 0..3 {
                let off = Vec2::from_angle(way).perp() * (line as f32 - 1.0) * 7.0;
                if (from + to).distance(Vec2::new(hub.x, hub.z) * 2.0) > 700.0 {
                    run(from + off, to + off, 1.6, TRACK[1]);
                }
            }
            (from, way) = (to, way + if n(8 + leg) > 0.5 { TAU / 8.0 } else { -TAU / 8.0 });
        }
    }
    m
}

/// A stack of drawers full of bits, `size` wide, high and deep. Some of them are lit, in rows like words.
fn tower(size: Vec3, seed: i32) -> Shape {
    let mut m = Shape::new();
    let n = |a: i32, b: i32| scatter(seed * 97 + a, b);
    let body = TOWER[(n(0, 0) * 3.0) as usize % 3];
    let floors = (size.y / 9.0).round().max(2.0) as i32;
    let high = size.y / floors as f32;
    let light = if n(0, 1) > 0.8 { AMBER } else { MINT };
    for f in 0..floors {
        let y = f as f32 * high;
        m.lit().cube(Vec3::Y * (y + high * 0.45), Vec3::new(size.x, high * 0.9, size.z), body);
        if f + 1 < floors {
            m.cube(Vec3::Y * (y + high * 0.95), Vec3::new(size.x - 1.6, high * 0.1, size.z - 1.6), DARK);
        }
        // Most drawers are quiet.
        if n(f, 2) < 0.30 {
            continue;
        }
        m.glowing();
        for (face, wide) in [(0, size.x), (1, size.z), (2, size.z)] {
            // Lines of a program: they begin further in inside of something, and are as long as they are.
            for line in 0..3 {
                let k = |j: i32| scatter(seed * 13 + f * 3 + line, face * 10 + j);
                if k(0) < 0.15 {
                    continue;
                }
                let (left, right) = (-wide / 2.0 + 1.6 + (k(1) * 3.0).floor() * 1.8, wide / 2.0 - 1.6);
                let first = left + 1.6 + k(2) * 3.0;
                let end = (first + 0.9 + k(3) * (right - first)).min(right);
                let (lo, hi) = (y + high * (0.66 - line as f32 * 0.24), y + high * (0.78 - line as f32 * 0.24));
                let p = |u: f32, y: f32| match face {
                    0 => Vec3::new(u, y, size.z / 2.0 + 0.08),
                    1 => Vec3::new(size.x / 2.0 + 0.08, y, -u),
                    _ => Vec3::new(-size.x / 2.0 - 0.08, y, u),
                };
                let mut bar = |a: f32, b: f32, color: Rgb| {
                    if b - a > 0.6 {
                        m.quad(p(a, lo), p(b, lo), p(b, hi), p(a, hi), color);
                    }
                };
                bar(left, first, if k(4) > 0.7 { CORAL } else { CREAM });
                bar(first + 0.9, end, light);
            }
        }
    }
    m
}

/// They stand in quarters with open land between them, the low ones in front.
fn towers(quarter: usize) -> Shape {
    /// From where to where, on which side, and how high.
    const QUARTERS: [(f32, f32, f32, f32); 9] = [
        (-150.0, 330.0, -1.0, 0.9), (-150.0, 130.0, 1.0, 0.8), (520.0, 760.0, 1.0, 1.25), (330.0, 620.0, -1.0, 0.6),
        (1240.0, 1420.0, 1.0, 0.7), (1650.0, 1900.0, 1.0, 1.5), (2140.0, 2330.0, -1.0, 0.9), (2560.0, 2900.0, 1.0, 0.8), (2620.0, 2860.0, -1.0, 1.2),
    ];
    let (from, to, side, high) = QUARTERS[quarter];
    let mut m = Shape::new();
    for row in 0..3 {
        let apart = 40.0 + row as f32 * 12.0;
        for i in 0..((to - from) / apart) as i32 {
            let n = |j: i32| scatter(quarter as i32 * 50 + i, row * 10 + j);
            if n(0) < 0.18 {
                continue;
            }
            let size = Vec3::new(16.0 + n(1) * 14.0, (26.0 + row as f32 * 30.0 + n(2) * 34.0) * high, 16.0 + n(3) * 12.0);
            let x = side * (100.0 + row as f32 * 48.0);
            stand(&mut m, &tower(size, quarter as i32 * 300 + row * 40 + i), x, LOW, from + (i as f32 + 0.5) * apart);
        }
    }
    m
}
const QUARTERS: usize = 9;

/// Memory Lane: seven sticks on each side, with their chips to the road and golden teeth.
fn memory() -> Shape {
    let mut m = Shape::new();
    for i in 0..14 {
        let (side, s) = (if i % 2 == 0 { -1.0f32 } else { 1.0 }, 830.0 + (i / 2) as f32 * 46.0);
        let mut it = Shape::new();
        it.cube(Vec3::Y * 22.0, Vec3::new(2.4, 40.0, 41.0), 0x2C7C93);
        // Down to the ground, from the side of the road.
        it.cube(Vec3::new(-side * 1.5, -26.5, 0.0), Vec3::new(8.0, 60.0, 44.0), BANK);
        for k in 0..12 {
            it.cube(Vec3::new(-side * 1.3, 5.2, k as f32 * 3.3 - 18.2), Vec3::new(0.5, 3.4, 1.9), AMBER);
        }
        for k in 0..8 {
            let (u, y) = ((k % 4) as f32 * 9.6 - 14.4, 15.5 + (k / 4) as f32 * 14.0);
            it.lit().cube(Vec3::new(-side * 1.9, y, u), Vec3::new(1.6, 10.6, 7.2), DARK);
            it.glowing();
            for bit in 0..12 {
                if scatter(i * 12 + k, bit) < 0.42 {
                    continue;
                }
                let at = Vec3::new(-side * 2.74, y - 3.3 + (bit / 3) as f32 * 2.2, u - 1.9 + (bit % 3) as f32 * 1.9);
                it.cube(at, Vec3::new(0.08, 1.2, 1.2), if bit == 5 { CREAM } else { MINT });
            }
            it.lit();
        }
        stand(&mut m, &it, side * 19.0, ROAD.elevation(s) - 3.0, s);
    }
    m
}

/// Clouds in big pixels.
fn clouds() -> Shape {
    const ROWS: [&[&str]; 3] = [
        &["....####......", "..########.##.", "##############", ".############."],
        &["...###....", ".########.", "##########"],
        &["......###.....", "..#########...", ".############.", "##############", "..##########.."],
    ];
    let mut m = Shape::new();
    for i in 0..13 {
        let n = |j: i32| scatter(i, 70 + j);
        let rows = ROWS[i as usize % 3];
        let size = 15.0 + n(0) * 10.0;
        let mut it = Shape::new();
        for (r, row) in rows.iter().enumerate() {
            let y = (rows.len() - r) as f32 * size;
            // One long block for every run of pixels.
            let cells: Vec<bool> = row.bytes().map(|b| b == b'#').collect();
            let mut c = 0;
            while c < cells.len() {
                let long = cells[c..].iter().take_while(|on| **on).count();
                if long > 0 {
                    let mid = (c as f32 + long as f32 / 2.0 - cells.len() as f32 / 2.0) * size;
                    let deep = size * if r == 0 { 1.4 } else { 2.4 };
                    it.cube(Vec3::new(mid, y, 0.0), Vec3::new(long as f32 * size, size, deep), if r + 1 == rows.len() { 0xBFE9EE } else { 0xEFFCF6 });
                }
                c += long.max(1);
            }
        }
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        stand(&mut m, &it, side * (420.0 + n(1) * 500.0), 190.0 + n(2) * 170.0, 200.0 + i as f32 * 300.0);
    }
    m
}

/// How far the player has got: a ring in the sky over the end of the road, that fills up on the way. This is what
/// stands still of it. What is lit are shapes of their own, see `Moving`.
fn progress() -> Shape {
    let mut m = Shape::new();
    for i in 0..PARTS {
        // Dark, but its own light: from so far away the haze would take it.
        part(m.glowing(), i, 6.0, TOWER[1]);
        m.lit();
        let (a, b) = (i as f32 + 0.12, i as f32 + 0.88);
        for (r, out) in [(BAND.0, false), (BAND.1, true)] {
            let (q, w) = if out { (a, b) } else { (b, a) };
            m.quad(around(q, r, 6.0), around(w, r, 6.0), around(w, r, -14.0), around(q, r, -14.0), 0xC98A45);
        }
    }
    let mut all = Shape::new();
    all.add(&m, ring_stands());
    all
}

/// Where its middle is along the road, and how high: over the bug's head as long as that is far away, whole in the
/// picture up to the finish, and nearer than the sky to whoever leaves the disk.
const RING: (f32, f32) = (4480.0, 425.0);
const PARTS: usize = 40;
/// From where to where its parts reach, and the thin ring around them that turns.
const BAND: (f32, f32) = (104.0, 140.0);
const THIN: (f32, f32) = (147.0, 155.0);
/// How high the number in it is, and how wide at most.
const NUMBER: (f32, f32) = (91.0, 184.0);
/// Over so many meters before the finish it is stuck at 99, as these always are.
const STUCK: f32 = 240.0;
/// The thin ring turns once in so many seconds.
const LOADS: f32 = 18.0;

fn ring_stands() -> Transform {
    Transform::from_translation(Vec3 { y: RING.1, ..at(ROAD, 0.0, 0.0, RING.0) }).with_rotation(facing(ROAD, RING.0, 0.0))
}

/// A place on the ring: so many parts from the top, clockwise.
fn around(i: f32, r: f32, z: f32) -> Vec3 {
    let a = TAU / 4.0 - i / PARTS as f32 * TAU;
    Vec3::new(a.cos() * r, a.sin() * r, z)
}

fn part(m: &mut Shape, i: usize, z: f32, color: Rgb) {
    let (a, b) = (i as f32 + 0.12, i as f32 + 0.88);
    m.quad(around(b, BAND.0, z), around(b, BAND.1, z), around(a, BAND.1, z), around(a, BAND.0, z), color);
}

/// A piece of the thin ring, from one part to another.
fn arc(m: &mut Shape, (from, to): (f32, f32), color: Rgb) {
    let steps = ((to - from) * 2.0).ceil() as usize;
    for k in 0..steps {
        let (a, b) = (from + (to - from) * k as f32 / steps as f32, from + (to - from) * (k + 1) as f32 / steps as f32);
        m.quad(around(b, THIN.0, 6.0), around(b, THIN.1, 6.0), around(a, THIN.1, 6.0), around(a, THIN.0, 6.0), color);
    }
}

/// The part at the top, lit.
fn lit_part() -> Shape {
    let mut m = Shape::new();
    part(m.glowing(), 0, 6.5, AMBER);
    m
}

/// What turns around it as long as it loads.
fn loading() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    for k in 0..3 {
        let from = k as f32 * PARTS as f32 / 3.0;
        arc(&mut m, (from, from + 10.0), MINT);
    }
    m
}

/// All of it when it is done.
fn loaded() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    for i in 0..PARTS {
        part(&mut m, i, 6.5, MINT);
    }
    arc(&mut m, (0.0, PARTS as f32), MINT);
    write(&mut m, Face::Fat, "100%", Vec3::Z * 6.0, NUMBER.0, NUMBER.1, CREAM);
    m
}

/// A digit of the number, or the sign behind it, which is the tenth: made once, and put where it is needed.
fn glyph(i: usize) -> (Shape, f32) {
    let mut m = Shape::new();
    let wide = letters_in(m.glowing(), Face::Fat, ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "%"][i], NUMBER.0, CREAM);
    (m, wide)
}

fn widths() -> &'static [f32; 11] {
    static WIDTHS: OnceLock<[f32; 11]> = OnceLock::new();
    WIDTHS.get_or_init(|| std::array::from_fn(|i| glyph(i).1))
}

/// How much of the ring is lit, what the number says, and whether it is all there.
#[derive(Clone, Copy, Default)]
struct Load {
    parts: usize,
    percent: usize,
    done: bool,
}

/// It goes by where the car is and nothing else, so that it is right in a clip and after a restart. The last part and
/// the last of a hundred only come with the finish, or in golf with the ball in the hole.
fn load(w: &World) -> Load {
    let done = w.phase == Phase::Done && (w.mode == Mode::Golf || w.car.s >= COURSE_LENGTH);
    let share = (w.car.s / (COURSE_LENGTH - STUCK)).clamp(0.0, 1.0);
    Load { parts: (share * (PARTS - 1) as f32) as usize, percent: (share * 99.0) as usize, done }
}

/// Where a glyph of the number is: `place` is 0 for the tens, 1 for the ones and 2 for the sign. Nowhere if another
/// one stands there now.
fn glyph_at(load: &Load, place: usize, glyph: usize) -> Transform {
    let (tens, ones) = (load.percent / 10, load.percent % 10);
    let shown = [(tens > 0).then_some(tens), Some(ones), Some(10)];
    if load.done || shown[place] != Some(glyph) {
        return Transform::from_scale(Vec3::ZERO);
    }
    let wide = |k: usize| shown[k].map_or(0.0, |g| widths()[g]);
    let all = wide(0) + wide(1) + wide(2);
    // Squeezed as `signs::write` does it.
    let narrow = (NUMBER.1 / all).min(1.0);
    let x = (0..place).map(wide).sum::<f32>() + wide(place) / 2.0 - all / 2.0;
    ring_stands() * Transform::from_xyz(x * narrow, 0.0, 6.0).with_scale(Vec3::new(narrow, (narrow / 0.86).min(1.0), 1.0))
}

/// What one jumps under: a bug, in pixels as big as cars. This is its shell and its head, around the middle of the road
/// below it. Antennae, legs, lids and pupils move, and are shapes of their own.
fn bug() -> Shape {
    const ROWS: [&str; 12] = [
        ".....kk..........kk.....",
        ".......k........k.......",
        ".......oooooooooo.......",
        ".....ollooooooooooo.....",
        "....ollodooooooodooo....",
        "...oooodddooooodddooo...",
        "..oooddddddddddddddooo..",
        "..ooddddddddddddddddoo..",
        "..oodkkkkddddddkkkkdoo..",
        "..oodkkkkddddddkkkkdoo..",
        "..ooddddddddddddddddoo..",
        "..oooddddddddddddddooo..",
    ];
    let mut m = Shape::new();
    // The first two rows are the antennae.
    for (r, row) in ROWS.iter().enumerate().skip(2) {
        // It gets shorter towards the top, like a beetle.
        let deep = [1.4, 1.4, 20.0, 27.0, 32.0, 36.0, 39.0, 40.5, 41.0, 41.0, 40.0, 39.0][r];
        let y = BUG.under + (11.5 - r as f32) * TALL;
        for (c, b) in row.bytes().enumerate() {
            let color = match b {
                b'o' => CORAL,
                b'l' => 0xFFB79A,
                b'd' | b'k' => HEAD,
                _ => continue,
            };
            // The head stands out in front of the shell.
            let front = if r > 5 && matches!(b, b'd' | b'k') { 2.4 } else { 0.0 };
            m.cube(Vec3::new((c as f32 - 11.5) * PIXEL, y, front / 2.0), Vec3::new(PIXEL, TALL, deep + front), color);
        }
    }
    let mut on = |c: f32, r: f32, wide: f32, tall: f32, out: f32, color: Rgb| {
        m.cube(Vec3::new(c * PIXEL, BUG.under + (12.0 - r) * TALL, FACE + out / 2.0), Vec3::new(wide * PIXEL, tall * TALL, out), color);
    };
    for side in [-1.0f32, 1.0] {
        on(side * 5.0, 9.0, 4.0, 3.0, 0.4, CREAM);
        // Two teeth.
        on(side * 0.75, 11.3, 1.0, 0.8, 0.5, CREAM);
    }
    on(0.0, 10.75, 4.6, 0.4, 0.4, DARK);
    m
}

/// How wide and how high one pixel of the bug is, and how far its face is in front of its middle.
const PIXEL: f32 = 1.45;
const TALL: f32 = (BUG.top - BUG.under) / 10.0;
const FACE: f32 = 22.9;
const HEAD: Rgb = 0x5A2F63;

fn bug_stands() -> Transform {
    let mid = (BUG.from + BUG.to) / 2.0;
    Transform::from_translation(at(ROAD, 0.0, 0.0, mid)).with_rotation(facing(ROAD, mid, 0.0))
}

/// Its lids, hung up at their upper edge.
fn lids() -> Shape {
    let mut m = Shape::new();
    for side in [-1.0f32, 1.0] {
        m.cube(Vec3::new(side * 5.0 * PIXEL, -LID / 2.0, 0.0), Vec3::new(4.1 * PIXEL, LID, 1.2), CORAL);
    }
    m
}
const LID: f32 = 3.05 * 1.45;

/// A pupil with the light in it, around its own middle.
fn pupil(side: f32) -> Shape {
    let mut m = Shape::new();
    m.cube(Vec3::ZERO, Vec3::new(2.0 * PIXEL, 2.0 * TALL, 0.7), DARK);
    m.cube(Vec3::new(-side * 0.5 * PIXEL, 0.5 * TALL, 0.1), Vec3::new(0.7 * PIXEL, 0.7 * TALL, 0.9), 0xFFFFFF);
    m
}

/// An antenna, the left one as whoever comes sees it, around its foot. It stands in front of the shell, which would
/// hide it otherwise.
fn antenna() -> Shape {
    let mut m = Shape::new();
    m.cube(Vec3::Y * TALL / 2.0, Vec3::new(PIXEL, TALL, 1.4), HEAD);
    m.cube(Vec3::new(-1.5 * PIXEL, 1.5 * TALL, 0.0), Vec3::new(2.0 * PIXEL, TALL, 1.4), HEAD);
    m
}

/// A leg, the right one, around the place where it leaves the shell: out, and down to the ground.
fn leg() -> Shape {
    let mut m = Shape::new();
    let foot = LOW - 0.6 - ROAD.elevation((BUG.from + BUG.to) / 2.0) - HIP.1;
    m.cube(Vec3::X * 3.5, Vec3::new(7.0, 2.2, 2.2), HEAD);
    m.cube(Vec3::new(6.3, (foot - 0.5) / 2.0, 0.0), Vec3::new(2.2, -0.5 - foot, 2.2), HEAD);
    m
}
/// Where the legs leave the shell: how far out, and how high.
const HIP: (f32, f32) = (14.1, BUG.under + 1.0);

/// What the bug feels, each from 0 to 1 and never both at once, and where it looks: so many pixels to the right,
/// and whether down.
#[derive(Clone, Copy, Default)]
struct Mood {
    startled: f32,
    ducks: f32,
    looks: (f32, bool),
}

fn eased(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// It goes by where the car is and nothing else, so that it is right in a clip and after a restart. Whoever comes
/// up the ramp startles it, and it ducks away from whoever is below it.
fn mood(w: &World) -> Mood {
    let s = w.car.s;
    let foot = RAMPS[1].lip - RAMPS[1].long;
    // It shuts its eyes as the car takes off, while that can still be seen.
    let below = eased(BUG.from - 42.0, BUG.from - 30.0, s);
    let stands = bug_stands();
    let car = stands.rotation.inverse() * (at(ROAD, w.car.x, 0.0, s) - stands.translation);
    let ahead = car.z - FACE;
    // Its eyes follow in whole pixels, and look down at whoever is close.
    let looks = if ahead > 1.0 { ((car.x.atan2(ahead) / 0.21).round().clamp(-2.0, 2.0), ahead < 320.0) } else { (0.0, false) };
    Mood { startled: eased(foot - 52.0, foot - 42.0, s) * (1.0 - below), ducks: below * (1.0 - eased(BUG.to + 6.0, BUG.to + 50.0, s)), looks }
}

/// Which leg is off the ground after so many seconds, and how far, 0..1: one after the other, and all six stand in
/// between, like somebody who waits.
fn lifted(mood: &Mood, t: f32) -> (usize, f32) {
    const ORDER: [usize; 6] = [0, 3, 4, 1, 2, 5];
    const EACH: f32 = 2.6;
    let part = (t / EACH).fract();
    let up = eased(0.0, 0.22, part) * (1.0 - eased(0.42, 0.7, part));
    (ORDER[(t / EACH) as usize % 6], up * (1.0 - mood.startled) * (1.0 - mood.ducks))
}

/// Shell and head as seen from where it stands. They sink a little with every leg that lifts, jump when it is
/// startled, and go up out of the way of whoever is below: never further than a meter, as what is solid stays.
fn body_at(mood: &Mood, t: f32) -> Transform {
    let (leg, up) = lifted(mood, t);
    let side = if leg % 2 == 0 { -1.0 } else { 1.0 };
    let middle = Vec3::Y * (BUG.under + 7.0);
    let rise = 0.35 * mood.startled + mood.ducks - 0.25 * up;
    Transform::from_translation(middle + Vec3::Y * rise).with_rotation(Quat::from_rotation_z(side * 0.012 * up)) * Transform::from_translation(-middle)
}

fn leg_at(i: usize, mood: &Mood, t: f32) -> Transform {
    let (right, z) = (i % 2 == 1, (i / 2) as f32 * 14.0 - 14.0);
    let (leg, up) = lifted(mood, t);
    let up = if leg == i { up } else { 0.0 };
    let hip = Vec3::new(if right { HIP.0 } else { -HIP.0 }, HIP.1 + 0.9 * up, z);
    Transform::from_translation(hip).with_rotation(Quat::from_rotation_y(if right { 0.0 } else { PI }) * Quat::from_rotation_z(0.04 * up))
}

/// As seen from the shell. Now and then one of them twitches, each in its own time. Startled they stand up, and
/// ducking they lie flat.
fn antenna_at(i: usize, mood: &Mood, t: f32) -> Transform {
    let every = [4.3, 5.9][i];
    let twitch = (1.0 - ((t + 3.1 * i as f32) % every / 0.3 - 1.0).abs()).max(0.0) * (1.0 - mood.startled) * (1.0 - mood.ducks);
    let turned = 0.6 * mood.ducks - 0.5 * mood.startled - 0.22 * twitch;
    let foot = Vec3::new(if i == 0 { -4.5 } else { 4.5 } * PIXEL, BUG.top, 9.4);
    Transform::from_translation(foot).with_rotation(Quat::from_rotation_y(if i == 0 { 0.0 } else { PI }) * Quat::from_rotation_z(turned))
}

/// Half closed, as if it was not impressed, and now and then it blinks. Wide open when startled, and shut when it ducks.
fn lids_at(mood: &Mood, t: f32) -> Transform {
    let blink = 1.0 - ((t % 3.7) - 0.12).abs() / 0.12;
    let calm = 0.24 + 0.76 * blink.clamp(0.0, 1.0);
    let shut = calm + (0.03 - calm) * mood.startled;
    Transform::from_xyz(0.0, BUG.under + 4.52 * TALL, FACE + 0.5).with_scale(Vec3::new(1.0, shut + (1.0 - shut) * mood.ducks, 1.0))
}

/// It is a little cross-eyed: the eye on the side it looks to goes first, and the other one follows. Startled, the
/// pupils are small and in the middle.
fn pupil_at(i: usize, mood: &Mood) -> Transform {
    let side = if i == 0 { -1.0 } else { 1.0 };
    let across = 5.0 * side + (mood.looks.0 - side).clamp(-1.0, 1.0);
    let row = if mood.looks.1 { 9.5 } else { 8.5 };
    let (c, r) = (across + (5.0 * side - across) * mood.startled, row + (9.0 - row) * mood.startled);
    let size = 1.0 - 0.4 * mood.startled;
    Transform::from_xyz(c * PIXEL, BUG.under + (12.0 - r) * TALL, FACE + 0.35).with_scale(Vec3::new(size, size, 1.0))
}

/// The arm that reads the disk, from its joint along x, and the head that hangs down from its end.
fn arm() -> Shape {
    let mut m = Shape::new();
    let bar = |m: &mut Shape, a: Vec2, b: Vec2, wide: f32| {
        let (mid, way) = ((a + b) / 2.0, b - a);
        let mut it = Shape::new();
        it.cube(Vec3::ZERO, Vec3::new(way.length() + wide, 4.0, wide), STEEL);
        m.add(&it, Transform::from_xyz(mid.x, ARM.2, mid.y).with_rotation(Quat::from_rotation_y(-way.to_angle())));
    };
    for side in [-1.0f32, 1.0] {
        bar(&mut m, Vec2::new(0.0, side * 20.0), Vec2::new(ARM.1 - 6.0, side * 3.0), 6.0);
    }
    for (x, half) in [(45.0, 15.5), (95.0, 11.0), (140.0, 7.0)] {
        bar(&mut m, Vec2::new(x, -half), Vec2::new(x, half), 4.0);
    }
    m.column(Vec3::Y * (LOW - 6.0), ARM.2 + 7.7 - LOW, (30.0, 26.0), 24, WALL);
    m.glowing().column(Vec3::Y * (ARM.2 + 2.0), 0.6, (17.0, 17.0), 24, AMBER).lit();
    m.cube(Vec3::new(ARM.1, ARM.2 / 2.0 + 2.85, 0.0), Vec3::new(7.0, ARM.2 - 2.3, 7.0), DARK);
    m.glowing().cube(Vec3::new(ARM.1, 3.0, 0.0), Vec3::new(10.0, 2.0, 12.0), AMBER).lit();
    m
}
/// How far its joint is from the hub, how long it is, and how high over the disk: what rides along passes below.
const ARM: (f32, f32, f32) = (255.0, 185.0, 36.0);

/// Where it is after so many seconds. It jumps to another place all the time, as if it was looking for something.
fn arm_at(t: f32) -> Transform {
    const EACH: f32 = 1.6;
    let hub = at(ROAD, -HUB.0, OVER, HUB.1);
    let mid = at(ROAD, 0.0, 0.0, HUB.1);
    let (ahead, left) = ((at(ROAD, 0.0, 0.0, HUB.1 + 1.0) - mid).normalize(), (at(ROAD, -1.0, 0.0, HUB.1) - mid).normalize());
    let joint = hub + (left * 0.8 + ahead * 0.6) * ARM.0;
    let place = |n: f32| 0.14 + 0.46 * scatter(n as i32, 5);
    let (n, part) = ((t / EACH).floor(), (t / EACH).fract());
    let swing = place(n).lerp(place(n + 1.0), (part * 4.0).min(1.0).powi(2) * (3.0 - 2.0 * (part * 4.0).min(1.0)));
    let to = hub - joint;
    Transform::from_translation(joint).with_rotation(Quat::from_rotation_y((-to.z).atan2(to.x) - swing))
}

/// The disk around its own middle: stripes that show how it turns, and a hub.
fn disk() -> Shape {
    const PARTS: usize = 96;
    const RINGS: [f32; 7] = [44.0, 80.0, 116.0, 150.0, 176.0, 202.5, RADIUS];
    let p = |i: usize, r: f32, y: f32| {
        let a = i as f32 / PARTS as f32 * TAU;
        Vec3::new(a.cos() * r, y, -a.sin() * r)
    };
    let mut m = Shape::new();
    for i in 0..PARTS {
        for (k, w) in RINGS.windows(2).enumerate() {
            let color = if k == RINGS.len() - 2 { EDGE } else { DISK[(i / 2 + k / 2) % 2] };
            m.quad(p(i, w[0], 0.0), p(i, w[1], 0.0), p(i + 1, w[1], 0.0), p(i + 1, w[0], 0.0), color);
        }
        // What is written on it: bits in arcs, more of them further out.
        m.glowing();
        for (k, r) in [58.0f32, 66.0, 74.0, 90.0, 98.0, 106.0, 124.0, 132.0, 140.0, 156.0, 164.0].into_iter().enumerate() {
            if scatter(i as i32 / 7 + k as i32 * 20, 9) < 0.45 || scatter(i as i32, k as i32) < 0.25 {
                continue;
            }
            let q = |part: f32, r: f32| {
                let a = (i as f32 + part) / PARTS as f32 * TAU;
                Vec3::new(a.cos() * r, 0.03, -a.sin() * r)
            };
            m.quad(q(0.12, r), q(0.12, r + 3.2), q(0.88, r + 3.2), q(0.88, r), if k % 4 == 1 { CREAM } else { MINT });
        }
        m.lit();
        // Lines across, where a car and whoever stands beside it can both see them go by.
        if i % 2 == 0 {
            let a = (i as f32 + 0.5) / PARTS as f32 * TAU;
            let mut line = Shape::new();
            line.floor((186.0, RADIUS - 0.1), (-0.35, 0.35), 0.015, LINE);
            m.add(&line, Transform::from_rotation(Quat::from_rotation_y(a)));
        }
        m.quad(p(i, RADIUS, -THICK), p(i + 1, RADIUS, -THICK), p(i + 1, RADIUS, 0.0), p(i, RADIUS, 0.0), DARK);
    }
    m.column(Vec3::Y * -24.0, 23.9, (60.0, 60.0), 48, DARK);
    m.column(Vec3::ZERO, 12.0, (44.0, 40.0), 48, STEEL);
    m.glowing().column(Vec3::Y * 12.0, 0.6, (35.0, 35.0), 48, AMBER).lit();
    m.column(Vec3::Y * 12.0, 1.4, (33.0, 32.0), 48, WALL);
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU;
        m.column(Vec3::new(a.cos() * 26.0, 12.0, a.sin() * 26.0), 3.0, (4.0, 4.0), 6, DARK);
    }
    // Blocks that ride along, further in than the road.
    for i in 0..8 {
        let a = (i as f32 + 0.25) / 8.0 * TAU;
        let place = Transform::from_xyz(a.cos() * 176.0, 0.0, -a.sin() * 176.0).with_rotation(Quat::from_rotation_y(a));
        m.add(&tower(Vec3::new(9.0, 9.0 + 9.0 * (i % 3) as f32, 13.0), 900 + i), place);
    }
    m
}

/// A block of data that rides on the disk: two drawers of bits under a bright lid, which is what one knows it by.
fn block() -> Shape {
    let mut m = Shape::new();
    let (wide, long, lid) = (2.0 * BLOCK.0, 2.0 * BLOCK.1, 0.32);
    let each = (BLOCK_HIGH - lid) / 2.0;
    m.cube(Vec3::Y * (BLOCK_HIGH - lid) / 2.0, Vec3::new(wide - 0.3, BLOCK_HIGH - lid, long - 0.3), HEAD);
    for k in 0..2 {
        m.cube(Vec3::Y * (k as f32 + 0.45) * each, Vec3::new(wide, each * 0.8, long), CORAL);
    }
    m.glowing().cube(Vec3::Y * (BLOCK_HIGH - lid / 2.0), Vec3::new(wide + 0.2, lid, long + 0.2), CREAM).lit();
    m
}

/// Where one of them is `part` of a step after it was at `b`. Flat in the disk it is not there.
fn block_at(b: &Block, part: f32) -> Transform {
    let s = b.s + part * b.vs / TICK_RATE as f32;
    let up = b.up * b.up * (3.0 - 2.0 * b.up);
    Transform::from_translation(at(ROAD, b.x, OVER, s)).with_rotation(facing(ROAD, s, 0.0)).with_scale(if up > 0.0 { Vec3::new(1.0, up.max(0.03), 1.0) } else { Vec3::ZERO })
}

/// What is left of one that somebody drove through: its bits, thrown the way it was hit.
fn burst(air: &mut Puffs, place: Transform, fast: f32) {
    for k in 0..26 {
        let (way, turn, more) = (air.any_way(), air.chance() * PI, air.chance());
        air.throw(Puff {
            kind: puffs::Kind::Glint,
            at: place * (way * Vec3::new(0.9, 0.8, 0.9) + Vec3::Y),
            speed: place.rotation * (way * Vec3::new(5.0, 4.0, 5.0) + Vec3::new(0.0, 3.5, -fast)),
            rise: -9.0,
            drag: 0.9,
            span: 1.0 + 0.3 * more,
            size: (0.3, 0.2),
            color: [CORAL, CREAM, CORAL, 0xFFB79A][k % 4],
            solid: 1.0,
            turn,
            ..default()
        });
    }
}

/// The two lanes that come the other way, and how high and how deep a port is over them.
const SENT: (f32, f32) = (-11.15, -3.7);
const PORT: (f32, f32) = (6.2, 1.4);

/// A port: a flat arch on one post outside the road, with a sheet of light that is thin enough to see through.
/// Around the middle of the lanes it stands over, as seen by whoever comes.
fn port(lamps: bool) -> Shape {
    let mut m = Shape::new();
    let half = (SENT.1 - SENT.0) / 2.0;
    let post = -half - 3.4;
    m.cube(Vec3::new(post, (PORT.0 + LOW) / 2.0 - 3.0, 0.0), Vec3::new(2.0, PORT.0 - LOW + 6.0, PORT.1 + 0.4), DARK);
    m.cube(Vec3::new((post + half) / 2.0, PORT.0 + 0.7, 0.0), Vec3::new(half - post + 2.4, 1.4, PORT.1), WALL);
    // Its other end, which reaches down to nothing that anybody could drive into.
    m.cube(Vec3::new(half + 0.2, PORT.0 - 0.5, 0.0), Vec3::new(0.8, 1.0, PORT.1), WALL);
    if lamps {
        for lane in 0..2 {
            m.cube(Vec3::new(lane_x(lane) - (SENT.0 + half), PORT.0 + 0.7, PORT.1 / 2.0 + 0.1), Vec3::new(2.0, 0.9, 0.2), DARK);
        }
    }
    m.glowing();
    // The lowest edge of the arch, so that it is told from the dark behind it.
    m.cube(Vec3::new(0.2, PORT.0 - 0.06, 0.0), Vec3::new(2.0 * half + 0.4, 0.12, PORT.1 + 0.1), CREAM);
    for k in 0..8 {
        m.cube(Vec3::new(0.0, 0.45 + k as f32 * 0.75, 0.0), Vec3::new(2.0 * half, 0.13, 0.09), MINT);
    }
    m.lit();
    m
}

fn port_stands(s: f32) -> Transform {
    Transform::from_translation(at(ROAD, (SENT.0 + SENT.1) / 2.0, 0.0, s)).with_rotation(facing(ROAD, s, 0.0))
}

fn ports() -> Shape {
    let mut all = Shape::new();
    all.add(&port(false), port_stands(PORTS.0));
    all.add(&port(true), port_stands(PORTS.1));
    all
}

/// The light over a lane of the port that traffic comes out of, in front of its dark box.
fn lamp() -> Shape {
    let mut m = Shape::new();
    m.glowing().cube(Vec3::ZERO, Vec3::new(1.7, 0.6, 0.12), AMBER);
    m
}

fn lamp_at(lane: usize, on: bool) -> Transform {
    port_stands(PORTS.1) * Transform::from_xyz(lane_x(lane) - (SENT.0 + SENT.1) / 2.0, PORT.0 + 0.7, PORT.1 / 2.0 + 0.24).with_scale(if on { Vec3::ONE } else { Vec3::ZERO })
}

/// The light is on this long before something comes out (s), and that is seen in the cable from so far (m).
const WARNS: f32 = 2.0;
const SEEN: f32 = 60.0;

/// What is in the cable and about to come out, as pixels: one and a half cars' worth of them for anything.
fn pixels() -> Shape {
    const ROWS: [&str; 3] = [".####.", "######", "######"];
    let mut m = Shape::new();
    m.glowing();
    for (r, row) in ROWS.iter().enumerate() {
        for (c, _) in row.bytes().enumerate().filter(|(_, b)| *b == b'#') {
            for across in -1..=1 {
                let at = Vec3::new(across as f32 / 3.0, (2.5 - r as f32) / 3.0, (c as f32 - 2.5) / 6.0);
                m.cube(at, Vec3::new(0.24, 0.24, 0.12), MINT);
            }
        }
    }
    m
}

/// Everything that is in the cable right now and shows: where, how big, and how much of it is there yet. It is a
/// warning to whoever comes towards the port that it comes out of, and to nobody else: behind that port it would
/// lie on the disk in the way of those who drive there, and one drives through it.
fn sent(w: &World) -> Vec<(Body, f32, f32)> {
    if w.foot.map_or(w.car.s, |f| f.s) > PORTS.1 {
        return Vec::new();
    }
    let near = |b: &Body| {
        let out = b.s - b.half_length - PORTS.1;
        (out < SEEN).then(|| (1.0 - out / SEEN) * 6.0)
    };
    let all = (0..w.traffic.vehicles.len()).filter_map(|i| Some((w.sent(i)?, w.traffic.vehicles[i].kind.size().1)));
    all.filter_map(|(b, high)| Some((b, high, near(&b)?.clamp(0.0, 1.0)))).collect()
}

fn pixels_at(it: Option<&(Body, f32, f32)>) -> Transform {
    let Some((b, high, share)) = it else { return Transform::from_scale(Vec3::ZERO) };
    Transform::from_translation(at(ROAD, b.x, 0.0, b.s)).with_rotation(facing(ROAD, b.s, 0.0)).with_scale(Vec3::new(2.0 * b.half_width, *high, 2.0 * b.half_length) * *share)
}
/// More than this are never near the end of the cable at once.
const MOST_SENT: usize = 8;

/// Which of the two lights are on.
fn warned(w: &World) -> [bool; 2] {
    let mut on = [false; 2];
    for i in 0..w.traffic.vehicles.len() {
        let v = &w.traffic.vehicles[i];
        let Some(lane) = (0..2).find(|&lane| v.speed < 0.0 && (v.x - lane_x(lane)).abs() < 1.0) else { continue };
        let comes = w.sent(i).is_some_and(|b| b.s - b.half_length - PORTS.1 < WARNS * v.speed.abs());
        // And as long as it is under the arch.
        let under = w.vehicle(i).is_some_and(|b| (b.s - PORTS.1).abs() < b.half_length + 1.0);
        on[lane] |= comes || under;
    }
    on
}

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![Box::new(field), Box::new(ramps), Box::new(tracks), Box::new(memory), Box::new(clouds), Box::new(progress), Box::new(ports)];
    jobs.extend(place::build());
    jobs.extend((0..QUARTERS).map(|q| Box::new(move || towers(q)) as Box<dyn FnOnce() -> Shape + Send>));
    for i in 0..((LAST - FIRST) / 100.0) as usize {
        jobs.push(Box::new(move || road(FIRST + i as f32 * 100.0)));
    }
    build_all(jobs).into_iter().map(Piece::from).collect()
}

/// What is made by hand here, for `flicker`: the bug whole, as it stands and waits, and the ring when it is done.
#[cfg(test)]
pub fn samples() -> Vec<(&'static str, Shape)> {
    let (mood, mut whole) = (Mood::default(), bug());
    whole.add(&lids(), body_at(&mood, 1.0) * lids_at(&mood, 1.0));
    for i in 0..2 {
        whole.add(&antenna(), body_at(&mood, 1.0) * antenna_at(i, &mood, 1.0));
        whole.add(&pupil(if i == 0 { -1.0 } else { 1.0 }), body_at(&mood, 1.0) * pupil_at(i, &mood));
    }
    for i in 0..6 {
        whole.add(&leg(), leg_at(i, &mood, 1.0));
    }
    let mut ring = progress();
    ring.add(&loaded(), ring_stands());
    let mut all = vec![("bug", whole), ("block of data", block()), ("port", port(true)), ("ring", ring), ("disk", disk()), ("arm", arm()), ("tower of bits", tower(Vec3::new(20.0, 60.0, 18.0), 3)), ("memory", memory())];
    all.extend(place::samples());
    // Nobody sees what faces the ground.
    for (_, m) in &mut all {
        m.take(|f| f.way().y < -0.9);
    }
    all
}

/// How much of the hum of the disk there is to hear: all of it for whoever it carries.
pub fn hum(w: &World) -> f32 {
    if w.road != ROAD {
        return 0.0;
    }
    let (x, s) = w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s));
    ROAD.carry(x, s).map_or(0.0, |c| c / SPEED)
}

pub fn look() -> CourseLook {
    let palette = Palette {
        haze: tone(0x6CCFC9, 2100.0),
        haze_sun: tone(0xB9F5DC, 0.35),
        light: tone(0xF1FBFF, 0.0),
        shade: Vec4::new(0.46, 0.52, 0.80, 0.0),
        deep: Vec4::new(0.008, 0.016, 0.050, 0.0),
        bounce: Vec4::new(0.8, 1.3, 1.3, 0.0),
        rim: tone(0xD9FFF0, 0.4),
        gloss: tone(0x3C7FC4, 0.0),
        bands: [tone(0xC9F7DF, 0.0), tone(0x7FE0D0, 0.05), tone(0x45B5C8, 0.14), tone(0x3585C4, 0.29), tone(0x3560AE, 0.52)],
        rings: [tone(0xA5EBD8, 0.0), tone(0xD6FBEA, 0.0), tone(0xFFFFFF, 0.0)],
        cloud: tone(0xFFFFFF, 0.0),
        cloud_under: tone(0xBFE9EE, 0.0),
        hills: [tone(0x5DB3C4, 0.6), tone(0x4A93B8, 0.5), tone(0x3B78A8, 0.4)],
        land: Vec4::new(-0.10, 0.55, 0.0, 1.0),
        windows: tone(0xD9FFF0, 0.34),
        ..crate::quarry::look().palette
    }
    .with_sun(-1.2, 0.5, 0.01, 0.0);
    CourseLook { palette, light_from: Vec3::new(-6.0, 8.0, 4.0), sea: false, water: 0x36C2B8 }
}

/// What moves here.
#[derive(Component)]
pub enum Moving {
    Disk,
    Arm,
    /// The bug: its shell and head, and what moves on them, the left one first.
    Shell,
    Leg(usize),
    Antenna(usize),
    Lids,
    Pupil(usize),
    /// A part of the ring that is lit, from the top.
    Part(usize),
    /// A glyph of the number in it, and whether it is that of the tens, the ones or the sign.
    Glyph(usize, usize),
    Loading,
    Loaded,
    /// On which track, and how far along it at the start.
    Packet(usize, f32),
    /// Which of the blocks on the disk.
    Block(usize),
    /// The light over a lane of the port.
    Lamp(usize),
    /// One of the shapes in the cable.
    Sent(usize),
}

/// What all of it goes by in one picture: the step of the rules and what has passed since, the seconds, what the bug
/// feels, and how far the ring is.
#[derive(Clone, Copy, Default)]
struct Moment {
    clock: (u32, f32),
    t: f32,
    mood: Mood,
    load: Load,
}

/// The disk counts for the rules, so that one goes by their steps.
fn placed(it: &Moving, now: &Moment) -> Transform {
    let (t, mood, load) = (now.t, &now.mood, &now.load);
    let shown = |on: bool| if on { Vec3::ONE } else { Vec3::ZERO };
    match *it {
        Moving::Disk => {
            // It turns to the left, the way the road goes.
            let steps = (now.clock.0 % TURN) as f32 + now.clock.1;
            Transform::from_translation(at(ROAD, -HUB.0, OVER, HUB.1)).with_rotation(Quat::from_rotation_y(steps / TURN as f32 * TAU - heading(ROAD, HUB.1)))
        }
        Moving::Arm => arm_at(t),
        Moving::Shell => bug_stands() * body_at(mood, t),
        Moving::Leg(i) => bug_stands() * leg_at(i, mood, t),
        Moving::Antenna(i) => bug_stands() * body_at(mood, t) * antenna_at(i, mood, t),
        Moving::Lids => bug_stands() * body_at(mood, t) * lids_at(mood, t),
        Moving::Pupil(i) => bug_stands() * body_at(mood, t) * pupil_at(i, mood),
        Moving::Part(i) => ring_stands() * Transform::from_rotation(Quat::from_rotation_z(-(i as f32) / PARTS as f32 * TAU)).with_scale(shown(i < load.parts && !load.done)),
        Moving::Glyph(glyph, place) => glyph_at(load, place, glyph),
        Moving::Loading => ring_stands() * Transform::from_rotation(Quat::from_rotation_z(-t / LOADS * TAU)).with_scale(shown(!load.done)),
        Moving::Loaded => ring_stands().with_scale(shown(load.done)),
        Moving::Packet(lane, phase) => packet_at(lane, phase, t),
        // These go by what the world says: see `animate`.
        Moving::Block(_) | Moving::Lamp(_) | Moving::Sent(_) => Transform::from_scale(Vec3::ZERO),
    }
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let mut put = |it: Moving, mesh: Handle<Mesh>| {
        let place = placed(&it, &Moment::default());
        commands.spawn((tag.clone(), it, Mesh3d(mesh), MeshMaterial3d(ink.clone()), place)).id()
    };
    put(Moving::Disk, meshes.add(disk().build()));
    put(Moving::Arm, meshes.add(arm().build()));
    put(Moving::Shell, meshes.add(bug().build()));
    put(Moving::Lids, meshes.add(lids().build()));
    let (one, other) = (meshes.add(antenna().build()), meshes.add(leg().build()));
    for i in 0..2 {
        put(Moving::Antenna(i), one.clone());
        put(Moving::Pupil(i), meshes.add(pupil(if i == 0 { -1.0 } else { 1.0 }).build()));
    }
    for i in 0..6 {
        put(Moving::Leg(i), other.clone());
    }
    // These throw no shadow.
    let mut packets = Vec::new();
    let one = meshes.add(lit_part().build());
    packets.extend((0..PARTS).map(|i| put(Moving::Part(i), one.clone())));
    for g in 0..=10 {
        let one = meshes.add(glyph(g).0.build());
        // No number begins with a zero.
        let places: &[usize] = if g == 10 { &[2] } else if g == 0 { &[1] } else { &[0, 1] };
        packets.extend(places.iter().map(|&place| put(Moving::Glyph(g, place), one.clone())));
    }
    packets.push(put(Moving::Loading, meshes.add(loading().build())));
    packets.push(put(Moving::Loaded, meshes.add(loaded().build())));
    let one = meshes.add(packet().build());
    for (lane, points) in lanes().iter().enumerate() {
        let many = points.len() / 28 + 1;
        packets.extend((0..many).map(|i| put(Moving::Packet(lane, (i as f32 + scatter(lane as i32, i as i32) * 0.7) / many as f32), one.clone())));
    }
    let one = meshes.add(block().build());
    for i in 0..blocks(0).count() {
        put(Moving::Block(i), one.clone());
    }
    let one = meshes.add(lamp().build());
    packets.extend((0..2).map(|lane| put(Moving::Lamp(lane), one.clone())));
    let one = meshes.add(pixels().build());
    packets.extend((0..MOST_SENT).map(|k| put(Moving::Sent(k), one.clone())));
    for it in packets {
        commands.entity(it).insert(NotShadowCaster);
    }
}

pub fn animate(game: Res<Game>, mut things: Query<(&Moving, &mut Transform)>, mut air: ResMut<Puffs>, mut play: MessageWriter<Play>, mut gone: Local<u64>, mut aside: Local<Aside<u64>>) {
    aside.turn(game.film.take(), &mut gone);
    let w = &game.world;
    if w.road != ROAD || game.paused {
        return;
    }
    let now = clock(w);
    let all: Vec<Block> = blocks(now.0).collect();
    let burst_now = all.iter().filter(|b| w.is_burst(b)).fold(0_u64, |bits, b| bits | 1 << b.number);
    for b in all.iter().filter(|b| burst_now & !*gone & 1 << b.number != 0 && (b.s - w.car.s).abs() < 400.0) {
        // By whoever is there, or by something that the disk took along.
        let fast = if (b.s - w.car.s).abs() < 12.0 { w.car.velocity_s() * 0.55 } else { 0.0 };
        burst(&mut air, block_at(b, now.1), fast);
        // A film has its own sound.
        if !game.film.is_rolling() {
            let (side, loud) = shows::heard(b.x - w.car.x, b.s - w.car.s);
            play.write(Play(shots::bits().placed(side, loud)));
        }
    }
    *gone = burst_now;
    let (coming, lit) = (sent(w), warned(w));
    let moment = Moment { clock: now, t: w.time, mood: mood(w), load: load(w) };
    for (it, mut t) in &mut things {
        t.set_if_neq(match *it {
            Moving::Block(i) if w.is_burst(&all[i]) => Transform::from_scale(Vec3::ZERO),
            Moving::Block(i) => block_at(&all[i], now.1),
            Moving::Lamp(lane) => lamp_at(lane, lit[lane]),
            Moving::Sent(k) => pixels_at(coming.get(k)),
            _ => placed(it, &moment),
        });
    }
}
