//! Bunker Hill, in plain gray: the track with its jumps, and the hill that it goes over. The rules are in
//! `sim/src/motocross.rs`.
//!
//! The track is laid along its floor, and its sides fall off to the land around it. That is a mesh of its own, which lies
//! lower under the track, so the two only meet beside it.

use std::sync::LazyLock;

use bevy::prelude::*;
use sim::{LANE_WIDTH, Mode, Road, motocross::{BENDS, HALF, LAP, SANDY, packed}};

use super::{FIELD, LOOSE, PACKED, THICK, WALL, barrier, board};
use crate::{
    art::{Rgb, Shape, build_all},
    courses::Piece,
    scene,
    track::{at, facing},
};

const ROAD: Road = Road::BunkerHill;
const SAND: [Rgb; 2] = [0xC9C6BE, 0xCFCCC4];
/// Meters of the track in one step of its shape, and in one piece.
const STEP: f32 = 1.0;
const PIECE: f32 = 100.0;
/// The edges are low. Boards and posts stand outside of them.
const EDGE: f32 = 0.35;
/// From the middle of the track to where its side has reached the land, and to where it has gone into it.
const SIDE: f32 = 11.7;
const GONE: f32 = 14.5;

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
                [at(ROAD, side * (HALF + THICK), ROAD.floor(side * HALF, s) + 0.02, s), on(SIDE, -0.25), on(GONE, 1.6)]
            };
            let (from, to) = (down(a), down(b));
            for k in 0..2 {
                let q = [from[k], from[k + 1], to[k + 1], to[k]];
                if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], LOOSE[tone]) } else { m.quad(q[1], q[0], q[3], q[2], LOOSE[tone]) };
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
            // A checkered hill shows how steep it is, and how fast one goes.
            let color = if (i / 3 + k / 3) % 2 == 0 { FIELD } else { 0xB9BBC3 };
            m.quad(q[0], q[1], q[2], q[3], color);
        }
    }
    let (from, to) = (low - 2600.0, high + 2600.0);
    m.floor((from.x, to.x), (from.y, to.y), LOW, FIELD);
    m
}

/// Boards with an arrow on the outside of each bend, and a pair of posts where a jump goes up that one may want to fly.
fn signs() -> Shape {
    let mut m = Shape::new();
    let mut stands = |shape: &Shape, x: f32, s: f32, turned: f32| {
        let p = at(ROAD, x, 0.0, s);
        m.add(shape, Transform::from_xyz(p.x, beside(x, s), p.z).with_rotation(facing(ROAD, s, turned)));
    };
    let (left, right) = (board(1.0), board(-1.0));
    for (start, end, radius) in BENDS {
        let out = -radius.signum();
        for share in [0.3, 0.7] {
            let s = start + (end - start) * share;
            stands(if radius < 0.0 { &left } else { &right }, out * (HALF + 4.0), s, -0.5 * out);
        }
    }
    let mut post = Shape::new();
    post.rod(Vec3::NEG_Y, Vec3::Y * 2.4, 0.09, 6, WALL[1]).rod(Vec3::Y * 2.4, Vec3::Y * 3.2, 0.12, 6, WALL[0]);
    for lip in [347.0, 503.5, 621.0, 772.0, 1073.0, 1254.0] {
        for side in [-1.0, 1.0] {
            stands(&post, side * (HALF + 1.6), lip, 0.0);
        }
    }
    m
}

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![Box::new(ground), Box::new(signs)];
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
        let mut letters = Shape::new();
        crate::lettering::letters_in(&mut letters, crate::signs::Face::Slab, "FINISH", 1.05, WALL[1]);
        words.add(&letters, Transform::from_xyz(0.0, 0.0, 0.03));
        m.add(&words, Transform::from_xyz(LANE_WIDTH - side, 5.9, z).with_rotation(Quat::from_rotation_y(turn)));
    }
    scene::lamp_box(&mut m);
    m
}
