//! Parts of machines, gates and signs that more than one course is built with.

use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

use crate::{
    art::{Rgb, Shape},
    scene::{ACCENT, DARK},
};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Something flat with this outline, along x. Points are heights and depths, and both edges run the same way:
/// whoever stands on the right and looks along an edge has `high` on their left.
pub fn slab(m: &mut Shape, x: f32, half: f32, low: &[(f32, f32)], high: &[(f32, f32)], color: Rgb) {
    let p = |side: f32, (y, z): (f32, f32)| v(x + side * half, y, z);
    for i in 0..low.len() - 1 {
        let (a, b, c, d) = (low[i], low[i + 1], high[i + 1], high[i]);
        m.quad(p(1.0, a), p(1.0, b), p(1.0, c), p(1.0, d), color);
        m.quad(p(-1.0, b), p(-1.0, a), p(-1.0, d), p(-1.0, c), color);
        m.quad(p(1.0, d), p(1.0, c), p(-1.0, c), p(-1.0, d), color);
        m.quad(p(-1.0, a), p(-1.0, b), p(1.0, b), p(1.0, a), color);
    }
    let (a, b, n) = (low[0], high[0], low.len() - 1);
    m.quad(p(-1.0, a), p(1.0, a), p(1.0, b), p(-1.0, b), color);
    m.quad(p(1.0, low[n]), p(-1.0, low[n]), p(-1.0, high[n]), p(1.0, high[n]), color);
}

/// Round, with flat ends, along x.
pub fn pin(m: &mut Shape, at: Vec3, radius: f32, half: f32, sides: usize, color: Rgb) {
    let mut it = Shape::new();
    it.lathe(Vec3::ZERO, &[(0.0, -half), (radius, -half), (radius, half), (0.0, half)], sides, |_| color);
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)));
}

/// Slanted stripes on a dark board that looks towards +z before it is turned around y.
pub fn hazard(m: &mut Shape, at: Vec3, turn: f32, (wide, high): (f32, f32)) {
    let mut it = Shape::new();
    it.cube(Vec3::ZERO, v(wide, high, 0.05), DARK);
    let (w, h, z) = (wide / 2.0 - 0.03, high / 2.0 - 0.03, 0.045);
    let slant = high.min(wide * 0.4);
    let count = (wide / high.min(0.6) / 1.1).round().max(2.0);
    let step = (w * 2.0 - slant) / (count - 0.5);
    for i in 0..count as i32 {
        let x = -w + i as f32 * step;
        it.quad(v(x, -h, z), v(x + step / 2.0, -h, z), v(x + step / 2.0 + slant, h, z), v(x + slant, h, z), ACCENT);
    }
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)));
}

/// A beam of steel bars along x, `high` and `deep` from bar to bar. One sees the sky through it.
pub fn lattice(m: &mut Shape, x: (f32, f32), at: Vec2, (high, deep): (f32, f32), color: Rgb) {
    let (h, d) = (high / 2.0, deep / 2.0);
    let long = x.1 - x.0;
    let bar = (high * 0.16).max(0.09);
    for y in [-h, h] {
        for z in [-d, d] {
            m.cube(v((x.0 + x.1) / 2.0, at.x + y, at.y + z), v(long, bar, bar), color);
        }
    }
    let count = (long / high).round().max(1.0) as i32;
    let step = long / count as f32;
    for i in 0..count {
        let (a, b) = (x.0 + i as f32 * step, x.0 + (i + 1) as f32 * step);
        let up = if i % 2 == 0 { h } else { -h };
        for z in [-d, d] {
            m.rod(v(a, at.x - up, at.y + z), v(b, at.x + up, at.y + z), bar * 0.42, 4, color);
        }
        m.rod(v(b, at.x + up, at.y - d), v(b, at.x + up, at.y + d), bar * 0.42, 4, color);
    }
}

/// A block of concrete with stripes that a post stands on.
pub fn footing(m: &mut Shape, at: Vec3, half: f32, high: f32, color: Rgb) {
    m.block_at(at.x, (at.y, at.y + high), (half, at.z - half, at.z + half), (half * 0.82, at.z - half * 0.82, at.z + half * 0.82), color);
    let y = at.y + high;
    // Bolts, and the plate that they hold.
    m.cube(v(at.x, y + 0.03, at.z), v(half * 1.3, 0.06, half * 1.3), DARK);
    for dx in [-0.5, 0.5] {
        for dz in [-0.5, 0.5] {
            m.cube(v(at.x + dx * half, y + 0.10, at.z + dz * half), v(0.09, 0.08, 0.09), ACCENT);
        }
    }
}
