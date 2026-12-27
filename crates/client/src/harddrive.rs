//! Hard Drive: through an old computer and over its spinning disk.
//!
//! Everything in here is made of data: towers are stacks of bits, clouds and the bug are made of pixels, and what lies on
//! the ground are the tracks that it all runs along. It is the hour in which the power goes on: cobalt with light of mint,
//! and amber for what matters. Where everything is stands in `sim::harddrive`.

use std::f32::consts::TAU;

use bevy::prelude::*;
use sim::{
    HALF_ROAD, Mode, Road,
    harddrive::{BUG, CRUMBS, HUB, OFF, ON, RADIUS, RAMPS, TURN},
    studio::{SIDES, floor},
};

use crate::{
    Game,
    airport::jet::clock,
    art::{Ink, Palette, Rgb, Shape, build_all, scatter, tone},
    courses::{CourseLook, Piece},
    crowd::Seat,
    lettering::Face,
    scene::{self, Ground},
    signs::write,
    track::{at, facing, heading},
};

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
    let flat = |x: f32, s: f32| {
        let p = at(ROAD, x, 0.0, s);
        Vec2::new(p.x, p.z)
    };
    for side in [-1.0f32, 1.0] {
        for k in 0..6 {
            let mut out = 30.0 + k as f32 * 5.0;
            for i in 0..190 {
                let s = -500.0 + i as f32 * 20.0;
                // The disk has the land on its left for itself.
                if side < 0.0 && s > 1300.0 && s < 2150.0 {
                    continue;
                }
                let turns = scatter(i / 9, side as i32) - 0.5;
                let to = if i % 9 == 4 { (out + turns.signum() * 20.0).clamp(30.0 + k as f32 * 5.0, 75.0 + k as f32 * 5.0) } else { out };
                run(flat(side * out, s), flat(side * to, s + 20.0), 1.3, TRACK[usize::from(k % 3 == 2)]);
                out = to;
            }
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

/// How far everything has got: a ring over the end of the road that fills up.
fn progress() -> Shape {
    const PARTS: usize = 40;
    let mut m = Shape::new();
    let p = |i: f32, r: f32, z: f32| {
        // From the top, clockwise.
        let a = TAU / 4.0 - i / PARTS as f32 * TAU;
        Vec3::new(a.cos() * r, a.sin() * r, z)
    };
    for i in 0..PARTS {
        let on = i < 36;
        let (a, b) = (i as f32 + 0.12, i as f32 + 0.88);
        let (inner, outer) = (118.0, 160.0);
        if on { m.glowing() } else { m.lit() };
        m.quad(p(b, inner, 6.0), p(b, outer, 6.0), p(a, outer, 6.0), p(a, inner, 6.0), if on { AMBER } else { TOWER[0] });
        m.lit();
        for (r, out) in [(inner, false), (outer, true)] {
            let (q, w) = if out { (a, b) } else { (b, a) };
            m.quad(p(q, r, 6.0), p(w, r, 6.0), p(w, r, -14.0), p(q, r, -14.0), 0xC98A45);
        }
    }
    m.glowing();
    write(&mut m, Face::Fat, "99%", Vec3::Z * 6.0, 74.0, 210.0, CREAM);
    let mut all = Shape::new();
    stand(&mut all, &m, 0.0, 178.0, 3560.0);
    all
}

/// What one jumps under: a bug, in pixels as big as cars.
fn bug() -> Shape {
    const ROWS: [&str; 9] = [
        "..#..........#..",
        "...#........#...",
        ".....oooooo.....",
        "...oodooooodoo..",
        "..oooooddooooo..",
        ".wwwwooddoowwww.",
        ".wkkwooddoowkkw.",
        "owkkwoooooowkkwo",
        "..dddddddddddd..",
    ];
    let mut m = Shape::new();
    let high = (BUG.top - BUG.under) / 7.0;
    for (r, row) in ROWS.iter().enumerate() {
        // It gets shorter towards the top, like a beetle.
        let deep = [2.0, 2.0, 22.0, 30.0, 37.0, 40.0, 41.0, 41.0, 38.0][r];
        for (c, b) in row.bytes().enumerate() {
            let color = match b {
                b'o' => CORAL,
                b'd' => 0x7C3A5E,
                b'w' => CREAM,
                b'k' | b'#' => DARK,
                _ => continue,
            };
            let (x, y) = ((c as f32 - 7.5) * 2.15, BUG.under + (8.5 - r as f32) * high);
            let front = if matches!(b, b'w' | b'k') { 0.5 } else { 0.0 };
            m.cube(Vec3::new(x, y, front / 2.0), Vec3::new(2.15, high, deep + front), color);
        }
    }
    for i in 0..6 {
        let (side, z) = (if i % 2 == 0 { -1.0 } else { 1.0 }, (i / 2) as f32 * 14.0 - 14.0);
        m.cube(Vec3::new(side * 18.6, BUG.under + 1.0, z), Vec3::new(5.0, 2.2, 2.2), DARK);
        m.cube(Vec3::new(side * 20.4, BUG.under / 2.0 - 4.0, z), Vec3::new(2.2, BUG.under + 9.0, 2.2), DARK);
    }
    let mid = (BUG.from + BUG.to) / 2.0;
    let mut all = Shape::new();
    all.add(&m, Transform::from_translation(at(ROAD, 0.0, 0.0, mid)).with_rotation(facing(ROAD, mid, 0.0)));
    all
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
    m.column(Vec3::Y * -24.0, 24.0, (60.0, 60.0), 48, DARK);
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

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![Box::new(field), Box::new(ramps), Box::new(bug), Box::new(tracks), Box::new(memory), Box::new(clouds), Box::new(progress)];
    jobs.extend((0..QUARTERS).map(|q| Box::new(move || towers(q)) as Box<dyn FnOnce() -> Shape + Send>));
    for i in 0..((LAST - FIRST) / 100.0) as usize {
        jobs.push(Box::new(move || road(FIRST + i as f32 * 100.0)));
    }
    build_all(jobs).into_iter().map(Piece::from).collect()
}

/// Nobody is here yet.
pub fn crowd() -> Vec<Vec<Seat>> {
    Vec::new()
}

pub fn finish(mode: Mode) -> Shape {
    if mode == Mode::Golf { scene::green(-HALF_ROAD - 1.5) } else { scene::race_finish() }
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

#[derive(Component)]
pub struct Disk;

/// `steps` since the start.
fn turned(steps: f32) -> Transform {
    // It turns to the left, the way the road goes.
    Transform::from_translation(at(ROAD, -HUB.0, OVER, HUB.1)).with_rotation(Quat::from_rotation_y(steps / TURN as f32 * TAU - heading(ROAD, HUB.1)))
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    commands.spawn((tag, Disk, Mesh3d(meshes.add(disk().build())), MeshMaterial3d(ink.clone()), turned(0.0)));
}

pub fn animate(game: Res<Game>, mut disk: Query<&mut Transform, With<Disk>>) {
    if game.world.road != ROAD || game.paused {
        return;
    }
    let (tick, part) = clock(&game.world);
    for mut t in &mut disk {
        *t = turned((tick % TURN) as f32 + part);
    }
}
