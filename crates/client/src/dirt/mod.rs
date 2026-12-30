//! Divot Downs, in plain gray: only what one needs to see to drive it. The rules are in `sim/src/dirt.rs`.
//!
//! All laps are the same place, so it is built once, for the first of them.

use bevy::prelude::*;
use sim::{HALF_ROAD, Mode, Road, dirt::{LAP, packed}};

use crate::{
    art::{Rgb, Shape, build_all},
    courses::{CourseLook, Piece},
    scene,
    track::{at, facing},
};

const ROAD: Road = Road::DivotDowns;

const PACKED: [Rgb; 2] = [0x74767F, 0x7A7C85];
const LOOSE: [Rgb; 2] = [0x9C9EA7, 0xA2A4AD];
const FIELD: Rgb = 0xC0C2C9;
const WALL: [Rgb; 2] = [0xE4E5EA, 0x4C5160];
/// Meters of the road in one step of its shape, and in one piece.
const STEP: f32 = 4.0;
const PIECE: f32 = 100.0;

/// The road and its barriers from there on.
fn road(from: f32) -> Shape {
    let mut m = Shape::new();
    for i in 0..(PIECE / STEP) as usize {
        let (a, b) = (from + i as f32 * STEP, from + (i + 1) as f32 * STEP);
        let ((a0, a1), (b0, b1)) = (packed(a), packed(b));
        let edge = HALF_ROAD + 0.2;
        for (a_from, a_to, b_from, b_to, tone) in [(-edge, a0, -edge, b0, LOOSE), (a0, a1, b0, b1, PACKED), (a1, edge, b1, edge, LOOSE)] {
            let p = |x: f32, s: f32| at(ROAD, x, 0.0, s);
            m.quad(p(a_from, a), p(a_to, a), p(b_to, b), p(b_from, b), tone[i % 2]);
        }
        for side in [-1.0, 1.0] {
            let p = |out: f32, y: f32, s: f32| at(ROAD, side * (HALF_ROAD + out), y, s);
            let color = WALL[i / 2 % 2];
            // The face to the road, the top, and the back.
            for (from, to) in [((0.05, 0.0), (0.05, 0.9)), ((0.05, 0.9), (0.4, 0.9)), ((0.4, 0.9), (0.4, -0.05))] {
                let q = [p(from.0, from.1, a), p(from.0, from.1, b), p(to.0, to.1, b), p(to.0, to.1, a)];
                if side > 0.0 { m.quad(q[0], q[3], q[2], q[1], color) } else { m.quad(q[0], q[1], q[2], q[3], color) };
            }
        }
    }
    m
}

/// Grass will be here, with stripes from a mower that say how fast one goes.
fn field() -> Shape {
    let mut m = Shape::new();
    let corners = (0..20).map(|i| at(ROAD, 0.0, 0.0, i as f32 * LAP / 20.0));
    let (low, high) = corners.fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
    m.floor((low.x - 2600.0, high.x + 2600.0), (low.z - 2600.0, high.z + 2600.0), -0.05, FIELD);
    m
}

/// Boards with an arrow before each turn, and posts along the outside to judge the speed by.
fn signs() -> Shape {
    let mut m = Shape::new();
    for turn in sim::dirt::BENDS {
        for i in 0..6 {
            let s = turn.0 + 30.0 + i as f32 * 28.0;
            let mut board = Shape::new();
            board.cube(Vec3::new(0.0, 1.9, 0.0), Vec3::new(2.6, 1.4, 0.12), WALL[1]);
            for x in [-0.9, 0.9] {
                board.rod(Vec3::new(x, 0.0, 0.0), Vec3::new(x, 1.3, 0.0), 0.06, 5, WALL[1]);
            }
            for y in [-1.0, 1.0] {
                let (tip, end) = (Vec3::new(-0.6, 1.9, 0.09), Vec3::new(0.35, 1.9 + y * 0.5, 0.09));
                board.rod(tip, end, 0.09, 4, WALL[0]);
            }
            m.add(&board, Transform::from_translation(at(ROAD, HALF_ROAD + 1.8, 0.0, s)).with_rotation(facing(ROAD, s, -0.5)));
        }
    }
    m
}

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![Box::new(field), Box::new(signs)];
    for i in 0..(LAP / PIECE) as usize {
        jobs.push(Box::new(move || road(i as f32 * PIECE)));
    }
    build_all(jobs).into_iter().map(Piece::from).collect()
}

pub fn finish(_: Mode) -> Shape {
    // The lamps of the start hang from the same arch, as everybody comes by here on every lap.
    let mut m = scene::race_finish();
    scene::lamp_box(&mut m);
    m
}

pub fn look() -> CourseLook {
    CourseLook { sea: false, ..crate::quarry::look() }
}
