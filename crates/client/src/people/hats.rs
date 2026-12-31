//! The hats of whoever one looks at from close by. From further away `parts` has simpler ones of the same size.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::fine::{puff, sleek};
use super::parts::{Kit, Ring, WHITE, dim, mix, v};
use super::woolly::{roll, soft};
use crate::art::{Rgb, Shape};

/// How many sides something has that goes around a head.
const AROUND: usize = 32;

/// All of one color.
fn round(m: &mut Shape, rings: &[Ring], color: Rgb) {
    sleek(m, rings, AROUND, |_, _| color);
}

/// Something that goes around a hat of this size, with soft edges, so far out: a ribbon or a hem.
fn ribbon(m: &mut Shape, (low, a): (f32, (f32, f32)), (high, b): (f32, (f32, f32)), out: f32, color: Rgb) {
    let ring = |y: f32, (x, z): (f32, f32), out: f32| (y, x + out, z + out, 0.0);
    let soft = 0.0025;
    round(m, &[ring(low, a, -0.004), ring(low, a, out * 0.6), ring(low + soft, a, out), ring(high - soft, b, out), ring(high, b, out * 0.6), ring(high, b, -0.004)], color);
}

pub fn visor(kit: &mut Kit, color: Rgb, trim: Rgb) {
    let m = kit.head();
    round(m, &[(0.268, 0.142, 0.152, 0.0), (0.269, 0.147, 0.157, 0.0), (0.274, 0.149, 0.159, 0.0), (0.318, 0.145, 0.155, 0.0), (0.324, 0.143, 0.153, 0.0), (0.325, 0.138, 0.148, 0.0)], color);
    ribbon(m, (0.284, (0.148, 0.158)), (0.298, (0.147, 0.157)), 0.0022, trim);
    kit.brim(0.276, 0.27, color);
}

/// Soft cloth: a brim that hangs, with two seams, and a crown with a round edge.
pub fn bucket(kit: &mut Kit, color: Rgb, trim: Rgb) {
    let m = kit.head();
    let brim = [
        (0.282, 0.140, 0.150, 0.0),
        (0.242, 0.206, 0.216, 0.0),
        (0.240, 0.211, 0.221, 0.0),
        (0.243, 0.214, 0.224, 0.0),
        (0.247, 0.211, 0.221, 0.0),
        (0.2525, 0.202, 0.212, 0.0),
        (0.2545, 0.199, 0.209, 0.0),
        (0.2600, 0.190, 0.200, 0.0),
        (0.2620, 0.187, 0.197, 0.0),
        (0.268, 0.177, 0.187, 0.0),
        (0.284, 0.155, 0.165, 0.0),
        (0.296, 0.144, 0.154, 0.0),
    ];
    sleek(m, &brim, AROUND, |row, _| match row {
        0 | 1 => dim(color, 0.80),
        // Sewn twice.
        5 | 7 => dim(color, 0.84),
        _ => color,
    });
    let crown = [
        (0.290, 0.145, 0.155, 0.0),
        (0.330, 0.141, 0.151, 0.0),
        (0.380, 0.130, 0.140, 0.0),
        (0.399, 0.123, 0.133, 0.0),
        (0.408, 0.112, 0.122, 0.0),
        (0.411, 0.094, 0.104, 0.0),
        (0.412, 0.040, 0.044, 0.0),
    ];
    round(m, &crown, color);
    ribbon(m, (0.292, (0.1450, 0.1550)), (0.320, (0.1424, 0.1524)), 0.0030, trim);
}

/// A stiff band with a wide top that is higher in front, a cord, and a shield with a ball on its tee.
pub fn peaked(kit: &mut Kit, color: Rgb, gold: Rgb) {
    let (m, dark) = (kit.head(), dim(color, 0.62));
    round(m, &[(0.270, 0.139, 0.150, 0.0), (0.268, 0.145, 0.156, 0.0), (0.272, 0.147, 0.158, 0.0), (0.314, 0.147, 0.158, 0.0)], dark);
    let top = [
        (0.311, 0.1475, 0.1585, 0.000, 0.00),
        (0.316, 0.1500, 0.1605, 0.001, 0.02),
        (0.330, 0.1690, 0.1680, 0.004, 0.10),
        (0.343, 0.1850, 0.1775, 0.007, 0.16),
        (0.350, 0.1890, 0.1810, 0.008, 0.18),
        (0.358, 0.1860, 0.1780, 0.008, 0.19),
        (0.368, 0.1700, 0.1620, 0.008, 0.19),
        (0.377, 0.1200, 0.1140, 0.008, 0.17),
        (0.382, 0.0500, 0.0480, 0.008, 0.15),
        (0.3825, 0.0100, 0.0100, 0.008, 0.15),
    ];
    // Piping along its widest place.
    soft(m, &top, AROUND + 8, 0.0, |row, _| if row == 4 { dim(color, 0.78) } else { color });
    ribbon(m, (0.2800, (0.1470, 0.1580)), (0.2875, (0.1470, 0.1580)), 0.0040, gold);
    let place = Transform::from_xyz(0.0, 0.332, -0.1660).looking_to(v(0.0, -0.20, -1.0), Vec3::Y);
    super::clothes::outfits::shield(m, place, 0.062, 0.011, gold, true);
    kit.brim(0.272, 0.235, 0x241D3A);
}

/// One shell with a lip all around and three ribs that are pressed into it.
pub fn hard_hat(kit: &mut Kit, color: Rgb, stripe: Rgb) {
    let m = kit.head();
    const DOME: [(f32, f32, f32); 8] = [
        (0.276, 0.158, 0.172), (0.306, 0.157, 0.171), (0.340, 0.149, 0.163), (0.370, 0.133, 0.146),
        (0.395, 0.109, 0.121), (0.412, 0.079, 0.089), (0.421, 0.046, 0.053), (0.424, 0.016, 0.019),
    ];
    round(m, &DOME.map(|(y, x, z)| (y, x, z, 0.0)), color);
    let lip = [(0.268, 0.150, 0.164, 0.0), (0.262, 0.172, 0.187, 0.0), (0.264, 0.176, 0.191, 0.0), (0.269, 0.176, 0.191, 0.0), (0.274, 0.168, 0.183, 0.0), (0.283, 0.157, 0.171, 0.0)];
    sleek(m, &lip, AROUND, |row, _| if row == 0 { dim(color, 0.80) } else { color });
    // Ribs from the front to the back, over the shell.
    for (x, half, out, color) in [(0.0, 0.017, 0.009, stripe), (-0.052, 0.009, 0.005, color), (0.052, 0.009, 0.005, color)] {
        const STEPS: usize = 18;
        let row = |across: f32, out: f32| -> Vec<Vec3> {
            (0..=STEPS).map(|i| {
                // A place on the shell above this line, by how far it goes from the front to the back.
                let a = (0.03 + 0.94 * i as f32 / STEPS as f32) * PI;
                let ends = (i.min(STEPS - i) as f32 / 2.0).min(1.0);
                let x = x + across * (0.6 + 0.4 * ends);
                let z = -a.cos() * 0.168;
                let y = height(&DOME, x, z);
                v(x, y + (out + 0.003) * ends * a.sin().max(0.45) - 0.003, z + -a.cos() * out * ends)
            }).collect()
        };
        let rows = [row(-half - 0.002, -0.003), row(-half, out * 0.7), row(-half * 0.72, out), row(half * 0.72, out), row(half, out * 0.7), row(half + 0.002, -0.003)];
        m.skin(&rows, |_, _| Some(color));
    }
    kit.brim(0.270, 0.25, color);
}

/// How high a dome of rings is above this point.
fn height(dome: &[(f32, f32, f32)], x: f32, z: f32) -> f32 {
    let far = |r: &(f32, f32, f32)| vec2(x / r.1, z / r.2).length();
    for pair in dome.windows(2) {
        let (a, b) = (far(&pair[0]), far(&pair[1]));
        if b >= 1.0 {
            return pair[0].0.lerp(pair[1].0, ((1.0 - a) / (b - a)).clamp(0.0, 1.0));
        }
    }
    dome[dome.len() - 1].0
}

/// Fuller at the back, and pulled down over the peak in front.
pub fn flat_cap(kit: &mut Kit, color: Rgb, button: Rgb) {
    let m = kit.head();
    let cloth = [
        (0.284, 0.132, 0.144, 0.000, 0.0),
        (0.273, 0.146, 0.158, 0.000, 0.0),
        (0.284, 0.151, 0.165, -0.002, -0.02),
        (0.303, 0.166, 0.183, -0.006, -0.05),
        (0.322, 0.170, 0.190, -0.009, -0.09),
        (0.341, 0.161, 0.181, -0.008, -0.12),
        (0.358, 0.136, 0.154, -0.004, -0.13),
        (0.370, 0.094, 0.107, 0.002, -0.12),
        (0.375, 0.040, 0.046, 0.006, -0.10),
        (0.376, 0.010, 0.012, 0.006, -0.10),
    ];
    // Eight pieces of cloth, and every other one is a little lighter.
    soft(m, &cloth, AROUND, 0.0, |row, i| if row == 0 { dim(color, 0.75) } else if (i + 2) / 4 % 2 == 0 { color } else { dim(color, 0.93) });
    puff(m, v(0.0, 0.3765, 0.006), v(0.016, 0.0085, 0.016), (6, 12), button);
    kit.brim(0.2838, 0.225, dim(color, 0.85));
}

pub fn top_hat(kit: &mut Kit, color: Rgb, band: Rgb) {
    let m = kit.head();
    // The brim is rolled up at the sides, as it should be.
    const SIDES: usize = 40;
    let row = |out: f32, y: f32| -> Vec<Vec3> {
        (0..=SIDES).map(|i| {
            let (s, c) = ((i % SIDES) as f32 / SIDES as f32 * TAU).sin_cos();
            let up = 0.024 * c.abs().powi(3) * out * out;
            v(c * (0.134 + 0.096 * out), y + up, -s * (0.144 + 0.101 * out))
        }).collect()
    };
    let rows = [row(0.0, 0.284), row(0.5, 0.283), row(0.95, 0.284), row(1.0, 0.289), row(0.97, 0.295), row(0.5, 0.294), row(0.0, 0.297)];
    m.skin(&rows, |r, _| Some(if r < 2 { dim(color, 0.80) } else { color }));
    // Narrow in the middle, and with an edge on top.
    let pipe = [
        (0.288, 0.137, 0.147, 0.0), (0.350, 0.133, 0.143, 0.0), (0.430, 0.132, 0.142, 0.0), (0.510, 0.139, 0.149, 0.0),
        (0.575, 0.150, 0.160, 0.0), (0.594, 0.154, 0.164, 0.0), (0.600, 0.151, 0.161, 0.0),
    ];
    round(m, &pipe, color);
    ribbon(m, (0.296, (0.1366, 0.1466)), (0.352, (0.1330, 0.1430)), 0.0032, band);
}

pub fn propeller(kit: &mut Kit, a: Rgb, b: Rgb) {
    let m = kit.head();
    let dome = [
        (0.272, 0.142, 0.153, 0.0), (0.274, 0.147, 0.159, 0.0), (0.300, 0.147, 0.158, 0.0), (0.330, 0.141, 0.152, 0.0), (0.358, 0.127, 0.137, 0.0),
        (0.383, 0.104, 0.113, 0.0), (0.401, 0.074, 0.081, 0.0), (0.411, 0.040, 0.044, 0.0), (0.413, 0.012, 0.013, 0.0),
    ];
    // Six pieces, and one of them is in the middle of the front.
    sleek(m, &dome, 36, |_, side| if (side / 6).is_multiple_of(2) { b } else { a });
    m.lathe(v(0.0, 0.0, 0.0), &[(0.0, 0.408), (0.013, 0.408), (0.011, 0.418), (0.0085, 0.446), (0.0, 0.447)], 12, |_| WHITE);
    // Two blades, wide in the middle, and each turned against the wind.
    for (side, color) in [(1.0, b), (-1.0, a)] {
        const STEPS: [(f32, f32); 6] = [(0.004, 0.006), (0.030, 0.013), (0.070, 0.021), (0.120, 0.023), (0.160, 0.019), (0.178, 0.006)];
        let edge = |(x, half): (f32, f32), k: usize| {
            let (s, c) = (k as f32 / 8.0 * TAU).sin_cos();
            v(side * x, 0.453 + s * 0.0036 + c * half * 0.32, side * c * half)
        };
        let mut rows = vec![vec![v(side * 0.002, 0.453, 0.0); 9]];
        rows.extend(STEPS.map(|step| (0..=8).map(|k| edge(step, k % 8)).collect::<Vec<_>>()));
        rows.push(vec![v(side * 0.181, 0.453, 0.0); 9]);
        m.skin(&rows, |_, _| Some(color));
    }
    puff(m, v(0.0, 0.460, 0.0), Vec3::splat(0.0165), (7, 12), WHITE);
    kit.brim(0.278, 0.245, a);
}

/// Borrowed from the road. The foot has round corners.
pub fn cone(kit: &mut Kit, color: Rgb, band: Rgb) {
    let m = kit.head();
    let foot = |half: f32, y: f32| -> Vec<Vec3> {
        (0..=AROUND).map(|i| {
            let (s, c) = ((i % AROUND) as f32 / AROUND as f32 * TAU).sin_cos();
            let far = (c.abs().powf(7.0) + s.abs().powf(7.0)).powf(-1.0 / 7.0) * half;
            v(c * far, y, -s * far)
        }).collect()
    };
    let rows = [foot(0.120, 0.285), foot(0.186, 0.285), foot(0.190, 0.289), foot(0.189, 0.303), foot(0.184, 0.309), foot(0.120, 0.311)];
    m.skin(&rows, |_, _| Some(dim(color, 0.8)));
    let r = |y: f32| 0.15 - (y - 0.31) * 0.34;
    let ring = |y: f32, out: f32| (y, r(y) + out, r(y) + out, 0.0);
    // It goes over into its foot with a bow.
    let rings = [ring(0.306, 0.012), ring(0.313, 0.005), ring(0.324, 0.0), ring(0.41, 0.0), ring(0.50, 0.0), ring(0.57, 0.0), ring(0.63, 0.0), ring(0.680, 0.0), ring(0.687, -0.002), ring(0.690, -0.006)];
    sleek(m, &rings, AROUND, |row, _| if row == 3 || row == 5 { band } else { color });
}

/// A piece of the course with everything that belongs to it.
pub fn green(kit: &mut Kit, grass: Rgb, flag: Rgb) {
    let m = kit.head();
    let earth = [(0.286, 0.140, 0.150, 0.0), (0.290, 0.151, 0.161, 0.0), (0.318, 0.170, 0.181, 0.0), (0.346, 0.196, 0.207, 0.0), (0.368, 0.218, 0.232, 0.0)];
    round(m, &earth, 0x6B4A3A);
    // Turf hangs over the edge of it, not equally far everywhere.
    let turf = |i: usize| 0.366 - 0.012 * ((i % AROUND) as f32 * 2.4).sin().abs() - if i.is_multiple_of(2) { 0.006 } else { 0.0 };
    let row = |x: f32, z: f32, y: &dyn Fn(usize) -> f32| -> Vec<Vec3> {
        (0..=AROUND).map(|i| {
            let (s, c) = ((i % AROUND) as f32 / AROUND as f32 * TAU).sin_cos();
            v(c * x, y(i % AROUND), -s * z)
        }).collect()
    };
    let rows = [row(0.212, 0.226, &|i| turf(i) + 0.002), row(0.226, 0.240, &turf), row(0.235, 0.250, &|_| 0.383), row(0.231, 0.246, &|_| 0.394), row(0.218, 0.233, &|_| 0.400), row(0.110, 0.118, &|_| 0.402), row(0.0, 0.0, &|_| 0.402)];
    m.skin(&rows, |r, _| Some(if r < 2 { dim(grass, 0.75) } else { grass }));
    // The hole has a pale edge, and is dark within.
    let hole = v(0.0, 0.4005, 0.05);
    m.lathe(hole, &[(0.040, 0.0), (0.037, 0.0035), (0.033, 0.0035)], 18, |_| mix(grass, WHITE, 0.45));
    m.lathe(hole, &[(0.033, 0.0035), (0.0, 0.0030)], 18, |_| 0x241D3A);
    roll(m, &[(v(0.0, 0.398, 0.05), 0.0055), (v(0.0, 0.560, 0.05), 0.0050), (v(0.0, 0.732, 0.05), 0.0045)], 8, WHITE);
    // The flag has some wind in it, on both sides.
    for behind in [false, true] {
        let sheet: Vec<Vec<Vec3>> = [0.0, 1.0].iter().map(|&up| {
            (0..=6).map(|i| {
                let t = if behind { 6 - i } else { i } as f32 / 6.0;
                let half = 0.050 * (1.0 - t);
                v(0.003 + t * 0.150, 0.675 + (up * 2.0 - 1.0) * half, 0.05 + 0.010 * (t * 4.4).sin() * t.sqrt() + if behind { 0.0025 } else { 0.0 })
            }).rev().collect()
        }).collect();
        m.skin(&sheet, |_, _| Some(flag));
    }
    puff(m, v(0.10, 0.4245, -0.09), Vec3::splat(0.024), (9, 16), WHITE);
}
