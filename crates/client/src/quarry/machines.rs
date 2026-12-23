//! What works in the quarry. All of it is yellow, and none of it is in a hurry. Forward is -z.

use bevy::prelude::*;
use sim::{Kind, quarry::LOADS};

use super::{CREAM, DARK, ORANGE, v};
use crate::{
    art::{Rgb, Shape, Surface},
    lettering::letters,
};

const YELLOW: Rgb = 0xF6B62C;
const SHADE: Rgb = 0xD98F1F;
const GLASS: Rgb = 0x3D6E8C;
const STEEL: Rgb = 0x6E6A7C;
const STONE: Rgb = 0xF0DCB4;

/// Everything up to its bed, and the bed with sides this high.
fn truck(sides: f32) -> Shape {
    let (w, _, l) = Kind::Dumper.size();
    let mut m = Shape::new();
    for side in [-1.0, 1.0] {
        m.wheel(v(side * (w - 0.55), 1.15, -l + 1.75), 1.15, 0.95, YELLOW);
        m.wheel(v(side * (w - 0.65), 1.15, l - 1.95), 1.15, 1.25, YELLOW);
    }
    // Frame, nose and the platform the driver sits on.
    m.cube(v(0.0, 1.25, 0.1), v(1.7, 0.7, l * 1.7), DARK);
    m.surface(Surface::Paint);
    m.block((1.0, 2.45), (1.35, -l + 0.12, -l + 2.4), (1.25, -l + 0.35, -l + 2.4), YELLOW);
    m.cube(v(0.0, 2.55, -l + 1.35), v(w * 2.0, 0.2, 2.3), YELLOW);
    m.lit();
    m.cube(v(0.0, 1.62, -l + 0.16), v(1.9, 1.0, 0.12), DARK);
    for i in 0..4 {
        m.cube(v(0.0, 1.28 + i as f32 * 0.23, -l + 0.08), v(1.8, 0.08, 0.06), SHADE);
    }
    m.cube(v(0.0, 0.85, -l + 0.2), v(w * 1.9, 0.42, 0.4), SHADE);
    // A small cab on the left of a very wide truck.
    m.block_at(-1.1, (2.65, 4.15), (0.85, -l + 0.5, -l + 2.3), (0.75, -l + 0.75, -l + 2.3), YELLOW);
    m.surface(Surface::Glass);
    m.quad(v(-1.78, 3.1, -l + 0.53), v(-0.42, 3.1, -l + 0.53), v(-0.48, 3.95, -l + 0.66), v(-1.72, 3.95, -l + 0.66), GLASS);
    m.quad(v(-0.42, 3.1, -l + 0.53), v(-1.78, 3.1, -l + 0.53), v(-1.72, 3.95, -l + 0.66), v(-0.48, 3.95, -l + 0.66), GLASS);
    for side in [-1.0f32, 1.0] {
        let x = |y: f32| -1.1 + side * (0.875 - (y - 2.65) * 0.0667);
        let p = |y: f32, z: f32| v(x(y), y, z);
        let q = [p(3.1, -l + 0.95), p(3.1, -l + 2.05), p(3.9, -l + 2.05), p(3.9, -l + 0.95)];
        if side < 0.0 { m.quad(q[0], q[1], q[2], q[3], GLASS) } else { m.quad(q[1], q[0], q[3], q[2], GLASS) };
    }
    m.lit();
    m.glowing();
    for x in [-1.75, 1.75] {
        m.cube(v(x, 2.25, -l + 0.16), v(0.5, 0.26, 0.1), CREAM);
    }
    m.lit();
    // The rail along the platform.
    for x in [0.1, 1.0, 1.95] {
        m.rod(v(x, 2.6, -l + 0.32), v(x, 3.4, -l + 0.32), 0.04, 4, DARK);
    }
    m.rod(v(0.1, 3.4, -l + 0.32), v(1.95, 3.4, -l + 0.32), 0.04, 4, DARK);
    // The bed: open at the top, lower at the back.
    let (front, back) = (-l + 2.55, l);
    m.surface(Surface::Paint);
    for side in [-1.0, 1.0] {
        let p = |x: f32, y: f32, z: f32| v(side * x, y, z);
        let outer = [p(1.55, 1.75, front + 0.5), p(1.55, 2.1, back), p(w, sides, back - 0.2), p(w, sides, front)];
        let inner = [p(1.4, 1.95, front + 0.5), p(1.4, 2.25, back), p(w - 0.16, sides, back - 0.2), p(w - 0.16, sides, front)];
        let quad = |m: &mut Shape, q: [Vec3; 4], out: bool, c: Rgb| {
            if out == (side > 0.0) { m.quad(q[1], q[0], q[3], q[2], c) } else { m.quad(q[0], q[1], q[2], q[3], c) };
        };
        quad(&mut m, outer, true, YELLOW);
        quad(&mut m, inner, false, SHADE);
        quad(&mut m, [outer[3], outer[2], inner[2], inner[3]], true, CREAM);
        quad(&mut m, [outer[1], inner[1], inner[2], outer[2]], true, SHADE);
        for i in 0..4 {
            let z = front + 0.9 + i as f32 * (back - front - 1.6) / 3.0;
            m.rod(p(1.62, 2.0, z), p(w + 0.03, sides - 0.1, z), 0.09, 4, SHADE);
        }
    }
    m.quad(v(-1.5, 2.0, back), v(1.5, 2.0, back), v(1.5, 1.85, front + 0.5), v(-1.5, 1.85, front + 0.5), SHADE);
    m.quad(v(1.5, 2.1, back), v(-1.5, 2.1, back), v(-1.5, 1.75, front + 0.5), v(1.5, 1.75, front + 0.5), DARK);
    m.block((1.8, sides - 0.05), (1.55, front + 0.3, front + 0.55), (w, front - 0.05, front + 0.2), YELLOW);
    m.lit();
    m
}

/// Stones in its bed, higher in the middle.
fn heap(m: &mut Shape, edge: f32, top: f32) {
    let (w, _, l) = Kind::Dumper.size();
    let (front, back) = (-l + 2.8, l - 0.35);
    m.block((edge - 0.7, edge), (w - 0.45, front, back), (w - 0.2, front, back), STONE);
    m.block((edge, top), (w - 0.25, front + 0.1, back - 0.1), (w * 0.45, front + 1.6, back - 1.9), STONE);
    for i in 0..5 {
        let r = |k: i32| super::rand(i, k + 60);
        m.blob(v((r(0) - 0.5) * 2.4, (edge + top) / 2.0, front + 1.0 + r(1) * (back - front - 2.0)), Vec3::splat(0.35 + r(2) * 0.25), 0.5, i, CREAM);
    }
}

/// On the haul road, with a roof of steel over the cab.
pub fn dumper() -> Shape {
    let (w, h, l) = Kind::Dumper.size();
    let mut m = truck(4.05);
    heap(&mut m, 3.95, h - 0.25);
    m.surface(Surface::Paint);
    m.block((4.5, 4.68), (w * 0.97, -l + 0.15, -l + 2.7), (w * 0.94, -l + 0.2, -l + 2.7), YELLOW);
    m.lit();
    for x in [-1.9, 1.9] {
        m.rod(v(x, 4.0, -l + 2.55), v(x, 4.55, -l + 2.4), 0.07, 4, SHADE);
    }
    // The back end is all that most people see of it.
    let mut back = Shape::new();
    back.cube(v(0.0, 0.0, -0.05), v(2.9, 0.62, 0.08), CREAM);
    letters(&mut back, "KEEP LEFT", 0.5, DARK);
    m.add(&back, Transform::from_xyz(0.0, 1.35, l + 0.02));
    m
}

/// Parked in a gap with a level load, right up to the next one: this is what one lands on.
pub fn parked() -> Shape {
    let (w, _, l) = Kind::Dumper.size();
    let mut m = truck(LOADS - 0.08);
    m.block((LOADS - 0.9, LOADS), (w - 0.5, -l + 2.6, l - 0.2), (w - 0.1, -l + 2.6, l - 0.2), STONE);
    m
}

/// The part of an excavator that stays where it is.
pub fn tracks() -> Shape {
    let mut m = Shape::new();
    for side in [-1.0, 1.0] {
        let x = side * 1.7;
        m.block_at(x, (0.0, 1.2), (0.42, -2.2, 2.2), (0.42, -2.7, 2.7), DARK);
        for i in 0..5 {
            m.wheel(v(x, 0.6, -1.8 + i as f32 * 0.9), 0.42, 0.95, STEEL);
        }
    }
    m.cube(v(0.0, 0.95, 0.0), v(2.8, 0.5, 2.2), STEEL);
    m.column(v(0.0, 1.1, 0.0), 0.35, (1.2, 1.2), 12, DARK);
    m
}

/// And the part that turns, around the y axis.
pub fn excavator() -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Paint);
    m.block((1.45, 2.9), (1.75, -1.6, 2.9), (1.7, -1.5, 2.75), YELLOW);
    m.block_at(-1.05, (2.9, 4.2), (0.65, -1.7, 0.4), (0.58, -1.4, 0.4), YELLOW);
    m.lit();
    m.cube(v(0.0, 2.1, 2.93), v(3.0, 0.9, 0.1), ORANGE);
    m.surface(Surface::Glass);
    m.quad(v(-0.5, 3.0, -1.7), v(-1.6, 3.0, -1.7), v(-1.55, 4.05, -1.46), v(-0.55, 4.05, -1.46), GLASS);
    m.lit();
    // Boom, stick and bucket.
    let beam = |m: &mut Shape, a: Vec3, b: Vec3, wide: f32, high: (f32, f32)| {
        let up = (b - a).cross(Vec3::X).normalize() * -1.0;
        let up = if up.y < 0.0 { -up } else { up };
        let x = Vec3::X * wide;
        let (p, q) = ([a - x, a + x, a + x + up * high.0, a - x + up * high.0], [b - x, b + x, b + x + up * high.1, b - x + up * high.1]);
        for i in 0..4 {
            let j = (i + 1) % 4;
            m.quad(p[j], p[i], q[i], q[j], YELLOW);
            m.quad(p[i], p[j], q[j], q[i], YELLOW);
        }
    };
    beam(&mut m, v(0.6, 2.6, -1.4), v(0.6, 6.6, -4.4), 0.3, (0.7, 0.9));
    beam(&mut m, v(0.6, 6.6, -4.4), v(0.6, 6.0, -7.6), 0.3, (0.9, 0.6));
    beam(&mut m, v(0.6, 6.4, -7.2), v(0.6, 2.2, -8.8), 0.24, (0.7, 0.4));
    m.rod(v(0.6, 3.4, -2.4), v(0.6, 6.2, -5.2), 0.12, 6, STEEL);
    m.rod(v(0.6, 7.2, -5.4), v(0.6, 6.9, -7.6), 0.11, 6, STEEL);
    m.block_at(0.6, (1.0, 2.4), (0.6, -9.3, -8.2), (0.75, -9.7, -8.0), SHADE);
    for i in 0..4 {
        m.cube(v(0.15 + i as f32 * 0.3, 0.9, -9.3), v(0.12, 0.4, 0.12), CREAM);
    }
    m
}

/// A belt from one end of a gap to the other, along z from 0 to `-long`. The stones on it are apart: see `shows`.
pub fn belt(long: f32) -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 0.42, -long / 2.0), v(3.0, 0.12, long), DARK);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 1.62, 0.42, -long / 2.0), v(0.22, 0.36, long), YELLOW);
    }
    let mut z = 1.5;
    while z < long {
        m.cube(v(0.0, 0.16, -z), v(2.6, 0.32, 0.3), STEEL);
        z += 6.0;
    }
    m
}

/// A tall silo with a belt up to it, seen from all over the quarry.
pub fn works() -> Shape {
    let mut m = Shape::new();
    for (x, z, r, h) in [(0.0, 0.0, 5.0, 22.0), (11.5, 1.0, 5.0, 18.0)] {
        m.lathe(v(x, 0.0, z), &[(r, -4.0), (r, h), (r * 0.25, h + 3.5), (0.0, h + 3.6)], 20, |i| if i == 0 { CREAM } else { ORANGE });
        m.lathe(v(x, 0.0, z), &[(r + 0.12, h * 0.62), (r + 0.12, h * 0.62 + 2.4)], 20, |_| ORANGE);
    }
    m.cube(v(5.8, 24.0, 0.5), v(7.0, 4.0, 5.0), 0xD9D3C6);
    m.block_at(5.8, (26.0, 27.6), (3.9, -2.4, 3.4), (3.9, 0.4, 0.6), ORANGE);
    let (a, b) = (v(5.8, 24.0, 3.0), v(5.8, 1.0, 46.0));
    for x in [-0.9, 0.9] {
        m.rod(a + Vec3::X * x, b + Vec3::X * x, 0.22, 4, DARK);
        m.rod(a + v(x, 1.4, 0.0), b + v(x, 1.4, 0.0), 0.16, 4, ORANGE);
    }
    for i in 1..5 {
        let p = a.lerp(b, i as f32 / 5.0);
        for x in [-1.6, 1.6] {
            m.rod(p, v(5.8 + x, -3.0, p.z), 0.16, 4, DARK);
        }
    }
    m.blob(v(5.8, 0.0, 50.0), v(11.0, 7.0, 10.0), 0.25, 5, STONE);
    m
}
