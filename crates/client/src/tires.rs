//! Tires. All wheels of cars have theirs from here, but not those of bikes and of the lowriders, which are too narrow for a tread.
//! A tire lies with its axle along y and its outside up, as wheels are drawn, and `w` is half as wide as it is.
//!
//! Whatever repeats on its way round would seem to stand or to roll backwards as soon as it turns, so `spun` takes the
//! tread away early and leaves one calm color of it. Only what goes all the way round may stay.

use crate::{art::{Rgb, Shape}, bodywork::RUBBER, scene::ACCENT};
use bevy::prelude::*;
use std::{cell::Cell, f32::consts::TAU, sync::OnceLock};

/// What touches the road, a step lighter than the grooves in it.
const TOP: Rgb = 0x2B2540;
/// The side, and what is raised on it.
const WALL: Rgb = 0x2E2743;
const RAISED: Rgb = 0x463D63;
/// The blocks of the rough one, lighter than any other tread, or they are lost against each other.
const BLOCK: Rgb = 0x4A4068;
/// The ring of the one for drifting, wide and orange, so that nobody takes it for another.
const DRIFT: Rgb = 0xF0813A;
/// Where the part that rolls ends and the side begins, in shares of the radius and of half the width.
pub const SIDE: (f32, f32) = (0.90, 1.02);

/// Only looks so far: all but the first are drafts that `--tires NAME` shows, and nobody can choose them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tread {
    #[default]
    Street,
    Slick,
    Drift,
    Rough,
    /// For the traffic, which is many cars and never close for long.
    Plain,
}

static SHOWN: OnceLock<Tread> = OnceLock::new();
thread_local!(static PLAIN: Cell<bool> = const { Cell::new(false) });

/// Whatever is drawn in there has plain tires.
pub fn plainly<T>(draw: impl FnOnce() -> T) -> T {
    let before = PLAIN.replace(true);
    let done = draw();
    PLAIN.set(before);
    done
}

impl Tread {
    pub fn show(name: &str) {
        let it = [("slick", Self::Slick), ("drift", Self::Drift), ("rough", Self::Rough)].into_iter().find(|(key, _)| *key == name);
        let _ = SHOWN.set(it.map_or(Self::Street, |(_, tread)| tread));
    }

    pub fn shown() -> Self {
        if PLAIN.get() { Self::Plain } else { SHOWN.get().copied().unwrap_or_default() }
    }
}

/// One that is ready for a rim, which begins at 0.74 of `r`. `wall` is for those whose side has a color of its own.
pub fn tire(m: &mut Shape, r: f32, w: f32, wall: Option<Rgb>) {
    let tread = Tread::shown();
    if tread == Tread::Plain {
        let all = [(0.60, -1.0), (0.94, -1.0), (1.0, -0.72), (1.0, 0.72), (0.95, 0.98), (0.74, 1.02), (0.68, 0.96)];
        m.lathe(Vec3::ZERO, &all.map(|(out, y)| (r * out, w * y)), 24, |i| if i == 4 { wall.unwrap_or(WALL) } else { RUBBER });
        return;
    }
    rolling(m, r, w, SIDE);
    let raised = match tread {
        _ if wall.is_some() => wall,
        Tread::Street | Tread::Rough | Tread::Plain => Some(RAISED),
        Tread::Slick => Some(ACCENT),
        Tread::Drift => Some(DRIFT),
    }.unwrap_or(RAISED);
    // How far out the ring on the side begins and ends.
    let (from, to) = match tread {
        Tread::Street | Tread::Rough | Tread::Plain => (0.845, 0.805),
        Tread::Slick => (0.830, 0.805),
        Tread::Drift => (0.865, 0.785),
    };
    let side = [(0.90, 1.02), (from + 0.006, 1.025), (from, 1.06), (to, 1.06), (0.74, 1.02), (0.68, 0.96)];
    m.lathe(Vec3::ZERO, &side.map(|(out, y)| (r * out, w * y)), 24, |i| match i {
        1 | 2 => raised,
        4 => RUBBER,
        _ => wall.unwrap_or(WALL),
    });
}

/// The part that rolls, from the inside over the tread and round the shoulder to `end`, which is `SIDE` for most.
pub fn rolling(m: &mut Shape, r: f32, w: f32, end: (f32, f32)) {
    let tread = Tread::shown();
    let inner = [(0.60, -1.0), (0.93, -0.98), (0.985, -0.82)];
    let outer = [(0.985, 0.82), (0.950, 0.97), end];
    let groove = |y: f32, half: f32, deep: f32| [(1.0, y - half), (1.0 - deep, y), (1.0, y + half)];
    let middle: Vec<(f32, f32)> = match tread {
        Tread::Slick | Tread::Plain => vec![(1.0, -0.55), (1.0, 0.55)],
        Tread::Street => [groove(-0.25, 0.10, 0.045), groove(0.25, 0.10, 0.045)].concat(),
        Tread::Drift => [&[(1.0, -0.62)], &groove(0.0, 0.07, 0.025)[..], &[(1.0, 0.62)]].concat(),
        // The blocks are put on this.
        Tread::Rough => vec![(0.93, -0.80), (0.93, 0.80)],
    };
    let (inner, outer) = if tread == Tread::Rough { (&inner[..2], &outer[1..]) } else { (&inner[..], &outer[..]) };
    let all: Vec<_> = [inner, &middle, outer].concat();
    let color = |i: usize| {
        let (a, b) = (all[i], all[i + 1]);
        if tread == Tread::Rough || a.0.min(b.0) < 0.94 && a.1.abs() > 0.9 { RUBBER } else if a.1.abs() < 0.5 && b.1.abs() < 0.5 && a.0 != b.0 { RUBBER } else { TOP }
    };
    // On the one for drifting, slanted cuts run in from both shoulders. They are hardly deep, so they are only a color there.
    let slant = |i: usize| if tread == Tread::Drift && (all[i].0, all[i].1.abs()) == (1.0, 0.62) { TAU / 48.0 } else { 0.0 };
    let rows: Vec<Vec<Vec3>> = (0..all.len()).map(|i| (0..=24).map(|k| {
        let a = (k % 24) as f32 / 24.0 * TAU + slant(i);
        Vec3::new(a.cos() * r * all[i].0, all[i].1 * w, -a.sin() * r * all[i].0)
    }).collect()).collect();
    m.skin(&rows, |i, k| Some(if tread == Tread::Drift && k % 3 == 0 && slant(i) != slant(i + 1) && all[i].0.min(all[i + 1].0) > 0.99 { RUBBER } else { color(i) }));
    if tread == Tread::Rough {
        // Wide blocks round both shoulders, by turns, and smaller ones between them.
        for i in 0..12 {
            for (side, half) in [(1.0, 0.0), (-1.0, 0.5)] {
                let a = (i as f32 + half) / 12.0 * TAU;
                block(m, r, w, (a, 0.17), &[(0.90, side), (0.965, side * 0.97), (1.0, side * 0.80), (1.0, side * 0.36), (0.93, side * 0.32)]);
            }
            block(m, r, w, ((i as f32 + 0.25) / 12.0 * TAU, 0.10), &[(0.93, 0.24), (1.0, 0.20), (1.0, -0.20), (0.93, -0.24)]);
        }
    }
}

/// One block of a tread, `half` of an angle to both sides of `a`: along these points over it, and closed down to the rubber.
fn block(m: &mut Shape, r: f32, w: f32, (a, half): (f32, f32), over: &[(f32, f32)]) {
    let on = |a: f32, (out, y): (f32, f32)| Vec3::new(a.cos() * r * out, y * w, -a.sin() * r * out);
    // As the outside is up, it goes from there down, or the other way round for the inner shoulder.
    let up = over[0].1 < over[over.len() - 1].1;
    let (from, to) = if up { (a - half, a + half) } else { (a + half, a - half) };
    for two in over.windows(2) {
        let [p, q] = [two[0], two[1]];
        m.quad(on(from, p), on(to, p), on(to, q), on(from, q), BLOCK);
        let low = |p: (f32, f32)| (p.0.min(0.90), p.1);
        m.quad(on(from, low(p)), on(from, p), on(from, q), on(from, low(q)), RUBBER);
        m.quad(on(to, p), on(to, low(p)), on(to, low(q)), on(to, q), RUBBER);
    }
}
