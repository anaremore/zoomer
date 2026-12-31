//! Who stands on the roof. About 0.8 m tall, feet on y = 0, looking to -z. Beats run in
//! eights: a pattern, another one, and something to finish it off.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

use super::doll::{Cast, Doll, bone, root};
use crate::{
    art::{Rgb, Shape, Surface},
    scene::{ACCENT, DARK, TEAL},
};

const CREAM: Rgb = 0xFFF6E4;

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

/// 0 on the beat, 1 between two, with a snap down.
fn hop(beat: f32) -> f32 {
    (beat.fract() * PI).sin().max(0.0).powf(0.7)
}

/// Shut for a moment now and then, 1 is open.
fn blink(t: f32) -> f32 {
    let t = (t * 0.31).fract() / 0.31;
    if t < 0.12 { (t / 0.06 - 1.0).abs().max(0.08) } else { 1.0 }
}

/// A turn on the spot in the last beat of every eight.
fn spin(beat: f32) -> f32 {
    ease((beat.rem_euclid(8.0) - 7.0) / 0.95) * TAU
}

// ------------------------------------------------------------------ Hot dog

const SAUSAGE: Rgb = 0xBE5B36;
const BUN: Rgb = 0xE8B067;

pub static HOT_DOG: Doll = Doll {
    bones: &[
        // 0: the whole of it, from the hips.
        root(0.0, 0.17, 0.0, |m, _| {
            let sausage = [(0.0, 0.0), (0.07, 0.015), (0.115, 0.06), (0.128, 0.13), (0.128, 0.50), (0.118, 0.57), (0.075, 0.625), (0.0, 0.645)];
            m.surface(Surface::Paint).lathe(Vec3::ZERO, &sausage, 14, |_| SAUSAGE).lit();
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.105, 0.30, 0.045), v(0.098, 0.275, 0.135), BUN);
            }
            lump(m, v(0.0, 0.30, 0.10), v(0.13, 0.27, 0.095), BUN);
            // Mustard, from the chin down.
            let zig = |i: i32| v(if i % 2 == 0 { -0.055 } else { 0.055 }, 0.33 - i as f32 * 0.042, -0.122);
            for i in 0..6 {
                m.rod(zig(i), zig(i + 1), 0.017, 6, ACCENT);
                lump(m, zig(i), Vec3::splat(0.018), ACCENT);
            }
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.048, 0.505, -0.100), v(0.044, 0.056, 0.036), CREAM);
                lump(m, v(side * 0.044, 0.50, -0.131), v(0.019, 0.028, 0.012), DARK);
            }
        }),
        // 1, 2: legs, which stand on the roof whatever the rest does.
        root(-0.062, 0.20, 0.0, leg),
        root(0.062, 0.20, 0.0, leg),
        // 3, 4: upper arms, 5, 6: forearms with white gloves.
        bone(0, -0.185, 0.37, 0.0, arm),
        bone(0, 0.185, 0.37, 0.0, arm),
        bone(3, 0.0, -0.13, 0.0, glove),
        bone(4, 0.0, -0.13, 0.0, glove),
        // 7: the mouth, 8: eyebrows, 9: eyelids.
        bone(0, 0.0, 0.415, -0.125, |m, _| {
            lump(m, Vec3::ZERO, v(0.050, 0.022, 0.014), 0x4A2430);
            m.cube(v(0.0, 0.012, -0.010), v(0.062, 0.010, 0.010), CREAM);
        }),
        bone(0, 0.0, 0.575, -0.105, |m, _| {
            for side in [-1.0, 1.0] {
                m.rod(v(side * 0.018, -0.004, 0.0), v(side * 0.078, 0.012, 0.014), 0.010, 5, 0x5A2C20);
            }
        }),
        bone(0, 0.0, 0.56, -0.098, |m, _| {
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.048, -0.055, -0.003), v(0.048, 0.060, 0.041), 0xA64D2C);
            }
        }),
    ],
    pose: |f, j| {
        let bar = f.beat.rem_euclid(8.0);
        let calm = (1.0 - f.low) * (1.0 - f.fear * 0.8);
        let up = hop(f.beat);
        let sway = (f.beat * PI).sin();
        // Down on the roof in the wind, still wiggling.
        let nod = f.low * 1.05 + (0.05 - up * 0.07) * calm;
        j.turn(0, Quat::from_rotation_y((f.joy.max(calm) * spin(f.beat)) + sway * 0.35 * calm)
            * Quat::from_rotation_z(-f.lean.x - sway * 0.20 * calm - f.low * sway * 0.10)
            * Quat::from_rotation_x(-nod + f.lean.y));
        j.shift(0, v(sway * 0.045 * calm, -0.05 + up * 0.055 * calm + f.joy * up * 0.16 - f.low * 0.04, -f.low * 0.10));
        j.size(0, Vec3::new(1.0 - up * 0.03, 1.0 + (up - 0.5) * 0.10 * calm + f.fear * 0.08, 1.0 - up * 0.03));
        for (leg, side) in [(1, -1.0), (2, 1.0)] {
            // One foot at a time.
            let step = (f.beat * PI + if side > 0.0 { PI } else { 0.0 }).sin().max(0.0) * calm;
            let shake = if f.flying { (f.t * 23.0 + side).sin() * 0.9 } else { f.low * -0.5 };
            j.tilt(leg, -step * 0.5 + shake, side * -0.12).shift(leg, v(0.0, f.joy * up * 0.16 + step * 0.02, 0.0));
        }
        for (arm, fore, side) in [(3, 5, -1.0), (4, 6, 1.0)] {
            let other = if side > 0.0 { up } else { 1.0 - up };
            // Out and up in turns, then rolling, then both in the air.
            let (mut out, mut ahead, mut bend) = match bar {
                b if b < 4.0 => (0.7 + 1.5 * ease((sway * side + 1.0) / 2.0), 0.2, 0.7),
                b if b < 7.0 => {
                    let round = f.beat * TAU + if side > 0.0 { PI } else { 0.0 };
                    (0.35, 1.25 + round.sin() * 0.45, 1.3 + round.cos() * 0.35)
                }
                _ => (2.5, 0.0, 0.2),
            };
            let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
            (out, ahead, bend) = (mix(out, 0.25, f.low), mix(ahead, 2.5, f.low), mix(bend, 0.3, f.low));
            // Hands on the cheeks.
            (out, ahead, bend) = (mix(out, 0.75, f.fear), mix(ahead, 1.1, f.fear), mix(bend, 2.3, f.fear));
            if f.joy > 0.0 {
                (out, ahead, bend) = (mix(out, 2.4 + other * 0.4, f.joy), mix(ahead, 0.0, f.joy), mix(bend, 0.5 * other, f.joy));
            }
            if f.flying {
                (out, ahead, bend) = (1.6 + (f.t * 19.0 + side).sin(), (f.t * 17.0).cos(), 0.4);
            }
            j.turn(arm, Quat::from_rotation_z(side * (out + 0.1)) * Quat::from_rotation_x(ahead));
            j.turn(fore, Quat::from_rotation_x(bend));
        }
        let wide = f.fear.max(f.joy * 0.8).max(if f.flying { 1.0 } else { 0.0 });
        j.size(7, v(1.0 - f.fear * 0.35, 0.9 + wide * 2.0 + up * 0.35 * calm, 1.0));
        j.shift(8, v(0.0, f.fear * 0.03 + up * 0.010, 0.0));
        j.size(9, v(1.0, 1.0 - blink(f.t) * 0.92 * if f.fear > 0.3 { 1.08 } else { 1.0 }, 1.0));
    },
};

fn leg(m: &mut Shape, _: &Cast) {
    m.rod(v(0.0, -0.14, 0.0), v(0.0, 0.03, 0.0), 0.021, 7, 0x8E4227);
    m.rod(v(0.0, -0.14, 0.0), v(0.0, -0.105, 0.0), 0.028, 7, CREAM);
    lump(m, v(0.0, -0.165, -0.035), v(0.044, 0.034, 0.078), TEAL);
    m.cube(v(0.0, -0.19, -0.035), v(0.085, 0.020, 0.15), CREAM);
}

fn arm(m: &mut Shape, _: &Cast) {
    m.rod(v(0.0, 0.0, 0.0), v(0.0, -0.13, 0.0), 0.019, 7, 0x8E4227);
    lump(m, v(0.0, -0.13, 0.0), Vec3::splat(0.020), 0x8E4227);
}

fn glove(m: &mut Shape, _: &Cast) {
    m.rod(v(0.0, 0.0, 0.0), v(0.0, -0.10, 0.0), 0.018, 7, 0x8E4227);
    m.rod(v(0.0, -0.095, 0.0), v(0.0, -0.115, 0.0), 0.030, 8, CREAM);
    lump(m, v(0.0, -0.150, 0.0), v(0.042, 0.046, 0.036), CREAM);
    for i in [-1.0, 0.0, 1.0] {
        lump(m, v(i * 0.024, -0.190, 0.0), v(0.014, 0.028, 0.015), CREAM);
    }
    lump(m, v(0.0, -0.140, -0.040), v(0.014, 0.018, 0.026), CREAM);
}

// ------------------------------------------------------------------- T-rex

const HIDE: Rgb = 0x5FA05C;
const HIDE_DARK: Rgb = 0x3F7A4B;
const BELLY: Rgb = 0xF0E2A8;

pub static T_REX: Doll = Doll {
    bones: &[
        // 0: the body.
        root(0.0, 0.33, 0.03, |m, _| {
            lump(m, v(0.0, 0.05, 0.0), v(0.135, 0.185, 0.155), HIDE);
            lump(m, v(0.0, 0.035, -0.040), v(0.105, 0.152, 0.129), BELLY);
            lump(m, v(0.0, 0.19, -0.035), v(0.085, 0.11, 0.09), HIDE);
            for i in 0..3 {
                let y = 0.17 - i as f32 * 0.085;
                m.column(v(0.0, y, 0.125 + i as f32 * 0.014), 0.07, (0.034, 0.0), 4, HIDE_DARK);
            }
        }),
        // 1: the head, 2: the jaw.
        bone(0, 0.0, 0.275, -0.045, |m, _| {
            lump(m, v(0.0, 0.055, 0.0), v(0.112, 0.098, 0.125), HIDE);
            lump(m, v(0.0, 0.045, -0.135), v(0.092, 0.062, 0.135), HIDE);
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.034, 0.088, -0.238), v(0.013, 0.010, 0.014), HIDE_DARK);
                // What the sunglasses hide.
                lump(m, v(side * 0.062, 0.115, -0.070), v(0.040, 0.044, 0.040), CREAM);
                lump(m, v(side * 0.066, 0.115, -0.106), v(0.017, 0.022, 0.012), DARK);
                for i in 0..5 {
                    let z = -0.105 - i as f32 * 0.030;
                    let x = side * (0.080 - i as f32 * 0.007);
                    m.tri(v(x, 0.006, z + 0.012), v(x, 0.006, z - 0.012), v(x, -0.026, z), CREAM);
                    m.tri(v(x, 0.006, z - 0.012), v(x, 0.006, z + 0.012), v(x, -0.026, z), CREAM);
                }
            }
            m.column(v(0.0, 0.135, 0.05), 0.055, (0.034, 0.0), 4, HIDE_DARK);
        }),
        bone(1, 0.0, 0.0, -0.02, |m, _| {
            lump(m, v(0.0, -0.022, -0.105), v(0.080, 0.030, 0.130), HIDE);
            lump(m, v(0.0, -0.006, -0.110), v(0.064, 0.022, 0.108), 0x7E3B44);
        }),
        // 3, 4: arms, which are what they are.
        bone(0, -0.095, 0.155, -0.095, tiny),
        bone(0, 0.095, 0.155, -0.095, tiny),
        // 5, 6: legs.
        root(-0.105, 0.30, 0.03, haunch),
        root(0.105, 0.30, 0.03, haunch),
        // 7, 8, 9: the tail.
        bone(0, 0.0, -0.02, 0.10, |m, _| lump(m, v(0.0, 0.0, 0.075), v(0.088, 0.085, 0.13), HIDE)),
        bone(7, 0.0, 0.0, 0.150, |m, _| {
            lump(m, v(0.0, 0.0, 0.06), v(0.060, 0.058, 0.11), HIDE);
            m.column(v(0.0, 0.045, 0.03), 0.05, (0.026, 0.0), 4, HIDE_DARK);
        }),
        bone(8, 0.0, 0.0, 0.125, |m, _| lump(m, v(0.0, 0.0, 0.055), v(0.034, 0.032, 0.095), HIDE)),
        // 10: the sunglasses.
        bone(1, 0.0, 0.115, -0.085, |m, _| {
            for side in [-1.0, 1.0] {
                m.cube(v(side * 0.062, 0.0, -0.040), v(0.105, 0.066, 0.022), DARK);
                m.glowing().cube(v(side * 0.062, -0.002, -0.053), v(0.084, 0.044, 0.006), 0xF58B3C);
                m.cube(v(side * 0.072, 0.010, -0.057), v(0.026, 0.010, 0.004), CREAM).lit();
                m.cube(v(side * 0.112, 0.012, 0.030), v(0.012, 0.018, 0.14), DARK);
            }
            m.cube(v(0.0, 0.016, -0.040), v(0.04, 0.016, 0.020), DARK);
        }),
    ],
    pose: |f, j| {
        let bar = f.beat.rem_euclid(8.0);
        let calm = (1.0 - f.low * 0.8) * (1.0 - f.fear * 0.8);
        let up = hop(f.beat);
        let stomp = (f.beat * PI).sin();
        let turned = if bar >= 7.0 { spin(f.beat) } else { 0.0 };
        // Runs like the real ones: flat, head out, tail straight.
        let nod = f.low * 0.75 + 0.05 * up * calm;
        j.turn(0, Quat::from_rotation_y(turned * calm + stomp * 0.28 * calm)
            * Quat::from_rotation_z(-f.lean.x + stomp * 0.13 * calm)
            * Quat::from_rotation_x(-nod + f.lean.y));
        j.shift(0, v(-stomp * 0.03 * calm, up * 0.045 * calm - f.low * 0.10 + f.joy * up * 0.10 - f.fear * 0.05, 0.0));
        // Bangs its head, and roars when there is something to roar about.
        let bang = if bar < 4.0 { (1.0 - up) * 0.55 } else { up * 0.12 };
        let look = if (4.0..7.0).contains(&bar) { stomp * 0.6 } else { 0.0 };
        let roar = f.joy * ease((bar.rem_euclid(4.0) - 1.0) / 0.4) * (1.0 - ease((bar.rem_euclid(4.0) - 3.2) / 0.4));
        let shiver = f.fear * (f.t * 61.0).sin() * 0.06;
        j.turn(1, Quat::from_rotation_y(look * calm + shiver)
            * Quat::from_rotation_x(-bang * calm + f.low * 0.62 + roar * 0.55 - f.lean.y * 0.6));
        let open = (roar * 0.85).max(f.fear * 0.55).max(if f.flying { 0.8 } else { 0.0 }).max(up * 0.16 * calm);
        j.turn(2, Quat::from_rotation_x(-open));
        for (arm, side) in [(3, -1.0), (4, 1.0)] {
            // Does its best to clap.
            let clap = (f.beat * TAU).sin() * 0.55 * calm.max(f.joy);
            let wild = if f.flying || f.fear > 0.2 { (f.t * 37.0 + side).sin() * 0.7 } else { 0.0 };
            j.turn(arm, Quat::from_rotation_y(side * (0.15 + clap)) * Quat::from_rotation_x(0.75 + wild + roar * 0.5));
        }
        for (leg, side) in [(5, -1.0), (6, 1.0)] {
            let step = (stomp * side).max(0.0).powf(0.6) * calm.max(f.joy);
            let kick = if f.flying { (f.t * 21.0 + side * 1.6).sin() * 0.8 } else { 0.0 };
            j.tilt(leg, -step * 0.45 + kick, side * 0.06);
            j.shift(leg, v(0.0, step * 0.075 + f.joy * up * 0.10, f.low * 0.02));
            j.size(leg, v(1.0, 1.0 - (f.low * 0.28).max(f.fear * 0.12), 1.0));
        }
        // The tail comes after everything else.
        for (i, late) in [(7, 0.25), (8, 0.55), (9, 0.85)] {
            let wag = ((f.beat - late) * PI).sin() * 0.36 * calm;
            let wind = (f.t * 17.0 - late * 5.0).sin() * 0.12 * f.low;
            j.turn(i, Quat::from_rotation_y(wag + wind + f.lean.x * 0.7 - f.swing.x * 0.02)
                * Quat::from_rotation_x(-0.16 + f.low * 0.30 + f.fear * 0.35 + up * 0.10 * calm));
        }
        // They jump up when it is frightened, and slip down again.
        j.turn(10, Quat::from_rotation_x(f.fear * 0.75)).shift(10, v(0.0, f.fear * 0.085, 0.0));
    },
};

fn tiny(m: &mut Shape, _: &Cast) {
    m.rod(Vec3::ZERO, v(0.0, -0.062, 0.0), 0.021, 7, HIDE);
    lump(m, v(0.0, -0.062, 0.0), Vec3::splat(0.022), HIDE);
    m.rod(v(0.0, -0.062, 0.0), v(0.0, -0.075, -0.045), 0.015, 6, HIDE);
    for x in [-0.011, 0.011] {
        m.rod(v(x, -0.075, -0.045), v(x * 1.5, -0.088, -0.070), 0.007, 4, CREAM);
    }
}

fn haunch(m: &mut Shape, _: &Cast) {
    lump(m, v(0.0, -0.045, 0.0), v(0.066, 0.115, 0.098), HIDE);
    m.rod(v(0.0, -0.11, 0.02), v(0.0, -0.27, 0.015), 0.034, 7, HIDE);
    lump(m, v(0.0, -0.272, -0.035), v(0.055, 0.030, 0.085), HIDE_DARK);
    for x in [-0.034, 0.0, 0.034] {
        lump(m, v(x, -0.282, -0.110), v(0.013, 0.015, 0.024), CREAM);
    }
}

// ----------------------------------------------------------------- Penguin

const COAT: Rgb = 0x2A2850;
const BEAK: Rgb = 0xF5A22E;

/// The caddie: carries the bag, dances like nobody is watching, and lies down on its
/// belly as soon as the road gets fast.
pub static PENGUIN: Doll = Doll {
    bones: &[
        // 0: the body.
        root(0.0, 0.07, 0.0, |m, _| {
            let coat = [(0.0, -0.01), (0.105, 0.0), (0.165, 0.07), (0.178, 0.16), (0.160, 0.27), (0.118, 0.37), (0.085, 0.425), (0.0, 0.45)];
            m.lathe(Vec3::ZERO, &coat, 16, |_| COAT);
            lump(m, v(0.0, 0.16, -0.046), v(0.142, 0.170, 0.148), CREAM);
            // Dressed for the club house.
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.040, 0.365, -0.135), v(0.038, 0.027, 0.017), TEAL);
            }
            lump(m, v(0.0, 0.365, -0.142), v(0.014, 0.016, 0.016), ACCENT);
            for (y, z) in [(0.27, -0.165), (0.20, -0.190)] {
                lump(m, v(0.0, y, z), Vec3::splat(0.011), COAT);
            }
        }),
        // 1: the head, 2: the lower half of the beak.
        bone(0, 0.0, 0.42, -0.005, |m, _| {
            lump(m, v(0.0, 0.075, 0.0), v(0.118, 0.112, 0.114), COAT);
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.044, 0.070, -0.052), v(0.060, 0.072, 0.066), CREAM);
                lump(m, v(side * 0.048, 0.088, -0.112), v(0.018, 0.024, 0.012), DARK);
                lump(m, v(side * 0.043, 0.096, -0.122), v(0.006, 0.007, 0.004), CREAM);
            }
            lump(m, v(0.0, 0.055, -0.135), v(0.036, 0.018, 0.062), BEAK);
            // A golf visor.
            m.lathe(v(0.0, 0.115, 0.0), &[(0.121, 0.0), (0.112, 0.040)], 16, |_| ACCENT);
            m.block((0.112, 0.126), (0.085, -0.215, -0.085), (0.095, -0.205, -0.085), ACCENT);
        }),
        bone(1, 0.0, 0.042, -0.095, |m, _| lump(m, v(0.0, 0.0, -0.032), v(0.028, 0.012, 0.044), 0xD98420)),
        // 3, 4: flippers.
        bone(0, -0.150, 0.325, 0.0, |m, _| lump(m, v(-0.012, -0.115, 0.0), v(0.022, 0.130, 0.058), COAT)),
        bone(0, 0.150, 0.325, 0.0, |m, _| lump(m, v(0.012, -0.115, 0.0), v(0.022, 0.130, 0.058), COAT)),
        // 5, 6: feet.
        root(-0.075, 0.075, 0.0, webbed),
        root(0.075, 0.075, 0.0, webbed),
        // 7: the bag on its back.
        bone(0, 0.055, 0.17, 0.165, |m, _| {
            let mut bag = Shape::new();
            bag.lathe(v(0.0, -0.13, 0.0), &[(0.0, 0.0), (0.056, 0.0), (0.060, 0.05), (0.060, 0.24), (0.070, 0.27), (0.060, 0.265), (0.0, 0.25)], 12, |_| 0xE0733C);
            for y in [-0.05, 0.07] {
                bag.lathe(v(0.0, y, 0.0), &[(0.0635, 0.0), (0.0635, 0.02)], 12, |_| CREAM);
            }
            for (x, z, top) in [(-0.024, 0.0, 0.25), (0.020, 0.018, 0.29), (0.012, -0.024, 0.225)] {
                bag.rod(v(x, 0.10, z), v(x * 1.5, top, z * 1.5), 0.006, 5, 0xDCCDBE);
                bag.cube(v(x * 1.5 + 0.016, top, z * 1.5), v(0.052, 0.036, 0.028), DARK);
            }
            m.add(&bag, Transform::from_rotation(Quat::from_rotation_z(-0.28)));
        }),
        // 8: eyelids.
        bone(1, 0.0, 0.118, -0.100, |m, _| {
            for side in [-1.0, 1.0] {
                lump(m, v(side * 0.048, -0.028, -0.010), v(0.024, 0.032, 0.015), 0xDDD0C8);
            }
        }),
    ],
    pose: |f, j| {
        let bar = f.beat.rem_euclid(8.0);
        let slide = ease(f.low * 1.5);
        let calm = (1.0 - slide) * (1.0 - f.fear * 0.7);
        let up = hop(f.beat);
        let waddle = (f.beat * PI).sin();
        // Shuffles round in the second half, and flaps for take-off at the end of it.
        let turned = if bar >= 7.0 { spin(f.beat) } else { 0.0 };
        let wiggle = if bar >= 4.0 { (f.beat * TAU).sin() * 0.30 } else { 0.0 };
        let belly = f.joy * ease((f.beat.rem_euclid(16.0) - 8.0) * 2.0) * (1.0 - ease((f.beat.rem_euclid(16.0) - 14.0) * 2.0));
        let flat = slide.max(belly);
        j.turn(0, Quat::from_rotation_y((turned + wiggle) * calm + belly * f.beat * PI)
            * Quat::from_rotation_z(-f.lean.x * (1.0 - flat * 0.4) - waddle * 0.24 * calm)
            * Quat::from_rotation_x(-flat * 1.42 + f.lean.y * (1.0 - flat)));
        j.shift(0, v(0.0, up * 0.03 * calm + f.joy * up * 0.14 * (1.0 - belly) + flat * 0.10, flat * 0.20));
        j.size(0, Vec3::new(1.0 + (1.0 - up) * 0.04 * calm, 1.0 - (1.0 - up) * 0.07 * calm + f.fear * 0.06, 1.0));
        let shiver = f.fear * (f.t * 57.0).sin() * 0.07;
        j.turn(1, Quat::from_rotation_y(waddle * 0.30 * calm + shiver + f.lean.x * 0.8 * flat)
            * Quat::from_rotation_x(flat * 1.22 - up * 0.10 * calm + f.fear * 0.2));
        let open = f.fear.max(f.joy * up).max(if f.flying { 1.0 } else { 0.0 });
        j.turn(2, Quat::from_rotation_x(-open * 0.6));
        for (wing, side) in [(3, -1.0), (4, 1.0)] {
            let flap = if bar >= 6.0 { 1.0 + (f.beat * TAU * 2.0).sin() * 0.5 } else { 0.55 + waddle * side * 0.40 };
            let wild = (f.t * 34.0).sin() * 0.7;
            let mut out = flap * calm + slide * (0.35 + side * f.lean.x * 1.4) + f.joy * (0.8 + up * 0.8);
            if f.fear > 0.1 || f.flying {
                out += (1.2 + wild) * f.fear.max(if f.flying { 1.0 } else { 0.0 });
            }
            j.turn(wing, Quat::from_rotation_z(side * out.clamp(0.08, 2.6)) * Quat::from_rotation_x(-slide * 0.5));
        }
        for (foot, side) in [(5, -1.0), (6, 1.0)] {
            let step = (waddle * side).max(0.0) * calm.max(f.joy * (1.0 - belly));
            let paddle = (f.t * 15.0 + side * 1.57).sin();
            j.shift(foot, v(0.0, step * 0.05 + flat * 0.06 + f.joy * up * 0.14 * (1.0 - belly), flat * 0.30));
            j.tilt(foot, -step * 0.4 + flat * (1.7 + paddle * 0.25), 0.0);
            if f.flying {
                j.tilt(foot, paddle, 0.0);
            }
        }
        j.turn(7, Quat::from_rotation_z(waddle * 0.10 * calm + f.lean.x * 0.4) * Quat::from_rotation_x(up * 0.06));
        j.size(8, v(1.0, 1.0 - blink(f.t + 1.3) * 0.92, 1.0));
    },
};

fn webbed(m: &mut Shape, _: &Cast) {
    m.rod(v(0.0, 0.03, 0.0), v(0.0, -0.045, 0.0), 0.018, 6, BEAK);
    m.block((-0.075, -0.045), (0.056, -0.125, 0.030), (0.030, -0.070, 0.020), BEAK);
    for x in [-0.040, 0.0, 0.040] {
        lump(m, v(x, -0.062, -0.120), v(0.018, 0.014, 0.024), 0xD98420);
    }
}

