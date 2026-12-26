//! What works in the quarry. All of it is yellow, and none of it is in a hurry. Forward is -z.

use bevy::prelude::*;
use sim::{Kind, quarry::LOADS};

use super::{CREAM, DARK, ORANGE, v};
use crate::{
    art::{Rgb, Shape, Surface},
    bodywork,
    lettering::{Face, letters, letters_in},
    scene::{CHROME, TAIL},
    steel::{hazard, pin, slab},
};

const YELLOW: Rgb = 0xF6B62C;
const SHADE: Rgb = 0xD98F1F;
const GLASS: Rgb = 0x3D6E8C;
const STEEL: Rgb = 0x6E6A7C;
const STONE: Rgb = 0xF0DCB4;

/// A tire as tall as a car, with lugs that dig in.
fn tire(m: &mut Shape, center: Vec3, width: f32, side: f32) {
    let r = 1.15;
    m.add(&bodywork::steel(center, r - 0.09, width, side, (YELLOW, SHADE)), Transform::IDENTITY);
    for i in 0..16 {
        let a = i as f32 / 16.0 * std::f32::consts::TAU;
        let mut lug = Shape::new();
        // Every other one from the other side.
        let x = if i % 2 == 0 { 0.2 } else { -0.2 };
        lug.block_at(x * width, (r - 0.2, r), (width * 0.29, -0.15, 0.15), (width * 0.27, -0.10, 0.10), 0x2E2743);
        m.add(&lug, Transform::from_translation(center).with_rotation(Quat::from_rotation_x(a)));
    }
}

/// What one only sees of a truck that drives beside the road: what it stands on, climbs with and lifts with.
fn fittings(m: &mut Shape, sides: f32) {
    let (w, _, l) = Kind::Dumper.size();
    // The axle at the back, and lamps beside the sign.
    pin(m, v(0.0, 1.15, l - 1.95), 0.32, 1.3, 10, STEEL);
    m.blob(v(0.0, 1.15, l - 1.95), Vec3::splat(0.55), 0.0, 1, STEEL);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 1.78, 1.42, l - 0.12), v(0.5, 0.44, 0.2), DARK);
        m.glowing().cube(v(side * 1.86, 1.46, l - 0.02), v(0.24, 0.28, 0.06), TAIL);
        m.cube(v(side * 1.64, 1.46, l - 0.02), v(0.13, 0.28, 0.06), 0xFFB040).lit();
        // Flaps that keep the stones off whoever is behind.
        m.cube(v(side * 1.55, 0.86, l - 0.62), v(1.15, 0.7, 0.05), DARK);
        // The cylinders that tip the bed.
        let (a, b) = (v(side * 1.12, 1.05, -0.9), v(side * 1.34, 1.98, 1.15));
        m.rod(a, a.lerp(b, 0.62), 0.17, 9, DARK);
        m.rod(a.lerp(b, 0.6), b, 0.10, 8, CHROME);
        pin(m, a, 0.2, 0.24, 9, STEEL);
        // Big lamps in dark boxes, and mirrors.
        m.cube(v(side * 1.75, 2.25, -l + 0.19), v(0.68, 0.40, 0.12), DARK);
        m.rod(v(side * 2.0, 2.65, -l + 0.42), v(side * 2.08, 3.2, -l + 0.36), 0.04, 5, DARK);
        m.cube(v(side * 2.05, 3.4, -l + 0.36), v(0.26, 0.56, 0.09), DARK);
        // The number, on the slope of the bed.
        let lean = (0.65_f32 / (sides - 1.75)).atan();
        let mut number = Shape::new();
        letters_in(&mut number, Face::Stencil, "19", 1.25, DARK);
        let turn = Quat::from_rotation_z(-side * lean) * Quat::from_rotation_y(side * std::f32::consts::FRAC_PI_2);
        m.add(&number, Transform::from_xyz(side * (1.55 + 0.65 * 0.52 + 0.03), 1.75 + (sides - 1.75) * 0.52, 0.55).with_rotation(turn));
    }
    // A tank on the left, a box for tools on the right.
    let mut tank = Shape::new();
    tank.lathe(Vec3::ZERO, &[(0.0, -0.78), (0.36, -0.78), (0.44, -0.68), (0.44, 0.68), (0.36, 0.78), (0.0, 0.78)], 12, |i| if i == 2 { YELLOW } else { SHADE });
    m.add(&tank, Transform::from_xyz(-1.45, 0.98, -0.95).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    for z in [-1.35, -0.55] {
        m.cube(v(-1.45, 0.98, z), v(0.94, 0.94, 0.07), DARK);
    }
    m.cube(v(1.5, 1.0, -0.95), v(0.7, 0.8, 1.45), SHADE);
    for z in [-1.28, -0.62] {
        m.cube(v(1.86, 1.0, z), v(0.05, 0.62, 0.56), YELLOW);
        m.cube(v(1.90, 1.12, z), v(0.04, 0.06, 0.2), DARK);
    }
    // Stairs up across the grille, with a rail, as on the real ones.
    let (foot, top) = (v(1.72, 0.72, -l + 0.06), v(0.32, 2.62, -l + 0.06));
    for z in [0.0, 0.30] {
        m.rod(foot + Vec3::Z * z, top + Vec3::Z * z, 0.05, 5, DARK);
    }
    for i in 0..7 {
        let c = foot.lerp(top, (i as f32 + 0.6) / 7.0);
        m.cube(c + Vec3::Z * 0.15, v(0.44, 0.06, 0.30), CREAM);
    }
    let up = Vec3::Y * 0.75;
    m.rod(foot + up, top + up, 0.035, 5, DARK);
    for t in [0.0, 0.5, 1.0] {
        m.rod(foot.lerp(top, t), foot.lerp(top, t) + up, 0.035, 5, DARK);
    }
    m.rod(v(0.1, 3.0, -l + 0.32), v(1.95, 3.0, -l + 0.32), 0.035, 4, DARK);
    for y in [3.0, 3.4] {
        m.rod(v(1.95, y, -l + 0.32), v(2.05, y, -l + 2.2), 0.035, 4, DARK);
    }
    // Where it breathes in, and where it breathes out.
    for x in [1.05, 1.62] {
        m.lathe(v(x, 2.65, -l + 1.15), &[(0.23, 0.0), (0.23, 0.66), (0.26, 0.68), (0.26, 0.80), (0.12, 0.88), (0.0, 0.88)], 10, |i| if i == 0 { CREAM } else { DARK });
    }
    m.rod(v(0.35, 2.65, -l + 2.2), v(0.35, 4.3, -l + 2.2), 0.12, 9, CHROME);
    m.rod(v(0.35, 2.75, -l + 2.2), v(0.35, 3.6, -l + 2.2), 0.17, 9, DARK);
    // Doors and posts of the cab, and streaks on its glass.
    m.cube(v(-1.985, 2.95, -l + 1.5), v(0.05, 0.06, 0.24), CHROME);
    for x in [-1.42, -0.78] {
        let p = |y: f32, x: f32| v(x + (y - 3.1) * 0.25, y, -l + 0.515 + (y - 3.1) * 0.153);
        m.glowing().quad(p(3.18, x + 0.13), p(3.18, x), p(3.86, x), p(3.86, x + 0.13), 0xBFE4EE).lit();
    }
    for x in [-1.35, 1.35] {
        hazard(m, v(x, 0.85, -l + 0.045), std::f32::consts::PI, (1.2, 0.34));
    }
    // Bars that hold on to the rock guard over the cab.
    slab(m, 0.0, w * 0.9, &[(4.36, -l + 0.42), (4.36, -l + 0.26)], &[(4.50, -l + 0.42), (4.50, -l + 0.26)], DARK);
    m.glowing();
    for x in [-1.5, -0.5, 0.5, 1.5] {
        m.cube(v(x, 4.43, -l + 0.24), v(0.36, 0.16, 0.06), 0xFFF6DC);
    }
    m.lit();
}

/// Everything up to its bed, and the bed with sides this high. Those that only lie under a jump have plain wheels.
fn truck(sides: f32, parked: bool) -> Shape {
    let (w, _, l) = Kind::Dumper.size();
    let mut m = Shape::new();
    for side in [-1.0, 1.0] {
        for (center, width) in [(v(side * (w - 0.55), 1.15, -l + 1.75), 0.95), (v(side * (w - 0.65), 1.15, l - 1.95), 1.25)] {
            if parked { m.wheel(center, 1.15, width, YELLOW); } else { tire(&mut m, center, width, side) }
        }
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
    m.cube(v(0.0, 0.85, -l + 0.25), v(w * 1.9, 0.42, 0.38), SHADE);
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
        m.cube(v(x, 2.25, -l + 0.10), v(0.5, 0.26, 0.1), CREAM);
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
    let mut m = truck(4.05, false);
    fittings(&mut m, 4.05);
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
    let mut m = truck(LOADS - 0.08, true);
    m.block((LOADS - 0.9, LOADS), (w - 0.5, -l + 2.6, l - 0.2), (w - 0.1, -l + 2.6, l - 0.2), STONE);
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
