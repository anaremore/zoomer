//! The other half of the snow film: a slope with a lift that goes nowhere, a jump that nobody has dared, and what
//! stands in front of the houses.

use super::{
    BRASS, CREAM, DARK, ORANGE, ROAD, STEEL, TEAL, WOOD,
    props::{brace, flat_tree, truss},
    rand,
    sets::beside,
    there, v,
};
use crate::{
    art::{Rgb, Shape},
    signs::{Corner, Face, board, write},
};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const WHITE: Rgb = 0xFFFFFF;
const ICE: Rgb = 0xD9E9F8;
const BEAM: Rgb = 0x5B3A28;
const RED: Rgb = 0xCF4F40;
const BLUE: Rgb = 0x3F78B5;
const PLANKS: [Rgb; 5] = [RED, 0xF3C04A, TEAL, BLUE, ORANGE];

/// Six pairs of skis against a rail, and somebody's clubs.
fn skis(m: &mut Shape, seed: i32) {
    for y in [0.8, 1.5] {
        m.rod(v(-2.4, y, 0.0), v(2.4, y, 0.0), 0.06, 5, WOOD);
    }
    for x in [-2.4, 2.4] {
        m.rod(v(x, -0.2, 0.0), v(x, 1.7, 0.0), 0.09, 5, WOOD);
    }
    for i in 0..6 {
        let x = -2.0 + i as f32 * 0.8;
        let color = PLANKS[(i + seed).rem_euclid(5) as usize];
        for (dx, high) in [(-0.13, 2.45), (0.13, 2.38)] {
            let lean = 0.10 + rand(i, seed) * 0.05;
            m.rod(v(x + dx, 0.0, 0.42), v(x + dx, high, 0.42 - high * lean * 1.6), 0.1, 4, color);
            m.rod(v(x + dx, high, 0.42 - high * lean * 1.6), v(x + dx, high + 0.3, 0.5 - high * lean * 1.6), 0.08, 4, color);
        }
    }
}

/// Two sledges, one of which has become a table.
fn sledges(m: &mut Shape) {
    for (x, turn, color) in [(-0.9f32, 0.2f32, RED), (1.0, -0.5, BLUE)] {
        let mut it = Shape::new();
        for side in [-0.38, 0.38] {
            it.rod(v(side, 0.08, -0.9), v(side, 0.08, 0.7), 0.05, 5, STEEL).rod(v(side, 0.08, 0.7), v(side, 0.5, 1.05), 0.05, 5, STEEL);
            for z in [-0.6, 0.4] {
                it.rod(v(side, 0.08, z), v(side, 0.42, z), 0.045, 4, WOOD);
            }
        }
        for k in 0..3 {
            it.cube(v((k - 1) as f32 * 0.3, 0.46, -0.05), v(0.25, 0.08, 1.8), color);
        }
        m.add(&it, Transform::from_xyz(x, 0.0, 0.0).with_rotation(Quat::from_rotation_y(turn)));
    }
    m.column(v(-0.9, 0.5, 0.0), 0.34, (0.16, 0.2), 9, CREAM).column(v(-0.7, 0.5, 0.4), 0.7, (0.12, 0.08), 8, TEAL);
}

/// Blows paper at the actors.
fn cannon(m: &mut Shape) {
    for (x, z) in [(-1.0, -0.8), (1.0, -0.8), (0.0, 1.2)] {
        m.rod(v(x, 0.0, z), v(0.0, 1.7, 0.0), 0.09, 5, DARK);
    }
    let turn = Quat::from_rotation_x(1.15);
    let p = |y: f32| v(0.0, 2.3, 0.0) + turn * v(0.0, y, 0.0);
    m.rod(p(-0.9), p(0.9), 0.85, 14, 0xF3C04A);
    m.rod(p(0.9), p(1.12), 0.95, 14, DARK);
    m.rod(p(1.12), p(1.15), 0.72, 14, ICE);
    m.rod(p(-1.0), p(-0.9), 0.62, 12, STEEL);
    m.rod(p(1.16), p(1.25), 0.2, 8, RED);
    m.cube(v(1.05, 1.2, 0.2), v(0.6, 0.9, 0.5), BLUE);
}

/// Built of blocks, with a chimney.
fn igloo(m: &mut Shape) {
    let rounds: Vec<(f32, f32)> = (0..=5).map(|i| (i as f32 / 5.0 * PI / 2.0).sin_cos()).map(|(sin, cos)| (cos * 3.2, sin * 2.9)).collect();
    m.lathe(Vec3::ZERO, &rounds, 14, |i| if i % 2 == 0 { WHITE } else { ICE });
    m.block((0.0, 1.9), (0.95, 0.0, 4.4), (0.75, 0.0, 4.4), ICE);
    m.cube(v(0.0, 0.75, 4.41), v(1.15, 1.5, 0.06), DARK);
    m.column(v(-1.3, 2.0, 0.0), 1.5, (0.26, 0.26), 8, DARK).column(v(-1.3, 3.5, 0.0), 0.15, (0.38, 0.38), 8, STEEL);
    board(m, v(2.7, 1.9, 3.4), (2.6, 0.95), Corner::Round(0.12), (0.1, 0.07), BEAM, RED);
    write(m, Face::Slab, "NO VACANCY", v(2.7, 1.9, 3.43), 0.55, 2.3, CREAM);
    m.rod(v(2.7, 0.0, 3.3), v(2.7, 1.6, 3.3), 0.09, 5, BEAM);
}

/// Falls towards +z. Who goes down it is stuffed with straw, and hangs on wires.
fn jump(m: &mut Shape) {
    let line = [(-17.0f32, 17.5f32), (-12.0, 14.2), (-6.0, 9.4), (0.0, 5.9), (6.0, 4.1), (10.5, 3.9)];
    let half = 1.9;
    for w in line.windows(2) {
        let ((z0, y0), (z1, y1)) = (w[0], w[1]);
        let p = |x: f32, k: bool, down: f32| if k { v(x, y1 - down, z1) } else { v(x, y0 - down, z0) };
        m.quad(p(-half, true, 0.0), p(half, true, 0.0), p(half, false, 0.0), p(-half, false, 0.0), WHITE);
        m.quad(p(-half, false, 0.5), p(half, false, 0.5), p(half, true, 0.5), p(-half, true, 0.5), BEAM);
        m.quad(p(half, true, 0.5), p(half, false, 0.5), p(half, false, 0.0), p(half, true, 0.0), WOOD);
        m.quad(p(-half, false, 0.5), p(-half, true, 0.5), p(-half, true, 0.0), p(-half, false, 0.0), WOOD);
        for x in [-half - 0.08, half + 0.08] {
            m.rod(p(x, false, -0.55), p(x, true, -0.55), 0.1, 5, RED);
        }
        for x in [-0.45, 0.45] {
            m.rod(p(x, false, -0.02), p(x, true, -0.02), 0.07, 4, ICE);
        }
        // What holds it up.
        for x in [-half, half] {
            m.rod(v(x * 1.25, 0.0, z0), p(x, false, 0.4), 0.16, 5, WOOD);
            m.rod(v(x * 1.25, 0.2, z0), p(x, true, 0.6), 0.09, 4, BEAM);
        }
        m.rod(v(-half * 1.2, y0 * 0.35, z0), v(half * 1.2, y0 * 0.35, z0), 0.09, 4, BEAM);
    }
    for x in [-half, half] {
        m.rod(v(x * 1.2, 0.0, 10.4), v(x, 3.5, 10.4), 0.16, 5, WOOD);
    }
    m.quad(v(-half, 3.4, 10.5), v(half, 3.4, 10.5), v(half, 3.9, 10.5), v(-half, 3.9, 10.5), RED);
    // The hut that one has to come out of.
    m.cube(v(0.0, 19.0, -18.4), v(4.4, 3.4, 2.8), RED);
    m.cube(v(0.0, 18.6, -16.97), v(1.6, 2.4, 0.06), DARK);
    for side in [-1.0f32, 1.0] {
        m.rod(v(side * 2.9, 20.5, -18.4), v(0.0, 22.3, -18.4), 0.4, 6, WHITE);
        m.rod(v(side * 1.9, 0.0, -19.5), v(side * 1.9, 17.4, -19.5), 0.18, 5, WOOD);
        truss(m, v(side * 1.9, 0.0, -17.2), v(side * 1.9, 17.4, -17.2));
    }
    board(m, v(0.0, 21.0, -16.9), (4.0, 0.9), Corner::Round(0.12), (0.1, 0.07), CREAM, BLUE);
    write(m, Face::Slab, "TEE OFF HERE", v(0.0, 21.0, -16.86), 0.6, 3.5, CREAM);
    // Leans far out over two very long putters.
    let c = v(0.0, 8.6, 15.0);
    for x in [-0.45, 0.45] {
        m.rod(c + v(x, -1.3, -1.6), c + v(x * 1.7, -0.5, 2.3), 0.09, 4, BRASS);
        m.cube(c + v(x * 1.7, -0.45, 2.4), v(0.5, 0.3, 0.2), STEEL);
        m.rod(c + v(x * 0.6, -1.0, 0.0), c + v(x * 0.5, 0.1, 0.5), 0.22, 7, BLUE);
        m.rod(c + v(x * 1.1, 1.0, 1.2), c + v(x * 2.2, 0.2, 0.1), 0.15, 6, RED);
        m.rod(c + v(x * 0.8, 1.0, 1.1), c + v(x * 0.8, 15.0, 1.1), 0.025, 3, DARK);
    }
    m.rod(c + v(0.0, 0.0, 0.45), c + v(0.0, 1.1, 1.2), 0.42, 9, RED);
    m.sphere(c + v(0.0, 1.6, 1.6), Vec3::splat(0.42), (6, 9), |_, _| 0xE3C48E);
    m.sphere(c + v(0.0, 1.78, 1.55), v(0.46, 0.34, 0.46), (5, 9), |_, _| CREAM);
    // The crane it hangs on.
    m.rod(v(6.0, 0.0, 16.1), v(6.0, 24.0, 16.1), 0.28, 6, 0xF3C04A).rod(v(7.6, 23.6, 16.1), v(-1.0, 23.6, 16.1), 0.24, 6, 0xF3C04A);
    m.rod(v(6.0, 19.5, 16.1), v(2.6, 23.5, 16.1), 0.12, 4, 0xF3C04A);
    m.cube(v(6.0, 0.4, 16.1), v(2.2, 0.8, 2.2), DARK);
}

/// Chairs for two, some with a bag that somebody forgot.
fn lift(m: &mut Shape, x: f32, (from, to): (f32, f32)) {
    let posts = ((to - from) / 30.0).round() as i32;
    let at = |s: f32, dx: f32, y: f32| there(x + dx, y, s).translation;
    let along = |i: i32| from + i as f32 * (to - from) / posts as f32;
    for i in 0..=posts {
        let s = along(i);
        let mut post = Shape::new();
        post.column(v(0.0, 0.0, 0.0), 12.6, (0.42, 0.28), 8, TEAL).cube(v(0.0, 12.7, 0.0), v(6.0, 0.35, 0.4), TEAL);
        for dx in [-2.6, 2.6] {
            post.rod(v(dx, 12.95, -0.9), v(dx, 12.95, 0.9), 0.16, 6, DARK);
        }
        post.blob(v(0.0, 0.0, 0.0), v(1.6, 0.7, 1.6), 0.15, i, WHITE);
        post.cube(v(0.0, 12.98, 0.0), v(1.6, 0.22, 0.6), WHITE);
        m.add(&post, there(x, 0.0, s));
    }
    for i in 0..posts {
        for (n, dx) in [-2.6, 2.6].into_iter().enumerate() {
            let (a, b) = (at(along(i), dx, 13.15), at(along(i + 1), dx, 13.15));
            let on = |t: f32| a.lerp(b, t) - Vec3::Y * 3.2 * t * (1.0 - t);
            for k in 0..4 {
                let k = k as f32 / 4.0;
                m.rod(on(k), on(k + 0.25), 0.055, 4, DARK);
            }
            for (k, t) in [0.28, 0.72].into_iter().enumerate() {
                let seed = i * 4 + n as i32 * 2 + k as i32;
                let place = there(x, 0.0, along(i) + (along(i + 1) - along(i)) * t).with_translation(on(t));
                m.add(&chair(seed), if n == 0 { place } else { place * Transform::from_rotation(Quat::from_rotation_y(PI)) });
            }
        }
    }
}

fn chair(seed: i32) -> Shape {
    let mut m = Shape::new();
    m.rod(v(0.0, 0.0, 0.0), v(0.0, -2.2, -0.35), 0.06, 5, STEEL);
    m.rod(v(-0.95, -2.2, -0.35), v(0.95, -2.2, -0.35), 0.06, 5, STEEL);
    for x in [-0.95, 0.95] {
        m.rod(v(x, -2.2, -0.35), v(x, -3.3, -0.25), 0.05, 4, STEEL);
    }
    let color = PLANKS[seed.rem_euclid(5) as usize];
    m.cube(v(0.0, -3.3, 0.1), v(2.0, 0.14, 0.8), color).cube(v(0.0, -2.85, -0.33), v(2.0, 0.7, 0.12), color);
    if seed % 3 == 1 {
        m.column(v(0.4, -3.22, 0.05), 1.25, (0.26, 0.3), 9, ORANGE).column(v(0.4, -2.3, 0.05), 0.14, (0.33, 0.33), 9, CREAM);
        for i in 0..4 {
            let a = i as f32 / 4.0 * TAU;
            let p = v(0.4 + a.cos() * 0.14, -2.0, 0.05 + a.sin() * 0.14);
            m.rod(p, p + v(a.cos() * 0.1, 0.8, a.sin() * 0.1), 0.03, 4, STEEL).cube(p + v(a.cos() * 0.1, 0.85, a.sin() * 0.1), v(0.2, 0.14, 0.12), DARK);
        }
    } else {
        m.cube(v(0.0, -3.17, 0.1), v(1.8, 0.14, 0.7), WHITE);
    }
    m
}

/// Bulbs from pole to pole, along the row of houses.
fn bulbs(m: &mut Shape, side: f32, (from, to): (f32, f32)) {
    let count = ((to - from) / 12.0) as i32;
    for i in 0..=count {
        let p = |j: i32| there(side * 16.6, 5.6, from + j as f32 * 12.0).translation;
        m.rod(p(i) - Vec3::Y * 5.6, p(i) + Vec3::Y * 0.2, 0.07, 5, BEAM);
        if i == count {
            break;
        }
        let (a, b) = (p(i), p(i + 1));
        let on = |t: f32| a.lerp(b, t) - Vec3::Y * 4.4 * t * (1.0 - t);
        for k in 0..6 {
            let t = k as f32 / 6.0;
            m.rod(on(t), on(t + 1.0 / 6.0), 0.03, 3, DARK);
            let color = [0xFFD27A, 0xF2735C, 0x6FD0C4][(k + i).rem_euclid(3) as usize];
            m.glowing().sphere(on(t + 1.0 / 12.0) - Vec3::Y * 0.2, v(0.17, 0.22, 0.17), (4, 6), |_, _| color).lit();
        }
    }
}

pub fn build(part: i32) -> Shape {
    let mut m = Shape::new();
    let mut put = |draw: &dyn Fn(&mut Shape), at: Transform| {
        let mut it = Shape::new();
        draw(&mut it);
        m.add(&it, at);
    };
    if part == 0 {
        for (i, (x, s)) in [(17.6, 1674.0), (-17.6, 1746.0), (17.6, 1779.0), (-17.7, 1822.0), (17.6, 1868.0)].into_iter().enumerate() {
            put(&|m| skis(m, i as i32), beside(x, s, 0.5));
        }
        for (x, s) in [(-17.6, 1668.0), (17.6, 1744.0), (-17.6, 1848.0)] {
            put(&sledges, beside(x, s, 0.4));
        }
        bulbs(&mut m, 1.0, (1800.0, 1860.0));
        bulbs(&mut m, -1.0, (1760.0, 1808.0));
        return m;
    }
    // Up the slope.
    for i in 0..14 {
        let r = |k: i32| rand(i + 1700, k);
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let size = v(8.0 + r(1) * 6.0, 2.4 + r(2) * 3.4, 7.0 + r(3) * 6.0);
        put(&|m| {
            let from = m.count();
            m.blob(Vec3::ZERO, size, 0.16, i, if i % 3 == 0 { ICE } else { WHITE });
            m.bend(from, |p| p / (size * size));
        }, there(side * (40.0 + r(4) * 5.0), -0.5, 1950.0 + i as f32 * 9.4));
        for q in 0..2 {
            let x = side * (if side < 0.0 { 35.0 } else { 18.5 } + r(q + 5) * 5.0);
            let s = 1948.0 + i as f32 * 9.4 + q as f32 * 4.0;
            if side < 0.0 || !(1975.0..2050.0).contains(&s) {
                let tree = flat_tree(6.0 + r(q + 8) * 6.0, if q == 0 { 0x3F7A6E } else { 0x4F8F7E }, Some(WHITE));
                put(&|m| _ = m.add(&tree, Transform::IDENTITY), there(x, 0.0, s) * Transform::from_rotation(Quat::from_rotation_y(r(q + 11) * 3.0)));
            }
        }
    }
    put(&jump, there(27.0, 0.0, 2024.0) * Transform::from_rotation(Quat::from_rotation_y(-0.42)));
    put(&|m| brace(m, 3.4, 5.0), there(27.0, 0.0, 2030.0));
    put(&igloo, beside(-22.0, 1996.0, 0.8));
    put(&cannon, beside(17.8, 1962.0, 0.9));
    put(&cannon, beside(-17.8, 2046.0, 0.9));
    put(&|m| skis(m, 7), beside(-17.6, 1974.0, 0.5));
    lift(&mut m, -29.0, (1948.0, 2074.0));
    debug_assert!(ROAD.curvature(2000.0).abs() < 0.02);
    m
}

/// For the test that nothing flickers.
#[cfg(test)]
pub fn samples() -> Vec<(&'static str, Shape)> {
    let all: [(&str, fn(&mut Shape)); 6] =
        [("skis", |m| skis(m, 1)), ("sledges", sledges), ("cannon", cannon), ("igloo", igloo), ("jump", jump), ("chair", |m| *m = chair(1))];
    let made = |draw: fn(&mut Shape)| {
        let mut m = Shape::new();
        draw(&mut m);
        m
    };
    all.map(|(name, draw)| (name, made(draw))).into()
}
