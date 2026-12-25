//! The lot: asphalt that the desert is taking back, everything painted on it, and the lamps that shine on it. Every layer
//! is a few millimeters above the last one, or they would fight.

use sim::casino::{BEDS, CANOPY, FOUNTAIN, OPEN, POLES, PORTS, PYLON, STAGE};

use super::*;
use crate::{art::Lamp, courses::Piece};

/// Asphalt after a hot day, where cars drive, where it was mended, and where it broke.
/// Far bluer than it looks: the sky and the lamps both take blue out of it.
const TARMAC: Rgb = 0x646A9C;
const DRIVEN: Rgb = 0x575C8C;
const MENDED: Rgb = 0x4B4F7C;
const CRACK: Rgb = 0x453A4E;
const DUST: Rgb = 0xB69678;
const BRICK: [Rgb; 2] = [0x3F5662, 0x5A757C];
const LANE: f32 = 0.003;
const PATCH: f32 = 0.006;
const JOINT: f32 = 0.009;
const LINE: f32 = 0.014;
const WORD: f32 = 0.018;
const OVER: f32 = 0.025;

fn lamp(x: f32, y: f32, s: f32, color: Rgb, reach: f32) -> Lamp {
    Lamp { place: v(x, y, -s), color, wide: 0.0, reach }
}

/// What throws a pool of light on the ground. Nothing is mirrored in it: see the palette.
fn lamps() -> Vec<Lamp> {
    const BULB: Rgb = 0xFFC078;
    let mut all: Vec<Lamp> = POLES.iter().map(|it| lamp(it.x, 6.9, it.s, BULB, 14.0)).collect();
    all.extend([-7.0, 7.0].map(|x| lamp(x, 5.4, -119.6, 0xFFCB86, 11.5)));
    all.extend([-51.0, 51.0].map(|x| lamp(x, 3.9, PORTS[1].s, BULB, 11.0)));
    all.extend([-40.0, 40.0].map(|x| lamp(x, 6.4, FRONT, 0x4FE0D4, 9.0)));
    all.extend(BEDS.iter().map(|it| lamp(it.x, 3.0, it.s, BULB, 10.0)));
    all.push(lamp(FOUNTAIN.x, 1.0, FOUNTAIN.s, 0x45C8C0, 8.5));
    all.push(lamp(STAGE.0, 5.0, STAGE.1, 0xF0B060, 9.5));
    all.push(lamp(OPEN[0].1, 5.0, OPEN[0].2, BULB, 7.5));
    all.push(lamp(PYLON.x, 9.0, PYLON.s, 0xE8586E, 9.0));
    all.push(lamp(0.0, 5.0, FROM, BULB, 10.0));
    all
}

/// In two halves, so that no spot of it has to ask lamps that are far away. The cars on it are pieces of their own: all in one,
/// every part of the shadows would draw all of them again.
pub fn pieces() -> Vec<Piece> {
    const HALF: f32 = 180.0;
    let mut near = ground();
    let far = near.take(|f| (f.at[0].z + f.at[1].z + f.at[2].z) / 3.0 > HALF);
    let mut rest = Shape::new();
    far.iter().for_each(|f| rest.put(f));
    let lit = |way: f32| lamps().into_iter().filter(|l| (l.place.z - HALF) * way > -l.reach - 4.0).collect();
    let ground = [Piece { shape: near, lamps: lit(-1.0), afar: &[] }, Piece { shape: rest, lamps: lit(1.0), afar: &[] }];
    ground.into_iter().chain(cars(Road::Casino).map(Piece::from)).collect()
}

/// Something flat that nobody drew with a ruler.
fn spill(m: &mut Shape, (x, s): (f32, f32), (w, l): (f32, f32), turn: f32, y: f32, seed: i32, color: Rgb) {
    let p = |i: i32| {
        let (a, r) = (i as f32 / 11.0 * TAU, 0.72 + rand(seed, i % 11) * 0.4);
        let at = Vec2::from_angle(turn).rotate(Vec2::new(a.cos() * w, a.sin() * l) * r);
        v(x + at.x, y, -s + at.y)
    };
    for i in 0..11 {
        m.tri(v(x, y, -s), p(i + 1), p(i), color);
    }
}

/// A crack from here on, for so many steps, that thins out.
fn crack(m: &mut Shape, (x, s): (f32, f32), way: f32, steps: i32, wide: f32, seed: i32, color: Rgb) {
    let (mut at, mut a) = (v(x, JOINT, -s), way);
    for i in 0..steps {
        a += (rand(seed, i) - 0.5) * 1.5;
        let ahead = v(a.cos(), 0.0, a.sin());
        let (end, out) = (at + ahead * (0.9 + rand(seed, i + 40) * 1.3), v(-a.sin(), 0.0, a.cos()));
        let half = |i: i32| wide * (1.0 - i as f32 / steps as f32);
        m.quad(at + out * half(i), end + out * half(i + 1), end - out * half(i + 1), at - out * half(i), color);
        at = end;
    }
}

fn ground() -> Shape {
    let mut m = Shape::new();
    let half = meet::HALF;
    let flat = |m: &mut Shape, x: (f32, f32), s: (f32, f32), y: f32, color: Rgb| {
        m.floor(x, (-s.1, -s.0), y, color);
    };
    let arc = |m: &mut Shape, (x, s): (f32, f32), r: f32, (from, to): (f32, f32), thick: f32, y: f32, color: Rgb, gaps: bool| {
        let steps = (((to - from).abs() * (4.0 + r * 0.7)) as i32).max(1);
        let p = |i: i32, r: f32| {
            let a = mix(from, to, i as f32 / steps as f32);
            v(x + a.cos() * r, y, -s + a.sin() * r)
        };
        for i in (0..steps).filter(|i| !gaps || i % 4 < 2) {
            m.quad(p(i + 1, r), p(i + 1, r + thick), p(i, r + thick), p(i, r), color);
        }
    };
    m.surface(Surface::Wet);
    for s in [(FROM, -180.0), (-180.0, FRONT)] {
        flat(&mut m, (-half, half), s, 0.0, TARMAC);
    }
    flat(&mut m, (-6.5, 6.5), (FROM - 7.0, FROM), 0.0, TARMAC);
    let round = (FOUNTAIN.x, FOUNTAIN.s);
    // Where everybody drives: in, around the fountain, and along the rows.
    flat(&mut m, (-5.0, 5.0), (FROM + 0.5, -161.4), LANE, DRIVEN);
    // A little higher, as the way in ends under it.
    arc(&mut m, round, 7.4, (0.0, TAU), 6.0, LANE + 0.0012, DRIVEN, false);
    for side in [-1.0f32, 1.0] {
        let (a, b) = (side * 36.0, side * 42.6);
        flat(&mut m, (a.min(b), a.max(b)), (-240.0, -132.0), LANE, DRIVEN);
    }
    // Mended in squares, and each square has a seam of tar.
    for i in 0..18 {
        // Two or three close together, as whoever does that only comes once.
        let (r, of) = (|k: i32| rand(i + 300, k), |k: i32| rand(i / 3 + 340, k));
        let side = if i / 3 % 2 == 0 { -1.0 } else { 1.0 };
        let (x, s) = (side * mix(14.0, 30.0, of(1)) + (i % 3) as f32 * 2.7, mix(FROM + 9.0, -168.0, (i / 3) as f32 / 6.0) + r(2) * 2.5);
        let (w, l) = (1.2 + r(3) * 1.2, 1.3 + r(4) * 1.6);
        if i % 9 == 2 {
            continue;
        }
        flat(&mut m, (x, x + w), (s, s + l), PATCH, MENDED);
        for (x, s) in [((x - 0.05, x + w + 0.05), (s - 0.05, s + 0.05)), ((x - 0.05, x + w + 0.05), (s + l - 0.05, s + l + 0.05)), ((x - 0.05, x + 0.05), (s + 0.05, s + l - 0.05)), ((x + w - 0.05, x + w + 0.05), (s + 0.05, s + l - 0.05))] {
            flat(&mut m, x, s, JOINT, CRACK);
        }
    }
    // The desert heaves under it every summer.
    for i in 0..26 {
        let r = |k: i32| rand(i + 500, k);
        let at = (mix(-45.0, 45.0, r(1)), mix(FROM + 8.0, -132.0, (i as f32 + r(2)) / 26.0));
        let way = r(3) * TAU;
        crack(&mut m, at, way, 7, 0.07, i + 520, CRACK);
        crack(&mut m, at, way + 2.4, 4, 0.06, i + 560, CRACK);
    }
    // What the cars left where they stand, and what the wind did.
    for i in 0..14 {
        let r = |k: i32| rand(i + 620, k);
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        spill(&mut m, (side * (half - 4.0 + r(1) * 2.0), FROM + 12.0 + i as f32 * 8.0), (0.5 + r(2) * 0.6, 0.4 + r(3) * 0.4), r(4), PATCH, i + 640, CRACK);
    }
    for i in 0..30 {
        let r = |k: i32| rand(i + 700, k);
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let (at, size) = if i < 14 {
            ((side * (9.0 + r(1) * 44.0), FROM + 0.6 + r(2)), (3.0 + r(3) * 4.0, 1.0 + r(4) * 1.6))
        } else if i < 24 {
            ((side * (half - 0.5), mix(FROM + 5.0, -125.0, r(1))), (0.7 + r(4) * 0.7, 2.4 + r(3) * 4.0))
        } else {
            let bed = BEDS[i as usize % 2];
            ((bed.x + side * bed.half_width, bed.s + (r(2) - 0.5) * 34.0), (0.7 + r(3) * 0.6, 1.6 + r(4) * 1.8))
        };
        spill(&mut m, at, size, (r(5) - 0.5) * 0.3, JOINT + 0.0025, i + 720, DUST);
    }
    apron(&mut m);
    // Room for cars along both sides, one hole after the other.
    for side in [-1.0f32, 1.0] {
        let count = ((-128.0 - FROM - 6.0) / meet::SPACE) as i32;
        for i in 0..=count {
            let s = FROM + 8.0 + i as f32 * meet::SPACE;
            let (a, b) = (side * (half - 7.6), side * (half - 0.5));
            flat(&mut m, (a.min(b), a.max(b)), (s - 0.06, s + 0.06), LINE, PAINT);
            flat(&mut m, (a - 0.06, a + 0.06), (s - 0.6, s + 0.6), LINE + 0.001, PAINT);
            if i < count {
                let hole = if side < 0.0 { i } else { count * 2 - 1 - i } % 18 + 1;
                words(&mut m, &hole.to_string(), side * (half - 8.6), s + meet::SPACE / 2.0, 0.9, BRASS, side * FRAC_PI_2);
            }
        }
    }
    arc(&mut m, round, 4.4, (0.0, TAU), 0.3, LINE, BRASS, false);
    arc(&mut m, round, 14.0, (0.0, TAU), 0.18, LINE, PAINT, true);
    // This way round.
    for i in 0..6 {
        let a = (i as f32 + 0.5) / 6.0 * TAU;
        let mut it = Shape::new();
        it.surface(Surface::Wet);
        for k in [0.0, 1.0] {
            it.quad(v(-0.9, 0.0, k + 0.5), v(0.0, 0.0, k - 0.3), v(0.0, 0.0, k - 0.8), v(-0.9, 0.0, k), GOLD);
            it.quad(v(0.0, 0.0, k - 0.3), v(0.9, 0.0, k + 0.5), v(0.9, 0.0, k), v(0.0, 0.0, k - 0.8), GOLD);
        }
        m.add(&it, Transform::from_xyz(a.cos() * 10.4, LINE, -FOUNTAIN.s + a.sin() * 10.4).with_rotation(Quat::from_rotation_y(-a)));
    }
    // The middle of the way in.
    for i in 0..10 {
        let s = FROM + 12.0 + i as f32 * 5.0;
        flat(&mut m, (-0.08, 0.08), (s, s + 2.4), LINE, PAINT);
    }
    // On foot from the fountain to the roof.
    for i in 0..9 {
        let x = (i as f32 - 4.0) * 1.15;
        flat(&mut m, (x - 0.32, x + 0.32), (-131.4, -128.2), LINE, PAINT);
    }
    // Two rows in the open, at a slant. Whoever comes early parks further away, for the walk.
    for side in [-1.0f32, 1.0] {
        let spine = side * 25.5;
        // On the right they end before the foot of the big sign.
        let (end, count) = if side > 0.0 { (-224.6, 15) } else { (-233.0, 18) };
        flat(&mut m, (spine - 0.07, spine + 0.07), (end, -176.0), LINE, PAINT);
        for i in 0..count {
            let z = 177.5 + i as f32 * 3.2;
            for way in [-1.0f32, 1.0] {
                let (a, b) = (v(spine + way * 0.07, LINE, z), v(spine + way * 5.2, LINE, z + 2.0));
                let w = Vec3::Z * 0.07;
                let [p, q, r, t] = if way > 0.0 { [a + w, b + w, b - w, a - w] } else { [b + w, a + w, a - w, b - w] };
                m.quad(p, q, r, t, PAINT);
            }
        }
        spill(&mut m, (spine + 2.6, -206.6), (0.7, 0.5), 0.4, PATCH, 650, CRACK);
        spill(&mut m, (spine - 2.4, -190.9), (0.6, 0.8), 1.4, PATCH, 651, CRACK);
    }
    // Nobody parks around the sign.
    let foot = (PYLON.x, PYLON.s);
    for i in 0..7 {
        let x = foot.0 - 3.6 + i as f32 * 1.03;
        let (a, b) = (v(x, LINE, -foot.1 + 1.6), v(x + 1.0, LINE, -foot.1 - 1.6));
        m.quad(a, a + Vec3::X * 0.34, b + Vec3::X * 0.34, b, GOLD);
    }
    for z in [-1.75, 1.6] {
        flat(&mut m, (foot.0 - 3.7, foot.0 + 3.9), (foot.1 + z, foot.1 + z + 0.15), LINE, GOLD);
    }
    crest(&mut m, (0.0, -181.0));
    fairway(&mut m, (0.0, -181.0), round);
    // The spot where one car at a time is the only one.
    let (x, s, wide) = STAGE;
    for (r, thick, color) in [(0.0, wide, 0xC9B79C), (wide, 0.35, 0xC96E4B)] {
        arc(&mut m, (x, s), r, (0.0, TAU), thick, LINE, color, false);
    }
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        arc(&mut m, (x, s), 1.4, (a, a + 0.262), wide - 2.4, WORD, 0xE0D0B2, false);
    }
    arc(&mut m, (x, s), wide - 0.7, (0.0, TAU), 0.22, WORD, BRASS, false);
    words(&mut m, "NO BURNOUTS", 0.0, -122.6, 1.3, PAINT, 0.0);
    words(&mut m, "UNDER THE ROOF", 0.0, -119.6, 1.0, PAINT, 0.0);
    words(&mut m, "EXIT", -3.2, FROM + 7.0, 1.5, PAINT, 0.0);
    words(&mut m, "LOW HANDICAP PARKING", x, s - wide - 1.6, 0.9, PAINT, 0.0);
    // Two ways round.
    for (x, s, turn) in [(3.0, -198.0, 0.0), (-3.0, -198.0, PI), (39.3, -160.0, 0.0), (-39.3, -160.0, PI), (39.3, -205.0, 0.0), (-39.3, -205.0, PI)] {
        let mut it = Shape::new();
        it.surface(Surface::Wet);
        it.quad(v(-0.14, 0.0, 1.8), v(0.14, 0.0, 1.8), v(0.14, 0.0, 0.0), v(-0.14, 0.0, 0.0), PAINT);
        it.tri(v(-0.5, 0.0, 0.0), v(0.5, 0.0, 0.0), v(0.0, 0.0, -1.5), PAINT);
        m.add(&it, stand(x, LINE + 0.003, s, turn));
    }
    // Somebody could not read, or could.
    for off in [-0.75f32, 0.75] {
        for i in 0..26 {
            let a = |i: i32| 0.5 + i as f32 / 26.0 * 1.9;
            let p = |i: i32, r: f32| v(-9.5 + a(i).cos() * r, OVER, 116.5 + a(i).sin() * r);
            let r = 6.0 + off;
            m.quad(p(i + 1, r - 0.1), p(i + 1, r + 0.1), p(i, r + 0.1), p(i, r - 0.1), 0x3A2A2E);
        }
    }
    // Sidewalks in slabs, with a kerb in two colors.
    let count = 71;
    for side in [-1.0f32, 1.0] {
        let (a, b) = (side * (half + 0.2), side * (half + WIDE));
        flat(&mut m, (a.min(b), a.max(b)), (FROM, FRONT), HIGH, 0xC7B296);
        for i in 0..36 {
            let s = FROM + 3.9 * i as f32 + 2.0;
            flat(&mut m, (a.min(b), a.max(b)), (s - 0.035, s + 0.035), HIGH + 0.004, 0x9C8674);
        }
        for i in 0..count {
            let s = |i: i32| FROM + (FRONT - FROM) * i as f32 / count as f32;
            let (x, color) = (side * half, if i % 2 == 0 { 0xE9D6B4 } else { 0xB8573F });
            flat(&mut m, (x.min(a), x.max(a)), (s(i), s(i + 1)), HIGH + 0.01, color);
            let (z0, z1) = if side < 0.0 { (-s(i), -s(i + 1)) } else { (-s(i + 1), -s(i)) };
            m.quad(v(x, 0.0, z0), v(x, 0.0, z1), v(x, HIGH + 0.01, z1), v(x, HIGH + 0.01, z0), color);
        }
    }
    m.lit();
    m
}

fn words(m: &mut Shape, text: &str, x: f32, s: f32, high: f32, color: Rgb, turn: f32) {
    let mut it = Shape::new();
    it.surface(Surface::Wet);
    letters_in(&mut it, Face::Road, text, high, color);
    m.add(&it, stand(x, WORD, s, turn) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, 1.6, 1.0)));
}

/// Stone in front of the doors, bricks under the roof, and the carpet that comes out to meet people.
fn apron(m: &mut Shape) {
    let (wide, from, ..) = CANOPY;
    let step = 1.4;
    m.floor((-wide, wide), (113.2, -from + 1.0), LANE + 0.001, BRICK[0]);
    for i in 0..5 {
        // Arrows as wide as the drive, that all say: in there.
        let z = |x: f32| 114.0 + i as f32 * step * 2.0 + x.abs() * 0.16;
        for side in [-1.0f32, 1.0] {
            let p = |x: f32, more: f32| v(side * x, PATCH + 0.001, (z(x) + more).min(-from + 1.0));
            let [a, b, c, d] = [p(0.0, step), p(wide - 0.5, step), p(wide - 0.5, 0.0), p(0.0, 0.0)];
            if side > 0.0 { m.quad(a, b, c, d, BRICK[1]) } else { m.quad(d, c, b, a, BRICK[1]) };
        }
    }
    for side in [-1.0f32, 1.0] {
        m.floor((side * wide - 0.2, side * wide + 0.2), (113.2, -from + 1.0), JOINT, BRASS);
    }
    m.floor((-wide - 0.2, wide + 0.2), (-from + 0.8, -from + 1.2), JOINT + 0.002, BRASS);
    for i in 0..17 {
        let x = -34.0 + i as f32 * 4.0;
        m.floor((x, x + 4.0), (-FRONT, 113.2), 0.008, if i % 2 == 0 { 0xCDB594 } else { 0xB98A6C });
        if i > 0 {
            m.floor((x - 0.05, x + 0.05), (-FRONT, 113.2), LINE, BRASS);
        }
    }
    m.floor((-34.0, 34.0), (113.05, 113.35), LINE + 0.002, 0xE9D6B4);
    m.floor((-2.6, 2.6), (-FRONT, 114.4), 0.020, 0x9C3830);
    for side in [-1.0f32, 1.0] {
        let x = side * 2.35;
        m.floor((x - 0.09, x + 0.09), (-FRONT, 114.4), 0.024, BRASS);
    }
}

/// From the crest to the fountain, which makes the one the tee and the other the hole: mown in stripes, with a pale edge.
fn fairway(m: &mut Shape, tee: (f32, f32), hole: (f32, f32)) {
    const ACROSS: i32 = 16;
    let half = 3.4;
    // Both ends follow what they come to: `t` from the crest to the ring around the fountain.
    let p = |x: f32, t: f32, y: f32| {
        let (from, to) = (-tee.1 - (5.85f32.powi(2) - x * x).sqrt(), -hole.1 + (14.3f32.powi(2) - x * x).sqrt());
        // Narrow in the middle, and wide where it arrives.
        let wide = 1.0 - 0.16 * (t * PI).sin() + 0.30 * t * t;
        v(x * wide, y, mix(from, to, t))
    };
    let x = |i: i32| mix(-half, half, i as f32 / ACROSS as f32);
    for row in 0..5 {
        let (a, b) = (row as f32 / 5.0, (row + 1) as f32 / 5.0);
        for i in (0..ACROSS).step_by(2) {
            let color = if (i / 4 + row) % 2 == 0 { 0x3E9070 } else { 0x2F7560 };
            m.quad(p(x(i), a, LINE), p(x(i + 2), a, LINE), p(x(i + 2), b, LINE), p(x(i), b, LINE), color);
        }
        for side in [-1.0f32, 1.0] {
            let (inner, outer) = (side * half, side * (half + 0.24));
            let (l, r) = (inner.min(outer), inner.max(outer));
            m.quad(p(l, a, LINE), p(r, a, LINE), p(r, b, LINE), p(l, b, LINE), PAINT);
        }
    }
}

/// The house on the asphalt, as large as a bus, and driven over since it was painted.
fn crest(m: &mut Shape, (x, s): (f32, f32)) {
    let p = |i: i32, r: f32, y: f32| {
        let a = i as f32 / 40.0 * TAU;
        v(x + a.cos() * r, y, -s + a.sin() * r)
    };
    for i in 0..40 {
        m.tri(v(x, LINE, -s), p(i + 1, 4.3, LINE), p(i, 4.3, LINE), 0x2B5F60);
        for (r, thick, color) in [(4.3, 0.28, BRASS), (4.58, 0.8, 0x8E4638), (5.38, 0.2, PAINT)] {
            m.quad(p(i + 1, r, LINE), p(i + 1, r + thick, LINE), p(i, r + thick, LINE), p(i, r, LINE), color);
        }
        if i % 2 == 0 {
            // Sixteen rays would be a sun, twenty are a clubhouse.
            m.tri(p(i, 1.0, WORD - 0.001), p(i + 1, 4.1, WORD - 0.001), p(i, 4.1, WORD - 0.001), 0x38777A);
            let c = p(i, 4.98, WORD);
            m.floor((c.x - 0.13, c.x + 0.13), (c.z - 0.13, c.z + 0.13), WORD, GOLD);
        }
    }
    let mut flag = Shape::new();
    flag.surface(Surface::Wet);
    signs::icon(&mut flag, Icon::Flag, Vec3::ZERO, 5.6, (PAINT, 0x2B5F60));
    // Its layers are flattened, as they were made for boards.
    m.add(&flag, stand(x, WORD + 0.004, s, 0.0) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, 1.0, 0.3)));
}
