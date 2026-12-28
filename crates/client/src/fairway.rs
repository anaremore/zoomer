//! What stands along Long Drive and nowhere else: the longest hole in the world goes through farms into the
//! sunset, and everything big beside it belongs to a golf course.
//!
//! Shapes face +z, which is whoever comes along the road, and stand on y = 0.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use sim::Road;

use crate::{
    art::{Ink, Rgb, Shape, Surface, build_all, scatter},
    coast::{self, wind_pine},
    lettering::Face,
    place::{Drift, bush, olive, table},
    scene::{DARK, Ground, PAINT, ground, near_pine, tree, trunk},
    signs::{Corner, board, write},
    track::{at, facing},
};

const ROAD: Road = Road::LongDrive;

const ORANGE: Rgb = 0xE0733C;
const STRAW: Rgb = 0xE5BE62;
const YELLOW: Rgb = 0xF5B82E;
const CREAM: Rgb = 0xFFF1D6;
const STONE: Rgb = 0xCFA07C;
const NAVY: Rgb = 0x2A3A66;
const TEAL: Rgb = 0x2F6F78;
const TILE: [Rgb; 2] = [0xC65A3A, 0xA94A32];
const OCHRE: [Rgb; 3] = [0xE8AE5C, 0xDB9A55, 0xF0C685];
const LIT: Rgb = 0xFFD58A;
const PANE: Rgb = 0x2E2A4C;
const GRASS: [Rgb; 2] = [0x9A8A3C, 0x86803A];
const NEEDLES: Rgb = 0xA6763F;
const PINES: [Rgb; 2] = [0x2F5B4C, 0x41735A];
/// What one sees of a crown from under it.
const UNDER: Rgb = 0x24483F;
const TRUNK: Rgb = 0x6B3F45;
const ROCK: [Rgb; 2] = [0xA66A58, 0xCB8D70];

/// Where the water is.
const SEA: f32 = -3.2;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Seen from both sides, like cloth.
fn sheet(m: &mut Shape, [a, b, c, d]: [Vec3; 4], color: Rgb) {
    m.quad(a, b, c, d, color).quad(d, c, b, a, color);
}

/// A window in a wall that looks `out`. Its light needs no frame around it to be seen from afar.
fn window(m: &mut Shape, at: Vec3, out: Vec3, (w, h): (f32, f32), lit: bool) {
    let along = Vec3::Y.cross(out);
    let pane = |m: &mut Shape, w: f32, h: f32, far: f32, color: Rgb| {
        let p = |x: f32, y: f32| at + along * x * w / 2.0 + Vec3::Y * y * h / 2.0 + out * far;
        m.quad(p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0), color);
    };
    pane(m, w + 0.36, h + 0.36, 0.05, CREAM);
    if lit {
        m.glowing();
    }
    pane(m, w, h, 0.11, if lit { LIT } else { PANE });
    m.lit();
}

/// A flag that stands out from its pole to the right.
fn flag(m: &mut Shape, foot: Vec3, high: f32, thick: f32, (w, h): (f32, f32), color: Rgb) {
    let top = foot + Vec3::Y * high;
    m.rod(foot, top, thick, 6, CREAM);
    m.sphere(top + Vec3::Y * thick, Vec3::splat(thick * 2.0), (4, 6), |_, _| YELLOW);
    // Narrower towards its end, with one wave in it.
    let p = |t: f32, y: f32| top + v(t * w, y * h * (1.0 - t * 0.25) - h * 0.55 - t * h * 0.08, (t * 5.0).sin() * w * 0.09);
    for i in 0..4 {
        let (a, b) = (i as f32 / 4.0, (i + 1) as f32 / 4.0);
        sheet(m, [p(a, -0.5), p(b, -0.5), p(b, 0.5), p(a, 0.5)], color);
    }
}

// --------------------------------------------------------------- What repeats itself

/// A farm house: `p` is the middle of its floor, and the sizes are half of what it has across and along the road.
fn farm(m: &mut Shape, p: Vec3, (w, h, d): (f32, f32, f32), seed: i32) {
    let wall = OCHRE[(seed.rem_euclid(3)) as usize];
    m.block_at(p.x, (p.y - 2.0, p.y + h), (w, p.z - d, p.z + d), (w, p.z - d, p.z + d), wall);
    m.block_at(p.x, (p.y + h, p.y + h + w * 0.62), (w + 0.7, p.z - d - 0.7, p.z + d + 0.7), (0.1, p.z - d * 0.55, p.z + d * 0.55), TILE[0]);
    m.cube(p + v(-w * 0.4, h + w * 0.5, -d * 0.3), v(1.0, 2.4, 1.0), wall);
    m.cube(p + v(w * 0.1, 1.2, d + 0.06), v(1.5, 2.6, 0.2), TEAL);
    // One in three is lit.
    for (i, y) in [1.9, 4.7].into_iter().filter(|y| y + 1.2 < h).enumerate() {
        for k in 0..3 {
            let on = |n: i32| (i as i32 * 3 + k + n + seed).rem_euclid(3) == 0;
            let t = (k as f32 - 1.0) * 0.62;
            window(m, p + v(-w, y, t * d), Vec3::NEG_X, (1.1, 1.5), on(0));
            if i > 0 || k != 1 {
                window(m, p + v(t * w, y, d), Vec3::Z, (1.1, 1.5), on(1));
            }
        }
    }
}

/// A pine that no light comes through from behind, as the sun is low here.
fn pine(m: &mut Shape, p: Vec3, size: f32, seed: i32) {
    let from = m.count();
    near_pine(m, p, size, seed);
    m.under(from);
}

/// 14 m high and round, with bands and a ladder.
fn silo(m: &mut Shape, p: Vec3) {
    m.lathe(p, &[(2.9, -2.0), (2.9, 11.6)], 14, |_| 0xE8D3AE);
    m.lathe(p, &[(3.1, 11.4), (2.9, 12.4), (1.9, 13.6), (0.0, 14.2)], 14, |_| TEAL);
    for y in [2.6, 5.6, 8.6] {
        m.lathe(p, &[(2.95, y), (3.08, y), (3.08, y + 0.5), (2.95, y + 0.5)], 14, |_| ORANGE);
    }
    for x in [-0.4, 0.4] {
        m.rod(p + v(x - 1.2, 0.0, 3.1), p + v(x - 1.2, 12.2, 3.1), 0.1, 4, NAVY);
    }
}

/// 14 m long, with its doors towards the road that one comes along.
fn barn(m: &mut Shape, p: Vec3, (wall, roof): (Rgb, Rgb)) {
    let (w, h, d) = (4.6, 4.8, 7.0);
    let q = |x: f32, y: f32, z: f32| p + v(x, y, z);
    m.block_at(p.x, (p.y - 2.0, p.y + h), (w, p.z - d, p.z + d), (w, p.z - d, p.z + d), wall);
    for (z, front) in [(d, true), (-d, false)] {
        let (a, b) = (q(-w, h, z), q(w, h, z));
        // Bent in the middle, as barns are.
        let (c, e, top) = (q(w * 0.62, h + 2.3, z), q(-w * 0.62, h + 2.3, z), q(0.0, h + 3.6, z));
        if front { m.quad(a, b, c, e, wall).tri(e, c, top, wall) } else { m.quad(b, a, e, c, wall).tri(c, e, top, wall) };
    }
    for side in [-1.0, 1.0] {
        let edge = [(w + 0.5, h - 0.45), (w * 0.62 + 0.25, h + 2.45), (0.0, h + 3.85)];
        for two in edge.windows(2) {
            let ((x0, y0), (x1, y1)) = (two[0], two[1]);
            let (a, b, c, e) = (q(side * x0, y0, d + 0.6), q(side * x0, y0, -d - 0.6), q(side * x1, y1, -d - 0.6), q(side * x1, y1, d + 0.6));
            if side > 0.0 { m.quad(a, b, c, e, roof) } else { m.quad(b, a, e, c, roof) };
        }
    }
    // White boards on the doors, thick enough to be seen from the road.
    m.cube(q(0.0, 1.95, d + 0.05), v(4.4, 3.8, 0.1), 0x8E4433);
    for (x, y, w, h) in [(0.0, 3.85, 4.8, 0.36), (-2.2, 1.9, 0.36, 3.9), (2.2, 1.9, 0.36, 3.9), (0.0, 1.9, 0.36, 3.9)] {
        m.cube(q(x, y, d + 0.14), v(w, h, 0.12), CREAM);
    }
    for (x, turn) in [(-1.1, 0.5), (1.1, -0.5)] {
        let mut it = Shape::new();
        it.cube(Vec3::ZERO, v(0.3, 4.0, 0.1), CREAM);
        m.add(&it, Transform::from_translation(q(x, 1.9, d + 0.13)).with_rotation(Quat::from_rotation_z(turn)));
    }
    window(m, q(0.0, h + 1.3, d), Vec3::Z, (1.3, 1.3), true);
}

/// Straw, rolled up.
fn roll(m: &mut Shape, p: Vec3, turn: f32) {
    let mut it = Shape::new();
    let r = 1.9;
    it.rod(v(-0.95, r, 0.0), v(0.95, r, 0.0), r, 12, STRAW);
    for side in [-1.0f32, 1.0] {
        let edge = |i: i32, r2: f32, x: f32| v(side * x, r + (i as f32 / 12.0 * TAU).cos() * r2, side * (i as f32 / 12.0 * TAU).sin() * r2);
        for i in 0..12 {
            it.tri(v(side * 0.95, r, 0.0), edge(i + 1, r, 0.95), edge(i, r, 0.95), 0xD3A64C);
            it.tri(v(side * 1.0, r, 0.0), edge(i + 1, r * 0.5, 1.0), edge(i, r * 0.5, 1.0), 0xB9863C);
        }
    }
    m.add(&it, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(turn)));
}

/// What is beside each hundred of the road, as a number for `verge`. Groups with gaps in between them, no farm or row of
/// cypresses twice in the same way, and nothing that hides one of the big things below: 0 to 2 are open fields, 3 to 5
/// groves, 6 a row of cypresses up to a house and 7 one down from it, 8 and 9 farms, 10 one with a silo, and 11 is bare.
pub fn along(hundred: i32) -> usize {
    const FIRST: i32 = -4;
    const ALL: [u8; 36] = [
        9, 3, 11, 11, // behind the start and beside it, where nothing is larger than the tee
        2, 1, 4, 0, 11, 11, 11, 6, 1, 11, // the tee, vines and the mills
        3, 2, 11, 11, 9, 11, 1, 5, 0, 11, 11, // the island, sunflowers and the restaurant
        2, 10, 0, 4, 7, 11, 2, 11, 11, // the hall of pines and the clubhouse
        5, 9,
    ];
    match usize::try_from(hundred - FIRST) {
        Ok(i) if i < ALL.len() => ALL[i] as usize,
        // Out of reach, but in sight.
        _ => [4, 0, 9, 7, 2, 5, 1, 8][hundred.rem_euclid(8) as usize],
    }
}

/// One of the hundreds beside the road, from z = 0 to -100. There is room for what `coast::plan` puts there: on the right
/// up to x = 26 from 12 to 33, 45 to 66 and 78 to 100 m, and all the way to 46 in open fields, for vines.
pub fn verge(kind: usize) -> Shape {
    let mut m = Shape::new();
    let r = |n: i32| scatter(kind as i32 + 50, n);
    let on = |x: f32, along: f32| v(x, ground(x) - 0.05, -along);
    // Big trees are few, so that each of them is a shape of its own against the sky.
    match kind {
        0..=2 => {
            let (x, along) = [(21.5, 39.0), (20.0, 72.0), (56.0, 30.0)][kind];
            pine(&mut m, on(x, along), [1.75, 1.5, 1.7][kind], 300 + kind as i32);
            for i in 0..4 {
                let (x, along) = (52.0 + r(i) * 26.0, 8.0 + i as f32 * 24.0 + r(i + 10) * 10.0);
                roll(&mut m, on(x, along), r(i + 20) * 3.0);
            }
            for i in 0..3 {
                tree(&mut m, on(95.0 + r(i + 30) * 60.0, 20.0 + i as f32 * 16.0), 1.5 + r(i + 40) * 0.8, (i as usize + kind) % 2);
            }
        }
        3..=5 => {
            // Close together, the tallest in the middle, and one that the wind has bent.
            let from = [14.0, 36.0, 52.0][kind - 3];
            for (i, (x, along, size)) in [(28.0, 14.0, 1.95), (35.0, 24.0, 1.6), (31.0, 5.0, 1.35)].into_iter().enumerate() {
                pine(&mut m, on(x + r(i as i32) * 2.0, from + along), size, 310 + kind as i32 * 5 + i as i32);
            }
            for (i, (x, along, size)) in [(42.0, 12.0, 1.7), (47.0, 27.0, 1.4), (39.0, 34.0, 1.2)].into_iter().enumerate() {
                tree(&mut m, on(x, from + along), size + r(i as i32 + 5) * 0.3, 0);
            }
            let mut it = Shape::new();
            wind_pine(&mut it, 1.7, kind as i32);
            m.add(&it, Transform::from_translation(on(27.5, from + 30.0)));
            for i in 0..3 {
                bush(&mut m, on(27.0 + r(i + 50) * 14.0, from + r(i + 60) * 34.0), 1.5, i, PINES[1]);
            }
        }
        6 => {
            // A drive that climbs up to a house.
            let from = 22.0;
            for i in 0..6 {
                let t = i as f32;
                tree(&mut m, on(27.0 + t * 7.0, from + t * 2.6), 1.62 - t * 0.09, 1);
            }
            let x = 76.0;
            farm(&mut m, on(x, from + 22.0) + Vec3::Y * 0.4, (5.0, 6.6, 5.5), kind as i32);
            tree(&mut m, on(90.0, from + 8.0), 2.0, 0);
        }
        7 => {
            // A larger one close to the road, whose trees get smaller away from it.
            farm(&mut m, on(38.0, 34.0) + Vec3::Y * 0.4, (7.0, 9.4, 7.0), 8);
            for i in 0..7 {
                let t = i as f32;
                tree(&mut m, on(50.0 + t * 7.6, 34.0 - t * 1.5), 2.35 - t * 0.2, 1);
            }
        }
        8..=10 => {
            let turn = kind as i32 - 8;
            let (a, b, c) = [(28.0, 62.0, 44.0), (70.0, 30.0, 48.0), (22.0, 46.0, 72.0)][turn as usize];
            farm(&mut m, on(56.0, a), (5.2, 6.6, 6.0), kind as i32);
            farm(&mut m, on(66.0, b), (4.2, 4.2, 5.0), kind as i32 + 1);
            barn(&mut m, on(50.0, c), if kind == 10 { (0x3F7A74, STRAW) } else { (0xB65A3C, TILE[1]) });
            if kind == 10 {
                silo(&mut m, on(41.4, c - 2.0));
            }
            for i in 0..4 {
                let mut it = Shape::new();
                olive(&mut it, 1.5 + r(i) * 0.4, kind as i32 * 9 + i);
                let place = on(30.0 + r(i + 10) * 7.0, 37.0 + i as f32 * 17.0 + r(i + 20) * 5.0);
                m.add(&it, Transform::from_translation(place).with_rotation(Quat::from_rotation_y(r(i + 30) * 6.0)));
            }
            tree(&mut m, on(47.0, a + 12.0), 1.5, 1);
            tree(&mut m, on(49.5, a + 15.0), 1.25, 1);
            pine(&mut m, on(75.0, c), 1.9, 330 + kind as i32);
        }
        _ => {
            for i in 0..4 {
                tree(&mut m, on(92.0 + r(i) * 60.0, 12.0 + i as f32 * 22.0), 1.4 + r(i + 10) * 0.6, i as usize % 2);
            }
        }
    }
    // On the side of the sea, hardly anything stands in front of the sun.
    if kind != 11 {
        for i in 0..2 {
            tree(&mut m, v(-15.6 - r(i + 100) * 2.4, -0.05, -(24.0 + i as f32 * 40.0 + r(i + 110) * 8.0)), 0.9 + r(i + 120) * 0.4, 2);
        }
        for i in 0..3 {
            let (at, s) = (v(-38.0 - r(i + 130) * 38.0, -3.4, -r(i + 140) * 100.0), 0.8 + r(i + 150) * 2.2);
            m.sphere(at, v(1.5, 1.0, 1.2) * s, (4, 6), |_, _| 0xB97A62);
        }
    }
    if let 2 | 4 | 9 = kind {
        pine(&mut m, v(-17.4, -0.05, -36.0), 1.7, 340 + kind as i32);
    }
    m
}

// ----------------------------------------------------------------------- The big ones

/// A water tower: a ball on a tee, 34 m high and as stout as a tee is, or it would be a needle from the start.
pub fn big_tee(m: &mut Shape) {
    m.lathe(Vec3::ZERO, &[(5.3, -1.5), (5.3, 0.5), (4.1, 0.5)], 14, |_| STONE);
    let tee = [(4.1, 0.5), (2.8, 4.0), (2.2, 9.0), (2.6, 12.8), (4.2, 15.2), (6.3, 16.7), (6.3, 17.6), (5.0, 17.6)];
    m.lathe(Vec3::ZERO, &tee, 16, |i| if i == 5 { 0xF08F55 } else { ORANGE });
    let (c, big) = (v(0.0, 24.6, 0.0), 8.8);
    let round: Vec<(f32, f32)> = (0..=12).map(|i| (i as f32 / 12.0 * PI).sin_cos()).map(|(r, y)| (r * big, -y * big)).collect();
    m.lathe(c, &round, 22, |_| CREAM);
    // Dimples, as evenly as seeds in a flower, on the side that is seen.
    for i in 0..120 {
        let y = 1.0 - (i as f32 + 0.5) / 60.0;
        let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
        let way = v(cos * (1.0 - y * y).sqrt(), y, sin * (1.0 - y * y).sqrt());
        if way.z < -0.3 || !(-0.75..0.94).contains(&y) {
            continue;
        }
        let (from, turn) = (m.count(), Quat::from_rotation_arc(Vec3::Z, way));
        let edge = |k: i32| c + way * big * 1.004 + turn * (Quat::from_rotation_z(k as f32 / 7.0 * TAU) * Vec3::X) * 0.9;
        for k in 0..7 {
            m.tri(c + way * big * 1.004, edge(k), edge(k + 1), 0xECD3AE);
        }
        m.bend(from, |_| way);
    }
    // A walk around the cup, for whoever has to clean it.
    m.lathe(Vec3::ZERO, &[(3.0, 13.6), (7.7, 14.2), (7.7, 14.65), (3.7, 14.65)], 14, |_| NAVY);
    for i in 0..10 {
        let p = |i: i32, y: f32| Quat::from_rotation_y(i as f32 / 10.0 * TAU) * v(7.3, y, 0.0);
        m.rod(p(i, 14.6), p(i, 15.9), 0.13, 4, NAVY).rod(p(i, 15.9), p(i + 1, 15.9), 0.13, 4, NAVY);
    }
    for x in [-0.45, 0.45] {
        m.rod(v(x, 0.4, 4.3), v(x, 14.3, 3.9), 0.1, 4, NAVY);
    }
    for i in 0..14 {
        let t = i as f32 / 14.0;
        m.rod(v(-0.45, 1.2 + t * 13.0, 4.28 - t * 0.37), v(0.45, 1.2 + t * 13.0, 4.28 - t * 0.37), 0.09, 4, NAVY);
    }
    m.rod(c + Vec3::Y * 8.7, c + Vec3::Y * 9.8, 0.14, 5, NAVY);
    m.glowing().sphere(c + Vec3::Y * 10.0, Vec3::splat(0.5), (5, 7), |_, _| 0xFFC56A).lit();
}

/// What it asks for, on a board of its own.
pub fn no_hitting(m: &mut Shape) {
    for x in [-3.6, 3.6] {
        m.rod(v(x, -1.0, -0.25), v(x, 4.4, -0.25), 0.16, 6, TRUNK);
    }
    board(m, v(0.0, 3.5, 0.0), (10.0, 2.5), Corner::Round(0.35), (0.22, 0.18), CREAM, NAVY);
    write(m, Face::Slab, "PLEASE DON'T HIT", v(0.0, 3.5, 0.05), 1.75, 9.0, CREAM);
}

/// The hub of its sails.
const HUB: Vec3 = Vec3::new(0.0, 13.9, 4.2);

/// A windmill without its sails, which turn.
pub fn windmill(m: &mut Shape) {
    // On a mound, so that it stands above the vines and trees around it.
    m.lathe(v(0.0, -2.6, 0.0), &[(17.0, -1.6), (11.0, 1.5), (6.4, 2.7), (0.0, 2.7)], 14, |i| GRASS[i % 2]);
    m.lathe(Vec3::ZERO, &[(4.7, -0.4), (4.5, 1.5), (4.1, 1.5)], 14, |_| STONE);
    m.lathe(Vec3::ZERO, &[(4.1, 1.5), (3.35, 7.5), (2.8, 13.0)], 14, |_| CREAM);
    m.lathe(Vec3::ZERO, &[(2.8, 12.7), (3.35, 12.9), (3.3, 13.7), (2.3, 15.7), (0.0, 16.9)], 14, |i| TILE[usize::from(i < 2)]);
    m.rod(v(0.0, HUB.y, 1.0), HUB, 0.4, 7, TRUNK);
    m.cube(v(0.0, 2.6, 3.75), v(2.2, 3.5, 0.9), STONE).cube(v(0.0, 2.5, 3.95), v(1.6, 3.0, 0.7), TEAL);
    for (x, y, z) in [(0.9, 7.0, 3.35), (-0.7, 10.2, 3.0)] {
        m.cube(v(x, y, z - 0.05), v(1.35, 1.75, 0.5), STONE);
        m.glowing().cube(v(x, y, z), v(0.95, 1.35, 0.5), LIT).lit();
    }
}

/// Four of them, around the origin.
pub fn mill_sails(m: &mut Shape) {
    let mut one = Shape::new();
    one.rod(Vec3::ZERO, v(0.0, 9.4, 0.0), 0.2, 5, TRUNK);
    // Cloth on a frame, with a bright end that shows how it turns.
    for (from, to, color) in [(1.9, 6.9, CREAM), (6.9, 9.2, ORANGE)] {
        sheet(&mut one, [v(0.1, from, 0.05), v(2.4, from, 0.35), v(2.4, to, 0.35), v(0.1, to, 0.05)], color);
    }
    one.rod(v(2.4, 1.8, 0.35), v(2.4, 9.3, 0.35), 0.11, 4, TRUNK);
    for y in [1.9, 4.4, 6.9, 9.2] {
        one.rod(v(0.0, y, 0.05), v(2.45, y, 0.37), 0.13, 4, TRUNK);
    }
    for i in 0..4 {
        m.add(&one, Transform::from_rotation(Quat::from_rotation_z(i as f32 * PI / 2.0)));
    }
    m.sphere(v(0.0, 0.0, 0.2), v(0.85, 0.85, 0.7), (5, 8), |_, _| TILE[1]);
}

/// A green in the sea, with a flag that one sees from 300 m away. y = 0 is the water.
pub fn island_green(m: &mut Shape) {
    const AROUND: usize = 22;
    // Like a kidney, and higher at the back: from the road one would only see its edge otherwise.
    let edge = |i: usize, size: f32| {
        let a = (i % AROUND) as f32 / AROUND as f32 * TAU;
        let dent = (-((a - 4.6) / 0.6).powi(2)).exp() * 0.3;
        (a.cos() * 14.0 * (1.0 - dent) * size, -a.sin() * 9.5 * (1.0 - dent) * size)
    };
    let high = |z: f32| 2.0 + (9.5 - z) / 19.0 * 3.8;
    let ring = |size: f32, y: &dyn Fn(usize, f32) -> f32| (0..=AROUND).map(|i| { let (x, z) = edge(i, size); v(x, y(i % AROUND, z), z) }).collect::<Vec<_>>();
    let rough = |i: usize, k: i32| scatter(i as i32, k + 70);
    let rows = [
        ring(1.24, &|_, _| -1.4),
        ring(1.14, &|i, z| high(z) * 0.3 + rough(i, 0) * 0.8),
        ring(1.03, &|i, z| high(z) * 0.75 + rough(i, 1) * 0.5),
        ring(1.0, &|_, z| high(z)),
    ];
    for two in rows.windows(2).enumerate() {
        let (k, two) = two;
        for i in 0..AROUND {
            m.quad(two[0][i], two[0][i + 1], two[1][i + 1], two[1][i], ROCK[(rough(i, k as i32 + 5) * 1.99) as usize]);
        }
    }
    let (outer, inner) = (ring(1.0, &|_, z| high(z)), ring(0.86, &|_, z| high(z) + 0.12));
    let middle = v(0.0, high(0.0) + 0.3, 0.0);
    for i in 0..AROUND {
        m.quad(outer[i], outer[i + 1], inner[i + 1], inner[i], 0x4C9460);
        m.tri(inner[i], inner[i + 1], middle, 0x74B45C);
    }
    let slope = Quat::from_rotation_x((3.8f32 / 19.0).atan());
    let mut lying = |x: f32, z: f32, (w, d): (f32, f32), up: f32, color: Rgb| {
        let p = |i: usize| v(x, high(z) + 0.24 + up, z) + slope * v((i as f32 / 12.0 * TAU).cos() * w, 0.0, -(i as f32 / 12.0 * TAU).sin() * d);
        for i in 0..12 {
            m.tri(p(i), p(i + 1), v(x, high(z) + 0.24 + up, z), color);
        }
    };
    lying(5.6, 3.6, (4.0, 2.5), 0.05, 0xF1C484);
    lying(5.9, 4.0, (2.8, 1.5), 0.12, 0xDDA765);
    lying(-2.0, -1.4, (0.8, 0.7), 0.12, DARK);
    flag(m, v(-2.0, high(-1.4), -1.4), 25.0, 0.38, (11.0, 6.4), TEAL);
    // There are only 18 on land.
    for (z, turn) in [(0.75, 0.0), (-0.75, PI)] {
        let mut it = Shape::new();
        write(&mut it, Face::Slab, "19", Vec3::ZERO, 5.4, 6.0, CREAM);
        m.add(&it, Transform::from_xyz(3.2, high(-1.4) + 21.1, -0.9 + z).with_rotation(Quat::from_rotation_y(turn)));
    }
    let mut it = Shape::new();
    wind_pine(&mut it, 1.55, 77);
    m.add(&it, Transform::from_xyz(-10.4, high(-1.0), -1.0));
    // How they got there.
    let mut hull = Shape::new();
    hull.block((0.0, 0.8), (0.5, -1.7, 1.7), (0.95, -2.2, 2.4), CREAM).cube(v(0.0, 0.83, 0.0), v(1.3, 0.06, 3.4), TRUNK).cube(v(0.0, 0.9, 0.3), v(1.7, 0.1, 0.5), ORANGE);
    m.add(&hull, Transform::from_xyz(14.6, -0.1, 6.4).with_rotation(Quat::from_rotation_y(0.7)));
}

/// How high its rooms are above the road.
const DECK: f32 = 9.0;
/// Behind what of it nobody sees a ball: see `scene::Over`.
pub const HOUSE: (f32, f32, f32, fn(f32) -> Option<(f32, f32)>) = (1545.0, 7.5, -7.5, |x| (x.abs() < 21.0).then_some((DECK, 20.6)));

/// A restaurant on a bridge over all of the road, from the years when that was the future. z = 0 is its middle. Only from
/// `DECK` up is anything over the road.
pub fn halfway_house(m: &mut Shape) {
    let (deep, wide) = (6.0, 20.4);
    // Its towers, with the stairs behind glass.
    for side in [-1.0, 1.0] {
        let x = side * 18.0;
        m.cube(v(x, 9.0, 0.0), v(4.6, 21.0, 10.0), CREAM);
        m.cube(v(x, 0.4, 0.0), v(5.0, 1.6, 10.4), STONE);
        m.cube(v(x, 19.7, 0.0), v(5.2, 0.6, 10.6), ORANGE);
        for (z, out) in [(5.0, 1.0), (-5.0, -1.0)] {
            // One tall window with flights of stairs across it.
            m.glowing().cube(v(x, 5.4, z), v(2.2, 7.0, 0.2), LIT).lit();
            for i in 0..4 {
                let mut it = Shape::new();
                it.cube(Vec3::ZERO, v(2.7, 0.3, 0.16), 0x8E4433);
                let turn = if i % 2 == 0 { 0.56 } else { -0.56 };
                m.add(&it, Transform::from_xyz(x, 2.8 + i as f32 * 1.7, z + out * 0.12).with_rotation(Quat::from_rotation_z(turn)));
            }
            for k in [-1.0, 1.0] {
                m.cube(v(x + k * 1.65, 9.6, z), v(0.5, 19.6, 0.5), ORANGE);
            }
        }
    }
    // What is seen from below: beams, and lamps between them.
    m.cube(v(0.0, DECK + 0.5, 0.0), v(wide * 2.0, 1.0, deep * 2.0), STONE);
    for i in 0..6 {
        let z = (i as f32 - 2.5) * 2.1;
        m.cube(v(0.0, DECK + 0.02, z), v(31.4, 0.5, 0.5), 0xB98A66);
    }
    for x in [-9.0, 0.0, 9.0] {
        m.glowing().cube(v(x, DECK - 0.02, 0.0), v(3.4, 0.16, 1.0), 0xFFE9B8).lit();
    }
    // The room, with an edge all around that says where it is.
    let floor = DECK + 1.0;
    m.cube(v(0.0, DECK + 0.62, 0.0), v(wide * 2.0 + 0.3, 1.34, deep * 2.0 + 0.4), ORANGE);
    m.cube(v(0.0, floor + 2.1, 0.0), v(31.4, 4.2, 9.4), 0xE9B98A);
    for out in [-1.0, 1.0f32] {
        let mut face = Shape::new();
        face.cube(v(0.0, floor + 0.65, 0.1), v(31.3, 0.9, 0.5), CREAM);
        face.glowing();
        face.quad(v(-15.7, floor + 1.1, 0.06), v(15.7, floor + 1.1, 0.06), v(15.7, floor + 3.7, 0.06), v(-15.7, floor + 3.7, 0.06), LIT);
        // Whoever sits at the windows is only a dark shape.
        for i in 0..11 {
            let q = |k: i32| scatter(i, k + 90);
            let x = -14.0 + i as f32 * 2.8 + q(0) * 0.8;
            if i % 4 == 2 {
                continue;
            }
            face.lit();
            let shade = 0x8E5A4A;
            face.disc(v(x, floor + 2.35, 0.09), 0.34, shade);
            face.quad(v(x - 0.5, floor + 1.1, 0.09), v(x + 0.5, floor + 1.1, 0.09), v(x + 0.36, floor + 2.02, 0.09), v(x - 0.36, floor + 2.02, 0.09), shade);
        }
        face.lit();
        for i in 0..=11 {
            face.cube(v((i as f32 / 11.0 * 2.0 - 1.0) * 15.5, floor + 2.4, 0.22), v(0.32, 2.7, 0.32), CREAM);
        }
        let turn = if out > 0.0 { 0.0 } else { PI };
        m.add(&face, Transform::from_xyz(0.0, 0.0, out * 4.7).with_rotation(Quat::from_rotation_y(turn)));
    }
    // A roof that is folded like paper, as they liked it then.
    let roof = floor + 4.2;
    let folds = 8;
    let step = 32.6 / folds as f32;
    for i in 0..folds {
        let x = -16.3 + i as f32 * step;
        let (a, b, c) = (x, x + step / 2.0, x + step);
        let (z0, z1) = (deep + 1.3, -deep - 1.3);
        for ((x0, y0), (x1, y1), color) in [((a, 0.0), (b, 1.5), 0xEE8A4C), ((b, 1.5), (c, 0.0), ORANGE)] {
            let p = |x: f32, y: f32, z: f32| v(x, roof + y, z);
            m.quad(p(x0, y0 + 0.45, z0), p(x1, y1 + 0.45, z0), p(x1, y1 + 0.45, z1), p(x0, y0 + 0.45, z1), color);
            m.quad(p(x0, y0, z1), p(x1, y1, z1), p(x1, y1, z0), p(x0, y0, z0), 0xCFA07C);
            m.quad(p(x0, y0, z0), p(x1, y1, z0), p(x1, y1 + 0.45, z0), p(x0, y0 + 0.45, z0), CREAM);
            m.quad(p(x1, y1, z1), p(x0, y0, z1), p(x0, y0 + 0.45, z1), p(x1, y1 + 0.45, z1), CREAM);
        }
        m.tri(v(a, roof, 4.7), v(c, roof, 4.7), v(b, roof + 1.5, 4.7), CREAM).tri(v(c, roof, -4.7), v(a, roof, -4.7), v(b, roof + 1.5, -4.7), CREAM);
    }
    // Its name on top, for both directions.
    for (z, turn) in [(3.2, 0.0), (-3.2, PI)] {
        let mut it = Shape::new();
        board(&mut it, Vec3::ZERO, (27.0, 3.9), Corner::Round(0.8), (0.5, 0.3), CREAM, NAVY);
        write(&mut it, Face::Slab, "HALFWAY HOUSE", v(0.0, 0.0, 0.06), 3.7, 24.6, CREAM);
        for x in [-11.0, -4.0, 4.0, 11.0] {
            it.rod(v(x, -4.2, -0.9), v(x, 1.0, -0.65), 0.17, 5, DARK);
        }
        m.add(&it, Transform::from_xyz(0.0, roof + 4.5, z).with_rotation(Quat::from_rotation_y(turn)));
    }
    let mut it = Shape::new();
    sandwich(&mut it);
    m.add(&it, Transform::from_xyz(18.0, 20.0, 0.6).with_rotation(Quat::from_rotation_y(-0.25)).with_scale(v(1.05, 1.7, 1.05)));
    // A sun to look at and a table each, for those who don't like stairs.
    for (side, z) in [(-1.0, 8.6), (1.0, 8.6), (-1.0, 12.2), (1.0, 12.2)] {
        let mut it = Shape::new();
        table(&mut it, if z > 10.0 { ORANGE } else { TEAL });
        m.add(&it, Transform::from_xyz(side * 17.6, -0.05, z).with_scale(Vec3::splat(1.25)));
    }
}

/// A sand wedge with a tee instead of a toothpick.
fn sandwich(m: &mut Shape) {
    let corners = [v(-3.4, 0.0, 2.0), v(3.4, 0.0, 2.0), v(0.0, 0.0, -3.0)];
    let layer = |m: &mut Shape, (low, high): (f32, f32), size: f32, color: Rgb| {
        let p = |i: usize, y: f32| corners[i % 3] * size + Vec3::Y * y;
        for i in 0..3 {
            m.quad(p(i, low), p(i + 1, low), p(i + 1, high), p(i, high), color);
        }
        m.tri(p(0, high), p(1, high), p(2, high), color).tri(p(2, low), p(1, low), p(0, low), color);
    };
    // Leaves and cheese look out from between the bread.
    for (y, size, color) in [((0.1, 0.9), 1.0, 0xE9BE7A), ((0.9, 1.2), 1.12, 0x6F9A45), ((1.2, 1.65), 1.02, 0xD0643C), ((1.65, 1.95), 1.13, 0xF7C63E), ((1.95, 2.75), 1.0, 0xE9BE7A)] {
        layer(m, y, size, color);
    }
    layer(m, (2.75, 2.9), 0.97, 0xC98B3A);
    m.lathe(v(0.0, 2.9, 0.3), &[(0.16, 0.0), (0.16, 1.5), (0.62, 2.2), (0.62, 2.4), (0.0, 2.4)], 8, |_| CREAM);
    m.sphere(v(0.0, 3.6, 0.3), v(0.62, 0.5, 0.62), (5, 8), |_, _| 0x6F8A42);
}

/// One of the hall: 16 m high, it leans to -x and its crown reaches 10 m out along the road.
pub fn tall_pine(m: &mut Shape, seed: i32) {
    let r = |i: i32| scatter(seed, i + 640);
    let (knee, fork) = (v(-0.2 - r(0) * 0.5, 5.6, r(1) - 0.5), v(-1.0, 10.4, 0.0));
    trunk(m, &[(v(0.0, -0.9, 0.0), 0.62), (knee, 0.54), (fork, 0.46)], 7);
    let c = v(-2.3, 13.4, 0.0);
    let from = m.count();
    let mut lobes: Vec<(Vec3, Vec3)> = vec![(c + v(0.2, 1.5, 0.0), v(6.2, 2.0, 7.4))];
    for i in 0..8 {
        let a = (i as f32 + r(2) * 0.4) / 8.0 * TAU;
        let wide = 3.9 + r(i + 10) * 0.8;
        lobes.push((c + v(a.cos() * 5.8, r(i + 20) * 0.7, a.sin() * 7.4), v(wide, 1.45 + r(i + 30) * 0.35, wide + 0.5)));
    }
    m.surface(Surface::Leaves);
    for (at, size) in &lobes {
        m.sphere(*at, *size, (4, 9), |row, _| if row < 2 { UNDER } else { PINES[1] });
    }
    m.bend(from, |p| (p - c) * v(1.0, 4.0, 1.0));
    // One dark ceiling, with the light only on its edge.
    m.under(from);
    m.lit();
    for i in [1, 3, 5, 7] {
        m.rod(fork - Vec3::Y * 0.6, lobes[i].0 - Vec3::Y * 0.4, 0.24, 5, TRUNK);
    }
}

/// Where the drive ends: a long house with a clock tower in its middle, and everybody is still up.
pub fn clubhouse(m: &mut Shape) {
    let (w, h, d) = (22.5, 7.6, 5.5);
    // The lawn it stands on.
    m.block((-4.0, 0.0), (28.0, -12.0, 17.0), (25.5, -9.0, 13.5), GRASS[0]);
    m.cube(v(0.0, h / 2.0, 0.0), v(w * 2.0, h, d * 2.0), CREAM);
    m.cube(v(0.0, 0.3, 0.0), v(w * 2.0 + 0.4, 1.0, d * 2.0 + 0.4), STONE);
    m.block((h, h + 5.4), (w + 1.2, -d - 1.2, d + 1.2), (w - 6.0, -0.2, 0.2), TILE[0]);
    m.cube(v(0.0, h - 0.1, 0.0), v(w * 2.0 + 2.0, 0.4, d * 2.0 + 2.0), PAINT);
    for i in 0..10 {
        let x = (i as f32 - 4.5) * 4.6;
        if (4..6).contains(&i) {
            continue;
        }
        window(m, v(x, 5.7, d), Vec3::Z, (1.7, 2.0), i % 3 != 1);
        window(m, v(x, 2.0, d), Vec3::Z, (2.2, 2.7), i % 3 != 2);
    }
    for (k, z) in [-3.0, 0.0, 3.0].into_iter().enumerate() {
        window(m, v(-w, 5.7, z), Vec3::NEG_X, (1.4, 2.0), k != 1);
        window(m, v(-w, 2.2, z), Vec3::NEG_X, (1.4, 2.0), true);
    }
    // A deep porch, under a roof of its own.
    m.block((3.75, 4.25), (w - 0.5, d - 0.1, d + 5.0), (w - 0.5, d - 0.1, d + 4.6), TILE[1]);
    m.cube(v(0.0, 0.25, d + 2.4), v(w * 2.0 - 1.0, 0.5, 5.0), 0xB98A66);
    for i in 0..10 {
        m.cube(v((i as f32 / 9.0 * 2.0 - 1.0) * (w - 1.2), 2.1, d + 4.3), v(0.5, 3.5, 0.5), PAINT);
    }
    // Gables to both sides of the tower.
    for x in [-13.8, 13.8] {
        let (a, b, top) = (v(x - 3.6, h, d + 0.4), v(x + 3.6, h, d + 0.4), v(x, h + 4.0, d + 0.4));
        m.tri(a, b, top, CREAM);
        let back = v(x, h + 4.0, 0.6);
        let (e, f, tip) = (v(x - 4.2, h - 0.4, d + 0.9), v(x + 4.2, h - 0.4, d + 0.9), v(x, h + 4.35, d + 0.9));
        m.tri(e, tip, v(x - 4.2, h - 0.4, d - 0.6), TILE[1]).tri(tip, back, v(x - 4.2, h - 0.4, d - 0.6), TILE[1]);
        m.tri(tip, f, v(x + 4.2, h - 0.4, d - 0.6), TILE[1]).tri(back, tip, v(x + 4.2, h - 0.4, d - 0.6), TILE[1]);
        window(m, v(x, h + 1.4, d + 0.4), Vec3::Z, (1.6, 1.6), true);
    }
    // The tower. It is always time for one more.
    m.cube(v(0.0, 8.6, 3.4), v(6.0, 17.2, 6.0), OCHRE[2]);
    m.cube(v(0.0, 17.2, 3.4), v(6.9, 0.7, 6.9), PAINT);
    m.block((17.5, 22.0), (3.6, -0.2, 7.0), (0.1, 3.3, 3.5), TILE[0]);
    let mut dial = Shape::new();
    dial.disc(Vec3::ZERO, 2.25, NAVY).glowing().disc(Vec3::Z * 0.06, 1.95, 0xFFF0C8).lit();
    for i in 0..12 {
        let mut it = Shape::new();
        it.quad(v(-0.09, 1.35, 0.0), v(0.09, 1.35, 0.0), v(0.09, 1.75, 0.0), v(-0.09, 1.75, 0.0), NAVY);
        dial.add(&it, Transform::from_xyz(0.0, 0.0, 0.1).with_rotation(Quat::from_rotation_z(i as f32 / 12.0 * TAU)));
    }
    for (long, wide, turn, z) in [(1.05, 0.17, -2.2, 0.14), (1.6, 0.11, 0.75, 0.18)] {
        let mut it = Shape::new();
        it.quad(v(-wide, -0.25, 0.0), v(wide, -0.25, 0.0), v(wide * 0.5, long, 0.0), v(-wide * 0.5, long, 0.0), NAVY);
        dial.add(&it, Transform::from_xyz(0.0, 0.0, z).with_rotation(Quat::from_rotation_z(turn)));
    }
    m.add(&dial, Transform::from_xyz(0.0, 13.8, 6.42));
    m.add(&dial, Transform::from_xyz(-3.02, 13.8, 3.4).with_rotation(Quat::from_rotation_y(-PI / 2.0)));
    window(m, v(0.0, 9.4, 6.4), Vec3::Z, (1.6, 2.4), true);
    m.cube(v(0.0, 1.8, 6.4), v(2.8, 3.0, 0.3), TEAL);
    flag(m, v(0.0, 21.8, 3.4), 4.6, 0.12, (3.2, 1.8), YELLOW);
    // Where they practice, with four holes and four excuses.
    m.lathe(v(-8.0, -0.4, 13.0), &[(13.0, -4.2), (8.7, 0.2)], 16, |_| GRASS[1]);
    m.lathe(v(-8.0, -0.4, 13.0), &[(8.5, 0.1), (8.5, 0.3), (7.6, 0.75), (0.0, 0.8)], 16, |_| 0x5FA05A);
    for (x, z, color) in [(-13.0, 12.0, ORANGE), (-9.0, 16.0, YELLOW), (-5.6, 11.0, TEAL), (-3.4, 14.6, CREAM)] {
        flag(m, v(x, 0.3, z), 3.2, 0.07, (1.4, 0.8), color);
    }
    // Lamps from the porch out over the lawn.
    for x in [-19.0, -1.0, 17.0] {
        let end = v(x + 4.0, 5.4, 16.5);
        m.rod(end - Vec3::Y * 8.0, end, 0.13, 5, TRUNK);
        m.glowing();
        for i in 1..9 {
            let t = i as f32 / 9.0;
            let c = v(x, 6.2, d + 4.4).lerp(end, t) - Vec3::Y * 4.4 * t * (1.0 - t);
            m.sphere(c, Vec3::splat(0.24), (3, 5), |_, _| 0xFFE3A3);
        }
        m.lit();
    }
}

/// The board of the club, which has not grown since `country::CLUB`.
pub fn members(m: &mut Shape) {
    for x in [-4.6, 4.6] {
        m.cube(v(x, 2.3, -0.2), v(0.55, 6.1, 0.55), STONE);
        m.sphere(v(x, 5.7, -0.2), Vec3::splat(0.5), (5, 8), |_, _| CREAM);
    }
    board(m, v(0.0, 3.3, 0.1), (11.0, 3.8), Corner::Round(0.4), (0.3, 0.16), YELLOW, 0x2F5B4C);
    write(m, Face::Slab, "LONG DRIVE CLUB", v(0.0, 4.2, 0.15), 1.5, 9.9, CREAM);
    write(m, Face::Slab, "BOTH MEMBERS WELCOME", v(0.0, 2.45, 0.15), 1.5, 10.0, CREAM);
}

// ------------------------------------------------------------------------- Where

/// Right of the road, along it and how large, for each mill.
const MILLS: [(f32, f32, f32); 3] = [(44.0, 520.0, 1.0), (58.0, 570.0, 1.25), (50.0, 620.0, 1.1)];
/// The sunflowers, along the road.
const FIELD: (f32, f32) = (1180.0, 1330.0);
/// Where the pines close over the road.
const HALL: (f32, f32) = (1900.0, 2060.0);
const PAIRS: usize = 9;

fn stand(x: f32, y: f32, s: f32, turn: f32) -> Transform {
    Transform::from_translation(at(ROAD, x, y, s)).with_rotation(facing(ROAD, s, 0.0) * Quat::from_rotation_y(turn))
}

/// All of the big ones that stand still, in world space.
pub fn build() -> Vec<Shape> {
    let one = |draw: fn(&mut Shape), place: Transform| {
        move || {
            let (mut it, mut m) = (Shape::new(), Shape::new());
            draw(&mut it);
            m.add(&it, place);
            m
        }
    };
    build_all([
        // Where one sees it from the start, while waiting for the lights.
        one(big_tee, stand(40.0, ground(40.0), 22.0, -0.2).with_scale(Vec3::splat(1.25))),
        one(no_hitting, stand(27.0, ground(27.0), 8.0, -0.35)),
        one(island_green, stand(-58.0, SEA, 930.0, 0.12)),
        one(halfway_house, stand(0.0, 0.0, 1545.0, 0.0)),
        one(sunflowers, stand(0.0, 0.0, FIELD.0, 0.0)),
        one(needles, stand(0.0, 0.0, HALL.0, 0.0)),
        one(clubhouse, stand(49.0, 2.6, 2852.0, -0.72)),
        one(members, stand(22.6, -0.05, 2784.0, -0.3).with_scale(Vec3::splat(1.3))),
        one(|m| coast::watchtower(m, 3), stand(-74.0, SEA, 2400.0, 0.0).with_scale(Vec3::splat(1.5))),
    ])
}

/// Rows of sunflowers on a slope that is steeper than the fields around it, so that one sees them all from the road.
fn sunflowers(m: &mut Shape) {
    // Few, but as thick as hedges, with dark ground between them: thin ones were only stripes.
    const ROWS: i32 = 6;
    const EVERY: f32 = 8.6;
    const PARTS: i32 = 15;
    const STEMS: Rgb = 0x4C6B38;
    const GAP: Rgb = 0x36503A;
    let long = FIELD.1 - FIELD.0;
    let land = |x: f32| ground(x) + (x - 19.0) * 0.14;
    let (near, far) = (19.0, 20.4 + ROWS as f32 * EVERY - 1.8);
    m.quad(v(near, land(near) - 0.1, 0.0), v(far, land(far), 0.0), v(far, land(far), -long), v(near, land(near) - 0.1, -long), GAP);
    // Down again on the three other sides.
    let low = far + 14.0;
    m.quad(v(far, land(far), 0.0), v(low, ground(low), 0.0), v(low, ground(low), -long), v(far, land(far), -long), GRASS[1]);
    for (z, out) in [(0.0, 9.0), (-long, -9.0)] {
        let p = [v(near, land(near) - 0.1, z), v(far, land(far), z), v(far, ground(far) - 0.1, z + out), v(near, ground(near) - 0.1, z + out)];
        let (a, b, c) = (v(far, land(far), z), v(low, ground(low), z), v(far, ground(far) - 0.1, z + out));
        if out > 0.0 {
            m.quad(p[3], p[2], p[1], p[0], GRASS[0]).tri(c, b, a, GRASS[1]);
        } else {
            m.quad(p[0], p[1], p[2], p[3], GRASS[0]).tri(a, b, c, GRASS[1]);
        }
    }
    for row in 0..ROWS {
        let x = 20.4 + row as f32 * EVERY;
        // Where a row ends and how high it is: never quite like its neighbors, and the last one goes up and down against the sky.
        let end = |k: i32| scatter(row, k + 520) * 7.0;
        let z = |i: i32| -end(0) - (long - end(0) - end(1)) * i as f32 / PARTS as f32;
        let wave = |i: i32| (i as f32 * 1.1 + row as f32 * 2.0).sin() * if row == ROWS - 1 { 0.75 } else { 0.22 };
        // Stems, faces that lean towards the road, and the tops of what is behind them.
        let wide = EVERY - 2.0;
        // The first part comes down to where one arrives, or the field would be a green mound from there.
        let place = |i: i32, x: f32| if i < 0 { (land(x) + (ground(x) - land(x)) * 0.86, 7.8) } else { (land(x), z(i)) };
        let line = |i: i32| [(0.0, -0.1), (0.05, 1.0), (0.95, 2.3), (wide - 0.8, 2.15), (wide, -0.1)].map(|(dx, y): (f32, f32)| {
            let (up, z) = place(i, x + dx);
            v(x + dx, up + if y > 0.0 { y + wave(i) } else { y }, z)
        });
        for i in -1..PARTS {
            let shade = usize::from(scatter(row * 31 + i, 500) > 0.5);
            let (a, b) = (line(i), line(i + 1));
            for k in 0..4 {
                let color = [STEMS, [0x5F8440, 0x587A3C][shade], [0x6A9044, 0x628740][shade], STEMS][k];
                m.quad(b[k], a[k], a[k + 1], b[k + 1], color);
            }
            // Heads all over it, as from low down one looks along the rows. In front of the first two stand better ones.
            for n in 0..16 {
                let r = |k: i32| scatter(row * 977 + i * 16 + n, k + 580);
                let (across, along) = (n % 4, ((n / 4) as f32 + 0.15 + r(0) * 0.7) / 4.0);
                if across == 0 && row < 2 && i >= 0 {
                    continue;
                }
                let on = |l: &[Vec3; 5]| if across == 0 { l[1].lerp(l[2], 0.65) } else { l[2].lerp(l[3], (across as f32 - 0.8 + r(1) * 0.5) / 3.0) };
                let turn = Quat::from_rotation_y(-0.75 + (r(2) - 0.5) * 0.7) * Quat::from_rotation_x(-0.45 - r(3) * 0.3);
                bloom(m, on(&a).lerp(on(&b), along) + Vec3::Y * (0.3 + r(4) * 0.35), turn, 0.85 + r(5) * 0.3);
            }
        }
        for (p, front) in [(line(-1), true), (line(PARTS), false)] {
            for i in 1..p.len() - 1 {
                let color = if i == 2 { 0x628740 } else { STEMS };
                if front { m.tri(p[0], p[i + 1], p[i], color) } else { m.tri(p[i], p[i + 1], p[0], color) };
            }
        }
        for k in 0..3 {
            let turn = Quat::from_rotation_y(-0.1 - k as f32 * 0.15) * Quat::from_rotation_x(-0.1);
            let dx = 0.9 + k as f32 * 2.3;
            let at = v(x + dx, place(-1, x + dx).0 + 1.5 + [0.0, 0.8, 0.2][k as usize], 8.4);
            stem(m, at, place(-1, x + dx).0 - 0.3, turn, 1.2);
            sunflower(m, at, turn, 1.2);
        }
        // Behind the second row one would only see dots.
        for i in 0..if row < 2 { (long / 2.5) as i32 - 5 } else { 0 } {
            let r = |k: i32| scatter(row * 977 + i, k + 540);
            let (z, big) = (-8.5 - (i as f32 + r(0) * 0.5) * 2.5, 0.92 + r(1) * 0.4);
            // Every other one is lower, so that they don't hide each other.
            let at = v(x - 0.95 - r(4) * 0.2, land(x) + if i % 2 == 0 { 2.35 } else { 1.45 } + r(2) * 0.45, z);
            let turn = Quat::from_rotation_y(-0.75 + (r(3) - 0.5) * 0.5) * Quat::from_rotation_x(-0.15);
            stem(m, at, land(at.x) - 0.1, turn, big);
            sunflower(m, at, turn, big);
        }
    }
    let mut it = Shape::new();
    scarecrow(&mut it);
    m.add(&it, Transform::from_xyz(29.0, land(29.0) + 0.6, -long * 0.5).with_rotation(Quat::from_rotation_y(-0.35)).with_scale(Vec3::splat(1.35)));
}

/// What holds a head, with two leaves. It is flat, and turned the way the head looks.
fn stem(m: &mut Shape, at: Vec3, foot: f32, turn: Quat, big: f32) {
    let across = turn * Vec3::X;
    let p = |x: f32, y: f32, z: f32| v(at.x, foot + (at.y - foot) * y, at.z) + across * x * big + turn * Vec3::Z * (z - 0.08);
    m.quad(p(-0.08, 0.0, 0.0), p(0.08, 0.0, 0.0), p(0.06, 1.0, 0.0), p(-0.06, 1.0, 0.0), 0x86A84C);
    for (side, low) in [(1.0, 0.16), (-1.0, 0.3)] {
        let [a, b, c, d] = [p(0.0, low, 0.02), p(side * 0.42, low - 0.02, 0.1), p(side * 0.8, low + 0.2, 0.04), p(side * 0.3, low + 0.24, 0.04)];
        if side > 0.0 { m.quad(a, b, c, d, 0x79A045) } else { m.quad(d, c, b, a, 0x6E9440) };
    }
}

/// One head, that looks along +z before it is turned.
fn sunflower(m: &mut Shape, at: Vec3, turn: Quat, big: f32) {
    const PETALS: i32 = 11;
    // Two rings of them, the back one darker and seen between the others.
    for (far, long, half, color) in [(0.0, 1.0, 0.5, 0xEFA32B), (0.06, 0.94, 0.0, 0xFFD149)] {
        for k in 0..PETALS {
            let p = |turned: f32, out: f32, far: f32| {
                let (sin, cos) = ((k as f32 + half + turned) / PETALS as f32 * TAU).sin_cos();
                at + turn * (v(cos * out, sin * out, far) * big)
            };
            let long = long * (0.92 + scatter(k, 560) * 0.16);
            m.quad(p(0.0, 0.3, far), p(-0.45, long * 0.7, far + 0.03), p(0.0, long, far - 0.05), p(0.45, long * 0.7, far + 0.03), color);
        }
    }
    for (far, size, color, n) in [(0.12, big * 0.47, 0x8A5530, 9), (0.17, big * 0.27, 0x5C3522, 7)] {
        let p = |k: i32| at + turn * v((k as f32 / n as f32 * TAU).cos() * size, (k as f32 / n as f32 * TAU).sin() * size, far);
        for k in 1..n - 1 {
            m.tri(p(0), p(k), p(k + 1), color);
        }
    }
}

/// The same for the rows behind, in one piece.
fn bloom(m: &mut Shape, at: Vec3, turn: Quat, big: f32) {
    const PETALS: i32 = 10;
    let p = |k: i32, n: i32, out: f32, far: f32| {
        let (sin, cos) = (k as f32 / n as f32 * TAU).sin_cos();
        at + turn * (v(cos * out, sin * out, far) * big)
    };
    for k in 0..PETALS * 2 {
        let out = |k: i32| if k % 2 == 0 { 1.0 } else { 0.76 };
        m.tri(at, p(k, PETALS * 2, out(k), 0.0), p(k + 1, PETALS * 2, out(k + 1), 0.0), if k % 4 < 2 { 0xFFD149 } else { 0xF7BE36 });
    }
    for k in 1..6 {
        m.tri(p(0, 7, 0.44, 0.08), p(k, 7, 0.44, 0.08), p(k + 1, 7, 0.44, 0.08), 0x7A4A2C);
    }
}

/// It has held this finish since spring. 7 m high.
fn scarecrow(m: &mut Shape) {
    m.rod(v(0.0, -1.0, 0.0), v(0.0, 3.2, 0.0), 0.16, 5, TRUNK);
    // Trousers, a sweater and a sack for a head.
    for (hip, foot) in [(v(-0.4, 3.2, 0.0), v(-0.95, 0.5, 0.2)), (v(0.4, 3.2, 0.0), v(0.7, 0.5, 0.0))] {
        m.rod(foot, hip, 0.42, 7, CREAM).rod(foot - Vec3::Y * 0.45, foot, 0.2, 5, STRAW);
    }
    m.lathe(Vec3::ZERO, &[(0.0, 2.9), (0.92, 3.0), (0.86, 3.7), (1.06, 4.9), (0.5, 5.35), (0.0, 5.4)], 9, |i| if i == 2 { ORANGE } else { NAVY });
    m.sphere(v(0.0, 5.95, 0.05), v(0.62, 0.68, 0.62), (6, 9), |_, _| STRAW);
    m.lathe(v(0.0, 6.2, 0.0), &[(0.0, -0.02), (1.35, 0.0), (1.35, 0.14), (0.72, 0.22), (0.72, 0.4), (0.6, 0.95), (0.0, 1.05)], 11, |i| if i == 3 { ORANGE } else { 0xD9A648 });
    // Both hands are up beside its ear, and the club is still in the air.
    let hands = v(-1.75, 6.1, 0.35);
    for from in [v(-0.85, 4.85, 0.0), v(0.7, 4.9, 0.55)] {
        m.rod(from, hands, 0.3, 6, NAVY);
    }
    m.sphere(hands, Vec3::splat(0.36), (4, 6), |_, _| STRAW);
    let head = v(-3.9, 8.3, -0.2);
    m.rod(hands, head, 0.11, 5, CREAM);
    m.sphere(head + v(-0.25, -0.1, 0.0), v(0.6, 0.42, 0.45), (5, 8), |_, _| 0x8E4433);
}

/// What lies under the pines of the hall.
fn needles(m: &mut Shape) {
    let long = HALL.1 - HALL.0;
    for (x0, x1) in [(-18.6, -13.45), (13.45, 23.8)] {
        m.floor((x0, x1), (-long - 6.0, 6.0), -0.02, NEEDLES);
    }
}

/// The mills with their sails, and the trees of the hall, which share a few meshes.
pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let mut mesh = |draw: &dyn Fn(&mut Shape)| {
        let mut m = Shape::new();
        draw(&mut m);
        meshes.add(m.build())
    };
    let (mill, sails) = (mesh(&windmill), mesh(&mill_sails));
    let pines = [0, 1, 2].map(|seed| mesh(&|m| tall_pine(m, seed)));
    for (i, (x, s, size)) in MILLS.into_iter().enumerate() {
        let place = stand(x, ground(x) + 1.4, s, -0.3).with_scale(Vec3::splat(size));
        commands.spawn((tag.clone(), Mesh3d(mill.clone()), MeshMaterial3d(ink.clone()), place));
        let home = place * Transform::from_translation(HUB).with_rotation(Quat::from_rotation_z(i as f32 * 0.55));
        commands.spawn((tag.clone(), Mesh3d(sails.clone()), MeshMaterial3d(ink.clone()), home, Drift::Turn { home, speed: 0.35 }));
    }
    for i in 0..PAIRS * 2 {
        let (pair, side) = ((i / 2) as f32, if i % 2 == 0 { 1.0 } else { -1.0 });
        let r = |k: i32| scatter(i as i32, k + 820);
        let s = HALL.0 + 4.0 + (pair + r(0) * 0.12) * (HALL.1 - HALL.0 - 8.0) / (PAIRS - 1) as f32;
        // The same tree leans the other way on the other side.
        let turn = if side > 0.0 { 0.0 } else { PI };
        let place = stand(side * (16.9 + r(1) * 1.0), -0.05, s, turn + (r(2) - 0.5) * 0.16).with_scale(v(1.0, 1.0 + r(3) * 0.08, 1.0));
        commands.spawn((tag.clone(), Mesh3d(pines[i * 2 % 3].clone()), MeshMaterial3d(ink.clone()), place));
    }
}

/// For `flicker`.
#[cfg(test)]
pub fn samples() -> Vec<(String, Shape)> {
    let all: [(&str, fn(&mut Shape)); 11] = [
        ("sunflowers", sunflowers), ("scarecrow", scarecrow),
        ("big tee", big_tee), ("no hitting", no_hitting), ("windmill", windmill), ("sails", mill_sails), ("island green", island_green),
        ("halfway house", halfway_house), ("clubhouse", clubhouse), ("members", members), ("tall pine", |m| tall_pine(m, 1)),
    ];
    let drawn = all.into_iter().map(|(name, draw)| {
        let mut m = Shape::new();
        draw(&mut m);
        (name.to_owned(), m)
    });
    drawn.chain((0..12).map(|kind| (format!("verge {kind}"), verge(kind)))).collect()
}
