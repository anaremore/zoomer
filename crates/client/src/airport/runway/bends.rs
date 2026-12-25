//! What stands beside the two bends between the tower and the runway, s 1905 to 2200: tall things on the outside of each,
//! where one looks for seconds. The jet comes down right over it, so nothing on the left is higher than its lamps allow.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use super::super::{BLUE, CONCRETE, CREAM, DARK, Job, MINT, ORANGE, ROAD, YELLOW, job, props, rand, slab, turned, v, vehicles};
use super::{Around, FIELD, GLASS, small_plane};
use crate::{
    art::{Rgb, Shape, Surface},
    lettering::Face,
    place,
    signs::{Corner, Icon, board, fade, hazard, write},
    track::at,
};

pub fn build() -> Vec<Job> {
    vec![job(|| turned(27.5, 0.0, 1988.0, -FRAC_PI_2 + 0.05).around(&freight())), job(in_front), job(hangars), job(bank), job(inside)]
}

/// Half as long as the cargo shed, how high, and how deep.
const SHED: (f32, f32, f32) = (31.0, 10.5, 17.0);

/// Where parcels wait until nobody misses them any more. Its front is at z = 0 and looks along +z.
fn freight() -> Shape {
    let mut m = Shape::new();
    let (half, high, deep) = SHED;
    let bays = 6;
    let wide = half * 2.0 / bays as f32;
    let (door, top, sill) = (7.4, 5.9, 1.1);
    let wall = 0x5F86B0;
    // Its walls, with a hole for each door, and light behind that.
    m.cube(v(0.0, high / 2.0, -deep + 0.2), v(half * 2.0, high, 0.4), wall);
    for x in [0.2 - half, half - 0.2] {
        m.cube(v(x, high / 2.0, -deep / 2.0), v(0.4, high, deep - 0.4), wall);
    }
    m.cube(v(0.0, (top + high) / 2.0, -0.2), v(half * 2.0, high - top, 0.4), wall);
    m.cube(v(0.0, sill / 2.0, 0.6), v(half * 2.0 + 0.1, sill, 2.4), CONCRETE);
    let mut edge = Shape::new();
    hazard(&mut edge, Vec3::ZERO, (half * 2.0, 0.5), (DARK, YELLOW));
    m.add(&edge, Transform::from_xyz(0.0, sill - 0.3, 1.82));
    for i in 0..=bays {
        let x = -half + i as f32 * wide;
        let thick = if i == 0 || i == bays { (wide - door) / 2.0 } else { wide - door };
        let x = x + if i == 0 { thick / 2.0 } else if i == bays { -thick / 2.0 } else { 0.0 };
        m.cube(v(x, top / 2.0, -0.2), v(thick, top, 0.4), wall).cube(v(x, high / 2.0 + 0.03, 0.12), v(0.6, high, 0.4), CREAM);
    }
    for i in 0..bays {
        let x = -half + (i as f32 + 0.5) * wide;
        m.glowing();
        let (a, b, back) = (x - door / 2.0, x + door / 2.0, -5.0);
        m.quad(v(a, sill, back), v(b, sill, back), v(b, top, back), v(a, top, back), 0xF3C67E);
        m.quad(v(a, sill, -0.4), v(a, sill, back), v(a, top, back), v(a, top, -0.4), 0xDBA25E).quad(v(b, sill, back), v(b, sill, -0.4), v(b, top, -0.4), v(b, top, back), 0xDBA25E);
        m.quad(v(a, sill, -0.6), v(b, sill, -0.6), v(b, sill, back), v(a, sill, back), 0xC48C52);
        m.lit();
        // One is shut halfway, as somebody has gone home.
        if i == 3 {
            for k in 0..4 {
                m.cube(v(x, top - 0.4 - k as f32 * 0.8, -0.1), v(door, 0.74, 0.24), if k % 2 == 0 { 0xC9CFDA } else { 0xB4BCCB });
            }
        }
        for (k, off) in [-1.9f32, 1.8].into_iter().enumerate() {
            let seed = i * 2 + k;
            if seed == 7 {
                continue;
            }
            let color = [MINT, ORANGE, CREAM, BLUE, YELLOW][seed % 5];
            m.add(&props::container(color), Transform::from_xyz(x + off, sill, -2.2 - 0.5 * rand(seed as i32, 7)).with_rotation(Quat::from_rotation_y(0.2 * (rand(seed as i32, 8) - 0.5))));
        }
        // A number over each, and a roof against the rain.
        let mut number = Shape::new();
        board(&mut number, Vec3::ZERO, (1.7, 1.7), Corner::Round(0.2), (0.16, 0.1), DARK, YELLOW);
        write(&mut number, Face::Road, &format!("{}", i + 1), v(0.0, 0.0, 0.04), 1.6, 1.4, DARK);
        m.add(&number, Transform::from_xyz(x - wide / 2.0 + 1.35, top + 1.6, 0.45));
        slab(&mut m, [v(a - 0.4, top + 0.1, 2.6), v(b + 0.4, top + 0.1, 2.6), v(b + 0.4, top + 0.6, -0.05), v(a - 0.4, top + 0.6, -0.05)], v(0.0, 0.24, 0.0), YELLOW);
    }
    // A roof like the teeth of a saw, with windows to the north, where there is nothing to see.
    for i in 0..bays {
        let (a, b) = (-half - 0.3 + i as f32 * (half * 2.0 + 0.6) / bays as f32, -half - 0.3 + (i + 1) as f32 * (half * 2.0 + 0.6) / bays as f32);
        props::prism(&mut m, &[(a, high), (b, high), (b, high + 3.4), (b - 0.5, high + 3.4)], (-deep - 0.3, 0.5), if i % 2 == 0 { CREAM } else { 0xEADFC4 });
        m.surface(Surface::Glass).cube(v(b + 0.02, high + 1.8, -deep / 2.0), v(0.1, 2.0, deep - 2.0), GLASS).lit();
    }
    m.add(&props::sign((30.0, 3.4), Icon::Ticket, "AIR MAIL", "SLOWER THAN WALKING"), Transform::from_xyz(-8.0, high - 1.55, 0.75));
    m
}

/// What waits in front of it, and beside the road before the tower.
fn in_front() -> Shape {
    let mut m = Shape::new();
    m.add(&vehicles::tanker(CREAM, "MILK"), turned(22.2, 0.0, 1972.0, 0.05));
    m.add(&props::train(2, 61), turned(21.6, 0.0, 2000.0, 0.02));
    m.add(&vehicles::caterer(0.0), turned(23.0, 0.0, 2026.0, 0.5));
    for i in 0..5 {
        let up = if i % 2 == 0 { 2 } else { 1 };
        for k in 0..up {
            m.add(&props::container([ORANGE, MINT, BLUE, CREAM, YELLOW][(i + k * 2) % 5]), turned(24.0 + i as f32 * 3.9, k as f32 * 2.62, 1938.0 + i as f32 * 1.2, 0.05 * i as f32 - 0.1));
        }
    }
    m.add(&props::mast(15.0), turned(30.0, 0.0, 2034.0, -0.4));
    m
}

/// Three small hangars right under the way of the jet, which is why their roofs are so low.
fn hangars() -> Shape {
    let mut m = Shape::new();
    // Along the road, how far they have opened, and what they say.
    let row: [(f32, Rgb, Rgb, &str); 3] = [(2090.0, 0xD9703A, YELLOW, "MIND YOUR HEAD"), (2114.0, 0x2F7F78, CREAM, "TWO CAREFUL PILOTS"), (2138.0, 0x3E7CB1, ORANGE, "SOLD AS SEEN")];
    for (i, (s, color, trim, says)) in row.into_iter().enumerate() {
        let mut it = Shape::new();
        let (w, h, deep) = (9.6, 7.6, 14.0);
        let count = 12;
        let arch = |w: f32, h: f32, z: f32| -> Vec<Vec3> {
            (0..=count).map(|k| (k as f32 / count as f32 * PI).sin_cos()).map(|(s, c)| v(w * c.signum() * c.abs().powf(0.7), h * s.max(0.0).powf(0.7), z)).collect()
        };
        let rows: Vec<Vec<Vec3>> = (0..=4).map(|k| arch(w, h, -deep + deep * k as f32 / 4.0)).collect();
        it.skin(&rows, |k, _| Some(if k % 2 == 0 { color } else { fade(color, DARK, 0.1) }));
        let (outer, inner, end) = (arch(w + 0.4, h + 0.4, 0.05), arch(w - 1.1, h - 1.4, 0.05), arch(w - 1.1, h - 1.4, -6.0));
        for k in 0..count {
            it.quad(outer[k], outer[k + 1], inner[k + 1], inner[k], trim);
            it.quad(outer[k] - Vec3::Z * 0.7, outer[k + 1] - Vec3::Z * 0.7, outer[k + 1], outer[k], trim);
            it.tri(v(0.0, 0.0, -deep), arch(w, h, -deep)[k + 1], arch(w, h, -deep)[k], color);
            it.glowing();
            it.quad(inner[k], inner[k + 1], end[k + 1], end[k], 0xDBA25E).tri(v(0.0, 0.0, -6.0), end[k], end[k + 1], 0xF3C67E).lit();
        }
        match i {
            // Its owner has measured everything but the tail.
            0 => it.add(&small_plane(MINT), Transform::from_xyz(0.4, 0.05, 1.2).with_rotation(Quat::from_rotation_y(0.25))),
            1 => it.add(&small_plane(ORANGE), Transform::from_xyz(0.0, 0.05, 2.4).with_rotation(Quat::from_rotation_y(PI - 0.2))),
            _ => it.add(&props::crate_(v(4.4, 3.0, 2.6), 0xD9AE74, "PLANE\nSOME PARTS"), Transform::from_xyz(-2.2, 0.05, -1.4)).add(&props::crate_(v(3.0, 2.2, 2.4), 0xCF9F63, "WING"), Transform::from_xyz(2.6, 0.05, -0.8)),
        };
        let mut sign = Shape::new();
        board(&mut sign, Vec3::ZERO, (11.0, 1.7), Corner::Round(0.2), (0.3, 0.12), CREAM, DARK);
        write(sign.glowing(), Face::Road, says, v(0.0, 0.0, 0.05), 1.7, 10.0, YELLOW);
        it.add(&sign, Transform::from_xyz(0.0, h + 0.9, 0.3));
        // Turned a little to whoever comes.
        m.add(&it, turned(-31.0, 0.0, s, FRAC_PI_2 - 0.38));
    }
    // A sock, and drums of something that nobody has opened.
    for (k, (x, s)) in [(-19.5, 2075.0), (-20.6, 2076.4), (-20.0, 2101.0), (-19.6, 2126.0), (-20.8, 2127.0), (-20.4, 2150.0)].into_iter().enumerate() {
        m.column(at(ROAD, x, 0.0, s), 1.3, (0.5, 0.5), 9, [BLUE, ORANGE, YELLOW][k % 3]);
    }
    m.add(&super::windsock(7.0, 0.8), turned(-19.0, 0.0, 2156.0, 0.0));
    m.add(&vehicles::follow(), turned(-20.5, 0.0, 2112.0, 0.3));
    m
}

/// A long bank of grass behind all of that, with trees on it, so that the town isn't all there is.
fn bank() -> Shape {
    let mut m = Shape::new();
    let profile = [(-78.0, FIELD), (-68.0, 3.2), (-60.0, 3.8), (-54.0, 2.4), (-46.0, FIELD)];
    let (from, to) = (1945.0, 2222.0);
    let steps = 24;
    let row = |i: usize| {
        let t = i as f32 / steps as f32;
        // Runs out at both ends.
        let up = (t.min(1.0 - t) * 6.0).min(1.0) * (0.85 + 0.15 * (i as f32 * 1.3).sin());
        profile.map(|(x, y)| at(ROAD, x, FIELD + (y - FIELD) * up, from + (to - from) * t)).to_vec()
    };
    let rows: Vec<Vec<Vec3>> = (0..=steps).map(row).collect();
    let mut low = Shape::new();
    low.skin(&rows, |i, _| Some([0x6DA05A, 0x66995A][i % 2])).as_ground();
    m.add(&low, Transform::IDENTITY);
    for i in 0..26 {
        let r = |k: i32| rand(i + 400, k);
        let (x, s) = (-(58.0 + 9.0 * r(1)), from + 26.0 + (to - from - 52.0) * (i as f32 + r(2)) / 26.0);
        let size = 2.4 + 1.5 * r(3);
        let foot = at(ROAD, x, 2.6, s);
        m.column(foot, size * 1.2, (0.4, 0.26), 6, 0x7A5A48).surface(Surface::Leaves);
        m.blob(foot + v(0.0, size * 1.6, 0.0), v(size, size * 0.9, size), 0.25, i, [0x4F8F58, 0x5F9E58, 0x79AC58][(r(4) * 2.99) as usize]);
        m.blob(foot + v(size * 0.6, size * 1.2, size * 0.3), Vec3::splat(size * 0.6), 0.25, i + 50, 0x5A9756).lit();
    }
    m
}

/// Inside of the last bend: low enough to see the runway over it, and the last good advice before that.
fn inside() -> Shape {
    let mut m = Shape::new();
    let (from, to) = (2076.0, 2194.0);
    let steps = 24;
    let bank = |x: f32, y: f32, i: usize| at(ROAD, x, y, from + (to - from) * i as f32 / steps as f32);
    let mut low = Shape::new();
    let rows: Vec<Vec<Vec3>> = (0..=steps).map(|i| [(18.0, 0.0), (19.0, 0.7), (23.0, 1.1), (27.0, 0.7), (28.0, 0.0)].map(|(x, y)| bank(x, y * if i == 0 || i == steps { 0.0 } else { 1.0 }, i)).to_vec()).collect();
    low.skin(&rows, |i, _| Some([0x6DA05A, 0x66995A][i % 2])).as_ground();
    m.add(&low, Transform::IDENTITY);
    // Bushes that spell nothing, in the colors of the airport.
    for i in 0..15 {
        let s = from + 8.0 + i as f32 * 7.4;
        if (2088.0..2106.0).contains(&s) {
            continue;
        }
        let p = at(ROAD, 22.6 + 1.6 * rand(i, 3), 0.95, s);
        if i % 3 == 1 {
            place::bush(&mut m, p, 1.5 + 0.5 * rand(i, 4), i, 0x4F8F58);
        } else {
            for k in 0..5 {
                let at = p + v(0.9 * (k as f32 - 2.0), 0.3, 0.8 * rand(i * 5 + k, 6));
                m.sphere(at, Vec3::splat(0.34), (4, 6), |_, _| [YELLOW, ORANGE, CREAM][(i / 3 % 3) as usize]);
                m.rod(at - Vec3::Y * 0.7, at, 0.06, 4, 0x4F8F58);
            }
        }
    }
    m.add(&props::standing((14.0, 3.2), 2.6, Icon::Eye, "LOOK UP", "THEN QUICKLY DOWN"), turned(27.5, 0.6, 2097.0, -0.34));
    m
}
