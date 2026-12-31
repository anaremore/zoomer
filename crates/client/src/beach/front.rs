//! What tells one block of the town from the next: shops that are no hotel's, terraces, and what is on the roofs.
//! And what fills the gaps on the promenade.

use super::*;
use crate::{scene::DARK, signs::Front};

const GREEN: Rgb = 0x4C9C62;
const CORAL: Rgb = 0xF5A184;

const SHOPS: [(Icon, Face, &str, &str, Rgb); 8] = [
    (Icon::Soda, Face::Script, "Sandy's Diner", "OPEN TIL LOW TIDE", 0xF58B3C),
    (Icon::Ticket, Face::Block, "ARCADE", "ONE MORE GO", 0x7A5FC0),
    (Icon::Wave, Face::Fat, "SURF N TURF", "BOARDS & SOD", 0x1F9FA8),
    (Icon::Cone, Face::Script, "Double Scoop", "CONES OF SHAME", 0xE0733C),
    (Icon::Ball, Face::Slab, "MINI GOLF", "MAXIMUM EFFORT", 0x2E8B6F),
    (Icon::Mirror, Face::Deco, "SHADES", "FOR THE GLARE AT PAR", 0x3F6FB5),
    (Icon::Polish, Face::Script, "Nailed It", "HANDS & PUTTERS", 0xA8579A),
    (Icon::Fish, Face::Fat, "FISH & CHIPS", "MOSTLY CHIPS", 0x3E86B8),
];

/// One shop over the whole width, with its name along the front.
pub fn shops(m: &mut Shape, wide: f32, seed: i32) {
    let count = if wide > 22.0 { 2 } else { 1 };
    for i in 0..count {
        // Tubes would be lost in this light.
        let (what, face, name, under, color) = SHOPS[(seed + i * 3).rem_euclid(8) as usize];
        let w = (wide - 0.8) / count as f32;
        let x = (i as f32 - (count - 1) as f32 / 2.0) * w;
        // A flat roof over the sidewalk, and the sign standing on its edge, where one can read it.
        m.cube(v(x, 2.98, 0.1), v(w - 0.3, 0.2, 1.9), WHITE);
        m.cube(v(x, 2.98, 1.06), v(w - 0.26, 0.26, 0.06), color);
        let front = Front { way: 1 + (seed + i) as usize % 2, face, name, under, icon: what, color };
        signs::fascia(m, v(x, 3.9, 1.0), ((w - 0.8).min(12.5), 1.55), &front, WHITE);
        for k in 0..((w / 1.6) as i32) {
            let x = x - w / 2.0 + 0.9 + k as f32 * 1.6;
            m.glowing().sphere(v(x, 2.84, 0.6), Vec3::splat(0.1), (4, 6), |_, _| LEMON).lit();
        }
    }
}

/// Round awnings of one color, hedges in pots, and tables under parasols.
pub fn terrace(m: &mut Shape, wide: f32, bays: i32, color: Rgb, seed: i32) {
    let bay = wide / bays as f32;
    for i in 0..bays {
        let x = -wide / 2.0 + (i as f32 + 0.5) * bay;
        let (r, sides) = ((bay - 0.7) / 2.0, 6);
        for k in 0..sides {
            let p = |k: i32, t: f32| {
                let a = k as f32 / sides as f32 * PI;
                let (sin, cos) = (t * PI / 2.0).sin_cos();
                v(x - a.cos() * r * cos, 2.55 + sin * 1.25, -0.72 + a.sin() * 1.55 * cos)
            };
            let c = if k % 2 == 0 { color } else { signs::fade(color, WHITE, 0.35) };
            for (low, high) in [(0.0, 0.4), (0.4, 0.75), (0.75, 1.0)] {
                let q = [p(k, low), p(k + 1, low), p(k + 1, high), p(k, high)];
                m.quad(q[0], q[1], q[2], q[3], c).quad(q[3], q[2], q[1], q[0], c);
            }
            let (a, b, down) = (p(k, 0.0), p(k + 1, 0.0), Vec3::Y * 0.28);
            m.quad(a - down, b - down, b, a, WHITE).quad(a, b, b - down, a - down, WHITE);
        }
        // Between them, and not where the door is.
        let edge = x + bay / 2.0;
        if i < bays - 1 {
            m.cube(v(edge, 0.32, 0.5), v(0.8, 0.64, 0.8), WHITE);
            m.blob(v(edge, 1.05, 0.5), v(0.52, 0.62, 0.52), 0.12, seed + i, GREEN);
        }
        if i != bays / 2 && i % 2 == (seed & 1) {
            let mut set = Shape::new();
            props::parasol(&mut set, color);
            set.column(Vec3::ZERO, 0.8, (0.06, 0.06), 6, WHITE).column(Vec3::Y * 0.8, 0.06, (0.55, 0.55), 10, WHITE);
            for side in [-1.0, 1.0] {
                set.cube(v(side * 0.95, 0.42, 0.0), v(0.42, 0.08, 0.42), color).cube(v(side * 1.14, 0.7, 0.0), v(0.07, 0.62, 0.42), color);
                for z in [-0.16, 0.16] {
                    set.rod(v(side * 0.95, 0.0, z), v(side * 0.95, 0.4, z), 0.03, 4, WHITE);
                }
            }
            m.add(&set, Transform::from_xyz(x, 0.0, 2.35));
        }
    }
}

/// The sun, painted over the whole side of a house: whoever comes along the road looks at that one for longest.
/// The wall is at x, looks at -x, and is that long and high.
pub fn mural(m: &mut Shape, x: f32, (z, long): (f32, f32), (low, high): (f32, f32), seed: i32) {
    let colors = [[0x2FA6B5, 0xFFD24A, 0xF58B3C, 0xFFF9EA], [0xF58B3C, 0xFFF1C9, 0xFFD24A, 0x2A7F96], [0x5A63B0, 0xFFC45A, 0xF08A5D, 0xBFEBDD]][seed as usize % 3];
    let mut it = Shape::new();
    let (w, h) = (long / 2.0, (high - low) / 2.0);
    let flat = |x: f32, y: f32, layer: f32| v(x.clamp(-w, w), y.clamp(-h, h), layer);
    it.quad(flat(-w, -h, 0.0), flat(w, -h, 0.0), flat(w, h, 0.0), flat(-w, h, 0.0), colors[0]);
    let c = -h * 0.35;
    // Rays up to the edge of the wall.
    for i in 0..9 {
        let end = |a: f32| {
            let d = Vec2::from_angle(a);
            let t = (w / d.x.abs().max(1e-3)).min((h - c) / d.y.max(1e-3));
            v(d.x * t, c + d.y * t, 0.03)
        };
        let (a, b) = ((i as f32 + 0.2) / 9.0 * PI, (i as f32 + 0.8) / 9.0 * PI);
        it.tri(v(0.0, c, 0.03), end(a), end(b), signs::fade(colors[0], colors[3], 0.38));
    }
    let r = h.min(w) * 0.62;
    signs::disk(&mut it, v(0.0, c, 0.06), r, colors[1]);
    signs::disk(&mut it, v(0.0, c, 0.09), r * 0.78, colors[2]);
    // Waves over its lower half.
    for (row, color) in [(0, colors[3]), (1, signs::fade(colors[0], INK_BLUE, 0.35))] {
        let z = 0.12 + row as f32 * 0.03;
        let top = |x: f32| c - h * (0.05 + row as f32 * 0.22) + (x * 1.5 + row as f32 * 1.4).sin() * h * 0.06;
        for i in 0..14 {
            let (a, b) = (-w + i as f32 / 14.0 * long, -w + (i + 1) as f32 / 14.0 * long);
            it.quad(v(a, -h, z), v(b, -h, z), v(b, top(b), z), v(a, top(a), z), color);
        }
    }
    m.add(&it, Transform::from_xyz(x - 0.02, (low + high) / 2.0, z).with_rotation(Quat::from_rotation_y(-PI / 2.0)));
}

/// What a house is known by from the other end of the beach. It stands on the roof at the origin.
pub fn landmark(m: &mut Shape, which: usize) {
    for (x, z) in [(-1.3, -0.9), (1.3, -0.9), (-1.3, 0.9), (1.3, 0.9)] {
        m.rod(v(x, -0.4, z), v(x * 0.7, 1.0, z * 0.7), 0.09, 5, DARK);
    }
    m.cube(v(0.0, 1.0, 0.0), v(2.6, 0.22, 1.9), WHITE);
    match which {
        0 => {
            // A flamingo who plays off scratch.
            let line = [(0.9, 5.0), (1.7, 6.0), (1.5, 7.1), (0.9, 7.6), (1.3, 8.2), (1.9, 8.1)];
            m.blob(v(-0.1, 4.6, 0.0), v(1.6, 1.0, 0.85), 0.04, 3, CORAL);
            m.blob(v(-1.4, 4.9, 0.0), v(0.9, 0.5, 0.5), 0.1, 4, 0xF08468);
            for w in line.windows(2) {
                m.rod(v(w[0].0, w[0].1, 0.0), v(w[1].0, w[1].1, 0.0), 0.24, 8, CORAL);
            }
            for p in &line[1..5] {
                m.sphere(v(p.0, p.1, 0.0), Vec3::splat(0.25), (5, 8), |_, _| CORAL);
            }
            m.sphere(v(1.8, 8.15, 0.0), v(0.5, 0.42, 0.38), (6, 9), |_, _| CORAL);
            m.rod(v(2.15, 8.1, 0.0), v(2.6, 7.75, 0.0), 0.16, 6, WHITE).rod(v(2.6, 7.75, 0.0), v(2.65, 7.45, 0.0), 0.13, 6, DARK);
            m.rod(v(0.1, 1.1, 0.0), v(0.1, 4.0, 0.0), 0.1, 6, 0xF08468);
            m.rod(v(-0.3, 3.9, 0.1), v(-1.0, 2.9, 0.1), 0.1, 6, 0xF08468).rod(v(-1.0, 2.9, 0.1), v(0.0, 2.6, 0.1), 0.09, 6, 0xF08468);
            m.rod(v(0.9, 4.6, 0.9), v(2.0, 1.35, 1.0), 0.07, 5, 0xD6DCE0).cube(v(2.2, 1.28, 1.0), v(0.7, 0.34, 0.24), DARK);
            m.column(v(1.65, 8.45, 0.0), 0.3, (0.44, 0.4), 9, WHITE).cube(v(2.1, 8.47, 0.0), v(0.6, 0.07, 0.6), GREEN);
        }
        1 => {
            m.lathe(v(0.0, 1.1, 0.0), &[(0.4, 0.0), (0.42, 1.6), (0.9, 2.2), (1.2, 2.5)], 12, |_| TANGERINE);
            m.sphere(v(0.0, 5.3, 0.0), Vec3::splat(2.2), (10, 16), |_, _| WHITE);
            for row in 1..6 {
                let (y, around) = ((row as f32 / 6.0 * PI).cos(), 12);
                let flat = (1.0 - y * y).sqrt();
                for k in 0..around {
                    let a = (k as f32 + (row % 2) as f32 * 0.5) / around as f32 * TAU;
                    let way = v(a.cos() * flat, y, a.sin() * flat);
                    let c = v(0.0, 5.3, 0.0) + way * 2.165;
                    m.rod(c, c + way * 0.05, 0.2, 7, 0xCBD6E4);
                }
            }
        }
        2 => {
            // Something cold.
            m.rod(v(0.0, 1.1, 0.0), v(0.0, 3.9, 0.0), 0.16, 8, 0xBFE3E6).column(v(0.0, 1.1, 0.0), 0.16, (1.2, 1.1), 14, 0xBFE3E6);
            m.column(v(0.0, 3.8, 0.0), 2.7, (0.2, 2.5), 16, 0xBFE3E6).column(v(0.0, 6.42, 0.0), 0.12, (2.3, 2.3), 16, TANGERINE);
            m.sphere(v(-0.8, 6.8, 0.3), Vec3::splat(0.62), (6, 9), |_, _| WHITE);
            m.rod(v(0.3, 5.6, 0.0), v(1.7, 9.0, 0.0), 0.12, 6, LEMON);
            let mut shade = Shape::new();
            props::parasol(&mut shade, AQUA);
            m.add(&shade, Transform::from_xyz(-1.3, 6.3, -0.4).with_rotation(Quat::from_rotation_z(0.35)).with_scale(Vec3::splat(0.95)));
        }
        3 => {
            // The sun has forgotten its lotion, but not its shades.
            let c = v(0.0, 5.1, 0.0);
            m.rod(v(0.0, 1.1, 0.0), v(0.0, 3.2, 0.0), 0.18, 7, DARK);
            for i in 0..12 {
                let turn = Quat::from_rotation_z(i as f32 / 12.0 * TAU);
                let long = if i % 2 == 0 { 3.3 } else { 2.9 };
                for side in [-1.0f32, 1.0] {
                    let q = [turn * v(-0.5, 2.1, side * 0.13), turn * v(0.5, 2.1, side * 0.13), turn * v(0.0, long, 0.0)];
                    if side < 0.0 { m.tri(c + q[0], c + q[2], c + q[1], TANGERINE) } else { m.tri(c + q[0], c + q[1], c + q[2], TANGERINE) };
                }
            }
            m.rod(c - Vec3::Z * 0.3, c + Vec3::Z * 0.3, 2.15, 22, LEMON);
            for side in [-1.0, 1.0] {
                m.rod(c + v(side * 0.8, 0.45, 0.3), c + v(side * 0.8, 0.45, 0.46), 0.66, 12, INK_BLUE);
                m.rod(c + v(side * 1.45, 0.6, 0.38), c + v(side * 2.05, 0.7, 0.34), 0.08, 5, INK_BLUE);
                m.sphere(c + v(side * 1.35, -0.45, 0.3), v(0.36, 0.26, 0.06), (4, 8), |_, _| CORAL);
            }
            m.rod(c + v(-0.3, 0.6, 0.4), c + v(0.3, 0.6, 0.4), 0.1, 5, INK_BLUE);
            for i in 0..5 {
                let p = |i: i32| c + v((i as f32 - 2.5) * 0.36, -0.85 - 0.35 * (1.0 - ((i as f32 - 2.5) / 2.5).powi(2)), 0.36);
                m.rod(p(i), p(i + 1), 0.09, 5, INK_BLUE);
            }
        }
        4 => {
            // Boards that nobody could carry.
            for (i, (x, turn, a, b)) in [(-1.4f32, 0.22f32, AQUA, WHITE), (0.0, 0.0, LEMON, TANGERINE), (1.4, -0.22, LILAC, WHITE)].into_iter().enumerate() {
                let mut one = Shape::new();
                crate::cargo::surfboard(&mut one, Vec3::ZERO, v(0.85, 0.12, 3.3), a, b);
                let stand = Quat::from_rotation_z(turn) * Quat::from_rotation_x(PI / 2.0 - 0.05);
                m.add(&one, Transform::from_xyz(x, 4.5, i as f32 * 0.35 - 0.35).with_rotation(stand));
            }
        }
        _ => {
            m.column(v(0.0, 1.1, 0.0), 0.7, (2.3, 1.7), 14, GREEN).column(v(0.0, 1.8, 0.0), 0.05, (0.6, 0.6), 12, DARK);
            m.rod(v(0.0, 1.7, 0.0), v(0.0, 8.6, 0.0), 0.11, 7, WHITE);
            let p = |k: i32, up: f32| v(0.1 + k as f32 * 0.8, 8.3 + (k as f32 * 1.2).sin() * 0.22 - up, 0.0);
            for k in 0..4 {
                let c = if k % 2 == 0 { TANGERINE } else { WHITE };
                m.quad(p(k, 2.0), p(k + 1, 2.0), p(k + 1, 0.0), p(k, 0.0), c).quad(p(k, 0.0), p(k + 1, 0.0), p(k + 1, 2.0), p(k, 2.0), c);
            }
        }
    }
}

// --------------------------------------------------------------- Promenade

/// Something small for a gap between two stalls. The front is +z.
pub fn gap(m: &mut Shape, which: usize, seed: i32) {
    let color = any(&BRIGHT, rand(seed, 140));
    match which % 5 {
        0 => {
            // Three flags like feathers.
            for i in 0..3 {
                let x = (i - 1) as f32 * 1.9;
                let c = BRIGHT[(seed + i).rem_euclid(6) as usize];
                m.column(v(x, 0.0, 0.0), 0.18, (0.36, 0.3), 8, DARK).rod(v(x, 0.1, 0.0), v(x, 4.7, 0.0), 0.045, 5, WHITE);
                let edge = |k: i32| 0.95 - 0.55 * (k as f32 / 4.0).powi(3);
                for k in 0..4 {
                    let (y0, y1) = (1.2 + k as f32 * 0.86, 1.2 + (k + 1) as f32 * 0.86);
                    let q = [v(x + 0.05, y0, 0.0), v(x + edge(k), y0, 0.0), v(x + edge(k + 1), y1, 0.0), v(x + 0.05, y1, 0.0)];
                    let c = if k == 1 { WHITE } else { c };
                    m.quad(q[0], q[1], q[2], q[3], c).quad(q[3], q[2], q[1], q[0], c);
                }
            }
        }
        1 => {
            // A face for holes: everybody has the same picture of themselves here.
            m.cube(v(0.0, 1.45, 0.0), v(3.2, 2.7, 0.14), WHITE);
            m.cube(v(0.0, 1.45, 0.05), v(3.0, 2.5, 0.12), SKY_BLUE);
            m.cube(v(0.0, 0.5, 0.075), v(3.02, 0.6, 0.12), 0xF2D9A0);
            for (x, c) in [(-0.75, TANGERINE), (0.75, AQUA)] {
                m.cube(v(x, 0.95, 0.10), v(0.8, 1.0, 0.12), c);
                m.cube(v(x, 0.38, 0.10), v(0.6, 0.28, 0.10), 0xE3B58A);
                signs::disk(m, v(x, 1.85, 0.13), 0.42, 0xB8794E);
                signs::disk(m, v(x, 1.8, 0.15), 0.27, DARK);
            }
            signs::write(m, Face::Fat, "WISH YOU WERE PAR", v(0.0, 2.48, 0.125), 0.34, 2.7, WHITE);
        }
        2 => {
            // Bicycles, most of them there since last summer.
            for i in 0..4 {
                let x = (i as f32 - 1.5) * 1.0;
                let c = BRIGHT[(seed + i * 2).rem_euclid(6) as usize];
                for z in [-0.55, 0.55] {
                    m.rod(v(x - 0.025, 0.36, z), v(x + 0.025, 0.36, z), 0.35, 12, DARK);
                    m.rod(v(x - 0.035, 0.36, z), v(x + 0.035, 0.36, z), 0.26, 12, 0xD6DCE0);
                }
                m.rod(v(x, 0.36, -0.55), v(x, 0.8, -0.25), 0.04, 5, c).rod(v(x, 0.8, -0.25), v(x, 0.78, 0.35), 0.04, 5, c);
                m.rod(v(x, 0.4, 0.0), v(x, 0.78, 0.35), 0.04, 5, c).rod(v(x, 0.4, 0.0), v(x, 0.95, -0.28), 0.04, 5, c);
                m.rod(v(x, 0.36, 0.55), v(x, 1.05, 0.32), 0.04, 5, c).rod(v(x - 0.28, 1.05, 0.3), v(x + 0.28, 1.05, 0.3), 0.035, 5, DARK);
                m.cube(v(x, 0.98, -0.3), v(0.16, 0.08, 0.3), DARK);
            }
            m.rod(v(-2.1, 0.55, 0.95), v(2.1, 0.55, 0.95), 0.05, 5, WHITE);
            for x in [-2.1, 2.1] {
                m.rod(v(x, 0.0, 0.95), v(x, 0.55, 0.95), 0.05, 5, WHITE);
            }
        }
        3 => {
            // A shower, and a ring for whoever has gone too far.
            m.cube(v(-0.9, 0.06, 0.0), v(1.5, 0.12, 1.5), WHITE);
            m.rod(v(-0.9, 0.0, -0.4), v(-0.9, 2.9, -0.4), 0.09, 7, color).rod(v(-0.9, 2.8, -0.4), v(-0.9, 2.8, 0.2), 0.07, 6, color);
            m.column(v(-0.9, 2.62, 0.2), 0.16, (0.24, 0.1), 9, WHITE);
            m.cube(v(1.2, 1.35, 0.0), v(1.3, 1.5, 0.12), WHITE);
            m.rod(v(1.2, -0.0, -0.1), v(1.2, 0.9, -0.1), 0.08, 5, DARK);
            for i in 0..12 {
                let p = |i: i32| {
                    let a = i as f32 / 12.0 * TAU;
                    v(1.2 + a.cos() * 0.45, 1.35 + a.sin() * 0.45, 0.16)
                };
                m.rod(p(i), p(i + 1), 0.12, 6, if i % 3 == 0 { WHITE } else { TANGERINE });
            }
        }
        _ => {
            // Flowers in a long box, and a telescope.
            m.cube(v(-0.5, 0.35, 0.0), v(2.6, 0.7, 0.9), WHITE).cube(v(-0.5, 0.66, 0.0), v(2.7, 0.1, 1.0), color);
            for i in 0..9 {
                let p = v(-1.55 + i as f32 * 0.26, 0.86 + rand(seed + i, 141) * 0.16, (rand(seed + i, 142) - 0.5) * 0.5);
                m.blob(p, Vec3::splat(0.24), 0.2, i, if i % 2 == 0 { GREEN } else { any(&[LEMON, TANGERINE, LILAC, WHITE], rand(seed + i, 143)) });
            }
            m.column(v(1.7, 0.0, 0.0), 1.25, (0.2, 0.1), 8, SKY_BLUE).rod(v(1.7, 1.25, 0.35), v(1.7, 1.6, -0.55), 0.17, 8, SKY_BLUE);
            m.rod(v(1.7, 1.6, -0.55), v(1.7, 1.63, -0.62), 0.21, 8, DARK);
        }
    }
}
