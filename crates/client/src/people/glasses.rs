//! The glasses from the shop, and the two pairs that never keep still.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::parts::{Kit, dim, loft, mix, v};
use crate::art::{Rgb, Shape};

/// Between the middle of the face and the middle of an eye, and how high that is.
const EYE: (f32, f32) = (0.052, 0.224);
/// In front of the brows and most of the nose.
const FRONT: f32 = -0.166;

type Outline = Vec<Vec2>;

/// Something on a part of the face or the body that moves by itself.
pub struct Living {
    pub count: usize,
    pub draw: fn(usize, &mut Shape, Rgb, Rgb),
    /// Where the piece is on the head, by seconds, beats, and how exciting it all is (0..1).
    pub place: fn(usize, f32, f32, f32) -> Transform,
}

fn round(r: f32, sides: usize) -> Outline {
    (0..sides).map(|i| Vec2::from_angle(i as f32 / sides as f32 * TAU) * r).collect()
}

fn heart(size: f32) -> Outline {
    (0..22).map(|i| {
        let a = i as f32 / 22.0 * TAU;
        let (s, c) = a.sin_cos();
        // The usual curve, from the notch at the top round to the left. Turned the other way.
        let x = -16.0 * s.powi(3);
        let y = 13.0 * c - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos();
        Vec2::new(x, y + 2.0) * size / 16.0
    }).collect()
}

fn star(r: f32) -> Outline {
    (0..10).map(|i| {
        let far = if i % 2 == 0 { r } else { r * 0.50 };
        Vec2::from_angle(FRAC_PI_2 + i as f32 * PI / 5.0) * far
    }).collect()
}

/// A flat plate with this outline, `thick` deep, facing forward. The outline runs
/// counterclockwise as seen from behind the glasses.
fn plate(m: &mut Shape, outline: &[Vec2], place: Transform, thick: f32, color: Rgb) {
    let p = |q: Vec2, z: f32| place.transform_point(q.extend(z));
    let n = outline.len();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let (front, back) = (-thick / 2.0, thick / 2.0);
        m.tri(p(Vec2::ZERO, front), p(b, front), p(a, front), color);
        m.tri(p(Vec2::ZERO, back), p(a, back), p(b, back), color);
        m.quad(p(a, front), p(b, front), p(b, back), p(a, back), color);
    }
}

/// On this side of the nose, turned a little to the side like a face is.
/// How far down glasses move, and what is left of their size, so that they reach no higher
/// than the peak of a cap. `top` is how high they would like to be.
fn under_a_hat(kit: &Kit, top: f32) -> (f32, f32) {
    let over = if kit.tucked { (top - 0.268).max(0.0) } else { 0.0 };
    let down = over.min(0.018);
    (down, 1.0 - (over - down) / (top - EYE.1))
}

fn before(side: f32, out: f32, turn: f32) -> Transform {
    Transform::from_xyz(side * out, EYE.1, FRONT).with_rotation(Quat::from_rotation_y(-side * turn))
}

/// A frame of one shape and a lens of the same shape in it, for both eyes.
fn pair(kit: &mut Kit, outline: &[Vec2], (out, turn): (f32, f32), lens: f32, colors: [(Rgb, Rgb); 2]) {
    let (down, size) = under_a_hat(kit, EYE.1 + outline.iter().fold(0.0, |top: f32, p| top.max(p.y)));
    for (side, (frame, glass)) in [-1.0, 1.0].into_iter().zip(colors) {
        // The left one is the right one in a mirror.
        let mut outline: Outline = outline.iter().map(|p| Vec2::new(p.x * side, p.y) * size).collect();
        if side < 0.0 {
            outline.reverse();
        }
        let m = kit.head();
        let mut place = before(side, out, turn);
        place.translation.y -= down;
        plate(m, &outline, place, 0.016, frame);
        let mut ahead = place.with_scale(Vec3::new(lens, lens, 1.0));
        ahead.translation += ahead.rotation * Vec3::Z * -0.009;
        m.glowing();
        plate(m, &outline, ahead, 0.006, glass);
        // A glint in the corner.
        let shine = [Vec2::new(-0.004, -0.006), Vec2::new(0.004, -0.006), Vec2::new(0.008, 0.006), Vec2::new(0.0, 0.006)];
        let mut glint = ahead.with_scale(Vec3::ONE);
        glint.translation += glint.rotation * Vec3::new(-0.014, 0.012, -0.004);
        plate(m, &shine, glint, 0.002, mix(glass, 0xFFF6E4, 0.8));
        m.lit();
    }
}

pub fn hearts(kit: &mut Kit, frame: Rgb, lens: Rgb) {
    pair(kit, &heart(0.056), (0.060, 0.22), 0.76, [(frame, lens); 2]);
    kit.temples(frame);
}

pub fn stars(kit: &mut Kit, frame: Rgb, lens: Rgb) {
    pair(kit, &star(0.070), (0.062, 0.22), 0.70, [(frame, lens); 2]);
    kit.temples(frame);
}

/// Bigger than the face behind them.
pub fn huge(kit: &mut Kit, frame: Rgb, lens: Rgb) {
    pair(kit, &round(0.088, 22), (0.090, 0.16), 0.82, [(frame, lens); 2]);
    kit.temples(frame);
}

/// One red and one blue, and paper in between.
pub fn three_d(kit: &mut Kit, paper: Rgb, _: Rgb) {
    let box_ = [Vec2::new(-0.050, -0.034), Vec2::new(0.052, -0.034), Vec2::new(0.052, 0.036), Vec2::new(-0.050, 0.036)];
    pair(kit, &box_, (0.054, 0.10), 0.74, [(paper, 0xD8432F), (paper, 0x2FA9C9)]);
    kit.temples(paper);
}

/// Blinds. Nobody sees in, and hardly anybody sees out.
pub fn shutters(kit: &mut Kit, frame: Rgb, _: Rgb) {
    let m = kit.head();
    for side in [-1.0, 1.0] {
        let at = before(side, 0.060, 0.18);
        let put = |m: &mut Shape, x: f32, y: f32, w: f32, h: f32| {
            let mut bar = Shape::new();
            bar.cube(Vec3::ZERO, v(w, h, 0.014), frame);
            m.add(&bar, at * Transform::from_xyz(x, y, 0.0));
        };
        for i in 0..5 {
            put(m, 0.0, (i as f32 - 2.0) * 0.019, 0.106, 0.0105);
        }
        put(m, -0.051, 0.0, 0.010, 0.090);
        put(m, 0.051, 0.0, 0.010, 0.090);
    }
    kit.temples(frame);
}

/// One lens from ear to ear, lighter towards the bottom.
pub fn shield(kit: &mut Kit, frame: Rgb, lens: Rgb) {
    // Around the front of the head only.
    let row = |y: f32, out: f32, low: f32| -> Vec<Vec3> {
        (0..=14).map(|i| {
            let a = (i as f32 / 14.0 * 2.0 - 1.0) * 1.42;
            let nose = low * (-(a / 0.24).powi(2)).exp();
            v(-a.sin() * (0.146 + out), y + nose + a.abs() * 0.006, -a.cos() * (0.166 + out) + 0.006)
        }).collect()
    };
    let m = kit.head();
    m.glowing();
    let rows = [row(0.176, 0.0, 0.034), row(0.202, 0.009, 0.014), row(0.232, 0.012, 0.0), row(0.262, 0.005, 0.0)];
    m.skin(&rows, |i, j| Some(if j == 4 || j == 5 && i > 0 { mix(lens, 0xFFF6E4, 0.55) } else { mix(lens, 0xF5B82E, [0.55, 0.28, 0.0][i.min(2)]) }));
    m.lit();
    let rows = [row(0.250, 0.010, 0.0), row(0.255, 0.018, 0.0), row(0.269, 0.014, 0.0), row(0.271, 0.0, 0.0)];
    m.skin(&rows, |_, _| Some(frame));
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.139, 0.240, -0.035), v(0.014, 0.036, 0.13), frame);
    }
}

/// Eight pixels wide and very sure of itself.
pub fn pixels(kit: &mut Kit, frame: Rgb, shine: Rgb) {
    const ROWS: [&str; 5] = [
        "################",
        ".#wW###..#wW###.",
        ".##wW##..##wW##.",
        "..####....####..",
        "...##......##...",
    ];
    let m = kit.head();
    const DOT: f32 = 0.0178;
    for (y, row) in ROWS.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let at = v((7.5 - x as f32) * DOT, 0.262 - y as f32 * DOT, FRONT - 0.004);
            match c {
                '#' => _ = m.cube(at, v(DOT + 0.0004, DOT + 0.0004, 0.022), frame),
                // The shine is a little ahead, or it would share its front with the dots beside it.
                'w' | 'W' => _ = m.cube(at - Vec3::Z * if c == 'w' { 0.0015 } else { 0.003 }, v(DOT, DOT, 0.022), if c == 'w' { shine } else { mix(shine, frame, 0.35) }),
                _ => {}
            }
        }
    }
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.136, 0.258, -0.075), v(0.014, 0.018, 0.19), frame);
    }
}

/// For one eye only, on a chain that somebody inherited.
pub fn monocle(kit: &mut Kit, gold: Rgb, _: Rgb) {
    let m = kit.head();
    let eye = v(EYE.0 + 0.002, EYE.1 + 0.002, -0.154);
    m.glowing();
    plate(m, &round(0.036, 18), Transform::from_translation(eye), 0.004, 0xBFE0DC);
    plate(m, &[Vec2::new(-0.022, 0.002), Vec2::new(-0.012, 0.0), Vec2::new(-0.002, 0.024), Vec2::new(-0.012, 0.024)], Transform::from_translation(eye - Vec3::Z * 0.004), 0.002, 0xFFF6E4);
    m.lit();
    m.ring(eye, 0.040, 0.0075, gold);
    // The chain swings back to the ear.
    let mut last = eye + v(0.040, -0.006, 0.0);
    for i in 1..=9 {
        let t = i as f32 / 9.0;
        let at = v(0.094 + 0.050 * (t * PI * 0.5).sin(), 0.216 - (t * PI).sin() * 0.085 - t * 0.03, -0.152 + t * t * 0.155);
        m.rod(last, at, 0.0042, 5, if i % 2 == 0 { gold } else { dim(gold, 0.75) });
        last = at;
    }
    // One brow is always up.
    kit.head().cube(v(EYE.0, 0.284, -0.140), v(0.056, 0.013, 0.014), 0x3A2A33);
}

/// Nobody will ever know who it is.
pub fn disguise(kit: &mut Kit, frame: Rgb, hair: Rgb) {
    let skin = mix(kit.skin, 0xE88F6A, 0.30);
    for side in [-1.0, 1.0] {
        let m = kit.head();
        m.ring(v(side * 0.056, EYE.1, FRONT + 0.004), 0.043, 0.0085, frame);
        // Brows like two caterpillars.
        for i in 0..4 {
            let t = i as f32 / 3.0;
            m.sphere(v(side * (0.022 + t * 0.072), 0.268 + (t * PI).sin() * 0.012, FRONT + 0.004), v(0.017, 0.013, 0.013), (4, 6), |_, _| hair);
        }
        // And a moustache to go with them.
        for i in 0..4 {
            let t = i as f32 / 3.0;
            m.sphere(v(side * (0.012 + t * 0.062), 0.146 - t * t * 0.022, -0.160 + t * 0.018), v(0.021, 0.018 - t * 0.007, 0.018), (4, 6), |_, _| hair);
        }
        m.sphere(v(side * 0.019, 0.176, -0.182), v(0.017, 0.015, 0.018), (4, 7), |_, _| skin);
    }
    let m = kit.head();
    loft(m, &[(0.160, 0.018, 0.022, -0.184), (0.180, 0.027, 0.034, -0.190), (0.205, 0.017, 0.022, -0.176), (0.238, 0.011, 0.012, -0.160)], 9, |_, _| skin);
    kit.temples(frame);
}

/// A little low, so that every hat fits over them.
const HYPNO_EYE: f32 = 0.213;

pub fn hypno_frame(kit: &mut Kit, frame: Rgb, _: Rgb) {
    for side in [-1.0, 1.0] {
        let m = kit.head();
        m.ring(v(side * 0.068, HYPNO_EYE, FRONT - 0.004), 0.060, 0.010, frame);
    }
    kit.temples(frame);
}

/// A spiral on each side, and they turn against each other.
pub static HYPNO: Living = Living {
    count: 2,
    draw: |_, m, dark, light| {
        // With fewer rings for all these turns the faces would be folded over each other.
        const SIDES: usize = 24;
        const RINGS: usize = 18;
        m.glowing();
        for r in 0..RINGS {
            for i in 0..SIDES {
                let p = |r: usize, i: usize| {
                    let far = r as f32 / RINGS as f32;
                    // Every ring is turned a bit further than the last.
                    let a = i as f32 / SIDES as f32 * TAU + far * 5.6;
                    v(a.cos() * far * 0.056, a.sin() * far * 0.056, -(1.0 - far) * 0.006)
                };
                let color = if (i / (SIDES / 4)) % 2 == 0 { light } else { dark };
                if r > 0 {
                    m.tri(p(r, i), p(r, i + 1), p(r + 1, i), color);
                }
                m.tri(p(r, i + 1), p(r + 1, i + 1), p(r + 1, i), color);
            }
        }
        m.lit();
    },
    place: |i, t, beat, thrill| {
        let side = if i == 0 { -1.0 } else { 1.0 };
        // Half a turn every beat, and it bulges when things get close.
        let pulse = 1.0 + 0.05 * (beat * PI).cos().abs() + thrill * 0.22 * (t * 21.0).sin().abs();
        Transform::from_xyz(side * 0.068, HYPNO_EYE, FRONT - 0.008 - thrill * 0.010)
            .with_rotation(Quat::from_rotation_z(side * (beat * 0.42 + thrill * 0.8 * (t * 5.0).sin()) * PI))
            .with_scale(Vec3::new(pulse, pulse, 1.0 + thrill * 2.0))
    },
};

const BARS: usize = 8;

pub fn loud_frame(kit: &mut Kit, frame: Rgb, _: Rgb) {
    let m = kit.head();
    m.block((0.164, 0.271), (0.138, -0.190, -0.118), (0.138, -0.190, -0.118), frame);
    m.cube(v(0.0, 0.2175, -0.1905), v(0.256, 0.092, 0.004), 0x1D1830);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.137, 0.246, -0.055), v(0.014, 0.034, 0.15), frame);
    }
}

/// The bars of a stereo. They know the beat, and shoot up when something nearly happens.
pub static LOUD: Living = Living {
    count: BARS,
    draw: |i, m, _, low| {
        // Unit height, from the bottom up. Green to amber, as loud things are.
        m.glowing();
        for k in 0..5 {
            let color = mix(low, 0xF5B82E, k as f32 / 4.0);
            m.cube(v(0.0, (k as f32 + 0.5) / 5.0, 0.0), v(0.021, 0.168, 0.006), if i % 2 == 0 { color } else { mix(color, 0xFFF6E4, 0.12) });
        }
        m.lit();
    },
    place: |i, t, beat, thrill| {
        let x = i as f32 - (BARS as f32 - 1.0) / 2.0;
        let hit = (-beat.rem_euclid(1.0) * 3.4).exp();
        let own = ((i * 37 % 11) as f32) * 0.57;
        // The low notes are in the middle.
        let bass = 1.0 - x.abs() / 4.5;
        let hum = ((beat * PI + own).sin() * 0.5 + 0.5) * ((t * 7.0 + own * 2.0).sin() * 0.25 + 0.75);
        let high = (0.16 + hit * bass * 0.62 + hum * 0.34).min(1.0);
        let wild = 0.72 + 0.28 * (t * 31.0 + own * 5.0).sin();
        let high = high + (wild - high) * thrill;
        Transform::from_xyz(x * 0.0305, 0.176, -0.1945).with_scale(Vec3::new(1.0, high * 0.083, 1.0))
    },
};
