//! The golfer among the sunflowers. It was about to swing in spring, and then a crow sat down on its club.
//! About 8 m high, in its own space, and looks along +z.

use super::*;

const SACK: [Rgb; 2] = [0xD9AE74, 0xC4965E];
const ROPE: Rgb = 0x8E5E3C;
const THREAD: Rgb = 0x3A2C44;
const WOOD: Rgb = 0x7A4E44;
const HAY: [Rgb; 2] = [0xF2CC62, 0xDDAE48];
const FEATHERS: [Rgb; 2] = [0x2E2A48, 0x413A62];

/// Where both hands hold the club, and where that ends.
const HANDS: Vec3 = Vec3::new(-2.05, 5.75, 0.10);
const HEAD: Vec3 = Vec3::new(-3.75, 8.05, -0.25);
/// The middle of the sack, and how far it is turned to those who come along the road.
const FACE: (Vec3, f32) = (Vec3::new(0.05, 6.02, 0.10), -0.18);

/// Cloth around a line: at each point how wide it is to the side and to the front. `color` gets the row and the side.
fn sleeve(m: &mut Shape, line: &[(Vec3, f32, f32)], sides: usize, color: impl Fn(usize, usize) -> Rgb) {
    m.skin(&rings(line, sides), |i, j| Some(color(i, j)));
}

fn rings(line: &[(Vec3, f32, f32)], sides: usize) -> Vec<Vec<Vec3>> {
    let n = line.len();
    (0..n).map(|i| {
        let way = (line[(i + 1).min(n - 1)].0 - line[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
        let turn = Quat::from_rotation_arc(Vec3::Y, way);
        let (at, wide, deep) = line[i];
        (0..=sides).map(|k| {
            let (sin, cos) = ((k % sides) as f32 / sides as f32 * TAU).sin_cos();
            at + turn * v(cos * wide, 0.0, -sin * deep)
        }).collect()
    }).collect()
}

/// Straw that comes out where the clothes end.
fn tuft(m: &mut Shape, at: Vec3, way: Vec3, wide: f32, long: f32, many: i32, seed: i32) {
    let way = way.normalize();
    let side = way.any_orthonormal_vector();
    let up = way.cross(side);
    for i in 0..many {
        let r = |k: i32| scatter(seed * 53 + i, k + 610);
        let (sin, cos) = ((i as f32 + r(0) * 0.7) / many as f32 * TAU).sin_cos();
        let out = side * cos + up * sin;
        let (foot, tip) = (at + out * wide * 0.7, at + out * wide * (1.5 + r(1) * 0.9) + way * long * (0.65 + r(2) * 0.5));
        let across = (tip - foot).cross(out).normalize_or(up) * 0.085;
        // Three sides, so that it is a stalk from wherever one looks.
        let [a, b, c] = [foot - across, foot + across, foot + out * 0.10];
        let color = HAY[(i % 2) as usize];
        for [a, b] in [[a, b], [b, c], [c, a]] {
            m.tri(a, b, tip, color).tri(b, a, tip, color);
        }
    }
}

pub fn scarecrow(m: &mut Shape) {
    frame(m);
    legs(m);
    vest(m);
    arms(m);
    face(m);
    hat(m);
    club(m);
    crow(m);
}

/// What it hangs on: a pole, and a board across that comes out of the empty shoulder.
fn frame(m: &mut Shape) {
    m.rod(v(0.0, -1.0, -0.42), v(0.0, 5.75, -0.42), 0.15, 7, WOOD);
    m.bar(v(-1.25, 4.62, -0.42), v(1.95, 4.86, -0.42), 0.13, 7, WOOD);
    for (y, lean) in [(4.62, 0.10), (4.84, -0.10)] {
        m.bar(v(-0.24, y - lean, -0.24), v(0.24, y + lean, -0.24), 0.055, 5, ROPE);
    }
}

/// Trousers down to the knees, with a patch, and long socks.
fn legs(m: &mut Shape) {
    for (side, foot) in [(-1.0, v(-0.86, 0.35, 0.16)), (1.0, v(0.74, 0.42, 0.0))] {
        let hip = v(side * 0.34, 3.35, 0.0);
        let on = |t: f32| hip.lerp(foot, t);
        sleeve(m, &[(on(0.0), 0.42, 0.42), (on(0.18), 0.50, 0.47), (on(0.38), 0.54, 0.50), (on(0.50), 0.47, 0.45), (on(0.54), 0.27, 0.27)], 10,
            |_, k| if k % 5 == 2 { 0xE9CFA4 } else { CREAM });
        sleeve(m, &[(on(0.53), 0.25, 0.25), (on(0.70), 0.27, 0.27), (on(1.0), 0.17, 0.17)], 8, |i, _| if i == 0 { ORANGE } else { NAVY });
        tuft(m, on(0.98), foot - hip, 0.13, 0.5, 6, 3 + side as i32);
    }
    // On the knee that one sees, held by four stitches.
    let knee = v(0.34, 3.35, 0.0).lerp(v(0.74, 0.42, 0.0), 0.34) + v(0.02, 0.0, 0.50);
    let p = |x: f32, y: f32| knee + v(x, y, 0.035 - x * x * 0.8);
    m.quad(p(-0.22, -0.24), p(0.20, -0.20), p(0.23, 0.21), p(-0.19, 0.24), TEAL);
}

/// A vest with diamonds, which it is a little too thin for.
fn vest(m: &mut Shape) {
    const SIDES: usize = 14;
    let line = [(3.05, 0.80, 0.60), (3.16, 0.90, 0.68), (3.52, 0.86, 0.66), (3.88, 0.88, 0.66), (4.24, 0.95, 0.66), (4.60, 0.98, 0.60), (4.90, 0.70, 0.46), (5.10, 0.40, 0.34)];
    let rows = rings(&line.map(|(y, a, b)| (v((y - 3.0) * 0.03, y, 0.0), a, b)), SIDES);
    let from = m.count();
    for i in 0..rows.len() - 1 {
        for k in 0..SIDES {
            let [a, b, c, d] = [rows[i][k], rows[i][k + 1], rows[i + 1][k + 1], rows[i + 1][k]];
            if i == 0 || i == rows.len() - 2 {
                m.quad(a, b, c, d, ORANGE);
                continue;
            }
            // Eight halves make a diamond, around every second corner of every second row.
            match (i % 2 == 1, k % 2 == 0) {
                (true, true) => m.tri(a, b, d, ORANGE).tri(b, c, d, NAVY),
                (true, false) => m.tri(a, b, c, ORANGE).tri(a, c, d, NAVY),
                (false, true) => m.tri(a, b, c, NAVY).tri(a, c, d, ORANGE),
                (false, false) => m.tri(a, b, d, NAVY).tri(b, c, d, ORANGE),
            };
        }
    }
    m.bend(from, |p| v(p.x, 0.0, p.z * 1.5));
    tuft(m, v(0.0, 3.12, 0.0), -Vec3::Y, 0.62, 0.42, 12, 9);
    tuft(m, v(0.0, 5.02, 0.0), v(0.0, 1.0, 0.25), 0.34, 0.42, 9, 11);
}

fn arms(m: &mut Shape) {
    // The near one is bent, and the far one reaches across the chest, below the chin.
    let near = [(v(-0.80, 4.66, 0.02), 0.30), (v(-1.22, 4.66, 0.22), 0.27), (v(-1.62, 4.74, 0.34), 0.27), (v(-1.86, 5.10, 0.28), 0.23), (v(-1.96, 5.42, 0.18), 0.25)];
    let far = [(v(0.84, 4.70, 0.08), 0.30), (v(0.55, 4.76, 0.52), 0.27), (v(-0.15, 4.90, 0.86), 0.27), (v(-1.00, 5.16, 0.68), 0.24), (v(-1.66, 5.46, 0.36), 0.26)];
    for (seed, line) in [(20, near), (21, far)] {
        sleeve(m, &line.map(|(p, r)| (p, r, r)), 9, |_, _| CREAM);
        let (end, before) = (line[4].0, line[3].0);
        tuft(m, end - (end - before) * 0.15, end - before, 0.19, 0.42, 8, seed);
    }
    let along = (HEAD - HANDS).normalize();
    // The upper hand wears the glove.
    m.blob(HANDS - along * 0.16, v(0.29, 0.27, 0.29), 0.10, 4, TEAL);
    m.blob(HANDS + along * 0.22, v(0.27, 0.25, 0.27), 0.10, 5, SACK[0]);
}

/// The sack, from the frill below the rope up to the hat: how wide it is, and how high that is.
const ROUND: [(f32, f32); 10] = [(0.52, -1.04), (0.29, -0.80), (0.30, -0.74), (0.60, -0.54), (0.77, -0.22), (0.81, 0.08), (0.74, 0.40), (0.52, 0.68), (0.22, 0.80), (0.0, 0.82)];

fn face(m: &mut Shape) {
    let mut it = Shape::new();
    it.lathe(Vec3::ZERO, &ROUND, 14, |i| SACK[usize::from(i < 3)]);
    it.lathe(Vec3::ZERO, &[(0.28, -0.86), (0.39, -0.82), (0.39, -0.74), (0.28, -0.70)], 12, |_| ROPE);
    // On the sack, this far around from its middle, this high and this far out.
    let on = |a: f32, y: f32, out: f32| {
        let i = ROUND.iter().rposition(|p| p.1 <= y).unwrap_or(0).min(ROUND.len() - 2);
        let (low, high) = (ROUND[i], ROUND[i + 1]);
        let r = low.0 + (high.0 - low.0) * (y - low.1) / (high.1 - low.1) + out;
        v(a.sin() * r, y, a.cos() * r)
    };
    // Two buttons that were never on the same shirt, and a very hard look at the ball.
    for (a, size, color) in [(-0.40, 0.19, NAVY), (0.42, 0.155, TEAL)] {
        it.rod(on(a, 0.06, -0.03), on(a, 0.06, 0.075), size, 10, color);
        for turn in [-0.6_f32, 0.6] {
            let (x, y) = (turn.sin() * 0.085, turn.cos() * 0.085);
            it.bar(on(a - x, 0.06 - y, 0.085), on(a + x, 0.06 + y, 0.085), 0.020, 4, CREAM);
        }
        it.bar(on(a * 0.42, 0.235, 0.03), on(a * 1.60, 0.38, 0.03), 0.048, 5, THREAD);
    }
    it.tri(on(-0.12, -0.20, 0.05), on(0.13, -0.20, 0.05), on(0.0, 0.00, 0.10), ORANGE);
    let grin = |t: f32| on(t * 0.62, -0.42 + 0.17 * t * t + 0.05 * t, 0.025);
    for i in 0..8 {
        it.bar(grin(i as f32 / 4.0 - 1.0), grin((i + 1) as f32 / 4.0 - 1.0), 0.032, 5, THREAD);
    }
    for i in 0..5 {
        let t = i as f32 * 0.4 - 0.8;
        it.bar(grin(t) - Vec3::Y * 0.09, grin(t) + Vec3::Y * 0.09, 0.026, 4, THREAD);
    }
    m.add(&it, Transform::from_translation(FACE.0).with_rotation(Quat::from_rotation_y(FACE.1)));
}

/// Straw as well, and it has been out there for longer than the rest.
fn hat(m: &mut Shape) {
    const SIDES: usize = 20;
    let mut it = Shape::new();
    let rows: Vec<Vec<Vec3>> = [(0.55, 0.0), (1.42, -0.03), (1.42, 0.05), (0.80, 0.12), (0.77, 0.36), (0.70, 0.84), (0.46, 0.97), (0.0, 0.93)].iter().enumerate().map(|(i, &(r, y))| {
        (0..=SIDES).map(|k| {
            let k = k % SIDES;
            let a = k as f32 / SIDES as f32 * TAU;
            let brim = matches!(i, 1 | 2);
            // The rim is torn here and there, and hangs down in front and behind.
            let r = if brim { r * (0.90 + scatter(k as i32, 640) * 0.18) } else { r };
            v(a.cos() * r, y - if brim { 0.13 * (a.sin() * a.sin()) } else { 0.0 }, -a.sin() * r)
        }).collect()
    }).collect();
    it.skin(&rows, |i, k| Some(match i { 3 => ORANGE, 0 | 2 if k % 4 == 1 => 0xCB9640, _ => 0xDDAC4E }));
    tuft(&mut it, v(0.55, 0.62, 0.42), v(0.6, 0.6, 0.5), 0.05, 0.36, 4, 31);
    m.add(&it, Transform::from_translation(FACE.0 + v(0.02, 0.36, -0.02)).with_rotation(Quat::from_rotation_y(FACE.1) * Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(-0.06)));
}

/// A driver, as they were made of wood, on a shaft that has bent a little under the crow.
fn club(m: &mut Shape) {
    let along = (HEAD - HANDS).normalize();
    m.bar(HANDS - along * 0.62, HANDS + along * 0.75, 0.125, 7, THREAD);
    let bent = |t: f32| (HANDS + along * 0.7).lerp(HEAD, t) + v(-0.8, -0.6, 0.0) * (0.14 * (t * PI).sin());
    sleeve(m, &[0.0, 0.25, 0.5, 0.75, 1.0].map(|t| (bent(t), 0.075 - t * 0.012, 0.075 - t * 0.012)), 7, |_, _| 0xEDE6E4);
    m.bar(HEAD - along * 0.42, HEAD, 0.10, 7, THREAD);
    let toe = v(along.y * -1.0, along.x, 0.0).normalize();
    let mut it = Shape::new();
    // Its own space: x to the toe, y away from the hands, where the sole is.
    it.sphere(v(0.42, 0.06, 0.04), v(0.74, 0.46, 0.56), (8, 12), |r, _| if r > 5 { 0xC9A24A } else { 0x9A3F35 });
    it.quad(v(-0.02, -0.02, 0.50), v(0.66, -0.02, 0.55), v(0.66, 0.24, 0.55), v(-0.02, 0.24, 0.50), CREAM);
    m.add(&it, Transform::from_translation(HEAD).with_rotation(Quat::from_mat3(&Mat3::from_cols(toe, along, toe.cross(along)))));
}

/// Nobody has told it that this is a club.
fn crow(m: &mut Shape) {
    let mut it = Shape::new();
    let [dark, light] = FEATHERS;
    let body = [(v(0.0, 0.42, -0.66), 0.09, 0.05), (v(0.0, 0.52, -0.34), 0.23, 0.20), (v(0.0, 0.66, 0.0), 0.31, 0.30), (v(0.0, 0.86, 0.20), 0.25, 0.25), (v(0.0, 1.04, 0.28), 0.18, 0.18), (v(0.0, 1.16, 0.31), 0.10, 0.10)];
    sleeve(&mut it, &body, 10, |_, _| dark);
    it.sphere(v(0.0, 1.16, 0.34), v(0.22, 0.21, 0.24), (6, 10), |_, _| dark);
    sleeve(&mut it, &[(v(0.0, 1.14, 0.50), 0.10, 0.10), (v(0.0, 1.12, 0.72), 0.07, 0.07), (v(0.0, 1.04, 0.92), 0.005, 0.005)], 7, |_, _| YELLOW);
    // Tail and wings, folded.
    let mut wing = Shape::new();
    wing.sphere(Vec3::ZERO, v(0.07, 0.20, 0.48), (6, 8), |_, _| light);
    for side in [-1.0, 1.0] {
        it.add(&wing, Transform::from_xyz(side * 0.26, 0.66, -0.12).with_rotation(Quat::from_rotation_x(-0.48) * Quat::from_rotation_y(side * 0.16)));
        it.sphere(v(side * 0.185, 1.21, 0.44), Vec3::splat(0.055), (4, 6), |_, _| CREAM);
        it.bar(v(side * 0.11, 0.0, 0.02), v(side * 0.11, 0.46, -0.02), 0.035, 5, YELLOW);
        it.bar(v(side * 0.11, 0.02, -0.12), v(side * 0.13, 0.02, 0.20), 0.032, 5, YELLOW);
    }
    for (up, color) in [(0.03, light), (-0.03, dark)] {
        let p = [v(-0.10, 0.45 + up, -0.55), v(0.10, 0.45 + up, -0.55), v(0.19, 0.27 + up, -1.08), v(-0.19, 0.27 + up, -1.08)];
        if up > 0.0 { it.quad(p[0], p[1], p[2], p[3], color) } else { it.quad(p[3], p[2], p[1], p[0], color) };
    }
    m.add(&it, Transform::from_translation(HEAD + v(-0.16, 0.36, 0.0)).with_rotation(Quat::from_rotation_y(1.0)));
}
