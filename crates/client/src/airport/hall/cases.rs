//! Luggage: the four large cases on the belt, each with a face and a past, and the loose bags on the belts beside it.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use super::super::{BLUE, CREAM, DARK, MINT, ORANGE, STEEL, YELLOW, jet::round, v};
use crate::{
    art::{Rgb, Shape, Surface},
    signs::{Corner, Icon, disk, fade, icon, sheet},
};

pub const COLORS: [Rgb; 4] = [YELLOW, MINT, BLUE, CREAM];

const WHITE: Rgb = 0xFFFDF2;
const LEATHER: Rgb = 0x8A5A3A;

/// Stands on its wheels, as big as the rules say. What it has been through depends on its color.
pub fn suitcase(color: Rgb) -> Shape {
    let mut m = plain(color);
    let who = COLORS.iter().position(|&c| c == color).unwrap_or(0);
    for side in [-1.0f32, 1.0] {
        let mut it = Shape::new();
        stickers(&mut it, who, side);
        m.add(&it, Transform::from_xyz(side * HALF, 0.0, 0.0).with_rotation(Quat::from_rotation_y(side * FRAC_PI_2)));
    }
    // It looks back at whoever comes after it.
    let mut it = Shape::new();
    face(&mut it, who);
    m.add(&it, Transform::from_xyz(0.0, 0.0, LONG + 0.003));
    m
}

/// Half as wide and half as long as one of them.
const HALF: f32 = 0.8;
const LONG: f32 = 1.2;

/// The same without a face and a past, for where nobody looks that closely.
pub fn plain(color: Rgb) -> Shape {
    let mut m = Shape::new();
    let who = COLORS.iter().position(|&c| c == color).unwrap_or(0);
    let (half, long, low, high) = (HALF, LONG, 0.3, 2.42);
    let shade = fade(color, DARK, 0.22);
    // Its corners are cut.
    let c = 0.16;
    let ring = |y: f32, off: f32| [(half - off, long - c - off), (half - c - off, long - off), (c - half + off, long - off), (off - half, long - c - off), (off - half, c - long + off), (c - half + off, off - long), (half - c - off, off - long), (half - off, c - long + off)].map(|(x, z)| v(x, y, z));
    let (foot, a, b, top) = (ring(low, c * 0.6), ring(low + c, 0.0), ring(high - c, 0.0), ring(high, c));
    for i in 0..8 {
        let j = (i + 1) % 8;
        let corner = if i % 2 == 0 && who == 1 { LEATHER } else { color };
        m.quad(a[j], a[i], b[i], b[j], corner).quad(b[j], b[i], top[i], top[j], if i % 2 == 0 { corner } else { color }).quad(foot[j], foot[i], a[i], a[j], shade);
        m.tri(v(0.0, high, 0.0), top[j], top[i], color).tri(v(0.0, low, 0.0), foot[i], foot[j], shade);
    }
    // All the way around it, where it opens.
    m.cube(v(0.0, 1.36, 0.0), v(half * 2.0 + 0.02, 0.07, long * 2.0 - 0.36), DARK);
    match who {
        0 => {
            for z in [-0.72, -0.24, 0.24, 0.72] {
                m.cube(v(0.0, (low + high) / 2.0, z), v(half * 2.0 + 0.04, high - low + 0.04, 0.14), shade);
            }
        }
        1 | 3 => {
            for z in [-0.62, 0.62] {
                m.cube(v(0.0, (low + high) / 2.0, z), v(half * 2.0 + 0.04, high - low + 0.04, 0.2), if who == 1 { LEATHER } else { BLUE });
            }
        }
        // Packed by somebody who sat on it. One belt is all that keeps it shut.
        _ => {
            m.cube(v(0.0, (low + high) / 2.0, 0.0), v(half * 2.0 + 0.07, high - low + 0.07, 0.26), ORANGE);
        }
    }
    for (x, z) in [(-0.55, -0.85), (0.55, -0.85), (-0.55, 0.85), (0.55, 0.85)] {
        m.wheel(v(x, 0.18, z), 0.18, 0.16, CREAM);
    }
    for x in [-0.3, 0.3] {
        m.cube(v(x, 2.5, 0.0), v(0.1, 0.2, 0.12), DARK);
    }
    m.cube(v(0.0, 2.56, 0.0), v(0.7, 0.08, 0.14), DARK);
    m
}

/// Two locks for eyes and a zip for a mouth.
fn face(m: &mut Shape, who: usize) {
    let lid = fade(COLORS[who], DARK, 0.34);
    for side in [-1.0f32, 1.0] {
        let at = v(side * 0.31, 1.82, 0.0);
        if who == 3 && side > 0.0 {
            // Somebody dropped it. Two plasters should do.
            for turn in [0.7f32, -0.7] {
                let mut strip = Shape::new();
                sheet(&mut strip, Vec3::ZERO, (0.62, 0.17), Corner::Round(0.08), 0xE8B98A);
                sheet(&mut strip, v(0.0, 0.0, 0.006), (0.19, 0.15), Corner::Round(0.01), 0xF6D9B4);
                m.add(&strip, Transform::from_translation(at + v(0.0, 0.0, if turn > 0.0 { 0.0 } else { 0.012 })).with_rotation(Quat::from_rotation_z(turn)));
            }
            continue;
        }
        disk(m, at, 0.29, DARK);
        disk(m, at + v(0.0, 0.0, 0.008), 0.245, WHITE);
        let look = [v(0.0, -0.06, 0.0), v(-side * 0.04, 0.05, 0.0), v(-side * 0.08, -0.04, 0.0), v(-0.07, 0.0, 0.0)][who];
        disk(m, at + look + v(0.0, 0.0, 0.016), 0.125, DARK);
        disk(m, at + look + v(-0.045, 0.05, 0.022), 0.04, WHITE);
        // The lid: bored, worried, or about to burst.
        let (inner, outer) = [(0.02, 0.02), (0.20, 0.06), (0.0, 0.17), (0.13, 0.10)][who];
        let line = |x: f32| {
            let t = (x / 0.29 * -side + 1.0) / 2.0;
            outer + (inner - outer) * t
        };
        let steps = 8;
        let edge = |i: usize| (i as f32 / steps as f32 * 2.0 - 1.0) * 0.285;
        for i in 0..steps {
            let (x0, x1) = (edge(i), edge(i + 1));
            let up = |x: f32| (0.29f32.powi(2) - x * x).max(0.0).sqrt();
            let p = |x: f32, y: f32| at + v(x, y.min(up(x)), 0.028);
            m.quad(p(x0, line(x0)), p(x1, line(x1)), at + v(x1, up(x1), 0.028), at + v(x0, up(x0), 0.028), lid);
        }
    }
    // A mouth of teeth that open and shut, if it could.
    let bend = [0.0, -0.10, -0.15, 0.13][who];
    let (count, wide) = (9, if who == 1 { 0.27 } else { 0.42 });
    let p = |i: usize, dy: f32, z: f32| {
        let t = i as f32 / count as f32 * 2.0 - 1.0;
        v(t * wide, 1.06 + bend * t * t - bend * 0.5 + dy, z)
    };
    for i in 0..count {
        m.quad(p(i, -0.095, 0.0), p(i + 1, -0.095, 0.0), p(i + 1, 0.095, 0.0), p(i, 0.095, 0.0), DARK);
        let (dy, a) = (if i % 2 == 0 { 0.03 } else { -0.03 }, p(i, 0.0, 0.01).lerp(p(i + 1, 0.0, 0.01), 0.18));
        let b = p(i, 0.0, 0.01).lerp(p(i + 1, 0.0, 0.01), 0.82);
        m.quad(a + v(0.0, dy - 0.035, 0.0), b + v(0.0, dy - 0.035, 0.0), b + v(0.0, dy + 0.035, 0.0), a + v(0.0, dy + 0.035, 0.0), WHITE);
    }
    // What sticks out of the one that is too full.
    if who == 2 {
        let mut sock = Shape::new();
        sheet(&mut sock, v(0.0, -0.17, 0.0), (0.17, 0.4), Corner::Round(0.05), WHITE);
        sheet(&mut sock, v(0.07, -0.36, 0.004), (0.3, 0.15), Corner::Round(0.07), WHITE);
        sheet(&mut sock, v(0.0, -0.09, 0.008), (0.17, 0.06), Corner::Cut(0.01), ORANGE);
        m.add(&sock, Transform::from_xyz(0.16, 0.99, 0.018).with_rotation(Quat::from_rotation_z(0.12)));
    }
    // The tag, with a line for every airport it has been to by mistake.
    let mut tag = Shape::new();
    sheet(&mut tag, Vec3::ZERO, (0.36, 0.2), Corner::Cut(0.05), if who == 3 { YELLOW } else { WHITE });
    for (y, wide) in [(0.045, 0.2), (-0.005, 0.24), (-0.055, 0.15)] {
        sheet(&mut tag, v(0.02, y, 0.006), (wide, 0.025), Corner::Cut(0.002), DARK);
    }
    m.add(&tag, Transform::from_xyz([-0.36, 0.34, -0.38, -0.34][who], 0.62, 0.0).with_rotation(Quat::from_rotation_z([0.25, -0.3, 0.2, -0.15][who])));
}

/// Where it has been, on one of its sides. Seen from there, +x is to the right.
fn stickers(m: &mut Shape, who: usize, side: f32) {
    let z = 0.0245;
    let mut round_one = |x: f32, y: f32, r: f32, back: Rgb, what: Icon, turn: f32| {
        let mut it = Shape::new();
        disk(&mut it, Vec3::ZERO, r, WHITE);
        disk(&mut it, v(0.0, 0.0, 0.006), r * 0.86, back);
        // Its layers lie closer than on a sign, or the case would be wider than the rules say.
        let mut flat = Shape::new();
        icon(&mut flat, what, Vec3::ZERO, r * 1.2, (WHITE, back));
        it.add(&flat, Transform::from_xyz(0.0, 0.0, 0.0105).with_scale(v(1.0, 1.0, 0.5)));
        m.add(&it, Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_z(turn)));
    };
    match (who, side > 0.0) {
        (0, false) => {
            round_one(-0.1, 1.9, 0.36, BLUE, Icon::Plane, 0.3);
            round_one(0.55, 0.85, 0.27, 0x4F8A48, Icon::Flag, -0.2);
        }
        (0, true) => round_one(0.2, 0.86, 0.36, ORANGE, Icon::Palm, 0.15),
        (1, false) => round_one(0.0, 1.88, 0.34, ORANGE, Icon::Sun, -0.2),
        (1, true) => {
            round_one(-0.1, 0.84, 0.34, BLUE, Icon::Wave, 0.2);
            round_one(0.18, 1.9, 0.28, DARK, Icon::Ball, 0.0);
        }
        (2, false) => round_one(-0.62, 0.84, 0.34, YELLOW, Icon::Cactus, 0.2),
        (2, true) => {
            round_one(0.6, 1.88, 0.34, MINT, Icon::Mountain, -0.25);
            round_one(-0.6, 0.8, 0.3, ORANGE, Icon::Moon, 0.2);
        }
        (_, left) => {
            round_one(if left { 0.1 } else { -0.1 }, 1.88, 0.36, ORANGE, Icon::Fish, 0.2);
            round_one(if left { -0.15 } else { 0.2 }, 0.82, 0.3, 0x4F8A48, Icon::Flag, -0.15);
        }
    }
}

/// How many kinds of loose bags there are.
pub const KINDS: usize = 6;

/// What else people check in. Stands on its foot, a little over a meter high.
pub fn bag(kind: usize) -> Shape {
    let mut m = Shape::new();
    match kind % KINDS {
        0 => {
            m.block((0.1, 1.05), (0.4, -0.25, 0.25), (0.37, -0.22, 0.22), ORANGE);
            m.cube(v(0.0, 0.58, 0.0), v(0.83, 0.12, 0.53), CREAM).cube(v(0.0, 0.05, 0.0), v(0.6, 0.1, 0.36), DARK);
            m.cube(v(-0.2, 1.2, 0.0), v(0.05, 0.3, 0.05), STEEL).cube(v(0.2, 1.2, 0.0), v(0.05, 0.3, 0.05), STEEL).cube(v(0.0, 1.36, 0.0), v(0.5, 0.07, 0.09), DARK);
        }
        // Somebody will want this one back.
        1 => {
            m.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.24, 0.0), (0.27, 0.12), (0.23, 0.2), (0.23, 0.95), (0.29, 1.05), (0.29, 1.15), (0.0, 1.1)], 12, |i| if matches!(i, 1 | 5) { DARK } else if i == 3 { BLUE } else { YELLOW });
            m.cube(v(0.0, 0.5, 0.25), v(0.3, 0.45, 0.14), CREAM);
            for (i, (x, z, high)) in [(-0.12, 0.05, 1.62), (0.1, 0.1, 1.72), (0.02, -0.12, 1.55)].into_iter().enumerate() {
                m.rod(v(x, 1.05, z), v(x * 1.4, high, z * 1.4), 0.025, 5, STEEL);
                m.cube(v(x * 1.4 + 0.07, high + 0.03, z * 1.4), v(0.26, 0.13, 0.12), if i == 1 { ORANGE } else { DARK });
            }
        }
        2 => {
            let profile = [(0.0, 0.0), (0.26, 0.0), (0.36, 0.08), (0.38, 0.6), (0.36, 1.12), (0.26, 1.2), (0.0, 1.2)];
            round(&mut m, v(0.0, 0.38, 0.6), &profile, 12, |i| if (2..4).contains(&i) { 0x2E8C86 } else { DARK });
            for z in [-0.25, 0.25] {
                m.cube(v(0.0, 0.46, z), v(0.79, 0.62, 0.1), CREAM);
            }
            m.rod(v(0.0, 0.76, -0.25), v(0.0, 0.95, 0.0), 0.04, 5, DARK).rod(v(0.0, 0.95, 0.0), v(0.0, 0.76, 0.25), 0.04, 5, DARK);
        }
        3 => {
            for (y, r, color) in [(0.0, 0.46, MINT), (0.55, 0.36, CREAM)] {
                m.lathe(v(0.0, y, 0.0), &[(0.0, 0.0), (r, 0.0), (r, 0.36), (r + 0.04, 0.36), (r + 0.04, 0.52), (0.0, 0.54)], 14, |i| if i < 2 { color } else { BLUE });
            }
        }
        // For somebody who has not looked at where he is going.
        4 => {
            let mut it = Shape::new();
            it.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.26, 0.1), (0.36, 0.5), (0.38, 0.62), (0.40, 1.05), (0.39, 1.17), (0.27, 1.65), (0.12, 1.92), (0.0, 2.0)], 14, |i| [MINT, MINT, CREAM, ORANGE, CREAM, MINT, MINT, MINT][i]);
            m.add(&it, Transform::from_scale(v(1.0, 1.0, 0.22)));
        }
        _ => {
            m.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.26, 0.0), (0.36, 0.42), (0.40, 0.42), (0.40, 0.54), (0.0, 0.5)], 12, |i| if i < 2 { ORANGE } else { CREAM });
            m.surface(Surface::Leaves);
            m.blob(v(0.0, 0.95, 0.0), v(0.26, 0.55, 0.26), 0.05, 4, 0x3F8A58).blob(v(0.33, 1.0, 0.0), v(0.13, 0.28, 0.13), 0.05, 5, 0x3F8A58).blob(v(-0.32, 0.85, 0.0), v(0.13, 0.22, 0.13), 0.05, 6, 0x3F8A58);
            m.lit().cube(v(0.0, 1.5, 0.0), v(0.2, 0.12, 0.2), YELLOW);
        }
    }
    m
}

/// Three or four of them on a trolley that one pushes, which is why it is still here. Its handle is at +z.
pub fn trolley(seed: usize) -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 0.32, -0.1), v(1.0, 0.08, 1.7), STEEL);
    for (x, z) in [(-0.4, -0.75), (0.4, -0.75), (-0.4, 0.6), (0.4, 0.6)] {
        m.wheel(v(x, 0.14, z), 0.14, 0.1, STEEL);
    }
    for x in [-0.45, 0.45] {
        m.rod(v(x, 0.3, 0.7), v(x, 1.25, 0.9), 0.04, 5, STEEL);
    }
    m.cube(v(0.0, 1.27, 0.92), v(1.05, 0.1, 0.12), YELLOW);
    if seed > 0 {
        for (i, (x, y, z)) in [(-0.05, 0.36, -0.55), (0.05, 0.36, 0.15), (0.0, 1.0, 0.1)].into_iter().enumerate().take(seed) {
            let turn = if i == 2 { PI / 2.0 + 0.2 } else { 0.1 * (i as f32) };
            m.add(&bag([0, 2, 3, 1, 5, 4][(seed * 2 + i) % 6]), Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(0.85)));
        }
    }
    m
}
