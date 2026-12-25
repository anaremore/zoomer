//! The two tables, what lies on them and what hangs over them.

use sim::casino::{HIGH, PITS, POKER, STOOLS, TABLE, rails};

use super::{kit::*, *};

pub const FELT: Rgb = 0x1F7A50;
const FELT_EDGE: Rgb = 0x155C3E;
const POKER_FELT: Rgb = 0x1D6A6A;
const POKER_EDGE: Rgb = 0x144C50;

/// Half an oval around the dealer, or a whole one: the outline of a table, from the right to the left as seen from the seats.
fn outline(w: f32, straight: f32, deep: f32, whole: bool) -> Vec<Vec3> {
    let (from, to) = if whole { (0.0, TAU) } else { (0.0, PI) };
    let count = if whole { 40 } else { 28 };
    (0..=count).map(|i| {
        let a = mix(from, to, i as f32 / count as f32);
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

/// A padded edge along an outline that is this far out at `out`: from its outer side over the top to the cloth.
fn cushion(m: &mut Shape, around: impl Fn(f32) -> Vec<Vec3>, profile: &[(f32, f32)], color: Rgb) {
    let rows: Vec<Vec<Vec3>> = profile.iter().map(|&(out, y)| around(out).into_iter().rev().map(|p| p.with_y(y)).collect()).collect();
    // With a dark seam along the cloth.
    m.skin(&rows, |i, _| Some(if i + 2 == profile.len() { WOOD } else { color }));
}

/// A line on the cloth between two outlines, the outer one first.
fn trace(m: &mut Shape, outer: &[Vec3], inner: &[Vec3], y: f32, color: Rgb) {
    for (o, i) in outer.windows(2).zip(inner.windows(2)) {
        m.quad(i[0].with_y(y), i[1].with_y(y), o[1].with_y(y), o[0].with_y(y), color);
    }
}

/// What is printed on cloth: drawn as on a sign, then laid down, turned, and pressed flat.
fn lay(m: &mut Shape, at: Vec3, turn: f32, draw: impl FnOnce(&mut Shape)) {
    let mut it = Shape::new();
    draw(&mut it);
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, 1.0, 0.08)));
}

/// Words that bend down in their middle, as the edge in front of whoever reads them does.
fn bent(m: &mut Shape, text: &str, at: Vec3, (size, most): (f32, f32), radius: f32, color: Rgb) {
    let mut words = Shape::new();
    write(&mut words, Face::Deco, text, Vec3::ZERO, size, most, color);
    let words = words.moved(|p| {
        let (r, a) = (radius - p.y, p.x / radius);
        v(a.sin() * r, radius - a.cos() * r, p.z)
    });
    lay(m, at, 0.0, |it| _ = it.add(&words, Transform::IDENTITY));
}

/// So many rolls of chips in a tray, for whoever counts them on the other side.
fn tray(m: &mut Shape, at: Vec3, rolls: i32) {
    let w = rolls as f32 * 0.09 + 0.05;
    m.cube(at + v(0.0, 0.02, 0.0), v(w, 0.05, 0.17), NIGHT);
    m.cube(at + v(0.0, 0.03, 0.09), v(w + 0.03, 0.05, 0.015), BRASS);
    for i in 0..rolls {
        let c = at + v((i as f32 - (rolls - 1) as f32 / 2.0) * 0.09, 0.055, 0.0);
        let color = [CLAY, 0x35809A, GOLD, 0x5E8A5C, 0x8E44AD][i as usize % 5];
        m.rod(c - Vec3::Z * 0.065, c + Vec3::Z * 0.065, 0.037, 9, color);
        for z in [-0.03, 0.02] {
            m.rod(c + Vec3::Z * z, c + Vec3::Z * (z + 0.03), 0.0385, 9, CREAM);
        }
        signs::disk(m, c + Vec3::Z * 0.0655, 0.037, color);
        signs::disk(m, c + Vec3::Z * 0.067, 0.022, CREAM);
    }
}

/// What cards come from is called a shoe. This one has seen eighteen holes, and is open at the toe. It points along +z.
fn shoe(m: &mut Shape, at: Transform) {
    let mut it = Shape::new();
    let rings = [(0.215f32, 0.030f32, 0.045f32, 0.05f32), (0.19, 0.062, 0.050, 0.09), (0.11, 0.080, 0.045, 0.125), (0.02, 0.074, 0.02, 0.15), (-0.04, 0.066, 0.02, 0.195), (-0.17, 0.066, 0.02, 0.205), (-0.205, 0.045, 0.02, 0.19)];
    let rows: Vec<Vec<Vec3>> = rings.into_iter().map(|(z, w, low, high)| {
        (0..=10).map(|k| {
            let a = PI * (1.0 - k as f32 / 10.0);
            v(a.cos() * w, low + a.sin().max(0.0).powf(0.7) * (high - low), z)
        }).collect()
    }).collect();
    let brown = 0x8A4A2C;
    it.skin(&rows, |i, _| Some(match i { 0 | 1 | 5 => brown, 3 => 0x2E7D78, _ => 0xFBF4E4 }));
    // The sole hangs down in front, and in between it is dark.
    it.block((0.0, 0.022), (0.078, -0.21, 0.20), (0.078, -0.21, 0.20), 0x3A2A2A);
    it.cube(v(0.0, 0.034, 0.10), v(0.118, 0.022, 0.19), 0x1A1420);
    it.sphere(v(0.0, 0.196, -0.115), v(0.048, 0.016, 0.07), (4, 10), |_, _| 0x1A1420);
    for (z, y) in [(0.055, 0.150), (0.015, 0.166), (-0.02, 0.188)] {
        it.rod(v(-0.045, y - 0.012, z), v(0.045, y, z), 0.007, 4, GOLD);
    }
    it.cube(v(0.0, 0.044, 0.215), v(0.10, 0.006, 0.09), 0xFBF4E4);
    m.add(&it, at);
}

pub fn tables(m: &mut Shape) {
    blackjack(m);
    poker(m);
}

/// Cards against the house. The dealer stands at the straight side.
fn blackjack(m: &mut Shape) {
    let mut it = Shape::new();
    let w = TABLE.half_width;
    let round = |out: f32| outline(w + out, -0.62, 1.55 + out, false);
    slab(&mut it, &round(0.10), (0.78, 0.88), (WOOD, WOOD));
    slab(&mut it, &round(-0.12), (0.88, HEIGHT + 0.026), (FELT_EDGE, FELT));
    cushion(&mut it, round, &[(0.10, 0.86), (0.115, 0.92), (0.085, 0.970), (0.02, 0.986), (-0.07, 0.980), (-0.125, 0.952)], LEATHER);
    trace(&mut it, &round(0.125), &round(0.09), 0.895, BRASS);
    // The ends of the padding, on the side of the dealer.
    for side in [-1.0f32, 1.0] {
        it.cube(v(side * (w - 0.005), 0.925, -0.625), v(0.25, 0.13, 0.03), BRASS);
    }
    slab(&mut it, &round(-0.55), (0.0, 0.78), (WALNUT, WALNUT));
    // Ribs around the foot, so that it is no barrel.
    for p in round(-0.545).into_iter().skip(1).step_by(3) {
        it.cube(v(p.x, 0.42, p.z), v(0.07, 0.72, 0.05), 0x8F5238);
    }
    for pair in round(-0.28).windows(2) {
        it.rod(pair[0].with_y(0.2), pair[1].with_y(0.2), 0.035, 5, BRASS);
    }
    let on = HEIGHT + 0.0275;
    trace(&mut it, &round(-0.19), &round(-0.205), on, GOLD);
    let field: Vec<Vec3> = round(-0.205).into_iter().map(|p| p.with_y(on - 0.0007)).collect();
    for pair in field.windows(2) {
        it.tri(v(0.0, on - 0.0007, -0.62), pair[1], pair[0], FELT);
    }
    // What the cloth says stands where no card, no bet and none of the numbers of the game ever comes: along the edge, and
    // in the gap in the middle.
    bent(&mut it, "BLACKJACK PAYS 3 TO 2", v(0.0, on + 0.001, 0.625), (0.108, 1.5), 1.7, GOLD);
    lay(&mut it, v(0.0, on + 0.001, 0.40), 0.0, |m| {
        write(m, Face::Deco, "THE HOUSE", v(0.0, 0.045, 0.0), 0.062, 0.56, CREAM);
        write(m, Face::Deco, "STANDS ON 17", v(0.0, -0.045, 0.0), 0.062, 0.56, CREAM);
    });
    lay(&mut it, v(0.0, on + 0.001, 0.19), 0.0, |m| {
        signs::disk(m, Vec3::ZERO, 0.115, 0x155C3E);
        signs::rim(m, Vec3::Z * 0.01, (0.23, 0.23), Corner::Round(0.115), 0.0, 0.008, 0x3E9A6C);
        signs::icon(m, Icon::Flag, Vec3::Z * 0.02, 0.155, (0x58B484, 0xD9A548));
    });
    // Where hands rest: two seams, and for each seat something to put a glass in.
    for (out, y) in [(0.050, 0.980), (-0.075, 0.9785)] {
        for pair in round(out).windows(2) {
            it.rod(pair[0].with_y(y), pair[1].with_y(y), 0.0055, 4, 0x7A3324);
        }
    }
    for (i, a) in [18.0f32, 57.0, 101.0, 140.0].into_iter().enumerate() {
        let (sin, cos) = a.to_radians().sin_cos();
        cup_holder(&mut it, v(cos * (w - 0.02), 0.983, -0.62 + sin * (1.55 - 0.02)), [Some(0xE8A04A), None, None, Some(0xBFE8E0)][i]);
    }
    for (x, s) in STOOLS {
        let place = bet_place(x, s) - v(TABLE.x, 0.0, -TABLE.s);
        let (way, turn) = table::facing_table((x, s), v(TABLE.x, 0.0, -TABLE.s - 0.35));
        lay(&mut it, place.with_y(on + 0.001), turn, |m| {
            signs::disk(m, Vec3::ZERO, 0.118, 0x155C3E);
            signs::rim(m, Vec3::Z * 0.01, (0.236, 0.236), Corner::Round(0.118), 0.0, 0.014, CREAM);
            signs::rim(m, Vec3::Z * 0.01, (0.236, 0.236), Corner::Round(0.118), 0.024, 0.006, GOLD);
        });
        lay(&mut it, (place + way * 0.25).with_y(on + 0.001), turn, |m| signs::rim(m, Vec3::ZERO, (0.27, 0.25), Corner::Round(0.03), 0.0, 0.008, 0x3E9A6C));
    }
    for k in 0..2 {
        lay(&mut it, v(-0.12 + k as f32 * 0.165, on + 0.001, -0.27), 0.0, |m| signs::rim(m, Vec3::ZERO, (0.158, 0.226), Corner::Round(0.02), 0.0, 0.008, 0x3E9A6C));
    }
    tray(&mut it, v(0.0, on, -0.50), 9);
    shoe(&mut it, Transform::from_xyz(1.02, on, -0.42).with_rotation(Quat::from_rotation_y(-0.12)).with_scale(Vec3::splat(1.15)));
    m.add(&it, stand(TABLE.x, 0.0, TABLE.s, 0.0));
    for (x, s) in STOOLS {
        stool(m, v(x, 0.0, -s), 0.70);
    }
}

/// The other one. What is printed on it leaves room for the cards in the middle and what everybody has in front of them.
fn poker(m: &mut Shape) {
    let mut it = Shape::new();
    let round = |out: f32| outline(POKER.half_width + out, 0.0, POKER.half_length + out, true);
    let oval = |w: f32, l: f32| outline(w, 0.0, l, true);
    slab(&mut it, &round(0.05), (0.74, 0.84), (WOOD, WOOD));
    slab(&mut it, &round(-0.08), (0.84, 0.938), (POKER_EDGE, POKER_EDGE));
    cushion(&mut it, round, &[(0.05, 0.82), (0.075, 0.875), (0.05, 0.935), (0.0, 0.958), (-0.05, 0.955), (-0.085, 0.934)], LEATHER);
    trace(&mut it, &round(0.085), &round(0.05), 0.845, BRASS);
    slab(&mut it, &round(-0.75), (0.0, 0.74), (WALNUT, WALNUT));
    for p in round(-0.745).into_iter().skip(1).step_by(3) {
        it.cube(v(p.x, 0.42, p.z), v(0.07, 0.66, 0.05), 0x8F5238);
    }
    let on = 0.9392;
    let fill = |it: &mut Shape, around: Vec<Vec3>, y: f32, color: Rgb| {
        for pair in around.windows(2) {
            it.tri(v(0.0, y, 0.0), pair[1].with_y(y), pair[0].with_y(y), color);
        }
    };
    fill(&mut it, oval(1.55, 0.845), on, POKER_FELT);
    trace(&mut it, &oval(1.57, 0.865), &oval(1.55, 0.845), on + 0.0004, CREAM);
    fill(&mut it, oval(1.02, 0.44), on + 0.0006, POKER_EDGE);
    trace(&mut it, &oval(1.03, 0.45), &oval(1.015, 0.435), on + 0.001, GOLD);
    for k in -2..=2 {
        lay(&mut it, v(k as f32 * 0.175, on + 0.0012, 0.0), 0.0, |m| signs::rim(m, Vec3::ZERO, (0.162, 0.224), Corner::Round(0.02), 0.0, 0.008, 0x3C9490));
    }
    lay(&mut it, v(0.0, on + 0.0012, -0.25), 0.0, |m| _ = write(m, Face::Script, "Scratch Room", Vec3::ZERO, 0.24, 1.1, 0xE8B84B));
    // At both ends, where nobody has anything.
    for side in [-1.0f32, 1.0] {
        lay(&mut it, v(side * 1.27, on + 0.0012, 0.0), -side * FRAC_PI_2, |m| {
            signs::sheet(m, Vec3::ZERO, (0.36, 0.36), Corner::Cut(0.17), POKER_EDGE);
            signs::rim(m, Vec3::Z * 0.01, (0.36, 0.36), Corner::Cut(0.17), 0.0, 0.010, 0x3C9490);
            signs::icon(m, Icon::Flag, Vec3::Z * 0.02, 0.24, (0xE8B84B, 0x3C9490));
        });
    }
    tray(&mut it, v(0.0, on, -0.70), 5);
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
    let on = HEIGHT + 0.028;
    let mut it = Shape::new();
    // Where cards end up: in the sand, with a flag so that they are found again.
    let c = v(-1.02, on, -0.38);
    it.cube(c + Vec3::Y * 0.012, v(0.26, 0.024, 0.33), BRASS);
    it.cube(c + Vec3::Y * 0.020, v(0.22, 0.024, 0.29), 0xE0B983);
    for (i, turn) in [0.10f32, -0.16, 0.05].into_iter().enumerate() {
        let mut card = Shape::new();
        card.cube(Vec3::ZERO, v(0.15, 0.010, 0.21), 0xFFF8E8);
        card.cube(Vec3::Y * 0.004, v(0.13, 0.006, 0.19), PALM);
        it.add(&card, Transform::from_translation(c + v(0.0, 0.040 + i as f32 * 0.011, 0.02)).with_rotation(Quat::from_rotation_y(turn)));
    }
    let pole = c + v(-0.09, 0.0, -0.13);
    it.rod(pole, pole + Vec3::Y * 0.30, 0.006, 5, CREAM);
    let (a, b, d) = (pole + v(0.004, 0.30, 0.0), pole + v(0.004, 0.20, 0.0), pole + v(0.13, 0.25, 0.0));
    it.tri(b, d, a, CLAY).tri(a, d, b, CLAY);
    // What one may lose at once.
    it.add(&{
        let mut card = Shape::new();
        card.cube(v(0.0, 0.11, 0.0), v(0.36, 0.23, 0.02), BRASS);
        card.cube(v(0.0, 0.11, 0.008), v(0.325, 0.195, 0.02), NIGHT);
        write(&mut card, Face::Road, "MIN 50", v(0.0, 0.155, 0.022), 0.075, 0.28, GOLD);
        write(&mut card, Face::Road, "MAX 500", v(0.0, 0.065, 0.022), 0.075, 0.28, CREAM);
        card
    }, Transform::from_xyz(1.40, on - 0.01, -0.34).with_rotation(Quat::from_rotation_y(-0.42) * Quat::from_rotation_x(-0.18)));
    // Tips, in the only currency that caddies trust.
    let c = v(-1.42, on, -0.47);
    it.cube(c + Vec3::Y * 0.055, v(0.20, 0.11, 0.13), BRASS);
    it.cube(c + v(0.0, 0.055, 0.006), v(0.18, 0.085, 0.13), NIGHT);
    write(&mut it, Face::Road, "FOR NEW BALLS", c + v(0.0, 0.055, 0.073), 0.042, 0.165, GOLD);
    for (x, z, y) in [(-0.05, 0.0, 0.112), (0.045, 0.02, 0.112), (0.0, -0.02, 0.150)] {
        it.sphere(c + v(x, y, z), Vec3::splat(0.032), (5, 8), |_, _| 0xFBF4E4);
    }
    m.add(&it, stand(TABLE.x, 0.0, TABLE.s, 0.0));
    for (x, z) in [(-0.42f32, 1.0f32), (0.42, 1.0), (-1.62, -0.55), (1.62, 0.55)] {
        // Holders in the edge, some with a glass that has been there since Tuesday.
        let z = z.signum() * POKER.half_length * (1.0 - (x / POKER.half_width).powi(2)).sqrt();
        let at = v(POKER.x + x, 0.958, z - POKER.s);
        cup_holder(m, at, [None, Some(0xBFE8E0), Some(0xE8A04A)][usize::from(x > 0.0) + usize::from(x > 1.0)]);
    }
}

/// A ring of brass in a padded edge, and whether somebody has left a glass in it.
fn cup_holder(m: &mut Shape, at: Vec3, glass: Option<Rgb>) {
    let ring = |r: f32, k: i32| at + v((k as f32 / 12.0 * TAU).cos() * r, 0.006, (k as f32 / 12.0 * TAU).sin() * r);
    for k in 0..12 {
        m.quad(ring(0.045, k + 1), ring(0.064, k + 1), ring(0.064, k), ring(0.045, k), BRASS);
        m.tri(at + Vec3::Y * 0.005, ring(0.045, k + 1), ring(0.045, k), 0x3A1F16);
    }
    if let Some(color) = glass {
        m.lathe(at, &[(0.034, 0.0), (0.04, 0.10), (0.0, 0.095)], 9, |_| color);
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
