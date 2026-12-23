//! The Shot Caller, the legendary car of the Rough Side: a long convertible with more
//! coats of paint than the block has windows, that hops on its hydraulics.

use super::*;
use crate::{
    bodywork::{Hull, lamp, mirror},
    rough::crew,
    scene::{DARK, GLASS, LAMP, PAINT, TAIL},
};

const EMERALD: Rgb = 0x12876A;
const GOLD: Rgb = 0xE8B23A;
const CREAM: Rgb = 0xFFF1D6;
/// The club's cars glow lime, cyan and violet. Nobody else gets gold.
const GLOW: Rgb = 0xFFC23C;
pub const LIGHT: Underglow = Underglow { half: (0.96, 2.66), colors: [GLOW, 0x9A6A24, 0xFFE9A8] };

const HULL: Hull = Hull {
    half: (0.96, 2.68),
    sill: 0.17,
    belt: &[(-2.68, 0.72), (-2.4, 0.79), (-0.9, 0.83), (0.9, 0.84), (2.1, 0.88), (2.68, 0.84)],
    crown: 0.03,
    corners: (0.14, 0.12),
    arches: [(-1.70, 0.36), (1.60, 0.34)],
    axle: 0.31,
    flare: 0.0,
    hole: Some((0.80, -0.55, 1.40)),
    bed: None,
};

pub fn make() -> Make {
    Make {
        paint: EMERALD,
        fit: Fit {
            front: (0.84, -1.70, 0.32),
            exhaust: v(0.62, 0.24, 2.85),
            camera: (2.35, 7.1),
            eye: v(-0.38, 1.10, 0.36),
            hood: v(0.0, 1.16, -0.75),
        },
        rear: (0.84, 1.60, 0.32, 0.20),
        hollow: (0.80, -0.55, 1.40),
        room: (0.30, 0.83, 1.45, 0.82),
        plate: v(0.0, 0.50, 2.80),
        mirror: v(1.00, 0.96, -0.378),
        open: true,
        body,
        wheel: |radius, _, side| crew::wires(Vec3::ZERO, radius, side),
    }
}

fn body(paint: Rgb) -> Shape {
    let hull = &HULL;
    let mut m = hull.build(paint);
    // Gold leaf along the sides, with diamonds in it.
    hull.panel(&mut m, (-1.25, 1.20), (0.66, 0.80), GOLD);
    for i in 0..9 {
        let z = -1.10 + i as f32 * 0.28;
        let p = |dz: f32, t: f32| hull.on_side(z + dz, t) + Vec3::X * 0.014;
        m.quad(p(0.0, 0.67), p(-0.10, 0.73), p(0.0, 0.79), p(0.10, 0.73), if i % 2 == 0 { paint } else { CREAM });
    }
    for z in [-0.58, 0.72] {
        hull.seam(&mut m, z, (0.05, 1.0));
    }
    m.cube(hull.on_side(0.52, 0.90) + Vec3::X * 0.010, v(0.03, 0.025, 0.16), CHROME);
    hull.band(&mut m, (0.185, 0.25), 0.020, |z| z.abs() < 1.15, CHROME);
    hull.band(&mut m, (0.32, 0.48), 0.085, |z| z.abs() > 2.45, CHROME);
    mirror(&mut m, v(0.90, 0.93, -0.44), 0xE8E2F0);
    for x in [0.52, 0.76] {
        lamp(&mut m, v(x, 0.61, -2.675), 0.078, true, LAMP);
    }
    // Fins, each with two lamps like bullets.
    m.surface(Surface::Paint);
    m.block_at(0.86, (0.80, 1.06), (0.055, 1.55, 2.68), (0.025, 2.38, 2.72), paint);
    m.surface(Surface::Lit);
    m.rod(v(0.86, 0.90, 1.75), v(0.86, 1.065, 2.42), 0.014, 5, CHROME);
    for y in [0.78, 0.93] {
        lamp(&mut m, v(0.86, y, 2.72), 0.055, false, TAIL);
    }
    // The windscreen stands up straight in a chrome frame.
    let (foot, head) = (v(0.82, 0.83, -0.56), v(0.74, 1.24, -0.28));
    m.surface(Surface::Glass);
    m.quad(v(foot.x, foot.y, foot.z), v(0.0, foot.y + 0.02, foot.z - 0.06), v(0.0, head.y, head.z - 0.04), head, GLASS);
    m.surface(Surface::Lit);
    m.rod(foot, head, 0.022, 7, CHROME);
    m.rod(head, v(0.0, head.y, head.z - 0.04), 0.022, 7, CHROME);
    // The roof, folded away behind the seats, and the reason for the noise.
    m.block_at(0.0, (0.84, 0.95), (0.80, 1.42, 1.78), (0.74, 1.46, 1.74), CREAM);
    let mut cone = Shape::new();
    cone.lathe(Vec3::ZERO, &[(0.15, 0.0), (0.14, 0.025), (0.12, 0.02), (0.05, -0.03), (0.0, 0.0)], 16, |i| if i < 2 { GOLD } else { RUBBER });
    m.block_at(0.44, (0.95, 1.20), (0.24, 1.46, 1.72), (0.22, 1.50, 1.70), DARK);
    m.add(&cone, Transform::from_xyz(0.44, 1.075, 1.725).with_rotation(Quat::from_rotation_x(PI / 2.0 - 0.08)));
    m.rod(v(0.62, 0.24, 2.52), v(0.62, 0.24, 2.80), 0.045, 9, CHROME);
    m.mirrored();

    m.cube(v(0.0, 0.61, -2.66), v(0.80, 0.16, 0.05), RUBBER);
    for i in 0..13 {
        m.cube(v(-0.37 + i as f32 * 0.062, 0.61, -2.69), v(0.02, 0.15, 0.015), CHROME);
    }
    m.cube(v(0.0, 0.50, 2.70), v(0.56, 0.18, 0.16), SEAL);
    // Gold leaf on the bonnet: a flag on a green.
    for x in [-0.44, 0.30] {
        hull.stripe(&mut m, (x, x + 0.14), (-2.45, -0.70), GOLD);
    }
    let lid = |x: f32, z: f32| v(x, curve(hull.belt, z) + 0.045, z);
    m.rod(lid(0.0, -0.95), lid(0.0, -1.95), 0.014, 4, CREAM);
    m.tri(lid(0.0, -1.95), lid(0.0, -1.55), lid(0.24, -1.75), GOLD);
    m.tri(lid(0.24, -1.75), lid(0.0, -1.55), lid(0.0, -1.95), GOLD);
    // A crown on the nose, because of course.
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU;
        let foot = v(a.sin() * 0.045, 0.80, -2.52 + a.cos() * 0.045);
        m.rod(foot, foot + v(a.sin() * 0.02, 0.09, a.cos() * 0.02), 0.012, 4, GOLD);
    }
    m.lathe(v(0.0, 0.79, -2.52), &[(0.06, 0.0), (0.06, 0.03), (0.0, 0.03)], 10, |_| GOLD);
    // The spare wheel, dressed up, leans on the boot.
    let mut spare = Shape::new();
    spare.lathe(Vec3::ZERO, &[(0.0, -0.07), (0.29, -0.07), (0.30, 0.03), (0.24, 0.08), (0.10, 0.09), (0.0, 0.10)], 20, |i| {
        [CREAM, CREAM, GOLD, paint, GOLD][i.min(4)]
    });
    m.add(&spare, Transform::from_xyz(0.0, 0.94, 2.50).with_rotation(Quat::from_rotation_x(1.15)));
    // Two golf balls where others hang dice.
    for (x, y) in [(-0.05, 1.05), (0.06, 1.01)] {
        m.rod(v(0.0, 1.23, -0.29), v(x, y, -0.27), 0.005, 3, PAINT);
        m.sphere(v(x, y, -0.27), Vec3::splat(0.045), (6, 9), |i, j| if (i + j) % 2 == 0 { PAINT } else { 0xD8D2E4 });
    }
    for side in [-1.0, 1.0] {
        m.rod(v(side * 0.80, 0.86, 2.20), v(side * 0.92, 1.75, 2.55), 0.007, 4, CHROME);
        m.sphere(v(side * 0.92, 1.75, 2.55), Vec3::splat(0.035), (5, 7), |_, _| GOLD);
    }
    on_both_sides(&mut m, "SHOT CALLER", 0.135, (0.962, 0.40, -0.05), CREAM);
    tubes(&mut m, &LIGHT);
    m
}
