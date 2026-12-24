//! How people move when they are out of their cars. Every pose is a plain function of
//! where somebody is in what they are doing, and comes with where that puts their
//! whole body, since people who get hit by cars don't stay upright.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
use sim::{Act, Walker};

use super::{gestures::above, parts::Sole, rig::{ANKLE, Frame, Joint, Pose, idle}};

/// How far one step takes somebody who goes this fast, in meters.
pub fn step_length(pace: f32) -> f32 {
    0.55 + 0.115 * pace
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// How far a shin leans over the toes, in radians.
const ANKLE_BENDS: f32 = 0.45;

/// Walking and running. Every `PI` of `phase` is one step.
fn stride(phase: f32, pace: f32) -> Pose {
    let run = ((pace - 2.5) / 4.0).clamp(0.0, 1.0);
    let go = (pace / 1.6).clamp(0.0, 1.0);
    let far = mix(0.42, 0.88, run) * go;
    let mut pose = Pose::default();
    for side in [-1.0, 1.0] {
        let (swing, coming) = (phase + if side > 0.0 { PI } else { 0.0 }).sin_cos();
        // The knee folds while the foot comes forward through the air.
        let lift = coming.max(0.0) * mix(0.7, 1.7, run);
        let (forward, knee) = (swing * far + 0.16 * run * go, (0.08 + lift) * go);
        pose.leg(side, forward, 0.04, knee);
        // An ankle only bends so far. From there the heel comes up, or the shin would go through the shoe.
        if knee - forward > ANKLE_BENDS {
            pose.turn(if side < 0.0 { Joint::FootL } else { Joint::FootR }, Quat::from_rotation_x(ANKLE_BENDS));
        }
        pose.arm(side, -swing * far * 0.95, 0.12, mix(0.25, 1.45, run));
    }
    let twist = phase.sin() * 0.16 * go;
    let lean = Quat::from_rotation_x(-(0.03 + 0.2 * run) * go);
    pose.turn(Joint::Torso, Quat::from_rotation_y(twist) * lean);
    pose.turn(Joint::Head, Quat::from_rotation_y(-twist) * Quat::from_rotation_x(0.12 * run * go));
    // Both feet leave the ground in a run.
    pose.hips.y = bounce(phase, pace);
    pose
}

fn jump(rising: f32) -> Pose {
    let mut pose = Pose::default();
    let up = (rising / 5.0).clamp(-1.0, 1.0);
    pose.leg(-1.0, 0.9 + up * 0.3, 0.08, 1.3 + up * 0.3);
    pose.leg(1.0, -0.1 - up * 0.3, 0.08, 0.7 + up * 0.2);
    for side in [-1.0, 1.0] {
        pose.arm(side, 0.7 + up * 0.8, 0.75 - up * 0.2, 0.7);
    }
    pose.turn(Joint::Torso, Quat::from_rotation_x(-0.18));
    pose
}

/// Turns something that hangs down so that it points along `way`, with its front as far to `front` as goes.
pub fn hang(way: Vec3, front: Vec3) -> Quat {
    let down = way.normalize_or(Vec3::NEG_Y);
    let ahead = front.reject_from(down).normalize_or(Vec3::Y.reject_from(down).normalize_or(Vec3::NEG_Z));
    Quat::from_mat3(&Mat3::from_cols(down.cross(ahead), -down, -ahead))
}

/// Head over heels, all arms and legs.
fn flail(t: f32) -> Pose {
    let mut pose = Pose::default();
    for side in [-1.0, 1.0] {
        let beat = (t * 13.0 + side * 1.3).sin();
        pose.arm(side, 1.5 + beat * 1.2, 0.9 + beat * 0.4, 0.5);
        pose.leg(side, 0.5 - beat * 0.9, 0.35, 0.8 + beat * 0.5);
    }
    pose.turn(Joint::Torso, Quat::from_rotation_x((t * 9.0).sin() * 0.2));
    pose
}

/// Face down on the road, arms and legs everywhere.
fn sprawl() -> Pose {
    let mut pose = Pose::default();
    pose.arm(-1.0, 2.5, 0.7, 0.5).arm(1.0, 1.9, 1.0, 0.9);
    pose.leg(-1.0, 0.15, 0.35, 0.3).leg(1.0, 0.7, 0.45, 1.1);
    pose.turn(Joint::Head, Quat::from_rotation_y(0.7));
    pose
}

/// Reaches for the door, pulls, and ducks in. With somebody to throw out first, both
/// hands go in and come back with a driver.
fn enter(t: f32, robbing: bool) -> (Pose, Vec3) {
    let mut pose = Pose::default();
    let ducks = if robbing { 0.95 } else { 0.32 };
    if t < 0.32 {
        pose.arm(1.0, 1.35, 0.05, 0.25);
        pose.turn(Joint::Torso, Quat::from_rotation_x(-0.15));
        return (pose, Vec3::ZERO);
    }
    if t < ducks {
        // In with both hands, then a heave to the side.
        let heave = ((t - 0.45) / 0.3).clamp(0.0, 1.0);
        for side in [-1.0, 1.0] {
            pose.arm(side, 1.5 - heave * 0.3, 0.1, 0.1 + heave * 0.9);
            pose.leg(side, side * 0.25, 0.2, 0.25);
        }
        let turn = Quat::from_rotation_y(-1.0 * heave) * Quat::from_rotation_x(-0.55 + heave * 0.8);
        pose.turn(Joint::Torso, turn);
        return (pose, Vec3::NEG_Z * 0.12 * (1.0 - heave));
    }
    let into = ((t - ducks) / 0.32).clamp(0.0, 1.0);
    pose.crouch(0.5 * into);
    pose.leg(1.0, 0.4 + 0.9 * into, 0.1, 1.2 * into);
    pose.arm(-1.0, 1.6, 0.4, 0.3).arm(1.0, 1.1, 0.1, 0.5);
    pose.turn(Joint::Torso, Quat::from_rotation_x(-0.75 * into));
    (pose, Vec3::NEG_Z * 0.75 * into)
}

fn leave(t: f32) -> Pose {
    let left = 1.0 - (t / 0.45).clamp(0.0, 1.0);
    let mut pose = idle(0.0);
    pose.crouch(0.6 * left);
    pose.turn(Joint::Torso, Quat::from_rotation_x(-0.6 * left));
    pose.arm(-1.0, 0.9 * left, 0.2 + 0.7 * left, 0.4);
    pose
}

/// One straight from the shoulder, with the whole body behind it.
fn punch(t: f32) -> Pose {
    // Back, out, and slowly home again.
    let back = (1.0 - t / 0.07).clamp(0.0, 1.0) + ((t - 0.24) / 0.18).clamp(0.0, 1.0);
    let out = 1.0 - back.min(1.0);
    let mut pose = Pose::default();
    pose.crouch(0.12 + 0.12 * out);
    pose.arm(1.0, 0.7 + 0.95 * out, 0.12 - 0.05 * out, 2.1 * (1.0 - out));
    pose.arm(-1.0, 1.0, 0.2, 2.0);
    pose.turn(Joint::Torso, Quat::from_rotation_y(0.75 * out - 0.25) * Quat::from_rotation_x(-0.1 - 0.22 * out));
    pose.turn(Joint::Head, Quat::from_rotation_y(0.2 - 0.6 * out));
    pose.leg(-1.0, 0.45, 0.12, 0.3).leg(1.0, -0.35, 0.12, 0.35);
    pose
}

/// Bent over the bodywork with an arm that means business.
fn fix(t: f32) -> Pose {
    let mut pose = Pose::default();
    let blow = (t * 15.0).sin();
    pose.crouch(0.42);
    pose.turn(Joint::Torso, Quat::from_rotation_x(-0.55 + blow * 0.05));
    pose.arm(1.0, 1.5 + blow * 0.55, 0.05, 0.9 - blow * 0.35);
    pose.arm(-1.0, 1.25, 0.25, 0.35);
    pose.turn(Joint::Head, Quat::from_rotation_x(0.1));
    pose
}

/// A fist in the air for whoever is driving off.
pub fn shake_fist(t: f32) -> Pose {
    let mut pose = idle(t);
    let shake = (t * 17.0).sin();
    pose.arm(1.0, 2.35 + shake * 0.16, 0.2, 0.75 + shake * 0.3);
    pose.arm(-1.0, -0.2, 0.55, 1.5);
    pose.turn(Joint::Torso, Quat::from_rotation_x(-0.16 + shake * 0.03));
    pose.turn(Joint::Head, Quat::from_rotation_x(0.12) * Quat::from_rotation_y((t * 5.0).sin() * 0.12));
    let stamp = (t * 5.0).sin().max(0.0);
    pose.leg(-1.0, stamp * 0.5, 0.1, stamp * 0.9);
    pose
}

/// Both hands in the air. Whoever was only just let go rows with them, to stay on their feet.
pub fn panic(pose: &mut Pose, t: f32, stumbles: bool) {
    for side in [-1.0, 1.0] {
        let beat = (t * if stumbles { 15.0 } else { 19.0 } + side).sin();
        if stumbles {
            pose.arm(side, 0.9 + beat * 0.9, 1.1 + beat * 0.3, 0.3);
        } else {
            pose.arm(side, 2.6 + beat * 0.18, 0.4 + beat * 0.12, 0.35);
        }
    }
    let lean = if stumbles { -0.45 + (t * 11.0).sin() * 0.12 } else { -0.05 };
    pose.turn(Joint::Torso, Quat::from_rotation_x(lean));
}

/// Puts the lower foot on the ground, whatever the legs are doing.
fn stand(pose: &mut Pose, frame: &Frame) {
    let places = pose.places(frame);
    let foot = |j: Joint| places[j as usize].translation.y;
    pose.hips.y -= foot(Joint::FootL).min(foot(Joint::FootR)) - ANKLE - pose.hips.y.max(0.0);
}

/// The middle of both soles, left and right, at the height of whichever end is lower, and which way they
/// point. All of it is measured from between the feet.
pub fn soles(pose: &Pose, frame: &Frame, shoe: &Sole) -> [(Vec3, Vec3); 2] {
    let places = pose.places(frame);
    [(Joint::FootL, -1.0), (Joint::FootR, 1.0)].map(|(joint, side)| {
        let foot = places[joint as usize];
        let [heel, toe] = [shoe.heel, shoe.toe].map(|z| foot.transform_point(Vec3::new(side * shoe.out, -shoe.deep, z)));
        ((heel.midpoint(toe)).with_y(heel.y.min(toe.y)), foot.rotation * Vec3::NEG_Z)
    })
}

/// How high both feet are off the ground at the best of a run.
pub fn bounce(phase: f32, pace: f32) -> f32 {
    phase.cos().abs() * 0.07 * ((pace - 2.5) / 4.0).clamp(0.0, 1.0)
}

/// What somebody looks like right now, with `w.y` counted from the ground under them.
/// `phase` is how far they are in their stride,
/// `t` any clock, and `robbing` whether the car they get into has somebody in it.
/// The transform goes from the character's own space to where the walker stands.
pub fn pose(w: &Walker, frame: &Frame, phase: f32, t: f32, robbing: bool) -> (Pose, Transform) {
    let middle = frame.thigh + frame.shin + ANKLE;
    let mut place = Transform::IDENTITY;
    let pose = match w.act {
        Act::Free if w.fixing => fix(t),
        Act::Free if w.y > 0.05 => jump(w.vy),
        Act::Free => {
            let mut pose = idle(t).blend(&stride(phase, w.pace()), (w.pace() / 0.8).min(1.0));
            stand(&mut pose, frame);
            pose
        }
        // Only the arms and shoulders swing. The legs go on walking, running or jumping.
        Act::Punching(t) => {
            let blow = punch(t);
            if w.y > 0.05 {
                return (above(&jump(w.vy), &blow), place);
            }
            let mut pose = blow.blend(&above(&stride(phase, w.pace()), &blow), (w.pace() / 0.8).min(1.0));
            stand(&mut pose, frame);
            pose
        }
        Act::Tumbling(t) => {
            let flying = w.pace() > 2.5 || w.y > 0.1;
            let turned = if flying { Quat::from_rotation_x(-t * 8.0) } else { Quat::from_rotation_x(-FRAC_PI_2) };
            // Turns about the hips, which are lower for somebody lying down.
            let upright = (turned * Vec3::Y).y.abs();
            let hips = Vec3::Y * mix(0.36, middle * 0.98, upright);
            place = Transform::from_translation(hips)
                * Transform::from_rotation(turned)
                * Transform::from_translation(Vec3::NEG_Y * middle);
            if flying { flail(t) } else { sprawl() }
        }
        Act::Rising(t) => {
            // Onto hands and knees, then up.
            let up = (t / 0.9).clamp(0.0, 1.0);
            let up = up * up * (3.0 - 2.0 * up);
            let turned = Quat::from_rotation_x(-FRAC_PI_2 * (1.0 - up).powf(1.4));
            let hips = Vec3::Y * mix(0.22, middle, up);
            place = Transform::from_translation(hips)
                * Transform::from_rotation(turned)
                * Transform::from_translation(Vec3::NEG_Y * middle);
            let mut knees = Pose::default();
            for side in [-1.0, 1.0] {
                knees.arm(side, 1.5, 0.2, 0.1).leg(side, 1.2, 0.15, 1.6);
            }
            let kneel = (up * PI).sin();
            sprawl().blend(&idle(0.0), up).blend(&knees, kneel * 0.7)
        }
        Act::Leaving(t) => leave(t),
        Act::Entering(_, t) => {
            let (pose, moved) = enter(t, robbing);
            place.translation = moved;
            pose
        }
    };
    (pose, place)
}
