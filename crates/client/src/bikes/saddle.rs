//! What only the rider sees: the dial from close up, both hands, and the small things next to them that are too fine to
//! be drawn for everybody else on the road.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    art::{Rgb, Shape},
    bodywork::{SEAL, v},
    garage::gauge_angle,
    panels::{craft::{arc, key, plate, round, tell, turned}, shade},
    scene::{ACCENT, CHROME, DARK, PAINT},
    signs::{Face, write},
};

const FACE: Rgb = 0x1B1530;
/// Serious, but no tail light.
const HOT: Rgb = 0xE0533A;

/// What is different from one to the other: the radius of the dial, its rim and its letters, where the switches are on
/// the right side, and the color of those.
fn look(kind: CarKind) -> (f32, Rgb, Face, Vec3, Rgb) {
    match kind {
        CarKind::Cruiser => (0.066, CHROME, Face::Slab, v(0.338, 1.142, -0.250), CHROME),
        CarKind::Rocket => (0.054, 0x4A4568, Face::Kanit, v(0.186, 0.9115, -0.380), 0x35304E),
        CarKind::DirtBike => (0.046, 0x4A4568, Face::Road, v(0.238, 1.2145, -0.321), 0x35304E),
        _ => (0.056, CHROME, Face::Deco, v(0.202, 1.048, -0.358), PAINT),
    }
}

/// How far the dial goes up from its middle, with what is around it.
pub fn reach(kind: CarKind) -> f32 {
    if kind == CarKind::Rocket { 0.082 } else { look(kind).0 * 1.19 }
}

/// The dial, in the bike's own space.
pub fn clock(kind: CarKind, (at, up): (Vec3, f32)) -> Shape {
    let (r, rim, font, ..) = look(kind);
    let (mut m, mut it) = (Shape::new(), Shape::new());
    it.indoors();
    if kind == CarKind::Rocket {
        // Set into the nose, not on a stick.
        plate(&mut it, -Vec3::Z * 0.016, (Vec2::new(0.104, 0.070), 0.034), 0.014, 0.005, 0x35304E);
    }
    dial(&mut it, r, rim, font);
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-up)));
    m
}

/// What is next to both hands, for handlebars that point straight ahead.
pub fn switches(kind: CarKind) -> Shape {
    let mut m = Shape::new();
    m.indoors();
    let (.., switches, case) = look(kind);
    for side in [-1.0f32, 1.0] {
        let mut box_ = Shape::new();
        box_.indoors();
        plate(&mut box_, -Vec3::Z * 0.018, (Vec2::new(0.021, 0.017), 0.007), 0.038, 0.005, case);
        // To blink and to honk on one side, to stop the engine on the other.
        if side < 0.0 {
            key(&mut box_, v(-0.007, 0.0, 0.019), (0.014, 0.020), DARK, Some(ACCENT));
            key(&mut box_, v(0.010, 0.0, 0.019), (0.012, 0.012), ACCENT, None);
        } else {
            key(&mut box_, v(0.0, 0.0, 0.019), (0.024, 0.017), HOT, None);
        }
        let place = switches * v(side, 1.0, 1.0);
        m.add(&box_, Transform::from_translation(place).with_rotation(Quat::from_rotation_x(-0.75)));
        // Cables run ahead and down, or along handlebars that are too long for that, and never over the dial.
        let (bend, end) = if kind == CarKind::Cruiser {
            (v(side * 0.236, 1.146, -0.462), v(side * 0.088, 1.074, -0.548))
        } else {
            (place + v(-side * 0.040, 0.004, -0.060), v(side * 0.050, place.y - 0.055, place.z - 0.085))
        };
        m.rod(place + v(-side * 0.006, -0.004, -0.014), bend, 0.0046, 6, SEAL).rod(bend, end, 0.0046, 6, SEAL);
        m.sphere(bend, Vec3::splat(0.0047), (4, 6), |_, _| SEAL);
    }
    m
}

/// One of the hands themselves.
pub fn hold(grip: Vec3, side: f32, color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.indoors();
    hand(&mut m, grip * v(side, 1.0, 1.0), side, color);
    m
}

/// Over the plain one that everybody sees: a deep rim, marks to read at a glance, and a cap on the needle.
fn dial(m: &mut Shape, r: f32, rim: Rgb, font: Face) {
    turned(m, Vec3::ZERO, &[(r * 1.17, -0.006), (r * 1.19, 0.010), (r * 1.13, 0.017), (r * 1.04, 0.017), (r * 1.01, 0.0073)], 32, |i| match i {
        1 => shade(rim, 1.14),
        3 => shade(rim, 0.55),
        _ => rim,
    });
    m.glowing();
    round(m, Vec3::Z * 0.0074, r * 1.02, FACE);
    let from_x = |share: f32| gauge_angle(share) + FRAC_PI_2;
    let far = r * 0.95;
    arc(m, Vec3::Z * 0.0083, (far - r * 0.03, far), (from_x(0.84), from_x(0.0)), 24, PAINT);
    arc(m, Vec3::Z * 0.0083, (far - r * 0.10, far), (from_x(1.0), from_x(0.855)), 6, HOT);
    for i in 0..=16 {
        let (share, long) = (i as f32 / 16.0, i % 4 == 0);
        let (wide, high) = if long { (r * 0.11, r * 0.24) } else if i % 2 == 0 { (r * 0.075, r * 0.16) } else { (r * 0.05, r * 0.10) };
        let mut mark = Shape::new();
        let (a, b) = (far - high, far);
        mark.glowing().quad(v(-wide / 2.0, a, 0.0), v(wide / 2.0, a, 0.0), v(wide / 2.0, b, 0.0), v(-wide / 2.0, b, 0.0), if share > 0.85 { HOT } else { PAINT });
        m.add(&mark, Transform::from_xyz(0.0, 0.0, 0.0091).with_rotation(Quat::from_rotation_z(gauge_angle(share))));
    }
    write(m, font, "SPEED", v(0.0, -r * 0.56, 0.0084), r * 0.27, r * 0.76, PAINT);
    m.indoors();
    for (x, color) in [(-0.20, 0x4FB878), (0.20, 0x4FA8F0)] {
        tell(m, v(x * r, -r * 0.84, 0.0074), r * 0.065, color);
    }
    // `scene` turns the needle under this.
    turned(m, Vec3::Z * 0.0104, &[(r * 0.17, 0.0), (r * 0.16, 0.003), (0.0, 0.0045)], 16, |_| ACCENT);
}

/// Closed around a grip that runs across: knuckles above, four fingers ahead of it, and the thumb below on the inside.
fn hand(m: &mut Shape, at: Vec3, side: f32, color: Rgb) {
    let p = |x: f32, y: f32, z: f32| at + v(side * x, y, z);
    let soft = |m: &mut Shape, middle: Vec3, half: Vec3, detail: (usize, usize), color: Rgb| {
        let mut it = Shape::new();
        it.indoors().sphere(Vec3::ZERO, half, detail, |_, _| color);
        it.bend(0, |p| p / (half * half));
        m.add(&it, Transform::from_translation(middle));
    };
    soft(m, p(0.0, 0.013, 0.008), v(0.047, 0.031, 0.043), (7, 12), color);
    for i in 0..4 {
        let x = (1.5 - i as f32) * 0.0215;
        let tone = if i % 2 == 0 { color } else { shade(color, 0.88) };
        soft(m, p(x, 0.024, -0.026), v(0.0112, 0.0125, 0.0150), (5, 8), tone);
        soft(m, p(x, 0.002, -0.036), v(0.0108, 0.0250, 0.0150), (5, 8), tone);
    }
    let (root, tip) = (p(-0.034, 0.012, 0.010), p(-0.060, -0.004, -0.010));
    m.rod(root, tip, 0.0115, 8, color);
    soft(m, tip, Vec3::splat(0.0118), (5, 8), color);
}
