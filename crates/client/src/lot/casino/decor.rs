//! What makes a room out of the hall, and a place out of the lot: railings and carpets around the tables, what hangs
//! over them, the walls, and the beds, lamps and roofs outside. Everything solid is in `sim::casino`.

use sim::casino::{ARCH, BEDS, BENCHES, COFFEE, ENDS, HIGH, OPEN, PIERS, PITS, POKER, POLES, PORTS, SCREEN, STAGE, TABLE, rails};

use super::*;
use crate::signs::disk;

const WOOD: Rgb = 0x7C4530;
const WALNUT: Rgb = 0x5F3324;
const LEATHER: Rgb = 0xB4563C;
const LEAF: [Rgb; 3] = [0x4E8A5C, 0x3F7A54, 0x68A070];

/// A floor in pieces small enough for the light to change along it.
fn patch(m: &mut Shape, x: (f32, f32), z: (f32, f32), y: f32, color: Rgb) {
    let (a, b) = (((x.1 - x.0) / 1.5).ceil() as i32, ((z.1 - z.0) / 1.5).ceil() as i32);
    for i in 0..a {
        for k in 0..b {
            let at = |i: i32, k: i32| (mix(x.0, x.1, i as f32 / a as f32), mix(z.0, z.1, k as f32 / b as f32));
            let ((x0, z0), (x1, z1)) = (at(i, k), at(i + 1, k + 1));
            m.floor((x0, x1), (z0, z1), y, color);
        }
    }
}

/// A carpet with two borders, half as wide and as long around its middle.
fn rug(m: &mut Shape, (x, z): (f32, f32), (w, l): (f32, f32), colors: [Rgb; 3]) {
    for (i, (color, less)) in colors.into_iter().zip([0.0, 0.22, 0.42]).enumerate() {
        patch(m, (x - w + less, x + w - less), (z - l + less, z + l - less), 0.024 + i as f32 * 0.007, color);
    }
}

/// Leaves like swords, on something.
fn agave(m: &mut Shape, foot: Vec3, size: f32, seed: i32) {
    for k in 0..9 {
        let a = k as f32 * 2.4 + seed as f32;
        let lean = 0.35 + (k % 3) as f32 * 0.28;
        let tip = foot + v(a.cos() * lean, 1.05 - lean * 0.6, a.sin() * lean) * size;
        let side = v(-a.sin(), 0.0, a.cos()) * 0.09 * size;
        let middle = foot.lerp(tip, 0.45) + Vec3::Y * 0.07 * size;
        let color = LEAF[k % 3];
        m.tri(foot, middle + side, middle - side, color).tri(middle - side, middle + side, tip, color);
        m.tri(foot, middle - side, middle + side, color).tri(middle + side, middle - side, tip, color);
    }
}

// --------------------------------------------------------------------- The room

pub fn room(m: &mut Shape) {
    for p in PITS {
        rug(m, (p.x, -p.s), (p.half_width + 0.35, p.half_length + 0.35), [0x9C4B35, 0xC98E32, 0x174A45]);
        // Quieter than around it, as one should look at the cards.
        let (a, b) = ((p.half_width / 0.9) as i32, (p.half_length / 0.9) as i32);
        for i in -a..=a {
            for k in -b..=b {
                let (c, r) = (v(p.x + i as f32 * 0.88, 0.046, k as f32 * 0.88 - p.s), if (i + k) % 2 == 0 { 0.30 } else { 0.09 });
                m.quad(c + v(0.0, 0.0, r), c + v(r, 0.0, 0.0), c + v(0.0, 0.0, -r), c + v(-r, 0.0, 0.0), if r > 0.1 { 0x1D5750 } else { 0xB58236 });
            }
        }
    }
    for (i, it) in rails().enumerate() {
        let c = v(it.x, 0.0, -it.s);
        let (w, d) = (it.half_width * 2.0, it.half_length * 2.0);
        let along = if w > d { v(w / 2.0, 0.0, 0.0) } else { v(0.0, 0.0, d / 2.0) };
        m.cube(c + Vec3::Y * 0.36, v(w, 0.72, d), WOOD);
        m.cube(c + Vec3::Y * 0.06, v(w + 0.05, 0.12, d + 0.05), WALNUT);
        m.rod(c - along + Vec3::Y * 0.92, c + along + Vec3::Y * 0.92, 0.04, 7, BRASS);
        for k in [-0.8f32, 0.0, 0.8] {
            m.rod(c + along * k + Vec3::Y * 0.72, c + along * k + Vec3::Y * 0.92, 0.022, 5, BRASS);
        }
        // The pier where both of a corner meet, with something green on it.
        if i % 2 == 0 {
            let pit = PITS[i / 8];
            let foot = v(pit.x + (it.x - pit.x).signum() * pit.half_width, 0.0, c.z);
            m.cube(foot + Vec3::Y * 0.45, v(0.46, 0.9, 0.46), WALNUT);
            m.cube(foot + Vec3::Y * 0.95, v(0.56, 0.1, 0.56), 0xF0DFC4);
            m.lathe(foot + Vec3::Y * 1.0, &[(0.14, 0.0), (0.2, 0.2), (0.0, 0.2)], 10, |_| BRASS);
            agave(m, foot + Vec3::Y * 1.18, 0.62, i as i32);
        }
    }
    over_the_tables(m);
    walls(m);
    lounge(m);
    bunker(m);
    way_out(m);
}

/// What hangs over the cards, low enough to be seen by whoever sits there.
fn over_the_tables(m: &mut Shape) {
    let c = v(TABLE.x, 5.7, -TABLE.s);
    m.rod(c, v(c.x, sim::casino::ATRIUM.3, c.z), 0.06, 6, BRASS);
    m.sphere(c, Vec3::splat(0.36), (8, 14), |_, _| BRASS);
    for i in 0..18 {
        let a = i as f32 * 2.4;
        let up = ((i as f32 + 0.5) / 9.0 - 1.0) * 0.72;
        let flat = (1.0 - up * up).sqrt();
        let tip = c + v(a.cos() * flat, up, a.sin() * flat) * (1.7 + (i % 3) as f32 * 0.42);
        m.rod(c, tip, 0.024, 5, BRASS);
        m.glowing().sphere(tip, Vec3::splat(0.16), (6, 9), |_, _| LIGHT).lit();
    }
    // A ring of light around the felt.
    let ring = |i: i32, r: f32| c + v((i as f32 / 24.0 * TAU).cos() * r, -1.35, (i as f32 / 24.0 * TAU).sin() * r);
    for i in 0..24 {
        m.rod(ring(i, 2.35), ring(i + 1, 2.35), 0.07, 6, BRASS);
        if i % 2 == 0 {
            m.glowing().sphere(ring(i, 2.35) - Vec3::Y * 0.12, Vec3::splat(0.075), (5, 8), |_, _| LIGHT).lit();
        }
        if i % 6 == 0 {
            m.rod(ring(i, 2.35), c - Vec3::Y * 0.2, 0.014, 4, BRASS);
        }
    }
    // Over the poker a long shade, as over any table where people stay too long.
    let c = v(POKER.x, 3.75, -POKER.s);
    m.block_at(c.x, (c.y, c.y + 0.26), (2.0, c.z - 1.15, c.z + 1.15), (1.75, c.z - 0.9, c.z + 0.9), WOOD);
    m.cube(c - Vec3::Y * 0.02, v(4.1, 0.07, 2.4), BRASS);
    m.glowing().cube(c - Vec3::Y * 0.06, v(3.6, 0.04, 1.9), 0xFFE9B8).lit();
    for (x, z) in [(-1.5, -0.7), (1.5, -0.7), (-1.5, 0.7), (1.5, 0.7)] {
        m.rod(c + v(x, 0.24, z), v(c.x + x, HIGH, c.z + z), 0.022, 5, BRASS);
    }
}

/// Pillars that stand out of the walls, slats, and the sun that nobody in here has seen today.
fn walls(m: &mut Shape) {
    let pillar = || {
        let mut it = Shape::new();
        it.cube(v(0.0, 0.62, 0.12), v(0.62, 1.24, 0.30), WOOD);
        it.cube(v(0.0, 3.55, 0.10), v(0.50, 4.62, 0.24), PALM);
        for x in [-0.12, 0.12] {
            it.cube(v(x, 3.55, 0.225), v(0.09, 4.3, 0.03), 0x3C9490);
        }
        for (y, w) in [(1.28, 0.66), (5.92, 0.62), (6.12, 0.76), (6.34, 0.92)] {
            it.cube(v(0.0, y, 0.12), v(w, 0.16, 0.30 + (w - 0.6) * 0.5), BRASS);
        }
        it
    };
    let one = pillar();
    for s in [-106.4, -97.2, -94.5, -84.9, -75.4] {
        m.add(&one, stand(-ROOM + 0.03, 0.0, s, FRAC_PI_2));
    }
    for s in [-106.4, -96.0, -86.0, -76.0] {
        m.add(&one, stand(ROOM - 0.03, 0.0, s, -FRAC_PI_2));
    }
    for x in [-23.2, -5.3, 1.5, 12.6, 23.2] {
        m.add(&one, stand(x, 0.0, BACK - 0.03, 0.0));
    }
    // Slats, over the cage and beside it.
    let mut slats = |x: (f32, f32), y: (f32, f32)| {
        let z = -BACK + 0.04;
        m.cube(v((x.0 + x.1) / 2.0, (y.0 + y.1) / 2.0, z), v(x.1 - x.0, y.1 - y.0, 0.05), 0x6B3B28);
        let count = ((x.1 - x.0) / 0.44) as i32;
        for i in 0..count {
            let at = mix(x.0, x.1, (i as f32 + 0.5) / count as f32);
            m.cube(v(at, (y.0 + y.1) / 2.0, z + 0.10), v(0.20, y.1 - y.0, 0.16), if i % 2 == 0 { 0xA8653F } else { 0xBC7648 });
        }
        for y in [y.0, y.1] {
            m.cube(v((x.0 + x.1) / 2.0, y, z + 0.12), v(x.1 - x.0 + 0.1, 0.12, 0.24), BRASS);
        }
    };
    slats((2.2, 11.9), (4.1, 6.2));
    slats((13.4, 22.4), (1.4, 6.2));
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
    sun(m, v(17.9, 3.9, -BACK + 0.26), 2.2);
    sun(m, v(4.0, 5.3, -BACK + 0.26), 0.8);
    sun(m, v(10.0, 5.3, -BACK + 0.26), 0.8);
}

/// What the two sofas were waiting for.
fn lounge(m: &mut Shape) {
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
        super::screen(&mut it, v(-SCREEN.half_width, 0.3, 0.06), (SCREEN.half_width * 2.0, 2.0), CLAY);
        m.add(&it, stand(SCREEN.x, 0.0, SCREEN.s, turn));
    }
    m.cube(v(SCREEN.x, 0.13, -SCREEN.s), v(SCREEN.half_width * 2.0 + 0.3, 0.26, 0.42), WALNUT);
    m.cube(v(SCREEN.x, 2.42, -SCREEN.s), v(SCREEN.half_width * 2.0 + 0.3, 0.1, 0.42), BRASS);
}

/// The aisle of the machines: sand on the floor, a tower at the far end of the island, and ribs overhead.
fn bunker(m: &mut Shape) {
    patch(m, (18.4, 21.6), (78.4, 103.6), 0.024, 0x2E7D78);
    patch(m, (18.6, 21.4), (78.6, 103.4), 0.031, 0xD9B06C);
    // Raked.
    for i in 0..24 {
        let z = 79.2 + i as f32;
        for k in 0..6 {
            let x = |k: i32| 18.8 + k as f32 * 0.4;
            let wave = |k: i32| (x(k) * 2.1 + i as f32).sin() * 0.14;
            m.quad(v(x(k), 0.037, z + 0.07 + wave(k)), v(x(k + 1), 0.037, z + 0.07 + wave(k + 1)), v(x(k + 1), 0.037, z + wave(k + 1)), v(x(k), 0.037, z + wave(k)), 0xC79A55);
        }
    }
    // Around Top Dollah, whose front is where the one of a tower would be.
    let it = ENDS[0];
    let mut t = Shape::new();
    t.cube(v(0.0, 1.35, -0.33), v(1.9, 2.7, 0.34), 0xFBF0DC);
    for side in [-1.0, 1.0] {
        t.cube(v(side * 0.74, 1.35, 0.12), v(0.42, 2.7, 0.56), 0xFBF0DC);
    }
    m.add(&t, stand(it.x, 0.0, it.s, 0.0));
    let it = ENDS[1];
    let mut t = Shape::new();
    let (w, d) = (it.half_width * 2.0, it.half_length * 2.0);
    t.block((0.0, 0.18), (w / 2.0 + 0.04, -d / 2.0 - 0.04, d / 2.0 + 0.04), (w / 2.0 + 0.04, -d / 2.0 - 0.04, d / 2.0 + 0.04), WALNUT);
    t.block((0.18, 2.55), (w / 2.0, -d / 2.0, d / 2.0), (w / 2.0, -d / 2.0, d / 2.0 - 0.12), CLAY);
    t.block((2.55, 2.70), (w / 2.0 + 0.10, -d / 2.0 - 0.1, d / 2.0 + 0.1), (w / 2.0 + 0.10, -d / 2.0 - 0.1, d / 2.0 + 0.1), BRASS);
    for x in [-0.72, 0.72] {
        t.cube(v(x, 1.36, d / 2.0 - 0.03), v(0.09, 2.3, 0.10), BRASS);
    }
    signs::board(&mut t, v(0.0, 1.82, d / 2.0 + 0.10), (1.30, 1.0), Corner::Round(0.12), (0.12, 0.05), BRASS, NIGHT);
    write(&mut t, Face::Slab, "TOP PRIZE", v(0.0, 2.04, d / 2.0 + 0.12), 0.17, 1.1, LIGHT);
    neon(&mut t, Face::Slab, "5,500", v(0.0, 1.70, d / 2.0 + 0.12), 0.36, 1.1, GOLD);
    write(&mut t, Face::Road, "THREE FLAGS OPEN", v(0.0, 0.98, d / 2.0 + 0.02), 0.12, 1.3, CREAM);
    write(&mut t, Face::Road, "THE BUNKER", v(0.0, 0.80, d / 2.0 + 0.02), 0.16, 1.3, GOLD);
    m.add(&t, stand(it.x, 0.0, it.s, PI));
    agave(m, v(it.x, 2.68, -it.s), 0.7, it.s as i32);
    for z in [84.5f32, 91.0, 97.5] {
        m.cube(v(20.6, 4.75, z), v(6.6, 0.30, 0.28), PALM);
        m.cube(v(20.6, 4.58, z), v(6.6, 0.07, 0.34), BRASS);
        m.glowing();
        for k in 0..9 {
            m.sphere(v(17.9 + k as f32 * 0.66, 4.50, z), Vec3::splat(0.07), (5, 8), |_, _| [LIGHT, GOLD][k % 2]);
        }
        m.lit();
        for x in [17.5, 23.0] {
            m.rod(v(x, 4.9, z), v(x, HIGH, z), 0.03, 5, BRASS);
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
            agave(&mut b, v(-1.2 + k as f32 * 0.6, 0.84, -0.46), 0.72, k + it.x as i32);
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

// ---------------------------------------------------------------------- The lot

pub fn lot(m: &mut Shape) {
    for (n, it) in BEDS.into_iter().enumerate() {
        let (c, w, l) = (v(it.x, 0.0, -it.s), it.half_width, it.half_length);
        m.cube(c + Vec3::Y * 0.12, v(w * 2.0, 0.24, l * 2.0), STONE);
        m.cube(c + Vec3::Y * 0.20, v(w * 2.0 - 0.5, 0.2, l * 2.0 - 0.5), SAND);
        for k in 0..4 {
            let z = c.z - l + 5.0 + k as f32 * 9.6;
            let mut tree = Shape::new();
            palm(&mut tree, 6.5 + rand(k + n as i32 * 9, 81) * 2.6, k + 940 + n as i32 * 11);
            m.add(&tree, Transform::from_xyz(c.x + (rand(k, 82) - 0.5) * 0.8, 0.24, z).with_rotation(Quat::from_rotation_y(k as f32 * 1.7)));
            // Between them stones, agaves and a cactus.
            let at = v(c.x, 0.28, z + 4.6);
            if k < 3 {
                agave(m, at + v(-0.6, 0.0, -1.3), 1.0, k * 3 + 1);
                agave(m, at + v(0.5, 0.0, 1.5), 0.8, k * 5 + 2);
                m.blob(at + v(0.55, 0.12, -0.3), v(0.62, 0.4, 0.5), 0.3, k + 70, 0xC98A6B);
                m.blob(at + v(-0.55, 0.05, 0.5), v(0.4, 0.28, 0.42), 0.3, k + 90, 0xB87257);
                let (green, foot) = (0x5E8A5C, at + v(-0.2, -0.1, 2.6));
                m.rod(foot, foot + Vec3::Y * 1.7, 0.2, 8, green).sphere(foot + Vec3::Y * 1.7, Vec3::splat(0.2), (4, 8), |_, _| green);
                m.rod(foot + Vec3::Y * 0.8, foot + v(0.5, 0.8, 0.0), 0.13, 7, green).rod(foot + v(0.5, 0.8, 0.0), foot + v(0.5, 1.4, 0.0), 0.13, 7, green);
            }
        }
    }
    for it in POLES {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.36, 0.0), (0.36, 0.5), (0.26, 0.6), (0.0, 0.6)], 10, |_| STONE);
        m.rod(foot, foot + Vec3::Y * 5.6, 0.12, 8, PALM);
        for side in [-1.0f32, 1.0] {
            let end = foot + v(side * 1.5, 6.9, 0.0);
            m.rod(foot + Vec3::Y * 5.4, end, 0.07, 6, BRASS);
            m.lathe(end + Vec3::Y * 0.02, &[(0.62, 0.0), (0.2, 0.22), (0.0, 0.26)], 14, |_| CLAY);
            m.glowing().lathe(end, &[(0.0, -0.14), (0.34, -0.06), (0.5, 0.0)], 14, |_| LIGHT).lit();
        }
    }
    arch(m);
    // The one on the other side stands on a stage of its own.
    let show = OPEN[0];
    let c = v(show.1, 0.0, -show.2);
    m.lathe(c, &[(4.7, 0.0), (4.7, 0.016), (4.45, 0.018), (0.0, 0.018)], 36, |i| if i < 2 { BRASS } else { 0xE5D8C2 });
    let mut plate = Shape::new();
    plate.rod(v(0.0, 0.0, 0.0), v(0.0, 0.9, 0.0), 0.05, 6, BRASS);
    signs::board(&mut plate, v(0.0, 1.2, 0.05), (1.7, 0.8), Corner::Round(0.12), (0.08, 0.05), BRASS, NIGHT);
    write(&mut plate, Face::Deco, "THE BOSS PARKS HERE", v(0.0, 1.32, 0.07), 0.17, 1.45, GOLD);
    write(&mut plate, Face::Road, "THE BOSS IS INSIDE", v(0.0, 1.05, 0.07), 0.13, 1.45, CREAM);
    m.add(&plate, stand(show.1 - 3.4, 0.0, show.2 - 3.6, 0.3));
    ports(m);
    // Where one gets out, if one has somebody for that.
    for x in [6.3f32, 11.9] {
        for (i, z) in [112.9f32, 116.4, 119.9].into_iter().enumerate() {
            let foot = v(x, 0.0, z);
            m.lathe(foot, &[(0.2, 0.0), (0.2, 0.04), (0.03, 0.07), (0.03, 0.95), (0.07, 1.0), (0.0, 1.07)], 10, |_| BRASS);
            if i > 0 {
                // The rope hangs through.
                let p = |t: f32| foot + v(0.0, 0.88 - (t * PI).sin() * 0.24, -3.5 * t);
                for k in 0..8 {
                    m.rod(p(k as f32 / 8.0), p((k + 1) as f32 / 8.0), 0.035, 5, 0x9C4B35);
                }
            }
        }
    }
}

/// Behind the stage, so that whoever is on it has something to be photographed in front of.
fn arch(m: &mut Shape) {
    let (x, s) = (STAGE.0, ARCH[0].s);
    let mut it = Shape::new();
    let half = (ARCH[1].x - ARCH[0].x) / 2.0;
    // A boomerang: thin at the feet, thick where it turns.
    let p = |t: f32, out: f32| {
        let a = PI * (1.0 - t);
        let (cx, cy) = (a.cos(), a.sin());
        let shape = |c: f32| c.signum() * c.abs().powf(0.62);
        v(shape(cx) * (half + out), shape(cy) * (4.7 + out * 1.25), 0.0)
    };
    let steps = 26;
    for i in 0..steps {
        let (t, u) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
        let thick = |t: f32| 0.22 + (t * PI).sin() * 0.62;
        let (a, b, c, d) = (p(t, 0.0), p(u, 0.0), p(u, thick(u)), p(t, thick(t)));
        let z = Vec3::Z * 0.32;
        it.quad(b + z, a + z, d + z, c + z, STUCCO).quad(a - z, b - z, c - z, d - z, STUCCO);
        it.quad(d + z, d - z, c - z, c + z, CLAY).quad(a - z, a + z, b + z, b - z, BRASS);
        if i % 2 == 0 {
            it.glowing().sphere((a + d) / 2.0 + z * 1.15, Vec3::splat(0.07), (4, 7), |_, _| LIGHT).lit();
        }
    }
    signs::board(&mut it, v(0.0, 4.35, 0.42), (7.4, 1.25), Corner::Notch(0.28), (0.3, 0.1), BRASS, NIGHT);
    neon(&mut it, Face::Deco, "LOW HANDICAP SHOWCASE", v(0.0, 0.14 + 4.35, 0.46), 0.52, 6.7, GOLD);
    write(&mut it, Face::Road, "ONE AT A TIME. NOBODY IS LOOKING, EVERYBODY IS", v(0.0, -0.34 + 4.35, 0.46), 0.19, 6.5, CREAM);
    m.add(&it, stand(x, 0.0, s, 0.0));
    for i in 0..5 {
        // Lights around the back of it.
        let a = PI * (0.18 + i as f32 * 0.16);
        let foot = v(x + a.cos() * 7.6, 0.0, -STAGE.1 - a.sin() * 7.0);
        m.lathe(foot, &[(0.13, 0.0), (0.13, 0.42), (0.0, 0.42)], 8, |_| BRASS);
        m.glowing().sphere(foot + Vec3::Y * 0.46, Vec3::splat(0.12), (5, 8), |_, _| LIGHT).lit();
    }
}

/// Roofs like folded paper over the best places along both sides.
fn ports(m: &mut Shape) {
    for side in [-1.0f32, 1.0] {
        let posts = || PORTS.into_iter().filter(|p| p.x * side > 0.0);
        for it in posts() {
            let foot = v(it.x, 0.0, -it.s);
            m.rod(foot, foot + Vec3::Y * 4.1, 0.13, 8, PALM);
            m.rod(foot + Vec3::Y * 2.7, v(side * 51.0, 4.1, foot.z), 0.08, 6, PALM);
        }
        let (from, to) = (127.0f32, 147.0f32);
        let folds = 5;
        let deep = (to - from) / folds as f32;
        for i in 0..folds * 2 {
            let z = |i: i32| from + i as f32 * deep / 2.0;
            let y = |i: i32| 4.0 + if i % 2 == 1 { 0.7 } else { 0.0 };
            let (outer, inner) = (side * 55.8, side * 46.6);
            let p = |x: f32, i: i32, up: f32| v(x, y(i) + up, z(i));
            let mut face = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Rgb| {
                let [a, b, c, d] = if side > 0.0 { [a, b, c, d] } else { [d, c, b, a] };
                m.quad(a, b, c, d, color);
            };
            face(p(inner, i + 1, 0.2), p(outer, i + 1, 0.2), p(outer, i, 0.2), p(inner, i, 0.2), [STUCCO, 0xE5D0AE][i as usize % 2]);
            face(p(inner, i, 0.0), p(outer, i, 0.0), p(outer, i + 1, 0.0), p(inner, i + 1, 0.0), [0xE9C48E, 0xDDB47A][i as usize % 2]);
            face(p(inner, i + 1, 0.0), p(inner, i + 1, 0.2), p(inner, i, 0.2), p(inner, i, 0.0), CLAY);
        }
        for z in [from, to] {
            m.cube(v(side * 51.2, 4.1, z), v(9.3, 0.3, 0.16), CLAY);
        }
        let mut sign = Shape::new();
        signs::board(&mut sign, Vec3::ZERO, (6.0, 0.8), Corner::Round(0.2), (0.12, 0.08), BRASS, NIGHT);
        write(&mut sign, Face::Deco, if side < 0.0 { "SHADE FOR WINNERS" } else { "RESERVED FOR HIGH ROLLERS" }, v(0.0, 0.0, 0.03), 0.34, 5.4, GOLD);
        m.add(&sign, stand(side * 46.4, 4.25, -137.0, -side * FRAC_PI_2));
    }
}
