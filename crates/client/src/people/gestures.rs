//! What everybody can say without words: a wave, thumbs up and so on. On foot with the whole
//! body, and at the wheel with whatever a driver has left, see `seat`. All of them are made
//! large, because they are looked at from as far away as the next car.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::{
    rig::{self, ARMS, Frame, Joint, Pose},
    walk,
};

/// In the order in which they are numbered on the network, `protocol::GESTURES`. Only add new
/// ones at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Wave,
    ThumbsUp,
    Clap,
    Laugh,
    Point,
    Facepalm,
    Shrug,
    Fist,
}
use Gesture::*;

impl Gesture {
    pub const ALL: [Gesture; protocol::GESTURES as usize] = [Wave, ThumbsUp, Clap, Laugh, Point, Facepalm, Shrug, Fist];

    pub fn name(self) -> &'static str {
        match self {
            Wave => "Wave",
            ThumbsUp => "Thumbs up",
            Clap => "Clap",
            Laugh => "Laugh",
            Point => "Point",
            Facepalm => "Facepalm",
            Shrug => "Shrug",
            Fist => "Shake a fist",
        }
    }

    /// In the settings file. Never change these.
    pub fn key(self) -> &'static str {
        match self {
            Wave => "wave",
            ThumbsUp => "thumbs_up",
            Clap => "clap",
            Laugh => "laugh",
            Point => "point",
            Facepalm => "facepalm",
            Shrug => "shrug",
            Fist => "fist",
        }
    }

    /// Seconds that it takes.
    pub fn length(self) -> f32 {
        match self {
            Shrug => 2.4,
            Laugh | Clap | Facepalm => 3.2,
            _ => 2.8,
        }
    }
}

/// Turns a hand so that its fingers and its thumb point these ways, seen from the character.
pub fn aim(pose: &mut Pose, frame: &Frame, side: f32, fingers: Vec3, thumb: Vec3) {
    let (_, forearm, hand, _) = ARMS[usize::from(side > 0.0)];
    let wrist = -fingers.normalize_or(Vec3::NEG_Y);
    let back = -thumb.reject_from(wrist).normalize_or(Vec3::Z);
    let turned = Quat::from_mat3(&Mat3::from_cols(wrist.cross(back), wrist, back));
    pose.turn(hand, pose.places(frame)[forearm as usize].rotation.inverse() * turned);
}

/// How far a hand has got after `t` seconds, a little too far at first.
pub fn swing(t: f32) -> f32 {
    let t = (t * 4.0).min(1.0);
    1.0 + 1.9 * (t - 1.0).powi(3) + 0.9 * (t - 1.0).powi(2)
}

/// Standing, `t` seconds in.
pub fn stand(it: Gesture, frame: &Frame, t: f32) -> Pose {
    let mut pose = rig::idle(t);
    let hips = frame.thigh + frame.shin + rig::ANKLE;
    let (chest, face) = (hips + frame.torso * 0.72, hips + frame.torso + 0.22 * frame.head);
    let x = Quat::from_rotation_x;
    let (y, z) = (Quat::from_rotation_y, Quat::from_rotation_z);
    let v = Vec3::new;
    match it {
        Wave => {
            // The whole arm, over the head and out to the side, and the body goes along.
            let sway = (t * 8.0).sin();
            pose.turn(Joint::Torso, z(-0.07 + sway * 0.05));
            pose.turn(Joint::ArmR, z(2.65 + sway * 0.2));
            pose.turn(Joint::ForearmR, z(0.12 + sway * 0.42));
            pose.turn(Joint::Head, z(-0.1 - sway * 0.04) * x(0.08));
            pose.arm(-1.0, 0.0, 0.3, 0.5);
        }
        ThumbsUp => {
            // Out to the side as well as forward, so that whoever stands behind sees it too.
            let push = swing(t) + (t * 6.5).sin().max(0.0) * 0.12;
            let reach = frame.arm + frame.forearm;
            let to = v(0.12, chest, -0.2).lerp(v(frame.shoulders + reach * 0.62, chest + 0.2, -reach * 0.62), push);
            pose.turn(Joint::Torso, y(-0.18) * x(-0.05));
            pose.reach(frame, 1.0, to);
            aim(&mut pose, frame, 1.0, v(-0.5, 0.0, -1.0), Vec3::Y);
            pose.turn(Joint::Head, y(-0.2) * x((t * 6.5).sin() * 0.08));
            pose.arm(-1.0, -0.1, 0.45, 1.4);
        }
        Clap => {
            // Up in front of the face, where the shoulders don't hide it.
            let apart = (t * 3.2 * PI).sin().abs().powf(0.7);
            let bounce = 1.0 - apart;
            pose.crouch(0.1 + bounce * 0.1);
            for side in [-1.0, 1.0] {
                pose.reach(frame, side, v(side * (0.05 + apart * 0.3), chest + 0.22 + apart * 0.05, -0.38));
                aim(&mut pose, frame, side, v(-side * 0.15, 1.0, -0.35), v(-side * 0.2, 0.0, 1.0));
            }
            pose.turn(Joint::Head, x(0.05 - bounce * 0.12));
        }
        Laugh => {
            // Leans back, doubles over and holds their belly.
            let shake = (t * 21.0).sin();
            let over = (t * 2.3 - 0.9).sin();
            pose.crouch(0.14 + over.max(0.0) * 0.4 + shake * 0.03);
            pose.turn(Joint::Torso, x(-0.75 * over.max(0.0) + 0.42 * (-over).max(0.0) + shake * 0.05));
            pose.turn(Joint::Head, x(0.42 - over * 0.05 + shake * 0.09));
            for side in [-1.0, 1.0] {
                let belly = v(side * 0.08, hips + frame.torso * 0.32 - pose.sink * 0.8, -frame.waist.1 - 0.1);
                pose.reach(frame, side, belly);
            }
            if over < 0.0 {
                // One hand slaps the knee.
                pose.arm(1.0, 0.5 + shake * 0.12, 0.85, 1.2);
            }
        }
        Point => {
            let jab = swing(t) - (t * 5.0).sin().max(0.0).powi(3) * 0.16;
            let reach = (frame.arm + frame.forearm) * 1.04;
            let to = v(0.1, chest, 0.0).lerp(v(frame.shoulders * 1.6, chest + 0.42, -reach * 1.4), jab);
            pose.turn(Joint::Torso, y(0.35) * x(-0.12));
            pose.reach(frame, 1.0, to);
            aim(&mut pose, frame, 1.0, v(0.0, 0.05, -1.0), Vec3::Y);
            pose.turn(Joint::Head, y(-0.3) * x(0.05));
            // The other hand on the hip.
            pose.arm(-1.0, -0.35, 0.75, 1.75);
            pose.leg(1.0, 0.32, 0.05, 0.3);
            pose.leg(-1.0, -0.2, 0.08, 0.0);
            pose.sink = 0.02;
        }
        Facepalm => {
            // It lands with a smack, and the head shakes under it.
            let down = swing(t);
            let shake = if t > 0.6 { ((t - 0.6) * 5.5).sin() * 0.22 } else { 0.0 };
            pose.crouch(0.08 * down);
            pose.turn(Joint::Torso, x(-0.22 * down));
            pose.turn(Joint::Head, y(shake) * x(-0.42 * down));
            let head = pose.places(frame)[Joint::Head as usize].transform_point(v(0.05, 0.2, -0.2));
            pose.reach(frame, 1.0, v(0.4, face + 0.15, -0.45).lerp(head, down.min(1.0)));
            aim(&mut pose, frame, 1.0, v(-0.7, 0.75, 0.1), v(-0.3, 0.6, 0.6));
            pose.arm(-1.0, 0.15, 0.2, 0.35);
        }
        Shrug => {
            let up = swing(t) * (1.0 - ((t - 1.7) * 2.5).clamp(0.0, 1.0));
            pose.turn(Joint::Head, z(0.24 * up) * x(-0.05 * up));
            pose.turn(Joint::Torso, x(0.06 * up));
            for side in [-1.0, 1.0] {
                let hang = v(side * (frame.shoulders + 0.08), hips - 0.1, -0.1);
                let out = v(side * (frame.shoulders + 0.46), chest + 0.1, -0.18);
                pose.reach(frame, side, hang.lerp(out, up));
                if up > 0.3 {
                    aim(&mut pose, frame, side, v(side, 0.25, -0.2), v(0.0, 0.2, 1.0));
                }
            }
        }
        Fist => {
            pose = walk::shake_fist(t);
        }
    }
    pose
}

/// Keeps the legs busy with what they do anyway, and the rest with something else.
pub fn above(legs: &Pose, rest: &Pose) -> Pose {
    let mut pose = *legs;
    let arms = ARMS.into_iter().flat_map(|(a, b, c, _)| [a, b, c]);
    for joint in arms.chain([Joint::Torso, Joint::Head]) {
        pose.joints[joint as usize] = rest.joints[joint as usize];
    }
    pose
}

/// A dance for somebody who has to stay seated: one arm in the air and the shoulders from side
/// to side. As with the others, half a second is one beat.
pub fn groove(t: f32) -> Pose {
    let mut pose = Pose::default();
    let beat = t.max(0.0) * 2.0;
    let (side, hit) = ((beat * PI * 0.5).cos(), (beat * PI).cos());
    pose.turn(Joint::Torso, Quat::from_rotation_z(side * 0.2) * Quat::from_rotation_y(side * 0.15));
    pose.turn(Joint::Head, Quat::from_rotation_z(-side * 0.12) * Quat::from_rotation_x(-0.06 - hit * 0.14));
    pose.arm(-1.0, 2.5 + hit * 0.2, 0.35 + side * 0.15, 0.5 - hit * 0.35);
    pose.arm(1.0, 0.9 + hit * 0.25, 0.2, 1.5 + hit * 0.25);
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_point_where_they_are_told_to() {
        let frame = Frame { ..super::super::parts::build(&default()).0 };
        let mut pose = Pose::default();
        for side in [-1.0, 1.0] {
            pose.reach(&frame, side, Vec3::new(side * 0.4, 1.2, -0.3));
            aim(&mut pose, &frame, side, Vec3::NEG_Z, Vec3::Y);
            let hand = ARMS[usize::from(side > 0.0)].2;
            let turned = pose.places(&frame)[hand as usize].rotation;
            assert!((turned * Vec3::NEG_Y).distance(Vec3::NEG_Z) < 1e-4);
            assert!((turned * Vec3::NEG_Z).distance(Vec3::Y) < 1e-4);
        }
    }
}
