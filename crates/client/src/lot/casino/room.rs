//! The inside of the casino. The sun doesn't get in here, so everything is painted as the lamps in here show it: see
//! `lamplight`. That costs nothing while playing, and it looks the same from outside through the open front.

use sim::casino::{ATRIUM, BAR, CAGE, COLUMNS, DEALER, HIGH, POKER, PRIZE, SLOTS, SOFAS, STOOLS, TABLE, TUBS};

use super::*;
use crate::signs::disk;

const CARPET: [Rgb; 3] = [0x1F5E58, 0x2B746B, 0xC98E32];
const WOOD: Rgb = 0x7C4530;
const LEATHER: Rgb = 0xB4563C;
pub const FELT: Rgb = 0x1F7A50;
const POKER_FELT: Rgb = 0x1D6A6A;
const PLASTER: Rgb = 0xF6DDB4;

/// Lamps: where, how far they reach, and how strong.
const LAMPS: [(Vec3, f32, f32); 11] = [
    (v3(0.0, 5.4, 89.5), 13.0, 1.0), (v3(-14.5, 4.6, 90.0), 10.0, 0.8), (v3(-15.0, 5.6, 100.5), 11.0, 0.7), (v3(-14.0, 4.6, 78.0), 11.0, 0.85),
    (v3(7.0, 4.8, 77.5), 9.0, 0.8), (v3(20.0, 5.6, 100.0), 11.0, 0.8), (v3(20.0, 5.6, 90.0), 11.0, 0.8), (v3(20.0, 5.6, 80.0), 11.0, 0.8),
    (v3(12.6, 5.6, 90.0), 10.0, 0.6), (v3(0.0, 4.2, 104.0), 10.0, 0.75), (v3(-21.0, 5.0, 88.0), 9.0, 0.5),
];

const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// How bright and in what color something at `p` that faces `way` is.
fn lit(p: Vec3, way: Vec3) -> Vec3 {
    let mut all = v3(0.43, 0.38, 0.40) + Vec3::splat(0.05 * way.y.max(0.0));
    for (at, reach, strong) in LAMPS {
        let to = at - p;
        let far = to.length();
        if far < reach {
            let faces = 0.35 + 0.65 * (to / far.max(0.01)).dot(way).max(0.0);
            all += v3(1.0, 0.86, 0.66) * strong * faces * (1.0 - far / reach).powi(2) * 1.35;
        }
    }
    all.min(v3(1.12, 1.08, 1.02))
}

/// What the lamps in here make of it. What glows stays as it is.
pub fn lamplight(m: &Shape) -> Shape {
    let mut out = Shape::new();
    for mut face in m.faces() {
        if face.colors[0][3] != 0.0 {
            let way = face.way();
            for (color, p) in face.colors.iter_mut().zip(face.at) {
                let bright = lit(p, way);
                for i in 0..3 {
                    color[i] = (color[i] * bright[i]).min(1.0);
                }
                color[3] = 0.0;
            }
        }
        out.put(&face);
    }
    out
}

pub fn build() -> Shape {
    let mut m = Shape::new();
    shell(&mut m);
    slots(&mut m);
    bar(&mut m);
    cage(&mut m);
    tables(&mut m);
    chandelier(&mut m);
    lounge(&mut m);
    walls(&mut m);
    lamplight(&m)
}

/// A wall in pieces small enough for the light to change along it. From its lower left, as seen by whoever looks at it.
fn wall(m: &mut Shape, from: Vec3, along: Vec3, w: f32, (low, high): (f32, f32)) {
    let count = (w / 2.0).ceil() as i32;
    let out = along.cross(Vec3::Y);
    let p = |i: i32, y: f32, off: f32| from + along * (w * i as f32 / count as f32) + Vec3::Y * y + out * off;
    for i in 0..count {
        for (a, b, color) in [(low, 1.2, WOOD), (1.2, 3.8, PLASTER), (3.8, high, 0xE9C9A0)] {
            let a = a.max(low);
            if b > a {
                m.quad(p(i, a, 0.0), p(i + 1, a, 0.0), p(i + 1, b, 0.0), p(i, b, 0.0), color);
            }
        }
        // A rail, and rays in the plaster over it.
        if low < 1.0 {
            m.quad(p(i, 1.14, 0.05), p(i + 1, 1.14, 0.05), p(i + 1, 1.26, 0.05), p(i, 1.26, 0.05), BRASS);
        }
        if i % 2 == 0 && low < 3.0 {
            m.quad(p(i, 1.7, 0.03), p(i + 1, 1.7, 0.03), p(i + 1, 1.78, 0.03), p(i, 1.78, 0.03), 0xE4C79C);
        }
        m.quad(p(i, 3.74, 0.05), p(i + 1, 3.74, 0.05), p(i + 1, 3.9, 0.05), p(i, 3.9, 0.05), PALM);
    }
}

fn shell(m: &mut Shape) {
    let (front, back) = (-FRONT, -BACK);
    // The carpet: diamonds, with a path of its own to the tables.
    let size = 1.5;
    let (across, along) = ((ROOM * 2.0 / size) as i32, ((front - back) / size) as i32);
    for a in 0..across {
        for b in 0..along {
            let (x, z) = (-ROOM + a as f32 * size, back + b as f32 * size);
            let c = v(x + size / 2.0, 0.004, z + size / 2.0);
            let path = c.x.abs() < 3.0 && c.z > 93.5;
            let (base, mark) = if path { (0x9C4B35, 0xB4603F) } else { (CARPET[0], CARPET[1]) };
            m.floor((x, x + size), (z, z + size), 0.004, base);
            let r = size * 0.36;
            let at = c + Vec3::Y * 0.006;
            m.quad(at + v(0.0, 0.0, r), at + v(r, 0.0, 0.0), at + v(0.0, 0.0, -r), at + v(-r, 0.0, 0.0), mark);
            if (a + b) % 2 == 0 {
                let r = r * 0.4;
                let at = at + Vec3::Y * 0.006;
                m.quad(at + v(0.0, 0.0, r), at + v(r, 0.0, 0.0), at + v(0.0, 0.0, -r), at + v(-r, 0.0, 0.0), CARPET[2]);
            }
        }
    }
    let gap = 0.03;
    wall(m, v(-ROOM + gap, 0.0, front - 0.8), Vec3::NEG_Z, front - back - 0.8, (0.0, HIGH));
    wall(m, v(ROOM - gap, 0.0, back), Vec3::Z, front - back - 0.8, (0.0, HIGH));
    wall(m, v(-ROOM, 0.0, back + gap), Vec3::X, ROOM * 2.0, (0.0, HIGH));
    wall(m, v(ROOM, 0.0, front - 0.8 - gap), Vec3::NEG_X, ROOM - DOOR - 0.4, (0.0, HIGH));
    wall(m, v(-DOOR - 0.4, 0.0, front - 0.8 - gap), Vec3::NEG_X, ROOM - DOOR - 0.4, (0.0, HIGH));
    wall(m, v(DOOR + 0.4, 0.0, front - 0.8 - gap), Vec3::NEG_X, DOOR * 2.0 + 0.8, (DOOR_HIGH + 0.45, HIGH));
    // The ceiling, with a higher one over the tables.
    let (wide, from, to, high) = ATRIUM;
    let (near, far) = (-from, -to);
    let mut ceiling = |x: (f32, f32), z: (f32, f32), y: f32| {
        let (a, b) = (((x.1 - x.0) / 3.0).round().max(1.0) as i32, ((z.1 - z.0) / 3.0).round().max(1.0) as i32);
        for i in 0..a {
            for k in 0..b {
                let p = |i: i32, k: i32| v(mix(x.0, x.1, i as f32 / a as f32), y, mix(z.0, z.1, k as f32 / b as f32));
                m.quad(p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1), if (i + k) % 2 == 0 { 0xE6C79B } else { 0xDDBA8A });
            }
        }
    };
    ceiling((-ROOM, -wide), (back, front - 0.8), HIGH);
    ceiling((wide, ROOM), (back, front - 0.8), HIGH);
    ceiling((-wide, wide), (back, far), HIGH);
    ceiling((-wide, wide), (near, front - 0.8), HIGH);
    ceiling((-wide, wide), (far, near), high);
    let (c, deep) = ((near + far) / 2.0, near - far);
    for (at, size) in [
        (v(-wide - 0.1, 0.0, c), v(0.2, 0.0, deep + 0.4)), (v(wide + 0.1, 0.0, c), v(0.2, 0.0, deep + 0.4)),
        (v(0.0, 0.0, near + 0.1), v(wide * 2.0, 0.0, 0.2)), (v(0.0, 0.0, far - 0.1), v(wide * 2.0, 0.0, 0.2)),
    ] {
        m.cube(at + Vec3::Y * (HIGH + high) / 2.0, size + Vec3::Y * (high - HIGH), 0x2A6E69);
        m.cube(at + Vec3::Y * (HIGH - 0.05), size + v(0.14, 0.22, 0.14), BRASS);
        // Light from behind the edge.
        m.glowing().cube(at + Vec3::Y * (HIGH + 0.34), size + v(0.05, 0.10, 0.05), 0xFFE0A0).lit();
    }
    for it in COLUMNS {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.55, 0.0), (0.55, 0.35), (0.42, 0.42), (0.36, 1.2), (0.36, 4.6), (0.62, 6.2), (0.95, HIGH)], 16, |i| match i { 0 | 1 => BRASS, 5 => 0xE9C9A0, _ => PALM });
    }
    for (i, it) in TUBS.into_iter().enumerate() {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.55, 0.0), (0.78, 0.7), (0.8, 0.82), (0.66, 0.82), (0.0, 0.78)], 14, |i| if i == 1 { BRASS } else { CLAY });
        for k in 0..11 {
            // Leaves like swords.
            let a = k as f32 * 2.4 + i as f32;
            let lean = 0.25 + (k % 4) as f32 * 0.22;
            let (root, tip) = (foot + Vec3::Y * 0.78, foot + v(a.cos() * lean * 1.9, 2.5 - lean, a.sin() * lean * 1.9));
            let side = v(-a.sin(), 0.0, a.cos()) * 0.12;
            let middle = root.lerp(tip, 0.45) + Vec3::Y * 0.12;
            let color = [0x4E8A5C, 0x3F7A54, 0x68A070][k % 3];
            m.tri(root, middle + side, middle - side, color).tri(middle - side, middle + side, tip, color);
            m.tri(root, middle - side, middle + side, color).tri(middle + side, middle - side, tip, color);
        }
    }
    // The clock that every casino leaves out, and what they wrote instead.
    let mut words = Shape::new();
    signs::board(&mut words, v(0.0, 0.0, 0.2), (6.4, 1.0), Corner::Round(0.3), (0.12, 0.08), BRASS, NIGHT);
    neon(&mut words, Face::Deco, "THERE IS NO CLOCK IN HERE", v(0.0, 0.0, 0.24), 0.42, 5.8, LIGHT);
    m.add(&words, stand(0.0, 5.45, FRONT + 0.85, PI));
}

/// One machine, its front at z = 0 and looking along it. What is on its reels is no win, as always.
fn machine(m: &mut Shape, i: i32) {
    let r = |k: i32| rand(i + 2500, k);
    let color = [PALM, CLAY, 0x35809A, BRASS][i.rem_euclid(4) as usize];
    let glow = [GOLD, AQUA, 0xFF9A4A, LIGHT][(i * 7).rem_euclid(4) as usize];
    m.cube(v(0.0, 0.45, -0.35), v(0.86, 0.9, 0.6), color);
    m.block((0.9, 1.75), (0.43, -0.66, -0.05), (0.43, -0.66, -0.22), CREAM);
    m.cube(v(0.0, 1.98, -0.42), v(0.86, 0.46, 0.44), color);
    m.cube(v(0.0, 0.93, 0.0), v(0.9, 0.1, 0.34), BRASS);
    m.cube(v(0.0, 0.3, -0.04), v(0.5, 0.16, 0.12), CHROME);
    let tilt = |y: f32| -0.05 - (y - 0.9) / 0.85 * 0.17 + 0.012;
    let glass = |m: &mut Shape, x: (f32, f32), y: (f32, f32), out: f32, color: Rgb| {
        m.quad(v(x.0, y.0, tilt(y.0) + out), v(x.1, y.0, tilt(y.0) + out), v(x.1, y.1, tilt(y.1) + out), v(x.0, y.1, tilt(y.1) + out), color);
    };
    glass(m, (-0.38, 0.38), (1.08, 1.66), 0.0, NIGHT);
    m.glowing();
    for k in 0..3 {
        let x = -0.25 + k as f32 * 0.25;
        glass(m, (x - 0.11, x + 0.11), (1.16, 1.58), 0.01, 0xFFF6E0);
        let what = [GOLD, CLAY, PALM, 0x35809A, 0x5E8A5C][(r(k + 1) * 5.0) as usize % 5];
        disk(m, v(x, 1.37, tilt(1.37) + 0.03), 0.075, what);
        for y in [1.19, 1.55] {
            glass(m, (x - 0.06, x + 0.06), (y - 0.025, y + 0.025), 0.02, [CLAY, GOLD, PALM][(r(k + 9) * 3.0) as usize % 3]);
        }
    }
    m.cube(v(0.0, 1.98, -0.19), v(0.74, 0.34, 0.03), glow);
    for k in 0..4 {
        disk(m, v(-0.27 + k as f32 * 0.18, 0.99, 0.12), 0.0, glow);
        m.cube(v(-0.27 + k as f32 * 0.18, 0.99, 0.06), v(0.1, 0.03, 0.08), [GOLD, AQUA, LIGHT, 0xFF9A4A][k]);
    }
    m.lathe(v(0.0, 2.21, -0.42), &[(0.1, 0.0), (0.1, 0.12), (0.0, 0.17)], 8, |_| glow);
    m.lit();
    m.rod(v(0.45, 1.05, -0.3), v(0.52, 1.6, -0.26), 0.022, 5, CHROME);
    m.sphere(v(0.52, 1.64, -0.26), Vec3::splat(0.065), (5, 8), |_, _| 0xFBF4E4);
}

fn stool(m: &mut Shape, at: Vec3, high: f32) {
    m.lathe(at, &[(0.21, 0.0), (0.2, 0.04), (0.035, 0.07), (0.035, high - 0.1), (0.17, high - 0.08), (0.2, high - 0.05), (0.19, high), (0.0, high + 0.01)], 12, |i| if i < 4 { BRASS } else { LEATHER });
}

fn slots(m: &mut Shape) {
    let mut row = |x: f32, s: (f32, f32), turn: f32, count: i32, seed: i32| {
        for i in 0..count {
            let s = mix(s.0, s.1, (i as f32 + 0.5) / count as f32);
            let mut one = Shape::new();
            machine(&mut one, seed + i);
            stool(&mut one, v(0.0, 0.0, 0.62), 0.62);
            m.add(&one, stand(x, 0.0, s, turn));
        }
    };
    let (wall, island) = (SLOTS[0], SLOTS[1]);
    row(wall.x - wall.half_width + 0.1, (wall.s - wall.half_length, wall.s + wall.half_length), -FRAC_PI_2, 17, 0);
    let ends = (island.s - island.half_length, island.s + island.half_length);
    row(island.x - 0.12, ends, -FRAC_PI_2, 12, 40);
    row(island.x + 0.12, ends, FRAC_PI_2, 12, 60);
    // What the corner is called.
    for turn in [-FRAC_PI_2, FRAC_PI_2] {
        let mut sign = Shape::new();
        signs::board(&mut sign, v(0.0, 0.0, 0.25), (8.4, 1.5), Corner::Step(0.22), (0.24, 0.1), BRASS, NIGHT);
        neon(&mut sign, Face::Deco, "THE BUNKER", v(0.0, 0.24, 0.29), 0.86, 7.4, GOLD);
        write(&mut sign, Face::Road, "ONE PULL, THREE SAND TRAPS   OPENING SOON", v(0.0, -0.45, 0.29), 0.3, 7.4, CREAM);
        m.add(&sign, stand(island.x, 3.75, island.s, turn));
    }
    for s in [-3.6, 3.6] {
        m.rod(v(island.x, 4.4, -island.s + s), v(island.x, HIGH, -island.s + s), 0.04, 5, BRASS);
    }
}

fn bar(m: &mut Shape) {
    let (w, h) = (BAR.half_width, BAR.high);
    let back = -BACK + 0.1;
    let mut it = Shape::new();
    it.cube(v(0.0, h / 2.0 - 0.04, 0.0), v(w * 2.0, h - 0.08, 1.0), WOOD);
    it.cube(v(0.0, h - 0.03, 0.02), v(w * 2.0 + 0.2, 0.1, 1.3), PLASTER);
    it.rod(v(-w, 0.22, 0.64), v(w, 0.22, 0.64), 0.035, 6, BRASS);
    for i in 0..10 {
        it.cube(v(-w + 0.8 + i as f32 * 1.6, 0.58, 0.51), v(1.3, 0.72, 0.05), 0x8F5238);
    }
    for i in 0..9 {
        stool(&mut it, v(-w + 0.9 + i as f32 * 1.78, 0.0, 1.05), 0.78);
    }
    for (i, x) in [-5.6f32, -2.2, 1.6, 4.4].into_iter().enumerate() {
        it.lathe(v(x, h + 0.02, 0.2), &[(0.05, 0.0), (0.06, 0.16), (0.0, 0.16)], 8, |_| [0xF2B84A, 0xBFE8E0, 0xE88A4A, 0xF2B84A][i]);
    }
    m.add(&it, stand(BAR.x, 0.0, BAR.s, 0.0));
    // Shelves with the light behind them.
    m.glowing().cube(v(BAR.x, 2.35, back), v(w * 2.0 - 1.0, 2.1, 0.06), 0xFFD58A).lit();
    for (row, y) in [1.5f32, 2.2, 2.9].into_iter().enumerate() {
        m.cube(v(BAR.x, y - 0.04, back + 0.2), v(w * 2.0 - 0.8, 0.07, 0.36), WOOD);
        for i in 0..34 {
            let r = |k: i32| rand(i + row as i32 * 50 + 2700, k);
            if r(1) < 0.14 {
                continue;
            }
            let h = 0.32 + r(2) * 0.18;
            let color = [PALM, 0xC98E32, CLAY, 0x5E8A5C, 0x8A5A3C, 0x35809A][(r(3) * 6.0) as usize % 6];
            let at = v(BAR.x - w + 0.75 + i as f32 * (w * 2.0 - 1.5) / 33.0, y, back + 0.2);
            m.lathe(at, &[(0.065, 0.0), (0.065, h * 0.6), (0.024, h * 0.78), (0.024, h), (0.0, h)], 7, |_| color);
        }
    }
    let mut sign = Shape::new();
    signs::board(&mut sign, v(0.0, 0.0, 0.25), (9.0, 1.5), Corner::Round(0.5), (0.2, 0.1), PALM, NIGHT);
    neon(&mut sign, Face::Script, "The Water Hazard", v(0.0, 0.2, 0.29), 1.05, 8.0, AQUA);
    write(&mut sign, Face::Road, "ICE ONLY, NO DRIVING", v(0.0, -0.48, 0.29), 0.28, 7.0, CREAM);
    m.add(&sign, stand(BAR.x, 4.5, BACK - 0.05, 0.0));
}

/// Where chips would be sold, if they were.
fn cage(m: &mut Shape) {
    let (w, d) = (CAGE.half_width, CAGE.half_length);
    let mut it = Shape::new();
    it.cube(v(0.0, 0.55, d - 0.3), v(w * 2.0, 1.1, 0.6), WOOD);
    it.cube(v(0.0, 1.13, d - 0.3), v(w * 2.0 + 0.1, 0.09, 0.75), PLASTER);
    it.glowing().quad(v(-w, 1.1, -d + 0.1), v(w, 1.1, -d + 0.1), v(w, 3.1, -d + 0.1), v(-w, 3.1, -d + 0.1), 0xF2C27A).lit();
    it.cube(v(0.0, 3.4, 0.0), v(w * 2.0 + 0.2, 0.7, d * 2.0), PALM);
    for x in [-w, 0.0, w] {
        it.cube(v(x, 2.1, d - 0.3), v(0.3, 2.1, 0.4), BRASS);
    }
    let count = 30;
    for i in 0..=count {
        let x = -w + i as f32 * w * 2.0 / count as f32;
        // A gap to talk through at both windows.
        let low = if (x.abs() - w / 2.0).abs() < 0.65 { 1.75 } else { 1.17 };
        it.rod(v(x, low, d - 0.3), v(x, 3.1, d - 0.3), 0.025, 5, BRASS);
    }
    it.rod(v(-w, 1.75, d - 0.3), v(w, 1.75, d - 0.3), 0.03, 5, BRASS);
    // Bags, each with the same sign on it, so that nobody mixes them up.
    for (i, x) in [-3.6f32, -2.9, -1.0, 1.1, 3.2, 3.8].into_iter().enumerate() {
        it.lathe(v(x, 1.1, -d + 0.45), &[(0.24, 0.0), (0.3, 0.2), (0.22, 0.45), (0.08, 0.54), (0.15, 0.66), (0.0, 0.66)], 10, |_| [0xD9C08A, 0xC9A968][i % 2]);
    }
    signs::board(&mut it, v(0.0, 3.42, d + 0.22), (5.4, 1.1), Corner::Cut(0.2), (0.2, 0.09), BRASS, NIGHT);
    neon(&mut it, Face::Slab, "THE CAGE", v(0.0, 0.16 + 3.42, d + 0.26), 0.62, 4.6, GOLD);
    write(&mut it, Face::Road, "NO CHECKS, NO MULLIGANS", v(0.0, 3.08, d + 0.26), 0.24, 4.6, CREAM);
    m.add(&it, stand(CAGE.x, 0.0, CAGE.s, 0.0));
}

/// Half an oval around the dealer, or a whole one: the outline of a table, from the right to the left as seen from the seats.
fn outline(w: f32, straight: f32, deep: f32, whole: bool) -> Vec<Vec3> {
    let (from, to) = if whole { (0.0, TAU) } else { (0.0, PI) };
    (0..=24).map(|i| {
        let a = mix(from, to, i as f32 / 24.0);
        v(a.cos() * w, 0.0, straight + a.sin() * deep)
    }).collect()
}

fn slab(m: &mut Shape, around: &[Vec3], (low, high): (f32, f32), (top, edge): (Rgb, Rgb)) {
    let middle = around.iter().copied().sum::<Vec3>() / around.len() as f32;
    let up = |p: Vec3, y: f32| v(p.x, y, p.z);
    for i in 0..around.len() {
        let (a, b) = (around[i], around[(i + 1) % around.len()]);
        if a.distance(b) > 0.001 {
            m.tri(up(middle, high), up(b, high), up(a, high), top);
            m.quad(up(b, low), up(a, low), up(a, high), up(b, high), edge);
        }
    }
}

/// How high the felt is, on which everything else lies.
pub const HEIGHT: f32 = 0.93;

fn tables(m: &mut Shape) {
    // Cards against the house. The dealer stands at the straight side.
    let mut it = Shape::new();
    let w = TABLE.half_width;
    let round = |out: f32| outline(w + out, -0.62, 1.55 + out, false);
    slab(&mut it, &round(0.10), (0.78, 0.90), (WOOD, WOOD));
    slab(&mut it, &round(0.04), (0.90, 0.955), (LEATHER, LEATHER));
    slab(&mut it, &round(-0.12), (0.90, HEIGHT + 0.026), (FELT, FELT));
    slab(&mut it, &round(-0.55), (0.0, 0.78), (0x5F3324, 0x5F3324));
    let mut foot = Vec::new();
    for p in round(-0.28) {
        foot.push(v(p.x, 0.2, p.z));
    }
    for pair in foot.windows(2) {
        it.rod(pair[0], pair[1], 0.035, 5, BRASS);
    }
    let on = HEIGHT + 0.030;
    // What the felt says, along the arc.
    let lay = |it: &mut Shape, text: &str, at: Vec3, turn: f32, size: f32, most: f32, color: Rgb| {
        let mut words = Shape::new();
        write(&mut words, Face::Deco, text, Vec3::ZERO, size, most, color);
        it.add(&words, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(-FRAC_PI_2)));
    };
    lay(&mut it, "BLACKJACK PAYS 3 TO 2", v(0.0, on, 0.02), 0.0, 0.13, 1.7, GOLD);
    lay(&mut it, "THE HOUSE STANDS ON 17", v(0.0, on, 0.17), 0.0, 0.075, 1.4, CREAM);
    for (x, s) in STOOLS {
        let place = bet_place(x, s) - v(TABLE.x, 0.0, -TABLE.s);
        let ring = |r: f32, k: i32| place + v((k as f32 / 20.0 * TAU).cos() * r, on, (k as f32 / 20.0 * TAU).sin() * r);
        for k in 0..20 {
            it.quad(ring(0.10, k + 1), ring(0.114, k + 1), ring(0.114, k), ring(0.10, k), CREAM);
        }
    }
    // The tray with the chips of the house, and the box the cards come from.
    it.cube(v(0.0, on + 0.02, -0.50), v(0.86, 0.05, 0.16), NIGHT);
    for i in 0..9 {
        it.rod(v(-0.36 + i as f32 * 0.09, on + 0.05, -0.565), v(-0.36 + i as f32 * 0.09, on + 0.05, -0.435), 0.036, 10, [CLAY, 0x35809A, GOLD, NIGHT, CREAM][i % 5]);
    }
    it.block_at(1.02, (on, on + 0.16), (0.09, -0.56, -0.24), (0.09, -0.56, -0.38), 0x2A2A38);
    it.cube(v(1.02, on + 0.03, -0.23), v(0.13, 0.05, 0.02), 0xFBF4E4);
    m.add(&it, stand(TABLE.x, 0.0, TABLE.s, 0.0));
    for (x, s) in STOOLS {
        stool(m, v(x, 0.0, -s), 0.70);
    }
    // The other one, with a cord around it until somebody deals.
    let mut it = Shape::new();
    let round = |out: f32| outline(POKER.half_width + out, 0.0, POKER.half_length + out, true);
    slab(&mut it, &round(0.06), (0.74, 0.86), (WOOD, WOOD));
    slab(&mut it, &round(0.02), (0.86, 0.93), (LEATHER, LEATHER));
    slab(&mut it, &round(-0.2), (0.86, 0.938), (POKER_FELT, POKER_FELT));
    slab(&mut it, &round(-0.75), (0.0, 0.74), (0x5F3324, 0x5F3324));
    let mut words = Shape::new();
    write(&mut words, Face::Script, "Scratch Room", Vec3::ZERO, 0.5, 2.2, 0x3C9490);
    it.add(&words, Transform::from_xyz(0.0, 0.943, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + 0.52;
        stool(&mut it, v(a.cos() * 2.5, 0.0, a.sin() * 1.75), 0.66);
    }
    m.add(&it, stand(POKER.x, 0.0, POKER.s, 0.0));
    let mut sign = Shape::new();
    signs::board(&mut sign, v(0.0, 0.0, 0.0), (5.6, 1.5), Corner::Cut(0.25), (0.2, 0.1), BRASS, NIGHT);
    neon(&mut sign, Face::Deco, "THE SCRATCH ROOM", v(0.0, 0.24, 0.04), 0.7, 5.0, AQUA);
    write(&mut sign, Face::Road, "HANDICAP 0 ONLY   OPENING SOON", v(0.0, -0.45, 0.04), 0.28, 5.0, CREAM);
    m.add(&sign, stand(-ROOM + 0.3, 4.9, POKER.s, FRAC_PI_2));
}

/// Where the bet of somebody lies who sits there, in the world but for how high.
pub fn bet_place(x: f32, s: f32) -> Vec3 {
    let c = v(TABLE.x, 0.0, -TABLE.s - 0.62);
    let p = v(x, 0.0, -s);
    let way = (p - c).normalize();
    // The edge is an ellipse.
    let (a, b) = (TABLE.half_width - 0.12, 1.55 - 0.12);
    let edge = 1.0 / ((way.x / a).powi(2) + (way.z / b).powi(2)).sqrt();
    c + way * (edge - 0.36)
}

fn chandelier(m: &mut Shape) {
    let c = v(0.0, 6.1, -TABLE.s);
    m.rod(c, v(c.x, ATRIUM.3, c.z), 0.05, 6, BRASS);
    m.sphere(c, Vec3::splat(0.34), (8, 14), |_, _| BRASS);
    for i in 0..14 {
        let a = i as f32 * 2.4;
        let up = ((i as f32 + 0.5) / 7.0 - 1.0) * 0.8;
        let flat = (1.0 - up * up).sqrt();
        let tip = c + v(a.cos() * flat, up, a.sin() * flat) * (1.5 + (i % 3) as f32 * 0.35);
        m.rod(c, tip, 0.022, 5, BRASS);
        m.glowing().sphere(tip, Vec3::splat(0.15), (6, 9), |_, _| LIGHT).lit();
    }
}

/// Two round sofas, the stand of the car that can be won, and lamps wherever `LAMPS` says that there is light.
fn lounge(m: &mut Shape) {
    for it in SOFAS {
        let foot = v(it.x, 0.0, -it.s);
        let r = it.half_width + 0.1;
        m.lathe(foot, &[(r - 0.12, 0.0), (r - 0.12, 0.12), (r, 0.14), (r, 0.44), (r - 0.06, 0.5), (0.62, 0.52), (0.5, 0.95), (0.42, 1.0), (0.0, 1.0)], 24, |i| if i < 2 { WOOD } else { LEATHER });
        // Seams, and a vase in the middle.
        for k in 0..12 {
            let a = k as f32 / 12.0 * TAU;
            let p = |r: f32, y: f32| foot + v(a.cos() * r, y, a.sin() * r);
            m.rod(p(0.64, 0.525), p(r - 0.05, 0.51), 0.014, 4, 0x8E3F2C);
        }
        m.lathe(foot + Vec3::Y, &[(0.13, 0.0), (0.2, 0.16), (0.09, 0.36), (0.12, 0.42), (0.0, 0.42)], 12, |_| PALM);
        for k in 0..7 {
            let a = k as f32 * 2.4;
            let tip = foot + v(a.cos() * 0.34, 1.75 + (k % 3) as f32 * 0.12, a.sin() * 0.34);
            m.rod(foot + Vec3::Y * 1.4, tip, 0.012, 4, 0x4E8A5C);
            m.sphere(tip, Vec3::splat(0.085), (5, 8), |_, _| [GOLD, CREAM, CLAY][k % 3]);
        }
    }
    let foot = v(PRIZE.x, 0.0, -PRIZE.s);
    m.lathe(foot, &[(2.1, 0.0), (2.1, 0.14), (1.95, 0.16), (1.95, 0.36), (2.0, 0.38), (2.0, 0.42), (0.0, 0.42)], 28, |i| match i { 0 | 4 | 5 => BRASS, 6 => CREAM, _ => NIGHT });
    m.glowing();
    for k in 0..28 {
        let a = (k as f32 + 0.5) / 28.0 * TAU;
        m.sphere(foot + v(a.cos() * 1.97, 0.26, a.sin() * 1.97), Vec3::splat(0.045), (4, 6), |_, _| LIGHT);
    }
    m.lit();
    let mut sign = Shape::new();
    signs::board(&mut sign, Vec3::ZERO, (4.6, 1.3), Corner::Notch(0.3), (0.16, 0.1), BRASS, NIGHT);
    neon(&mut sign, Face::Deco, "MAKE A HOLE IN ONE, WIN IT", v(0.0, 0.18, 0.04), 0.42, 4.0, GOLD);
    write(&mut sign, Face::Road, "THERE IS NO GOLF IN HERE", v(0.0, -0.32, 0.04), 0.24, 4.0, CREAM);
    m.add(&sign, stand(PRIZE.x, 4.3, PRIZE.s, 0.0));
    for x in [-1.8, 1.8] {
        m.rod(v(PRIZE.x + x, 4.9, foot.z - 0.08), v(PRIZE.x + x, HIGH, foot.z - 0.08), 0.03, 5, BRASS);
    }
    for (at, ..) in LAMPS {
        if at.x.abs() < 1.0 {
            continue;
        }
        m.rod(at + Vec3::Y * 0.2, v(at.x, HIGH, at.z), 0.025, 5, BRASS);
        m.lathe(at + Vec3::Y * 0.02, &[(0.52, 0.0), (0.16, 0.34), (0.0, 0.36)], 16, |_| BRASS);
        m.glowing().sphere(at, Vec3::splat(0.21), (8, 12), |_, _| LIGHT).lit();
    }
}

/// Big pictures of what everybody here would rather be doing.
fn walls(m: &mut Shape) {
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
        m.add(&paint(i as i32 * 7 + 3, (w, 2.9)), stand(-ROOM + 0.16, 3.4, s, FRAC_PI_2));
    }
    for (i, s) in [-101.0, -91.0, -81.0].into_iter().enumerate() {
        m.add(&paint(i as i32 * 5 + 40, (7.6, 2.4)), stand(ROOM - 0.16, 4.5, s, -FRAC_PI_2));
    }
}

fn ray(m: &mut Shape, at: Vec3, (from, to): (f32, f32), far: f32, color: Rgb) {
    let tip = |a: f32| at + v(a.cos() * far, a.sin() * far, 0.0);
    m.tri(at, tip(from), tip(to), color);
}

/// The golden cart, to turn on its stand.
pub fn prize() -> (Shape, Transform) {
    let home = Transform::from_xyz(PRIZE.x, 0.42, -PRIZE.s);
    let mut there = Shape::new();
    there.add(&crate::garage::with_front_wheels(CarKind::GolfCart, GOLD), home);
    let mut back = Shape::new();
    back.add(&lamplight(&there), Transform::from_translation(-home.translation));
    (back, home)
}

/// People at the machines and at the bar. Nobody is at the tables but those who play.
pub fn crowd() -> Vec<Seat> {
    let who = |i: i32| Character::random(i as u32 * 53 + 9011);
    let mut all = Vec::new();
    let wall = SLOTS[0];
    for (k, i) in [1, 2, 5, 8, 9, 13, 15].into_iter().enumerate() {
        let s = mix(wall.s - wall.half_length, wall.s + wall.half_length, (i as f32 + 0.5) / 17.0);
        all.push(Seat::new(who(k as i32), stand(wall.x - wall.half_width - 0.52, 0.62, s, -FRAC_PI_2), Way::Sit));
    }
    for (k, i) in [0, 3, 4, 7].into_iter().enumerate() {
        let x = BAR.x - BAR.half_width + 0.9 + i as f32 * 1.78;
        all.push(Seat::new(who(k as i32 + 20), stand(x, 0.78, BAR.s - 1.05, 0.0), Way::Sit).with(Holds::Cup));
    }
    // Behind the bar and the bars.
    all.push(Seat::new(who(30), stand(BAR.x + 1.0, 0.0, BAR.s + 1.6, PI), Way::Nod));
    all.push(Seat::new(who(31), stand(CAGE.x - 2.2, 0.0, CAGE.s + 0.3, PI), Way::Any));
    // Two who only look on.
    all.push(Seat::new(who(33), stand(-6.6, 0.0, -84.0, -0.9), Way::Nod).with(Holds::Cup));
    all.push(Seat::new(who(34), stand(6.9, 0.0, -84.4, 0.9), Way::Any));
    all
}

/// Whoever deals stands here and looks at the players.
pub fn dealer() -> Transform {
    stand(DEALER.0, 0.0, DEALER.1, PI)
}
