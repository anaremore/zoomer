//! What encloses the room: walls with pillars and pictures, the ceiling with its beams, and the four columns.

use sim::casino::{ATRIUM, COLUMNS, HIGH};

use super::{kit::*, light::{NECK, PILLARS, SCONCE, SUN}, *};
use crate::signs::disk;

/// The walls from the bottom up: panels, plaster, and what is above the rail.
const PANEL: Rgb = 0x5C2F28;
const WALL: Rgb = 0xA8473C;
const STRIPE: Rgb = 0xBC5A48;
const FRIEZE: Rgb = 0x2B4858;
const CEILING: Rgb = 0x34284A;
const BEAM: Rgb = 0x6B3A2C;

pub fn draw(m: &mut Shape) {
    let (front, back) = (-FRONT - 0.8, -BACK);
    let gap = 0.03;
    wall(m, v(-ROOM + gap, 0.0, front), Vec3::NEG_Z, front - back, 0.0);
    wall(m, v(ROOM - gap, 0.0, back), Vec3::Z, front - back, 0.0);
    wall(m, v(-ROOM, 0.0, back + gap), Vec3::X, ROOM * 2.0, 0.0);
    wall(m, v(ROOM, 0.0, front - gap), Vec3::NEG_X, ROOM - DOOR - 0.4, 0.0);
    wall(m, v(-DOOR - 0.4, 0.0, front - gap), Vec3::NEG_X, ROOM - DOOR - 0.4, 0.0);
    wall(m, v(DOOR + 0.4, 0.0, front - gap), Vec3::NEG_X, DOOR * 2.0 + 0.8, DOOR_HIGH + 0.45);
    ceiling(m, front, back);
    columns(m);
    pillars(m);
    slats(m);
    pictures(m);
}

/// A wall from its lower left, as seen by whoever looks at it.
fn wall(m: &mut Shape, from: Vec3, along: Vec3, w: f32, low: f32) {
    let out = along.cross(Vec3::Y);
    let p = |x: f32, y: f32, off: f32| from + along * x + Vec3::Y * y + out * off;
    let mut band = |x: (f32, f32), y: (f32, f32), off: f32, color: Rgb| {
        if y.1 > low {
            m.quad(p(x.0, y.0.max(low), off), p(x.1, y.0.max(low), off), p(x.1, y.1, off), p(x.0, y.1, off), color);
        }
    };
    for (y, color) in [((0.0, 1.2), PANEL), ((1.2, 3.8), WALL), ((3.8, HIGH), FRIEZE)] {
        band((0.0, w), y, 0.0, color);
    }
    let count = (w / 0.8).round();
    for i in 0..count as i32 {
        let x = |t: f32| (i as f32 + t) * w / count;
        band((x(0.36), x(0.64)), (1.2, 3.8), 0.012, STRIPE);
        if i % 2 == 0 {
            band((x(0.2), x(1.8).min(w)), (0.26, 1.0), 0.03, WOOD);
            // Teeth under the ceiling.
            band((x(0.2), x(1.0)), (6.06, 6.3), 0.03, 0xB07C30);
        }
    }
    // Rails with an edge of their own, so that they get a line.
    let mut rail = |y: f32, high: f32, deep: f32, color: Rgb| {
        if y > low {
            let (a, b) = (y - high / 2.0, y + high / 2.0);
            m.quad(p(0.0, a, deep), p(w, a, deep), p(w, b, deep), p(0.0, b, deep), color);
            m.quad(p(0.0, b, deep), p(w, b, deep), p(w, b, 0.0), p(0.0, b, 0.0), color);
            m.quad(p(0.0, a, 0.0), p(w, a, 0.0), p(w, a, deep), p(0.0, a, deep), color);
        }
    };
    rail(0.10, 0.20, 0.05, WALNUT);
    rail(1.2, 0.13, 0.07, BRASS);
    rail(3.84, 0.18, 0.08, BRASS);
}

/// Beams with small lamps between them, and a higher part over the tables with a sun on it.
fn ceiling(m: &mut Shape, front: f32, back: f32) {
    let (wide, from, to, high) = ATRIUM;
    let (near, far) = (-from, -to);
    let mut flat = |x: (f32, f32), z: (f32, f32)| _ = m.quad(v(x.0, HIGH, z.0), v(x.1, HIGH, z.0), v(x.1, HIGH, z.1), v(x.0, HIGH, z.1), CEILING);
    for x in [(-ROOM, -wide), (wide, ROOM)] {
        flat(x, (back, front));
    }
    for z in [(back, far), (near, front)] {
        flat((-wide, wide), z);
    }
    for i in 0..11 {
        let z = 73.8 + i as f32 * 3.2;
        let open = (far - 0.3..near + 0.3).contains(&z);
        for (a, b) in if open { vec![(-ROOM, -wide - 0.2), (wide + 0.2, ROOM)] } else { vec![(-ROOM, ROOM)] } {
            m.cube(v((a + b) / 2.0, HIGH - 0.17, z), v(b - a, 0.34, 0.30), BEAM);
            m.cube(v((a + b) / 2.0, HIGH - 0.36, z), v(b - a, 0.05, 0.12), BRASS);
        }
        // Like the dimples of a ball.
        for k in 0..13 {
            let c = v((k as f32 - 6.0) * 3.6, HIGH, z + 1.6);
            if c.z > front || (c.x.abs() < wide + 0.6 && (far - 0.6..near + 0.6).contains(&c.z)) {
                continue;
            }
            let p = |i: i32, r: f32, y: f32| c + v((i as f32 / 10.0 * TAU).cos() * r, y, (i as f32 / 10.0 * TAU).sin() * r);
            for i in 0..10 {
                m.quad(p(i, 0.36, 0.0), p(i + 1, 0.36, 0.0), p(i + 1, 0.27, -0.07), p(i, 0.27, -0.07), BRASS);
                m.glowing().tri(c - Vec3::Y * 0.05, p(i, 0.27, -0.05), p(i + 1, 0.27, -0.05), 0xF3B45E).lit();
            }
        }
    }
    // The sun: rays from its middle to the edges.
    let (c, deep) = (v(0.0, high, (near + far) / 2.0), near - far);
    let edge = |i: i32| {
        // Once around, with a point in every corner.
        let (side, t) = (i.rem_euclid(40) / 10, (i.rem_euclid(40) % 10) as f32 / 10.0 * 2.0 - 1.0);
        let (x, z) = [(t, -1.0), (1.0, t), (-t, 1.0), (-1.0, -t)][side as usize];
        c + v(x * wide, 0.0, z * deep / 2.0)
    };
    for i in 0..40 {
        m.tri(c, edge(i), edge(i + 1), if i % 2 == 0 { 0x8E3B3C } else { 0x4A2A48 });
        let long = if i % 2 == 0 { 0.62 } else { 0.40 };
        let (a, b) = (c.lerp(edge(i), 0.14), c.lerp(edge(i), long));
        m.rod(a - Vec3::Y * 0.03, b - Vec3::Y * 0.03, 0.045, 4, BRASS);
    }
    m.lathe(c - Vec3::Y * 0.22, &[(0.0, 0.0), (1.1, 0.02), (1.3, 0.10), (1.3, 0.22)], 28, |i| if i == 0 { GOLD } else { BRASS });
    let c = (near + far) / 2.0;
    for (at, size) in [
        (v(-wide - 0.1, 0.0, c), v(0.2, 0.0, deep + 0.4)), (v(wide + 0.1, 0.0, c), v(0.2, 0.0, deep + 0.4)),
        (v(0.0, 0.0, near + 0.1), v(wide * 2.0, 0.0, 0.2)), (v(0.0, 0.0, far - 0.1), v(wide * 2.0, 0.0, 0.2)),
    ] {
        m.cube(at + Vec3::Y * (HIGH + high) / 2.0, size + Vec3::Y * (high - HIGH), PALM);
        m.cube(at + Vec3::Y * (HIGH - 0.08), size + v(0.24, 0.34, 0.24), BEAM);
        m.cube(at + Vec3::Y * (HIGH - 0.27), size + v(0.30, 0.08, 0.30), BRASS);
        // Light from behind the edge.
        m.glowing().cube(at + Vec3::Y * (HIGH + 0.16), size + v(0.12, 0.10, 0.12), 0xFFD98C).lit();
    }
    // On both sides, as the lamps over the cards hang before the far one.
    let mut name = Shape::new();
    neon(&mut name, Face::Script, "The Lucky Lie", v(0.0, 0.06, 0.05), 1.5, 8.6, GOLD);
    name.glowing();
    for side in [-1.0f32, 1.0] {
        for (y, long) in [(0.26, 2.4), (0.0, 3.1), (-0.26, 2.4)] {
            name.rod(v(side * 4.6, y, 0.05), v(side * (4.6 + long), y, 0.05), 0.035, 5, if y == 0.0 { ROSE } else { AQUA });
        }
    }
    for side in [-1.0f32, 1.0] {
        m.add(&name, Transform::from_xyz(side * wide, (HIGH + high) / 2.0 + 0.12, c).with_rotation(Quat::from_rotation_y(-side * FRAC_PI_2)));
    }
}

/// Tees, four times as high as a person, that hold the ceiling up.
fn columns(m: &mut Shape) {
    for it in COLUMNS {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.55, 0.0), (0.55, 0.30), (0.44, 0.38), (0.36, 0.44), (0.36, 1.5), (0.36, 1.78), (0.36, NECK - 0.2)], 18, |i| match i { 0 | 1 => BRASS, 2 | 3 => 0x24646A, 4 => 0xD9693F, _ => PALM });
        // Ribs up to the ring of light, and the cup over it.
        for k in 0..9 {
            let a = k as f32 / 9.0 * TAU;
            let out = v(a.cos(), 0.0, a.sin()) * 0.37;
            m.rod(foot + out + Vec3::Y * 1.8, foot + out + Vec3::Y * (NECK - 0.2), 0.035, 4, 0x4FA59E);
        }
        m.lathe(foot + Vec3::Y * (NECK - 0.2), &[(0.46, 0.0), (0.52, 0.08), (0.46, 0.16)], 18, |_| BRASS);
        m.glowing().lathe(foot + Vec3::Y * (NECK - 0.04), &[(0.40, 0.0), (0.44, 0.07), (0.36, 0.12)], 18, |_| 0xFFE2A0).lit();
        m.lathe(foot + Vec3::Y * (NECK + 0.08), &[(0.34, 0.0), (0.42, 0.5), (0.66, 1.1), (1.02, 1.58), (1.02, HIGH - NECK - 0.08)], 18, |i| if i == 3 { BRASS } else { 0xE8B277 });
    }
}

/// Pillars that stand out of the walls, each with a light that shows the wall around it.
fn pillars(m: &mut Shape) {
    let mut one = Shape::new();
    one.cube(v(0.0, 0.62, 0.12), v(0.62, 1.24, 0.30), WALNUT);
    one.cube(v(0.0, 3.55, 0.10), v(0.50, 4.62, 0.24), PALM);
    for x in [-0.14, 0.14] {
        one.cube(v(x, 3.55, 0.225), v(0.09, 4.3, 0.03), 0x4FA59E);
    }
    for (y, w) in [(1.28, 0.66), (5.92, 0.62), (6.12, 0.76), (6.34, 0.92)] {
        one.cube(v(0.0, y, 0.12), v(w, 0.16, 0.30 + (w - 0.6) * 0.5), BRASS);
    }
    // Two cups, foot to foot.
    let c = v(0.0, SCONCE, 0.40);
    one.cube(c - Vec3::Z * 0.10, v(0.16, 0.30, 0.18), BRASS);
    one.lathe(c + Vec3::Y * 0.05, &[(0.05, 0.0), (0.20, 0.26)], 12, |_| BRASS).lathe(c - Vec3::Y * 0.31, &[(0.20, 0.0), (0.05, 0.26)], 12, |_| BRASS);
    one.glowing().lathe(c + Vec3::Y * 0.31, &[(0.19, 0.0), (0.13, 0.10), (0.0, 0.14)], 12, |_| LIGHT).lathe(c - Vec3::Y * 0.31, &[(0.0, -0.14), (0.13, -0.10), (0.19, 0.0)], 12, |_| LIGHT).lit();
    for (x, s, turn) in PILLARS {
        m.add(&one, stand(x, 0.0, s, turn));
    }
}

/// Slats over the cage and beside it, and the sun that nobody in here has seen today.
fn slats(m: &mut Shape) {
    let mut row = |x: (f32, f32), y: (f32, f32), at: Transform| {
        let mut it = Shape::new();
        it.cube(v((x.0 + x.1) / 2.0, (y.0 + y.1) / 2.0, 0.04), v(x.1 - x.0, y.1 - y.0, 0.05), WALNUT);
        let count = ((x.1 - x.0) / 0.44) as i32;
        for i in 0..count {
            let at = mix(x.0, x.1, (i as f32 + 0.5) / count as f32);
            it.cube(v(at, (y.0 + y.1) / 2.0, 0.14), v(0.20, y.1 - y.0, 0.16), if i % 2 == 0 { 0xA8653F } else { 0xBC7648 });
        }
        for y in [y.0, y.1] {
            it.cube(v((x.0 + x.1) / 2.0, y, 0.16), v(x.1 - x.0 + 0.1, 0.12, 0.24), BRASS);
        }
        m.add(&it, at);
    };
    let back = Transform::from_xyz(0.0, 0.0, -BACK);
    row((2.2, 11.9), (4.1, 6.2), back);
    row((13.4, 22.4), (1.4, 6.2), back);
    let sun = |m: &mut Shape, c: Vec3, size: f32| {
        for i in 0..24 {
            let a = i as f32 / 24.0 * TAU;
            let (way, side) = (v(a.cos(), a.sin(), 0.0), v(-a.sin(), a.cos(), 0.0) * 0.05 * size);
            let long = [1.0, 0.62, 0.8, 0.62][i % 4] * size;
            m.tri(c + way * 0.3 * size + side, c + way * 0.3 * size - side, c + way * long, [BRASS, GOLD][i % 2]);
        }
        disk(m, c + Vec3::Z * 0.02, 0.34 * size, CLAY);
        disk(m, c + Vec3::Z * 0.03, 0.26 * size, GOLD);
    };
    // The big one is lit, as it is what the aisle of the machines leads to.
    m.glowing();
    for i in 0..24 {
        let a = i as f32 / 24.0 * TAU;
        let (way, side) = (v(a.cos(), a.sin(), 0.0), v(-a.sin(), a.cos(), 0.0));
        let long = [2.2, 1.45, 1.8, 1.45][i % 4];
        m.tri(SUN + way * 0.92 + side * 0.12, SUN + way * 0.92 - side * 0.12, SUN + way * long, [0xFFC24A, 0xFF8A3C][i % 2]);
    }
    disk(m, SUN + Vec3::Z * 0.02, 0.84, 0xFFD873);
    disk(m, SUN + Vec3::Z * 0.03, 0.70, 0xE8683A);
    disk(m, SUN + Vec3::Z * 0.04, 0.54, 0xFFB040);
    m.rod(v(13.5, 6.32, SUN.z + 0.04), v(22.3, 6.32, SUN.z + 0.04), 0.035, 5, 0xFFC24A);
    m.lit();
    sun(m, v(4.0, 5.3, -BACK + 0.26), 0.8);
    sun(m, v(10.0, 5.3, -BACK + 0.26), 0.8);
}

/// Big pictures of what everybody here would rather be doing.
fn pictures(m: &mut Shape) {
    let paint = |seed: i32, (w, h): (f32, f32)| {
        let mut it = Shape::new();
        signs::board(&mut it, Vec3::ZERO, (w, h), Corner::Step(0.18), (0.1, 0.09), BRASS, 0xF3C27A);
        let (half, low) = (w / 2.0 - 0.14, -h / 2.0 + 0.14);
        // The sun with its rays, and hills in front of it.
        let sun = v((rand(seed, 1) - 0.5) * w * 0.5, 0.05, 0.02);
        for k in 0..9 {
            let a = |k: f32| (k + 0.25) / 9.0 * PI;
            let far = (h / 2.0 - 0.2).min(1.5);
            ray(&mut it, sun, (a(k as f32), a(k as f32 + 0.5)), far, 0xF7D9A0);
        }
        disk(&mut it, sun + Vec3::Z * 0.01, h * 0.20, CLAY);
        for (k, color) in [0xB4603F, 0x2E7D78, 0x1F5E58].into_iter().enumerate() {
            let z = 0.045 + k as f32 * 0.012;
            let tall = h * (0.42 - k as f32 * 0.11);
            let y = |x: f32| low + tall * (0.62 + 0.38 * (x * (0.9 - k as f32 * 0.2) + rand(seed, k as i32 + 5) * 6.0).sin());
            for i in 0..24 {
                let x = |i: i32| mix(-half, half, i as f32 / 24.0);
                it.quad(v(x(i), low, z), v(x(i + 1), low, z), v(x(i + 1), y(x(i + 1)), z), v(x(i), y(x(i)), z), color);
            }
        }
        // A flag on the last green.
        let foot = v(half * (0.75 - rand(seed, 9) * 0.5), low + h * 0.12, 0.085);
        it.quad(foot, foot + Vec3::X * 0.05, foot + v(0.05, h * 0.5, 0.0), foot + v(0.0, h * 0.5, 0.0), CREAM);
        it.tri(foot + v(0.05, h * 0.5, 0.0), foot + v(0.05, h * 0.33, 0.0), foot + v(0.6, h * 0.415, 0.0), GOLD);
        it
    };
    for (i, (s, w)) in [(-102.0, 6.4), (-80.0, 6.4)].into_iter().enumerate() {
        m.add(&paint(i as i32 * 7 + 3, (w, 2.9)), stand(-ROOM + 0.16, 3.7, s, FRAC_PI_2));
    }
    for (i, s) in [-101.0, -91.0, -81.0].into_iter().enumerate() {
        m.add(&paint(i as i32 * 5 + 40, (7.6, 2.4)), stand(ROOM - 0.16, 4.5, s, -FRAC_PI_2));
    }
}

fn ray(m: &mut Shape, at: Vec3, (from, to): (f32, f32), far: f32, color: Rgb) {
    let tip = |a: f32| at + v(a.cos() * far, a.sin() * far, 0.0);
    m.tri(at, tip(from), tip(to), color);
}
