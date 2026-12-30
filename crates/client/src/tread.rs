//! The tire in the picture on the page about tuning, one for each of `sim::Tires`: what tells them apart is their tread and
//! the ring on their side.
//!
//! It is drawn like everything else there, from shapes, but in flat colors, as nothing about it depends on the light. All
//! sizes are shares of the tire's radius. How the wheels of the cars themselves look is not decided here.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use sim::Tires;

use crate::{
    art::{Rgb, Shape},
    menu::Id,
    preview::{HALF, SHOP_SIZE},
};

/// What the picture on the page about tuning is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Tires,
    Height,
    Camber,
}

impl Topic {
    /// The other rows leave the picture as it is.
    pub fn of(row: Id) -> Option<Self> {
        match row {
            Id::Tires => Some(Self::Tires),
            Id::Height => Some(Self::Height),
            Id::Camber => Some(Self::Camber),
            _ => None,
        }
    }
}

const RUBBER: Rgb = 0x1D1830;
const EDGE: Rgb = 0x120D22;
const TREAD: Rgb = 0x453A63;
const SHINE: Rgb = 0x352B50;
const RIM: Rgb = 0xEEF1F6;
const SPOKE: Rgb = 0xC9CFDA;
const FLOOR: Rgb = 0x5E5178;
const SHADE: Rgb = 0x46366C;

/// Pixels of the picture for the radius, and how wide the picture is.
const RADIUS: f32 = 150.0;
const WIDE: f32 = 656.0;
/// Where the middle of the side is in it.
const MIDDLE: (f32, f32) = (122.0, 214.0);
/// How wide the tire is.
const ACROSS: f32 = 1.25;
/// Raised blocks stand this far out.
const TALL: f32 = 0.085;

/// How far away the eye is, so that all of that fits.
fn away() -> f32 {
    WIDE * SHOP_SIZE.1 / SHOP_SIZE.0 / RADIUS / 2.0 / HALF
}

pub fn eye() -> Transform {
    Transform::from_xyz(0.0, 0.0, away())
}

/// A place in the picture, this far behind the middle of the scene.
fn behind(x: f32, y: f32, deep: f32) -> Vec3 {
    let share = (away() + deep) / away() / RADIUS;
    Vec3::new((x - WIDE / 2.0) * share, (WIDE * SHOP_SIZE.1 / SHOP_SIZE.0 / 2.0 - y) * share, -deep)
}

/// A place on the tire: `round` from the top towards us and down, `out` from the axle, and `into` from the side that we see.
fn on(round: f32, out: f32, into: f32) -> Vec3 {
    let (side, front) = (Vec3::new(-0.766, 0.0, 0.643), Vec3::new(0.643, 0.0, 0.766));
    behind(MIDDLE.0, MIDDLE.1, 0.0) + (front * round.sin() + Vec3::Y * round.cos()) * out - side * into
}

/// A piece of the tread, over whatever is under it. `slant` is how much further round it is on its inner end.
fn strip(it: &mut Shape, into: (f32, f32), round: (f32, f32), slant: f32, out: f32, color: Rgb) {
    let steps = (((round.1 - round.0) / 0.1).ceil() as usize).max(1);
    let at = |i: usize| round.0 + (round.1 - round.0) * i as f32 / steps as f32;
    // What is slanted goes around the tire on its way across, and a flat piece would dip into it.
    let parts = if slant == 0.0 { 1 } else { 6 };
    let across = |k: usize| k as f32 / parts as f32;
    for i in 0..steps {
        for k in 0..parts {
            let [near, far] = [across(k), across(k + 1)].map(|share| (slant * share, into.0 + (into.1 - into.0) * share));
            let (up, down) = (at(i), at(i + 1));
            it.quad(on(down + near.0, out, near.1), on(down + far.0, out, far.1), on(up + far.0, out, far.1), on(up + near.0, out, near.1), color);
        }
    }
}

/// A band around the axle on the side, this far in front of it.
fn band(it: &mut Shape, out: (f32, f32), over: f32, color: Rgb) {
    const STEPS: usize = 72;
    for i in 0..STEPS {
        let [a, b] = [i, i + 1].map(|i| i as f32 / STEPS as f32 * TAU);
        it.quad(on(b, out.0, -over), on(b, out.1, -over), on(a, out.1, -over), on(a, out.0, -over), color);
    }
}

/// A block of the tread, with a dark edge around its top.
fn block(it: &mut Shape, into: (f32, f32), round: f32, long: f32) {
    const SLANT: f32 = 0.05;
    let corners = |out: f32, less: f32| {
        let (from, to, up, down) = (into.0 + less, into.1 - less, round + less, round + long - less);
        [on(down, out, from), on(down + SLANT, out, to), on(up + SLANT, out, to), on(up, out, from)]
    };
    let (foot, top, face) = (corners(1.0, 0.0), corners(1.0 + TALL, 0.0), corners(1.0 + TALL + 0.004, 0.022));
    for i in 0..4 {
        let next = (i + 1) % 4;
        it.quad(foot[i], foot[next], top[next], top[i], EDGE);
    }
    it.quad(top[0], top[1], top[2], top[3], EDGE);
    it.quad(face[0], face[1], face[2], face[3], RUBBER);
}

/// The tire of this kind, on the ground, as `eye` sees it.
pub fn draw(tires: Tires) -> Shape {
    let mut it = Shape::new();
    it.glowing();
    let ground = [(-40.0, 480.0), (700.0, 480.0), (700.0, 297.6), (-40.0, 337.2)].map(|(x, y)| behind(x, y, 4.0));
    it.quad(ground[0], ground[1], ground[2], ground[3], FLOOR);
    for i in 0..40 {
        let rim = |i: usize| (i as f32 / 40.0 * TAU).sin_cos();
        let at = |(sin, cos): (f32, f32)| behind(225.0 + 165.0 * cos, 366.0 - 24.0 * sin, 3.9);
        it.tri(behind(225.0, 366.0, 3.9), at(rim(i)), at(rim(i + 1)), SHADE);
    }
    // A dark line around all of it: the same outline, a little larger and further back.
    let back = |p: Vec3| eye().translation + (p - eye().translation) * 1.3;
    let outline: Vec<Vec3> = (0..=30)
        .map(|i| on(TAU - i as f32 / 30.0 * PI, 1.02, 0.0))
        .chain((0..=30).map(|i| on(PI - i as f32 / 30.0 * PI, 1.02, ACROSS)))
        .map(back)
        .collect();
    let middle = back(on(0.0, 0.0, ACROSS / 2.0));
    for i in 0..outline.len() {
        it.tri(middle, outline[i], outline[(i + 1) % outline.len()], EDGE);
    }

    // Past the top and the bottom, as the eye is close enough to see a little of that.
    let round = (-0.2, PI + 0.2);
    let rough = tires == Tires::OffRoad;
    strip(&mut it, (0.0, ACROSS), round, 0.0, 1.0, if rough { TREAD } else { RUBBER });
    // In parts of its width.
    let part = |from: f32, to: f32| (from * ACROSS, to * ACROSS);
    let line = |it: &mut Shape, from: f32, to: f32, color: Rgb| strip(it, part(from, to), round, 0.0, 1.004, color);
    let groove = |it: &mut Shape, from: f32, to: f32, at: f32, long: f32, slant: f32| strip(it, part(from, to), (at, at + long), slant, 1.004, TREAD);
    match tires {
        Tires::Street => {
            line(&mut it, 0.31, 0.385, TREAD);
            line(&mut it, 0.625, 0.70, TREAD);
            for i in 0..13 {
                let at = i as f32 * 0.255 - 0.1;
                groove(&mut it, 0.06, 0.23, at + 0.08, 0.05, -0.08);
                groove(&mut it, 0.78, 0.97, at, 0.05, 0.10);
            }
        }
        // Nothing but a shine.
        Tires::Slick => line(&mut it, 0.19, 0.42, SHINE),
        Tires::Drift => {
            line(&mut it, 0.46, 0.54, TREAD);
            for i in 0..8 {
                let at = i as f32 * 0.42 - 0.1;
                groove(&mut it, 0.08, 0.40, at, 0.09, 0.16);
                groove(&mut it, 0.60, 0.92, at + 0.16, 0.09, -0.16);
            }
        }
        Tires::OffRoad => {
            for i in 0..12 {
                let at = i as f32 * PI / 11.0 - 0.1;
                block(&mut it, part(0.02, 0.30), at, 0.19);
                block(&mut it, part(0.36, 0.63), at + 0.13, 0.19);
                block(&mut it, part(0.69, 0.98), at, 0.19);
            }
        }
    }

    // The side, from the outside in, each a little in front of the last one.
    band(&mut it, (0.0, 1.0), 0.002, RUBBER);
    band(&mut it, (0.985, 1.01), 0.004, EDGE);
    let (color, wide) = match tires {
        Tires::Street | Tires::OffRoad => (0x4B4168, 0.04),
        Tires::Slick => (0xF5B82E, 0.04),
        Tires::Drift => (0xF0813A, 0.09),
    };
    band(&mut it, (0.84 - wide / 2.0, 0.84 + wide / 2.0), 0.004, color);
    band(&mut it, (0.0, 0.675), 0.006, EDGE);
    band(&mut it, (0.58, 0.645), 0.008, RIM);
    for i in 0..5 {
        let turn = i as f32 / 5.0 * TAU;
        // Narrow in the middle, and with a dark edge.
        for (more, over, color) in [(0.012, 0.010, EDGE), (0.0, 0.012, SPOKE)] {
            let half = |out: f32| match out {
                0.58 => 0.16,
                0.28 => 0.20,
                _ => 0.62,
            };
            for (near, far) in [(0.15, 0.28), (0.28, 0.58)] {
                let at = |way: f32, out: f32| on(turn + way * (half(out) + more / out), out, -over);
                it.quad(at(1.0, near), at(1.0, far), at(-1.0, far), at(-1.0, near), color);
            }
        }
    }
    for (out, over, color) in [(0.195, 0.014, EDGE), (0.18, 0.016, SPOKE), (0.08, 0.018, RIM)] {
        band(&mut it, (0.0, out), over, color);
    }
    it
}
