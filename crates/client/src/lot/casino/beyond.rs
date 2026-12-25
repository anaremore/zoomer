//! What is around the lot: the motel, the pool, the way out, the highway, and a lot of nothing.

use super::{dusk::ROSE_TUBE, *};
use crate::signs::disk;

/// The motel, the pool, the highway, and a lot of nothing.
pub fn around() -> Shape {
    let mut m = Shape::new();
    let half = meet::HALF;
    let street = -FROM + 14.0;
    m.floor((-700.0, 700.0), (-560.0, -FROM + 420.0), -0.06, SAND);
    m.floor((-700.0, 700.0), (street - 5.5, street + 5.5), -0.02, 0x564C58);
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
    way_out(&mut m);
    m.rod(v(-12.0, 0.9, -FROM), v(-12.0, 1.4, -FROM), 0.07, 6, BRASS);
    m.rod(v(-8.8, 0.9, -FROM), v(-8.8, 1.4, -FROM), 0.07, 6, BRASS);
    let mut rooms = Shape::new();
    motel(&mut rooms);
    m.add(&rooms, stand(-half - WIDE, 0.0, (FROM + FRONT) / 2.0, FRAC_PI_2));
    pool(&mut m);
    desert(&mut m);
    m
}

/// An arch over the way out, high enough for a bus, and globes along the wall.
fn way_out(m: &mut Shape) {
    let z = -FROM;
    for side in [-1.0f32, 1.0] {
        let foot = v(side * 7.3, 0.0, z);
        m.lathe(foot, &[(0.42, 0.0), (0.42, 1.5), (0.34, 1.6), (0.2, 1.62), (0.2, 6.0), (0.0, 6.0)], 12, |i| if i < 2 { CLAY } else { STUCCO });
        for i in 0..6 {
            let c = v(side * (15.0 + i as f32 * 7.6), 1.13, z);
            m.lathe(c, &[(0.16, 0.0), (0.09, 0.14), (0.0, 0.14)], 8, |_| BRASS);
            m.glowing().sphere(c + Vec3::Y * 0.34, Vec3::splat(0.24), (5, 9), |_, _| 0xFFE6B0).lit();
        }
    }
    // It swings up like a ball that knows where it goes.
    let p = |t: f32, up: f32| v(mix(-8.4, 8.4, t), 5.7 + (t * PI).sin() * 1.1 + up, z);
    for i in 0..16 {
        let (t, u) = (i as f32 / 16.0, (i + 1) as f32 / 16.0);
        let thick = |t: f32| 0.35 + (t * PI).sin() * 0.55;
        let (a, b, c, d, deep) = (p(t, 0.0), p(u, 0.0), p(u, thick(u)), p(t, thick(t)), Vec3::Z * 0.3);
        m.quad(a + deep, b + deep, c + deep, d + deep, PALM).quad(b - deep, a - deep, d - deep, c - deep, PALM);
        m.quad(d + deep, c + deep, c - deep, d - deep, BRASS).quad(a - deep, b - deep, b + deep, a + deep, BRASS);
        for way in [-1.0f32, 1.0] {
            m.glowing().rod(d + deep * way * 1.1 - Vec3::Y * 0.1, c + deep * way * 1.1 - Vec3::Y * 0.1, 0.045, 4, ROSE_TUBE).lit();
        }
    }
    for (turn, text, color) in [(0.0, "The Lucky Lie", GOLD), (PI, "MIND THE ROUGH", AQUA)] {
        let mut it = Shape::new();
        signs::board(&mut it, v(0.0, 0.0, 0.40), (7.2, 1.7), Corner::Notch(0.36), (0.3, 0.09), BRASS, NIGHT);
        neon(&mut it, if turn == 0.0 { Face::Script } else { Face::Deco }, text, v(0.0, 0.02, 0.45), if turn == 0.0 { 1.3 } else { 0.72 }, 6.2, color);
        m.add(&it, stand(0.0, 7.3, FROM, turn));
    }
}

/// Two floors of rooms along the lot. Its front looks along z.
fn motel(m: &mut Shape) {
    let (w, h, d) = (FRONT - FROM - 4.0, 6.5, 9.0);
    let count = 24;
    m.cube(v(0.0, h / 2.0, -d / 2.0 - 1.6), v(w, h, d), STUCCO);
    m.cube(v(0.0, h + 0.2, -d / 2.0 - 0.7), v(w + 0.8, 0.4, d + 2.4), PALM);
    m.cube(v(0.0, h - 0.06, 0.45), v(w + 0.6, 0.14, 0.12), BRASS);
    m.glowing().rod(v(-w / 2.0, h + 0.2, 0.56), v(w / 2.0, h + 0.2, 0.56), 0.07, 5, ROSE_TUBE).lit();
    // A bed under the moon, for those who can't read any more. The sign stands across the roof, so that the lot sees it.
    for x in [-24.0f32, 30.0] {
        for turn in [FRAC_PI_2, -FRAC_PI_2] {
            let mut it = Shape::new();
            signs::board(&mut it, v(0.0, 0.0, 0.12), (4.6, 4.6), Corner::Round(1.5), (0.12, 0.16), BRASS, 0x2A3F5A);
            signs::tube(&mut it, v(0.0, 0.0, 0.13), (4.6, 4.6), Corner::Round(1.5), 0.3, 0.05, AQUA);
            it.glowing();
            signs::icon(&mut it, Icon::Bed, v(0.0, -0.65, 0.16), 2.7, (GOLD, 0x2A3F5A));
            signs::icon(&mut it, Icon::Moon, v(-0.95, 1.05, 0.16), 1.3, (0xFFF2CC, 0x2A3F5A));
            m.add(&it, Transform::from_xyz(x, h + 3.7, -1.2).with_rotation(Quat::from_rotation_y(turn)));
        }
        m.cube(v(x, h + 0.9, -1.2), v(0.2, 1.4, 0.5), BRASS);
    }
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
            let lit = r(1) < 0.55;
            if lit {
                m.glowing();
            }
            m.cube(c + Vec3::Z * 0.03, v(2.1, 1.3, 0.12), if lit { 0xFFC465 } else { 0x3F6F7C }).lit();
            // Curtains, each drawn as somebody left it.
            let drawn = 0.25 + r(2) * 0.7;
            m.cube(c + v(-1.05 + drawn / 2.0, 0.0, 0.05), v(drawn, 1.26, 0.12), [0xE0A070, 0xD9C08A, 0x8FC0B4][(r(3) * 3.0) as usize % 3]);
            m.cube(v(x + 0.9, y + 0.45, -1.35), v(1.3, 0.5, 0.45), 0xD5C7AE);
            if lit && r(4) < 0.45 {
                // Somebody is in, and looks at what there is on television.
                let foot = v(x + 0.9 + r(5) * 0.5, y + 0.82, -1.482);
                m.glowing();
                m.quad(foot + v(-0.26, 0.0, 0.0), foot + v(0.26, 0.0, 0.0), foot + v(0.19, 0.52, 0.0), foot + v(-0.19, 0.52, 0.0), 0x8A4A3C);
                disk(m, foot + Vec3::Y * 0.70, 0.17, 0x8A4A3C);
                m.lit();
            }
            // A lamp beside every door, and what it does to the wall.
            let lamp = v(x - 0.62, y + 1.95, -1.6);
            let p = |k: i32| lamp + v((k as f32 / 10.0 * TAU).cos() * 0.36, (k as f32 / 10.0 * TAU).sin() * 0.36 - 0.1, 0.012);
            for k in 1..9 {
                m.glowing().tri(p(0), p(k), p(k + 1), 0xFFCF8C).lit();
            }
            m.cube(lamp + v(0.0, 0.12, 0.1), v(0.16, 0.08, 0.2), PALM);
            m.glowing().cube(lamp + v(0.0, 0.0, 0.11), v(0.11, 0.18, 0.13), 0xFFFBE8).lit();
        }
    }
}

/// Behind the wall on the right: a pool in the shape of a kidney, chairs, and a board nobody should jump from.
fn pool(m: &mut Shape) {
    let x = meet::HALF + WIDE;
    m.floor((x, x + 46.0), (-FRONT + 4.0, 236.0), 0.02, 0xD9B592);
    // Slabs, some of them in the color of the roofs around here.
    for i in 0..13 {
        let z = -FRONT + 4.0 + i as f32 * 9.6;
        m.floor((x, x + 46.0), (z, z + 0.12), 0.026, 0xAE8268);
        for k in 0..5 {
            if (i + k) % 3 == 0 {
                m.floor((x + k as f32 * 9.2, x + (k + 1) as f32 * 9.2), (z + 0.12, z + 9.6), 0.023, 0xC98F70);
            }
            if i == 0 {
                m.floor((x + (k + 1) as f32 * 9.2 - 0.12, x + (k + 1) as f32 * 9.2), (-FRONT + 4.0, 236.0), 0.030, 0xAE8268);
            }
        }
    }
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
        // There are lamps in it.
        m.glowing().tri(up(c, 0.05), up(edge(i + 1, 0.0), 0.05), up(edge(i, 0.0), 0.05), 0x3DBDC4);
        m.tri(up(c + v(0.0, 0.0, 2.0), 0.06), up(edge(i + 1, -4.0), 0.06), up(edge(i, -4.0), 0.06), 0x83E6DA).lit();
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
