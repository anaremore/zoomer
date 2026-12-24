//! The Loft: the top deck of a parking garage on a clear morning, twelve floors over downtown. `sim::rooftop` says where
//! everything solid is, `city` is what one sees over the wall, `house` the one with the elevators and the coffee, and `tee`
//! is where golf balls leave the building.

use std::sync::LazyLock;

use sim::rooftop::{BOARD, ISLANDS, LAMPS as MASTS, MATS, MATS_AT, POSTS, PYLONS, RAMP, RING, SCOPES, TEES_FROM, TEES_HALF, TUBS, WALL};

use super::*;
use crate::signs::{self, Corner, write};

mod city;
mod house;
pub mod tee;

const FROM: f32 = sim::rooftop::FROM;
const TO: f32 = sim::rooftop::TO;

const DECK: [Rgb; 2] = [0xAEB5BC, 0xA5ADB5];
const WORN: Rgb = 0x98A1AA;
const SEAM: Rgb = 0x7C858F;
const PRECAST: Rgb = 0xC8CFD4;
const RIB: Rgb = 0xB4BCC2;
const CHALK: Rgb = 0xF2F4F0;
const AMBER: Rgb = 0xE89B2D;
const TEAL: Rgb = 0x2E6B62;
const IRON: Rgb = 0x3B4854;
const BRICK: Rgb = 0xB85A3F;
const TRIM: Rgb = 0xD9CBB4;
const TURF: [Rgb; 2] = [0x3D7A5A, 0x498A66];
const CREAM: Rgb = 0xE8DFC8;
const BRASS: Rgb = 0xD69B32;
const GOLD: Rgb = 0xF5C451;
const MINT: Rgb = 0x52D1BC;
const SLATE: Rgb = 0x23303A;
const RUBBER: Rgb = 0x5A626B;

pub fn look() -> CourseLook {
    let day = CourseLook::sunset();
    let palette = Palette {
        haze: tone(0xCBE0EE, 920.0),
        haze_sun: tone(0xFFF5DC, 0.26),
        light: tone(0xFFF9EC, 0.0),
        shade: Vec4::new(0.44, 0.52, 0.68, 0.0),
        bounce: Vec4::new(0.85, 0.92, 1.0, 0.0),
        bands: [tone(0xE6EEF2, 0.0), tone(0xC2DCEF, 0.08), tone(0x85B8E0, 0.20), tone(0x4F8CC9, 0.38), tone(0x2B62A6, 0.62)],
        cloud: tone(0xF9FBFD, 0.85),
        cloud_under: tone(0xB5CADE, 0.0),
        hills: [tone(0x8EAAC2, 1.0), tone(0x7494B0, 1.0), tone(0x5C7C9B, 1.0)],
        land: Vec4::new(-9.0, -8.0, 0.0, 0.0),
        wet: Vec4::ZERO,
        ..day.palette
    };
    CourseLook { palette, light_from: v(8.0, 6.4, 3.4), sea: false, ..day }
}

/// The lawn for the golfers lies on top of the deck.
pub fn floor(x: f32, s: f32) -> f32 {
    if x.abs() < TEES_HALF && s > TEES_FROM + 0.4 { 0.03 } else { 0.0 }
}

pub fn build() -> Vec<Piece> {
    // Here nobody waits for it.
    LazyLock::force(&tee::NEEDED);
    let mut ground = ground();
    parked(Road::Rooftop, &mut ground);
    ground.as_ground();
    let mut stands = Shape::new();
    walls(&mut stands);
    ramp(&mut stands);
    tees(&mut stands);
    masts_and_tubs(&mut stands);
    about(&mut stands);
    let mut all: Vec<Piece> = vec![ground.into(), stands.into(), house::build().into(), city::numbers().into()];
    all.extend(city::build().into_iter().map(Piece::from));
    all
}

fn flat(m: &mut Shape, x: (f32, f32), s: (f32, f32), y: f32, color: Rgb) {
    m.floor(x, (-s.1, -s.0), y, color);
}

fn painted(m: &mut Shape, text: &str, (x, s): (f32, f32), high: f32, most: f32, color: Rgb) {
    let mut it = Shape::new();
    write(&mut it, Face::Road, text, Vec3::ZERO, high, most, color);
    m.add(&it, stand(x, 0.016, s, 0.0) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, 1.6, 1.0)));
}

fn arc(m: &mut Shape, (x, s): (f32, f32), (inner, outer): (f32, f32), (from, to): (f32, f32), y: f32, color: Rgb) {
    let steps = ((to - from).abs() * outer.sqrt() * 5.0).ceil().max(3.0) as i32;
    let p = |i: i32, r: f32| {
        let a = mix(from, to, i as f32 / steps as f32);
        v(x + a.cos() * r, y, -s + a.sin() * r)
    };
    for i in 0..steps {
        m.quad(p(i + 1, inner), p(i + 1, outer), p(i, outer), p(i, inner), color);
    }
}

fn ground() -> Shape {
    let mut m = Shape::new();
    let half = meet::HALF;
    let hole = (RAMP.x - RAMP.half_width, RAMP.s + RAMP.half_length);
    // Slabs of concrete, each of which has dried in its own way.
    for i in 0..14 {
        for k in 0..19 {
            let (x, s) = (-half + i as f32 * 8.0, FROM + k as f32 * 8.0);
            let to = (s + 8.0).min(TO);
            let color = signs::fade(DECK[(i + k) as usize % 2], WORN, rand(i * 23 + k, 5000) * 0.35);
            if x < hole.0 && x + 8.0 > hole.0 && s < hole.1 {
                flat(&mut m, (x, hole.0), (s, to.min(hole.1)), 0.0, color);
            } else if x >= hole.0 && s < hole.1 {
                if to > hole.1 {
                    flat(&mut m, (x, x + 8.0), (hole.1, to), 0.0, color);
                }
            } else {
                flat(&mut m, (x, x + 8.0), (s, to), 0.0, color);
            }
        }
    }
    for i in 1..14 {
        let x = -half + i as f32 * 8.0;
        flat(&mut m, (x - 0.04, x + 0.04), (if x > hole.0 { hole.1 } else { FROM }, TO), 0.004, SEAM);
    }
    for k in 1..19 {
        let s = FROM + k as f32 * 8.0;
        flat(&mut m, (-half, if s < hole.1 { hole.0 } else { half }), (s - 0.04, s + 0.04), 0.004, SEAM);
    }
    // What drips out of cars that are somebody's pride.
    for i in 0..34 {
        let r = |k: i32| rand(i + 5100, k);
        let (x, s) = ((if i % 2 == 0 { -1.0 } else { 1.0 }) * (49.0 + r(1) * 4.0), -216.0 + (r(2) * 26.0).floor() * meet::SPACE);
        arc(&mut m, (x, s), (0.0, 0.16 + r(3) * 0.34), (0.0, TAU), 0.006, signs::fade(RUBBER, DECK[0], 0.35));
    }
    // Stripes from the way up, around the ring and to the coffee, by somebody who had paint left in 1974.
    for (k, color) in [AMBER, BRICK, TEAL, CREAM].into_iter().enumerate() {
        let (a, b) = (RING.2 + 2.6 + k as f32 * 1.3, RING.2 + 3.6 + k as f32 * 1.3);
        let color = signs::fade(color, DECK[0], 0.18);
        flat(&mut m, (RING.0 + a, RING.0 + b), (-218.6, RING.1), 0.010, color);
        flat(&mut m, (RING.0 - b, RING.0 - a), (-216.6, RING.1), 0.010, color);
        arc(&mut m, (RING.0, RING.1), (a, b), (-PI, 0.0), 0.010, color);
    }
    // Over them to the lawn.
    for i in 0..8 {
        let x = (i as f32 - 3.5) * 0.95;
        flat(&mut m, (x - 0.28, x + 0.28), (-123.0, -114.0), 0.013, CHALK);
    }
    // The way in: a lane from the ramp's side to the ring.
    let (lane, first, last) = (3.7, -214.0, -183.0);
    for side in [-1.0f32, 1.0] {
        for (off, wide, color) in [(7.2f32, 0.6f32, AMBER), (6.4, 0.3, TEAL)] {
            let x = lane + side * off;
            flat(&mut m, (x - wide / 2.0, x + wide / 2.0), (first, last), 0.011, color);
        }
    }
    for s in [-212.0f32, -207.6, -203.2] {
        for side in [-1.0f32, 1.0] {
            let p = |x: f32, along: f32| v(lane + side * x, 0.011, -s - along);
            let (a, b, c, d) = (p(4.4, 0.0), p(0.0, 2.6), p(0.0, 3.9), p(4.4, 1.3));
            if side > 0.0 { m.quad(b, a, d, c, CHALK) } else { m.quad(a, b, c, d, CHALK) };
        }
    }
    painted(&mut m, "LEVEL 12", (lane, -193.4), 2.4, 11.0, AMBER);
    painted(&mut m, "NO ELEVATOR FOR CARS", (lane, -197.4), 0.95, 11.0, CHALK);
    for x in [-41.0f32, 41.0] {
        flat(&mut m, (x - 4.8, x + 4.8), (-173.1, -169.9), 0.010, 0x838D97);
        for s in [-173.1f32, -170.2] {
            flat(&mut m, (x - 4.8, x + 4.8), (s, s + 0.3), 0.012, AMBER);
        }
        painted(&mut m, "DRIFT AT OWN PAR", (x, -171.5), 1.0, 8.4, CHALK);
    }
    // A carpet of paint that leads to the coffee, to be read on the way there.
    flat(&mut m, (-29.0, -15.6), (-216.4, -211.0), 0.010, TEAL);
    flat(&mut m, (-28.6, -16.0), (-216.0, -211.4), 0.011, AMBER);
    flat(&mut m, (-28.4, -16.2), (-215.8, -211.6), 0.012, 0x838D97);
    let mut words = Shape::new();
    write(&mut words, Face::Road, "CARS AND COFFEE", v(0.0, 0.5, 0.0), 1.25, 11.0, CHALK);
    write(&mut words, Face::Road, "IN THAT ORDER", v(0.0, -0.78, 0.0), 0.72, 9.0, 0xF6C05C);
    m.add(&words, stand(-22.3, 0.016, -213.7, PI) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, 1.4, 1.0)));
    // Room for cars along both walls.
    let line = 0.012;
    for side in [-1.0f32, 1.0] {
        for i in 0..=26 {
            let s = -218.0 + i as f32 * meet::SPACE;
            let (a, b) = (side * (half - 7.6), side * (half - 0.7));
            flat(&mut m, (a.min(b), a.max(b)), (s - 0.07, s + 0.07), line, CHALK);
            if i < 26 {
                m.cube(v(side * (half - 1.3), 0.07, -(s + meet::SPACE / 2.0)), v(0.24, 0.14, 2.0), AMBER);
            }
            if i < 26 && i % 2 == 0 {
                let mut it = Shape::new();
                write(&mut it, Face::Road, &format!("{}{:02}", if side < 0.0 { "W" } else { "E" }, i + 1), Vec3::ZERO, 0.7, 1.8, signs::fade(CHALK, DECK[0], 0.25));
                m.add(&it, stand(side * (half - 8.8), 0.014, s + meet::SPACE / 2.0, side * FRAC_PI_2) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
            }
        }
        // Which way round one goes, for those who go round.
        for s in [-206.0f32, -128.0] {
            let up = side > 0.0;
            let p = |x: f32, along: f32| v(side * 40.0 + if up { x } else { -x }, line, -s - if up { along } else { -along });
            m.quad(p(-0.18, 0.0), p(0.18, 0.0), p(0.18, 2.4), p(-0.18, 2.4), CHALK);
            m.tri(p(-0.75, 2.4), p(0.75, 2.4), p(0.0, 4.2), CHALK);
        }
    }
    for i in 0..5 {
        let x = 27.5 + i as f32 * 5.0;
        for x in [x, -x] {
            flat(&mut m, (x - 0.07, x + 0.07), (-111.4, -101.2), line, CHALK);
        }
    }
    for x in [-9.0f32, 0.0, 9.0] {
        flat(&mut m, (x - 0.07, x + 0.07), (-249.0, -239.6), line, CHALK);
    }
    // The compass, which knows where north is, and whose needle is a club.
    let (x, s, wide) = RING;
    let c = (x, s);
    arc(&mut m, c, (0.0, wide), (0.0, TAU), 0.008, 0x919CA7);
    arc(&mut m, c, (wide - 0.5, wide), (0.0, TAU), line, AMBER);
    arc(&mut m, c, (wide - 1.5, wide - 1.2), (0.0, TAU), line, CHALK);
    for i in 0..48 {
        let a = i as f32 / 48.0 * TAU;
        let (long, thick) = if i % 4 == 0 { (3.6, 0.012) } else { (2.4, 0.007) };
        arc(&mut m, c, (wide - long, wide - 1.5), (a - thick, a + thick), line, CHALK);
    }
    let p = |a: f32, r: f32| v(x + a.sin() * r, 0.013, -s - a.cos() * r);
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        let long = if i % 2 == 0 { 19.0 } else { 11.5 };
        let (dark, light) = if i == 0 { (AMBER, 0xF6C05C) } else if i % 2 == 0 { (TEAL, 0x4F9489) } else { (0x8D98A2, 0xC9D0D5) };
        let wing = if i % 2 == 0 { 4.6 } else { 5.2 };
        m.tri(p(a, long), p(a, 0.0), p(a + PI / 8.0, wing), dark).tri(p(a, long), p(a - PI / 8.0, wing), p(a, 0.0), light);
    }
    arc(&mut m, c, (0.0, 1.9), (0.0, TAU), 0.016, CHALK);
    arc(&mut m, c, (0.0, 1.5), (0.0, TAU), 0.018, AMBER);
    for (text, ax, along) in [("N", 0.0f32, 21.6f32), ("S", 0.0, -21.6), ("E", 21.6, 0.0), ("W", -21.6, 0.0)] {
        painted(&mut m, text, (x + ax, s + along - 0.6), 2.2, 4.0, CHALK);
    }
    painted(&mut m, "NO DONUTS", (0.0, -184.4), 2.0, 16.0, AMBER);
    painted(&mut m, "(WE JUST SWEPT)", (0.0, -187.4), 1.0, 13.0, CHALK);
    // Whoever left these had read it.
    for (cx, cs, r, from, to) in [(3.0f32, -179.0f32, 9.0f32, 0.3f32, 3.7f32), (-7.0, -160.0, 13.0, 2.6, 6.4), (6.0, -146.0, 15.0, -1.2, 2.4), (-2.0, -138.0, 10.0, 3.3, 6.0)] {
        for off in [-0.78f32, 0.78] {
            arc(&mut m, (cx, cs), (r + off - 0.11, r + off + 0.11), (from, to), 0.021, RUBBER);
        }
    }
    painted(&mut m, "LOW HANDICAP ONLY", (-35.0, -112.6), 0.8, 9.0, CHALK);
    painted(&mut m, "WAY DOWN", (44.0, -212.8), 1.6, 9.0, AMBER);
    painted(&mut m, "NOT TODAY", (44.0, -216.0), 0.9, 9.0, CHALK);
    // Nobody stops in front of the gate or the elevators.
    let stripes = |m: &mut Shape, x: (f32, f32), s: (f32, f32)| {
        let count = ((x.1 - x.0) / 1.6) as i32;
        for i in 0..count {
            let a = x.0 + i as f32 * 1.6;
            m.quad(v(a, line, -s.0), v(a + 0.5, line, -s.0), v(a + 1.5, line, -s.1), v(a + 1.0, line, -s.1), AMBER);
        }
    };
    stripes(&mut m, (24.0, 55.0), (-221.8, -219.6));
    // The lawn for golfers, mown towards the edge. It ends in a strip of rubber.
    let (w, from) = (TEES_HALF, TEES_FROM);
    flat(&mut m, (-w - 0.3, w + 0.3), (from + 0.2, TO), 0.018, IRON);
    for i in 0..16 {
        let x = -w + i as f32 * w / 8.0;
        flat(&mut m, (x, x + w / 8.0), (from + 0.5, TO), 0.03, TURF[i % 2]);
    }
    for (i, x) in MATS.into_iter().enumerate() {
        // The mat, with the place for the ball, the feet, and a number that one sees on the way there.
        flat(&mut m, (x - 1.5, x + 1.5), (MATS_AT - 1.5, MATS_AT + 1.5), 0.036, IRON);
        flat(&mut m, (x - 1.4, x + 1.4), (MATS_AT - 1.4, MATS_AT + 1.4), 0.042, 0x5DA57C);
        flat(&mut m, (x - 0.55, x - 0.15), (MATS_AT - 1.1, MATS_AT + 1.1), 0.047, 0x7CC096);
        for k in [-1.0f32, 1.0] {
            arc(&mut m, (x + 0.38, MATS_AT + k * 0.2), (0.0, 0.15), (0.0, TAU), 0.047, CHALK);
        }
        let mut it = Shape::new();
        write(&mut it, Face::Slab, &format!("{}", i + 1), Vec3::ZERO, 2.0, 2.0, CHALK);
        m.add(&it, stand(x, 0.036, MATS_AT - 4.0, 0.0) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, 1.4, 1.0)));
    }
    m
}

/// The wall around the deck: panels with ribs, and a rail on top. Outside it goes down to the street.
fn walls(m: &mut Shape) {
    const LOW: f32 = 1.1;
    let mut run = |a: Vec3, b: Vec3, low: f32| {
        let (long, way) = ((b - a).length(), (b - a).normalize());
        let mut it = Shape::new();
        // The inside is at z = 0 and looks at +z.
        let more = if low < LOW { 0.0 } else { 1.2 };
        it.cube(v(long / 2.0, low / 2.0, -0.3), v(long + more, low, 0.6), PRECAST);
        it.cube(v(long / 2.0, low + 0.05, -0.3), v(long + more, 0.14, 0.8), RIB);
        if low == LOW {
            it.cube(v(long / 2.0, 0.87, 0.07), v(long, 0.18, 0.14), TEAL).cube(v(long / 2.0, 0.74, 0.07), v(long, 0.06, 0.14), AMBER);
        }
        it.cube(v(long / 2.0, 0.09, 0.05), v(long, 0.18, 0.12), RIB);
        let count = (long / 4.0).round() as i32;
        let wide = long / count as f32;
        for i in 0..=count {
            let x = i as f32 * wide;
            it.cube(v(x, low * 0.46, 0.05), v(0.34, low * 0.92, 0.14), RIB);
            it.rod(v(x, low, -0.3), v(x, WALL, -0.3), 0.045, 6, TEAL);
            if i < count {
                for k in 1..6 {
                    let x = x + k as f32 * wide / 6.0;
                    if low < LOW {
                        it.rod(v(x, low, -0.3), v(x, WALL, -0.3), 0.022, 5, TEAL);
                    } else {
                        it.cube(v(x, 0.43, 0.02), v(0.10, 0.46, 0.06), RIB);
                    }
                }
            }
        }
        it.rod(v(0.0, WALL, -0.3), v(long, WALL, -0.3), 0.06, 8, TEAL);
        if low == LOW {
            it.rod(v(0.0, 1.38, -0.3), v(long, 1.38, -0.3), 0.03, 6, TEAL);
        }
        m.add(&it, Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::X, way)));
    };
    let (half, near, far) = (meet::HALF, -FROM, -TO);
    // Low where golfers stand, or nobody would see how far down it goes.
    run(v(-half, 0.0, far), v(-TEES_HALF, 0.0, far), LOW);
    run(v(-TEES_HALF, 0.0, far), v(TEES_HALF, 0.0, far), 0.5);
    run(v(TEES_HALF, 0.0, far), v(half, 0.0, far), LOW);
    run(v(half, 0.0, far), v(half, 0.0, near), LOW);
    run(v(-half, 0.0, near), v(-half, 0.0, far), LOW);
    for i in 0..5 {
        for side in [-1.0f32, 1.0] {
            let mut plate = Shape::new();
            signs::board(&mut plate, v(0.0, 0.66, 0.17), (1.5, 0.76), Corner::Round(0.1), (0.05, 0.05), CHALK, SLATE);
            write(&mut plate, Face::Slab, &format!("{}{}", if side < 0.0 { "W" } else { "E" }, i + 1), v(0.0, 0.66, 0.19), 0.56, 1.2, GOLD);
            m.add(&plate, Transform::from_xyz(side * half, 0.0, 120.0 + i as f32 * 24.0).with_rotation(Quat::from_rotation_y(-side * FRAC_PI_2)));
        }
    }
    // The back one looks the other way.
    let mut back = Shape::new();
    for (from, to) in [(-20.0f32, 23.0f32)] {
        let c = (from + to) / 2.0;
        back.cube(v(c, LOW / 2.0, near + 0.3), v(to - from, LOW, 0.6), PRECAST).cube(v(c, LOW + 0.05, near + 0.3), v(to - from, 0.14, 0.8), RIB);
        for i in 0..=11 {
            let x = mix(from + 0.2, to - 0.2, i as f32 / 11.0);
            back.cube(v(x, 0.5, near - 0.05), v(0.34, 1.0, 0.14), RIB).rod(v(x, LOW, near + 0.3), v(x, WALL, near + 0.3), 0.045, 6, TEAL);
        }
        back.rod(v(from, WALL, near + 0.3), v(to, WALL, near + 0.3), 0.06, 8, TEAL);
    }
    m.add(&back, Transform::IDENTITY);
    // The garage below, open between its floors.
    let (w, d) = (half * 2.0 + 1.4, near - far + 1.4);
    let c = v(0.0, 0.0, (near + far) / 2.0);
    m.cube(c + Vec3::Y * (city::STREET / 2.0 - 3.5), v(w - 1.2, -city::STREET - 7.0, d - 1.2), 0x66727E);
    for i in 0..12 {
        let y = -0.7 - i as f32 * 3.45;
        for side in [-1.0f32, 1.0] {
            m.cube(c + v(0.0, y, side * (d / 2.0 - 0.3)), v(w, 1.35, 0.6), PRECAST).cube(c + v(side * (w / 2.0 - 0.3), y, 0.0), v(0.6, 1.35, d), PRECAST);
        }
    }
    for i in 0..=14 {
        let x = -half + i as f32 * 8.0;
        for side in [-1.0f32, 1.0] {
            m.cube(c + v(x, city::STREET / 2.0, side * (d / 2.0 - 0.25)), v(0.9, -city::STREET, 0.8), RIB);
        }
    }
    let mut sign = Shape::new();
    signs::board(&mut sign, v(0.0, 0.66, 0.06), (4.2, 1.0), Corner::Round(0.12), (0.07, 0.04), AMBER, SLATE);
    write(&mut sign, Face::Slab, "12 FLOORS DOWN", v(0.0, 0.84, 0.08), 0.40, 3.8, GOLD);
    write(&mut sign, Face::Road, "DO NOT DROP KEYS, CLUBS, OR CAR", v(0.0, 0.40, 0.08), 0.26, 3.8, CHALK);
    // Beside the board with the points, not behind it.
    for x in [-31.4f32, 26.8] {
        m.add(&sign, stand(x, 0.0, TO - 0.12, 0.0));
    }
}

/// The way down, which is closed: they are waxing it.
fn ramp(m: &mut Shape) {
    let (x0, x1) = (RAMP.x - RAMP.half_width, RAMP.x + RAMP.half_width);
    let (z0, z1) = (-RAMP.s - RAMP.half_length, -RAMP.s + RAMP.half_length);
    let low = -4.8;
    // It goes down away from the gate, freshly polished in the wrong place.
    for i in 0..7 {
        let (a, b) = (i as f32 / 7.0, (i + 1) as f32 / 7.0);
        let p = |x: f32, t: f32| v(x, low * t, mix(z0, z1, t));
        m.quad(p(x0, b), p(x1, b), p(x1, a), p(x0, a), [0x8E979F, 0x868F98][i % 2]);
        let c = (x0 + x1) / 2.0;
        let up = Vec3::Y * 0.02;
        m.quad(p(c - 0.12, mix(a, b, 0.7)) + up, p(c + 0.12, mix(a, b, 0.7)) + up, p(c + 0.12, a) + up, p(c - 0.12, a) + up, AMBER);
    }
    for (x, face) in [(x0, 1.0f32), (x1, -1.0)] {
        let (a, b) = if face > 0.0 { (z1, z0) } else { (z0, z1) };
        m.quad(v(x, low, a), v(x, low, b), v(x, 0.0, b), v(x, 0.0, a), RIB);
    }
    m.quad(v(x0, low, z1), v(x1, low, z1), v(x1, 0.0, z1), v(x0, 0.0, z1), 0x3E4A56);
    // Walls around the hole on the sides where there is a deck.
    m.cube(v(x0 + 0.3, 0.55, (z0 + z1) / 2.0), v(0.6, 1.1, z1 - z0), PRECAST).cube(v(x0 + 0.3, 1.15, (z0 + z1) / 2.0), v(0.8, 0.14, z1 - z0 + 0.2), RIB);
    m.cube(v((x0 + x1) / 2.0, 0.55, z1 - 0.3), v(x1 - x0, 1.1, 0.6), PRECAST).cube(v((x0 + x1) / 2.0, 1.15, z1 - 0.3), v(x1 - x0, 0.14, 0.8), RIB);
    for i in 0..=7 {
        let z = mix(z0 + 0.3, z1 - 0.3, i as f32 / 7.0);
        m.rod(v(x0 + 0.3, 1.1, z), v(x0 + 0.3, WALL, z), 0.045, 6, TEAL);
    }
    m.rod(v(x0 + 0.3, WALL, z0), v(x0 + 0.3, WALL, z1), 0.06, 8, TEAL);
    // The gate: two bars, a beam with the height, and what is wrong today.
    let c = (x0 + x1) / 2.0;
    for x in [x0 + 0.4, c, x1 - 0.4] {
        m.cube(v(x, 1.95, z0 + 0.4), v(0.7, 3.9, 0.7), TEAL).cube(v(x, 0.35, z0 + 0.4), v(0.95, 0.7, 0.95), AMBER);
    }
    let mut beam = Shape::new();
    signs::hazard(&mut beam, v(0.0, 0.0, 0.0), (x1 - x0, 0.42), (SLATE, AMBER));
    for (y, turn) in [(3.1f32, PI), (3.1, 0.0)] {
        m.add(&beam, Transform::from_xyz(c, y, z0 + if turn == 0.0 { 0.72 } else { 0.08 }).with_rotation(Quat::from_rotation_y(turn)));
    }
    m.cube(v(c, 3.1, z0 + 0.4), v(x1 - x0, 0.42, 0.6), SLATE);
    for (from, to) in [(x0 + 0.8, c - 0.4), (c + 0.4, x1 - 0.8)] {
        for i in 0..12 {
            let x = mix(from, to, (i as f32 + 0.5) / 12.0);
            m.cube(v(x, 1.05, z0 + 0.3), v((to - from) / 12.0, 0.2, 0.1), if i % 2 == 0 { CHALK } else { AMBER });
        }
    }
    let mut sign = Shape::new();
    signs::board(&mut sign, v(0.0, 4.5, 0.0), (15.0, 2.0), Corner::Step(0.25), (0.3, 0.12), AMBER, SLATE);
    write(&mut sign, Face::Slab, "EXIT TO LEVEL 11: CLOSED FOR WAXING", v(0.0, 4.92, 0.03), 0.78, 13.6, GOLD);
    write(&mut sign, Face::Road, "MAX HEIGHT 7 FT.   LEAVE YOUR SPOILER DOWNSTAIRS", v(0.0, 4.06, 0.03), 0.5, 13.4, CHALK);
    m.add(&sign, Transform::from_xyz(c, 0.0, z0 + 0.1).with_rotation(Quat::from_rotation_y(PI)));
    for x in [c - 6.4, c + 6.4] {
        m.rod(v(x, 3.2, z0 + 0.35), v(x, 5.2, z0 + 0.35), 0.1, 6, IRON);
    }
    // The bucket and the mop of whoever is waxing. They have been on a break since spring.
    let foot = v(x0 + 3.2, 0.0, z0 - 0.75);
    m.lathe(foot, &[(0.24, 0.0), (0.32, 0.5), (0.28, 0.5), (0.26, 0.4), (0.0, 0.4)], 10, |i| if i < 2 { GOLD } else { 0xDCEFF2 });
    m.rod(foot + v(0.1, 0.3, 0.0), v(foot.x + 0.7, 2.0, z0 + 0.0), 0.03, 5, TRIM);
}

/// What stands where golf balls are hit.
fn tees(m: &mut Shape) {
    for x in POSTS {
        let foot = v(x, 0.0, -TEES_FROM);
        m.lathe(foot, &[(0.2, 0.0), (0.2, 0.62), (0.23, 0.64), (0.23, 0.8), (0.0, 0.9)], 10, |i| if i > 0 { AMBER } else { TEAL });
    }
    for pair in POSTS.windows(2).enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, p)| p) {
        for k in 0..8 {
            let p = |k: i32| {
                let t = k as f32 / 8.0;
                v(mix(pair[0], pair[1], t), 0.72 - t * (1.0 - t) * 1.1, -TEES_FROM)
            };
            m.rod(p(k), p(k + 1), 0.028, 5, BRASS);
        }
    }
    // Baskets with balls on a stand, and which mat it is.
    for (i, x) in MATS.into_iter().enumerate() {
        let mut plate = Shape::new();
        signs::board(&mut plate, v(0.0, 0.34, 0.3), (0.5, 0.42), Corner::Round(0.08), (0.04, 0.035), BRASS, SLATE);
        write(&mut plate, Face::Slab, &(i + 1).to_string(), v(0.0, 0.34, 0.32), 0.36, 0.4, GOLD);
        m.add(&plate, Transform::from_xyz(x + 1.7, 0.0, -MATS_AT));
        let foot = v(x + 1.7, 0.03, -MATS_AT);
        m.rod(foot, foot + Vec3::Y * 0.5, 0.05, 6, IRON).lathe(foot, &[(0.24, 0.0), (0.24, 0.05), (0.0, 0.07)], 10, |_| IRON);
        m.lathe(foot + Vec3::Y * 0.5, &[(0.16, 0.0), (0.27, 0.26), (0.24, 0.26), (0.0, 0.2)], 10, |i| if i < 2 { TEAL } else { IRON });
        for (k, (r, y)) in [(0.16f32, 0.27f32), (0.09, 0.35), (0.0, 0.42)].into_iter().enumerate() {
            let count = [7, 4, 1][k];
            for i in 0..count {
                let a = i as f32 / count as f32 * TAU;
                m.sphere(foot + v(a.cos() * r, 0.5 + y, a.sin() * r), Vec3::splat(0.055), (4, 6), |_, _| 0xFFFFFF);
            }
        }
    }
    // The board for the points. What is on it is in `tee`.
    let foot = stand(BOARD.x, 0.0, BOARD.s, 0.0);
    let mut it = Shape::new();
    it.cube(v(0.0, 0.2, 0.0), v(3.4, 0.4, 1.1), PRECAST);
    for x in [-1.45f32, 1.45] {
        it.cube(v(x, 2.2, -0.05), v(0.22, 4.4, 0.3), TEAL);
    }
    signs::board(&mut it, v(0.0, 2.62, 0.32), (3.24, 3.36), Corner::Step(0.14), (0.42, 0.1), BRASS, 0x2A3944);
    m.add(&it, foot);
    let mut back = Shape::new();
    write(&mut back, Face::Fat, "FORE", v(0.0, 2.9, 0.12), 1.1, 2.6, GOLD);
    write(&mut back, Face::Road, "IS ALSO A PARKING SPACE", v(0.0, 2.1, 0.12), 0.24, 2.7, CHALK);
    m.add(&back, stand(BOARD.x, 0.0, BOARD.s, PI));
    // An arch over the way onto the lawn.
    for x in [-5.5f32, 5.5] {
        m.rod(v(x, 0.8, -TEES_FROM), v(x, 6.2, -TEES_FROM), 0.13, 8, TEAL).sphere(v(x, 6.3, -TEES_FROM), Vec3::splat(0.24), (6, 8), |_, _| 0xFFFFFF);
        m.rod(v(x, 3.6, -TEES_FROM), v(x * 0.78, 4.4, -TEES_FROM), 0.06, 6, TEAL);
    }
    for turn in [0.0, PI] {
        let mut sign = Shape::new();
        signs::board(&mut sign, v(0.0, 5.2, 0.15), (10.2, 1.9), Corner::Notch(0.22), (0.08, 0.1), BRASS, 0x27584F);
        write(&mut sign, Face::Deco, "THE 19TH FLOOR TEE", v(0.0, 5.52, 0.18), 0.92, 9.2, GOLD);
        write(&mut sign, Face::Road, if turn == 0.0 { "MIND THE DROP.  THEY DO DOWNSTAIRS." } else { "PLEASE REPLACE YOUR DIVOTS" }, v(0.0, 4.66, 0.18), 0.46, 9.2, CHALK);
        m.add(&sign, Transform::from_xyz(0.0, 0.0, -TEES_FROM).with_rotation(Quat::from_rotation_y(turn)));
    }
}

fn masts_and_tubs(m: &mut Shape) {
    for s in MASTS {
        for side in [-1.0f32, 1.0] {
            let foot = v(side * 54.8, 0.0, -s);
            m.lathe(foot, &[(0.34, 0.0), (0.34, 0.5), (0.2, 0.62), (0.0, 0.62)], 8, |i| if i == 0 { AMBER } else { RIB });
            m.rod(foot + Vec3::Y * 0.5, foot + Vec3::Y * 8.4, 0.10, 8, TEAL);
            // Two saucers, off, as it is morning.
            for (out, y) in [(-1.4f32, 8.1f32), (0.5, 7.4)] {
                let head = foot + v(side * out, y, 0.0);
                m.rod(foot + Vec3::Y * (y + 0.2), head + Vec3::Y * 0.2, 0.05, 6, TEAL);
                m.lathe(head, &[(0.0, -0.08), (0.42, -0.05), (0.62, 0.05), (0.16, 0.3), (0.0, 0.34)], 14, |i| if i < 2 { 0xFFF4D2 } else { CREAM });
            }
        }
    }
    for (i, it) in TUBS.into_iter().enumerate() {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(1.0, 0.0), (1.38, 0.86), (1.38, 1.0), (1.2, 1.0), (1.15, 0.86), (0.0, 0.86)], 8, |i| if i == 0 { PRECAST } else if i < 3 { RIB } else { 0x5B4A42 });
        m.rod(foot + Vec3::Y * 0.8, foot + v(0.12, 2.6, 0.0), 0.1, 7, 0x7A6252).rod(foot + v(0.08, 1.8, 0.0), foot + v(-0.5, 2.7, 0.2), 0.07, 6, 0x7A6252);
        m.surface(Surface::Leaves);
        for (k, (x, y, z, r)) in [(0.2f32, 3.2f32, 0.0f32, 0.95f32), (-0.62, 2.8, 0.25, 0.7), (0.8, 2.6, -0.35, 0.62)].into_iter().enumerate() {
            m.blob(foot + v(x, y, z), v(r, r * 0.72, r), 0.2, (i * 5 + k) as i32 + 60, [0x7F9C6C, 0x8FAA78, 0x6E8C62][k]);
        }
        for k in 0..7 {
            let a = k as f32 / 7.0 * TAU;
            m.blob(foot + v(a.cos() * 0.85, 1.1, a.sin() * 0.85), v(0.34, 0.26, 0.34), 0.25, k + i as i32 * 9, 0x5E9A66);
        }
        m.lit();
    }
    // Telescopes that show the neighbor's golf course, free since the slot jammed.
    for it in SCOPES {
        let mut scope = Shape::new();
        scope.lathe(Vec3::ZERO, &[(0.28, 0.0), (0.24, 0.1), (0.08, 0.2), (0.08, 1.12), (0.0, 1.12)], 10, |_| TEAL);
        scope.cube(v(0.0, 1.3, 0.0), v(0.42, 0.34, 0.5), BRASS).cube(v(0.0, 0.8, 0.1), v(0.2, 0.26, 0.1), IRON);
        for x in [-0.11f32, 0.11] {
            scope.rod(v(x, 1.36, 0.2), v(x, 1.40, -0.52), 0.1, 10, TEAL).rod(v(x, 1.36, 0.24), v(x, 1.355, 0.32), 0.065, 8, SLATE).rod(v(x, 1.40, -0.5), v(x, 1.404, -0.56), 0.115, 10, BRASS);
        }
        m.add(&scope, stand(it.x, 0.0, it.s, FRAC_PI_2));
        let mut tag = Shape::new();
        signs::board(&mut tag, v(0.0, 0.55, 0.06), (1.9, 0.56), Corner::Round(0.1), (0.04, 0.03), BRASS, SLATE);
        write(&mut tag, Face::Slab, "VIEWS: 25 CENTS", v(0.0, 0.66, 0.08), 0.18, 1.7, GOLD);
        write(&mut tag, Face::Road, "FREE. THE SLOT IS JAMMED.", v(0.0, 0.42, 0.08), 0.14, 1.7, CHALK);
        m.add(&tag, Transform::from_xyz(-meet::HALF + 0.1, 0.0, -it.s + 2.2).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
    }
}

/// What measures the wind in the corners, and shade in the open for those who only came to look.
fn about(m: &mut Shape) {
    for (k, it) in PYLONS.into_iter().enumerate() {
        let foot = v(it.x, 0.0, -it.s);
        m.cube(foot + Vec3::Y * 0.2, v(0.9, 0.4, 0.9), AMBER);
        let top = 7.4;
        for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.rod(foot + v(x * 0.3, 0.3, z * 0.3), foot + v(x * 0.12, top, z * 0.12), 0.045, 6, TEAL);
        }
        for i in 0..8 {
            let (y, wide) = (0.7 + i as f32 * 0.84, 0.29 - i as f32 * 0.02);
            let flip = if i % 2 == 0 { 1.0 } else { -1.0 };
            m.rod(foot + v(-flip * wide, y, wide), foot + v(flip * wide, y + 0.8, wide), 0.025, 5, TEAL);
            m.rod(foot + v(-flip * wide, y, -wide), foot + v(flip * wide, y + 0.8, -wide), 0.025, 5, TEAL);
        }
        m.glowing().sphere(foot + Vec3::Y * 7.72, Vec3::splat(0.16), (6, 8), |_, _| AMBER).lit();
        let words = [("12F", "138 FT. ABOVE PAR"), ("WIND", "MOSTLY YOUR FAULT")][k];
        let mut sign = Shape::new();
        signs::board(&mut sign, v(0.0, 4.6, 0.32), (2.9, 1.6), Corner::Round(0.2), (0.09, 0.08), AMBER, SLATE);
        write(&mut sign, Face::Slab, words.0, v(0.0, 4.88, 0.34), 0.8, 2.4, GOLD);
        write(&mut sign, Face::Road, words.1, v(0.0, 4.18, 0.34), 0.36, 2.6, CHALK);
        m.add(&sign, Transform::from_translation(foot).with_rotation(Quat::from_rotation_y(if k == 0 { 0.5 } else { -0.5 })));
    }
    for (k, it) in ISLANDS.into_iter().enumerate() {
        let foot = v(it.x, 0.0, -it.s);
        let color = [AMBER, TEAL][k];
        m.cube(foot + Vec3::Y * 0.16, v(2.4, 0.32, 1.4), PRECAST).cube(foot + Vec3::Y * 0.34, v(2.5, 0.06, 1.5), RIB);
        for z in [-0.48f32, 0.48] {
            m.cube(foot + v(0.0, 0.62, z), v(2.2, 0.08, 0.4), 0xB98A5C);
            for x in [-0.8f32, 0.8] {
                m.cube(foot + v(x, 0.47, z), v(0.1, 0.24, 0.3), IRON);
            }
        }
        m.rod(foot + Vec3::Y * 0.3, foot + Vec3::Y * 3.1, 0.05, 6, CHALK);
        for i in 0..12 {
            let p = |i: i32, r: f32, y: f32| foot + v((i as f32 / 12.0 * TAU).cos() * r, y, (i as f32 / 12.0 * TAU).sin() * r);
            let c = if i % 2 == 0 { color } else { CREAM };
            m.tri(foot + Vec3::Y * 3.06, p(i + 1, 1.75, 2.5), p(i, 1.75, 2.5), c).tri(foot + Vec3::Y * 3.02, p(i, 1.75, 2.46), p(i + 1, 1.75, 2.46), signs::fade(c, SLATE, 0.25));
            m.quad(p(i, 1.75, 2.3), p(i, 1.75, 2.5), p(i + 1, 1.75, 2.5), p(i + 1, 1.75, 2.3), c).quad(p(i + 1, 1.75, 2.3), p(i + 1, 1.75, 2.5), p(i, 1.75, 2.5), p(i, 1.75, 2.3), c);
        }
        // Cones that somebody has collected.
        for i in 0..3 {
            let at = foot + v(1.75 + i as f32 * 0.5, 0.0, if k == 0 { 0.4 } else { -0.4 } + i as f32 * 0.16);
            m.cube(at + Vec3::Y * 0.02, v(0.36, 0.04, 0.36), IRON).lathe(at, &[(0.14, 0.03), (0.09, 0.26), (0.075, 0.36), (0.03, 0.58), (0.0, 0.58)], 8, |i| if i == 1 { CHALK } else { AMBER });
        }
    }
}

// ------------------------------------------------------------------- People

pub fn crowd() -> Vec<Vec<Seat>> {
    let who = |i: i32| Character::random(i as u32 * 47 + 10_007);
    let mut out = Vec::new();
    // At the wall with the best view, and behind those who hit.
    for (i, (x, s, turn)) in [
        (-21.4f32, -101.6f32, 0.1f32), (-19.8, -101.4, -0.2), (21.8, -101.5, 0.0), (23.6, -101.8, 0.4), (-9.0, -109.6, 0.2), (9.4, -109.8, -0.1), (18.6, -108.8, 0.5),
    ].into_iter().enumerate() {
        let way = [Way::Any, Way::Film, Way::Nod, Way::Call, Way::Nod, Way::Any, Way::Film][i];
        let seat = Seat::new(who(i as i32), stand(x, 0.03, s, turn), way);
        out.push(if matches!(way, Way::Nod | Way::Call) { seat.with(Holds::Cup) } else { seat });
    }
    // Between the cars along the walls.
    for (i, (side, s)) in [(-1.0f32, -204.0f32), (-1.0, -174.0), (-1.0, -134.0), (1.0, -200.0), (1.0, -162.0), (1.0, -132.0)].into_iter().enumerate() {
        let way = [Way::Film, Way::Any, Way::Call, Way::Nod, Way::Any, Way::Film][i];
        out.push(Seat::new(who(i as i32 + 20), stand(side * 54.2, 0.0, s, -side * 0.5 + side * FRAC_PI_2), way));
    }
    // Two who would like to go home.
    out.push(Seat::new(who(31), stand(28.0, 0.0, -220.6, 2.9), Way::Call));
    out.push(Seat::new(who(32), stand(29.8, 0.0, -220.8, -2.6), Way::Any).with(Holds::Cup));
    let regulars = [
        // Mona, who has come for the light, and Dottie, who greets everybody who has made it up here.
        ("body=regular; skin=plain:porcelain; hair=bob:ink; hat=beret:ink; face=glasses:ink; top=jacket:stone/ink; bottoms=chinos:ink/ink; shoes=boots:black/amber", (-31.6f32, -110.6f32, 0.5f32), Way::Film),
        ("body=regular; skin=plain:umber; hair=curls:silver; hat=cap:teal/amber; top=vest:teal/amber; bottoms=chinos:navy/navy; shoes=boots:black/amber", (-16.0, -242.0, 0.2), Way::Wave),
    ];
    for (text, (x, s, turn), way) in regulars {
        out.push(Seat::new(Character::from_text(text), stand(x, 0.0, s, turn), way));
    }
    vec![out, house::crowd()]
}

/// Waits, and then claps as slowly as that swing deserves.
fn judges(t: f32) -> rig::Pose {
    let t = t % 14.0;
    if t < 4.0 {
        return rig::slow_clap(t);
    }
    let mut pose = rig::Pose::default();
    // Arms crossed.
    for side in [-1.0f32, 1.0] {
        pose.arm(side, 0.72, -0.42, 1.65);
    }
    pose.turn(rig::Joint::Head, Quat::from_rotation_y((t * 0.5).sin() * 0.4) * Quat::from_rotation_z((t * 0.31).sin() * 0.12));
    pose
}

fn cheers(t: f32) -> rig::Pose {
    let t = t % 11.0;
    if t < 3.5 { rig::fist_pump(t) } else { rig::Pose::default() }
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    for (i, (kind, home)) in all(Road::Rooftop).into_iter().enumerate().filter(|(_, (kind, _))| hops(*kind)) {
        let how = How::Hop { home, axle: kind.spec().half_length * 0.6 };
        commands.spawn((tag.clone(), Mesh3d(meshes.add(garage::with_front_wheels(kind, paint(kind, i)).build())), MeshMaterial3d(ink.clone()), home, Moves(how)));
    }
    let mut things: Vec<(Shape, Transform, How)> = house::moving();
    for (i, at) in city::beacons().into_iter().enumerate() {
        let mut lamp = Shape::new();
        lamp.glowing().sphere(at, Vec3::splat(1.5), (6, 8), |_, _| AMBER);
        things.push((lamp, Transform::default(), How::Blink { odd: i % 2 == 0 }));
    }
    for it in PYLONS {
        let mut cups = Shape::new();
        for i in 0..3 {
            let a = i as f32 / 3.0 * TAU;
            let at = v(a.cos() * 0.62, 0.0, a.sin() * 0.62);
            cups.rod(Vec3::ZERO, at, 0.025, 5, IRON).sphere(at, Vec3::splat(0.15), (4, 6), |_, _| CHALK);
        }
        let home = Transform::from_xyz(it.x, 7.36, -it.s);
        things.push((cups, home, How::Turn { home, speed: 2.4 }));
    }
    things.extend(city::traffic().into_iter().map(|(car, from, to, phase)| (car, Transform::from_translation(from), How::Drive { from, to, phase })));
    for (shape, home, how) in things {
        commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), home, Moves(how)));
    }
    // Hal, who has seen better, and Vance, who has not.
    let staff: [(&str, Transform, fn(f32) -> rig::Pose); 3] = [
        ("body=tall; skin=plain:peach; hair=short:silver; hat=visor:teal/cream; top=polo:amber/cream; bottoms=chinos:stone/stone; shoes=golf:cream/ink", stand(-18.6, 0.03, -105.4, -FRAC_PI_2 + 0.4), judges),
        ("body=regular; skin=plain:chestnut; hair=short:ink; hat=cap:amber/ink; top=vest:amber/cream; bottoms=chinos:ink/ink; shoes=boots:black/amber", stand(44.6, 0.0, -152.0, FRAC_PI_2), cheers),
        ("body=regular; skin=plain:honey; hair=short:ink; face=moustache:ink; hat=paper:cream/teal; top=polo:cream/teal; bottoms=chinos:teal/teal; shoes=boots:black/amber", stand(-34.0, 0.0, -226.6, 0.0), house::brews),
    ];
    for (i, (text, place, step)) in staff.into_iter().enumerate() {
        let spot = commands.spawn((tag.clone(), place, Visibility::default())).id();
        let person = rig::spawn(commands, meshes, ink, &Character::from_text(text), spot, 0, None, false);
        commands.entity(person).insert(Moves(How::Dance { step, phase: i as f32 }));
    }
    tee::liven(commands, meshes, ink, &tag);
}
