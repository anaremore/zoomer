//! What Gus Woolly, who is a puppet, is made of: a head and hands of felt, a beard and a neck full of curls, and his clothes.
//! Each of them is a part like any other in `parts`, and fits everybody.
//!
//! Felt is soft, so whatever is skin or cloth here has round light. Curls and wool have edges.

use std::f32::consts::{PI, TAU};

use super::{
    fine,
    parts::{Kit, WHITE, dim, girth, mix, v},
    rig::{ARMS, Frame, Joint, LEGS},
};
use crate::art::{Rgb, Shape, scatter};
use bevy::prelude::*;

/// Slim, with rather long arms.
pub const BUILD: Frame = Frame {
    thigh: 0.365,
    shin: 0.315,
    torso: 0.50,
    shoulders: 0.215,
    chest: (0.180, 0.135),
    waist: (0.165, 0.130),
    arm: 0.27,
    forearm: 0.245,
    arm_radius: 0.045,
    leg_radius: 0.076,
    head: 1.24,
};

const DARK: Rgb = 0x241D3A;
const MOUTH: Rgb = 0x5A2C38;

// ----------------------------------------------------------------- Shapes

/// Height, half width, half depth, how far back its middle is, and how much lower it is for every meter further back.
type Ring = (f32, f32, f32, f32, f32);

fn on(&(y, rx, rz, z, tilt): &Ring, a: f32, out: f32) -> Vec3 {
    let back = -a.sin() * (rz + out);
    v(a.cos() * (rx + out), y - back * tilt, z + back)
}

/// Rings from the bottom up as one smooth skin, closed at both ends. `ribs` is how far every other side stands out.
fn soft(m: &mut Shape, rings: &[Ring], sides: usize, ribs: f32, color: impl Fn(usize, usize) -> Rgb) {
    let row = |ring: &Ring| -> Vec<Vec3> {
        (0..=sides).map(|i| on(ring, (i % sides) as f32 / sides as f32 * TAU, if i % 2 == 0 { ribs } else { 0.0 })).collect()
    };
    let rows: Vec<_> = rings.iter().map(row).collect();
    m.skin(&rows, |r, i| Some(color(r, i)));
    let (low, high) = (&rows[0], &rows[rows.len() - 1]);
    for i in 1..sides - 1 {
        m.tri(low[0], low[i + 1], low[i], color(0, i));
        m.tri(high[0], high[i], high[i + 1], color(rows.len() - 2, i));
    }
}

/// Something round and bent along a line, with a radius at each point and both ends closed.
fn roll(m: &mut Shape, line: &[(Vec3, f32)], sides: usize, color: Rgb) {
    let way = |i: usize| (line[(i + 1).min(line.len() - 1)].0 - line[i.max(1) - 1].0).normalize_or(Vec3::Y);
    // Turned on from point to point, so that it isn't wrung out.
    let mut turn = Quat::from_rotation_arc(Vec3::Y, way(0));
    let rows: Vec<Vec<Vec3>> = line.iter().enumerate().map(|(i, &(at, r))| {
        turn = Quat::from_rotation_arc(turn * Vec3::Y, way(i)) * turn;
        (0..=sides).map(|k| {
            let a = (k % sides) as f32 / sides as f32 * TAU;
            at + turn * v(a.cos() * r, 0.0, -a.sin() * r)
        }).collect()
    }).collect();
    m.skin(&rows, |_, _| Some(color));
    let (low, high) = (&rows[0], &rows[rows.len() - 1]);
    for i in 1..sides - 1 {
        m.tri(low[0], low[i + 1], low[i], color).tri(high[0], high[i], high[i + 1], color);
    }
}

/// A smooth ball.
fn ball(m: &mut Shape, center: Vec3, radius: Vec3, (rings, sides): (usize, usize), color: impl Fn(usize) -> Rgb) {
    let rows: Vec<Vec<Vec3>> = (0..=rings).map(|r| {
        let a = r as f32 / rings as f32 * PI;
        (0..=sides).map(|s| {
            let b = (s % sides) as f32 / sides as f32 * TAU;
            center + radius * v(a.sin() * b.cos(), -a.cos(), -a.sin() * b.sin())
        }).collect()
    }).collect();
    m.skin(&rows, |r, _| Some(color(r)));
}

/// Between the numbers of a list that goes up.
fn along(list: &[(f32, f32)], x: f32) -> f32 {
    let i = list.iter().position(|p| p.0 >= x).unwrap_or(list.len() - 1).max(1);
    let (a, b) = (list[i - 1], list[i]);
    a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// Hair around the head from one angle to another, 0 in front. For each angle `edge` says where it ends
/// below and above and how thick it is, and its locks have hard edges.
fn locks(m: &mut Shape, (from, to): (f32, f32), columns: usize, seed: i32, edge: impl Fn(f32) -> (f32, f32, f32), color: impl Fn(usize, usize) -> Rgb) {
    // How far up, how far out from the head, and how much thicker than that.
    const ROWS: [(f32, f32, f32); 8] =
        [(0.10, 0.45, 0.0), (0.0, 0.76, 0.0), (0.10, 0.93, 0.6), (0.30, 1.0, 1.0), (0.52, 1.0, 1.0), (0.76, 1.0, 0.85), (0.97, 1.0, 0.45), (1.0, 0.90, 0.0)];
    let point = |row: usize, column: usize| {
        let (up, share, thick) = ROWS[row];
        let a = from + (to - from) * column as f32 / columns as f32;
        let (low, high, out) = edge(a.abs());
        // Knobbly, and every second lock is a little higher.
        let rough = if thick > 0.0 { scatter(seed + row as i32 * 17, column as i32) - 0.5 } else { 0.0 };
        let step = if column % 2 == 0 && row > 0 && row < 6 { 0.007 } else { 0.0 };
        let y = low + (high - low) * up + step + rough * 0.006;
        let r = out * thick + rough * 0.013;
        v(a.sin() * (0.126 * share + r), y, -a.cos() * (0.139 * share + r))
    };
    for row in 0..ROWS.len() - 1 {
        for i in 0..columns {
            // From the left of whoever looks at it.
            let (a, b, c, d) = (point(row, i + 1), point(row, i), point(row + 1, i), point(row + 1, i + 1));
            m.quad(a, b, c, d, color(row, i));
        }
    }
    for i in [0, columns] {
        for row in 1..ROWS.len() - 2 {
            let (a, b, c) = (point(0, i), point(row, i), point(row + 1, i));
            if i == 0 { m.tri(a, b, c, color(row, 0)) } else { m.tri(a, c, b, color(row, i - 1)) };
        }
    }
}

// ------------------------------------------------------------------- Felt

/// The person under the clothes, sewn out of felt. Who doesn't smile has a seam for a mouth.
pub fn bare(kit: &mut Kit, brows: Option<Rgb>, smiles: bool) {
    let cocked = [-1.0, 1.0].map(|side| kit.cocked(side));
    let (skin, f) = (kit.skin, kit.frame);
    let m = kit.head();
    soft(m, &[(-0.06, 0.064, 0.060, 0.012, 0.0), (0.12, 0.066, 0.066, 0.008, 0.0)], 12, 0.0, |_, _| skin);
    skull(m, skin);
    // A nose like a pear.
    let nose = [(0.240, -0.128, 0.011), (0.224, -0.142, 0.016), (0.207, -0.157, 0.023), (0.194, -0.172, 0.029), (0.186, -0.184, 0.030), (0.181, -0.195, 0.024), (0.178, -0.203, 0.011)];
    roll(m, &nose.map(|(y, z, r)| (v(0.0, y, z), r)), 10, mix(skin, 0xE07A55, 0.10));
    if smiles {
        smile(kit);
        // Without a beard there is a chin to see.
        ball(&mut kit.jaw, v(0.0, 0.078, -0.106), v(0.046, 0.030, 0.026), (6, 12), |_| skin);
    } else {
        m.cube(v(0.0, 0.137, -0.130), v(0.070, 0.008, 0.014), MOUTH);
    }
    let m = kit.head();
    for side in [-1.0, 1.0] {
        // Ears stand out from the head, and are hollow in front.
        let mut ear = Shape::new();
        ball(&mut ear, Vec3::ZERO, v(0.016, 0.040, 0.034), (7, 10), |_| skin);
        ball(&mut ear, v(side * 0.009, 0.002, -0.004), v(0.0095, 0.026, 0.021), (5, 8), |_| dim(skin, 0.88));
        m.add(&ear, Transform::from_xyz(side * 0.136, 0.180, 0.018).with_rotation(Quat::from_rotation_y(side * 0.40)));
        eye(m, side, skin);
        if let Some(color) = brows {
            let up = cocked[usize::from(side > 0.0)];
            let p = |x: f32, y: f32| v(side * x, y + up, -0.141 * (1.0 - (x / 0.128).powi(2)).sqrt() - 0.001);
            roll(m, &[(p(0.026, 0.263), 0.0035), (p(0.045, 0.268), 0.0055), (p(0.066, 0.266), 0.0035)], 5, mix(color, skin, 0.30));
        }
    }
    // Limbs end a little early, as those of people do.
    const SHORT: f32 = 0.004;
    for (arm, forearm, ..) in ARMS {
        let r = f.arm_radius;
        let m = kit.limb(arm);
        soft(m, &[(SHORT - f.arm, r * 0.90, r * 0.90, 0.0, 0.0), (0.0, r, r, 0.0, 0.0)], 10, 0.0, |_, _| skin);
        let m = kit.limb(forearm);
        soft(m, &[(SHORT - f.forearm, r * 0.66, r * 0.72, 0.0, 0.0), (-f.forearm * 0.35, r * 0.88, r * 0.90, 0.0, 0.0), (0.0, r * 0.90, r * 0.90, 0.0, 0.0)], 10, 0.0, |_, _| skin);
        ball(m, Vec3::ZERO, Vec3::splat(r * 0.91), (6, 10), |_| skin);
    }
    fine::hands(kit);
    for (thigh, shin, ..) in LEGS {
        let r = f.leg_radius;
        soft(kit.limb(thigh), &[(SHORT - f.thigh, r * 0.82, r * 0.82, 0.0, 0.0), (0.0, r, r, 0.0, 0.0)], 10, 0.0, |_, _| skin);
        let m = kit.limb(shin);
        let calf = [(SHORT - f.shin, 0.54), (-f.shin * 0.75, 0.61), (-f.shin * 0.3, 0.80), (0.0, 0.80)];
        soft(m, &calf.map(|(y, k)| (y, r * k, r * k, 0.0, 0.0)), 11, 0.0, |_, _| skin);
        ball(m, Vec3::ZERO, Vec3::splat(r * 0.82), (6, 10), |_| skin);
    }
}

/// As wide as everybody's where hats sit, and fuller in the jaw.
const SKULL: [(f32, f32, f32, f32); 8] = [
    (0.036, 0.050, 0.055, -0.022),
    (0.046, 0.080, 0.086, -0.018),
    (0.080, 0.108, 0.117, -0.010),
    (0.130, 0.122, 0.131, -0.004),
    (0.200, 0.126, 0.138, 0.0),
    (0.270, 0.127, 0.141, 0.0),
    (0.335, 0.104, 0.117, 0.0),
    (0.372, 0.050, 0.058, 0.0),
];

/// How high the line between the lips is, this far around: up at the corners.
fn lips(a: f32) -> f32 {
    0.1355 + a * a * 0.046
}

/// A point on the head, or that far above it: 0 is in front.
fn skin_at(a: f32, y: f32, out: f32) -> Vec3 {
    let i = SKULL.windows(2).position(|p| y <= p[1].0).unwrap_or(SKULL.len() - 2);
    let (p, q) = (SKULL[i], SKULL[i + 1]);
    let t = ((y - p.0) / (q.0 - p.0)).clamp(0.0, 1.0);
    let (x, z, middle) = (p.1.lerp(q.1, t), p.2.lerp(q.2, t), p.3.lerp(q.3, t));
    v(a.sin() * (x + out), y, middle - a.cos() * (z + out))
}

/// The head without the chin. Below the lips there is a hollow in it, narrower further down, for the jaw to open.
fn skull(m: &mut Shape, skin: Rgb) {
    const SIDES: usize = 40;
    let step = |x: f32| x.clamp(0.0, 1.0);
    let deep = |a: f32, y: f32| step((lips(a) - y) / 0.004) * step((0.60 - 2.2 * (0.130 - y).max(0.0) - a.abs()) / 0.10) * step((y - 0.050) / 0.020);
    let angle = |i: usize| {
        let t = 1.0 - (i % SIDES) as f32 / SIDES as f32 * 2.0;
        t.signum() * t.abs().powf(1.3) * PI
    };
    let heights = [0.036, 0.046, 0.058, 0.080, 0.095, 0.103, 0.110, 0.117, 0.124, 0.1315, 0.1355, 0.146, 0.165, 0.200, 0.270, 0.335, 0.372];
    let rows: Vec<Vec<Vec3>> = heights.iter().map(|&y| (0..=SIDES).map(|i| {
        let a = angle(i);
        // The two rows at the lips follow them.
        let y = if (0.12..0.14).contains(&y) { y + lips(a.clamp(-0.6, 0.6)) - 0.1355 } else { y };
        skin_at(a, y, -0.034 * deep(a, y))
    }).collect()).collect();
    m.skin(&rows, |r, i| {
        let (a, y) = ((angle(i) + angle(i + 1)) / 2.0, (rows[r][i].y + rows[r + 1][i].y) / 2.0);
        Some(if i > 0 && i < SIDES - 1 && deep(a, y) > 0.12 { MOUTH } else { skin })
    });
    let (low, high) = (&rows[0], &rows[rows.len() - 1]);
    for i in 1..SIDES - 1 {
        m.tri(low[0], low[i + 1], low[i], skin);
        m.tri(high[0], high[i], high[i + 1], skin);
    }
}

/// The line between the lips, turned up at the corners, and the jaw below it: the lip, the chin and a tongue.
fn smile(kit: &mut Kit) {
    let skin = kit.skin;
    let lip = |a: f32, y: f32, out: f32| v(a.sin() * (0.121 + out), y, -a.cos() * (0.132 + out));
    let line = |y: f32, out: f32, r: f32| [-0.56, -0.36, -0.13, 0.13, 0.36, 0.56].map(|a: f32| (lip(a, y + a * a * 0.046, out), if a.abs() > 0.5 { r * 0.5 } else { r }));
    // A chin that is drawn finely starts a little further out.
    let out = if kit.fine { 0.0088 } else { 0.0025 };
    roll(kit.head(), &line(0.1370, out, 0.0048), 5, MOUTH);
    let jaw = &mut kit.jaw;
    roll(jaw, &line(0.1255, 0.003, 0.0100), 7, mix(skin, 0xE07A55, 0.20));
    // As the head is there, and at its edges a little inside of it. On top it goes back into the mouth.
    let rows: Vec<Vec<Vec3>> = [(0.052, -0.002), (0.066, 0.0012), (0.080, 0.0012), (0.096, 0.0012), (0.112, 0.0012), (0.128, 0.0), (0.124, -0.030)].iter().map(|&(y, out)| {
        (0..=14).map(|i| {
            let a = 0.62 - i as f32 / 14.0 * 1.24;
            let y = if y > 0.1 { y + (lips(a) - 0.1355) * (y - 0.1) / 0.028 } else { y };
            skin_at(a, y, out - 0.0030 * ((a.abs() - 0.42) / 0.20).clamp(0.0, 1.0))
        }).collect()
    }).collect();
    jaw.skin(&rows, |r, _| Some(if r == 5 { MOUTH } else { skin }));
    ball(jaw, v(0.0, 0.1215, -0.098), v(0.030, 0.0085, 0.026), (6, 12), |_| 0xC05848);
}

/// A big white ball with a lid of felt over it, wide awake.
fn eye(m: &mut Shape, side: f32, skin: Rgb) {
    const BALL: Vec3 = Vec3::new(0.0320, 0.0310, 0.024);
    let at = v(side * 0.0480, 0.2215, -0.119);
    ball(m, at, BALL, (7, 12), |_| WHITE);
    // Rings on the ball, all of them around where it looks: a little to the middle, as puppets do.
    let look = Quat::from_rotation_y(side * 0.10);
    let ring = |r: f32, out: f32, up: Vec2| -> Vec<Vec3> {
        (0..=12).map(|i| {
            let p = Vec2::from_angle((i % 12) as f32 / 12.0 * TAU) * r + up;
            let z = -(1.0 - (p / BALL.xy()).length_squared()).max(0.0).sqrt() * BALL.z - out;
            at + look * p.extend(z)
        }).collect()
    };
    let mut disc = |r: f32, out: f32, up: Vec2, color: Rgb| {
        let rim = ring(r, out, up);
        let middle = ring(0.0, out, up)[0];
        for i in 0..12 {
            m.tri(middle, rim[i + 1], rim[i], color);
        }
    };
    disc(0.0168, 0.0010, Vec2::ZERO, 0x33608F);
    disc(0.0144, 0.0018, Vec2::ZERO, 0x5F9BD1);
    disc(0.0074, 0.0026, Vec2::ZERO, DARK);
    disc(0.0030, 0.0034, Vec2::new(-0.0050, 0.0055), WHITE);
    // The upper lid goes back over the ball from its edge.
    let rows: Vec<Vec<Vec3>> = [(0.80f32, 1.05f32), (0.84, 1.13), (1.05, 1.13), (1.35, 1.10)].iter().map(|&(up, big)| {
        (0..=8).map(|i| {
            let a = PI * (i as f32 / 8.0);
            let (s, c) = up.sin_cos();
            at + BALL * big * v(-a.cos() * c, s, -a.sin() * c)
        }).rev().collect()
    }).collect();
    m.skin(&rows, |_, _| Some(dim(skin, 0.95)));
}

// ------------------------------------------------------------------- Hair

/// Three browns, never the same next to each other.
fn curly(color: Rgb, seed: i32, row: usize, column: usize) -> Rgb {
    match scatter(seed + row as i32 * 13, column as i32) {
        r if r < 0.34 => dim(color, 0.68),
        r if r < 0.72 => dim(color, 0.80),
        _ => dim(color, 0.92),
    }
}

/// A full beard up to the ears, with a gray streak down the middle.
pub fn beard(kit: &mut Kit, color: Rgb, streak: Rgb) {
    // The chin shows below the mouth, on both sides of the streak.
    const TOP: [(f32, f32); 11] = [
        (0.0, 0.127), (0.10, 0.122), (0.24, 0.102), (0.42, 0.095), (0.58, 0.104), (0.72, 0.144),
        (0.90, 0.158), (1.06, 0.180), (1.16, 0.226), (1.30, 0.252), (1.60, 0.250),
    ];
    const LOW: [(f32, f32); 5] = [(0.0, -0.016), (0.4, -0.008), (0.8, 0.018), (1.2, 0.060), (1.6, 0.120)];
    const THICK: [(f32, f32); 5] = [(0.0, 0.007), (0.7, 0.022), (1.1, 0.0175), (1.3, 0.010), (1.6, 0.005)];
    locks(&mut kit.jaw, (-1.44, 1.44), 28, 5, |a| (along(&LOW, a), along(&TOP, a), along(&THICK, a)), |row, i| {
        let middle = (i as f32 - 13.5).abs();
        // Widest halfway down, and brown again little by little to all sides.
        let wide = [0.0, 1.0, 2.4, 3.6, 4.0, 3.4, 2.4, 2.0][row];
        let r = scatter(i as i32 * 7 + 3, row as i32);
        // Brown locks run into it, more of them at its edge.
        let gray = if r < middle / (wide + 1.0) * 0.45 { 0.0 } else { (1.05 - middle / (wide + 1.2) + 0.5 * (r - 0.5)).clamp(0.0, 0.85) };
        mix(curly(color, 40, row, i), dim(streak, 0.66 + 0.16 * scatter(i as i32, row as i32 * 5)), gray)
    });
    smile(kit);
    let m = kit.head();
    // The moustache is two rolls that hang down at the corners of the mouth.
    for side in [-1.0, 1.0] {
        let p = |x: f32, y: f32, z: f32| v(side * x, y, z);
        let line = [(p(-0.004, 0.166, -0.156), 0.0125), (p(0.020, 0.168, -0.157), 0.0165), (p(0.046, 0.165, -0.148), 0.0160), (p(0.069, 0.157, -0.134), 0.0130), (p(0.087, 0.142, -0.118), 0.0095), (p(0.094, 0.126, -0.108), 0.0040)];
        for (i, pair) in line.windows(2).enumerate() {
            tuft(m, pair[0], pair[1], [0.74, 0.86, 0.76, 0.84, 0.72][i], color);
        }
    }
}

/// One lock of the moustache, with six hard edges.
fn tuft(m: &mut Shape, (from, r): (Vec3, f32), (to, end): (Vec3, f32), shade: f32, color: Rgb) {
    const SIDES: usize = 6;
    let ring = |at: Vec3, r: f32| [0, 1, 2, 3, 4, 5].map(|i| {
        let (s, c) = (i as f32 / SIDES as f32 * TAU).sin_cos();
        at + v(0.0, c * r, s * r * 0.95)
    });
    let (a, b) = (ring(from, r), ring(to, end));
    let right = to.x > from.x;
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        let tone = dim(color, shade + if i % 2 == 0 { 0.05 } else { -0.05 });
        if right { m.quad(a[i], a[j], b[j], b[i], tone) } else { m.quad(a[j], a[i], b[i], b[j], tone) };
    }
}

/// Short on top, and a roll of curls in the neck that no hat gets hold of.
pub fn nape(kit: &mut Kit, color: Rgb, _: Rgb) {
    if !kit.tucked {
        super::heads::short_to(kit, 0.45, dim(color, 0.80));
    }
    const LOW: [(f32, f32); 4] = [(1.70, 0.130), (2.0, 0.086), (2.4, 0.070), (PI, 0.066)];
    const THICK: [(f32, f32); 4] = [(1.70, 0.013), (2.0, 0.019), (2.4, 0.021), (PI, 0.021)];
    // Around the back it goes on from one side to the other.
    let top = if kit.low { 0.200 } else { 0.292 };
    let edge = |a: f32| (along(&LOW, a), top, along(&THICK, a));
    let from = kit.head().count();
    locks(kit.head(), (1.74, TAU - 1.74), 22, 9, |a| edge(if a > PI { TAU - a } else { a }), |row, i| curly(color, 70, row, i));
    super::heads::grow(kit, from);
    if !kit.low {
        // Without a cap that presses them down they stand out, or nobody would know them from short hair.
        let row = |n: usize, y: f32, r: f32, from: f32| (0..n).map(move |i| (from + (TAU - 2.0 * from) * i as f32 / (n - 1) as f32, y + if i % 2 == 0 { 0.006 } else { -0.006 }, r));
        super::heads::balls(kit, row(9, 0.176, 0.028, 1.74).chain(row(9, 0.128, 0.0295, 1.86)).chain(row(7, 0.080, 0.028, 2.06)), 0.006, color);
    }
}

// ------------------------------------------------------------------ Extras

/// Knitted, with a thick cuff, low in the neck and high over the brow.
pub fn beanie(kit: &mut Kit, color: Rgb, _: Rgb) {
    let m = kit.head();
    let crown = [
        (0.268, 0.137, 0.152, 0.010, 0.46),
        (0.308, 0.131, 0.146, 0.013, 0.38),
        (0.352, 0.114, 0.127, 0.016, 0.26),
        (0.389, 0.087, 0.096, 0.020, 0.15),
        (0.413, 0.052, 0.057, 0.024, 0.06),
        (0.423, 0.018, 0.020, 0.026, 0.0),
    ];
    let rib = |i: usize, low: f32| dim(color, if i % 2 == 0 { 1.0 } else { low });
    soft(m, &crown, 32, 0.003, |_, i| rib(i, 0.90));
    let cuff = [
        (0.218, 0.134, 0.148, 0.006, 0.46),
        (0.215, 0.144, 0.158, 0.006, 0.46),
        (0.227, 0.150, 0.165, 0.006, 0.46),
        (0.258, 0.151, 0.166, 0.006, 0.46),
        (0.273, 0.146, 0.160, 0.006, 0.46),
        (0.277, 0.134, 0.148, 0.006, 0.46),
    ];
    soft(m, &cuff, 44, 0.0035, |_, i| rib(i, 0.88));
}

/// Thick frames of clear plastic, with nothing in them that one could see.
pub fn clear(kit: &mut Kit, color: Rgb, _: Rgb) {
    let color = mix(color, 0xFFFFFF, 0.45);
    const HALF: Vec2 = Vec2::new(0.047, 0.034);
    const THICK: f32 = 0.0062;
    let m = kit.head();
    for side in [-1.0, 1.0] {
        // A box with round corners, lower and narrower to the nose.
        let place = Transform::from_xyz(side * 0.0545, 0.2205, -0.157).with_rotation(Quat::from_rotation_y(-side * 0.16));
        let edge = |i: usize, less: f32, z: f32| {
            let a = (i as f32 + 0.5) / 16.0 * TAU;
            let p = Vec2::new(a.cos(), a.sin());
            let p = Vec2::new(p.x.signum() * p.x.abs().powf(0.55), p.y.signum() * p.y.abs().powf(0.55)) * (HALF - less);
            place.transform_point(v(p.x * (1.0 + p.y * 2.0), p.y, z))
        };
        let (front, back) = (-0.006, 0.006);
        for i in 0..16 {
            let j = i + 1;
            m.quad(edge(j, 0.0, front), edge(i, 0.0, front), edge(i, THICK, front), edge(j, THICK, front), color);
            m.quad(edge(i, 0.0, back), edge(j, 0.0, back), edge(j, THICK, back), edge(i, THICK, back), dim(color, 0.85));
            m.quad(edge(i, 0.0, front), edge(j, 0.0, front), edge(j, 0.0, back), edge(i, 0.0, back), dim(color, 0.96));
            m.quad(edge(j, THICK, front), edge(i, THICK, front), edge(i, THICK, back), edge(j, THICK, back), dim(color, 0.80));
        }
        // To the top of the ear.
        roll(m, &[(v(side * 0.104, 0.240, -0.147), 0.0060), (v(side * 0.126, 0.232, -0.085), 0.0050), (v(side * 0.136, 0.216, 0.010), 0.0045)], 6, dim(color, 0.96));
    }
    m.cube(v(0.0, 0.234, -0.162), v(0.024, 0.0085, 0.011), color);
}

// ------------------------------------------------------------------ Clothes

/// A soft tee that hangs over the belt, with a pocket.
pub fn tee(kit: &mut Kit, color: Rgb, _: Rgb) {
    let f = kit.frame;
    let (w, dark) = (f.waist, dim(color, 0.80));
    let at = |t: f32, out: f32| {
        let (x, z) = girth(&f, t);
        (f.torso * t, x + out, z + out, 0.0, 0.0)
    };
    // From the neck the cloth falls in one line that touches the round top of the arm, so that nothing stands up there.
    let round = f.arm_radius + 0.005;
    let (neck, joint) = (Vec2::new(0.098, 0.040), Vec2::new(f.shoulders, -0.05));
    let way = joint - neck;
    let line = Vec2::from_angle((round / way.length()).asin()).rotate(way.normalize());
    let touches = (way.length_squared() - round * round).sqrt();
    let slope = |k: f32, deep: f32| {
        let p = neck + line * touches * k;
        (f.torso + p.y - 0.001, p.x, f.chest.1 * deep, 0.0, 0.0)
    };
    // It hangs down straight, over belts and their buckles too.
    let rings = [
        (-0.086, w.0 + 0.024, w.1 + 0.028, 0.0, 0.0),
        (-0.086, w.0 + 0.034, w.1 + 0.040, 0.0, 0.0),
        (-0.072, w.0 + 0.035, w.1 + 0.041, 0.0, 0.0),
        (-0.010, w.0 + 0.032, w.1 + 0.038, 0.0, 0.0),
        (0.045, w.0 + 0.028, w.1 + 0.034, 0.0, 0.0),
        at(0.30, 0.019),
        at(0.55, 0.012),
        at(0.75, 0.012),
        (f.torso - 0.080, f.shoulders - 0.012, f.chest.1 * 0.96, 0.0, 0.0),
        (f.torso - 0.035, f.shoulders + 0.004, f.chest.1 * 0.88, 0.0, 0.0),
        slope(0.88, 0.80),
        slope(0.66, 0.76),
        slope(0.36, 0.73),
        slope(0.0, 0.71),
    ];
    let m = kit.limb(Joint::Torso);
    soft(m, &rings, 20, 0.0, |row, _| if row < 2 { dark } else { color });
    soft(m, &[(f.torso + 0.026, 0.108, 0.101, 0.0, 0.0), (f.torso + 0.042, 0.102, 0.097, 0.0, 0.0), (f.torso + 0.050, 0.087, 0.083, 0.0, 0.0)], 20, 0.0, |_, _| dark);
    pocket(m, &f, color);
    let (len, r) = (f.arm, f.arm_radius);
    for (arm, ..) in ARMS {
        let m = kit.limb(arm);
        let mut rings = vec![(-len * 0.74, r + 0.014), (-len * 0.74, r + 0.026), (-len * 0.66, r + 0.027), (-len * 0.30, r + 0.021), (-len * 0.12, r + 0.010)];
        rings.extend([(0.0, 1.0), (0.38, 0.925), (0.71, 0.704), (0.92, 0.392), (0.99, 0.14)].map(|(up, wide)| (round * up, round * wide)));
        let rings: Vec<Ring> = rings.into_iter().map(|(y, r)| (y, r, r, 0.0, 0.0)).collect();
        soft(m, &rings, 12, 0.0, |row, _| if row < 2 { dark } else { color });
    }
}

/// Sewn onto the chest, over the heart. It is as round as the chest is.
fn pocket(m: &mut Shape, f: &Frame, color: Rgb) {
    let on = |x: f32, y: f32, out: f32| {
        let (rx, rz) = girth(f, y / f.torso);
        v(x, y, -(rz + 0.012 + out) * (1.0 - (x / (rx + 0.012)).powi(2)).max(0.0).sqrt())
    };
    let (left, right, top, low) = (-0.112, -0.040, f.torso * 0.80, f.torso * 0.64);
    let bottom = |i: usize| low - 0.016 * (1.0 - (i as f32 / 2.0 - 1.0).abs());
    let x = |i: usize| left + (right - left) * i as f32 / 4.0;
    const OUT: f32 = 0.007;
    for i in 0..4 {
        // Seen from the front the left of the chest is on the right.
        let (a, b) = (i, i + 1);
        let hem = top - 0.016;
        m.quad(on(x(b), bottom(b), OUT), on(x(a), bottom(a), OUT), on(x(a), hem, OUT), on(x(b), hem, OUT), mix(color, WHITE, 0.05));
        m.quad(on(x(b), hem, OUT + 0.003), on(x(a), hem, OUT + 0.003), on(x(a), top, OUT + 0.003), on(x(b), top, OUT + 0.003), dim(color, 0.82));
        m.quad(on(x(b), top, OUT + 0.003), on(x(a), top, OUT + 0.003), on(x(a), top, -0.004), on(x(b), top, -0.004), dim(color, 0.82));
        m.quad(on(x(b), bottom(b), -0.004), on(x(a), bottom(a), -0.004), on(x(a), bottom(a), OUT), on(x(b), bottom(b), OUT), dim(color, 0.70));
        m.quad(on(x(b), hem, OUT), on(x(a), hem, OUT), on(x(a), hem, OUT + 0.003), on(x(b), hem, OUT + 0.003), dim(color, 0.70));
    }
    for i in [0, 4] {
        let (a, b, c, d) = (on(x(i), low, -0.004), on(x(i), low, OUT), on(x(i), top, OUT + 0.003), on(x(i), top, -0.004));
        if i == 0 { m.quad(b, a, d, c, dim(color, 0.70)) } else { m.quad(a, b, c, d, dim(color, 0.70)) };
    }
}

/// Down to the knees, with a turn-up.
pub fn shorts(kit: &mut Kit, color: Rgb, _: Rgb) {
    let (len, r, w) = (kit.frame.thigh, kit.frame.leg_radius, kit.frame.waist);
    // No buckle, as he never tucks his shirt in.
    let seat = [(-0.12, w.0 * 0.5 + r * 0.7, r), (-0.05, w.0 + 0.012, w.1 + 0.012), (0.004, w.0 + 0.016, w.1 + 0.016), (0.008, w.0 + 0.020, w.1 + 0.020), (0.034, w.0 + 0.020, w.1 + 0.020)];
    // A belly is in front, and the back is flat.
    let flat = super::fine::behind(kit);
    let seat = seat.map(|(y, x, z)| if y < -0.1 { (y, x, z, 0.0, 0.0) } else { (y, x, z - flat, -flat, 0.0) });
    soft(kit.limb(Joint::Hips), &seat, 16, 0.0, |row, _| if row > 1 { dim(color, 0.80) } else { color });
    let cuff = dim(color, 0.88);
    for (leg, _, _, side) in LEGS {
        let m = kit.limb(leg);
        let rings = [(-len * 0.92, r + 0.019), (-len * 0.60, r + 0.021), (-len * 0.38, r + 0.016), (-len * 0.16, r + 0.018), (0.03, r + 0.012)];
        soft(m, &rings.map(|(y, r)| (y, r, r, 0.0, 0.0)), 12, 0.0, |_, _| color);
        let rings = [(-len * 1.01, r + 0.012), (-len * 1.01, r + 0.026), (-len * 0.91, r + 0.027), (-len * 0.90, r + 0.019)];
        soft(m, &rings.map(|(y, r)| (y, r, r, 0.0, 0.0)), 12, 0.0, |_, _| cuff);
        // The seam down the outside.
        m.cube(v(side * (r + 0.015), -len * 0.44, 0.0), v(0.012, len * 0.80, 0.012), cuff);
    }
}

/// For running, or for looking as if.
pub fn runners(kit: &mut Kit, color: Rgb, accent: Rgb) {
    const SOLE: Rgb = 0x33313F;
    const LACE: Rgb = 0x3E3A4E;
    const SIDES: usize = 18;
    for (_, _, foot, _) in LEGS {
        let m = kit.limb(foot);
        // Which way a side faces: 1 is the toes, -1 the heel.
        let front = |i: usize| ((i as f32 + 0.5) / SIDES as f32 * TAU).sin();
        let rubber = [(-0.080, 0.050, 0.136), (-0.070, 0.061, 0.155), (-0.048, 0.061, 0.156), (-0.041, 0.055, 0.149)];
        soft(m, &rubber.map(|(y, x, z)| (y, x, z, -0.066, 0.0)), SIDES, 0.0, |_, i| if front(i) > 0.75 || front(i) < -0.93 { accent } else { SOLE });
        let upper = [
            (-0.046, 0.055, 0.147, -0.067, 0.0),
            (-0.026, 0.055, 0.142, -0.065, 0.0),
            (-0.008, 0.050, 0.118, -0.045, 0.0),
            (0.010, 0.046, 0.086, -0.018, 0.0),
            (0.032, 0.048, 0.061, 0.004, 0.0),
        ];
        soft(m, &upper, SIDES, 0.0, |row, i| match row {
            0 if front(i) > 0.45 => accent,
            1 if front(i) > 0.10 && front(i) < 0.60 => accent,
            _ if front(i) < -0.93 => accent,
            _ => color,
        });
        soft(m, &[(0.026, 0.0530, 0.070, 0.004, 0.0), (0.039, 0.0530, 0.070, 0.004, 0.0), (0.042, 0.043, 0.056, 0.004, 0.0)], SIDES, 0.0, |_, _| LACE);
        // The laces lie across the instep.
        for (y, z) in [(-0.003, -0.128), (0.010, -0.102), (0.023, -0.078)] {
            m.bar(v(-0.026, y - 0.004, z), v(0.026, y - 0.004, z), 0.0065, 5, LACE);
        }
    }
}
