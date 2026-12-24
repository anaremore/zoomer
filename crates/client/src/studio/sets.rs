//! The six films, the avenue before them, and the yard behind the last one. All of it is canvas, plywood and paint.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::{COURSE_LENGTH, GRID, studio::{HANGARS, STARS}};

use super::{
    BRASS, CREAM, DARK, ORANGE, ROAD, STEEL, TEAL, WOOD,
    ground::FAR,
    props::{self, astronaut, brace, camera, canvas, cases, catering, chair, cutout, door, fan, front, gantry, jib, ridge, round, sky, slate, spotlight, star, text, window},
    rand, there, v,
};
use crate::{
    art::{Rgb, Shape, build_all},
    courses::Piece,
    place::{palm, rock},
    signs::{self, Corner, Face, Icon, write},
};

/// Beside the road, looking at it and turned that much towards whoever is coming.
pub fn beside(x: f32, s: f32, turn: f32) -> Transform {
    there(x, 0.0, s) * Transform::from_rotation(Quat::from_rotation_y(-x.signum() * (FRAC_PI_2 - turn)))
}

/// As seen by somebody who drives straight on from `s0`, where the road bends away.
fn ahead(s0: f32, x: f32, far: f32) -> Transform {
    there(0.0, 0.0, s0) * Transform::from_xyz(x, 0.0, -far)
}

fn scaled(t: Transform, size: f32) -> Transform {
    t * Transform::from_scale(Vec3::splat(size))
}

// ------------------------------------------------------------------ Canvas

/// The view that is painted behind a film.
fn view(film: usize, wide: f32, high: f32, seed: i32) -> Shape {
    let r = move |k: i32| rand(seed * 31 + film as i32, k);
    canvas(wide, high, |m, w, h| match film {
        1 => {
            sky(m, w, h, &[(0.30, 0xFFE3A3), (0.16, 0xFFC97C), (0.18, 0xFAA85F), (0.18, 0xE98553), (0.18, 0xC9634F)]);
            let sun = w * (0.3 + 0.4 * r(1));
            fan(m, &round(sun, h * 0.46, h * 0.17, h * 0.17, 28), 0.05, 0xFFF3CF);
            for (row, color, z) in [(0, 0xD87A50, 0.10), (1, 0xB5553F, 0.15)] {
                for i in 0..(w / 16.0) as i32 + 1 {
                    let k = i + row * 20;
                    let (x, wide) = ((i as f32 + r(k)) * 16.0, 4.0 + r(k + 50) * 5.0);
                    let top = h * (0.24 + 0.2 * r(k + 100)) * if row == 0 { 1.25 } else { 0.95 };
                    let edge = |x: f32| x.clamp(0.0, w);
                    // Tables of rock with steep sides.
                    fan(m, &[(edge(x - wide - 2.2), 0.0), (edge(x + wide + 2.2), 0.0), (edge(x + wide), top), (edge(x - wide), top)], z + k as f32 * 0.002, color);
                    fan(m, &[(edge(x - wide), top * 0.80), (edge(x + wide), top * 0.80), (edge(x + wide), top * 0.86), (edge(x - wide), top * 0.86)], z + 0.03 + k as f32 * 0.002, 0xF0A268);
                }
            }
            ridge(m, (0.0, w), 0.0, 0.22, 14, 0xE4AA64, |x| h * (0.10 + 0.03 * (x * 0.21 + seed as f32).sin()));
        }
        2 => {
            sky(m, w, h, &[(1.0, 0x16162E)]);
            for i in 0..(w * h / 14.0) as i32 {
                let (x, y, size) = (0.4 + r(i) * (w - 0.8), h * 0.18 + r(i + 500) * (h * 0.8), 0.10 + r(i + 900).powi(4) * 0.5);
                m.glowing();
                fan(m, &[(x - size, y), (x, y - size), (x + size, y), (x, y + size)], 0.05, if i % 5 == 0 { BRASS } else { 0xF3F1FF });
                m.indoors();
            }
            ridge(m, (0.0, w), 0.0, 0.10, 20, 0x6A6980, |x| h * (0.17 + 0.05 * (x * 0.13 + seed as f32).sin() + 0.03 * (x * 0.5).sin()));
            ridge(m, (0.0, w), 0.0, 0.15, 16, 0x8D8CA3, |x| h * (0.10 + 0.03 * (x * 0.19 + seed as f32 * 2.0).sin()));
        }
        3 => {
            sky(m, w, h, &[(0.22, 0xD7E27A), (0.16, 0x9CC46C), (0.18, 0x5E9A70), (0.20, 0x3C6E70), (0.24, 0x2C4668)]);
            fan(m, &round(w * (0.2 + 0.6 * r(1)), h * 0.72, h * 0.10, h * 0.10, 22), 0.05, 0xF6F3C8);
            for (row, color, lit) in [(0, 0x3F6671, 0x86B884), (1, 0x25344F, 0xF6D56A)] {
                let count = (w / 5.0) as i32;
                for i in 0..count {
                    let k = i + row * 60;
                    let (x, wide) = (w * i as f32 / count as f32, w / count as f32 + 0.05);
                    let top = h * if row == 0 { 0.38 + 0.34 * r(k) } else { 0.20 + 0.26 * r(k) };
                    let z = 0.1 + row as f32 * 0.08;
                    m.quad(v(x, 0.0, z), v(x + wide, 0.0, z), v(x + wide, top, z), v(x, top, z), color);
                    for n in 0..5 {
                        let (wx, wy) = (x + 0.6 + r(k * 9 + n) * (wide - 1.8), top * (0.2 + 0.7 * r(k * 9 + n + 400)));
                        m.quad(v(wx, wy, z + 0.03), v(wx + 0.6, wy, z + 0.03), v(wx + 0.6, wy + 0.9, z + 0.03), v(wx, wy + 0.9, z + 0.03), lit);
                    }
                }
            }
        }
        4 => {
            sky(m, w, h, &[(0.25, 0xFBE3E4), (0.18, 0xDDDCF2), (0.20, 0xB4CBEE), (0.37, 0x86AEDF)]);
            for (row, color) in [(0, 0x8CA9D6), (1, 0x6C8FC6)] {
                for i in 0..(w / 13.0) as i32 + 1 {
                    let k = i + row * 20;
                    let (x, top) = ((i as f32 + r(k)) * 13.0, h * (0.42 + 0.34 * r(k + 9)) * if row == 0 { 1.15 } else { 0.85 });
                    let z = 0.08 + row as f32 * 0.1 + i as f32 * 0.004;
                    let (a, b) = ((x - top * 0.8).max(0.0), (x + top * 0.8).min(w));
                    let edge = |at: f32| top * (1.0 - (at - x).abs() / (top * 0.8)).max(0.0);
                    let x = x.min(w);
                    fan(m, &[(a, 0.0), (b, 0.0), (b, edge(b)), (x, top), (a, edge(a))], z, color);
                    // Snow down to a ragged line.
                    let low = |at: f32| edge(at.clamp(a, b));
                    let (l, rr) = ((x - top * 0.26).max(a), (x + top * 0.26).min(b));
                    fan(m, &[(x, top), (l, low(l)), ((l + x) / 2.0, top * 0.76), (x, top * 0.64), ((rr + x) / 2.0, top * 0.77), (rr, low(rr))], z + 0.02, 0xFFFFFF);
                }
            }
            for i in 0..(w / 2.6) as i32 {
                let (x, top) = (i as f32 * 2.6 + r(i + 70), h * (0.13 + 0.09 * r(i + 200)));
                fan(m, &[((x - 1.3).max(0.0), 0.0), ((x + 1.3).min(w), 0.0), (x.min(w), top)], 0.32 + (i % 2) as f32 * 0.01, if i % 2 == 0 { 0x3F6E86 } else { 0x4F8396 });
            }
            ridge(m, (0.0, w), 0.0, 0.36, 12, 0xF4F9FF, |x| h * (0.07 + 0.02 * (x * 0.3).sin()));
        }
        5 => {
            sky(m, w, h, &[(0.30, 0x8FC9BE), (0.16, 0x5FA5A8), (0.18, 0x3E7F92), (0.36, 0x2B5674)]);
            // Clouds hang from the top, and lightning from them.
            for (row, color) in [(0, 0x4A6E8C), (1, 0x1F3F5E)] {
                let z = 0.12 + row as f32 * 0.08;
                let count = (w / 6.0) as i32 + 1;
                for i in 0..count {
                    let k = i + row * 30;
                    let (cx, cy) = (w * i as f32 / count as f32 + 2.0, h * (0.98 - 0.16 * r(k) + if row == 0 { -0.14 } else { 0.0 }));
                    let size = h * (0.13 + 0.06 * r(k + 60));
                    let points: Vec<_> = round(cx, cy, size * 1.4, size, 14).into_iter().map(|(x, y)| (x.clamp(0.0, w), y.min(h))).collect();
                    fan(m, &points, z + i as f32 * 0.003, color);
                }
            }
            let x = w * (0.25 + 0.5 * r(3));
            m.glowing();
            for (a, b, wide) in [((0.0, 0.80), (-1.8, 0.58), 1.0), ((-1.8, 0.60), (1.0, 0.50), 0.8), ((1.0, 0.52), (-0.8, 0.26), 0.5)] {
                fan(m, &[(x + b.0, h * b.1), (x + b.0 + wide, h * b.1), (x + a.0 + wide, h * a.1), (x + a.0, h * a.1)], 0.17, 0xFFF6C4);
            }
            m.indoors();
            for (row, color) in [(0, 0x2E8C97), (1, 0x1C7282), (2, 0x145A6E)] {
                let row = row as f32;
                ridge(m, (0.0, w), 0.0, 0.3 + row * 0.05, (w / 1.5) as usize, color, |x| {
                    h * (0.24 - row * 0.07) + ((x * 0.22 + row * 1.3 + seed as f32).sin().abs() * 2.2)
                });
                ridge(m, (0.0, w), 0.0, 0.29 + row * 0.05, (w / 1.5) as usize, 0xE3F6EF, |x| {
                    h * (0.24 - row * 0.07) + ((x * 0.22 + row * 1.3 + seed as f32).sin().abs() * 2.2) + 0.35
                });
            }
        }
        6 => {
            // Velvet, with stars on it and gold along the bottom.
            let folds = (w / 1.3) as i32;
            for i in 0..folds {
                let (a, b) = (w * i as f32 / folds as f32, w * (i + 1) as f32 / folds as f32);
                let color = [0x5A3796, 0x6E46AE, 0x4B2C84][(i % 3) as usize];
                m.quad(v(a, 0.0, 0.0), v(b, 0.0, 0.0), v(b, h, 0.0), v(a, h, 0.0), color);
            }
            m.quad(v(0.0, 0.0, 0.06), v(w, 0.0, 0.06), v(w, h * 0.05, 0.06), v(0.0, h * 0.05, 0.06), BRASS);
            m.glowing();
            for i in 0..(w * h / 60.0) as i32 {
                star(m, v(1.0 + r(i) * (w - 2.0), h * (0.15 + 0.8 * r(i + 300)), 0.08), 0.35 + r(i + 600) * 0.75, if i % 3 == 0 { 0xFFF1CC } else { BRASS });
            }
        }
        _ => {
            sky(m, w, h, &[(0.4, 0xDDF1F2), (0.25, 0xB4E0EC), (0.35, 0x86CBE6)]);
            for i in 0..5 {
                let (x, y) = (w * (0.1 + 0.2 * i as f32), h * (0.55 + 0.3 * r(i)));
                for k in 0..3 {
                    fan(m, &round((x + k as f32 * 2.0).clamp(3.0, w - 3.0), y.min(h - 2.0), 2.6, 1.3 + (k % 2) as f32 * 0.5, 12), 0.05 + (i * 3 + k) as f32 * 0.004, 0xFFFFFF);
                }
            }
        }
    })
}

/// How far a set reaches along the road, a little inside of its hangars.
fn span(film: usize) -> (f32, f32) {
    let from = if film == 0 { -330.0 } else { HANGARS[film - 1].1 + 8.0 };
    let to = HANGARS.get(film).map_or(COURSE_LENGTH + 28.0, |h| h.0 - 8.0);
    (from, to)
}

/// Canvas on both sides of a set, and right ahead where the road bends away from it.
fn views(film: usize) -> Shape {
    let mut m = Shape::new();
    let (from, to) = span(film);
    let out = [0.0, 58.0, 54.0, 56.0, 50.0, 56.0, 40.0][film];
    let high = [0.0, 20.0, 24.0, 22.0, 20.0, 22.0, 22.0][film];
    let count = ((to - from) / 36.0).round() as i32;
    for side in [-1.0f32, 1.0] {
        for i in 0..count {
            let s = from + (i as f32 + 0.5) * (to - from) / count as f32;
            let room = 36.0 * (1.0 - ROAD.curvature(s) * side * out);
            // Now and then one sees the yard, and that nothing is real.
            let wide = (room - 3.0).min(46.0);
            if wide > 9.0 {
                m.add(&view(film, wide, high + rand(i, film as i32) * 3.0, i * 2 + (side > 0.0) as i32), beside(side * out, s, 0.0));
            }
        }
    }
    m
}

fn big_view(film: usize) -> Shape {
    let mut m = Shape::new();
    let (s0, x, far, wide) = match film {
        1 => (440.0, -26.0, 150.0, 100.0),
        2 => (985.0, 24.0, 140.0, 90.0),
        3 => (1420.0, -24.0, 142.0, 96.0),
        4 => (1660.0, -20.0, 92.0, 64.0),
        5 => (2370.0, 24.0, 134.0, 92.0),
        _ => return m,
    };
    let place = ahead(s0, x, far);
    m.add(&view(film, wide, 32.0, 77), place);
    if film == 2 {
        // The earth, on ropes.
        let mut it = Shape::new();
        it.glowing();
        fan(&mut it, &round(0.0, 0.0, 9.0, 9.0, 36), 0.0, 0x3F8FD6);
        it.surface(crate::art::Surface::Lit).indoors();
        for (x, y, w, h) in [(-3.6, 3.0, 3.4, 2.2), (2.5, 4.4, 2.6, 1.6), (3.4, -1.0, 2.9, 3.2), (-2.6, -3.8, 2.6, 2.4), (5.8, 1.8, 1.4, 1.8)] {
            fan(&mut it, &round(x, y, w, h, 9), 0.05, 0x6DBB6A);
        }
        for (x, y, w) in [(-3.0, 0.2, 4.4), (2.6, 2.0, 3.8), (0.4, -5.4, 4.0), (0.0, 6.6, 3.4)] {
            fan(&mut it, &round(x, y, w, 0.55, 12), 0.09, 0xFFFFFF);
        }
        for x in [-5.0, 5.0] {
            it.rod(v(x, 7.0, -0.1), v(x, 12.0, -0.1), 0.08, 4, CREAM);
        }
        m.add(&it, place * Transform::from_xyz(-31.0, 21.5, 1.2));
    }
    m
}

// ------------------------------------------------------------- The avenue

/// One of the big halls, with a number on it.
fn stage(number: usize, color: Rgb) -> Shape {
    let mut m = Shape::new();
    let (w, h, d) = (46.0, 15.0, 30.0);
    m.cube(v(0.0, h / 2.0, -d / 2.0), v(w, h, d), color);
    m.block((h, h + 4.0), (w / 2.0, -d, 0.0), (w / 2.0, -d * 0.62, -d * 0.38), 0xB4B7C6);
    m.cube(v(0.0, 1.0, 0.05), v(w + 0.2, 2.0, 0.2), TEAL);
    m.cube(v(-8.0, 4.6, 0.12), v(14.0, 9.2, 0.3), 0x5E6E8C);
    for i in 0..6 {
        m.cube(v(-14.0 + i as f32 * 2.4, 4.6, 0.3), v(0.2, 9.0, 0.1), 0x4C5B78);
    }
    door(&mut m, 14.0, (1.6, 2.8), CREAM, ORANGE);
    m.glowing().sphere(v(14.0, 3.6, 0.4), Vec3::splat(0.25), (4, 6), |_, _| 0xFFC94A).lit();
    write(&mut m, Face::Stencil, &number.to_string(), v(9.0, 9.2, 0.14), 8.0, 8.0, CREAM);
    write(&mut m, Face::Stencil, "STAGE", v(16.6, 9.2, 0.14), 3.0, 9.0, CREAM);
    m
}

fn gate() -> Shape {
    let mut m = Shape::new();
    for x in [-16.0f32, 16.0] {
        m.block_at(x, (0.0, 13.0), (1.9, -1.9, 1.9), (1.5, -1.5, 1.5), 0xEFD8B4);
        m.cube(v(x, 13.4, 0.0), v(4.2, 0.8, 4.2), CREAM);
        m.cube(v(x, 1.1, 0.0), v(4.4, 2.2, 4.4), TEAL);
        // A star on each, that glows.
        m.glowing();
        star(&mut m, v(x, 9.0, 1.75), 1.2, BRASS);
        m.lit();
    }
    let arch = |t: f32| v(-15.0 + 30.0 * t, 12.0 + 3.4 * (t * PI).sin(), 0.0);
    for i in 0..20 {
        let (a, b) = (arch(i as f32 / 20.0), arch((i + 1) as f32 / 20.0));
        m.rod(a, b, 0.28, 6, BRASS).rod(a + Vec3::Y * 1.0, b + Vec3::Y * 1.0, 0.18, 5, BRASS);
        m.rod(a, a + Vec3::Y * 1.0, 0.08, 4, BRASS);
    }
    m.cube(v(0.0, 18.8, -0.3), v(30.0, 5.6, 0.5), TEAL).cube(v(0.0, 18.8, -0.4), v(31.0, 6.6, 0.4), BRASS);
    props::solid_text(&mut m, "MOVIE STUDIO", v(0.0, 18.8, 0.6), 5.2, 27.0, (CREAM, ORANGE));
    for i in -3..=3 {
        let t = 0.5 + i as f32 * 0.115;
        m.rod(arch(t) + Vec3::Y, v(arch(t).x, 17.4, 0.0), 0.09, 4, DARK);
    }
    m
}

/// The tank on legs that every studio has. This one is a golf ball on its tee.
fn tank() -> Shape {
    let mut m = Shape::new();
    for (x, z) in [(-3.2, -3.2), (3.2, -3.2), (-3.2, 3.2), (3.2, 3.2)] {
        m.rod(v(x * 1.35, 0.0, z * 1.35), v(x * 0.7, 17.0, z * 0.7), 0.28, 6, STEEL);
        m.rod(v(x * 1.2, 5.0, z * 1.2), v(-x, 11.0, z), 0.1, 4, STEEL);
        m.rod(v(x * 1.2, 5.0, z * 1.2), v(x, 11.0, -z), 0.1, 4, STEEL);
    }
    // What the legs hold on to.
    m.column(v(0.0, 16.5, 0.0), 0.6, (3.5, 3.5), 16, STEEL);
    // The whole of it, with its point in the ground.
    m.lathe(v(0.0, -0.5, 0.0), &[(0.3, 0.0), (0.75, 2.5), (1.0, 14.0), (1.35, 18.4), (3.6, 21.1), (4.0, 21.7), (3.4, 21.7)], 18, |_| ORANGE);
    m.sphere(v(0.0, 25.4, 0.0), Vec3::splat(5.6), (12, 20), |r, s| if (r + s) % 2 == 0 { 0xFFFDF5 } else { 0xEDE7DA });
    m
}

fn avenue(part: i32) -> Shape {
    let mut m = Shape::new();
    match part {
        0 => {
            m.add(&gate(), there(0.0, 0.0, -96.0));
            m.add(&tank(), there(-47.0, 0.0, -58.0));
            for (n, x, s, color) in [
                (7, -30.0, -180.0, 0xE8D2B0), (8, 34.0, -180.0, 0xDDBF97), (9, -30.0, -236.0, 0xDDBF97), (10, 34.0, -236.0, 0xE8D2B0),
                (11, -30.0, -300.0, 0xE8D2B0), (12, 34.0, -300.0, 0xDDBF97), (6, 32.0, -66.0, 0xE8D2B0),
            ] {
                m.add(&stage(n, color), beside(x, s, 0.0));
            }
            for (i, s) in [-226.0, -206.0, -156.0, -128.0, -72.0, -40.0, -12.0, 16.0, 44.0, 72.0].into_iter().enumerate() {
                for x in [-17.5, 17.5] {
                    // One there would hide the big slate from the start.
                    if (x, s) == (17.5, -128.0) {
                        continue;
                    }
                    let mut tree = Shape::new();
                    palm(&mut tree, 1.0 + 0.2 * rand(i as i32, 3), i as i32 * 2 + (x > 0.0) as i32);
                    m.add(&tree, there(x, 0.0, s));
                }
            }
            // The arm of the big slate is one of the `shows`.
            let mut stand = slate(9.0, ["MOVIE STUDIO", "SCENE 1   TAKE 1", "DIRECTOR: YOU"]);
            for x in [-3.6, 3.6] {
                stand.rod(v(x, -3.0, -0.1), v(x, 2.0, -0.4), 0.16, 5, STEEL);
                stand.rod(v(x, 1.0, -0.4), v(x, -3.0, -2.8), 0.12, 5, STEEL);
            }
            m.add(&stand, slate_at());
        }
        _ => {
            m.add(&stage(5, 0xE8D2B0), beside(-32.0, 10.0, 0.0));
            m.add(&catering(), beside(23.0, 28.0, 0.35));
            for i in 0..3 {
                let mut table = Shape::new();
                crate::place::table(&mut table, [ORANGE, TEAL, BRASS][i]);
                m.add(&table, there(22.0 + (i % 2) as f32 * 4.0, 0.0, 44.0 + i as f32 * 5.0));
            }
            for (i, (x, s)) in [(-20.0, 62.0), (-22.0, 78.0), (21.0, 80.0), (20.5, -20.0), (-21.0, -30.0)].into_iter().enumerate() {
                m.add(&cases(i as i32), beside(x, s, 0.2));
            }
            // Fronts and views on their way to a set.
            m.add(&scaled_view(4, 14.0, 9.0), beside(31.0, 64.0, 0.5));
            m.add(&spotlight(5.0, 0xFFF1CC), beside(18.5, 88.0, 0.6));
            m.add(&spotlight(5.0, 0xFFF1CC), beside(-18.5, 88.0, 0.6));
        }
    }
    m
}

fn scaled_view(film: usize, wide: f32, high: f32) -> Shape {
    view(film, wide, high, 5)
}

/// Where the big slate stands that is clapped at the start.
pub fn slate_at() -> Transform {
    there(20.6, 3.0, GRID + 58.0) * Transform::from_rotation(Quat::from_rotation_y(-0.42))
}

// ---------------------------------------------------------------- Western

const TOWN: [(&str, Rgb, Rgb); 10] = [
    ("THE 19TH HOLE", 0xB8543C, CREAM),
    ("BANK OF PAR", 0xE3CFA0, 0x7E4E2E),
    ("SHERIFF", 0x5E8C86, CREAM),
    ("GENERAL STORE", 0xD98F45, 0x7E4E2E),
    ("HOTEL BOGEY", 0x8F6BA0, CREAM),
    ("BARBER", 0xEFE3C4, 0xB8543C),
    ("UNDERPAR TAKER", 0x4E4A5E, CREAM),
    ("GOLD AND TEES", 0xE5B94E, 0x7E4E2E),
    ("STABLES", 0xA9643C, CREAM),
    ("POST OFFICE", 0x7FA36A, CREAM),
];

fn cactus(high: f32) -> Shape {
    let mut m = Shape::new();
    let color = 0x5E9A5A;
    let mut post = |x: f32, low: f32, up: f32, w: f32| {
        cutout(&mut m, &[(x - w, low), (x + w, low), (x + w, up - w), (x + w * 0.5, up), (x - w * 0.5, up), (x - w, up - w)], 0.05, color);
    };
    post(0.0, 0.0, high, 0.42);
    post(-1.2, high * 0.42, high * 0.78, 0.28);
    post(1.25, high * 0.34, high * 0.66, 0.28);
    for (x, y) in [(-0.8, high * 0.44), (0.8, high * 0.37)] {
        m.cube(v(x, y + 0.2, 0.02), v(1.1, 0.5, 0.05), color);
    }
    brace(&mut m, 0.0, high * 0.6);
    m
}

fn horse(color: Rgb) -> Shape {
    let mut m = Shape::new();
    for x in [-1.05, -0.75, 0.75, 1.05] {
        cutout(&mut m, &[(x - 0.13, 0.0), (x + 0.13, 0.0), (x + 0.16, 1.3), (x - 0.16, 1.3)], 0.0, color);
    }
    cutout(&mut m, &[(-1.3, 1.1), (1.2, 1.05), (1.35, 1.7), (1.1, 2.0), (-1.2, 1.95), (-1.4, 1.6)], 0.02, color);
    cutout(&mut m, &[(0.75, 1.7), (1.3, 1.5), (2.0, 2.7), (1.6, 3.0)], 0.03, color);
    cutout(&mut m, &[(1.5, 2.7), (2.5, 2.2), (2.6, 2.5), (1.9, 3.15), (1.7, 3.3)], 0.04, color);
    cutout(&mut m, &[(-1.35, 1.9), (-1.75, 0.7), (-1.5, 0.75), (-1.2, 1.7)], 0.05, DARK);
    cutout(&mut m, &[(0.7, 1.95), (1.5, 3.1), (1.7, 3.2), (1.2, 1.9)], 0.06, DARK);
    m.cube(v(-0.05, 2.0, 0.0), v(0.9, 0.2, 0.3), 0xB8543C);
    brace(&mut m, 0.0, 1.6);
    m
}

fn saloon(i: usize) -> Shape {
    let (name, color, trim) = TOWN[i % TOWN.len()];
    let r = |k: i32| rand(i as i32 + 40, k);
    let (w, h) = (11.0 + r(1) * 2.0, 7.4 + r(2) * 3.4);
    let mut m = front(w, h, color, trim, |m| {
        let ink = if trim == CREAM { color } else { CREAM };
        signs::board(m, v(0.0, h - 1.6, 0.3), (w * 0.9, 2.2), Corner::Notch(0.35), (0.2, 0.0), WOOD, trim);
        signs::rim(m, v(0.0, h - 1.6, 0.315), (w * 0.9, 2.2), Corner::Notch(0.35), 0.13, 0.06, ink);
        write(m, Face::West, name, v(0.0, h - 1.6, 0.32), 2.2, w * 0.78, ink);
        door(m, 0.0, (1.9, 2.9), trim, 0x7E4E2E);
        for x in [-w * 0.31, w * 0.31] {
            window(m, x, 1.9, (1.7, 1.8), trim, 0x7FA9B4, false);
            if h > 9.0 {
                window(m, x, 5.4, (1.4, 1.7), trim, 0x7FA9B4, false);
            }
        }
        // Boards.
        for k in 1..(h / 0.9) as i32 {
            m.cube(v(0.0, k as f32 * 0.9, 0.125), v(w, 0.05, 0.02), DARK);
        }
    });
    // A porch.
    m.cube(v(0.0, 3.6, 1.5), v(w + 0.4, 0.18, 3.0), 0x7E4E2E);
    for k in 0..4 {
        m.cube(v((k as f32 / 3.0 - 0.5) * (w - 0.3), 1.8, 2.8), v(0.2, 3.6, 0.2), trim);
    }
    m.cube(v(0.0, 0.12, 1.6), v(w + 0.6, 0.24, 3.2), WOOD);
    m
}

fn western(part: i32) -> Shape {
    let mut m = Shape::new();
    if part == 0 {
        for (n, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let mut s = 176.0;
            for i in 0..5 {
                let which = i * 2 + n;
                // Room for a lane with a camera in it.
                if i == 2 {
                    s += 14.0;
                }
                m.add(&saloon(which), beside(side * 20.5, s, 0.0));
                s += 15.4;
            }
        }
        m.add(&camera(9.0), beside(20.0, 215.0, 0.5));
        m.add(&jib(8.0), beside(-24.0, 214.0, 0.3));
        for (x, s, color) in [(16.4, 196.0, 0x8A5A3A), (-16.4, 236.0, 0xD9B98C), (16.4, 244.0, 0x4E3A3A)] {
            m.add(&horse(color), beside(x, s, 0.1));
        }
        for (x, s) in [(-16.8, 268.0), (16.8, 184.0), (-16.6, 190.0)] {
            m.rod(there(x, 0.0, s).translation, there(x, 1.2, s).translation, 0.5, 9, 0x9A6238);
        }
        return m;
    }
    // Out in the desert.
    for i in 0..26 {
        let r = |k: i32| rand(i + 300, k);
        let (side, s) = (if i % 2 == 0 { -1.0 } else { 1.0 }, 270.0 + i as f32 * 12.6);
        let x = side * (18.0 + r(1) * 19.0);
        match i % 4 {
            0 | 1 => _ = m.add(&cactus(3.6 + r(2) * 3.4), beside(x, s, 0.7)),
            2 => {
                let mut it = Shape::new();
                rock(&mut it, Vec3::ZERO, v(2.4 + r(3) * 2.0, 1.8 + r(4) * 2.4, 2.0), i);
                m.add(&it, there(x, 0.0, s));
            }
            _ => {
                let mut it = Shape::new();
                it.blob(v(0.0, 0.8, 0.0), v(1.0, 0.8, 1.0), 0.5, i, 0xB98A4A);
                m.add(&it, there(side * 16.0, 0.0, s));
            }
        }
    }
    m.add(&gantry(11.0, &[0xFFE3A3, 0xFFE3A3, 0xFFE3A3, 0xFFE3A3]), there(0.0, 0.0, 285.0));
    m.add(&spotlight(7.0, 0xFFF1CC), beside(17.5, 316.0, 0.5));
    m.add(&spotlight(7.0, 0xFFF1CC), beside(-17.5, 390.0, 0.5));
    m.add(&camera(10.0), beside(-21.0, 345.0, 0.5));
    m.add(&jib(9.0), beside(24.0, 425.0, 0.9));
    let mut high_noon = Shape::new();
    // The tower with the clock, which has stopped where it should.
    for (x, z) in [(-1.6, -1.6), (1.6, -1.6), (-1.6, 1.6), (1.6, 1.6)] {
        high_noon.rod(v(x * 1.2, 0.0, z * 1.2), v(x, 9.0, z), 0.2, 5, 0x7E4E2E);
    }
    high_noon.cube(v(0.0, 11.0, 0.0), v(4.4, 4.4, 4.4), 0xB8543C);
    high_noon.block((13.2, 16.0), (2.8, -2.8, 2.8), (0.1, -0.1, 0.1), 0x7E4E2E);
    fan(&mut high_noon, &round(0.0, 11.0, 1.7, 1.7, 20), 2.24, CREAM);
    high_noon.cube(v(0.06, 11.55, 2.28), v(0.16, 1.2, 0.04), DARK).cube(v(-0.08, 11.4, 2.29), v(0.2, 0.85, 0.04), DARK);
    m.add(&high_noon, there(-27.0, 0.0, 300.0) * Transform::from_rotation(Quat::from_rotation_y(0.5)));
    m
}

// ------------------------------------------------------------------- Moon

fn crater(m: &mut Shape, at: Transform, size: f32, seed: i32) {
    let mut it = Shape::new();
    let parts = 18;
    let p = |i: i32, r: f32, y: f32| {
        let i = i.rem_euclid(parts);
        let (sin, cos) = (i as f32 / parts as f32 * TAU).sin_cos();
        let r = r * size * (1.0 + 0.12 * (rand(seed, i) - 0.5));
        v(cos * r, y * size, -sin * r)
    };
    for i in 0..parts {
        for ((r0, y0), (r1, y1), color) in [((0.62, 0.02), (0.0, 0.02), 0x5C5B72), ((0.80, 0.17), (0.62, 0.02), 0x6E6D85), ((1.05, 0.0), (0.80, 0.17), 0xB4B3C6)] {
            it.quad(p(i, r0, y0), p(i + 1, r0, y0), p(i + 1, r1, y1), p(i, r1, y1), color);
        }
    }
    m.add(&it, at);
}

fn lander() -> Shape {
    let mut m = Shape::new();
    for i in 0..4 {
        let (sin, cos) = ((i as f32 + 0.5) * FRAC_PI_2).sin_cos();
        m.rod(v(cos * 1.8, 3.0, sin * 1.8), v(cos * 4.4, 0.3, sin * 4.4), 0.16, 5, STEEL);
        m.rod(v(cos * 1.9, 1.7, sin * 1.9), v(cos * 4.0, 0.7, sin * 4.0), 0.1, 4, STEEL);
        m.column(v(cos * 4.4, 0.05, sin * 4.4), 0.25, (0.8, 0.5), 8, 0xC9CBD9);
    }
    m.surface(crate::art::Surface::Gold).lathe(v(0.0, 1.5, 0.0), &[(0.0, 0.0), (2.5, 0.0), (2.7, 0.5), (2.7, 1.9), (2.3, 2.3)], 8, |_| 0xE9A93A).lit();
    m.lathe(v(0.0, 3.8, 0.0), &[(2.2, 0.0), (2.0, 1.4), (1.2, 2.4), (0.0, 2.6)], 8, |i| if i == 1 { 0xC9CBD9 } else { 0xE4E5EE });
    m.cube(v(0.0, 4.8, 1.75), v(1.0, 0.9, 0.3), DARK);
    m.column(v(0.0, 1.5, 0.0), -1.0, (0.5, 1.1), 9, DARK);
    // A dish, and the ladder down.
    m.rod(v(0.6, 6.2, 0.0), v(1.0, 7.6, 0.0), 0.07, 4, STEEL);
    m.lathe(v(1.0, 7.5, 0.0), &[(0.1, 0.0), (0.8, 0.35), (1.0, 0.8)], 10, |_| CREAM);
    for y in 0..7 {
        m.cube(v(0.0, 0.5 + y as f32 * 0.45, 3.1 - y as f32 * 0.06), v(0.8, 0.08, 0.1), STEEL);
    }
    m
}

fn moon(part: i32) -> Shape {
    let mut m = super::lunar::build(part);
    let from = 680.0 + part as f32 * 215.0;
    for i in 0..22 {
        let r = |k: i32| rand(i + 700 + part * 40, k);
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let (x, s, size) = (side * (20.0 + r(1) * 26.0), from + i as f32 * 9.6, 2.4 + r(2) * 4.4);
        crater(&mut m, there(x, -0.01, s), size, i);
    }
    let guests: &[(f32, f32, f32)] = if part == 0 { &[(-17.0, 712.0, 0.4), (17.6, 768.0, 0.6), (-18.0, 846.0, 0.6)] } else { &[(17.0, 905.0, 0.5), (-17.6, 960.0, 0.6)] };
    for &(x, s, turn) in guests {
        m.add(&astronaut(), scaled(beside(x, s, turn), 1.5));
    }
    if part == 0 {
        let place = there(-28.0, 0.0, 752.0) * Transform::from_rotation(Quat::from_rotation_y(0.7));
        m.add(&lander(), scaled(place, 1.7));
        // It hangs from a crane, as it did when it came down.
        m.add(&jib(16.0), scaled(there(-44.0, 0.0, 747.0) * Transform::from_rotation(Quat::from_rotation_y(1.3)), 1.8));
        m.add(&gantry(12.5, &[0xEAF0FF, 0xEAF0FF, 0xEAF0FF, 0xEAF0FF, 0xEAF0FF]), there(0.0, 0.0, 722.0));
        m.add(&camera(9.0), beside(20.0, 805.0, 0.6));
        m.add(&spotlight(7.0, 0xEAF0FF), beside(17.5, 742.0, 0.6));
        m.add(&spotlight(7.0, 0xEAF0FF), beside(-17.5, 800.0, 0.5));
        // The flag that waves without any wind, thanks to a wire.
        let mut flag = Shape::new();
        flag.rod(Vec3::ZERO, v(0.0, 7.5, 0.0), 0.1, 6, CREAM).rod(v(0.0, 7.4, 0.0), v(3.6, 7.4, 0.0), 0.05, 4, CREAM);
        for i in 0..6 {
            let p = |i: i32, y: f32| v(i as f32 * 0.6, y, (i as f32 * 1.4).sin() * 0.22);
            for back in [false, true] {
                let c = [p(i, 5.2), p(i + 1, 5.2), p(i + 1, 7.4), p(i, 7.4)];
                let color = if i % 2 == 0 { ORANGE } else { CREAM };
                if back { flag.quad(c[1], c[0], c[3], c[2], color) } else { flag.quad(c[0], c[1], c[2], c[3], color) };
            }
        }
        m.add(&flag, there(17.5, 0.0, 838.0) * Transform::from_rotation(Quat::from_rotation_y(0.3)));
        let mut board = Shape::new();
        write(&mut board, Face::Stencil, "NO WIND PLEASE", v(0.0, 2.2, 0.12), 1.2, 6.0, CREAM);
        board.cube(v(0.0, 2.2, 0.0), v(6.8, 1.8, 0.16), DARK);
        for x in [-2.6, 2.6] {
            board.rod(v(x, 0.0, -0.1), v(x, 2.0, -0.1), 0.09, 4, STEEL);
        }
        m.add(&board, beside(18.2, 866.0, 0.8));
    } else {
        // A buggy with a bag of clubs.
        let mut buggy = Shape::new();
        for (x, z) in [(-1.3, -1.7), (1.3, -1.7), (-1.3, 1.7), (1.3, 1.7)] {
            buggy.wheel(v(x, 0.7, z), 0.7, 0.5, 0xC9CBD9);
        }
        buggy.cube(v(0.0, 1.1, 0.0), v(2.2, 0.25, 4.2), 0xC9CBD9);
        buggy.cube(v(0.0, 1.6, 0.4), v(1.9, 0.2, 0.9), ORANGE).cube(v(0.0, 2.0, 0.85), v(1.9, 0.9, 0.15), ORANGE);
        buggy.rod(v(0.5, 1.2, 1.7), v(0.6, 2.9, 2.0), 0.3, 8, TEAL);
        for i in 0..4 {
            buggy.rod(v(0.45 + i as f32 * 0.08, 2.8, 2.0), v(0.3 + i as f32 * 0.2, 3.7, 2.2), 0.04, 4, STEEL);
        }
        buggy.rod(v(-0.6, 1.2, -1.6), v(-0.6, 3.2, -1.6), 0.05, 4, STEEL);
        buggy.lathe(v(-0.6, 3.1, -1.6), &[(0.1, 0.0), (0.6, 0.2), (0.8, 0.55)], 10, |_| CREAM);
        m.add(&buggy, scaled(there(-19.0, 0.0, 912.0) * Transform::from_rotation(Quat::from_rotation_y(0.5)), 1.3));
        m.add(&gantry(12.5, &[0xEAF0FF, 0xFFD27A, 0xEAF0FF, 0xFFD27A, 0xEAF0FF]), there(0.0, 0.0, 962.0));
        m.add(&spotlight(7.0, 0xEAF0FF), beside(17.5, 940.0, 0.6));
        m.add(&jib(9.0), beside(24.0, 930.0, 0.6));
    }
    m
}

// ------------------------------------------------------------------- City

/// A house of cardboard: three walls with windows, and nothing behind.
fn tower(w: f32, h: f32, d: f32, color: Rgb, lit: Rgb, seed: i32) -> Shape {
    let mut m = Shape::new();
    let r = |k: i32| rand(seed, k);
    m.quad(v(-w / 2.0, 0.0, 0.0), v(w / 2.0, 0.0, 0.0), v(w / 2.0, h, 0.0), v(-w / 2.0, h, 0.0), color);
    let dark = 0x2C3550;
    for side in [-1.0f32, 1.0] {
        let x = side * w / 2.0;
        let c = [v(x, 0.0, 0.0), v(x, 0.0, -d), v(x, h, -d), v(x, h, 0.0)];
        if side > 0.0 { m.quad(c[0], c[1], c[2], c[3], color).quad(c[1], c[0], c[3], c[2], WOOD) } else { m.quad(c[1], c[0], c[3], c[2], color).quad(c[0], c[1], c[2], c[3], WOOD) };
    }
    m.quad(v(w / 2.0, 0.0, -0.06), v(-w / 2.0, 0.0, -0.06), v(-w / 2.0, h, -0.06), v(w / 2.0, h, -0.06), WOOD);
    m.cube(v(0.0, h, -d / 2.0), v(w + 0.4, 0.4, d + 0.4), dark);
    let (columns, rows) = ((w / 2.0) as i32, (h / 2.4) as i32);
    for i in 0..columns {
        for k in 0..rows {
            let (x, y) = ((i as f32 + 0.5) / columns as f32 * w - w / 2.0, (k as f32 + 0.6) / rows as f32 * h);
            let on = r(i * 20 + k) < 0.55;
            if on {
                m.glowing();
            }
            m.quad(v(x - 0.5, y - 0.7, 0.05), v(x + 0.5, y - 0.7, 0.05), v(x + 0.5, y + 0.7, 0.05), v(x - 0.5, y + 0.7, 0.05), if on { lit } else { dark });
            m.lit();
        }
    }
    match seed % 3 {
        0 => _ = m.rod(v(0.0, h, -d / 2.0), v(0.0, h + 4.0, -d / 2.0), 0.12, 4, STEEL),
        1 => _ = m.column(v(w * 0.2, h, -d / 2.0), 2.2, (1.0, 1.0), 9, WOOD).column(v(w * 0.2, h + 2.2, -d / 2.0), 1.0, (1.2, 0.0), 9, dark),
        _ => _ = m.cube(v(-w * 0.15, h + 0.8, -d / 2.0), v(w * 0.5, 1.6, d * 0.5), color),
    }
    brace(&mut m, 0.0, h * 0.7);
    m
}

fn tank_toy() -> Shape {
    let mut m = Shape::new();
    let green = 0x6F8A4E;
    for x in [-1.0, 1.0] {
        m.cube(v(x, 0.45, 0.0), v(0.55, 0.9, 3.6), DARK);
    }
    m.cube(v(0.0, 0.95, 0.0), v(1.9, 0.6, 3.2), green);
    m.cube(v(0.0, 1.5, -0.2), v(1.3, 0.6, 1.5), 0x86A35E);
    m.rod(v(0.0, 1.55, 0.4), v(0.0, 2.7, 2.6), 0.13, 6, green);
    // A key to wind it up.
    m.rod(v(0.0, 1.0, -1.6), v(0.0, 1.0, -2.2), 0.07, 5, BRASS);
    for x in [-0.35, 0.35] {
        m.rod(v(x, 0.95, -2.2), v(x, 1.05, -2.2), 0.3, 9, BRASS);
    }
    m
}

const HOUSES: [Rgb; 5] = [0x6E7FA8, 0xA8627A, 0x5E9A8C, 0xC98F55, 0x8573A8];

fn city(part: i32) -> Shape {
    let mut m = Shape::new();
    let (from, count) = if part == 0 { (1186.0, 9) } else { (1336.0, 12) };
    for i in 0..count {
        for (n, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let seed = i * 2 + n as i32 + part * 50;
            let r = |k: i32| rand(seed + 900, k);
            let s = from + i as f32 * 17.5;
            // Room for the mole.
            let by_mole = (s - 1303.0).abs() < 26.0;
            let near = if by_mole { 27.0 } else { 20.5 };
            let (w, h) = (9.0 + r(1) * 5.0, if by_mole { 7.0 + r(2) * 5.0 } else { 10.0 + r(2) * 13.0 });
            m.add(&tower(w, h, 6.0, HOUSES[(r(3) * 4.99) as usize], 0xF6D56A, seed), beside(side * (near + r(4) * 3.0), s, 0.0));
            m.add(&tower(w, h * 1.3 + 4.0, 6.0, HOUSES[(r(5) * 4.99) as usize], 0xBFE8A0, seed + 7), beside(side * (near + 13.0), s + 8.0, 0.0));
        }
    }
    if part == 0 {
        for (x, s, turn) in [(17.0, 1262.0, 0.5), (-17.0, 1258.0, 0.5), (17.5, 1276.0, 0.7), (-17.4, 1274.0, 0.6)] {
            let place = there(x, 0.0, s) * Transform::from_rotation(Quat::from_rotation_y(PI + x.signum() * turn * 0.6));
            m.add(&tank_toy(), scaled(place, 1.25));
        }
        let mut sign = Shape::new();
        for x in [-4.4, 4.4] {
            sign.rod(v(x, 0.0, 0.0), v(x, 7.0, 0.0), 0.2, 6, STEEL);
        }
        let c = v(0.0, 8.4, 0.22);
        signs::board(&mut sign, c, (12.4, 5.0), Corner::Round(0.6), (0.4, 0.0), DARK, 0xF2C744);
        signs::rim(&mut sign, c + Vec3::Z * 0.015, (12.4, 5.0), Corner::Round(0.6), 0.2, 0.13, DARK);
        signs::icon(&mut sign, Icon::Paw, c + v(-4.3, 0.1, 0.03), 2.8, (DARK, 0xF2C744));
        write(&mut sign, Face::Road, "MOLE CROSSING", c + v(1.5, 0.8, 0.03), 3.2, 7.8, DARK);
        write(&mut sign, Face::Road, "WAIT FOR THE BIG STEP", c + v(1.5, -1.1, 0.03), 1.9, 7.8, DARK);
        m.add(&sign, beside(18.4, 1212.0, 0.95));
        m.add(&gantry(12.5, &[0xD7E27A, 0xD7E27A, 0xD7E27A, 0xD7E27A]), there(0.0, 0.0, 1240.0));
        // Cranes on both sides, which hold the mole up. Its ropes are part of it.
        for side in [-1.0f32, 1.0] {
            let mut crane = Shape::new();
            crane.cube(v(0.0, 0.6, 0.0), v(4.0, 1.2, 4.0), DARK);
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                crane.rod(v(x, 1.0, z), v(x, 30.0, z), 0.16, 5, ORANGE);
            }
            for y in 0..9 {
                let (a, b) = (1.0 + y as f32 * 3.2, 4.2 + y as f32 * 3.2);
                for z in [-1.0, 1.0] {
                    crane.rod(v(-1.0, a, z), v(1.0, b, z), 0.08, 4, ORANGE);
                }
            }
            props::truss(&mut crane, v(0.0, 30.0, 0.0), v(-side * 24.0, 30.0, 0.0));
            crane.cube(v(side * 2.4, 29.5, 0.0), v(3.0, 2.4, 2.0), STEEL);
            m.add(&crane, there(side * 21.0, 0.0, 1303.0));
        }
        m.add(&camera(8.0), beside(-18.5, 1230.0, 0.7));
    } else {
        // One that it has knocked over.
        let place = there(-19.0, 0.3, 1352.0) * Transform::from_rotation(Quat::from_rotation_z(1.25)) * Transform::from_rotation(Quat::from_rotation_y(1.2));
        m.add(&tower(8.0, 14.0, 5.0, 0xA8627A, 0xF6D56A, 77), place);
        m.add(&spotlight(7.0, 0xF6F3C8), beside(17.5, 1345.0, 0.7));
        m.add(&jib(9.0), beside(22.0, 1395.0, 0.8));
        for (i, s) in [1366.0, 1376.0, 1450.0, 1462.0].into_iter().enumerate() {
            m.add(&cases(i as i32 + 20), beside(if i % 2 == 0 { 16.8 } else { -16.8 }, s, 0.0));
        }
    }
    m
}

// ------------------------------------------------------------------- Snow

const INNS: [(&str, Face, Rgb, Rgb); 6] = [
    ("Apres Putt", Face::Script, 0x8A3F4A, CREAM),
    ("SKI & TEE HIRE", Face::Slab, 0x3F78B5, CREAM),
    ("HOT CADDIE", Face::Fat, 0xF3C04A, 0x5B3A28),
    ("FROZEN ASSETS", Face::Deco, 0x2F5F6E, 0xBFE6F2),
    ("The Cold Snack", Face::Script, 0xCF4F40, CREAM),
    ("ICE CUP INN", Face::West, 0xF4E6C6, 0x8A3F4A),
];

fn cottage(i: i32) -> Shape {
    let r = |k: i32| rand(i + 1200, k);
    let (w, h) = (9.0 + r(1) * 3.0, 4.6 + r(2) * 1.6);
    let color = [0xB8543C, 0x7A5A48, 0xD9A860, 0x5E7FA0, 0x9A6A8C][i as usize % 5];
    let mut m = Shape::new();
    m.cube(v(0.0, h / 2.0, 0.0), v(w, h, 0.24), color);
    let peak = h + w * 0.42;
    cutout(&mut m, &[(-w / 2.0, h), (w / 2.0, h), (0.0, peak)], 0.12, color);
    for side in [-1.0f32, 1.0] {
        // Beams, and thick snow on the roof.
        let (a, b) = (v(side * (w / 2.0 + 0.8), h - 0.55, 0.3), v(0.0, peak + 0.25, 0.3));
        m.rod(a, b, 0.24, 5, 0x5B3A28);
        m.rod(a + Vec3::Y * 0.45, b + Vec3::Y * 0.45, 0.46, 7, 0xFFFFFF);
        for k in 0..6 {
            let p = a.lerp(b, k as f32 / 6.0) - Vec3::Y * 0.2;
            m.column(p + Vec3::Y * 0.1, -0.4 - r(k + 30) * 0.7, (0.09, 0.0), 4, 0xCDE6F8);
        }
        window(&mut m, side * w * 0.3, 2.3, (1.5, 1.5), CREAM, 0xFFD27A, true);
        m.cube(v(side * w * 0.3, 1.35, 0.35), v(2.0, 0.22, 0.5), 0xFFFFFF);
    }
    window(&mut m, 0.0, h + 0.7, (1.2, 1.2), CREAM, 0xFFD27A, true);
    door(&mut m, 0.0, (1.7, 2.7), CREAM, 0x5B3A28);
    if i % 3 == 0 {
        // Somebody lives off the tourists.
        let (name, face, color, ink) = INNS[(i / 3) as usize % INNS.len()];
        let c = v(0.0, 3.75, 0.5);
        signs::board(&mut m, c, (w * 0.62, 1.05), Corner::Round(0.2), (0.16, 0.1), 0x5B3A28, color);
        write(&mut m, face, name, c + Vec3::Z * 0.03, 0.72, w * 0.55, ink);
        m.cube(c + v(0.0, 0.66, -0.1), v(w * 0.66, 0.2, 0.5), 0xFFFFFF);
    } else if i % 3 == 1 {
        // Beams across the wall, as in older houses.
        for x in [-0.47, -0.16, 0.16, 0.47] {
            m.cube(v(x * w, h * 0.5, 0.16), v(0.24, h, 0.12), 0x5B3A28);
        }
        m.cube(v(0.0, h, 0.17), v(w, 0.26, 0.14), 0x5B3A28);
    }
    m.blob(v(0.0, 0.1, 0.9), v(w * 0.55, 0.5, 0.9), 0.1, i, 0xFFFFFF);
    for x in [-w * 0.3, w * 0.3] {
        brace(&mut m, x, h);
    }
    m
}

fn snowman(size: f32) -> Shape {
    let mut m = Shape::new();
    for (y, r) in [(0.8, 1.0), (2.1, 0.72), (3.1, 0.5)] {
        m.blob(v(0.0, y, 0.0), Vec3::splat(r), 0.04, 5, 0xFFFFFF);
    }
    m.column(v(0.0, 3.1, 0.45), 0.0, (0.0, 0.0), 3, ORANGE);
    m.rod(v(0.0, 3.08, 0.45), v(0.0, 3.02, 1.0), 0.08, 5, ORANGE);
    for (x, y, z) in [(-0.17, 3.25, 0.46), (0.17, 3.25, 0.46), (0.0, 2.3, 0.72), (0.0, 1.95, 0.72)] {
        m.sphere(v(x, y, z), Vec3::splat(0.07), (4, 6), |_, _| DARK);
    }
    m.column(v(0.0, 3.5, 0.0), 0.12, (0.72, 0.72), 12, DARK).column(v(0.0, 3.6, 0.0), 0.7, (0.42, 0.46), 12, DARK);
    m.rod(v(0.6, 2.2, 0.1), v(1.5, 2.8, 0.3), 0.06, 4, WOOD).rod(v(1.5, 3.4, 0.3), v(1.8, 0.4, 0.8), 0.05, 4, STEEL);
    m.cube(v(1.85, 0.35, 0.9), v(0.2, 0.3, 0.5), DARK);
    let mut big = Shape::new();
    big.add(&m, Transform::from_scale(Vec3::splat(size)));
    big
}

fn snow(part: i32) -> Shape {
    let mut m = super::alpine::build(part);
    let from = 1640.0 + part as f32 * 150.0;
    for i in 0..9 {
        for (n, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let k = i * 2 + n as i32 + part * 30;
            let r = |q: i32| rand(k + 1300, q);
            let s = from + i as f32 * 16.6;
            if (i + n as i32) % 3 == 2 {
                for q in 0..3 {
                    let tree = props::flat_tree(6.0 + r(q) * 5.0, if q % 2 == 0 { 0x3F7A6E } else { 0x4F8F7E }, Some(0xFFFFFF));
                    m.add(&tree, there(side * (18.5 + q as f32 * 5.0 + r(q + 5) * 2.0), 0.0, s + r(q + 9) * 9.0) * Transform::from_rotation(Quat::from_rotation_y(r(q + 20) * 3.0)));
                }
            } else {
                m.add(&cottage(k), beside(side * (21.0 + r(4) * 3.0), s, 0.15));
            }
            let tree = props::flat_tree(9.0 + r(7) * 6.0, 0x356A66, Some(0xFFFFFF));
            m.add(&tree, there(side * (34.0 + r(8) * 7.0), 0.0, s + 7.0));
        }
        // Lamps along the road.
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let mut lamp = Shape::new();
        lamp.rod(Vec3::ZERO, v(0.0, 4.4, 0.0), 0.09, 6, DARK);
        lamp.glowing().cube(v(0.0, 4.8, 0.0), v(0.5, 0.75, 0.5), 0xFFD27A).lit();
        lamp.column(v(0.0, 5.15, 0.0), 0.45, (0.5, 0.05), 6, 0xFFFFFF);
        m.add(&lamp, there(side * 15.8, 0.0, from + 8.0 + i as f32 * 16.6));
    }
    if part == 0 {
        m.add(&snowman(1.35), beside(17.4, 1652.0, 0.7));
        m.add(&snowman(1.0), beside(-17.2, 1716.0, 0.6));
        m.add(&gantry(12.0, &[0xEAF4FF, 0xEAF4FF, 0xEAF4FF, 0xEAF4FF]), there(0.0, 0.0, 1650.0));
        let mut sacks = Shape::new();
        for k in 0..6 {
            let (x, y) = if k < 4 { (k as f32 * 1.3 - 2.0, 0.6) } else { (k as f32 * 1.3 - 6.0, 1.5) };
            sacks.blob(v(x, y, 0.0), v(0.75, 0.65, 0.55), 0.15, k, CREAM);
        }
        sacks.cube(v(0.0, 3.3, -0.2), v(5.4, 1.7, 0.15), 0x4F86C2);
        for x in [-2.0, 2.0] {
            sacks.rod(v(x, 0.0, -0.3), v(x, 3.0, -0.3), 0.09, 4, STEEL);
        }
        write(&mut sacks, Face::Hand, "SNOW, 100% PAPER", v(0.0, 3.3, -0.1), 1.2, 4.9, CREAM);
        m.add(&sacks, beside(17.5, 1700.0, 0.7));
        m.add(&camera(8.0), beside(-18.6, 1694.0, 0.6));
    } else {
        // Behind the canvas it is as warm as ever.
        for (i, (x, s)) in [(56.0, 1850.0), (-56.0, 1890.0), (57.0, 1960.0), (-57.0, 2010.0), (55.0, 2040.0), (-55.0, 1960.0)].into_iter().enumerate() {
            let mut tree = Shape::new();
            palm(&mut tree, 2.6, i as i32 + 60);
            m.add(&tree, there(x, 0.0, s));
        }
        m.add(&snowman(1.2), beside(17.0, 1902.0, 0.6));
        m.add(&spotlight(7.0, 0xFFF1CC), beside(-17.5, 1935.0, 0.6));
        m.add(&jib(9.0), beside(23.0, 1990.0, 0.6));
    }
    m
}

// ---------------------------------------------------------------- Pirates

/// The ship, with its keel at 0 and its bow at -z. It rocks, so it is one of the `shows`.
pub fn ship() -> Shape {
    let mut m = Shape::new();
    let row = |z: f32| {
        let t = z / 17.0;
        (5.0 * (1.0 - t.abs().powf(2.6)).max(0.02), 5.6 + 2.6 * t * t + if z > 11.0 { 2.0 } else { 0.0 })
    };
    let parts = 14;
    for i in 0..parts {
        let (z0, z1) = (17.0 - 34.0 * i as f32 / parts as f32, 17.0 - 34.0 * (i + 1) as f32 / parts as f32);
        let ((w0, h0), (w1, h1)) = (row(z0), row(z1));
        for side in [-1.0f32, 1.0] {
            for (a, b, color) in [(0.0, 0.34, 0x5B3A28), (0.34, 0.58, 0x8A5A3A), (0.58, 0.74, BRASS), (0.74, 1.0, 0xB8543C)] {
                let p = |w: f32, h: f32, z: f32, t: f32| v(side * w * (0.55 + 0.45 * t), h * t, z);
                let c = [p(w0, h0, z0, a), p(w1, h1, z1, a), p(w1, h1, z1, b), p(w0, h0, z0, b)];
                if side > 0.0 { m.quad(c[0], c[1], c[2], c[3], color) } else { m.quad(c[1], c[0], c[3], c[2], color) };
            }
            if i > 1 && i < parts - 2 && i % 2 == 0 {
                let (w, h) = row((z0 + z1) / 2.0);
                let p = v(side * w * 0.80, h * 0.47, (z0 + z1) / 2.0);
                m.rod(p, p + v(side * 1.5, 0.1, 0.0), 0.34, 8, DARK);
            }
        }
        let y = |h: f32| h * 0.82;
        m.quad(v(-w0, y(h0), z0), v(w0, y(h0), z0), v(w1, y(h1), z1), v(-w1, y(h1), z1), 0xC98F55);
    }
    m.cube(v(0.0, 4.6, 17.0), v(4.4, 6.4, 0.3), 0xB8543C);
    m.rod(v(0.0, 7.6, -16.0), v(0.0, 10.4, -23.0), 0.25, 6, 0x5B3A28);
    for (z, high) in [(-8.0, 22.0), (3.0, 26.0), (12.0, 19.0)] {
        m.rod(v(0.0, 4.0, z), v(0.0, high, z), 0.34, 7, 0x5B3A28);
        for (low, up, w) in [(8.0, 14.5, 7.6), (15.2, high - 1.4, 5.6)] {
            m.rod(v(-w, up, z - 0.5), v(w, up, z - 0.5), 0.16, 5, 0x5B3A28);
            // Sails full of wind, seen from both sides.
            let bow = |x: f32, t: f32| v(x * (1.0 + 0.1 * (1.0 - t)), low + (up - low) * t, z - 0.6 - 1.9 * (t * PI).sin() * (1.0 - (x / w).powi(2) * 0.5));
            for i in 0..6 {
                for k in 0..4 {
                    let (x0, x1) = (-w + w * i as f32 / 3.0, -w + w * (i + 1) as f32 / 3.0);
                    let (t0, t1) = (k as f32 / 4.0, (k + 1) as f32 / 4.0);
                    let c = [bow(x0, t0), bow(x1, t0), bow(x1, t1), bow(x0, t1)];
                    let color = if i % 2 == 0 { CREAM } else { 0xE9DCC0 };
                    m.quad(c[0], c[1], c[2], c[3], color).quad(c[1], c[0], c[3], c[2], color);
                }
            }
        }
        if z == 3.0 {
            for back in [1.0f32, -1.0] {
                let mut flag = Shape::new();
                flag.quad(v(0.0, 0.0, 0.0), v(3.6, 0.2, 0.0), v(3.6, 2.4, 0.0), v(0.0, 2.2, 0.0), 0x2B2C3E);
                // A golf ball over two crossed clubs.
                fan(&mut flag, &round(1.8, 1.45, 0.55, 0.55, 14), 0.04, CREAM);
                for way in [-1.0f32, 1.0] {
                    let (a, b) = ((1.8 - way * 0.9, 0.3), (1.8 + way * 0.9, 0.95));
                    let mut c = [(a.0, a.1), (a.0 + 0.1, a.1 - 0.12), (b.0 + 0.1, b.1 - 0.12), (b.0, b.1)];
                    if way < 0.0 {
                        c.reverse();
                    }
                    fan(&mut flag, &c, 0.03, CREAM);
                }
                m.add(&flag, Transform::from_xyz(0.0, high, z).with_rotation(Quat::from_rotation_y(if back > 0.0 { 0.2 } else { PI + 0.2 })));
            }
        }
    }
    m
}

/// A row of waves cut out of boards. They go back and forth, so they are one of the `shows`.
pub fn waves(wide: f32, color: Rgb, foam: Rgb) -> Shape {
    let mut m = Shape::new();
    let parts = (wide / 0.9) as usize;
    let high = |x: f32| 1.1 + 1.5 * (x * 0.55).sin().abs();
    ridge(&mut m, (-wide / 2.0, wide / 2.0), -0.6, 0.0, parts, color, high);
    ridge(&mut m, (-wide / 2.0, wide / 2.0), -0.6, -0.06, parts, foam, |x| high(x) + 0.32);
    // From behind they are plywood.
    let mut back = Shape::new();
    ridge(&mut back, (-wide / 2.0, wide / 2.0), -0.6, 0.0, parts, WOOD, |x| high(-x) + 0.32);
    m.add(&back, Transform::from_xyz(0.0, 0.0, -0.1).with_rotation(Quat::from_rotation_y(PI)));
    m
}

/// An arm of something big that lives below.
pub fn tentacle(high: f32) -> Shape {
    let mut m = Shape::new();
    let line = |t: f32| v((t * 4.2).sin() * high * 0.16 + t * t * high * 0.12, t * high, 0.0);
    let parts = 14;
    for i in 0..parts {
        let (a, b) = (i as f32 / parts as f32, (i + 1) as f32 / parts as f32);
        let wide = |t: f32| high * 0.10 * (1.0 - t * 0.85);
        let (p, q) = (line(a), line(b));
        for (z, back) in [(0.0, false), (-0.1, true)] {
            let c = [p - Vec3::X * wide(a) + Vec3::Z * z, p + Vec3::X * wide(a) + Vec3::Z * z, q + Vec3::X * wide(b) + Vec3::Z * z, q - Vec3::X * wide(b) + Vec3::Z * z];
            if back { m.quad(c[1], c[0], c[3], c[2], WOOD) } else { m.quad(c[0], c[1], c[2], c[3], 0x8A5AA0) };
        }
        fan(&mut m, &round(p.x + wide(a) * 0.45, p.y + 0.2, wide(a) * 0.35, wide(a) * 0.35, 9), 0.05, 0xD9A6D0);
    }
    m
}

fn pirates(part: i32) -> Shape {
    let mut m = Shape::new();
    if part == 0 {
        // The ramp that the director wants to see used.
        let mut sign = Shape::new();
        for x in [-3.8, 3.8] {
            sign.rod(v(x, -1.6, 0.0), v(x, 6.0, 0.0), 0.2, 6, WOOD);
        }
        let c = v(0.0, 6.7, 0.2);
        signs::board(&mut sign, c, (11.0, 4.8), Corner::Notch(0.6), (0.35, 0.2), BRASS, 0xB8543C);
        signs::rays(&mut sign, c + Vec3::Z * 0.012, (9.5, 3.4), Vec2::ZERO, 16, 0xC86A4C);
        signs::shaded(&mut sign, Face::West, "BIG STUNT AHEAD", c + v(0.0, 0.85, 0.03), 2.6, 9.0, (CREAM, DARK));
        signs::ribbon(&mut sign, c + v(0.0, -0.95, 0.06), (8.0, 1.1), CREAM, 0xC9A97C);
        write(&mut sign, Face::Deco, "KEEP DRY. KEEP SMILING.", c + v(0.0, -0.95, 0.075), 1.2, 7.4, 0x8A3E2E);
        m.add(&sign, beside(18.6, 2168.0, 0.95));
        m.add(&gantry(12.5, &[0xBFF0E6, 0xBFF0E6, 0xBFF0E6, 0xBFF0E6]), there(0.0, 0.0, 2184.0));
        // Flags at the lip, seen from afar.
        for x in [-4.6f32, 4.6] {
            let mut pole = Shape::new();
            pole.rod(Vec3::ZERO, v(0.0, 6.4, 0.0), 0.08, 5, CREAM);
            for (z, back) in [(0.02, false), (-0.02, true)] {
                let (a, b, c) = (v(0.0, 5.0, z), v(x.signum() * 2.2, 5.7, z), v(0.0, 6.4, z));
                if back == (x > 0.0) { pole.tri(a, c, b, ORANGE) } else { pole.tri(a, b, c, ORANGE) };
            }
            m.add(&pole, there(x, 0.0, 2225.0));
        }
        return m;
    }
    // An island of plaster with a chest on it.
    for (i, (x, s)) in [(-26.0, 2345.0), (27.0, 2318.0), (-25.0, 2440.0), (26.0, 2470.0)].into_iter().enumerate() {
        let mut it = Shape::new();
        it.blob(v(0.0, -1.4, 0.0), v(7.5, 1.9, 6.0), 0.15, i as i32, 0xF0D49A);
        for k in 0..2 {
            let mut tree = Shape::new();
            palm(&mut tree, 1.1 + k as f32 * 0.3, i as i32 * 3 + k);
            it.add(&tree, Transform::from_xyz(-1.8 + k as f32 * 3.0, 0.0, -1.0 - k as f32));
        }
        it.cube(v(1.5, 0.75, 2.6), v(1.9, 0.9, 1.2), 0x7F5538).cube(v(1.5, 1.35, 2.3), v(1.9, 0.4, 0.8), 0x7F5538);
        it.cube(v(1.5, 0.75, 3.22), v(0.35, 0.45, 0.06), BRASS);
        it.surface(crate::art::Surface::Gold).blob(v(1.5, 1.2, 2.7), v(0.8, 0.35, 0.45), 0.3, 6, 0xF2B53C).lit();
        m.add(&it, beside(x, s, 0.4));
    }
    let mut raft = Shape::new();
    raft.cube(v(0.0, -1.2, 0.0), v(9.0, 0.5, 6.0), WOOD);
    raft.add(&camera(7.0), Transform::from_xyz(0.0, -0.95, 0.0));
    m.add(&raft, beside(20.5, 2262.0, 0.55));
    m.add(&jib(11.0), beside(22.0, 2300.0, 0.75) * Transform::from_xyz(0.0, -1.5, 0.0));
    m
}

// ---------------------------------------------------------------- Musical

fn stairs(count: i32, wide: f32) -> Shape {
    let mut m = Shape::new();
    for i in 0..count {
        let (y, z) = (i as f32 * 1.1, -i as f32 * 1.9);
        m.cube(v(0.0, y / 2.0 + 0.5, z - 0.95), v(wide - i as f32 * 1.4, y + 1.0, 1.9), if i % 2 == 0 { 0xF6EFE0 } else { 0xE6D9F2 });
        m.glowing();
        let n = ((wide - i as f32 * 1.4) / 1.1) as i32;
        for k in 0..n {
            m.sphere(v((k as f32 + 0.5 - n as f32 / 2.0) * 1.1, y + 0.75, z + 0.06), Vec3::splat(0.13), (3, 5), |_, _| 0xFFE9A8);
        }
        m.lit();
    }
    m
}

/// How high the steps of `stairs` are, and how far back.
pub fn step(i: i32) -> (f32, f32) {
    (i as f32 * 1.1 + 1.0, i as f32 * 1.9 + 0.95)
}

pub const STAIRS: [(f32, f32); 6] = [(-19.0, 2618.0), (19.0, 2650.0), (-19.0, 2700.0), (19.0, 2735.0), (-19.0, 2790.0), (19.0, 2815.0)];

fn club(high: f32) -> Shape {
    let mut m = Shape::new();
    m.rod(v(0.0, 0.8, 0.0), v(0.0, high, 0.0), 0.22, 7, 0xC9CBD9);
    m.rod(v(0.0, high * 0.78, 0.0), v(0.0, high, 0.0), 0.36, 8, DARK);
    m.blob(v(0.9, 0.9, 0.0), v(1.7, 0.9, 0.8), 0.0, 1, ORANGE);
    m
}

fn musical(part: i32) -> Shape {
    let mut m = Shape::new();
    if part == 0 {
        for (x, s) in STAIRS {
            m.add(&stairs(6, 24.0), beside(x, s, 0.0));
        }
        for (i, s) in [2590.0, 2676.0, 2762.0, 2850.0].into_iter().enumerate() {
            m.add(&gantry(13.5, &[0xFFD27A, 0xC8A6F2, 0xFFD27A, 0xC8A6F2, 0xFFD27A]), there(0.0, 0.0, s));
            for side in [-1.0f32, 1.0] {
                // Two crossed clubs, as tall as a house.
                let mut pair = Shape::new();
                for way in [-1.0f32, 1.0] {
                    pair.add(&club(15.0), Transform::from_xyz(way * 3.6, 0.0, way * 0.4).with_rotation(Quat::from_rotation_z(way * 0.45)).with_scale(v(way, 1.0, 1.0).abs()));
                }
                m.add(&pair, beside(side * 32.0, s + if i % 2 == 0 { 0.0 } else { 10.0 }, 0.4));
            }
        }
        // The frames of the paper stars. The paper is one of the `shows`.
        for s in STARS {
            let mut hoop = Shape::new();
            hoop.ring(v(0.0, 3.5, 0.0), 3.7, 0.16, BRASS);
            hoop.glowing();
            for k in 0..16 {
                let (sin, cos) = (k as f32 / 16.0 * TAU).sin_cos();
                hoop.sphere(v(cos * 3.7, 3.5 + sin * 3.7, 0.22), Vec3::splat(0.14), (3, 5), |_, _| 0xFFF1CC);
            }
            hoop.lit();
            for x in [-3.75, 3.75] {
                hoop.rod(v(x, 3.5, 0.0), v(x, 13.6, 0.0), 0.05, 4, STEEL);
            }
            m.add(&hoop, there(0.0, 0.0, s));
        }
        return m;
    }
    for (side, word) in [(-1.0f32, "FORE!"), (1.0, "ENCORE!")] {
        let mut sign = Shape::new();
        sign.glowing();
        let wide = signs::shaded(&mut sign, Face::Cinema, word, v(0.0, 8.5, 0.0), 9.0, 24.0, (BRASS, 0x6B3F6E));
        signs::bulbs(&mut sign, v(0.0, 8.5, 0.02), (wide + 2.4, 6.6), 1.2, 0.22, &[0xFFF1CC, BRASS]);
        sign.lit();
        for x in [-8.0, 8.0] {
            sign.rod(v(x, 0.0, -0.4), v(x, 11.0, -0.4), 0.2, 5, STEEL);
        }
        sign.rod(v(-10.0, 6.2, -0.4), v(10.0, 6.2, -0.4), 0.14, 5, STEEL);
        m.add(&sign, beside(side * 25.0, 2885.0, 0.55));
    }
    for i in 0..4 {
        for side in [-1.0f32, 1.0] {
            m.add(&spotlight(7.0, if i % 2 == 0 { 0xFFD27A } else { 0xC8A6F2 }), beside(side * 17.0, 2900.0 + i as f32 * 24.0, 0.4));
        }
    }
    m.add(&camera(9.0), beside(19.5, 2962.0, 0.3));
    m.add(&jib(11.0), beside(-22.0, 2972.0, 0.1));
    for (i, (x, word)) in [(17.0, "DIRECTOR"), (18.6, "STAR"), (20.2, "STUNTS"), (21.8, "MOLE")].into_iter().enumerate() {
        m.add(&chair([ORANGE, TEAL, 0x6B4AA8, 0xB8543C][i], word), scaled(there(x, 0.0, 2988.0 + i as f32 * 0.4) * Transform::from_rotation(Quat::from_rotation_y(PI + 0.9)), 1.25));
    }
    m
}

// ------------------------------------------------------------ Behind it all

/// The screen over the road behind the hole, and the back gate.
fn end() -> Shape {
    let mut m = Shape::new();
    let mut it = Shape::new();
    let (w, low, high) = SCREEN;
    for x in [-w / 2.0 - 0.6, w / 2.0 + 0.6] {
        it.block_at(x, (0.0, high + 1.4), (1.0, -1.2, 1.2), (0.8, -0.9, 0.9), 0x35245C);
        it.cube(v(x, high + 1.8, 0.0), v(2.4, 0.8, 2.6), BRASS);
    }
    it.cube(v(0.0, (low + high) / 2.0, -0.3), v(w, high - low, 0.4), 0x1D1838);
    for y in [low - 0.3, high + 0.3] {
        it.cube(v(0.0, y, 0.0), v(w + 1.0, 0.7, 1.4), BRASS);
    }
    m.add(&it, screen());
    for (n, x, s, color) in [(13, -32.0, 3120.0, 0xE8D2B0), (14, 34.0, 3120.0, 0xDDBF97), (15, -32.0, 3180.0, 0xDDBF97), (16, 34.0, 3180.0, 0xE8D2B0)] {
        m.add(&stage(n, color), beside(x, s, 0.0));
    }
    for i in 0..14 {
        for x in [-17.5, 17.5] {
            let mut tree = Shape::new();
            palm(&mut tree, 1.1, i + 90);
            m.add(&tree, there(x, 0.0, 3085.0 + i as f32 * 28.0));
        }
    }
    let mut bye = Shape::new();
    for x in [-15.5, 15.5] {
        bye.cube(v(x, 6.0, 0.0), v(2.0, 12.0, 2.0), 0xEFD8B4);
    }
    bye.cube(v(0.0, 13.0, 0.0), v(35.0, 4.0, 1.4), TEAL);
    signs::rim(&mut bye, v(0.0, 13.0, 0.72), (34.4, 3.5), Corner::Step(0.6), 0.0, 0.14, BRASS);
    text(&mut bye, "EXIT THROUGH THE ROUGH", v(0.0, 13.0, 0.74), 2.6, 31.0, CREAM);
    m.add(&bye, there(0.0, 0.0, 3240.0));
    m
}

/// How wide the screen is, and from where to where it reaches.
pub const SCREEN: (f32, f32, f32) = (31.0, 7.4, 21.0);

pub fn screen() -> Transform {
    there(0.0, 0.0, COURSE_LENGTH + 44.0)
}

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = Vec::new();
    for f in 1..=6 {
        jobs.push(Box::new(move || views(f)));
        jobs.push(Box::new(move || big_view(f)));
    }
    for part in 0..2 {
        for set in [avenue, western, moon, city, snow, pirates, musical] {
            jobs.push(Box::new(move || set(part)));
        }
    }
    jobs.push(Box::new(super::cast::sunbeds));
    jobs.push(Box::new(end));
    build_all(jobs).into_iter().filter(|m| !m.is_empty()).map(|shape| Piece { afar: FAR, ..Piece::from(shape) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::studio::film;

    /// Nobody can drive into a set, and every one lies between its two hangars.
    #[test]
    fn sets_stay_between_their_hangars() {
        for f in 1..=6 {
            let (from, to) = span(f);
            assert!(film(from) == f && film(to) == f, "{f}: {from}..{to}");
        }
    }
}
