//! The Dogleg, the legendary car of Midnight Spiral: a wide, low drift car with a big
//! wing and a light underneath that shows from far away. A dogleg is a golf hole that
//! goes round a corner.

use std::f32::consts::PI;

use bevy::prelude::*;

use crate::{
    art::{Rgb, Shape, Surface},
    bodywork::{Hull, RUBBER, SEAL, Top, lamp, mirror_from, v},
    legends::{Underglow, accent, tubes},
    lettering::Face,
    livery,
    scene::{CHROME, DARK, LAMP, PAINT, TAIL},
};

pub const PEARL: Rgb = 0xF3F1FF;
pub const LIGHT: Underglow = Underglow { half: (0.94, 2.24), colors: [GLOW, 0xE4FFA0] };
/// Nothing else on the road is this color.
const GLOW: Rgb = 0xB9F53C;
/// Its second color and its light, in its own paint.
pub const OWN: [Rgb; 2] = [GLOW, GLOW];

pub const HULL: Hull = Hull {
    half: (0.94, 2.24),
    sill: 0.17,
    belt: &[(-2.24, 0.60), (-1.9, 0.70), (-1.40, 0.83), (-0.85, 0.82), (0.9, 0.84), (1.40, 0.87), (2.0, 0.90), (2.24, 0.87)],
    crown: 0.035,
    corners: (0.26, 0.20),
    arches: [(-1.395, 0.42), (1.395, 0.43)],
    axle: 0.35,
    flare: 0.085,
    hole: Some((0.80, -0.62, 1.45)),
    bed: None,
};

pub fn top(open: bool) -> Top {
    Top { y: (0.835, 1.27), low: (0.83, -0.66, 1.62), high: (0.64, 0.08, 0.86), posts: &[0.30], open }
}

pub fn body(paint: Rgb) -> Shape {
    let hull = &HULL;
    let mut m = hull.build(paint);
    let &[second, light] = accent(paint, &OWN);
    // The lower half dips into the color of the light.
    hull.panel(&mut m, (-0.55, 0.62), (0.05, 0.38), second);
    m.surface(Surface::Lit);
    for z in [-0.55, 0.62] {
        hull.seam(&mut m, z, (0.05, 1.0));
    }
    m.cube(hull.on_side(0.44, 0.84) + Vec3::X * 0.012, v(0.03, 0.03, 0.15), SEAL);
    // Bumpers, a chin and skirts that nearly touch the road.
    m.surface(Surface::Paint);
    hull.band(&mut m, (0.34, 0.468), 0.05, |z| z < -1.95, paint);
    hull.band(&mut m, (0.34, 0.52), 0.05, |z| z > 1.95, paint);
    m.surface(Surface::Lit);
    hull.band(&mut m, (0.13, 0.27), 0.10, |z| z < -1.95, RUBBER);
    hull.band(&mut m, (0.17, 0.30), 0.05, |z| z > 1.95, RUBBER);
    hull.band(&mut m, (0.13, 0.20), 0.05, |z| z.abs() < 0.9, RUBBER);
    // On the metal, which is higher than the door in here.
    mirror_from(&mut m, v(0.835, 0.82, -0.38), v(0.90, 0.90, -0.38), DARK);
    // Slim lamps under the edge of the bonnet, in a dark strip that goes round the corners.
    hull.band(&mut m, (0.472, 0.592), 0.022, |z| z < -2.04, RUBBER);
    lamp(&mut m, v(0.745, 0.532, -2.225), 0.043, true, LAMP);
    lamp(&mut m, v(0.615, 0.532, -2.232), 0.043, true, LAMP);
    m.glowing();
    m.cube(v(0.495, 0.532, -2.235), v(0.10, 0.045, 0.05), light);
    m.surface(Surface::Lit);
    top(true).roof(&mut m, paint);
    m.surface(Surface::Lit);
    // The legs of the wing.
    m.block_at(0.52, (0.86, 1.22), (0.025, 1.90, 2.12), (0.02, 2.02, 2.20), SEAL);
    m.mirrored();
    hull.underneath(&mut m, v(0.56, 0.27, 2.4), false);

    // One pipe the size of a hole in the green.
    let mut pipe = Shape::new();
    pipe.lathe(Vec3::ZERO, &[(0.075, 0.0), (0.08, 0.2), (0.06, 0.2), (0.058, 0.02), (0.0, 0.02)], 14, |i| if i < 2 { CHROME } else { RUBBER });
    m.add(&pipe, Transform::from_xyz(0.56, 0.27, 2.10).with_rotation(Quat::from_rotation_x(PI / 2.0)));
    // A dark bonnet with two vents.
    for i in -4..4 {
        hull.stripe(&mut m, (i as f32 * 0.13, (i + 1) as f32 * 0.13), (-2.10, -0.72), DARK);
    }
    for x in [-0.27, 0.27] {
        m.block_at(x, (0.80, 0.885), (0.15, -1.52, -1.10), (0.13, -1.50, -1.16), RUBBER);
    }
    vents(&mut m, paint);
    // The mouth, with the cooler behind it.
    m.cube(v(0.0, 0.37, -2.27), v(1.02, 0.17, 0.05), RUBBER);
    for y in [0.33, 0.37, 0.41] {
        m.cube(v(0.0, y, -2.30), v(0.94, 0.014, 0.01), CHROME);
    }
    // The tail, with four round lamps.
    m.cube(v(0.0, 0.71, 2.225), v(1.50, 0.17, 0.05), RUBBER);
    for x in [-0.62, -0.42, 0.42, 0.62] {
        lamp(&mut m, v(x, 0.71, 2.25), 0.062, false, TAIL);
    }
    m.surface(Surface::Lit);
    crate::plate::pocket(&mut m, crate::plate::place(sim::CarKind::Dogleg), RUBBER);
    // The wing.
    m.cube(v(0.0, 1.235, 2.10), v(1.72, 0.035, 0.34), DARK);
    m.cube(v(0.0, 1.262, 2.26), v(1.725, 0.05, 0.03), second);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.87, 1.22, 2.10), v(0.025, 0.17, 0.40), paint);
    }
    // The name fills the lower half of the door, and its number is on the ends of the wing.
    hull.wear(&mut m, &livery::line(Face::Kanit, "DOGLEG", 0.145, 0.98, livery::ink(second, DARK, PAINT)), (0.315, 0.035), livery::WORDS);
    let number = livery::line(Face::Kanit, "18", 0.105, 0.3, livery::ink(paint, DARK, PAINT));
    livery::sides(&mut m, &number, (1.22, 2.10), 0.004, |_, _| 0.8825);
    for x in [-0.42, 0.12] {
        m.rod(v(x, 0.87, -0.68), v(x + 0.36, 0.92, -0.55), 0.009, 4, RUBBER);
    }
    // Under the skirts.
    tubes(&mut m, &if light == GLOW { LIGHT } else { Underglow { colors: [light, crate::trim::mix(light, 0xFFFFFF, 0.5)], ..LIGHT } }, 0.137);
    m
}

/// Over the front wheels, where it lets out the hot air of the brakes: slats in its own paint in a dark opening. Each
/// rises to the rear, but so little that the gaps show from the front as well.
fn vents(m: &mut Shape, paint: Rgb) {
    const SLATS: i32 = 4;
    const STEP: f32 = 0.115;
    const FRONT: f32 = -1.64;
    let (inner, outer) = (0.570, 0.800);
    m.surface(Surface::Lit);
    for side in [-1.0f32, 1.0] {
        let across = if side > 0.0 { (inner, outer) } else { (-outer, -inner) };
        HULL.stripe(m, across, (FRONT, FRONT + SLATS as f32 * STEP + 0.045), RUBBER);
        m.surface(Surface::Paint);
        for i in 0..SLATS {
            let z = FRONT + i as f32 * STEP;
            let p = |x: f32, z: f32, up: f32| v(side * x, HULL.top(x, z) + up, z);
            let (a, b) = (inner + 0.018, outer - 0.018);
            let (from, to) = (z + 0.045, z + STEP);
            let corners = [p(a, from, 0.011), p(b, from, 0.011), p(b, to, 0.022), p(a, to, 0.022)];
            let feet = corners.map(|c| c - Vec3::Y * 0.030);
            let mut face = |mut q: [Vec3; 4], color: Rgb| {
                if side < 0.0 {
                    q.reverse();
                }
                m.quad(q[0], q[1], q[2], q[3], color);
            };
            face([corners[3], corners[2], corners[1], corners[0]], paint);
            face([feet[3], feet[2], corners[2], corners[3]], RUBBER);
            face([feet[1], feet[0], corners[0], corners[1]], paint);
            face([feet[2], feet[1], corners[1], corners[2]], paint);
            face([feet[0], feet[3], corners[3], corners[0]], paint);
        }
        m.surface(Surface::Lit);
    }
}
