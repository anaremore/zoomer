//! What carpenters and tinsmiths do for everything that stands on the lot: plates cut to an outline, boxes with round
//! corners, bent pipes and wheels.

use super::{casino::logos::{Maker, lit}, *};
use crate::{scene::CHROME, signs::Corner};

pub const RUBBER: Rgb = 0x2A2440;

/// Turns what was built facing +z to face +x, seen from above to the right.
pub fn right() -> Quat {
    Quat::from_rotation_y(FRAC_PI_2)
}

/// A plate from `z.0` to `z.1`, cut to an outline that goes counter-clockwise, with holes that go the other way.
pub fn plate(m: &mut Shape, rings: &[Vec<Vec2>], z: (f32, f32), (face, side): (Rgb, Rgb), backs: bool) {
    let mut k = Maker::new(0.004, false);
    k.backs = backs;
    k.solid(rings, z, lit(face, side, 0.0));
    m.add(&k.m, Transform::IDENTITY);
}

/// A part of a circle, from one angle to another.
pub fn arc(c: (f32, f32), r: f32, from: f32, to: f32, steps: usize) -> impl Iterator<Item = Vec2> {
    (0..=steps).map(move |i| Vec2::from(c) + Vec2::from_angle(mix(from, to, i as f32 / steps as f32)) * r)
}

pub fn dots(all: &[(f32, f32)]) -> Vec<Vec2> {
    all.iter().map(|d| Vec2::from(*d)).collect()
}

/// A slab lying flat, as large as `size` along x and z, with its corners as given and its upper edge slanted by `slant`.
pub fn slab(m: &mut Shape, at: Vec3, size: (f32, f32), high: f32, corner: Corner, slant: f32, (side, top): (Rgb, Rgb)) {
    let up = |p: Vec2, y: f32| at + v(p.x, y, -p.y);
    let (outer, inner) = (corner.outline(size), corner.inside(slant).outline((size.0 - slant * 2.0, size.1 - slant * 2.0)));
    let n = outer.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let edge = high - slant;
        m.quad(up(outer[i], 0.0), up(outer[j], 0.0), up(outer[j], edge), up(outer[i], edge), side);
        if slant > 0.0 {
            m.quad(up(outer[i], edge), up(outer[j], edge), up(inner[j], high), up(inner[i], high), top);
        }
        m.tri(at + Vec3::Y * high, up(inner[i], high), up(inner[j], high), top);
    }
}

/// The underside of such a slab.
pub fn under(m: &mut Shape, at: Vec3, size: (f32, f32), corner: Corner, color: Rgb) {
    let p: Vec<Vec3> = corner.outline(size).iter().map(|p| at + v(p.x, 0.0, -p.y)).collect();
    for i in 0..p.len() {
        m.tri(at, p[(i + 1) % p.len()], p[i], color);
    }
}

/// A pipe or a hose through all of these.
pub fn pipe(m: &mut Shape, all: &[Vec3], r: f32, sides: usize, color: Rgb) {
    let last = all.len() - 1;
    let mut side = Vec3::ZERO;
    let rows: Vec<Vec<Vec3>> = (0..=last).map(|i| {
        let way = (all[(i + 1).min(last)] - all[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        // It goes on from where it was, so that nothing is wrung.
        side = (side - way * side.dot(way)).normalize_or(way.any_orthonormal_vector());
        let up = way.cross(side);
        (0..=sides).map(|k| (k % sides) as f32 / sides as f32 * TAU).map(|a| all[i] + (side * a.cos() + up * a.sin()) * r).collect()
    }).collect();
    m.skin(&rows, |_, _| Some(color));
    for (row, at, flip) in [(&rows[0], all[0], true), (&rows[last], all[last], false)] {
        for k in 0..sides {
            if flip { m.tri(at, row[k + 1], row[k], color) } else { m.tri(at, row[k], row[k + 1], color) };
        }
    }
}

/// The same, with round corners where it bends.
pub fn bow(all: &[Vec3], r: f32) -> Vec<Vec3> {
    let mut out = vec![all[0]];
    for w in all.windows(3) {
        let (a, b) = (w[1] + (w[0] - w[1]).clamp_length_max(r), w[1] + (w[2] - w[1]).clamp_length_max(r));
        out.extend([0.0, 0.33, 0.67, 1.0].map(|t: f32| a.lerp(w[1], t).lerp(w[1].lerp(b, t), t)));
    }
    out.push(all[all.len() - 1]);
    out
}

/// Turned on a lathe, with its axis along +z instead of up.
pub fn turned(m: &mut Shape, at: Vec3, profile: &[(f32, f32)], sides: usize, color: impl Fn(usize) -> Rgb) {
    let mut it = Shape::new();
    it.numbered(m.number()).lathe(Vec3::ZERO, profile, sides, color);
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
}

/// A wheel of a van, with its good side to +z.
pub fn wheel(m: &mut Shape, at: Vec3, r: f32, wide: f32) {
    let w = wide / 2.0;
    turned(m, at, &[(r - 0.05, -w), (r, -w + 0.04), (r, w - 0.04), (r - 0.05, w)], 18, |_| RUBBER);
    turned(m, at, &[(r - 0.05, w), (r * 0.66, w + 0.005)], 18, |_| 0x3A3352);
    turned(m, at, &[(r * 0.66, w + 0.005), (r * 0.58, w + 0.01), (r * 0.52, w - 0.06), (r * 0.27, w - 0.035), (r * 0.23, w + 0.03), (0.0, w + 0.035)], 14, |i| [CHROME, 0x6E6A86, 0xB7A8B0, CHROME, CHROME][i]);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU + 0.3;
        turned(m, at + v(a.cos(), a.sin(), 0.0) * r * 0.40 + Vec3::Z * (w - 0.05), &[(0.022, 0.0), (0.022, 0.025), (0.0, 0.03)], 6, |_| 0x57536E);
    }
}

/// A pizza lying down.
pub fn pizza(m: &mut Shape, at: Vec3, r: f32) {
    m.lathe(at, &[(r * 0.94, 0.0), (r, 0.03), (r * 0.93, 0.055), (r * 0.84, 0.04), (0.0, 0.04)], 14, |i| if i < 3 { 0xB8743C } else { 0xF2B84E });
    for k in 0..5 {
        let a = k as f32 * 2.4;
        m.lathe(at + v(a.cos() * r * 0.5, 0.04, a.sin() * r * 0.5), &[(r * 0.17, 0.0), (r * 0.15, 0.02), (0.0, 0.022)], 7, |_| 0xB85038);
    }
}
