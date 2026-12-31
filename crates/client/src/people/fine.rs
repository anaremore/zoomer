//! The bodies of people one looks at from close by, and what they wear. See `Kit::fine`, and `heads` for what is above the neck.
//!
//! What is worn and where it is stays as in `parts`. The difference is in how it is made:
//! - few, large and calm shapes: better made is not more detailed
//! - round things are smooth sheets, so that light and shade meet in one clean line instead of on every edge
//! - a limb begins with a dome at its joint, so that it bends without a ball that shows

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::{
    parts::{Kit, Ring, WHITE, dim, girth, mix, v},
    rig::{ARMS, Frame, Joint, LEGS},
};
use crate::art::{Rgb, Shape};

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

/// The same with a color for each piece of it.
pub fn tress_by(m: &mut Shape, path: &[(Vec3, f32, f32)], front: Vec3, sides: usize, color: impl Fn(usize) -> Rgb) {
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

/// The peak of a cap, reaching this far forward.
pub fn peak(m: &mut Shape, y: f32, reach: f32, color: Rgb) {
    const STEPS: usize = 24;
    let edge = |i: usize, out: f32, y: f32| {
        let (s, c) = (i as f32 / STEPS as f32 * PI).sin_cos();
        // It ends in the cap at both sides, and not in a step over the ears.
        let up = 0.008 * (1.0 - s.max(0.0).powf(0.7));
        // As wide as the cap, with round corners, and lower at the sides.
        let far = c.signum() * c.abs().powf(0.75);
        v(far * 0.126, y - far * far * 0.008 + up, -0.060 - (reach - 0.060) * out * s.max(0.0).powf(0.55))
    };
    let row = |out: f32, y: f32| -> Vec<Vec3> { (0..=STEPS).map(|i| edge(i, out, y)).collect() };
    // Thinner towards its ends, where it is sewn on.
    let thin = |i: usize| ((i as f32 / STEPS as f32 * PI).sin() * 1.6).clamp(0.12, 1.0);
    let thinner = |mut row: Vec<Vec3>, to: f32| {
        row.iter_mut().enumerate().for_each(|(i, p)| p.y -= to * (1.0 - thin(i)));
        row
    };
    let (low, high) = (thinner(row(1.0, y - 0.010), -0.004), thinner(row(1.0, y + 0.002), 0.007));
    m.skin(&[row(0.0, y - 0.010), low.clone()], |_, _| Some(color));
    m.skin(&[high.clone(), row(0.0, y + 0.010)], |_, _| Some(color));
    for i in 0..STEPS {
        m.quad(low[i], low[i + 1], high[i + 1], high[i], color);
    }
}

/// Half the width of a neck. Short and stout people have more of one.
pub fn neck(kit: &Kit) -> f32 {
    0.062 + kit.belly() * 0.30
}

/// A smooth ball, for hair and fur.
pub fn puff(m: &mut Shape, center: Vec3, size: Vec3, (rows, sides): (usize, usize), color: Rgb) {
    let rows: Vec<Vec<Vec3>> = (0..=rows).map(|i| {
        let (y, r) = (i as f32 / rows as f32 * PI - FRAC_PI_2).sin_cos();
        (0..=sides).map(|k| {
            let (s, c) = ((k % sides) as f32 / sides as f32 * TAU).sin_cos();
            center + size * v(c * r, y, -s * r)
        }).collect()
    }).collect();
    m.skin(&rows, |_, _| Some(color));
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
    let (tilt, pivot) = (askew(), super::heads::PIVOT);
    kit.head().add(&m, Transform::from_translation(pivot - tilt * pivot).with_rotation(tilt));
}

/// How a crown sits.
pub fn askew() -> Quat {
    Quat::from_rotation_z(-0.075) * Quat::from_rotation_x(0.03)
}

// ------------------------------------------------------------------- Limbs

/// Everybody's arms, legs and hands. A hand in a glove is only that, and in long trousers a leg is only an ankle.
pub fn limbs(kit: &mut Kit, trousers: bool) {
    let (skin, f) = (kit.skin, kit.frame);
    for (arm, forearm, ..) in ARMS {
        let r = f.arm_radius;
        limb(kit.limb(arm), (r, r * 0.25), &[(0.004 - f.arm, r * 0.84), (-f.arm * 0.5, r * 0.98)], 9, |_, _| skin);
        limb(kit.limb(forearm), (r * 0.88, r * 0.88), &[(-f.forearm - 0.012, r * 0.62), (-f.forearm * 0.72, r * 0.72), (-f.forearm * 0.30, r * 0.97)], 9, |_, _| skin);
    }
    if kit.fingers {
        hands(kit);
    }
    for (thigh, shin, ..) in LEGS {
        let (r, long) = (f.leg_radius, f.shin);
        if trousers {
            sleek(kit.limb(shin), &[(0.004 - long, 0.035, 0.035, 0.0), (-long * 0.72, 0.035, 0.035, 0.0)], 10, |_, _| skin);
            continue;
        }
        limb(kit.limb(thigh), (r * 0.9, r * 0.9), &[(0.004 - f.thigh, r * 0.82), (-f.thigh * 0.4, r * 0.96)], 9, |_, _| skin);
        // The calf is behind the bone.
        let calf = [(0.004 - long, 0.50, 0.0), (-long * 0.80, 0.54, 0.0), (-long * 0.42, 0.86, 0.013), (-long * 0.16, 0.82, 0.006), (0.0, 0.83, 0.0)];
        let mut rings: Vec<Ring> = calf.iter().map(|&(y, k, z)| (y, r * k, r * k, z)).collect();
        // Shoes are the same for everybody.
        (rings[0].1, rings[0].2) = (rings[0].1.min(0.043), rings[0].2.min(0.043));
        rings.extend([(r * 0.52, r * 0.65, r * 0.65, 0.0), (r * 0.79, r * 0.26, r * 0.26, 0.0)]);
        sleek(kit.limb(shin), &rings, 10, |_, _| skin);
    }
}

/// What a hand does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    Open,
    /// Around the rim of a wheel or a handlebar, which lies askew in it so that the wrist can stay straight.
    Shut,
    Fist,
    Thumb,
    Finger,
    /// Around something upright. No driver needs it.
    Cup,
}

impl Shows {
    pub const ALL: [Shows; 5] = [Shows::Open, Shows::Shut, Shows::Fist, Shows::Thumb, Shows::Finger];
}

/// The bare ones.
pub fn hands(kit: &mut Kit) {
    let (skin, size, shows, snug) = (kit.skin, palm(&kit.frame), kit.shows, kit.snug);
    for (.., joint, side) in ARMS {
        if !kit.in_glove(side) {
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
    let tight = if matches!(shows, Shows::Shut | Shows::Cup) { snug } else { 0.66 };
    let slant = if shows == Shows::Shut { ASKEW } else { 0.0 };
    let mut it = Shape::new();
    // Inward from the back of the hand.
    let p = |inward: f32, y: f32, z: f32| v(-side * inward, y, z);
    // Around the bar: 0 is on the side of the palm that looks inward, and a quarter further it is on that of the wrist.
    let around = |turn: f32, far: f32, z: f32| {
        let (s, c) = turn.to_radians().sin_cos();
        let (sin, cos) = slant.sin_cos();
        let up = s * far * tight;
        p(BAR.0 + c * far * tight, BAR.1 + up * cos + z * sin, z * cos - up * sin)
    };
    let palm = if shut {
        [(p(0.0, 0.010, 0.0), 0.030, 0.029), (p(-0.003, -0.022, 0.0), 0.038, 0.024), (p(-0.007, -0.056, 0.0), 0.043, 0.019), (p(-0.002, -0.084, 0.0), 0.042, 0.014)]
    } else {
        [(p(0.0, 0.010, 0.0), 0.030, 0.029), (p(0.0, -0.022, 0.0), 0.037, 0.025), (p(0.001, -0.058, 0.001), 0.043, 0.022), (p(0.004, -0.076, 0.001), 0.038, 0.016)]
    };
    tress(&mut it, &palm, Vec3::X, 8, color);
    if slant > 0.0 {
        // The knuckles are as askew as what they go around, and the wrist isn't.
        it.mold(0, |at| at + Vec3::Y * at.z * slant.tan() * (at.y / BAR.1).clamp(0.0, 1.0));
    }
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

/// How far that is turned from straight across the hand, with the last finger closer to the wrist. Only the hands of drivers
/// have it so: nobody holds a wheel with a rim square to their fingers, as that breaks the wrist.
pub const ASKEW: f32 = 0.38;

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

/// A ribbon of cloth on the front of a shirt, from the bottom up: how far to the side, how far up, and half its width.
pub fn strip(kit: &mut Kit, points: &[(f32, f32, f32)], out: f32, color: Rgb) {
    let rows: Vec<Vec<Vec3>> = points.iter().map(|&(x, t, wide)| {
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
    let points: Vec<_> = if size.1 > 0.12 { (0..=4).map(|i| (x, t - half + half * i as f32 / 2.0, size.0 / 2.0)).collect() } else { vec![(x, t - half, size.0 / 2.0), (x, t + half, size.0 / 2.0)] };
    strip(kit, &points, 0.010, color);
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
    strip(kit, &[0.66, 0.76, 0.86, 0.97].map(|t| (0.0, t, 0.021)), 0.005, trim);
    for t in [0.71, 0.83] {
        button(kit, 0.0, t, 0.020, WHITE);
    }
    collar(kit, trim);
}

/// Folded over all around the neck, with two points in front.
pub fn collar(kit: &mut Kit, color: Rgb) {
    const STEPS: usize = 14;
    // Wide shoulders come up further.
    let (y, more) = (kit.frame.torso, neck(kit) - 0.062 + (kit.frame.chest.0 - 0.23).max(0.0) * 0.5);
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
    let rows = [row(0.108, 0.104, y - 0.009, 1.0), row(0.128, 0.124, y - 0.0005, 1.0), row(0.104, 0.101, y + 0.034, 0.3), row(0.087, 0.085, y + 0.052, 0.0), row(0.074, 0.072, y + 0.030, 0.0)];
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

/// From the heel to the toe, how wide half of a shoe is and how high.
const UPPER: [(f32, f32, f32); 7] = [(0.069, 0.026, -0.016), (0.056, 0.043, 0.004), (0.010, 0.046, 0.010), (-0.050, 0.047, -0.006), (-0.115, 0.050, -0.030), (-0.170, 0.043, -0.040), (-0.198, 0.022, -0.050)];

/// As long and wide as those of `parts::SOLES`, for the footprints.
pub fn shoe(m: &mut Shape, color: Rgb, sole: Rgb) {
    last(m, &UPPER.map(|(z, wide, high)| (z, wide, -0.070, high)), 10, color);
    // A flat one that stands out a little.
    let around = |y: f32| -> Vec<Vec3> {
        let half = [(0.072, 0.0), (0.071, 0.028), (0.056, 0.047), (0.0, 0.049), (-0.060, 0.050), (-0.120, 0.053), (-0.172, 0.046), (-0.200, 0.026), (-0.205, 0.0)];
        // From the heel along the right to the toe, and back on the left.
        half.iter().map(|&(z, x)| v(x, y, z)).chain(half.iter().rev().skip(1).map(|&(z, x)| v(-x, y, z))).collect()
    };
    let (low, high) = (around(-0.080), around(-0.060));
    m.skin(&[low.clone(), high.clone()], |_, _| Some(sole));
    for i in 0..low.len() - 1 {
        m.tri(low[i + 1], low[i], v(0.0, -0.080, -0.060), sole);
        m.tri(high[i], high[i + 1], v(0.0, -0.060, -0.060), sole);
    }
}

/// A band over a shoe, between two places from the heel to the toe, this far above it.
pub fn strap(m: &mut Shape, (back, front): (f32, f32), out: f32, color: Rgb) {
    let at = |z: f32| {
        let i = UPPER.windows(2).position(|p| z >= p[1].0).unwrap_or(UPPER.len() - 2);
        let (a, b) = (UPPER[i], UPPER[i + 1]);
        let t = (z - a.0) / (b.0 - a.0);
        (z, a.1.lerp(b.1, t) + out, -0.066, a.2.lerp(b.2, t) + out)
    };
    last(m, &[at(back), at((back + front) / 2.0), at(front)], 10, color);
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
