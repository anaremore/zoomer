//! What is lit along the mountain road, so that there is something to see and to aim for between
//! the city and the valley.

use super::*;
use crate::steel::{footing, lattice};

const STEEL: Rgb = 0x6B6A96;
const DIM: Rgb = 0x46446C;
const NAVY: Rgb = 0x1E3C5C;
const NET: Rgb = 0x8494C8;
const VERMILION: Rgb = 0xD9583B;
const CREAM: Rgb = 0xFFF0C8;
const MINT: Rgb = 0x5CF0A8;

/// Driving ranges on the outside of two bends: from, to and the side.
const RANGES: [(f32, f32, f32); 2] = [(1812.0, 1884.0, 1.0), (2432.0, 2504.0, -1.0)];
/// Between two poles of a net.
const BAY: f32 = 18.0;
const NET_AT: f32 = 17.6;
/// Shelters with machines, all where the road is straight. Middle and side.
const SHELTERS: [(f32, f32); 4] = [(1757.0, -1.0), (1999.0, 1.0), (2251.0, 1.0), (2614.0, -1.0)];
/// Gates at the foot of the way up to each pagoda.
const GATES: [(f32, f32); 3] = [(1652.0, -1.0), (2338.0, 1.0), (2522.0, -1.0)];

/// Whether a tree there would stand in the way of something here.
pub fn taken(x: f32, s: f32) -> bool {
    let right = |side: f32| x * side > 0.0;
    RANGES.iter().any(|&(a, b, side)| right(side) && x.abs() < 40.0 && (a - 6.0..b + 4.0).contains(&s))
        || GATES.iter().any(|&(at, side)| right(side) && x.abs() < 34.0 && (s - at).abs() < 7.0)
        || SHELTERS.iter().any(|&(at, side)| right(side) && x.abs() < 21.0 && (s - at).abs() < 7.0)
}

pub(super) fn build(plot: &mut Plot) {
    for (i, (from, to, side)) in RANGES.into_iter().enumerate() {
        range(plot, (from, to), side, i as i32);
    }
    for (i, (s, side)) in SHELTERS.into_iter().enumerate() {
        let mut it = Shape::new();
        shelter(&mut it, i as i32);
        plot.put(&it, side * 14.8, 0.0, s, inward(side));
        plot.lamp(side * 13.2, 1.6, s, COOL, 0.8, 9.0);
    }
    for (s, side) in GATES {
        let mut it = Shape::new();
        torii(&mut it);
        plot.put(&it, side * 19.0, ground_at(side * 18.0, s), s, inward(side));
    }
    for (s, big, small) in [
        (1773.0, "PAR 4 PASS  1200 M", "DRIFT FOR EAGLE"),
        (2236.0, "BOGEY HAIRPINS  300 M", "KEEP BOTH HANDS ON THE CLUB"),
        (2600.0, "VALLEY GREEN  400 M", "NO SHANKING INTO THE CEDARS"),
    ] {
        let mut it = Shape::new();
        gantry(&mut it, big, small);
        plot.put(&it, 0.0, 0.0, s, 0.0);
    }
    for (x, s) in [(-46.0, 1940.0), (52.0, 2300.0), (-48.0, 2668.0)] {
        let mut it = Shape::new();
        mast(&mut it);
        plot.put(&it, x, ground_at(x, s) - 0.5, s, 0.3);
    }
}

/// A net on tall poles that keeps the balls of a driving range off the road, or most of them.
fn range(plot: &mut Plot, (from, to): (f32, f32), side: f32, seed: i32) {
    let high = 19.0;
    let bays = ((to - from) / BAY).round() as i32;
    let foot = |i: i32| {
        let s = from + i as f32 * BAY;
        let y = ground_at(side * NET_AT, s).max(-3.0);
        at(ROAD, side * NET_AT, y, s)
    };
    for i in 0..=bays {
        let s = from + i as f32 * BAY;
        let base = foot(i);
        let mut it = Shape::new();
        it.column(v(0.0, -3.0, 0.0), high + 3.0, (0.3, 0.18), 7, STEEL);
        it.glowing().column(v(0.0, high * 0.55, 0.0), 0.4, (0.36, 0.36), 7, CYAN).surface(Surface::Lit);
        // Lamps that look away from the road, and a row that lets one see the others.
        it.cube(v(0.0, high + 0.1, 0.0), v(3.6, 0.3, 0.3), DIM);
        for x in [-1.25, 0.0, 1.25] {
            it.cube(v(x, high + 0.55, 0.0), v(1.0, 0.62, 0.42), DIM);
            it.glowing().cube(v(x, high + 0.55, 0.24), v(0.82, 0.44, 0.06), CREAM).cube(v(x, high + 0.55, -0.24), v(0.82, 0.44, 0.06), CREAM);
            it.surface(Surface::Lit);
        }
        plot.at(s).add(&it, Transform::from_translation(base).with_rotation(facing(ROAD, s, 0.0) * Quat::from_rotation_y(inward(side) * 0.5)));
        if i == bays {
            break;
        }
        // Few cables, and thick ones: many thin ones would only be a gray cloud from here.
        let next = foot(i + 1);
        let p = |t: f32, y: f32| base.lerp(next, t) + Vec3::Y * y;
        let m = plot.at(s);
        for y in [2.4, 6.4, 10.4, 14.4, 18.4] {
            m.rod(p(0.0, y), p(1.0, y), 0.055, 4, NET);
        }
        for t in 1..5 {
            m.rod(p(t as f32 / 5.0, 2.4), p(t as f32 / 5.0, 18.4), 0.045, 4, NET);
        }
        // What it has caught so far.
        m.glowing();
        for k in 0..4 {
            let r = |c: i32| rand(seed * 50 + i * 5 + k, c);
            m.sphere(p(0.1 + 0.8 * r(1), 3.0 + 14.0 * r(2)), Vec3::splat(0.2), (4, 6), |_, _| CREAM);
        }
        m.surface(Surface::Lit);
    }
    // The sign stands out from the first pole, for whoever comes up the road.
    let mut sign = Shape::new();
    let (w, h) = (3.0, 7.6);
    signs::board(&mut sign, Vec3::ZERO, (w, h), Corner::Round(0.25), (0.4, 0.14), DARK, NAVY);
    sign.glowing();
    signs::rim(&mut sign, v(0.0, 0.0, 0.03), (w, h), Corner::Round(0.25), 0.12, 0.13, CYAN);
    for (text, y, size, color) in [("24H", 2.75, 1.25, AMBER), ("NIGHT", 1.55, 0.95, CREAM), ("RANGE", 0.55, 0.95, CREAM), ("PAR 3", -2.95, 0.8, MINT)] {
        signs::write(&mut sign, Face::Road, text, v(0.0, y, 0.04), size, w - 0.6, color);
    }
    // A ball on its tee.
    signs::disk(&mut sign, v(0.0, -0.85, 0.05), 0.62, CREAM);
    signs::sheet(&mut sign, v(0.0, -1.5, 0.045), (0.62, 0.16), Corner::Round(0.07), AMBER);
    sign.tri(v(-0.13, -1.56, 0.045), v(0.0, -2.4, 0.045), v(0.13, -1.56, 0.045), AMBER);
    sign.surface(Surface::Lit);
    for y in [-2.4, 2.4] {
        sign.cube(v(side * 1.75, y, -0.2), v(0.9, 0.16, 0.16), STEEL);
    }
    let base = foot(0);
    let place = base + facing(ROAD, from, 0.0) * v(-side * 2.1, 8.6, 0.25);
    plot.at(from).add(&sign, Transform::from_translation(place).with_rotation(facing(ROAD, from, 0.0)));
    plot.lamp(side * 12.5, 8.0, from + 1.0, CYAN, 0.8, 10.0);
}

/// A roof with four machines under it, and lanterns. The front is +z.
fn shelter(m: &mut Shape, seed: i32) {
    let half = 3.7;
    m.cube(v(0.0, -0.1, 0.0), v(half * 2.0, 0.5, 1.7), CONCRETE[0]);
    m.cube(v(0.0, 1.5, -0.62), v(half * 2.0 - 0.3, 2.7, 0.12), DIM);
    for x in [-half + 0.2, half - 0.2] {
        m.cube(v(x, 1.6, 0.6), v(0.22, 2.9, 0.22), TIMBER);
        m.cube(v(x, 1.6, -0.6), v(0.22, 2.9, 0.22), TIMBER);
    }
    // The roof leans back, so that its lit edge is what one sees first.
    let (w, front, back) = (half + 0.35, 1.15, -0.95);
    let p = |x: f32, y: f32, z: f32| v(x * w, y, z);
    m.quad(p(-1.0, 3.62, front), p(1.0, 3.62, front), p(1.0, 3.1, back), p(-1.0, 3.1, back), 0x3C4674);
    m.quad(p(1.0, 3.3, front), p(-1.0, 3.3, front), p(-1.0, 2.9, back), p(1.0, 2.9, back), TIMBER);
    for side in [-1.0, 1.0] {
        let q = [p(side, 3.3, front), p(side, 2.9, back), p(side, 3.1, back), p(side, 3.62, front)];
        if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], 0x3C4674) } else { m.quad(q[3], q[2], q[1], q[0], 0x3C4674) };
    }
    m.quad(p(-1.0, 3.3, front), p(1.0, 3.3, front), p(1.0, 3.62, front), p(-1.0, 3.62, front), DARK);
    m.glowing().cube(v(0.0, 3.46, front + 0.03), v(w * 2.0 - 0.3, 0.13, 0.06), CYAN).surface(Surface::Lit);
    for k in 0..4 {
        let mut it = Shape::new();
        vending_machine(&mut it, [0x4E8CFF, PAINT, 0x2F9E78, 0xFFB638][k], seed * 4 + k as i32 + 80);
        m.add(&it, Transform::from_xyz(k as f32 * 1.42 - 2.13, 0.15, -0.1));
    }
    for x in [-2.85, -0.95, 0.95, 2.85] {
        lantern(m, v(x, 3.25, 0.92), 0.62, 0xFFE3B0);
    }
    // What it is called, above the roof where one reads it from far off.
    let mut sign = Shape::new();
    signs::board(&mut sign, Vec3::ZERO, (3.4, 1.15), Corner::Round(0.18), (0.2, 0.1), DARK, 0x201C44);
    let mut word = Shape::new();
    word.glowing();
    kana(&mut word, "コーヒー", 0.72, false, AMBER);
    sign.add(&word, Transform::from_xyz(0.0, 0.0, 0.1));
    for side in [-1.0, 1.0] {
        // One to each way along the road.
        m.add(&sign, Transform::from_xyz(side * 0.12, 4.35, 0.1).with_rotation(Quat::from_rotation_y(side * PI / 2.0)));
    }
    m.rod(v(0.0, 3.2, 0.1), v(0.0, 3.9, 0.1), 0.08, 5, STEEL);
}

/// Across the whole road, with a lit board in its middle.
fn gantry(m: &mut Shape, big: &str, small: &str) {
    let x = 15.1;
    for side in [-1.0, 1.0] {
        for z in [-0.4, 0.4] {
            m.cube(v(side * x, 4.4, z), v(0.26, 9.4, 0.26), STEEL);
        }
        for y in [2.0, 4.4, 6.8] {
            m.rod(v(side * x, y - 1.1, -0.4), v(side * x, y + 1.1, 0.4), 0.07, 4, STEEL);
        }
        footing(m, v(side * x, 0.0, 0.0), 0.42, 0.7, CONCRETE[1]);
        m.glowing().sphere(v(side * x, 9.5, 0.0), Vec3::splat(0.24), (4, 7), |_, _| AMBER).surface(Surface::Lit);
    }
    lattice(m, (-x, x), Vec2::new(8.7, 0.0), (0.9, 0.8), STEEL);
    let (w, h) = (13.4, 2.9);
    let c = v(0.0, 8.9, 0.75);
    signs::board(m, c, (w, h), Corner::Round(0.3), (0.3, 0.16), DARK, NAVY);
    m.glowing();
    signs::rim(m, c + Vec3::Z * 0.02, (w, h), Corner::Round(0.3), 0.14, 0.13, CYAN);
    signs::write(m, Face::Road, big, c + v(0.0, 0.42, 0.03), 1.45, w - 1.2, CREAM);
    signs::write(m, Face::Road, small, c + v(0.0, -0.82, 0.03), 0.72, w - 1.2, AMBER);
    m.surface(Surface::Lit);
}

/// A red and white mast with a lamp on top that one sees from everywhere.
fn mast(m: &mut Shape) {
    const RED: Rgb = 0xE2453C;
    let (high, parts) = (36.0, 6);
    let wide = |t: f32| mix(2.6, 0.45, t);
    let corner = |k: usize, t: f32| {
        let (x, z) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][k % 4];
        v(x * wide(t), high * t, z * wide(t))
    };
    for i in 0..parts {
        let (a, b) = (i as f32 / parts as f32, (i + 1) as f32 / parts as f32);
        let color = if i % 2 == 0 { RED } else { 0xE6E2F0 };
        for k in 0..4 {
            m.rod(corner(k, a), corner(k, b), 0.17, 5, color);
            m.rod(corner(k, a), corner(k + 1, b), 0.08, 4, color);
            m.rod(corner(k, b), corner(k + 1, b), 0.09, 4, color);
        }
    }
    for k in 0..4 {
        m.rod(corner(k, 0.0) - Vec3::Y * 5.0, corner(k, 0.0), 0.2, 5, CONCRETE[1]);
    }
    m.rod(v(0.0, high - 0.5, 0.0), v(0.0, high + 4.0, 0.0), 0.12, 5, STEEL);
    // Dishes that listen to the city and to the valley.
    for (y, turn) in [(24.0, 0.4), (28.0, 2.9)] {
        let mut dish = Shape::new();
        dish.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.9, 0.25), (1.35, 0.7), (0.9, 0.35), (0.0, 0.12)], 10, |_| PAINT);
        m.add(&dish, Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(PI / 2.0)).with_translation(Quat::from_rotation_y(turn) * v(0.0, 0.0, 1.3) + Vec3::Y * y));
    }
    m.glowing();
    m.sphere(v(0.0, high + 4.2, 0.0), Vec3::splat(0.7), (6, 9), |_, _| 0xFF5C52);
    for k in [0, 2] {
        m.sphere(corner(k, 0.5) * v(1.1, 1.0, 1.1), Vec3::splat(0.36), (4, 7), |_, _| 0xFF5C52);
    }
    m.surface(Surface::Lit);
}

/// A gate to walk through and two stone lanterns, facing +z.
fn torii(m: &mut Shape) {
    for x in [-2.7, 2.7] {
        m.rod(v(x * 1.08, -3.5, 0.0), v(x, 6.0, 0.0), 0.33, 9, VERMILION);
        m.column(v(x * 1.05, -0.3, 0.0), 0.7, (0.5, 0.46), 9, DARK);
    }
    m.cube(v(0.0, 4.7, 0.0), v(6.9, 0.5, 0.36), VERMILION);
    m.cube(v(0.0, 5.45, 0.05), v(0.75, 1.0, 0.44), DARK);
    m.glowing().cube(v(0.0, 5.45, 0.3), v(0.5, 0.74, 0.05), AMBER).surface(Surface::Lit);
    // The beam on top rises towards both ends.
    for i in 0..6 {
        let p = |i: i32| {
            let x = i as f32 / 3.0 - 1.0;
            v(x * 4.5, 6.25 + 0.55 * x * x * x.abs(), 0.0)
        };
        let (a, b) = (p(i), p(i + 1));
        m.rod(a, b, 0.36, 6, VERMILION).rod(a + Vec3::Y * 0.42, b + Vec3::Y * 0.42, 0.3, 6, 0x3C4674);
    }
    for x in [-4.6, 4.6] {
        let base = v(x, 0.0, 1.0);
        m.column(base - Vec3::Y * 2.5, 2.9, (0.62, 0.6), 6, CONCRETE[1]);
        m.column(base + Vec3::Y * 0.4, 1.1, (0.24, 0.24), 6, CONCRETE[0]);
        m.column(base + Vec3::Y * 1.5, 0.25, (0.4, 0.6), 6, CONCRETE[1]);
        m.glowing().column(base + Vec3::Y * 1.75, 0.65, (0.4, 0.4), 6, WARM).surface(Surface::Lit);
        m.column(base + Vec3::Y * 2.4, 0.55, (0.85, 0.12), 6, CONCRETE[0]);
    }
}

/// One of each, for the test that looks for flickering.
#[cfg(test)]
pub fn samples() -> Vec<(&'static str, Shape)> {
    let made = |draw: &dyn Fn(&mut Shape)| {
        let mut m = Shape::new();
        draw(&mut m);
        m
    };
    vec![
        ("shelter", made(&|m| shelter(m, 0))),
        ("pass gantry", made(&|m| gantry(m, "PAR 4 PASS", "DRIFT FOR EAGLE"))),
        ("mast", made(&mast)),
        ("torii", made(&torii)),
    ]
}
