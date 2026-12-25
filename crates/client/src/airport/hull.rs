//! The Fat Shot: a cargo plane so large that the whole road goes in at its nose and out at its tail, s 1465 to 1700.
//!
//! It lies on its belly to be loaded. Its nose is tipped up, and somebody has painted eyes under the chin, so that it
//! looks at whoever drives into its mouth. The sun comes up while one is inside: see `light`. How high the road is
//! inside stands in `sim::airport::HULL`. Here `d` is meters behind its mouth.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::{airport::{HULL, RAMPS}, studio::{SIDES, floor}};

use super::{AMBER, BLUE, CREAM, DARK, EDGE_LAMP, Job, LAMP, LINE, MINT, ORANGE, PAINT, Paint, ROAD, STEEL, YELLOW, jet::round, job, paint, props::{self, SIGN}, rand, shows::Stagehand, slab, strip, there, turned, v, vehicles};
use crate::{
    art::{Rgb, Shape},
    crowd::{Seat, Way, beside},
    lettering::Face,
    signs::{Icon, hazard, write},
    track::at,
};

/// Plates of metal, with rails for the cargo.
pub const DECK: Paint = Paint { lane: [0x646E86, 0x5D677F], middle: [0x737D95, 0x6B758D], line: LINE, verge: 0x3F475C, barrier: [YELLOW, YELLOW] };

const LONG: f32 = HULL.to - HULL.from;
/// Half as wide and as high as it is outside, and as the hold is.
const OUTSIDE: (f32, f32) = (16.3, HULL.top);
const INSIDE: (f32, f32) = (15.4, 11.9);
/// How much of that the ribs take, and how far they are apart.
const RIB: f32 = 0.4;
const BAY: f32 = 10.0;
/// Its skin in the light, and where two sheets of it meet.
const SKIN: Rgb = CREAM;
const JOINT: Rgb = 0xDCCFB4;
const LINING: [Rgb; 2] = [0x9FD8C4, 0x93CDB9];
const LID: Rgb = 0xD9A21E;

/// The heights at which the skin is cut, as shares of the whole. The sides are nearly straight, and so is the roof.
const CUTS: [f32; 13] = [0.0, 0.26, 0.29, 0.44, 0.60, 0.72, 0.82, 0.89, 0.94, 0.97, 0.988, 0.997, 1.0];

/// An arch over the road from the right to the left, `d` behind the mouth. The higher `n`, the squarer.
fn arch((w, h): (f32, f32), n: f32, d: f32) -> Vec<Vec3> {
    let p = |i: usize, side: f32| {
        let y = CUTS[i];
        v(side * w * (1.0 - y.powf(n)).max(0.0).powf(1.0 / n), y * h, -d)
    };
    let last = CUTS.len() - 1;
    (0..=last).map(|i| p(i, 1.0)).chain((0..last).rev().map(|i| p(i, -1.0))).collect()
}

/// How far up a strip of an arch is, whichever side it is on.
fn up(j: usize) -> usize {
    j.min(2 * CUTS.len() - 3 - j)
}

/// A sheet from arch to arch, seen from below or from outside. `color` gets the number of the arch and how far up it is.
fn vault(m: &mut Shape, rows: &[Vec<Vec3>], outside: bool, color: impl Fn(usize, usize) -> Rgb) {
    let last = rows.len() - 1;
    if outside {
        let rows: Vec<Vec<Vec3>> = rows.iter().rev().cloned().collect();
        m.skin(&rows, |i, j| Some(color(last - 1 - i, up(j))));
    } else {
        m.skin(rows, |i, j| Some(color(i, up(j))));
    }
}

/// The flat ring between two arches with as many points, looking at whoever comes or after whoever leaves.
fn ring(m: &mut Shape, outer: &[Vec3], inner: &[Vec3], front: bool, color: impl Fn(usize) -> Rgb) {
    for j in 0..outer.len() - 1 {
        let c = color(j);
        if front {
            m.quad(outer[j], outer[j + 1], inner[j + 1], inner[j], c);
        } else {
            m.quad(inner[j], inner[j + 1], outer[j + 1], outer[j], c);
        }
    }
}

/// Moves something from the mouth of the plane to where it is in the world.
fn here(m: &Shape) -> Shape {
    let mut all = Shape::new();
    all.add(m, there(0.0, 0.0, HULL.from));
    all
}

pub fn build() -> Vec<Job> {
    vec![
        job(|| here(&skin(0.0, 70.0))),
        job(|| here(&skin(70.0, LONG))),
        job(|| here(&hold(0.0, 70.0))),
        job(|| here(&hold(70.0, LONG))),
        job(|| here(&face())),
        job(|| here(&wings())),
        job(|| here(&tail())),
        job(deck),
        job(ramp),
        job(before),
        job(behind),
    ]
}

// ------------------------------------------------------------------- Body

/// The outside of the body between two places, with its name on both sides.
fn skin(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    // A joint every ten meters.
    let mut cuts = vec![from];
    let mut d = from + 10.0;
    while d < to + 0.1 {
        cuts.extend([d - 0.28, d]);
        d += 10.0;
    }
    let rows: Vec<Vec<Vec3>> = cuts.iter().map(|&d| arch(OUTSIDE, 4.0, d)).collect();
    vault(&mut m, &rows, true, |i, up| match up {
        0 => BLUE,
        1 => YELLOW,
        _ if i % 2 == 1 => JOINT,
        _ => SKIN,
    });
    for side in [-1.0f32, 1.0] {
        let on = |y: f32, d: f32| Transform::from_xyz(side * (OUTSIDE.0 + 0.04), y, -d).with_rotation(Quat::from_rotation_y(side * FRAC_PI_2));
        let mut words = Shape::new();
        if from == 0.0 {
            // Half of the name on each half of the plane, the way it is read from that side.
            write(&mut words, Face::Fat, "THE FAT SHOT", Vec3::ZERO, 7.4, 44.0, BLUE);
            m.add(&words, on(9.6, 38.0));
            // A row of windows for whoever sits up there, and a door that nobody has stairs for.
            for i in 0..5 {
                let mut pane = Shape::new();
                pane.rod(Vec3::ZERO, v(0.0, 0.0, 0.05), 0.62, 12, JOINT);
                pane.surface(crate::art::Surface::Glass).rod(v(0.0, 0.0, 0.05), v(0.0, 0.0, 0.09), 0.44, 12, 0x2B4A78);
                m.add(&pane, on(12.6, 5.0 + i as f32 * 2.4).with_translation(v(side * 15.55, 12.6, -5.0 - i as f32 * 2.4)));
            }
        } else {
            write(&mut words, Face::Road, "HEAVY, AND A LITTLE SHORT", Vec3::ZERO, 2.8, 34.0, BLUE);
            m.add(&words, on(8.6, 122.0));
        }
        // What keeps it off the ground when it isn't being loaded.
        if from > 0.0 {
            continue;
        }
        let mut pod = Shape::new();
        let sides = 12;
        let rows: Vec<Vec<Vec3>> = [(50.0, 0.3), (52.5, 0.8), (56.0, 1.0), (92.0, 1.0), (97.0, 0.75), (101.0, 0.15)]
            .iter()
            .map(|&(d, k)| (0..=sides).map(|i| (i as f32 / sides as f32 * PI).sin_cos()).map(|(s, c)| v(side * (15.6 + 3.7 * k * s.powf(0.6)), 3.6 + c * 2.1 * k, -d)).collect())
            .collect();
        let rows: Vec<Vec<Vec3>> = if side > 0.0 { rows } else { rows.into_iter().rev().collect() };
        pod.skin(&rows, |_, j| Some(if (3..5).contains(&j) { YELLOW } else { BLUE }));
        for i in 0..14 {
            pod.wheel(v(side * 17.9, 1.2, -55.0 - i as f32 * 2.72), 1.2, 1.5, YELLOW);
        }
        m.add(&pod, Transform::IDENTITY);
    }
    m
}

/// The hold: lining, ribs, lamps along the roof, and cargo behind the barriers.
fn hold(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    m.indoors();
    let bays = ((to - from) / BAY).round() as usize;
    let rows: Vec<Vec<Vec3>> = (0..=bays * 2).map(|i| arch(INSIDE, 6.0, from + i as f32 * BAY / 2.0)).collect();
    vault(&mut m, &rows, false, |i, up| match up {
        0 => 0x2A5F9E,
        1 => YELLOW,
        2..=5 => LINING[i % 2],
        _ => [0xD8EDE0, 0xCDE4D6][i % 2],
    });
    for k in 0..=bays {
        let d = (from + k as f32 * BAY).clamp(0.0, LONG - 0.9);
        // One of those between the two halves is enough.
        if k == bays && to < LONG {
            break;
        }
        let small = (INSIDE.0 - RIB, INSIDE.1 - RIB);
        let (a, b) = (arch(small, 6.0, d), arch(small, 6.0, d + 0.9));
        // At both ends the frame around the opening is in their place.
        if d > 0.0 {
            ring(&mut m, &arch(INSIDE, 6.0, d), &a, true, |_| CREAM);
        }
        if d < LONG - 1.0 {
            ring(&mut m, &arch(INSIDE, 6.0, d + 0.9), &b, false, |_| CREAM);
        }
        vault(&mut m, &[a, b], false, |_, up| if up == 0 { BLUE } else { CREAM });
    }
    // Rails for the crane, and two rows of tubes.
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * 9.2, 11.0, -(from + to) / 2.0), v(0.5, 0.5, to - from), YELLOW);
        for k in 0..bays {
            let d = from + (k as f32 + 0.5) * BAY + 0.45;
            m.cube(v(side * 4.4, 11.68, -d), v(1.3, 0.24, 7.0), DARK);
            m.glowing().cube(v(side * 4.4, 11.52, -d), v(0.8, 0.12, 6.6), LAMP).indoors();
        }
    }
    let mut cargo = Shape::new();
    for k in 0..bays {
        for (n, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let which = ((from / BAY) as usize + k) * 2 + n;
            let place = Transform::from_xyz(side * 14.42, 0.0, -(from + (k as f32 + 0.5) * BAY + 0.45)).with_rotation(Quat::from_rotation_y(-side * FRAC_PI_2));
            cargo.add(&load(which), place);
        }
    }
    m.add(&cargo, Transform::IDENTITY);
    // Rules of the house, over the cargo.
    let rules = [(20.0, 1.0, "NO SMOKING. NO SLICING."), (40.0, -1.0, "PLEASE STOW YOUR DRIVER"), (60.0, 1.0, "FASTEN YOUR HAT"), (80.0, -1.0, "SMILE, IT IS MORNING"), (110.0, 1.0, "MIND THE LIGHT")];
    for (d, side, says) in rules.into_iter().filter(|r| r.0 >= from && r.0 < to) {
        let mut words = Shape::new();
        words.indoors();
        write(&mut words, Face::Stencil, says, Vec3::ZERO, 1.5, 8.2, BLUE);
        m.add(&words, Transform::from_xyz(side * 15.12, 7.0, -(d + 5.45)).with_rotation(Quat::from_rotation_y(-side * FRAC_PI_2)));
    }
    m
}

/// How high the cargo stands.
const STEP: f32 = 0.9;

/// What people send by air, in one bay of the hold, no deeper than there is room. Its front looks at the road.
fn load(which: usize) -> Shape {
    let wood = [0xD9AE74, 0xCF9F63];
    let mut m = Shape::new();
    let deep = 1.35;
    // All of it stands on a step as high as the barrier, or that would hide half of what is written on it.
    m.cube(v(0.0, STEP / 2.0, 0.0), v(8.9, STEP, deep + 0.1), 0x3F475C).cube(v(0.0, STEP - 0.08, deep / 2.0 + 0.06), v(8.94, 0.2, 0.08), YELLOW);
    let mut stack = |list: &[(f32, f32, f32, f32, usize, &str)]| {
        for &(x, y, w, h, c, says) in list {
            let color = [wood[0], wood[1], CREAM, MINT, ORANGE][c];
            let mut it = props::crate_(v(w, h, deep), color, says);
            // As light as everything else in here.
            it = lit_within(it);
            m.add(&it, Transform::from_xyz(x, y + STEP, 0.0));
        }
    };
    match which % 9 {
        0 => stack(&[(-1.9, 0.0, 3.6, 2.6, 0, "GOLF BALLS\nONE MILLION"), (1.9, 0.0, 3.4, 2.2, 1, "GOLF BALLS\nTHE OTHERS"), (0.2, 2.6, 3.4, 1.9, 0, "TEES")]),
        1 => stack(&[(-1.6, 0.0, 4.2, 3.4, 1, "ONE\nPIANO"), (2.4, 0.0, 2.8, 2.6, 0, "THE STOOL")]),
        2 => stack(&[(0.0, 0.0, 7.4, 2.2, 0, "GIRAFFE, LYING DOWN"), (-2.0, 2.2, 2.6, 1.8, 2, "HAY")]),
        3 => stack(&[(-2.4, 0.0, 2.6, 2.6, 3, "DIVOTS"), (0.4, 0.0, 2.6, 2.6, 3, "DIVOTS"), (3.0, 0.0, 2.0, 2.0, 1, "GLUE"), (-1.0, 2.6, 2.6, 2.4, 3, "DIVOTS")]),
        4 => stack(&[(-0.6, 0.0, 6.0, 3.8, 1, "WATER HAZARD\nTHIS WAY UP")]),
        5 => stack(&[(-1.9, 0.0, 3.4, 2.4, 0, "LEFT GLOVES"), (1.9, 0.0, 3.4, 3.0, 2, "RIGHT\nEXCUSES"), (-1.9, 2.4, 3.0, 1.8, 1, "SOCKS")]),
        6 => stack(&[(0.0, 0.0, 5.6, 2.8, 0, "SAND\nFOR BUNKERS"), (0.8, 2.8, 3.2, 1.8, 0, "MORE SAND")]),
        7 => stack(&[(-1.7, 0.0, 3.6, 3.0, 4, "FRAGILE\nEGO"), (2.0, 0.0, 3.2, 2.2, 0, "MULLIGANS\nUSED")]),
        _ => stack(&[(-0.4, 0.0, 5.4, 2.6, 1, "19TH HOLE\nKEEP UPRIGHT"), (-0.4, 2.6, 2.4, 2.0, 2, "ICE")]),
    }
    m
}

/// The same thing in the light of the hold, which comes from everywhere.
fn lit_within(m: Shape) -> Shape {
    let mut all = Shape::new();
    for mut f in m.faces() {
        for c in &mut f.colors {
            if c[3] == 1.0 {
                c[3] = 0.85;
            }
        }
        all.put(&f);
    }
    all
}

// ------------------------------------------------------------------- Face

/// How long the nose is, how far it is tipped up, and around what.
const NOSE: f32 = 13.5;
const TIPPED: f32 = 1.42;
const HINGE: f32 = 16.2;

/// A ring of the nose while it is shut, that far in front of the mouth, clockwise from the right as seen by a driver.
fn nose(out: f32, thin: f32) -> Vec<Vec3> {
    let k = (1.0 - (out / NOSE).min(1.0).powf(2.3)).max(0.0).sqrt();
    let (n, sides) = (3.2, 32);
    let (low, high) = (0.7 + 3.4 * (1.0 - k), HULL.top - 5.5 * (1.0 - k));
    let (w, h, middle) = ((OUTSIDE.0 * k - thin).max(0.0), ((high - low) / 2.0 * k.max(0.02) - thin).max(0.0), (low + high) / 2.0);
    (0..=sides)
        .map(|i| {
            let (sin, cos) = ((i % sides) as f32 / sides as f32 * TAU).sin_cos();
            v(w * cos.signum() * cos.abs().powf(2.0 / n), middle - h * sin.signum() * sin.abs().powf(2.0 / n), out)
        })
        .collect()
}

/// Where the skin of the shut nose is below, that far to the right and in front of the mouth.
fn chin(x: f32, out: f32) -> Vec3 {
    let ring = nose(out, 0.0);
    let half = &ring[..=ring.len() / 2];
    let pair = half.windows(2).find(|w| w[0].x >= x && w[1].x <= x).unwrap_or(&half[7..9]);
    pair[0].lerp(pair[1], ((pair[0].x - x) / (pair[0].x - pair[1].x).max(1e-4)).clamp(0.0, 1.0))
}

/// Everything that looks at whoever comes: the frame of the mouth, and the nose tipped up over it.
fn face() -> Shape {
    let mut m = Shape::new();
    // The rim of the mouth, and what the nose locks into. It looks like teeth, and the crew knows.
    ring(&mut m, &arch(OUTSIDE, 4.0, 0.0), &arch((INSIDE.0 - RIB, INSIDE.1 - RIB), 6.0, 0.0), true, |j| if up(j) < 2 { BLUE } else { SKIN });
    for i in 0..9 {
        let x = -11.2 + i as f32 * 2.8;
        // Those in the corners sit a little lower, as the arch does.
        let y = 11.45 - (x / 13.0).abs().powi(6) * 0.5;
        m.block_at(x, (y - 0.95, y + 0.25), (0.42, 0.0, 0.5), (0.95, 0.0, 0.7), 0xFFFDF2);
    }
    let mut words = Shape::new();
    crate::signs::board(&mut words, Vec3::ZERO, (21.5, 3.9), crate::signs::Corner::Round(0.5), (0.5, 0.16), YELLOW, DARK);
    words.glowing();
    write(&mut words, Face::Fat, "THE FAT SHOT", v(0.0, 0.55, 0.06), 3.1, 19.6, 0xFFFDF2);
    write(&mut words, Face::Road, "HEAVY, AND A LITTLE SHORT", v(0.0, -1.28, 0.06), 1.05, 19.0, YELLOW);
    m.add(&words, Transform::from_xyz(0.0, 13.95, 0.65));
    // Hazard stripes on both posts, at the height of a driver.
    for side in [-1.0f32, 1.0] {
        let mut post = Shape::new();
        hazard(&mut post, Vec3::ZERO, (4.2, 1.1), (DARK, YELLOW));
        m.add(&post, Transform::from_xyz(side * 15.55, 2.3, 0.04).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    }

    let mut it = Shape::new();
    let steps = [0.0, 0.4, 2.5, 5.0, 7.5, 9.6, 11.3, 12.5, 13.2, NOSE];
    // Rings go clockwise, so a sheet from the tip to the back looks outwards.
    let rows: Vec<Vec<Vec3>> = steps.iter().rev().map(|&out| nose(out, 0.0)).collect();
    let rows_in: Vec<Vec<Vec3>> = steps[..8].iter().map(|&out| nose(out, 0.5)).collect();
    it.skin(&rows, |i, _| Some(if i == steps.len() - 2 { DARK } else { YELLOW }));
    it.indoors().skin(&rows_in, |i, _| Some(LINING[i % 2])).lit();
    let (a, b) = (nose(0.0, 0.0), nose(0.0, 0.5));
    for j in 0..a.len() - 1 {
        it.quad(a[j], b[j], b[j + 1], a[j + 1], DARK);
    }
    let hinge = v(0.0, HINGE, 0.0);
    m.add(&it, Transform::from_translation(hinge) * Transform::from_rotation(Quat::from_rotation_x(-TIPPED)) * Transform::from_translation(-hinge));
    let turn = |p: Vec3| hinge + Quat::from_rotation_x(-TIPPED) * (p - hinge);
    // The eyes are on the underside, which looks ahead now. They squint a little, and have seen many a swing.
    for side in [-1.0f32, 1.0] {
        let (x, out) = (side * 6.0, 6.4);
        let [at, right, higher] = [(x, out), (x + 0.5, out), (x, out + 0.5)].map(|(x, out)| turn(chin(x, out)));
        let way = ((right - at).cross(higher - at).normalize() + Vec3::Z * 1.2).normalize();
        m.add(&eye(-side), Transform::from_translation(at - way * 0.15).with_rotation(Quat::from_rotation_arc(Vec3::Z, way)));
    }
    // What holds it up.
    for side in [-1.0f32, 1.0] {
        let (low, high) = (v(side * 15.7, 9.0, 0.2), turn(v(side * 14.4, 6.0, 1.2)));
        m.rod(low, low.lerp(high, 0.55), 0.42, 8, DARK).rod(low.lerp(high, 0.5), high, 0.24, 8, 0xC9CFDA);
        m.cube(low, v(1.1, 1.3, 1.0), STEEL);
    }

    // Where the crew sits, on top, with a view of the sky and the underside of the nose.
    let rows: Vec<Vec<Vec3>> = [(3.0f32, 2.4f32, 17.3f32), (4.6, 5.0, 19.2), (7.4, 6.4, 21.4), (11.0, 6.8, 22.0), (20.0, 6.4, 21.6), (30.0, 4.4, 20.4), (38.0, 1.2, 18.0)]
        .iter()
        .map(|&(d, w, high)| (0..=16).map(|i| (i as f32 / 16.0 * PI).sin_cos()).map(|(s, c)| v(w * c.signum() * c.abs().powf(0.6), 16.2 + (high - 16.2) * s.powf(0.6), -d)).collect())
        .collect();
    let out: Vec<Vec<Vec3>> = rows.iter().rev().cloned().collect();
    m.skin(&out, |i, j| Some(match out.len() - 2 - i {
        1 if (3..13).contains(&j) && j != 8 => 0x2B4A78,
        2 if (2..5).contains(&j) || (11..14).contains(&j) => 0x2B4A78,
        0 => JOINT,
        _ => SKIN,
    }));
    m
}

/// One eye, looking along +z, a little to the side that `inwards` says and at whoever is down on the road.
fn eye(inwards: f32) -> Shape {
    const SIDES: usize = 24;
    let mut m = Shape::new();
    let (w, h, deep) = (3.9, 4.3, 1.5);
    let rows: Vec<Vec<Vec3>> = [(1.0f32, 0.0f32), (0.98, 0.35), (0.86, 0.72), (0.6, 0.93), (0.0, 1.0)]
        .iter()
        .map(|&(r, up)| (0..=SIDES).map(|i| ((i % SIDES) as f32 / SIDES as f32 * TAU).sin_cos()).map(|(s, c)| v(c * w * r, s * h * r, up * deep)).collect())
        .collect();
    m.skin(&rows, |_, _| Some(0xFFFDF2));
    // Flat, so that it can be read from far away.
    let mut round = |(x, y): (f32, f32), (w, h): (f32, f32), z: f32, color: Rgb| {
        let p = |i: usize| (i as f32 / SIDES as f32 * TAU).sin_cos();
        for i in 0..SIDES {
            let ((s, c), (t, d)) = (p(i), p(i + 1));
            m.tri(v(x, y, z), v(x + c * w, y + s * h, z), v(x + d * w, y + t * h, z), color);
        }
    };
    let look = (inwards * 0.95, -0.9);
    round(look, (2.35, 2.55), deep + 0.05, BLUE);
    round(look, (1.65, 1.85), deep + 0.12, DARK);
    round((look.0 - 0.75, look.1 + 0.85), (0.62, 0.68), deep + 0.19, 0xFFFDF2);
    // The lid, which hangs lower on the outside.
    let line = |x: f32| 1.25 + inwards * x * 0.13;
    let edge = |i: usize| -1.0 + 2.0 * i as f32 / 12.0;
    let rows: Vec<Vec<Vec3>> = (0..=5)
        .map(|k| {
            (0..=12)
                .map(|i| {
                    let x = edge(i);
                    let top = h * 1.06 * (1.0 - x * x).max(0.0).sqrt();
                    let low = line(x * w).min(top);
                    let t = k as f32 / 5.0;
                    let y = low + (top - low) * t;
                    let flat = (x * x + (y / (h * 1.06)).powi(2)).min(1.0);
                    v(x * w * 1.06, y, 0.1 + (deep + 0.45) * (1.0 - flat).powf(0.38))
                })
                .collect()
        })
        .collect();
    m.skin(&rows, |k, _| Some(if k == 0 { DARK } else { LID }));
    m
}

// ------------------------------------------------------------------ Wings

/// The front and back edge of the wing, its underside and how thick it is, so far from the middle.
fn wing(x: f32) -> (f32, f32, f32, f32) {
    let t = x / 55.0;
    let mix = |a: f32, b: f32| a + (b - a) * t;
    (mix(25.0, 53.0), mix(56.0, 63.0), mix(16.6, 14.2), mix(2.6, 0.7))
}

const ENGINES: [f32; 2] = [25.0, 40.0];

/// The back end of the engine that far out. Its mouth is 10.5 m ahead of that, before the wing.
fn engine(x: f32) -> Vec3 {
    let (front, _, y, _) = wing(x);
    v(x, y - 3.0, -front - 5.5)
}

/// Few and wide blades, seen from the front.
fn fan() -> Shape {
    let mut m = Shape::new();
    for k in 0..10 {
        let turn = Quat::from_rotation_z(k as f32 / 10.0 * TAU);
        let p = |a: f32, r: f32, z: f32| turn * v(a, r, 0.0) - Vec3::Z * z;
        m.quad(p(0.28, 0.8, 0.4), p(0.36, 2.3, 0.4), p(-0.34, 2.3, 0.0), p(-0.12, 0.8, 0.1), STEEL);
    }
    m
}

fn wings() -> Shape {
    let mut half = Shape::new();
    // Seen from its tip: under the leading edge, over it and on to the back. Upwards on this side is towards the back.
    let row = |x: f32| {
        let (a, b, y, t) = wing(x);
        let c = b - a;
        [(1.0, 0.45), (0.72, 0.9), (0.3, 1.0), (0.08, 0.82), (0.0, 0.45), (0.08, 0.12), (0.4, 0.0), (1.0, 0.45)].map(|(d, up)| v(x, y + t * up, -(a + c * d))).to_vec()
    };
    let stations = [0.0, 14.0, 26.0, 40.0, 50.0, 55.0];
    let rows: Vec<Vec<Vec3>> = stations.iter().map(|&x| row(x)).collect();
    half.skin(&rows, |i, j| Some(match (i, j) { (4, _) => ORANGE, (_, 3 | 4) => STEEL, _ => SKIN }));
    let tip = row(55.0);
    for i in 1..tip.len() - 2 {
        half.tri(tip[0], tip[i], tip[i + 1], ORANGE);
    }
    // Flaps, all the way down.
    for (x0, x1) in [(17.5, 27.0), (28.0, 41.0)] {
        let p = |x: f32, back: f32, down: f32| {
            let (_, b, y, t) = wing(x);
            v(x, y + t * 0.3 - down, -(b + back))
        };
        slab(&mut half, [p(x0, 4.0, 3.0), p(x1, 3.2, 2.5), p(x1, -0.8, 0.0), p(x0, -0.8, 0.0)], v(0.0, 0.35, -0.2), JOINT);
    }
    // Four engines as fat as the rest.
    for x in ENGINES {
        let (y, at, r) = (wing(x).2, engine(x), 3.2);
        let mut it = Shape::new();
        round(&mut it, Vec3::ZERO, &[(0.0, 0.2), (1.1, -0.9), (1.7, 0.6), (2.45, 2.4)], 14, |i| if i < 2 { STEEL } else { DARK });
        round(&mut it, Vec3::ZERO, &[(2.3, 1.4), (r, 4.6), (r + 0.1, 8.4), (r - 0.1, 10.0), (r - 0.55, 10.5), (r - 0.75, 9.6), (r - 0.8, 7.6), (0.0, 7.6)], 18, |i| match i { 0 | 1 => BLUE, 2 | 3 => YELLOW, _ => DARK });
        round(&mut it, Vec3::ZERO, &[(0.85, 7.7), (0.6, 8.7), (0.0, 9.4)], 10, |_| CREAM);
        // `round` goes backwards, and an engine looks where its plane does.
        half.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(PI)));
        slab(&mut half, [v(x + 0.35, y - 0.4, at.z + 8.0), v(x + 0.35, y - 0.4, at.z - 1.0), v(x + 0.35, y + 1.0, at.z - 1.0), v(x + 0.35, y + 0.9, at.z + 4.6)], Vec3::NEG_X * 0.7, SKIN);
    }
    half.mirrored();
    let mut m = half;
    // Where they meet over its back.
    let rows: Vec<Vec<Vec3>> = [(20.0f32, 0.2f32), (24.0, 0.7), (30.0, 1.0), (54.0, 1.0), (60.0, 0.6), (66.0, 0.1)]
        .iter()
        .map(|&(d, k)| (0..=12).map(|i| (i as f32 / 12.0 * PI).sin_cos()).map(|(s, c)| v((8.0 + 6.0 * k) * c.signum() * c.abs().powf(0.5), 15.9 + 4.0 * k * s.powf(0.5), -d)).collect())
        .collect();
    let rows: Vec<Vec<Vec3>> = rows.into_iter().rev().collect();
    m.skin(&rows, |_, _| Some(SKIN));
    m.glowing();
    for (x, color) in [(-55.1, AMBER), (55.1, EDGE_LAMP)] {
        m.sphere(v(x, 14.5, -55.0), Vec3::splat(0.4), (4, 6), |_, _| color);
    }
    m.lit();
    m
}

// ------------------------------------------------------------------- Tail

/// How far the tail goes on behind the hold.
const LID_LONG: f32 = 34.0;

fn tail() -> Shape {
    let mut m = Shape::new();
    ring(&mut m, &arch(OUTSIDE, 4.0, LONG), &arch((INSIDE.0 - RIB, INSIDE.1 - RIB), 6.0, LONG), false, |j| if up(j) < 2 { BLUE } else { SKIN });
    // Over the way out it goes on, thinner and thinner.
    let sides = 28;
    // It is the lid of the way out, raised so steeply that it is soon out of the way of the sun: so far behind the hold,
    // half as wide, and its lower and upper edge.
    let lid = |d: f32| -> Vec<Vec3> {
        let cuts = [(0.0, OUTSIDE.0, 12.0, 17.0), (6.0, 15.4, 14.0, 17.9), (12.0, 13.4, 15.8, 19.0), (18.0, 10.6, 17.3, 20.1), (25.0, 6.6, 18.8, 21.2), (31.0, 2.6, 20.2, 22.0), (LID_LONG, 0.4, 21.2, 21.9)];
        let i = cuts.windows(2).position(|w| d <= w[1].0).unwrap_or(cuts.len() - 2);
        let (a, b): ((f32, f32, f32, f32), (f32, f32, f32, f32)) = (cuts[i], cuts[i + 1]);
        let t = ((d - a.0) / (b.0 - a.0)).min(1.0);
        let (w, low, high) = (a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t, a.3 + (b.3 - a.3) * t);
        (0..=sides)
            .map(|i| ((i % sides) as f32 / sides as f32 * TAU).sin_cos())
            .map(|(s, c)| v(w * c.signum() * c.abs().powf(0.55), (low + high) / 2.0 - (high - low) / 2.0 * s.signum() * s.abs().powf(0.55), -LONG - d))
            .collect()
    };
    let steps = 22;
    let rows: Vec<Vec<Vec3>> = (0..=steps).map(|i| lid(LID_LONG * i as f32 / steps as f32)).collect();
    // From below it is lined as the hold is, with a rim that says where it ends.
    m.skin(&rows, |i, j| Some(match j { 0 | 13 => if i % 2 == 0 { DARK } else { YELLOW }, 1..=12 => LINING[i / 2 % 2], _ => SKIN }));
    for d in [4.0, 9.0, 14.0, 19.0, 24.0] {
        let (a, b) = (lid(d), lid(d + 0.9));
        let down = |p: Vec3| p - Vec3::Y * 0.4;
        for j in 1..13 {
            m.quad(down(a[j]), down(a[j + 1]), down(b[j + 1]), down(b[j]), CREAM);
            m.quad(down(a[j + 1]), down(a[j]), a[j], a[j + 1], CREAM).quad(down(b[j]), down(b[j + 1]), b[j + 1], b[j], CREAM);
        }
    }
    // What holds it up, as at the nose.
    for side in [-1.0f32, 1.0] {
        let (low, high) = (v(side * 14.6, 8.6, -LONG - 0.4), v(side * 11.4, 16.2, -LONG - 13.0));
        m.rod(low, low.lerp(high, 0.55), 0.42, 8, DARK).rod(low.lerp(high, 0.5), high, 0.24, 8, 0xC9CFDA);
        m.cube(low, v(1.1, 1.3, 1.0), STEEL);
    }

    // The fin, with what the plane is named after: a ball, and a lot of turf that flies much further.
    let (low, high) = (18.0, 34.0);
    let fin = |x: f32| [v(x, low, -138.0), v(x, low + 3.4, -169.0), v(x, high, -182.0), v(x, high, -167.0)];
    let thick = 0.9;
    slab(&mut m, fin(thick), Vec3::NEG_X * thick * 2.0, BLUE);
    for side in [-1.0f32, 1.0] {
        let mut badge = Shape::new();
        crate::signs::disk(&mut badge, v(0.0, 0.0, 0.0), 4.4, YELLOW);
        crate::signs::disk(&mut badge, v(1.6, 1.3, 0.04), 1.3, 0xFFFDF2);
        // The turf flies further than the ball does: grass on top, earth below, and the hole it left.
        crate::signs::sheet(&mut badge, v(0.0, -2.5, 0.05), (7.0, 0.8), crate::signs::Corner::Cut(0.2), 0x4F8A48);
        crate::signs::sheet(&mut badge, v(0.6, -2.4, 0.09), (1.9, 0.65), crate::signs::Corner::Cut(0.3), 0x8A5A3A);
        let mut turf = Shape::new();
        crate::signs::sheet(&mut turf, v(0.0, -0.4, 0.05), (2.9, 1.0), crate::signs::Corner::Cut(0.4), 0x8A5A3A);
        crate::signs::sheet(&mut turf, v(0.0, 0.3, 0.09), (3.1, 0.6), crate::signs::Corner::Cut(0.15), 0x4F8A48);
        badge.add(&turf, Transform::from_xyz(-1.6, 0.3, 0.0).with_rotation(Quat::from_rotation_z(0.45)));
        m.add(&badge, Transform::from_xyz(side * (thick + 0.03), 25.6, -162.0).with_rotation(Quat::from_rotation_y(side * FRAC_PI_2)));
    }
    let mut half = Shape::new();
    slab(&mut half, [v(0.0, high + 0.4, -164.0), v(19.0, high - 1.4, -178.0), v(19.0, high - 1.4, -184.0), v(0.0, high + 0.4, -183.0)], Vec3::NEG_Y * 0.9, SKIN);
    slab(&mut half, [v(16.0, high - 1.09, -175.8), v(19.05, high - 1.38, -178.0), v(19.05, high - 1.38, -184.05), v(16.0, high - 1.09, -183.9)], Vec3::NEG_Y * 0.95, ORANGE);
    // The two doors, swung out as far as they go. Nothing of them is over the road.
    let door = |d: f32, y: f32, k: f32| {
        let out = 15.9 + d * 0.42 + (y / 12.0 - 0.5).powi(2) * -2.2 + k;
        v(out, y, -(LONG + 0.4 + d))
    };
    let high = |d: f32| 12.2 - 0.045 * d * d.sqrt();
    let rows = |k: f32| -> Vec<Vec<Vec3>> { (0..=4).map(|i| i as f32 * 4.5).map(|d| (0..=6).map(|j| door(d, 0.7 + (high(d) - 0.7) * j as f32 / 6.0, k)).collect()).collect() };
    let (inner, outer) = (rows(0.0), rows(0.55));
    half.skin(&inner, |i, j| Some(if j == 0 { BLUE } else { LINING[i % 2] }));
    let back: Vec<Vec<Vec3>> = outer.iter().rev().cloned().collect();
    half.skin(&back, |_, j| Some(if j < 2 { BLUE } else if j == 2 { YELLOW } else { SKIN }));
    for i in 0..4 {
        let last = 6;
        half.quad(inner[i][last], outer[i][last], outer[i + 1][last], inner[i + 1][last], YELLOW);
        half.quad(outer[i][0], inner[i][0], inner[i + 1][0], outer[i + 1][0], DARK);
    }
    for j in 0..6 {
        half.quad(inner[4][j], inner[4][j + 1], outer[4][j + 1], outer[4][j], YELLOW);
        half.quad(outer[4][j], outer[4][j + 1], inner[4][j + 1], inner[4][j], YELLOW);
    }
    // Ribs inside, as in the hold.
    for d in [4.5, 9.0, 13.5] {
        let p = |y: f32, off: f32| door(d + off, y, -0.32);
        for j in 0..6 {
            let (a, b) = (0.7 + (high(d) - 0.9) * j as f32 / 6.0, 0.7 + (high(d) - 0.9) * (j + 1) as f32 / 6.0);
            half.quad(p(a, -0.3), p(a, 0.3), p(b, 0.3), p(b, -0.3), CREAM);
            let q = |y: f32, off: f32| door(d + off, y, 0.0);
            half.quad(q(a, -0.3), p(a, -0.3), p(b, -0.3), q(b, -0.3), CREAM);
        }
    }
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
    m
}

// ----------------------------------------------------------------- Ground

/// What is painted and let into the floor of the hold, and at both of its ends.
fn deck() -> Shape {
    let mut m = Shape::new();
    for (a, b) in [(HULL.from - 1.6, HULL.from - 0.2), (HULL.to + 0.2, HULL.to + 1.6)] {
        // A lip in yellow and black over the whole width, which one feels coming.
        let count = 20;
        for i in 0..count {
            let x = |k: f32| -13.0 + 26.0 * (i as f32 + k) / count as f32;
            let p = |x: f32, s: f32| at(ROAD, x.clamp(-13.0, 13.0), PAINT, s);
            m.quad(p(x(0.0), a), p(x(1.0), a), p(x(1.0), b), p(x(0.0), b), if i % 2 == 0 { DARK } else { YELLOW });
        }
    }
    // Rollers for the cargo between the lanes, and the joints of the plates.
    for k in 0..14 {
        let s = HULL.from + k as f32 * BAY;
        for side in [-1.0f32, 1.0] {
            // A dark groove with rollers across it. From further away they are too small, and it is only a groove.
            for x in [1.2, 2.6] {
                let on = |far: f32| if side > 0.0 { (x + far, x + 0.56 - far) } else { (-x - 0.56 + far, -x - far) };
                paint(&mut m, on(0.0), (s, s + BAY), 0x48526A);
                for i in 0..8 {
                    let s = s + (i as f32 + 0.5) * BAY / 8.0;
                    strip(&mut m, on(0.05), PAINT + 0.012, (s - 0.16, s + 0.16), STEEL);
                }
            }
            paint(&mut m, if side > 0.0 { (3.9, 10.95) } else { (-10.95, -3.9) }, (s, s + 0.16), 0x48526A);
        }
        // Lamps in the floor along the barriers, all the way to the light.
        for x in [-12.55, 12.55] {
            let place = there(x, 0.0, s + 5.0);
            m.add(Shape::new().glowing().cube(v(0.0, 0.05, 0.0), v(0.26, 0.1, 1.5), AMBER), place);
        }
    }
    // Which way is out, for whoever wonders.
    for s in [1520.0, 1575.0] {
        let p = |x: f32, ds: f32| at(ROAD, x, PAINT + 0.024, s + ds);
        m.quad(p(-1.0, 0.0), p(1.0, 0.0), p(1.0, 6.0), p(-1.0, 6.0), YELLOW);
        m.tri(p(-2.3, 6.0), p(2.3, 6.0), p(0.0, 10.0), YELLOW);
    }
    m
}

/// What the plane is loaded over, as the rules know it. Its sides are open, because trucks pass so close that nothing may
/// stand there.
fn ramp() -> Shape {
    let mut m = Shape::new();
    let (r, inner) = (&RAMPS[0], SIDES.0);
    let across = [-SIDES.1, -3.9, -3.3, -2.8, -inner, 0.0, inner, 2.8, 3.3, 3.9, SIDES.1];
    let steps = 14;
    let up = (0..=steps).map(|k| r.lip - r.long + r.long * k as f32 / steps as f32);
    let along: Vec<f32> = up.chain((1..=5).map(|k| r.lip + r.back * k as f32 / 5.0)).collect();
    for (n, w) in along.windows(2).enumerate() {
        for c in across.windows(2) {
            // Just above the road, which goes on underneath. Right at the lip it is the way up that counts.
            let p = |x: f32, s: f32| at(ROAD, x, floor(ROAD, x, s) + 0.02, s);
            let color = match () {
                _ if n >= steps => 0x59627A,
                _ if n == steps - 1 => ORANGE,
                _ if c[0].abs().min(c[1].abs()) >= inner => YELLOW,
                _ if n % 2 == 0 => 0xB8BAC4,
                _ => 0xA9ACBA,
            };
            m.quad(p(c[0], w[0]), p(c[1], w[0]), p(c[1], w[1]), p(c[0], w[1]), color);
        }
    }
    // Two arrows up it.
    for s in [1677.0, 1687.0] {
        for side in [-1.0f32, 1.0] {
            let p = |x: f32, ds: f32| at(ROAD, side * x, floor(ROAD, x, s + ds) + 0.04, s + ds);
            let [a, b, c, d] = [p(0.0, 2.2), p(0.0, 4.0), p(1.9, 1.8), p(1.9, 0.0)];
            if side > 0.0 { m.quad(a, d, c, b, DARK) } else { m.quad(a, b, c, d, DARK) };
        }
    }
    m
}

/// What stands in front of the plane, and beside it: they are still loading.
fn before() -> Shape {
    let mut m = Shape::new();
    for side in [-1.0f32, 1.0] {
        // Lamps that shine on its face.
        m.add(&props::mast(15.0), turned(side * 30.0, 0.0, 1452.0, -side * 0.5 + PI));
        for i in 0..5 {
            m.add(&props::cone(), there(side * (15.2 + i as f32 * 1.1), 0.0, 1470.0 + i as f32 * 3.4));
        }
        for i in 0..3 {
            let color = [MINT, CREAM, ORANGE, BLUE][(i + (side > 0.0) as usize) % 4];
            m.add(&props::container(color), turned(side * (22.0 + i as f32 * 3.7), 0.0, 1482.0 + i as f32 * 1.2, 0.15 * side));
        }
        m.add(&props::container(CREAM), turned(side * 23.6, 2.65, 1482.6, 0.1));
        m.add(&props::train(3, 5 + side as i32), turned(side * 21.5, 0.0, 1507.0, if side > 0.0 { 0.12 } else { PI + 0.1 }));
        // Chocks, in case it changes its mind.
        for d in [52.0, 92.5] {
            m.add(Shape::new().block((0.0, 0.8), (1.0, -0.8, 0.8), (1.0, -0.15, 0.15), YELLOW), there(side * 18.0, 0.0, HULL.from + d));
        }
    }
    // Steps up to nowhere in particular, and a truck that fills it up.
    m.add(&vehicles::tanker(CREAM, "HOT AIR"), turned(31.0, 0.0, 1560.0, 0.2));
    m.add(&vehicles::tanker(ORANGE, "SPARE AIR"), turned(-34.0, 0.0, 1552.0, PI - 0.25));
    m
}

/// What stands behind it in the morning: whatever has been let out so far, and where the rest has gone.
fn behind() -> Shape {
    let mut m = Shape::new();
    m.add(&props::standing(SIGN, 3.2, Icon::Ticket, "LOST LUGGAGE", "FOUND BY YOU"), turned(-25.5, 0.0, 1672.0, 0.22));
    for side in [-1.0f32, 1.0] {
        for i in 0..3 {
            let color = [ORANGE, CREAM, MINT, BLUE][(i * 2 + (side > 0.0) as usize) % 4];
            m.add(&props::container(color), turned(side * (28.0 + (i % 2) as f32 * 4.0), 0.0, 1640.0 + i as f32 * 4.4, side * (0.4 + rand(i as i32, 3) * 0.4)));
        }
        for i in 0..4 {
            m.add(&props::heap(9 + i, 5.0 + i as f32 * 0.5, 7 + i as i32 * 2 + side as i32), there(side * (18.4 + rand(i as i32, 8) * 3.0), 0.0, 1676.0 + i as f32 * 7.0));
        }
    }
    m.add(&props::train(4, 21), turned(25.0, 0.0, 1662.0, 0.35));
    m.add(&props::mast(15.0), turned(33.0, 0.0, 1690.0, -0.4));
    for i in 0..6 {
        m.add(&props::cone(), there(if i % 2 == 0 { -15.2 } else { 15.2 }, 0.0, 1640.0 + i as f32 * 8.0));
    }
    m
}

/// Those who load it, and those who have loaded it and look at what they have done.
pub fn crowd() -> Vec<Vec<Seat>> {
    let ways = [Way::Nod, Way::Any, Way::Call, Way::Film];
    vec![
        [-1.0f32, 1.0].into_iter().enumerate().flat_map(|(n, side)| {
            let mut all = vec![props::marshal(n, beside(ROAD, side * 15.4, 0.0, 1462.0, 1.1)), props::marshal(n + 2, beside(ROAD, side * 16.6, 0.0, 1478.0, 0.8))];
            all.extend((0..3).map(|i| Seat::new(props::crew(n * 3 + i + 1), beside(ROAD, side * (18.6 + i as f32 * 1.3), 0.0, 1475.0 + i as f32 * 1.6, 0.6), ways[(i + n) % 4])));
            all
        }).collect(),
        [-1.0f32, 1.0].into_iter().enumerate().flat_map(|(n, side)| {
            let mut all = vec![props::marshal(n + 4, beside(ROAD, side * 15.3, 0.0, 1664.0, 0.9))];
            all.extend((0..4).map(|i| Seat::new(props::crew(n * 4 + i), beside(ROAD, side * (15.4 + (i % 2) as f32 * 1.2), 0.0, 1650.0 + i as f32 * 1.9, 0.5), ways[(i + n * 2) % 4])));
            all
        }).collect(),
    ]
}

/// The wind turns the engines a little, and a lamp on its back says that they may start any minute. It never does.
pub fn liven(hand: &mut Stagehand) {
    hand.add(&fan(), 4, false, |i, beat| {
        let mut at = engine(ENGINES[i / 2]) + Vec3::Z * 8.1;
        at.x *= if i % 2 == 0 { 1.0 } else { -1.0 };
        there(0.0, 0.0, HULL.from) * Transform::from_translation(at).with_rotation(Quat::from_rotation_z(beat.now * 0.3 + i as f32))
    });
    let mut lamp = Shape::new();
    lamp.glowing().sphere(Vec3::ZERO, v(0.55, 0.45, 0.55), (5, 8), |_, _| AMBER);
    hand.add(&lamp, 2, false, |i, beat| {
        // On for one second and off for the next.
        let on = ((beat.tick % 480) as f32 + beat.part - 240.0 * i as f32).rem_euclid(480.0) < 240.0;
        there(0.0, [22.2, 34.9][i], HULL.from + [14.0, 176.0][i]).with_scale(Vec3::splat(if on { 1.0 } else { 0.0 }))
    });
}
