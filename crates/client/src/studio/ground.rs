//! The road through all of the sets, what lies beside it, and the hangars from one set to the next.

use bevy::prelude::*;
use sim::{
    HALF_ROAD,
    studio::{FEET, FOOT, HANGARS, POOL, RAMPS, SIDES, film, floor, is_wet},
};

use super::{BRASS, CREAM, DARK, ORANGE, PAINT, ROAD, TITLES, keys, props::{self, text}, rand, there, v};
use crate::{
    art::{Rgb, Shape, build_all},
    courses::{Less, Piece},
    track::at,
};

const FIRST: f32 = -700.0;
const LAST: f32 = 3900.0;
/// How wide the ground of a set is on either side. All around it is the yard of the studio.
const FIELD: f32 = 72.0;
const YARD: Rgb = 0xD3C6BC;

/// What the road of a film is painted in.
struct Paint {
    lane: [Rgb; 2],
    /// The middle, where the films are made.
    film: [Rgb; 2],
    dash: Rgb,
    edge: Rgb,
    verge: Rgb,
    field: Rgb,
    barrier: [Rgb; 2],
}

const PAINTS: [Paint; 7] = [
    Paint { lane: [0x77738A; 2], film: [0x858198; 2], dash: CREAM, edge: CREAM, verge: 0xBDB2B4, field: 0xCDBFB2, barrier: [CREAM, ORANGE] },
    Paint { lane: [0xD49C60; 2], film: [0xE0AF74; 2], dash: 0xF3D9A6, edge: 0xB97F48, verge: 0xC88D52, field: 0xE4B06C, barrier: [0x9A6238, 0x7E4E2E] },
    Paint { lane: [0x8D8CA2; 2], film: [0x9D9CB2; 2], dash: 0xD9DAE8, edge: 0xD9DAE8, verge: 0x7A798F, field: 0x85849A, barrier: [0xC9CBD9, 0xF0B93E] },
    Paint { lane: [0x43465E; 2], film: [0x50546E; 2], dash: 0xF2C744, edge: 0xF2C744, verge: 0x757890, field: 0x5C6078, barrier: [0xA9ACBE, 0xF2C744] },
    // The plow has been here, or nobody would see where the road ends.
    Paint { lane: [0x8B9DBD, 0x8698B9], film: [0x9FB1CE, 0x9AACCA], dash: CREAM, edge: 0xF2B830, verge: 0xF4F9FF, field: 0xEEF5FD, barrier: [0xFFFFFF, 0xF2F7FD] },
    Paint { lane: [0xAE7A4C, 0xA06D42], film: [0xBE8C5C, 0xB17F50], dash: 0xE9CB9A, edge: 0xE9CB9A, verge: 0x7F5538, field: 0x1C7F8C, barrier: [0x6B452E, 0x7F5538] },
    Paint { lane: [0x4A3478; 2], film: [0xF6EFE0, 0xF6EFE0], dash: 0xE9B949, edge: 0xE9B949, verge: 0x35245C, field: 0x3F2C6A, barrier: [0xE9B949, 0x35245C] },
];

/// Where one set ends and the next begins, and the road is cut into pieces.
fn cuts(from: f32, to: f32) -> Vec<f32> {
    let mut all = vec![from, to];
    let mut s = (from / 5.0).ceil() * 5.0;
    while s < to {
        all.push(s);
        s += 5.0;
    }
    all.extend(HANGARS.iter().map(|h| (h.0 + h.1) / 2.0));
    all.extend(RAMPS.iter().flat_map(|r| [r.lip - r.long, r.lip + r.back]));
    all.extend([POOL.0, POOL.1]);
    all.retain(|s| (from..=to).contains(s));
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
        let film = film(mid);
        let paint = &PAINTS[film];
        let row = (mid / 5.0).floor() as i32;
        let which = row.rem_euclid(2) as usize;
        let lane = paint.lane[which];
        for side in [-1.0f32, 1.0] {
            let mut on = |x0: f32, x1: f32, y: f32, color: Rgb| {
                strip(&mut m, if side > 0.0 { (x0, x1) } else { (-x1, -x0) }, y, ab, color);
            };
            on(3.85, 7.3, 0.0, lane);
            on(7.3, 7.5, 0.0, if which == 0 { paint.dash } else { lane });
            on(7.5, 11.0, 0.0, lane);
            on(11.0, 11.3, 0.0, paint.edge);
            on(11.3, 13.8, 0.0, paint.verge);
            // Tape along the middle, on every set: what is between belongs to the film.
            on(3.55, 3.85, 0.0, match film { 4 => 0xF2B830, 6 => 0xE9B949, _ => CREAM });
            on(13.8, FIELD, if film == 5 { -1.6 } else { -0.02 }, paint.field);
            if film == 5 {
                // The dock stands on posts in the water.
                let (p, q) = (|y: f32| at(ROAD, side * 13.8, y, a), |y: f32| at(ROAD, side * 13.8, y, b));
                if side > 0.0 { m.quad(q(-1.6), p(-1.6), p(0.0), q(0.0), 0x5B3A28) } else { m.quad(p(-1.6), q(-1.6), q(0.0), p(0.0), 0x5B3A28) };
            }
        }
        let ramp = RAMPS.iter().any(|r| mid > r.lip - r.long && mid < r.lip + r.back);
        if !ramp && !is_wet(0.0, mid) {
            strip(&mut m, (-3.55, 3.55), 0.0, ab, paint.film[which]);
        }
    }
    marks(&mut m, from, to);
    m
}

/// What is painted on the road.
fn marks(m: &mut Shape, from: f32, to: f32) {
    let here = |s: f32| (from..to).contains(&s);
    // White keys and black ones, on the stage.
    for key in 0..keys::COUNT {
        let s = keys::FIRST + keys::LONG * key as f32;
        if here(s) {
            strip(m, (-keys::WIDE, keys::WIDE), PAINT, (s, s + 0.16), DARK);
            if ![2, 6].contains(&(key % 7)) {
                strip(m, (-keys::WIDE, 0.6), PAINT, (s - 0.75 + keys::LONG, s + 0.85 + keys::LONG), DARK);
            }
        }
    }
    // Crossings of a street in the big city.
    for s in [1200.0, 1262.0, 1380.0] {
        for i in 0..12 {
            let x = -10.6 + i as f32 * 1.85;
            if here(s) && !(-3.9..3.5).contains(&x) {
                strip(m, (x, x + 0.95), PAINT, (s, s + 4.0), CREAM);
            }
        }
    }
    // Where the feet come down.
    for (x, s) in FEET {
        if here(s) {
            let parts = 28;
            for k in (0..parts).step_by(2) {
                let p = |k: i32, r: f32| {
                    let (sin, cos) = (k as f32 / parts as f32 * std::f32::consts::TAU).sin_cos();
                    at(ROAD, x + cos * r, PAINT, s + sin * r)
                };
                m.quad(p(k, FOOT + 0.15), p(k, FOOT + 0.6), p(k + 1, FOOT + 0.6), p(k + 1, FOOT + 0.15), 0xF2C744);
            }
        }
    }
    // Where a front will land, with an arrow through its door.
    for s in sim::studio::FRONTS {
        if here(s) {
            let (wide, long) = (sim::studio::FRONT.1, sim::studio::FRONT.0);
            for i in 0..8 {
                let (a, b) = (s - long + i as f32 * long / 8.0, s - long + (i as f32 + 0.5) * long / 8.0);
                for side in [-1.0f32, 1.0] {
                    let x = if side > 0.0 { (wide - 0.6, wide - 0.3) } else { (0.3 - wide, 0.6 - wide) };
                    strip(m, x, PAINT, (a, b), 0x8A5230);
                }
            }
            for i in 0..3 {
                let s = s - long - 7.0 - i as f32 * 5.0;
                let p = |x: f32, ds: f32| at(ROAD, x, PAINT, s + ds);
                m.quad(p(-1.6, 0.0), p(0.0, 1.8), p(0.0, 3.0), p(-1.6, 1.2), CREAM);
                m.quad(p(0.0, 1.8), p(1.6, 0.0), p(1.6, 1.2), p(0.0, 3.0), CREAM);
            }
        }
    }
    // Tracks in the snow, and tire marks on the lot.
    for (range, color) in [((1630.0, 2085.0), 0xC6D6EA), ((180.0, 600.0), 0xC48C54)] {
        let mut s = range.0;
        while s < range.1 {
            if here(s) {
                for x in [-9.95, -8.55, -6.25, -4.85, 4.85, 6.25, 8.55, 9.95] {
                    let off = (s * 0.021 + x).sin() * 0.25;
                    let next = ((s + 5.0) * 0.021 + x).sin() * 0.25;
                    let p = |x: f32, s: f32| at(ROAD, x, PAINT, s);
                    m.quad(p(x + off, s), p(x + off + 0.32, s), p(x + next + 0.32, s + 5.0), p(x + next, s + 5.0), color);
                }
            }
            s += 5.0;
        }
    }
}

/// The two ramps, as the rules know them.
fn ramps() -> Shape {
    let mut m = Shape::new();
    let columns = 14;
    let across: Vec<f32> = (0..=columns).map(|i| -SIDES.1 + 2.0 * SIDES.1 * i as f32 / columns as f32).collect();
    for (i, r) in RAMPS.iter().enumerate() {
        let up = (0..=20).map(|k| r.lip - r.long + r.long * k as f32 / 20.0);
        let down = (1..=6).map(|k| r.lip + r.back * k as f32 / 6.0);
        let along: Vec<f32> = up.chain(down).collect();
        for w in along.windows(2) {
            let mid = (w[0] + w[1]) / 2.0;
            for c in across.windows(2) {
                // Just above the sides of the road, which go on underneath.
                let p = |x: f32, s: f32| at(ROAD, x, floor(ROAD, x, s) + 0.02, s);
                let x = (c[0] + c[1]) / 2.0;
                let steep = x.abs() > SIDES.0;
                let color = match i {
                    0 if mid > r.lip => 0x6C6B82,
                    0 if steep => 0x7F7E95,
                    0 => 0xAEAEC2,
                    _ if mid > r.lip => 0x7F5538,
                    _ if steep => 0xC7553C,
                    _ => ORANGE,
                };
                m.quad(p(c[0], w[0]), p(c[1], w[0]), p(c[1], w[1]), p(c[0], w[1]), color);
            }
        }
    }
    // Arrows up to the lip, laid over the curve.
    for (r, color) in RAMPS.iter().zip([0xD6D7E6, CREAM]) {
        let mut s = r.lip - r.long + 1.5;
        while s + 4.4 < r.lip {
            for i in 0..4 {
                for side in [-1.0f32, 1.0] {
                    let (a, b) = (i as f32 * 0.55, (i + 1) as f32 * 0.55);
                    for k in 0..2 {
                        let p = |x: f32, ds: f32| {
                            let s = s + ds + (2.2 - x) * 0.95;
                            at(ROAD, side * x, floor(ROAD, x, s) + 0.035, s)
                        };
                        let (c, d) = (k as f32 * 0.8, (k + 1) as f32 * 0.8);
                        if side > 0.0 { m.quad(p(a, c), p(b, c), p(b, d), p(a, d), color) } else { m.quad(p(b, c), p(a, c), p(a, d), p(b, d), color) };
                    }
                }
            }
            s += 4.2;
        }
    }
    // Water, a little below its edge.
    let (a, b) = POOL;
    let mut s = a;
    let mut k = 0;
    while s < b - 0.1 {
        strip(&mut m, (-3.4, 3.4), 0.03, (s, s + 3.0), if k % 2 == 0 { 0x2BB5BE } else { 0x3CC4CA });
        strip(&mut m, (-2.6 + (k % 3) as f32, -0.9 + (k % 3) as f32), 0.045, (s + 1.0, s + 1.3), 0xC9F4EF);
        s += 3.0;
        k += 1;
    }
    for x in [-3.55, 3.4] {
        let mut s = a;
        while s < b - 0.1 {
            strip(&mut m, (x, x + 0.15), 0.06, (s, s + 3.0), CREAM);
            s += 3.0;
        }
    }
    for s in [a, b - 0.2] {
        strip(&mut m, (-3.55, 3.55), 0.06, (s, s + 0.2), CREAM);
    }
    m
}

/// What keeps the cars on the road, different on every set.
fn barriers(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    let mut s = from;
    while s < to - 0.1 {
        let film = film(s + 2.5);
        let paint = &PAINTS[film];
        let k = (s / 5.0).round() as i32;
        let r = |n: i32| rand(k, n);
        let inside = HANGARS.iter().any(|h| s + 5.0 > h.0 && s < h.1);
        for side in [-1.0f32, 1.0] {
            let mut it = Shape::new();
            if inside {
                it.cube(v(0.0, 0.45, 0.0), v(0.4, 0.9, 5.0), if k % 2 == 0 { DARK } else { 0xF2C744 });
            } else {
                match film {
                    1 => {
                        // Bales of hay and a fence.
                        if k.rem_euclid(3) == 0 {
                            it.cube(v(0.35, 0.55, 0.0), v(0.9, 1.1, 2.4), 0xF0C869);
                            it.cube(v(0.35, 0.55, 0.0), v(0.94, 1.14, 0.12), 0xC08A3C);
                        }
                        for y in [0.55, 1.05] {
                            it.cube(v(0.25, y, 0.0), v(0.12, 0.2, 5.05), paint.barrier[0]);
                        }
                        it.cube(v(0.25, 0.65, 2.3), v(0.24, 1.3, 0.24), paint.barrier[1]);
                    }
                    2 => {
                        it.cube(v(0.2, 0.35, 0.0), v(0.3, 0.7, 5.05), paint.barrier[0]);
                        it.cube(v(0.2, 0.75, 0.0), v(0.36, 0.14, 5.05), paint.barrier[1]);
                        it.blob(v(1.3 + r(1), 0.3, r(2) * 3.0), v(0.7 + r(3) * 0.7, 0.5 + r(4) * 0.4, 0.8), 0.5, k, 0x9A99AE);
                    }
                    4 => {
                        it.blob(v(1.0, 0.1, 0.0), v(1.15, 0.95 + r(1) * 0.5, 3.6), 0.12, k, 0xFFFFFF);
                        if k.rem_euclid(5) == 0 {
                            // For the plow, which has to find the road again in the morning.
                            for (i, y) in [-0.2, 0.6, 1.2, 1.8, 2.4].into_iter().enumerate() {
                                let to = if i == 0 { 0.6 } else { y + 0.6 };
                                it.rod(v(0.05, y, 0.0), v(0.05, to, 0.0), 0.085, 6, if i % 2 == 0 { 0xE5483B } else { 0xFFFFFF });
                            }
                        }
                    }
                    5 => {
                        it.rod(v(0.35, -1.6, 2.4), v(0.35, 1.25, 2.4), 0.24, 7, paint.barrier[0]);
                        it.cube(v(0.35, 1.3, 2.4), v(0.6, 0.12, 0.6), CREAM);
                        it.rod(v(0.35, 1.0, 2.4), v(0.35, 0.72, 0.0), 0.07, 4, 0xE9CB9A);
                        it.rod(v(0.35, 0.72, 0.0), v(0.35, 1.0, -2.6), 0.07, 4, 0xE9CB9A);
                    }
                    6 => {
                        // Footlights.
                        it.cube(v(0.3, 0.3, 0.0), v(0.5, 0.6, 5.05), paint.barrier[1]);
                        it.cube(v(0.3, 0.64, 0.0), v(0.6, 0.1, 5.05), paint.barrier[0]);
                        for z in [-1.7, 0.0, 1.7] {
                            it.glowing().sphere(v(0.3, 0.85, z), Vec3::splat(0.2), (4, 6), |_, _| 0xFFE9A8).lit();
                        }
                    }
                    _ => {
                        it.cube(v(0.3, 0.45, 0.0), v(0.4, 0.9, 5.05), paint.barrier[0]);
                        it.cube(v(0.3, 0.72, 0.0), v(0.44, 0.24, 2.5), paint.barrier[1]);
                    }
                }
            }
            let place = there(side * HALF_ROAD, 0.0, s + 2.5);
            m.add(&it, if side > 0.0 { place } else { place * Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI)) });
        }
        s += 5.0;
    }
    m
}

/// One of the halls between two films. The name of the next one is over the way in.
fn hangar(i: usize) -> Shape {
    let mut m = Shape::new();
    let (from, to) = HANGARS[i];
    let long = to - from;
    let (half, high) = (14.6, 8.6);
    let walls = [0xE2C9A6, 0xD8B58C][i % 2];
    // Local: z runs from +long / 2, where one drives in, to -long / 2.
    let end = long / 2.0;
    for side in [-1.0f32, 1.0] {
        let x = side * half;
        // The walls, dark on the inside.
        m.cube(v(x + side * 0.6, 5.5, 0.0), v(1.0, 11.0, long), 0x2D2A40);
        m.cube(v(x + side * 5.6, 5.5, 0.0), v(9.0, 11.0, long - 0.4), walls);
        m.block_at(x + side * 5.6, (11.0, 13.6), (4.6, -end, end), (0.4, -end, end), 0xA9ACBE);
        // The doors, pushed aside.
        for z in [end + 0.35, -end - 0.35] {
            m.cube(v(x + side * 7.0, 4.4, z), v(13.0, 8.8, 0.35), 0x5E6E8C);
            for k in 0..5 {
                m.cube(v(x + side * (1.6 + k as f32 * 2.7), 4.4, z + z.signum() * 0.2), v(0.25, 8.6, 0.12), 0x4C5B78);
            }
            // Stripes at the edge, for whoever is late.
            for k in 0..6 {
                m.cube(v(x + side * 0.35, 0.75 + k as f32 * 1.5, z + z.signum() * 0.03), v(0.7, 0.75, 0.42), 0xF2C744);
            }
        }
        // Lamps along the way, and posters of the films.
        for k in 0..5 {
            let z = end - 6.0 - k as f32 * (long - 12.0) / 4.0;
            m.glowing().cube(v(x - side * 0.02, 1.7, z), v(0.16, 0.22, 3.6), 0xFFD27A).lit();
            if k < 4 {
                let mut poster = Shape::new();
                poster.indoors().cube(v(0.0, 0.0, 0.0), v(3.4, 4.6, 0.1), CREAM);
                let film = (i + k + if side > 0.0 { 1 } else { 3 }) % 6 + 1;
                let color = [0, 0xD9793A, 0x3A3A66, 0x4E8F62, 0x5E95CE, 0x1C7F8C, 0x6B4AA8][film];
                poster.cube(v(0.0, 0.0, 0.04), v(3.1, 4.3, 0.1), color);
                props::star(&mut poster, v(0.0, 0.7, 0.11), 1.0, BRASS);
                text(&mut poster, TITLES[film], v(0.0, -1.35, 0.11), 0.75, 2.9, CREAM);
                let z = z - (long - 12.0) / 8.0;
                m.add(&poster, Transform::from_xyz(x - side * 0.02, 5.0, z).with_rotation(Quat::from_rotation_y(-side * std::f32::consts::FRAC_PI_2)));
            }
        }
    }
    // The roof, with girders and a row of lamps that lead through.
    m.cube(v(0.0, 11.2, 0.0), v(half * 2.0 + 2.0, 0.5, long), 0x242238);
    for k in 0..7 {
        let z = end - 3.0 - k as f32 * (long - 6.0) / 6.0;
        m.cube(v(0.0, 10.5, z), v(half * 2.0, 0.8, 0.4), 0x3B3854);
        for x in [-7.4, 7.4] {
            m.glowing().cube(v(x, 10.0, z), v(3.0, 0.12, 0.5), 0xFFF1CC).lit();
        }
    }
    for z in [end, -end] {
        m.cube(v(0.0, (high + 14.6) / 2.0, z), v(half * 2.0 + 20.0, 14.6 - high, 0.7), walls);
        m.cube(v(0.0, 14.8, z), v(half * 2.0 + 21.0, 0.6, 1.2), CREAM);
        m.cube(v(0.0, high + 0.2, z), v(half * 2.0 + 0.4, 0.5, 1.0), 0xF2C744);
    }
    // What is on next.
    let color = [0xD9793A, 0x34345E, 0x3F7D55, 0x4F86C2, 0x176F7C, 0x5C3C9A][i];
    m.cube(v(0.0, 13.3, end + 0.9), v(27.0, 6.4, 0.5), color);
    for (y, x, w, h) in [(16.6, 0.0, 27.8, 0.4), (10.0, 0.0, 27.8, 0.4), (13.3, -13.7, 0.4, 6.6), (13.3, 13.7, 0.4, 6.6)] {
        m.cube(v(x, y, end + 0.95), v(w, h, 0.7), BRASS);
    }
    m.glowing();
    for k in 0..20 {
        let x = -13.0 + k as f32 * 26.0 / 19.0;
        for y in [10.0, 16.6] {
            m.disc(v(x, y, end + 1.33), 0.17, 0xFFF1CC);
        }
    }
    text(&mut m, TITLES[i + 1], v(0.0, 12.7, end + 1.2), 5.2, 25.0, CREAM);
    m.lit();
    text(&mut m, &format!("NOW FILMING ON STAGE {}", i + 1), v(0.0, 15.6, end + 1.2), 1.4, 20.0, BRASS);
    // Behind, only a number.
    let mut back = Shape::new();
    text(&mut back, &format!("STAGE {}", i + 1), v(0.0, 11.7, end + 0.4), 4.0, 20.0, DARK);
    m.add(&back, Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI)));
    let mut placed = Shape::new();
    placed.add(&m, there(0.0, 0.0, (from + to) / 2.0));
    placed
}

/// The yard under everything.
fn yard() -> Shape {
    let mut m = Shape::new();
    let (a, b) = (at(ROAD, 0.0, 0.0, 0.0), at(ROAD, 0.0, 0.0, 3000.0));
    let (low, high) = (a.min(b) - 2600.0, a.max(b) + 2600.0);
    m.floor((low.x, high.x), (low.z, high.z), -1.75, YARD);
    m
}

/// From further away than this nothing of a set is seen, because there is always a hangar in between.
pub const FAR: &[(f32, Less)] = &[(260.0, Less::Faces(0.12)), (640.0, Less::Faces(9.0))];

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![Box::new(yard), Box::new(ramps)];
    let count = ((LAST - FIRST) / 100.0) as usize;
    for i in 0..count {
        let from = FIRST + i as f32 * 100.0;
        jobs.push(Box::new(move || road(from, from + 100.0)));
    }
    let roads = jobs.len();
    for i in 0..count {
        let from = FIRST + i as f32 * 100.0;
        jobs.push(Box::new(move || barriers(from, from + 100.0)));
    }
    let halls = jobs.len();
    for i in 0..HANGARS.len() {
        jobs.push(Box::new(move || hangar(i)));
    }
    build_all(jobs)
        .into_iter()
        .enumerate()
        .map(|(i, shape)| match i {
            i if i < roads || i >= halls => Piece::from(shape),
            _ => Piece { afar: FAR, ..Piece::from(shape) },
        })
        .collect()
}
