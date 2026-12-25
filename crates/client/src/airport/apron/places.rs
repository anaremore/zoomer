//! The buildings around the apron: gates, hangars, tanks, and where an engine is tried out. The front of all is +z.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::super::{AMBER, BLUE, CREAM, DARK, LAMP, MINT, ORANGE, STEEL, TAR, YELLOW, rand, slab, v};
use crate::{
    art::{Rgb, Shape},
    lettering::Face,
    place,
    signs::{arrow, fade, hazard, write},
};

/// Light from a room, as one sees it from out here at this hour.
const ROOM: Rgb = 0xF2CF8E;

/// A flat face that looks this way, in whichever order its corners come.
fn wall(m: &mut Shape, mut p: [Vec3; 4], way: Vec3, color: Rgb) {
    if (p[2] - p[0]).cross(p[3] - p[1]).dot(way) < 0.0 {
        p.reverse();
    }
    m.quad(p[0], p[1], p[2], p[3], color);
}

/// The pier with the gates, so long and 14 high, with people who wait in it.
pub fn pier(long: f32) -> Shape {
    let mut m = Shape::new();
    let half = long / 2.0;
    // Below are the doors for the luggage, and above everybody waits behind glass.
    m.cube(v(0.0, 2.4, -9.0), v(long, 4.8, 15.0), 0x8F9AB4);
    m.cube(v(0.0, 0.5, -1.4), v(long + 0.1, 1.0, 0.3), BLUE);
    let count = (long / 12.0) as i32;
    for i in 0..count {
        let x = -half + (i as f32 + 0.5) * long / count as f32;
        if i % 3 != 1 {
            m.cube(v(x, 2.0, -1.4), v(6.4, 3.6, 0.34), if i % 2 == 0 { YELLOW } else { MINT });
            for k in 0..3 {
                m.cube(v(x, 1.1 + k as f32, -1.2), v(6.4, 0.1, 0.1), DARK);
            }
        } else {
            m.glowing().cube(v(x, 2.0, -1.4), v(7.0, 2.6, 0.34), ROOM).lit();
        }
    }
    m.cube(v(0.0, 5.0, -7.5), v(long + 2.0, 0.7, 17.6), CREAM);
    m.cube(v(0.0, 8.0, -8.0), v(long, 5.4, 15.0), DARK);
    // The glass leans out towards the top.
    m.glowing();
    slab(&mut m, [v(-half, 5.4, 0.1), v(half, 5.4, 0.1), v(half, 10.6, 1.4), v(-half, 10.6, 1.4)], Vec3::NEG_Z * 0.5, ROOM);
    slab(&mut m, [v(0.1 - half, 9.0, 1.06), v(half - 0.1, 9.0, 1.06), v(half - 0.1, 10.52, 1.44), v(0.1 - half, 10.52, 1.44)], Vec3::NEG_Z * 0.3, 0xFFE7B4);
    m.lit();
    let posts = (long / 6.0) as i32;
    for i in 0..=posts {
        let x = -half + i as f32 * long / posts as f32;
        slab(&mut m, [v(x - 0.18, 5.3, 0.3), v(x + 0.18, 5.3, 0.3), v(x + 0.18, 10.7, 1.65), v(x - 0.18, 10.7, 1.65)], Vec3::NEG_Z * 0.4, BLUE);
    }
    for i in 0..(long / 3.0) as i32 {
        let r = rand(i, 77);
        if r > 0.42 {
            // Somebody who has been here for a while.
            let (x, tall) = (-half + 1.4 + i as f32 * 3.0 + r, 1.45 + 0.4 * rand(i, 78));
            m.block_at(x, (5.4, 5.4 + tall), (0.34, 0.3, 0.42), (0.26, 0.42, 0.54), 0x3A4668);
            m.rod(v(x, 5.35 + tall, 0.5), v(x, 5.9 + tall, 0.5), 0.2, 6, 0x3A4668);
        }
    }
    // A roof that swings up at the front.
    let edge = [(3.6f32, 11.6f32), (1.0, 11.0), (-6.0, 11.4), (-12.0, 12.6), (-17.0, 12.4)];
    for w in edge.windows(2) {
        let p = |x: f32, (z, y): (f32, f32), up: f32| v(x, y + up, z);
        let (a, b) = (half + 1.5, -half - 1.5);
        wall(&mut m, [p(b, w[0], 0.7), p(a, w[0], 0.7), p(a, w[1], 0.7), p(b, w[1], 0.7)], Vec3::Y, CREAM);
        wall(&mut m, [p(b, w[0], 0.0), p(a, w[0], 0.0), p(a, w[1], 0.0), p(b, w[1], 0.0)], Vec3::NEG_Y, 0xC9BFAE);
        for x in [a, b] {
            wall(&mut m, [p(x, w[0], 0.0), p(x, w[0], 0.7), p(x, w[1], 0.7), p(x, w[1], 0.0)], Vec3::X * x, MINT);
        }
    }
    wall(&mut m, [v(-half - 1.5, 11.6, 3.6), v(half + 1.5, 11.6, 3.6), v(half + 1.5, 12.3, 3.6), v(-half - 1.5, 12.3, 3.6)], Vec3::Z, MINT);
    m
}

/// A bridge from the pier that nobody has told that its plane has left. It begins at 0 and goes `long` towards +z.
pub fn bridge(long: f32, says: &str) -> Shape {
    let mut m = Shape::new();
    let (a, b) = (5.6, 5.3);
    m.block((b, b + 0.3), (1.6, 0.0, long), (1.6, 0.0, long), DARK);
    m.block((b + 0.3, b + 3.1), (1.5, 0.0, long), (1.5, 0.0, long), CREAM);
    m.block((b + 3.1, b + 3.4), (1.7, 0.0, long + 0.3), (1.6, 0.0, long + 0.3), BLUE);
    m.glowing();
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * 1.5, a + 1.7, long / 2.0 - 2.0), v(0.08, 0.9, long - 7.0), ROOM);
    }
    m.lit();
    // The head that goes to the door, with rubber around its mouth.
    m.cube(v(0.0, b + 1.6, long + 1.4), v(4.6, 3.72, 3.4), YELLOW);
    m.cube(v(0.0, b + 1.6, long + 3.2), v(4.2, 3.4, 0.5), DARK);
    m.glowing().cube(v(0.0, b + 1.5, long + 3.42), v(2.4, 2.5, 0.12), ROOM).lit();
    for x in [-1.3, 1.3] {
        m.rod(v(x, 0.6, long - 3.0), v(x, b, long - 3.0), 0.26, 6, STEEL);
        m.wheel(v(x, 0.6, long - 3.0), 0.6, 0.5, CREAM);
    }
    super::super::vehicles::sides(&mut m, Face::Road, says, (2.33, b + 1.7, long + 1.4), 1.3, 3.0, DARK);
    m
}

/// Half as wide as a hangar, and as high; and the same of its door.
const HANGAR: (f32, f32) = (30.0, 21.0);
const GATE: (f32, f32) = (23.5, 14.5);
const DEEP: f32 = 46.0;

/// A hangar with a round roof, its name over the door. One can look in, unless it is shut.
pub fn hangar(name: &str, color: Rgb, shut: bool) -> Shape {
    let mut m = Shape::new();
    let count = 14;
    let arch: Vec<(f32, f32)> = (0..=count)
        .map(|i| (i as f32 / count as f32 * PI).sin_cos())
        .map(|(s, c)| (HANGAR.0 * c.signum() * c.abs().powf(0.72), HANGAR.1 * s.max(0.0).powf(0.72)))
        .collect();
    let row = |z: f32, k: f32| -> Vec<Vec3> { arch.iter().map(|&(x, y)| v(x * k, y * k, z)).collect() };
    // Its ribs are as thick as they have to be to be seen from the road.
    let bays = 5;
    for i in 0..bays {
        let z = |k: f32| -DEEP * (i as f32 + k) / bays as f32;
        let bent = |m: &mut Shape, a: f32, b: f32, k: f32, color: Rgb| {
            m.skin(&[row(z(b), k), row(z(a), k)], |_, _| Some(color));
        };
        bent(&mut m, 0.0, 0.14, 1.025, CREAM);
        bent(&mut m, 0.14, 1.0, 1.0, if i % 2 == 0 { color } else { fade(color, DARK, 0.12) });
        let (a, b) = (row(z(0.14), 1.0), row(z(0.14), 1.025));
        for j in 0..count {
            wall(&mut m, [a[j], a[j + 1], b[j + 1], b[j]], Vec3::NEG_Z, CREAM);
        }
    }
    // The front, down to its door.
    let door = |(x, y): (f32, f32)| v(x.clamp(-GATE.0, GATE.0), y.min(GATE.1), 0.0);
    for w in arch.windows(2) {
        let p = |(x, y): (f32, f32)| v(x * 1.025, y * 1.025, 0.0);
        let (a, b) = (p(w[0]), p(w[1]));
        // Around the corner of the door in two.
        let (c, d) = (door(w[0]), door(w[1]));
        let corner = v(GATE.0 * w[0].0.signum(), GATE.1, 0.0);
        wall(&mut m, [a, b, d, c], Vec3::Z, CREAM);
        if c.x != d.x && c.y != d.y {
            let face = (d - c).cross(corner - c).z;
            if face > 0.0 { m.tri(c, d, corner, CREAM) } else { m.tri(d, c, corner, CREAM) };
        }
        wall(&mut m, [p(w[0]) - Vec3::Z * DEEP, p(w[1]) - Vec3::Z * DEEP, v(0.0, 0.0, -DEEP), v(0.0, 0.0, -DEEP)], Vec3::NEG_Z, CREAM);
    }
    let mut words = Shape::new();
    write(&mut words, Face::Fat, name, Vec3::ZERO, 3.6, 25.0, BLUE);
    m.add(&words, Transform::from_xyz(0.0, 17.4, 0.05));
    hazard(&mut m, v(0.0, GATE.1 + 0.35, 0.06), (GATE.0 * 2.0, 0.7), (DARK, YELLOW));
    if shut {
        for i in 0..8 {
            let x = -GATE.0 + (i as f32 + 0.5) * GATE.0 / 4.0;
            m.cube(v(x, GATE.1 / 2.0, -0.7 - 0.3 * (i % 2) as f32), v(GATE.0 / 4.0, GATE.1, 0.3), if i % 2 == 0 { STEEL } else { 0x8893AC });
        }
        write(&mut m, Face::Stencil, "PLANE TOO LONG", v(0.0, 8.4, -0.5), 3.6, 34.0, CREAM);
        write(&mut m, Face::Stencil, "PLEASE KNOCK", v(0.0, 4.9, -0.5), 2.2, 34.0, YELLOW);
    } else {
        // Light inside, which is all one sees from the road.
        m.glowing();
        let (x, y, z) = (GATE.0 + 0.6, GATE.1 + 0.5, -32.0);
        wall(&mut m, [v(-x, 0.0, z), v(x, 0.0, z), v(x, y, z), v(-x, y, z)], Vec3::Z, 0xE9BF82);
        wall(&mut m, [v(-x, 0.0, z + 0.1), v(x, 0.0, z + 0.1), v(x, 3.0, z + 0.1), v(-x, 3.0, z + 0.1)], Vec3::Z, 0xC9965E);
        for side in [-1.0f32, 1.0] {
            let x = side * x;
            wall(&mut m, [v(x, 0.0, -0.3), v(x, 0.0, z), v(x, y, z), v(x, y, -0.3)], Vec3::X * -side, 0xD2A068);
        }
        wall(&mut m, [v(-x, y, -0.3), v(x, y, -0.3), v(x, y, z), v(-x, y, z)], Vec3::NEG_Y, 0x9A6F52);
        wall(&mut m, [v(-x, 0.06, 0.0), v(x, 0.06, 0.0), v(x, 0.06, z), v(-x, 0.06, z)], Vec3::Y, 0xB98A5C);
        for i in 0..3 {
            for x in [-12.0, 0.0, 12.0] {
                m.cube(v(x, y - 0.4, -5.0 - i as f32 * 10.0), v(5.0, 0.3, 1.2), 0xFFF3D2);
            }
        }
        m.lit();
    }
    for x in [-26.8, 26.8] {
        m.add(Shape::new().glowing().cube(Vec3::ZERO, v(1.0, 0.5, 0.5), LAMP), Transform::from_xyz(x, 11.0, 0.5));
    }
    m
}

/// Fuel, with stairs around it for whoever wants to be sure.
pub fn tank(says: &str, color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.lathe(Vec3::ZERO, &[(10.0, 0.0), (10.0, 1.4), (10.0, 9.0), (10.0, 10.0), (9.2, 10.5), (0.0, 11.8)], 20, |i| match i { 0 | 2 => color, _ => CREAM });
    for i in 0..14 {
        let a = 0.2 + i as f32 * 0.075;
        m.cube(v(a.sin() * 10.6, 0.7 + i as f32 * 0.72, a.cos() * 10.6), v(1.3, 0.2, 1.3), STEEL);
    }
    // Each letter stands on the round wall.
    let count = says.chars().count() as f32;
    for (i, c) in says.chars().enumerate() {
        let mut one = Shape::new();
        write(&mut one, Face::Fat, &c.to_string(), Vec3::ZERO, 3.4, 3.0, BLUE);
        m.add(&one, Transform::from_rotation(Quat::from_rotation_y((i as f32 - count / 2.0 + 0.5) * 0.22 - 0.25)) * Transform::from_xyz(0.0, 5.2, 10.16));
    }
    m
}

/// How high the frame is that the sign of the test stand hangs in.
const FRAME: f32 = 10.0;

/// Where engines are tried out: a frame with a sign over the engine, and walls behind it that should keep the noise in.
/// The road is on the +x side, and the engine blows out there through the open front at x = 0.
pub fn test_stand(sign: &Shape, half: f32, deep: f32) -> Shape {
    let mut m = Shape::new();
    // Baffles: thick pads by turns, on a frame.
    let pads = |m: &mut Shape, from: Vec3, to: Vec3, into: Vec3| {
        let count = ((to - from).length() / 2.6).round() as i32;
        let step = (to - from) / count as f32;
        for i in 0..count {
            let middle = from + step * (i as f32 + 0.5);
            let way = step.normalize();
            let size = way.abs() * (step.length() - 0.3) + into.abs() * 0.9;
            for (k, color) in [MINT, 0x7FBBA8].into_iter().enumerate() {
                let y = 0.4 + 4.2 * k as f32;
                let color = if (i + k as i32) % 2 == 0 { color } else { CREAM };
                m.cube(middle + v(0.0, y + 2.0, 0.0), size + Vec3::Y * 3.9, color);
            }
        }
        let size = (to - from).abs() + into.abs() * 0.5 + Vec3::Y * 9.4;
        m.cube((from + to) / 2.0 - into * 0.65 + Vec3::Y * 4.7, size, STEEL);
        m.cube((from + to) / 2.0 - into * 0.2 + Vec3::Y * 9.2, (to - from).abs() * 1.012 + into.abs() * 1.7 + Vec3::Y * 0.5, YELLOW);
    };
    pads(&mut m, v(-deep, 0.0, -half), v(-deep, 0.0, half), Vec3::X);
    pads(&mut m, v(-deep + 1.6, 0.0, -half), v(-1.5, 0.0, -half), Vec3::Z);
    for x in [-deep + 0.4, -0.6] {
        m.cube(v(x, FRAME / 2.0 + 0.8, half), v(0.7, FRAME + 1.6, 0.7), YELLOW).cube(v(x, 0.4, half), v(1.5, 0.8, 1.5), DARK);
    }
    for y in [FRAME - 1.9, FRAME + 1.9] {
        m.cube(v(-deep / 2.0 - 0.1, y, half - 0.3), v(deep, 0.36, 0.36), YELLOW);
    }
    m.add(sign, Transform::from_xyz(-deep / 2.0 - 0.1, FRAME, half + 0.45));
    m
}

/// Turns the wind up and away, so that nothing behind it flies off. It faces -x, and is `long` along z.
pub fn fence(long: f32) -> Shape {
    let mut m = Shape::new();
    let shape = [(-2.6, 0.0), (-1.3, 0.55), (-0.5, 1.5), (-0.1, 2.8), (0.0, 4.4)];
    let count = (long / 5.0).round() as i32;
    let step = long / count as f32;
    for i in 0..count {
        let (a, b) = (-long / 2.0 + step * i as f32 + 0.15, -long / 2.0 + step * (i + 1) as f32 - 0.15);
        for (k, w) in shape.windows(2).enumerate() {
            let p = |(x, y): (f32, f32), z: f32| v(x, y, z);
            let color = if (i + k as i32) % 2 == 0 { ORANGE } else { CREAM };
            let q = [p(w[0], a), p(w[0], b), p(w[1], b), p(w[1], a)];
            wall(&mut m, q, v(-1.0, 1.0, 0.0), color);
            wall(&mut m, q.map(|p| p + v(0.12, -0.06, 0.0)), v(1.0, -1.0, 0.0), STEEL);
        }
        for z in [a + 0.4, b - 0.4] {
            slab(&mut m, [v(0.12, 4.2, z), v(0.3, 4.2, z), v(2.2, 0.0, z), v(0.12, 0.0, z)], Vec3::NEG_Z * 0.2, DARK);
        }
        wall(&mut m, [v(0.0, 4.4, a), v(0.12, 4.34, a), v(0.12, 4.34, b), v(0.0, 4.4, b)], Vec3::Y, DARK);
    }
    m
}

/// A yellow sign beside a taxiway, as wide as its words, and an arrow if there is somewhere to go.
pub fn guide(text: &str, way: Option<f32>, dark: bool) -> Shape {
    let (ink, face) = if dark { (YELLOW, DARK) } else { (DARK, YELLOW) };
    let mut words = Shape::new();
    words.glowing();
    let wide = write(&mut words, Face::Road, text, Vec3::ZERO, 1.35, 9.0, ink);
    let more = if way.is_some() { 1.5 } else { 0.0 };
    let all = wide + more + 0.8;
    let mut m = Shape::new();
    m.cube(v(0.0, 1.75, -0.2), v(all + 0.24, 1.44, 0.36), if dark { YELLOW } else { DARK });
    for x in [-all * 0.35, all * 0.35] {
        m.cube(v(x, 0.55, -0.2), v(0.2, 1.1, 0.2), STEEL);
    }
    m.glowing();
    crate::signs::sheet(&mut m, v(0.0, 1.75, 0.0), (all, 1.2), crate::signs::Corner::Round(0.08), face);
    m.add(&words, Transform::from_xyz(-more / 2.0, 1.75, 0.03));
    if let Some(turn) = way {
        arrow(&mut m, v(wide / 2.0 + 0.1, 1.75, 0.03), 1.05, turn, ink);
    }
    m.lit();
    m
}

/// A hole that somebody has dug out here, with a flag and sand. `wide` and `long` are half of what it takes.
pub fn island(wide: f32, long: f32, hole: bool, seed: i32) -> Shape {
    let mut m = Shape::new();
    let count = 26;
    let p = |i: usize, k: f32, out: f32, y: f32| {
        let (s, c) = (i as f32 / count as f32 * TAU).sin_cos();
        let r = 1.0 + 0.07 * (3.0 * i as f32 / count as f32 * TAU + seed as f32).sin();
        v(c * (wide * r * k + out), y, -s * (long * r * k + out))
    };
    let patch = |m: &mut Shape, k: f32, y: f32, color: Rgb| {
        for i in 0..count {
            m.tri(v(0.0, y, 0.0), p(i, k, 0.0, y), p(i + 1, k, 0.0, y), color);
        }
    };
    for i in 0..count {
        let color = if i % 2 == 0 { YELLOW } else { DARK };
        m.quad(p(i, 1.0, 0.5, 0.0), p(i + 1, 1.0, 0.5, 0.0), p(i + 1, 1.0, 0.5, 0.24), p(i, 1.0, 0.5, 0.24), color);
        m.quad(p(i, 1.0, 0.5, 0.24), p(i + 1, 1.0, 0.5, 0.24), p(i + 1, 1.0, 0.0, 0.24), p(i, 1.0, 0.0, 0.24), color);
    }
    patch(&mut m, 1.0, 0.23, 0x5F8F6A);
    if hole {
        patch(&mut m, 0.72, 0.255, 0x86B06A);
        for (at, r, y, color) in [(v(wide * 0.62, 0.0, long * 0.62), 2.6, 0.28, 0xE8D3A0), (v(wide * 0.1, 0.0, -long * 0.25), 0.34, 0.28, DARK)] {
            for i in 0..14 {
                let q = |i: i32| at + v((i as f32 / 14.0 * TAU).cos() * r * 1.4, y, -(i as f32 / 14.0 * TAU).sin() * r);
                m.tri(at + Vec3::Y * y, q(i), q(i + 1), color);
            }
        }
        let foot = v(wide * 0.1, 0.25, -long * 0.25);
        m.rod(foot, foot + Vec3::Y * 5.0, 0.07, 5, CREAM);
        slab(&mut m, [foot + v(0.0, 5.0, 0.03), foot + v(0.0, 3.7, 0.03), foot + v(2.3, 4.35, 0.03), foot + v(2.3, 4.36, 0.03)], Vec3::NEG_Z * 0.06, ORANGE);
        m.sphere(v(-wide * 0.15, 0.42, long * 0.1), Vec3::splat(0.2), (5, 8), |_, _| 0xFFFDF2);
    }
    m.as_ground();
    for i in 0..if hole { 3 } else { 6 } {
        let a = rand(seed, i) * TAU;
        let r = 0.84 - 0.3 * rand(seed, i + 20) * f32::from(u8::from(!hole));
        place::bush(&mut m, v(a.cos() * wide * r, 0.2, a.sin() * long * r), 0.8 + 0.7 * rand(seed, i + 9), seed + i, 0x3F7A5A);
    }
    m
}

/// A lamp on a short post along the edge.
pub fn edge_lamp(m: &mut Shape, at: Vec3, color: Rgb) {
    m.cube(at + Vec3::Y * 0.55, v(0.12, 1.1, 0.12), DARK);
    m.glowing().cube(at + Vec3::Y * 1.22, Vec3::splat(0.27), color).lit();
}

/// Bushes and slim trees at the end of the field, `long` of them along x.
pub fn trees(long: i32, seed: i32) -> Shape {
    let mut m = Shape::new();
    for i in 0..long {
        let r = |k: i32| rand(seed * 17 + i, k);
        let (x, high) = ((i as f32 - long as f32 / 2.0) * 7.0 + r(1) * 4.0, 9.0 + 9.0 * r(2));
        let wide = if r(3) > 0.6 { high * 0.32 } else { high * 0.2 };
        let color = [0x2F6650, 0x37725A, 0x2A5C4E][(r(4) * 2.99) as usize];
        m.lathe(v(x, 0.0, r(5) * 12.0), &[(wide * 0.5, 0.0), (wide, high * 0.25), (wide * 0.8, high * 0.6), (0.0, high)], 7, |_| color);
    }
    m
}

/// What the engine is good for: a plate on its trailer.
pub fn plate(says: &str) -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 0.0, -0.06), v(3.4, 0.9, 0.1), DARK);
    write(&mut m, Face::Stencil, says, v(0.0, 0.0, 0.01), 0.62, 3.1, YELLOW);
    m
}

/// Turns something that faces +z so that it lies on its back on the ground, to be read by whoever drives over it.
pub fn lying() -> Quat {
    Quat::from_rotation_x(-FRAC_PI_2)
}

/// Not in use: a barrier of planks with lamps on it.
pub fn closed() -> Shape {
    let mut m = Shape::new();
    hazard(&mut m, v(0.0, 1.0, 0.06), (3.2, 0.42), (ORANGE, CREAM));
    m.cube(v(0.0, 1.0, 0.0), v(3.2, 0.42, 0.1), ORANGE);
    for x in [-1.2, 1.2] {
        m.cube(v(x, 0.5, -0.02), v(0.12, 0.98, 0.1), TAR).cube(v(x, 0.05, 0.0), v(0.3, 0.1, 1.2), TAR);
        m.glowing().cube(v(x, 1.35, 0.0), v(0.26, 0.26, 0.2), AMBER).lit();
    }
    m
}
