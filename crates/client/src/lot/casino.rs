//! The Lucky Lie: a casino in the desert, late in the afternoon. A motel along the left, a pool on the right, and in the
//! middle a room one can walk into, which is in `room`. `sim::casino` says where everything solid is.

use sim::casino::{self, BACK, CANOPY, DOOR, DOOR_HIGH, FROM, FRONT, ROOM};

use super::*;
use crate::{
    scene::CHROME,
    signs::{self, Corner, Icon, neon, write},
};

mod characters;
mod decor;
mod details;
mod holdem;
mod reels;
mod room;
pub mod table;

const TARMAC: Rgb = 0x8C7D70;
const MENDED: Rgb = 0x7C6E64;
const PAINT: Rgb = 0xF2E6CC;
const STUCCO: Rgb = 0xF0DFC4;
const CLAY: Rgb = 0xC96E4B;
const PALM: Rgb = 0x2E7D78;
const BRASS: Rgb = 0xD99B2B;
const STONE: Rgb = 0xDDD0BA;
const SAND: Rgb = 0xE0B983;
const GOLD: Rgb = 0xFFB838;
const AQUA: Rgb = 0x42D9C8;
const LIGHT: Rgb = 0xFFF2CC;
const NIGHT: Rgb = 0x1E3440;
/// How high the wings are, and the middle.
const LOW: f32 = 7.0;
const TOP: f32 = 9.6;

pub fn look() -> CourseLook {
    let day = CourseLook::sunset();
    let palette = Palette {
        haze: tone(0xE8C89E, 900.0),
        haze_sun: tone(0xFFE0A0, 0.3),
        light: tone(0xFFF3DC, 0.0),
        shade: Vec4::new(0.50, 0.46, 0.62, 0.0),
        bounce: Vec4::new(1.1, 0.85, 0.7, 0.0),
        bands: [tone(0xF7D399, 0.0), tone(0xF0BE88, 0.07), tone(0xA9CDBE, 0.18), tone(0x5FAEB4, 0.34), tone(0x35809A, 0.58)],
        cloud: tone(0xFFF1D8, 0.9),
        cloud_under: tone(0xE0A583, 0.0),
        hills: [tone(0xD39B78, 1.0), tone(0xB97560, 1.0), tone(0x8A5650, 1.0)],
        ..day.palette
    };
    CourseLook { palette, light_from: v(7.0, 5.0, 4.0), sea: false, ..day }
}

/// The sidewalks in front of the motel and the pool.
pub fn floor(x: f32, s: f32) -> f32 {
    if x.abs() > meet::HALF && s < FRONT { HIGH } else { 0.0 }
}

pub fn build() -> Vec<Piece> {
    let mut ground = ground();
    parked(Road::Casino, &mut ground);
    let mut house = Shape::new();
    front(&mut house);
    canopy(&mut house);
    let mut stands = Shape::new();
    stands_about(&mut stands);
    decor::lot(&mut stands);
    details::lot(&mut stands);
    vec![ground.into(), house.into(), stands.into(), around().into(), room::build().into()]
}

fn ground() -> Shape {
    let mut m = Shape::new();
    let half = meet::HALF;
    let flat = |m: &mut Shape, x: (f32, f32), s: (f32, f32), y: f32, color: Rgb| {
        m.floor(x, (-s.1, -s.0), y, color);
    };
    flat(&mut m, (-half, half), (FROM, FRONT), 0.0, TARMAC);
    flat(&mut m, (-6.5, 6.5), (FROM - 7.0, FROM), 0.0, TARMAC);
    for i in 0..22 {
        let r = |k: i32| rand(i + 300, k);
        let (x, s) = (mix(-44.0, 42.0, r(1)), mix(FROM + 5.0, -132.0, r(2)));
        flat(&mut m, (x, x + 1.0 + r(3) * 5.0), (s, s + 1.0 + r(4) * 7.0), 0.004, MENDED);
    }
    // Stone in front of the doors, and a carpet that has seen every kind of shoe.
    flat(&mut m, (-34.0, 34.0), (-113.2, FRONT), 0.006, STONE);
    for i in 0..17 {
        let x = -32.0 + i as f32 * 4.0;
        flat(&mut m, (x - 0.03, x + 0.03), (-113.2, FRONT), 0.010, 0xC4B49A);
    }
    flat(&mut m, (-2.6, 2.6), (-114.4, FRONT), 0.016, 0x1F5E58);
    for side in [-1.0f32, 1.0] {
        let x = side * 2.35;
        flat(&mut m, (x - 0.09, x + 0.09), (-114.4, FRONT), 0.021, BRASS);
    }
    let line = 0.012;
    // Room for cars along both sides.
    for side in [-1.0f32, 1.0] {
        for i in 0..=((-128.0 - FROM - 6.0) / meet::SPACE) as i32 {
            let s = FROM + 8.0 + i as f32 * meet::SPACE;
            let (a, b) = (side * (half - 7.6), side * (half - 0.5));
            flat(&mut m, (a.min(b), a.max(b)), (s - 0.06, s + 0.06), line, PAINT);
        }
    }
    // Lanes that lead around the fountain and under the roof.
    let mut arc = |(x, s): (f32, f32), wide: f32, (from, to): (f32, f32), thick: f32, color: Rgb, gaps: bool| {
        let steps = ((to - from).abs() * 14.0) as i32;
        let p = |i: i32, r: f32| {
            let a = mix(from, to, i as f32 / steps as f32);
            v(x + a.cos() * r, line, -s + a.sin() * r)
        };
        for i in (0..steps).filter(|i| !gaps || i % 4 < 2) {
            m.quad(p(i + 1, wide), p(i + 1, wide + thick), p(i, wide + thick), p(i, wide), color);
        }
    };
    arc((casino::FOUNTAIN.x, casino::FOUNTAIN.s), 4.4, (0.0, TAU), 0.3, BRASS, false);
    arc((casino::FOUNTAIN.x, casino::FOUNTAIN.s), 14.0, (0.0, TAU), 0.16, PAINT, true);
    // The spot where one car at a time is the only one.
    let (x, s, wide) = casino::STAGE;
    for (r, thick, color) in [(0.0, wide, 0xE5D8C2), (wide - 0.7, 0.22, BRASS), (wide, 0.35, CLAY)] {
        arc((x, s), r, (0.0, TAU), thick, color, false);
    }
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        arc((x, s), 2.0, (a, a + 0.16), wide - 3.2, 0xD2C2A6, false);
    }
    let mut painted = |text: &str, x: f32, s: f32, high: f32, color: Rgb, turn: f32| {
        let mut it = Shape::new();
        letters_in(&mut it, Face::Road, text, high, color);
        m.add(&it, stand(x, line + 0.004, s, turn) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, 1.6, 1.0)));
    };
    painted("NO BURNOUTS", 0.0, -122.6, 1.3, PAINT, 0.0);
    painted("UNDER THE ROOF", 0.0, -119.6, 1.0, PAINT, 0.0);
    painted("EXIT", -3.2, FROM + 7.0, 1.5, PAINT, 0.0);
    painted("LOW HANDICAP PARKING", x, s - wide - 1.6, 0.9, PAINT, 0.0);
    // Two ways round.
    for (x, s, turn) in [(5.6, -196.0, 0.0), (-5.6, -196.0, PI), (17.0, -149.0, 0.0), (-17.0, -149.0, PI)] {
        let mut it = Shape::new();
        it.quad(v(-0.12, 0.0, 1.6), v(0.12, 0.0, 1.6), v(0.12, 0.0, 0.0), v(-0.12, 0.0, 0.0), PAINT);
        it.tri(v(-0.42, 0.0, 0.0), v(0.42, 0.0, 0.0), v(0.0, 0.0, -1.3), PAINT);
        m.add(&it, stand(x, line + 0.003, s, turn));
    }
    // Somebody could not read, or could.
    for off in [-0.75f32, 0.75] {
        for i in 0..26 {
            let a = |i: i32| 0.5 + i as f32 / 26.0 * 1.9;
            let p = |i: i32, r: f32| v(-9.5 + a(i).cos() * r, line + 0.010, 116.5 + a(i).sin() * r);
            let r = 6.0 + off;
            m.quad(p(i + 1, r - 0.1), p(i + 1, r + 0.1), p(i, r + 0.1), p(i, r - 0.1), 0x3C3636);
        }
    }
    for side in [-1.0f32, 1.0] {
        let (a, b) = (side * half, side * (half + WIDE));
        flat(&mut m, (a.min(b), a.max(b)), (FROM, FRONT), HIGH, STONE);
        m.cube(v(side * (half + 0.1), HIGH / 2.0, -(FROM + FRONT) / 2.0), v(0.22, HIGH + 0.02, FRONT - FROM), 0xC4B49A);
    }
    m
}

/// A stand of bricks one can look through, as every motel of that time had. It is w wide and h high, from its lower left.
fn screen(m: &mut Shape, at: Vec3, (w, h): (f32, f32), color: Rgb) {
    let size = 0.72;
    let (across, up) = ((w / size) as i32, (h / size) as i32);
    m.quad(at, at + v(w, 0.0, 0.0), at + v(w, h, 0.0), at + v(0.0, h, 0.0), 0x9A5A48);
    for a in 0..across {
        for u in 0..up {
            let c = at + v((a as f32 + 0.5) * w / across as f32, (u as f32 + 0.5) * h / up as f32, 0.05);
            m.ring(c, size * 0.36, 0.055, color);
        }
    }
    let c = at + v(w / 2.0, h / 2.0, 0.1);
    for (off, size) in [(v(0.0, h / 2.0, 0.0), v(w + 0.3, 0.2, 0.34)), (v(0.0, -h / 2.0, 0.0), v(w + 0.3, 0.2, 0.34)), (v(w / 2.0, 0.0, 0.0), v(0.2, h, 0.32)), (v(-w / 2.0, 0.0, 0.0), v(0.2, h, 0.32))] {
        m.cube(c + off, size, STUCCO);
    }
}

/// What one sees of the house from the lot.
fn front(m: &mut Shape) {
    let z = -FRONT;
    let deep = BACK - FRONT;
    for side in [-1.0f32, 1.0] {
        let (c, w) = (side * (ROOM + 60.0) / 2.0, 60.0 - ROOM);
        m.cube(v(c, LOW / 2.0, z - deep / 2.0), v(w, LOW, deep), STUCCO);
        m.cube(v(c, 0.45, z + 0.06), v(w, 0.9, 0.2), CLAY);
        m.cube(v(c, LOW + 0.2, z - deep / 2.0 + 0.6), v(w + 0.6, 0.45, deep + 1.8), PALM);
        m.cube(v(c, LOW - 0.12, z + 1.3), v(w + 0.4, 0.16, 0.14), BRASS);
        for i in 0..3 {
            let x = side * (30.5 + i as f32 * 10.2) - 3.6;
            screen(m, v(x, 1.4, z + 0.04), (7.2, 4.3), STUCCO);
        }
        // Beside the way in, stone in two colors with a bill on it.
        let (c, w) = (side * (ROOM + DOOR) / 2.0, ROOM - DOOR);
        m.cube(v(c, TOP / 2.0, z - 0.4), v(w, TOP, 0.8), CLAY);
        for row in 0..13 {
            for i in 0..8 {
                let r = |k: i32| rand(row * 40 + i + if side > 0.0 { 900 } else { 0 }, k);
                let x = c - w / 2.0 + 0.2 + (i as f32 + if row % 2 == 0 { 0.0 } else { 0.45 }) * 2.2;
                let long = (1.5 + r(1) * 0.55).min(c + w / 2.0 - 0.1 - x);
                if long > 0.4 {
                    m.cube(v(x + long / 2.0, 0.38 + row as f32 * 0.72, z + 0.03 + r(2) * 0.05), v(long, 0.62, 0.12), [0xB9613F, 0xD98A63, 0xC67850, 0xA9563C][(r(3) * 4.0) as usize % 4]);
                }
            }
        }
        for (i, x) in [10.2f32, 17.2].into_iter().enumerate() {
            let k = i + if side > 0.0 { 2 } else { 0 };
            let ad = signs::Ad {
                icon: [Icon::Coin, Icon::Cactus, Icon::Star, Icon::Bed][k], face: [Face::Slab, Face::Deco, Face::Fat, Face::Cinema][k],
                big: ["21", "DRY WIT", "Tee Totalers", "ROOMS"][k], mid: ["CARDS ALL DAY", "TWO SHOWS NIGHTLY", "THE HOUSE BAND", "BY THE NAP"][k],
                small: ["STYLE POINTS ONLY", "ONE IS FUNNY", "LOUD AND ON TIME", "POOL IS MOSTLY WATER"][k],
                colors: [[0x1F5E58, 0x2E7D78, CREAM, GOLD], [0xB9613F, 0xD98A63, CREAM, GOLD], [0x2A5570, 0x3E8E9E, CREAM, GOLD], [0x7A4B4B, 0x9A6458, CREAM, AQUA]][k],
            };
            m.cube(v(side * x, 2.9, z + 0.16), v(3.5, 4.5, 0.14), BRASS);
            signs::bill(m, v(side * x, 2.9, z + 0.25), (3.2, 4.2), &ad);
        }
        // The jambs of the way in.
        m.cube(v(side * (DOOR + 0.1), DOOR_HIGH / 2.0, z - 0.3), v(0.5, DOOR_HIGH, 1.3), BRASS);
    }
    m.cube(v(0.0, (DOOR_HIGH + TOP) / 2.0, z - 0.4), v(DOOR * 2.0 - 0.02, TOP - DOOR_HIGH, 0.79), STUCCO);
    m.cube(v(0.0, DOOR_HIGH + 0.2, z - 0.3), v(DOOR * 2.0 + 0.7, 0.42, 1.36), BRASS);
    // The roof over the room.
    m.cube(v(0.0, TOP - 0.45, z - deep / 2.0 - 0.4), v(ROOM * 2.0 - 0.02, 0.88, deep - 0.82), 0xCDB99A);
    m.cube(v(0.0, TOP + 0.2, z - deep / 2.0 + 0.6), v(ROOM * 2.0 + 0.8, 0.46, deep + 2.0), PALM);
    m.cube(v(0.0, TOP - 0.12, z + 1.4), v(ROOM * 2.0 + 0.6, 0.16, 0.14), BRASS);
    neon(m, Face::Tube, "WALK IN   CRAWL OUT", v(0.0, DOOR_HIGH + 1.4, z + 0.05), 0.8, 10.0, GOLD);
    write(m, Face::Deco, "STYLE POINTS ONLY   NO REAL MONEY", v(0.0, DOOR_HIGH + 0.72, z + 0.05), 0.42, 9.0, NIGHT);
    // The posts.
    for i in 0..9 {
        let at = v((i as f32 - 4.0) * 1.6, 0.0, -casino::POSTS);
        m.lathe(at, &[(0.2, 0.0), (0.2, 0.06), (0.15, 0.08), (0.15, 0.66), (0.11, 0.68), (0.11, 0.76), (0.16, 0.78), (0.16, 0.9), (0.0, 0.97)], 12, |i| if i == 4 { NIGHT } else { BRASS });
    }
}

/// A roof folded like paper, on pillars that lean, with the name on top of it.
fn canopy(m: &mut Shape) {
    let (half, from, to, y) = CANOPY;
    let (near, far) = (-from + 0.6, -to - 0.6);
    let (folds, up, thick) = (7, 1.25, 0.34);
    let wide = half * 2.0 / folds as f32;
    for i in 0..folds * 2 {
        let x = |i: i32| -half + i as f32 * wide / 2.0;
        let h = |i: i32| y + if i % 2 == 1 { up } else { 0.0 };
        let (a, b) = ((x(i), h(i)), (x(i + 1), h(i + 1)));
        let p = |(x, y): (f32, f32), z: f32, more: f32| v(x, y + more, z);
        m.quad(p(a, near, thick), p(b, near, thick), p(b, far, thick), p(a, far, thick), [STUCCO, 0xE5D0AE][i as usize % 2]);
        m.quad(p(a, far, 0.0), p(b, far, 0.0), p(b, near, 0.0), p(a, near, 0.0), [0xE9C48E, 0xDDB47A][i as usize % 2]);
        for (z, front) in [(near, true), (far, false)] {
            let (l, r) = if front { (a, b) } else { (b, a) };
            m.quad(p(l, z, 0.0), p(r, z, 0.0), p(r, z, thick), p(l, z, thick), CLAY);
        }
        // A line of light along the edge.
        m.glowing().rod(p(a, near + 0.04, -0.03), p(b, near + 0.04, -0.03), 0.05, 5, GOLD).lit();
    }
    for i in [0, folds * 2] {
        let x = -half + i as f32 * wide / 2.0;
        let side = if i == 0 { -1.0 } else { 1.0 };
        m.cube(v(x + side * 0.08, y + thick / 2.0, (near + far) / 2.0), v(0.18, thick + 0.1, near - far), CLAY);
    }
    for it in casino::PILLARS {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.62, 0.0), (0.62, 0.3), (0.5, 0.36), (0.0, 0.36)], 12, |_| STONE);
        for lean in [-1.0, 1.0] {
            m.rod(foot + v(lean * 0.12, 0.3, 0.0), foot + v(lean * 1.0, y + 0.45, 0.0), 0.19, 9, BRASS);
        }
    }
    for x in [-8.6f32, -4.3, 0.0, 4.3, 8.6] {
        m.glowing().sphere(v(x, y + 0.7, (near + far) / 2.0), Vec3::splat(0.24), (6, 10), |_, _| LIGHT).lit();
    }
    // The name, on two legs above the edge towards the street.
    let place = marquee();
    let (outer, mut sign, at) = (m, Shape::new(), Vec3::ZERO);
    let m = &mut sign;
    for x in [-6.0, 6.0] {
        m.rod(v(x, -3.4, -0.2), v(x, -1.0, -0.2), 0.14, 8, BRASS);
    }
    let size = MARQUEE;
    signs::board(m, at, size, Corner::Notch(1.1), (0.4, 0.2), BRASS, NIGHT);
    signs::bulbs(m, at + Vec3::Z * 0.03, (size.0 - 0.55, size.1 - 0.55), 0.62, 0.09, &[0xFFF3CF, GOLD]);
    neon(m, Face::Script, "The Lucky Lie", at + v(0.0, 0.55, 0.05), 3.3, 13.6, GOLD);
    neon(m, Face::Deco, "OPEN UNTIL YOU BREAK EVEN", at + v(0.0, -1.35, 0.05), 0.72, 13.0, AQUA);
    m.glowing();
    for side in [-1.0, 1.0] {
        signs::icon(m, if side < 0.0 { Icon::Flag } else { Icon::Coin }, at + v(side * 7.7, 0.3, 0.05), 1.1, (GOLD, NIGHT));
    }
    outer.add(&sign, place);
}

/// How big the name over the roof is, and where: larger than life.
const MARQUEE: (f32, f32) = (18.0, 4.8);

fn marquee() -> Transform {
    Transform::from_xyz(0.0, casino::CANOPY.3 + 5.3, -casino::CANOPY.1 - 1.0).with_scale(Vec3::splat(1.4))
}

/// The fountain, the big sign, palms, and the desk where one could leave the keys.
fn stands_about(m: &mut Shape) {
    let it = casino::FOUNTAIN;
    let foot = v(it.x, 0.0, -it.s);
    let r = it.half_width + 0.25;
    m.lathe(foot, &[(r, 0.0), (r, 0.55), (r + 0.12, 0.6), (r + 0.12, 0.78), (r - 0.4, 0.78), (r - 0.4, 0.5)], 24, |i| if i == 1 { BRASS } else { STONE });
    m.lathe(foot + Vec3::Y * 0.6, &[(r - 0.4, 0.0), (0.0, 0.01)], 24, |_| 0x4FBFC0);
    m.lathe(foot + Vec3::Y * 0.6, &[(0.6, 0.0), (0.35, 0.5), (0.3, 1.1), (1.5, 1.5), (1.55, 1.62), (0.0, 1.62)], 18, |i| if i == 3 { BRASS } else { STONE });
    m.lathe(foot + Vec3::Y * 2.2, &[(0.3, 0.0), (0.16, 0.2), (0.16, 0.6), (0.5, 0.95), (0.0, 0.95)], 14, |_| BRASS);
    // The sign for those who come by on the highway. Both sides say the same.
    let it = casino::PYLON;
    let foot = v(it.x, 0.0, -it.s);
    for x in [-1.7f32, 1.7] {
        m.rod(foot + v(x, 0.0, 0.0), foot + v(x * 0.55, 12.6, 0.0), 0.24, 9, STUCCO);
    }
    m.cube(foot + v(0.0, 0.35, 0.0), v(5.0, 0.7, 1.4), CLAY);
    m.rod(foot + v(0.0, 12.0, 0.0), foot + v(0.0, 14.0, 0.0), 0.12, 7, BRASS);
    for i in 0..14 {
        // A star like those that every sign had when rockets were new.
        let a = i as f32 / 14.0 * TAU;
        let long = if i % 2 == 0 { 1.7 } else { 1.0 };
        let c = foot + v(0.0, 14.2, 0.0);
        m.glowing().rod(c, c + v(a.cos() * long, a.sin() * long, (i % 3) as f32 * 0.3 - 0.3), 0.06, 4, if i % 2 == 0 { GOLD } else { LIGHT }).lit();
    }
    for turn in [0.0, PI] {
        let mut face = Shape::new();
        let board = |m: &mut Shape, x: f32, y: f32, size: (f32, f32), edge: Rgb, color: Rgb| {
            signs::board(m, v(x, y, 0.42), size, Corner::Round(0.35), (0.4, 0.14), edge, color);
        };
        board(&mut face, 0.5, 11.0, (6.4, 2.1), GOLD, NIGHT);
        neon(&mut face, Face::Script, "Lucky Lie", v(0.5, 11.05, 0.47), 1.7, 5.6, GOLD);
        board(&mut face, -0.5, 9.1, (5.2, 1.3), PALM, STUCCO);
        write(&mut face, Face::Slab, "CARDS  POOL  NAPS", v(-0.5, 9.1, 0.47), 0.62, 4.7, NIGHT);
        board(&mut face, 0.3, 7.5, (4.4, 1.3), CLAY, NIGHT);
        neon(&mut face, Face::Tube, "VACANCY", v(0.3, 7.5, 0.47), 0.8, 3.8, AQUA);
        m.add(&face, stand(it.x, 0.0, it.s, turn));
    }
    for (i, it) in casino::PALMS.into_iter().enumerate() {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.8, 0.0), (1.15, 0.8), (1.2, 0.95), (1.0, 0.95), (0.95, 0.85), (0.0, 0.85)], 16, |i| if i == 1 { BRASS } else { CLAY });
        let mut tree = Shape::new();
        palm(&mut tree, 6.0 + rand(i as i32, 77) * 2.5, i as i32 + 900);
        m.add(&tree, Transform::from_translation(foot + Vec3::Y * 0.7).with_rotation(Quat::from_rotation_y(i as f32 * 1.3)));
    }
    let it = casino::VALET;
    let mut desk = Shape::new();
    desk.block((0.0, 1.15), (0.5, -0.32, 0.32), (0.56, -0.38, 0.36), PALM);
    desk.block((1.15, 1.22), (0.62, -0.44, 0.42), (0.62, -0.44, 0.42), BRASS);
    signs::board(&mut desk, v(0.0, 0.72, 0.40), (0.98, 0.5), Corner::Round(0.08), (0.04, 0.03), BRASS, NIGHT);
    write(&mut desk, Face::Deco, "VALET", v(0.0, 0.79, 0.415), 0.24, 0.8, GOLD);
    write(&mut desk, Face::Road, "KEYS NOT GUARANTEED BACK", v(0.0, 0.6, 0.415), 0.1, 0.84, CREAM);
    desk.rod(v(0.0, 1.2, -0.2), v(0.0, 2.75, -0.2), 0.035, 6, CHROME);
    for i in 0..8 {
        let a = |i: i32| i as f32 / 8.0 * TAU;
        let p = |a: f32| v(a.cos() * 1.35, 2.45, a.sin() * 1.35 - 0.2);
        let top = v(0.0, 2.95, -0.2);
        desk.tri(top, p(a(i + 1)), p(a(i)), if i % 2 == 0 { CLAY } else { CREAM });
        desk.tri(top, p(a(i)), p(a(i + 1)), 0xB98C6A);
    }
    m.add(&desk, stand(it.x, 0.0, it.s, 0.0));
}

/// The motel, the pool, the highway, and a lot of nothing.
fn around() -> Shape {
    let mut m = Shape::new();
    let half = meet::HALF;
    let street = -FROM + 14.0;
    m.floor((-700.0, 700.0), (-560.0, -FROM + 420.0), -0.06, SAND);
    m.floor((-700.0, 700.0), (street - 5.5, street + 5.5), -0.02, 0x6A5F5C);
    for i in 0..116 {
        let x = -696.0 + i as f32 * 12.0;
        m.floor((x, x + 5.0), (street - 0.1, street + 0.1), 0.0, 0xF2C14E);
    }
    // A low wall towards it.
    for side in [-1.0f32, 1.0] {
        let (c, w) = (side * (half + 6.7) / 2.0, half - 6.7);
        m.cube(v(c, 0.5, -FROM), v(w, 1.0, 0.7), STUCCO);
        m.cube(v(c, 1.06, -FROM), v(w + 0.1, 0.14, 0.9), CLAY);
    }
    m.cube(v(-7.1, 0.6, -FROM), v(0.5, 1.2, 0.5), PALM);
    for i in 0..13 {
        m.cube(v(-6.4 + i as f32, 1.0, -FROM), v(1.0, 0.16, 0.1), if i % 2 == 0 { CREAM } else { CLAY });
    }
    let mut thanks = Shape::new();
    signs::board(&mut thanks, v(0.0, 0.0, 0.2), (4.6, 1.3), Corner::Cut(0.25), (0.14, 0.1), BRASS, 0x1F5E58);
    write(&mut thanks, Face::Slab, "THANK YOU", v(0.0, 0.24, 0.24), 0.5, 3.8, GOLD);
    write(&mut thanks, Face::Road, "FOR DONATING", v(0.0, -0.3, 0.24), 0.36, 3.8, CREAM);
    m.add(&thanks, stand(-10.4, 1.9, FROM, PI));
    m.rod(v(-12.0, 0.9, -FROM), v(-12.0, 1.4, -FROM), 0.07, 6, BRASS);
    m.rod(v(-8.8, 0.9, -FROM), v(-8.8, 1.4, -FROM), 0.07, 6, BRASS);
    let mut rooms = Shape::new();
    motel(&mut rooms);
    m.add(&rooms, stand(-half - WIDE, 0.0, (FROM + FRONT) / 2.0, FRAC_PI_2));
    pool(&mut m);
    desert(&mut m);
    m
}

/// Two floors of rooms along the lot. Its front looks along z.
fn motel(m: &mut Shape) {
    let (w, h, d) = (FRONT - FROM - 4.0, 6.5, 9.0);
    let count = 24;
    m.cube(v(0.0, h / 2.0, -d / 2.0 - 1.6), v(w, h, d), STUCCO);
    m.cube(v(0.0, h + 0.2, -d / 2.0 - 0.7), v(w + 0.8, 0.4, d + 2.4), PALM);
    m.cube(v(0.0, h - 0.06, 0.45), v(w + 0.6, 0.14, 0.12), BRASS);
    m.cube(v(0.0, 3.2, -0.7), v(w, 0.24, 1.9), STONE);
    for (y, thick) in [(4.25, 0.09), (3.45, 0.06)] {
        m.cube(v(0.0, y, 0.16), v(w, thick, 0.08), PALM);
    }
    let step = w / count as f32;
    for i in 0..count {
        let x = -w / 2.0 + (i as f32 + 0.5) * step;
        m.rod(v(x - step / 2.0, 0.0, 0.16), v(x - step / 2.0, h, 0.16), 0.06, 6, PALM);
        for k in 1..6 {
            let x = x - step / 2.0 + k as f32 * step / 6.0;
            m.cube(v(x, 3.85, 0.16), v(0.04, 0.8, 0.04), PALM);
        }
        for floor in 0..2 {
            let r = |k: i32| rand(i * 2 + floor + 1200, k);
            let y = floor as f32 * 3.32;
            let color = [CLAY, PALM, BRASS, 0x3E8E9E][(i + floor * 2) as usize % 4];
            m.cube(v(x - 1.5, y + 1.1, -1.58), v(1.1, 2.2, 0.12), color);
            m.sphere(v(x - 1.1, y + 1.05, -1.48), Vec3::splat(0.05), (3, 5), |_, _| CHROME);
            let c = v(x + 0.9, y + 1.45, -1.58);
            m.cube(c, v(2.3, 1.5, 0.12), 0xFBEBCF);
            let lit = r(1) < 0.35;
            if lit {
                m.glowing();
            }
            m.cube(c + Vec3::Z * 0.03, v(2.1, 1.3, 0.12), if lit { 0xFFDFA0 } else { 0x4F8288 }).lit();
            // Curtains, each drawn as somebody left it.
            let drawn = 0.25 + r(2) * 0.7;
            m.cube(c + v(-1.05 + drawn / 2.0, 0.0, 0.05), v(drawn, 1.3, 0.12), [0xE0A070, 0xD9C08A, 0x8FC0B4][(r(3) * 3.0) as usize % 3]);
            m.cube(v(x + 0.9, y + 0.45, -1.35), v(1.3, 0.5, 0.45), 0xD5C7AE);
        }
    }
}

/// Behind the wall on the right: a pool in the shape of a kidney, chairs, and a board nobody should jump from.
fn pool(m: &mut Shape) {
    let x = meet::HALF + WIDE;
    m.floor((x, x + 46.0), (-FRONT + 4.0, 236.0), 0.02, 0xEBDCC2);
    for i in 0..18 {
        let z = -FRONT + 8.0 + i as f32 * 7.0;
        m.cube(v(x + 0.2, 0.6, z), v(0.35, 1.2, 0.35), STUCCO);
        for y in [0.55, 1.05] {
            m.rod(v(x + 0.2, y, z), v(x + 0.2, y, z + 7.0), 0.05, 5, PALM);
        }
    }
    let c = v(x + 19.0, 0.0, 165.0);
    let edge = |i: i32, out: f32| {
        let a = i as f32 / 40.0 * TAU;
        let r = 9.0 + 2.6 * (a * 2.0).cos() - 1.8 * a.sin() + out;
        c + v(a.cos() * r * 0.85, 0.0, a.sin() * r * 1.25)
    };
    for i in 0..40 {
        let up = |p: Vec3, y: f32| p + Vec3::Y * y;
        m.tri(up(c, 0.05), up(edge(i + 1, 0.0), 0.05), up(edge(i, 0.0), 0.05), 0x55C9CC);
        m.tri(up(c + v(0.0, 0.0, 2.0), 0.06), up(edge(i + 1, -4.0), 0.06), up(edge(i, -4.0), 0.06), 0x35A9B8);
        m.quad(up(edge(i, 0.0), 0.16), up(edge(i + 1, 0.0), 0.16), up(edge(i + 1, 0.7), 0.16), up(edge(i, 0.7), 0.16), if i % 2 == 0 { CREAM } else { CLAY });
    }
    // The board, and what is left of somebody who tried.
    m.cube(c + v(-8.6, 1.0, 0.0), v(4.4, 0.12, 0.7), CREAM);
    m.cube(c + v(-10.0, 0.5, 0.0), v(0.5, 1.0, 0.6), PALM);
    m.lathe(c + v(1.0, 0.08, -4.0), &[(0.45, 0.0), (0.7, 0.12), (0.45, 0.24), (0.38, 0.12), (0.45, 0.0)], 14, |i| [CLAY, CREAM][i % 2]);
    for i in 0..9 {
        let r = |k: i32| rand(i + 1500, k);
        let at = v(x + 3.6, 0.0, 122.0 + i as f32 * 10.5);
        let color = [CLAY, PALM, BRASS][i as usize % 3];
        for k in [-1.2, 1.2] {
            m.cube(at + v(0.4, 0.38, k), v(1.5, 0.1, 0.62), CREAM);
            m.cube(at + v(-0.55, 0.62, k), v(0.55, 0.1, 0.62), CREAM);
            for side in [-0.45, 0.9] {
                m.cube(at + v(side, 0.18, k), v(0.07, 0.36, 0.5), CHROME);
            }
        }
        if r(1) < 0.75 {
            m.rod(at, at + Vec3::Y * 2.6, 0.045, 6, CREAM);
            m.lathe(at + Vec3::Y * 2.25, &[(1.5, 0.0), (0.75, 0.32), (0.0, 0.5)], 10, |k| [color, CREAM][k % 2]);
            m.lathe(at + Vec3::Y * 2.24, &[(0.0, 0.4), (1.5, 0.0)], 10, |_| 0xB98C6A);
        }
    }
    for i in 0..9 {
        let mut tree = Shape::new();
        palm(&mut tree, 9.0 + rand(i, 61) * 5.0, i + 1700);
        m.add(&tree, Transform::from_xyz(x + 34.0 + rand(i, 62) * 9.0, 0.0, 116.0 + i as f32 * 13.0).with_rotation(Quat::from_rotation_y(i as f32 * 2.1)));
    }
}

/// Buttes, cactuses, and a tumbleweed that has given up.
fn desert(m: &mut Shape) {
    for (i, (x, z, wide, high)) in [
        (-330.0, -330.0, 70.0, 62.0), (-190.0, -430.0, 95.0, 84.0), (-40.0, -500.0, 60.0, 54.0), (150.0, -440.0, 110.0, 76.0), (330.0, -300.0, 65.0, 88.0),
        (420.0, -60.0, 80.0, 52.0), (-440.0, -40.0, 90.0, 58.0), (-420.0, 330.0, 80.0, 60.0), (-120.0, 560.0, 90.0, 66.0), (210.0, 590.0, 110.0, 78.0), (440.0, 330.0, 70.0, 60.0),
    ].into_iter().enumerate() {
        let c = v(x, -1.0, z);
        const ROCK: [Rgb; 4] = [0xC9886B, 0xB87257, 0xD39A76, 0xA66350];
        let ring = |r: f32, y: f32| -> Vec<Vec3> {
            (0..=15).map(|k| {
                let a = k as f32 / 15.0 * TAU;
                let rough = 0.82 + 0.36 * rand(i as i32 * 20 + k % 15, 71);
                c + v(a.cos() * r * rough, y, -a.sin() * r * rough * 0.8)
            }).collect()
        };
        let rows = [
            ring(wide * 1.15, 0.0), ring(wide * 0.74, high * 0.32), ring(wide * 0.60, high * 0.36), ring(wide * 0.56, high * 0.60),
            ring(wide * 0.53, high * 0.62), ring(wide * 0.50, high * 0.96), ring(wide * 0.45, high), ring(0.0, high),
        ];
        for (k, pair) in rows.windows(2).enumerate() {
            for j in 0..15 {
                m.quad(pair[0][j], pair[0][j + 1], pair[1][j + 1], pair[1][j], if k >= 5 { 0xE0B08A } else { ROCK[(k + i) % 4] });
            }
        }
    }
    for i in 0..70 {
        let r = |k: i32| rand(i + 1900, k);
        let (a, far) = (r(1) * TAU, 90.0 + r(2) * 190.0);
        let (x, z) = (a.cos() * far * 1.3, 175.0 + a.sin() * far);
        if x.abs() < 112.0 && (60.0..FROM.abs() + 30.0).contains(&z) || (z + FROM - 14.0).abs() < 9.0 {
            continue;
        }
        let foot = v(x, -0.06, z);
        if r(3) < 0.5 {
            let (h, green) = (2.6 + r(4) * 2.6, [0x5E8A5C, 0x4E7F5A][i as usize % 2]);
            m.rod(foot, foot + Vec3::Y * h, 0.32, 8, green).sphere(foot + Vec3::Y * h, Vec3::splat(0.32), (4, 8), |_, _| green);
            for side in [-1.0f32, 1.0] {
                let (y, out, up) = (h * (0.35 + r(5) * 0.2), side * 0.95, 0.8 + r(6) * 0.8);
                let elbow = foot + v(out, y, 0.0);
                m.rod(foot + Vec3::Y * y, elbow, 0.2, 7, green).rod(elbow, elbow + Vec3::Y * up, 0.2, 7, green);
                m.sphere(elbow, Vec3::splat(0.2), (4, 7), |_, _| green).sphere(elbow + Vec3::Y * up, Vec3::splat(0.2), (4, 7), |_, _| green);
            }
        } else {
            m.surface(Surface::Leaves).blob(foot + Vec3::Y * 0.4, v(0.9 + r(4), 0.6, 0.9 + r(5)), 0.5, i, [0x9AA066, 0xB59A5E, 0x86945E][i as usize % 3]).lit();
        }
    }
}

// ------------------------------------------------------------------- People

pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 7] = [Way::Any, Way::Film, Way::Nod, Way::Any, Way::Call, Way::Wave, Way::Fan];
    let who = |i: i32| Character::random(i as u32 * 41 + 7013);
    let edge = meet::HALF + 1.0;
    let mut outside = Vec::new();
    for i in 0..26 {
        let r = |k: i32| rand(i + 2100, k);
        let side = if i % 5 < 3 { -1.0 } else { 1.0 };
        let s = FROM + 9.0 + (i as f32 + r(1) * 0.8) * 5.0;
        let at = stand(side * (edge + r(2) * 1.6), HIGH, s, side * FRAC_PI_2 + (r(3) - 0.5) * 0.9);
        let seat = Seat::new(who(i), at, WAYS[i as usize % WAYS.len()]);
        outside.push(if r(4) < 0.35 && seat.way != Way::Film { seat.with(Holds::Cup) } else { seat });
    }
    // Along the front, and whoever takes the keys.
    outside.extend([-29.0f32, -26.5, -19.0, 17.5, 25.0, 28.0].into_iter().enumerate().map(|(i, x)| {
        Seat::new(who(i as i32 + 60), stand(x, 0.0, -109.4 - rand(i as i32, 5) * 1.2, PI + (rand(i as i32, 6) - 0.5) * 0.9), WAYS[(i * 3 + 1) % WAYS.len()])
    }));
    outside.push(Seat::new(who(75), stand(casino::VALET.x, 0.0, casino::VALET.s + 0.95, PI), Way::Wave));
    vec![outside, room::crowd()]
}

/// The golden ball turns.
/// Both hands over the table, and an eye on everybody.
fn deals(t: f32) -> rig::Pose {
    let mut pose = rig::Pose::default();
    for side in [-1.0f32, 1.0] {
        pose.arm(side, 0.62 + (t * 1.1 + side).sin() * 0.04, 0.10, 0.75);
    }
    pose.turn(rig::Joint::Torso, Quat::from_rotation_x(-0.10 + (t * 1.6).sin() * 0.01));
    pose.turn(rig::Joint::Head, Quat::from_rotation_y((t * 0.45).sin() * 0.45) * Quat::from_rotation_x(-0.10));
    pose
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    drive_by(Road::Casino, commands, meshes, ink, &tag);
    let mut ball = Shape::new();
    ball.surface(Surface::Gold).sphere(Vec3::ZERO, Vec3::splat(0.95), (14, 24), |_, _| GOLD);
    for i in 0..90 {
        // Dimples, evenly spread.
        let y = 1.0 - (i as f32 + 0.5) / 45.0;
        let a = i as f32 * 2.399_963;
        let way = v((1.0 - y * y).sqrt() * a.cos(), y, (1.0 - y * y).sqrt() * a.sin());
        ball.lit().sphere(way * 0.945, Vec3::splat(0.05), (3, 6), |_, _| 0xB87A1E);
    }
    let who = Character::from_text(
        "body=tall; skin=plain:umber; hair=horseshoe:silver; face=moustache:silver; hat=visor:teal/amber; top=tuxedo:ink/teal; bottoms=chinos:ink/ink; shoes=boots:black/amber; gloves=driving:cream",
    );
    let spot = commands.spawn((tag.clone(), room::dealer(), Visibility::default())).id();
    let person = rig::spawn(commands, meshes, ink, &who, spot, 0, None, false);
    commands.entity(person).insert(Moves(How::Dance { step: deals, phase: 0.0 }));
    for (shape, home, how) in details::moving() {
        commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), home, Moves(how)));
    }
    let (cart, home) = room::prize();
    commands.spawn((tag.clone(), Mesh3d(meshes.add(cart.build())), MeshMaterial3d(ink.clone()), home, Moves(How::Turn { home, speed: 0.3 })));
    for lever in [false, true] {
        // Nobody stands on top of the last one.
        let kinds = &[0, 1, 2, 3, casino::DOLLAH][..if lever { 5 } else { 4 }];
        let shapes: Vec<_> = kinds.iter().map(|machine| meshes.add(room::moving(*machine, lever).build())).collect();
        for machine in 0..if lever { casino::MACHINES } else { casino::DOLLAH } {
            let part = reels::Part { machine, lever };
            commands.spawn((tag.clone(), Mesh3d(shapes[characters::kind(machine)].clone()), MeshMaterial3d(ink.clone()), reels::part_at(machine, lever), part));
        }
    }
    let it = casino::FOUNTAIN;
    let home = Transform::from_xyz(it.x, 4.0, -it.s);
    commands.spawn((tag, Mesh3d(meshes.add(ball.build())), MeshMaterial3d(ink.clone()), home, Moves(How::Turn { home, speed: 0.35 })));
}
