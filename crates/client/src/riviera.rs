//! What people have built along Coast Bends for a view of the sea: a palace of a hotel, a pool in the sea and a railway
//! up to the lemons. The rock and the houses are in `cliffs`.
//!
//! Shapes face +z, which is whoever comes along the road.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::{
    art::{Ink, Rgb, Shape, scatter},
    cliffs::{CHALK, COBALT, CREAM, LEMON, PANE, PURPLE, SEA, TERRACES, TRACK, WHITE, cushion, land, lemon_tree, pane, stand, stand_to, v},
    crowd::{Holds, Seat, Way},
    lettering::Face,
    people::Character,
    place::{Drift, table},
    scene::Ground,
    signs::{Corner, board, write},
};

const BUTTER: Rgb = 0xF5D7A6;
const DOME: Rgb = 0x6FA08C;
const TRUNK: Rgb = 0x6B4A3F;

/// Cloth in stripes over a window or a door.
fn awning(m: &mut Shape, at: Vec3, wide: f32, color: Rgb) {
    let n = 5;
    for i in 0..n {
        let x = |i: i32| at.x - wide / 2.0 + wide * i as f32 / n as f32;
        let c = if i % 2 == 0 { color } else { WHITE };
        let (a, b, low) = (v(x(i), at.y, at.z), v(x(i + 1), at.y, at.z), v(0.0, -1.0, 1.5));
        m.quad(a + low, b + low, b, a, c);
        m.quad(a + low - Vec3::Y * 0.35, b + low - Vec3::Y * 0.35, b + low, a + low, c);
    }
}

/// A flag on a thin pole.
fn pennant(m: &mut Shape, foot: Vec3, high: f32, color: Rgb) {
    let top = foot + Vec3::Y * high;
    m.rod(foot, top, 0.1, 5, WHITE);
    let (a, b, c) = (top, top - Vec3::Y * high * 0.42, top + v(high * 0.8, -high * 0.24, 0.0));
    m.tri(a, b, c, color).tri(c, b, a, color);
}

/// A small church with a dome, a bell, and the pin of whoever built it. 5 x 7 m.
pub fn chapel(m: &mut Shape) {
    m.cube(v(0.0, 1.2, 0.0), v(5.2, 6.4, 6.4), WHITE);
    m.cube(v(0.0, 4.5, 0.0), v(5.6, 0.4, 6.8), 0xFFFAEE);
    m.lathe(v(0.0, 4.6, -0.6), &[(2.15, 0.0), (2.15, 1.3), (2.35, 1.3), (2.35, 1.55)], 14, |_| WHITE);
    m.lathe(v(0.0, 6.1, -0.6), &[(2.25, 0.0), (2.1, 0.85), (1.6, 1.65), (0.85, 2.2), (0.0, 2.4)], 14, |_| COBALT);
    pennant(m, v(0.0, 8.3, -0.6), 3.4, LEMON);
    pane(m, v(0.0, 1.35, 3.2), Vec3::Z, (1.5, 2.6), (CHALK, COBALT));
    for z in [-1.3, 1.3] {
        pane(m, v(-2.6, 2.4, z), Vec3::NEG_X, (0.8, 1.6), (CHALK, PANE));
    }
    // The bell hangs in a wall of its own over the door.
    for x in [-1.15, 1.15] {
        m.cube(v(x, 5.9, 2.8), v(0.75, 2.6, 0.8), WHITE);
    }
    m.block_at(0.0, (7.15, 8.2), (1.55, 2.4, 3.2), (0.5, 2.4, 3.2), WHITE);
    m.lathe(v(0.0, 5.7, 2.8), &[(0.62, 0.0), (0.5, 0.25), (0.36, 0.8), (0.0, 1.1)], 9, |_| 0xC98B3A);
    // A low wall around it.
    m.cube(v(3.9, 0.1, 3.6), v(3.0, 1.0, 0.5), WHITE).cube(v(-3.9, 0.1, 3.6), v(3.0, 1.0, 0.5), WHITE);
}

/// Where everybody would like a second chance: 44 m wide, and 38 m above the road with what is on its roof.
pub fn hotel(m: &mut Shape) {
    let (w, h, d) = (18.0, 15.6, 6.0);
    // Down into the rock, as that is not level.
    m.cube(v(0.0, -1.5, 0.0), v(50.0, 3.4, 17.0), CHALK);
    m.cube(v(0.0, h / 2.0, 0.0), v(w * 2.0, h, d * 2.0), BUTTER);
    let floor = |i: usize| 2.2 + i as f32 * 3.75;
    for i in 1..4 {
        m.cube(v(0.0, i as f32 * 3.75 + 0.2, 0.0), v(w * 2.0 + 0.5, 0.36, d * 2.0 + 0.5), WHITE);
    }
    m.cube(v(0.0, h, 0.0), v(w * 2.0 + 1.6, 0.8, d * 2.0 + 1.6), WHITE);
    // The middle comes forward, with a gable like a shell.
    m.cube(v(0.0, 8.6, d + 0.6), v(10.0, 17.4, 2.4), BUTTER);
    m.cube(v(0.0, 17.3, d + 0.6), v(11.0, 0.7, 3.4), WHITE);
    for x in [-4.9, 4.9] {
        m.cube(v(x, 8.6, d + 1.8), v(0.9, 17.0, 0.5), WHITE);
    }
    let edge = |i: i32| v(-(i as f32 / 10.0 * PI).cos() * 4.8, 17.6 + (i as f32 / 10.0 * PI).sin() * 2.4, 0.0);
    for i in 0..10 {
        let (a, b, front, back) = (edge(i), edge(i + 1), Vec3::Z * (d + 1.7), Vec3::Z * (d - 0.4));
        let c = v(0.0, 17.6, 0.0);
        m.tri(c + front, b + front, a + front, WHITE).tri(c + back, a + back, b + back, WHITE).quad(a + back, a + front, b + front, b + back, CHALK);
    }
    m.disc(v(0.0, 18.7, d + 1.78), 0.9, COBALT);
    for i in 0..11 {
        let x = (i as f32 - 5.0) * 3.2;
        let middle = (i as i32 - 5).abs() < 2;
        for k in 0..4 {
            let z = if middle { d + 1.8 } else { d };
            if k == 0 && i == 5 {
                continue;
            }
            pane(m, v(x, floor(k) + 0.1, z), Vec3::Z, (1.5, 2.3), (WHITE, PANE));
            // Cloth where the sun gets in, never two next to each other.
            if (k == 1 && i % 2 == 0) || (k == 3 && i % 4 == 1) {
                awning(m, v(x, floor(k) + 1.5, z + 0.12), 2.5, COBALT);
            }
        }
    }
    // The way in, under the largest cloth of all.
    pane(m, v(0.0, 1.8, d + 1.8), Vec3::Z, (2.6, 3.6), (WHITE, COBALT));
    // A tower at each end, with a dome that one can tell from 300 m away.
    for side in [-1.0f32, 1.0] {
        let c = v(side * 20.6, 0.0, 0.8);
        m.cube(c + Vec3::Y * 10.2, v(8.2, 20.4, 14.0), BUTTER);
        m.cube(c + Vec3::Y * 20.5, v(9.4, 0.8, 15.2), WHITE);
        m.cube(c + Vec3::Y * 11.6, v(8.6, 0.36, 14.4), WHITE);
        for k in 0..5 {
            for x in [-1.9, 1.9] {
                pane(m, c + v(x, floor(k) + 0.1 + if k > 2 { 0.4 } else { 0.0 }, 7.0), Vec3::Z, (1.4, 2.3), (WHITE, PANE));
            }
            for z in [-4.0, 0.0, 4.0] {
                if side < 0.0 {
                    pane(m, c + v(-4.1, floor(k) + 0.1 + if k > 2 { 0.4 } else { 0.0 }, z), Vec3::NEG_X, (1.4, 2.3), (WHITE, PANE));
                }
            }
        }
        m.lathe(c + Vec3::Y * 20.9, &[(4.3, 0.0), (4.3, 1.9), (4.8, 1.9), (4.8, 2.4)], 16, |_| WHITE);
        m.lathe(c + Vec3::Y * 23.3, &[(4.5, 0.0), (4.75, 1.3), (4.2, 3.0), (2.9, 4.6), (1.2, 5.7), (0.6, 6.6), (0.6, 7.6), (0.95, 7.9), (0.0, 9.0)], 16, |i| if i < 5 { DOME } else { WHITE });
        for i in 0..8 {
            // Ribs, thick enough to be seen.
            let turn = Quat::from_rotation_y((i as f32 + 0.5) / 8.0 * TAU);
            let p = |r: f32, y: f32| c + v(0.0, 23.3 + y, 0.0) + turn * v(r + 0.05, 0.0, 0.0);
            for ((r0, y0), (r1, y1)) in [((4.75, 1.3), (4.2, 3.0)), ((4.2, 3.0), (2.9, 4.6)), ((2.9, 4.6), (1.2, 5.7))] {
                m.rod(p(r0, y0), p(r1, y1), 0.16, 4, 0x8DB8A4);
            }
        }
        pennant(m, c + Vec3::Y * 32.0, 5.0, if side < 0.0 { COBALT } else { LEMON });
    }
    // Its name, over the whole roof.
    for (y, wide) in [(22.0, 30.0), (27.4, 30.0), (30.8, 22.0)] {
        m.cube(v(0.0, y, 1.0), v(wide, 0.26, 0.26), WHITE);
    }
    for i in 0..7 {
        let x = (i as f32 - 3.0) * 5.0;
        m.rod(v(x, 15.6, 0.8), v(x, if x.abs() < 11.0 { 30.8 } else { 27.4 }, 0.8), 0.16, 5, WHITE).rod(v(x, 15.8, -3.0), v(x, 22.0, 0.8), 0.14, 5, WHITE);
    }
    write(m, Face::Deco, "GRAND HOTEL", v(0.0, 29.1, 1.3), 3.1, 22.0, COBALT);
    write(m, Face::Deco, "MULLIGAN", v(0.0, 24.7, 1.3), 6.4, 29.0, COBALT);
    // The terrace, with a rail of thick posts and something to drink.
    m.cube(v(0.0, -1.2, 13.0), v(46.0, 3.0, 10.0), CHALK);
    m.cube(v(0.0, 1.55, 17.6), v(46.4, 0.35, 0.8), WHITE);
    for i in 0..24 {
        m.cube(v((i as f32 - 11.5) * 2.0, 0.85, 17.6), v(0.55, 1.2, 0.5), WHITE);
    }
    for i in 0..6 {
        let mut it = Shape::new();
        table(&mut it, if i % 2 == 0 { COBALT } else { LEMON });
        m.add(&it, Transform::from_xyz((i as f32 - 2.5) * 6.6, 0.3, 13.4 + (i % 2) as f32 * 1.2).with_scale(Vec3::splat(1.6)));
    }
    for (x, color) in [(-21.0, PURPLE), (-9.0, 0x5E8C46), (12.0, PURPLE), (21.5, 0x5E8C46)] {
        cushion(m, v(x, 0.0, 18.4), 2.4, color);
    }
}

/// Where the lido is, turned towards whoever comes out of the bend before it.
pub fn lido_place() -> Transform {
    stand_to(-37.0, SEA, 1035.0, 880.0)
}

/// How high its floor is above the water.
const FLOOR: f32 = 3.8;

/// A band that follows a line, as wide as concrete was poured in 1934.
fn band(m: &mut Shape, line: &[(f32, f32)], (z0, z1): (f32, f32), thick: f32, color: Rgb) {
    let side = |i: usize| {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
        let way = Vec2::new(b.0 - a.0, b.1 - a.1).normalize();
        let (p, n) = (Vec2::new(line[i].0, line[i].1), Vec2::new(-way.y, way.x) * thick / 2.0);
        (p + n, p - n)
    };
    for i in 0..line.len() - 1 {
        let ((l0, r0), (l1, r1)) = (side(i), side(i + 1));
        let p = |q: Vec2, z: f32| q.extend(z);
        m.quad(p(l0, z1), p(r0, z1), p(r1, z1), p(l1, z1), color).quad(p(r0, z0), p(l0, z0), p(l1, z0), p(r1, z0), color);
        m.quad(p(l0, z0), p(l0, z1), p(l1, z1), p(l1, z0), color).quad(p(r0, z1), p(r0, z0), p(r1, z0), p(r1, z1), color);
    }
    let ((l0, r0), n) = (side(0), line.len() - 1);
    let (l1, r1) = side(n);
    m.quad(l0.extend(z0), r0.extend(z0), r0.extend(z1), l0.extend(z1), color);
    m.quad(l1.extend(z1), r1.extend(z1), r1.extend(z0), l1.extend(z0), color);
}

/// A pool without a pool: a platform in the sea with cabins and a tower to dive from. y = 0 is the water.
pub fn lido(m: &mut Shape) {
    m.cube(v(0.0, FLOOR - 0.5, 0.0), v(26.0, 1.0, 11.0), WHITE);
    m.cube(v(0.0, FLOOR - 0.75, 0.0), v(26.3, 0.6, 11.3), COBALT);
    for i in 0..5 {
        for z in [-4.2, 4.2] {
            m.rod(v((i as f32 - 2.0) * 5.6, -1.5, z), v((i as f32 - 2.0) * 5.6, FLOOR - 1.0, z), 0.55, 8, CHALK);
        }
    }
    // A bridge from the road, with its end in the ground there.
    m.cube(v(18.8, FLOOR - 0.35, -1.0), v(12.4, 0.5, 3.0), WHITE);
    m.cube(v(23.6, FLOOR - 1.95, -1.0), v(2.9, 2.8, 3.6), CHALK);
    m.cube(v(25.3, FLOOR - 1.7, -1.0), v(1.0, 2.8, 3.4), CHALK);
    for z in [-2.4, 0.4] {
        m.rod(v(12.6, FLOOR + 1.0, z), v(24.8, FLOOR + 1.0, z), 0.12, 5, COBALT);
        for x in [13.0, 16.9, 20.8, 24.7] {
            m.rod(v(x, FLOOR - 0.2, z), v(x, FLOOR + 1.0, z), 0.12, 5, COBALT);
        }
    }
    // The tower bends over the water at the top.
    let line = [(-5.2, 0.0), (-5.2, 5.0), (-5.0, 9.5), (-5.0, 13.5), (-5.6, 16.4), (-7.4, 18.4), (-10.0, 19.0)];
    for z in [-2.4, 1.4] {
        band(m, &line.map(|(x, y)| (x, y + FLOOR)), (z, z + 1.1), 1.5, WHITE);
    }
    for (y, far) in [(4.4, -11.5), (9.0, -13.5), (14.0, -15.5)] {
        // Boards that reach out to the sea, with a rail where one still thinks about it.
        m.cube(v((far - 2.4) / 2.0, FLOOR + y, 0.05), v(-2.4 - far, 0.5, 2.7), WHITE);
        m.cube(v((far - 2.4) / 2.0, FLOOR + y - 0.1, 0.05), v(-2.1 - far, 0.36, 3.0), COBALT);
        for z in [-1.3, 1.4] {
            m.rod(v(-2.6, FLOOR + y + 1.3, z), v(far + 3.4, FLOOR + y + 1.3, z), 0.1, 5, COBALT);
            m.rod(v(far + 3.4, FLOOR + y, z), v(far + 3.4, FLOOR + y + 1.3, z), 0.1, 5, COBALT);
        }
    }
    for z in [-0.7, 0.8] {
        m.rod(v(-3.2, FLOOR, z), v(-3.2, FLOOR + 14.4, z), 0.12, 5, COBALT);
    }
    for i in 0..18 {
        m.rod(v(-3.2, FLOOR + 0.8 + i as f32 * 0.78, -0.7), v(-3.2, FLOOR + 0.8 + i as f32 * 0.78, 0.8), 0.1, 4, COBALT);
    }
    // Cabins to change one's mind in.
    for i in 0..6 {
        let c = v(0.2 + i as f32 * 2.3, FLOOR, -3.6);
        let color = [COBALT, LEMON][i % 2];
        m.cube(c + Vec3::Y * 1.6, v(2.0, 3.2, 2.4), WHITE);
        for x in [-0.8, 0.0, 0.8] {
            m.quad(c + v(x - 0.2, 0.0, 1.24), c + v(x + 0.2, 0.0, 1.24), c + v(x + 0.2, 3.2, 1.24), c + v(x - 0.2, 3.2, 1.24), color);
        }
        let (a, b, top) = (c + v(-1.12, 3.1, 1.5), c + v(1.12, 3.1, 1.5), c + v(0.0, 4.4, 1.5));
        let back = Vec3::Z * -3.0;
        m.tri(a, b, top, color).tri(b + back, a + back, top + back, color);
        m.quad(a + back, a, top, top + back, color).quad(b, b + back, top + back, top, color);
    }
    for x in [1.0, 6.0, 11.0] {
        m.rod(v(x, FLOOR + 2.0, -5.2), v(x, FLOOR + 10.0, -5.2), 0.2, 6, WHITE);
    }
    // Both lines are for somebody at full speed.
    let c = v(6.2, FLOOR + 8.4, -4.8);
    board(m, c, (17.0, 7.0), Corner::Round(0.6), (0.35, 0.3), WHITE, COBALT);
    write(m, Face::Deco, "LIDO", c + v(0.0, 1.35, 0.05), 4.0, 13.0, WHITE);
    write(m, Face::Slab, "WATER HAZARD", c + v(0.0, -1.95, 0.05), 2.5, 15.4, CREAM);
    for (x, z, color) in [(0.6, 2.4, LEMON), (4.6, 3.2, COBALT), (8.4, 2.2, LEMON), (11.2, 3.6, COBALT)] {
        let mut it = Shape::new();
        table(&mut it, color);
        m.add(&it, Transform::from_xyz(x, FLOOR, z).with_scale(Vec3::splat(1.45)));
    }
    m.ring(v(-10.4, FLOOR + 0.9, 5.5), 0.75, 0.24, 0xE0733C);
    m.rod(v(-10.4, FLOOR, 5.3), v(-10.4, FLOOR + 1.5, 5.3), 0.12, 5, WHITE);
}

/// Who is there. Two of them have been up on the boards for a while.
pub fn bathers() -> Vec<Seat> {
    let spots = [(-14.0, 14.3, 0.0, Way::Any), (-9.6, 4.7, 0.0, Way::Wave), (-1.4, 0.0, 3.4, Way::Wave), (2.6, 0.0, 4.4, Way::Film), (9.9, 0.0, 4.4, Way::Any)];
    let seat = |(i, (x, y, z, way)): (usize, (f32, f32, f32, Way))| {
        let place = lido_place() * Transform::from_xyz(x, FLOOR + y, z).with_rotation(Quat::from_rotation_y(PI));
        Seat::new(Character::random(1300 + i as u32 * 23), place, way).with(if i == 4 { Holds::Cup } else { Holds::Nothing })
    };
    spots.into_iter().enumerate().map(seat).collect()
}

/// From the station by the road to the one on the hill, as x and height.
const RIDE: [(f32, f32); 2] = [(29.0, 1.3), (75.0, 26.6)];
/// How far each of its two tracks is from the middle.
const APART: f32 = 2.6;

fn on_track(x: f32) -> f32 {
    let [(x0, y0), (x1, y1)] = RIDE;
    y0 + (y1 - y0) * (x - x0) / (x1 - x0)
}

/// The track with both stations, across the road from x = 0.
pub fn track(m: &mut Shape) {
    let (from, to) = (RIDE[0].0 - 2.0, RIDE[1].0 + 1.0);
    let wide = APART + 2.1;
    let p = |x: f32, up: f32, z: f32| v(x, on_track(x) + up, z);
    // A white ramp, on piers where the ground falls away under it.
    m.quad(p(from, -0.35, wide), p(to, -0.35, wide), p(to, -0.35, -wide), p(from, -0.35, -wide), 0xCFC3AE);
    for z in [-wide, wide - 0.6] {
        let (a, b, up) = (z, z + 0.6, 0.35);
        m.quad(p(from, up, b), p(to, up, b), p(to, up, a), p(from, up, a), WHITE);
        m.quad(p(from, -2.4, b), p(to, -2.4, b), p(to, up, b), p(from, up, b), WHITE);
        m.quad(p(to, -2.4, a), p(from, -2.4, a), p(from, up, a), p(to, up, a), WHITE);
    }
    for i in 0..9 {
        let x = from + 1.5 + i as f32 * 5.6;
        m.cube(v(x, on_track(x) - 4.2, 0.0), v(1.6, 6.0, wide * 2.0 - 0.1), CHALK);
    }
    for z in [-APART - 0.95, -APART + 0.95, APART - 0.95, APART + 0.95] {
        m.rod(p(from, -0.12, z), p(to, -0.12, z), 0.14, 5, 0x4E5670);
    }
    let sleepers = ((to - from) / 1.9) as i32;
    for i in 0..sleepers {
        let x = from + 0.8 + i as f32 * 1.9;
        for z in [-APART, APART] {
            m.quad(p(x, -0.3, z + 1.4), p(x + 0.5, -0.3, z + 1.4), p(x + 0.5, -0.3, z - 1.4), p(x, -0.3, z - 1.4), TRUNK);
        }
    }
    // Below: a hall that is open to the hill.
    let c = v(23.4, 0.0, 0.0);
    m.cube(c + v(0.0, 2.4, 0.0), v(6.0, 5.6, 11.6), WHITE);
    m.cube(c + v(0.0, 0.3, 0.0), v(6.4, 1.2, 12.0), COBALT);
    pane(m, c + v(-0.2, 2.2, 5.8), Vec3::Z, (2.2, 2.9), (CHALK, COBALT));
    for z in [-3.6, 0.0, 3.6] {
        pane(m, c + v(-3.0, 3.0, z), Vec3::NEG_X, (1.8, 2.0), (COBALT, PANE));
    }
    striped(m, c + Vec3::Y * 4.9);
    // And above, under a roof of the same kind, that shows from the last bend where it goes.
    let c = v(RIDE[1].0 + 5.0, RIDE[1].1 - 1.4, 0.0);
    m.cube(c + v(0.0, 2.5, 0.0), v(7.0, 8.0, 12.0), WHITE);
    m.cube(c + v(0.0, 6.6, 0.0), v(7.8, 0.6, 12.8), 0xFFFAEE);
    for z in [-APART, APART] {
        pane(m, c + v(-3.5, 3.2, z), Vec3::NEG_X, (3.4, 4.2), (COBALT, PANE));
    }
    pane(m, c + v(0.0, 3.4, 6.0), Vec3::Z, (2.4, 3.0), (COBALT, PANE));
    striped(m, c + v(0.0, 7.2, 0.0));
    pennant(m, c + v(3.0, 8.6, 0.0), 6.0, LEMON);
}

/// A roof in stripes that slopes towards the road, 12.6 m long. Its lower edge is at the height of `c`.
fn striped(m: &mut Shape, c: Vec3) {
    for i in 0..9 {
        let (z0, z1) = (-6.3 + i as f32 * 1.4, -6.3 + (i + 1) as f32 * 1.4);
        let color = if i % 2 == 0 { COBALT } else { WHITE };
        let (low, high) = (|z: f32| c + v(-4.2, 0.0, z), |z: f32| c + v(3.8, 2.3, z));
        m.quad(low(z1), high(z1), high(z0), low(z0), color);
        m.quad(low(z0) - Vec3::Y * 0.6, low(z1) - Vec3::Y * 0.6, low(z1), low(z0), color);
    }
    m.quad(c + v(-4.2, -0.6, 6.3), c + v(3.8, 0.0, 6.3), c + v(3.8, 2.3, 6.3), c + v(-4.2, 0.0, 6.3), WHITE);
}

/// A car like a staircase, as wide as the track. It goes up towards +x.
fn car(m: &mut Shape, color: Rgb) {
    let climb = (RIDE[1].1 - RIDE[0].1) / (RIDE[1].0 - RIDE[0].0);
    for i in 0..3 {
        let x = (i as f32 - 1.0) * 2.7;
        let y = x * climb;
        m.cube(v(x, y + 1.0, 0.0), v(2.7, 2.6, 3.4), color);
        m.cube(v(x, y + 2.75, 0.0), v(2.5, 1.3, 3.2), PANE);
        for (dx, dz) in [(-1.15, -1.55), (-1.15, 1.55), (1.15, -1.55), (1.15, 1.55)] {
            m.cube(v(x + dx, y + 2.72, dz), v(0.36, 1.3, 0.36), WHITE);
        }
        m.cube(v(x, y + 3.6, 0.0), v(2.95, 0.42, 3.8), WHITE);
        m.cube(v(x, y + 1.75, 0.0), v(2.74, 0.4, 3.5), WHITE);
    }
}

/// What it says at the station below.
fn lie(m: &mut Shape) {
    for x in [-4.2, 4.2] {
        m.rod(v(x, -1.0, -0.3), v(x, 6.0, -0.3), 0.2, 6, WHITE);
    }
    board(m, v(0.0, 4.6, 0.0), (12.0, 4.6), Corner::Round(0.45), (0.25, 0.22), WHITE, COBALT);
    write(m, Face::Slab, "UPHILL LIE", v(0.0, 5.55, 0.05), 2.1, 10.6, WHITE);
    write(m, Face::Slab, "EVERY 40 SECONDS", v(0.0, 3.4, 0.05), 1.6, 10.8, CREAM);
}

/// The cars, and the trees on the terraces.
pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let mut mesh = |draw: &dyn Fn(&mut Shape)| {
        let mut m = Shape::new();
        draw(&mut m);
        meshes.add(m.build())
    };
    for (i, (z, color)) in [(-APART, COBALT), (APART, LEMON)].into_iter().enumerate() {
        let end = |x: f32| (stand(0.0, 0.0, TRACK, 0.0) * Transform::from_xyz(x, on_track(x) + 0.3, z)).translation;
        let (a, b) = (end(RIDE[0].0 + 4.0), end(RIDE[1].0 - 4.0));
        let home = Transform::from_translation(a).with_rotation(stand(0.0, 0.0, TRACK, 0.0).rotation);
        commands.spawn((tag.clone(), Mesh3d(mesh(&|m| car(m, color))), MeshMaterial3d(ink.clone()), home, Drift::Ride { a, b, phase: i as f32 }));
    }
    let sign = stand(21.6, -0.05, 2160.0, -0.3);
    commands.spawn((tag.clone(), Mesh3d(mesh(&lie)), MeshMaterial3d(ink.clone()), sign));
    let trees = [0, 1, 2].map(|seed| mesh(&|m| lemon_tree(m, 1.25, seed + 30, 9)));
    let long = TERRACES.1 - TERRACES.0;
    for (row, x) in [35.4, 41.2, 46.9, 53.5].into_iter().enumerate() {
        for i in 0..9 {
            let r = |k: i32| scatter(row as i32 * 31 + i, k + 860);
            let s = TERRACES.0 + 6.0 + (i as f32 + 0.5 * (row % 2) as f32) * (long - 16.0) / 8.0 + r(0) * 3.0;
            if (s - TRACK).abs() < 9.0 || s > TERRACES.1 - 4.0 {
                continue;
            }
            let place = stand(x, land(x, s) - 0.05, s, (r(1) - 0.5) * 0.8).with_scale(Vec3::splat(0.92 + r(2) * 0.25));
            commands.spawn((tag.clone(), Mesh3d(trees[(i as usize + row) % 3].clone()), MeshMaterial3d(ink.clone()), place));
        }
    }
}

/// For `cliffs::samples`.
#[cfg(test)]
pub const SAMPLES: [(&str, fn(&mut Shape)); 6] = [("chapel", chapel), ("hotel", hotel), ("lido", lido), ("track", track), ("funicular", |m| car(m, COBALT)), ("uphill lie", lie)];
