//! How Divot Downs looks: a Saturday night under floodlights, on an old golf course that lost most of its grass. Somebody
//! took one swing with an iron as high as a house, and left it there. That is the one star. What the lamps reach is a pool
//! with an edge, and around it everything is the blue of the last light. See `LAWN` and `DIM`: the night is in the colors,
//! and the palette only has one light, as if it were day.

use bevy::prelude::*;
use sim::{HALF_ROAD, Road, dirt::{BENDS, FORK, HALF, LAP, SHORT, TWISTS}};

use super::{THICK, TOP, hill};
use crate::{
    art::{Palette, Rgb, Shape, scatter, tone},
    courses::CourseLook,
    crowd::{Seat, Way, beside},
    people::folk::{COUNTRY, clad},
    signs::Face,
    track::{at, facing},
};

const ROAD: Road = Road::DivotDowns;

pub const PACKED: [Rgb; 2] = [0x5E4136, 0x64463A];
pub const LOOSE: [Rgb; 2] = [0x85603F, 0x8B6645];
/// Cream, and the blue of the evening. Lamps, the roof of the stand and nothing else are yellow.
pub const WALL: [Rgb; 2] = [0xF4E9CF, 0x21505C];
/// Mown in stripes across the straights, which say how fast one goes.
pub const LAWN: [Rgb; 2] = [0x568A50, 0x6FA25A];
/// Where the light ends, and the night behind that.
const DIM: Rgb = 0x2F5E50;
const DARK: Rgb = 0x1A3F45;
const ROOF: [Rgb; 2] = [0xE9B23C, 0xF4E9CF];
const STEEL: [Rgb; 3] = [0xE2E8E6, 0xB4C4C6, 0x6E8A92];
const LAMP: Rgb = 0xFFF6D8;
/// What flies off it, see `dirt::flies`.
pub const FLIES: (Rgb, Rgb) = (0xC9A484, 0x4A3228);

/// From the middle of the oval to where the light ends, and to where the night begins, which lies a little lower.
const REACH: (f32, f32) = (37.0, 46.0);
const LOW: f32 = -0.6;
/// How wide a stripe is, and how fine its ends are.
const STRIPE: f32 = 8.0;
const CUT: usize = 4;

/// The lawn in the light, all of it in one sheet that lies under the track, and the dark fields around.
pub fn field() -> Shape {
    let mut m = Shape::new();
    const ROUND: usize = 160;
    let around = |x: f32| -> Vec<Vec3> { (0..=ROUND).map(|i| at(ROAD, x, 0.0, (i % ROUND) as f32 * LAP / ROUND as f32)).collect() };
    let (edge, end) = (around(REACH.0), around(REACH.1));
    let (near, far) = edge.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.z), b.max(p.z)));
    // From the left edge to the right one.
    let wide = |z: f32| {
        let mut ends = (f32::MAX, f32::MIN);
        for p in edge.windows(2).filter(|p| (p[0].z - z) * (p[1].z - z) <= 0.0) {
            let x = if (p[1].z - p[0].z).abs() < 1e-4 { p[0].x } else { p[0].x + (p[1].x - p[0].x) * (z - p[0].z) / (p[1].z - p[0].z) };
            ends = (ends.0.min(x), ends.1.max(x));
        }
        ends
    };
    let rows = ((far - near) / STRIPE * CUT as f32).ceil() as usize;
    for i in 0..rows {
        let [a, b] = [i, i + 1].map(|i| near + (far - near) * (i as f32 / rows as f32).clamp(0.0001, 0.9999));
        let (wa, wb) = (wide(a), wide(b));
        let p = |x: f32, z: f32| Vec3::new(x, -0.05, z);
        m.quad(p(wb.0, b), p(wb.1, b), p(wa.1, a), p(wa.0, a), LAWN[i / CUT % 2]);
    }
    for i in 0..ROUND {
        let (a, b) = (edge[i] - Vec3::Y * 0.05, edge[i + 1] - Vec3::Y * 0.05);
        m.quad(a, end[i] + Vec3::Y * (LOW - 0.02), end[i + 1] + Vec3::Y * (LOW - 0.02), b, DIM);
    }
    let (low, high) = end.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(*p), high.max(*p)));
    m.floor((low.x - 2600.0, high.x + 2600.0), (low.z - 2600.0, high.z + 2600.0), LOW, DARK);
    m.as_ground();
    m
}

fn stands(m: &mut Shape, shape: &Shape, x: f32, s: f32, turned: f32) {
    m.add(shape, Transform::from_translation(at(ROAD, x, 0.0, s)).with_rotation(facing(ROAD, s, turned)));
}

/// The arrows before each turn, and the one board that says what the way through the middle is called.
pub fn signs(way: Road) -> Shape {
    let mut m = Shape::new();
    let left = hill::arrows(false, WALL[1], STEEL[2]);
    for turn in BENDS {
        // In the Short Game the end of the first turn and all of the second are closed.
        for i in 0..if way == ROAD { 6 } else if turn == BENDS[0] { 5 } else { 0 } {
            let s = turn.0 + 30.0 + i as f32 * 28.0;
            let high = ROAD.floor(HALF_ROAD, s);
            m.add(&left, Transform::from_translation(at(ROAD, HALF_ROAD + 1.8, high, s)).with_rotation(facing(ROAD, s, -0.5)));
        }
    }
    for i in 0..5 {
        stands(&mut m, &left, HALF + 6.0, SHORT + FORK + TWISTS[2].0 + 8.0 + i as f32 * 26.0, -0.5);
    }
    if way == ROAD {
        return m;
    }
    // Beside the way through the middle, for whoever turns into it.
    let mut name = Shape::new();
    for x in [-2.6, 2.6] {
        name.rod(Vec3::new(x, -0.3, -0.14), Vec3::new(x, 3.0, -0.14), 0.12, 8, STEEL[2]);
    }
    // Its face is away from the light, and has to be read.
    name.indoors();
    name.cube(Vec3::Y * 3.1, Vec3::new(7.4, 2.0, 0.16), WALL[0]);
    name.lit();
    let mut word = Shape::new();
    crate::lettering::letters_in(&mut word, Face::Slab, "SHORT GAME", 0.95, WALL[1]);
    name.add(&word, Transform::from_xyz(0.55, 3.1, 0.11));
    for y in [-1.0, 1.0] {
        name.rod(Vec3::new(-3.25, 3.1, 0.12), Vec3::new(-2.75, 3.1 + y * 0.5, 0.12), 0.1, 4, WALL[1]);
    }
    stands(&mut m, &name, HALF + 5.0, SHORT + FORK + TWISTS[0].1 + 6.0, 0.0);
    m
}

/// Where the iron stands: inside of the first turn, left of the arch for whoever waits at the start.
const CLUB: (f32, f32) = (-62.0, 66.0);
const SIZE: f32 = 1.35;

/// An iron, from its heel to its toe and back along the top: as seen from the front, in meters.
const HEAD: [(f32, f32); 14] = [
    (-0.5, 0.9), (0.6, -0.2), (2.6, -0.7), (5.0, -0.8), (7.3, -0.4), (9.0, 0.7), (9.9, 2.5), (10.0, 4.5), (9.4, 5.8), (8.4, 6.1),
    (5.6, 4.7), (3.0, 3.4), (1.3, 2.8), (-0.3, 3.4),
];

pub fn club() -> Shape {
    let mut iron = Shape::new();
    let middle = Vec2::new(4.9, 1.9);
    // Thick at the bottom, as irons are.
    let back = |y: f32| -0.35 - 1.1 * (1.0 - (y / 5.0).clamp(0.0, 1.0));
    for i in 0..HEAD.len() {
        let [a, b] = [i, i + 1].map(|i| Vec2::from(HEAD[i % HEAD.len()]));
        let (ia, ib) = (middle + (a - middle) * 0.76, middle + (b - middle) * 0.76);
        let front = |p: Vec2| p.extend(0.35);
        let behind = |p: Vec2, of: Vec2| p.extend(back(of.y));
        iron.tri(front(middle), front(a), front(b), STEEL[0]);
        iron.quad(front(b), front(a), behind(a, a), behind(b, b), STEEL[1]);
        // Hollow at the back, with a rim around it.
        iron.quad(behind(b, b), behind(a, a), behind(ia, a), behind(ib, b), STEEL[0]);
        iron.quad(behind(ib, b), behind(ia, a), ia.extend(0.0), ib.extend(0.0), STEEL[2]);
        iron.tri(middle.extend(0.0), ib.extend(0.0), ia.extend(0.0), STEEL[1]);
    }
    for (i, from) in [3.0, 2.8, 2.8, 2.9, 3.7].into_iter().enumerate() {
        let y = 0.5 + i as f32 * 0.66;
        iron.cube(Vec3::new((from + 8.2) / 2.0, y, 0.37), Vec3::new(8.2 - from, 0.2, 0.08), STEEL[2]);
    }
    // The shaft leans as it does when somebody swings it, and gets thinner in steps.
    let (foot, way) = (Vec3::new(0.35, 1.6, -0.15), Vec3::new(-0.44, 0.90, 0.0).normalize());
    let on = |far: f32| foot + way * far;
    iron.bar(on(-0.6), on(3.2), 0.85, 16, STEEL[1]).bar(on(3.2), on(4.0), 0.72, 16, WALL[1]);
    for i in 0..5 {
        let (from, thick) = (4.0 + i as f32 * 3.2, 0.44 + i as f32 * 0.025);
        iron.bar(on(from), on(from + 3.2), thick, 14, STEEL[0]).bar(on(from + 2.95), on(from + 3.25), thick + 0.07, 14, STEEL[1]);
    }
    iron.bar(on(20.0), on(28.4), 0.80, 16, WALL[1]).bar(on(28.4), on(28.9), 0.95, 16, ROOF[0]);
    for i in 0..7 {
        iron.bar(on(20.6 + i as f32 * 1.1), on(20.95 + i as f32 * 1.1), 0.88, 16, STEEL[2]);
    }
    let mut m = Shape::new();
    let place = Transform::from_translation(at(ROAD, CLUB.0, -0.6, CLUB.1)).with_rotation(facing(ROAD, CLUB.1, 0.35)).with_scale(Vec3::splat(SIZE));
    m.add(&iron, place * Transform::from_rotation(Quat::from_rotation_x(-0.20)));
    // The earth it went into, and the divot itself, which lies ahead of it.
    for i in 0..13 {
        let r = |k: i32| scatter(i, 300 + k);
        let p = Vec3::new(-0.6 + i as f32 * 0.9, 0.35, if i % 2 == 0 { 1.5 } else { -2.0 } + r(1) * 0.7);
        m.blob(place.transform_point(p), SIZE * Vec3::new(1.2 + r(2), 0.9 + r(3) * 0.6, 1.1 + r(4) * 0.6), 0.25, i, LOOSE[i as usize % 2]);
    }
    let sod = place.transform_point(Vec3::new(4.5, 0.9, -8.5));
    m.blob(sod, Vec3::new(3.4, 0.9, 2.3), 0.2, 41, PACKED[0]);
    m.blob(sod + Vec3::Y * 0.55, Vec3::new(3.5, 0.7, 2.4), 0.2, 41, LAWN[1]);
    m
}

/// The stand: where it is across and along the track, and its steps.
const STAND: (f32, f32) = (HALF_ROAD + 5.5, 34.0);
const LONG: f32 = 56.0;
const STEPS: usize = 6;
const DEEP: f32 = 1.5;
const RISE: f32 = 0.75;
const FIRST: f32 = 1.3;

pub fn stand() -> Shape {
    let mut it = Shape::new();
    let half = LONG / 2.0;
    let back = STEPS as f32 * DEEP;
    for i in 0..STEPS {
        let (x, high) = (i as f32 * DEEP, FIRST + i as f32 * RISE);
        it.cube(Vec3::new(x + DEEP / 2.0, high / 2.0 - 0.2, 0.0), Vec3::new(DEEP, high + 0.4, LONG), [0x7E9A9A, 0x8AA5A3][i % 2]);
    }
    let top = FIRST + (STEPS - 1) as f32 * RISE;
    it.cube(Vec3::new(-0.15, 1.1, 0.0), Vec3::new(0.3, 2.6, LONG + 0.6), WALL[1]);
    it.cube(Vec3::new(-0.15, 2.48, 0.0), Vec3::new(0.42, 0.16, LONG + 0.8), WALL[0]);
    it.cube(Vec3::new(back + 0.15, (top + 1.4) / 2.0 - 0.2, 0.0), Vec3::new(0.3, top + 1.8, LONG + 0.6), WALL[1]);
    // The roof hangs out over the front row, and is open to the track.
    let (low, high) = (Vec2::new(back + 1.0, top + 4.0), Vec2::new(-2.2, top + 6.6));
    let bays = 14;
    for i in 0..bays {
        let [a, b] = [i, i + 1].map(|i| -half - 0.6 + (LONG + 1.2) * i as f32 / bays as f32);
        let p = |q: Vec2, y: f32, z: f32| Vec3::new(q.x, q.y + y, z);
        let color = ROOF[i % 2];
        it.quad(p(high, 0.0, a), p(high, 0.0, b), p(low, 0.0, b), p(low, 0.0, a), color);
        it.quad(p(high, -0.3, b), p(high, -0.3, a), p(low, -0.3, a), p(low, -0.3, b), color);
        // A hem along the front.
        it.quad(p(high, -0.9, a), p(high, -0.9, b), p(high, 0.0, b), p(high, 0.0, a), color);
        it.quad(p(high, -0.9, b), p(high, -0.9, a), p(high + Vec2::X * 0.1, -0.2, a), p(high + Vec2::X * 0.1, -0.2, b), color);
        it.quad(p(low, -0.3, b), p(low, -0.3, a), p(low, 0.0, a), p(low, 0.0, b), color);
    }
    for z in [-half - 0.6, half + 0.6] {
        let q = [low, high].map(|q| Vec3::new(q.x, q.y, z));
        let down = Vec3::Y * 0.3;
        if z > 0.0 { it.quad(q[1] - down, q[0] - down, q[0], q[1], WALL[1]) } else { it.quad(q[0] - down, q[1] - down, q[1], q[0], WALL[1]) };
    }
    for i in 0..5 {
        let z = -half + LONG * i as f32 / 4.0;
        let (foot, head) = (Vec3::new(back + 0.5, -0.4, z), Vec3::new(back + 0.5, top + 3.75, z));
        it.rod(foot, head, 0.17, 8, WALL[1]);
        it.rod(Vec3::new(back + 0.5, top + 1.6, z), Vec3::new(high.x + 3.6, high.y - 1.15, z), 0.12, 6, WALL[1]);
    }
    let mut m = Shape::new();
    stands(&mut m, &it, STAND.0, STAND.1, 0.0);
    m
}

pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 6] = [Way::Wave, Way::Any, Way::Any, Way::Film, Way::Dance, Way::Wave];
    const EACH: usize = 38;
    (0..STEPS).map(|row| {
        (0..EACH).filter_map(|i| {
            let r = |k: i32| scatter((row * 50 + i) as i32, 500 + k);
            // Some seats are empty.
            if r(0) < 0.10 {
                return None;
            }
            let s = STAND.1 + ((i as f32 + 0.5 + (r(1) - 0.5) * 0.4) / EACH as f32 - 0.5) * (LONG - 1.5);
            let (x, y) = (STAND.0 + (row as f32 + 0.5) * DEEP, FIRST + row as f32 * RISE);
            let way = WAYS[(r(2) * 5.99) as usize];
            Some(Seat::new(clad(row * 50 + i, &COUNTRY), beside(ROAD, x, y, s, 0.25 + 0.4 * (r(3) - 0.5)), way).simpler(0.012))
        }).collect()
    }).collect()
}

/// Where the lamps stand: all outside of the track, and turned to it.
const MASTS: [(f32, f32); 7] = [(33.0, -70.0), (33.0, 100.0), (31.0, 238.0), (29.0, 372.0), (29.0, 490.0), (29.0, 608.0), (31.0, 738.0)];

pub fn masts() -> Shape {
    let mut one = Shape::new();
    const HIGH: f32 = 22.0;
    one.cube(Vec3::new(0.0, 0.2, 0.0), Vec3::new(2.6, 1.6, 2.6), 0x7E9A9A);
    let leg = |x: f32, y: f32| Vec3::new(x * (1.0 - 0.55 * y / HIGH), y, 0.0);
    for x in [-0.9, 0.9] {
        one.rod(leg(x, 0.5), leg(x, HIGH), 0.16, 7, WALL[1]);
    }
    for i in 0..6 {
        let (a, b) = (1.0 + i as f32 * 3.5, 1.0 + (i + 1) as f32 * 3.5);
        let side = if i % 2 == 0 { 0.9 } else { -0.9 };
        one.rod(leg(side, a), leg(-side, b), 0.09, 5, WALL[1]);
    }
    // Two rows of four, looking down at the track.
    let mut head = Shape::new();
    head.cube(Vec3::new(0.0, 0.0, -0.3), Vec3::new(6.4, 3.2, 0.35), WALL[1]);
    for (x, y) in (0..8).map(|i| ((i % 4) as f32 * 1.5 - 2.25, (i / 4) as f32 * 1.4 - 0.7)) {
        head.rod(Vec3::new(x, y, -0.2), Vec3::new(x, y, 0.2), 0.62, 14, STEEL[1]);
        head.glowing();
        head.rod(Vec3::new(x, y, 0.1), Vec3::new(x, y, 0.27), 0.5, 14, LAMP);
        head.lit();
    }
    one.add(&head, Transform::from_xyz(0.0, HIGH + 0.6, 0.3).with_rotation(Quat::from_rotation_x(0.35)));
    let mut m = Shape::new();
    for (x, s) in MASTS {
        // Its front looks along +z, and the track is on the left of it.
        m.add(&one, Transform::from_translation(at(ROAD, x, 0.0, s)).with_rotation(facing(ROAD, s, 0.0) * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)));
    }
    m
}

/// Dark groups of trees, where the light ends and further out.
pub fn park() -> Shape {
    let mut m = Shape::new();
    const NEAR: [[Rgb; 3]; 2] = [[0x234F48, 0x2C5D50, 0x3A7058], [0x274F43, 0x33604B, 0x447253]];
    const FAR: [[Rgb; 3]; 2] = [[0x183C42, 0x1D464A, 0x245253], [0x183C42, 0x1D464A, 0x245253]];
    for group in 0..46 {
        let r = |i: i32| scatter(group, i + 160);
        let s = (group as f32 + r(0) * 0.7) / 46.0 * LAP;
        let out = 56.0 + r(1) * r(1) * 110.0;
        let middle = at(ROAD, out, 0.0, s);
        for i in 0..2 + (r(2) * 4.0) as i32 {
            let q = middle.xz() + Vec2::from_angle(i as f32 * 2.4 + r(3) * 6.0) * (2.0 + i as f32 * 2.3);
            hill::tree(&mut m, Vec3::new(q.x, LOW, q.y), 1.2 + scatter(group, i + 180), group * 8 + i, if out < 80.0 { &NEAR } else { &FAR }, 0x2B3F42);
        }
    }
    m
}

/// Lamps from above, warm and white, and around that the blue when the sun has long gone.
pub fn look() -> CourseLook {
    let palette = Palette {
        haze: tone(0x255A66, 1100.0),
        haze_sun: tone(0x3B7A7E, 0.25),
        light: Vec4::new(1.14, 1.06, 0.92, 0.0),
        shade: Vec4::new(0.36, 0.42, 0.58, 0.0),
        deep: Vec4::new(0.004, 0.012, 0.024, 0.0),
        bounce: Vec4::new(1.1, 0.95, 0.8, 0.0),
        rim: tone(0xD8F0EA, 0.5),
        gloss: tone(0x2A5E6C, 0.0),
        bands: [tone(0x7FB3A2, 0.0), tone(0x4B8C8F, 0.045), tone(0x275A75, 0.13), tone(0x193F5E, 0.26), tone(0x112C4A, 0.46)],
        rings: [tone(0x2F6B78, 0.5), tone(0x5A979A, 0.6), tone(0xFFF4DA, 1.0)],
        cloud: tone(0x2C6276, 0.55),
        cloud_under: tone(0x245666, 0.0),
        hills: [tone(0x2A616C, 0.8), tone(0x1F4E5A, 0.6), tone(0x173E49, 0.45)],
        land: Vec4::new(-0.10, 0.55, 0.0, 0.0),
        ..Palette::night()
    }
    .with_sun(0.55, 0.34, 0.55, 0.14);
    CourseLook { palette, light_from: Vec3::new(7.0, 7.0, -3.5), ..CourseLook::night() }
}

/// The side of a jump, down to the lawn: earth, and where somebody left the sod on top of it, that hangs over.
pub fn bank(m: &mut Shape, side: f32, [a, b]: [(f32, f32); 2], sod: Option<[f32; 2]>, tone: usize) {
    let down = |(s, high): (f32, f32), end: usize| {
        let x = HALF + THICK;
        let hangs = 0.24 + 0.16 * scatter((s * 0.5).round() as i32, 7 + side as i32);
        [0.0, if let Some(much) = sod { hangs * much[end] } else { 0.72 + hangs * 0.3 }, 1.0].map(|share| at(ROAD, side * (x + high * 1.3 * share), (high + 0.02) * (1.0 - share) - 0.1 * share, s))
    };
    let (from, to) = (down(a, 0), down(b, 1));
    let colors = if sod.is_some() { [LAWN[1], LOOSE[tone]] } else { [LOOSE[tone], LAWN[0]] };
    for k in 0..2 {
        let q = [from[k], from[k + 1], to[k + 1], to[k]];
        if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], colors[k]) } else { m.quad(q[1], q[0], q[3], q[2], colors[k]) };
    }
}

const _: () = assert!(HALF_ROAD + TOP < STAND.0);
