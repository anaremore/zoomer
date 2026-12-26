//! The Driving Range: a drive-in cinema in a valley full of pines, at half past ten. `sim::drive_in` says where everything
//! solid is, `films` what is on, `screen` how it gets onto the screen, and `snacks` is the house one can walk into.

use sim::drive_in::{self, BENCHES, CHAIRS, FIRE, FROM, HOUSE, NUMBERS, PICTURE, POLES, POSTS, PYLON, RAIL, ROWS, SCREEN, SEESAW, SLIDE, SWINGS, TICKETS, TRAP};

use super::*;
use crate::{
    audio::films as sounds,
    hill::ground::pine,
    scene::CHROME,
    signs::{self, Corner, Icon, neon, write},
};

mod films;
mod pen;
pub mod screen;
pub mod snacks;
mod stage;

const TARMAC: Rgb = 0x3C4960;
const MENDED: Rgb = 0x333F54;
const HUMP: [Rgb; 3] = [0x4C5B76, 0x66799A, 0x1E2736];
const CONCRETE: Rgb = 0x7C8894;
const SAND: Rgb = 0xC8B084;
const CHALK: Rgb = 0xDCE4EC;
const BUTTER: Rgb = 0xF2C96B;
const LAWN: [Rgb; 2] = [0x2A5A49, 0x336853];
const FENCE: [Rgb; 2] = [0x34495A, 0x405A6B];
const TOWER: Rgb = 0x3E5666;
const PLASTER: Rgb = 0xE8DFC8;
const TERRA: Rgb = 0xC46542;
const TEAL: Rgb = 0x2B7A78;
const BRASS: Rgb = 0xD9A036;
const GOLD: Rgb = 0xFFD466;
const MINT: Rgb = 0x56DFC8;
const BULB: Rgb = 0xFFF1CC;
const EMBER: Rgb = 0xE8823E;
const NIGHT: Rgb = 0x1E2E3A;
const POST: Rgb = 0x6E7C8A;
const TIMBER: Rgb = 0x6B5548;

pub fn look() -> CourseLook {
    let night = CourseLook::night();
    let palette = Palette {
        haze: tone(0x1A2F41, 840.0),
        haze_sun: tone(0x6E9BB0, 0.16),
        light: tone(0xC8DEF0, 0.34),
        shade: Vec4::new(0.32, 0.38, 0.54, 0.0),
        bounce: Vec4::new(0.60, 0.78, 1.0, 0.0),
        bands: [tone(0x203B4C, 0.0), tone(0x1B344B, 0.08), tone(0x18314D, 0.20), tone(0x10203A, 0.38), tone(0x091324, 0.62)],
        cloud: tone(0x4A6B82, 0.75),
        cloud_under: tone(0x18293D, 0.0),
        hills: [tone(0x1E3A47, 1.0), tone(0x162C3B, 1.0), tone(0x0E1E2E, 1.0)],
        rings: [tone(0x2F5670, 0.5), tone(0x5B8CA4, 0.55), tone(0xF3F7EE, 1.0)],
        // Wooded hills all around, and nobody lives there.
        land: Vec4::new(-9.0, -8.0, 0.0, 0.0),
        wet: Vec4::ZERO,
        ..night.palette
    }
    // Over the left wing of the screen, where everybody has it in the picture.
    .with_sun(-0.55, 0.42, 0.55, 0.2);
    CourseLook { palette, light_from: v(-6.0, 7.5, 5.0), ..night }
}

/// The lawn in front of the screen is a little higher than the lot.
pub fn floor(x: f32, s: f32) -> f32 {
    if s > RAIL && s < SCREEN + 2.0 && x.abs() < meet::HALF { 0.02 } else { 0.0 }
}

pub fn build() -> Vec<Piece> {
    // In small pieces, so that the light can change along it.
    let mut ground = ground().refined(2.4);
    parked(Road::DriveIn, &mut ground);
    ground.as_ground();
    let mut stands = Shape::new();
    rows(&mut stands);
    strings(&mut stands);
    booth_and_pylon(&mut stands);
    [glow(&ground, NIGHT), glow(&stands, NIGHT), stage::build(), around()].into_iter().chain(snacks::build()).map(Piece::from).collect()
}

/// The lawn with everything on it, and the wings of the screen, in the light of a film.
fn front(light: Rgb) -> Shape {
    let mut grass = turf().refined(1.5);
    grass.as_ground();
    let mut stands = Shape::new();
    rail(&mut stands);
    lawn(&mut stands);
    stage::wings(&mut stands);
    let mut m = glow(&grass, light);
    m.add(&glow(&stands, light), Transform::IDENTITY);
    m
}

/// The light of the picture in the color of what is on, the lamps over the rail, and those of the house, painted on what they shine on.
fn glow(m: &Shape, film: Rgb) -> Shape {
    const WARM: Vec3 = Vec3::new(1.0, 0.72, 0.40);
    // Nothing of it gets as far as the first row, so what does not change ends there.
    let film = Vec3::from_slice(&crate::art::linear(film, 1.0)[..3]);
    let film = film / film.max_element().max(0.01);
    let mut lamps: Vec<(Vec3, Vec3, f32)> = [-13.0f32, 0.0, 13.0].map(|x| (v(x, 11.0, -SCREEN + 5.0), film * 2.6, 40.0)).into();
    lamps.extend([-26.0f32, -12.0, 12.0, 26.0].map(|x| (v(x, 3.6, -RAIL + 1.5), WARM * 1.5, 10.0)));
    lamps.extend([-11.0f32, 0.0, 11.0].map(|x| (v(x, 4.4, -HOUSE.1 - 3.0), WARM * 2.0, 18.0)));
    lamps.extend([(v(TICKETS.x, 2.6, -TICKETS.s), WARM * 2.0, 12.0), (v(PYLON.x, 8.0, -PYLON.s - 2.0), WARM * 1.6, 15.0), (v(FIRE.x, 0.9, -FIRE.s), v(1.0, 0.5, 0.2) * 3.4, 13.0)]);
    let mut out = Shape::new();
    for mut face in m.faces() {
        if face.colors[0][3] != 0.0 {
            for (color, p) in face.colors.iter_mut().zip(face.at) {
                let more: Vec3 = lamps.iter().map(|(at, light, reach)| *light * (1.0 - at.distance(p) / reach).max(0.0).powi(2)).sum();
                let mut lit = Vec3::from_slice(&color[..3]) * (Vec3::ONE + 1.6 * more / (1.0 + 0.45 * more.max_element()));
                // As bright as it gets, but still in its color.
                lit /= lit.max_element().max(1.0);
                color[..3].copy_from_slice(&lit.to_array());
            }
        }
        out.put(&face);
    }
    out
}

fn flat(m: &mut Shape, x: (f32, f32), s: (f32, f32), y: f32, color: Rgb) {
    m.floor(x, (-s.1, -s.0), y, color);
}

fn painted(m: &mut Shape, text: &str, (x, s): (f32, f32), high: f32, most: f32, color: Rgb) {
    let mut it = Shape::new();
    write(&mut it, Face::Road, text, Vec3::ZERO, high, most, color);
    m.add(&it, stand(x, 0.016, s, 0.0) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, 1.6, 1.0)));
}

fn ground() -> Shape {
    let mut m = Shape::new();
    let half = meet::HALF;
    flat(&mut m, (-half, half), (FROM, RAIL), 0.0, TARMAC);
    flat(&mut m, (-8.0, 8.0), (FROM - 7.0, FROM), 0.0, TARMAC);
    for i in 0..26 {
        let r = |k: i32| rand(i + 2400, k);
        let (x, s) = (mix(-50.0, 44.0, r(1)), mix(FROM + 4.0, RAIL - 10.0, r(2)));
        flat(&mut m, (x, x + 1.0 + r(3) * 5.0), (s, s + 1.0 + r(4) * 6.0), 0.004, MENDED);
    }
    // Every row has a hump that points the noses at the screen. It is only painted.
    let (inner, outer) = (POSTS[0] - 4.2, POSTS[3] + 4.2);
    for s in ROWS {
        for side in [-1.0f32, 1.0] {
            let x = |a: f32, b: f32| (side * a).min(side * b)..(side * a).max(side * b);
            let r = x(inner, outer);
            flat(&mut m, (r.start, r.end), (s + 0.8, s + 2.7), 0.006, HUMP[0]);
            flat(&mut m, (r.start, r.end), (s + 2.7, s + 3.05), 0.006, HUMP[1]);
            flat(&mut m, (r.start, r.end), (s + 3.05, s + 3.9), 0.006, HUMP[2]);
            // Lines between the places, and a number for each.
            for post in POSTS {
                for bay in [-drive_in::BAY, drive_in::BAY] {
                    let at = side * (post + bay);
                    flat(&mut m, (at - 1.2, at + 1.2), (s + 2.3, s + 2.48), 0.012, CHALK);
                }
                for off in [-4.2f32, 4.2] {
                    if off < 0.0 || post == POSTS[3] {
                        let at = side * (post + off);
                        flat(&mut m, (at - 0.06, at + 0.06), (s - 2.9, s + 2.6), 0.012, CHALK);
                    }
                }
            }
        }
    }
    // Two lanes up the middle, and arrows for those who can't find the screen.
    for i in 0..9 {
        let s = -181.0 + i as f32 * 6.0;
        flat(&mut m, (-0.07, 0.07), (s, s + 3.0), 0.012, BUTTER);
    }
    for side in [-1.0f32, 1.0] {
        flat(&mut m, (side * 6.8 - 0.07, side * 6.8 + 0.07), (-207.0, RAIL - 1.6), 0.012, CHALK);
        for s in [-183.6f32, -158.0] {
            let p = |x: f32, along: f32| v(side * 3.4 + x, 0.012, -s - along);
            m.quad(p(-0.16, 0.0), p(0.16, 0.0), p(0.16, 1.5), p(-0.16, 1.5), CHALK);
            m.tri(p(-0.6, 1.5), p(0.6, 1.5), p(0.0, 2.7), CHALK);
        }
        // Tiles under each awning.
        for i in 0..18 {
            for k in 0..3 {
                let x = side * (9.8 - 4.5 + i as f32 * 0.55);
                let color = [TEAL, PLASTER][(i + k) as usize % 2];
                flat(&mut m, (x.min(x + side * 0.55), x.max(x + side * 0.55)), (HOUSE.1 + 0.3 + k as f32 * 0.55, HOUSE.1 + 0.85 + k as f32 * 0.55), 0.008, signs::fade(color, TARMAC, 0.45));
            }
        }
    }
    // The way across for whoever carries more than they can see over.
    for i in 0..7 {
        let x = (i as f32 - 3.0) * 1.5;
        flat(&mut m, (x - 0.42, x + 0.42), (HOUSE.1 + 1.6, HOUSE.1 + 4.4), 0.012, signs::fade(PLASTER, TARMAC, 0.15));
    }
    painted(&mut m, "SLOW PLAY IS ENCOURAGED", (0.0, -187.4), 1.0, 10.5, BUTTER);
    painted(&mut m, "DIM YOUR LIGHTS", (0.0, RAIL - 4.2), 1.1, 9.5, CHALK);
    painted(&mut m, "SNACKS", (0.0, HOUSE.1 + 6.4), 1.2, 6.0, BUTTER);
    painted(&mut m, "IN", (-4.6, FROM + 3.0), 1.4, 3.0, CHALK);
    painted(&mut m, "OUT", (4.6, FROM + 3.0), 1.4, 3.6, CHALK);
    // Rubber: somebody read what is written there and took it as a dare.
    for off in [-0.75f32, 0.75] {
        for i in 0..24 {
            let a = |i: i32| 2.4 + i as f32 / 24.0 * 1.7;
            let p = |i: i32, r: f32| v(11.0 + a(i).cos() * r, 0.018, -RAIL + 9.5 + a(i).sin() * r);
            let r = 7.0 + off;
            m.quad(p(i + 1, r - 0.1), p(i + 1, r + 0.1), p(i, r + 0.1), p(i, r - 0.1), 0x1C242F);
        }
    }
    m
}

/// The lawn, mowed by somebody who had a ruler, with a bunker for the smallest.
fn turf() -> Shape {
    let mut m = Shape::new();
    for i in 0..28 {
        let x = -meet::HALF + i as f32 * 4.0;
        flat(&mut m, (x, x + 4.0), (RAIL, SCREEN + 3.0), 0.02, LAWN[i % 2]);
    }
    flat(&mut m, (-32.6, -20.2), (-120.4, -107.4), 0.026, SAND);
    m
}

/// The posts with a loudspeaker for the car on each side.
fn rows(m: &mut Shape) {
    for (i, (x, s)) in drive_in::posts().enumerate() {
        let foot = v(x, 0.0, -s);
        m.lathe(foot, &[(0.2, 0.0), (0.2, 0.12), (0.2, 0.17), (0.14, 0.24), (0.0, 0.24)], 8, |i| if i == 1 { BUTTER } else { CONCRETE });
        m.rod(foot, foot + Vec3::Y * 1.25, 0.05, 6, POST);
        for side in [-1.0f32, 1.0] {
            // Now and then one of them has gone home with somebody.
            let gone = (i * 7 + if side > 0.0 { 3 } else { 0 }) % 23 == 5;
            let c = foot + v(side * 0.13, 1.12, 0.0);
            if gone {
                m.rod(c, c + v(side * 0.05, -0.5, 0.02), 0.012, 4, 0x1C242F);
                continue;
            }
            m.cube(c, v(0.16, 0.26, 0.20), [TEAL, TERRA][(i / 8) % 2]);
            for k in 0..3 {
                m.cube(c + v(side * 0.083, 0.07 - k as f32 * 0.06, 0.0), v(0.01, 0.025, 0.14), PLASTER);
            }
        }
        let taken = drive_in::OPEN.iter().any(|c| (c.1 - x).abs() < 2.6 && (c.2 - s).abs() < 2.0);
        m.glowing().sphere(foot + Vec3::Y * 1.34, Vec3::splat(0.095), (4, 6), |_, _| if taken { 0xD48844 } else { GOLD }).lit();
    }
    // Which row it is, for those who come back with both hands full.
    for (k, s) in ROWS.into_iter().enumerate() {
        for x in [-NUMBERS, NUMBERS] {
            let foot = v(x, 0.0, -s);
            m.lathe(foot, &[(0.2, 0.0), (0.2, 0.3), (0.0, 0.36)], 8, |_| CONCRETE);
            m.rod(foot, foot + Vec3::Y * 1.8, 0.06, 6, TEAL);
            for turn in [0.0, PI] {
                let mut face = Shape::new();
                signs::board(&mut face, v(0.0, 2.2, 0.06), (0.95, 0.95), Corner::Cut(0.28), (0.06, 0.06), BRASS, NIGHT);
                neon(&mut face, Face::Slab, ["1", "2", "3", "4"][k], v(0.0, 2.2, 0.08), 0.62, 0.7, GOLD);
                m.add(&face, stand(x, 0.0, s, turn));
            }
        }
    }
}

/// The rail, with openings for people.
fn rail(m: &mut Shape) {
    for it in drive_in::rail() {
        let (from, to) = (it.x - it.half_width, it.x + it.half_width);
        for (y, high) in [(0.78, 0.14), (0.44, 0.10)] {
            m.cube(v(it.x, y, -RAIL), v(to - from, high, 0.10), if y > 0.5 { PLASTER } else { 0xC8BFA8 });
        }
        let count = ((to - from) / 2.4).ceil() as i32;
        for i in 0..=count {
            m.cube(v(mix(from + 0.08, to - 0.08, i as f32 / count as f32), 0.45, -RAIL), v(0.16, 0.9, 0.18), TIMBER);
        }
    }
}

/// What people have in front of the screen.
fn lawn(m: &mut Shape) {
    for (i, (x, s)) in CHAIRS.into_iter().enumerate() {
        let mut it = Shape::new();
        let color = [TEAL, TERRA, BRASS][i * 5 % 3];
        // The canvas goes from the front bar down to the seat and up to the head, in stripes.
        let line = [v(0.0, 0.42, -0.62), v(0.0, 0.30, -0.1), v(0.0, 0.42, 0.28), v(0.0, 0.92, 0.66)];
        for k in 0..3 {
            for j in 0..5 {
                let (a, b) = (-0.35 + j as f32 * 0.14, -0.21 + j as f32 * 0.14);
                let p = |x: f32, p: Vec3| v(x, p.y, p.z);
                let c = if j % 2 == 0 { color } else { PLASTER };
                it.quad(p(a, line[k + 1]), p(b, line[k + 1]), p(b, line[k]), p(a, line[k]), c);
                it.quad(p(a, line[k]), p(b, line[k]), p(b, line[k + 1]), p(a, line[k + 1]), signs::fade(c, NIGHT, 0.4));
            }
        }
        for side in [-0.38f32, 0.38] {
            it.rod(v(side, 0.02, 0.45), v(side, 0.44, -0.64), 0.025, 5, TIMBER);
            it.rod(v(side, 0.02, -0.42), v(side, 0.95, 0.68), 0.025, 5, TIMBER);
        }
        it.rod(v(-0.38, 0.95, 0.68), v(0.38, 0.95, 0.68), 0.025, 5, TIMBER).rod(v(-0.38, 0.44, -0.64), v(0.38, 0.44, -0.64), 0.025, 5, TIMBER);
        m.add(&it, stand(x, 0.02, s, aslant(i)));
    }
    // Blankets, with a basket or a radio.
    for (i, (x, s)) in [(-1.6f32, -119.4f32), (1.9, -114.8), (17.0, -118.2), (-17.4, -116.0)].into_iter().enumerate() {
        let mut it = Shape::new();
        let color = [TERRA, TEAL, BRASS, 0x6E8FA8][i];
        for a in 0..5 {
            for b in 0..5 {
                let c = if (a + b) % 2 == 0 { color } else { PLASTER };
                it.floor((-1.1 + a as f32 * 0.44, -0.66 + a as f32 * 0.44), (-1.1 + b as f32 * 0.44, -0.66 + b as f32 * 0.44), 0.02, c);
            }
        }
        it.cube(v(0.75, 0.17, 0.7), v(0.5, 0.3, 0.34), 0xB08050).cube(v(0.75, 0.33, 0.7), v(0.54, 0.05, 0.38), 0x8A6040);
        m.add(&it, stand(x, 0.02, s, rand(i as i32, 2520) * 0.8 - 0.4));
    }
    // A rocket one can slide down from.
    let foot = v(SLIDE.x, 0.0, -SLIDE.s - 1.0);
    m.lathe(foot, &[(0.62, 0.5), (0.86, 1.0), (0.86, 2.3), (0.62, 3.1), (0.2, 3.9), (0.0, 4.1)], 12, |i| [PLASTER, PLASTER, PLASTER, TERRA, TERRA][i.min(4)]);
    for i in 0..3 {
        let a = i as f32 / 3.0 * TAU + 0.5;
        let way = v(a.cos(), 0.0, a.sin());
        m.rod(foot + way * 0.6 + Vec3::Y, foot + way * 1.05, 0.11, 6, TERRA);
    }
    m.glowing().disc(foot + v(0.0, 2.5, 0.84), 0.2, GOLD).lit();
    let (a, b) = (foot + v(0.0, 2.0, 0.8), foot + v(0.0, 0.25, 3.0));
    for k in [-1.0f32, 1.0] {
        m.rod(a + v(k * 0.4, 0.14, 0.0), b + v(k * 0.4, 0.14, 0.0), 0.05, 5, TEAL);
    }
    m.quad(b - Vec3::X * 0.4, b + Vec3::X * 0.4, a + Vec3::X * 0.4, a - Vec3::X * 0.4, CHROME);
    m.quad(a - Vec3::X * 0.4, a + Vec3::X * 0.4, b + Vec3::X * 0.4, b - Vec3::X * 0.4, POST);
    // The frame of the swings. The seats are in `moving`.
    let c = v(SWINGS.x, 0.0, -SWINGS.s);
    for side in [-1.8f32, 1.8] {
        for z in [-0.8f32, 0.8] {
            m.rod(c + v(side, 0.0, z), c + v(side, 2.7, 0.0), 0.06, 6, TEAL);
        }
    }
    m.rod(c + v(-1.9, 2.7, 0.0), c + v(1.9, 2.7, 0.0), 0.07, 6, BRASS);
    let c = v(SEESAW.x, 0.0, -SEESAW.s);
    m.rod(c + v(0.0, 0.0, 0.0), c + v(0.0, 0.5, 0.0), 0.12, 6, TEAL);
    m.add(Shape::new().cube(Vec3::ZERO, v(3.5, 0.08, 0.3), BRASS), Transform::from_translation(c + Vec3::Y * 0.52).with_rotation(Quat::from_rotation_z(0.25)));
    for side in [-1.0f32, 1.0] {
        let end = c + v(side * 1.5, 0.52 + side * 0.385, 0.0);
        m.cube(end + Vec3::Y * 0.08, v(0.36, 0.06, 0.32), TERRA);
        m.rod(end + v(-side * 0.3, 0.0, 0.0), end + v(-side * 0.3, 0.34, 0.0), 0.02, 5, CHROME).rod(end + v(-side * 0.3, 0.34, -0.16), end + v(-side * 0.3, 0.34, 0.16), 0.02, 5, CHROME);
    }
    // Beams around the bunker, and whose it is.
    for (at, size) in [(v(-26.4, 0.09, 120.4), v(12.6, 0.18, 0.2)), (v(-26.4, 0.09, 107.4), v(12.6, 0.18, 0.2)), (v(-32.6, 0.09, 113.9), v(0.2, 0.18, 13.0)), (v(-20.2, 0.09, 113.9), v(0.2, 0.18, 13.0))] {
        m.cube(at, size, TIMBER);
    }
    let foot = v(TRAP.x, 0.0, -TRAP.s);
    m.rod(foot, foot + Vec3::Y * 1.5, 0.06, 6, TIMBER);
    let mut sign = Shape::new();
    signs::board(&mut sign, v(0.0, 1.35, 0.1), (2.0, 0.8), Corner::Round(0.12), (0.08, 0.05), BRASS, NIGHT);
    write(&mut sign, Face::Slab, "THE SAND TRAP", v(0.0, 1.49, 0.12), 0.26, 1.7, GOLD);
    write(&mut sign, Face::Road, "LITTLE PUTTERS ONLY", v(0.0, 1.17, 0.12), 0.19, 1.7, CHALK);
    m.add(&sign, stand(TRAP.x, 0.0, TRAP.s, PI));
    for it in BENCHES {
        m.cube(v(it.x, 0.2, -it.s), v(it.half_width * 2.0 - 0.1, 0.4, it.half_length * 2.0 - 0.1), 0x5E6872).cube(v(it.x, 0.45, -it.s), v(it.half_width * 2.0, 0.1, it.half_length * 2.0), 0x8E9AA6);
    }
    // The fire, which is out of the wind and never out of wood.
    let c = v(FIRE.x, 0.0, -FIRE.s);
    m.lathe(c, &[(1.2, 0.0), (1.2, 0.5), (0.9, 0.5), (0.85, 0.3), (0.0, 0.3)], 14, |i| if i == 1 { 0x7E8892 } else { 0x5E6872 });
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU;
        m.rod(c + v(a.cos() * 0.6, 0.32, a.sin() * 0.6), c + v(-a.cos() * 0.12, 0.72, -a.sin() * 0.12), 0.08, 5, 0x5A4438);
    }
}

/// How high a string is on its way from one pole to another.
fn sag(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t) - Vec3::Y * (t * (1.0 - t)) * (a.distance(b) * 0.24).min(4.4)
}

fn strings(m: &mut Shape) {
    let top = POLES.map(|it| v(it.x, it.high, -it.s));
    for (it, top) in POLES.into_iter().zip(top) {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.2, 0.0), (0.2, 0.4), (0.0, 0.46)], 8, |_| BUTTER);
        m.rod(foot, top, 0.07, 6, TIMBER);
        m.sphere(top, Vec3::splat(0.11), (4, 6), |_, _| BRASS);
    }
    let mut wires: Vec<(Vec3, Vec3)> = (0..5).filter(|i| *i != 2).map(|i| (top[i], top[i + 1])).collect();
    // From the poles in front of the snack bar to its roof.
    for (k, pole) in [(6, -1.0f32), (7, 1.0)] {
        wires.extend([3.0f32, 13.0].map(|x| (top[k], v(pole * x, 6.4, -HOUSE.1 + 0.3))));
    }
    for (a, b) in wires {
        let count = (a.distance(b) / 1.15) as i32;
        for i in 0..count {
            let (p, q) = (sag(a, b, i as f32 / count as f32), sag(a, b, (i + 1) as f32 / count as f32));
            m.rod(p, q, 0.014, 3, 0x1C242F);
            if i > 0 {
                m.glowing().sphere(p - Vec3::Y * 0.09, v(0.075, 0.10, 0.075), (4, 6), |_, _| if i % 5 == 0 { GOLD } else { BULB }).lit();
            }
        }
    }
}

/// Where one pays, or says that one has, and the sign for the highway.
fn booth_and_pylon(m: &mut Shape) {
    let c = v(TICKETS.x, 0.0, -TICKETS.s);
    m.cube(c + Vec3::Y * 0.12, v(3.6, 0.24, 5.0), PLASTER);
    m.cube(c + Vec3::Y * 0.72, v(2.6, 1.0, 3.8), TEAL);
    m.cube(c + Vec3::Y * 1.26, v(2.9, 0.1, 4.1), BRASS);
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.rod(c + v(x * 1.2, 1.2, z * 1.8), c + v(x * 1.2, 2.9, z * 1.8), 0.07, 6, PLASTER);
    }
    m.glowing().cube(c + Vec3::Y * 2.86, v(2.0, 0.06, 3.0), BULB).lit();
    m.lathe(c + Vec3::Y * 2.9, &[(2.1, 0.0), (2.7, 0.16), (2.7, 0.3), (0.5, 0.9), (0.0, 1.1)], 8, |i| if i == 1 { GOLD } else { TERRA });
    for turn in [0.0, PI] {
        let mut face = Shape::new();
        signs::board(&mut face, v(0.0, 0.72, 1.94), (2.3, 0.84), Corner::Notch(0.1), (0.04, 0.04), GOLD, NIGHT);
        write(&mut face, Face::Slab, "ADMISSION: 1 CAR", v(0.0, 0.87, 1.96), 0.27, 2.0, GOLD);
        write(&mut face, Face::Road, "TRUNK PASSENGERS RIDE FREE", v(0.0, 0.54, 1.96), 0.2, 2.0, CHALK);
        signs::board(&mut face, v(0.0, 3.62, 2.0), (3.2, 0.7), Corner::Round(0.2), (0.12, 0.06), GOLD, NIGHT);
        neon(&mut face, Face::Tube, "TICKETS", v(0.0, 3.62, 2.03), 0.5, 2.6, MINT);
        m.add(&face, stand(TICKETS.x, 0.0, TICKETS.s, turn));
    }
    let foot = v(PYLON.x, 0.0, -PYLON.s);
    m.cube(foot + Vec3::Y * 0.35, v(5.0, 0.7, 1.4), TERRA);
    for (x, lean) in [(-1.6f32, 0.4f32), (1.6, 0.9)] {
        m.rod(foot + v(x, 0.0, 0.0), foot + v(x + lean, 13.0, 0.0), 0.2, 8, PLASTER);
    }
    // An arrow that has been bent around the whole thing.
    for i in 0..18 {
        let p = |i: i32| {
            let a = mix(2.7, -0.75, i as f32 / 18.0);
            foot + v(0.4 + a.cos() * 5.2, 9.6 + a.sin() * 4.0, 0.0)
        };
        m.rod(p(i), p(i + 1), 0.22, 7, TEAL);
        m.glowing().sphere(p(i) + v(0.0, 0.0, 0.26), Vec3::splat(0.1), (4, 6), |_, _| BULB).sphere(p(i) - v(0.0, 0.0, 0.26), Vec3::splat(0.1), (4, 6), |_, _| BULB).lit();
    }
    for turn in [0.0, PI] {
        let mut face = Shape::new();
        let side = if turn == 0.0 { 1.0 } else { -1.0 };
        signs::board(&mut face, v(side * 0.4, 10.6, 0.42), (8.4, 3.0), Corner::Round(0.5), (0.4, 0.18), GOLD, NIGHT);
        neon(&mut face, Face::Script, "The Driving Range", v(side * 0.4, 10.95, 0.47), 1.6, 7.4, GOLD);
        neon(&mut face, Face::Deco, "OUTDOOR PICTURES", v(side * 0.4, 9.72, 0.47), 0.56, 6.8, MINT);
        // The board whose letters somebody changes with a pole.
        signs::board(&mut face, v(side * 0.4, 7.7, 0.42), (6.6, 2.2), Corner::Cut(0.1), (0.3, 0.1), TERRA, 0xF6EBCB);
        for (k, line) in ["TONIGHT  FIVE FILMS", "STAY IN YOUR LANE", "NO IRONS AFTER 9"].into_iter().enumerate() {
            let y = 8.36 - k as f32 * 0.66;
            write(&mut face, Face::Road, line, v(side * 0.4, y, 0.45), 0.52, 5.9, if k == 0 { 0xA8452E } else { NIGHT });
            face.cube(v(side * 0.4, y - 0.33, 0.45), v(6.2, 0.03, 0.03), 0xB8A888);
        }
        m.add(&face, stand(PYLON.x, 0.0, PYLON.s, turn));
    }
}

/// The fence, the highway behind it, and a valley full of trees.
fn around() -> Shape {
    let mut m = Shape::new();
    let half = meet::HALF;
    let street = -FROM + 14.0;
    m.floor((-900.0, 900.0), (-680.0, street - 6.0), -0.06, 0x182F2E);
    m.floor((-900.0, 900.0), (street - 6.0, street + 6.0), -0.02, 0x303B49);
    m.floor((-900.0, 900.0), (street + 6.0, -FROM + 680.0), -0.06, 0x182F2E);
    for i in 0..100 {
        let x = -598.0 + i as f32 * 12.0;
        m.floor((x, x + 5.0), (street - 0.1, street + 0.1), 0.0, 0xE8B84A);
    }
    // Boards of two kinds, by turns, with a rail on top.
    let fence = |m: &mut Shape, a: Vec3, b: Vec3| {
        let (long, way) = ((b - a).length(), (b - a).normalize());
        let mut it = Shape::new();
        let count = (long / 1.25) as i32;
        let wide = long / count as f32;
        for i in 0..count {
            it.cube(v((i as f32 + 0.5) * wide, 1.55, (i % 2) as f32 * 0.1), v(wide * 0.98, 3.1, 0.14), FENCE[i as usize % 2]);
        }
        it.cube(v(long / 2.0, 3.16, 0.04), v(long, 0.14, 0.4), 0x54707F);
        m.add(&it, Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::X, way)));
    };
    let (near, far) = (-FROM, -SCREEN - 3.0);
    fence(&mut m, v(-half - 0.6, 0.0, near), v(-half - 0.6, 0.0, far));
    fence(&mut m, v(half + 0.6, 0.0, far), v(half + 0.6, 0.0, near));
    fence(&mut m, v(-half - 0.6, 0.0, near), v(-8.2, 0.0, near));
    fence(&mut m, v(8.2, 0.0, near), v(half + 0.6, 0.0, near));
    for side in [-1.0f32, 1.0] {
        fence(&mut m, v(if side < 0.0 { -half - 0.6 } else { 23.0 }, 0.0, far + 1.0), v(if side < 0.0 { -23.0 } else { half + 0.6 }, 0.0, far + 1.0));
        // The gate, open for a car in and a car out.
        m.cube(v(side * 8.2, 2.9, near), v(0.8, 5.8, 0.8), TERRA).cube(v(side * 8.2, 2.9, near), v(0.3, 5.6, 0.9), TEAL).cube(v(side * 8.2, 5.9, near), v(1.0, 0.2, 1.0), BRASS);
        m.glowing().sphere(v(side * 8.2, 6.3, near), Vec3::splat(0.3), (6, 8), |_, _| BULB).lit();
        for i in 0..8 {
            m.cube(v(side * (0.5 + i as f32 * 0.98), 1.0, near), v(0.98, 0.15, 0.1), if i % 2 == 0 { PLASTER } else { TERRA });
        }
    }
    // Over it, in a shallow bow, a word for those who come and one for those who go.
    for i in 0..12 {
        let p = |i: i32| v(mix(-7.8, 7.8, i as f32 / 12.0), 5.1 + (i as f32 / 12.0 * PI).sin() * 0.7, near);
        let (a, b) = (p(i), p(i + 1));
        m.cube((a + b) / 2.0, v((b.x - a.x) + 0.02, 0.34, 0.34), TEAL);
        m.glowing().sphere((a + b) / 2.0 + v(0.0, -0.28, 0.0), Vec3::splat(0.09), (4, 6), |_, _| BULB).lit();
    }
    for (turn, words, small) in [(0.0, "NOW SHOWING: YOU", "ALL SEATS RECLINE"), (PI, "THE END", "DRIVE HOME AS IF THERE WERE A SEQUEL")] {
        let mut face = Shape::new();
        signs::board(&mut face, v(0.0, 7.0, 0.2), (8.4, 1.8), Corner::Step(0.3), (0.2, 0.1), BRASS, NIGHT);
        neon(&mut face, Face::Cinema, words, v(0.0, 7.22, 0.23), 0.9, 7.4, GOLD);
        write(&mut face, Face::Road, small, v(0.0, 6.46, 0.23), 0.36, 7.2, CHALK);
        m.add(&face, stand(0.0, 0.0, FROM, turn));
    }
    let mut last = Shape::new();
    signs::board(&mut last, v(0.0, 0.0, 0.0), (5.6, 1.6), Corner::Cut(0.2), (0.14, 0.08), GOLD, NIGHT);
    write(&mut last, Face::Slab, "RETURN YOUR SPEAKER", v(0.0, 0.32, 0.02), 0.46, 5.0, GOLD);
    write(&mut last, Face::Road, "WE HAVE YOUR PLATE   (WE DON'T)", v(0.0, -0.36, 0.02), 0.32, 5.0, CHALK);
    m.add(&last, stand(12.4, 2.0, FROM + 0.4, PI));
    let mut wood = Shape::new();
    // Pines: a thick row right behind the fence, and fewer on the slopes.
    for i in 0..150 {
        let r = |k: i32| rand(i + 2600, k);
        let (x, z) = match i % 6 {
            0 | 1 => (-half - 6.0 - r(1) * r(1) * 60.0, mix(80.0, 246.0, r(2))),
            2 | 3 => (half + 6.0 + r(1) * r(1) * 60.0, mix(80.0, 246.0, r(2))),
            4 => (mix(-120.0, 120.0, r(1)), 88.0 - r(2) * 60.0),
            _ => (mix(-190.0, 190.0, r(1)), street + 13.0 + r(2) * 40.0),
        };
        let far = (x.abs() - half).max(0.0).max((100.0 - z).max(0.0));
        pine(&mut wood, v(x, far * 0.04 - 0.1, z), 1.7 + r(3) * 1.9, i + 2700);
    }
    // The moon shows no more of them than that there are many.
    for mut face in wood.faces() {
        // The same for all of one tree, or nearly.
        let own = 0.85 + 0.35 * rand((face.at[0].x / 7.0) as i32, (face.at[0].z / 7.0) as i32);
        for color in &mut face.colors {
            for (i, much) in [0.17, 0.25, 0.36].into_iter().enumerate() {
                color[i] *= much * own;
            }
        }
        m.put(&face);
    }
    // Wires along the highway, and a tank that says whose valley this is.
    for i in 0..13 {
        let foot = v(-252.0 + i as f32 * 42.0, 0.0, street + 9.0);
        m.rod(foot, foot + Vec3::Y * 9.0, 0.16, 6, 0x3A332F).cube(foot + Vec3::Y * 8.4, v(0.14, 0.16, 2.2), 0x3A332F);
        for z in [-0.9, 0.9] {
            let (a, b) = (foot + v(0.0, 8.5, z), foot + v(42.0, 8.5, z));
            for k in 0..6 {
                let hang = |t: f32| a.lerp(b, t) - Vec3::Y * t * (1.0 - t) * 5.0;
                m.rod(hang(k as f32 / 6.0), hang((k + 1) as f32 / 6.0), 0.03, 3, 0x16202B);
            }
        }
    }
    let foot = v(-114.0, 0.0, 292.0);
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.rod(foot + v(x * 5.0, 0.0, z * 5.0), foot + v(x * 3.4, 18.0, z * 3.4), 0.3, 6, 0x4A6272);
    }
    m.lathe(foot + Vec3::Y * 17.0, &[(2.0, 0.0), (5.6, 2.4), (5.6, 8.4), (0.6, 11.4), (0.0, 11.4)], 16, |i| if i == 1 { 0x9FB4BC } else { 0x6E8794 });
    let mut name = Shape::new();
    write(&mut name, Face::Slab, "FAIRWAY COUNTY", Vec3::ZERO, 1.5, 9.4, NIGHT);
    m.add(&name, Transform::from_translation(foot + v(0.0, 22.6, 0.0)).with_rotation(Quat::from_rotation_y(2.55)) * Transform::from_xyz(0.0, 0.0, 5.75));
    m
}

// ------------------------------------------------------------------- People

/// How a deck chair is turned, and whoever is in it.
fn aslant(i: usize) -> f32 {
    (rand(i as i32, 2510) - 0.5) * 0.3
}

pub fn crowd() -> Vec<Vec<Seat>> {
    let who = |i: i32| Character::bystander(i as u32 * 43 + 8117);
    let mut out = Vec::new();
    for (i, (x, s)) in CHAIRS.into_iter().enumerate().filter(|(i, _)| i * 5 % 12 < 8) {
        out.push(Seat::new(who(i as i32), stand(x, 0.02, s, aslant(i)) * Transform::from_xyz(0.0, 0.47, 0.15), Way::Lounge).with(if i % 3 == 0 { Holds::Cup } else { Holds::Nothing }));
    }
    // Around the fire, at the rail, and on their feet behind the chairs.
    for (i, (x, s, turn)) in [
        (23.7f32, -112.0f32, -1.2f32), (25.6, -110.6, -2.8), (28.4, -113.4, 1.4), (27.0, -115.4, 0.3),
        (-20.0, -122.9, 0.1), (-15.6, -122.7, -0.2), (3.0, -122.8, 0.1), (15.6, -122.9, 0.0), (21.0, -122.6, 0.3), (-26.6, -107.6, -0.6),
    ].into_iter().enumerate() {
        out.push(Seat::new(who(i as i32 + 30), stand(x, 0.02, s, turn), [Way::Any, Way::Nod, Way::Any, Way::Call][i % 4]).with(if i % 2 == 0 { Holds::Cup } else { Holds::Nothing }));
    }
    // In front of the snack bar, out of the way of whoever has already ordered.
    for (i, x) in [-14.2f32, -12.6, -9.0, 8.4, 10.0, 13.6].into_iter().enumerate() {
        let turn = [0.8, -0.9, 0.2, 0.9, -0.8, 0.0][i];
        out.push(Seat::new(who(i as i32 + 50), stand(x, 0.0, HOUSE.1 + 1.4 + rand(i as i32, 2800) * 0.8, turn), [Way::Any, Way::Call, Way::Wave][i % 3]).with(if i % 3 == 1 { Holds::Nothing } else { Holds::Cup }));
    }
    out.push(Seat::new(who(70), stand(TICKETS.x, 0.24, TICKETS.s, PI), Way::Wave));
    vec![out, snacks::crowd()]
}

fn moving() -> Vec<(Shape, Transform, How)> {
    let mut all = Vec::new();
    for (k, x) in [-0.8f32, 0.8].into_iter().enumerate() {
        let mut seat = Shape::new();
        for side in [-0.24, 0.24] {
            seat.rod(v(side, 0.0, 0.0), v(side, -2.1, 0.0), 0.018, 4, CHROME);
        }
        seat.cube(v(0.0, -2.12, 0.0), v(0.58, 0.06, 0.26), TERRA);
        let home = Transform::from_xyz(SWINGS.x + x, 2.7, -SWINGS.s);
        all.push((seat, home, How::Sway { home, wide: 0.16 + k as f32 * 0.05, speed: 2.0 }));
    }
    let mut fire = Shape::new();
    fire.glowing();
    for (k, (x, z, r, h)) in [(0.0f32, 0.0f32, 0.42f32, 1.1f32), (0.3, 0.12, 0.24, 0.7), (-0.28, 0.1, 0.26, 0.8), (0.0, -0.3, 0.24, 0.75)].into_iter().enumerate() {
        fire.lathe(v(x, 0.0, z), &[(r * 0.6, 0.0), (r, h * 0.25), (r * 0.5, h * 0.65), (0.0, h)], 7, |_| [EMBER, GOLD, EMBER, 0xF2A84E][k]);
    }
    let home = Transform::from_xyz(FIRE.x, 0.36, -FIRE.s);
    all.push((fire, home, How::Breathe { home }));
    for odd in [false, true] {
        let mut lights = Shape::new();
        signs::every_other(&mut lights, stage::NAME + Vec3::Z * 0.05, stage::BULBS, stage::APART, 0.18, 0xFFFDF0, odd);
        all.push((lights, Transform::default(), How::Blink { odd }));
    }
    all.extend(snacks::moving());
    all
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    drive_by(Road::DriveIn, commands, meshes, ink, &tag);
    for (shape, home, how) in moving() {
        commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), home, Moves(how)));
    }
    snacks::liven(commands, meshes, ink, &tag);
    screen::liven(commands, meshes, ink, tag);
}
