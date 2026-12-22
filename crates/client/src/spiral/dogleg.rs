//! The Dogleg, the legendary car of Midnight Spiral: a wide, low drift car with a big
//! wing and a light underneath that shows from far away. A dogleg is a golf hole that
//! goes round a corner.

use std::f32::consts::PI;

use bevy::prelude::*;

use crate::{
    art::{Rgb, Shape, Surface},
    bodywork::{Hull, RUBBER, SEAL, Top, grounded, lamp, mirror, v},
    lettering::letters,
    scene::{CHROME, DARK, LAMP, TAIL},
};

pub const PEARL: Rgb = 0xF3F1FF;
/// Nothing else on the road is this color.
pub const GLOW: Rgb = 0xB9F53C;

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
    // The lower half dips into the color of the light.
    hull.panel(&mut m, (-0.55, 0.62), (0.05, 0.38), GLOW);
    m.surface(Surface::Lit);
    for z in [-0.55, 0.62] {
        hull.seam(&mut m, z, (0.05, 1.0));
    }
    m.cube(hull.on_side(0.44, 0.84) + Vec3::X * 0.012, v(0.03, 0.03, 0.15), SEAL);
    // Bumpers, a chin and skirts that nearly touch the road.
    m.surface(Surface::Paint);
    hull.band(&mut m, (0.34, 0.52), 0.05, |z| z.abs() > 1.95, paint);
    m.surface(Surface::Lit);
    hull.band(&mut m, (0.13, 0.27), 0.10, |z| z < -1.95, RUBBER);
    hull.band(&mut m, (0.17, 0.30), 0.05, |z| z > 1.95, RUBBER);
    hull.band(&mut m, (0.13, 0.20), 0.05, |z| z.abs() < 0.9, RUBBER);
    mirror(&mut m, v(0.90, 0.93, -0.38), DARK);
    // Slim lamps that look sideways, like everything here.
    m.cube(v(0.62, 0.575, -2.235), v(0.52, 0.12, 0.05), RUBBER);
    lamp(&mut m, v(0.74, 0.575, -2.245), 0.05, true, LAMP);
    lamp(&mut m, v(0.58, 0.575, -2.255), 0.05, true, LAMP);
    m.glowing();
    m.cube(v(0.44, 0.575, -2.265), v(0.10, 0.05, 0.02), GLOW);
    m.surface(Surface::Lit);
    top(true).roof(&mut m, paint);
    m.surface(Surface::Lit);
    // The legs of the wing.
    m.block_at(0.52, (0.86, 1.22), (0.025, 1.90, 2.12), (0.02, 2.02, 2.20), SEAL);
    m.mirrored();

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
    m.cube(v(0.0, 0.53, 2.265), v(0.54, 0.17, 0.05), SEAL);
    // The wing.
    m.cube(v(0.0, 1.235, 2.10), v(1.72, 0.035, 0.34), DARK);
    m.cube(v(0.0, 1.262, 2.255), v(1.72, 0.05, 0.03), GLOW);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.87, 1.22, 2.10), v(0.025, 0.17, 0.40), paint);
    }
    for (text, size, y, z) in [("DOGLEG", 0.17, 0.545, 0.02), ("18", 0.17, 0.70, 1.93)] {
        let mut words = Shape::new();
        letters(&mut words, text, size, DARK);
        for side in [-1.0, 1.0] {
            let out = hull.on_side(z, 0.62).x + 0.014;
            m.add(&words, Transform::from_xyz(side * out, y, z).with_rotation(Quat::from_rotation_y(side * PI / 2.0)));
        }
    }
    for x in [-0.42, 0.12] {
        m.rod(v(x, 0.87, -0.68), v(x + 0.36, 0.92, -0.55), 0.009, 4, RUBBER);
    }
    grounded(&mut m, 0.93, 2.2);
    light(&mut m);
    m
}

/// The light underneath: a pool on the road with a hard edge, and the tubes it comes from.
fn light(m: &mut Shape) {
    m.glowing();
    let ring = |w: f32, l: f32, y: f32| Top::ring((w, -l, l), y, 0.45);
    let mut half = Shape::new();
    half.glowing();
    half.skin(&[ring(1.12, 2.37, 0.018), ring(0.80, 2.0, 0.018)], |_, _| Some(GLOW));
    half.skin(&[ring(1.21, 2.41, 0.015), ring(1.12, 2.37, 0.015)], |_, _| Some(0x5E8A3A));
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.93, 0.125, 0.0), v(0.04, 0.03, 1.8), 0xE4FFA0);
    }
    m.surface(Surface::Lit);
}

/// Dark windows, for when it drives by with somebody else in it.
pub fn shut(m: &mut Shape) {
    let mut half = Shape::new();
    top(false).sides(&mut half, DARK);
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
}

#[cfg(test)]
mod tests {
    use sim::CarKind;

    #[test]
    fn it_fits_the_size_the_rules_use() {
        let spec = CarKind::Dogleg.spec();
        let m = crate::rides::shape(sim::Kind::Legend(CarKind::Dogleg), 0);
        let (low, high) = m.bounds();
        assert!(high.x < spec.half_width + 0.28 && high.z < spec.half_length + 0.12 && low.z > -spec.half_length - 0.12, "{low} {high}");
        assert!(low.y > -0.01 && high.y < spec.height + 0.1 && m.triangles() < 45_000, "{low} {high}");
    }
}
