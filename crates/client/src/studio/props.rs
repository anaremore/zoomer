//! What a film is made with: painted canvas, propped-up fronts, lamps, cameras and lunch. The front of everything is +z.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{BRASS, CREAM, DARK, ORANGE, STEEL, TEAL, WOOD, rand, v};
use crate::{
    art::{Rgb, Shape},
    lettering::{blocks, letters_in},
    signs::{Face, Icon, icon, write},
};

/// A line of text no wider than `most`, facing +z.
pub fn text(m: &mut Shape, line: &str, p: Vec3, size: f32, most: f32, color: Rgb) {
    write(m, Face::Cinema, line, p, size, most, color);
}

/// The same in solid letters.
pub fn solid_text(m: &mut Shape, line: &str, p: Vec3, size: f32, most: f32, colors: (Rgb, Rgb)) {
    let mut it = Shape::new();
    let long = blocks(&mut it, Face::Cinema, line, size, v(0.0, 0.0, -size * 0.14), colors);
    m.add(&it, Transform::from_translation(p).with_scale(v((most / long).min(1.0), 1.0, 1.0)));
}

/// A shape with a flat bottom, seen from the front: `high` says how high it is at each place across.
pub fn ridge(m: &mut Shape, (from, to): (f32, f32), low: f32, z: f32, parts: usize, color: Rgb, high: impl Fn(f32) -> f32) {
    let x = |i: usize| from + (to - from) * i as f32 / parts as f32;
    for i in 0..parts {
        let (a, b) = (x(i), x(i + 1));
        let (ha, hb) = (high(a).max(low), high(b).max(low));
        m.quad(v(a, low, z), v(b, low, z), v(b, hb, z), v(a, ha, z), color);
    }
}

/// A flat shape with any outline that its first corner can see all of, counter-clockwise.
pub fn fan(m: &mut Shape, points: &[(f32, f32)], z: f32, color: Rgb) {
    let p = |i: usize| v(points[i].0, points[i].1, z);
    for i in 1..points.len() - 1 {
        m.tri(p(0), p(i), p(i + 1), color);
    }
}

/// The same with a back to it, as cut out of plywood.
pub fn cutout(m: &mut Shape, points: &[(f32, f32)], z: f32, color: Rgb) {
    fan(m, points, z, color);
    let p = |i: usize| v(points[i].0, points[i].1, z - 0.06);
    for i in 1..points.len() - 1 {
        m.tri(p(0), p(i + 1), p(i), WOOD);
    }
}

pub fn round(x: f32, y: f32, wide: f32, high: f32, corners: usize) -> Vec<(f32, f32)> {
    (0..corners).map(|i| (i as f32 / corners as f32 * TAU).sin_cos()).map(|(sin, cos)| (x + cos * wide, y + sin * high)).collect()
}

/// A star with five points.
pub fn star(m: &mut Shape, middle: Vec3, size: f32, color: Rgb) {
    let p = |i: usize| {
        let (sin, cos) = (i as f32 / 10.0 * TAU + PI / 2.0).sin_cos();
        middle + v(cos, sin, 0.0) * size * if i.is_multiple_of(2) { 1.0 } else { 0.42 }
    };
    for i in 0..10 {
        m.tri(middle, p(i), p(i + 1), color);
    }
}

/// What holds up a front: a slanted beam, one along the ground, and a sandbag on it.
pub fn brace(m: &mut Shape, x: f32, high: f32) {
    let deep = high * 0.42;
    m.rod(v(x, high * 0.82, -0.15), v(x, 0.1, -deep), 0.09, 4, WOOD);
    m.rod(v(x, 0.12, -0.1), v(x, 0.12, -deep - 0.4), 0.09, 4, WOOD);
    m.rod(v(x, high * 0.40, -0.15), v(x, 0.12, -deep * 0.5), 0.06, 4, WOOD);
    sandbag(m, v(x, 0.38, -deep), 0.6);
}

pub fn sandbag(m: &mut Shape, p: Vec3, size: f32) {
    m.blob(p, v(size, size * 0.42, size * 0.62), 0.25, (p.x * 7.0) as i32, 0xC9A66B);
}

/// A painted canvas in a frame, held up by pipes. `paint` draws on it, from its lower left corner, and gets its size.
pub fn canvas(wide: f32, high: f32, paint: impl Fn(&mut Shape, f32, f32)) -> Shape {
    let mut m = Shape::new();
    let mut it = Shape::new();
    // Lit from the front, as painted cloth is.
    it.indoors();
    paint(&mut it, wide, high);
    m.add(&it, Transform::from_xyz(-wide / 2.0, 1.2, 0.0));
    let (half, top) = (wide / 2.0, high + 1.2);
    // The back is bare cloth.
    m.quad(v(half, 1.2, -0.12), v(-half, 1.2, -0.12), v(-half, top, -0.12), v(half, top, -0.12), 0xE9DEC6);
    for x in [-half, half] {
        m.rod(v(x, 0.0, -0.1), v(x, top + 0.9, -0.1), 0.17, 6, STEEL);
    }
    m.rod(v(-half - 1.0, top + 0.35, -0.1), v(half + 1.0, top + 0.35, -0.1), 0.2, 6, STEEL);
    m.rod(v(-half, 1.05, -0.1), v(half, 1.05, -0.1), 0.12, 6, STEEL);
    // Tied to the pipe above.
    let ties = (wide / 3.0) as i32;
    for i in 0..=ties {
        let x = -half + wide * i as f32 / ties as f32;
        m.cube(v(x, top + 0.18, 0.02), v(0.16, 0.62, 0.3), CREAM);
    }
    for x in [-half + 1.5, half - 1.5] {
        brace(&mut m, x, high * 0.8);
        sandbag(&mut m, v(x, 0.35, 0.7), 0.7);
    }
    m
}

/// Bands of painted sky from the bottom up, each with its share of the height.
pub fn sky(m: &mut Shape, wide: f32, high: f32, bands: &[(f32, Rgb)]) {
    let mut low = 0.0;
    for &(share, color) in bands {
        let up = low + share * high;
        m.quad(v(0.0, low, 0.0), v(wide, low, 0.0), v(wide, up.min(high), 0.0), v(0.0, up.min(high), 0.0), color);
        low = up;
    }
}

/// The front of a house and nothing behind it but beams. `paint` draws what is on it: x from the middle, y from the ground.
pub fn front(wide: f32, high: f32, color: Rgb, trim: Rgb, paint: impl Fn(&mut Shape)) -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, high / 2.0, 0.0), v(wide, high, 0.24), color);
    // Bare on the other side.
    m.quad(v(wide / 2.0 - 0.05, 0.0, -0.14), v(0.05 - wide / 2.0, 0.0, -0.14), v(0.05 - wide / 2.0, high - 0.1, -0.14), v(wide / 2.0 - 0.05, high - 0.1, -0.14), WOOD);
    m.cube(v(0.0, high + 0.12, 0.1), v(wide + 0.5, 0.45, 0.7), trim);
    paint(&mut m);
    for x in [-wide * 0.36, wide * 0.36] {
        brace(&mut m, x, high);
    }
    m
}

pub fn window(m: &mut Shape, x: f32, y: f32, (w, h): (f32, f32), frame: Rgb, glass: Rgb, lit: bool) {
    m.cube(v(x, y, 0.14), v(w + 0.35, h + 0.35, 0.12), frame);
    if lit {
        m.glowing();
    }
    m.quad(v(x - w / 2.0, y - h / 2.0, 0.22), v(x + w / 2.0, y - h / 2.0, 0.22), v(x + w / 2.0, y + h / 2.0, 0.22), v(x - w / 2.0, y + h / 2.0, 0.22), glass);
    m.lit();
    m.cube(v(x, y, 0.24), v(0.1, h, 0.06), frame);
    m.cube(v(x, y, 0.24), v(w, 0.1, 0.06), frame);
}

pub fn door(m: &mut Shape, x: f32, (w, h): (f32, f32), frame: Rgb, color: Rgb) {
    m.cube(v(x, h / 2.0, 0.14), v(w + 0.4, h + 0.2, 0.14), frame);
    m.cube(v(x, h / 2.0 - 0.05, 0.2), v(w, h - 0.1, 0.1), color);
    m.sphere(v(x + w * 0.34, h * 0.45, 0.3), Vec3::splat(0.12), (4, 6), |_, _| BRASS);
}

// ----------------------------------------------------------------- Gear

/// A lamp on a stand as high as two people, looking along +z and down.
pub fn spotlight(high: f32, color: Rgb) -> Shape {
    let mut m = Shape::new();
    for i in 0..3 {
        let (sin, cos) = (i as f32 / 3.0 * TAU + 0.5).sin_cos();
        m.rod(v(0.0, high * 0.32, 0.0), v(cos * 1.3, 0.05, sin * 1.3), 0.07, 5, STEEL);
    }
    m.rod(v(0.0, 0.5, 0.0), v(0.0, high, 0.0), 0.09, 6, STEEL);
    sandbag(&mut m, v(1.0, 0.3, 0.45), 0.5);
    let mut head = Shape::new();
    head.rod(v(0.0, 0.0, -0.9), v(0.0, 0.0, 0.7), 0.85, 10, DARK);
    head.disc(v(0.0, 0.0, 0.0), 0.0, DARK);
    head.glowing().disc(v(0.0, 0.0, 0.72), 0.72, color).lit();
    let mut cap = Shape::new();
    cap.disc(Vec3::ZERO, 0.85, DARK);
    head.add(&cap, Transform::from_xyz(0.0, 0.0, -0.9).with_rotation(Quat::from_rotation_y(PI)));
    // Barn doors.
    for (x, y, w, h) in [(-1.0, 0.0, 0.08, 1.5), (1.0, 0.0, 0.08, 1.5), (0.0, 1.0, 1.5, 0.08), (0.0, -1.0, 1.5, 0.08)] {
        head.cube(v(x, y, 1.0), v(w, h, 0.75), DARK);
    }
    m.add(&head, Transform::from_xyz(0.0, high, 0.0).with_rotation(Quat::from_rotation_x(0.35)));
    m
}

/// A film camera on a cart, on rails that run across.
pub fn camera(rails: f32) -> Shape {
    let mut m = Shape::new();
    for z in [-0.7, 0.7] {
        m.cube(v(0.0, 0.12, z), v(rails, 0.1, 0.12), 0xB9C0CC);
    }
    let ties = (rails / 1.4) as i32;
    for i in 0..=ties {
        m.cube(v((i as f32 / ties as f32 - 0.5) * (rails - 0.4), 0.05, 0.0), v(0.25, 0.08, 2.0), WOOD);
    }
    m.cube(v(0.0, 0.5, 0.0), v(2.4, 0.2, 1.9), DARK);
    for (x, z) in [(-0.8, -0.7), (0.8, -0.7), (-0.8, 0.7), (0.8, 0.7)] {
        m.cube(v(x, 0.28, z), v(0.45, 0.3, 0.2), STEEL);
    }
    m.rod(v(0.0, 0.6, 0.0), v(0.0, 1.8, 0.0), 0.2, 8, STEEL);
    m.add(&film_camera(), Transform::from_xyz(0.0, 2.3, 0.0));
    // The seat of whoever turns it.
    m.cube(v(0.0, 1.0, -0.75), v(0.5, 0.12, 0.45), ORANGE);
    m
}

/// The camera itself, looking along +z, with its two reels.
pub fn film_camera() -> Shape {
    let mut m = Shape::new();
    m.cube(Vec3::ZERO, v(0.6, 0.8, 1.5), DARK);
    m.rod(v(0.0, 0.0, 0.7), v(0.0, 0.0, 1.35), 0.24, 9, STEEL);
    m.rod(v(0.0, 0.0, 1.3), v(0.0, 0.0, 1.55), 0.36, 9, DARK);
    m.surface(crate::art::Surface::Glass).disc(v(0.0, 0.0, 1.56), 0.28, 0x9ADCEF).lit();
    for (y, z, r) in [(0.95, 0.35, 0.6), (0.85, -0.65, 0.55)] {
        m.rod(v(-0.16, y, z), v(0.16, y, z), r, 14, STEEL);
        for x in [-0.17, 0.17] {
            m.rod(v(x - 0.01, y, z), v(x + 0.01, y, z), r * 0.32, 8, DARK);
        }
    }
    m.cube(v(-0.33, 0.1, 0.2), v(0.02, 0.18, 0.18), ORANGE);
    m
}

/// A long arm with a camera at its end, which reaches out along +z.
pub fn jib(long: f32) -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 0.5, 0.0), v(2.6, 0.5, 2.6), DARK);
    for (x, z) in [(-1.1, -1.1), (1.1, -1.1), (-1.1, 1.1), (1.1, 1.1)] {
        m.wheel(v(x, 0.4, z), 0.4, 0.3, STEEL);
    }
    m.rod(v(0.0, 0.7, 0.0), v(0.0, 3.4, 0.0), 0.28, 8, ORANGE);
    let (low, high) = (v(0.0, 2.3, -long * 0.3), v(0.0, 7.2, long));
    m.rod(low, high, 0.2, 6, ORANGE);
    m.rod(low + Vec3::Y * 0.8, high, 0.09, 5, STEEL);
    for i in 0..6 {
        let t = i as f32 / 6.0;
        m.rod(low.lerp(high, t), (low + Vec3::Y * 0.8).lerp(high, t), 0.06, 4, STEEL);
    }
    m.cube(low - Vec3::Y * 0.4, v(1.3, 1.1, 0.9), STEEL);
    m.add(&film_camera(), Transform::from_translation(high - Vec3::Y * 0.7).with_rotation(Quat::from_rotation_x(0.35)));
    m
}

/// A chair of cloth and crossed legs. `back` is the one word on it.
pub fn chair(color: Rgb, back: &str) -> Shape {
    let mut m = Shape::new();
    for x in [-0.42, 0.42] {
        m.rod(v(x, 0.0, -0.4), v(x, 0.75, 0.4), 0.045, 4, WOOD);
        m.rod(v(x, 0.0, 0.4), v(x, 0.75, -0.4), 0.045, 4, WOOD);
        m.rod(v(x, 0.7, -0.4), v(x, 1.65, -0.45), 0.045, 4, WOOD);
        m.cube(v(x, 1.05, 0.0), v(0.09, 0.07, 0.9), WOOD);
    }
    m.cube(v(0.0, 0.75, 0.0), v(0.84, 0.05, 0.8), color);
    m.cube(v(0.0, 1.42, -0.44), v(0.9, 0.42, 0.05), color);
    let mut word = Shape::new();
    let long = letters_in(&mut word, Face::Cinema, back, 0.3, CREAM);
    m.add(&word, Transform::from_xyz(0.0, 1.42, -0.48).with_rotation(Quat::from_rotation_y(PI)).with_scale(v((0.8 / long).min(1.0), 1.0, 1.0)));
    m
}

/// The board that is clapped before a scene, without its upper arm. As wide as `size`, with its lower edge at 0.
pub fn slate(size: f32, lines: [&str; 3]) -> Shape {
    let mut m = Shape::new();
    let high = size * 0.72;
    m.cube(v(0.0, high / 2.0, 0.0), v(size, high, size * 0.05), 0x2B2C3E);
    m.add(&slate_arm(size), Transform::from_xyz(-size / 2.0, high, 0.0));
    let z = size * 0.03;
    for (i, line) in lines.into_iter().enumerate() {
        let y = high * (0.80 - 0.29 * i as f32);
        // In chalk.
        write(&mut m, Face::Hand, line, v(0.0, y, z), size * 0.24, size * 0.9, CREAM);
        if i > 0 {
            m.cube(v(0.0, y + high * 0.15, z), v(size * 0.92, size * 0.012, 0.03), CREAM);
        }
    }
    m
}

/// One of its two arms, which turns around the left end.
pub fn slate_arm(size: f32) -> Shape {
    let mut m = Shape::new();
    let (h, z) = (size * 0.11, size * 0.05);
    m.cube(v(size / 2.0, h / 2.0, 0.0), v(size, h, z), 0x2B2C3E);
    let parts = 5;
    for side in [1.0f32, -1.0] {
        for i in 0..parts {
            let (a, b) = ((i as f32 + 0.1) / parts as f32 * size, (i as f32 + 0.55) / parts as f32 * size);
            let slant = size * 0.06;
            let z = side * (z / 2.0 + 0.02);
            let p = [v(a, 0.0, z), v(b, 0.0, z), v(b + slant, h, z), v(a + slant, h, z)];
            if side > 0.0 { m.quad(p[0], p[1], p[2], p[3], CREAM) } else { m.quad(p[1], p[0], p[3], p[2], CREAM) };
        }
    }
    m
}

/// A table with things to eat under a striped roof.
pub fn catering() -> Shape {
    let mut m = Shape::new();
    for (x, z) in [(-3.4, -1.6), (3.4, -1.6), (-3.4, 1.6), (3.4, 1.6)] {
        m.rod(v(x, 0.0, z), v(x, 3.4, z), 0.08, 5, CREAM);
    }
    for i in 0..10 {
        let (a, b) = (-4.0 + i as f32 * 0.8, -3.2 + i as f32 * 0.8);
        let color = if i % 2 == 0 { ORANGE } else { CREAM };
        for z in [2.1f32, -2.1] {
            let p = [v(a, 3.3, z), v(b, 3.3, z), v(b, 4.5, 0.0), v(a, 4.5, 0.0)];
            if z > 0.0 { m.quad(p[0], p[1], p[2], p[3], color) } else { m.quad(p[1], p[0], p[3], p[2], color) };
        }
        m.cube(v((a + b) / 2.0, 3.12, 2.1), v(0.8, 0.4, 0.05), color);
        m.quad(v(a, 3.28, -2.1), v(b, 3.28, -2.1), v(b, 3.28, 2.1), v(a, 3.28, 2.1), color);
    }
    m.cube(v(0.0, 0.55, 0.4), v(6.0, 1.1, 1.3), CREAM);
    m.cube(v(0.0, 1.12, 0.4), v(6.2, 0.08, 1.5), WOOD);
    for i in 0..9 {
        let x = -2.6 + i as f32 * 0.65;
        match i % 3 {
            0 => _ = m.blob(v(x, 1.35, 0.4), v(0.28, 0.18, 0.28), 0.1, i, 0xE8A23C),
            1 => _ = m.column(v(x, 1.16, 0.4), 0.42, (0.13, 0.15), 7, TEAL),
            _ => _ = m.blob(v(x, 1.34, 0.4), v(0.3, 0.2, 0.3), 0.3, i, 0x86B84A),
        }
    }
    crate::signs::board(&mut m, v(0.0, 3.85, 2.26), (4.6, 1.1), crate::signs::Corner::Round(0.3), (0.12, 0.08), BRASS, DARK);
    write(&mut m, Face::Fat, "Catering", v(0.5, 3.85, 2.3), 1.1, 2.9, CREAM);
    icon(&mut m, Icon::Cup, v(-1.6, 3.85, 2.3), 0.8, (ORANGE, DARK));
    m
}

/// Boxes and cases with metal corners.
pub fn cases(seed: i32) -> Shape {
    let mut m = Shape::new();
    let r = |k: i32| rand(seed, k);
    for i in 0..5 {
        let (row, up) = if i < 3 { (i as f32 - 1.0, 0.0) } else { (i as f32 - 3.5, 1.1) };
        let color = [DARK, 0x4A5A78, 0x8A5A3A, STEEL][(r(i) * 3.99) as usize];
        let p = v(row * 1.7 + r(i + 9) * 0.2, up + 0.55, r(i + 20) * 0.4);
        m.cube(p, v(1.5, 1.08, 1.0), color);
        for y in [-0.45, 0.45] {
            m.cube(p + v(0.0, y, 0.0), v(1.54, 0.08, 1.04), 0xB9C0CC);
        }
    }
    m
}

/// A lattice of pipes between two points, to hang things from.
pub fn truss(m: &mut Shape, a: Vec3, b: Vec3) {
    let parts = (a.distance(b) / 2.2).ceil().max(1.0) as i32;
    let up = Vec3::Y * 0.9;
    m.rod(a, b, 0.09, 4, STEEL).rod(a + up, b + up, 0.09, 4, STEEL);
    for i in 0..parts {
        let p = |k: i32| a.lerp(b, k as f32 / parts as f32);
        m.rod(p(i), p(i + 1) + up, 0.055, 3, STEEL).rod(p(i) + up, p(i), 0.055, 3, STEEL);
    }
}

/// A gantry over all of the road, with lamps that shine down.
pub fn gantry(high: f32, colors: &[Rgb]) -> Shape {
    let mut m = Shape::new();
    for x in [-15.2, 15.2] {
        truss(&mut m, v(x, 0.0, 0.0), v(x + 0.01, high, 0.0));
        m.rod(v(x, 0.0, 0.0), v(x, high + 0.9, 0.0), 0.16, 6, STEEL);
        m.rod(v(x + x.signum() * 0.9, 0.0, 0.0), v(x + x.signum() * 0.9, high + 0.9, 0.0), 0.16, 6, STEEL);
        for i in 0..(high / 2.0) as i32 {
            let y = i as f32 * 2.0;
            m.rod(v(x, y, 0.0), v(x + x.signum() * 0.9, y + 2.0, 0.0), 0.07, 4, STEEL);
        }
        m.cube(v(x + x.signum() * 0.45, 0.4, 0.0), v(2.2, 0.8, 1.8), DARK);
    }
    truss(&mut m, v(-15.2, high, 0.0), v(15.2, high, 0.0));
    for (i, color) in colors.iter().enumerate() {
        let x = ((i as f32 + 0.5) / colors.len() as f32 - 0.5) * 27.0;
        m.rod(v(x, high, 0.0), v(x, high - 0.6, 0.0), 0.06, 4, DARK);
        let mut lamp = Shape::new();
        lamp.rod(v(0.0, 0.0, -0.5), v(0.0, 0.0, 0.45), 0.55, 8, DARK);
        lamp.glowing().disc(v(0.0, 0.0, 0.47), 0.46, *color).lit();
        m.add(&lamp, Transform::from_xyz(x, high - 1.1, 0.2).with_rotation(Quat::from_rotation_x(0.45)));
    }
    m
}

/// A pointed tree cut out of boards, with a second one across it.
pub fn flat_tree(high: f32, color: Rgb, snow: Option<Rgb>) -> Shape {
    let mut one = Shape::new();
    one.cube(v(0.0, high * 0.08, 0.0), v(high * 0.06, high * 0.16, 0.05), WOOD);
    for i in 0..3 {
        let (y, w) = (high * (0.14 + i as f32 * 0.24), high * (0.30 - i as f32 * 0.075));
        let top = y + high * 0.38;
        for z in [0.04f32, -0.04] {
            let way = z.signum();
            let mut tri = |a: (f32, f32), b: (f32, f32), c: (f32, f32), z: f32, color: Rgb| {
                m_tri(&mut one, a, b, c, z, way, color);
            };
            tri((-w, y), (w, y), (0.0, top), z * (1.0 + i as f32), color);
            if let Some(snow) = snow {
                tri((-w * 0.45, top - high * 0.17), (w * 0.45, top - high * 0.17), (0.0, top), z * (1.4 + i as f32), snow);
            }
        }
    }
    let mut m = one.clone();
    m.add(&one, Transform::from_rotation(Quat::from_rotation_y(PI / 2.0)));
    m
}

fn m_tri(m: &mut Shape, a: (f32, f32), b: (f32, f32), c: (f32, f32), z: f32, way: f32, color: Rgb) {
    let p = |q: (f32, f32)| v(q.0, q.1, z);
    if way > 0.0 { m.tri(p(a), p(b), p(c), color) } else { m.tri(p(b), p(a), p(c), color) };
}

/// Somebody in a space suit with a golf club, made of papier-mâché.
pub fn astronaut() -> Shape {
    let mut m = Shape::new();
    let suit = 0xF4F1EA;
    for x in [-0.32, 0.32] {
        m.rod(v(x, 0.25, 0.0), v(x * 0.8, 1.2, 0.0), 0.27, 8, suit);
        m.blob(v(x, 0.18, 0.12), v(0.3, 0.2, 0.42), 0.0, 1, 0x9AA3B4);
    }
    m.blob(v(0.0, 1.65, 0.0), v(0.6, 0.72, 0.46), 0.0, 2, suit);
    m.cube(v(0.0, 1.8, -0.55), v(0.9, 1.1, 0.45), 0xCDD3DD);
    m.cube(v(0.0, 1.7, 0.46), v(0.5, 0.3, 0.1), ORANGE);
    m.blob(v(0.0, 2.62, 0.0), Vec3::splat(0.52), 0.0, 3, suit);
    m.surface(crate::art::Surface::Gold).blob(v(0.0, 2.64, 0.2), v(0.42, 0.36, 0.38), 0.0, 4, 0xF2B53C).lit();
    m.rod(v(-0.55, 2.0, 0.0), v(-0.35, 1.3, 0.62), 0.19, 7, suit);
    m.rod(v(0.55, 2.0, 0.0), v(-0.15, 1.35, 0.66), 0.19, 7, suit);
    m.rod(v(-0.25, 1.4, 0.7), v(-0.75, 0.12, 1.25), 0.04, 4, 0xB9C0CC);
    m.cube(v(-0.72, 0.12, 1.35), v(0.16, 0.18, 0.4), DARK);
    m
}
