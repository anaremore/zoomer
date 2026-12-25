//! Where people wait: the sofas, the benches beside the way in, and what one sees when leaving.

use sim::casino::{BENCHES, COFFEE, PIERS, SCREEN, SOFAS, TUBS};

use super::{kit::*, light::ARCHES, *};

pub fn draw(m: &mut Shape) {
    sofas(m);
    corner(m);
    tubs(m);
    way_in(m);
    way_out(m);
    no_clock(m);
}

/// Two round sofas.
fn sofas(m: &mut Shape) {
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
}

/// What the two sofas were waiting for.
fn corner(m: &mut Shape) {
    rug(m, (-16.4, 102.6), (6.2, 3.7), [0xC96E4B, 0xF0DFC4, 0xD9B98C]);
    let c = v(COFFEE.x, 0.0, -COFFEE.s);
    m.lathe(c + Vec3::Y * 0.36, &[(0.0, 0.0), (0.52, 0.0), (0.55, 0.07), (0.0, 0.08)], 18, |_| WOOD);
    m.cube(c + Vec3::Y * 0.40, v(1.5, 0.08, 0.72), WOOD);
    for (x, z) in [(-0.62, -0.26), (0.62, -0.26), (-0.62, 0.26), (0.62, 0.26)] {
        m.rod(c + v(x, 0.36, z), c + v(x * 1.12, 0.0, z * 1.2), 0.022, 5, BRASS);
    }
    for (x, z, color) in [(-0.45, 0.1, 0xE88A4A), (0.5, -0.08, 0xBFE8E0), (0.05, 0.12, 0xF2B84A)] {
        m.lathe(c + v(x, 0.45, z), &[(0.045, 0.0), (0.055, 0.15), (0.0, 0.15)], 8, |_| color);
    }
    // Lamps that lean over whoever sits there.
    for (x, z, way) in [(-22.3, 104.6, 1.0f32), (-11.0, 105.0, -1.0)] {
        let foot = v(x, 0.0, z);
        m.lathe(foot, &[(0.24, 0.0), (0.24, 0.05), (0.04, 0.09), (0.0, 0.09)], 12, |_| BRASS);
        let arc = |t: f32| foot + v(way * (1.0 - (t * 1.9).cos()) * 0.62, (t * 1.9).sin() * 2.3, 0.0);
        for i in 0..10 {
            m.rod(arc(i as f32 / 10.0), arc((i + 1) as f32 / 10.0), 0.026, 5, BRASS);
        }
        let end = arc(1.0);
        m.lathe(end - Vec3::Y * 0.22, &[(0.26, 0.0), (0.2, 0.18), (0.05, 0.26), (0.0, 0.26)], 12, |_| CLAY);
        m.glowing().sphere(end - Vec3::Y * 0.22, Vec3::splat(0.12), (6, 9), |_, _| LIGHT).lit();
    }
    // Bricks one can look through, towards the poker. The same from both sides.
    for turn in [0.0, PI] {
        let mut it = Shape::new();
        screen(&mut it, v(-SCREEN.half_width + 0.1, 0.26, 0.02), (SCREEN.half_width * 2.0 - 0.2, 2.12));
        m.add(&it, stand(SCREEN.x, 0.0, SCREEN.s, turn));
    }
    m.cube(v(SCREEN.x, 0.13, -SCREEN.s), v(SCREEN.half_width * 2.0 + 0.3, 0.26, 0.42), WALNUT);
    for side in [-1.0f32, 1.0] {
        m.cube(v(SCREEN.x + side * SCREEN.half_width, 1.32, -SCREEN.s), v(0.2, 2.12, 0.40), WALNUT);
        m.cube(v(SCREEN.x + side * (SCREEN.half_width + 0.105), 1.32, -SCREEN.s), v(0.02, 2.0, 0.08), BRASS);
    }
    m.cube(v(SCREEN.x, 2.42, -SCREEN.s), v(SCREEN.half_width * 2.0 + 0.3, 0.1, 0.42), BRASS);
}

/// Something green on both sides of the way in.
fn tubs(m: &mut Shape) {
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
}

/// Arches of light from the doors to the tables, over the heads of everybody.
fn way_in(m: &mut Shape) {
    for (i, z) in ARCHES.into_iter().enumerate() {
        // The outline of the inner side, from the left to the right.
        let (half, low, top) = (7.6f32, 4.5f32, 6.1f32);
        let p = |k: i32, out: f32| {
            let a = PI * (1.0 - k as f32 / 20.0);
            let bend = |c: f32| c.signum() * c.abs().powf(0.45);
            v(bend(a.cos()) * (half + out), low + bend(a.sin()) * (top - low + out * 0.8), z)
        };
        for k in 0..20 {
            let (a, b, c, d) = (p(k, 0.0), p(k + 1, 0.0), p(k + 1, 0.34), p(k, 0.34));
            let t = Vec3::Z * 0.17;
            m.quad(a + t, b + t, c + t, d + t, 0xE8B277).quad(b - t, a - t, d - t, c - t, 0xE8B277);
            m.quad(a - t, b - t, b + t, a + t, 0xB5452F).quad(d + t, c + t, c - t, d - t, 0xB5452F);
            let color = [0xFF6A30, EMBER, GOLD][i];
            m.glowing().rod(a.lerp(d, -0.12), b.lerp(c, -0.12), 0.045, 5, color).lit();
        }
        for side in [0, 20] {
            m.cube(p(side, 0.17) - Vec3::Y * 0.06, v(0.46, 0.14, 0.44), BRASS);
            m.sphere(p(side, 0.17) - Vec3::Y * 0.22, Vec3::splat(0.13), (6, 10), |_, _| GOLD);
        }
    }
}

/// Benches and green beside the way in, and the wall that one only sees when leaving.
fn way_out(m: &mut Shape) {
    for it in BENCHES {
        let way = -it.x.signum();
        let mut b = Shape::new();
        // Its front is towards z here.
        b.cube(v(0.0, 0.20, 0.22), v(2.9, 0.24, 0.72), WALNUT);
        for k in 0..4 {
            let x = -1.08 + k as f32 * 0.72;
            b.block((0.32, 0.50), (0.35, -0.12, 0.60), (0.33, -0.10, 0.57), LEATHER);
            b.cube(v(x, 0.41, 0.24), v(0.69, 0.18, 0.70), LEATHER);
            b.cube(v(x, 0.72, -0.14), v(0.69, 0.46, 0.16), LEATHER);
        }
        b.cube(v(0.0, 0.40, -0.46), v(3.0, 0.80, 0.46), STONE);
        b.cube(v(0.0, 0.82, -0.46), v(3.08, 0.07, 0.54), BRASS);
        for k in 0..5 {
            // Low at the end past which one sees Top Dollah from the door.
            let size = if it.x > 0.0 && k > 2 { 0.36 } else { 0.72 };
            agave(&mut b, v(-1.2 + k as f32 * 0.6, 0.84, -0.46), size, k + it.x as i32);
        }
        m.add(&b, stand(it.x, 0.0, it.s, way * FRAC_PI_2));
    }
    let z = -FRONT - 0.8;
    for it in PIERS {
        let c = v(it.x, 0.0, -it.s);
        m.cube(c + Vec3::Y * 2.3, v(1.2, 4.6, 0.7), WOOD);
        for y in [0.12, 1.26, 4.5] {
            m.cube(c + Vec3::Y * y, v(1.3, 0.16, 0.8), BRASS);
        }
        for x in [-0.3, 0.0, 0.3] {
            m.cube(c + v(x, 2.9, -0.36), v(0.10, 2.8, 0.05), BRASS);
        }
        m.glowing().sphere(c + v(0.0, 4.0, -0.55), Vec3::splat(0.16), (6, 10), |_, _| LIGHT).lit();
    }
    // A gallery that nobody has ever found the stairs to.
    for side in [-1.0f32, 1.0] {
        let (a, b) = (4.4, ROOM - 0.3);
        let c = side * (a + b) / 2.0;
        m.cube(v(c, 4.86, z - 0.35), v(b - a, 0.34, 0.8), WOOD);
        m.cube(v(c, 5.06, z - 0.40), v(b - a + 0.05, 0.08, 0.9), BRASS);
        m.rod(v(c - (b - a) / 2.0, 5.78, z - 0.74), v(c + (b - a) / 2.0, 5.78, z - 0.74), 0.045, 6, BRASS);
        for i in 0..=26 {
            m.rod(v(c + (i as f32 / 26.0 - 0.5) * (b - a), 5.06, z - 0.74), v(c + (i as f32 / 26.0 - 0.5) * (b - a), 5.78, z - 0.74), 0.020, 4, BRASS);
        }
    }
    let ads = [
        (Icon::Palm, Face::Script, "Mirage Links", "EIGHTEEN HOLES", "SEVENTEEN OF THEM REAL", [0x1F5E58, 0x2E7D78, CREAM, GOLD]),
        (Icon::Sun, Face::Deco, "DRY HEAT", "THE MUSICAL", "BRING WATER", [0xB9613F, 0xD98A63, CREAM, GOLD]),
        (Icon::Flag, Face::Cinema, "PAR 73", "THE LONG ROAD HOME", "ONE STROKE TOO MANY", [0x2A5570, 0x3E8E9E, CREAM, GOLD]),
        (Icon::Star, Face::Fat, "Big Slice", "PIZZA AND GOLF LESSONS", "SAME PRICE, SAME CHEF", [0x7A4B4B, 0x9A6458, CREAM, AQUA]),
    ];
    for (x, (icon, face, big, mid, small, colors)) in [-20.0, -13.6, 13.6, 20.0].into_iter().zip(ads) {
        let mut it = Shape::new();
        it.cube(v(0.0, 0.0, 0.04), v(2.7, 3.4, 0.10), BRASS);
        signs::bill(&mut it, v(0.0, 0.0, 0.11), (2.4, 3.1), &signs::Ad { icon, face, big, mid, small, colors });
        m.add(&it, stand(x, 2.75, FRONT + 0.85, PI));
    }
    let mut words = Shape::new();
    signs::board(&mut words, v(0.0, 0.0, 0.0), (5.6, 0.72), Corner::Cut(0.16), (0.12, 0.07), BRASS, NIGHT);
    write(&mut words, Face::Road, "YOUR CAR IS STILL OUTSIDE. PROBABLY", v(0.0, 0.0, 0.04), 0.27, 5.1, CREAM);
    m.add(&words, stand(0.0, 4.72, FRONT + 1.0, PI));
}

/// The clock that every casino leaves out, and what they wrote instead.
fn no_clock(m: &mut Shape) {
    let mut words = Shape::new();
    signs::board(&mut words, v(0.0, 0.0, 0.2), (6.4, 1.0), Corner::Round(0.3), (0.12, 0.08), BRASS, NIGHT);
    neon(&mut words, Face::Deco, "THERE IS NO CLOCK IN HERE", v(0.0, 0.0, 0.24), 0.42, 5.8, LIGHT);
    m.add(&words, stand(0.0, 5.45, FRONT + 0.85, PI));
}
