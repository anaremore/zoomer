//! The small things of the casino: what stands on the bar and the tables, what is written where nobody asked for it, and
//! what moves a little all the time.

use sim::casino::{BAR, CAGE, CUPS, FOUNTAIN, HIGH, PITS, POKER, PRIZE, SOFAS, TABLE};

use super::*;
use crate::signs::disk;

const WOOD: Rgb = 0x7C4530;
const WALNUT: Rgb = 0x5F3324;

fn sign(size: (f32, f32), corner: Corner, lines: &[(Face, &str, f32, f32, Rgb)]) -> Shape {
    let mut it = Shape::new();
    signs::board(&mut it, Vec3::ZERO, size, corner, (0.08, 0.05), BRASS, NIGHT);
    for &(face, text, y, high, color) in lines {
        write(&mut it, face, text, v(0.0, y, 0.03), high, size.0 * 0.86, color);
    }
    it
}

/// Everything in here is painted as the lamps show it, see `room`.
pub fn room(m: &mut Shape) {
    corners(m);
    on_the_bar(m);
    on_the_tables(m);
    trophies(m);
    m.add(&sign((2.1, 0.75), Corner::Cut(0.12), &[(Face::Deco, "HOUSE CREDIT", 0.13, 0.24, GOLD), (Face::Road, "LEAVE THE KEYS", -0.16, 0.17, CREAM)]), stand(CAGE.x + CAGE.half_width + 0.12, 2.3, CAGE.s, FRAC_PI_2));
    m.add(&sign((2.2, 0.6), Corner::Round(0.1), &[(Face::Deco, "NO DRIVING RANGE", 0.0, 0.24, AQUA)]), stand(-ROOM + 0.16, 2.4, BAR.s, FRAC_PI_2));
    m.add(&sign((2.7, 0.8), Corner::Step(0.08), &[(Face::Deco, "RESERVED", 0.14, 0.26, GOLD), (Face::Road, "FOR HIGH HANDICAPS", -0.17, 0.18, CREAM)]), stand(-ROOM + 0.16, 1.75, -102.0, FRAC_PI_2));
}

/// Where two railings meet nobody walks: there stand the drinks, and the clubs of whoever forgot why they came.
fn corners(m: &mut Shape) {
    for (n, p) in PITS.into_iter().enumerate() {
        for (k, (a, b)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
            let foot = v(p.x + a * (p.half_width - 0.52), 0.0, -(p.s + b * (p.half_length - 0.52)));
            if (n + k) % 3 == 0 {
                let color = [CLAY, PALM, 0xC98E32][k % 3];
                let lean = v(-a * 0.10, 0.92, b * 0.08);
                let up = Quat::from_rotation_arc(Vec3::Y, lean.normalize());
                let mut bag = Shape::new();
                bag.lathe(Vec3::ZERO, &[(0.15, 0.0), (0.16, 0.06), (0.14, 0.5), (0.16, 0.86), (0.18, 0.92), (0.14, 0.92), (0.12, 0.8), (0.0, 0.78)], 12, |i| if i == 0 || i == 3 { BRASS } else { color });
                bag.cube(v(0.0, 0.42, 0.15), v(0.20, 0.34, 0.09), WALNUT);
                bag.rod(v(0.14, 0.3, 0.05), v(0.20, 0.72, 0.05), 0.02, 5, CREAM);
                for i in 0..5 {
                    let turn = i as f32 * 1.3;
                    let (from, to) = (v(turn.cos() * 0.05, 0.8, turn.sin() * 0.05), v(turn.cos() * 0.13, 1.18 + (i % 3) as f32 * 0.07, turn.sin() * 0.13));
                    bag.rod(from, to, 0.011, 5, CHROME);
                    if i % 2 == 0 {
                        bag.cube(to + v(0.04, 0.02, 0.0), v(0.11, 0.07, 0.03), 0xC9D2D6);
                    } else {
                        bag.sphere(to, v(0.075, 0.06, 0.055), (6, 9), |_, _| color);
                    }
                }
                m.add(&bag, Transform::from_translation(foot).with_rotation(up));
            } else {
                m.lathe(foot, &[(0.19, 0.0), (0.19, 0.03), (0.04, 0.07), (0.035, 0.66), (0.18, 0.70), (0.19, 0.74), (0.0, 0.74)], 14, |_| BRASS);
                for (i, color) in [0xE88A4A, 0xBFE8E0].into_iter().enumerate() {
                    let at = foot + v(0.07 - i as f32 * 0.14, 0.74, i as f32 * 0.06 - 0.03);
                    m.lathe(at, &[(0.032, 0.0), (0.042, 0.12), (0.0, 0.115)], 9, |_| color);
                    m.rod(at + v(0.0, 0.05, 0.0), at + v(0.03, 0.18, 0.02), 0.005, 4, CREAM);
                }
            }
        }
    }
}

fn on_the_bar(m: &mut Shape) {
    let top = BAR.high + 0.02;
    let at = |x: f32, back: f32| v(BAR.x + x, top, -BAR.s - back);
    // What makes the coffee, louder than anything else in here.
    let c = at(-7.0, 0.12);
    m.cube(c + Vec3::Y * 0.27, v(0.72, 0.50, 0.44), BRASS);
    m.cube(c + v(0.0, 0.30, 0.23), v(0.60, 0.26, 0.03), 0xF0DFC4);
    m.lathe(c + Vec3::Y * 0.52, &[(0.22, 0.0), (0.20, 0.14), (0.08, 0.24), (0.0, 0.25)], 14, |_| BRASS);
    m.sphere(c + Vec3::Y * 0.80, v(0.05, 0.07, 0.05), (5, 8), |_, _| CLAY);
    for x in [-0.16, 0.16] {
        m.rod(c + v(x, 0.24, 0.22), c + v(x, 0.24, 0.36), 0.03, 7, 0xC9D2D6).rod(c + v(x, 0.24, 0.34), c + v(x, 0.25, 0.46), 0.018, 5, WOOD);
    }
    for (x, tall) in [(-3.9, 0.27), (-3.65, 0.22), (3.1, 0.25)] {
        m.lathe(at(x, 0.1), &[(0.045, 0.0), (0.06, tall * 0.6), (0.035, tall * 0.85), (0.035, tall), (0.0, tall + 0.02)], 10, |i| if i >= 2 { BRASS } else { 0xC9D2D6 });
    }
    for i in 0..9 {
        // Limes, or balls that somebody has put into the wrong bowl.
        let a = i as f32 * 2.4;
        m.sphere(at(0.3, 0.05) + v(a.cos() * 0.10, 0.12 + (i % 3) as f32 * 0.05, a.sin() * 0.10), Vec3::splat(0.045), (5, 7), |_, _| if i == 4 { 0xFBF4E4 } else { 0x7FA04E });
    }
    m.lathe(at(0.3, 0.05), &[(0.07, 0.0), (0.18, 0.12), (0.17, 0.12), (0.0, 0.05)], 14, |_| CLAY);
    let mut board = Shape::new();
    board.cube(v(0.0, 0.42, 0.0), v(0.98, 0.84, 0.05), WOOD);
    board.cube(v(0.0, 0.42, 0.02), v(0.88, 0.74, 0.04), 0x24323A);
    write(&mut board, Face::Script, "Today's special", v(0.0, 0.62, 0.05), 0.16, 0.78, GOLD);
    write(&mut board, Face::Road, "WATER HAZARD", v(0.0, 0.42, 0.05), 0.12, 0.78, CREAM);
    write(&mut board, Face::Road, "IT IS JUST ICE", v(0.0, 0.24, 0.05), 0.10, 0.78, AQUA);
    m.add(&board, Transform::from_translation(at(6.6, 0.0)).with_rotation(Quat::from_rotation_y(-0.25) * Quat::from_rotation_x(-0.14)));
    // A glass with a tee in it, drawn with light on both sides of the shelves.
    for (x, flip) in [(-7.0f32, 1.0f32), (7.0, -1.0)] {
        let c = v(BAR.x + x * 0.83, 4.42, -BACK + 0.14);
        let p = |x: f32, y: f32| c + v(x * flip, y, 0.0);
        m.glowing();
        for (a, b, color) in [
            ((-0.42, 0.42), (0.42, 0.42), AQUA), ((-0.42, 0.42), (0.0, -0.05), AQUA), ((0.42, 0.42), (0.0, -0.05), AQUA), ((0.0, -0.05), (0.0, -0.5), AQUA),
            ((-0.26, -0.5), (0.26, -0.5), AQUA), ((0.05, 0.10), (0.40, 0.72), GOLD),
        ] {
            m.rod(p(a.0, a.1), p(b.0, b.1), 0.028, 6, color);
        }
        m.sphere(p(0.43, 0.80), Vec3::splat(0.10), (7, 10), |_, _| 0xFFF6DC).lit();
    }
}

fn on_the_tables(m: &mut Shape) {
    let on = TABLE.high + 0.045;
    let mut it = Shape::new();
    // Where cards end up, and what one may lose at once.
    for (x, z, w, d) in [(-1.02, -0.47, 0.17, 0.03), (-1.02, -0.27, 0.17, 0.03), (-1.095, -0.37, 0.03, 0.2)] {
        it.cube(v(x, on + 0.05, z), v(w, 0.12, d), BRASS);
    }
    it.cube(v(-1.02, on + 0.03, -0.37), v(0.12, 0.05, 0.17), 0xFBF4E4);
    it.add(&{
        let mut card = Shape::new();
        card.cube(v(0.0, 0.08, 0.0), v(0.30, 0.17, 0.02), BRASS);
        card.cube(v(0.0, 0.08, 0.008), v(0.27, 0.14, 0.02), NIGHT);
        write(&mut card, Face::Road, "MIN 50", v(0.0, 0.115, 0.022), 0.05, 0.22, GOLD);
        write(&mut card, Face::Road, "MAX 500", v(0.0, 0.05, 0.022), 0.05, 0.22, CREAM);
        card
    }, Transform::from_xyz(1.42, on - 0.01, -0.30).with_rotation(Quat::from_rotation_y(-0.35)));
    m.add(&it, stand(TABLE.x, 0.0, TABLE.s, 0.0));
    for (x, z) in [(-0.35f32, 1.0f32), (0.35, 1.0), (-0.35, -1.0), (0.35, -1.0)] {
        // Holders in the edge, one of them with a glass that has been there since Tuesday.
        let at = v(POKER.x + x * 1.2, 0.932, -POKER.s + z * (POKER.half_length - 0.09));
        let ring = |r: f32, k: i32| at + v((k as f32 / 14.0 * TAU).cos() * r, 0.004, (k as f32 / 14.0 * TAU).sin() * r);
        for k in 0..14 {
            m.quad(ring(0.045, k + 1), ring(0.062, k + 1), ring(0.062, k), ring(0.045, k), BRASS);
            m.tri(at + Vec3::Y * 0.003, ring(0.045, k + 1), ring(0.045, k), 0x3A1F16);
        }
        if x > 0.0 {
            m.lathe(at, &[(0.034, 0.0), (0.04, 0.10), (0.0, 0.095)], 9, |_| if z > 0.0 { 0xBFE8E0 } else { 0xE8A04A });
        }
    }
}

/// Everything anybody in here has ever won.
fn trophies(m: &mut Shape) {
    let (w, d, h) = (CUPS.half_length * 2.0, CUPS.half_width * 2.0, CUPS.high);
    let mut it = Shape::new();
    it.cube(v(0.0, 0.30, 0.0), v(w, 0.60, d), WOOD);
    it.cube(v(0.0, h - 0.08, 0.0), v(w + 0.1, 0.18, d + 0.08), WOOD);
    it.cube(v(0.0, h + 0.04, 0.0), v(w + 0.16, 0.07, d + 0.14), BRASS);
    for x in [-w / 2.0 + 0.05, w / 2.0 - 0.05] {
        it.cube(v(x, h / 2.0, 0.0), v(0.10, h, d), WOOD);
    }
    it.glowing().quad(v(-w / 2.0, 0.6, -d / 2.0 + 0.03), v(w / 2.0, 0.6, -d / 2.0 + 0.03), v(w / 2.0, h - 0.1, -d / 2.0 + 0.03), v(-w / 2.0, h - 0.1, -d / 2.0 + 0.03), 0xF6CF8E).lit();
    it.cube(v(0.0, 1.32, -0.02), v(w - 0.18, 0.05, d - 0.12), 0x9C5B3C);
    let cup = |it: &mut Shape, at: Vec3, size: f32| {
        it.lathe(at, &[(0.10, 0.0), (0.10, 0.07), (0.03, 0.10), (0.025, 0.2), (0.12, 0.30), (0.15, 0.46), (0.13, 0.46), (0.0, 0.34)].map(|(r, y)| (r * size, y * size)), 14, |i| if i == 0 { NIGHT } else { GOLD });
        for side in [-1.0f32, 1.0] {
            let p = |x: f32, y: f32| at + v(side * x, y, 0.0) * size;
            it.rod(p(0.13, 0.42), p(0.21, 0.39), 0.012, 5, GOLD).rod(p(0.21, 0.39), p(0.19, 0.29), 0.012, 5, GOLD).rod(p(0.19, 0.29), p(0.12, 0.29), 0.012, 5, GOLD);
        }
    };
    cup(&mut it, v(-0.95, 0.60, 0.0), 1.25);
    cup(&mut it, v(0.0, 1.345, 0.0), 1.3);
    cup(&mut it, v(0.95, 0.60, 0.0), 0.7);
    // An iron that met a cart, and a ball that lost.
    it.rod(v(-1.05, 1.42, 0.02), v(-0.72, 1.62, 0.02), 0.014, 5, 0xC9D2D6).rod(v(-0.72, 1.62, 0.02), v(-0.45, 1.40, 0.02), 0.014, 5, 0xC9D2D6);
    it.cube(v(-0.42, 1.40, 0.02), v(0.12, 0.09, 0.04), 0x9AA5AC);
    it.lathe(v(0.85, 1.345, 0.0), &[(0.09, 0.0), (0.05, 0.05), (0.07, 0.09), (0.0, 0.08)], 10, |_| BRASS);
    it.sphere(v(0.85, 1.50, 0.0), v(0.09, 0.07, 0.09), (7, 11), |_, _| 0xFBF4E4);
    for (x, y, big, small) in [(-0.95, 0.42, "LONGEST SLICE", "HIT ROOM 12"), (0.0, 0.42, "MOST IMPROVED", "NOBODY SO FAR"), (0.95, 0.42, "SECOND PLACE", "OF TWO")] {
        it.cube(v(x, y, d / 2.0 + 0.005), v(0.80, 0.26, 0.02), BRASS);
        write(&mut it, Face::Deco, big, v(x, y + 0.05, d / 2.0 + 0.02), 0.085, 0.7, NIGHT);
        write(&mut it, Face::Road, small, v(x, y - 0.06, d / 2.0 + 0.02), 0.065, 0.7, WALNUT);
    }
    m.add(&it, stand(CUPS.x, 0.0, CUPS.s, FRAC_PI_2));
}

pub fn lot(m: &mut Shape) {
    let walk = -(meet::HALF + 3.1);
    // Air for tires, water for whoever asks, and a telephone.
    let foot = v(walk, HIGH_KERB, 142.0);
    m.cube(foot + Vec3::Y * 0.62, v(0.5, 1.24, 0.42), PALM).cube(foot + Vec3::Y * 1.28, v(0.58, 0.10, 0.50), BRASS);
    m.lathe(foot + Vec3::Y * 1.33, &[(0.10, 0.0), (0.06, 0.10), (0.0, 0.10)], 10, |_| BRASS);
    m.glowing().sphere(foot + Vec3::Y * 1.68, Vec3::splat(0.26), (8, 12), |_, _| 0xFFF0CF).lit();
    let mut face = Shape::new();
    disk(&mut face, v(0.0, 0.98, 0.0), 0.17, CREAM);
    write(&mut face, Face::Slab, "AIR", v(0.0, 0.98, 0.012), 0.15, 0.26, CLAY);
    write(&mut face, Face::Road, "FREE, LIKE YOU WERE", v(0.0, 0.66, 0.0), 0.07, 0.42, CREAM);
    for r in [0.13, 0.17] {
        face.ring(v(0.0, 0.36, 0.03), r, 0.02, 0x2A2A38);
    }
    m.add(&face, Transform::from_translation(foot + Vec3::X * 0.26).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
    let foot = v(walk, HIGH_KERB, 176.0);
    for (x, z) in [(-0.45, -0.45), (0.45, -0.45), (-0.45, 0.45), (0.45, 0.45)] {
        m.rod(foot + v(x, 0.0, z), foot + v(x, 2.3, z), 0.045, 5, BRASS);
    }
    m.cube(foot + Vec3::Y * 2.38, v(1.10, 0.28, 1.10), CLAY).cube(foot + Vec3::Y * 0.05, v(1.0, 0.10, 1.0), STONE);
    m.glowing().cube(foot + Vec3::Y * 2.22, v(0.6, 0.05, 0.6), 0xFFF2CC).lit();
    m.cube(foot + v(-0.42, 1.0, 0.0), v(0.05, 1.9, 0.86), 0x4F8288);
    m.cube(foot + v(-0.32, 1.35, 0.0), v(0.18, 0.55, 0.36), NIGHT).rod(foot + v(-0.20, 1.52, -0.12), foot + v(-0.20, 1.28, -0.12), 0.035, 6, 0x2A2A38);
    let mut words = Shape::new();
    write(&mut words, Face::Deco, "PHONE", v(0.0, 2.41, 0.0), 0.16, 0.9, GOLD);
    m.add(&words, Transform::from_translation(foot + Vec3::X * 0.56).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
    for z in [126.0, 158.0, 190.0, 218.0] {
        let c = v(walk, HIGH_KERB, z);
        for k in 0..4 {
            m.cube(c + v(-0.18 + k as f32 * 0.13, 0.46, 0.0), v(0.10, 0.05, 1.8), 0x9A5A3C);
        }
        for k in 0..3 {
            m.cube(c + v(-0.28 - k as f32 * 0.03, 0.62 + k as f32 * 0.14, 0.0), v(0.04, 0.10, 1.8), 0x9A5A3C);
        }
        for side in [-0.7, 0.7] {
            m.cube(c + v(0.02, 0.22, side), v(0.42, 0.44, 0.07), PALM);
        }
    }
    let post = |m: &mut Shape, it: &Shape, place: Transform, legs: &[f32]| {
        m.add(it, place);
        for x in legs {
            let at = place.transform_point(v(*x, 0.0, -0.06));
            m.rod(v(at.x, 0.0, at.z), at, 0.05, 6, BRASS);
        }
    };
    post(m, &sign((2.3, 0.9), Corner::Round(0.14), &[(Face::Deco, "DEEP END", 0.17, 0.30, AQUA), (Face::Road, "ALSO THE 18TH HOLE", -0.19, 0.17, CREAM)]), stand(meet::HALF + WIDE + 0.6, 1.75, -165.0, -FRAC_PI_2), &[-0.9, 0.9]);
    post(m, &sign((2.0, 1.3), Corner::Cut(0.18), &[(Face::Deco, "SPEED LIMIT", 0.36, 0.22, CREAM), (Face::Slab, "PAR 3", -0.10, 0.52, GOLD)]), stand(-15.0, 2.0, FROM + 0.6, PI), &[-0.7, 0.7]);
    let r = FOUNTAIN.half_width + 0.39;
    for turn in [0.0, PI] {
        m.add(&sign((2.1, 0.5), Corner::Round(0.08), &[(Face::Road, "PLEASE DO NOT CHIP", 0.09, 0.15, CREAM), (Face::Road, "INTO THE WATER", -0.09, 0.15, CREAM)]), stand(FOUNTAIN.x, 0.62, FOUNTAIN.s, turn) * Transform::from_xyz(0.0, 0.0, r + 0.05));
    }
}

const HIGH_KERB: f32 = super::super::HIGH;

/// Falls from the bowl of the fountain, and never quite the same.
fn water() -> Shape {
    let mut m = Shape::new();
    for i in 0..14 {
        let a = i as f32 / 14.0 * TAU;
        let out = |r: f32, y: f32| v(a.cos() * r, y, a.sin() * r);
        for (p, q) in [((1.5, 1.6), (1.9, 1.35)), ((1.9, 1.35), (2.15, 0.8)), ((2.15, 0.8), (2.25, 0.0))] {
            m.rod(out(p.0, p.1), out(q.0, q.1), 0.05, 4, 0xB9ECE6);
        }
    }
    m
}

fn fan() -> Shape {
    let mut m = Shape::new();
    m.lathe(v(0.0, -0.12, 0.0), &[(0.0, 0.0), (0.12, 0.02), (0.15, 0.14), (0.05, 0.22), (0.0, 0.22)], 12, |_| BRASS);
    for k in 0..4 {
        let mut blade = Shape::new();
        blade.cube(v(0.75, 0.0, 0.0), v(1.0, 0.025, 0.24), 0x9A5A3C).cube(v(0.2, 0.0, 0.0), v(0.2, 0.03, 0.07), BRASS);
        m.add(&blade, Transform::from_rotation(Quat::from_rotation_y(k as f32 * FRAC_PI_2) * Quat::from_rotation_x(0.16)));
    }
    m
}

/// The things here that move, how, and where they are.
pub fn moving() -> Vec<(Shape, Transform, How)> {
    let mut all = Vec::new();
    // As the lamps show it there, but around its own middle.
    let inside = |shape: &Shape, home: Transform| {
        let (mut there, mut back) = (Shape::new(), Shape::new());
        there.add(shape, home);
        back.add(&room::lamplight(&there), Transform::from_matrix(home.to_matrix().inverse()));
        back
    };
    let places = [(BAR.x, BAR.s - 2.4), (SOFAS[0].x, SOFAS[0].s), (SOFAS[1].x, SOFAS[1].s)];
    for (x, s) in places {
        let home = Transform::from_xyz(x, 5.55, -s);
        all.push((inside(&fan(), home), home, How::Turn { home, speed: 2.6 }));
    }
    let home = Transform::from_xyz(FOUNTAIN.x, 0.62, -FOUNTAIN.s);
    all.push((water(), home, How::Breathe { home }));
    // Bulbs that take turns, once a second: slower than anything that could bother anybody.
    for odd in [false, true] {
        let mut lights = Shape::new();
        let mut name = Shape::new();
        signs::every_other(&mut name, Vec3::Z * 0.03, (MARQUEE.0 - 0.55, MARQUEE.1 - 0.55), 0.62, 0.125, 0xFFFDF0, odd);
        lights.add(&name, marquee());
        for k in (0..28).filter(|k| (k % 2 == 1) == odd) {
            let a = (k as f32 + 0.5) / 28.0 * TAU;
            lights.glowing().sphere(v(PRIZE.x + a.cos() * 1.97, 0.26, -PRIZE.s + a.sin() * 1.97), Vec3::splat(0.066), (4, 6), |_, _| 0xFFFDF0).lit();
        }
        all.push((lights, Transform::default(), How::Blink { odd }));
    }
    let mut weed = Shape::new();
    weed.surface(Surface::Leaves).blob(Vec3::ZERO, Vec3::splat(0.55), 0.55, 5, 0xB59A5E).lit();
    for i in 0..22 {
        let way = |k: i32| v(rand(i, k) - 0.5, rand(i, k + 1) - 0.5, rand(i, k + 2) - 0.5).normalize_or(Vec3::Y) * 0.72;
        weed.rod(way(90), way(95), 0.018, 3, 0x8A7448);
    }
    all.push((weed, Transform::default(), How::Roll));
    all
}

/// What the fans hang from.
pub fn rods(m: &mut Shape) {
    for (x, s) in [(BAR.x, BAR.s - 2.4), (SOFAS[0].x, SOFAS[0].s), (SOFAS[1].x, SOFAS[1].s)] {
        m.rod(v(x, 5.6, -s), v(x, HIGH, -s), 0.03, 6, BRASS);
    }
}
