//! Cars that are tilted: `sim::tumble` says how they fly, land and lie, and this is how that is drawn.

use bevy::prelude::*;
use sim::{Act, CarKind, Road, Tilt, Walker, World, wrap};
use std::f32::consts::FRAC_PI_2;

use crate::{
    binds::{Action, Names},
    people::rig::{Joint, Pose},
    track::{at, lying},
};

/// Where a car is drawn that is this high and tilted like that. It turns around the middle of its weight, not around its tires.
pub fn place(road: Road, kind: CarKind, (x, y, s): (f32, f32, f32), yaw: f32, tilt: &Tilt) -> Transform {
    let spec = kind.spec();
    Transform::from_translation(at(road, x, y + sim::rests(&spec, tilt.up()), s))
        .with_rotation(lying(road, s, yaw) * Quat::from_rotation_x(tilt.pitch) * Quat::from_rotation_z(-tilt.roll))
        * Transform::from_xyz(0.0, -sim::middle(&spec), 0.0)
}

/// The same for one that only leans on its springs, seen from where it stands.
pub fn leans(kind: CarKind, tilt: &Tilt) -> Transform {
    let middle = Vec3::Y * sim::middle(&kind.spec());
    Transform::from_translation(middle).with_rotation(Quat::from_rotation_x(tilt.pitch) * Quat::from_rotation_z(-tilt.roll)) * Transform::from_translation(-middle)
}

/// One that nobody sits in. Those know how far they are rolled over compared to the ground below them.
pub fn empty(road: Road, b: &sim::Body, roll: f32, kind: CarKind) -> Transform {
    let ground = Tilt::on(road, b.x, b.s, b.yaw);
    place(road, kind, (b.x, b.y, b.s), b.yaw, &Tilt { roll: wrap(ground.roll + roll), ..ground })
}

/// Out of a car on its side or roof they come on hands and knees.
pub fn crawls(w: &World, walker: &Walker) -> Option<Act> {
    let Act::Leaving(t) = walker.act else { return None };
    let from = w.loose.iter().any(|l| walker.gap(&l.body) < 2.0 && w.is_overturned(l.vehicle));
    from.then_some(Act::Rising(t * 2.0))
}

/// How far the car is up from where it lies that this one pushes, 0..1. None if they do something else.
pub fn heaves(w: &World, walker: &Walker) -> Option<f32> {
    let vehicle = w.to_heave(walker).filter(|_| walker.fixing)?;
    let roll = wrap(w.loose_at(vehicle as usize)?.roll).abs();
    // Onto its side first, and then the rest of the way.
    Some(1.0 - (roll % FRAC_PI_2) / FRAC_PI_2)
}

/// With both hands under the edge of a car: up out of the knees first, and then all of the weight against it.
pub fn heave(share: f32, t: f32) -> Pose {
    let up = share * share * (3.0 - 2.0 * share);
    let strain = (t * 21.0).sin() * 0.02 * (1.0 - up);
    let mut pose = Pose::default();
    pose.crouch(0.62 * (1.0 - up) + 0.05);
    for side in [-1.0, 1.0] {
        pose.arm(side, 0.75 + 1.25 * up + strain, 0.12, 0.25 + 0.35 * up);
    }
    pose.turn(Joint::Torso, Quat::from_rotation_x(-0.75 + 0.35 * up + strain));
    pose.turn(Joint::Head, Quat::from_rotation_x(0.45 - 0.35 * up));
    pose
}

/// What to do about a car that lies on its side or roof, for the middle of the screen.
pub fn prompt(w: &World, names: &Names) -> Option<String> {
    let Some(walker) = &w.foot else {
        let stuck = w.car.is_overturned() && !w.is_set_right() && w.car.speed.abs() < 2.0 && w.crashed <= 0.0;
        return stuck.then(|| format!("{}: get out and turn it over", names.hint(Action::Door)));
    };
    let vehicle = w.to_heave(walker)?;
    let what = if vehicle == w.ride { "your car" } else { "the car" };
    if walker.fixing {
        return Some(format!("Turning {what} over"));
    }
    Some(format!("Hold {}: turn {what} back onto its wheels", names.hint(Action::Fix)))
}

/// Between two pictures of a film, or two steps.
pub fn between(a: &mut sim::Car, b: &sim::Car, t: f32) {
    if let (Some(a), Some(b)) = (&mut a.tumble, &b.tumble) {
        a.high += (b.high - a.high) * t;
        (a.tilt.roll, a.tilt.pitch) = mix((a.tilt.roll, a.tilt.pitch), (b.tilt.roll, b.tilt.pitch), t);
    }
}

/// Roll and pitch on the way from one to the other. A car that goes over its nose is told as facing the other way from
/// there on, so that nothing in between makes sense.
pub fn mix(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    let roll = wrap(b.0 - a.0);
    if roll.abs() > 1.5 { return if t < 0.5 { a } else { b } }
    (wrap(a.0 + roll * t), wrap(a.1 + wrap(b.1 - a.1) * t))
}
