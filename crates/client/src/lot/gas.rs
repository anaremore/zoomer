//! The gas station: its roof, the islands with the pumps, and the pylon with the prices.

use super::{craft::*, *};
use crate::{lettering::blocks, scene::DARK, signs::{self, Corner, write}};

/// The roof over the pumps, from below, and how high its edge is.
pub const CANOPY: f32 = 5.0;
const FASCIA: f32 = 1.25;
const ROOF: (f32, f32) = (19.0, 17.0);

const TANGERINE: Rgb = 0xD9902E;
const RUST: Rgb = 0xA8672E;
const PLUM: Rgb = 0x5B4F75;
const NIGHT: Rgb = 0x2A2148;
const METAL: Rgb = 0x8C829A;
/// The curbs of the islands.
const ISLAND: f32 = 0.22;

pub fn station(m: &mut Shape) {
    let (left, right) = (meet::PUMPS[0], meet::PUMPS[1]);
    canopy(m, v((left.x + right.x) / 2.0, CANOPY, -left.s));
    for it in meet::PUMPS {
        island(m, v(it.x, 0.0, -it.s), (it.half_width * 2.0, it.half_length * 2.0));
    }
    super::shops::snack_swing(m);
    let mut it = Shape::new();
    pylon(&mut it);
    m.add(&it, stand(meet::PRICES.x, 0.0, meet::PRICES.s, 0.0));
}

/// Letters cut out of a plate, a little before what they are screwed to, with a lamp behind them.
fn plates(m: &mut Shape, face: Face, text: &str, at: Vec3, high: f32, wide: f32) {
    let mut it = Shape::new();
    it.glowing();
    let natural = blocks(&mut it, face, text, high, -Vec3::Z * 0.08, (0xFFF3D6, 0xC9986A));
    m.add(&it, Transform::from_translation(at + Vec3::Z * 0.17).with_scale(v((wide / natural).min(1.25), 1.0, 1.0)));
}

/// A thick roof with round corners, a lip all around, and lamps sunk into its ceiling.
fn canopy(m: &mut Shape, at: Vec3) {
    let corner = Corner::Round(0.8);
    let more = |by: f32| (ROOF.0 + by, ROOF.1 + by);
    slab(m, at, more(0.0), 0.24, Corner::Round(0.8), 0.0, (CREAM, CREAM));
    slab(m, at + Vec3::Y * 0.24, more(-0.16), FASCIA - 0.36, Corner::Round(0.72), 0.0, (TANGERINE, TANGERINE));
    slab(m, at + Vec3::Y * (FASCIA - 0.12), more(-0.04), 0.14, Corner::Round(0.78), 0.03, (CREAM, 0xB9A9B4));
    under(m, at, more(0.0), corner, 0xCBB9B4);
    // Three seams, and six lamps in frames.
    for x in [-3.55, 3.55] {
        m.cube(at + v(x, 0.0, 0.0), v(0.07, 0.03, ROOF.1 - 0.3), 0x9A8AA0);
    }
    m.cube(at, v(ROOF.0 - 0.3, 0.028, 0.07), 0x9A8AA0);
    for x in [-7.1, 0.0, 7.1] {
        for z in [-4.5, 4.5] {
            let c = at + v(x, 0.0, z);
            for (dx, dz, w, l) in [(0.0, 0.72, 3.0, 0.14), (0.0, -0.72, 3.0, 0.14), (1.43, 0.0, 0.14, 1.3), (-1.43, 0.0, 0.14, 1.3)] {
                m.cube(c + v(dx, -0.035, dz), v(w, 0.11, l), CREAM);
            }
            m.glowing().cube(c, v(2.72, 0.03, 1.3), 0xFFF6E0).lit();
        }
    }
    // Its name on the side towards the ring, and on the one towards the street.
    for (place, turn) in [(v(-ROOF.0 / 2.0 + 0.08, 0.0, 0.0), -FRAC_PI_2), (v(0.0, 0.0, ROOF.1 / 2.0 - 0.08), 0.0)] {
        let mut name = Shape::new();
        plates(&mut name, Face::Block, "LONG DRIVE GAS", v(0.0, 0.69, 0.0), 1.14, 10.6);
        m.add(&name, Transform::from_translation(at + place).with_rotation(Quat::from_rotation_y(turn)));
    }
}

/// A curb with round ends, two pillars, two pumps, a hoop at each end, and between the pumps what one cleans windows with.
fn island(m: &mut Shape, at: Vec3, (w, l): (f32, f32)) {
    slab(m, at, (w, l), ISLAND, Corner::Round(w / 2.0), 0.05, (0xE0A93A, CONCRETE));
    let top = at + Vec3::Y * ISLAND;
    for side in [-1.0f32, 1.0] {
        let foot = top + v(0.0, 0.0, side * 4.05);
        slab(m, foot, (0.58, 0.58), 0.42, Corner::Round(0.14), 0.05, (PLUM, PLUM));
        slab(m, foot, (0.40, 0.40), CANOPY - ISLAND, Corner::Round(0.10), 0.0, (CREAM, CREAM));
        slab(m, foot + Vec3::Y * (CANOPY - ISLAND - 0.34), (0.60, 0.60), 0.34, Corner::Round(0.14), 0.0, (TANGERINE, TANGERINE));
        // Bent steel, so that nobody takes a pillar along.
        let hoop = [v(-0.42, 0.0, 0.0), v(-0.42, 0.62, 0.0), v(0.42, 0.62, 0.0), v(0.42, 0.0, 0.0)].map(|p| top + p + v(0.0, 0.0, side * 4.52));
        pipe(m, &bow(&hoop, 0.2), 0.045, 7, 0xE0A93A);
        let mut it = Shape::new();
        for turn in [0.0, PI] {
            let mut face = Shape::new();
            pump(&mut face);
            it.add(&face, Transform::from_rotation(right() * Quat::from_rotation_y(turn)));
        }
        m.add(&it, Transform::from_translation(top + v(0.0, 0.0, side * 1.9)));
    }
    // A bin, and a bucket with a squeegee in it.
    m.lathe(top + v(0.0, 0.0, 0.32), &[(0.22, 0.0), (0.25, 0.62), (0.27, 0.64), (0.27, 0.70), (0.16, 0.84), (0.10, 0.84), (0.10, 0.76), (0.0, 0.76)], 12, |i| if i < 1 { PLUM } else if i < 5 { TANGERINE } else { DARK });
    m.lathe(top + v(0.0, 0.0, -0.42), &[(0.14, 0.0), (0.18, 0.32), (0.19, 0.34), (0.16, 0.34), (0.15, 0.26), (0.0, 0.26)], 10, |i| if i < 3 { CREAM } else { 0x4E6E9A });
    m.rod(top + v(0.03, 0.2, -0.42), top + v(0.10, 0.86, -0.50), 0.018, 5, 0x9A6A4A);
    m.cube(top + v(0.105, 0.87, -0.505), v(0.05, 0.06, 0.26), DARK);
}

/// Half of a pump, for whoever stands at +z: the other half is the same turned around. It is 1.1 wide and 0.7 deep.
fn pump(m: &mut Shape) {
    const DEEP: f32 = 0.34;
    let half = |w: f32, h: f32, r: f32| -> Vec<Vec2> {
        dots(&[(-w, 0.15), (w, 0.15)]).into_iter().chain(arc((w - r, h - r), r, 0.0, FRAC_PI_2, 4)).chain(arc((-w + r, h - r), r, FRAC_PI_2, PI, 4)).collect()
    };
    let window: Vec<Vec2> = Corner::Round(0.06).outline((0.74, 0.44)).iter().rev().map(|p| *p + Vec2::new(-0.06, 1.42)).collect();
    m.cube(v(0.0, 0.08, 0.18), v(1.16, 0.16, 0.36), PLUM);
    plate(m, &[half(0.55, 1.86, 0.20), window], (0.0, DEEP), (TANGERINE, RUST), false);
    // The panel below, one step before the rest, and a crown on top.
    plate(m, &[Corner::Round(0.05).outline((0.86, 0.72)).iter().map(|p| *p + Vec2::new(-0.06, 0.62)).collect()], (DEEP, DEEP + 0.03), (CREAM, 0xC9B9AE), false);
    plate(m, &[arc((0.30, 1.90), 0.10, -FRAC_PI_2, FRAC_PI_2, 4).chain(arc((-0.30, 1.90), 0.10, FRAC_PI_2, PI * 1.5, 4)).collect()], (0.0, 0.20), (CREAM, CREAM), false);
    // Behind the window what it costs so far, and below it what one may choose.
    m.cube(v(-0.06, 1.42, DEEP - 0.08), v(0.78, 0.48, 0.06), NIGHT);
    m.glowing();
    write(m, Face::Block, "42.00", v(-0.06, 1.50, DEEP - 0.03), 0.22, 0.6, AMBER);
    write(m, Face::Block, "9.143", v(-0.06, 1.30, DEEP - 0.03), 0.15, 0.6, WARM);
    m.lit();
    for (i, color) in [PLUM, TANGERINE, 0x2F9E8C].into_iter().enumerate() {
        turned(m, v(-0.32 + i as f32 * 0.26, 0.80, DEEP + 0.02), &[(0.085, 0.0), (0.085, 0.035), (0.06, 0.045), (0.0, 0.045)], 12, |_| color);
    }
    // The nozzle in its holster on the right, and the hose from an arm on top down and back up to it.
    m.cube(v(0.46, 1.06, DEEP + 0.03), v(0.15, 0.34, 0.10), DARK);
    pipe(m, &bow(&[v(0.46, 1.34, DEEP + 0.13), v(0.46, 1.18, DEEP + 0.13), v(0.46, 1.02, DEEP + 0.06)], 0.05), 0.03, 6, METAL);
    m.cube(v(0.46, 1.33, DEEP + 0.13), v(0.08, 0.17, 0.09), RUBBER);
    m.cube(v(0.46, 1.22, DEEP + 0.20), v(0.03, 0.16, 0.03), RUBBER);
    pipe(m, &bow(&[v(0.40, 1.72, 0.10), v(0.62, 2.12, 0.16), v(0.62, 2.12, DEEP + 0.10), v(0.62, 1.96, DEEP + 0.12)], 0.12), 0.032, 6, METAL);
    pipe(m, &bow(&[v(0.62, 1.96, DEEP + 0.12), v(0.66, 0.42, DEEP + 0.16), v(0.50, 0.42, DEEP + 0.20), v(0.46, 1.25, DEEP + 0.14)], 0.22), 0.028, 6, RUBBER);
}

/// What one pays, on a pylon with a ball that never left the tee. Nobody has ever seen the last price come down.
fn pylon(m: &mut Shape) {
    let deep = meet::PRICES.half_length;
    let (w, neck, head) = (meet::PRICES.half_width, 0.86, 1.95);
    let (foot, shoulder) = (3.45, 7.35);
    slab(m, Vec3::ZERO, (w * 2.0, deep * 2.0), 0.9, Corner::Round(0.12), 0.06, (PLUM, PLUM));
    // From the foot over the waist to the head, and round at its top.
    let mut side: Vec<Vec2> = (0..=8).map(|i| i as f32 / 8.0).map(|t| Vec2::new(mix(1.08, neck, (t * FRAC_PI_2).sin()), mix(0.9, foot - 0.85, t))).collect();
    side.extend(arc((head - 0.75, foot + 0.75), 0.75, -FRAC_PI_2 * 0.72, 0.0, 5));
    side.extend(arc((head - 0.5, shoulder - 0.5), 0.5, 0.0, FRAC_PI_2, 5));
    let mut whole = side.clone();
    whole.extend(side.iter().rev().map(|p| Vec2::new(-p.x, p.y)));
    let thick = deep - 0.05;
    plate(m, &[whole], (-thick, thick), (TANGERINE, RUST), true);
    // The ball is sunk into it.
    let c = Vec3::Y * (shoulder + 0.56);
    ball(m, c, 0.86, 0.52);
    for turn in [0.0, PI] {
        let mut face = Shape::new();
        signs::board(&mut face, v(0.0, 5.42, thick + 0.05), (3.46, 3.56), Corner::Round(0.28), (0.1, 0.07), CREAM, NIGHT);
        let z = thick + 0.09;
        face.glowing();
        write(&mut face, Face::Block, "LONG DRIVE", v(0.0, 6.74, z), 0.80, 3.0, CREAM);
        for (i, (name, price)) in [("PAR", "3.99"), ("BIRDIE", "4.59"), ("EAGLE", "9.99")].into_iter().enumerate() {
            let y = 5.86 - i as f32 * 0.90;
            write(&mut face, Face::Block, name, v(-0.80, y, z), 0.54, 1.45, 0xE9D2B4);
            write(&mut face, Face::Block, price, v(0.76, y, z), 0.96, 1.62, if i == 2 { AMBER } else { 0xFFF3D6 });
        }
        face.lit();
        for i in 0..3 {
            face.cube(v(0.0, 6.30 - i as f32 * 0.90, thick + 0.06), v(3.1, 0.045, 0.05), METAL);
        }
        m.add(&face, Transform::from_rotation(Quat::from_rotation_y(turn)));
    }
}

/// A golf ball, flat enough to be part of the pylon, with few large dimples on both sides.
fn ball(m: &mut Shape, c: Vec3, r: f32, deep: f32) {
    let from = m.count();
    m.sphere(c, v(r, r, deep), (12, 24), |_, _| CREAM);
    m.bend(from, |p| (p - c) / v(r * r, r * r, deep * deep));
    let mut around = vec![(0.0, 0.0)];
    around.extend((0..6).map(|i| (0.40, i as f32 / 6.0 * TAU + 0.52)));
    around.extend((0..11).map(|i| (0.77, i as f32 / 11.0 * TAU + 0.26)));
    for side in [-1.0f32, 1.0] {
        for &(out, a) in &around {
            let (x, y) = (a.cos() * out, a.sin() * out);
            let lift = |x: f32, y: f32| v(x * r, y * r, side * (deep * (1.0 - (x * x + y * y)).max(0.0).sqrt() + 0.012));
            let size = 0.135 * (1.0 - out * 0.3);
            let p = |k: usize| { let b = k as f32 / 9.0 * TAU * side; c + lift(x + b.cos() * size, y + b.sin() * size) };
            for k in 0..9 {
                m.tri(c + lift(x, y) - Vec3::Z * side * 0.004, p(k), p(k + 1), 0xC4B2C0);
            }
        }
    }
}
