//! People made with more care: King Doug, so far. See `Kit::fine`.
//!
//! What is worn and where it is stays as in `parts`. The difference is in how it is made:
//! - few, large and calm shapes: better made is not more detailed
//! - round things are smooth sheets, so that light and shade meet in one clean line instead of on every edge
//! - what is on a face follows its `Face`, instead of being a box in front of it
//! - a limb begins with a dome at its joint, so that it bends without a ball that shows
//!
//! Hats and glasses are still made for the old head. `fit` puts them on this one.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::{
    parts::{Cover, Kit, Ring, WHITE, dim, girth, mix, v},
    rig::{ARMS, Frame, Joint, LEGS},
};
use crate::art::{Rgb, Shape};

const INK: Rgb = 0x241D3A;

// ------------------------------------------------------------------- Tools

/// A smooth skin over rings from the bottom up, closed at both ends. The color is picked by row and side, as in `parts::loft`.
pub fn sleek(m: &mut Shape, rings: &[Ring], sides: usize, color: impl Fn(usize, usize) -> Rgb) {
    let row = |&(y, rx, rz, z): &Ring| -> Vec<Vec3> {
        (0..=sides).map(|i| {
            let (s, c) = ((i % sides) as f32 / sides as f32 * TAU).sin_cos();
            v(c * rx, y, z - s * rz)
        }).collect()
    };
    let (first, last) = (rings[0], rings[rings.len() - 1]);
    // The ends are flat, with an edge.
    for (ring, up) in [(first, false), (last, true)] {
        let p = row(&ring);
        for i in 0..sides {
            let middle = v(0.0, ring.0, ring.3);
            if up { m.tri(p[i], p[i + 1], middle, color(rings.len() - 2, i)) } else { m.tri(p[i + 1], p[i], middle, color(0, i)) };
        }
    }
    let rows: Vec<_> = rings.iter().map(row).collect();
    m.skin(&rows, |i, k| Some(color(i, k)));
}

/// Something long and soft along a path, such as a finger or a lock of hair: how wide and how thick it is at each point.
/// `front` is where its flat side looks. Both ends are round.
pub fn tress(m: &mut Shape, path: &[(Vec3, f32, f32)], front: Vec3, sides: usize, color: Rgb) {
    tress_by(m, path, front, sides, |_| color);
}

fn tress_by(m: &mut Shape, path: &[(Vec3, f32, f32)], front: Vec3, sides: usize, color: impl Fn(usize) -> Rgb) {
    let n = path.len();
    let mut rows = vec![vec![path[0].0; sides + 1]];
    for i in 0..n {
        let along = (path[(i + 1).min(n - 1)].0 - path[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
        let out = front.reject_from(along).normalize_or(along.any_orthonormal_vector());
        let side = along.cross(out);
        let (at, wide, thick) = path[i];
        rows.push((0..=sides).map(|k| {
            let (s, c) = ((k % sides) as f32 / sides as f32 * TAU).sin_cos();
            at + out * c * thick + side * s * wide
        }).collect());
    }
    rows.push(vec![path[n - 1].0; sides + 1]);
    m.skin(&rows, |i, _| Some(color(i)));
}

/// A limb that hangs from its joint: a dome of this radius and height on top, and then a radius for each height.
pub fn limb(m: &mut Shape, (dome, high): (f32, f32), below: &[(f32, f32)], sides: usize, color: impl Fn(usize, usize) -> Rgb) {
    let mut rings: Vec<Ring> = below.iter().map(|&(y, r)| (y, r, r, 0.0)).collect();
    rings.extend([(0.0, 1.0), (0.62, 0.785), (0.95, 0.31)].map(|(up, r)| (high * up, dome * r, dome * r, 0.0)));
    sleek(m, &rings, sides, color);
}

// -------------------------------------------------------------------- Head

/// The head without hair: chin, jaw, cheeks, temples and crown.
const SKULL: [Ring; 9] = [
    (0.034, 0.044, 0.046, -0.044),
    (0.058, 0.080, 0.084, -0.028),
    (0.100, 0.110, 0.118, -0.012),
    (0.150, 0.126, 0.134, -0.002),
    (0.215, 0.127, 0.136, 0.0),
    (0.275, 0.127, 0.141, 0.0),
    (0.325, 0.109, 0.122, 0.0),
    (0.357, 0.072, 0.082, 0.0),
    (0.374, 0.026, 0.030, 0.0),
];

/// The head of one person: the same skull with more or less on it.
struct Face([Ring; 9]);

impl Face {
    fn of(kit: &Kit) -> Self {
        // Whoever has a belly has cheeks and a double chin, too.
        let round = kit.belly() / 0.075;
        let more = [(0.034, 0.028), (0.036, 0.024), (0.030, 0.014), (0.024, 0.008), (0.015, 0.004), (0.007, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)];
        let mut rings = SKULL;
        for (ring, (x, z)) in rings.iter_mut().zip(more) {
            (ring.1, ring.2) = (ring.1 + x * round, ring.2 + z * round);
        }
        Self(rings)
    }

    /// Puts what was made for the old head on this one, after the first `from` corners. In front, where glasses are, it
    /// stays as it was drawn.
    fn fit(&self, m: &mut Shape, from: usize) {
        let old = Face(SKULL);
        m.shift(from, |p| {
            let (was, is) = (old.ring(p.y), self.ring(p.y));
            let behind = ((p.z + 0.145) / 0.05).clamp(0.0, 1.0);
            v(p.x * 1.0.lerp(is.0 / was.0, behind), p.y, p.z * 1.0.lerp(is.1 / was.1, behind))
        });
    }

    /// Half the width, half the depth and the middle at this height.
    fn ring(&self, y: f32) -> (f32, f32, f32) {
        let i = self.0.windows(2).position(|p| y <= p[1].0).unwrap_or(self.0.len() - 2);
        let (a, b) = (self.0[i], self.0[i + 1]);
        let t = ((y - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        (a.1.lerp(b.1, t), a.2.lerp(b.2, t), a.3.lerp(b.3, t))
    }

    /// Where the skin is at this height, this far from the middle, and which way it looks there.
    fn at(&self, x: f32, y: f32) -> (Vec3, Vec3) {
        let (rx, rz, z) = self.ring(y);
        let deep = (1.0 - (x / rx).powi(2)).max(0.0).sqrt();
        (v(x, y, z - rz * deep), v(x / rx * rz, 0.0, -deep * rx).normalize_or(Vec3::NEG_Z))
    }

    /// A patch that lies on it, `out` above the skin: for each step from right to left how far that is from the middle, and
    /// its lower and upper end.
    fn patch(&self, m: &mut Shape, steps: &[(f32, f32, f32)], out: f32, color: Rgb) {
        let row = |high: bool| steps.iter().map(|&(x, low, top)| {
            let (at, way) = self.at(x, if high { top } else { low });
            at + way * out
        }).collect();
        m.skin(&[row(false), row(true)], |_, _| Some(color));
    }
}

/// A warmer tone of the same skin, for noses, ears and lips.
fn flushed(skin: Rgb) -> Rgb {
    mix(skin, 0xC4553F, 0.22)
}

/// What `Face::fit` does, for whatever is on the head after the first `from` corners.
pub fn fit(kit: &mut Kit, from: usize) {
    let face = Face::of(kit);
    face.fit(kit.head(), from);
}

/// Everybody's head: a face with ears, a nose, eyes and a mouth, unless that comes with a beard.
pub fn head(kit: &mut Kit, bearded: bool) {
    let (skin, face, neck) = (kit.skin, Face::of(kit), neck(kit));
    let m = kit.head();
    sleek(m, &[(-0.05, neck * 1.04, neck, 0.004), (0.0, neck, neck * 0.96, 0.002), (0.09, neck, neck * 0.96, 0.0)], 12, |_, _| skin);
    sleek(m, &face.0, 18, |_, _| skin);
    // From the tip up to the root.
    let nose = [(0.158, 0.014, 0.018, -0.145), (0.166, 0.023, 0.028, -0.150), (0.182, 0.023, 0.030, -0.150), (0.210, 0.014, 0.020, -0.142), (0.244, 0.010, 0.012, -0.133)];
    sleek(m, &nose, 10, |_, _| dim(skin, 0.95));
    for side in [-1.0, 1.0] {
        ear(m, &face, side, skin);
        eye(m, &face, side);
    }
    if !bearded {
        face.patch(m, &mouth(0.031, 0.122, 0.0065), 0.0045, 0x5A2C38);
    }
}

/// A straight mouth, as nobody here knows what to think of all this.
fn mouth(wide: f32, y: f32, high: f32) -> [(f32, f32, f32); 6] {
    [1.0, 0.92, 0.35, -0.35, -0.92, -1.0].map(|t: f32| {
        let high = if t.abs() == 1.0 { high * 0.55 } else { high };
        (t * wide, y - high, y + high)
    })
}

/// White with a dark middle, both of them upright and round at the corners.
fn eye(m: &mut Shape, face: &Face, side: f32) {
    const SIDES: usize = 16;
    for (x, wide, high, out, color) in [(0.050, 0.0205, 0.0215, 0.0040, WHITE), (0.0475, 0.0115, 0.0165, 0.0065, INK)] {
        let on = |x: f32, y: f32| {
            let (at, way) = face.at(x, y);
            at + way * out
        };
        let edge = |i: usize| {
            let (s, c) = (i as f32 / SIDES as f32 * TAU).sin_cos();
            // Between a box and a circle.
            on(side * x + c.signum() * c.abs().sqrt() * wide, 0.223 + s.signum() * s.abs().sqrt() * high)
        };
        for i in 0..SIDES {
            m.tri(on(side * x, 0.223), edge(i + 1), edge(i), color);
        }
    }
}

/// A mark on the skin, this large.
pub fn mark(kit: &mut Kit, (x, y): (f32, f32), size: (f32, f32), color: Rgb) {
    let face = Face::of(kit);
    let steps: Vec<_> = (0..=4).map(|i| 1.0 - i as f32 / 2.0).map(|t: f32| {
        let high = size.1 / 2.0 * if t.abs() == 1.0 { 0.5 } else { 1.0 };
        (x + t * size.0 / 2.0, y - high, y + high)
    }).collect();
    face.patch(kit.head(), &steps, 0.0030, color);
}

/// Something of hair on the face, the same on both sides: points with how wide it is there, and how far all of it stands out.
pub fn tuft(kit: &mut Kit, path: &[(f32, f32, f32)], out: f32, color: Rgb) {
    let face = Face::of(kit);
    for side in [-1.0, 1.0] {
        let path: Vec<_> = path.iter().map(|&(x, y, wide)| {
            let (at, way) = face.at(side * x, y);
            (at + way * out, wide, wide * 0.85)
        }).collect();
        tress(kit.head(), &path, Vec3::NEG_Z, 7, color);
    }
}

/// Half the width of a neck. Short and stout people have more of one.
pub fn neck(kit: &Kit) -> f32 {
    0.062 + kit.belly() * 0.30
}

/// A bowl with a rim, turned a little to the front.
fn ear(m: &mut Shape, face: &Face, side: f32, skin: Rgb) {
    const SIDES: usize = 9;
    let turn = Quat::from_rotation_y(side * 0.38);
    let row = |out: f32, share: f32| -> Vec<Vec3> {
        (0..=SIDES).map(|i| {
            let (s, c) = ((i % SIDES) as f32 / SIDES as f32 * TAU).sin_cos();
            // Wider at the top than at the lobe.
            let wide = 0.025 + 0.006 * s;
            v(side * (face.ring(0.203).0 - 0.006), 0.203, 0.006) + turn * v(side * out, s * 0.037 * share, -side * c * wide * share)
        }).collect()
    };
    // Outward is up for this one, on both sides of the head.
    let rows = [row(0.0, 0.80), row(0.020, 1.0), row(0.028, 0.86), row(0.018, 0.58), row(0.015, 0.0)];
    let inside = dim(flushed(skin), 0.78);
    m.skin(&rows, |i, _| Some(if i < 2 { flushed(skin) } else { inside }));
}

/// Straight brows.
pub fn brows(kit: &mut Kit, color: Rgb) {
    tuft(kit, &[(0.028, 0.264, 0.0070), (0.040, 0.265, 0.0080), (0.060, 0.265, 0.0080), (0.072, 0.264, 0.0070)], 0.004, color);
}

/// One soft mass from ear to ear, with a moustache and a closed mouth on it.
pub fn beard(kit: &mut Kit, color: Rgb) {
    const STEPS: usize = 16;
    let face = Face::of(kit);
    // How far it stands out, and how high each row is: at the chin, below the cheeks and before the ears.
    let shape = [
        ([0.030, 0.040, 0.085], -0.020),
        ([0.002, 0.014, 0.066], 0.005),
        ([0.018, 0.034, 0.090], 0.019),
        ([0.066, 0.082, 0.145], 0.023),
        ([0.136, 0.138, 0.235], 0.014),
        ([0.154, 0.156, 0.262], -0.002),
    ];
    let rows: Vec<Vec<Vec3>> = shape.iter().map(|&(high, out)| {
        (0..=STEPS).map(|i| {
            let a = -0.30 + (PI + 0.60) * i as f32 / STEPS as f32;
            // 0 at the chin and 1 before the ears.
            let far = ((a - FRAC_PI_2).abs() / FRAC_PI_2).min(1.0);
            let y = if far < 0.5 { high[0].lerp(high[1], (far * 2.0).powi(2)) } else { high[1].lerp(high[2], far * 2.0 - 1.0) };
            // It hangs down from the jaw and doesn't follow the neck.
            let (rx, rz, z) = face.ring(y.max(0.070));
            v(a.cos() * (rx + out), y, z - a.sin() * (rz + out))
        }).collect()
    }).collect();
    let m = kit.head();
    m.skin(&rows, |i, _| Some(if i == 0 { dim(color, 0.75) } else { color }));
    face.patch(m, &mouth(0.026, 0.120, 0.0055), 0.0240, 0x4A2430);
    tuft(kit, &[(0.0, 0.157, 0.014), (0.026, 0.157, 0.0145), (0.050, 0.154, 0.013), (0.068, 0.148, 0.009)], 0.014, dim(color, 0.92));
}

/// Hair on top of the head. There is none under a hat, only what `back` leaves at the edge.
pub fn cap(kit: &mut Kit, color: Rgb) {
    if !kit.tucked {
        sleek(kit.head(), &[(0.283, 0.132, 0.145, 0.001), (0.305, 0.132, 0.144, 0.001), (0.345, 0.119, 0.131, 0.003), (0.378, 0.077, 0.085, 0.003), (0.392, 0.026, 0.030, 0.003)], 14, |_, _| color);
    }
}

/// Hair around the back and sides, down to this height. It is as thick everywhere.
pub fn back(kit: &mut Kit, low: f32, color: Rgb) {
    let face = Face::of(kit);
    let on = |y: f32, thick: f32, ahead: f32| {
        let (rx, rz, z) = face.ring(y);
        (y, rx + thick, rz + thick, z, 0.0, ahead)
    };
    if kit.low {
        // The hat has the rest.
        let rows = [on(low + 0.012, -0.012, 0.0), on(low, 0.004, 0.0), on(low + 0.045, 0.010, 0.05), on(0.205, 0.008, 0.10), on(0.212, -0.010, 0.10)];
        return around(kit.head(), &rows, 14, false, color);
    }
    let rows = [on(low + 0.012, -0.012, 0.0), on(low, 0.004, 0.0), on(low + 0.045, 0.013, 0.05), on(0.235, 0.014, 0.12), on(0.268, 0.009, 0.42), on(0.294, 0.006, 0.55), on(0.302, -0.010, 0.55)];
    around(kit.head(), &rows, 14, false, color);
}

/// Short in front, and down to the shoulders in the back, where the locks turn outward.
pub fn mullet(kit: &mut Kit, color: Rgb) {
    cap(kit, color);
    let rows = [
        (-0.035, 0.100, 0.010, 0.040, 0.0, 0.0),
        (-0.058, 0.144, 0.122, 0.040, 1.0, 0.0),
        (-0.010, 0.128, 0.110, 0.038, 0.9, 0.0),
        (0.055, 0.152, 0.128, 0.036, 0.8, 0.0),
        (0.125, 0.160, 0.134, 0.030, 0.6, 0.0),
        (0.200, 0.154, 0.128, 0.024, 0.3, 0.02),
        (0.255, 0.145, 0.127, 0.018, 0.1, 0.34),
        (0.292, 0.138, 0.130, 0.014, 0.0, 0.62),
        (0.302, 0.118, 0.112, 0.010, 0.0, 0.62),
    ];
    around(kit.head(), &rows, 16, true, color);
}

/// A sheet of hair around the back of a head, from the bottom up: height, half width, half depth, middle, how deep the
/// furrows between the locks are, and how far it comes forward over the ears. What lies on the `neck` goes through to the other side there.
fn around(m: &mut Shape, rows: &[(f32, f32, f32, f32, f32, f32)], steps: usize, neck: bool, color: Rgb) {
    let rows: Vec<Vec<Vec3>> = rows.iter().map(|&(y, rx, rz, z, furrows, ahead)| {
        (0..=steps).map(|i| {
            let a = PI - ahead + (PI + ahead * 2.0) * i as f32 / steps as f32;
            let furrow = if i % 2 == 0 { 0.0 } else { furrows };
            let k = 1.0 - furrow * 0.060;
            v(a.cos() * rx * k, y + if y < 0.0 { furrow * 0.020 } else { 0.0 }, z - a.sin() * rz * k)
        }).collect()
    }).collect();
    m.skin(&rows, |i, _| Some(if i == 0 { dim(color, 0.75) } else { color }));
    for pair in rows.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if neck && b[0].y < 0.15 {
            m.quad(a[steps], a[0], b[0], b[steps], color);
        } else {
            let inward = |p: Vec3| p * v(0.6, 1.0, 0.6);
            m.quad(inward(a[0]), a[0], b[0], inward(b[0]), color);
            m.quad(a[steps], inward(a[steps]), inward(b[steps]), b[steps], color);
        }
    }
}

/// One band of metal with seven points, open at the top. It sits on the hair, a little to one side.
pub fn crown(kit: &mut Kit, gold: Rgb, jewel: Rgb) {
    const POINTS: usize = 7;
    let mut m = Shape::new();
    // Four steps from one point to the next, and one of the points is in the middle of the front.
    const STEPS: usize = POINTS * 4;
    let at = |i: usize, wide: (f32, f32), y: f32| {
        let a = FRAC_PI_2 + i as f32 / STEPS as f32 * TAU;
        v(a.cos() * wide.0, y, -a.sin() * wide.1)
    };
    let level = |wide: (f32, f32), y: f32| -> Vec<Vec3> { (0..=STEPS).map(|i| at(i % STEPS, wide, y)).collect() };
    // Points lean out, and the way down between them is a curve.
    let points = |thick: f32| -> Vec<Vec3> {
        (0..=STEPS).map(|i| {
            let (y, out) = [(0.452, 0.160), (0.384, 0.153), (0.364, 0.151), (0.384, 0.153)][i % 4];
            at(i % STEPS, (out - thick, out + 0.012 - thick), y)
        }).collect()
    };
    // A thick edge at the bottom, then the band, then the points.
    m.skin(&[level((0.134, 0.146), 0.300), level((0.151, 0.163), 0.299), level((0.153, 0.165), 0.311), level((0.147, 0.159), 0.321)], |_, _| Some(gold));
    let (out, back) = (points(0.0), points(0.008));
    m.skin(&[level((0.146, 0.158), 0.317), out.clone()], |_, _| Some(gold));
    // The inside, and the edge between the two.
    let mut low = level((0.137, 0.149), 0.322);
    let mut inner = back.clone();
    low.reverse();
    inner.reverse();
    m.skin(&[low, inner], |_, _| Some(dim(gold, 0.72)));
    for i in 0..STEPS {
        m.quad(out[i], out[i + 1], back[i + 1], back[i], mix(gold, WHITE, 0.35));
    }
    for i in 0..POINTS {
        let tip = at(i * 4, (0.156, 0.168), 0.453);
        m.lathe(tip - Vec3::Y * 0.004, &[(0.0, -0.013), (0.0135, -0.004), (0.0135, 0.008), (0.0, 0.017)], 6, |_| WHITE);
        // One large stone in front, and small ones around.
        let big = if i == 0 { 1.0 } else { 0.58 };
        let from = at(i * 4, (0.1475, 0.1595), 0.345);
        let way = v(from.x, 0.0, from.z).normalize_or(Vec3::NEG_Z);
        let turn = Quat::from_rotation_arc(Vec3::Y, way);
        let mut stone = Shape::new();
        // Cut, and so with edges.
        let cut = |k: usize, r: f32, up: f32| {
            let a = (k as f32 + 0.5) / 6.0 * TAU;
            v(a.cos() * r, up, -a.sin() * r)
        };
        for k in 0..6 {
            stone.quad(cut(k, 0.023, 0.0), cut(k + 1, 0.023, 0.0), cut(k + 1, 0.014, 0.013), cut(k, 0.014, 0.013), jewel);
            stone.tri(cut(k, 0.014, 0.013), cut(k + 1, 0.014, 0.013), v(0.0, 0.013, 0.0), mix(jewel, WHITE, 0.30));
        }
        m.add(&stone, Transform::from_translation(from).with_rotation(turn).with_scale(Vec3::splat(big)));
    }
    let tilt = Quat::from_rotation_z(-0.075) * Quat::from_rotation_x(0.03);
    let pivot = v(0.0, 0.31, 0.0);
    kit.head().add(&m, Transform::from_translation(pivot - tilt * pivot).with_rotation(tilt));
}

// ------------------------------------------------------------------- Limbs

/// Everybody's arms, legs and hands. A hand in a glove is only that.
pub fn limbs(kit: &mut Kit) {
    let (skin, f) = (kit.skin, kit.frame);
    for (arm, forearm, ..) in ARMS {
        let r = f.arm_radius;
        limb(kit.limb(arm), (r, r * 0.25), &[(0.004 - f.arm, r * 0.84), (-f.arm * 0.5, r * 0.98)], 9, |_, _| skin);
        limb(kit.limb(forearm), (r * 0.88, r * 0.88), &[(-f.forearm - 0.012, r * 0.62), (-f.forearm * 0.72, r * 0.72), (-f.forearm * 0.30, r * 0.97)], 9, |_, _| skin);
    }
    hands(kit);
    for (thigh, shin, ..) in LEGS {
        let (r, long) = (f.leg_radius, f.shin);
        limb(kit.limb(thigh), (r * 0.9, r * 0.9), &[(0.004 - f.thigh, r * 0.82), (-f.thigh * 0.4, r * 0.96)], 9, |_, _| skin);
        // The calf is behind the bone.
        let calf = [(0.004 - long, 0.50, 0.0), (-long * 0.80, 0.54, 0.0), (-long * 0.42, 0.86, 0.013), (-long * 0.16, 0.82, 0.006), (0.0, 0.83, 0.0)];
        let mut rings: Vec<Ring> = calf.iter().map(|&(y, k, z)| (y, r * k, r * k, z)).collect();
        rings.extend([(r * 0.52, r * 0.65, r * 0.65, 0.0), (r * 0.79, r * 0.26, r * 0.26, 0.0)]);
        sleek(kit.limb(shin), &rings, 10, |_, _| skin);
    }
}

/// What a hand does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    Open,
    /// Around the rim of a wheel or a handlebar.
    Shut,
    Fist,
    Thumb,
    Finger,
}

impl Shows {
    pub const ALL: [Shows; 5] = [Shows::Open, Shows::Shut, Shows::Fist, Shows::Thumb, Shows::Finger];
}

/// The bare ones.
pub fn hands(kit: &mut Kit) {
    let (skin, size, shows, snug) = (kit.skin, palm(&kit.frame), kit.shows, kit.snug);
    for (.., joint, side) in ARMS {
        if !(kit.gloved == Cover::All || kit.gloved == Cover::Left && side < 0.0) {
            hand(kit.limb(joint), side, size, (shows, snug), [skin; 2]);
        }
    }
}

/// A glove and its cuff. The tips of the fingers may have another color.
pub fn glove(kit: &mut Kit, side: f32, color: Rgb, tips: Rgb) {
    let snug = kit.snug;
    let (r, size, shows) = (kit.frame.arm_radius, palm(&kit.frame) * if kit.shows == Shows::Open { 1.08 } else { 1.0 }, kit.shows);
    let (.., joint, _) = ARMS[usize::from(side > 0.0)];
    let m = kit.limb(joint);
    hand(m, side, size, (shows, snug), [color, tips]);
    sleek(m, &[(-0.016, r * 0.70, r * 0.76, 0.0), (0.004, r * 0.80, r * 0.80, 0.0), (0.030, r * 0.86, r * 0.86, 0.0)], 10, |_, _| color);
}

/// Palm in and thumb forward. Those of an open hand are bent a little, as they are when nobody thinks of them. Shut ones go
/// around a bar that runs through the hand from the thumb to the last finger, see `BAR`, and those of a fist around nothing.
fn hand(m: &mut Shape, side: f32, size: f32, (shows, snug): (Shows, f32), [color, tips]: [Rgb; 2]) {
    let shut = shows != Shows::Open;
    let tight = if shows == Shows::Shut { snug } else { 0.66 };
    let mut it = Shape::new();
    // Inward from the back of the hand.
    let p = |inward: f32, y: f32, z: f32| v(-side * inward, y, z);
    // Around the bar: 0 is on the side of the palm that looks inward, and a quarter further it is on that of the wrist.
    let around = |turn: f32, far: f32, z: f32| {
        let (s, c) = turn.to_radians().sin_cos();
        p(BAR.0 + c * far * tight, BAR.1 + s * far * tight, z)
    };
    let palm = if shut {
        [(p(0.0, 0.010, 0.0), 0.030, 0.029), (p(-0.003, -0.022, 0.0), 0.038, 0.024), (p(-0.007, -0.056, 0.0), 0.043, 0.019), (p(-0.002, -0.084, 0.0), 0.042, 0.014)]
    } else {
        [(p(0.0, 0.010, 0.0), 0.030, 0.029), (p(0.0, -0.022, 0.0), 0.037, 0.025), (p(0.001, -0.058, 0.001), 0.043, 0.022), (p(0.004, -0.076, 0.001), 0.038, 0.016)]
    };
    tress(&mut it, &palm, Vec3::X, 8, color);
    for (z, long) in [(-0.0315, 0.94), (-0.0105, 1.08), (0.0110, 1.0), (0.0310, 0.80)] {
        let fat = if z > 0.03 { 0.0102 } else { 0.0118 };
        let points = shows == Shows::Finger && z < -0.03;
        let path: Vec<Vec3> = if points {
            vec![p(0.002, -0.066, z), p(0.004, -0.100, z), p(0.004, -0.130, z), p(0.003, -0.152, z)]
        } else if shut {
            [208.0, 250.0, 295.0, 340.0, 385.0].map(|turn| around(turn, 0.0335, z)).to_vec()
        } else {
            vec![p(0.002, -0.066, z), p(0.004, -0.066 - 0.027 * long, z * 1.04), p(0.022, -0.066 - 0.047 * long, z * 1.02), p(0.043, -0.066 - 0.040 * long, z)]
        };
        let ends = path.len() - 1;
        let path: Vec<_> = path.into_iter().enumerate().map(|(i, at)| (at, fat, if i == ends { fat * 0.8 } else { fat })).collect();
        tress_by(&mut it, &path, Vec3::X, 5, |row| if row > path.len() / 2 + 1 { tips } else { color });
    }
    // On the other side of the bar, over the first finger.
    let thumb = if shows == Shows::Thumb {
        vec![(p(0.002, -0.020, -0.024), 0.017, 0.017), (p(0.010, -0.034, -0.052), 0.0145, 0.0145), (p(0.010, -0.032, -0.078), 0.0145, 0.0145), (p(0.006, -0.026, -0.098), 0.0115, 0.0115)]
    } else if shut {
        vec![(p(0.000, -0.018, -0.026), 0.015, 0.015), (around(118.0, 0.036, -0.044), 0.0135, 0.0135), (around(65.0, 0.037, -0.047), 0.0125, 0.0125), (around(15.0, 0.040, -0.043), 0.0105, 0.0105)]
    } else {
        vec![(p(0.004, -0.016, -0.026), 0.015, 0.015), (p(0.014, -0.042, -0.047), 0.0135, 0.0135), (p(0.028, -0.066, -0.047), 0.0105, 0.0105)]
    };
    tress(&mut it, &thumb, Vec3::X, 6, color);
    m.add(&it, Transform::from_scale(Vec3::splat(size)));
}

/// Where the middle of what a hand is shut around is: this far inward from the back of the hand, and up from the wrist.
const BAR: (f32, f32) = (0.031, -0.066);

/// The same for this person and their left (-1) or right (1) hand, from the wrist.
pub fn bar(frame: &Frame, side: f32) -> Vec3 {
    v(-side * BAR.0, BAR.1, 0.0) * palm(frame)
}

/// How closely the fingers of somebody who is drawn that large go around the rim of a steering wheel, compared to a handlebar.
pub fn snug(frame: &Frame, scale: f32) -> f32 {
    ((0.0190 / (palm(frame) * scale) + 0.0118) / 0.0335).clamp(0.75, 1.0)
}

/// Larger people have larger hands, but not as much.
pub fn palm(frame: &Frame) -> f32 {
    1.0 + (frame.arm_radius / 0.05 - 1.0) * 0.6
}

// ----------------------------------------------------------------- Clothes

/// Half width, half depth and how far forward the middle is of a shirt at this height, from the belt (0) to the neck.
pub fn trunk(kit: &Kit, t: f32) -> (f32, f32, f32) {
    let f = &kit.frame;
    let soft = |a: f32, b: f32| {
        let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let (x, z) = girth(f, t.clamp(0.0, 0.8));
    // Only a belly hangs, and nobody else has one.
    let hangs = kit.belly() * 0.30 * soft(-0.04, 0.16) * (1.0 - soft(0.25, 0.62));
    // Out to the joints of the arms, and then up to the neck in one slope.
    let wide = x.max(f.shoulders * soft(0.45, 0.88));
    let own = self::neck(kit) + 0.012;
    let neck = ((t - 0.89) / 0.21).clamp(0.0, 1.0);
    let flat = behind(kit) * (1.0 - soft(0.35, 0.86));
    (wide.lerp(own, neck.powf(1.6)) + 0.006, z.lerp(own, neck) + 0.006 + hangs * 0.5 - flat, -hangs * 0.5 - flat)
}

/// A belly is in front, so the back is flatter than half of the waist: by twice this.
pub fn behind(kit: &Kit) -> f32 {
    kit.belly() * 0.45
}

/// Where the front of a shirt is, and which way it looks.
fn front(kit: &Kit, x: f32, t: f32) -> (Vec3, Vec3) {
    let at = |t: f32| {
        let (rx, rz, z) = trunk(kit, t);
        v(x, kit.frame.torso * t, z - rz * (1.0 - (x / rx).powi(2)).max(0.0).sqrt())
    };
    let (rx, rz, _) = trunk(kit, t);
    let up = at(t + 0.03) - at(t - 0.03);
    let across = v(1.0, 0.0, (x / rx) * rz / (rx * (1.0 - (x / rx).powi(2)).max(0.05).sqrt()));
    (at(t), up.cross(across).normalize_or(Vec3::NEG_Z))
}

/// A ribbon of cloth on the front of a shirt, from the bottom up.
fn strip(kit: &mut Kit, points: &[(f32, f32)], wide: f32, out: f32, color: Rgb) {
    let rows: Vec<Vec<Vec3>> = points.iter().map(|&(x, t)| {
        [(wide, -0.004), (wide, out), (-wide, out), (-wide, -0.004)].map(|(dx, up)| {
            let (at, way) = front(kit, x + dx, t);
            at + way * up
        }).to_vec()
    }).collect();
    // One face after the other, as a hem has an edge.
    let m = kit.limb(Joint::Torso);
    for pair in rows.windows(2) {
        for k in 0..3 {
            m.quad(pair[0][k], pair[0][k + 1], pair[1][k + 1], pair[1][k], color);
        }
    }
    let (low, high) = (&rows[0], &rows[rows.len() - 1]);
    m.quad(low[3], low[2], low[1], low[0], color);
    m.quad(high[0], high[1], high[2], high[3], color);
}

/// Something flat on the chest: how far to the side, how far up from the waist, and its size.
pub fn badge(kit: &mut Kit, x: f32, t: f32, size: (f32, f32), color: Rgb) {
    let half = size.1 / 2.0 / kit.frame.torso;
    // It bends with a belly.
    let points: Vec<_> = if size.1 > 0.12 { (0..=4).map(|i| (x, t - half + half * i as f32 / 2.0)).collect() } else { vec![(x, t - half), (x, t + half)] };
    strip(kit, &points, size.0 / 2.0, 0.010, color);
}

pub fn button(kit: &mut Kit, x: f32, t: f32, size: f32, color: Rgb) {
    let (at, way) = front(kit, x, t);
    let r = size * 0.55;
    let mut button = Shape::new();
    button.lathe(Vec3::ZERO, &[(r, 0.0), (r, 0.006), (0.0, 0.0075)], 8, |_| color);
    kit.limb(Joint::Torso).add(&button, Transform::from_translation(at + way * 0.004).with_rotation(Quat::from_rotation_arc(Vec3::Y, way)));
}

/// A band all around a shirt, between two heights.
pub fn hoop(kit: &mut Kit, (low, high): (f32, f32), out: f32, color: Rgb) {
    let ring = |t: f32, out: f32| {
        let (x, z, ahead) = trunk(kit, t);
        (kit.frame.torso * t, x + out, z + out, ahead)
    };
    let rings = [ring(low, 0.0), ring(low + 0.01, out), ring(high - 0.01, out), ring(high, 0.0)];
    sleek(kit.limb(Joint::Torso), &rings, 18, |_, _| color);
}

/// The torso in 8 rows and more at the shoulders, which count as the last one.
pub fn shirt(kit: &mut Kit, sides: usize, color: impl Fn(usize, usize) -> Rgb) {
    let f = kit.frame;
    let mut rings: Vec<Ring> = vec![(-0.05, f.waist.0 - 0.012, f.waist.1 - 0.012 - behind(kit), -behind(kit))];
    rings.extend([0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 0.94, 1.0, 1.05, 1.10].map(|t| {
        let (x, z, ahead) = trunk(kit, t);
        (t * f.torso, x, z, ahead)
    }));
    sleek(kit.limb(Joint::Torso), &rings, sides, |row, side| color(row.min(8), side));
}

/// Sleeves this far down the upper arm. They begin flat, or they would stand up beside the neck.
pub fn sleeves(kit: &mut Kit, share: f32, color: Rgb) {
    let (len, r) = (kit.frame.arm, kit.frame.arm_radius);
    let end = if share < 1.0 { r + 0.021 } else { r + 0.010 };
    for (arm, ..) in ARMS {
        limb(kit.limb(arm), (r + 0.017, (r + 0.017) * 0.42), &[(-len * share, end), (-len * 0.32, r + 0.019)], 11, |_, _| color);
    }
}

pub fn long_sleeves(kit: &mut Kit, color: Rgb) {
    let (len, r) = (kit.frame.forearm, kit.frame.arm_radius);
    for (_, forearm, ..) in ARMS {
        limb(kit.limb(forearm), (r + 0.011, r + 0.011), &[(-len * 0.9, r), (-len * 0.45, r + 0.006)], 10, |_, _| color);
    }
}

pub fn bow_tie(kit: &mut Kit, color: Rgb) {
    bow_at(kit, -(neck(kit) + 0.066), color);
}

/// The same that far in front, for shirts that say themselves how deep they are.
pub fn bow_at(kit: &mut Kit, z: f32, color: Rgb) {
    let at = v(0.0, kit.frame.torso + 0.004, z);
    let m = kit.limb(Joint::Torso);
    for side in [-1.0, 1.0] {
        tress(m, &[(at + v(side * 0.004, 0.0, 0.0), 0.009, 0.008), (at + v(side * 0.030, 0.0, 0.003), 0.021, 0.010), (at + v(side * 0.048, 0.0, 0.008), 0.024, 0.008)], Vec3::NEG_Z, 6, color);
    }
    tress(m, &[(at + v(0.0, -0.010, -0.006), 0.012, 0.009), (at + v(0.0, 0.010, -0.006), 0.012, 0.009)], Vec3::NEG_Z, 6, color);
}

pub fn polo(kit: &mut Kit, color: Rgb, trim: Rgb) {
    shirt(kit, 18, |_, _| color);
    sleeves(kit, 0.70, color);
    let (len, r) = (kit.frame.arm, kit.frame.arm_radius);
    for (arm, ..) in ARMS {
        // The hem stands off a little.
        let rings = [(0.755, 0.022), (0.75, 0.029), (0.655, 0.028), (0.65, 0.022)].map(|(y, out)| (-len * y, r + out, r + out, 0.0));
        sleek(kit.limb(arm), &rings, 11, |_, _| trim);
    }
    // Where it is buttoned.
    strip(kit, &[(0.0, 0.66), (0.0, 0.76), (0.0, 0.86), (0.0, 0.97)], 0.021, 0.005, trim);
    for t in [0.71, 0.83] {
        button(kit, 0.0, t, 0.020, WHITE);
    }
    collar(kit, trim);
}

/// Folded over all around the neck, with two points in front.
pub fn collar(kit: &mut Kit, color: Rgb) {
    const STEPS: usize = 14;
    let (y, more) = (kit.frame.torso, neck(kit) - 0.062);
    let row = |wide: f32, deep: f32, high: f32, points: f32| -> Vec<Vec3> {
        let (wide, deep) = (wide + more, deep + more);
        (0..=STEPS).map(|i| {
            // From beside the buttons around the back to their other side.
            let a = FRAC_PI_2 + 0.16 + (TAU - 0.32) * i as f32 / STEPS as f32;
            let tip = 1.0 - (i.min(STEPS - i) as f32 / 2.0).min(1.0);
            let k = 1.0 + tip * points * 0.35;
            v(a.cos() * wide * k, high - tip * points * 0.042, -a.sin() * deep * (1.0 + tip * points * 0.24))
        }).collect()
    };
    let rows = [row(0.108, 0.104, y - 0.012, 1.0), row(0.128, 0.124, y - 0.004, 1.0), row(0.104, 0.101, y + 0.034, 0.3), row(0.087, 0.085, y + 0.052, 0.0), row(0.074, 0.072, y + 0.030, 0.0)];
    let m = kit.limb(Joint::Torso);
    m.skin(&rows, |_, _| Some(color));
    for (i, turned) in [(0, false), (STEPS, true)] {
        for k in 1..rows.len() - 1 {
            let (a, b, c) = (rows[0][i], rows[k][i], rows[k + 1][i]);
            if turned { m.tri(a, c, b, color) } else { m.tri(a, b, c, color) };
        }
    }
}

pub fn shorts(kit: &mut Kit, color: Rgb, belt: Rgb) {
    seat(kit, color, belt);
    let (len, r, hip) = (kit.frame.thigh, kit.frame.leg_radius, kit.frame.waist.0 * 0.5);
    // Wide enough to go on from the hips.
    let top = (r + 0.014).max(hip * 0.93);
    for (leg, ..) in LEGS {
        let m = kit.limb(leg);
        limb(m, (top, top), &[(-len * 0.80, r + 0.029), (-len * 0.45, r + 0.034), (-len * 0.12, top)], 12, |_, _| color);
        sleek(m, &[(-len * 0.88, r + 0.033, r + 0.033, 0.0), (-len * 0.87, r + 0.040, r + 0.040, 0.0), (-len * 0.785, r + 0.040, r + 0.040, 0.0), (-len * 0.78, r + 0.034, r + 0.034, 0.0)], 12, |_, _| dim(color, 0.86));
    }
}

/// In 4 rows for the shin and 4 for the thigh, with 10 sides.
pub fn trousers(kit: &mut Kit, color: impl Fn(usize, usize) -> Rgb) {
    let (thigh, shin, r) = (kit.frame.thigh, kit.frame.shin * 0.97, kit.frame.leg_radius);
    let top = (r * 1.12).max(kit.frame.waist.0 * 0.5 * 0.93);
    for (leg, calf, ..) in LEGS {
        let rows = |len: f32, radii: [f32; 4]| [0, 1, 2, 3].map(|i| (-len * (1.0 - i as f32 / 4.0), radii[i]));
        // The row at the joint has the dome over it.
        limb(kit.limb(leg), (top, top), &rows(thigh, [r * 0.97, r * 1.02, r * 1.10, r.lerp(top, 0.7).max(r * 1.12)]), 10, |i, side| color(i.min(3) + 4, side));
        limb(kit.limb(calf), (r * 0.97, r * 0.97), &rows(shin, [r * 0.94, r * 0.92, r * 0.94, r * 0.96]), 10, |i, side| color(i.min(4), side));
    }
}

/// The hips, a belt and its buckle.
pub fn seat(kit: &mut Kit, color: Rgb, belt: Rgb) {
    seat_by(kit, |_, _| color, belt);
}

/// The same with a color for each row and side.
pub fn seat_by(kit: &mut Kit, color: impl Fn(usize, usize) -> Rgb, belt: Rgb) {
    let (w, r) = (kit.frame.waist, kit.frame.leg_radius);
    let (deep, z) = (w.1.max(r) - behind(kit), -behind(kit));
    let m = kit.limb(Joint::Hips);
    let hips = [(-0.165, w.0 * 0.42, deep * 0.42, 0.0), (-0.130, w.0 * 0.80, deep * 0.74, z * 0.4), (-0.065, w.0 + 0.002, deep * 0.97, z), (0.030, w.0 + 0.016, deep + 0.016, z)];
    sleek(m, &hips, 18, color);
    belt_on(kit, belt);
}

/// Only the belt of that, and its buckle.
pub fn belt_on(kit: &mut Kit, belt: Rgb) {
    let (w, r) = (kit.frame.waist, kit.frame.leg_radius);
    let (deep, z) = (w.1.max(r) - behind(kit), -behind(kit));
    let m = kit.limb(Joint::Hips);
    let around = |y: f32, out: f32| (y, w.0 + out, deep + out, z);
    sleek(m, &[around(-0.014, 0.018), around(-0.010, 0.024), around(0.030, 0.024), around(0.034, 0.018)], 18, |_, _| belt);
    // A frame with the belt in it, flat enough for a shirt that hangs over it.
    let z = -w.1 - 0.0245;
    for (at, size) in [(v(0.0, 0.029, z), v(0.066, 0.010, 0.010)), (v(0.0, -0.011, z), v(0.066, 0.010, 0.010)), (v(-0.028, 0.009, z), v(0.010, 0.030, 0.010)), (v(0.028, 0.009, z), v(0.010, 0.030, 0.010)), (v(0.004, 0.009, z), v(0.040, 0.008, 0.008))] {
        m.cube(at, size, 0xDCCDBE);
    }
}

/// A shoe or the like, from the heel to the toe: for each step how far back it is, half its width, and how low and high it is.
pub fn last(m: &mut Shape, steps: &[(f32, f32, f32, f32)], sides: usize, color: Rgb) {
    let row = |&(z, wide, low, high): &(f32, f32, f32, f32)| -> Vec<Vec3> {
        (0..=sides).map(|i| {
            let (s, c) = ((i % sides) as f32 / sides as f32 * TAU).sin_cos();
            // Flat at the bottom and round on top.
            let y = if s > 0.0 { low } else { low - s * (high - low) };
            v(c * wide * if s > 0.3 { 0.86 } else { 1.0 }, y, z)
        }).collect()
    };
    let mut rows: Vec<_> = steps.iter().map(row).collect();
    let end = |&(z, _, low, high): &(f32, f32, f32, f32)| vec![v(0.0, (low + high) / 2.0, z); sides + 1];
    rows.insert(0, end(&steps[0]));
    rows.push(end(&steps[steps.len() - 1]));
    m.skin(&rows, |_, _| Some(color));
}

/// As long and wide as those of `parts::SOLES`, for the footprints.
pub fn flippers(kit: &mut Kit, color: Rgb, strap: Rgb) {
    for (_, _, foot, side) in LEGS {
        let m = kit.limb(foot);
        last(m, &[(0.072, 0.024, -0.070, -0.020), (0.056, 0.046, -0.080, 0.002), (0.0, 0.055, -0.080, 0.020), (-0.050, 0.056, -0.080, 0.004), (-0.110, 0.061, -0.080, -0.022), (-0.170, 0.056, -0.080, -0.044), (-0.200, 0.036, -0.078, -0.060)], 10, color);
        // The blade gets wider and thinner, and ends in three waves.
        let x = side * 0.03;
        let edge = |i: usize, k: usize| {
            let (z, wide, shift) = [(-0.105, 0.062, 0.3), (-0.21, 0.088, 0.7), (-0.33, 0.112, 1.0), (-0.422, 0.119, 1.0)][i];
            let across = k as f32 / 6.0 * 2.0 - 1.0;
            let wave = if i == 3 { (across * PI * 1.5).cos().abs() * 0.022 } else { 0.0 };
            v(x * shift + across * wide, 0.0, z - wave)
        };
        for (y, up) in [(-0.056, true), (-0.079, false)] {
            let rows: Vec<Vec<Vec3>> = (0..4).map(|i| (0..=6).map(|k| {
                let p = edge(i, if up { k } else { 6 - k });
                p.with_y(if up { y - i as f32 * 0.003 } else { y })
            }).collect()).collect();
            m.skin(&rows, |_, _| Some(color));
        }
        let rim: Vec<(usize, usize)> = (0..3).map(|i| (i, 6)).chain((0..=6).rev().map(|k| (3, k))).chain((0..3).rev().map(|i| (i, 0))).collect();
        for pair in rim.windows(2) {
            let (a, b) = (edge(pair[0].0, pair[0].1), edge(pair[1].0, pair[1].1));
            let top = |p: Vec3, i: usize| p.with_y(-0.056 - i as f32 * 0.003);
            m.quad(a.with_y(-0.079), b.with_y(-0.079), top(b, pair[1].0), top(a, pair[0].0), color);
        }
        // A rail on each side and one in the middle.
        for across in [-0.90, 0.0, 0.90] {
            let on = |z: f32, wide: f32, shift: f32, high: f32| v(x * shift + across * wide, high, z);
            let path = [(on(-0.115, 0.058, 0.3, -0.050), 0.009, 0.009), (on(-0.25, 0.095, 0.8, -0.057), 0.009, 0.011), (on(-0.405, 0.117, 1.0, -0.064), 0.006, 0.006)];
            tress(m, &path, Vec3::Y, 5, dim(color, 0.80));
        }
        // Around the heel.
        sleek(m, &[(-0.040, 0.055, 0.062, 0.012), (-0.036, 0.059, 0.067, 0.012), (-0.018, 0.058, 0.066, 0.012), (-0.014, 0.053, 0.060, 0.012)], 10, |_, _| strap);
    }
}
