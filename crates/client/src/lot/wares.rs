//! What lies in the windows of the mall, as good as what one can wear and drive: shoes are the shoes of the game, and wheels
//! are its wheels. Everything stands on its place and looks to +z.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::{craft::*, *};
use crate::{people::rig::{self, Joint}, scene::{CHROME, DARK}, signs::{self, Corner, Icon, fade}, trim};

/// How far the sole is under the joint of a foot.
const SOLE: f32 = 0.080;

/// A pair of shoes from the wardrobe, with the toes to whoever looks in and a little apart.
pub fn pair(m: &mut Shape, at: Vec3, shoes: &str) {
    let who = Character::from_text(&format!("bottoms=shorts:navy/ink; shoes={shoes}"));
    let (_, limbs) = rig::limbs_near(&who, false);
    let one = crate::crowd::eased(&limbs[Joint::FootL as usize], 0.0022);
    // For feet a little larger than anybody here has, or one wouldn't see them from the walk.
    const LARGE: f32 = 1.65;
    for side in [-1.0f32, 1.0] {
        let place = Transform::from_translation(at + v(side * 0.20, SOLE * LARGE, 0.0)).with_rotation(Quat::from_rotation_y(PI - 0.95 + side * 0.10));
        m.add(&one, place.with_scale(Vec3::splat(LARGE)));
    }
}

/// The box they come in, with its lid.
pub fn shoebox(m: &mut Shape, at: Vec3, color: Rgb) {
    m.cube(at + Vec3::Y * 0.065, v(0.54, 0.13, 0.34), fade(color, 0x2B2440, 0.18));
    m.cube(at + Vec3::Y * 0.145, v(0.56, 0.05, 0.36), color);
    m.cube(at + v(-0.14, 0.065, 0.173), v(0.16, 0.07, 0.008), CREAM);
}

/// A wheel on its tire that hangs on a wall or leans on something, with its good side to the road.
pub fn rim(m: &mut Shape, at: Vec3, r: f32, draw: fn(f32, f32) -> Shape, turn: f32) {
    let wheel = crate::crowd::eased(&draw(r, r * 0.34), 0.0015);
    m.add(&wheel, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_y(turn)));
}

/// All that the reaper has on his wall.
pub const RIMS: [fn(f32, f32) -> Shape; 8] = [trim::five_spoke, trim::golden, trim::cup, trim::whitewall, trim::nets, trim::turbofan, trim::citrus, trim::capped];

/// The front of a record, `size` wide, with one simple picture. There are seven.
pub fn sleeve(m: &mut Shape, at: Vec3, size: f32, which: usize) {
    const DEEP: f32 = 0.018;
    let (paper, ink, spot) = PRINTS[which % PRINTS.len()];
    m.cube(at, v(size, size, DEEP * 2.0), paper);
    let on = |x: f32, y: f32, k: i32| at + v(x * size, y * size, DEEP + 0.004 * k as f32);
    // What would stick out over the edge of the paper is left away.
    let disc = |m: &mut Shape, (x, y): (f32, f32), r: f32, k: i32, color: Rgb, from: f32| {
        let p = |a: f32| on(x + a.cos() * r, (y + a.sin() * r).max(from), k);
        for i in 0..20 {
            m.tri(on(x, y.max(from), k), p(i as f32 / 20.0 * TAU), p((i + 1) as f32 / 20.0 * TAU), color);
        }
    };
    let band = |m: &mut Shape, (a, b): (f32, f32), (low, high): (f32, f32), k: i32, color: Rgb| {
        m.quad(on(a, low, k), on(b, low, k), on(b, high, k), on(a, high, k), color);
    };
    match which % PRINTS.len() {
        0 => {
            // The sun goes down in stripes.
            disc(m, (0.0, -0.02), 0.34, 1, ink, -0.16);
            for i in 0..4 {
                let y = -0.20 - i as f32 * 0.075;
                band(m, (-0.36 + i as f32 * 0.05, 0.36 - i as f32 * 0.05), (y - 0.022, y + 0.022), 1, spot);
            }
        }
        1 => {
            for (i, r) in [0.40, 0.31, 0.22, 0.12].into_iter().enumerate() {
                disc(m, (0.0, 0.0), r, i as i32 + 1, if i % 2 == 0 { ink } else { spot }, -1.0);
            }
        }
        2 => {
            // A road into the dark, and the moon.
            m.tri(on(-0.38, -0.5, 1), on(0.38, -0.5, 1), on(0.0, 0.02, 1), ink);
            for (low, high) in [(-0.46f32, -0.34f32), (-0.27, -0.18), (-0.13, -0.08)] {
                let w = |y: f32| 0.030 * (0.02 - y) / 0.52;
                m.quad(on(-w(low), low, 2), on(w(low), low, 2), on(w(high), high, 2), on(-w(high), high, 2), spot);
            }
            disc(m, (0.20, 0.27), 0.11, 1, spot, -1.0);
        }
        3 => {
            for i in 0..5 {
                let x = -0.36 + i as f32 * 0.18;
                let high = [0.10, 0.32, 0.20, 0.38, 0.04][i];
                band(m, (x - 0.06, x + 0.06), (-0.36, high), 1, if i % 2 == 0 { ink } else { spot });
            }
        }
        4 => signs::icon(m, Icon::Palm, on(0.0, 0.0, 1), size * 0.72, (ink, spot)),
        5 => {
            // Half a face in the dark: only its glasses.
            for side in [-1.0f32, 1.0] {
                disc(m, (side * 0.19, 0.02), 0.15, 1, ink, -1.0);
                disc(m, (side * 0.19, 0.02), 0.11, 2, spot, -1.0);
            }
            band(m, (-0.05, 0.05), (0.03, 0.07), 1, ink);
        }
        _ => {
            for i in 0..3 {
                let y = -0.26 + i as f32 * 0.24;
                m.quad(on(-0.5, y - 0.10, 1), on(0.5, y + 0.06, 1), on(0.5, y + 0.18, 1), on(-0.5, y + 0.02, 1), [ink, spot, ink][i]);
            }
        }
    }
}

/// Paper, ink, and what stands out.
const PRINTS: [(Rgb, Rgb, Rgb); 7] = [
    (0x3E4C70, 0xE8A24A, 0xD9704A), (CREAM, 0xC9573C, 0x4F8A86), (0x3A3560, 0x8C7AB0, 0xF0D9A0), (0xE0C070, 0x4A3A5E, 0xC9573C),
    (0x4F8A86, 0xF1D9B8, 0xE8A24A), (0xD9902E, 0x35304E, 0xF1D9B8), (0xF1D9B8, 0x5C6FB0, 0xD9902E),
];

/// A bin on legs that is full of records, each row led by one that somebody has pulled up.
pub fn bin(m: &mut Shape, at: Vec3, seed: usize) {
    const WOOD: Rgb = 0xA8745A;
    const EDGE: Rgb = 0x8A5B46;
    for x in [-0.86, 0.86] {
        for z in [-0.36, 0.36] {
            m.cube(at + v(x, 0.17, z), v(0.08, 0.34, 0.08), 0x6B4A3A);
        }
    }
    m.cube(at + v(0.0, 0.53, 0.42), v(1.9, 0.44, 0.05), WOOD).cube(at + v(0.0, 0.53, -0.42), v(1.9, 0.44, 0.05), WOOD);
    m.cube(at + v(0.0, 0.33, 0.0), v(1.9, 0.05, 0.84), WOOD);
    m.cube(at + v(0.0, 0.765, 0.42), v(1.96, 0.04, 0.10), EDGE);
    for x in [-0.93, -0.31, 0.31, 0.93] {
        m.cube(at + v(x, 0.53, 0.0), v(0.05, 0.44, 0.80), EDGE);
    }
    for k in 0..3 {
        let x = (k as f32 - 1.0) * 0.62;
        let n = seed * 3 + k * 2;
        for d in 0..6 {
            // They lean back a little, all of them alike, but for the first.
            let mut one = Shape::new();
            if d == 0 {
                sleeve(&mut one, Vec3::Y * 0.25, 0.50, n);
            } else {
                one.cube(Vec3::Y * (0.24 + 0.015 * ((d * 5 + n) % 3) as f32), v(0.50, 0.50, 0.03), PRINTS[(n + d * 3) % PRINTS.len()].0);
            }
            let up = if d == 0 { 0.52 } else { 0.40 };
            m.add(&one, Transform::from_translation(at + v(x, up, 0.31 - d as f32 * 0.105)).with_rotation(Quat::from_rotation_x(-0.16)));
        }
    }
}

/// What the record that is on plays from: a plinth, the record, and an arm with its weight.
pub fn turntable(m: &mut Shape, at: Vec3) {
    slab(m, at, (0.86, 0.62), 0.11, Corner::Round(0.05), 0.02, (0x8C5848, 0xC98B5A));
    let c = at + v(-0.10, 0.11, 0.0);
    m.lathe(c, &[(0.265, 0.0), (0.265, 0.022), (0.255, 0.028), (0.10, 0.028)], 26, |i| if i < 2 { CHROME } else { DARK });
    m.lathe(c, &[(0.10, 0.028), (0.10, 0.031), (0.0, 0.031)], 18, |_| 0xE8A24A);
    m.rod(c + Vec3::Y * 0.03, c + Vec3::Y * 0.052, 0.008, 6, CHROME);
    let foot = at + v(0.31, 0.11, -0.19);
    m.lathe(foot, &[(0.055, 0.0), (0.055, 0.03), (0.022, 0.035), (0.022, 0.075), (0.0, 0.075)], 12, |_| CHROME);
    pipe(m, &[foot + v(0.02, 0.066, -0.08), foot + v(0.0, 0.066, 0.02), foot + v(-0.03, 0.058, 0.22), foot + v(-0.13, 0.042, 0.31)], 0.010, 6, CHROME);
    m.cube(foot + v(-0.145, 0.036, 0.325), v(0.035, 0.022, 0.06), DARK);
}

/// What one plays on such a machine: its name, and the colors of its body and of its lamp.
const GAMES: [(&str, Rgb, Rgb); 4] = [("TEE REX", 0x3E6E8C, 0xF5C070), ("CART WARS", 0x8C4F6E, 0x8FC4E8), ("PUTT PUTT BOOM", 0x5E4688, 0xA8D89A), ("SAND TRAP", 0x3C7A74, 0xF0A890)];

/// A machine for one player. `at` is on the floor under the middle of it, and it reaches 0.5 to the front.
pub fn machine(m: &mut Shape, at: Vec3, which: usize) {
    let (name, body, lamp) = GAMES[which % GAMES.len()];
    let side = fade(body, DARK, 0.35);
    let mut it = Shape::new();
    // From the side: depth and height.
    let ring = [(-0.46, 0.0), (0.36, 0.0), (0.36, 0.92), (0.52, 1.02), (0.52, 1.11), (0.20, 1.17), (0.05, 1.80), (0.27, 1.90), (0.27, 2.14), (-0.46, 2.14)];
    let mut flank = Shape::new();
    plate(&mut flank, &[dots(&ring)], (-0.025, 0.025), (side, body), true);
    for x in [-0.475, 0.475] {
        it.add(&flank, Transform::from_xyz(x, 0.0, 0.0).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)));
    }
    let across = |it: &mut Shape, (z0, y0): (f32, f32), (z1, y1): (f32, f32), color: Rgb| {
        _ = it.quad(v(-0.45, y0, z0), v(0.45, y0, z0), v(0.45, y1, z1), v(-0.45, y1, z1), color);
    };
    across(&mut it, (0.33, 0.08), (0.33, 0.92), body);
    across(&mut it, (0.30, 0.0), (0.30, 0.08), DARK);
    across(&mut it, (0.33, 0.92), (0.49, 1.02), side);
    across(&mut it, (0.49, 1.02), (0.49, 1.09), side);
    across(&mut it, (0.49, 1.09), (0.17, 1.15), 0x35304E);
    across(&mut it, (0.02, 1.80), (0.24, 1.90), DARK);
    across(&mut it, (0.24, 2.12), (-0.46, 2.12), side);
    // Where the coins go.
    it.cube(v(0.0, 0.52, 0.335), v(0.30, 0.34, 0.02), DARK);
    for x in [-0.07, 0.07] {
        it.cube(v(x, 0.60, 0.350), v(0.055, 0.09, 0.014), CHROME);
        it.glowing().cube(v(x, 0.45, 0.350), v(0.05, 0.05, 0.014), 0xF0A040).lit();
    }
    // A stick and three buttons, on a board that slopes to the player.
    let on = |x: f32, t: f32| v(x, 1.15 - t * 0.06, 0.17 + t * 0.32);
    it.lathe(on(-0.22, 0.5), &[(0.05, 0.0), (0.045, 0.012), (0.0, 0.014)], 10, |_| DARK);
    it.rod(on(-0.22, 0.5), on(-0.22, 0.5) + v(0.01, 0.11, 0.01), 0.011, 6, CHROME);
    it.sphere(on(-0.22, 0.5) + v(0.01, 0.125, 0.01), Vec3::splat(0.032), (6, 9), |_, _| 0xC9573C);
    for k in 0..3 {
        it.lathe(on(0.06 + k as f32 * 0.11, 0.52 - k as f32 * 0.10), &[(0.036, 0.0), (0.036, 0.018), (0.026, 0.026), (0.0, 0.026)], 9, |_| [0xE8A24A, CREAM, 0x8FC46A][k]);
    }
    let mut glass = Shape::new();
    glass.quad(v(-0.45, -0.32, 0.0), v(0.45, -0.32, 0.0), v(0.45, 0.32, 0.0), v(-0.45, 0.32, 0.0), 0x201C38);
    glass.glowing();
    game(&mut glass, which % GAMES.len());
    it.add(&glass, Transform::from_xyz(0.0, 1.475, 0.11).with_rotation(Quat::from_rotation_x(-(0.15f32 / 0.63).atan())));
    it.glowing().quad(v(-0.44, 1.915, 0.245), v(0.44, 1.915, 0.245), v(0.44, 2.115, 0.245), v(-0.44, 2.115, 0.245), lamp);
    painted(&mut it, Face::Block, name, v(0.0, 2.015, 0.255), ((name.len() as f32 * 0.068).min(0.78), 0.10), 0x35304E);
    it.lit();
    m.add(&it, Transform::from_translation(at));
}

/// What is on the screen right now, 0.74 wide and 0.54 high, in large dots.
fn game(m: &mut Shape, which: usize) {
    const DOT: f32 = 0.0275;
    let mut dot = |(x, y): (f32, f32), (w, h): (f32, f32), k: i32, color: Rgb| {
        let (a, b, z) = (x * DOT, y * DOT, 0.006 + k as f32 * 0.004);
        m.quad(v(a, b, z), v(a + w * DOT, b, z), v(a + w * DOT, b + h * DOT, z), v(a, b + h * DOT, z), color);
    };
    let back = [0xF5C98A, 0x6FA8D8, 0x4E9A62, 0x2E2A56][which];
    dot((-13.5, -10.0), (27.0, 20.0), 0, back);
    let mut sprite = |rows: &[&str], (x, y): (f32, f32), color: Rgb| {
        for (r, row) in rows.iter().enumerate() {
            let mut c = 0;
            while c < row.len() {
                let from = c;
                while row.as_bytes().get(c) == Some(&b'#') {
                    c += 1;
                }
                if c > from {
                    dot((x + from as f32, y - r as f32), ((c - from) as f32, 1.0), 2, color);
                }
                c += 1;
            }
        }
    };
    const REX: [&str; 11] = ["......#####", "......#.###", "......#####", "......###..", "#....####..", "##..######.", "##########.", ".########..", "..######...", "...#..#....", "...##.##..."];
    const CACTUS: [&str; 6] = ["..#..", "#.#..", "#.#.#", "###.#", "..###", "..#.."];
    const CART: [&str; 7] = [".#######.", ".#.....#.", ".#.....#.", "#########", "#########", "#########", ".##...##."];
    const MOLE: [&str; 5] = [".###.", "#.#.#", "#####", "#.#.#", "#...#"];
    match which {
        0 => {
            sprite(&REX, (-10.0, 4.0), 0x3E6E5A);
            sprite(&CACTUS, (5.0, -1.0), 0x8C5848);
            dot((-13.5, -10.0), (27.0, 3.0), 1, 0xD98A4A);
        }
        1 => {
            dot((-13.5, -10.0), (27.0, 11.0), 1, 0x5C9A5A);
            // A road that gets narrow in steps.
            for r in 0..11 {
                let w = 21.0 - r as f32 * 1.7;
                dot((-w / 2.0, r as f32 - 10.0), (w, 1.0), 2, if r % 4 < 2 { 0x57506E } else { 0x625B7A });
            }
            let mut sprite = |rows: &[&str], (x, y): (f32, f32), color: Rgb| {
                for (r, row) in rows.iter().enumerate() {
                    for (c, _) in row.bytes().enumerate().filter(|(_, b)| *b == b'#') {
                        dot((x + c as f32, y - r as f32), (1.0, 1.0), 3, color);
                    }
                }
            };
            sprite(&CART, (-4.5, -2.0), 0xF5C94A);
            sprite(&["####", "#..#", "####"], (1.5, 0.0), 0xE07A6A);
        }
        2 => {
            for r in 0..5 {
                dot((-13.5, -10.0 + r as f32 * 4.0), (27.0, 2.0), 1, 0x57A46B);
            }
            for k in 0..5 {
                dot((-8.0 + k as f32 * 3.0, -6.0 + k as f32 * 2.2), (1.0, 1.0), 2, 0xCFE8C0);
            }
            dot((6.5, 4.5), (3.0, 2.0), 2, 0x2A4A3A);
            dot((8.0, 5.0), (0.6, 4.0), 3, CREAM);
            dot((8.6, 7.0), (3.0, 2.0), 3, 0xE07A4A);
            dot((-10.5, -8.0), (2.0, 2.0), 3, 0xFFFFFF);
        }
        _ => {
            for r in 0..2 {
                for c in 0..4 {
                    sprite(&MOLE, (-11.5 + c as f32 * 6.2 + r as f32, 8.0 - r as f32 * 6.5), [0xF0A890, 0xF5C94A][r]);
                }
            }
            sprite(&["..#..", "#####", "#####"], (-1.0, -7.0), 0x8FE0D0);
            dot((1.0, -5.0), (1.0, 2.0), 2, CREAM);
        }
    }
}

/// A phone with its back to a wall, 0.24 wide and 0.46 high at size 1, with what it has on its screen. `at` is the middle of its back.
pub fn phone(m: &mut Shape, at: Vec3, size: f32, which: usize) {
    let mut it = Shape::new();
    let case = [0x35304E, 0xF1E3D0, 0x5C6FB0, 0xC9806A][which * 7 / 3 % 4];
    plate(&mut it, &[Corner::Round(0.042).outline((0.245, 0.46))], (0.0, 0.035), (case, fade(case, DARK, 0.3)), false);
    let screens: [(Rgb, Rgb, Rgb); 5] = [(0x3E8FA8, CREAM, 0xF5C94A), (0xF0B46A, 0x5A3A58, 0xC9573C), (0x7A6CC0, 0xF0D9F4, 0x8FE0D0), (0x5CA07A, CREAM, 0xF5C94A), (0x2F3560, 0x8FB8F0, 0xF0A890)];
    let (back, ink, spot) = screens[which % screens.len()];
    it.glowing();
    signs::sheet(&mut it, Vec3::Z * 0.038, (0.217, 0.432), Corner::Round(0.030), back);
    let mut dot = |x: f32, y: f32, w: f32, h: f32, color: Rgb| _ = it.quad(v(x - w / 2.0, y - h / 2.0, 0.042), v(x + w / 2.0, y - h / 2.0, 0.042), v(x + w / 2.0, y + h / 2.0, 0.042), v(x - w / 2.0, y + h / 2.0, 0.042), color);
    match which % 5 {
        // Little pictures in rows, or the time, or a call one shouldn't take, or a map, or a song.
        0 | 2 => {
            for r in 0..4 {
                for c in 0..3 {
                    dot(-0.064 + c as f32 * 0.064, 0.115 - r as f32 * 0.075, 0.042, 0.042, if (r * 3 + c + which) % 4 == 0 { spot } else { ink });
                }
            }
        }
        1 => {
            dot(-0.035, 0.09, 0.045, 0.075, ink);
            dot(0.035, 0.09, 0.045, 0.075, ink);
            dot(0.0, -0.02, 0.14, 0.014, ink);
            dot(0.0, -0.05, 0.09, 0.014, ink);
        }
        3 => {
            dot(0.0, 0.03, 0.217, 0.022, ink);
            dot(-0.03, 0.0, 0.022, 0.30, ink);
            dot(0.05, -0.06, 0.034, 0.034, spot);
            dot(0.0, -0.17, 0.17, 0.05, ink);
        }
        _ => {
            dot(0.0, 0.07, 0.15, 0.15, spot);
            dot(0.0, -0.05, 0.13, 0.014, ink);
            dot(0.0, -0.13, 0.05, 0.05, ink);
        }
    }
    it.lit();
    it.cube(v(0.0, 0.198, 0.0415), v(0.050, 0.012, 0.006), DARK);
    m.add(&it, Transform::from_translation(at).with_scale(Vec3::splat(size)));
}

/// A bottle for the fridge, 0.44 high: a paper label around it, and a cap.
pub fn soda(m: &mut Shape, at: Vec3, color: Rgb, label: Rgb) {
    m.lathe(at, &[(0.066, 0.0), (0.080, 0.012), (0.080, 0.09), (0.083, 0.092), (0.083, 0.20), (0.080, 0.202), (0.078, 0.25), (0.050, 0.32), (0.030, 0.36), (0.030, 0.405)], 10, |i| if (2..5).contains(&i) { label } else { color });
    m.lathe(at, &[(0.036, 0.400), (0.036, 0.435), (0.0, 0.44)], 9, |_| CREAM);
}

/// A bag of something salty: pressed flat at both ends, and full of air in between.
pub fn crisps(m: &mut Shape, at: Vec3, color: Rgb) {
    let rows: Vec<Vec<Vec3>> = [(0.0, 0.135, 0.006), (0.030, 0.130, 0.010), (0.10, 0.122, 0.058), (0.20, 0.120, 0.066), (0.29, 0.126, 0.040), (0.335, 0.130, 0.010), (0.365, 0.135, 0.006)]
        .map(|(y, w, d): (f32, f32, f32)| (0..=12).map(|i| (i % 12) as f32 / 12.0 * TAU).map(|a| at + v(a.cos().signum() * a.cos().abs().powf(0.7) * w, y, -a.sin() * d)).collect())
        .into();
    m.skin(&rows, |i, _| Some(if i == 0 || i == 5 { fade(color, DARK, 0.25) } else { color }));
    // A sun on it, or a potato.
    let p = |a: f32| at + v(a.cos() * 0.060, 0.175 + a.sin() * 0.060, 0.071);
    for i in 0..12 {
        m.tri(at + v(0.0, 0.175, 0.076), p(i as f32 / 12.0 * TAU), p((i + 1) as f32 / 12.0 * TAU), CREAM);
    }
}

/// A sausage with round ends, lying along x.
pub fn sausage(m: &mut Shape, at: Vec3, long: f32, r: f32, color: Rgb) {
    let h = long / 2.0;
    let rows: Vec<Vec<Vec3>> = [(-h, 0.0), (-h + r * 0.3, 0.7), (-h + r, 1.0), (h - r, 1.0), (h - r * 0.3, 0.7), (h, 0.0)]
        .map(|(x, k): (f32, f32)| (0..=9).map(|i| (i % 9) as f32 / 9.0 * TAU).map(|a| at + v(x, a.cos() * r * k, a.sin() * r * k)).collect())
        .into();
    m.skin(&rows, |_, _| Some(color));
}

/// One that is ready to go, in its bun and on its paper, with mustard that knows what it is doing.
pub fn hot_dog(m: &mut Shape, at: Vec3) {
    slab(m, at, (0.40, 0.21), 0.022, Corner::Round(0.03), 0.008, (0xD8604A, CREAM));
    for side in [-1.0f32, 1.0] {
        sausage(m, at + v(0.0, 0.062, side * 0.043), 0.30, 0.044, 0xE0A050);
    }
    sausage(m, at + v(0.0, 0.098, 0.0), 0.35, 0.032, 0xB05A38);
    let wave: Vec<Vec3> = (0..=12).map(|i| at + v(-0.13 + i as f32 * 0.0217, 0.131, if i % 2 == 0 { 0.011 } else { -0.011 })).collect();
    pipe(m, &wave, 0.008, 4, 0xF5C94A);
}

/// A sauce with a nose.
pub fn squeeze(m: &mut Shape, at: Vec3, color: Rgb) {
    m.lathe(at, &[(0.056, 0.0), (0.062, 0.015), (0.062, 0.17), (0.050, 0.195)], 11, |_| color);
    m.lathe(at, &[(0.052, 0.195), (0.052, 0.215), (0.028, 0.232), (0.010, 0.300), (0.0, 0.302)], 11, |_| fade(color, CREAM, 0.35));
}

/// Paper with stripes, full to over the edge. `size` is its height.
pub fn popcorn(m: &mut Shape, at: Vec3, size: f32) {
    let rows: Vec<Vec<Vec3>> = [(0.30, 0.0), (0.42, 1.0)].map(|(r, y)| (0..=16).map(|i| (i % 16) as f32 / 16.0 * TAU).map(|a| at + v(a.cos() * r, y, -a.sin() * r) * size).collect()).into();
    m.skin(&rows, |_, i| Some(if i % 4 < 2 { 0xC9573C } else { CREAM }));
    corn(m, at + Vec3::Y * size, 0.36 * size, 14);
}

/// A heap of it, so wide around its middle.
pub fn corn(m: &mut Shape, at: Vec3, r: f32, count: i32) {
    for k in 0..count {
        let out = ((k as f32 + 0.5) / count as f32).sqrt();
        let a = k as f32 * 2.4;
        let grain = r * 0.26 * (0.85 + 0.3 * rand(k, 91));
        m.blob(at + v(a.cos() * out * r, (1.0 - out * out) * r * 0.55, a.sin() * out * r), Vec3::splat(grain), 0.35, k, [0xF9E8B4, 0xF3D68A, 0xFFF3D0][k as usize % 3]);
    }
}

/// Folded as only shops can: with a round front edge, and the collar on top.
pub fn shirt(m: &mut Shape, at: Vec3, color: Rgb, top: bool) {
    slab(m, at, (0.60, 0.62), 0.105, Corner::Round(0.05), 0.030, (color, color));
    // The seam of its fold.
    m.cube(at + v(0.0, 0.040, 0.311), v(0.56, 0.010, 0.006), fade(color, DARK, 0.30));
    if !top {
        return;
    }
    let dark = fade(color, DARK, 0.22);
    let p = |x: f32, y: f32, z: f32| at + v(x, 0.105 + y, z);
    // Around the neck, open to the front.
    for side in [-1.0f32, 1.0] {
        let q = [p(side * 0.02, 0.012, -0.02), p(side * 0.13, 0.014, 0.05), p(side * 0.145, 0.030, -0.15), p(side * 0.09, 0.040, -0.19)];
        if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], fade(color, CREAM, 0.35)) } else { m.quad(q[3], q[2], q[1], q[0], fade(color, CREAM, 0.35)) };
    }
    m.quad(p(-0.09, 0.040, -0.19), p(0.09, 0.040, -0.19), p(0.10, 0.004, -0.25), p(-0.10, 0.004, -0.25), dark).quad(p(-0.09, 0.040, -0.19), p(-0.02, 0.012, -0.02), p(0.02, 0.012, -0.02), p(0.09, 0.040, -0.19), dark);
    for k in 0..3 {
        m.lathe(p(0.0, 0.0, 0.05 + k as f32 * 0.085), &[(0.012, 0.0), (0.011, 0.007), (0.0, 0.007)], 7, |_| CREAM);
    }
}

/// A tie that hangs from its rail with its knot already made. `at` is the middle of its knot.
pub fn tie(m: &mut Shape, at: Vec3, color: Rgb, stripe: Rgb) {
    let mut it = Shape::new();
    let dark = fade(color, DARK, 0.25);
    // Behind it the thin end, and over the rail the loop.
    plate(&mut it, &[dots(&[(-0.040, -1.12), (0.0, -1.18), (0.045, -1.12), (0.03, 0.0), (-0.03, 0.0)])], (-0.035, -0.015), (dark, dark), false);
    for side in [-1.0f32, 1.0] {
        pipe(&mut it, &[v(side * 0.05, 0.05, -0.01), v(side * 0.075, 0.13, -0.02), v(side * 0.035, 0.225, -0.03), v(0.0, 0.24, -0.03)], 0.018, 5, dark);
    }
    let half = |y: f32| if y < -1.20 { 0.165 * (y + 1.40) / 0.20 } else { mix(0.165, 0.055, (y + 1.20) / 1.14) };
    // It is a little round, so that light runs along it: a ridge in the middle, with stripes that go around.
    let cuts: Vec<(f32, bool)> = [(-1.40, false), (-1.20, false), (-1.06, true), (-0.94, false), (-0.68, true), (-0.57, false), (-0.34, true), (-0.25, false), (-0.06, false)].into();
    for w in cuts.windows(2) {
        let ((a, on), (b, _)) = (w[0], w[1]);
        let color = if on { stripe } else { color };
        let up = |y: f32| if y > -1.2 && y < -0.1 { 0.07 } else { 0.0 };
        let p = |x: f32, y: f32| v(x * half(y), y + x * up(y), 0.026 * (1.0 - x * x));
        m_quad(&mut it, [p(-1.0, a), p(0.0, a), p(0.0, b), p(-1.0, b)], color);
        m_quad(&mut it, [p(0.0, a), p(1.0, a), p(1.0, b), p(0.0, b)], color);
    }
    plate(&mut it, &[dots(&[(-0.050, -0.065), (0.050, -0.065), (0.078, 0.055), (-0.078, 0.055)])], (-0.01, 0.045), (fade(color, CREAM, 0.10), dark), false);
    m.add(&it, Transform::from_translation(at));
}

fn m_quad(m: &mut Shape, q: [Vec3; 4], color: Rgb) {
    m.quad(q[0], q[1], q[2], q[3], color);
}

/// A pie in its tin, with a piece gone if somebody was quicker.
pub fn pie(m: &mut Shape, at: Vec3, r: f32, filling: Rgb, cut: bool) {
    m.lathe(at, &[(r * 0.78, 0.0), (r, r * 0.28), (r * 1.04, r * 0.30), (r * 0.9, r * 0.30)], 20, |_| 0xC9C4D0);
    let (n, gone) = (20, if cut { 3 } else { 0 });
    let p = |i: i32, r: f32, y: f32| at + v((i as f32 / n as f32 * TAU + 0.9).cos() * r, y, -(i as f32 / n as f32 * TAU + 0.9).sin() * r);
    for i in 0..n - gone {
        // The rim is pressed down with a thumb.
        let up = if i % 2 == 0 { 0.40 } else { 0.34 } * r;
        let next = if i % 2 == 0 { 0.34 } else { 0.40 } * r;
        m.quad(p(i, r * 0.99, r * 0.29), p(i + 1, r * 0.99, r * 0.29), p(i + 1, r * 0.92, next), p(i, r * 0.92, up), 0xD9A05A);
        m.quad(p(i, r * 0.92, up), p(i + 1, r * 0.92, next), p(i + 1, r * 0.78, r * 0.33), p(i, r * 0.78, r * 0.33), 0xE8B56C);
        m.tri(p(i, r * 0.78, r * 0.33), p(i + 1, r * 0.78, r * 0.33), at + Vec3::Y * r * 0.40, filling);
    }
    if cut {
        for (i, flip) in [(0, true), (n - gone, false)] {
            let q = [at + Vec3::Y * r * 0.05, p(i, r * 0.92, r * 0.05), p(i, r * 0.92, r * 0.36), at + Vec3::Y * r * 0.40];
            if flip { m.quad(q[3], q[2], q[1], q[0], fade(filling, DARK, 0.2)) } else { m.quad(q[0], q[1], q[2], q[3], fade(filling, DARK, 0.2)) };
        }
    }
}

/// With a handle, for coffee.
pub fn mug(m: &mut Shape, at: Vec3, color: Rgb, full: bool) {
    m.lathe(at, &[(0.046, 0.0), (0.055, 0.012), (0.055, 0.105), (0.047, 0.108), (0.046, 0.088), (0.0, 0.088)], 11, |i| if full && i == 4 { 0x5A3A30 } else { color });
    pipe(m, &[at + v(0.052, 0.086, 0.0), at + v(0.090, 0.080, 0.0), at + v(0.090, 0.036, 0.0), at + v(0.052, 0.028, 0.0)], 0.009, 5, color);
}

/// Two pots on two warm plates, under a machine that never sleeps.
pub fn coffee(m: &mut Shape, at: Vec3) {
    m.cube(at + v(0.0, 0.035, 0.02), v(0.72, 0.07, 0.46), CHROME);
    m.cube(at + v(0.0, 0.30, -0.14), v(0.68, 0.52, 0.12), 0x8A8099);
    slab(m, at + v(0.0, 0.50, 0.0), (0.74, 0.46), 0.17, Corner::Round(0.05), 0.02, (CHROME, CHROME));
    under(m, at + v(0.0, 0.50, 0.0), (0.74, 0.46), Corner::Round(0.05), 0x57536E);
    m.glowing().cube(at + v(0.26, 0.60, 0.232), v(0.05, 0.03, 0.01), 0xF0703A).lit();
    for (x, high) in [(-0.17, 0.10), (0.17, 0.17)] {
        let c = at + v(x, 0.07, 0.05);
        m.lathe(c, &[(0.10, 0.0), (0.125, 0.04), (0.125, high)], 14, |_| 0x4A2C28);
        m.lathe(c, &[(0.125, high), (0.105, 0.20), (0.062, 0.245)], 14, |_| 0xD9E4E0);
        m.lathe(c, &[(0.066, 0.245), (0.066, 0.275), (0.0, 0.28)], 12, |_| if x > 0.0 { 0xE0733C } else { DARK });
        pipe(m, &[c + v(0.0, 0.235, 0.06), c + v(0.0, 0.225, 0.155), c + v(0.0, 0.08, 0.175), c + v(0.0, 0.06, 0.12)], 0.013, 5, if x > 0.0 { 0xE0733C } else { DARK });
    }
}

/// Ice in a cup under a dome, with a straw.
pub fn slush(m: &mut Shape, at: Vec3, color: Rgb) {
    m.lathe(at, &[(0.052, 0.0), (0.072, 0.17)], 12, |_| CREAM);
    m.lathe(at, &[(0.072, 0.17), (0.078, 0.175), (0.078, 0.185), (0.070, 0.19), (0.062, 0.225), (0.035, 0.255), (0.0, 0.262)], 12, |i| if i < 3 { CREAM } else { color });
    m.rod(at + v(0.012, 0.22, 0.0), at + v(0.045, 0.36, 0.0), 0.008, 5, 0xE0733C);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "prints what each of them costs"]
    fn what_the_wares_cost() {
        let all: [(&str, fn(&mut Shape)); 12] = [
            ("trainers", |m| pair(m, Vec3::ZERO, "trainers:sky/cream")), ("runners", |m| pair(m, Vec3::ZERO, "runners:frost/orange")), ("golf shoes", |m| pair(m, Vec3::ZERO, "golf:cream/brown")),
            ("wires", |m| rim(m, Vec3::ZERO, 0.42, trim::poke, 0.0)), ("five spokes", |m| rim(m, Vec3::ZERO, 0.42, trim::five_spoke, 0.0)), ("nets", |m| rim(m, Vec3::ZERO, 0.42, trim::nets, 0.0)),
            ("machine", |m| machine(m, Vec3::ZERO, 2)), ("bin", |m| bin(m, Vec3::ZERO, 0)), ("phone", |m| phone(m, Vec3::ZERO, 1.0, 0)), ("soda", |m| soda(m, Vec3::ZERO, CREAM, CREAM)),
            ("crisps", |m| crisps(m, Vec3::ZERO, CREAM)), ("popcorn", |m| popcorn(m, Vec3::ZERO, 0.3)),
        ];
        for (name, draw) in all {
            let mut m = Shape::new();
            draw(&mut m);
            println!("{name}: {} triangles", m.triangles());
        }
    }
}
