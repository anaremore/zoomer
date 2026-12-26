//! The mountain, the road down it, and what keeps the cars on that.

use std::sync::LazyLock;

use bevy::prelude::*;
use sim::{COURSE_LENGTH, HALF_ROAD, downhill::RAMPS, studio::{SIDES, floor}};

use super::{AMBER, BEAM, BLUE, CREAM, ORANGE, PAINT, ROAD, SNOW, STRAW, TWINE, rand, there, v};
use crate::{
    art::{Rgb, Shape, build_all},
    courses::{Less, Piece},
    track::{at, facing},
};

pub const FIRST: f32 = -500.0;
pub const LAST: f32 = 3500.0;
/// The strips along the road reach this far, and the coarse mountain goes on from there.
const STRIP: f32 = 58.0;
/// So long is every face of them.
const ROW: f32 = 10.0;
/// The mountain is made of squares of this size, so many to a piece.
const CELL: f32 = 30.0;
const TILE: i32 = 9;
/// How far it goes on either side.
const REACH: f32 = 760.0;
/// The bottom of the valley.
const VALLEY: f32 = -706.0;

const MEADOW: [Rgb; 3] = [0x9CCB57, 0x8EC04E, 0xA9D364];
const MOWN: [Rgb; 2] = [0xA6D45C, 0x93C650];
const ROCK: [Rgb; 2] = [0xB4AFB4, 0xA29CA8];
const TAR: [Rgb; 2] = [0x9893A6, 0x928DA1];

// ---------------------------------------------------------------- The mountain

/// Places on the road, how high it is there, and which way right is.
static TRACK: LazyLock<Vec<(Vec2, f32, Vec2)>> = LazyLock::new(|| {
    (0..=((LAST - FIRST) / 20.0) as i32)
        .map(|i| {
            let s = FIRST + i as f32 * 20.0;
            let p = at(ROAD, 0.0, 0.0, s);
            (p.xz(), p.y, (facing(ROAD, s, 0.0) * Vec3::X).xz())
        })
        .collect()
});

/// How high the mountain is at a place in the world, and how far that is from the road. It rises to the left of the
/// road and falls to the right, as far as the road's bends let it.
fn land(p: Vec2) -> (f32, f32) {
    let (mut sum, mut high, mut side, mut near) = (0.0, 0.0, 0.0, f32::MAX);
    for &(q, y, right) in TRACK.iter() {
        let off = p - q;
        let d2 = off.length_squared();
        let w = 1.0 / (d2 + 60.0).powi(3);
        near = near.min(d2);
        sum += w;
        high += w * y;
        side += w * off.dot(right);
    }
    let (base, near) = (high / sum, near.sqrt());
    let side = side / sum / near.max(20.0);
    let out = (near - 16.0).max(0.0);
    let waves = (p.x / 71.0).sin() * (p.y / 87.0 + 1.0).cos() * 15.0 + (p.x / 29.0 + p.y / 41.0).sin() * 4.0;
    let rugged = (out / 110.0).min(1.0);
    let up = 0.20 * out + 0.00075 * out * out;
    let down = -0.10 * out + 0.00016 * out * out;
    // The far wall of the valley begins behind the last house.
    let share = (side * 1.6).clamp(-1.0, 1.0) * 0.5 + 0.5;
    let peaks = ((p.x / 143.0).sin() * (p.y / 171.0).cos()).abs() * 90.0 * ((out - 260.0) / 260.0).clamp(0.0, 1.0);
    let y = base + (up + peaks) * (1.0 - share) + down * share + waves * rugged;
    (y.max(VALLEY + 2.0), near)
}

/// How high the ground beside the road is as it is drawn, seen from the road at that place. Between the corners of
/// its faces that is up to meters from where the mountain would be, and whatever stands there would float or sink in.
pub fn beside(x: f32, s: f32) -> f32 {
    let row = |s: f32| {
        let line = edges(x.signum(), s);
        let k = line.iter().rposition(|q| q.0.abs() <= x.abs()).unwrap_or(0).min(line.len() - 2);
        let (a, b) = (line[k], line[k + 1]);
        let t = ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        (a.1 + (b.1 - a.1) * t, if x.abs() < line[0].0.abs() { 0.0 } else { 1.0 })
    };
    let from = (s / ROW).floor() * ROW;
    let (a, b) = (row(from), row(from + ROW));
    let p = at(ROAD, x, 0.0, s);
    ((a.0 + (b.0 - a.0) * (s - from) / ROW) * a.1).max(coarse(p.xz()) - p.y)
}

/// Where the meadow has its corners on that side at this place: across, and how high.
fn edges(side: f32, s: f32) -> [(f32, f32); 6] {
    // The inside of a bend runs out of room.
    let most = if ROAD.curvature(s) * side > 0.001 { 0.86 / ROAD.curvature(s).abs() } else { 999.0 };
    [13.4, 17.0, 23.0, 32.0, 44.0, STRIP].map(|x: f32| {
        let x = side * x.min(most);
        (x, slope(x, s) - if x.abs() > 13.4 { 0.06 } else { 0.0 })
    })
}

/// How high the coarse mountain is drawn there: see `tile`. Far below where it isn't.
fn coarse(q: Vec2) -> f32 {
    let cell = (q / CELL).floor();
    let (u, w) = ((q / CELL - cell).x, (q / CELL - cell).y);
    let [a, b, c, d] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(i, k)| corner((cell + Vec2::new(i, k)) * CELL));
    if [a, b, c, d].iter().all(|c| c.1 < STRIP - 6.0) {
        return f32::MIN;
    }
    if u + w > 1.0 { c.0 + (1.0 - u) * (d.0 - c.0) + (1.0 - w) * (b.0 - c.0) } else { a.0 + u * (b.0 - a.0) + w * (d.0 - a.0) }
}

/// A corner of the coarse mountain, and how far it is from the road. It lies below the strips along the road where both are.
fn corner(q: Vec2) -> (f32, f32) {
    let (y, near) = land(q);
    (if near < STRIP + CELL { y - 1.4 } else { y }, near)
}

/// The mountain beside the road, before it is made of faces.
fn slope(x: f32, s: f32) -> f32 {
    let p = at(ROAD, x, 0.0, s);
    let t = ((x.abs() - 15.0) / (STRIP - 15.0)).clamp(0.0, 1.0);
    (land(p.xz()).0 - p.y) * t * t * (3.0 - 2.0 * t)
}

/// A pine with three skirts.
pub fn pine(m: &mut Shape, p: Vec3, size: f32, seed: i32) {
    let color = [0x3F8F63, 0x4C9C62, 0x35805F, 0x5BA765][(rand(seed, 3) * 3.99) as usize];
    m.rod(p - Vec3::Y * (1.5 + size), p + Vec3::Y * 1.4 * size, 0.22 * size, 5, BEAM);
    for i in 0..3 {
        let k = i as f32;
        let from = m.count();
        let base = p + Vec3::Y * (1.1 + k * 1.75) * size;
        m.column(base, (3.1 - k * 0.35) * size, ((2.0 - k * 0.48) * size, 0.0), 7, color);
        // Rounder light on it than its faces have.
        let c = base + Vec3::Y * 0.2 * size;
        m.bend(from, |q| (q - c) * v(1.0, 0.45, 1.0));
    }
}

fn tile(tx: i32, tz: i32) -> Shape {
    let mut m = Shape::new();
    let from = v(tx as f32, 0.0, tz as f32) * CELL * TILE as f32;
    let p = |i: i32, k: i32| {
        let q = Vec2::new(from.x + i as f32 * CELL, from.z + k as f32 * CELL);
        let (y, near) = corner(q);
        (v(q.x, y, q.y), near)
    };
    for k in 0..TILE {
        for i in 0..TILE {
            let c = [p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1)];
            let near = c.iter().map(|c| c.1).fold(f32::MAX, f32::min);
            let far = c.iter().map(|c| c.1).fold(0.0, f32::max);
            if far < STRIP - 6.0 || near > REACH {
                continue;
            }
            let seed = tx * 977 + tz * 131 + i * 17 + k;
            for (n, [a, b, d]) in [[c[3].0, c[2].0, c[1].0], [c[3].0, c[1].0, c[0].0]].into_iter().enumerate() {
                let steep = (b - a).cross(d - a).normalize().y;
                // Where trees end, stone begins, and then snow.
                let above = (a.y + b.y + d.y) / 3.0 - nearest_height((a + b + d) / 3.0) + (rand(seed, n as i32) - 0.5) * 34.0;
                let color = match above {
                    h if h > 205.0 => SNOW,
                    h if h > 125.0 || steep < 0.66 => ROCK[(rand(seed, 5 + n as i32) * 1.99) as usize],
                    _ => MEADOW[(rand(seed, 7 + n as i32) * 2.99) as usize],
                };
                m.tri(a, b, d, color);
            }
            for n in 0..3 {
                let (u, w) = (rand(seed, 20 + n), rand(seed, 30 + n));
                let q = c[0].0.lerp(c[1].0, u).lerp(c[3].0.lerp(c[2].0, u), w);
                let (y, near) = land(q.xz());
                let woods = (q.x / 97.0).sin() + (q.z / 71.0).cos() + rand(seed, 40 + n) * 1.2;
                if near > STRIP + 6.0 && woods > 0.65 && y - nearest_height(q) < 105.0 && y > VALLEY + 4.0 {
                    // The lowest branches stay out of the slope.
                    let steep = [Vec2::X, Vec2::Y].map(|d| coarse(q.xz() + d * 2.0) - coarse(q.xz() - d * 2.0));
                    let (size, rise) = (1.9 + rand(seed, 50 + n) * 1.5, steep[0].hypot(steep[1]) / 4.0);
                    let up = (rise * 2.0 - 0.8).max(0.0) * size;
                    pine(&mut m, v(q.x, coarse(q.xz()) + up, q.z), size, seed + n);
                }
            }
        }
    }
    m
}

/// How high the road is that is closest.
fn nearest_height(p: Vec3) -> f32 {
    let away = |q: &&(Vec2, f32, Vec2)| q.0.distance_squared(p.xz());
    TRACK.iter().min_by(|a, b| away(a).total_cmp(&away(b))).map_or(0.0, |q| q.1)
}

/// The valley under everything, with a lake in it, and the mountains on the other side.
fn valley() -> Shape {
    let mut m = Shape::new();
    let end = at(ROAD, 0.0, 0.0, COURSE_LENGTH);
    let (low, high) = (end - 5200.0, end + 5200.0);
    m.floor((low.x, high.x), (low.z, high.z), VALLEY, 0x94C46A);
    let on = facing(ROAD, COURSE_LENGTH, 0.0);
    let base = v(end.x, VALLEY, end.z);
    // Fields, and a lake that shows how deep down all of this is.
    for i in 0..46 {
        let (x, z) = ((rand(i, 1) - 0.4) * 2600.0, 420.0 - rand(i, 2) * 2400.0);
        let (w, d) = (60.0 + rand(i, 3) * 120.0, 50.0 + rand(i, 4) * 90.0);
        let c = [0xB9D66E, 0xD9D27A, 0x7DB45C, 0xE4C76A][i as usize % 4];
        let p = |dx: f32, dz: f32| base + on * v(x + dx * w, 0.25 + i as f32 * 0.02, z + dz * d);
        if x.abs() > 170.0 + w || z < -560.0 - d {
            m.quad(p(-1.0, 1.0), p(1.0, 1.0), p(1.0, -1.0), p(-1.0, -1.0), c);
        }
    }
    let p = |k: usize, r: f32| {
        let a = k as f32 / 22.0 * std::f32::consts::TAU;
        base + on * v(420.0 + a.cos() * 300.0 * r * (1.0 + 0.14 * (a * 3.0).sin()), 1.6 + (1.0 - r), -620.0 - a.sin() * 190.0 * r)
    };
    let middle = base + on * v(420.0, 1.9, -620.0);
    for k in 0..22 {
        m.quad(p(k, 1.0), p(k + 1, 1.0), p(k + 1, 0.93), p(k, 0.93), CREAM);
        m.tri(middle, p(k, 0.93), p(k + 1, 0.93), 0x5CB4D8);
    }
    // Peaks all around, the nearer ones to the sides.
    for i in 0..26 {
        let a = -1.75 + 3.5 * i as f32 / 25.0;
        let far = 2300.0 + rand(i, 8) * 700.0;
        let tall = 620.0 + rand(i, 9) * 520.0;
        let c = base + on * (Quat::from_rotation_y(-a) * v(0.0, 0.0, -far));
        peak(&mut m, c, tall, 420.0 + rand(i, 10) * 260.0, i);
    }
    m
}

/// A mountain: a summit from which ridges run down with gullies between them, and shoulders that lean on it.
fn peak(m: &mut Shape, c: Vec3, tall: f32, wide: f32, seed: i32) {
    massif(m, c, tall, wide, seed, 9);
    for side in [-1.0f32, 1.0] {
        let r = |n: i32| rand(seed * 17 + side as i32, n);
        let away = v(side * wide * (0.55 + 0.3 * r(1)), 0.0, (r(2) - 0.5) * wide * 0.7);
        massif(m, c + facing(ROAD, COURSE_LENGTH, 0.0) * away, tall * (0.42 + 0.28 * r(3)), wide * (0.5 + 0.2 * r(4)), seed * 3 + side as i32 + 200, 7);
    }
}

fn massif(m: &mut Shape, c: Vec3, tall: f32, wide: f32, seed: i32, ridges: usize) {
    // How high each ring is, how far out its ridges and its gullies.
    const RINGS: [(f32, f32, f32); 6] = [(-0.02, 1.25, 1.0), (0.24, 0.84, 0.60), (0.46, 0.57, 0.38), (0.66, 0.35, 0.21), (0.84, 0.17, 0.10), (1.0, 0.0, 0.0)];
    const STONE: [Rgb; 3] = [0x8C99C0, 0x9AA7CB, 0x7F8CB4];
    let count = ridges * 2;
    let r = |k: usize, n: usize| rand(seed * 31 + (k % count) as i32, n as i32);
    let p = |k: usize, ring: usize| {
        let (up, ridge, gully) = RINGS[ring];
        let a = (k as f32 + (r(k, 9) - 0.5) * 0.5 * (ring < 5) as i32 as f32) / count as f32 * std::f32::consts::TAU;
        let out = if k % 2 == 0 { ridge * (0.82 + 0.4 * r(k, 1)) } else { gully * (0.85 + 0.3 * r(k, 1)) } * (0.9 + 0.2 * r(k, ring + 20));
        // Some ridges end in a step before they drop.
        let up = up + if ring > 0 && ring < 5 { (r(k, ring + 30) - 0.5) * if k % 2 == 0 { 0.13 } else { 0.05 } } else { 0.0 };
        c + v(a.cos(), 0.0, -a.sin()) * wide * out + Vec3::Y * tall * up
    };
    for k in 0..count {
        for ring in 0..5 {
            let q = [p(k, ring), p(k + 1, ring), p(k + 1, ring + 1), p(k, ring + 1)];
            // Snow lies deep in some gullies, and ridges are blown clear.
            let snow = ring as f32 + r(k / 2, 4) * 1.5 + if k % 2 == 0 { 0.0 } else { 0.35 };
            let color = |n: i32| {
                if snow > 3.0 { if rand(seed + k as i32, n + ring as i32) > 0.4 { SNOW } else { 0xE4EBF8 } }
                else if ring == 0 { [0x7FA08E, 0x89AA92][k % 2] }
                else { STONE[(k + ring + n as usize) % 3] }
            };
            if ring == 4 {
                m.tri(q[0], q[1], q[2], color(0));
            } else {
                m.tri(q[0], q[1], q[2], color(0));
                m.tri(q[0], q[2], q[3], color(1));
            }
        }
    }
}

// -------------------------------------------------------------------- The road

fn cuts(from: f32, to: f32) -> Vec<f32> {
    let mut all: Vec<f32> = (0..=((to - from) / 5.0) as i32).map(|i| from + i as f32 * 5.0).collect();
    all.extend(RAMPS.iter().flat_map(|r| [r.lip - r.long, r.lip + r.back]).filter(|s| (from..to).contains(s)));
    all.sort_by(f32::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    all
}

fn strip(m: &mut Shape, x: (f32, f32), y: f32, (a, b): (f32, f32), color: Rgb) {
    let p = |x: f32, s: f32| at(ROAD, x, y, s);
    m.quad(p(x.0, a), p(x.1, a), p(x.1, b), p(x.0, b), color);
}

fn road(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    for w in cuts(from, to).windows(2) {
        let ab @ (a, b) = (w[0], w[1]);
        let mid = (a + b) / 2.0;
        let row = (mid / 5.0).floor() as i32;
        let which = row.rem_euclid(2) as usize;
        let bend = ROAD.curvature(mid);
        for side in [-1.0f32, 1.0] {
            let mut on = |x0: f32, x1: f32, color: Rgb| strip(&mut m, if side > 0.0 { (x0, x1) } else { (-x1, -x0) }, 0.0, ab, color);
            on(3.85, 7.3, TAR[which]);
            on(7.3, 7.5, if which == 0 { CREAM } else { TAR[which] });
            on(7.5, 10.7, TAR[which]);
            // Painted curbs where it matters.
            let curb = if bend.abs() > 0.004 { if which == 0 { ORANGE } else { CREAM } } else { CREAM };
            on(10.7, 11.3, curb);
            on(11.3, 13.4, MOWN[(row.div_euclid(2)).rem_euclid(2) as usize]);
        }
        let ramp = RAMPS.iter().any(|r| mid > r.lip - r.long && mid < r.lip + r.back);
        if !ramp {
            strip(&mut m, (-3.55, 3.55), 0.0, ab, TAR[which]);
        }
        for x in [(-3.85, -3.55), (3.55, 3.85)] {
            strip(&mut m, x, 0.0, ab, if which == 0 && !ramp { CREAM } else { TAR[which] });
        }
    }
    // The meadow beside it, in rows as long as a mower likes them.
    let steps = ((to - from) / ROW) as i32;
    for side in [-1.0f32, 1.0] {
        let line: Vec<Vec<Vec3>> = (0..=steps).map(|i| {
            let s = from + i as f32 * ROW;
            edges(side, s).map(|(x, y)| at(ROAD, x, y, s)).to_vec()
        }).collect();
        for (i, w) in line.windows(2).enumerate() {
            for k in 0..w[0].len() - 1 {
                let seed = (from / 10.0) as i32 + i as i32;
                let color = if k == 0 { MOWN[seed.rem_euclid(2) as usize] } else { MEADOW[(rand(seed, k as i32 + if side > 0.0 { 9 } else { 0 }) * 2.99) as usize] };
                let (a, b, c, d) = (w[0][k], w[0][k + 1], w[1][k + 1], w[1][k]);
                if side > 0.0 { m.quad(a, b, c, d, color) } else { m.quad(b, a, d, c, color) };
            }
        }
    }
    marks(&mut m, from, to);
    m
}

/// What is painted on the road.
fn marks(m: &mut Shape, from: f32, to: f32) {
    let here = |s: f32| (from..to).contains(&s);
    // Arrows down, as if anybody had a choice.
    for s in [20.0, 60.0, 675.0, 715.0, 1610.0, 1645.0, 2590.0, 2640.0] {
        if here(s) {
            let p = |x: f32, ds: f32| at(ROAD, x, PAINT, s + ds);
            m.quad(p(-2.2, 0.0), p(0.0, 2.6), p(0.0, 4.2), p(-2.2, 1.6), CREAM);
            m.quad(p(0.0, 2.6), p(2.2, 0.0), p(2.2, 1.6), p(0.0, 4.2), CREAM);
        }
    }
    // Black lines before the tight ones, from those who found out late.
    for (s, x) in [(232.0, 5.2), (428.0, -4.4), (1150.0, 6.0), (1362.0, -5.6), (2142.0, 4.6), (2350.0, -6.2)] {
        for dx in [0.0, 1.45] {
            for k in 0..5 {
                let s = s + k as f32 * 5.0;
                if here(s) {
                    let p = |x: f32, s: f32| at(ROAD, x, PAINT, s);
                    let (a, b) = (x + dx + (k as f32 * 0.5).sin() * 0.4, x + dx + ((k + 1) as f32 * 0.5).sin() * 0.4);
                    m.quad(p(a, s), p(a + 0.24, s), p(b + 0.24, s + 5.0), p(b, s + 5.0), 0x6F6A80);
                }
            }
        }
    }
}

/// The two ramps, as the rules know them, of planks.
fn ramps() -> Shape {
    let mut m = Shape::new();
    let columns = 12;
    let across: Vec<f32> = (0..=columns).map(|i| -SIDES.1 + 2.0 * SIDES.1 * i as f32 / columns as f32).collect();
    for r in &RAMPS {
        let up = (0..=20).map(|k| r.lip - r.long + r.long * k as f32 / 20.0);
        let down = (1..=5).map(|k| r.lip + r.back * k as f32 / 5.0);
        let along: Vec<f32> = up.chain(down).collect();
        for (n, w) in along.windows(2).enumerate() {
            for c in across.windows(2) {
                // Just above the road, which goes on underneath at the sides.
                let p = |x: f32, s: f32| at(ROAD, x, floor(ROAD, x, s) + 0.02, s);
                let x = (c[0] + c[1]) / 2.0;
                let color = match n {
                    _ if w[1] > r.lip + 0.1 => BEAM,
                    _ if x.abs() > SIDES.0 => if n % 4 < 2 { BLUE } else { CREAM },
                    n if n % 2 == 0 => 0xE2B57A,
                    _ => 0xD6A567,
                };
                m.quad(p(c[0], w[0]), p(c[1], w[0]), p(c[1], w[1]), p(c[0], w[1]), color);
            }
        }
        let mut s = r.lip - r.long + 3.0;
        while s + 4.4 < r.lip {
            for i in 0..4 {
                for side in [-1.0f32, 1.0] {
                    let (a, b) = (i as f32 * 0.5, (i + 1) as f32 * 0.5);
                    let p = |x: f32, ds: f32| {
                        let s = s + ds + (2.0 - x) * 0.95;
                        at(ROAD, side * x, floor(ROAD, x, s) + 0.045, s)
                    };
                    if side > 0.0 { m.quad(p(a, 0.0), p(b, 0.0), p(b, 1.3), p(a, 1.3), ORANGE) } else { m.quad(p(b, 0.0), p(a, 0.0), p(a, 1.3), p(b, 1.3), ORANGE) };
                }
            }
            s += 5.0;
        }
    }
    m
}

/// One big bale with two strings around it, its middle on the ground at the origin.
pub fn bale(m: &mut Shape, c: Vec3, (w, h, l): (f32, f32, f32)) {
    m.cube(c + Vec3::Y * h / 2.0, v(w, h, l), STRAW);
    for k in [-0.27, 0.27] {
        if w > l {
            m.cube(c + v(w * k, h / 2.0, 0.0), v(0.09, h + 0.04, l + 0.04), TWINE);
        } else {
            m.cube(c + v(0.0, h / 2.0, l * k), v(w + 0.04, h + 0.04, 0.09), TWINE);
        }
    }
}

/// Straw around the bends, and a fence or a wall where nobody should need more than that.
fn barriers(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    let mut s = from;
    while s < to - 0.1 {
        let mid = s + 2.5;
        let k = (s / 5.0).round() as i32;
        let soft = [-20.0, 0.0, 20.0].iter().any(|d| ROAD.curvature(mid + d).abs() > 0.004);
        for side in [-1.0f32, 1.0] {
            let mut it = Shape::new();
            if soft {
                for (n, z) in [-1.25f32, 1.25].into_iter().enumerate() {
                    let off = rand(k * 2 + n as i32, 1) * 0.12;
                    bale(&mut it, v(0.62 + off, 0.0, z), (1.1, 0.95, 2.36));
                    // Some of them higher, and some with paint on, for the television.
                    if rand(k * 2 + n as i32, 2) < 0.55 {
                        bale(&mut it, v(0.68 + off, 0.95, z), (0.95, 0.8, 2.1));
                    }
                }
                if k.rem_euclid(3) == 0 {
                    it.cube(v(0.04, 0.5, 0.0), v(0.06, 0.66, 4.6), [BLUE, ORANGE, AMBER][(k / 3).rem_euclid(3) as usize]);
                }
            } else {
                super::verge::fence(&mut it, side, s);
            }
            // It lies on the slope like the road.
            let place = Transform::from_translation(at(ROAD, side * HALF_ROAD, 0.0, mid)).with_rotation(crate::track::lying(ROAD, mid, 0.0));
            m.add(&it, if side > 0.0 { place } else { place * Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI)) });
        }
        s += 5.0;
    }
    m
}

/// Trees, bushes, flowers and stones on the meadow beside the road.
fn meadow(from: f32) -> Shape {
    let mut m = Shape::new();
    let k = (from / 100.0) as i32;
    for i in 0..34 {
        let r = |n: i32| rand(k * 61 + i, n);
        let side = if r(1) < 0.5 { -1.0f32 } else { 1.0 };
        let (x, s) = (side * (17.0 + r(2) * r(2) * 38.0), from + r(3) * 100.0);
        let tight = ROAD.curvature(s) * side;
        if tight > 0.0 && x.abs() > 0.6 / tight || super::props::is_taken(x, s) || super::verge::is_near(x, s) {
            continue;
        }
        let place = at(ROAD, x, beside(x, s), s);
        match (r(4) * 10.0) as i32 {
            0..=4 if x.abs() > 20.0 => super::verge::tree(&mut m, place, 1.3 + r(5) * 1.2, k * 61 + i),
            5 => _ = m.blob(place + Vec3::Y * 0.2, v(0.9 + r(5), 0.7 + r(6) * 0.5, 0.9 + r(7) * 0.7), 0.3, i, ROCK[0]),
            _ => {
                let color = [0xF7D65A, 0xFFFFFF, 0xE88BC4, 0x7E9BEA][(r(8) * 3.99) as usize];
                for n in 0..7 {
                    let q = v((r(10 + n) - 0.5) * 3.2, 0.14, (r(20 + n) - 0.5) * 3.2);
                    m.cube(place + q, v(0.26, 0.22, 0.26), color);
                }
            }
        }
    }
    m
}

/// Whatever is far off gets simpler, but trees stay trees.
pub const FAR: &[(f32, Less)] = &[(420.0, Less::Faces(0.5)), (1000.0, Less::Faces(5.0))];

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![Box::new(valley), Box::new(ramps)];
    let count = ((LAST - FIRST) / 100.0) as i32;
    for i in 0..count {
        let from = FIRST + i as f32 * 100.0;
        jobs.push(Box::new(move || road(from, from + 100.0)));
    }
    let plain = jobs.len();
    for i in 0..count {
        let from = FIRST + i as f32 * 100.0;
        jobs.push(Box::new(move || barriers(from, from + 100.0)));
        jobs.push(Box::new(move || meadow(from)));
    }
    let size = CELL * TILE as f32;
    let (low, high) = TRACK.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), q| (l.min(q.0), h.max(q.0)));
    let (low, high) = (((low - REACH) / size).floor().as_ivec2(), ((high + REACH) / size).ceil().as_ivec2());
    for tx in low.x..high.x {
        for tz in low.y..high.y {
            jobs.push(Box::new(move || tile(tx, tz)));
        }
    }
    build_all(jobs)
        .into_iter()
        .enumerate()
        .filter(|(_, shape)| !shape.is_empty())
        .map(|(i, shape)| if i < plain { Piece::from(shape) } else { Piece { afar: FAR, ..Piece::from(shape) } })
        .collect()
}

/// For whoever puts something up beside the road.
pub fn stand(x: f32, s: f32, turn: f32) -> Transform {
    let mut place = there(x, beside(x, s), s);
    place.rotation *= Quat::from_rotation_y(turn);
    place
}
