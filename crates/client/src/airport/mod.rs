//! Final Approach: from departures over the apron and through a cargo plane onto a runway that is in use.
//!
//! For now a grey road and plain shapes, to try out the rules on. `props` is what the airport works with, `jet` is the
//! plane that lands, and `shows` is what moves and is heard. Where everything is stands in `sim::airport`.

use bevy::prelude::*;
use sim::{HALF_ROAD, Mode, Road, airport::BAGS};

use crate::{
    art::{Rgb, Shape, build_all},
    courses::{CourseLook, Piece},
    crowd::Seat,
    scene,
    track::{at, facing},
};

pub mod jet;
pub mod props;
pub mod shows;

pub use shows::liven;

const ROAD: Road = Road::FinalApproach;
/// Everything between these is made here.
pub const OWN: std::ops::Range<f32> = -2000.0..9000.0;
const FIRST: f32 = -700.0;
const LAST: f32 = 3900.0;

const TAR: [Rgb; 2] = [0x7F818C, 0x7A7C87];
const LINE: Rgb = 0xE6E6E6;
const VERGE: Rgb = 0x9A9CA6;
const FIELD: Rgb = 0xB4B6BE;
const WALL: Rgb = 0xCDCED4;
const YELLOW: Rgb = 0xF2C230;
const DARK: Rgb = 0x23283A;
const BLUE: Rgb = 0x1E4F9C;
const MINT: Rgb = 0x9FD8C4;
const CREAM: Rgb = 0xF6EBD2;
const AMBER: Rgb = 0xFFA63C;
/// How high the sheets of paint lie over the ground.
const PAINT: f32 = 0.016;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Along the road from here on.
fn there(x: f32, y: f32, s: f32) -> Transform {
    Transform::from_translation(at(ROAD, x, y, s)).with_rotation(facing(ROAD, s, 0.0))
}

/// A flat thing from its front, counter-clockwise, and how far back it goes.
fn slab(m: &mut Shape, front: [Vec3; 4], back: Vec3, color: Rgb) {
    let [a, b, c, d] = front;
    let rear = front.map(|p| p + back);
    m.quad(a, b, c, d, color).quad(rear[3], rear[2], rear[1], rear[0], color);
    for i in 0..4 {
        let j = (i + 1) % 4;
        m.quad(front[j], front[i], rear[i], rear[j], color);
    }
}

fn strip(m: &mut Shape, x: (f32, f32), y: f32, (a, b): (f32, f32), color: Rgb) {
    let p = |x: f32, s: f32| at(ROAD, x, y, s);
    m.quad(p(x.0, a), p(x.1, a), p(x.1, b), p(x.0, b), color);
}

fn road(from: f32) -> Shape {
    let mut m = Shape::new();
    for i in 0..20 {
        let ab = (from + i as f32 * 5.0, from + i as f32 * 5.0 + 5.0);
        let (mid, tar) = (ab.0 + 2.5, TAR[i % 2]);
        for side in [-1.0f32, 1.0] {
            let mut on = |x0: f32, x1: f32, color: Rgb| strip(&mut m, if side > 0.0 { (x0, x1) } else { (-x1, -x0) }, 0.0, ab, color);
            on(3.55, 3.85, LINE);
            on(3.85, 7.3, tar);
            on(7.3, 7.5, if i % 2 == 0 { LINE } else { tar });
            on(7.5, 11.0, tar);
            on(11.0, 11.3, LINE);
            on(11.3, HALF_ROAD + 0.8, VERGE);
            let wall = Transform::from_translation(at(ROAD, side * (HALF_ROAD + 0.2), 0.45, mid)).with_rotation(facing(ROAD, mid, 0.0));
            let mut block = Shape::new();
            block.cube(Vec3::ZERO, Vec3::new(0.4, 0.9, 5.05), WALL);
            m.add(&block, wall);
        }
        let bags = mid > BAGS.0 && mid < BAGS.1;
        strip(&mut m, (-3.55, 3.55), 0.0, ab, if bags { VERGE } else { tar });
    }
    m
}

/// The field under everything.
fn field() -> Shape {
    let mut m = Shape::new();
    let (a, b) = (at(ROAD, 0.0, 0.0, 0.0), at(ROAD, 0.0, 0.0, 3000.0));
    let (low, high) = (a.min(b) - 2600.0, a.max(b) + 2600.0);
    m.floor((low.x, high.x), (low.z, high.z), -0.3, FIELD);
    m
}

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![
        Box::new(field),
        Box::new(props::ramps),
        Box::new(props::belt),
        Box::new(props::hatching),
        Box::new(props::poles),
        Box::new(|| {
            let mut m = Shape::new();
            m.add(&props::engine(), there(props::MOUTH.0, 0.0, props::MOUTH.2));
            m
        }),
    ];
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
    CourseLook { sea: false, ..crate::quarry::look() }
}
