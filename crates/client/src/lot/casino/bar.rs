//! The bar, the cage, and the cabinet with everything that anybody has ever won.

use sim::casino::{BAR, CAGE, CUPS};

use super::{kit::*, *};

pub fn bar(m: &mut Shape) {
    let (w, h) = (BAR.half_width, BAR.high);
    let back = -BACK + 0.1;
    let mut it = Shape::new();
    it.cube(v(0.0, h / 2.0 - 0.04, 0.0), v(w * 2.0, h - 0.08, 1.0), WOOD);
    it.cube(v(0.0, h - 0.03, 0.02), v(w * 2.0 + 0.2, 0.1, 1.3), PLASTER);
    // Its edge is dark, so that the top doesn't end in nothing.
    it.cube(v(0.0, h - 0.03, 0.675), v(w * 2.0 + 0.24, 0.125, 0.03), WALNUT);
    it.cube(v(0.0, h - 0.03, 0.692), v(w * 2.0 + 0.24, 0.022, 0.012), BRASS);
    it.rod(v(-w, 0.22, 0.64), v(w, 0.22, 0.64), 0.035, 6, BRASS);
    for i in 0..10 {
        it.cube(v(-w + 0.8 + i as f32 * 1.6, 0.58, 0.51), v(1.3, 0.72, 0.05), 0x8F5238);
    }
    // Water, as far as one gets to it in here.
    it.glowing();
    for (y, color) in [(1.01f32, AQUA), (0.965, 0x2C8FB0)] {
        let p = |k: i32, up: f32| v(-w + 0.1 + k as f32 * (w * 2.0 - 0.2) / 180.0, y + (k as f32 * TAU / 12.0 + y * 25.0).sin() * 0.026 + up, 0.56);
        for k in 0..180 {
            it.quad(p(k, -0.013), p(k + 1, -0.013), p(k + 1, 0.013), p(k, 0.013), color);
        }
    }
    it.cube(v(0.0, 0.05, 0.515), v(w * 2.0 - 0.1, 0.035, 0.04), AQUA).lit();
    for i in 0..9 {
        stool(&mut it, v(-w + 0.9 + i as f32 * 1.78, 0.0, 1.05), 0.78);
    }
    for i in 0..9 {
        // Beside the taps there is only room to the left of them.
        let x = -w + 0.9 + i as f32 * 1.78 - if i == 6 { 0.62 } else { 0.0 };
        round_of_drinks(&mut it, i, v(x, h + 0.02, 0.36));
    }
    // What drips from the taps, drips on the name of the house.
    let mat = v(3.9, h + 0.021, 0.40);
    it.cube(mat + Vec3::Y * 0.006, v(1.24, 0.012, 0.36), 0x1F5E50);
    let mut words = Shape::new();
    signs::rim(&mut words, Vec3::ZERO, (1.20, 0.32), Corner::Round(0.03), 0.0, 0.012, GOLD);
    write(&mut words, Face::Script, "The Water Hazard", Vec3::ZERO, 0.17, 1.05, CREAM);
    it.add(&words, Transform::from_translation(mat + Vec3::Y * 0.0145).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, 1.0, 0.1)));
    m.add(&it, stand(BAR.x, 0.0, BAR.s, 0.0));
    shelves(m, back);
    let mut sign = Shape::new();
    signs::board(&mut sign, v(0.0, 0.0, 0.25), (9.0, 1.5), Corner::Round(0.5), (0.2, 0.1), PALM, NIGHT);
    neon(&mut sign, Face::Script, "The Water Hazard", v(0.0, 0.2, 0.29), 1.05, 8.0, AQUA);
    write(&mut sign, Face::Road, "ICE ONLY, NO DRIVING", v(0.0, -0.48, 0.29), 0.28, 7.0, CREAM);
    m.add(&sign, stand(BAR.x, 4.5, BACK - 0.05, 0.0));
}

/// What is in front of a stool: a coaster with a drink on it, and something that the last one left.
fn round_of_drinks(m: &mut Shape, i: i32, at: Vec3) {
    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
    let c = at + v(-0.16 * side, 0.0, 0.0);
    m.lathe(c, &[(0.085, 0.0), (0.085, 0.008), (0.066, 0.009), (0.0, 0.009)], 12, |k| if k == 2 { [PALM, CLAY, 0x35809A][i as usize % 3] } else { CREAM });
    let c = c + Vec3::Y * 0.009;
    if i % 3 == 1 {
        // A long one with ice.
        m.lathe(c, &[(0.042, 0.0), (0.054, 0.17), (0.0, 0.155)], 9, |_| 0xE88A4A);
        m.cube(c + v(0.01, 0.165, 0.0), Vec3::splat(0.045), 0xCFEFF0);
        m.rod(c + v(0.0, 0.06, 0.0), c + v(0.07, 0.25, 0.02), 0.007, 4, CREAM);
    } else {
        // An olive on a tee.
        m.lathe(c, &[(0.040, 0.0), (0.040, 0.006), (0.007, 0.012), (0.007, 0.095), (0.075, 0.165), (0.0, 0.150)], 10, |_| if i % 3 == 0 { 0xBFE8E0 } else { 0xF2B84A });
        let (a, b) = (c + v(-0.03, 0.135, 0.0), c + v(0.085, 0.215, 0.01));
        m.rod(a, b, 0.008, 5, CREAM);
        m.sphere(a.lerp(b, 0.55), Vec3::splat(0.022), (4, 7), |_, _| 0x7FA04E);
    }
    let c = at + v(0.18 * side, 0.0, 0.05);
    match i % 4 {
        0 => {
            m.lathe(c, &[(0.05, 0.0), (0.10, 0.06), (0.09, 0.06), (0.0, 0.04)], 11, |k| if k == 2 { 0xB8793C } else { CLAY });
            for k in 0..6 {
                let a = k as f32 * 2.4;
                m.sphere(c + v(a.cos() * 0.045, 0.062, a.sin() * 0.045), v(0.026, 0.017, 0.020), (3, 6), |_, _| [0xD9A05A, 0xC4884A][k % 2]);
            }
        }
        1 | 3 => {
            // The bill is a scorecard, and nobody has ever been under par in here.
            let mut card = Shape::new();
            card.cube(Vec3::Y * 0.003, v(0.15, 0.006, 0.21), 0xFFF8E8);
            for k in 0..5 {
                card.quad(v(-0.06, 0.0075, -0.055 + k as f32 * 0.030), v(-0.06, 0.0075, -0.049 + k as f32 * 0.030), v(0.06, 0.0075, -0.049 + k as f32 * 0.030), v(0.06, 0.0075, -0.055 + k as f32 * 0.030), 0x8FA8A0);
            }
            card.quad(v(-0.075, 0.0075, -0.105), v(-0.075, 0.0075, -0.070), v(0.075, 0.0075, -0.070), v(0.075, 0.0075, -0.105), PALM);
            card.rod(v(0.10, 0.008, 0.07), v(0.085, 0.008, -0.06), 0.006, 5, GOLD);
            m.add(&card, Transform::from_translation(c).with_rotation(Quat::from_rotation_y(side * 0.3)));
        }
        _ => {}
    }
    // A ring where the last glass was.
    let p = |k: i32, r: f32| at + v(0.02 * side, 0.0015, 0.17) + v((k as f32 / 12.0 * TAU).cos() * r, 0.0, (k as f32 / 12.0 * TAU).sin() * r);
    for k in 0..10 {
        m.quad(p(k + 1, 0.040), p(k + 1, 0.048), p(k, 0.048), p(k, 0.040), 0xC9A67A);
    }
}

/// Five niches with the light behind them, brighter towards the top, and everything that can be poured.
fn shelves(m: &mut Shape, back: f32) {
    let wide = BAR.half_width * 2.0 - 1.0;
    m.glowing();
    for (y, high, color) in [(1.64f32, 0.68f32, 0xF09A48), (2.34, 0.70, 0xFFC062), (3.05, 0.70, 0xFFE09A)] {
        m.cube(v(BAR.x, y, back), v(wide, high, 0.06), color);
    }
    m.lit();
    for k in 0..=5 {
        let x = BAR.x + (k as f32 / 5.0 - 0.5) * wide;
        m.cube(v(x, 2.32, back + 0.22), v(0.16, 2.24, 0.44), WALNUT);
        m.cube(v(x, 2.32, back + 0.45), v(0.05, 2.24, 0.03), BRASS);
    }
    m.cube(v(BAR.x, 3.46, back + 0.24), v(wide + 0.3, 0.12, 0.52), WALNUT);
    m.cube(v(BAR.x, 1.20, back + 0.24), v(wide + 0.3, 0.14, 0.52), WALNUT);
    for (row, y) in [1.5f32, 2.2, 2.9].into_iter().enumerate() {
        m.cube(v(BAR.x, y - 0.04, back + 0.2), v(wide, 0.07, 0.36), WOOD);
        m.cube(v(BAR.x, y - 0.04, back + 0.39), v(wide, 0.035, 0.02), BRASS);
        for niche in 0..5usize {
            // In groups of the same kind with gaps between them, as somebody puts them back.
            let groups: &[(f32, usize)] = if row == 1 { &[(-1.16, 3), (0.78, 2)] } else { [&[(-1.18, 2), (-0.30, 5)][..], &[(-1.16, 3), (0.62, 3)], &[(-0.95, 5), (0.98, 2)]][(niche + row) % 3] };
            let flip = if (niche * 3 + row) % 2 == 0 { 1.0 } else { -1.0 };
            let middle = v(BAR.x + (niche as f32 - 2.0) * wide / 5.0, y, back + 0.2);
            if row == 1 {
                // Between them what the house is proud of.
                odd(m, niche, middle);
            }
            for (g, i) in groups.iter().enumerate().flat_map(|(g, (_, count))| (0..*count).map(move |i| (g, i))) {
                // Now and then two of a group aren't from the same case.
                let r = |k: i32| rand((niche * 7 + g + row * 50) as i32 + 2700 + if i == 1 { 400 } else { 0 }, k);
                let at = middle + Vec3::X * flip * (groups[g].0 + i as f32 * 0.205);
                bottle(m, at, r);
            }
        }
    }
}

fn bottle(m: &mut Shape, at: Vec3, r: impl Fn(i32) -> f32) {
    let h = 0.34 + r(2) * 0.18;
    let color = [PALM, 0xC98E32, CLAY, 0x4E8A5C, 0x8A5A3C, 0x35809A, 0x8E4A62][(r(3) * 7.0) as usize % 7];
    let label = [CREAM, GOLD, 0xE8D8B8][(r(4) * 3.0) as usize % 3];
    // Slim ones, round ones, and those with shoulders.
    let (a, b) = [(0.068, 0.058), (0.092, 0.050), (0.080, 0.080)][(r(5) * 3.0) as usize % 3];
    m.lathe(at, &[(a * 0.95, 0.0), (a, h * 0.16), (a, h * 0.44), (b, h * 0.62), (0.026, h * 0.76), (0.026, h * 0.93), (0.034, h * 0.93), (0.030, h), (0.0, h)], 7, |k| if k == 1 { label } else if k >= 5 { BRASS } else { color });
}

/// A ball in a glass case, a small car, a cup, a boat that found the hazard, and the last tee.
fn odd(m: &mut Shape, which: usize, at: Vec3) {
    let p = |x: f32, y: f32| at + v(x, y, 0.0);
    match which {
        0 | 4 => {
            m.lathe(at, &[(0.11, 0.0), (0.11, 0.06), (0.025, 0.08), (0.02, 0.24), (0.07, 0.29), (0.0, 0.28)], 12, |i| if i < 2 { WALNUT } else { GOLD });
            m.sphere(p(0.0, 0.37), Vec3::splat(0.10), (8, 12), |_, _| 0xFBF4E4);
        }
        1 => {
            m.cube(p(0.0, 0.03), v(0.50, 0.06, 0.20), WALNUT);
            m.cube(p(0.0, 0.15), v(0.44, 0.09, 0.17), 0x17A398);
            m.block_at(at.x - 0.02, (at.y + 0.19, at.y + 0.28), (0.12, at.z - 0.08, at.z + 0.08), (0.08, at.z - 0.07, at.z + 0.07), CREAM);
            for x in [-0.13, 0.13] {
                m.rod(p(x, 0.105) + Vec3::Z * 0.06, p(x, 0.105) + Vec3::Z * 0.10, 0.045, 10, 0x3F3935);
            }
        }
        2 => {
            m.lathe(at, &[(0.10, 0.0), (0.10, 0.06), (0.03, 0.09), (0.025, 0.18), (0.12, 0.28), (0.15, 0.44), (0.13, 0.44), (0.0, 0.32)], 14, |i| if i == 0 { NIGHT } else { GOLD });
            for side in [-1.0f32, 1.0] {
                m.rod(p(side * 0.13, 0.40), p(side * 0.22, 0.36), 0.014, 5, GOLD).rod(p(side * 0.22, 0.36), p(side * 0.12, 0.27), 0.014, 5, GOLD);
            }
        }
        _ => {
            m.lathe(at, &[(0.17, 0.0), (0.17, 0.03), (0.0, 0.035)], 12, |_| 0x35809A);
            m.block_at(at.x, (at.y + 0.03, at.y + 0.10), (0.10, at.z - 0.04, at.z + 0.04), (0.16, at.z - 0.06, at.z + 0.06), CLAY);
            m.rod(p(0.0, 0.10), p(0.0, 0.42), 0.010, 5, WALNUT);
            m.tri(p(0.015, 0.13), p(0.14, 0.13), p(0.015, 0.40), CREAM).tri(p(-0.015, 0.15), p(-0.015, 0.36), p(-0.10, 0.15), GOLD);
        }
    }
}

/// Where chips would be sold, if they were.
pub fn cage(m: &mut Shape) {
    let (w, d) = (CAGE.half_width, CAGE.half_length);
    let mut it = Shape::new();
    it.cube(v(0.0, 0.55, d - 0.3), v(w * 2.0, 1.1, 0.6), WOOD);
    it.cube(v(0.0, 1.13, d - 0.3), v(w * 2.0 + 0.1, 0.09, 0.75), PLASTER);
    // In front of the rail on the wall.
    it.glowing().quad(v(-w, 1.1, -d + 0.13), v(w, 1.1, -d + 0.13), v(w, 3.1, -d + 0.13), v(-w, 3.1, -d + 0.13), 0xF2C27A).lit();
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
        money(&mut it, v(x, 1.1, -d + 0.45), i);
    }
    safe(&mut it, v(2.2, 2.05, -d + 0.16));
    // At the window where nobody is, and what the other one has to count.
    let mut away = Shape::new();
    away.cube(v(0.0, 0.17, 0.0), v(1.02, 0.36, 0.05), BRASS);
    away.cube(v(0.0, 0.17, 0.01), v(0.94, 0.28, 0.05), NIGHT);
    write(&mut away, Face::Deco, "BACK IN", v(0.0, 0.235, 0.04), 0.095, 0.8, CREAM);
    write(&mut away, Face::Deco, "NINE HOLES", v(0.0, 0.105, 0.04), 0.12, 0.84, GOLD);
    it.add(&away, Transform::from_xyz(2.25, 1.17, d - 0.12).with_rotation(Quat::from_rotation_x(-0.12)));
    for (x, count, color) in [(-3.55f32, 9, CLAY), (-3.44, 6, 0x35809A), (-3.33, 11, GOLD), (-1.25, 7, 0x5E8A5C), (-1.14, 4, CLAY)] {
        for k in 0..count / 2 {
            let y = 1.175 + k as f32 * 0.036;
            it.lathe(v(x, y, d - 0.10), &[(0.045, 0.0), (0.045, 0.024), (0.045, 0.036), (0.0, 0.036)], 10, |i| if i == 1 { CREAM } else { color });
        }
    }
    it.lathe(v(-1.62, 1.175, d - 0.06), &[(0.075, 0.0), (0.075, 0.015), (0.068, 0.035), (0.04, 0.065), (0.012, 0.072), (0.012, 0.09), (0.0, 0.092)], 12, |_| GOLD);
    signs::board(&mut it, v(0.0, 3.42, d + 0.22), (5.4, 1.1), Corner::Cut(0.2), (0.2, 0.09), BRASS, NIGHT);
    neon(&mut it, Face::Slab, "THE CAGE", v(0.0, 0.16 + 3.42, d + 0.26), 0.62, 4.6, GOLD);
    write(&mut it, Face::Road, "NO CHECKS, NO MULLIGANS", v(0.0, 3.08, d + 0.26), 0.24, 4.6, CREAM);
    m.add(&it, stand(CAGE.x, 0.0, CAGE.s, 0.0));
}

/// A bag that is tied at its neck, with a flag on it: the bank is a golf club after all.
fn money(m: &mut Shape, at: Vec3, i: usize) {
    let mut it = Shape::new();
    let cloth = [0xE0C48C, 0xD2B078][i % 2];
    // It sits on its bottom, and folds run up to where the cord pulls it together.
    let rows: Vec<Vec<Vec3>> = [(0.20, 0.0, 0.0), (0.28, 0.05, 0.0), (0.31, 0.17, 0.0), (0.28, 0.31, 0.04), (0.18, 0.42, 0.10), (0.075, 0.49, 0.16), (0.085, 0.53, 0.18), (0.15, 0.62, 0.22), (0.13, 0.63, 0.22)]
        .map(|(r, y, fold): (f32, f32, f32)| (0..=20).map(|k| (k % 20) as f32 / 20.0 * TAU).map(|a| r * (1.0 + fold * (a * 7.0).cos())).zip((0..=20).map(|k| (k % 20) as f32 / 20.0 * TAU)).map(|(r, a)| v(a.cos() * r, y, -a.sin() * r)).collect())
        .into();
    it.skin(&rows, |k, _| Some(if k == 7 { 0xA8854E } else { cloth }));
    it.lathe(Vec3::ZERO, &[(0.085, 0.485), (0.098, 0.505), (0.085, 0.525)], 12, |_| CLAY);
    it.lamplit(0.8);
    signs::icon(&mut it, Icon::Flag, v(0.0, 0.215, 0.318), 0.27, (0x8A4632, 0x8A4632));
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_y((i as f32 * 2.3).sin() * 0.25)));
}

/// The door that everybody looks at. The wheel on it is from a cart.
fn safe(m: &mut Shape, at: Vec3) {
    let mut door = Shape::new();
    door.lathe(Vec3::ZERO, &[(0.86, 0.0), (0.86, 0.08), (0.74, 0.10), (0.74, 0.16), (0.68, 0.18), (0.0, 0.18)], 24, |i| [0x5C6A78, 0x8E9CA6, 0x5C6A78, 0xB9C4C8, 0x8E9CA6][i.min(4)]);
    for k in 0..8 {
        let a = (k as f32 + 0.5) / 8.0 * TAU;
        door.lathe(v(a.cos() * 0.80, 0.08, a.sin() * 0.80), &[(0.035, 0.0), (0.035, 0.03), (0.0, 0.035)], 7, |_| BRASS);
    }
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        door.rod(v(0.0, 0.27, 0.0), v(a.cos() * 0.40, 0.27, a.sin() * 0.40), 0.028, 6, BRASS);
        door.sphere(v(a.cos() * 0.42, 0.27, a.sin() * 0.42), Vec3::splat(0.055), (5, 8), |_, _| CLAY);
    }
    door.rod(v(0.0, 0.18, 0.0), v(0.0, 0.29, 0.0), 0.05, 8, BRASS);
    door.sphere(v(0.0, 0.31, 0.0), Vec3::splat(0.085), (7, 12), |_, _| 0xFBF4E4);
    m.add(&door, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
}

pub fn on_the_bar(m: &mut Shape) {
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
    // Three taps, pulled with what the last guests forgot.
    let c = at(3.9, 0.0);
    m.lathe(c, &[(0.12, 0.0), (0.12, 0.03), (0.05, 0.05), (0.05, 0.30), (0.0, 0.30)], 12, |_| BRASS);
    m.rod(c + v(-0.32, 0.32, 0.0), c + v(0.32, 0.32, 0.0), 0.05, 9, BRASS);
    for (x, color) in [(-0.24, CLAY), (0.0, 0x35809A), (0.24, 0x4E8A5C)] {
        m.rod(c + v(x, 0.32, 0.0), c + v(x, 0.26, 0.14), 0.018, 6, 0xC9D2D6);
        m.rod(c + v(x, 0.34, 0.03), c + v(x, 0.66, 0.06), 0.013, 5, 0xC9D2D6);
        m.sphere(c + v(x + 0.02, 0.69, 0.07), v(0.075, 0.05, 0.055), (6, 10), |_, _| color);
    }
    // Ice, and nothing else.
    let c = at(-1.1, 0.05);
    m.lathe(c, &[(0.11, 0.0), (0.15, 0.22), (0.165, 0.235), (0.13, 0.235), (0.0, 0.19)], 12, |i| if i == 1 { BRASS } else { 0xC9D2D6 });
    for i in 0..5 {
        let a = i as f32 * 2.4;
        m.cube(c + v(a.cos() * 0.07, 0.235 + (i % 2) as f32 * 0.03, a.sin() * 0.07), Vec3::splat(0.07), 0xCFEFF0);
    }
    // Small lamps along it, like balls on tees that hang the wrong way up.
    // None hangs in front of the name.
    for x in [-7.0, -5.0, 5.0, 7.0] {
        let c = v(BAR.x + x, 2.52, -BAR.s + 0.1);
        m.rod(c + Vec3::Y * 0.3, v(c.x, sim::casino::HIGH, c.z), 0.014, 4, BRASS);
        m.lathe(c, &[(0.16, 0.0), (0.15, 0.03), (0.05, 0.18), (0.03, 0.30), (0.0, 0.30)], 12, |i| if i == 0 { BRASS } else { PALM });
        m.glowing().sphere(c - Vec3::Y * 0.02, Vec3::splat(0.085), (6, 10), |_, _| LIGHT).lit();
    }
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

/// Everything anybody in here has ever won.
pub fn trophies(m: &mut Shape) {
    let (w, d, h) = (CUPS.half_length * 2.0, CUPS.half_width * 2.0, CUPS.high);
    let mut it = Shape::new();
    it.cube(v(0.0, 0.30, 0.0), v(w, 0.60, d), WOOD);
    it.cube(v(0.0, h - 0.08, 0.0), v(w + 0.1, 0.18, d + 0.08), WOOD);
    it.cube(v(0.0, h + 0.04, 0.0), v(w + 0.16, 0.07, d + 0.14), BRASS);
    for x in [-w / 2.0 + 0.05, w / 2.0 - 0.05] {
        it.cube(v(x, h / 2.0, 0.0), v(0.10, h, d), WOOD);
    }
    it.glowing().quad(v(-w / 2.0, 0.6, -d / 2.0 + 0.03), v(w / 2.0, 0.6, -d / 2.0 + 0.03), v(w / 2.0, h - 0.1, -d / 2.0 + 0.03), v(-w / 2.0, h - 0.1, -d / 2.0 + 0.03), 0xF6CF8E).lit();
    // Velvet, as if it mattered, and rays behind the one in the middle.
    it.cube(v(0.0, 1.32, -0.02), v(w - 0.18, 0.05, d - 0.12), 0x9A2F38);
    it.cube(v(0.0, 0.615, -0.02), v(w - 0.18, 0.03, d - 0.12), 0x9A2F38);
    it.glowing();
    signs::rays(&mut it, v(0.0, 1.70, -d / 2.0 + 0.04), (w - 0.24, 0.70), Vec2::ZERO, 14, 0xFFE8B8);
    it.lit();
    for x in [-0.48, 0.48] {
        it.cube(v(x, 0.95, -0.02), v(0.05, 0.68, d - 0.12), WOOD);
    }
    // The first cone that anybody here has met. All of these have a lamp to themselves.
    let c = v(0.0, 0.63, 0.02);
    let mut won = Shape::new();
    won.cube(c + Vec3::Y * 0.015, v(0.26, 0.03, 0.24), 0x3F3935);
    won.lathe(c + Vec3::Y * 0.03, &[(0.10, 0.0), (0.072, 0.14), (0.048, 0.27), (0.022, 0.40), (0.0, 0.40)], 12, |i| if i == 1 { CREAM } else { 0xE0733C });
    let cup = |it: &mut Shape, at: Vec3, size: f32| {
        const SHINE: Rgb = 0xFFE29A;
        let mut one = Shape::new();
        one.cube(v(0.0, 0.035, 0.0), v(0.21, 0.07, 0.21), 0x4A2C24).cube(v(0.0, 0.035, 0.107), v(0.12, 0.035, 0.006), GOLD);
        let side = [(0.080, 0.07), (0.078, 0.085), (0.035, 0.105), (0.022, 0.145), (0.036, 0.175), (0.022, 0.20), (0.055, 0.225), (0.115, 0.29), (0.138, 0.37), (0.140, 0.445), (0.155, 0.46), (0.150, 0.468), (0.130, 0.458), (0.0, 0.34)];
        one.lathe(Vec3::ZERO, &side, 22, |i| if i == 10 || i == 3 { SHINE } else if i > 11 { 0xB07A2E } else { GOLD });
        for side in [-1.0f32, 1.0] {
            let ear = [(0.125, 0.425), (0.205, 0.455), (0.235, 0.375), (0.175, 0.285), (0.108, 0.285)].map(|(x, y)| v(side * x, y, 0.0));
            crate::lot::craft::pipe(&mut one, &crate::lot::craft::bow(&ear, 0.06), 0.011, 7, GOLD);
        }
        // Where the light runs down it.
        one.glowing().quad(v(-0.082, 0.31, 0.092), v(-0.064, 0.31, 0.100), v(-0.075, 0.435, 0.122), v(-0.098, 0.435, 0.106), 0xFFF3CC).lit();
        it.add(&one, Transform::from_translation(at).with_scale(Vec3::splat(size)));
    };
    cup(&mut won, v(-0.95, 0.60, 0.0), 1.25);
    cup(&mut won, v(0.0, 1.345, 0.0), 1.3);
    cup(&mut won, v(0.95, 0.60, 0.0), 0.7);
    // An iron that met a cart, and a ball that lost.
    won.rod(v(-1.05, 1.42, 0.02), v(-0.72, 1.62, 0.02), 0.014, 5, 0xC9D2D6).rod(v(-0.72, 1.62, 0.02), v(-0.45, 1.40, 0.02), 0.014, 5, 0xC9D2D6);
    won.cube(v(-0.42, 1.40, 0.02), v(0.12, 0.09, 0.04), 0x9AA5AC);
    won.lathe(v(0.85, 1.345, 0.0), &[(0.09, 0.0), (0.05, 0.05), (0.07, 0.09), (0.0, 0.08)], 10, |_| BRASS);
    won.sphere(v(0.85, 1.50, 0.0), v(0.09, 0.07, 0.09), (7, 11), |_, _| 0xFBF4E4);
    won.lamplit(0.92);
    it.add(&won, Transform::IDENTITY);
    for (x, y, big, small) in [(-0.95, 0.42, "LONGEST SLICE", "HIT ROOM 12"), (0.0, 0.42, "MOST IMPROVED", "NOBODY SO FAR"), (0.95, 0.42, "SECOND PLACE", "OF TWO")] {
        it.cube(v(x, y, d / 2.0 + 0.005), v(0.80, 0.26, 0.02), BRASS);
        write(&mut it, Face::Deco, big, v(x, y + 0.05, d / 2.0 + 0.02), 0.085, 0.7, NIGHT);
        write(&mut it, Face::Road, small, v(x, y - 0.06, d / 2.0 + 0.02), 0.065, 0.7, WALNUT);
    }
    m.add(&it, stand(CUPS.x, 0.0, CUPS.s, FRAC_PI_2));
}
