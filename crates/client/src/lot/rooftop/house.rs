//! The house with the elevators, what stands on its roof, and the coffee in front of it.

use sim::rooftop::{CANOPY, COLUMNS, COUNTER, HOUSE, TABLES, TICKETS};

use super::*;
use crate::{people::rig::{Joint, Pose}, scene::CHROME, signs::neon};

pub fn build() -> Shape {
    let mut m = Shape::new();
    walls(&mut m);
    roof(&mut m);
    coffee(&mut m);
    tickets(&mut m);
    m
}

fn walls(m: &mut Shape) {
    let (c, w, d, h) = (v(HOUSE.x, 0.0, -HOUSE.s), HOUSE.half_width * 2.0, HOUSE.half_length * 2.0, HOUSE.high);
    m.cube(c + Vec3::Y * h / 2.0, v(w, h, d), BRICK);
    // A few bricks that are lighter than the others, a foot of concrete and an edge of stone.
    for i in 0..90 {
        let r = |k: i32| rand(i + 5300, k);
        let y = 0.9 + (r(1) * 20.0).floor() * 0.24;
        let color = [0xC56A4C, 0xA84F37, 0xCB7657][i as usize % 3];
        if i % 2 == 0 {
            m.cube(v(c.x - w / 2.0 + 0.6 + r(2) * (w - 1.2), y, c.z - d / 2.0), v(0.7, 0.2, 0.05), color);
        } else {
            m.cube(v(c.x + w / 2.0, y, c.z - d / 2.0 + 0.6 + r(2) * (d - 1.2)), v(0.05, 0.2, 0.7), color);
        }
    }
    m.cube(c + Vec3::Y * 0.3, v(w + 0.2, 0.6, d + 0.2), PRECAST).cube(c + Vec3::Y * (h - 0.25), v(w + 0.5, 0.5, d + 0.5), TRIM).cube(c + Vec3::Y * (h + 0.12), v(w + 0.8, 0.24, d + 0.8), PRECAST);
    // Two elevators on the right side, one of which is always somewhere else.
    let side = Transform::from_xyz(HOUSE.x + HOUSE.half_width + 0.02, 0.0, -HOUSE.s).with_rotation(Quat::from_rotation_y(FRAC_PI_2));
    let mut it = Shape::new();
    for (k, x) in [-2.0f32, 2.0].into_iter().enumerate() {
        it.cube(v(x, 1.5, 0.04), v(2.9, 3.0, 0.2), TRIM);
        for half in [-1.0f32, 1.0] {
            it.cube(v(x + half * 0.58, 1.32, 0.12), v(1.12, 2.6, 0.12), CHROME).cube(v(x + half * 0.58, 1.32, 0.19), v(0.7, 2.1, 0.02), 0xB9C6CC);
        }
        it.cube(v(x, 3.3, 0.1), v(1.3, 0.5, 0.2), SLATE);
        it.glowing();
        write(&mut it, Face::Slab, ["12", "3"][k], v(x, 3.3, 0.22), 0.36, 1.0, GOLD);
        it.lit();
    }
    it.cube(v(0.0, 1.3, 0.05), v(0.34, 0.6, 0.12), BRASS);
    it.glowing().disc(v(0.0, 1.42, 0.13), 0.08, GOLD).lit().disc(v(0.0, 1.18, 0.13), 0.08, SLATE);
    signs::board(&mut it, v(0.0, 4.75, 0.16), (7.4, 1.3), Corner::Notch(0.16), (0.14, 0.1), BRASS, SLATE);
    write(&mut it, Face::Slab, "FLOOR 12: YOU MADE IT", v(0.0, 4.98, 0.19), 0.44, 6.6, GOLD);
    write(&mut it, Face::Road, "MAX. 8 GOLFERS OR 1 EGO", v(0.0, 4.44, 0.19), 0.34, 6.4, CHALK);
    // A door for those who take the stairs, and pipes.
    it.cube(v(7.6, 1.2, 0.04), v(1.9, 2.4, 0.16), TRIM).cube(v(7.6, 1.15, 0.1), v(1.5, 2.2, 0.12), TEAL).cube(v(7.1, 1.1, 0.2), v(0.08, 0.26, 0.1), BRASS);
    signs::board(&mut it, v(7.6, 2.86, 0.2), (3.0, 0.62), Corner::Round(0.1), (0.1, 0.05), BRASS, SLATE);
    write(&mut it, Face::Road, "STAIRS (REALLY?)", v(7.6, 2.86, 0.22), 0.36, 2.6, CHALK);
    it.rod(v(-7.6, 0.5, 0.16), v(-7.6, HOUSE.high, 0.16), 0.12, 8, TEAL).rod(v(-8.2, 0.5, 0.14), v(-8.2, HOUSE.high, 0.14), 0.07, 6, IRON);
    m.add(&it, side);
    // Grilles where the machines breathe, on the side towards the deck.
    let front = Transform::from_xyz(HOUSE.x, 0.0, -HOUSE.s - HOUSE.half_length - 0.02).with_rotation(Quat::from_rotation_y(PI));
    let mut it = Shape::new();
    for x in [-15.6f32, 15.4] {
        it.cube(v(x, 3.2, 0.04), v(3.0, 2.0, 0.16), TRIM).cube(v(x, 3.2, 0.1), v(2.6, 1.6, 0.1), SLATE);
        for k in 0..7 {
            it.cube(v(x, 2.55 + k as f32 * 0.22, 0.17), v(2.6, 0.1, 0.08), RIB);
        }
    }
    m.add(&it, front);
}

fn roof(m: &mut Shape) {
    let (c, top) = (v(HOUSE.x, HOUSE.high + 0.24, -HOUSE.s), HOUSE.high + 0.24);
    // The name, on a frame, for the whole deck to read.
    let mut sign = Shape::new();
    for x in [-9.0f32, -3.0, 3.0, 9.0] {
        sign.rod(v(x, -3.4, -0.3), v(x, 4.4, -0.3), 0.13, 6, TEAL).rod(v(x, -3.4, -3.4), v(x, 3.0, -0.35), 0.09, 6, TEAL).rod(v(x, -3.4, -3.4), v(x, -0.2, -0.35), 0.06, 6, TEAL);
    }
    for y in [0.5f32, 4.2] {
        sign.rod(v(-10.4, y, -0.3), v(10.4, y, -0.3), 0.08, 6, TEAL);
    }
    signs::board(&mut sign, v(0.0, 2.72, -0.2), (22.0, 3.9), Corner::Step(0.4), (0.14, 0.13), BRASS, SLATE);
    let mut x = -10.1;
    // Each letter has its own box, and the O is where a ball would go.
    for (letter, wide) in [("T", 2.6f32), ("H", 2.8), ("E", 2.5), ("", 0.8), ("L", 2.4), ("O", 3.0), ("F", 2.5), ("T", 2.6)] {
        if letter == "O" {
            let at = v(x + wide / 2.0, 2.7, 0.0);
            let mut ball = Shape::new();
            ball.sphere(Vec3::ZERO, Vec3::splat(1.5), (12, 18), |_, _| 0xFFFFFF);
            for i in 0..70 {
                let y = 1.0 - (i as f32 + 0.5) / 35.0;
                let a = i as f32 * 2.399_963;
                ball.sphere(v((1.0 - y * y).sqrt() * a.cos(), y, (1.0 - y * y).sqrt() * a.sin()) * 1.485, Vec3::splat(0.12), (3, 6), |_, _| 0xC6D2D8);
            }
            // Half buried in the board, or it would hide the letter beside it from the side.
            sign.add(&ball, Transform::from_translation(at).with_scale(v(0.92, 0.92, 0.3)));
        } else if !letter.is_empty() {
            let at = v(x + wide / 2.0, 2.7, 0.0);
            write(&mut sign, Face::Slab, letter, at + v(0.14, -0.14, -0.12), 3.7, wide * 0.98, IRON);
            write(&mut sign, Face::Slab, letter, at + v(0.07, -0.07, -0.04), 3.7, wide * 0.98, 0xA8462E);
            write(&mut sign, Face::Slab, letter, at + Vec3::Z * 0.04, 3.7, wide * 0.98, 0xFFF1D0);
        }
        x += wide + 0.12;
    }
    signs::board(&mut sign, v(0.0, 0.52, 0.06), (13.4, 1.04), Corner::Cut(0.14), (0.14, 0.07), BRASS, SLATE);
    write(&mut sign, Face::Deco, "LEVEL 12   DOWNTOWN", v(0.0, 0.52, 0.09), 0.7, 12.4, GOLD);
    m.add(&sign, Transform::from_xyz(HOUSE.x + 2.0, top + 3.4, -HOUSE.s - HOUSE.half_length + 0.9).with_rotation(Quat::from_rotation_y(PI)));
    // A tank as on every old house, with the name of the building. From the deck it stands beside the big sign.
    let foot = c + v(14.4, 0.0, 6.4);
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.rod(foot + v(x * 2.2, 0.0, z * 2.2), foot + v(x * 1.8, 3.4, z * 1.8), 0.16, 6, TEAL);
        m.rod(foot + v(x * 2.2, 0.2, z * 2.2), foot + v(-x * 1.8, 3.2, z * 1.8), 0.06, 5, TEAL);
    }
    m.cube(foot + Vec3::Y * 3.5, v(5.6, 0.3, 5.6), 0x6B5548);
    m.lathe(foot + Vec3::Y * 3.6, &[(2.7, 0.0), (2.8, 4.4), (3.1, 4.4), (0.3, 6.4), (0.0, 6.7)], 20, |i| if i == 0 { 0xB07A52 } else { BRICK });
    for y in [0.5f32, 2.2, 3.9] {
        m.lathe(foot + Vec3::Y * (3.6 + y), &[(2.76, 0.0), (2.9, 0.0), (2.9, 0.14), (2.76, 0.14)], 20, |_| 0x5E463A);
    }
    let mut name = Shape::new();
    write(&mut name, Face::Slab, "FAIRWAY TOWER", v(0.0, 0.9, 0.0), 0.86, 5.0, CREAM);
    write(&mut name, Face::Road, "EST. 1964", v(0.0, 0.06, 0.0), 0.5, 3.0, CREAM);
    let around = name.refined(0.5).moved(|p| v((p.x / 2.86).sin() * 2.88, p.y, (p.x / 2.86).cos() * 2.88));
    m.add(&around, Transform::from_translation(foot + Vec3::Y * 5.6).with_rotation(Quat::from_rotation_y(2.8)));
    // What cools the machines of the elevators. The fans turn in `moving`.
    for (k, (x, z)) in FANS.into_iter().enumerate() {
        let at = c + v(x, 0.0, z);
        m.cube(at + Vec3::Y * 0.9, v(3.4, 1.8, 3.4), 0xC3CBCF).cube(at + Vec3::Y * 1.86, v(3.6, 0.14, 3.6), RIB);
        m.lathe(at + Vec3::Y * 1.9, &[(1.3, 0.0), (1.4, 0.34), (1.25, 0.34), (1.2, 0.04), (0.0, 0.04)], 18, |i| if i < 2 { TEAL } else { SLATE });
        for i in 0..5 {
            m.cube(at + v(0.0, 0.35 + i as f32 * 0.26, -1.72), v(2.8, 0.13, 0.08), if k == 0 { 0x8D989F } else { 0x7C8890 });
        }
    }
    m.rod(c + v(13.0, 0.0, -4.0), c + v(13.0, 6.0, -4.0), 0.07, 6, CHROME);
}

const FANS: [(f32, f32); 2] = [(1.0, 3.4), (6.2, 3.4)];

fn coffee(m: &mut Shape) {
    let (c, w, d) = (v(CANOPY.x, CANOPY.high, -CANOPY.s), CANOPY.half_width * 2.0, CANOPY.half_length * 2.0);
    // A slab with a bright edge, and beams on its underside.
    m.cube(c + Vec3::Y * 0.2, v(w, 0.4, d), CREAM).cube(c + Vec3::Y * 0.42, v(w - 0.6, 0.1, d - 0.6), PRECAST);
    m.cube(c + v(0.0, 0.2, -d / 2.0 - 0.06), v(w + 0.2, 0.24, 0.14), BRASS).cube(c + v(w / 2.0 + 0.06, 0.2, 0.0), v(0.14, 0.24, d), BRASS);
    for i in 0..7 {
        m.cube(c + v(mix(-w / 2.0 + 0.8, w / 2.0 - 0.8, i as f32 / 6.0), -0.12, 0.0), v(0.22, 0.24, d - 0.3), 0xB98A5C);
    }
    for i in 0..6 {
        let at = c + v(-10.0 + i as f32 * 4.0, 0.0, -1.0);
        m.rod(at, at - Vec3::Y * 0.7, 0.02, 4, IRON).lathe(at - Vec3::Y * 1.1, &[(0.0, 0.0), (0.24, 0.03), (0.34, 0.12), (0.1, 0.4), (0.0, 0.42)], 12, |i| if i < 1 { 0xFFF4D2 } else { TEAL });
        m.glowing().sphere(at - Vec3::Y * 1.06, v(0.18, 0.06, 0.18), (4, 8), |_, _| 0xFFF4D2).lit();
    }
    for it in COLUMNS {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.35, 0.0), (0.35, 0.3), (0.2, 0.42), (0.2, CANOPY.high - 0.5), (0.44, CANOPY.high), (0.0, CANOPY.high)], 12, |i| if i < 2 { AMBER } else { TEAL });
    }
    // The sign on the edge of the roof, for those on the deck.
    let mut sign = Shape::new();
    signs::board(&mut sign, v(0.0, 0.0, 0.0), (13.0, 2.0), Corner::Round(0.5), (0.3, 0.12), BRASS, 0x27584F);
    neon(&mut sign, Face::Script, "The Espresso Shot", v(0.9, 0.24, 0.03), 1.34, 9.6, 0xFFF1D0);
    write(&mut sign, Face::Road, "CARS AND COFFEE.  DECAF IS A PENALTY.", v(0.9, -0.62, 0.03), 0.38, 9.4, GOLD);
    // A cup with a flag in it.
    let cup = v(-5.2, -0.1, 0.05);
    sign.quad(cup + v(-0.42, 0.3, 0.0), cup + v(-0.3, -0.45, 0.0), cup + v(0.3, -0.45, 0.0), cup + v(0.42, 0.3, 0.0), CREAM);
    signs::rim(&mut sign, cup + v(0.52, 0.0, 0.0), (0.46, 0.46), Corner::Round(0.2), 0.0, 0.09, CREAM);
    sign.cube(cup + v(0.05, 0.62, 0.02), v(0.06, 0.7, 0.02), CREAM).tri(cup + v(0.08, 0.97, 0.02), cup + v(0.08, 0.57, 0.02), cup + v(0.62, 0.77, 0.02), AMBER);
    m.add(&sign, Transform::from_xyz(CANOPY.x, CANOPY.high + 1.35, -CANOPY.s - CANOPY.half_length + 0.05).with_rotation(Quat::from_rotation_y(PI)));
    // Everything below is seen from the deck: the front looks north.
    let place = |x: f32, s: f32| Transform::from_xyz(x, 0.0, -s).with_rotation(Quat::from_rotation_y(PI));
    let mut bar = Shape::new();
    let (w, h) = (COUNTER.half_width * 2.0, COUNTER.high);
    bar.cube(v(0.0, h / 2.0, 0.0), v(w, h - 0.1, 1.0), TEAL).cube(v(0.0, h - 0.03, 0.0), v(w + 0.24, 0.1, 1.24), CREAM).cube(v(0.0, 0.08, 0.04), v(w, 0.16, 1.04), IRON);
    for i in 0..30 {
        bar.rod(v(-w / 2.0 + 0.2 + i as f32 * (w - 0.4) / 29.0, 0.16, 0.5), v(-w / 2.0 + 0.2 + i as f32 * (w - 0.4) / 29.0, h - 0.1, 0.5), 0.13, 6, if i % 5 == 0 { BRASS } else { 0x3B8176 });
    }
    // The machine, which is older than the building and louder than most of the cars.
    let top = h + 0.02;
    bar.cube(v(-2.6, top + 0.42, -0.05), v(1.7, 0.7, 0.7), CHROME).cube(v(-2.6, top + 0.05, 0.05), v(1.8, 0.1, 0.9), IRON).cube(v(-2.6, top + 0.8, -0.05), v(1.84, 0.08, 0.8), BRASS);
    bar.lathe(v(-2.6, top + 0.84, -0.05), &[(0.3, 0.0), (0.34, 0.2), (0.2, 0.42), (0.05, 0.5), (0.0, 0.7)], 12, |_| BRASS);
    for x in [-3.1f32, -2.6, -2.1] {
        bar.rod(v(x, top + 0.34, 0.34), v(x, top + 0.24, 0.44), 0.07, 6, IRON).rod(v(x, top + 0.3, 0.42), v(x, top + 0.3, 0.72), 0.03, 5, 0x6B4432);
        bar.lathe(v(x, top + 0.1, 0.42), &[(0.05, 0.0), (0.075, 0.12), (0.06, 0.12), (0.0, 0.08)], 8, |_| 0xFFFFFF);
    }
    for k in 0..4 {
        for i in 0..4 {
            bar.lathe(v(-1.2 + i as f32 * 0.2, top + k as f32 * 0.09, -0.2), &[(0.05, 0.0), (0.075, 0.1), (0.0, 0.1)], 8, |_| if (i + k) % 3 == 0 { MINT } else { CREAM });
        }
    }
    // Croissants under glass, and the jar for tips.
    bar.lathe(v(1.2, top, 0.0), &[(0.46, 0.0), (0.5, 0.05), (0.0, 0.05)], 16, |_| BRASS);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU;
        bar.blob(v(1.2 + a.cos() * 0.24, top + 0.13, a.sin() * 0.24), v(0.15, 0.08, 0.10), 0.15, i, 0xD99A4E);
    }
    bar.lathe(v(1.2, top + 0.02, 0.0), &[(0.47, 0.0), (0.49, 0.03), (0.0, 0.03)], 16, |_| CHROME);
    // A lid of glass, of which one sees the edge and the light on it.
    for i in 0..7 {
        let p = |k: i32| (k as f32 / 14.0 * PI).sin() * 0.46;
        let y = |k: i32| (k as f32 / 14.0 * PI).cos() * 0.44;
        for a in [0.0f32, FRAC_PI_2] {
            let way = v(a.cos(), 0.0, a.sin());
            for side in [-1.0f32, 1.0] {
                bar.rod(v(1.2, top + y(i), 0.0) + way * side * p(i), v(1.2, top + y(i + 1), 0.0) + way * side * p(i + 1), 0.012, 4, 0xD8EEF2);
            }
        }
    }
    bar.sphere(v(1.2, top + 0.47, 0.0), Vec3::splat(0.05), (4, 6), |_, _| BRASS);
    bar.lathe(v(2.6, top, 0.1), &[(0.13, 0.0), (0.13, 0.3), (0.1, 0.34), (0.0, 0.34)], 10, |i| if i == 0 { 0xBFDDE0 } else { BRASS });
    let mut tips = Shape::new();
    signs::board(&mut tips, v(3.5, top + 0.24, 0.2), (1.7, 0.6), Corner::Round(0.06), (0.03, 0.03), BRASS, SLATE);
    write(&mut tips, Face::Road, "TIPS", v(3.5, top + 0.38, 0.22), 0.22, 1.2, GOLD);
    write(&mut tips, Face::Road, "KEEP YOUR HEAD DOWN", v(3.5, top + 0.13, 0.22), 0.16, 1.56, CHALK);
    bar.add(&tips, Transform::IDENTITY);
    m.add(&bar, place(COUNTER.x, COUNTER.s));
    let mut menu = Shape::new();
    signs::board(&mut menu, v(0.0, 3.16, 0.12), (7.8, 2.3), Corner::Round(0.12), (0.1, 0.09), 0xB98A5C, SLATE);
    for (i, (what, price)) in [("DRIP   STRAIGHT DOWN THE MIDDLE", "40"), ("ESPRESSO   THE DOUBLE EAGLE", "60"), ("COLD BREW   FROM THE ROUGH", "70"), ("CROISSANT   SLIGHTLY SLICED", "55")].into_iter().enumerate() {
        let y = 3.44 - i as f32 * 0.37;
        write(&mut menu, Face::Road, what, v(-0.55, y, 0.14), 0.3, 6.2, CHALK);
        write(&mut menu, Face::Slab, price, v(3.2, y, 0.14), 0.27, 0.8, GOLD);
    }
    write(&mut menu, Face::Road, "NO REVVING IN LINE", v(0.0, 3.96, 0.14), 0.36, 6.6, MINT);
    // Shelves on both sides of it.
    for side in [-1.0f32, 1.0] {
        for k in 0..3 {
            let y = 1.9 + k as f32 * 0.7;
            menu.cube(v(side * 5.6, y, 0.2), v(2.6, 0.07, 0.36), 0xB98A5C);
            for i in 0..6 {
                let x = side * 5.6 - 1.05 + i as f32 * 0.42;
                menu.lathe(v(x, y + 0.04, 0.2), &[(0.12, 0.0), (0.12, 0.3), (0.07, 0.36), (0.0, 0.36)], 8, |_| [TEAL, BRASS, CREAM, BRICK, MINT][(i * 3 + k) % 5]);
            }
        }
    }
    m.add(&menu, place(CANOPY.x, HOUSE.s + HOUSE.half_length));
    for (k, it) in TABLES.into_iter().enumerate() {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.34, 0.0), (0.3, 0.06), (0.05, 0.1), (0.05, 1.02), (0.45, 1.04), (0.45, 1.1), (0.0, 1.1)], 14, |i| if i > 3 { SLATE } else { BRASS });
        for i in 0..2 {
            let a = i as f32 * 2.6 + k as f32;
            m.lathe(foot + v(a.cos() * 0.26, 1.1, a.sin() * 0.26), &[(0.1, 0.0), (0.1, 0.015), (0.045, 0.02), (0.07, 0.11), (0.0, 0.09)], 8, |i| if i == 3 { 0x5B3A2A } else { CREAM });
        }
    }
    // Tiles below, so that everybody knows where the coffee begins.
    for i in 0..31 {
        for k in 0..13 {
            let (x, z) = (CANOPY.x - 12.4 + i as f32 * 0.8, -CANOPY.s - 5.2 + k as f32 * 0.8);
            m.floor((x, x + 0.8), (z, z + 0.8), 0.01, if i == 0 || k == 0 || i == 30 { TEAL } else if (i + k) % 2 == 0 { 0xD8D2C2 } else { 0xC2BFB4 });
        }
    }
}

fn tickets(m: &mut Shape) {
    let mut it = Shape::new();
    it.cube(v(0.0, 0.9, 0.0), v(1.0, 1.8, 0.7), AMBER).cube(v(0.0, 0.08, 0.0), v(1.14, 0.16, 0.84), IRON).cube(v(0.0, 1.9, 0.08), v(1.3, 0.14, 1.0), TEAL);
    it.cube(v(0.0, 1.35, 0.36), v(0.72, 0.5, 0.04), SLATE).cube(v(0.0, 0.82, 0.37), v(0.5, 0.07, 0.06), SLATE).cube(v(0.12, 0.74, 0.42), v(0.2, 0.16, 0.02), CHALK);
    it.glowing();
    write(&mut it, Face::Road, "LOST TICKET", v(0.0, 1.45, 0.39), 0.12, 0.64, GOLD);
    write(&mut it, Face::Road, "PAYS FULL PAR", v(0.0, 1.27, 0.39), 0.11, 0.64, GOLD);
    it.lit();
    m.add(&it, stand(TICKETS.x, 0.0, TICKETS.s, FRAC_PI_2));
}

/// A cup, the lever, and a look at who has just parked across two spaces.
pub fn brews(t: f32) -> Pose {
    let mut pose = Pose::default();
    let pull = (t * 0.9).sin().max(0.0);
    pose.arm(1.0, 0.95 - pull * 0.4, 0.08, 0.7 + pull * 0.3);
    pose.arm(-1.0, 0.7 + (t * 1.7).sin() * 0.06, 0.05, 0.8);
    pose.turn(Joint::Torso, Quat::from_rotation_y(0.25 * (t * 0.45).sin()) * Quat::from_rotation_x(-0.12));
    pose.turn(Joint::Head, Quat::from_rotation_y((t * 0.33).sin() * 0.5) * Quat::from_rotation_x(-0.08 + pull * 0.1));
    pose
}

pub fn crowd() -> Vec<Seat> {
    let who = |i: i32| Character::bystander(i as u32 * 53 + 12_011);
    let mut out = Vec::new();
    // Toby and Fran, who bought the same jacket on different days.
    for (i, (x, turn, way)) in [(-0.8f32, -FRAC_PI_2, Way::Nod), (0.8, FRAC_PI_2, Way::Nod)].into_iter().enumerate() {
        let text = ["body=tall; skin=plain:peach; hair=short:blond; face=shades:ink; top=jacket:cream/amber; bottoms=chinos:navy/navy; shoes=golf:cream/ink", "body=regular; skin=plain:umber; hair=curls:ink; face=shades:ink; top=jacket:cream/amber; bottoms=chinos:stone/stone; shoes=golf:cream/ink"][i];
        out.push(Seat::new(Character::from_text(text), stand(TABLES[1].x + x, 0.01, TABLES[1].s, turn), way).with(Holds::Cup));
    }
    for (i, (x, s, turn)) in [(-40.3f32, -220.7f32, -1.4f32), (-38.6, -221.2, 1.1), (-29.5, -220.4, -1.6), (-36.6, -223.6, PI), (-31.0, -223.8, PI - 0.3), (-30.0, -222.9, 2.7)].into_iter().enumerate() {
        let way = [Way::Nod, Way::Nod, Way::Lean, Way::Nod, Way::Nod, Way::Nod][i];
        out.push(Seat::new(who(i as i32), stand(x, 0.01, s, turn), way).with(if i < 3 { Holds::Cup } else { Holds::Nothing }));
    }
    out
}

pub fn moving() -> Vec<(Shape, Transform, How)> {
    let mut all = Vec::new();
    for (k, (x, z)) in FANS.into_iter().enumerate() {
        let mut fan = Shape::new();
        fan.lathe(Vec3::ZERO, &[(0.2, 0.0), (0.2, 0.12), (0.0, 0.2)], 10, |_| AMBER);
        for i in 0..5 {
            let mut blade = Shape::new();
            blade.cube(v(0.66, 0.04, 0.0), v(1.0, 0.03, 0.42), 0xAEB9BF);
            fan.add(&blade, Transform::from_rotation(Quat::from_rotation_y(i as f32 / 5.0 * TAU) * Quat::from_rotation_x(0.35)));
        }
        let home = Transform::from_xyz(HOUSE.x + x, HOUSE.high + 2.2, -HOUSE.s + z);
        all.push((fan, home, How::Turn { home, speed: if k == 0 { 2.6 } else { 1.9 } }));
    }
    // A sock that shows how much the wind takes from a drive.
    let mut sock = Shape::new();
    for i in 0..5 {
        let (a, b) = (i as f32 * 0.62, (i + 1) as f32 * 0.62);
        let r = |x: f32| 0.36 - x * 0.055;
        for k in 0..8 {
            let p = |x: f32, k: i32| v(x, (k as f32 / 8.0 * TAU).cos() * r(x) - x * x * 0.05, (k as f32 / 8.0 * TAU).sin() * r(x));
            let color = if i % 2 == 0 { AMBER } else { CHALK };
            sock.quad(p(a, k), p(b, k), p(b, k + 1), p(a, k + 1), color).quad(p(a, k + 1), p(b, k + 1), p(b, k), p(a, k), color);
        }
    }
    let home = Transform::from_xyz(HOUSE.x + 13.0, HOUSE.high + 6.0, -HOUSE.s - 4.0).with_rotation(Quat::from_rotation_y(2.3));
    all.push((sock, home, How::Turning { home, wide: 0.35, speed: 0.7 }));
    all
}
