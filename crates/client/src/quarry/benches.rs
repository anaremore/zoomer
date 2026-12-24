//! What is on the rock beside the road: conveyors over it, arrows in the bends, and on the ledges what
//! people need who work there. And two things that they have found.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::{HALF_ROAD, quarry::{EDGE, floor}};

use super::{CREAM, DARK, ORANGE, RED, ROAD, ground, rand, there, v};
use crate::{
    art::{Rgb, Shape},
    signs::{self, Corner, Face, write},
    steel::{footing, lattice},
    track::at,
};

const AMBER: Rgb = 0xF2C744;
const TEAL: Rgb = 0x1F9EA3;
const STEEL: Rgb = 0x6E6A7C;
const TIMBER: Rgb = 0x8A5A3C;
const BONE: Rgb = 0xFFF8E4;
/// Freshly brushed rock around what was found in it.
const DUG: Rgb = 0xB98450;
const PALE: Rgb = 0xFBF0D6;
const LAMP: Rgb = 0xFFF2C0;

/// Conveyors, by where they cross: far from anybody in the air, and from what is blown up.
pub const BRIDGES: [(f32, &str, &str); 6] = [
    (222.0, "MIND THE SAND TRAP", "HARD HATS OPTIONAL"),
    (722.0, "CRUSHER AHEAD", "WE MAKE SMALL ONES OUT OF BIG ONES"),
    (1264.0, "GRAVITY WORKS HERE", "IT NEVER TAKES A DAY OFF"),
    (1738.0, "PLEASE REPLACE DIVOTS", "ALL FORTY THOUSAND TONS"),
    (2214.0, "ROCK AND ROLL", "FALLING BALLS NEXT 300 M"),
    (2556.0, "NEARLY AT THE BOTTOM", "SO ARE OUR PRICES"),
];
/// How high above the road they are, and how far they reach.
pub const BELT: f32 = 11.6;
pub const SPAN: (f32, f32) = (-HALF_ROAD - 4.0, EDGE + 2.6);

/// Bends to the right, with rock on the outside, and the parts of them that something else has.
const BENDS: [(f32, f32); 6] = [(235.0, 405.0), (738.0, 908.0), (1298.0, 1469.0), (1721.0, 1892.0), (2202.0, 2372.0), (2545.0, 2715.0)];
const GOLFER: f32 = 318.0;
const MINE: f32 = 822.0;
const SHELLS: f32 = 2292.0;

fn bridge((s, line, small): (f32, &str, &str)) -> Shape {
    let mut m = Shape::new();
    let (a, b) = SPAN;
    let middle = (a + b) / 2.0;
    lattice(&mut m, (a, b), Vec2::new(BELT - 0.9, 0.0), (1.5, 2.4), ORANGE);
    // The belt, between two boards that keep the stones on it.
    m.cube(v(middle, BELT, 0.0), v(b - a, 0.14, 2.2), DARK);
    for z in [-1.22, 1.22] {
        m.cube(v(middle, BELT + 0.22, z), v(b - a + 0.12, 0.62, 0.16), CREAM);
    }
    // On the left it lies on a pier against the rock.
    m.cube(v(-HALF_ROAD - 2.0, (BELT - 1.75) / 2.0, 0.0), v(3.0, BELT - 1.75, 3.6), PALE);
    m.cube(v(-HALF_ROAD - 2.0, BELT - 2.0, 0.0), v(3.4, 0.7, 4.0), DARK);
    for y in [2.5, 5.0, 7.5] {
        m.cube(v(-HALF_ROAD - 2.0, y, 0.0), v(3.06, 0.14, 3.66), 0xDDB982);
    }
    // And on the right on a tower that goes down past the edge.
    {
        let (x, low) = (EDGE + 2.0, -14.0);
        for (dx, dz) in [(-0.8, -1.2), (0.8, -1.2), (-0.8, 1.2), (0.8, 1.2)] {
            m.cube(v(x + dx, (BELT - 1.7 + low) / 2.0, dz), v(0.26, BELT - 1.7 - low, 0.26), ORANGE);
        }
        for i in 0..3 {
            let (y, to) = (i as f32 * 3.2 + 0.3, i as f32 * 3.2 + 3.5);
            for z in [-1.2, 1.2] {
                let way = if i % 2 == 0 { 0.8 } else { -0.8 };
                m.rod(v(x - way, y, z), v(x + way, to, z), 0.09, 4, ORANGE);
            }
        }
        footing(&mut m, v(x, -0.2, 0.0), 1.7, 0.9, CREAM);
    }
    // One wheel at each end that moves it all.
    for x in [a + 0.6, b + 0.2] {
        let mut wheel = Shape::new();
        wheel.lathe(Vec3::ZERO, &[(0.0, -1.0), (0.62, -1.0), (0.62, 1.0), (0.0, 1.0)], 12, |i| if i == 1 { STEEL } else { AMBER });
        m.add(&wheel, Transform::from_xyz(x, BELT - 0.35, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    }
    let c = v(-1.0, BELT - 0.75, 1.42);
    signs::board(&mut m, c, (17.0, 3.2), Corner::Cut(0.4), (0.18, 0.14), CREAM, ORANGE);
    signs::hazard(&mut m, c + v(0.0, 1.18, 0.015), (15.6, 0.42), (DARK, AMBER));
    signs::bolts(&mut m, c + Vec3::Z * 0.015, (16.2, 1.5), 0.12, DARK);
    write(&mut m, Face::Stencil, line, c + v(0.0, 0.18, 0.02), 1.75, 14.6, CREAM);
    write(&mut m, Face::Stencil, small, c + v(0.0, -1.02, 0.02), 0.72, 14.0, DARK);
    let mut all = Shape::new();
    all.add(&m, there(0.0, 0.0, s));
    all
}

/// Arrows on the rock where the road turns away from it.
fn arrows((from, to): (f32, f32)) -> Shape {
    let mut m = Shape::new();
    let mut s = from + 6.0;
    while s < to - 6.0 {
        let taken = [(GOLFER, 23.0), (MINE, 11.0), (SHELLS, 14.0)].iter().any(|(at, half)| (s - at).abs() < *half);
        if !taken {
            let mut it = Shape::new();
            let c = v(0.0, 2.7, 0.16);
            for x in [-0.85, 0.85] {
                it.cube(v(x, 1.3, 0.02), v(0.2, 3.4, 0.16), DARK);
            }
            signs::board(&mut it, c, (3.1, 2.5), Corner::Cut(0.3), (0.12, 0.12), AMBER, DARK);
            for x in [-0.95, 0.25] {
                let p = |dx: f32, dy: f32| c + v(x + dx, dy, 0.02);
                it.quad(p(0.0, -0.95), p(0.52, -0.95), p(1.05, 0.0), p(0.53, 0.0), AMBER);
                it.quad(p(0.53, 0.0), p(1.05, 0.0), p(0.52, 0.95), p(0.0, 0.95), AMBER);
            }
            m.add(&it, against(s));
        }
        s += 20.0;
    }
    m
}

/// With its back to the rock on the left, at the foot of it.
fn against(s: f32) -> Transform {
    there(-HALF_ROAD - 0.38, 0.0, s) * Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2))
}

/// Paints on the lowest face of the rock, as if it were a wall: along the road from `s`, and up.
struct Rock<'a> {
    m: &'a mut Shape,
    s: f32,
    /// How far in front of the rock.
    out: f32,
}

impl Rock<'_> {
    fn p(&self, (u, y): (f32, f32)) -> Vec3 {
        at(ROAD, ground::LEFT - y * 0.1 + self.out, y, self.s + u)
    }

    /// A band along a line, as wide at each point as it says.
    fn band(&mut self, line: &[(f32, f32, f32)], color: Rgb) {
        // Rounded, as nothing that has lived has corners.
        let n = line.len() as i32;
        let get = |i: i32| { let p = line[i.clamp(0, n - 1) as usize]; Vec3::new(p.0, p.1, p.2) };
        let mut smooth = vec![];
        for i in 0..n - 1 {
            for k in 0..4 {
                smooth.push(through([get(i - 1), get(i), get(i + 1), get(i + 2)], k as f32 / 4.0));
            }
        }
        smooth.push(get(n - 1));
        let side = |i: usize| {
            let way = (smooth[(i + 1).min(smooth.len() - 1)] - smooth[i.saturating_sub(1)]).truncate().normalize_or(Vec2::X);
            let (c, off) = (smooth[i].truncate(), way.perp() * smooth[i].z / 2.0);
            [c + off, c - off].map(|p| self.p((p.x, p.y)))
        };
        let edges: Vec<[Vec3; 2]> = (0..smooth.len()).map(side).collect();
        for two in edges.windows(2) {
            self.m.quad(two[0][1], two[1][1], two[1][0], two[0][0], color);
        }
    }

    fn round(&mut self, (u, y): (f32, f32), (wide, high): (f32, f32), wild: f32, color: Rgb) {
        let n = 28;
        let p = |i: usize| {
            let a = (i % n) as f32 / n as f32 * TAU;
            let r = 1.0 + wild * ((a * 3.0).sin() * 0.6 + (a * 7.0 + 1.0).sin() * 0.4);
            self.p((u + a.cos() * wide * r, y + a.sin() * high * r))
        };
        let ring: Vec<Vec3> = (0..=n).map(p).collect();
        // Rings from the middle out, so that it follows the bend.
        let c = self.p((u, y));
        for two in ring.windows(2) {
            self.m.tri(c, two[0], two[1], color);
        }
    }
}

/// A smooth line through points: where it is between the middle two.
fn through([a, b, c, d]: [Vec3; 4], t: f32) -> Vec3 {
    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
}

/// Whoever this was, it had a swing.
fn golfer() -> Shape {
    let mut m = Shape::new();
    let mut rock = Rock { m: &mut m, s: GOLFER - 11.5, out: 0.10 };
    // Dug out down to a darker layer.
    rock.band(&[(-1.0, 4.4, 1.6), (3.0, 4.6, 3.6), (8.0, 4.6, 7.4), (13.0, 5.2, 7.8), (18.0, 5.4, 8.0), (22.5, 4.8, 7.2), (24.0, 4.6, 5.0)], DUG);
    rock.out = 0.19;
    // Tail, back and neck, then the head.
    rock.band(&[(0.0, 4.2, 0.10), (3.0, 4.3, 0.28), (6.0, 5.1, 0.46), (9.0, 6.1, 0.62), (12.0, 6.5, 0.62), (14.4, 6.6, 0.52), (16.0, 7.4, 0.46), (17.2, 8.1, 0.44)], BONE);
    for i in 0..6 {
        let (u, y) = (8.8 + i as f32 * 0.95, 6.0 + i as f32 * 0.09);
        let long = [1.7, 2.3, 2.7, 2.8, 2.5, 1.9][i as usize];
        rock.band(&[(u, y, 0.30), (u + 0.55, y - long * 0.5, 0.27), (u + 0.25, y - long, 0.18)], BONE);
    }
    // Legs, with a good stance.
    rock.band(&[(7.6, 5.6, 0.62), (9.0, 3.9, 0.44), (7.7, 2.4, 0.36), (8.2, 1.5, 0.32), (9.6, 1.4, 0.30)], BONE);
    rock.band(&[(7.2, 5.5, 0.62), (6.6, 3.8, 0.44), (5.0, 2.7, 0.36), (5.0, 1.6, 0.32), (6.3, 1.4, 0.30)], BONE);
    // An arm that was always said to be too short for this.
    rock.band(&[(14.2, 6.1, 0.34), (14.9, 5.0, 0.28), (16.4, 5.0, 0.24)], BONE);
    rock.round((18.5, 8.0), (1.55, 0.80), 0.05, BONE);
    rock.band(&[(17.4, 7.5, 0.35), (18.8, 6.95, 0.38), (20.1, 7.15, 0.24)], BONE);
    rock.band(&[(19.4, 7.95, 0.75), (20.6, 7.75, 0.55)], BONE);
    rock.out = 0.26;
    rock.round((18.2, 8.2), (0.32, 0.30), 0.0, DUG);
    rock.round((20.2, 7.95), (0.14, 0.12), 0.0, DUG);
    rock.band(&[(16.1, 5.5, 0.26), (17.6, 4.0, 0.22), (19.9, 1.9, 0.20)], 0x8E7F92);
    rock.band(&[(19.7, 1.95, 0.55), (20.4, 1.55, 0.75), (21.0, 1.60, 0.55)], 0x8E7F92);
    rock.round((22.5, 1.75), (0.42, 0.42), 0.0, BONE);
    let mut sign = Shape::new();
    let c = v(0.0, 2.6, 0.16);
    for x in [-1.9, 1.9] {
        sign.cube(v(x, 1.2, 0.0), v(0.2, 3.2, 0.16), DARK);
    }
    signs::board(&mut sign, c, (6.2, 2.6), Corner::Cut(0.3), (0.12, 0.12), CREAM, TEAL);
    write(&mut sign, Face::Stencil, "EARLY GOLFER", c + v(0.0, 0.5, 0.02), 1.15, 5.4, CREAM);
    write(&mut sign, Face::Stencil, "STILL WAITING FOR ITS TURN", c + v(0.0, -0.55, 0.02), 0.7, 5.4, CREAM);
    m.add(&sign, against(GOLFER - 18.0));
    m
}

/// Shells as large as cars. One of them is a ball.
fn shells() -> Shape {
    let mut m = Shape::new();
    for (i, (u, y, r)) in [(-7.0, 5.0, 3.6), (0.6, 7.2, 2.1), (3.0, 2.9, 1.9), (9.0, 5.0, 2.9)].into_iter().enumerate() {
        let mut rock = Rock { m: &mut m, s: SHELLS + u, out: 0.10 };
        rock.round((0.0, y), (r * 1.16, r * 1.13), 0.06, DUG);
        rock.out = 0.18;
        if i == 3 {
            rock.round((0.0, y), (r * 0.9, r * 0.9), 0.0, BONE);
            rock.out = 0.25;
            for k in 0..26 {
                let (a, d) = (k as f32 * 2.4, r * 0.155 * (k as f32).sqrt());
                rock.round((a.cos() * d, y + a.sin() * d), (r * 0.055, r * 0.055), 0.0, 0xD9C3A0);
            }
            continue;
        }
        let turns = 2.6;
        let line: Vec<(f32, f32, f32)> = (0..=30).map(|k| {
            let t = k as f32 / 30.0;
            let (a, d) = (t * turns * TAU + i as f32, r * (0.06 + 0.80 * t.powf(1.25)));
            (a.cos() * d, y + a.sin() * d, r * (0.07 + 0.22 * t))
        }).collect();
        rock.band(&line, BONE);
    }
    m
}

/// A way into the rock that nobody has come back from without a bucket of balls.
fn mine() -> Shape {
    let mut m = Shape::new();
    let mut it = Shape::new();
    // As dark as it gets, with lamps that go on into the distance.
    it.quad(v(-3.3, -0.4, 0.06), v(3.3, -0.4, 0.06), v(3.0, 5.4, 0.06), v(-3.0, 5.4, 0.06), 0x2B2438);
    it.glowing();
    for k in 0..4 {
        let near = 1.0 / (1.0 + k as f32 * 0.8);
        for side in [-1.0, 1.0] {
            it.cube(v(side * near * 2.2, 2.0 + near * 2.2, 0.09), v(near * 0.5, near * 0.26, 0.05), 0xFFD98A);
        }
    }
    it.lit();
    for side in [-1.0, 1.0] {
        it.block_at(side * 3.4, (-0.4, 5.6), (0.42, -0.4, 0.62), (0.36, -0.4, 0.56), TIMBER);
        it.rod(v(side * 3.1, 3.9, 0.3), v(side * 1.7, 5.4, 0.3), 0.2, 5, TIMBER);
    }
    it.cube(v(0.0, 5.85, 0.14), v(8.4, 0.75, 1.0), TIMBER);
    let c = v(0.0, 7.1, 0.3);
    signs::board(&mut it, c, (8.4, 1.9), Corner::Cut(0.3), (0.16, 0.12), TIMBER, CREAM);
    write(&mut it, Face::Stencil, "LOST BALL MINE", c + v(0.0, 0.0, 0.02), 1.7, 7.5, RED);
    for x in [-3.4, 3.4] {
        it.rod(v(x, 6.0, 0.2), v(x, 6.4, 0.2), 0.12, 5, DARK);
    }
    // A wagon that has been in there.
    it.block_at(5.7, (0.45, 1.6), (0.95, -0.1, 0.66), (1.35, -0.3, 0.72), TEAL);
    for x in [5.1, 6.3] {
        it.wheel(v(x, 0.35, 0.55), 0.34, 0.16, STEEL);
    }
    for k in 0..13 {
        let r = |n: i32| rand(k, n + 400);
        it.sphere(v(4.75 + (k % 7) as f32 * 0.32, 1.62 + (k / 7) as f32 * 0.24 + r(1) * 0.08, 0.02 + r(2) * 0.46), Vec3::splat(0.2), (5, 8), |_, _| 0xFFFBF0);
    }
    m.add(&it, against(MINE));
    m
}

/// A place on one of the ledges above the road: the edge that one sees, which way the rock is, and how much room there is.
struct Spot {
    place: Transform,
    deep: f32,
}

/// The ledges at a distance along the road, from the lowest one up. Things there look at the road.
fn spots(ledges: &ground::Ledges, s: f32) -> Vec<Spot> {
    let look = there(0.0, 0.0, s).rotation * Quat::from_rotation_y(FRAC_PI_2);
    ledges.left(s).into_iter().map(|(edge, back)| Spot { place: Transform::from_translation(edge).with_rotation(look), deep: edge.distance(back) }).collect()
}

/// Somewhere to change, to eat and to keep things. Long along x, with its front at z = 0.
fn hut(color: Rgb, words: &str, seed: i32, lit: bool) -> Shape {
    let mut m = Shape::new();
    let (w, h, d) = (3.9, 2.7, 2.5);
    m.cube(v(0.0, h / 2.0 + 0.2, -d / 2.0), v(w * 2.0, h, d), color);
    m.cube(v(0.0, 0.1, -d / 2.0), v(w * 2.0 - 0.3, 0.3, d - 0.3), DARK);
    m.cube(v(0.0, h + 0.27, -d / 2.0), v(w * 2.0 + 0.3, 0.16, d + 0.3), CREAM);
    for x in [-w, w] {
        m.cube(v(x, h / 2.0 + 0.18, 0.0), v(0.24, h, 0.24), DARK);
    }
    if lit {
        // Two windows and a door, and somebody is in.
        for x in [-2.6, -0.6] {
            m.cube(v(x, 1.75, 0.04), v(1.5, 1.05, 0.12), CREAM);
            m.glowing().cube(v(x, 1.75, 0.09), v(1.24, 0.80, 0.08), 0xFFDF9A).lit();
        }
        m.cube(v(1.7, 1.3, 0.04), v(1.1, 2.1, 0.12), DARK);
        write(&mut m, Face::Stencil, words, v(-1.0, 0.72, 0.03), 0.62, 5.0, CREAM);
        m.block_at(0.0, (h + 0.35, h + 0.9), (0.5, -d + 0.4, -d + 1.2), (0.4, -d + 0.5, -d + 1.1), STEEL);
    } else {
        for i in 0..6 {
            m.cube(v(-3.2 + i as f32 * 1.28, 1.0 + 1.9, 0.03), v(0.5, 0.12, 0.1), DARK);
        }
        write(&mut m, Face::Stencil, words, v(0.0, 1.45, 0.03), 1.25, 6.8, if seed % 3 == 2 { DARK } else { CREAM });
    }
    m
}

/// Light for the early shift, on a mast.
fn light() -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 0.5, 0.0), v(1.7, 1.0, 1.1), AMBER);
    m.rod(v(0.0, 0.9, 0.0), v(0.0, 7.2, 0.0), 0.13, 6, DARK);
    m.cube(v(0.0, 7.2, 0.0), v(2.6, 0.16, 0.2), DARK);
    for (x, y) in [(-0.8, 7.7), (0.8, 7.7), (-0.8, 6.75), (0.8, 6.75)] {
        m.cube(v(x, y, 0.1), v(1.1, 0.72, 0.3), DARK);
        m.glowing().cube(v(x, y, 0.27), v(0.9, 0.54, 0.06), LAMP).lit();
    }
    m
}

/// Stones go in at the top, and smaller ones come out over the edge.
fn crusher() -> Shape {
    let mut m = Shape::new();
    for (x, z) in [(-2.0, -0.6), (2.0, -0.6), (-2.0, -3.4), (2.0, -3.4)] {
        m.cube(v(x, 1.9, z), v(0.4, 3.8, 0.4), DARK);
    }
    for z in [-0.6, -3.4] {
        m.rod(v(-2.0, 0.3, z), v(2.0, 3.5, z), 0.12, 4, DARK);
        m.rod(v(2.0, 0.3, z), v(-2.0, 3.5, z), 0.12, 4, DARK);
    }
    m.block((3.7, 5.0), (1.3, -2.9, -1.1), (2.6, -3.9, -0.1), STEEL);
    m.block((5.0, 6.6), (2.6, -3.9, -0.1), (3.2, -4.4, 0.4), ORANGE);
    m.block((6.6, 6.9), (3.4, -4.6, 0.6), (3.4, -4.6, 0.6), DARK);
    for i in 0..7 {
        let r = |k: i32| rand(i, k + 500);
        m.blob(v((r(1) - 0.5) * 4.4, 7.0, -2.0 + (r(2) - 0.5) * 3.0), Vec3::splat(0.6 + r(3) * 0.4), 0.5, i, [PALE, 0xDDB982][i as usize % 2]);
    }
    // The chute.
    let mut chute = Shape::new();
    chute.cube(Vec3::ZERO, v(1.6, 0.16, 4.4), STEEL);
    for x in [-0.8, 0.8] {
        chute.cube(v(x, 0.3, 0.0), v(0.14, 0.7, 4.5), ORANGE);
    }
    m.add(&chute, Transform::from_xyz(0.0, 2.7, 0.9).with_rotation(Quat::from_rotation_x(0.62)));
    let mut name = Shape::new();
    write(&mut name, Face::Stencil, "PAR BREAKER", Vec3::ZERO, 0.95, 5.0, CREAM);
    m.add(&name, Transform::from_xyz(0.0, 5.8, 0.19).with_rotation(Quat::from_rotation_x(0.303)));
    m
}

/// Cut blocks, ready to go.
fn blocks(seed: i32) -> Shape {
    let mut m = Shape::new();
    for (i, (x, y)) in [(-2.7, 0.0), (0.1, 0.0), (2.9, 0.0), (-1.3, 1.72), (1.6, 1.72)].into_iter().enumerate() {
        if i == 4 && seed % 2 == 0 {
            continue;
        }
        let r = rand(seed, i as i32 + 600);
        m.cube(v(x + r * 0.2, y + 0.9, -1.3 - r * 0.3), v(2.6, 1.6, 2.0), [PALE, 0xEFD5A2, 0xE0BC82][(i + seed as usize) % 3]);
    }
    m
}

/// Heaps of what has come loose.
fn rubble(seed: i32) -> Shape {
    let mut m = Shape::new();
    for i in 0..5 {
        let r = |k: i32| rand(seed * 9 + i, k + 700);
        m.blob(v((i as f32 - 2.0) * 1.5, 0.3, -1.2 - r(2) * 1.2), v(1.0 + r(3) * 0.7, 0.7 + r(4) * 0.7, 0.9 + r(5) * 0.4), 0.55, seed + i, [PALE, 0xDDB982, 0xC99B62][(r(6) * 2.99) as usize]);
    }
    m
}

/// A pipe on posts along the foot of the rock, that brings the water up from the pond.
fn pipe(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    let count = ((to - from) / 7.5).round() as i32;
    let p = |i: i32, y: f32| {
        let s = from + (to - from) * i as f32 / count as f32;
        at(ROAD, -HALF_ROAD - 0.35, floor(-HALF_ROAD + 0.1, s) + y, s)
    };
    for i in 0..count {
        m.rod(p(i, 3.7), p(i + 1, 3.7), 0.30, 9, TEAL);
    }
    for i in 0..=count {
        let s = from + (to - from) * i as f32 / count as f32;
        let mut it = Shape::new();
        it.cube(v(0.0, 2.1, -0.05), v(0.36, 5.0, 0.36), TIMBER);
        it.cube(v(0.0, 3.7, 0.0), v(0.34, 0.86, 0.86), ORANGE);
        m.add(&it, there(-HALF_ROAD - 0.35, floor(-HALF_ROAD + 0.1, s), s) * Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2)));
    }
    m
}

/// How deep one is by now, for those who want to know.
fn level(i: usize, s: f32) -> Shape {
    let mut it = Shape::new();
    let c = v(0.0, 4.2, 0.3);
    for x in [-1.7, 1.7] {
        it.cube(v(x, 2.0, 0.1), v(0.24, 4.6, 0.2), DARK);
    }
    signs::board(&mut it, c, (5.6, 2.9), Corner::Cut(0.35), (0.14, 0.12), CREAM, TEAL);
    write(&mut it, Face::Stencil, &format!("LEVEL {}", i + 1), c + v(0.0, 0.62, 0.02), 1.0, 4.8, CREAM);
    write(&mut it, Face::Stencil, &format!("-{:.0} M", -ROAD.elevation(s)), c + v(0.0, -0.55, 0.02), 1.6, 4.8, AMBER);
    let mut m = Shape::new();
    m.add(&it, there(-HALF_ROAD - 0.32, floor(-HALF_ROAD + 0.1, s), s) * Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2)));
    m
}

/// What stands on the ledges along a part of the road.
fn above(ledges: &ground::Ledges, from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    // The rock keeps its shape for 15 m at a time, so there is one place in each.
    let mut i = (from / 15.0).ceil() as i32;
    while (i as f32 + 0.5) * 15.0 < to {
        let (one, s) = (i, (i as f32 + 0.5) * 15.0);
        i += 1;
        if diggers().any(|d| (d.0 - s).abs() < 12.0) || BRIDGES.iter().any(|b| (b.0 - s).abs() < 9.0) {
            continue;
        }
        for (k, spot) in spots(ledges, s).into_iter().enumerate().take(4) {
            let r = |n: i32| rand(one * 5 + k as i32, n + 800);
            // Fewer the higher up, where nobody looks at 200 km/h.
            if spot.deep < 3.0 || r(1) > [0.62, 0.42, 0.34, 0.25][k] {
                continue;
            }
            let seed = one + k as i32 * 3;
            let tall = spot.deep > 4.6;
            let it = match (r(2) * 10.0) as i32 {
                0..=2 => {
                    let (color, words) = [(TEAL, "SPARE DIVOTS"), (ORANGE, "TEA, NOT TNT"), (CREAM, "LOST BALLS"), (RED, "FOUND BALLS")][(r(3) * 3.99) as usize];
                    hut(color, words, if color == CREAM { 2 } else { 0 }, false)
                }
                3 => hut([TEAL, 0x5C8FB8][seed as usize % 2], "THE 19TH LEDGE", seed, true),
                4..=5 => light(),
                6 if tall => crusher(),
                6..=7 => blocks(seed),
                _ => rubble(seed),
            };
            m.add(&it, spot.place * Transform::from_xyz((r(4) - 0.5) * 3.0, 0.0, -0.5 - (spot.deep - 3.0).min(1.0) * 0.5));
        }
    }
    m
}

/// Excavators at work on a ledge: how far along the road, on which one from below, and how they are turned.
fn diggers() -> impl Iterator<Item = (f32, usize, f32)> {
    [(382.5, 0, 0.5), (787.5, 1, -0.4), (1342.5, 0, 0.3), (1762.5, 1, 0.6), (2242.5, 0, -0.5), (2662.5, 0, 0.4), (2947.5, 1, 0.2)].into_iter()
}

/// Where those stand.
pub fn dug() -> Vec<Transform> {
    let ledges = ground::Ledges::new();
    let found = diggers().filter_map(|(s, which, turn)| {
        let spot = spots(&ledges, s).into_iter().filter(|spot| spot.deep > 3.4).nth(which)?;
        // Forward is where the arm reaches: over the edge and along it.
        Some(spot.place * Transform::from_xyz(0.0, 0.0, -spot.deep / 2.0).with_rotation(Quat::from_rotation_y(PI - 0.9 * turn.signum() - turn)))
    });
    found.collect()
}

pub fn build() -> Vec<Box<dyn FnOnce() -> Shape + Send>> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = Vec::new();
    for it in BRIDGES {
        jobs.push(Box::new(move || bridge(it)));
    }
    for it in BENDS {
        jobs.push(Box::new(move || arrows(it)));
    }
    jobs.push(Box::new(golfer));
    jobs.push(Box::new(shells));
    jobs.push(Box::new(mine));
    for (from, to) in [(126.0, 208.0), (604.0, 700.0), (1156.0, 1246.0), (1640.0, 1700.0), (2098.0, 2172.0), (2292.0, 2367.0), (2480.0, 2540.0), (2890.0, 3050.0)] {
        jobs.push(Box::new(move || pipe(from, to)));
    }
    for (i, s) in [(1, 424.0), (2, 948.0), (3, 1476.0), (4, 1898.0), (5, 2380.0), (6, 2720.0)] {
        jobs.push(Box::new(move || level(i, s)));
    }
    for i in 0..21 {
        let from = i as f32 * 150.0 - 60.0;
        jobs.push(Box::new(move || above(&ground::Ledges::new(), from, from + 150.0)));
    }
    jobs
}
