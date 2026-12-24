//! What the moon has beside craters: a rocket, a base with the lights on, a green, and a visitor on a crane.

use super::{
    BRASS, CREAM, DARK, ORANGE, STEEL, TEAL,
    props::{brace, truss},
    rand, there, v,
};
use crate::{
    art::{Rgb, Shape},
    signs::{Corner, Face, board, write},
};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const DUST: [Rgb; 3] = [0x9897AC, 0x8482A0, 0xA9A8BC];
const RED: Rgb = 0xD9503F;
const WARM: Rgb = 0xFFD58A;

fn turned(x: f32, s: f32, turn: f32, size: f32) -> Transform {
    there(x, 0.0, s) * Transform::from_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(size))
}

/// Thirty meters of plywood that will never leave the ground.
fn rocket(m: &mut Shape) {
    m.lathe(v(0.0, 3.4, 0.0), &[(1.7, 0.0), (2.7, 2.5), (3.1, 6.5), (3.0, 11.0)], 14, |i| if i == 1 { RED } else { CREAM });
    m.lathe(v(0.0, 14.4, 0.0), &[(3.0, 0.0), (2.4, 4.0), (1.3, 7.2), (0.0, 9.2)], 14, |_| RED);
    m.lathe(v(0.0, 13.9, 0.0), &[(3.02, 0.0), (3.2, 0.1), (3.2, 0.7), (3.0, 0.8)], 14, |_| BRASS);
    m.lathe(v(0.0, 1.9, 0.0), &[(1.9, 0.0), (1.25, 1.6)], 12, |_| DARK);
    m.rod(v(0.0, 23.4, 0.0), v(0.0, 26.4, 0.0), 0.12, 5, STEEL);
    for i in 0..3 {
        // Fins that it stands on.
        let turn = Quat::from_rotation_y(i as f32 / 3.0 * TAU + 0.5);
        let p = |x: f32, y: f32, z: f32| turn * v(x, y, z);
        let line = [(2.5, 9.0), (6.0, 3.6), (6.3, 0.0), (5.3, 0.0), (4.6, 2.6), (2.1, 4.0)];
        for side in [-1.0f32, 1.0] {
            for k in 1..5 {
                let c = [0, k, k + 1].map(|n: usize| p(line[n].0, line[n].1, side * 0.22));
                if side < 0.0 { m.tri(c[0], c[1], c[2], RED) } else { m.tri(c[2], c[1], c[0], RED) };
            }
        }
        for k in 0..5 {
            let (a, b) = (line[k], line[k + 1]);
            m.quad(p(a.0, a.1, 0.22), p(b.0, b.1, 0.22), p(b.0, b.1, -0.22), p(a.0, a.1, -0.22), CREAM);
        }
    }
    for y in [8.6, 12.0] {
        m.rod(v(0.0, y, 2.6), v(0.0, y, 3.3), 0.95, 14, BRASS);
        m.glowing().disc(v(0.0, y, 3.33), 0.68, WARM).lit();
    }
    // The way in, with a ladder that nobody has fetched.
    m.cube(v(0.0, 5.4, 2.62), v(1.5, 2.4, 0.5), DARK);
    for y in 0..9 {
        m.cube(v(0.0, 0.4 + y as f32 * 0.5, 3.3), v(1.0, 0.09, 0.09), STEEL);
    }
    for x in [-0.5, 0.5] {
        m.rod(v(x, 0.0, 3.35), v(x, 4.7, 3.25), 0.06, 4, STEEL);
    }
}

/// Two domes with a tube between them. It is home to whoever lost the most balls.
fn base(m: &mut Shape) {
    for (x, size) in [(-6.0f32, 5.4f32), (6.2, 4.0)] {
        m.lathe(v(x, 0.0, 0.0), &[(1.06, 0.0), (1.06, 0.16)].map(|(r, y)| (r * size, y * size)), 16, |_| TEAL);
        let rounds: Vec<(f32, f32)> = (0..=5).map(|i| (i as f32 / 5.0 * PI / 2.0).sin_cos()).map(|(sin, cos)| (cos * size, (0.16 + sin * 0.86) * size)).collect();
        m.lathe(v(x, 0.0, 0.0), &rounds, 16, |i| if i % 2 == 0 { 0xE4E5EE } else { 0xC9CBD9 });
        m.glowing();
        for i in 0..5 {
            let turn = Quat::from_rotation_y((i as f32 - 2.0) * 0.52);
            let mut pane = Shape::new();
            pane.glowing().cube(v(0.0, size * 0.52, size * 0.93), v(size * 0.26, size * 0.2, 0.3), WARM);
            m.add(&pane, Transform::from_xyz(x, 0.0, 0.0).with_rotation(turn));
        }
        m.lit();
    }
    m.rod(v(-2.0, 1.6, 0.0), v(3.6, 1.6, 0.0), 1.3, 12, 0xC9CBD9);
    for x in [-0.6, 0.9, 2.2] {
        m.rod(v(x - 0.12, 1.6, 0.0), v(x + 0.12, 1.6, 0.0), 1.42, 12, ORANGE);
    }
    m.rod(v(-6.0, 5.4, 0.0), v(-6.0, 9.0, 0.0), 0.09, 5, STEEL);
    m.glowing().sphere(v(-6.0, 9.1, 0.0), Vec3::splat(0.36), (5, 8), |_, _| RED).lit();
    // The board that all bases have.
    board(m, v(0.4, 4.9, 2.2), (7.4, 1.9), Corner::Round(0.25), (0.2, 0.14), CREAM, 0x2A3A66);
    write(m, Face::Stencil, "TRANQUIL LINKS", v(0.4, 5.2, 2.24), 0.95, 6.6, CREAM);
    write(m, Face::Stencil, "MEMBERS FLOAT FREE", v(0.4, 4.4, 2.24), 0.5, 6.2, BRASS);
    for x in [-2.4, 3.2] {
        m.rod(v(x, 0.0, 2.0), v(x, 4.4, 2.0), 0.1, 5, STEEL);
    }
}

/// The only grass for four hundred thousand kilometers.
fn links(m: &mut Shape) {
    let ring = |r: f32, i: i32| {
        let a = i as f32 / 20.0 * TAU;
        let wave = 1.0 + 0.13 * (a * 3.0).sin() + 0.06 * (a * 5.0).cos();
        v(a.cos() * r * wave, 0.0, -a.sin() * r * wave * 0.8)
    };
    let up = Vec3::Y;
    for i in 0..20 {
        let (a, b) = (ring(7.6, i), ring(7.6, i + 1));
        let (c, d) = (ring(6.8, i), ring(6.8, i + 1));
        m.quad(a, b, d + up * 0.9, c + up * 0.9, 0x3E7F5E);
        m.tri(v(0.0, 1.15, 0.0), c + up * 0.9, d + up * 0.9, if i % 4 < 2 { 0x5CB87A } else { 0x4FA86E });
    }
    m.rod(v(1.4, 1.0, -0.6), v(1.4, 8.4, -0.6), 0.1, 6, CREAM);
    // The flag stands by itself, as a wire holds it.
    for (z, back) in [(-0.6, false), (-0.62, true)] {
        let c = [v(1.4, 8.3, z), v(1.4, 6.2, z), v(5.0, 7.2, z)];
        if back { m.tri(c[2], c[1], c[0], RED) } else { m.tri(c[0], c[1], c[2], RED) };
    }
    m.lathe(v(1.4, 1.1, -0.6), &[(0.55, 0.0), (0.0, 0.03)], 12, |_| DARK);
    for (x, z) in [(-3.0, 1.6), (-1.0, 2.6), (3.6, 1.2)] {
        m.sphere(v(x, 1.45, z), Vec3::splat(0.45), (6, 9), |_, _| CREAM);
    }
    let mut sign = Shape::new();
    board(&mut sign, v(0.0, 3.0, 0.0), (6.4, 2.5), Corner::Notch(0.25), (0.2, 0.15), CREAM, 0x2F5B4C);
    write(&mut sign, Face::Stencil, "HOLE 19", v(0.0, 3.4, 0.04), 1.2, 5.4, CREAM);
    write(&mut sign, Face::Stencil, "PAR 3. OR 1.7 UP HERE", v(0.0, 2.35, 0.04), 0.55, 5.6, BRASS);
    for x in [-2.4, 2.4] {
        sign.rod(v(x, 0.0, -0.2), v(x, 3.0, -0.2), 0.12, 5, STEEL);
    }
    m.add(&sign, Transform::from_xyz(-7.5, 0.0, 6.0));
}

/// A saucer of tin that hangs from a crane, with its beam on.
fn visitor(m: &mut Shape) {
    let c = v(0.0, 12.0, 0.0);
    m.lathe(c, &[(0.0, -1.2), (2.4, -0.9), (5.6, 0.0), (5.6, 0.25), (2.7, 1.3), (0.0, 1.5)], 18, |i| if i == 2 { ORANGE } else { 0xC9CBD9 });
    m.glowing();
    m.lathe(c + Vec3::Y * 1.2, &[(2.1, 0.0), (1.8, 1.1), (1.0, 1.9), (0.0, 2.1)], 12, |_| 0x8FE3C0);
    for i in 0..12 {
        let (sin, cos) = (i as f32 / 12.0 * TAU).sin_cos();
        m.sphere(c + v(cos * 5.0, -0.32, sin * 5.0), Vec3::splat(0.34), (4, 6), |_, _| if i % 2 == 0 { WARM } else { 0x35E0E8 });
    }
    m.lit();
    // Whoever looks up from below sees a cow bell. The cow has a day off.
    m.rod(c + Vec3::Y * 3.2, c + Vec3::Y * 8.0, 0.08, 4, STEEL);
    for (x, z) in [(-3.4, 0.0), (3.4, 0.0)] {
        m.rod(c + v(x, 1.0, z), c + Vec3::Y * 8.0, 0.06, 4, STEEL);
    }
    m.rod(v(-11.0, 0.0, 0.0), v(-11.0, 21.4, 0.0), 0.42, 6, BRASS);
    m.cube(v(-11.0, 0.5, 0.0), v(3.2, 1.0, 3.2), DARK);
    truss(m, v(-13.0, 20.4, 0.0), v(2.0, 20.4, 0.0));
    m.cube(v(-13.2, 19.0, 0.0), v(2.0, 2.4, 2.0), DARK);
}

/// Hills of plaster that break the flat ground between the road and the canvas.
fn hill(m: &mut Shape, size: Vec3, seed: i32) {
    let from = m.count();
    m.blob(Vec3::ZERO, size, 0.3, seed, DUST[seed as usize % 3]);
    m.bend(from, |p| p / (size * size));
}

pub fn build(part: i32) -> Shape {
    let mut m = Shape::new();
    let mut put = |draw: &dyn Fn(&mut Shape), at: Transform| {
        let mut it = Shape::new();
        draw(&mut it);
        m.add(&it, at);
    };
    for i in 0..11 {
        let r = |k: i32| rand(i + part * 30 + 80, k);
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let size = v(7.0 + r(1) * 6.0, 2.6 + r(2) * 3.6, 6.0 + r(3) * 6.0);
        put(&|m| hill(m, size, i + part * 11), there(side * (39.0 + r(4) * 7.0), -0.4, 684.0 + part as f32 * 205.0 + i as f32 * 18.0));
    }
    if part == 0 {
        put(&base, turned(29.0, 752.0, -0.55, 1.15));
        put(&rocket, turned(-29.0, 838.0, 0.35, 0.95));
        put(&|m| brace(m, 0.0, 9.0), turned(-29.0, 842.0, 0.35, 1.0));
    } else {
        put(&links, turned(28.0, 905.0, -0.45, 1.0));
        put(&visitor, turned(-23.0, 985.0, 0.25, 1.0));
        put(&|m| rocket(m), turned(33.0, 1066.0, -0.4, 0.6));
    }
    m
}

/// For the test that nothing flickers.
#[cfg(test)]
pub fn samples() -> Vec<(&'static str, Shape)> {
    let all: [(&str, fn(&mut Shape)); 4] = [("rocket", rocket), ("moon base", base), ("moon links", links), ("visitor", visitor)];
    let made = |draw: fn(&mut Shape)| {
        let mut m = Shape::new();
        draw(&mut m);
        m
    };
    all.map(|(name, draw)| (name, made(draw))).into()
}
