//! What wobbles on the dashboard. At most 0.2 m tall, standing on y = 0. They look to -z,
//! which is where the driver sits.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

use super::doll::{Cast, Doll, Feel, bone, root};
use crate::{
    art::{Rgb, Shape},
    lettering::letters,
    people::{
        Character, cast,
        parts,
        rig::{Joint, Pose},
    },
    scene::{ACCENT, DARK, TEAL},
};

const CREAM: Rgb = 0xFFF6E4;
const GRASS: Rgb = 0x5FA867;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn lump(m: &mut Shape, at: Vec3, radius: Vec3, color: Rgb) {
    m.blob(at, radius, 0.0, 0, color);
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The foot that is stuck to the dashboard.
fn puck(m: &mut Shape, radius: f32, side: Rgb, top: Rgb) {
    let edge = [(radius, 0.0), (radius, 0.009), (radius * 0.93, 0.013)];
    m.lathe(Vec3::ZERO, &edge, 16, |_| side);
    m.lathe(Vec3::ZERO, &[(radius * 0.93, 0.013), (0.0, 0.013)], 16, |_| top);
}

/// Leans the way its spring does, this much of it.
fn sway(f: &Feel, share: f32) -> Quat {
    Quat::from_rotation_z(-f.lean.x * share) * Quat::from_rotation_x(f.lean.y * share)
}

// -------------------------------------------------------------------- Hula

const FRUIT: Rgb = 0xF2B134;
const LEAF: Rgb = 0x3F9A5F;
const STRAW: Rgb = 0xE3C565;

/// A pineapple. It plays the ukulele and thinks nothing of it.
pub static HULA: Doll = Doll {
    bones: &[
        root(0.0, 0.0, 0.0, |m, _| {
            puck(m, 0.043, TEAL, STRAW);
            for side in [-1.0, 1.0] {
                m.rod(v(side * 0.012, 0.012, 0.0), v(side * 0.012, 0.05, 0.0), 0.0055, 6, 0xD9902A);
                lump(m, v(side * 0.013, 0.016, -0.006), v(0.008, 0.005, 0.013), 0xD9902A);
            }
        }),
        // 1: the skirt.
        bone(0, 0.0, 0.058, 0.0, |m, _| {
            for i in 0..18 {
                let a = i as f32 / 18.0 * TAU;
                let way = v(a.cos(), 0.0, a.sin());
                let across = v(-a.sin(), 0.0, a.cos()) * 0.0075;
                let (top, low) = (way * 0.024 + Vec3::Y * 0.006, way * 0.041 - Vec3::Y * (0.028 + (i % 3) as f32 * 0.003));
                let color = [STRAW, 0xC9A544, 0xF0DA8C][i % 3];
                m.quad(top + across, top - across, low - across, low + across, color);
                m.quad(top - across, top + across, low + across, low - across, color);
            }
            m.lathe(Vec3::ZERO, &[(0.025, 0.002), (0.027, 0.006), (0.025, 0.011)], 14, |_| 0xE0733C);
        }),
        // 2: the fruit, with its face.
        bone(1, 0.0, 0.008, 0.0, |m, _| {
            let skin = [(0.0, 0.0), (0.022, 0.002), (0.029, 0.018), (0.0295, 0.036), (0.025, 0.054), (0.013, 0.063), (0.0, 0.064)];
            m.lathe(Vec3::ZERO, &skin, 14, |_| FRUIT);
            for row in 0..4 {
                for i in 0..9 {
                    let a = (i as f32 + (row % 2) as f32 * 0.5) / 9.0 * TAU;
                    let y = 0.010 + row as f32 * 0.013;
                    let r = [0.0275, 0.0302, 0.0302, 0.0275][row];
                    // The face has none.
                    if a.sin() < -0.45 && row > 0 {
                        continue;
                    }
                    lump(m, v(a.cos() * r, y, a.sin() * r), Vec3::splat(0.0028), 0xC97F22);
                }
            }
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.0105, 0.041, -0.0265), v(0.0062, 0.0078, 0.004), CREAM);
                lump(m, v(side * 0.0100, 0.040, -0.0298), v(0.0030, 0.0042, 0.002), DARK);
                lump(m, v(side * 0.0175, 0.031, -0.0245), v(0.0042, 0.0026, 0.002), 0xE8743C);
            }
            lump(m, v(0.0, 0.0285, -0.0295), v(0.0070, 0.0036, 0.002), 0x5A2C38);
            m.cube(v(0.0, 0.0300, -0.0312), v(0.0095, 0.0018, 0.0012), CREAM);
            // A flower garland.
            for i in 0..12 {
                let a = i as f32 / 12.0 * TAU;
                let low = 0.016 + a.sin() * 0.006;
                lump(m, v(a.cos() * 0.0315, low, a.sin() * 0.0315), v(0.006, 0.005, 0.005), [CREAM, 0xF58B3C, 0x8E7BD0][i % 3]);
            }
        }),
        // 3: its leaves, which have a spring of their own.
        bone(2, 0.0, 0.060, 0.0, |m, _| {
            for (count, out, up, wide) in [(8, 0.030, 0.026, 0.0065), (6, 0.020, 0.042, 0.0065), (4, 0.007, 0.055, 0.006)] {
                for i in 0..count {
                    let a = (i as f32 + count as f32 * 0.13) / count as f32 * TAU;
                    let way = v(a.cos(), 0.0, a.sin());
                    let across = v(-a.sin(), 0.0, a.cos()) * wide;
                    let mid = way * out * 0.5 + Vec3::Y * up * 0.62;
                    let tip = way * out + Vec3::Y * up;
                    let color = if i % 2 == 0 { LEAF } else { 0x57B273 };
                    for (l, r) in [(-across, across), (across, -across)] {
                        m.quad(way * 0.005 + l, way * 0.005 + r, mid + r, mid + l, color);
                        m.tri(mid + l, mid + r, tip, color);
                    }
                }
            }
        }),
        // 4: the ukulele and the arm that holds it.
        bone(2, 0.0, 0.016, -0.034, |m, _| {
            let mut it = Shape::new();
            for (y, r) in [(0.0, 0.0125), (0.015, 0.0095)] {
                it.lathe(v(0.0, 0.0, -y), &[(0.0, -0.004), (r, -0.004), (r, 0.004), (0.0, 0.004)], 14, |_| 0x9A5630);
            }
            it.lathe(v(0.0, 0.0, -0.005), &[(0.0045, 0.0045), (0.0, 0.0045)], 10, |_| DARK);
            it.cube(v(0.0, 0.002, -0.037), v(0.005, 0.005, 0.034), 0x6B3A24);
            it.cube(v(0.0, 0.002, -0.057), v(0.009, 0.005, 0.010), 0x9A5630);
            it.cube(v(0.0, 0.0052, -0.028), v(0.0028, 0.0006, 0.052), CREAM);
            // Its strings to the front, its neck up to the left.
            let turn = Quat::from_rotation_z(0.42) * Quat::from_rotation_y(PI / 2.0) * Quat::from_rotation_x(0.0);
            m.add(&it, Transform::from_rotation(turn * Quat::from_rotation_z(-PI / 2.0)));
            m.rod(v(-0.028, 0.006, 0.020), v(-0.038, 0.002, 0.004), 0.0045, 6, 0xD9902A);
            m.rod(v(-0.038, 0.002, 0.004), v(-0.031, 0.013, -0.003), 0.0042, 6, 0xD9902A);
            lump(m, v(-0.031, 0.014, -0.004), Vec3::splat(0.0060), 0xD9902A);
        }),
        // 5: the hand that plays.
        bone(2, 0.028, 0.024, -0.010, |m, _| {
            m.rod(Vec3::ZERO, v(0.010, -0.010, -0.014), 0.0045, 6, 0xD9902A);
            m.rod(v(0.010, -0.010, -0.014), v(-0.018, -0.008, -0.029), 0.0042, 6, 0xD9902A);
            lump(m, v(-0.020, -0.008, -0.030), Vec3::splat(0.0060), 0xD9902A);
        }),
    ],
    pose: |f, j| {
        // Its hips go round in time, and the car does the rest.
        let slow = f.beat * PI;
        let (side, front) = (slow.sin(), (slow * 2.0).sin());
        let much = 0.16 + f.joy * 0.14;
        let lean = f.lean;
        j.turn(1, Quat::from_rotation_y(side * 0.5) * Quat::from_rotation_z(side * much - lean.x * 0.55) * Quat::from_rotation_x(front * 0.07 + lean.y * 0.55));
        j.shift(1, v(side * 0.007, 0.0, front * 0.003));
        // Above the hips it leans back the other way, as dancers do.
        j.turn(2, Quat::from_rotation_y(-side * 0.35) * Quat::from_rotation_z(-side * much * 1.7 - lean.x * 0.65) * Quat::from_rotation_x(lean.y * 0.65));
        j.turn(3, Quat::from_rotation_z(-lean.x * 0.7 + f.swing.x * 0.02 - side * 0.10) * Quat::from_rotation_x(lean.y * 0.7 - f.swing.y * 0.02));
        let strum = (f.beat * TAU * 2.0).sin() * 0.16 + f.joy * (f.t * 40.0).sin() * 0.15;
        j.turn(5, Quat::from_rotation_x(strum));
    },
};

// --------------------------------------------------------------------- Dog

const FUR: Rgb = 0xC98B52;
const EAR: Rgb = 0x7C4A2E;

pub static DOG: Doll = Doll {
    bones: &[
        root(0.0, 0.0, 0.0, |m, _| {
            puck(m, 0.045, 0x8E7BD0, 0x7565B8);
            // Lies down, front paws ahead.
            lump(m, v(0.0, 0.040, 0.014), v(0.030, 0.029, 0.036), FUR);
            lump(m, v(0.0, 0.040, -0.008), v(0.023, 0.028, 0.021), CREAM);
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.028, 0.026, 0.028), v(0.014, 0.016, 0.020), FUR);
                lump(m, v(side * 0.018, 0.019, -0.028), v(0.0095, 0.0080, 0.020), FUR);
                lump(m, v(side * 0.018, 0.0175, -0.044), v(0.0095, 0.0070, 0.0085), CREAM);
            }
            m.lathe(v(0.0, 0.062, -0.006), &[(0.019, 0.0), (0.021, 0.004), (0.019, 0.008)], 14, |_| TEAL);
            lump(m, v(0.0, 0.058, -0.028), v(0.006, 0.006, 0.003), ACCENT);
        }),
        // 1: the head hangs in its neck.
        bone(0, 0.0, 0.076, -0.010, |m, _| {
            lump(m, v(0.0, 0.028, 0.0), v(0.034, 0.031, 0.032), FUR);
            lump(m, v(0.0, 0.040, -0.010), v(0.010, 0.022, 0.025), CREAM);
            lump(m, v(0.0, 0.017, -0.030), v(0.020, 0.0145, 0.021), CREAM);
            lump(m, v(0.0, 0.0265, -0.048), v(0.0085, 0.0065, 0.0055), DARK);
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.0145, 0.036, -0.0265), v(0.0080, 0.0095, 0.006), CREAM);
                lump(m, v(side * 0.0135, 0.035, -0.0315), v(0.0046, 0.0062, 0.003), DARK);
                lump(m, v(side * 0.0120, 0.0375, -0.0342), Vec3::splat(0.0013), CREAM);
                m.rod(v(side * 0.008, 0.050, -0.029), v(side * 0.021, 0.047, -0.026), 0.0021, 5, EAR);
            }
            m.rod(v(0.0, 0.019, -0.050), v(0.0, 0.011, -0.049), 0.0010, 4, DARK);
        }),
        // 2, 3: ears, 4: tongue, 5: tail.
        bone(1, -0.028, 0.046, 0.0, |m, _| lump(m, v(-0.006, -0.018, 0.0), v(0.0075, 0.023, 0.014), EAR)),
        bone(1, 0.028, 0.046, 0.0, |m, _| lump(m, v(0.006, -0.018, 0.0), v(0.0075, 0.023, 0.014), EAR)),
        bone(1, 0.0, 0.009, -0.040, |m, _| lump(m, v(0.0, -0.005, -0.004), v(0.0065, 0.010, 0.0030), 0xE0806A)),
        bone(0, 0.0, 0.045, 0.047, |m, _| {
            m.rod(Vec3::ZERO, v(0.0, 0.018, 0.012), 0.0062, 7, FUR);
            lump(m, v(0.0, 0.021, 0.014), v(0.0072, 0.010, 0.0075), CREAM);
        }),
    ],
    pose: |f, j| {
        // Only its head: as if it agreed with everything.
        let lean = f.lean * 1.15;
        let yes = f.joy * (f.beat * TAU).sin() * 0.25;
        j.turn(1, Quat::from_rotation_y(lean.x * 0.35) * Quat::from_rotation_z(-lean.x * 0.75) * Quat::from_rotation_x(lean.y + yes));
        for (ear, side) in [(2, -1.0), (3, 1.0)] {
            let flap = (-f.swing.x * 0.05 + side * (f.swing.y.abs() * 0.05 + f.fear * 0.9)).clamp(-0.7, 1.3);
            let flap = if side < 0.0 { flap.min(0.25) } else { flap.max(-0.25) };
            j.turn(ear, Quat::from_rotation_z(flap + lean.x * 0.4) * Quat::from_rotation_x(-lean.y * 0.8));
        }
        j.turn(4, Quat::from_rotation_x(-lean.y * 0.6 + 0.10) * Quat::from_rotation_z(lean.x * 0.7));
        let pant = 1.0 + (f.t * 13.0).sin() * 0.10;
        j.size(4, v(1.0, pant * (0.75 + f.speed * 0.45), 1.0));
        j.turn(5, Quat::from_rotation_z((f.t * (7.0 + f.joy * 12.0)).sin() * (0.35 + f.joy * 0.5)));
    },
};

// ------------------------------------------------------------------ Golfer

/// Where a swing is after the ball was hit: back, through, and then watching it go.
fn swing(hit: f32) -> f32 {
    match hit {
        t if t < 0.22 => -ease(t / 0.22),
        t if t < 0.36 => -1.0 + ((t - 0.22) / 0.14).powi(2) * 2.15,
        t if t < 0.50 => 1.15 - ease((t - 0.36) / 0.14) * 0.15,
        t if t < 2.3 => 1.0,
        t => 1.0 - ease((t - 2.3) / 0.6),
    }
}

pub static GOLFER: Doll = Doll {
    bones: &[
        root(0.0, 0.0, 0.0, |m, _| {
            puck(m, 0.045, CREAM, GRASS);
            for side in [-1.0, 1.0] {
                m.rod(v(side * 0.015, 0.018, 0.0), v(side * 0.009, 0.060, 0.0), 0.0085, 8, 0xE5D3AC);
                m.rod(v(side * 0.0155, 0.016, 0.0), v(side * 0.013, 0.034, 0.0), 0.0066, 8, CREAM);
                lump(m, v(side * 0.017, 0.0165, -0.006), v(0.0085, 0.0055, 0.014), DARK);
            }
            lump(m, v(-0.026, 0.0165, -0.028), Vec3::splat(0.0042), CREAM);
        }),
        // 1: from the belt up.
        bone(0, 0.0, 0.060, 0.0, |m, _| {
            m.lathe(Vec3::ZERO, &[(0.0, -0.007), (0.017, -0.006), (0.019, 0.004), (0.0215, 0.020), (0.018, 0.034), (0.008, 0.040), (0.0, 0.041)], 12, |_| TEAL);
            for (x, y) in [(-0.009, 0.010), (0.009, 0.010), (0.0, 0.020), (-0.009, 0.030), (0.009, 0.030)] {
                let z = -(0.0205_f32.powi(2) - x * x).max(0.0).sqrt() - 0.0008;
                let r = 0.0055;
                m.quad(v(x, y - r, z), v(x - r, y, z), v(x, y + r, z), v(x + r, y, z), ACCENT);
            }
            m.lathe(Vec3::ZERO, &[(0.0200, -0.0045), (0.0200, 0.0005)], 12, |_| 0x6B3A24);
        }),
        // 2: a head that is much too big, on its spring.
        bone(1, 0.0, 0.043, 0.0, |m, _| {
            lump(m, v(0.0, 0.030, 0.0), v(0.031, 0.033, 0.030), 0xE0A878);
            lump(m, v(0.0, 0.026, -0.031), v(0.0072, 0.0062, 0.0075), 0xD08F62);
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.0115, 0.036, -0.0255), v(0.0062, 0.0074, 0.005), CREAM);
                lump(m, v(side * 0.0110, 0.0355, -0.0298), v(0.0032, 0.0044, 0.002), DARK);
                lump(m, v(side * 0.031, 0.028, 0.001), v(0.005, 0.008, 0.006), 0xE0A878);
                // Moustache and side whiskers.
                m.rod(v(side * 0.001, 0.0185, -0.0315), v(side * 0.0165, 0.0145, -0.0270), 0.0042, 6, 0xF0E4D0);
                lump(m, v(side * 0.0165, 0.0150, -0.0265), Vec3::splat(0.0040), 0xF0E4D0);
                lump(m, v(side * 0.027, 0.030, 0.006), v(0.006, 0.012, 0.011), 0xF0E4D0);
            }
            // A flat cap with a bobble, of course.
            m.lathe(v(0.0, 0.044, 0.002), &[(0.032, 0.0), (0.036, 0.006), (0.030, 0.015), (0.012, 0.020), (0.0, 0.020)], 14, |i| if i % 2 == 0 { 0xE0733C } else { 0xC95F2E });
            m.block((0.043, 0.048), (0.024, -0.045, -0.018), (0.026, -0.043, -0.018), 0xC95F2E);
            lump(m, v(0.0, 0.066, 0.002), Vec3::splat(0.0065), CREAM);
        }),
        // 3: arms and the club, swinging around the chest.
        bone(1, 0.0, 0.031, -0.004, |m, _| {
            let hands = v(0.0, -0.024, -0.026);
            for side in [-1.0, 1.0] {
                m.rod(v(side * 0.019, 0.0, 0.004), hands + v(side * 0.002, 0.0, 0.0), 0.0055, 7, TEAL);
            }
            lump(m, hands, Vec3::splat(0.0075), 0xE0A878);
            let head = v(0.0, -0.072, -0.036);
            m.rod(hands + v(0.0, 0.010, 0.002), head, 0.0018, 5, CREAM);
            m.rod(hands + v(0.0, 0.011, 0.002), hands - v(0.0, 0.006, 0.001), 0.0030, 6, DARK);
            m.cube(head + v(-0.004, 0.0, -0.002), v(0.015, 0.007, 0.009), 0x5A5470);
        }),
    ],
    pose: |f, j| {
        let s = swing(f.hit);
        let waggle = if f.hit > 3.0 { (f.t * 5.0).sin() * 0.05 * ((f.t * 0.6).sin() > 0.3) as i32 as f32 } else { 0.0 };
        let body = sway(f, 0.30);
        // Back to the right and through to the left. The club goes on up over the shoulder.
        j.turn(1, body * Quat::from_rotation_y(s * 0.85 + waggle * 0.5));
        let up = s.abs().powf(0.8);
        j.turn(3, Quat::from_rotation_z(-(s * 2.3 + waggle)) * Quat::from_rotation_x(up * 0.25));
        // The head stays on the ball, and then goes after it.
        let look = if f.hit < 0.42 { -s * 0.85 } else { s * 0.55 };
        let gaze = if f.hit < 0.36 { -0.25 } else { s * 0.30 };
        j.turn(2, sway(f, 0.95) * Quat::from_rotation_y(look) * Quat::from_rotation_x(gaze));
        j.shift(2, v(0.0, f.joy * (f.beat * TAU).sin().abs() * 0.006, 0.0));
    },
};

// -------------------------------------------------------------------- Goat

const WOOL: Rgb = 0xF4EBDD;
const HORN: Rgb = 0xB08B62;

/// Seconds that a scream lasts, for the sound as well.
pub const SCREAM: f32 = 0.95;

pub static GOAT: Doll = Doll {
    bones: &[
        root(0.0, 0.0, 0.0, |m, _| {
            puck(m, 0.045, 0x8A6FA8, GRASS);
            // On top of something, as always.
            m.blob(v(0.0, 0.018, 0.004), v(0.036, 0.022, 0.033), 0.25, 7, 0xA39BB8);
            for (x, z) in [(-0.013, -0.012), (0.013, -0.012), (-0.013, 0.020), (0.013, 0.020)] {
                m.rod(v(x * 0.8, 0.034, z * 0.7), v(x, 0.062, z), 0.0050, 6, WOOL);
                m.rod(v(x * 0.8, 0.032, z * 0.7), v(x * 0.82, 0.040, z * 0.73), 0.0056, 6, DARK);
            }
            m.blob(v(0.0, 0.072, 0.004), v(0.024, 0.021, 0.034), 0.10, 3, WOOL);
            lump(m, v(0.0, 0.088, 0.036), v(0.006, 0.010, 0.006), WOOL);
        }),
        // 1: neck and head.
        bone(0, 0.0, 0.082, -0.020, |m, _| {
            m.rod(v(0.0, -0.008, 0.006), v(0.0, 0.026, -0.006), 0.0125, 9, WOOL);
            lump(m, v(0.0, 0.042, -0.008), v(0.0215, 0.022, 0.022), WOOL);
            lump(m, v(0.0, 0.036, -0.030), v(0.0145, 0.0110, 0.018), WOOL);
            lump(m, v(0.0, 0.0405, -0.0465), v(0.0070, 0.0045, 0.0035), 0xD79A8A);
            for side in [-1.0, 1.0] {
                // Eyes that look at nothing in particular.
                lump(m, v(side * 0.0150, 0.050, -0.0215), v(0.0072, 0.0080, 0.0070), CREAM);
                lump(m, v(side * 0.0150, 0.050, -0.0215) + v(side * 0.0022, 0.0, -0.0058), v(0.0048, 0.0052, 0.0022), ACCENT);
                m.cube(v(side * 0.0175, 0.050, -0.0297), v(0.0070, 0.0022, 0.0012), DARK);
                m.rod(v(side * 0.009, 0.060, -0.004), v(side * 0.014, 0.076, 0.004), 0.0046, 7, HORN);
                m.rod(v(side * 0.014, 0.076, 0.004), v(side * 0.019, 0.083, 0.017), 0.0032, 7, HORN);
                lump(m, v(side * 0.014, 0.076, 0.004), Vec3::splat(0.0046), HORN);
            }
        }),
        // 2: the lower jaw with the beard, 3: tongue, 4, 5: ears.
        bone(1, 0.0, 0.030, -0.020, |m, _| {
            lump(m, v(0.0, -0.002, -0.013), v(0.0115, 0.0055, 0.0155), WOOL);
            lump(m, v(0.0, 0.0008, -0.013), v(0.0090, 0.0040, 0.0125), 0x7E3B44);
            m.lathe(v(0.0, -0.020, -0.019), &[(0.0, 0.0), (0.0040, 0.010), (0.0062, 0.017)], 7, |_| 0xDCCDB8);
        }),
        bone(2, 0.0, 0.003, -0.008, |m, _| lump(m, v(0.0, 0.001, -0.014), v(0.0060, 0.0024, 0.0150), 0xE0806A)),
        bone(1, -0.019, 0.050, -0.002, |m, _| lump(m, v(-0.012, -0.002, 0.0), v(0.014, 0.0045, 0.0070), 0xDCCDB8)),
        bone(1, 0.019, 0.050, -0.002, |m, _| lump(m, v(0.012, -0.002, 0.0), v(0.014, 0.0045, 0.0070), 0xDCCDB8)),
    ],
    pose: |f, j| {
        // Up at once, held with a tremble, and shut as if nothing had happened.
        let cry = ease(f.cry / 0.07) * (1.0 - ease((f.cry - SCREAM + 0.18) / 0.18));
        // Nods along, harder the faster it goes.
        let nod = (f.beat * TAU).sin() * (0.05 + f.speed.powi(2) * 0.38).max(f.joy * 0.3) * (1.0 - cry);
        j.turn(1, sway(f, 0.9) * Quat::from_rotation_x(-nod + cry * 0.62 + cry * (f.t * 70.0).sin() * 0.04));
        j.stretch(1, 1.0 + cry * 0.14);
        // Chews on something the rest of the time.
        let chew = (f.t * 5.5).sin().max(0.0) * 0.13;
        j.turn(2, Quat::from_rotation_x(-(cry * 0.95 + chew * (1.0 - cry))) * Quat::from_rotation_y((f.t * 5.5).cos() * 0.10));
        j.size(3, v(1.0, 1.0, 0.7 + cry * 0.75)).turn(3, Quat::from_rotation_x(cry * (0.25 + (f.t * 55.0).sin() * 0.16)));
        for (ear, side) in [(4, -1.0), (5, 1.0)] {
            j.turn(ear, Quat::from_rotation_z(side * (cry * 0.8 - 0.25 + f.speed * 0.2) - f.swing.x * 0.03) * Quat::from_rotation_y(side * f.speed * 0.5));
        }
    },
};

// -------------------------------------------------------------------- Flag

/// Counts how often its owner cut up traffic.
pub static FLAG: Doll = Doll {
    bones: &[
        root(0.0, 0.0, 0.0, |m, cast| {
            puck(m, 0.047, CREAM, GRASS);
            m.lathe(v(0.0, 0.011, 0.0), &[(0.042, 0.0), (0.036, 0.007), (0.022, 0.011), (0.0, 0.012)], 16, |i| [GRASS, 0x72BB76, 0x86CC83][i.min(2)]);
            m.lathe(v(0.0, 0.0235, 0.0), &[(0.0085, 0.0), (0.0, 0.0002)], 12, |_| DARK);
            // A small car for each of the first few.
            for i in 0..cast.cuts.min(5) {
                let a = -PI / 2.0 + (i as f32 - 2.0) * 0.55;
                let at = v(a.cos() * 0.033, 0.0225, a.sin() * 0.033);
                let color = [0xE0733C, 0x3FA7D6, 0xF2C14E, 0xB65FCF, 0xE8505B][i as usize];
                m.cube(at, v(0.0085, 0.0042, 0.0130), color);
                m.cube(at + v(0.0, 0.0036, 0.001), v(0.0070, 0.0036, 0.0065), CREAM);
            }
        }),
        bone(0, 0.0, 0.022, 0.0, |m, _| {
            m.rod(Vec3::ZERO, v(0.0, 0.066, 0.0), 0.0023, 7, CREAM);
        }),
        bone(1, 0.0, 0.066, 0.0, |m, _| {
            m.rod(Vec3::ZERO, v(0.0, 0.082, 0.0), 0.0023, 7, CREAM);
            lump(m, v(0.0, 0.085, 0.0), Vec3::splat(0.0050), ACCENT);
        }),
        // 3, 4: the cloth, in two pieces so that it can wave.
        bone(2, 0.0, 0.055, 0.0, |m, cast| {
            cloth(m, 0.0, 0.040, 0.026, 0.0235, 0xE0733C);
            let text = cast.cuts.min(99_999).to_string();
            let mut digits = Shape::new();
            // As large as it fits.
            let wide = letters(&mut Shape::new(), &text, 0.030, CREAM);
            letters(&mut digits, &text, 0.030 * (0.036 / wide.max(0.001)).min(1.0), CREAM);
            let (low, high) = digits.bounds();
            let middle = (low + high) / 2.0;
            for turn in [0.0, PI] {
                let turn = Quat::from_rotation_y(turn);
                let place = Transform::from_translation(v(-0.0215, 0.0, 0.0) + turn * v(-middle.x, -middle.y, 0.0022 - low.z)).with_rotation(turn);
                m.add(&digits, place);
            }
        }),
        bone(3, -0.040, 0.0, 0.0, |m, _| cloth(m, 0.0, 0.026, 0.0235, 0.010, 0xCF6330)),
    ],
    pose: |f, j| {
        j.turn(1, sway(f, 0.45)).turn(2, sway(f, 0.75));
        let wind = 0.12 + f.speed * 0.25;
        let wave = f.t * (4.0 + f.speed * 9.0);
        j.turn(3, Quat::from_rotation_y(wave.sin() * wind * 0.7 + f.joy * (f.t * 9.0).sin() * 0.5) * Quat::from_rotation_z(f.swing.x * 0.02));
        j.turn(4, Quat::from_rotation_y((wave - 1.2).sin() * wind * 1.7));
    },
};

/// Out to the left from the pole, so that it can be read by who sits behind it.
fn cloth(m: &mut Shape, from: f32, to: f32, half: f32, end: f32, color: Rgb) {
    let t = 0.0012;
    for (z, flip) in [(-t, false), (t, true)] {
        let c = [v(-from, -half, z), v(-to, -end, z), v(-to, end, z), v(-from, half, z)];
        if flip { m.quad(c[3], c[2], c[1], c[0], color) } else { m.quad(c[0], c[1], c[2], c[3], color) };
    }
}

// ------------------------------------------------------------------ People

const NECK: f32 = 0.088;

/// Everybody, from the neck down, made small. Without the right arm if it moves by itself.
fn body(m: &mut Shape, who: &Character, pose: &Pose, whole: bool) {
    let (frame, limbs) = parts::build(who);
    let places = pose.places(&frame);
    let neck = places[Joint::Head as usize].translation;
    let small = (NECK - 0.012) / neck.y;
    let down = Transform::from_xyz(-neck.x * small, 0.012, -neck.z * small).with_scale(Vec3::splat(small));
    for joint in Joint::ALL {
        let waves = matches!(joint, Joint::ArmR | Joint::ForearmR | Joint::HandR);
        if joint != Joint::Head && (whole || !waves) {
            m.add(&limbs[joint as usize], down * places[joint as usize]);
        }
    }
}

/// The right arm around its shoulder, up in the air.
fn waving(m: &mut Shape, who: &Character) {
    let (frame, limbs) = parts::build(who);
    let mut pose = Pose::default();
    pose.turn(Joint::ArmR, Quat::from_rotation_z(2.2)).turn(Joint::ForearmR, Quat::from_rotation_z(0.6));
    let places = pose.places(&frame);
    let small = (NECK - 0.012) / places[Joint::Head as usize].translation.y;
    let back = Transform::from_scale(Vec3::splat(small)) * Transform::from_translation(-places[Joint::ArmR as usize].translation);
    for joint in [Joint::ArmR, Joint::ForearmR, Joint::HandR] {
        m.add(&limbs[joint as usize], back * places[joint as usize]);
    }
}

/// And the head, which is not small at all.
fn head(m: &mut Shape, who: &Character) {
    let (_, limbs) = parts::build(who);
    let mut head = limbs[Joint::Head as usize].clone();
    crate::people::rig::still(who, &mut head);
    let top = head.bounds().1.y;
    if top > 0.50 {
        head.lower(0.37, 0.13 / (top - 0.37));
    }
    m.add(&head, Transform::from_xyz(0.0, 0.004, 0.0).with_scale(Vec3::splat(0.215)));
}

pub static MINI_ME: Doll = Doll {
    bones: &[
        root(0.0, 0.0, 0.0, |m, cast| {
            puck(m, 0.045, ACCENT, CREAM);
            let mut pose = Pose::default();
            // One hand on the hip.
            pose.arm(-1.0, -0.15, 0.85, 1.6);
            pose.leg(-1.0, 0.0, 0.16, 0.0).leg(1.0, 0.0, 0.16, 0.0);
            body(m, &cast.me, &pose, false);
        }),
        bone(0, 0.0, NECK, 0.0, |m, cast| head(m, &cast.me)),
        bone(0, 0.0125, NECK - 0.004, 0.0, |m, cast| waving(m, &cast.me)),
    ],
    pose: |f, j| {
        let up = (f.beat * PI).sin().abs();
        j.stretch(0, 1.0 + f.joy * (up - 0.4) * 0.16);
        j.turn(1, sway(f, 1.0) * Quat::from_rotation_z(f.joy * (f.beat * PI).sin() * 0.18));
        // Waves after a good shot, and does not stop at the finish.
        let wave = f.joy.max((1.0 - ease((f.hit - 1.2) / 0.4)) * ease(f.hit / 0.15));
        let rest = -1.75 * (1.0 - wave);
        j.turn(2, Quat::from_rotation_z(rest + wave * (f.t * 13.0).sin() * 0.35 + f.swing.x * 0.02));
    },
};

/// Whoever was beaten last, or somebody who looks as if they had been.
fn beaten(cast: &Cast) -> Character {
    cast.rival.unwrap_or_else(|| cast::look(if cast.me.voice == 0 { 4 } else { 0 }))
}

pub static RIVAL: Doll = Doll {
    bones: &[
        root(0.0, 0.0, 0.0, |m, cast| {
            puck(m, 0.045, 0x5B5B86, 0x7F86B0);
            // Standing in a puddle.
            m.lathe(v(0.004, 0.0132, -0.012), &[(0.026, 0.0), (0.0, 0.0006)], 14, |_| 0x9CC4DC);
            let mut pose = Pose::default();
            pose.crouch(0.22);
            pose.turn(Joint::Torso, Quat::from_rotation_x(-0.30));
            for side in [-1.0, 1.0] {
                pose.arm(side, 0.42, 0.03, 0.05);
            }
            body(m, &beaten(cast), &pose, true);
        }),
        // 1: a head that hangs.
        bone(0, 0.0, NECK - 0.002, 0.0, |m, cast| {
            head(m, &beaten(cast));
            for side in [-1.0, 1.0] {
                // Brows, and a mouth turned upside down.
                m.rod(v(side * 0.0045, 0.0655, -0.0335), v(side * 0.0165, 0.0605, -0.0315), 0.0019, 5, 0x3A2433);
                m.rod(v(0.0, 0.0310, -0.0325), v(side * 0.0068, 0.0268, -0.0315), 0.0017, 5, 0x5A2C38);
            }
        }),
        // 2: its very own weather.
        root(0.0, 0.205, 0.0, |m, _| {
            for (x, y, z, r) in [(0.0, 0.004, 0.0, 0.021), (-0.021, 0.0, 0.003, 0.016), (0.022, 0.001, 0.002, 0.017), (-0.009, 0.0, -0.011, 0.015), (0.011, -0.001, -0.010, 0.014)] {
                lump(m, v(x, y, z), v(r, r * 0.68, r * 0.85), 0x8C90B8);
            }
        }),
        // 3 to 7: rain, 8, 9: tears.
        root(-0.020, 0.0, -0.012, drop), root(0.016, 0.0, -0.022, drop), root(0.024, 0.0, 0.010, drop), root(-0.008, 0.0, 0.020, drop), root(-0.028, 0.0, 0.008, drop),
        bone(1, -0.0105, 0.043, -0.0345, drop), bone(1, 0.0105, 0.043, -0.0345, drop),
    ],
    pose: |f, j| {
        let sob = (f.t * 9.0).sin() * 0.03 * ((f.t * 0.9).sin() > 0.0) as i32 as f32;
        // Shakes its head at the finish: again.
        let no = f.joy * (f.t * 5.0).sin() * 0.45;
        j.turn(1, sway(f, 0.95) * Quat::from_rotation_y(no) * Quat::from_rotation_x(-0.20 + sob));
        // The cloud is late, but it always comes back.
        j.shift(2, v(-f.lean.x * 0.035 + (f.t * 1.3).sin() * 0.004, (f.t * 2.1).sin() * 0.003, f.lean.y * 0.03));
        j.stretch(2, 1.0 + (f.t * 3.0).sin() * 0.05);
        for i in 0..5 {
            let fall = (f.t * 1.7 + i as f32 * 0.37).fract();
            j.shift(3 + i, v(-f.lean.x * 0.035 * (1.0 - fall), 0.195 - fall * 0.180, 0.0));
            j.stretch(3 + i, 1.25);
        }
        for i in 0..2 {
            let run = (f.t * 0.55 + i as f32 * 0.5).fract();
            j.shift(8 + i, v(0.0, -run * 0.040, if run > 0.6 { 0.004 } else { 0.0 }));
            j.size(8 + i, Vec3::splat((run * 6.0).min(1.0) * 1.1));
        }
    },
};

fn drop(m: &mut Shape, _: &Cast) {
    lump(m, Vec3::ZERO, v(0.0021, 0.0036, 0.0021), 0x9CD3EE);
}

