//! The park around the holes: a path on both sides, with hedges, benches, stalls and ponds along it. To the left of the
//! course lies the sea, to the right a town climbs a hill. Everything goes by where the outer walls are.

use std::sync::LazyLock;

use super::{
    ground::{LAWN, SHORE, face, field},
    props::{clear, duck, edges, flowers, stand, topiary, white_ball},
    *,
};
use crate::{
    beach::props::{hotel, parasol, stall},
    place::{lamp_post, palm, table},
};

const PAVING: [Rgb; 2] = [0xEBD9BC, 0xDDC6A4];
const HEDGE: [Rgb; 2] = [0x2F6E46, 0x3C8250];
const BARK: Rgb = 0x7A5244;
/// Half of how wide a path is, and how far its middle is from the outermost wall.
const PATH: f32 = 2.0;
const AWAY: f32 = 14.0;

/// How far out the course reaches on one side, without its corners: paths go round it in long bends.
/// Worked out once for every meter, as everything in the park asks for it.
pub fn frame(side: f32, s: f32) -> f32 {
    static ALL: LazyLock<[Vec<f32>; 2]> = LazyLock::new(|| {
        [-1.0, 1.0].map(|side| {
            let far: Vec<f32> = (border(0) as i32..border(HOLES) as i32).map(|s| reach(side, s as f32)).collect();
            (0..far.len()).map(|k| {
                let near = &far[k.saturating_sub(20)..(k + 21).min(far.len())];
                near.iter().sum::<f32>() / near.len() as f32
            }).collect()
        })
    });
    let all = &ALL[(side > 0.0) as usize];
    let t = (s - border(0).trunc()).clamp(0.0, all.len() as f32 - 1.001);
    all[t as usize].lerp(all[t as usize + 1], t.fract())
}

/// The outermost wall for some way ahead and behind.
fn reach(side: f32, s: f32) -> f32 {
    let edge = |s: f32| {
        let (left, right) = edges(putt::hole_at(s), s);
        if side < 0.0 { -left } else { right }
    };
    (-14..=14).map(|k| edge(s + k as f32 * 2.0)).fold(f32::MIN, f32::max)
}

/// The middle of the path.
fn path(side: f32, s: f32) -> f32 {
    frame(side, s) + AWAY
}

/// Something beside the path, so far out from its middle, with its front to the course.
fn beside(side: f32, out: f32, s: f32) -> Transform {
    let x = side * (path(side, s) + out);
    stand(x, field(x), s, -side * FRAC_PI_2)
}

/// Both sides of the park along one hole, and the lamps in it.
pub fn build(i: usize, hole: &Hole, (from, to): (f32, f32)) -> Piece {
    let mut m = Shape::new();
    let mut lamps = Vec::new();
    for side in [-1.0, 1.0] {
        walk(&mut m, side, (from, to), &mut lamps);
        along(&mut m, side, i, hole, (from, to));
    }
    fill(&mut m, i, hole);
    behind(&mut m, i, (from, to));
    shore(&mut m, i, (from, to));
    crossing(&mut m, hole, to);
    Piece { shape: m, lamps, afar: &AFAR }
}

/// The paving, its curbs, the hedge behind it and the lamp posts.
fn walk(m: &mut Shape, side: f32, (from, to): (f32, f32), lamps: &mut Vec<Lamp>) {
    let n = ((to - from) / 3.0).ceil() as i32;
    let at_s = |k: i32| from + (to - from) * k as f32 / n as f32;
    let p = |out: f32, up: f32, k: i32| at(side * (path(side, at_s(k)) + out), LAWN + up, at_s(k));
    for k in 0..n {
        m.surface(Surface::Felt);
        face(m, [p(-PATH, 0.05, k), p(PATH, 0.05, k), p(PATH, 0.05, k + 1), p(-PATH, 0.05, k + 1)], Vec3::Y, PAVING[k as usize % 2]);
        m.lit();
        for edge in [-PATH, PATH] {
            let (a, b) = (edge - 0.16, edge + 0.16);
            face(m, [p(a, 0.16, k), p(b, 0.16, k), p(b, 0.16, k + 1), p(a, 0.16, k + 1)], Vec3::Y, WHITE);
            face(m, [p(a, -0.1, k), p(a, 0.16, k), p(a, 0.16, k + 1), p(a, -0.1, k + 1)], Vec3::X * -side, WHITE);
        }
        // Clipped, with a gap now and then to look through.
        if side > 0.0 && k % 9 < 7 {
            let (a, b, h) = (PATH + 1.0, PATH + 2.3, 1.35);
            m.surface(Surface::Leaves);
            let color = HEDGE[k as usize / 3 % 2];
            face(m, [p(a, 0.0, k), p(a + 0.12, h, k), p(a + 0.12, h, k + 1), p(a, 0.0, k + 1)], Vec3::X * -side, color);
            face(m, [p(a + 0.12, h, k), p(b, h, k), p(b, h, k + 1), p(a + 0.12, h, k + 1)], Vec3::Y, 0x55995A);
            face(m, [p(b, 0.0, k), p(b, h, k), p(b, h, k + 1), p(b, 0.0, k + 1)], Vec3::X * side, color);
            for (end, there) in [(k, k % 9 == 0), (k + 1, k % 9 == 6)] {
                if there {
                    let way = if end == k { Vec3::Z } else { Vec3::NEG_Z };
                    face(m, [p(a, 0.0, end), p(b, 0.0, end), p(b, h, end), p(a, h, end)], way, color);
                }
            }
            m.lit();
        }
        // On the side of the sea there is a white fence, as one can look over that.
        if side < 0.0 {
            let out = PATH + 1.2;
            let post = p(out, 0.0, k);
            m.cube(post + Vec3::Y * 0.5, v(0.16, 1.0, 0.16), WHITE);
            for y in [0.45, 0.85] {
                m.rod(post + Vec3::Y * y, p(out, y, k + 1), 0.055, 4, WHITE);
            }
        }
        if k % 7 == 3 {
            let mut post = Shape::new();
            lamp_post(&mut post);
            let place = p(-PATH - 0.7, 0.0, k);
            m.add(&post, Transform::from_translation(place).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
            if k % 14 == 3 {
                lamps.push(Lamp { place: place + Vec3::Y * 4.2, color: 0xFFC777, wide: 0.0, reach: 7.5 });
            }
        }
    }
}

/// A round tree. Its crown is one of a few greens.
pub fn tree(m: &mut Shape, size: f32, seed: i32) {
    m.lit().column(Vec3::Y * -0.4, 2.6 * size, (0.34 * size, 0.24 * size), 6, BARK);
    m.surface(Surface::Leaves);
    let color = any(&[0x3E7F4B, 0x4C8F52, 0x5E9E52, 0x35724A], rand(seed, 1));
    m.blob(v(0.0, 4.1 * size, 0.0), v(2.5, 2.2, 2.4) * size, 0.22, seed, color);
    let turn = rand(seed, 2) * TAU;
    m.blob(v(turn.cos() * 1.3, 3.1, turn.sin() * 1.3) * size, v(1.6, 1.3, 1.6) * size, 0.22, seed + 1, color);
    m.lit();
}

fn bench(m: &mut Shape, color: Rgb) {
    for k in 0..3 {
        m.cube(v(0.0, 0.5, 0.18 - k as f32 * 0.2), v(2.2, 0.07, 0.16), color);
        m.cube(v(0.0, 0.72 + k as f32 * 0.17, -0.38 - k as f32 * 0.05), v(2.2, 0.13, 0.06), color);
    }
    for x in [-0.9, 0.9] {
        m.cube(v(x, 0.25, -0.05), v(0.1, 0.5, 0.6), 0x2F4A4A);
        m.cube(v(x, 0.8, -0.42), v(0.1, 0.7, 0.08), 0x2F4A4A);
    }
}

fn rock(m: &mut Shape, at: Vec3, size: f32, seed: i32) {
    m.blob(at, v(1.3, 0.8, 1.0) * size, 0.4, seed, any(&[0xB8A89A, 0xA3948E, 0xC7B7A4], rand(seed, 3)));
}

/// Flowers in a ring of stones, in the colors of the hole.
fn bed(m: &mut Shape, r: f32, colors: [Rgb; 2], seed: i32) {
    m.lathe(Vec3::ZERO, &[(r, -0.1), (r, 0.32), (r - 0.28, 0.32), (r - 0.3, 0.2), (0.0, 0.55)], 14, |k| if k < 3 { CREAM } else { 0x4C7F4A });
    for k in 0..(r * r * 7.0) as i32 {
        let (far, turn) = (rand(seed, k).sqrt() * (r - 0.45), rand(seed, k + 200) * TAU);
        let up = 0.62 - far / r * 0.25 + rand(seed, k + 400) * 0.15;
        let color = if far < r * 0.45 { colors[0] } else if k % 3 == 0 { WHITE } else { colors[1] };
        m.sphere(v(turn.cos() * far, up, turn.sin() * far), v(0.19, 0.14, 0.19), (3, 5), |_, _| color);
    }
}

/// Three palms with a bed around them.
fn palms(m: &mut Shape, colors: [Rgb; 2], seed: i32) {
    bed(m, 2.3, colors, seed);
    for k in 0..3 {
        let turn = k as f32 / 3.0 * TAU + rand(seed, 7);
        let mut it = Shape::new();
        palm(&mut it, 1.0 + k as f32 * 0.22, seed + k);
        m.add(&it, Transform::from_xyz(turn.cos() * 0.9, 0.0, turn.sin() * 0.9).with_rotation(Quat::from_rotation_y(-turn)));
    }
}

/// Water with stones around it and reeds, and a flamingo or two.
fn pond(m: &mut Shape, r: f32, seed: i32) {
    let sides = 16;
    let p = |k: i32, r: f32, y: f32| {
        let a = k as f32 / sides as f32 * TAU;
        let r = r * (0.9 + 0.12 * (a * 2.0 + seed as f32).sin());
        v(a.cos() * r * 1.35, y, a.sin() * r)
    };
    for k in 0..sides {
        m.tri(v(0.0, 0.08, 0.0), p(k + 1, r, 0.08), p(k, r, 0.08), 0x3F9CB8);
        m.quad(p(k, r * 0.75, 0.1), p(k + 1, r * 0.75, 0.1), p(k + 1, r * 0.68, 0.1), p(k, r * 0.68, 0.1), 0x8FD0DA);
        rock(m, p(k, r * 1.04, 0.0), 0.4 + rand(seed, k) * 0.4, seed + k);
    }
    for k in 0..9 {
        let foot = p(k / 2 + 9, r * 0.92, 0.0) + v(rand(seed, k + 30), 0.0, rand(seed, k + 40));
        let top = foot + v(0.1, 1.2 + rand(seed, k + 50) * 0.7, 0.0);
        m.rod(foot, top, 0.035, 4, 0x5C9446).rod(top, top + Vec3::Y * 0.4, 0.09, 5, 0x7A4E3A);
    }
}

fn flamingo(m: &mut Shape, bent: bool) {
    // Coral, as pink is the ball.
    let coral = 0xF59A7C;
    m.rod(Vec3::ZERO, v(0.0, 1.35, 0.0), 0.035, 4, 0xE27A5E);
    m.rod(v(0.12, 0.85, 0.2), v(0.08, 1.35, 0.0), 0.035, 4, 0xE27A5E).rod(v(0.12, 0.85, 0.2), v(0.1, 0.9, -0.2), 0.03, 4, 0xE27A5E);
    m.blob(v(0.0, 1.6, 0.0), v(0.3, 0.32, 0.55), 0.0, 1, coral);
    let neck = if bent {
        [v(0.0, 1.7, 0.45), v(0.0, 2.0, 0.85), v(0.0, 1.6, 1.15), v(0.0, 0.9, 1.1)]
    } else {
        [v(0.0, 1.7, 0.45), v(0.0, 2.1, 0.8), v(0.0, 2.5, 0.55), v(0.0, 2.9, 0.7)]
    };
    neck.windows(2).for_each(|w| _ = m.rod(w[0], w[1], 0.075, 6, coral));
    m.sphere(neck[3], v(0.13, 0.13, 0.18), (5, 7), |_, _| coral);
    m.rod(neck[3] + v(0.0, 0.0, 0.12), neck[3] + v(0.0, -0.18, 0.34), 0.05, 5, NAVY);
}

/// A hedge that somebody cut into an elephant, which balances a ball.
fn elephant(m: &mut Shape) {
    let green = 0x3F8A50;
    m.cube(v(0.0, 0.3, 0.0), v(4.4, 0.6, 6.4), CREAM);
    m.surface(Surface::Leaves);
    m.blob(v(0.0, 3.4, -0.4), v(1.6, 1.6, 2.2), 0.05, 5, green);
    for (x, z) in [(-0.9, -1.7), (0.9, -1.7), (-0.9, 0.9), (0.9, 0.9)] {
        m.column(v(x, 0.6, z), 2.2, (0.55, 0.6), 8, 0x347A48);
    }
    m.blob(v(0.0, 4.2, 2.1), v(1.15, 1.15, 1.1), 0.05, 6, green);
    for x in [-1.0, 1.0] {
        m.blob(v(x * 1.35, 4.3, 1.7), v(0.85, 1.1, 0.22), 0.05, 7, 0x4C9A58);
    }
    for w in [v(0.0, 3.9, 3.0), v(0.0, 3.3, 3.7), v(0.0, 3.7, 4.4), v(0.0, 4.9, 4.6), v(0.0, 5.7, 4.5)].windows(2) {
        m.rod(w[0], w[1], 0.33, 8, green);
    }
    m.lit();
    white_ball(m, v(0.0, 6.6, 4.5), 0.85);
    for x in [-0.55, 0.55] {
        m.sphere(v(x, 4.6, 3.05), Vec3::splat(0.17), (4, 6), |_, _| NAVY);
    }
}

fn giraffe(m: &mut Shape) {
    let green = 0x4C9A58;
    m.cube(v(0.0, 0.3, 0.0), v(3.4, 0.6, 5.0), CREAM);
    m.surface(Surface::Leaves);
    m.blob(v(0.0, 4.0, 0.0), v(0.95, 1.0, 1.7), 0.05, 5, green);
    for (x, z) in [(-0.6, -1.1), (0.6, -1.1), (-0.6, 1.0), (0.6, 1.0)] {
        m.column(v(x, 0.6, z), 3.0, (0.28, 0.36), 7, 0x3F8A50);
    }
    m.rod(v(0.0, 4.3, 1.2), v(0.0, 8.6, 2.3), 0.42, 9, green);
    m.blob(v(0.0, 8.9, 2.8), v(0.5, 0.5, 0.95), 0.0, 6, green);
    m.lit();
    for x in [-0.22, 0.22] {
        m.rod(v(x, 9.2, 2.4), v(x, 9.9, 2.3), 0.07, 5, BARK);
        m.sphere(v(x, 9.95, 2.3), Vec3::splat(0.14), (4, 6), |_, _| LEMON);
        m.sphere(v(x * 1.9, 9.05, 3.1), Vec3::splat(0.11), (4, 6), |_, _| NAVY);
    }
}

/// A round pavilion with a striped roof, for the band that only knows one song.
fn bandstand(m: &mut Shape, color: Rgb) {
    m.lathe(Vec3::ZERO, &[(4.4, -0.1), (4.4, 0.8), (0.0, 0.8)], 8, |_| CREAM);
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        let foot = v(a.cos() * 3.9, 0.8, -a.sin() * 3.9);
        m.rod(foot, foot + Vec3::Y * 3.4, 0.13, 7, WHITE);
        let b = (k + 1) as f32 / 8.0 * TAU;
        let (p, q) = (v(a.cos() * 4.6, 4.1, -a.sin() * 4.6), v(b.cos() * 4.6, 4.1, -b.sin() * 4.6));
        let (up, c) = (v(0.0, 6.8, 0.0), if k % 2 == 0 { color } else { WHITE });
        m.tri(p, q, up, c).tri(up, q, p, CREAM).quad(p - Vec3::Y * 0.5, q - Vec3::Y * 0.5, q, p, c);
        m.glowing().sphere(p - Vec3::Y * 0.6, Vec3::splat(0.16), (4, 6), |_, _| BULB).lit();
    }
    white_ball(m, v(0.0, 7.2, 0.0), 0.55);
}

const STALLS: [&str; 9] = [
    "SNACKS", "ICE CREAM", "LOST BALLS", "FOUND BALLS", "LEMONADE", "BALL WASH", "PLAID PANTS", "EXCUSES", "TEA & TEES",
];

/// What there is along a path: something every few steps, and always in the same few groups.
fn along(m: &mut Shape, side: f32, i: usize, hole: &Hole, (from, to): (f32, f32)) {
    let colors = style(hole).trim;
    let mut s = (from / 13.0).ceil() * 13.0;
    let mut k = i as i32 * 3 + (side > 0.0) as i32 * 2;
    while s < to {
        let seed = (s as i32) * 2 + (side > 0.0) as i32;
        // The shed and the stands have a place of their own on the inside, and this is all on the outside.
        let mut it = Shape::new();
        let out = match (k.rem_euclid(6), side > 0.0) {
            (0, _) => {
                palms(&mut it, colors, seed);
                PATH + 5.2
            }
            (1, true) => {
                stall(&mut it, STALLS[(i * 2 + k as usize) % STALLS.len()], colors[0], seed);
                PATH + 4.6
            }
            (1, false) | (4, _) => {
                bench(&mut it, colors[0]);
                let mut bin = Shape::new();
                bin.lathe(Vec3::ZERO, &[(0.3, 0.0), (0.38, 0.9), (0.3, 0.9), (0.0, 0.5)], 9, |_| colors[1]);
                it.add(&bin, Transform::from_xyz(1.7, 0.0, 0.0));
                if side > 0.0 { -PATH - 0.9 } else { PATH + 0.5 }
            }
            (2, true) => {
                match i % 3 {
                    0 => elephant(&mut it),
                    1 => giraffe(&mut it),
                    _ => bandstand(&mut it, colors[0]),
                }
                PATH + 8.5
            }
            (2, false) | (5, true) => {
                pond(&mut it, 3.4, seed);
                for j in 0..3 {
                    let mut bird = Shape::new();
                    flamingo(&mut bird, j == 1);
                    let home = Transform::from_xyz(j as f32 * 1.7 - 2.0, 0.0, (j % 2) as f32 * 1.3 - 0.4);
                    it.add(&bird, home.with_rotation(Quat::from_rotation_y(j as f32 * 1.9)));
                }
                PATH + 7.5
            }
            (3, _) => {
                for j in 0..2 {
                    let mut set = Shape::new();
                    table(&mut set, colors[j]);
                    it.add(&set, Transform::from_xyz(j as f32 * 3.6 - 1.8, 0.0, (j as f32 - 0.5) * 1.4));
                }
                PATH + 5.0
            }
            _ => {
                for j in -1..=1 {
                    let mut bush = Shape::new();
                    topiary(&mut bush, (j == 0) as i32, 0.9 + (j == 0) as i32 as f32 * 0.35);
                    it.add(&bush, Transform::from_xyz(j as f32 * 2.6, 0.0, 0.0));
                }
                PATH + 4.6
            }
        };
        m.add(&it, beside(side, out, s));
        s += 13.0;
        k += 1;
    }
}

/// What lies on the lawn between the walls and the paths, and in the corner of a bent hole. Nothing here is
/// higher than a cart where it could stand between somebody and the cup.
fn fill(m: &mut Shape, i: usize, hole: &Hole) {
    let theme = theme(hole);
    let (right, left) = (path(1.0, (hole.from + hole.to) / 2.0) + 30.0, -90.0);
    for row in 0..((hole.to - hole.from) / 7.5) as i32 {
        for col in 0..((right - left) / 7.5) as i32 {
            let seed = i as i32 * 1700 + row * 40 + col;
            let s = hole.from + 3.0 + row as f32 * 7.5 + rand(seed, 41) * 3.5;
            let x = left + col as f32 * 7.5 + rand(seed, 42) * 3.5;
            let near = if hole.across.0 < x && x < hole.across.1 { 4.6 } else { 5.6 };
            // The shed and the card are at the first tee, the stands at the last cup, and signs at every tee.
            let taken = match theme {
                Theme::Plain => x > 0.0 && s < hole.tee.1 + 32.0,
                Theme::Castle => s > hole.cup.1 - 15.0,
                _ => false,
            } || (x * tee::side(theme) > 0.0 && (s - hole.tee.1).abs() < 14.0);
            let side = if x < 0.0 { -1.0 } else { 1.0 };
            if taken || x.abs() > path(side, s) - PATH - 2.6 || !clear(hole, x, s, near) || rand(seed, 43) > 0.72 {
                continue;
            }
            let mut it = Shape::new();
            let kind = (rand(seed, 44) * 5.0) as i32;
            match kind {
                0 => {
                    it.cube(v(0.0, 0.2, 0.0), v(4.4, 0.4, 2.0), CREAM);
                    let mut top = Shape::new();
                    flowers(&mut top, 1.9, seed);
                    it.add(&top, Transform::from_xyz(0.0, 0.36, 0.0));
                }
                1 => {
                    for k in 0..4 {
                        it.surface(Surface::Leaves);
                        let r = 0.7 + rand(seed, k + 50) * 0.5;
                        let color = any(&[0x3E7F4B, 0x5E9E52, 0x4C8F52], rand(seed, k + 54));
                        it.blob(v(k as f32 * 1.3 - 2.0, r * 0.5, rand(seed, k + 58) - 0.5), v(r, r * 0.9, r), 0.18, seed + k, color);
                    }
                    it.lit();
                }
                _ => thing(&mut it, theme, seed),
            }
            m.add(&it, stand(x, LAWN, s, rand(seed, 45) * 1.6 - 0.8));
        }
    }
}

/// Something small that goes with what the hole is about.
fn thing(m: &mut Shape, theme: Theme, seed: i32) {
    let r = |k: i32| rand(seed, k + 70);
    match theme {
        // Balls that went astray.
        Theme::Plain => {
            for k in 0..3 {
                let size = 0.55 + r(k) * 0.4;
                white_ball(m, v(k as f32 * 1.7 - 1.7, size * 0.8, r(k + 5) * 1.6), size);
            }
        }
        Theme::Bank => {
            for k in 0..4 {
                for n in 0..2 + (r(k) * 5.0) as i32 {
                    let color = if n % 2 == 0 { 0xF2BE35 } else { 0xFFD766 };
                    m.column(v(k as f32 * 1.35 - 2.0, n as f32 * 0.24, r(k + 5)), 0.22, (0.6, 0.6), 12, color);
                }
            }
        }
        // Tulips in rows, and a cheese.
        Theme::Mill => {
            for k in 0..15 {
                let p = v((k % 5) as f32 * 0.8 - 1.6, 0.0, (k / 5) as f32 * 0.8);
                m.rod(p, p + Vec3::Y * 0.8, 0.05, 4, 0x4C8F52);
                m.lathe(p + Vec3::Y * 0.75, &[(0.05, 0.0), (0.24, 0.15), (0.2, 0.5), (0.0, 0.4)], 6, |_| [LEMON, WHITE, TANGERINE][(k / 5) as usize]);
            }
            m.column(v(3.0, 0.0, 0.8), 0.6, (0.9, 0.9), 14, 0xF2BE35);
        }
        // Tires, and a cone that was too slow.
        Theme::Gap => {
            for k in 0..5 {
                let p = v([-1.3, 0.0, 1.3, -0.6, 0.6][k], if k < 3 { 0.0 } else { 0.5 }, 0.0);
                m.lathe(p, &[(0.35, 0.05), (0.62, 0.0), (0.7, 0.25), (0.62, 0.5), (0.35, 0.45), (0.35, 0.05)], 12, |_| if k % 2 == 0 { NAVY } else { WHITE });
            }
            m.cube(v(3.0, 0.06, 0.4), v(1.1, 0.12, 1.1), TANGERINE).column(v(3.0, 0.1, 0.4), 1.3, (0.42, 0.08), 10, TANGERINE);
            m.column(v(3.0, 0.55, 0.4), 0.3, (0.32, 0.24), 10, WHITE);
        }
        Theme::Tunnel => {
            for k in 0..3 {
                let (h, p) = (0.6 + r(k) * 1.1, v(k as f32 * 1.7 - 1.7, 0.0, r(k + 5)));
                m.column(p, h, (0.3, 0.22), 8, CREAM);
                m.lathe(p + Vec3::Y * h, &[(0.2, 0.0), (0.95, 0.0), (0.8, 0.4), (0.0, 0.75)], 11, |_| [LILAC, TANGERINE, AQUA][k as usize]);
            }
        }
        Theme::Volcano => {
            for k in 0..3 {
                let size = 0.6 + r(k) * 0.8;
                m.blob(v(k as f32 * 1.9 - 1.9, size * 0.3, r(k + 5)), v(1.1, 0.9, 0.9) * size, 0.4, seed + k, [0x5E4B5E, 0x6B5668][k as usize % 2]);
            }
            m.glowing().blob(v(0.9, 0.05, 1.0), v(1.3, 0.12, 0.7), 0.2, seed, 0xF58B3C).lit();
        }
        // Chips and a pair of dice.
        Theme::Casino => {
            for n in 0..5 {
                m.column(v(-1.8, n as f32 * 0.25, 0.0), 0.23, (0.85, 0.85), 14, [AQUA, WHITE, LEMON][n % 3]);
            }
            for (k, x) in [0.2, 1.9].into_iter().enumerate() {
                m.cube(v(x, 0.6, k as f32 * 0.7), Vec3::splat(1.2), WHITE);
                for (a, b) in [(-0.3, -0.3), (0.3, 0.3), (0.0, 0.0), (0.3, -0.3), (-0.3, 0.3)].into_iter().take(3 + k * 2) {
                    m.disc(v(x + a, 0.6 + b, k as f32 * 0.7 + 0.62), 0.12, NAVY);
                }
            }
        }
        Theme::Bath => {
            if r(0) < 0.4 {
                let mut it = Shape::new();
                duck(&mut it, 1.0);
                m.add(&it, Transform::from_xyz(0.0, 0.35, 0.0));
            } else {
                for k in 0..6 {
                    let size = 0.3 + r(k) * 0.6;
                    m.sphere(v(k as f32 * 0.8 - 2.0, size * 0.8, r(k + 7) * 1.4), Vec3::splat(size), (6, 10), |a, _| if a < 2 { WHITE } else { 0xCFF0F0 });
                }
            }
        }
        // Lanterns.
        Theme::Castle => {
            for k in 0..3 {
                let p = v(k as f32 * 1.6 - 1.6, 0.0, (k % 2) as f32 * 0.8);
                let h = 0.7 + r(k) * 0.6;
                m.column(p, 0.15, (0.34, 0.34), 6, LILAC).glowing().column(p + Vec3::Y * 0.15, h, (0.26, 0.32), 6, BULB).lit();
                m.column(p + Vec3::Y * (h + 0.15), 0.35, (0.42, 0.05), 6, LILAC);
            }
        }
    }
}

/// A wood behind the path on the right, and the town on the hill above it.
fn behind(m: &mut Shape, i: usize, (from, to): (f32, f32)) {
    for row in 0..3 {
        let mut s = from + row as f32 * 3.0;
        let mut k = 0;
        while s < to {
            let seed = i as i32 * 900 + row * 300 + k;
            let x = path(1.0, s) + 17.0 + row as f32 * 7.5 + rand(seed, 11) * 4.0;
            let mut it = Shape::new();
            tree(&mut it, 1.15 + row as f32 * 0.3 + rand(seed, 12) * 0.55, seed);
            m.add(&it, stand(x, field(x) - 0.1, s, rand(seed, 13) * TAU));
            s += 6.5 + rand(seed, 14) * 4.5;
            k += 1;
        }
    }
    // Up the hill they stand by themselves.
    for k in 0..((to - from) / 5.0) as i32 {
        let seed = i as i32 * 500 + k;
        let (x, s) = (92.0 + rand(seed, 61).powi(2) * 170.0, from + rand(seed, 62) * (to - from));
        m.surface(Surface::Leaves);
        let size = 3.0 + rand(seed, 63) * 2.5;
        m.blob(at(x, field(x) + size * 0.6, s), v(1.1, 0.95, 1.1) * size, 0.2, seed, any(&[0x4C8F52, 0x35724A, 0x5E9E52], rand(seed, 64)));
        m.lit();
    }
    const NAMES: [&str; 9] = [
        "HOTEL PAR", "THE BUNKER", "GREEN VIEW", "THE LONG PUTT", "HOLE INN ONE", "CASA CADDIE", "THE DIMPLE", "HOTEL HOOK", "SLICE OF LIFE",
    ];
    let n = ((to - from) / 38.0) as i32;
    for k in 0..n {
        let seed = i as i32 * 40 + k;
        for row in 0..2 {
            let s = from + (k as f32 + 0.5 + row as f32 * 0.45) * (to - from) / n as f32;
            let x = 142.0 + row as f32 * 58.0 + rand(seed, 21 + row) * 20.0;
            let mut it = Shape::new();
            let floors = 2 + (rand(seed, 23 + row) * 5.0) as i32 + row * 2;
            hotel(&mut it, (NAMES[(seed * 4 + row * 3) as usize % NAMES.len()], Face::Deco), (18.0 + rand(seed, 25) * 8.0, 13.0, floors), seed + row * 77);
            // Whole houses stand in the slope, and look towards the sea.
            m.add(&it, stand(x, field(x) - 1.0, s, -FRAC_PI_2));
            m.cube(at(x + 6.0, field(x) - 3.0, s), v(16.0, 5.0, 30.0), 0xD9C4A4);
        }
    }
}

/// The front along the sea: paving, a wall, sand with parasols, and palms in a row.
fn shore(m: &mut Shape, i: usize, (from, to): (f32, f32)) {
    let n = ((to - from) / 6.0).ceil() as i32;
    for k in 0..n {
        let (a, b) = (from + (to - from) * k as f32 / n as f32, from + (to - from) * (k + 1) as f32 / n as f32);
        m.quad(at(-SHORE, LAWN + 0.04, a), at(-SHORE + 7.0, LAWN + 0.04, a), at(-SHORE + 7.0, LAWN + 0.04, b), at(-SHORE, LAWN + 0.04, b), PAVING[k as usize % 2]);
        // A balustrade.
        m.cube(at(-SHORE + 0.3, LAWN + 0.95, (a + b) / 2.0), v(0.4, 0.16, b - a), WHITE);
        for j in 0..5 {
            let s = a + (j as f32 + 0.5) * (b - a) / 5.0;
            m.column(at(-SHORE + 0.3, LAWN, s), 0.9, (0.14, 0.1), 5, WHITE);
        }
        if k % 4 == 1 {
            let mut it = Shape::new();
            palm(&mut it, 1.25 + rand(k, 31) * 0.3, i as i32 * 50 + k);
            m.add(&it, stand(-SHORE + 5.4, LAWN, a, rand(k, 32) * TAU));
        }
        for j in 0..2 {
            let seed = i as i32 * 70 + k * 2 + j;
            if rand(seed, 33) > 0.35 {
                let (x, s) = (-SHORE - 5.0 - rand(seed, 34) * 11.0, a + rand(seed, 35) * 6.0);
                let mut it = Shape::new();
                parasol(&mut it, any(&BRIGHT, rand(seed, 36)));
                it.cube(v(0.6, 0.12, 0.3), v(0.8, 0.1, 1.8), any(&[WHITE, LEMON, AQUA], rand(seed, 37)));
                m.add(&it, stand(x, field(x), s, rand(seed, 38) * 6.0));
            }
        }
    }
}

/// From one path over to the other, past the end of a hole, under an arch cut out of a hedge.
fn crossing(m: &mut Shape, hole: &Hole, s: f32) {
    if s > putt::holes()[HOLES - 1].to {
        return;
    }
    let colors = style(hole).trim;
    let (left, right) = (-path(-1.0, s), path(1.0, s));
    let n = ((right - left) / 3.0).ceil() as i32;
    m.surface(Surface::Felt);
    for k in 0..n {
        let x = |k: i32| left + (right - left) * k as f32 / n as f32;
        m.quad(at(x(k), LAWN + 0.03, s - 1.8), at(x(k + 1), LAWN + 0.03, s - 1.8), at(x(k + 1), LAWN + 0.03, s + 1.8), at(x(k), LAWN + 0.03, s + 1.8), PAVING[k as usize % 2]);
    }
    m.lit();
    for side in [-1.0, 1.0] {
        for (x, r) in [(9.5, 2.0), (15.5, 1.5)] {
            let mut it = Shape::new();
            bed(&mut it, r, colors, (s + x) as i32);
            m.add(&it, stand(side * x, LAWN, s + 5.0, 0.0));
        }
    }
}
