//! The bar, the cage, and the cabinet with everything that anybody has ever won.

use sim::casino::{BAR, CAGE, CUPS};

use super::{kit::*, *};


pub fn bar(m: &mut Shape) {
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
pub fn cage(m: &mut Shape) {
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
