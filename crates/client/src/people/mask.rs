//! A knitted mask that goes over the whole head and leaves only the eyes free. It is sewn after the head in it, so that it
//! fits every shape of face, and moves with the jaw of whoever talks.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{
    fine,
    heads::{self, Face, Mold},
    parts::{Kit, dim, v},
    woolly,
};
use crate::art::{Rgb, Shape};

/// The middle of the opening, half its height, and how far around it goes.
const OPEN: (f32, f32, f32) = (0.2365, 0.0480, 0.80);

fn soft(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Half as high as the opening is, this far around.
fn opening(a: f32) -> f32 {
    let t = (a.abs() / OPEN.2).min(1.0);
    OPEN.1 * (1.0 - t.powf(2.6)).max(0.0).powf(1.0 / 2.6)
}

pub fn ski_mask(kit: &mut Kit, color: Rgb, _: Rgb) {
    if !kit.near() {
        return simple(kit, color);
    }
    // What moves when they talk is under the cloth, too.
    let jaw = std::mem::take(&mut kit.jaw);
    let cloth = Shape::new().cube(Vec3::ZERO, Vec3::ONE, color).faces().next().map(|f| f.colors);
    for mut f in jaw.faces() {
        f.colors = cloth.unwrap_or(f.colors);
        kit.jaw.put(&f);
    }
    let (face, mold, felt, bent) = (Face::of(kit), Mold::of(kit), kit.felt, woolly::reshaped(kit));
    let (neck, back) = if felt { (0.0660, 0.010) } else { (fine::neck(kit), 0.002) };
    // Where the head ends before a felt one is bent into its shape, and after that.
    let end = if felt { 0.036 } else { kit.shape.chin() };
    // Felt heads have more of an edge there.
    let (drop, tuck, above) = if felt { (0.012, 0.97, 0.010) } else { (0.003, 0.90, 0.004) };
    // Thicker over the mouth, where there are lips under it.
    let on = |a: f32, y: f32| {
        let lips = soft(0.040, 0.075, y) * soft(0.185, 0.150, y) * soft(1.15, 0.55, a.abs());
        let out = 0.0068 + lips * if felt { 0.0062 } else { 0.0034 };
        let mut p = if !felt {
            face.on(a, y, out)
        } else if bent {
            mold.press(woolly::skin_at(a, y, out))
        } else {
            woolly::skin_at(a, y, out)
        };
        p.y += out * soft(0.290, 0.365, y);
        p
    };
    let chin = on(0.0, end).y.min(on(PI, end).y);
    let around = |a: f32, y: f32, out: f32| v(a.sin() * (neck + out), y, back - a.cos() * (neck * 0.97 + out));
    // The jaw goes over into the neck, and behind it there is only neck.
    let further = |p: Vec3, q: Vec3| if p.with_y(0.0).length() > q.with_y(0.0).length() { p } else { q };

    let mut half = vec![0.0, 0.13, 0.26, 0.39, 0.51, 0.62, 0.70, 0.76, OPEN.2];
    half.extend((1..=13).map(|i| OPEN.2 + (PI - OPEN.2) * i as f32 / 13.0));
    let mut angles: Vec<f32> = half.iter().rev().copied().collect();
    angles.extend(half[1..].iter().map(|a| -a));
    let row = |at: &dyn Fn(f32) -> Vec3| -> Vec<Vec3> { angles.iter().map(|a| at(*a)).collect() };
    let rib = |k: usize| if k.is_multiple_of(2) { color } else { dim(color, 0.91) };
    let start = 0.374;
    let mut high: Vec<Vec<Vec3>> = [0.0, 0.05, 0.18, 0.36, 0.54, 0.72, 0.87, 1.0].map(|t: f32| row(&|a| on(a, (OPEN.0 + opening(a)).lerp(start, t)))).to_vec();
    let low_at = |a: f32, t: f32| on(a, (OPEN.0 - opening(a)).lerp(end + above, t));
    let mut low = vec![
        row(&|a| around(a, chin.min(0.030) - 0.042, -0.004)),
        row(&|a| around(a, chin.min(0.030) - 0.042, 0.0018)),
        row(&|a| around(a, chin.min(0.030) - 0.022, 0.0020)),
        row(&|a| around(a, chin - drop - 0.005, 0.0045)),
        row(&|a| further(on(a, end).with_y(chin - drop) * v(tuck, 1.0, tuck), around(a, chin - drop, 0.0055))),
    ];
    low.extend([1.0, 0.92, 0.78, 0.60, 0.42, 0.26, 0.12, 0.04, 0.0].map(|t| row(&|a| {
        let p = low_at(a, t);
        further(p, around(a, p.y, 0.0060))
    })));
    // Both lie in one line beside the opening.
    let seam = low.len() - 1;
    for k in 0..angles.len() {
        if angles[k].abs() >= OPEN.2 {
            high[0][k] = low[seam][k];
        }
    }
    let m = kit.head();
    m.skin(&low, |_, k| Some(rib(k)));
    m.skin(&high, |_, k| Some(rib(k)));
    let last = &high[high.len() - 1];
    let middle = v(0.0, last[0].y + 0.0035, 0.0);
    for k in 0..angles.len() - 1 {
        m.tri(last[k], last[k + 1], middle, rib(k));
    }
    // A thick edge around the opening, that lies on the skin.
    let steps = 44;
    let edge: Vec<(Vec3, f32)> = (0..=steps + 1).map(|i| {
        let (s, c) = (i as f32 / steps as f32 * TAU).sin_cos();
        let a = c.signum() * c.abs().powf(2.0 / 2.6) * OPEN.2;
        let y = OPEN.0 + s.signum() * s.abs().powf(2.0 / 2.6) * OPEN.1;
        let p = on(a, y);
        (p - v(p.x, 0.0, p.z).normalize_or(Vec3::NEG_Z) * 0.0030, 0.0056)
    }).collect();
    woolly::roll(m, &edge, 8, dim(color, 0.82));
    if felt { woolly::covered_nose(kit, color) } else { heads::covered_nose(kit, color) }
}

/// For whoever is too far away to see how it is knitted.
fn simple(kit: &mut Kit, color: Rgb) {
    const SIDES: usize = 14;
    let rings = [(-0.010, 0.064, 0.059, 0.0), (0.040, 0.070, 0.075, -0.020), (0.080, 0.105, 0.115, -0.012), (0.170, 0.132, 0.143, 0.0), (0.192, 0.1335, 0.1445, 0.0), (0.285, 0.134, 0.148, 0.0), (0.337, 0.112, 0.125, 0.0), (0.380, 0.056, 0.064, 0.0), (0.383, 0.0, 0.0, 0.0)];
    let rows: Vec<Vec<Vec3>> = rings.iter().map(|&(y, x, z, back)| {
        (0..=SIDES).map(|i| {
            let (s, c) = ((i % SIDES) as f32 / SIDES as f32 * TAU).sin_cos();
            v(c * x, y, back - s * z)
        }).collect()
    }).collect();
    kit.head().skin(&rows, |r, i| (r != 4 || !(2..=4).contains(&i)).then_some(color));
}
