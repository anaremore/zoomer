//! The glasses from the shop, and the two pairs that never keep still.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::heads::{self, Face};
use super::parts::{Kit, dim, loft, mix, v};
use super::woolly::roll;
use crate::art::{Facet, Rgb, Shape};

/// Between the middle of the face and the middle of an eye, and how high that is.
const EYE: (f32, f32) = (0.052, 0.224);
/// In front of the brows and most of the nose.
const FRONT: f32 = -0.166;

type Outline = Vec<Vec2>;

/// Something on a part of the face or the body that moves by itself.
pub struct Living {
    pub count: usize,
    pub draw: fn(usize, &mut Shape, Rgb, Rgb),
    /// Where the piece is on the head, by seconds, beats, and how exciting it all is (0..1).
    pub place: fn(usize, f32, f32, f32) -> Transform,
}

fn round(r: f32, sides: usize) -> Outline {
    (0..sides).map(|i| Vec2::from_angle(i as f32 / sides as f32 * TAU) * r).collect()
}

fn heart(size: f32) -> Outline {
    (0..22).map(|i| {
        let a = i as f32 / 22.0 * TAU;
        let (s, c) = a.sin_cos();
        // The usual curve, from the notch at the top round to the left. Turned the other way.
        let x = -16.0 * s.powi(3);
        let y = 13.0 * c - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos();
        Vec2::new(x, y + 2.0) * size / 16.0
    }).collect()
}

fn star(r: f32) -> Outline {
    (0..10).map(|i| {
        let far = if i % 2 == 0 { r } else { r * 0.50 };
        Vec2::from_angle(FRAC_PI_2 + i as f32 * PI / 5.0) * far
    }).collect()
}

/// A flat plate with this outline, `thick` deep, facing forward. The outline runs
/// counterclockwise as seen from behind the glasses.
fn plate(m: &mut Shape, outline: &[Vec2], place: Transform, thick: f32, color: Rgb) {
    let p = |q: Vec2, z: f32| place.transform_point(q.extend(z));
    let n = outline.len();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let (front, back) = (-thick / 2.0, thick / 2.0);
        m.tri(p(Vec2::ZERO, front), p(b, front), p(a, front), color);
        m.tri(p(Vec2::ZERO, back), p(a, back), p(b, back), color);
        m.quad(p(a, front), p(b, front), p(b, back), p(a, back), color);
    }
}

/// On this side of the nose, turned a little to the side like a face is.
/// How far down glasses move, and what is left of their size, so that they reach no higher
/// than the peak of a cap. `top` is how high they would like to be.
fn under_a_hat(kit: &Kit, top: f32) -> (f32, f32) {
    let over = if kit.tucked { (top - 0.264).max(0.0) } else { 0.0 };
    let down = over.min(0.018);
    (down, 1.0 - (over - down) / (top - EYE.1))
}

fn before(side: f32, out: f32, turn: f32) -> Transform {
    Transform::from_xyz(side * out, EYE.1, FRONT).with_rotation(Quat::from_rotation_y(-side * turn))
}

/// A frame of one shape and a lens of the same shape in it, for both eyes.
fn pair(kit: &mut Kit, outline: &[Vec2], (out, turn): (f32, f32), lens: f32, colors: [(Rgb, Rgb); 2]) {
    let near = kit.near();
    let (down, size) = under_a_hat(kit, EYE.1 + outline.iter().fold(0.0, |top: f32, p| top.max(p.y)));
    for (side, (frame, glass)) in [-1.0, 1.0].into_iter().zip(colors) {
        // The left one is the right one in a mirror.
        let mut outline: Outline = outline.iter().map(|p| Vec2::new(p.x * side, p.y) * size).collect();
        if side < 0.0 {
            outline.reverse();
        }
        let m = kit.head();
        let mut place = before(side, out, turn);
        place.translation.y -= down;
        plate(m, &outline, place, 0.016, frame);
        if near {
            let glass_edge: Outline = outline.iter().map(|p| *p * lens).collect();
            self::lens(m, &glass_edge, 0.003, |p, out| place.transform_point(p.extend(-0.010 - out)), glass);
            continue;
        }
        let mut ahead = place.with_scale(Vec3::new(lens, lens, 1.0));
        ahead.translation += ahead.rotation * Vec3::Z * -0.009;
        m.glowing();
        plate(m, &outline, ahead, 0.006, glass);
        // A glint in the corner.
        let shine = [Vec2::new(-0.004, -0.006), Vec2::new(0.004, -0.006), Vec2::new(0.008, 0.006), Vec2::new(0.0, 0.006)];
        let mut glint = ahead.with_scale(Vec3::ONE);
        glint.translation += glint.rotation * Vec3::new(-0.014, 0.012, -0.004);
        plate(m, &shine, glint, 0.002, mix(glass, 0xFFF6E4, 0.8));
        m.lit();
    }
}

// ------------------------------------------------------------ From close by

/// An outline with round corners: 1 is an ellipse, and less is more of a box.
fn boxy(half: Vec2, corners: f32) -> Outline {
    (0..28).map(|i| {
        let p = Vec2::from_angle((i as f32 + 0.5) / 28.0 * TAU);
        vec2(p.x.signum() * p.x.abs().powf(corners), p.y.signum() * p.y.abs().powf(corners)) * half
    }).collect()
}

/// Where glasses are that go around a face like this one: so far out to the side, so high, and so far ahead of that.
fn around(x: f32, y: f32, out: f32) -> Vec3 {
    v(x, y, 0.30 * x * x + 0.16 * x.abs().max(0.02) - 0.1632 - out)
}

/// A frame with round edges along this outline, so wide and so deep. `at` says where a point of it is, that far to the front.
fn rim(m: &mut Shape, outline: &[Vec2], (wide, deep): (f32, f32), at: impl Fn(Vec2, f32) -> Vec3, color: Rgb) {
    const SIDES: usize = 10;
    let n = outline.len();
    // Which way is out depends on which way around it goes, and the left one is mirrored.
    let turn = -(0..n).map(|i| outline[i].perp_dot(outline[(i + 1) % n])).sum::<f32>().signum();
    let out = |i: usize| (outline[(i + 1) % n] - outline[(i + n - 1) % n]).perp().normalize_or_zero() * turn;
    let mut rows: Vec<Vec<Vec3>> = (0..=SIDES).map(|k| {
        let (s, c) = ((k % SIDES) as f32 / SIDES as f32 * TAU).sin_cos();
        let (s, c) = (s.signum() * s.abs().powf(0.6), c.signum() * c.abs().powf(0.6));
        (0..=n).map(|i| at(outline[i % n] + out(i % n) * (c - 1.0) * wide / 2.0, s * deep / 2.0)).collect()
    }).collect();
    // A mirrored one would have its inside out.
    let (a, b, c) = (rows[SIDES - 1][0], rows[SIDES - 1][1], rows[1][1]);
    if (b - a).cross(c - a).dot(rows[0][0] - rows[SIDES / 2][0]) < 0.0 {
        rows.reverse();
    }
    m.skin(&rows, |_, _| Some(color));
}

/// Glass that fills this outline and bulges a little, with light on it in two slanting stripes that are cut into it and don't lie
/// on top. From behind it is dark.
fn lens(m: &mut Shape, outline: &[Vec2], bulge: f32, at: impl Fn(Vec2, f32) -> Vec3, color: Rgb) {
    const RINGS: usize = 4;
    let n = outline.len();
    let middle = outline.iter().sum::<Vec2>() / n as f32;
    let p = |r: usize, i: usize| {
        let far = r as f32 / RINGS as f32;
        at(middle.lerp(outline[i % n], far), bulge * (1.0 - far * far))
    };
    let mut glass = Shape::new();
    glass.glowing();
    for r in 0..RINGS {
        for i in 0..n {
            let (a, b, c, d) = (p(r, i), p(r, i + 1), p(r + 1, i + 1), p(r + 1, i));
            let ahead = (c - a).cross(d - a).z < 0.0;
            let mut face = |a: Vec3, b: Vec3, c: Vec3| _ = if ahead { glass.tri(a, b, c, color) } else { glass.tri(a, c, b, color) };
            face(a, c, d);
            if r > 0 {
                face(a, b, c);
            }
        }
    }
    let (low, high) = glass.bounds();
    let (heart, across) = ((low + high) / 2.0, v(0.80, 0.0, 0.0) + Vec3::Y * 0.60);
    let size = (high - low).truncate().min_element();
    let (mut rest, mut light): (Vec<Facet>, Vec<Facet>) = (glass.faces().collect(), Vec::new());
    for (from, to) in [(0.10, 0.27), (0.33, 0.38)] {
        let mut dark = Vec::new();
        for f in rest {
            let (mut beyond, mut middle) = (Vec::new(), Vec::new());
            f.cut(across, across.dot(heart) + from * size, &mut beyond, &mut dark);
            beyond.iter().for_each(|f| f.cut(across, across.dot(heart) + to * size, &mut dark, &mut middle));
            light.append(&mut middle);
        }
        rest = dark;
    }
    rest.iter().for_each(|f| m.put(f));
    let mut stripes = Shape::new();
    light.iter().for_each(|f| stripes.put(f));
    let from = m.count();
    m.add(&stripes, Transform::IDENTITY);
    m.shaded(from, |_| mix(color, 0xFFF6E4, 0.42));
    for i in 0..n {
        let (a, b, c) = (at(middle, 0.0), at(outline[i], 0.0), at(outline[(i + 1) % n], 0.0));
        let color = dim(color, 0.6);
        if (b - a).cross(c - a).z > 0.0 { m.tri(a, b, c, color) } else { m.tri(a, c, b, color) };
    }
}

/// From the frame at this height to the tops of the ears, and what goes over the nose.
pub fn bows(kit: &mut Kit, high: f32, thick: f32, color: Rgb) {
    arms(kit, high, thick, color);
    let y = high.min(0.236);
    roll(kit.head(), &[(v(-0.019, y - 0.004, -0.1625), thick * 0.75), (v(-0.008, y, -0.1665), thick * 0.75), (v(0.008, y, -0.1665), thick * 0.75), (v(0.019, y - 0.004, -0.1625), thick * 0.75)], 8, color);
}

fn arms(kit: &mut Kit, high: f32, thick: f32, color: Rgb) {
    for side in [-1.0, 1.0] {
        // The hinge, then along the head to where the ear begins. From there on nobody sees it.
        let way = [(0.092, high, -0.151, 0.9), (0.110, high, -0.142, 1.05), (0.1225, high - 0.001, -0.118, 1.05), (0.1305, high - 0.004, -0.070, 1.0), (0.1335, high - 0.009, -0.034, 0.95), (0.1330, high - 0.012, -0.018, 0.85)];
        let mut way = way.map(|(x, y, z, r)| (v(side * x, y, z), thick * r)).to_vec();
        if kit.felt {
            // Its ears are lower and further back, and a beard may be in the way.
            way.push((v(side * (0.1440 - thick * 0.85), high - 0.029, 0.010), thick * 0.85));
        }
        roll(kit.head(), &way, 8, color);
    }
}

/// Wide at the top and a little up at the outside, for both eyes.
fn mirrored(outline: &[Vec2], side: f32) -> Outline {
    outline.iter().map(|p| vec2(p.x * side, p.y)).collect()
}

pub fn near_sunglasses(kit: &mut Kit, frame: Rgb, glass: Rgb) {
    let shape: Outline = boxy(vec2(0.0445, 0.0315), 0.62).iter().map(|p| vec2(p.x * (1.0 + p.y * 3.4) + p.y * 0.05, p.y + (p.x * 0.10).max(0.0))).collect();
    let inner: Outline = shape.iter().map(|p| *p * vec2(0.86, 0.80)).collect();
    for side in [-1.0, 1.0] {
        let at = |out: f32| move |p: Vec2, z: f32| around(side * 0.0525 + p.x, 0.2225 + p.y, out + z);
        let m = kit.head();
        rim(m, &mirrored(&shape, side), (0.0100, 0.0120), at(0.002), frame);
        lens(m, &mirrored(&inner, side), 0.002, at(0.003), glass);
    }
    bows(kit, 0.240, 0.0062, frame);
}

/// Thin wire, large drops of glass and two bars over the nose.
pub fn near_aviators(kit: &mut Kit, glass: Rgb, wire: Rgb) {
    let shape: Outline = boxy(vec2(0.0440, 0.0375), 0.74).iter().map(|p| {
        let low = (0.5 - p.y / 0.075).clamp(0.0, 1.0);
        vec2(p.x * (1.0 - low * low * 0.36) + low * low * 0.009, p.y)
    }).collect();
    let inner: Outline = shape.iter().map(|p| *p * 0.95).collect();
    for side in [-1.0, 1.0] {
        let at = |out: f32| move |p: Vec2, z: f32| around(side * 0.0535 + p.x, 0.2170 + p.y, out + z);
        let m = kit.head();
        rim(m, &mirrored(&shape, side), (0.0058, 0.0070), at(0.002), wire);
        lens(m, &mirrored(&inner, side), 0.004, at(0.0015), glass);
    }
    arms(kit, 0.241, 0.0036, wire);
    for (y, half, r) in [(0.2475, 0.034, 0.0030), (0.2330, 0.015, 0.0028)] {
        roll(kit.head(), &[-1.0, -0.4, 0.4, 1.0].map(|x: f32| (around(x * half, y, 0.0045 - x.abs() * 0.002), r)), 8, wire);
    }
}

pub fn near_round(kit: &mut Kit, frame: Rgb, _: Rgb) {
    for side in [-1.0, 1.0] {
        let at = |p: Vec2, z: f32| around(side * 0.0530 + p.x, 0.2220 + p.y, 0.002 + z);
        rim(kit.head(), &round(0.0400, 32), (0.0078, 0.0095), at, frame);
    }
    bows(kit, 0.232, 0.0045, frame);
}

/// Sewn leather over the eye on the left, and a strap that goes up over the other brow.
pub fn near_eye_patch(kit: &mut Kit, color: Rgb, _: Rgb) {
    let (face, shaved) = (Face::of(kit), kit.shaved);
    const AROUND: usize = 40;
    let row = |up: f32, out: f32| -> Vec<Vec3> {
        (0..=AROUND).map(|i| {
            let a = PI - (i % AROUND) as f32 / AROUND as f32 * TAU;
            // Steep where it goes under a hat.
            let s = a.sin();
            face.on(a, 0.268 + if s > 0.0 { 0.045 } else { 0.027 } * s + up, match a.cos() {
                // There is no hair over it, only stubble below.
                c if shaved && out > 0.0 => out + 0.0062 * ((0.7 - c) / 0.4).clamp(0.0, 1.0),
                c if c < 0.0 => out.min(0.0012),
                _ => out,
            })
        }).collect()
    };
    let m = kit.head();
    m.skin(&[row(-0.0055, -0.004), row(-0.0055, 0.0033), row(0.0, 0.0037), row(0.0055, 0.0033), row(0.0055, -0.004)], |_, _| Some(color));
    // Round below, straight above, and over the eye like a bowl.
    let shape = |i: usize, size: f32| {
        let p = Vec2::from_angle(i as f32 / 28.0 * TAU);
        vec2(p.x.signum() * p.x.abs().powf(0.80) * 0.0405 * (1.0 + 0.12 * p.y), if p.y > 0.0 { p.y.powf(0.55) * 0.0330 } else { p.y * 0.0400 }) * size
    };
    let place = |i: usize, size: f32, out: f32| {
        let p = shape(i % 28, size) + vec2(-EYE.0 + 0.001, EYE.1 + 0.001);
        face.at(p.x, p.y).0 - Vec3::Z * out
    };
    let rows: Vec<Vec<Vec3>> = [(0.97, -0.010), (1.0, 0.0060), (0.96, 0.0085), (0.90, 0.0090), (0.86, 0.0100), (0.62, 0.0190), (0.30, 0.0235), (0.0, 0.0245)]
        .map(|(size, out)| (0..=28).rev().map(|i| place(i, size, out)).collect()).into();
    m.skin(&rows, |r, _| Some(if r < 3 { mix(color, 0xFFF6E4, 0.13) } else { color }));
}

/// One wide glass in a soft frame, with room for the nose.
pub fn near_goggles(kit: &mut Kit, strap: Rgb, glass: Rgb) {
    heads::strap(kit, (0.206, 0.240), strap);
    let shape: Outline = boxy(vec2(0.112, 0.0400), 0.50).iter().map(|p| {
        let nose = if p.y < 0.0 { 0.021 * (-(p.x / 0.024).powi(2)).exp() } else { 0.0 };
        vec2(p.x, p.y + nose)
    }).collect();
    // More corners where the nose is.
    let shape: Outline = (0..shape.len()).flat_map(|i| {
        let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
        [a, a.lerp(b, 0.5)]
    }).map(|p| if p.y < 0.0 { vec2(p.x, p.y.max(-0.0400 + 0.021 * (-(p.x / 0.024).powi(2)).exp())) } else { p }).collect();
    let inner: Outline = shape.iter().map(|p| *p * vec2(0.93, 0.80)).collect();
    let at = |out: f32| move |p: Vec2, z: f32| {
        let (s, c) = (p.x / 0.142).sin_cos();
        v(s * (0.139 + out + z), 0.2220 + p.y, -c * (0.158 + out + z))
    };
    let m = kit.head();
    // Foam against the face, and the frame before it.
    rim(m, &shape.iter().map(|p| *p * 0.965).collect::<Outline>(), (0.016, 0.030), at(-0.004), dim(strap, 0.62));
    rim(m, &shape, (0.0125, 0.0160), at(0.010), strap);
    lens(m, &inner, 0.003, at(0.0135), glass);
}

/// Paper with corners, folded at the sides.
pub fn near_three_d(kit: &mut Kit, paper: Rgb) {
    let shape: Outline = boxy(vec2(0.0520, 0.0350), 0.22);
    let inner: Outline = shape.iter().map(|p| *p * vec2(0.76, 0.68)).collect();
    for (side, glass) in [(-1.0, 0xD8432F), (1.0, 0x2FA9C9)] {
        let at = |out: f32| move |p: Vec2, z: f32| around(side * 0.0535 + p.x, 0.2225 + p.y, out + z);
        let m = kit.head();
        rim(m, &mirrored(&shape, side), (0.0150, 0.0040), at(0.005), paper);
        lens(m, &mirrored(&inner, side), 0.0, at(0.0045), glass);
        // A strip with a fold at the hinge and one behind the ear.
        let strip: Vec<Vec<Vec3>> = [(-0.0085, -0.0012), (0.0085, -0.0012), (0.0085, 0.0012), (-0.0085, 0.0012), (-0.0085, -0.0012)].map(|(y, x)| {
            [(0.1035, 0.234, -0.147), (0.1235, 0.233, -0.112), (0.1310, 0.230, -0.070), (0.1340, 0.226, -0.034), (0.1330, 0.224, -0.018)].map(|p| v(side * (p.0 + x), p.1 + y, p.2)).to_vec()
        }).into();
        for pair in strip.windows(2) {
            for i in 0..4 {
                let (a, b, c, d) = (pair[0][i], pair[0][i + 1], pair[1][i + 1], pair[1][i]);
                if side < 0.0 { m.quad(a, b, c, d, paper) } else { m.quad(b, a, d, c, paper) };
            }
        }
        let [a, b, c, d] = [0, 1, 2, 3].map(|k| strip[k][4]);
        if side < 0.0 { m.quad(a, b, c, d, paper) } else { m.quad(b, a, d, c, paper) };
    }
}

/// Five slats in each frame, and all of them are tilted.
pub fn near_shutters(kit: &mut Kit, frame: Rgb) {
    let shape: Outline = boxy(vec2(0.0480, 0.0390), 0.55).iter().map(|p| vec2(p.x * (1.0 + p.y * 1.8), p.y)).collect();
    for side in [-1.0, 1.0] {
        let at = move |p: Vec2, z: f32| around(side * 0.0540 + p.x, 0.2230 + p.y, 0.0045 + z);
        let m = kit.head();
        rim(m, &shape, (0.0088, 0.0120), at, frame);
        for i in 0..4 {
            let y = (i as f32 - 1.5) * 0.0152;
            let half = 0.0445 * (1.0 + y * 1.8);
            let row = |up: f32, z: f32| -> Vec<Vec3> { (0..=6).rev().map(|k| at(vec2((k as f32 / 3.0 - 1.0) * half, y + up), z)).collect() };
            m.skin(&[row(-0.0030, -0.0030), row(-0.0042, 0.0012), row(-0.0026, 0.0036), row(0.0030, 0.0012), row(0.0042, -0.0030), row(-0.0030, -0.0030)], |_, _| Some(frame));
        }
    }
    bows(kit, 0.238, 0.0056, frame);
}

/// The whole front of a stereo, with round corners, and its bars behind the edge.
fn near_loud(kit: &mut Kit, frame: Rgb) {
    let shape = |half: Vec2| boxy(half, 0.24);
    let row = |half: Vec2, z: f32| -> Vec<Vec3> {
        let p = shape(half);
        (0..=p.len()).rev().map(|i| v(p[i % p.len()].x, 0.2065 + p[i % p.len()].y, z)).collect()
    };
    let m = kit.head();
    let rows = [
        row(vec2(0.128, 0.042), -0.112), row(vec2(0.137, 0.047), -0.122), row(vec2(0.139, 0.049), -0.160), row(vec2(0.138, 0.048), -0.190),
        row(vec2(0.134, 0.0445), -0.1985), row(vec2(0.128, 0.0420), -0.1990), row(vec2(0.126, 0.0410), -0.1965), row(vec2(0.126, 0.0410), -0.1890),
    ];
    m.skin(&rows, |_, _| Some(frame));
    let (low, high) = (&rows[0], &rows[7]);
    for i in 1..low.len() - 2 {
        m.tri(low[0], low[i + 1], low[i], frame).tri(high[0], high[i], high[i + 1], 0x1D1830);
    }
    arms(kit, 0.236, 0.0088, frame);
}

// ------------------------------------------------------------- All of them

pub fn hearts(kit: &mut Kit, frame: Rgb, lens: Rgb) {
    pair(kit, &heart(0.056), (0.060, 0.22), 0.76, [(frame, lens); 2]);
    kit.temples(frame);
}

pub fn stars(kit: &mut Kit, frame: Rgb, lens: Rgb) {
    pair(kit, &star(0.070), (0.062, 0.22), 0.70, [(frame, lens); 2]);
    if kit.near() {
        // From point to point.
        let high = EYE.1 + 0.0205 - under_a_hat(kit, EYE.1 + 0.070).0;
        arms(kit, high, 0.0052, frame);
        return roll(kit.head(), &[-0.014, 0.014].map(|x| (v(x, high, FRONT), 0.0040)), 8, frame);
    }
    kit.temples(frame);
}

/// Bigger than the face behind them.
pub fn huge(kit: &mut Kit, frame: Rgb, lens: Rgb) {
    pair(kit, &round(0.088, 22), (0.090, 0.16), 0.82, [(frame, lens); 2]);
    kit.temples(frame);
}

/// One red and one blue, and paper in between.
pub fn three_d(kit: &mut Kit, paper: Rgb, _: Rgb) {
    if kit.near() {
        return near_three_d(kit, paper);
    }
    let box_ = [Vec2::new(-0.050, -0.034), Vec2::new(0.052, -0.034), Vec2::new(0.052, 0.036), Vec2::new(-0.050, 0.036)];
    pair(kit, &box_, (0.054, 0.10), 0.74, [(paper, 0xD8432F), (paper, 0x2FA9C9)]);
    kit.temples(paper);
}

/// Blinds. Nobody sees in, and hardly anybody sees out.
pub fn shutters(kit: &mut Kit, frame: Rgb, _: Rgb) {
    if kit.near() {
        return near_shutters(kit, frame);
    }
    let m = kit.head();
    for side in [-1.0, 1.0] {
        let at = before(side, 0.060, 0.18);
        let put = |m: &mut Shape, x: f32, y: f32, w: f32, h: f32| {
            let mut bar = Shape::new();
            bar.cube(Vec3::ZERO, v(w, h, 0.014), frame);
            m.add(&bar, at * Transform::from_xyz(x, y, 0.0));
        };
        for i in 0..5 {
            put(m, 0.0, (i as f32 - 2.0) * 0.019, 0.106, 0.0105);
        }
        put(m, -0.051, 0.0, 0.010, 0.090);
        put(m, 0.051, 0.0, 0.010, 0.090);
    }
    kit.temples(frame);
}

/// One lens from ear to ear, lighter towards the bottom.
pub fn shield(kit: &mut Kit, frame: Rgb, lens: Rgb) {
    // Around the front of the head only.
    let row = |y: f32, out: f32, low: f32| -> Vec<Vec3> {
        (0..=14).map(|i| {
            let a = (i as f32 / 14.0 * 2.0 - 1.0) * 1.42;
            let nose = low * (-(a / 0.24).powi(2)).exp();
            v(-a.sin() * (0.146 + out), y + nose + a.abs() * 0.006, -a.cos() * (0.166 + out) + 0.006)
        }).collect()
    };
    let m = kit.head();
    m.glowing();
    let rows = [row(0.176, 0.0, 0.034), row(0.202, 0.009, 0.014), row(0.232, 0.012, 0.0), row(0.262, 0.005, 0.0)];
    m.skin(&rows, |i, j| Some(if j == 4 || j == 5 && i > 0 { mix(lens, 0xFFF6E4, 0.55) } else { mix(lens, 0xF5B82E, [0.55, 0.28, 0.0][i.min(2)]) }));
    m.lit();
    let rows = [row(0.250, 0.010, 0.0), row(0.255, 0.018, 0.0), row(0.269, 0.014, 0.0), row(0.271, 0.0, 0.0)];
    m.skin(&rows, |_, _| Some(frame));
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.139, 0.243, -0.035), v(0.014, 0.036, 0.13), frame);
    }
}

/// Eight pixels wide and very sure of itself.
pub fn pixels(kit: &mut Kit, frame: Rgb, shine: Rgb) {
    const ROWS: [&str; 5] = [
        "################",
        ".#wW###..#wW###.",
        ".##wW##..##wW##.",
        "..####....####..",
        "...##......##...",
    ];
    let m = kit.head();
    const DOT: f32 = 0.0178;
    for (y, row) in ROWS.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let at = v((7.5 - x as f32) * DOT, 0.262 - y as f32 * DOT, FRONT - 0.004);
            match c {
                '#' => _ = m.cube(at, v(DOT + 0.0004, DOT + 0.0004, 0.022), frame),
                // The shine is a little ahead, or it would share its front with the dots beside it.
                'w' | 'W' => _ = m.cube(at - Vec3::Z * if c == 'w' { 0.0015 } else { 0.003 }, v(DOT, DOT, 0.022), if c == 'w' { shine } else { mix(shine, frame, 0.35) }),
                _ => {}
            }
        }
    }
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.140, 0.258, -0.075), v(0.014, 0.018, 0.19), frame);
    }
}

/// For one eye only, on a chain that somebody inherited.
pub fn monocle(kit: &mut Kit, gold: Rgb, _: Rgb) {
    let m = kit.head();
    let eye = v(EYE.0 + 0.002, EYE.1 + 0.002, -0.154);
    m.glowing();
    plate(m, &round(0.036, 18), Transform::from_translation(eye), 0.004, 0xBFE0DC);
    plate(m, &[Vec2::new(-0.022, 0.002), Vec2::new(-0.012, 0.0), Vec2::new(-0.002, 0.024), Vec2::new(-0.012, 0.024)], Transform::from_translation(eye - Vec3::Z * 0.004), 0.002, 0xFFF6E4);
    m.lit();
    m.ring(eye, 0.040, 0.0075, gold);
    // The chain swings back to the ear.
    let mut last = eye + v(0.040, -0.006, 0.0);
    for i in 1..=9 {
        let t = i as f32 / 9.0;
        let at = v(0.094 + 0.050 * (t * PI * 0.5).sin(), 0.216 - (t * PI).sin() * 0.085 - t * 0.03, -0.152 + t * t * 0.155);
        m.rod(last, at, 0.0042, 5, if i % 2 == 0 { gold } else { dim(gold, 0.75) });
        last = at;
    }
}

/// Nobody will ever know who it is.
pub fn disguise(kit: &mut Kit, frame: Rgb, hair: Rgb) {
    let skin = mix(kit.skin, 0xE88F6A, 0.30);
    for side in [-1.0, 1.0] {
        let m = kit.head();
        m.ring(v(side * 0.056, EYE.1, FRONT + 0.004), 0.043, 0.0085, frame);
        // Brows like two caterpillars.
        for i in 0..4 {
            let t = i as f32 / 3.0;
            m.sphere(v(side * (0.022 + t * 0.072), 0.268 + (t * PI).sin() * 0.012, FRONT + 0.004), v(0.017, 0.013, 0.013), (4, 6), |_, _| hair);
        }
        // And a moustache to go with them.
        for i in 0..4 {
            let t = i as f32 / 3.0;
            m.sphere(v(side * (0.012 + t * 0.062), 0.146 - t * t * 0.022, -0.162 + t * 0.018), v(0.021, 0.018 - t * 0.007, 0.018), (4, 6), |_, _| hair);
        }
        m.sphere(v(side * 0.019, 0.176, -0.182), v(0.017, 0.015, 0.018), (4, 7), |_, _| skin);
    }
    let m = kit.head();
    loft(m, &[(0.160, 0.018, 0.022, -0.184), (0.180, 0.027, 0.034, -0.190), (0.205, 0.017, 0.022, -0.176), (0.238, 0.011, 0.012, -0.160)], 9, |_, _| skin);
    kit.temples(frame);
}

/// A little low, so that every hat fits over them.
const HYPNO_EYE: f32 = 0.213;

pub fn hypno_frame(kit: &mut Kit, frame: Rgb, _: Rgb) {
    for side in [-1.0, 1.0] {
        let m = kit.head();
        m.ring(v(side * 0.068, HYPNO_EYE, FRONT - 0.004), 0.060, 0.010, frame);
    }
    kit.temples(frame);
}

/// A spiral on each side, and they turn against each other.
pub static HYPNO: Living = Living {
    count: 2,
    draw: |_, m, dark, light| {
        // With fewer rings for all these turns the faces would be folded over each other.
        const SIDES: usize = 24;
        const RINGS: usize = 18;
        m.glowing();
        for r in 0..RINGS {
            for i in 0..SIDES {
                let p = |r: usize, i: usize| {
                    let far = r as f32 / RINGS as f32;
                    // Every ring is turned a bit further than the last.
                    let a = i as f32 / SIDES as f32 * TAU + far * 5.6;
                    v(a.cos() * far * 0.056, a.sin() * far * 0.056, -(1.0 - far) * 0.006)
                };
                let color = if (i / (SIDES / 4)) % 2 == 0 { light } else { dark };
                if r > 0 {
                    m.tri(p(r, i), p(r, i + 1), p(r + 1, i), color);
                }
                m.tri(p(r, i + 1), p(r + 1, i + 1), p(r + 1, i), color);
            }
        }
        m.lit();
    },
    place: |i, t, beat, thrill| {
        let side = if i == 0 { -1.0 } else { 1.0 };
        // Half a turn every beat, and it bulges when things get close.
        let pulse = 1.0 + 0.05 * (beat * PI).cos().abs() + thrill * 0.22 * (t * 21.0).sin().abs();
        Transform::from_xyz(side * 0.068, HYPNO_EYE, FRONT - 0.008 - thrill * 0.010)
            .with_rotation(Quat::from_rotation_z(side * (beat * 0.42 + thrill * 0.8 * (t * 5.0).sin()) * PI))
            .with_scale(Vec3::new(pulse, pulse, 1.0 + thrill * 2.0))
    },
};

const BARS: usize = 8;

pub fn loud_frame(kit: &mut Kit, frame: Rgb, _: Rgb) {
    if kit.near() {
        return near_loud(kit, frame);
    }
    let m = kit.head();
    m.block((0.158, 0.256), (0.138, -0.190, -0.118), (0.138, -0.190, -0.118), frame);
    m.cube(v(0.0, 0.2065, -0.1905), v(0.256, 0.082, 0.004), 0x1D1830);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.141, 0.246, -0.055), v(0.014, 0.034, 0.15), frame);
    }
}

/// The bars of a stereo. They know the beat, and shoot up when something nearly happens.
pub static LOUD: Living = Living {
    count: BARS,
    draw: |i, m, _, low| {
        // Unit height, from the bottom up. Green to amber, as loud things are.
        m.glowing();
        for k in 0..5 {
            let color = mix(low, 0xF5B82E, k as f32 / 4.0);
            m.cube(v(0.0, (k as f32 + 0.5) / 5.0, 0.0), v(0.021, 0.168, 0.006), if i % 2 == 0 { color } else { mix(color, 0xFFF6E4, 0.12) });
        }
        m.lit();
    },
    place: |i, t, beat, thrill| {
        let x = i as f32 - (BARS as f32 - 1.0) / 2.0;
        let hit = (-beat.rem_euclid(1.0) * 3.4).exp();
        let own = ((i * 37 % 11) as f32) * 0.57;
        // The low notes are in the middle.
        let bass = 1.0 - x.abs() / 4.5;
        let hum = ((beat * PI + own).sin() * 0.5 + 0.5) * ((t * 7.0 + own * 2.0).sin() * 0.25 + 0.75);
        let high = (0.16 + hit * bass * 0.62 + hum * 0.34).min(1.0);
        let wild = 0.72 + 0.28 * (t * 31.0 + own * 5.0).sin();
        let high = high + (wild - high) * thrill;
        // Low enough for every hat.
        Transform::from_xyz(x * 0.0305, 0.1675, -0.1945).with_scale(Vec3::new(1.0, high * 0.077, 1.0))
    },
};
