//! What carpenters and tinsmiths do for everything that stands on the lot: plates cut to an outline, boxes with round
//! corners, bent pipes and wheels.

use super::{casino::logos::{Maker, glows, lit}, *};
use crate::{lettering::finely, scene::CHROME, signs::Corner};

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

/// The same with a lamp in it, so that its front shines and its sides don't.
pub fn cabinet(m: &mut Shape, rings: &[Vec<Vec2>], z: (f32, f32), (face, side): (Rgb, Rgb)) {
    let mut k = Maker::new(0.01, false);
    k.solid(rings, z, glows(face, side, 0.0));
    m.add(&k.m, Transform::IDENTITY);
}

/// The outlines of letters, so large that the middle of all of their ink is at `at` and they are as wide and high as `size`.
fn traced(face: Face, text: &str, at: Vec3, (wide, high): (f32, f32)) -> Vec<Vec<Vec<Vec2>>> {
    let mut all: Vec<Vec<Vec<Vec2>>> = finely(face, text, 1.5).iter().map(|edges| {
        let mut letter: Vec<Vec<Vec2>> = Vec::new();
        for (i, &(a, b)) in edges.iter().enumerate() {
            if i == 0 || edges[i - 1].1.distance(a) > 1e-3 {
                letter.push(Vec::new());
            }
            letter.last_mut().expect("just begun").push(b);
        }
        letter.retain(|r| r.len() > 2);
        // Ink is on the right in most fonts, and on the left in some.
        let area = |r: &Vec<Vec2>| (0..r.len()).map(|i| r[i].perp_dot(r[(i + 1) % r.len()])).sum::<f32>();
        if letter.iter().map(area).sum::<f32>() < 0.0 {
            letter.iter_mut().for_each(|r| r.reverse());
        }
        letter
    }).collect();
    let (low, top) = all.iter().flatten().flatten().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    let scale = Vec2::new(wide, high) / (top - low);
    all.iter_mut().flatten().flatten().for_each(|p| *p = (*p - (low + top) / 2.0) * scale + at.truncate());
    all.retain(|letter| !letter.is_empty());
    all
}

/// Letters cut out of a sheet, that stand a hand before what they are screwed to and have a lamp of their own. Their front
/// is at `at`, and they are `deep` thick.
pub fn cut_out(m: &mut Shape, face: Face, text: &str, at: Vec3, size: (f32, f32), deep: f32, (front, side): (Rgb, Rgb)) {
    let mut k = Maker::new(size.1 * 0.018, false);
    for letter in traced(face, text, at, size) {
        k.solid(&letter, (at.z - deep, at.z), glows(front, side, 0.0));
    }
    m.add(&k.m, Transform::IDENTITY);
}

/// Letters that are painted on, exactly as wide and high as `size`.
pub fn painted(m: &mut Shape, face: Face, text: &str, at: Vec3, size: (f32, f32), color: Rgb) {
    let it = if m.number() == 0.0 { glows(color, color, 0.0) } else { lit(color, color, 0.0) };
    let mut k = Maker::new(size.1 * 0.018, false);
    for letter in traced(face, text, at, size) {
        k.solid(&letter, (at.z - 1.0, at.z), it);
    }
    k.m.take(|f| f.way().z < 0.9);
    m.add(&k.m, Transform::IDENTITY);
}

/// Straight walls over an outline on the ground without dents, given as x and z, counter-clockwise as seen from above.
pub fn prism(m: &mut Shape, plan: &[Vec2], (low, high): (f32, f32), (side, top, bottom): (Rgb, Rgb, Rgb)) {
    let n = plan.len();
    let p = |i: usize, y: f32| v(plan[i % n].x, y, plan[i % n].y);
    for i in 0..n {
        m.quad(p(i, low), p(i + 1, low), p(i + 1, high), p(i, high), side);
        if i > 0 && i + 1 < n {
            m.tri(p(0, high), p(i, high), p(i + 1, high), top).tri(p(0, low), p(i + 1, low), p(i, low), bottom);
        }
    }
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
