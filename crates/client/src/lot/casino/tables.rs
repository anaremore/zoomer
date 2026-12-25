//! The two tables, what lies on them and what hangs over them.

use sim::casino::{DEALER, HIGH, PITS, POKER, STOOLS, TABLE, rails};

use super::{kit::*, *};


pub const FELT: Rgb = 0x1F7A50;
const POKER_FELT: Rgb = 0x1D6A6A;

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

pub fn tables(m: &mut Shape) {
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
    // The other one, for poker.
    let mut it = Shape::new();
    let round = |out: f32| outline(POKER.half_width + out, 0.0, POKER.half_length + out, true);
    slab(&mut it, &round(0.06), (0.74, 0.86), (WOOD, WOOD));
    slab(&mut it, &round(0.02), (0.86, 0.93), (LEATHER, LEATHER));
    slab(&mut it, &round(-0.2), (0.86, 0.938), (POKER_FELT, POKER_FELT));
    slab(&mut it, &round(-0.75), (0.0, 0.74), (0x5F3324, 0x5F3324));
    let mut words = Shape::new();
    write(&mut words, Face::Script, "Scratch Room", Vec3::ZERO, 0.5, 2.2, 0x3C9490);
    it.add(&words, Transform::from_xyz(0.0, 0.943, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
    m.add(&it, stand(POKER.x, 0.0, POKER.s, 0.0));
    for (x, s) in sim::casino::POKER_STOOLS {
        stool(m, v(x, 0.0, -s), 0.66);
    }
    let mut sign = Shape::new();
    signs::board(&mut sign, v(0.0, 0.0, 0.0), (5.6, 1.5), Corner::Cut(0.25), (0.2, 0.1), BRASS, NIGHT);
    neon(&mut sign, Face::Deco, "THE SCRATCH ROOM", v(0.0, 0.24, 0.04), 0.7, 5.0, AQUA);
    write(&mut sign, Face::Road, "NO LIMIT   BLINDS 25 AND 50", v(0.0, -0.45, 0.04), 0.28, 5.0, CREAM);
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

/// Whoever deals stands here and looks at the players.
pub fn dealer() -> Transform {
    stand(DEALER.0, 0.0, DEALER.1, PI)
}

/// What hangs over the cards, low enough to be seen by whoever sits there.
pub fn over_the_tables(m: &mut Shape) {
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

/// Where two railings meet nobody walks: there stand the drinks, and the clubs of whoever forgot why they came.
pub fn corners(m: &mut Shape) {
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

pub fn on_the_tables(m: &mut Shape) {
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

/// Around both of the tables: a carpet of their own, and railings with something green on their corners.
pub fn railings(m: &mut Shape) {
    for p in PITS {
        rug(m, (p.x, -p.s), (p.half_width + 0.35, p.half_length + 0.35), [0xAC3B2E, 0xD99B2B, 0x23705A]);
        // Quieter than around it, as one should look at the cards.
        let (a, b) = ((p.half_width / 0.9) as i32, (p.half_length / 0.9) as i32);
        for i in -a..=a {
            for k in -b..=b {
                let (c, r) = (v(p.x + i as f32 * 0.88, 0.046, k as f32 * 0.88 - p.s), if (i + k) % 2 == 0 { 0.30 } else { 0.09 });
                m.quad(c + v(0.0, 0.0, r), c + v(r, 0.0, 0.0), c + v(0.0, 0.0, -r), c + v(-r, 0.0, 0.0), if r > 0.1 { 0x2F8468 } else { 0xD99B2B });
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
}
