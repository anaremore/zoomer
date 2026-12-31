//! The excavators of the quarry. The first one stands right beside the start, so it is made to be looked at.
//! It is drawn at `SIZE` times these numbers. Forward is -z, and the arm reaches that way.

use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::{CREAM, DARK, ORANGE, v};
use crate::{
    art::{Rgb, Shape, Surface},
    lettering::{Face, letters_in},
    people::{
        Slot, folk::folk, parts,
        rig::{self, Joint, Pose},
    },
    scene::CHROME,
    steel::{hazard, pin, slab},
};

/// How much larger than life they are.
pub const SIZE: f32 = 1.35;

const YELLOW: Rgb = 0xF6B62C;
const SHADE: Rgb = 0xD98F1F;
const STEEL: Rgb = 0x6E6A7C;
const PAD: Rgb = 0x544C6E;
const BLACK: Rgb = 0x241D36;

/// A hydraulic cylinder from pin to pin. `out` is how much of it is the bright rod.
fn ram(m: &mut Shape, a: Vec3, b: Vec3, radius: f32, out: f32) {
    let end = a.lerp(b, 1.0 - out);
    let way = (b - a).normalize();
    m.rod(end - way * 0.05, b, radius * 0.55, 8, CHROME);
    let mut it = Shape::new();
    let long = a.distance(end);
    it.lathe(Vec3::ZERO, &[(0.0, 0.0), (radius, 0.0), (radius, long - 0.16), (radius * 1.25, long - 0.16), (radius * 1.25, long), (0.0, long)], 10, |i| {
        if i < 2 { PAD } else { BLACK }
    });
    m.add(&it, Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::Y, way)));
    for p in [a, b] {
        pin(m, p, radius * 1.15, radius * 1.25, 8, STEEL);
    }
}

/// The part that stays where it is: two tracks, and what the rest turns on.
pub fn tracks() -> Shape {
    let mut m = Shape::new();
    // Two half rounds and what is between them.
    let (end, round) = (2.02, 0.56);
    let (straight, turn) = (end * 2.0, PI * round);
    let around = 2.0 * (straight + turn);
    let belt = |far: f32| -> (Vec3, f32) {
        let far = far.rem_euclid(around);
        if far < straight {
            (v(0.0, 0.08, -end + far), 0.0)
        } else if far < straight + turn {
            let a = (far - straight) / round;
            (v(0.0, 0.64 - a.cos() * round, end + a.sin() * round), -a)
        } else if far < 2.0 * straight + turn {
            (v(0.0, 1.2, end - (far - straight - turn)), PI)
        } else {
            let a = (far - 2.0 * straight - turn) / round;
            (v(0.0, 0.64 + a.cos() * round, -end - a.sin() * round), PI - a)
        }
    };
    let pads = 34;
    for side in [-1.0, 1.0] {
        let x = side * 1.7;
        for i in 0..pads {
            let (at, tilt) = belt(i as f32 * around / pads as f32);
            let mut pad = Shape::new();
            pad.cube(v(0.0, 0.03, 0.0), v(0.84, 0.09, around / pads as f32 * 0.8), PAD);
            // The ridge that digs in.
            pad.cube(v(0.0, -0.04, 0.0), v(0.80, 0.06, 0.07), STEEL);
            m.add(&pad, Transform::from_translation(at + Vec3::X * x).with_rotation(Quat::from_rotation_x(tilt)));
        }
        // The dark inside of the belt, and the frame that the wheels hang in.
        let n = 9;
        let ring = |r: f32| -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
            let p = |i: usize, up: f32| {
                let a = i as f32 / (n - 1) as f32 * PI;
                (0.64 + up * a.sin() * r, a.cos() * (end + r * 0.96))
            };
            ((0..n).map(|i| p(i, -1.0)).collect(), (0..n).map(|i| p(i, 1.0)).collect())
        };
        let (low, high) = ring(0.52);
        slab(&mut m, x, 0.30, &low, &high, BLACK);
        slab(&mut m, x, 0.38, &[(0.56, 1.5), (0.56, -1.5)], &[(0.86, 1.4), (0.86, -1.4)], SHADE);
        for i in 0..5 {
            pin(&mut m, v(x, 0.34, -1.4 + i as f32 * 0.7), 0.23, 0.39, 10, STEEL);
            pin(&mut m, v(x, 0.34, -1.4 + i as f32 * 0.7), 0.09, 0.42, 6, YELLOW);
        }
        for z in [-0.8, 0.8] {
            pin(&mut m, v(x, 1.0, z), 0.11, 0.38, 8, STEEL);
        }
        // An idler in front, and the sprocket that drives it at the back.
        pin(&mut m, v(x, 0.64, -end), 0.44, 0.36, 14, STEEL);
        pin(&mut m, v(x, 0.64, -end), 0.20, 0.41, 10, YELLOW);
        for i in 0..11 {
            let (sin, cos) = (i as f32 / 11.0 * TAU).sin_cos();
            pin(&mut m, v(x, 0.64 + sin * 0.42, end + cos * 0.42), 0.075, 0.345, 5, STEEL);
        }
        pin(&mut m, v(x, 0.64, end), 0.40, 0.36, 14, YELLOW);
        pin(&mut m, v(x, 0.64, end), 0.17, 0.42, 8, BLACK);
    }
    m.block((0.55, 1.12), (1.5, -1.0, 1.0), (1.35, -0.8, 0.8), PAD);
    m.column(v(0.0, 1.12, 0.0), 0.34, (1.15, 1.15), 20, BLACK);
    m.column(v(0.0, 1.20, 0.0), 0.12, (1.24, 1.24), 20, STEEL);
    m
}

/// Who sits in it, with both hands on the levers and a hard hat on.
fn operator(m: &mut Shape, seat: Vec3, seed: u32) {
    let mut who = folk(seed as usize);
    for (slot, key) in [(Slot::Hat, "hard_hat"), (Slot::Top, "hi_vis"), (Slot::Face, "handlebar"), (Slot::Glasses, "none")] {
        if let Some(i) = slot.parts().iter().position(|p| p.key == key) {
            who.wear_part(slot, i as u8);
        }
    }
    let frame = parts::frame(&who);
    let mut pose = Pose::default();
    let hips = frame.thigh + frame.shin + rig::ANKLE;
    for side in [-1.0, 1.0] {
        pose.leg(side, 1.35, 0.12, 1.25);
        pose.reach(&frame, side, v(side * 0.27, hips + 0.30, -0.42));
    }
    // Looks where the bucket is.
    pose.turn(Joint::Head, Quat::from_rotation_y(-0.25) * Quat::from_rotation_x(-0.12));
    m.add(rig::figure_near(&who, &pose).brighten(), Transform::from_translation(seat - Vec3::Y * hips));
}

/// A cab of glass on the left, beside the arm.
fn cab(m: &mut Shape) {
    let (left, right, front, back) = (-1.72, -0.42, -1.72, 0.42);
    let (floor, belt, roof) = (1.66, 2.42, 4.02);
    let (middle, half) = ((left + right) / 2.0, (right - left) / 2.0);
    m.surface(Surface::Paint);
    // Open at the top, so that one looks down past the edge onto a floor.
    m.tub(middle, (floor, belt), (half, front, back), (half, front, back), YELLOW);
    m.block_at(middle, (belt, roof - 0.1), (half - 0.02, back - 0.14, back), (half - 0.02, back - 0.14, back), YELLOW);
    m.block_at(middle, (roof - 0.06, roof + 0.1), (half + 0.06, front - 0.18, back + 0.05), (half - 0.06, front - 0.02, back - 0.06), YELLOW);
    m.lit();
    m.cube(v(middle, roof - 0.09, (front + back) / 2.0), v(half * 2.0 - 0.07, 0.06, back - front - 0.04), BLACK);
    // Behind and below the driver, in a shade of its own as seen through the windows.
    m.indoors();
    m.floor((left + 0.05, right - 0.05), (front + 0.05, back - 0.15), belt - 0.12, PAD);
    m.quad(v(left + 0.06, belt - 0.12, back - 0.15), v(right - 0.06, belt - 0.12, back - 0.15), v(right - 0.06, roof - 0.12, back - 0.15), v(left + 0.06, roof - 0.12, back - 0.15), 0x9FB4C4);
    m.block_at(middle, (belt - 0.12, belt + 0.12), (0.34, -0.55, 0.12), (0.32, -0.53, 0.12), BLACK);
    m.block_at(middle, (belt + 0.12, belt + 0.70), (0.32, 0.06, 0.22), (0.26, 0.16, 0.26), PAD);
    for side in [-1.0, 1.0] {
        m.rod(v(middle + side * 0.29, belt - 0.1, -0.80), v(middle + side * 0.27, belt + 0.42, -0.74), 0.03, 5, STEEL);
        m.sphere(v(middle + side * 0.27, belt + 0.45, -0.74), Vec3::splat(0.06), (4, 6), |_, _| ORANGE);
    }
    operator(m, v(middle, belt + 0.20, -0.22), 41);
    m.lit();
    // Posts, and rubber along the bottom of the glass.
    for x in [left + 0.05, right - 0.05] {
        m.rod(v(x, belt - 0.02, front + 0.05), v(x, roof - 0.05, front + 0.16), 0.05, 5, BLACK);
        m.rod(v(x, belt - 0.02, -0.52), v(x, roof - 0.05, -0.52), 0.035, 5, BLACK);
        m.cube(v(x, belt + 0.01, (front + back) / 2.0), v(0.11, 0.07, back - front - 0.02), BLACK);
    }
    m.cube(v(middle, belt + 0.01, front + 0.05), v(half * 2.0, 0.07, 0.11), BLACK);
    // Streaks of sky are all one sees of the glass.
    m.glowing();
    let pane = |y: f32| front + 0.03 + (y - belt) * 0.07;
    for (x, wide) in [(0.30, 0.16), (0.56, 0.06)] {
        let p = |y: f32, x: f32| v(left + 0.12 + x + (y - belt) * 0.22, y, pane(y));
        m.quad(p(3.0, x + wide), p(3.0, x), p(roof - 0.16, x), p(roof - 0.16, x + wide), 0xD8F1F5);
    }
    for (z, wide) in [(-1.10, 0.16), (-0.86, 0.06)] {
        let p = |y: f32, z: f32| v(left + 0.03, y, z - (y - belt) * 0.2);
        m.quad(p(2.9, z), p(2.9, z + wide), p(roof - 0.16, z + wide), p(roof - 0.16, z), 0xD8F1F5);
    }
    // Work lamps, and one that goes round.
    for x in [left + 0.22, right - 0.22] {
        m.cube(v(x, roof + 0.02, front - 0.20), v(0.24, 0.13, 0.05), 0xFFF6DC);
    }
    m.cube(v(left + 0.3, roof + 0.23, 0.1), v(0.17, 0.20, 0.17), ORANGE);
    m.lit();
    m.cube(v(left + 0.3, roof + 0.115, 0.1), v(0.24, 0.05, 0.24), BLACK);
    // The door on the outside: a seam, a handle, a step and a mirror.
    for z in [-1.52, 0.02] {
        m.cube(v(left - 0.004, (floor + belt) / 2.0, z), v(0.02, belt - floor - 0.14, 0.03), BLACK);
    }
    m.cube(v(left - 0.03, belt - 0.16, -0.16), v(0.05, 0.05, 0.2), CHROME);
    m.rod(v(left - 0.09, 2.0, -1.62), v(left - 0.09, 3.3, -1.55), 0.028, 5, BLACK);
    m.cube(v(left - 0.13, 1.5, -0.7), v(0.28, 0.06, 0.7), PAD);
    m.rod(v(left, 3.45, front + 0.05), v(left - 0.24, 3.45, front - 0.14), 0.02, 4, BLACK);
    m.cube(v(left - 0.26, 3.3, front - 0.14), v(0.2, 0.42, 0.06), BLACK);
    // The wiper.
    m.rod(v(middle + 0.1, belt + 0.06, front - 0.01), v(middle + 0.42, 3.05, front + 0.03), 0.018, 4, BLACK);
}

/// Boom, stick and bucket, held by cylinders that end on real pins.
fn arm(m: &mut Shape) {
    let x = 0.6;
    let at = |y: f32, z: f32| v(x, y, z);
    m.surface(Surface::Paint);
    slab(
        m,
        x,
        0.29,
        &[(2.15, -1.45), (4.45, -3.25), (6.10, -4.45), (6.38, -5.1), (6.30, -6.3), (6.18, -7.6)],
        &[(2.75, -1.05), (5.15, -2.65), (7.05, -3.95), (7.42, -4.9), (7.12, -6.2), (6.72, -7.65)],
        YELLOW,
    );
    slab(m, x, 0.22, &[(7.10, -6.85), (6.15, -7.15), (4.5, -7.95), (2.25, -8.62)], &[(7.40, -7.15), (6.65, -7.95), (4.5, -8.52), (2.42, -8.98)], YELLOW);
    m.lit();
    // Plates of thicker steel around the joints, darker so that they read from afar.
    for side in [-1.0, 1.0] {
        let x = x + side * 0.30;
        slab(m, x, 0.025, &[(5.98, -6.95), (5.98, -7.7)], &[(6.86, -6.95), (6.80, -7.8)], SHADE);
        slab(m, x, 0.025, &[(2.0, -1.0), (2.0, -1.5)], &[(2.85, -0.85), (2.95, -1.6)], SHADE);
        // Lugs for the cylinder of the stick.
        slab(m, x - side * 0.14, 0.04, &[(7.2, -4.6), (7.2, -5.3)], &[(7.95, -4.8), (7.95, -5.1)], SHADE);
    }
    for (y, z, r, half) in [(2.45, -1.25, 0.17, 0.36), (6.45, -7.42, 0.17, 0.37), (2.48, -8.80, 0.12, 0.30), (4.85, -2.98, 0.12, 0.52)] {
        pin(m, at(y, z), r, half, 12, STEEL);
        pin(m, at(y, z), r * 0.5, half + 0.02, 8, CREAM);
    }
    for side in [-1.0, 1.0] {
        ram(m, v(x + side * 0.44, 1.78, -1.72), v(x + side * 0.44, 4.85, -2.98), 0.13, 0.42);
    }
    ram(m, at(7.80, -4.95), at(7.42, -7.06), 0.13, 0.45);
    ram(m, at(6.05, -8.18), at(3.15, -9.25), 0.11, 0.35);
    pin(m, at(6.05, -8.18), 0.10, 0.18, 8, STEEL);
    slab(m, x, 0.10, &[(6.4, -7.75), (5.8, -8.05)], &[(6.25, -8.3), (5.9, -8.3)], SHADE);
    // The links that turn the bucket.
    for side in [-1.0, 1.0] {
        m.rod(v(x + side * 0.27, 3.15, -9.25), v(x + side * 0.27, 2.95, -8.68), 0.06, 5, STEEL);
        m.rod(v(x + side * 0.20, 3.15, -9.25), v(x + side * 0.20, 2.42, -9.28), 0.07, 5, STEEL);
    }
    pin(m, at(3.15, -9.25), 0.10, 0.34, 8, STEEL);
    // Hoses from the house over the boom, with a slack loop where it bends.
    for side in [-1.0, 1.0] {
        let x = x + side * 0.09;
        let way = [(2.9, -1.05), (5.22, -2.58), (7.14, -3.9), (7.52, -4.8), (7.24, -6.1), (6.98, -6.7), (7.05, -7.9), (6.2, -8.2)];
        for two in way.windows(2) {
            m.rod(v(x, two[0].0, two[0].1), v(x, two[1].0, two[1].1), 0.045, 5, BLACK);
        }
    }
    // A lamp under the bend, for digging before breakfast.
    m.cube(at(5.55, -4.32), v(0.30, 0.26, 0.2), BLACK);
    m.glowing().cube(at(5.52, -4.43), v(0.24, 0.19, 0.05), 0xFFF6DC).lit();

    // The bucket is a bent sheet with cheeks, open towards the machine.
    let out = [(2.62, -8.62), (2.50, -9.28), (2.05, -9.70), (1.45, -9.72), (0.98, -9.35), (0.80, -8.75)];
    let inn = [(2.50, -8.62), (2.38, -9.18), (1.98, -9.56), (1.50, -9.58), (1.10, -9.27), (0.92, -8.75)];
    slab(m, x, 0.72, &inn, &out, SHADE);
    for side in [-1.0, 1.0] {
        let mut low = inn.map(|(y, z)| (y, z + 0.02));
        low[1..5].iter_mut().for_each(|p| *p = (p.0.clamp(1.02, 2.40), -8.62));
        (low[0], low[5]) = ((2.50, -8.60), (0.92, -8.70));
        slab(m, x + side * 0.70, 0.035, &low, &out.map(|(y, z)| (y, z - 0.01)), YELLOW);
        for z in [-8.95, -9.35] {
            m.cube(v(x + side * 0.74, 1.62, z), v(0.03, 0.7, 0.09), SHADE);
        }
    }
    // Ears that hang on the pins, the cutting edge, and teeth.
    for side in [-1.0, 1.0] {
        slab(m, x + side * 0.27, 0.035, &[(2.40, -8.60), (2.40, -9.45)], &[(2.72, -8.66), (2.66, -9.30)], SHADE);
    }
    m.cube(at(0.84, -8.72), v(1.50, 0.12, 0.26), STEEL);
    for i in 0..5 {
        let x = x - 0.6 + i as f32 * 0.3;
        slab(m, x, 0.075, &[(0.76, -8.72), (0.70, -8.24)], &[(0.94, -8.72), (0.76, -8.24)], CREAM);
    }
    // What it has just dug up.
    m.blob(at(1.55, -9.02), v(0.60, 0.62, 0.46), 0.35, 3, 0xEED7A8);
}

/// And the part that turns, around the y axis.
pub fn house() -> Shape {
    let mut m = Shape::new();
    m.block((1.44, 1.66), (1.72, -1.78, 2.45), (1.72, -1.78, 2.45), BLACK);
    m.surface(Surface::Paint);
    // The engine, with a hood that slopes, and boxes on the right with the tank.
    slab(&mut m, 0.0, 1.68, &[(1.66, 2.2), (1.66, 0.52)], &[(2.86, 2.2), (2.98, 0.52)], YELLOW);
    slab(&mut m, 1.32, 0.38, &[(1.66, 0.52), (1.66, -1.7)], &[(2.62, 0.52), (2.32, -1.62)], YELLOW);
    // The weight at the back, round as seen from above and heavier below.
    let round = |w: f32, y: f32| -> Vec<Vec3> {
        let n = 12;
        let edge = (0..=n).map(|i| {
            let a = i as f32 / n as f32 * PI;
            let (sin, cos) = a.sin_cos();
            v(cos.signum() * cos.abs().powf(0.45) * w, y, 2.2 + sin.max(0.0).powf(0.6) * (w - 1.06))
        });
        edge.collect()
    };
    // From left to right as seen from behind, from the bottom up.
    let row = |w: f32, y: f32| -> Vec<Vec3> { round(w, y).into_iter().rev().collect() };
    m.skin(&[row(1.60, 1.46), row(1.76, 1.60), row(1.76, 2.70), row(1.64, 2.90)], |i, _| Some(if i == 0 { BLACK } else { YELLOW }));
    m.lit();
    let top = row(1.64, 2.90);
    for two in top.windows(2) {
        m.tri(v(0.0, 2.90, 2.2), two[0], two[1], SHADE);
        m.tri(v(0.0, 1.46, 2.2), v(two[1].x, 1.46, two[1].z), v(two[0].x, 1.46, two[0].z), BLACK);
    }
    // A step where it meets the hood, so that both read as pieces.
    m.cube(v(0.0, 2.2, 2.2), v(3.46, 1.52, 0.06), BLACK);
    hazard(&mut m, v(0.0, 1.86, 2.93), 0.0, (2.5, 0.34));
    let mut name = Shape::new();
    letters_in(&mut name, Face::Stencil, "DIVOT REPAIR", 0.50, DARK);
    m.add(&name, Transform::from_xyz(0.0, 2.38, 2.915));
    for side in [-1.0, 1.0] {
        let turn = Quat::from_rotation_y(side * FRAC_PI_2);
        // Grilles that breathe on both sides.
        m.cube(v(side * 1.69, 2.32, 1.36), v(0.05, 0.86, 1.22), BLACK);
        for i in 0..6 {
            slab(&mut m, side * 1.71, 0.03, &[(1.99 + i as f32 * 0.13, 1.90), (1.99 + i as f32 * 0.13, 0.82)], &[(2.05 + i as f32 * 0.13, 1.90), (2.05 + i as f32 * 0.13, 0.82)], SHADE);
        }
        // Red would read as a brake light.
        m.glowing().cube(v(side * 1.32, 2.62, 2.80), v(0.30, 0.13, 0.12), ORANGE).lit();
        let mut number = Shape::new();
        letters_in(&mut number, Face::Stencil, "18", 0.72, DARK);
        if side > 0.0 {
            m.add(&number, Transform::from_xyz(1.715, 2.06, -0.45).with_rotation(turn));
        }
    }
    // On the hood: exhaust, air intake and hatches.
    m.cube(v(-0.55, 2.94, 1.35), v(1.3, 0.09, 1.1), SHADE);
    for i in 0..4 {
        m.cube(v(-0.55, 3.00, 1.0 + i as f32 * 0.24), v(1.05, 0.05, 0.09), BLACK);
    }
    m.lathe(v(0.75, 2.86, 1.55), &[(0.20, 0.0), (0.20, 0.62), (0.10, 0.70), (0.10, 1.05)], 10, |i| if i < 2 { STEEL } else { CHROME });
    m.rod(v(0.75, 3.88, 1.55), v(0.75, 4.06, 1.72), 0.105, 10, CHROME);
    m.lathe(v(1.25, 2.88, 0.95), &[(0.12, 0.0), (0.12, 0.30), (0.21, 0.30), (0.21, 0.46), (0.0, 0.52)], 10, |_| BLACK);
    // Rails, so that nobody falls off while they fill it up.
    let rail = [v(1.62, 2.45, -1.5), v(1.62, 3.15, -1.45), v(1.62, 3.45, 0.45), v(1.62, 2.7, 0.45)];
    for two in rail.windows(2) {
        m.rod(two[0], two[1], 0.035, 5, BLACK);
    }
    m.rod(v(1.62, 2.55, -0.5), v(1.62, 3.29, -0.5), 0.03, 5, BLACK);
    m.lathe(v(1.25, 2.40, -1.1), &[(0.13, 0.0), (0.13, 0.12), (0.0, 0.13)], 10, |_| ORANGE);
    for i in 0..3 {
        m.cube(v(1.32, 1.82 + i as f32 * 0.2, -1.70), v(0.5, 0.05, 0.12), PAD);
    }
    cab(&mut m);
    arm(&mut m);
    m
}
