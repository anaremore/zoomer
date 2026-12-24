//! What is right beside the road, where it goes by fastest: walls, logs and nets instead of one fence all the way
//! down, trees that are no pines, and what people leave at the edge of a meadow.

use std::{f32::consts::FRAC_PI_2, sync::LazyLock};

use sim::COURSE_LENGTH;

use super::{ground::stand, props::is_taken, *};
use crate::{
    art::{Shape, Surface},
    signs::{Corner, Face, board, write},
};

const STONES: [Rgb; 4] = [0xB4AFB4, 0xC6C0BE, 0x9C97A6, 0xA8A09C];
const RED: Rgb = 0xD0503C;
const YELLOW: Rgb = 0xF4C93E;
const BARK: Rgb = 0x8A5636;
/// Every kind of fence goes on for so long.
const RUN: f32 = 120.0;

/// Five meters of what stands there. x is away from the road, z along it.
pub fn fence(m: &mut Shape, side: f32, s: f32) {
    let k = (s / 5.0).round() as i32;
    let r = |i: i32| rand(k * 2 + i32::from(side > 0.0), i + 60);
    match ((s / RUN).floor() as i32 * 3 + i32::from(side > 0.0) * 2).rem_euclid(4) {
        0 => {
            for y in [0.55, 1.05] {
                m.cube(v(0.25, y, 0.0), v(0.12, 0.2, 5.1), if y < 1.0 { CREAM } else { 0xF7E7C4 });
            }
            m.cube(v(0.25, 0.45, 2.3), v(0.24, 1.7, 0.24), WOOD);
        }
        1 => {
            // Stones without mortar, and flowers where some earth has got in between.
            m.cube(v(0.42, 0.2, 0.0), v(0.4, 1.0, 5.02), 0x7F7A8C);
            for row in 0..2 {
                let mut z = -2.5;
                for i in 0..5 {
                    let long = if i == 4 { 2.5 - z } else { 0.75 + r(row * 5 + i) * 0.5 };
                    let deep = 0.52 + r(row * 5 + i + 10) * 0.12;
                    let y = 0.08 + row as f32 * 0.46;
                    m.cube(v(0.42, y + 0.215, z + long / 2.0), v(deep, 0.42, long - 0.05), STONES[(r(row * 5 + i + 20) * 3.99) as usize]);
                    z += long;
                }
            }
            for i in 0..4 {
                m.cube(v(0.42, 1.04 + r(i + 30) * 0.04, -1.87 + i as f32 * 1.25), v(0.68, 0.17, 1.19), STONES[i as usize]);
            }
            if r(40) < 0.4 {
                for i in 0..5 {
                    m.sphere(v(0.3 + r(i + 42) * 0.3, 1.18, (r(i + 48) - 0.5) * 2.2), v(0.17, 0.14, 0.2), (3, 6), |_, _| if i % 2 == 0 { 0xE88BC4 } else { 0xF7D65A });
                }
            }
        }
        2 => {
            // The net of a proper race.
            for (y, high, color) in [(0.72, 0.8, ORANGE), (1.17, 0.1, CREAM), (0.27, 0.1, CREAM)] {
                m.cube(v(0.3, y, 0.0), v(0.05, high, 5.0), color);
            }
            for i in 0..10 {
                m.cube(v(0.3, 0.72, -2.25 + i as f32 * 0.5), v(0.075, 0.8, 0.07), 0xD9682B);
            }
            m.rod(v(0.4, -0.4, 2.3), v(0.4, 1.45, 2.3), 0.07, 6, CREAM);
            if k.rem_euclid(4) == 1 {
                m.cube(v(0.25, 0.72, 0.0), v(0.06, 0.74, 3.9), BLUE);
                let mut words = Shape::new();
                write(&mut words, Face::Slab, ["FORE!", "DOWNHILL LIE", "LEAN BACK"][(k / 4).rem_euclid(3) as usize], Vec3::ZERO, 0.62, 3.5, CREAM);
                m.add(&words, Transform::from_xyz(0.2, 0.72, 0.0).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)));
            }
        }
        _ => {
            // Whole trunks, one on the other.
            for (y, thick) in [(0.26, 0.27), (0.76, 0.24)] {
                m.rod(v(0.42, y, -2.45), v(0.42, y, 2.45), thick, 8, if y < 0.5 { BARK } else { 0x9C6440 });
                for z in [-2.46, 2.46] {
                    m.rod(v(0.42, y, z), v(0.42, y, z * 1.006), thick * 0.8, 8, 0xE3BE86);
                }
            }
            for x in [0.1, 0.74] {
                m.rod(v(x, -0.4, 1.2), v(x, 1.12, 1.2), 0.08, 5, BEAM);
            }
        }
    }
    // They show the snow plow where the road is.
    if k.rem_euclid(5) == 0 {
        for i in 0..6 {
            let y = i as f32 * 0.62 - 0.3;
            m.rod(v(0.95, y, -1.0), v(0.95, y + 0.62, -1.0), 0.085, 6, if i % 2 == 0 { RED } else { SNOW });
        }
    }
}

// ------------------------------------------------------------------ Trees

/// Whatever grows there.
pub fn tree(m: &mut Shape, p: Vec3, size: f32, seed: i32) {
    match (rand(seed, 90) * 10.0) as i32 {
        0..=4 => ground::pine(m, p, size, seed),
        5..=6 => larch(m, p, size, seed),
        7..=8 => birch(m, p, size, seed),
        _ => {
            // A family.
            for (i, at) in [(0.0, 0.0), (2.3, 1.1), (-1.2, 2.2), (1.0, -1.9)].into_iter().enumerate() {
                ground::pine(m, p + v(at.0, 0.0, at.1), size * (0.75 - i as f32 * 0.15), seed + i as i32);
            }
        }
    }
}

/// Slim, of many thin skirts, and more gold than green.
fn larch(m: &mut Shape, p: Vec3, size: f32, seed: i32) {
    let color = [0xD9B94A, 0xC4BE4E, 0xE0A94A][(rand(seed, 91) * 2.99) as usize];
    m.rod(p - Vec3::Y * 1.5, p + Vec3::Y * 6.0 * size, 0.17 * size, 5, BARK);
    for i in 0..5 {
        let k = i as f32;
        let from = m.count();
        let sway = v(rand(seed, 92 + i) - 0.5, 0.0, rand(seed, 97 + i) - 0.5) * 0.35 * size;
        let base = p + sway + Vec3::Y * (1.5 + k * 1.2) * size;
        m.column(base, (1.75 - k * 0.12) * size, ((1.5 - k * 0.25) * size, 0.0), 7, color);
        let c = base + Vec3::Y * 0.2 * size;
        m.bend(from, |q| (q - c) * v(1.0, 0.45, 1.0));
    }
}

fn birch(m: &mut Shape, p: Vec3, size: f32, seed: i32) {
    let r = |i: i32| rand(seed, 100 + i);
    let top = p + v((r(1) - 0.5) * 1.2, 5.2, (r(2) - 0.5) * 1.2) * size;
    let low = p - Vec3::Y * 1.2;
    m.rod(low, top, 0.17 * size, 6, 0xF1ECE2);
    for i in 0..4 {
        let t = 0.27 + i as f32 * 0.13 + r(3 + i) * 0.05;
        let q = low.lerp(top, t);
        m.rod(q, q + (top - low) * 0.02, 0.18 * size, 6, 0x5A5262);
    }
    for i in 0..4 {
        let a = i as f32 * 2.1 + r(10) * 6.0;
        let out = if i == 3 { 0.0 } else { 1.05 };
        let c = p.lerp(top, 0.72 + i as f32 * 0.11) + v(a.cos() * out, 0.0, a.sin() * out) * size;
        let from = m.count();
        m.surface(Surface::Leaves).sphere(c, v(1.45, 1.15, 1.45) * size * (1.0 - i as f32 * 0.08), (5, 8), |_, _| if i % 2 == 0 { 0xA9CF55 } else { 0xBFD65E });
        m.bend(from, |q| q - c);
        m.lit();
    }
}

// ------------------------------------------------------------------ Things

/// What stands at the edge of the meadow: across, along, and which.
static THINGS: LazyLock<Vec<(f32, f32, usize)>> = LazyLock::new(|| {
    let mut all = Vec::new();
    let mut s = 70.0;
    while s < COURSE_LENGTH - 280.0 {
        let i = all.len();
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let x = side * 20.4;
        if !is_taken(x, s) && ROAD.curvature(s) * side < 0.012 {
            all.push((x, s, i % 6));
            s += 30.0 + rand(i as i32, 120) * 34.0;
        } else {
            s += 7.0;
        }
    }
    all
});

/// Whether a tree would grow through one of them.
pub fn is_near(x: f32, s: f32) -> bool {
    THINGS.iter().any(|t| (t.0 - x).hypot(t.1 - s) < 5.5)
}

pub fn thing(which: usize, seed: i32) -> Shape {
    let mut m = Shape::new();
    match which {
        0 => logs(&mut m),
        1 => signpost(&mut m, seed),
        2 => rocks(&mut m, seed),
        3 => shrine(&mut m),
        4 => trough(&mut m),
        _ => racks(&mut m, seed),
    }
    m
}

fn logs(m: &mut Shape) {
    for (row, count) in [(0, 5), (1, 4), (2, 3)] {
        for i in 0..count {
            let r = 0.4 - rand(i, row + 130) * 0.05;
            let c = v((i as f32 - (count - 1) as f32 / 2.0) * 0.82, 0.38 + row as f32 * 0.7, 0.0);
            let far = 1.9 + rand(i, row + 134) * 0.25;
            m.rod(c - Vec3::Z * 2.2, c + Vec3::Z * far, r, 9, if (i + row) % 2 == 0 { BARK } else { 0x9C6440 });
            m.rod(c + Vec3::Z * far, c + Vec3::Z * (far + 0.02), r * 0.84, 9, 0xEBC98F);
            m.rod(c + Vec3::Z * (far + 0.02), c + Vec3::Z * (far + 0.04), r * 0.4, 8, 0xCB9A5C);
        }
    }
    for x in [-2.25, 2.25] {
        m.rod(v(x, -0.6, 1.2), v(x, 1.5, 1.2), 0.1, 5, BEAM);
    }
}

/// How far it is on foot, for those whose car has given up.
fn signpost(m: &mut Shape, seed: i32) {
    const WAYS: [(&str, &str); 6] = [
        ("19TH HOLE", "2 H"), ("REGRET", "5 MIN"), ("CHEESE", "40 MIN"), ("YOUR BALL", "?"), ("FLAT GROUND", "3 H"), ("BACK UP", "ALL DAY"),
    ];
    m.rod(v(0.0, -0.8, 0.0), v(0.0, 4.5, 0.0), 0.12, 7, WOOD);
    m.column(v(0.0, 4.5, 0.0), 0.25, (0.2, 0.0), 7, RED);
    for i in 0..3 {
        let (name, time) = WAYS[(seed as usize * 3 + i) % WAYS.len()];
        let way = if i % 2 == 0 { 1.0 } else { -1.0 };
        let c = v(way * 0.55, 3.95 - i as f32 * 0.8, 0.17);
        let (near, far, tip) = (-1.3, 1.3, 1.75);
        let p = |x: f32, y: f32, z: f32| c + v(x * way, y, z);
        for (big, z, color) in [(0.07, -0.03, DARK), (0.0, 0.0, YELLOW)] {
            let edge = [p(near - big, -0.32 - big, z), p(far, -0.32 - big, z), p(tip + big * 1.4, 0.0, z), p(far, 0.32 + big, z), p(near - big, 0.32 + big, z)];
            for k in 1..4 {
                let c = [edge[0], edge[k], edge[k + 1]];
                m.tri(c[0], c[1], c[2], if way > 0.0 { color } else { DARK });
                m.tri(c[2], c[1], c[0], if way > 0.0 { DARK } else { color });
            }
        }
        write(m, Face::Slab, name, c + v(-way * 0.02, 0.08, 0.025), 0.46, 2.5, DARK);
        write(m, Face::Slab, time, c + v(-way * 0.02, -0.2, 0.025), 0.22, 2.0, 0x8A5A2A);
    }
}

fn rocks(m: &mut Shape, seed: i32) {
    for (i, (x, z, size)) in [(0.0, 0.0, 1.7), (1.9, 0.7, 1.0), (-1.6, 0.9, 0.8), (0.7, 1.7, 0.5)].into_iter().enumerate() {
        m.blob(v(x, size * 0.35, z), v(1.1, 0.85, 1.0) * size, 0.34, seed * 7 + i as i32, STONES[(seed as usize + i) % 4]);
    }
    ground::pine(m, v(-0.4, 0.5, -1.8), 0.7, seed);
    for i in 0..9 {
        let a = i as f32 * 0.7;
        let q = v(a.cos() * (2.6 + rand(i, seed) * 0.8), 0.14, a.sin() * 1.6 + 1.0);
        m.cube(q, v(0.26, 0.22, 0.26), if i % 2 == 0 { 0xE88BC4 } else { 0xFFFFFF });
    }
}

/// Somebody has put a ball there, under a little roof. It cannot hurt.
fn shrine(m: &mut Shape) {
    m.cube(v(0.0, 0.3, 0.0), v(1.5, 1.6, 1.1), STONES[1]);
    m.cube(v(0.0, 1.16, 0.0), v(1.75, 0.14, 1.35), STONES[2]);
    m.cube(v(0.0, 2.07, -0.38), v(1.3, 1.74, 0.14), 0x3E6FA8);
    for x in [-0.62, 0.62] {
        m.cube(v(x, 2.1, 0.0), v(0.12, 1.8, 0.86), SNOW);
        m.quad(v(0.0, 3.75, 0.72), v(x * 1.75, 2.85, 0.72), v(x * 1.75, 2.85, -0.6), v(0.0, 3.75, -0.6), BEAM);
        m.quad(v(0.0, 3.75, -0.6), v(x * 1.75, 2.85, -0.6), v(x * 1.75, 2.85, 0.72), v(0.0, 3.75, 0.72), BEAM);
        m.cube(v(x * 0.7, 1.36, 0.3), v(0.2, 0.26, 0.2), 0xC4673F);
        m.sphere(v(x * 0.7, 1.62, 0.3), v(0.24, 0.2, 0.24), (4, 7), |_, _| 0xE2557A);
    }
    let gable = [v(-0.7, 2.98, 0.4), v(0.7, 2.98, 0.4), v(0.0, 3.6, 0.4)];
    m.tri(gable[0], gable[1], gable[2], SNOW);
    m.rod(v(0.0, 1.2, 0.0), v(0.0, 1.75, 0.0), 0.07, 6, AMBER);
    m.add(&props::golf_ball(0.36, SNOW, 0xC9CFDC), Transform::from_xyz(0.0, 2.1, 0.0));
}

/// Half a trunk that always runs over.
fn trough(m: &mut Shape) {
    m.cube(v(0.0, 0.42, 0.0), v(4.2, 0.85, 1.2), BARK);
    m.cube(v(0.0, 0.855, 0.0), v(3.9, 0.03, 0.9), 0x6FC4E8);
    for x in [-1.6, 1.6] {
        m.cube(v(x, 0.4, 0.0), v(0.2, 0.96, 1.32), BEAM);
    }
    m.cube(v(-1.0, 0.9, -0.85), v(0.34, 2.9, 0.34), WOOD);
    m.rod(v(-1.0, 1.75, -0.7), v(-1.0, 1.65, -0.05), 0.07, 6, DARK);
    m.rod(v(-1.0, 0.86, -0.03), v(-1.0, 1.62, -0.03), 0.045, 5, 0xCDEBFA);
    board(m, v(0.9, 2.0, -0.6), (2.3, 0.8), Corner::Round(0.12), (0.1, 0.07), WOOD, CREAM);
    write(m, Face::Hand, "RADIATORS ONLY", v(0.9, 2.0, -0.57), 0.42, 2.0, DARK);
    for x in [0.0, 1.8] {
        m.rod(v(x, -0.5, -0.74), v(x, 1.8, -0.74), 0.06, 5, BEAM);
    }
}

/// Hay that dries on poles, as it does where no machine will go.
fn racks(m: &mut Shape, seed: i32) {
    for i in 0..3 {
        let c = v(i as f32 * 2.7 - 2.7, 0.0, rand(i, seed + 140) * 1.4);
        m.rod(c - Vec3::Y * 0.6, c + Vec3::Y * 3.1, 0.09, 5, BEAM);
        m.lathe(c, &[(0.95, 0.35), (1.1, 0.9), (0.85, 1.9), (0.35, 2.7), (0.0, 2.85)], 8, |k| if k % 2 == 0 { STRAW } else { 0xDDB352 });
        for (y, long) in [(0.75, 1.5), (1.6, 1.15)] {
            m.rod(c + v(-long, y, 0.1), c + v(long, y + 0.1, -0.1), 0.05, 4, WOOD);
        }
    }
}

/// All of them, a few to a piece.
pub fn build() -> Vec<Piece> {
    THINGS
        .chunks(6)
        .map(|few| {
            let mut m = Shape::new();
            for &(x, s, which) in few {
                m.add(&thing(which, s as i32 % 50), stand(x, s, -x.signum() * (FRAC_PI_2 - 0.75)));
            }
            Piece { afar: ground::FAR, ..Piece::from(m) }
        })
        .collect()
}

/// For the test that nothing flickers.
#[cfg(test)]
pub fn samples() -> Vec<(String, Shape)> {
    let mut all: Vec<(String, Shape)> = (0..6).map(|i| (format!("verge {i}"), thing(i, 3))).collect();
    all.extend((0..4).map(|i| {
        let mut m = Shape::new();
        fence(&mut m, 1.0, i as f32 * RUN + 25.0);
        (format!("edge {i}"), m)
    }));
    all.extend((0..12).map(|i| {
        let mut m = Shape::new();
        tree(&mut m, Vec3::ZERO, 1.5, i);
        (format!("hill tree {i}"), m)
    }));
    all
}
