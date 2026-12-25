//! What stands along Coast Bends and nowhere else: white rock and white houses in the morning, and at every bend
//! something to look at. The big buildings are in `riviera`.
//!
//! Shapes face +z, which is whoever comes along the road.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use sim::Road;

use crate::{
    art::{Rgb, Shape, Surface, build_all, scatter},
    place::{agave, olive},
    riviera,
    scene::{Tints, ground, near_pine, tree},
    signs::fade,
    track::{at, facing},
};

const ROAD: Road = Road::CoastBends;

pub const WHITE: Rgb = 0xF6EFE0;
pub const COBALT: Rgb = 0x2F5E9E;
pub const LEMON: Rgb = 0xF5C93A;
pub const PANE: Rgb = 0x3D5684;
/// The shade of white, for the feet and edges of buildings.
pub const CHALK: Rgb = 0xE0D3BC;
/// Rock from the ground up. Dark at the bottom, so that pale trucks stand out from it.
const LIME: [Rgb; 3] = [0xCBB391, 0xDDCAA8, 0xF0E5CF];
const CRACK: Rgb = 0xA98F72;
const LEDGE: Rgb = 0xB4AA68;
pub const PURPLE: Rgb = 0x8E5BA8;
const LEAVES: [Rgb; 2] = [0x5E8C46, 0x7BA654];
const TRUNK: Rgb = 0x6B4A3F;
/// Where the water is.
pub const SEA: f32 = -3.2;

pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn stand(x: f32, y: f32, s: f32, turn: f32) -> Transform {
    Transform::from_translation(at(ROAD, x, y, s)).with_rotation(facing(ROAD, s, 0.0) * Quat::from_rotation_y(turn))
}

/// The same, with its front towards whoever is at `from` on the road.
pub fn stand_to(x: f32, y: f32, s: f32, from: f32) -> Transform {
    let place = at(ROAD, x, y, s);
    let way = at(ROAD, 0.0, 0.0, from) - place;
    Transform::from_translation(place).with_rotation(Quat::from_rotation_y(way.x.atan2(way.z)))
}

// ------------------------------------------------------------------------ The cliffs

/// Where there are any on the right, and how high at both ends. Never inside a right-hand bend: they would hide what
/// comes towards us there.
const CLIFFS: [(f32, f32, f32, f32); 4] = [(-60.0, 225.0, 18.0, 11.0), (620.0, 840.0, 14.0, 14.0), (2010.0, 2260.0, 14.0, 13.0), (2530.0, 2690.0, 16.0, 13.0)];
/// How far from the road they begin.
const FOOT: f32 = 27.6;
/// How it rises out of the ground, by meters from its end: in steps, as whoever comes along the road sees that side of it
/// for the longest time.
const ENDS: [(f32, f32); 7] = [(0.0, 0.0), (1.2, 0.42), (7.0, 0.46), (8.2, 0.74), (14.0, 0.78), (15.2, 1.0), (22.0, 1.0)];
/// Here they have been made into steps with walls, and there is a hill behind them.
pub const TERRACES: (f32, f32) = (2062.0, 2238.0);
/// What the track goes up on.
pub const TRACK: f32 = 2200.0;
const ROWS: usize = 12;

/// How much of a cliff there is that far from its end.
fn risen(far: f32) -> f32 {
    ENDS.windows(2).find(|two| far < two[1].0).map_or(1.0, |two| two[0].1 + (two[1].1 - two[0].1) * (far.max(0.0) - two[0].0) / (two[1].0 - two[0].0))
}

/// The land from the foot of a cliff to where the fields have caught up with it, across the road, if there is one.
fn outline(s: f32) -> Option<[(f32, f32); ROWS]> {
    let &(from, to, a, b) = CLIFFS.iter().find(|c| (c.0..=c.1).contains(&s))?;
    let whole = risen((s - from).min(to - s));
    let far = (170.0, ground(170.0) - 0.4);
    let rows = if (TERRACES.0..=TERRACES.1).contains(&s) {
        let peak = 13.5 + 12.0 * (-((s - TRACK) / 48.0).powi(2)).exp();
        [
            (32.3, 0.2), (32.5, 3.0), (38.3, 3.05), (38.5, 6.0), (43.8, 6.05), (44.0, 9.0), (49.8, 9.05), (50.0, 12.0),
            (62.5, 12.0 + (peak - 12.0) * 0.5), (75.0, peak), (88.0, peak), far,
        ]
    } else {
        let h = a + (b - a) * (s - from) / (to - from);
        let steps = [
            (0.0, -0.05), (0.7, 0.36), (3.2, 0.38), (3.9, 0.70), (6.3, 0.72), (7.0, 1.0), (8.4, 1.05), (22.0, 1.07), (40.0, 1.05), (62.0, 1.0), (88.0, 0.95),
        ];
        std::array::from_fn(|i| steps.get(i).map_or(far, |&(x, y)| (FOOT + x, y * h)))
    };
    Some(rows.map(|(x, y)| (x, ground(x) + (y - ground(x)) * whole - (1.0 - whole) * 0.4)))
}

/// Height of whatever one could stand on there.
pub fn land(x: f32, s: f32) -> f32 {
    let Some(rows) = outline(s) else { return ground(x) };
    let between = rows.windows(2).find(|two| (two[0].0..two[1].0).contains(&x));
    between.map_or(ground(x), |two| two[0].1 + (two[1].1 - two[0].1) * (x - two[0].0) / (two[1].0 - two[0].0)).max(ground(x))
}

/// Blocks of rock beside each other, some further out than others, so that there are edges for the ink.
fn cliff(m: &mut Shape, (from, to): (f32, f32), seed: i32) {
    let start = ENDS[5].0;
    let count = ((to - from - start * 2.0) / 7.6).round() as i32;
    let long = (to - from - start * 2.0) / count as f32;
    let fields = Tints::of(ROAD).fields;
    // Not all of them are as long.
    let shift = |i: i32| if i <= 0 || i >= count { 0.0 } else { (scatter(seed * 19 + i, 88) - 0.5) * 0.55 };
    // Where each block begins and ends, with a crack between it and the next. Then which block that is.
    let ends = |k: usize| ENDS[k].0;
    let mut places: Vec<(f32, i32)> = (0..5).map(|k| (from + ends(k), -1 - k as i32 / 2)).collect();
    places.extend((0..count).flat_map(|i| [(i as f32 + shift(i), i), (i as f32 + 0.9 + shift(i + 1), i)].map(|(t, i)| (from + start + t * long, i))));
    places.extend((0..=5).rev().map(|k| (to - ends(k), count + (5 - k as i32) / 2)));
    let columns: Vec<_> = places.iter().map(|&(s, i)| {
        let r = |k: i32| scatter(seed * 131 + i, k);
        let terrace = (TERRACES.0..=TERRACES.1).contains(&s);
        let far = (s - from).min(to - s);
        let out = [0.6, -2.4, 1.3, -0.9][i.rem_euclid(4) as usize] + (r(0) - 0.5) * 1.6;
        let rows = outline(s.clamp(from + 0.01, to - 0.01)).expect("there is a cliff here");
        std::array::from_fn::<Vec3, ROWS, _>(|row| {
            let (x, y) = rows[row];
            if terrace || row > 6 {
                return at(ROAD, x, y, s);
            }
            // The upper blocks lie as they like on the lower ones.
            let step = row as i32 / 2;
            let x = x + out * [1.0, 0.8, 0.55, 0.5][step as usize] + (r(step + 1) - 0.5) * 1.3;
            at(ROAD, x, y + if row > 0 { (r(step + 5) - 0.5) * 1.8 * risen(far) } else { -0.6 }, s)
        })
    }).collect();
    for (n, two) in columns.windows(2).enumerate() {
        let ([a, b], (s, i)) = ([&two[0], &two[1]], places[n]);
        let terrace = s >= TERRACES.0 && places[n + 1].0 <= TERRACES.1;
        let crack = places[n + 1].1 != i;
        for k in 0..ROWS - 1 {
            let tint = scatter(seed + i * 3, k as i32 + 30) * 0.4;
            let up = (a[k + 1] - a[k]).cross(b[k + 1] - a[k]).normalize_or(Vec3::Y).y;
            let high = (a[k].y + b[k + 1].y) / 2.0;
            let color = match k {
                0 | 2 | 4 | 6 if terrace => WHITE,
                1 | 3 | 5 if terrace => 0xB98F5C,
                0 | 2 | 4 if crack => CRACK,
                0 => fade(LIME[0], LIME[1], tint),
                2 => fade(LIME[1], LIME[0], tint),
                4 => fade(LIME[2], LIME[1], tint),
                // The steps at its ends.
                _ if up < 0.72 => if high < 5.0 { LIME[0] } else if high < 9.5 { LIME[1] } else { LIME[2] },
                1 | 3 => LEDGE,
                _ => fields[(k + (s / 30.0) as usize) % 2],
            };
            m.quad(a[k], a[k + 1], b[k + 1], b[k], color);
        }
    }
    front(m, from, seed);
    // What grows on it: few things, but large ones.
    for i in 0..count {
        let r = |k: i32| scatter(seed * 57 + i, k + 60);
        let s = from + start + (i as f32 + 0.45) * long;
        if (TERRACES.0 - 8.0..TERRACES.1 + 8.0).contains(&s) {
            continue;
        }
        let step = [2.0, 5.2][usize::from(r(1) > 0.5)];
        let place = |x: f32, up: f32| at(ROAD, FOOT + x, land(FOOT + x, s) + up, s);
        match (r(0) * 5.0) as i32 {
            0 => cushion(m, place(step, 0.2), 1.7 + r(2) * 0.8, if r(6) < 0.3 { PURPLE } else { LEAVES[1] }),
            1 => {
                let mut it = Shape::new();
                agave(&mut it, 2.0 + r(2), i);
                m.add(&it, Transform::from_translation(place(step, 0.1)));
            }
            2 => cushion(m, place(8.0, 0.2), 2.2, LEAVES[0]),
            _ => {}
        }
        if i % 3 == 0 {
            rock(m, at(ROAD, 23.4 + r(3), 0.1, s + 2.0), v(1.0, 0.75, 1.2) * (0.8 + r(4)), seed + i);
        }
    }
}

/// The end that one drives towards, for seconds: columns of rock on every step of it, up to 90 m from the road.
fn front(m: &mut Shape, from: f32, seed: i32) {
    for step in 0..3 {
        let mut x = FOOT + 7.2;
        for i in 0.. {
            let r = |k: i32| scatter(seed * 71 + step as i32 * 13 + i, k + 120);
            let (x0, x1) = (x, x + 4.6 + r(0) * 3.4);
            if x1 > FOOT + 62.0 {
                break;
            }
            x = x1 + 0.35;
            let (s0, s1) = (from + ENDS[step * 2].0 - 0.7 - [0.2, 1.7, 0.9][i as usize % 3] - r(1) * 0.8, from + ENDS[step * 2 + 1].0 + 2.0);
            let more = 0.25 + r(2) * [0.8, 1.0, 2.3][step];
            let floor = if step == 0 { -1.0 } else { land(x0, from + ENDS[step * 2].0 - 0.5) - 0.5 };
            let high = |x: f32| land(x, s1) + more;
            let p = |x: f32, y: f32, s: f32| at(ROAD, x, y, s);
            let (a, b, c, d) = (p(x0, floor, s0), p(x1, floor, s0), p(x1, high(x1), s0 + 0.35), p(x0, high(x0), s0 + 0.35));
            let (e, f, g, h) = (p(x0, floor, s1), p(x1, floor, s1), p(x1, high(x1), s1), p(x0, high(x0), s1));
            m.quad(a, b, c, d, fade(LIME[step], LIME[(step + 1) % 3], r(3) * 0.4));
            m.quad(e, a, d, h, CRACK).quad(b, f, g, c, CRACK);
            m.quad(d, c, g, h, if step == 2 { 0x9DA052 } else { LEDGE });
        }
    }
}

/// Flowers or leaves in a long low bank beside the road.
fn bank(m: &mut Shape, c: Vec3, long: f32, color: Rgb) {
    for (z, wide, long) in [(0.0, 1.3, long * 0.5), (long * 0.3, 1.0, long * 0.33), (-long * 0.34, 1.05, long * 0.3)] {
        let from = m.count();
        m.surface(Surface::Leaves);
        m.sphere(c + v(z * 0.05, 0.0, z), v(wide, 0.62, long), (4, 9), |row, _| if row < 2 { fade(color, 0x3E5A48, 0.45) } else { color });
        m.bend(from, |p| (p - c) * v(1.0, 3.0, 0.4) + Vec3::Y * 0.3);
        m.lit();
    }
}

/// A round bush that hangs over an edge.
pub fn cushion(m: &mut Shape, c: Vec3, size: f32, color: Rgb) {
    let from = m.count();
    m.surface(Surface::Leaves);
    m.sphere(c, v(1.0, 0.72, 1.15) * size, (5, 8), |row, _| if row < 2 { fade(color, 0x3E5A48, 0.45) } else { color });
    m.bend(from, |p| p - c + Vec3::Y * size * 0.2);
    m.lit();
}

/// A stone with corners.
fn rock(m: &mut Shape, c: Vec3, size: Vec3, seed: i32) {
    let p = |row: usize, i: usize| {
        let r = scatter(seed * 17 + row as i32 * 7, (i % 6) as i32);
        let (wide, y) = [(1.0, -0.8), (1.05, 0.2), (0.62, 0.95)][row];
        let a = (i % 6) as f32 / 6.0 * TAU;
        c + size * v(a.cos() * wide * (0.8 + r * 0.4), y + (r - 0.5) * 0.3, -a.sin() * wide * (0.8 + r * 0.4))
    };
    for i in 0..6 {
        m.quad(p(0, i), p(0, i + 1), p(1, i + 1), p(1, i), LIME[0]).quad(p(1, i), p(1, i + 1), p(2, i + 1), p(2, i), LIME[1]);
        m.tri(p(2, i), p(2, i + 1), c + Vec3::Y * size.y * 0.95, LIME[2]);
    }
}

/// Rock that the sea has left standing, with grass on top. y = 0 is the water.
fn stack(m: &mut Shape, wide: f32, high: f32, seed: i32) {
    const SIDES: usize = 9;
    let rows = [(1.12, -0.12), (1.05, 0.12), (0.86, 0.15), (0.92, 0.46), (0.74, 0.50), (0.84, 0.86), (0.76, 0.95), (0.42, 1.0)];
    let p = |row: usize, i: usize| {
        let i = i % SIDES;
        let r = |k: i32| scatter(seed * 41 + i as i32, k);
        let a = (i as f32 + r(9) * 0.5) / SIDES as f32 * TAU;
        let out = wide * rows[row].0 * (0.82 + r(row as i32 / 2) * 0.36);
        v(a.cos() * out, high * rows[row].1 + if (1..7).contains(&row) { (r(row as i32 / 2 + 20) - 0.5) * high * 0.07 } else { 0.0 }, -a.sin() * out * 0.8)
    };
    for row in 0..rows.len() - 1 {
        let color = [0xA8967C, LIME[0], LIME[1], LEDGE, LIME[2], LEDGE, 0x9DA052][row];
        for i in 0..SIDES {
            m.quad(p(row, i), p(row, i + 1), p(row + 1, i + 1), p(row + 1, i), color);
        }
    }
    for i in 0..SIDES {
        m.tri(p(7, i), p(7, i + 1), v(0.0, high * 1.02, 0.0), 0xA9A65A);
    }
    cushion(m, v(-wide * 0.3, high, wide * 0.2), wide * 0.24, LEAVES[0]);
    cushion(m, v(wide * 0.68, high * 0.52, wide * 0.3), wide * 0.2, LEAVES[1]);
}

/// Two of them, straight ahead before the first bend.
fn stacks(m: &mut Shape) {
    for (x, z, wide, high, seed) in [(0.0, 0.0, 8.5, 25.0, 1), (15.0, -9.0, 6.0, 15.0, 4), (-13.0, 6.0, 3.4, 6.0, 7)] {
        let mut it = Shape::new();
        stack(&mut it, wide, high, seed);
        m.add(&it, Transform::from_xyz(x, 0.0, z));
    }
}

/// The hole of the arch and its outer edge, from left to right.
const HOLE: [(f32, f32); 11] = [(-14.4, 12.5), (-13.0, 13.8), (-11.0, 15.2), (-5.0, 17.0), (1.0, 17.6), (7.0, 16.6), (10.6, 14.9), (12.4, 13.6), (13.4, 12.5), (17.6, 5.0), (17.7, -5.0)];
const TOP: [(f32, f32); 13] = [
    (-31.0, 5.5), (-29.4, 12.0), (-27.4, 17.6), (-25.4, 20.6), (-12.2, 20.8), (-5.0, 23.6), (3.0, 25.4), (12.0, 24.4), (21.0, 20.4), (29.0, 18.6), (40.0, 16.4), (44.0, 11.0), (46.0, 8.0),
];

/// How high a line like those is at x.
fn height(line: &[(f32, f32)], x: f32) -> f32 {
    let i = line.iter().position(|p| p.0 > x).unwrap_or(line.len() - 1).max(1);
    let (a, b) = (line[i - 1], line[i]);
    a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// Behind what of the arch nobody sees a ball: see `scene::Over`.
pub const EYE: (f32, f32, f32, fn(f32) -> Option<(f32, f32)>) = (2600.0, 10.5, -10.5, |x| {
    let low = if x.abs() > 17.6 { -5.0 } else if x < -14.4 { 5.0 } else { height(&HOLE, x) };
    (-33.0..46.0).contains(&x).then(|| (low, height(&TOP, x)))
});

/// An arch of rock over all of the road with a chapel on its shoulder, in blocks and with ledges like the cliffs. z = 0 is
/// its middle.
pub fn eye(m: &mut Shape) {
    // From x to x at the bottom and at the top, both heights, how far it goes to the front and back, and which rock it is.
    let mut block = |i: i32, (a, b): (f32, f32), (c, d): (f32, f32), [ya, yb, yc, yd]: [f32; 4], deep: f32, which: usize| {
        let r = |k: i32| scatter(i * 7 + which as i32, k + 140);
        let out = |k: i32| deep + [0.9, -0.5, 0.35, -0.9][(i + k).rem_euclid(4) as usize] + (r(k) - 0.5) * 0.5;
        let color = fade(LIME[which], LIME[(which + 1) % 3], r(4) * 0.35);
        for side in [1.0f32, -1.0] {
            let z = side * out(usize::from(side < 0.0) as i32);
            let q = [v(a, ya, z), v(b, yb, z), v(d, yd, z), v(c, yc, z)];
            if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], color) } else { m.quad(q[3], q[2], q[1], q[0], color) };
        }
        let (f, k) = (out(0), -out(1));
        m.quad(v(a, ya, k), v(a, ya, f), v(c, yc, f), v(c, yc, k), CRACK).quad(v(b, yb, f), v(b, yb, k), v(d, yd, k), v(d, yd, f), CRACK);
        m.quad(v(c, yc, f), v(d, yd, f), v(d, yd, k), v(c, yc, k), if which < 2 { LEDGE } else { 0x9DA052 });
        if which > 0 {
            m.quad(v(a, ya, k), v(b, yb, k), v(b, yb, f), v(a, ya, f), 0xE6D6B8);
        }
    };
    // Both feet, then what rests on them, with a ledge at 5 and at 12.5 m.
    for (n, (x0, x1), (x2, x3), count) in [(0, (-33.5, -17.6), (-31.1, -17.6), 3), (10, (17.7, 46.0), (17.6, 46.0), 4)] {
        for i in 0..count {
            let t = |i: i32| (i as f32 + if i > 0 && i < count { (scatter(n + i, 150) - 0.5) * 0.3 } else { 0.0 }) / count as f32;
            let (lo, hi) = (|i: i32| x0 + (x1 - x0) * t(i), |i: i32| x2 + (x3 - x2) * t(i));
            block(n + i, (lo(i), lo(i + 1)), (hi(i), hi(i + 1)), [-5.0, -5.0, 5.0, 5.0], 9.3, 0);
        }
    }
    for (n, (x0, x1), (x2, x3), count) in [(20, (-31.1, -17.6), (-29.2, -14.4), 3), (30, (17.6, 46.0), (13.4, 43.0), 5)] {
        for i in 0..count {
            let t = |i: i32| (i as f32 + if i > 0 && i < count { (scatter(n + i, 151) - 0.5) * 0.3 } else { 0.0 }) / count as f32;
            let (lo, hi) = (|i: i32| x0 + (x1 - x0) * t(i), |i: i32| x2 + (x3 - x2) * t(i));
            block(n + i, (lo(i), lo(i + 1)), (hi(i), hi(i + 1)), [4.9, 4.9, 12.5, 12.5], 7.7, 1);
        }
    }
    let across = [-29.2, -25.4, -14.4, -12.0, -5.6, -3.0, 4.4, 7.2, 13.4, 16.2, 23.4, 29.0, 37.0, 43.0];
    let low = |x: f32| if x < -14.4 || x > 13.4 { 12.4 } else { height(&HOLE, x) };
    for (i, two) in across.windows(2).enumerate() {
        let (a, b) = (two[0], two[1]);
        block(40 + i as i32, (a, b), (a, b), [low(a), low(b), height(&TOP, a), height(&TOP, b)], 6.2, 2);
    }
    // Only on top, where something can grow.
    for (x, z, size, color) in [(0.5, 3.6, 2.0, LEAVES[0]), (3.6, 4.6, 1.5, LEAVES[1]), (16.0, 3.8, 2.4, LEAVES[0]), (19.4, 4.4, 1.7, LEAVES[1]), (31.0, 4.0, 2.2, PURPLE), (34.0, 4.6, 1.6, LEAVES[1])] {
        let mut it = Shape::new();
        cushion(&mut it, Vec3::ZERO, size, color);
        m.add(&it, Transform::from_xyz(x, height(&TOP, x) + 0.1, z).with_scale(v(1.0, 0.55, 1.0)));
    }
    let mut it = Shape::new();
    riviera::chapel(&mut it);
    m.add(&it, Transform::from_xyz(-18.9, 20.6, 0.2).with_scale(Vec3::splat(1.3)));
}

// ------------------------------------------------------------------- Trees and houses

/// Round, with fruit as large as nobody has ever seen it.
pub fn lemon_tree(m: &mut Shape, size: f32, seed: i32, lemons: i32) {
    let r = |i: i32| scatter(seed, i + 700);
    m.rod(v(0.0, -0.5, 0.0), v(0.1, 2.0, 0.0) * size, 0.2 * size, 6, TRUNK);
    let c = v(0.0, 3.1, 0.0) * size;
    let from = m.count();
    m.surface(Surface::Leaves);
    for (at, wide, light) in [(v(0.0, 0.0, 0.0), 1.75, 2), (v(-0.8, 0.5, 0.7 - r(0)), 1.15, 1), (v(0.9, 0.35, r(1) - 0.3), 1.2, 1)] {
        // None as flat as another, or some of their faces would lie in each other.
        m.sphere(c + at * size, v(wide, wide * (0.72 + wide * 0.08), wide * 0.97) * size, (5, 8), |row, _| LEAVES[usize::from(row > light)]);
    }
    m.bend(from, |p| p - c + Vec3::Y * 0.3 * size);
    m.lit();
    for i in 0..lemons {
        // Only where the road can see them.
        let a = -0.7 + (i as f32 + r(i + 5)) / lemons as f32 * 3.6;
        let y = (r(i + 30) - 0.55) * 1.3;
        let out = 1.76 - y.abs() * 0.5;
        m.sphere(c + v(-a.sin() * out, y, a.cos() * out) * size, v(0.24, 0.29, 0.24) * size, (4, 6), |_, _| LEMON);
    }
}

/// A flat piece on a wall that looks `out`, with a frame.
pub fn pane(m: &mut Shape, at: Vec3, out: Vec3, (w, h): (f32, f32), (frame, color): (Rgb, Rgb)) {
    let along = Vec3::Y.cross(out);
    for (w, h, far, color) in [(w + 0.4, h + 0.4, 0.05, frame), (w, h, 0.1, color)] {
        let p = |x: f32, y: f32| at + along * x * w / 2.0 + Vec3::Y * y * h / 2.0 + out * far;
        m.quad(p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0), color);
    }
}

/// A white box with an edge around its flat roof, that throws a line of shade. Those on the ground go down into it.
fn cube_house(m: &mut Shape, at: Vec3, big: Vec3) {
    let deep = if at.y == 0.0 { 3.0 } else { 0.0 };
    m.cube(at + v(0.0, (big.y - deep) / 2.0, 0.0), big + Vec3::Y * deep, WHITE);
    m.cube(at + v(0.0, big.y + 0.1, 0.0), v(big.x + 0.4, 0.42, big.z + 0.4), 0xFFFAEE);
}

/// A dark opening with a round top in a wall that looks towards +z.
fn arch(m: &mut Shape, foot: Vec3, (w, h): (f32, f32), color: Rgb) {
    let top = foot + Vec3::Y * (h - w / 2.0);
    m.quad(foot - Vec3::X * w / 2.0, foot + Vec3::X * w / 2.0, top + Vec3::X * w / 2.0, top - Vec3::X * w / 2.0, color);
    let p = |i: i32| top + v((i as f32 / 6.0 * PI).cos(), (i as f32 / 6.0 * PI).sin(), 0.0) * w / 2.0;
    for i in 0..6 {
        m.tri(top, p(i), p(i + 1), color);
    }
}

/// Flowers that hang down over the edge of a roof, flat on the wall below it.
fn hanging(m: &mut Shape, top: Vec3, wide: f32) {
    m.surface(Surface::Leaves);
    for (i, long) in [1.0, 1.9, 1.3, 0.7].into_iter().enumerate() {
        let x = (i as f32 / 4.0 - 0.5) * wide;
        m.cube(top + v(x + wide / 8.0, 0.25 - long / 2.0, 0.0), v(wide / 4.0 + 0.1, long, 0.34 + (i % 2) as f32 * 0.16), PURPLE);
    }
    m.lit();
}

/// A flat roof on white walls, with blue doors. By `seed % 3` it is a pile of cubes with stairs outside, a long and low one
/// with an arcade, or a tower. Its floor is at `p`.
pub fn white_house(m: &mut Shape, p: Vec3, size: f32, seed: i32) {
    let r = |i: i32| scatter(seed, i + 740);
    let mut it = Shape::new();
    let side = if seed / 3 % 2 == 0 { 1.0 } else { -1.0 };
    let blue = (COBALT, PANE);
    match seed.rem_euclid(3) {
        0 => {
            for (at, big) in [(v(0.0, 0.0, 0.0), v(8.4, 4.2, 7.0)), (v(side * 1.2, 4.2, -0.9), v(5.6, 3.6, 5.0)), (v(-side * 6.0, 0.0, 0.8), v(4.6, 5.4, 5.4)), (v(side * 2.2, 7.8, -1.4), v(3.2, 2.4, 3.2))] {
                cube_house(&mut it, at, big);
            }
            pane(&mut it, v(-side * 1.2, 1.35, 3.5), Vec3::Z, (1.5, 2.7), (CHALK, COBALT));
            for (x, y, z) in [(side * 2.4, 2.2, 3.5), (side * 1.2, 6.1, 1.6), (-side * 6.0, 2.8, 3.5)] {
                pane(&mut it, v(x, y, z), Vec3::Z, (1.5, 1.8), blue);
            }
            pane(&mut it, if side > 0.0 { v(-8.3, 2.8, 0.8) } else { v(-4.2, 2.2, -2.0) }, Vec3::NEG_X, (1.4, 1.8), blue);
            // The stairs to the upper floor are outside.
            for i in 0..6 {
                let up = 0.68 * (i + 1) as f32;
                it.cube(v(side * 4.98, up / 2.0 - 0.5, 3.2 - i as f32 * 0.95), v(1.5, up + 1.0, 0.95), CHALK);
            }
        }
        1 => {
            cube_house(&mut it, Vec3::ZERO, v(19.0, 4.6, 6.0));
            cube_house(&mut it, v(side * 6.6, 4.6, -0.6), v(4.6, 2.9, 4.2));
            for i in 0..5 {
                arch(&mut it, v((i as f32 - 2.0) * 3.6, 0.0, 3.06), (2.5, 3.6), if i == 2 { COBALT } else { PANE });
            }
            pane(&mut it, v(side * 6.6, 6.2, 1.5), Vec3::Z, (1.5, 1.5), blue);
            for z in [-1.4, 1.4] {
                pane(&mut it, v(-9.5, 2.3, z), Vec3::NEG_X, (1.2, 1.7), blue);
            }
            hanging(&mut it, v(-side * 7.4, 4.8, 3.2), 3.6);
        }
        _ => {
            cube_house(&mut it, Vec3::ZERO, v(5.2, 13.0, 5.2));
            cube_house(&mut it, v(side * 5.4, 0.0, 0.6), v(5.8, 3.9, 5.6));
            // Teeth on its top, a door, and shutters all the way up.
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                it.cube(v(x * 2.2, 13.8, z * 2.2), v(0.9, 1.4, 0.9), WHITE);
            }
            pane(&mut it, v(0.0, 1.35, 2.6), Vec3::Z, (1.5, 2.7), (CHALK, COBALT));
            pane(&mut it, v(side * 5.4, 1.9, 3.4), Vec3::Z, (2.4, 1.7), blue);
            for y in [5.6, 9.8] {
                pane(&mut it, v(0.0, y, 2.6), Vec3::Z, (1.3, 2.0), blue);
                pane(&mut it, v(-2.6, y, 0.0), Vec3::NEG_X, (1.3, 2.0), blue);
            }
        }
    }
    m.add(&it, Transform::from_translation(p).with_scale(Vec3::splat(size)).with_rotation(Quat::from_rotation_y((r(2) - 0.7) * 0.7)));
}

/// The village at the end: one pile of white houses on a rock, and a bell tower that one sees through the arch 400 m before.
fn village(m: &mut Shape) {
    let (low, top) = (2.6, 5.4);
    m.block((-4.0, low), (23.5, -20.0, 21.0), (21.5, -18.0, 19.0), LIME[0]);
    m.block_at(2.5, (low - 0.5, top), (17.5, -17.0, 13.0), (16.6, -16.0, 11.8), LIME[1]);
    // From the front to the back, each higher than the one before it, and all of them wall to wall.
    let houses = [
        (-6.0, low, 11.6, 9.0, 5.0, 7.4), (4.4, low, 12.4, 11.6, 4.2, 6.6), (15.4, low, 11.4, 9.6, 6.2, 7.0),
        (-3.4, top, 4.6, 8.4, 7.0, 7.4), (6.0, top, 4.0, 10.2, 5.4, 7.6), (14.6, top, 3.4, 6.8, 8.2, 7.2),
        (1.4, top, -3.6, 9.2, 10.6, 8.4), (10.6, top, -4.6, 9.0, 9.0, 8.8), (5.4, top, -10.4, 7.0, 14.4, 6.6),
    ];
    for (i, (x, y, z, w, h, d)) in houses.into_iter().enumerate() {
        m.cube(v(x, y + h / 2.0 - 1.0, z), v(w, h + 2.0, d), WHITE);
        m.cube(v(x, y + h + 0.1, z), v(w + 0.4, 0.42, d + 0.4), 0xFFFAEE);
        let front = z + d / 2.0;
        if i == 1 {
            for k in 0..3 {
                arch(m, v(x + (k as f32 - 1.0) * 3.4, y, front + 0.08), (2.4, 3.3), [PANE, COBALT, PANE][k]);
            }
            continue;
        }
        // Where a door is there is no window over it.
        for k in [-1.0, 1.0].into_iter().skip(usize::from(i < 3)) {
            pane(m, v(x + k * w * 0.24, y + h - 1.8, front), Vec3::Z, (1.4, 1.7), (COBALT, PANE));
        }
        if i < 3 {
            pane(m, v(x - w * 0.2, y + 1.3, front), Vec3::Z, (1.5, 2.6), (CHALK, COBALT));
        }
        if [0, 3, 6].contains(&i) {
            pane(m, v(x - w / 2.0, y + h - 2.0, z), Vec3::NEG_X, (1.4, 1.7), (COBALT, PANE));
        }
    }
    // The tower stands by itself, towards the road.
    let c = v(-14.6, low, 4.0);
    m.cube(c + Vec3::Y * 7.6, v(5.4, 17.2, 5.4), WHITE);
    m.cube(c + Vec3::Y * 16.3, v(6.3, 0.6, 6.3), 0xFFFAEE);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.cube(c + v(x * 1.95, 18.3, z * 1.95), v(1.2, 3.6, 1.2), WHITE);
    }
    m.lathe(c + Vec3::Y * 16.9, &[(1.3, 0.3), (1.0, 0.7), (0.75, 1.9), (0.0, 2.5)], 9, |_| 0xC98B3A);
    m.cube(c + Vec3::Y * 20.3, v(6.0, 0.6, 6.0), 0xFFFAEE);
    m.block_at(c.x, (c.y + 20.6, c.y + 26.0), (2.9, c.z - 2.9, c.z + 2.9), (0.1, c.z - 0.1, c.z + 0.1), COBALT);
    m.sphere(c + Vec3::Y * 26.2, Vec3::splat(0.45), (4, 7), |_, _| LEMON);
    for y in [5.0, 10.6] {
        pane(m, c + v(0.0, y, 2.7), Vec3::Z, (1.2, 2.2), (COBALT, PANE));
        pane(m, c + v(-2.7, y, 0.0), Vec3::NEG_X, (1.2, 2.2), (COBALT, PANE));
    }
    hanging(m, v(17.4, low + 6.4, 15.1), 4.0);
    for (x, z, size) in [(-19.0, 13.0, 1.9), (-18.6, -9.0, 2.2), (21.0, 2.0, 1.8)] {
        tree(m, v(x, low - 0.1, z), size, 1);
    }
    for (x, z, seed) in [(-12.4, 15.0, 90), (-16.0, -3.4, 91)] {
        let mut it = Shape::new();
        lemon_tree(&mut it, 1.5, seed, 8);
        m.add(&it, Transform::from_xyz(x, low, z));
    }
}

/// What is beside each hundred of the road, as a number for `verge`: 0 to 2 are lemon trees, 3 to 5 houses, each of them a
/// kind of its own and never twice within 600 m, 6 and 7 are open, 10 has olives, and from 8 to 9 and at 11 there is nothing on
/// the right, as a cliff is there or the village at the end.
pub fn along(hundred: i32) -> usize {
    const FIRST: i32 = -4;
    const ALL: [u8; 38] = [
        4, 0, 6, 8, // behind the start and beside it
        9, 8, 11, 1, 3, 7, 8, 9, 8, 10, 7, 4, // the stacks, the hotel and the lido
        11, 11, 11, 11, 11, // the town
        5, 7, 1, 9, 8, 11, 3, 0, 8, 9, 10, 11, 11, 2, 7, // the terraces, the arch and the finish
        4, 1,
    ];
    match usize::try_from(hundred - FIRST) {
        Ok(i) if i < ALL.len() => ALL[i] as usize,
        _ => [3, 6, 0, 10, 7, 4, 2, 6][hundred.rem_euclid(8) as usize],
    }
}

/// One of the hundreds beside the road, from z = 0 to -100. See `fairway::verge` for the room it leaves.
pub fn verge(kind: usize) -> Shape {
    let mut m = Shape::new();
    let r = |n: i32| scatter(kind as i32 + 90, n);
    let on = |x: f32, along: f32| v(x, ground(x) - 0.05, -along);
    let grow = |m: &mut Shape, x: f32, along: f32, size: f32, lemons: i32, seed: i32| {
        let mut it = Shape::new();
        lemon_tree(&mut it, size, seed, lemons);
        m.add(&it, Transform::from_translation(on(x, along)));
    };
    match kind {
        0..=2 => {
            // An orchard behind a white wall.
            let from = [18.0, 30.0, 8.0][kind];
            m.cube(v(27.0, 0.75, -from - 27.0), v(0.7, 1.9, 58.0), WHITE);
            m.cube(v(27.0, 1.75, -from - 27.0), v(1.0, 0.24, 58.4), CHALK);
            for i in 0..8 {
                let (row, k) = ((i / 4) as f32, (i % 4) as f32);
                grow(&mut m, 31.5 + row * 9.0, from + 4.0 + k * 15.0 + row * 7.0, 1.75 + r(i) * 0.3, if row == 0.0 { 9 } else { 6 }, i + kind as i32 * 11);
            }
            tree(&mut m, on(60.0, from + 20.0), 1.5, 1);
            tree(&mut m, on(63.5, from + 24.0), 1.9, 1);
        }
        3..=5 => {
            let turn = kind as i32 - 3;
            let spots = [[(43.0, 24.0), (62.0, 44.0), (54.0, 70.0)], [(58.0, 30.0), (44.0, 54.0), (70.0, 72.0)], [(66.0, 20.0), (48.0, 38.0), (58.0, 62.0)]][turn as usize];
            // Other houses in each, so that no two of these look alike.
            let kinds: &[i32] = [&[1][..], &[2, 4], &[0, 3]][turn as usize];
            for (i, ((x, along), house)) in spots.into_iter().zip(kinds).enumerate() {
                white_house(&mut m, on(x, along), 1.25 - i as f32 * 0.08, *house);
            }
            grow(&mut m, 29.0, 46.0 + turn as f32 * 12.0, 1.9, 9, 60 + kind as i32);
            grow(&mut m, 33.0, 82.0 - turn as f32 * 24.0, 1.6, 8, 63 + kind as i32);
            for i in 0..2 {
                tree(&mut m, on(52.0 + i as f32 * 4.0, 84.0 + i as f32 * 3.0), 1.7 - i as f32 * 0.3, 1);
            }
        }
        6 | 7 => {
            // One big tree, and flowers or bushes along the road. Not a pine in the first: it stands beside the grid, where only
            // the tip of its crown would hang into the view of the start.
            let (x, along) = (34.0 + r(1) * 8.0, 28.0 + r(2) * 20.0);
            if kind == 6 { grow(&mut m, x, along, 2.7, 0, kind as i32) } else { near_pine(&mut m, on(x, along), 1.9, 300 + kind as i32) }
            for i in 0..3 {
                let place = on(23.5 + r(i + 10) * 3.0 + i as f32 * 2.6, 52.0 + i as f32 * 12.0);
                bank(&mut m, place, 8.0 + r(i + 20) * 2.0, if kind == 6 { PURPLE } else { LEAVES[0] });
            }
            for i in 0..3 {
                let mut it = Shape::new();
                olive(&mut it, 1.7, kind as i32 * 9 + i);
                m.add(&it, Transform::from_translation(on(58.0 + i as f32 * 9.0, 12.0 + i as f32 * 26.0)));
            }
        }
        10 => {
            // Old olives, and a row of cypresses across the slope.
            for i in 0..5 {
                let mut it = Shape::new();
                olive(&mut it, 2.0 + r(i) * 0.5, 80 + i);
                m.add(&it, Transform::from_translation(on(33.0 + r(i + 5) * 14.0, 14.0 + i as f32 * 15.0)));
            }
            for i in 0..5 {
                tree(&mut m, on(56.0 + i as f32 * 6.0, 70.0 - i as f32 * 3.0), 1.9 - i as f32 * 0.12, 1);
            }
            for i in 0..2 {
                bank(&mut m, on(24.0 + i as f32 * 3.0, 52.0 + i as f32 * 9.0), 9.0, PURPLE);
            }
        }
        _ => {}
    }
    if kind != 11 {
        // Close to the road, so that one sees how fast it goes by. Not where `coast::plan` has its boards and stalls.
        for (i, along) in [36.0, 40.5, 73.0].into_iter().enumerate() {
            let mut it = Shape::new();
            agave(&mut it, 1.5 + r(i as i32 + 40) * 0.7, (kind + i) as i32);
            m.add(&it, Transform::from_translation(on(18.0 + r(i as i32 + 30) * 3.0, along)));
        }
    }
    for i in 0..2 {
        cushion(&mut m, v(-16.0 - r(i + 50) * 1.6, -0.05, -(22.0 + i as f32 * 42.0)), 0.95, LEAVES[i as usize]);
        rock(&mut m, v(-40.0 - r(i + 60) * 32.0, -3.0, -10.0 - r(i + 70) * 80.0), v(2.2, 1.7, 1.9) * (0.7 + r(i + 80)), kind as i32 * 5 + i);
    }
    m
}

// ----------------------------------------------------------------------------- Where

/// On top of the cliffs: across and along the road, and how large.
const HOUSES: [(f32, f32, f32); 6] = [
    (56.0, -36.0, 1.4), (80.0, -32.0, 1.3), // seen from the grid
    (48.0, 40.0, 1.2), (60.0, 62.0, 1.3), (47.5, 88.0, 1.1), (58.0, 110.0, 1.2), // from the start
];
/// The same for trees, that show how high it is. One is right at the front edge of each cliff.
const TREES: [(f32, f32, f32); 16] = [
    (42.0, -43.5, 2.2), (38.0, 12.0, 1.9), (39.5, 64.0, 1.6), (38.0, 128.0, 2.3), (41.0, 150.0, 1.7), (38.5, 184.0, 2.0),
    (43.0, 636.5, 2.1), (38.5, 732.0, 1.7), (44.0, 2026.5, 2.1), (70.0, 2172.0, 1.6), (62.0, 2222.0, 1.5),
    (43.0, 2546.5, 2.1), (47.0, 2572.0, 1.7), (39.5, 2640.0, 2.2), (45.0, 2658.0, 1.6), (58.0, 2549.0, 1.9),
];

/// All that stands still, in world space.
pub fn build() -> Vec<Shape> {
    let rock = (0..CLIFFS.len()).map(|which| Box::new(move || rocks(which)) as Box<dyn FnOnce() -> Shape + Send>);
    let big: [Box<dyn FnOnce() -> Shape + Send>; 6] = [
        Box::new(|| alone(stacks, stand(-62.0, SEA, 500.0, 0.0))),
        Box::new(|| alone(eye, stand(0.0, 0.0, 2600.0, 0.0))),
        Box::new(|| alone(village, stand(52.0, 0.0, 2893.0, -0.12))),
        Box::new(|| alone(riviera::hotel, stand_to(64.0, land(64.0, 790.0) - 0.1, 790.0, 640.0))),
        Box::new(|| alone(riviera::lido, riviera::lido_place())),
        Box::new(|| alone(riviera::track, stand(0.0, 0.0, TRACK, 0.0))),
    ];
    build_all(rock.chain(big))
}

fn alone(draw: fn(&mut Shape), place: Transform) -> Shape {
    let (mut it, mut m) = (Shape::new(), Shape::new());
    draw(&mut it);
    m.add(&it, place);
    m
}

/// One of the cliffs, with what stands on it.
fn rocks(which: usize) -> Shape {
    let mut m = Shape::new();
    let (from, to, ..) = CLIFFS[which];
    cliff(&mut m, (from, to), which as i32 + 3);
    let here = |s: f32| (from..to).contains(&s);
    for (i, (x, s, size)) in HOUSES.into_iter().enumerate().filter(|(_, it)| here(it.1)) {
        let mut it = Shape::new();
        white_house(&mut it, Vec3::ZERO, size, i as i32 + 20);
        m.add(&it, stand(x, land(x, s) - 0.2, s, -0.2));
    }
    for (i, (x, s, size)) in TREES.into_iter().enumerate().filter(|(_, it)| here(it.1)) {
        let mut it = Shape::new();
        if i % 5 == 2 || i == 15 { tree(&mut it, Vec3::ZERO, size, 1) } else { lemon_tree(&mut it, size, i as i32, 7) }
        m.add(&it, stand(x, land(x, s) - 0.2, s, 0.0));
    }
    m
}

/// For `flicker`.
#[cfg(test)]
pub fn samples() -> Vec<(String, Shape)> {
    let all: [(&str, fn(&mut Shape)); 7] = [
        ("stacks", stacks), ("eye", eye), ("lemon tree", |m| lemon_tree(m, 1.6, 1, 9)), ("white house", |m| white_house(m, Vec3::ZERO, 1.0, 2)), ("arcade", |m| white_house(m, Vec3::ZERO, 1.0, 1)), ("pile", |m| white_house(m, Vec3::ZERO, 1.0, 3)), ("village", village),
    ];
    let drawn = all.into_iter().chain(riviera::SAMPLES).map(|(name, draw)| (name.to_owned(), alone(draw, Transform::IDENTITY)));
    drawn.chain((0..12).map(|kind| (format!("coast verge {kind}"), verge(kind)))).collect()
}
