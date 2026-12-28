//! Getting up from the ground, from the face or from the back. What touches the ground stays where it is:
//! hands and feet have places, and arms and legs bend to reach them.

use std::array::from_fn;

use bevy::prelude::*;

use super::rig::{Frame, Joint, Pose};

/// Height of the hips and how far back they are, how far hips and back lean forward, and how far the head is up.
/// Then both feet (across, up, back, and how far the toes point down), both hands (across, up, back), and
/// how much of each hand is on its knee instead. In meters for a regular body, from where they stand in the end.
type Key = (f32, [f32; 21]);

/// Pushes up with both hands, brings one foot under, and stands up with a hand on that knee.
const FACE: [Key; 6] = [
    (0.00, [0.13, 0.10, 1.52, 0.00, 0.15, -0.14, 0.10, 0.84, 1.3, 0.15, 0.10, 0.84, 1.3, -0.34, 0.05, -0.32, 0.34, 0.05, -0.32, 0.0, 0.0]),
    (0.18, [0.28, 0.16, 1.25, -0.25, 0.45, -0.14, 0.10, 0.80, 1.3, 0.15, 0.10, 0.80, 1.3, -0.34, 0.05, -0.32, 0.34, 0.05, -0.32, 0.0, 0.0]),
    (0.38, [0.46, 0.20, 1.10, 0.15, 0.60, -0.13, 0.13, 0.56, 1.2, 0.15, 0.12, 0.10, 0.2, -0.34, 0.05, -0.32, 0.34, 0.07, -0.32, 0.0, 0.0]),
    (0.56, [0.56, 0.14, 0.70, 0.25, 0.45, -0.13, 0.13, 0.52, 1.1, 0.14, 0.08, 0.00, 0.0, -0.36, 0.22, -0.34, 0.30, 0.40, -0.30, 0.0, 1.0]),
    (0.76, [0.71, 0.05, 0.35, 0.22, 0.30, -0.12, 0.15, 0.24, 0.6, 0.13, 0.08, 0.00, 0.0, -0.34, 0.60, -0.10, 0.28, 0.55, -0.20, 0.0, 1.0]),
    (1.00, [0.85, 0.00, 0.03, 0.05, 0.05, -0.11, 0.08, 0.00, 0.0, 0.11, 0.08, 0.00, 0.0, -0.32, 0.82, -0.05, 0.32, 0.75, -0.10, 0.0, 0.3]),
];

/// Sits up with both hands behind, pulls the feet in, rolls forward over them, and stands up off both knees.
const BACK: [Key; 6] = [
    (0.00, [0.13, 0.45, -1.52, 0.00, 0.00, -0.14, 0.09, -0.29, -1.2, 0.15, 0.09, -0.29, -1.2, -0.42, 0.05, 0.60, 0.42, 0.05, 0.60, 0.0, 0.0]),
    (0.20, [0.14, 0.45, -0.75, 0.20, -0.30, -0.14, 0.08, -0.14, -0.3, 0.15, 0.08, 0.00, 0.0, -0.37, 0.05, 0.76, 0.37, 0.05, 0.80, 0.0, 0.0]),
    (0.38, [0.21, 0.35, 0.05, 0.30, -0.10, -0.14, 0.08, 0.00, 0.0, 0.15, 0.08, 0.00, 0.0, -0.28, 0.50, -0.20, 0.40, 0.12, 0.55, 0.0, 0.0]),
    (0.56, [0.36, 0.19, 0.50, 0.30, 0.30, -0.14, 0.12, 0.00, 0.3, 0.15, 0.12, 0.00, 0.3, -0.24, 0.46, -0.42, 0.26, 0.42, -0.36, 0.3, 0.0]),
    (0.76, [0.63, 0.10, 0.40, 0.25, 0.30, -0.13, 0.09, 0.00, 0.1, 0.13, 0.09, 0.00, 0.1, -0.28, 0.50, -0.25, 0.28, 0.50, -0.25, 1.0, 1.0]),
    (1.00, [0.85, 0.00, 0.03, 0.05, 0.05, -0.11, 0.08, 0.00, 0.0, 0.11, 0.08, 0.00, 0.0, -0.32, 0.75, -0.10, 0.32, 0.75, -0.10, 0.3, 0.3]),
];

/// Without a stop at any of them, and never beyond, so a hand that is on the ground stays there.
fn between(keys: &[Key], u: f32) -> [f32; 21] {
    let u = u.clamp(0.0, 1.0);
    let i = keys.iter().rposition(|k| k.0 <= u).unwrap_or(0).min(keys.len() - 2);
    let long = keys[i + 1].0 - keys[i].0;
    let t = (u - keys[i].0) / long;
    from_fn(|n| {
        let steep = |i: usize| (keys[i + 1].1[n] - keys[i].1[n]) / (keys[i + 1].0 - keys[i].0);
        let through = |i: usize| {
            if i == 0 || i == keys.len() - 1 {
                return 0.0;
            }
            let (a, b) = (steep(i - 1), steep(i));
            if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
        };
        let (a, b) = (keys[i].1[n], keys[i + 1].1[n]);
        let (tt, ttt) = (t * t, t * t * t);
        a + (b - a) * (3.0 * tt - 2.0 * ttt) + long * (through(i) * (ttt - 2.0 * tt + t) + through(i + 1) * (ttt - tt))
    })
}

fn longer(frame: &Frame) -> f32 {
    (frame.thigh + frame.shin) / 0.78
}

/// Where the hips of somebody are who still lies there, from where they stand in the end.
pub fn lies(frame: &Frame, on_back: bool) -> Vec3 {
    let first = if on_back { BACK } else { FACE }[0].1;
    Vec3::new(0.0, first[0], first[1]) * longer(frame)
}

/// `u` goes from 0 to 1, and at 1 they stand. They look to where they will stand facing. `lifts` is how high
/// the left and the right foot are, for somebody who turns round meanwhile.
pub fn rise(frame: &Frame, on_back: bool, u: f32, lifts: [f32; 2]) -> Pose {
    let mut k = between(if on_back { &BACK } else { &FACE }, u);
    (k[6], k[10]) = (k[6] + lifts[0], k[10] + lifts[1]);
    let long = longer(frame);
    let spot = |i: usize| Vec3::new(k[i], k[i + 1] * long, k[i + 2] * long);
    let tip = |by: f32| Quat::from_rotation_x(by);
    let mut pose = Pose::default();
    pose.hips = Vec3::new(0.0, k[0] * long, k[1] * long) - Vec3::Y * (frame.thigh + frame.shin + super::rig::ANKLE);
    pose.turn(Joint::Hips, tip(-k[2])).turn(Joint::Torso, tip(-k[3])).turn(Joint::Head, tip(k[4]));
    pose.step(frame, -1.0, spot(5), tip(-k[8])).step(frame, 1.0, spot(9), tip(-k[12]));
    let places = pose.places(frame);
    for (side, shin, at, on) in [(-1.0, Joint::ShinL, 13, k[19]), (1.0, Joint::ShinR, 16, k[20])] {
        let knee = places[shin as usize].translation + Vec3::new(side * 0.02, 0.09, 0.05);
        pose.reach(frame, side, spot(at).lerp(knee, on));
    }
    pose
}
