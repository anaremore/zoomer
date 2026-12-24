//! The wall everybody on the block is proud of. It stands dead ahead where the first bend
//! begins, and is painted the way it would be with cans: a cloud of night behind, letters
//! that lean on each other, and a car on three wheels in front of all of it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::*;

/// Beside which part of the road, always on the left.
pub const WHERE: f32 = 446.0;
pub const WIDE: f32 = 25.6;

const STUCCO: Rgb = 0x7A6A84;
const LINE: Rgb = 0x1D1830;
const NIGHT: [Rgb; 3] = [0x4A3A80, 0x34417A, 0x232B55];
const FILL: [Rgb; 3] = [0x17A398, CYAN, LIME];
const PAPER: Rgb = 0xFFF6E2;
const CAR: Rgb = 0x6A4BC4;
const CAR_LIT: Rgb = 0x8C6AD8;
const CAR_DARK: Rgb = 0x3B2878;
const SILVER: [Rgb; 2] = [0xC7BCC8, 0x6E6A86];

/// Each layer of paint is this far in front of the one before. More would be an edge, and get a line.
const COAT: f32 = 0.007;

/// Whether something at the curb would stand in front of it.
pub fn hides(side: f32, s: f32) -> bool {
    side < 0.0 && (WHERE - 24.0..WHERE + 16.0).contains(&s)
}

fn p(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Only what is on the side of the line that `up` points to.
fn cut(shape: &[Vec2], on: Vec2, up: Vec2) -> Vec<Vec2> {
    let mut left = Vec::new();
    for (i, &a) in shape.iter().enumerate() {
        let b = shape[(i + 1) % shape.len()];
        let (da, db) = ((a - on).dot(up), (b - on).dot(up));
        if da >= 0.0 {
            left.push(a);
        }
        if (da < 0.0) != (db < 0.0) {
            left.push(a.lerp(b, da / (da - db)));
        }
    }
    left
}

/// The same shape, larger all around. Counterclockwise and without dents.
fn grown(shape: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = shape.len();
    let out = |i: usize| -(shape[(i + 1) % n] - shape[i]).normalize_or_zero().perp();
    let mut all = Vec::new();
    for i in 0..n {
        let (a, b) = (out((i + n - 1) % n), out(i));
        // Sharp corners are cut off, like a wide can would do it.
        if a.dot(b) < 0.3 {
            let mid = (a + b).normalize_or_zero();
            all.push(shape[i] + (a + mid).normalize_or_zero() * by * 1.08);
            all.push(shape[i] + (b + mid).normalize_or_zero() * by * 1.08);
        } else {
            all.push(shape[i] + (a + b) * (by / (1.0 + a.dot(b))));
        }
    }
    all
}

struct Can<'a> {
    on: &'a mut Shape,
    /// Half the wall. Nobody paints past its edge.
    half: Vec2,
    coat: f32,
}

impl Can<'_> {
    fn next(&mut self) -> &mut Self {
        self.coat += COAT;
        self
    }

    fn fill(&mut self, shape: &[Vec2], color: Rgb) -> &mut Self {
        let mut shape = shape.to_vec();
        for (on, up) in [(p(self.half.x, 0.0), p(-1.0, 0.0)), (p(-self.half.x, 0.0), p(1.0, 0.0)), (p(0.0, self.half.y), p(0.0, -1.0)), (p(0.0, -self.half.y), p(0.0, 1.0))] {
            shape = cut(&shape, on, up);
        }
        for i in 2..shape.len() {
            let at = |q: Vec2| q.extend(self.coat);
            let (a, b, c) = (at(shape[0]), at(shape[i - 1]), at(shape[i]));
            if (b - a).cross(c - a).z > 1e-5 {
                self.on.tri(a, b, c, color);
            }
        }
        self
    }

    fn round(&mut self, c: Vec2, r: Vec2, color: Rgb) -> &mut Self {
        self.fill(&oval(c, r, 20), color)
    }
}

fn oval(c: Vec2, r: Vec2, sides: usize) -> Vec<Vec2> {
    (0..sides).map(|i| c + Vec2::from_angle(i as f32 / sides as f32 * TAU) * r).collect()
}

/// Always counterclockwise, however it was written down.
fn around(shape: &[(f32, f32)], place: impl Fn(Vec2) -> Vec2) -> Vec<Vec2> {
    let mut all: Vec<Vec2> = shape.iter().map(|&(x, y)| place(p(x, y))).collect();
    let area: f32 = (0..all.len()).map(|i| all[i].perp_dot(all[(i + 1) % all.len()])).sum();
    if area < 0.0 {
        all.reverse();
    }
    all
}

/// The left side of most letters, and the bow of round ones.
const SPINE: [(f32, f32); 4] = [(0.0, 0.0), (0.32, 0.0), (0.34, 1.0), (-0.02, 1.03)];
const CURL: [&[(f32, f32)]; 3] = [
    &[(0.16, 0.77), (0.84, 0.75), (0.98, 1.07), (0.18, 1.03)],
    &[(-0.02, 0.22), (0.14, -0.02), (0.32, 0.1), (0.32, 0.92), (0.18, 1.03), (-0.02, 0.82)],
    &[(0.14, -0.02), (0.90, -0.06), (0.92, 0.25), (0.16, 0.25)],
];

/// Letters out of slabs, one high and about as wide.
fn letter(which: char) -> (f32, Vec<Vec<(f32, f32)>>) {
    match which {
        'L' => (0.92, vec![
            vec![(0.0, 0.0), (0.40, 0.0), (0.46, 1.06), (-0.04, 1.0)],
            vec![(0.0, 0.0), (0.86, -0.08), (1.02, 0.40), (0.30, 0.32), (0.0, 0.32)],
        ]),
        'O' => {
            let (out, hole) = ((0.52, 0.53), (0.17, 0.21));
            let at = |i: usize, r: (f32, f32)| {
                let a = i as f32 / 10.0 * TAU + 0.31;
                (0.5 + a.cos() * r.0, 0.5 + a.sin() * r.1)
            };
            (1.0, (0..10).map(|i| vec![at(i, out), at(i + 1, out), at(i + 1, hole), at(i, hole)]).collect())
        }
        'W' => (1.36, vec![
            vec![(-0.06, 1.04), (0.36, 0.98), (0.58, 0.0), (0.20, -0.04)],
            vec![(0.20, -0.04), (0.58, 0.0), (0.86, 0.74), (0.52, 0.74)],
            vec![(0.52, 0.74), (0.86, 0.74), (1.16, 0.0), (0.78, -0.04)],
            vec![(0.78, -0.04), (1.16, 0.0), (1.50, 1.10), (1.04, 1.0)],
        ]),
        'S' => (0.92, vec![
            vec![(0.10, 0.78), (0.84, 0.75), (1.02, 1.08), (0.14, 1.03)],
            vec![(-0.04, 0.52), (0.28, 0.44), (0.28, 0.98), (0.14, 1.03), (-0.04, 0.90)],
            vec![(-0.04, 0.54), (0.08, 0.40), (0.84, 0.37), (0.90, 0.48), (0.76, 0.61), (0.02, 0.62)],
            vec![(0.58, 0.05), (0.80, 0.0), (0.92, 0.12), (0.90, 0.48), (0.76, 0.61), (0.58, 0.50)],
            vec![(-0.14, -0.06), (0.80, 0.0), (0.84, 0.23), (0.0, 0.23)],
        ]),
        'A' => (0.98, vec![
            vec![(-0.04, 0.0), (0.30, 0.0), (0.60, 1.0), (0.26, 1.04)],
            vec![(0.26, 1.04), (0.66, 1.0), (1.02, 0.0), (0.66, 0.0)],
            vec![(0.2, 0.20), (0.78, 0.20), (0.7, 0.42), (0.3, 0.42)],
        ]),
        'B' => (0.92, vec![
            SPINE.to_vec(),
            vec![(0.0, 0.79), (0.78, 0.79), (0.66, 1.02), (0.0, 1.03)],
            vec![(0.56, 0.50), (0.80, 0.56), (0.86, 0.80), (0.66, 1.02), (0.56, 0.9)],
            vec![(0.0, 0.41), (0.8, 0.41), (0.78, 0.60), (0.0, 0.60)],
            vec![(0.60, 0.1), (0.78, 0.0), (0.94, 0.16), (0.92, 0.40), (0.78, 0.54), (0.60, 0.5)],
            vec![(0.0, 0.0), (0.78, 0.0), (0.82, 0.22), (0.0, 0.22)],
        ]),
        'C' => (0.92, vec![CURL[0].to_vec(), CURL[1].to_vec(), CURL[2].to_vec()]),
        'D' => (0.92, vec![
            SPINE.to_vec(),
            vec![(0.0, 0.77), (0.64, 0.77), (0.62, 1.02), (0.0, 1.03)],
            vec![(0.60, 0.0), (0.92, 0.24), (0.92, 0.78), (0.62, 1.02)],
            vec![(0.0, 0.0), (0.62, 0.0), (0.64, 0.24), (0.0, 0.24)],
        ]),
        'E' => (0.88, vec![
            SPINE.to_vec(),
            vec![(0.0, 0.78), (0.80, 0.76), (0.88, 1.06), (0.0, 1.03)],
            vec![(0.0, 0.41), (0.70, 0.41), (0.72, 0.61), (0.0, 0.61)],
            vec![(0.0, 0.0), (0.88, -0.05), (0.86, 0.24), (0.0, 0.24)],
        ]),
        'F' => (0.84, vec![
            SPINE.to_vec(),
            vec![(0.0, 0.76), (0.84, 0.74), (0.94, 1.08), (0.0, 1.03)],
            vec![(0.0, 0.36), (0.72, 0.36), (0.74, 0.58), (0.0, 0.58)],
        ]),
        'G' => (0.96, vec![
            CURL[0].to_vec(), CURL[1].to_vec(), CURL[2].to_vec(),
            vec![(0.50, 0.36), (0.96, 0.36), (0.96, 0.57), (0.48, 0.57)],
            vec![(0.66, 0.0), (0.96, -0.06), (0.96, 0.5), (0.66, 0.5)],
        ]),
        'H' => (0.96, vec![
            SPINE.to_vec(),
            vec![(0.62, 0.0), (0.94, 0.0), (0.96, 1.06), (0.62, 1.0)],
            vec![(0.1, 0.38), (0.8, 0.38), (0.8, 0.63), (0.1, 0.63)],
        ]),
        'I' => (0.38, vec![vec![(0.0, 0.0), (0.36, 0.0), (0.40, 1.04), (-0.02, 1.0)]]),
        'K' => (0.98, vec![
            SPINE.to_vec(),
            vec![(0.22, 0.44), (0.46, 0.36), (1.0, 1.02), (0.60, 1.05)],
            vec![(0.62, -0.04), (1.04, 0.0), (0.62, 0.66), (0.32, 0.48)],
        ]),
        'N' => (1.0, vec![
            SPINE.to_vec(),
            vec![(0.02, 1.03), (0.36, 1.0), (0.96, 0.0), (0.62, 0.0)],
            vec![(0.68, 0.0), (0.98, 0.0), (1.02, 1.06), (0.68, 1.0)],
        ]),
        'P' | 'R' => {
            let mut slabs = vec![
                SPINE.to_vec(),
                vec![(0.0, 0.78), (0.80, 0.78), (0.70, 1.02), (0.0, 1.03)],
                vec![(0.58, 0.40), (0.78, 0.38), (0.92, 0.54), (0.92, 0.82), (0.70, 1.02), (0.58, 0.95)],
                vec![(0.0, 0.34), (0.78, 0.38), (0.82, 0.56), (0.0, 0.56)],
            ];
            if which == 'R' {
                slabs.push(vec![(0.34, 0.42), (0.60, -0.04), (1.0, 0.0), (0.74, 0.46)]);
            }
            (0.94, slabs)
        }
        'T' => (0.90, vec![
            vec![(-0.04, 0.72), (0.90, 0.72), (0.98, 1.06), (-0.08, 1.02)],
            vec![(0.26, 0.0), (0.62, -0.04), (0.62, 0.8), (0.26, 0.8)],
        ]),
        'U' => (0.96, vec![
            vec![(0.0, 0.2), (0.18, -0.02), (0.34, 0.1), (0.34, 1.0), (-0.02, 1.04)],
            vec![(0.62, 0.1), (0.78, -0.02), (0.96, 0.2), (0.98, 1.05), (0.62, 1.0)],
            vec![(0.18, -0.02), (0.78, -0.02), (0.92, 0.27), (0.04, 0.27)],
        ]),
        '!' => (0.42, vec![
            vec![(0.04, 0.34), (0.32, 0.34), (0.46, 1.12), (-0.06, 1.08)],
            vec![(0.0, 0.0), (0.34, 0.0), (0.36, 0.24), (0.0, 0.24)],
        ]),
        ' ' => (0.34, Vec::new()),
        // Between two words, as small as it is said.
        _ => (0.95, vec![
            vec![(0.0, 0.36), (0.95, 0.36), (0.95, 0.64), (0.0, 0.64)],
            vec![(0.33, 0.0), (0.62, 0.0), (0.62, 1.0), (0.33, 1.0)],
        ]),
    }
}

/// A word with its left end at `from`, climbing a little, its letters pushed into each other.
fn word(can: &mut Can, text: &str, from: Vec2, size: Vec2, fill: [Rgb; 3], outline: f32) {
    let up = Vec2::from_angle(0.075);
    let place = |x: f32, q: Vec2| {
        let q = p(x + q.x * size.x + q.y * size.y * 0.13, q.y * size.y);
        from + up.rotate(q)
    };
    let mut x = 0.0;
    let mut all = Vec::new();
    for (i, which) in text.chars().enumerate() {
        let (wide, slabs) = letter(which);
        let hop = if i % 2 == 0 { 0.0 } else { size.y * 0.05 };
        all.push(slabs.iter().map(|s| around(s, |q| place(x, q) + p(0.0, hop))).collect::<Vec<_>>());
        x += wide * size.x + 0.03 * size.x;
    }
    for slab in all.iter().flatten() {
        can.fill(&grown(slab, outline * 2.3), AMBER);
    }
    can.next();
    let fall = p(0.24, -0.24) * (outline / 0.09);
    for slab in all.iter().flatten() {
        // As deep as the letters are thick, so it hangs together with them.
        for t in [0.5, 1.0] {
            let moved: Vec<Vec2> = grown(slab, outline).iter().map(|q| q + fall * t).collect();
            can.fill(&moved, LINE);
        }
    }
    for (i, slabs) in all.iter().enumerate() {
        // Neighbors on different coats, or they would fight over who is in front.
        let before = can.coat;
        can.coat += if i % 2 == 0 { COAT } else { COAT * 3.0 };
        for slab in slabs {
            can.fill(&grown(slab, outline), LINE);
        }
        can.next();
        let way = up.perp();
        for slab in slabs {
            let mut rest = slab.clone();
            for (k, t) in [0.36, 0.70].into_iter().enumerate() {
                let on = from + way * size.y * t;
                can.fill(&cut(&rest, on, -way), fill[k]);
                rest = cut(&rest, on, way);
            }
            can.fill(&rest, fill[2]);
        }
        can.coat = before;
    }
    can.coat += COAT * 5.0;
}

/// The same, no larger than there is room for.
fn say(can: &mut Can, text: &str, x: (f32, f32), y: (f32, f32), fill: [Rgb; 3]) {
    let high = y.1 - y.0;
    let units: f32 = text.chars().map(|c| letter(c).0 + 0.03).sum();
    let wide = ((x.1 - x.0 - high * 0.13) / units).min(high * 1.2);
    // It climbs, so it starts lower.
    word(can, text, p(x.0, y.0 - units * wide * 0.03), p(wide, high), fill, 0.08);
}

/// Light on the letters, and paint that ran.
fn shine(can: &mut Can, c: Vec2, long: f32, wide: f32) {
    let (along, side) = (Vec2::from_angle(1.35) * long, p(wide / 2.0, 0.0));
    can.fill(&[c - along - side, c - along + side, c + along + side, c + along - side], CREAM);
}

/// The cloud all of it is sprayed on.
fn cloud(can: &mut Can, colors: [Rgb; 3]) {
    let (w, h) = (can.half.x, can.half.y);
    for (k, color) in colors.into_iter().enumerate() {
        can.next();
        let less = 1.0 - k as f32 * 0.13;
        // Puffs around the edge, and everything between them.
        can.fill(&oval(Vec2::ZERO, p(w * 0.90, h * 0.82) * less, 28), color);
        for i in 0..18 {
            let r = |n: i32| rand(i + 40, n + k as i32 * 3);
            let c = Vec2::from_angle((i as f32 + r(1) * 0.5) / 18.0 * TAU) * p(w * 0.84, h * 0.74) * less;
            can.round(c, Vec2::splat(h * (0.20 + 0.14 * r(2))) * p(1.35, 1.0), color);
        }
    }
}

/// A low moon in stripes, right behind the car, and palms.
fn night(can: &mut Can) {
    let (w, h) = (can.half.x, can.half.y);
    can.next();
    let (c, r) = (p(w * 0.44, h * 0.14), h * 0.80);
    let moon = oval(c, Vec2::splat(r), 36);
    for (from, to, color) in [(-1.0, -0.62, 0xB9782C), (-0.52, -0.22, 0xD0934A), (-0.14, 0.24, AMBER), (0.30, 1.0, 0xFFDC7A)] {
        let band = cut(&cut(&moon, c + p(0.0, r * from), p(0.0, 1.0)), c + p(0.0, r * to), p(0.0, -1.0));
        can.fill(&band, color);
    }
    // Palms, and the freeway behind them.
    can.next();
    for (x, tall, lean) in [(0.80, 0.80, 0.5), (0.925, 0.52, 0.3), (0.05, 0.86, -0.4)] {
        let (foot, top) = (p(w * x, -h * 0.5), p(w * x + lean, h * tall));
        can.fill(&[foot - p(0.13, 0.0), foot + p(0.13, 0.0), top + p(0.07, 0.0), top - p(0.07, 0.0)], LINE);
        for i in 0..9 {
            let a = -0.55 + i as f32 / 8.0 * (PI + 1.1);
            let (d, n) = (Vec2::from_angle(a), Vec2::from_angle(a + FRAC_PI_2));
            let (mid, end) = (top + d * 0.62 + n * 0.16 * -d.x.signum(), top + d * 1.15 - p(0.0, 0.34));
            can.fill(&around(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0)], |q| [top - n * 0.05, mid - n * 0.15, end, mid + n * 0.15][q.x as usize]), LINE);
        }
    }
    stars(can, &[(-0.86, 0.38, 0.24), (-0.10, 0.80, 0.30), (0.20, 0.74, 0.18), (-0.93, -0.30, 0.18)]);
}

fn stars(can: &mut Can, all: &[(f32, f32, f32)]) {
    for &(x, y, r) in all {
        let c = can.half * p(x, y);
        for turn in [0.0, FRAC_PI_2] {
            let (d, n) = (Vec2::from_angle(turn) * r, Vec2::from_angle(turn + FRAC_PI_2) * r * 0.24);
            can.fill(&[c - d, c - n, c + d, c + n], CREAM);
        }
    }
}

/// A coupe as long as a boat, seen from the front corner, with its nose in the air.
fn lowrider(can: &mut Can, c: Vec2, size: f32) {
    let tip = Vec2::from_angle(-0.20);
    let at = |q: Vec2| c + tip.rotate(q) * size;
    let part = |shape: &[(f32, f32)]| around(shape, at);
    // What it throws on the street, which stays level.
    can.next();
    for (r, color) in [(1.0, 0x2F6B55), (0.8, LIME)] {
        can.round(c + p(0.4, -0.42) * size, p(5.7, 0.55) * r * size, color);
        can.next();
    }
    can.round(c + p(0.5, -0.38) * size, p(3.9, 0.24) * size, LINE);

    let side = [(-3.2, 0.72), (4.9, 0.95), (5.25, 1.45), (5.05, 2.10), (-3.2, 2.12)];
    let face = [(-5.0, 1.12), (-3.2, 0.72), (-3.2, 2.12), (-4.9, 2.26)];
    let hood = [(-4.9, 2.26), (-3.2, 2.12), (-0.4, 2.22), (-1.9, 2.62)];
    let glass = [(-1.9, 2.62), (-0.4, 2.22), (0.65, 3.24), (-0.55, 3.42)];
    let cabin = [(-0.4, 2.22), (3.75, 2.18), (2.75, 3.22), (0.65, 3.24)];
    let roof = [(-0.55, 3.42), (0.65, 3.24), (2.75, 3.22), (2.35, 3.46), (0.6, 3.58)];
    let trunk = [(3.05, 2.90), (3.75, 2.18), (5.05, 2.10), (4.5, 2.36)];
    let fin = [(3.5, 2.10), (5.6, 2.52), (5.25, 1.75)];
    let bumper = [(-5.2, 0.86), (-3.1, 0.40), (-3.1, 0.80), (-5.2, 1.22)];
    let corner = [(-3.1, 0.40), (-2.75, 0.48), (-2.75, 0.84), (-3.1, 0.80)];
    let tail = [(4.55, 0.78), (5.5, 1.0), (5.5, 1.36), (4.55, 1.16)];

    // Wheels first where the body hangs over them.
    can.next();
    let wheel = |can: &mut Can, x: f32, y: f32, r: f32| {
        let c = at(p(x, y));
        let start = can.coat;
        for (k, (part, color)) in [(1.12, LINE), (1.0, 0x352D4E), (0.76, CREAM), (0.60, LINE), (0.54, GOLD)].into_iter().enumerate() {
            can.coat = start + k as f32 * COAT;
            can.round(c, p(0.86, 1.0) * r * part * size, color);
        }
        can.next();
        for i in 0..4 {
            let d = Vec2::from_angle(i as f32 / 4.0 * PI + 0.3);
            let n = d.perp() * 0.05;
            let q = |v: Vec2| c + v * p(0.86, 1.0) * r * size;
            can.fill(&[q(d * -0.5 - n), q(d * 0.5 - n), q(d * 0.5 + n), q(d * -0.5 + n)], 0x9A6A24);
        }
        can.next().round(c, p(0.86, 1.0) * r * 0.16 * size, CREAM);
        can.coat = start;
    };
    wheel(can, 3.35, 0.62, 0.86);
    can.round(at(p(-4.35, 0.52)), p(0.40, 0.72) * size, LINE);
    can.coat += COAT * 8.0;

    for shape in [&side[..], &face, &hood, &glass, &cabin, &roof, &trunk, &fin, &bumper, &corner, &tail] {
        can.fill(&grown(&part(shape), 0.12 * size), LINE);
    }
    can.next();
    can.fill(&part(&side), CAR).fill(&part(&face), CAR_DARK).fill(&part(&hood), CAR_LIT);
    can.fill(&part(&cabin), CAR).fill(&part(&glass), 0x2E4A78).fill(&part(&trunk), CAR_LIT);
    can.next();
    can.fill(&part(&roof), VIOLET).fill(&part(&fin), CAR_LIT);
    // Light along the shoulder, shade along the sill.
    can.fill(&part(&[(-3.2, 1.94), (3.5, 1.92), (3.5, 2.10), (-3.2, 2.12)]), VIOLET);
    can.fill(&part(&[(-3.2, 0.72), (4.9, 0.95), (5.05, 1.16), (-3.2, 1.0)]), CAR_DARK);
    // Flames would be too much. A stripe down the hood is not.
    can.fill(&part(&[(-4.25, 2.21), (-3.85, 2.17), (-0.95, 2.37), (-1.3, 2.46)]), MINT);
    can.fill(&part(&[(0.05, 2.32), (1.75, 2.31), (1.72, 3.10), (0.82, 3.11)]), LINE);
    can.fill(&part(&[(1.95, 2.31), (3.25, 2.29), (2.62, 3.08), (1.92, 3.09)]), LINE);
    // The colors of the club from the front wheel to the tail.
    can.fill(&part(&[(-0.75, 1.24), (4.95, 1.34), (5.12, 1.66), (-0.75, 1.76)]), MINT);
    can.next();
    for i in 0..7 {
        let x = -0.3 + i as f32 * 0.78;
        let y = 1.50;
        can.fill(&part(&[(x - 0.33, y), (x, y - 0.21), (x + 0.33, y), (x, y + 0.21)]), if i % 2 == 0 { GOLD } else { 0x2F6B55 });
    }
    // The sky in its windows.
    can.fill(&part(&[(-1.15, 2.62), (-0.75, 2.52), (0.15, 3.24), (-0.25, 3.30)]), CYAN);
    can.fill(&part(&[(0.55, 2.42), (0.95, 2.42), (1.40, 3.02), (1.05, 3.02)]), 0x34417A);
    // Chrome in front: grille, lamps in pairs, and a bumper to put a foot on.
    can.fill(&part(&[(-4.75, 1.44), (-3.42, 1.16), (-3.42, 1.86), (-4.7, 2.04)]), LINE);
    can.next();
    for i in 0..3 {
        let y = i as f32 * 0.21;
        can.fill(&part(&[(-4.45, 1.45 + y), (-3.75, 1.31 + y), (-3.75, 1.41 + y), (-4.45, 1.55 + y)]), SILVER[0]);
    }
    for (x, y) in [(-4.66, 1.90), (-4.62, 1.56), (-3.52, 1.72), (-3.52, 1.34)] {
        can.round(at(p(x, y)), p(0.20, 0.23) * size, SILVER[0]);
    }
    can.next();
    for (x, y) in [(-4.66, 1.90), (-4.62, 1.56), (-3.52, 1.72), (-3.52, 1.34)] {
        can.round(at(p(x, y)), p(0.14, 0.17) * size, WARM);
    }
    for shape in [&bumper[..], &corner, &tail] {
        let shape = part(shape);
        let mid = shape.iter().sum::<Vec2>() / shape.len() as f32;
        let way = Vec2::from_angle(-0.20 + if shape[0].x < c.x { -0.21 } else { 0.2 }).perp();
        can.fill(&cut(&shape, mid, way), SILVER[0]).fill(&cut(&shape, mid, -way), SILVER[1]);
    }
    // The front wheel hangs in its arch, nowhere near the street.
    can.next();
    wheel(can, -1.75, 0.60, 0.92);
    can.coat += COAT * 8.0;
}

/// All of it, centered on the origin and facing +z.
pub fn paint(on: &mut Shape, w: f32, h: f32) {
    let can = &mut Can { on, half: p(w / 2.0, h / 2.0), coat: 0.0 };
    let at = |x: f32, y: f32| p((x - 0.5) * w, (y - 0.5) * h);
    cloud(can, NIGHT);
    night(can);
    can.next();
    word(can, "LOW", at(0.045, 0.555), p(2.62, 2.25), FILL, 0.09);
    word(can, "SLOW", at(0.075, 0.135), p(2.35, 2.25), FILL, 0.09);
    word(can, "&", at(0.405, 0.60), p(1.15, 1.15), [GOLD, AMBER, 0xFFDC7A], 0.07);
    for (x, y, long) in [(0.068, 0.79, 0.40), (0.186, 0.80, 0.24), (0.291, 0.80, 0.32), (0.113, 0.385, 0.20), (0.197, 0.40, 0.36), (0.292, 0.42, 0.22), (0.390, 0.44, 0.34)] {
        shine(can, at(x, y), long, 0.15);
    }
    for (x, y, long) in [(0.115, 0.095, 0.30), (0.235, 0.145, 0.42), (0.345, 0.205, 0.62)] {
        let c = at(x, y);
        can.fill(&[c - p(0.06, long), c + p(0.06, -long), c + p(0.06, 0.15), c + p(-0.06, 0.15)], LINE);
        can.round(c - p(0.0, long), p(0.10, 0.13), LINE);
    }
    lowrider(can, at(0.725, 0.20), 1.02);
    // Who did it: a ball with a crown.
    let c = at(0.028, 0.12);
    can.next().round(c, Vec2::splat(0.40), LINE);
    can.next().round(c, Vec2::splat(0.31), CREAM);
    for i in 0..3 {
        let x = (i as f32 - 1.0) * 0.26;
        can.fill(&[c + p(x - 0.15, 0.40), c + p(x + 0.15, 0.40), c + p(x * 1.25, 0.86)], GOLD);
    }
}

/// The other walls on the block, all by the same hand.
pub fn mural(on: &mut Shape, w: f32, h: f32, which: i32) {
    let which = which.rem_euclid(7);
    if which >= 4 {
        return business(on, w, h, which - 4);
    }
    let can = &mut Can { on, half: p(w / 2.0, h / 2.0), coat: 0.0 };
    let (hw, hh) = (w / 2.0, h / 2.0);
    match which {
        0 => {
            cloud(can, [0x34417A, 0x2B5C6E, 0x24465C]);
            blessed(can, p(hw * 0.54, -hh * 0.06), hh * 0.50, hw * 0.44);
            stars(can, &[(0.12, 0.72, 0.26), (0.92, -0.62, 0.22), (-0.94, 0.1, 0.18)]);
            say(can, "IN PAR", (-hw * 0.90, -hw * 0.02), (hh * 0.08, hh * 0.74), [GOLD, AMBER, 0xFFDC7A]);
            say(can, "WE TRUST", (-hw * 0.92, hw * 0.12), (-hh * 0.76, -hh * 0.12), [0x4F9478, MINT, CREAM]);
        }
        1 => {
            cloud(can, [0x34417A, 0x6A4BC4, 0x4A3A80]);
            mayor(can, p(-hw * 0.52, -hh * 0.02), hh * 0.52);
            stars(can, &[(-0.12, 0.78, 0.26), (0.93, 0.34, 0.22), (-0.9, 0.2, 0.18)]);
            say(can, "BIG", (-hw * 0.08, hw * 0.62), (hh * 0.06, hh * 0.76), [GOLD, AMBER, 0xFFDC7A]);
            say(can, "BIRDIE", (-hw * 0.12, hw * 0.88), (-hh * 0.76, -hh * 0.12), FILL);
        }
        2 => {
            cloud(can, NIGHT);
            comet(can, p(hw * 0.60, hh * 0.26), hh * 0.46);
            stars(can, &[(0.2, 0.8, 0.26), (0.92, -0.5, 0.24), (-0.5, 0.76, 0.2)]);
            say(can, "FORE!", (-hw * 0.90, hw * 0.42), (-hh * 0.72, hh * 0.42), FILL);
        }
        _ => {
            cloud(can, [0x3E6E70, 0x2F6B55, 0x24465C]);
            home(can, p(hw * 0.60, -hh * 0.10), hh);
            stars(can, &[(0.2, 0.74, 0.24), (0.9, 0.3, 0.2), (-0.95, -0.2, 0.2)]);
            say(can, "THE BACK", (-hw * 0.90, hw * 0.16), (hh * 0.06, hh * 0.72), [0x4F9478, MINT, CREAM]);
            say(can, "NINE", (-hw * 0.84, hw * 0.06), (-hh * 0.78, -hh * 0.12), [GOLD, AMBER, 0xFFDC7A]);
        }
    }
}

/// The strokes of quick letters, one high. Nobody had time to lift the can much.
fn stroke(which: char) -> (f32, &'static [&'static [(f32, f32)]]) {
    match which {
        'A' => (0.82, &[&[(0.12, 0.12), (0.44, 0.86), (0.74, 0.12)], &[(0.26, 0.36), (0.62, 0.36)]]),
        'B' => (0.80, &[&[(0.16, 0.90), (0.58, 0.84), (0.56, 0.58), (0.20, 0.52)], &[(0.16, 0.90), (0.16, 0.08), (0.64, 0.10), (0.68, 0.42), (0.20, 0.52)]]),
        'D' => (0.80, &[&[(0.2, 0.14), (0.2, 0.86), (0.58, 0.78), (0.68, 0.46), (0.54, 0.18), (0.2, 0.14)]]),
        'E' => (0.78, &[&[(0.70, 0.84), (0.22, 0.84), (0.2, 0.14), (0.70, 0.14)], &[(0.2, 0.5), (0.58, 0.5)]]),
        'F' => (0.74, &[&[(0.70, 0.84), (0.2, 0.84), (0.2, 0.10)], &[(0.2, 0.48), (0.56, 0.48)]]),
        'G' => (0.82, &[&[(0.72, 0.84), (0.34, 0.88), (0.14, 0.5), (0.34, 0.10), (0.74, 0.14), (0.76, 0.42), (0.52, 0.42)]]),
        'H' => (0.82, &[&[(0.2, 0.12), (0.22, 0.86)], &[(0.68, 0.12), (0.70, 0.86)], &[(0.2, 0.48), (0.7, 0.48)]]),
        'I' => (0.38, &[&[(0.2, 0.12), (0.22, 0.86)]]),
        'K' => (0.80, &[&[(0.2, 0.12), (0.2, 0.86)], &[(0.70, 0.86), (0.28, 0.48), (0.72, 0.12)]]),
        'N' => (0.84, &[&[(0.2, 0.12), (0.2, 0.86), (0.70, 0.12), (0.72, 0.86)]]),
        'O' => (0.90, &[&[(0.48, 0.88), (0.20, 0.64), (0.22, 0.28), (0.48, 0.10), (0.76, 0.30), (0.76, 0.66), (0.48, 0.88)]]),
        'P' => (0.76, &[&[(0.2, 0.10), (0.2, 0.84), (0.62, 0.80), (0.64, 0.50), (0.24, 0.42)]]),
        'S' => (0.78, &[&[(0.70, 0.80), (0.36, 0.86), (0.22, 0.64), (0.62, 0.40), (0.56, 0.14), (0.16, 0.18)]]),
        'U' => (0.82, &[&[(0.2, 0.86), (0.2, 0.30), (0.44, 0.12), (0.68, 0.30), (0.70, 0.86)]]),
        _ => (0.78, &[&[(0.12, 0.86), (0.42, 0.50)], &[(0.74, 0.86), (0.42, 0.50), (0.40, 0.10)]]),
    }
}

/// A name in fat bubbles over whatever was there before, done in a minute and gone. Around `at`, as wide as `size`
/// says, in a color with a light one around it.
pub fn throw_up(m: &mut Shape, at: Vec3, size: Vec2, tilt: f32, text: &str, fill: Rgb) {
    let mut on = Shape::new();
    let can = &mut Can { on: &mut on, half: Vec2::splat(99.0), coat: 0.0 };
    let units: f32 = text.chars().map(|c| stroke(c).0 * 0.9).sum();
    let (wide, high) = (size.x / units, size.y);
    let fat = high * 0.135;
    let mut x = -size.x / 2.0;
    let mut letters: Vec<Vec<Vec<Vec2>>> = Vec::new();
    for (i, which) in text.chars().enumerate() {
        let (w, strokes) = stroke(which);
        // They bounce, and the first and last are the largest.
        let (big, hop) = (if i == 0 || i + 1 == text.len() { 1.12 } else { 0.96 }, if i % 2 == 0 { 0.0 } else { high * 0.07 });
        let at = |&(sx, sy): &(f32, f32)| p(x + sx * wide + (sy - 0.5) * high * 0.10, (sy - 0.5) * high * big + hop);
        letters.push(strokes.iter().map(|s| s.iter().map(at).collect()).collect());
        x += w * 0.9 * wide;
    }
    let bubble = |can: &mut Can, strokes: &[Vec<Vec2>], r: f32, color: Rgb| {
        for s in strokes {
            for &c in s {
                can.fill(&oval(c, Vec2::splat(r), 14), color);
            }
            for two in s.windows(2) {
                let n = (two[1] - two[0]).normalize_or_zero().perp() * r;
                can.fill(&[two[0] - n, two[1] - n, two[1] + n, two[0] + n], color);
            }
        }
    };
    for strokes in &letters {
        bubble(can, strokes, fat * 2.0, CREAM);
    }
    can.next();
    for (i, strokes) in letters.iter().enumerate() {
        let before = can.coat;
        can.coat += if i % 2 == 0 { 0.0 } else { COAT * 2.0 };
        bubble(can, strokes, fat * 1.45, LINE);
        bubble(can.next(), strokes, fat, fill);
        can.coat = before;
    }
    can.coat += COAT * 4.0;
    for (i, strokes) in letters.iter().enumerate() {
        // Light on the bubble, and what ran down before it was dry.
        let top = strokes[0].iter().copied().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or_default();
        can.round(top + p(-0.35, 0.40) * fat, p(0.34, 0.24) * fat, CREAM);
        let low = strokes.iter().flatten().copied().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or_default();
        if i % 2 == 0 {
            let long = high * (0.24 + 0.2 * rand(i as i32, text.len() as i32));
            let half = p(fat * 0.17, 0.0);
            can.fill(&[low - half - p(0.0, fat + long), low + half - p(0.0, fat + long), low + half - p(0.0, fat * 0.7), low - half - p(0.0, fat * 0.7)], fill);
            can.round(low - p(0.0, fat + long), Vec2::splat(fat * 0.26), fill);
        }
    }
    m.add(&on, Transform::from_translation(at).with_rotation(Quat::from_rotation_z(tilt)));
}

/// Somebody paid a sign painter for this, and it stayed clean for a week.
fn business(m: &mut Shape, w: f32, h: f32, which: i32) {
    let (ad, way, name, color, x) = match which {
        0 => (Ad { icon: Icon::Coin, face: Face::Slab, big: "CASH 4 CLUBS", mid: "NO QUESTIONS", small: "ESPECIALLY NOT WHERE YOU GOT THEM", colors: [0xB9782C, 0xD0934A, CREAM, 0xFFDC7A] }, 0, "YIPS", CYAN, 0.24),
        1 => (Ad { icon: Icon::Car, face: Face::Fat, big: "Honest Hank's Autos", mid: "One owner. Not me.", small: "TITLE EXTRA   KEYS EXTRA", colors: [0x2F6B55, 0x9ED9BE, CREAM, GOLD] }, 1, "BOGEY", VIOLET, 0.21),
        _ => (Ad { icon: Icon::Eye, face: Face::Deco, big: "DR. LOOPHOLE", mid: "LAW   TEETH   NOTARY", small: "NOT A DOCTOR IN THIS COUNTY", colors: [0x34417A, 0x4A5A9A, CREAM, GOLD] }, 2, "SHANK", LIME, -0.24),
    };
    signs::board(m, v(0.0, 0.0, 0.03), (w * 0.97, h * 0.96), Corner::Round(0.2), (0.0, 0.16), CREAM, ad.colors[0]);
    signs::poster(m, v(0.0, 0.0, 0.045), (w * 0.94, h * 0.90), &ad, way);
    throw_up(m, v(w * x, -h * 0.25, 0.125), p(w * 0.42, h * 0.35), 0.07, name, color);
}

/// A golf ball with its dimples, in ink all around.
fn ball(can: &mut Can, c: Vec2, r: f32) {
    can.next().round(c, Vec2::splat(r + 0.10), LINE);
    can.next().round(c, Vec2::splat(r), CREAM);
    let shade = cut(&oval(c, Vec2::splat(r), 28), c - p(0.0, r * 0.35), p(-0.25, -1.0));
    can.next().fill(&shade, 0xD8C4BE);
    can.next();
    for i in 0..14 {
        let d = Vec2::from_angle(i as f32 * 2.4) * (i as f32).sqrt() * 0.21 * r;
        can.round(c + d, Vec2::splat(r * 0.075), 0xB3A3A0);
    }
}

/// The ball that has risen again out of a bunker.
fn blessed(can: &mut Can, c: Vec2, r: f32, reach: f32) {
    can.next().round(c, Vec2::splat(r * 1.62), 0x3E6E70);
    can.next().round(c, Vec2::splat(r * 1.36), 0x4F9478);
    can.next();
    // Three rows of feathers a side, the short ones on top.
    for (row, (share, color)) in [(1.0, 0x8FC7C0), (0.76, MINT), (0.52, CREAM)].into_iter().enumerate() {
        let all: Vec<Vec<Vec2>> = [-1.0, 1.0].into_iter().flat_map(|side| (0..5).map(move |i| {
            let way = Vec2::from_angle(0.95 - i as f32 * 0.27 - row as f32 * 0.05);
            let long = reach * share * (1.12 - i as f32 * 0.09);
            let n = way.perp() * r * 0.17;
            let at = |v: Vec2| c + p(v.x * side, v.y - r * 0.1);
            let mut feather = [at(-n), at(way * long * 0.86 - n), at(way * long), at(way * long * 0.90 + n), at(n)].to_vec();
            if side < 0.0 {
                feather.reverse();
            }
            feather
        })).collect();
        for f in &all {
            can.fill(&grown(f, 0.08), LINE);
        }
        can.next();
        for (i, f) in all.iter().enumerate() {
            // A gap of ink between one and the next.
            can.coat += if i % 2 == 0 { 0.0 } else { COAT * 2.0 };
            can.fill(&grown(f, 0.05), LINE);
            can.coat += COAT;
            can.fill(&grown(f, -0.02), color);
            can.coat -= if i % 2 == 0 { COAT } else { COAT * 3.0 };
        }
        can.coat += COAT * 4.0;
    }
    ball(can, c, r);
    // Its halo, a little askew.
    let tip = Vec2::from_angle(0.14);
    can.next();
    for (grow, color) in [(0.09, LINE), (0.0, 0xFFDC7A)] {
        for i in 0..20 {
            let at = |i: i32, out: f32| c + p(0.0, r * 1.34) + tip.rotate(Vec2::from_angle(i as f32 / 20.0 * TAU) * p(r * 0.72 + out, r * 0.20 + out));
            can.fill(&[at(i, 0.07 + grow), at(i + 1, 0.07 + grow), at(i + 1, -0.07 - grow), at(i, -0.07 - grow)], color);
        }
        can.next();
    }
}

/// He runs the block from a folding chair behind the 18th.
fn mayor(can: &mut Can, c: Vec2, r: f32) {
    let part = |shape: &[(f32, f32)]| around(shape, |q| c + q * r);
    can.next().round(c + p(0.0, r * 0.1), Vec2::splat(r * 1.66), 0xD0934A);
    can.next().round(c + p(0.0, r * 0.1), Vec2::splat(r * 1.46), AMBER);
    let chest = [(-1.75, -2.2), (1.75, -2.2), (1.45, -1.25), (0.62, -0.92), (-0.62, -0.92), (-1.45, -1.25)];
    let neck = [(-0.36, -1.2), (0.36, -1.2), (0.42, -0.5), (-0.42, -0.5)];
    let head = [(-0.42, -0.98), (0.42, -0.98), (0.80, -0.55), (0.88, 0.35), (-0.88, 0.35), (-0.80, -0.55)];
    let cap = [(-0.95, 0.26), (0.95, 0.26), (0.90, 0.72), (0.55, 1.0), (-0.55, 1.0), (-0.90, 0.72)];
    let brim = [(-0.98, 0.22), (1.42, 0.08), (1.50, 0.24), (0.95, 0.44), (-0.98, 0.42)];
    can.next();
    for shape in [&chest[..], &head, &cap, &brim] {
        can.fill(&grown(&part(shape), 0.10), LINE);
    }
    for side in [-1.0, 1.0] {
        can.round(c + p(side * 0.90, -0.12) * r, p(0.17, 0.24) * r + Vec2::splat(0.10), LINE);
    }
    can.next().fill(&part(&chest), MINT);
    for side in [-1.0, 1.0] {
        can.round(c + p(side * 0.90, -0.12) * r, p(0.17, 0.24) * r, 0x7A4A3A);
    }
    can.next();
    for i in 0..4 {
        let x = -1.05 + i as f32 * 0.70;
        can.fill(&cut(&part(&[(x - 0.33, -1.62), (x, -2.14), (x + 0.33, -1.62), (x, -1.16)]), c - p(0.0, r * 1.18), p(0.0, -1.0)), if i % 2 == 0 { 0x2F6B55 } else { GOLD });
    }
    can.next().fill(&part(&neck), 0x7A4A3A).fill(&part(&[(-0.62, -0.92), (-0.42, -1.0), (0.0, -1.42), (0.0, -1.24)]), CREAM);
    can.fill(&part(&[(0.62, -0.92), (0.42, -1.0), (0.0, -1.42), (0.0, -1.24)]), CREAM);
    can.next().fill(&part(&head), 0x94593F);
    // Light from the right, like on everything else here.
    can.next().fill(&part(&[(0.42, -0.98), (0.80, -0.55), (0.88, 0.35), (0.62, 0.35), (0.58, -0.45)]), 0xB9764F);
    can.fill(&part(&[(-0.42, -0.98), (0.42, -0.98), (0.56, -0.80), (0.24, -0.70), (-0.24, -0.70), (-0.56, -0.80)]), LINE);
    can.fill(&part(&[(-0.34, -0.52), (0.40, -0.44), (0.42, -0.36), (-0.32, -0.43)]), LINE);
    can.fill(&part(&[(-0.10, -0.22), (0.16, -0.24), (0.04, 0.10)]), 0x7A4A3A);
    can.next();
    for x in [-0.42, 0.42] {
        can.fill(&part(&[(x - 0.37, 0.16), (x - 0.30, -0.20), (x + 0.30, -0.20), (x + 0.37, 0.16)]), LINE);
    }
    can.fill(&part(&[(-0.88, 0.06), (0.88, 0.06), (0.88, 0.16), (-0.88, 0.16)]), LINE);
    can.next();
    for x in [-0.42, 0.42] {
        can.fill(&part(&[(x - 0.24, -0.14), (x - 0.06, -0.14), (x + 0.16, 0.10), (x - 0.02, 0.10)]), CYAN);
    }
    can.next().fill(&part(&cap), CREAM);
    can.next().fill(&part(&[(0.30, 0.40), (0.93, 0.40), (0.90, 0.72), (0.55, 1.0), (0.34, 1.0)]), PAPER);
    can.next().fill(&part(&brim), GOLD);
    can.next().round(c + p(0.0, 0.68) * r, Vec2::splat(r * 0.19), 0x2F6B55);
    can.next().round(c + p(0.0, 0.68) * r, Vec2::splat(r * 0.11), CREAM);
    // What a mayor wears around the neck.
    for i in 0..9 {
        let a = PI + (i as f32 + 0.5) / 9.0 * PI;
        can.round(c + p(a.cos() * 0.56, a.sin() * 0.62 - 1.02) * r, Vec2::splat(r * 0.085), 0xFFDC7A);
    }
}

/// Hit so hard it burns.
fn comet(can: &mut Can, c: Vec2, r: f32) {
    let way = Vec2::from_angle(0.24);
    for (wide, long, color) in [(1.42, 6.6, 0xB9782C), (1.12, 5.4, AMBER), (0.78, 4.0, 0xFFDC7A)] {
        can.next();
        let at = |x: f32, y: f32| c + way.rotate(p(x, y)) * r;
        can.round(c, Vec2::splat(r * wide), color);
        // Tongues of different lengths.
        for (y, t) in [(0.72, 0.62), (0.28, 0.9), (-0.16, 1.0), (-0.62, 0.74)] {
            let half = 0.38 * wide;
            can.fill(&[at(-0.1, y * wide - half), at(-0.1, y * wide + half), at(-long * t, y * wide * 0.7)], color);
        }
    }
    ball(can, c, r);
}

/// The green the club is named after, by moonlight.
fn home(can: &mut Can, c: Vec2, hh: f32) {
    can.next().round(c + p(0.35, 0.34) * hh, Vec2::splat(hh * 0.50), 0xD8C4BE);
    can.next().round(c + p(0.35, 0.34) * hh, Vec2::splat(hh * 0.42), CREAM);
    can.next().round(c + p(0.0, -0.42) * hh, p(1.16, 0.34) * hh, LINE);
    can.next().round(c + p(0.0, -0.40) * hh, p(1.10, 0.28) * hh, 0x4F9478);
    can.next().round(c + p(0.06, -0.36) * hh, p(0.86, 0.17) * hh, LIME);
    can.next().round(c + p(-0.12, -0.36) * hh, p(0.17, 0.05) * hh, LINE);
    let (foot, top) = (c + p(-0.12, -0.36) * hh, c + p(-0.12, 0.84) * hh);
    can.next().fill(&[foot - p(0.09, 0.0), foot + p(0.09, 0.0), top + p(0.09, 0.0), top - p(0.09, 0.0)], LINE);
    let flag = around(&[(0.0, 0.0), (0.74, -0.20), (0.0, -0.46)], |q| top + q * hh);
    can.fill(&grown(&flag, 0.10), LINE);
    can.next().fill(&flag, AMBER);
    can.next().fill(&around(&[(0.0, -0.26), (0.62, -0.23), (0.0, -0.46)], |q| top + q * hh), 0xD0934A);
    ball(can, c + p(0.42, -0.26) * hh, hh * 0.11);
}

/// The building it is on, with lamps so it can be admired all night.
pub fn build(m: &mut Shape) {
    let (w, d, h) = (WIDE - 0.6, 18.0, 8.6);
    super::shops::block(m, (w, d, h), STUCCO, 0x5B4F75);
    let mut art = Shape::new();
    paint(&mut art, w - 0.5, 7.2);
    art.lamplit(0.80);
    m.add(&art, Transform::from_xyz(0.0, 0.75 + 3.6, 0.01));
    for i in 0..5 {
        let x = (i as f32 - 2.0) * w * 0.21;
        m.rod(v(x, h + 0.3, 0.0), v(x, h + 0.9, 1.5), 0.05, 5, LINE);
        m.block_at(x, (h + 0.72, h + 0.92), (0.42, 1.35, 1.75), (0.30, 1.42, 1.68), LINE);
        m.glowing().cube(v(x, h + 0.70, 1.55), v(0.68, 0.06, 0.28), WARM).lit();
    }
    super::shops::on_roof(m, (w, d, h), 5);
}
