//! The dances from the shop. All of them take their time from the music: they are given
//! half a second for every beat, however fast it is.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::rig::{ARMS, Joint::*, LEGS, Pose};

/// Beats since the start of a dance.
fn beats(t: f32) -> f32 {
    t.max(0.0) * 2.0
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// 0 to 1 between two moments.
fn part(now: f32, from: f32, to: f32) -> f32 {
    ((now - from) / (to - from)).clamp(0.0, 1.0)
}

/// Up and back down between two moments.
fn bump(now: f32, from: f32, to: f32) -> f32 {
    (part(now, from, to) * PI).sin()
}

// ------------------------------------------------------------------ Steps

/// How far apart the hips are, and the knee, for legs of length 1.
const SOCKET: f32 = 0.115;
const THIGH: f32 = 0.513;

/// Puts both feet somewhere on the ground and bends the legs to fit, so that nobody slides.
/// Everything is measured in legs. `hips` is how far right, down and back they are, and a
/// foot is right, back, up, and how far its heel is off the ground, in radians.
fn stand(pose: &mut Pose, hips: Vec3, turn: Quat, feet: [[f32; 4]; 2]) {
    pose.sink = hips.y;
    (pose.hips.x, pose.hips.z) = (hips.x * 0.78, hips.z * 0.78);
    pose.turn(Hips, turn);
    let back = turn.inverse();
    for ((thigh, shin, foot, side), [x, z, up, heel]) in LEGS.into_iter().zip(feet) {
        // A lifted heel takes the ankle with it.
        let ankle = Vec3::new(x, up - 1.0 + hips.y + heel.sin().max(0.0) * 0.15, z - (1.0 - heel.cos()) * 0.15);
        let way = back * (ankle - Vec3::new(hips.x, 0.0, hips.z)) - Vec3::X * side * SOCKET;
        let far = way.length().clamp(0.12, 0.998);
        let out = way.x.atan2(-way.y.min(-0.01));
        let ahead = (-way.z).atan2(way.x.hypot(way.y));
        let (a, b) = (THIGH, 1.0 - THIGH);
        let up = ((a * a + far * far - b * b) / (2.0 * a * far)).clamp(-1.0, 1.0).acos();
        let knee = PI - ((a * a + b * b - far * far) / (2.0 * a * b)).clamp(-1.0, 1.0).acos();
        let thigh_turn = Quat::from_rotation_z(out) * Quat::from_rotation_x(ahead + up);
        let shin_turn = Quat::from_rotation_x(-knee);
        pose.turn(thigh, thigh_turn).turn(shin, shin_turn);
        // Flat on the ground, pointing where the hips point.
        let level = (thigh_turn * shin_turn).inverse() * Quat::from_rotation_x(-heel);
        pose.turn(foot, level);
    }
}

/// An arm as `Pose::arm` has it, with the forearm turned in across the body as well.
fn arm(pose: &mut Pose, side: f32, [forward, out, elbow, across]: [f32; 4]) {
    let (upper, lower, hand, _) = ARMS[usize::from(side > 0.0)];
    pose.turn(upper, Quat::from_rotation_z(side * out) * Quat::from_rotation_x(forward));
    pose.turn(lower, Quat::from_rotation_y(side * across) * Quat::from_rotation_x(elbow));
    pose.turn(hand, Quat::IDENTITY);
}

/// Forward, to the right, and turned to the left.
fn bend([forward, right, turned, _]: [f32; 4]) -> Quat {
    Quat::from_rotation_y(turned) * Quat::from_rotation_z(-right) * Quat::from_rotation_x(-forward)
}

/// One moment of a dance that is made of steps.
#[derive(Clone, Copy)]
struct Key {
    /// The beat it lands on.
    at: f32,
    /// Hips: right, down, back, and turned to the left.
    hips: [f32; 4],
    chest: [f32; 4],
    head: [f32; 4],
    arms: [[f32; 4]; 2],
    feet: [[f32; 4]; 2],
}

const EASY: [f32; 4] = [0.10, 0.16, 0.45, 0.0];
const APART: [[f32; 4]; 2] = [[-0.19, 0.0, 0.0, 0.0], [0.19, 0.0, 0.0, 0.0]];
const KEY: Key = Key { at: 0.0, hips: [0.0, 0.04, 0.0, 0.0], chest: [0.0; 4], head: [0.0; 4], arms: [EASY; 2], feet: APART };

/// Goes through the keys and lands on each of them on its beat, a little too far at first.
/// The hips lead, and the arms and the head come after them. The last key is the first one
/// of the next time round.
fn steps(b: f32, keys: &[Key]) -> Pose {
    let end = keys[keys.len() - 1].at;
    let row = |late: f32, quick: f32, read: &dyn Fn(&Key) -> [f32; 4]| -> [f32; 4] {
        let now = (b - late).rem_euclid(end);
        let i = keys.iter().rposition(|k| k.at <= now).unwrap_or(0).min(keys.len() - 2);
        let (from, to) = (&keys[i], &keys[i + 1]);
        let before = if i == 0 { &keys[keys.len() - 2] } else { &keys[i - 1] };
        let go = (to.at - from.at).min(quick);
        let share = soft((now - (to.at - go)) / go);
        let since = now - from.at;
        let ring = 0.13 * (-since * 5.0).exp() * (since * 12.0).sin();
        let (z, a, c) = (read(before), read(from), read(to));
        std::array::from_fn(|n| a[n] + (c[n] - a[n]) * share + (a[n] - z[n]) * ring)
    };
    let mut pose = Pose::default();
    let hips = row(0.0, 0.62, &|k| k.hips);
    let feet = [0, 1].map(|i| row(0.0, 0.5, &|k| k.feet[i]).map(|v| v));
    let feet = feet.map(|[x, z, up, heel]| [x, z, up.max(0.0), heel]);
    stand(&mut pose, Vec3::new(hips[0], hips[1].max(0.0), hips[2]), Quat::from_rotation_y(hips[3]), feet);
    pose.turn(Torso, bend(row(0.04, 0.6, &|k| k.chest)));
    pose.turn(Head, bend(row(0.10, 0.6, &|k| k.head)));
    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        arm(&mut pose, side, row(0.07, 0.58, &|k| k.arms[i]));
    }
    pose
}

/// The same moment for the other side.
const fn other(k: Key, at: f32) -> Key {
    const fn flip([a, b, c, d]: [f32; 4]) -> [f32; 4] {
        [a, -b, -c, d]
    }
    const fn foot([x, z, up, heel]: [f32; 4]) -> [f32; 4] {
        [-x, z, up, heel]
    }
    let [x, down, back, turn] = k.hips;
    Key {
        at,
        hips: [-x, down, back, -turn],
        chest: flip(k.chest),
        head: flip(k.head),
        arms: [k.arms[1], k.arms[0]],
        feet: [foot(k.feet[1]), foot(k.feet[0])],
    }
}

// ------------------------------------------------------------------ On the beat

/// Fists stacked in front, hips ticking under them, then everything opens up at once.
pub fn switch_up(t: f32) -> Pose {
    const TICK: Key = Key {
        hips: [0.10, 0.07, 0.0, -0.22],
        chest: [0.05, -0.16, 0.16, 0.0],
        head: [0.05, 0.14, 0.0, 0.0],
        arms: [[0.55, 0.30, 1.55, 1.05], [0.95, 0.30, 1.55, 1.05]],
        feet: [[-0.19, 0.0, 0.0, 0.55], [0.19, 0.0, 0.0, 0.0]],
        ..KEY
    };
    const OPEN: Key = Key {
        hips: [-0.09, 0.20, 0.0, 0.30],
        chest: [0.18, -0.20, 0.10, 0.0],
        head: [-0.05, 0.10, -0.55, 0.0],
        arms: [[0.4, 0.35, 2.1, 0.6], [0.2, 1.75, 0.10, 0.0]],
        feet: [[-0.19, 0.0, 0.0, 0.0], [0.42, 0.0, 0.0, 0.0]],
        ..KEY
    };
    const UP: Key = Key {
        hips: [0.0, 0.0, 0.0, 0.0],
        chest: [-0.12, 0.0, 0.0, 0.0],
        head: [-0.20, 0.0, 0.0, 0.0],
        arms: [[2.85, 0.35, 0.55, 0.0], [2.85, 0.35, 0.55, 0.0]],
        feet: [[-0.19, 0.0, 0.0, 0.6], [0.19, 0.0, 0.0, 0.6]],
        ..KEY
    };
    const DROP: Key = Key {
        hips: [0.0, 0.26, 0.0, 0.0],
        chest: [0.32, 0.0, 0.0, 0.0],
        head: [0.20, 0.0, 0.0, 0.0],
        arms: [[0.75, 0.55, 1.35, 1.3], [0.55, 0.55, 1.35, 1.3]],
        ..KEY
    };
    const TICK_L: Key = other(TICK, 1.0);
    const KEYS: [Key; 11] = [
        Key { at: 0.0, ..TICK },
        TICK_L,
        Key { at: 2.0, ..TICK },
        Key { at: 2.5, ..TICK_L },
        Key { at: 3.0, ..TICK },
        Key { at: 4.0, ..OPEN },
        other(OPEN, 5.0),
        Key { at: 6.0, ..UP },
        Key { at: 6.5, ..DROP },
        Key { at: 7.25, ..DROP },
        Key { at: 8.0, ..TICK },
    ];
    steps(beats(t), &KEYS)
}

/// Lazy rolls of the shoulders, some dust that has to go, and a lean that says it all.
pub fn too_smooth(t: f32) -> Pose {
    const ROLL: Key = Key {
        hips: [0.09, 0.10, 0.0, 0.0],
        chest: [-0.06, 0.20, -0.30, 0.0],
        head: [0.08, -0.10, 0.25, 0.0],
        arms: [[0.05, 0.20, 0.65, 0.2], [-0.25, 0.32, 0.95, 0.2]],
        feet: [[-0.19, 0.0, 0.0, 0.35], [0.19, 0.0, 0.0, 0.0]],
        ..KEY
    };
    const BRUSH: Key = Key {
        hips: [-0.08, 0.06, 0.0, 0.15],
        chest: [0.0, -0.10, 0.20, 0.0],
        head: [0.12, -0.15, 0.62, 0.0],
        arms: [[0.05, 0.28, 0.45, 0.0], [1.05, 0.10, 2.05, 0.95]],
        ..KEY
    };
    const FLICK: Key = Key { arms: [[0.05, 0.28, 0.45, 0.0], [1.15, 0.55, 1.35, 0.35]], chest: [-0.05, -0.16, 0.28, 0.0], ..BRUSH };
    const LEAN: Key = Key {
        hips: [0.14, 0.12, 0.10, -0.35],
        chest: [-0.36, 0.10, -0.10, 0.0],
        head: [0.28, 0.10, 0.45, 0.0],
        arms: [[0.95, 0.55, 1.75, 1.15], [0.55, 0.45, 1.65, 1.15]],
        feet: [[-0.30, -0.12, 0.0, 0.0], [0.24, 0.10, 0.0, 0.0]],
        ..KEY
    };
    const ROLL_L: Key = other(ROLL, 1.0);
    const KEYS: [Key; 13] = [
        Key { at: 0.0, ..ROLL },
        ROLL_L,
        Key { at: 2.0, ..ROLL },
        Key { at: 3.0, ..ROLL_L },
        Key { at: 4.0, ..BRUSH },
        Key { at: 4.5, ..FLICK },
        Key { at: 5.0, ..BRUSH },
        Key { at: 5.5, ..FLICK },
        Key { at: 6.5, ..LEAN },
        Key { at: 8.0, ..LEAN },
        Key { at: 9.0, ..ROLL_L },
        Key { at: 9.5, ..ROLL },
        Key { at: 10.0, ..ROLL },
    ];
    // Ten beats would drift off the bar, so the lean is held for two more.
    let b = beats(t).rem_euclid(12.0);
    let b = if b < 7.8 { b } else if b < 9.8 { 7.8 + (b - 7.8) * 0.0 } else { b - 2.0 };
    let mut pose = steps(b, &KEYS);
    pose.hips.y = (beats(t) * PI).cos() * 0.008;
    pose
}

/// It goes in at one hand and comes out at the other, and then it wants to go back.
pub fn wave_machine(t: f32) -> Pose {
    let b = beats(t);
    let mut pose = Pose::default();
    // Where it is: -1 at the left hand, 1 at the right.
    let turn = (b / 4.0).rem_euclid(2.0);
    let (at, way) = if turn < 1.0 { (turn * 2.9 - 1.45, 1.0) } else { (1.45 - (turn - 1.0) * 2.9, -1.0) };
    let crest = |x: f32| (-((x - at) / 0.27).powi(2)).exp();
    let hip = crest(0.0);
    stand(&mut pose, Vec3::new(at.clamp(-1.0, 1.0) * 0.10, 0.10 - hip * 0.08 + 0.03 * (b * PI).cos().abs(), 0.0), Quat::from_rotation_y(-at * 0.12), [
        [-0.22, 0.0, 0.0, 0.4 * crest(-0.4)],
        [0.22, 0.0, 0.0, 0.4 * crest(0.4)],
    ]);
    pose.turn(Torso, bend([-0.05 - hip * 0.16, at.clamp(-1.0, 1.0) * 0.20 + way * hip * 0.10, 0.0, 0.0]));
    // The eyes follow it.
    pose.turn(Head, bend([hip * 0.25, -at * 0.12, -at.clamp(-1.0, 1.0) * 0.95, 0.0]));
    for (upper, lower, hand, side) in ARMS {
        let [shoulder, elbow, wrist, tip] = [0.28, 0.58, 0.84, 1.05].map(|x: f32| crest(side * x));
        // The arms point to the sides. Each joint goes up as the wave arrives and hangs after it.
        let lift = 1.48 + shoulder * 0.70 - elbow * 0.35;
        pose.turn(upper, Quat::from_rotation_z(side * lift));
        pose.turn(lower, Quat::from_rotation_z(side * (elbow * 1.05 - wrist * 1.10 - shoulder * 0.75)));
        pose.turn(hand, Quat::from_rotation_z(side * (wrist * 0.9 - tip * 1.0)));
    }
    pose
}

/// Runs, and gets nowhere. Twice as fast as it has any right to be.
pub fn quick_feet(t: f32) -> Pose {
    let b = beats(t);
    let mut pose = Pose::default();
    // Every beat the foot in front slides back while the other knee comes up.
    let which = b as i32 % 2 == 0;
    let x = b.fract();
    let slide = soft(x * 1.35);
    // For the last two beats of eight the feet cross and open.
    let bar = b.rem_euclid(8.0);
    let cross = soft(part(bar, 5.7, 6.0)) * (1.0 - soft(part(bar, 7.7, 8.0)));
    let hop = (x * PI).sin();
    let runs = |down: bool| {
        if down {
            [0.0, -0.20 + slide * 0.42, 0.0, soft(part(x, 0.75, 1.0)) * 0.5]
        } else {
            let knee = (x * PI).sin().powf(0.8);
            [0.0, 0.22 - soft(x) * 0.42, 0.42 * knee, 0.75 * (1.0 - x) * knee]
        }
    };
    let snap = (soft(x * 2.0) * PI).sin();
    let jack = |side: f32| {
        let apart = if which { 0.34 } else { -0.07 };
        let was = if which { -0.07 } else { 0.34 };
        let wide = was + (apart - was) * soft(x * 2.2);
        [side * wide, side * if which { 0.0 } else { 0.10 } * soft(x * 2.2), 0.05 * snap, 0.3]
    };
    let feet = [-1.0, 1.0].map(|side: f32| {
        let mut run = runs((side < 0.0) == which);
        run[0] = side * 0.13;
        let jack = jack(side);
        std::array::from_fn(|i| run[i] + (jack[i] - run[i]) * cross)
    });
    let down = 0.17 - hop * 0.10;
    stand(&mut pose, Vec3::new(0.0, down, 0.03), Quat::from_rotation_y((b * PI).cos() * 0.10), feet);
    let pump = (b * PI).cos();
    pose.turn(Torso, bend([0.20 + hop * 0.06 - cross * 0.25, 0.0, -pump * 0.28, 0.0]));
    pose.turn(Head, bend([-0.10 + hop * 0.12, 0.0, pump * 0.15, 0.0]));
    for side in [-1.0, 1.0] {
        let run = [0.35 + side * pump * 0.85, 0.22, 1.65, 0.25];
        // Rolls one arm around the other.
        let roll = b * TAU + if side > 0.0 { PI } else { 0.0 };
        let turn = [0.75 + roll.sin() * 0.30, 0.42, 1.50 + roll.cos() * 0.35, 1.0];
        arm(&mut pose, side, std::array::from_fn(|i| run[i] + (turn[i] - run[i]) * cross));
    }
    pose
}

/// There is nobody else in this film: a walk in slow motion, a spin, and one long look.
pub fn main_character(t: f32) -> Pose {
    let b = beats(t).rem_euclid(16.0);
    const WALK: Key = Key {
        hips: [0.08, 0.05, 0.0, -0.16],
        chest: [-0.10, 0.0, 0.26, 0.0],
        head: [-0.05, 0.05, -0.12, 0.0],
        arms: [[0.55, 0.20, 0.55, 0.1], [-0.45, 0.20, 0.35, 0.0]],
        feet: [[-0.14, 0.12, 0.0, 0.75], [0.10, -0.06, 0.0, 0.0]],
        ..KEY
    };
    const COIL: Key = Key {
        hips: [0.0, 0.17, 0.0, -0.55],
        chest: [0.12, 0.0, -0.45, 0.0],
        head: [0.0, 0.0, 0.75, 0.0],
        arms: [[0.95, 0.35, 1.2, 0.9], [-0.35, 0.95, 0.5, 0.0]],
        feet: [[-0.17, 0.0, 0.0, 0.0], [0.17, 0.0, 0.0, 0.3]],
        ..KEY
    };
    const POSE: Key = Key {
        hips: [-0.13, 0.17, 0.0, 0.42],
        chest: [-0.24, -0.22, -0.20, 0.0],
        head: [0.10, 0.10, -0.45, 0.0],
        arms: [[2.55, 0.35, 0.15, 0.0], [-0.35, 0.75, 1.95, 0.5]],
        feet: [[-0.17, 0.08, 0.0, 0.0], [0.42, -0.14, 0.0, 0.0]],
        ..KEY
    };
    const HEART: Key = Key {
        hips: [0.10, 0.05, 0.0, -0.20],
        chest: [-0.08, 0.16, 0.05, 0.0],
        head: [0.05, 0.22, 0.10, 0.0],
        arms: [[2.45, 0.75, 1.55, 0.95], [2.45, 0.75, 1.55, 0.95]],
        feet: [[-0.17, 0.0, 0.0, 0.8], [0.17, 0.0, 0.0, 0.0]],
        ..KEY
    };
    const WALK_L: Key = other(WALK, 2.0);
    const KEYS: [Key; 11] = [
        Key { at: 0.0, ..WALK },
        WALK_L,
        Key { at: 4.0, ..WALK },
        Key { at: 5.6, ..COIL },
        Key { at: 7.0, ..POSE },
        Key { at: 10.0, ..POSE },
        Key { at: 11.0, ..HEART },
        other(HEART, 12.0),
        Key { at: 13.0, ..HEART },
        Key { at: 14.5, ..WALK_L },
        Key { at: 16.0, ..WALK },
    ];
    let mut pose = steps(b, &KEYS);
    // Two turns on one foot between the coil and the pose, arms in.
    let spin = soft(part(b, 5.6, 7.0));
    if (5.6..7.0).contains(&b) {
        let tight = bump(b, 5.6, 7.0);
        let before = pose.clone();
        pose.turn(Hips, Quat::from_rotation_y(-0.55 + spin * (TAU * 2.0 + 0.97)));
        for (i, (thigh, shin, foot, _)) in LEGS.into_iter().enumerate() {
            let lift = if i == 0 { 0.75 * tight } else { 0.0 };
            pose.turn(thigh, Quat::from_rotation_x(lift)).turn(shin, Quat::from_rotation_x(-lift * 1.9));
            pose.turn(foot, Quat::from_rotation_x(-0.55 * tight));
        }
        (pose.sink, pose.hips.y) = (0.17 * (1.0 - tight) * (1.0 - spin) + 0.17 * spin * (1.0 - tight), 0.06 * tight);
        for side in [-1.0, 1.0] {
            arm(&mut pose, side, [1.05, 0.25, 1.9, 0.9]);
        }
        // In and out of it without a jolt.
        let share = soft(part(b, 5.6, 6.1)) * (1.0 - soft(part(b, 6.4, 7.0)));
        for joint in crate::people::rig::Joint::ALL.into_iter().filter(|j| *j != Hips) {
            let i = joint as usize;
            pose.joints[i] = before.joints[i].slerp(pose.joints[i], share);
        }
    }
    // Slowly looks over during the long pose.
    if (7.0..10.0).contains(&b) {
        let look = soft(part(b, 7.8, 9.6));
        pose.turn(Head, bend([0.10 - look * 0.15, 0.10, -0.45 + look * 0.75, 0.0]));
    }
    pose
}

// ----------------------------------------------------------------- Just silly

/// Full of air, and then not.
pub fn tube_man(t: f32) -> Pose {
    let b = beats(t);
    let mut pose = Pose::default();
    let bar = b.rem_euclid(16.0);
    // The fan stops for a moment, and coughs back to life.
    let air = 1.0 - soft(part(bar, 11.4, 12.4)) * (1.0 - soft(part(bar, 13.4, 14.1))) * 0.97;
    let kick = bump(bar, 14.0, 15.2);
    let t = t * 1.35;
    let gust = |speed: f32, late: f32| (t * speed - late).sin() * 0.6 + (t * speed * 1.73 - late * 1.3 + 1.0).sin() * 0.4;
    // The air comes up from the feet, so every joint does what the one below it did.
    let (wide, deep) = (|late: f32| gust(5.2, late), |late: f32| gust(4.1, late + 0.7));
    let limp = 1.0 - air;
    let hips = Vec3::new(wide(0.0) * 0.12 * air, 0.05 + 0.10 * (b * PI).sin().abs() * air + limp * 0.57 - kick * 0.04, -limp * 0.10);
    stand(&mut pose, hips.max(Vec3::new(-1.0, 0.0, -1.0)), Quat::from_rotation_z(wide(0.4) * 0.16 * air), [[-0.13, 0.0, 0.0, 0.0], [0.13, 0.0, 0.0, 0.0]]);
    pose.turn(Torso, bend([deep(1.0) * 0.55 * air + limp * 1.15 - kick * 0.5, wide(1.0) * 0.55 * air, wide(1.4) * 0.3 * air, 0.0]));
    pose.turn(Head, bend([deep(1.9) * 0.55 * air + limp * 0.65 - kick * 0.3, wide(1.9) * 0.6 * air, 0.0, 0.0]));
    for (upper, lower, hand, side) in ARMS {
        let late = 1.9 + side * 0.9;
        let up = 2.55 * air + limp * 0.05 + wide(late) * 0.75 * air;
        pose.turn(upper, Quat::from_rotation_z(side * up) * Quat::from_rotation_x(deep(late) * 0.5 * air + limp * 1.25));
        pose.turn(lower, Quat::from_rotation_z(wide(late + 0.8) * 1.15 * air) * Quat::from_rotation_x(deep(late + 0.8) * 0.5 * air));
        pose.turn(hand, Quat::from_rotation_z(wide(late + 1.5) * 1.1 * air));
    }
    pose
}

/// One eye on the sausages, and nobody has told the hips that the song is over.
pub fn barbecue(t: f32) -> Pose {
    let b = beats(t).rem_euclid(16.0);
    let mut pose = Pose::default();
    let sway = (b * PI / 2.0).sin();
    let bob = (b * PI).cos().abs();
    // Shifts from foot to foot the way it was fine to do in 1988.
    let mut hips = Vec3::new(sway * 0.13, 0.07 - bob * 0.05, 0.05);
    let heel = |side: f32| [side * 0.22, 0.0, 0.0, 0.45 * (-side * sway).max(0.0)];
    let mut chest = [-0.10, -sway * 0.10, sway * 0.15, 0.0];
    let mut head = [0.10 - bob * 0.10, sway * 0.10, 0.0, 0.0];
    // The left hand rests on the hip, the right one holds what must be a spatula.
    let mut left = [-0.35, 0.75, 1.75, 0.9];
    let mut right = [0.75, 0.15, 0.75 + (b * PI).sin() * 0.15, 0.1];
    // Two flips: down, under, and up with the eyes on it.
    for start in [3.0, 5.0] {
        let dip = bump(b, start, start + 0.6);
        let flip = bump(b, start + 0.5, start + 1.5);
        right[0] += flip * 1.0 - dip * 0.25;
        right[2] += flip * 0.65;
        chest[0] += dip * 0.25 - flip * 0.12;
        head[0] += dip * 0.3 - flip * 0.45;
        hips.y += dip * 0.06;
    }
    // Smoke. Fans it away, and turns his face from it.
    let smoke = soft(part(b, 7.5, 8.2)) * (1.0 - soft(part(b, 10.6, 11.2)));
    let fan = (b * TAU).sin();
    let mix = |a: [f32; 4], c: [f32; 4], share: f32| -> [f32; 4] { std::array::from_fn(|i| a[i] + (c[i] - a[i]) * share) };
    left = mix(left, [1.25, 0.25 + fan * 0.35, 0.95, 0.25 + fan * 0.55], smoke);
    head = mix(head, [-0.10, 0.20, -0.85 + fan * 0.05, 0.0], smoke);
    chest = mix(chest, [-0.24, 0.12, -0.20, 0.0], smoke);
    // Then the big finish: both fingers at whoever is hungry, twice.
    let ready = soft(part(b, 11.7, 12.0)) * (1.0 - soft(part(b, 15.4, 16.0)));
    let shot = bump(b, 12.0, 12.9) + bump(b, 13.0, 13.9) + bump(b, 14.0, 15.4);
    let side = if (13.0..14.0).contains(&b) { -1.0 } else { 1.0 };
    left = mix(left, [1.05 + shot * 0.35, 0.25 - side * 0.2 * shot, 1.35 - shot * 1.15, 0.0], ready);
    right = mix(right, [1.05 + shot * 0.35, 0.25 + side * 0.2 * shot, 1.35 - shot * 1.15, 0.0], ready);
    chest = mix(chest, [-0.05 - shot * 0.12, 0.0, -side * 0.30 * shot, 0.0], ready);
    head = mix(head, [0.05 + shot * 0.10, side * 0.16, side * 0.1, 0.0], ready);
    hips.y += ready * shot * 0.08;
    stand(&mut pose, hips, Quat::from_rotation_y(-sway * 0.10), [heel(-1.0), heel(1.0)]);
    pose.turn(Torso, bend(chest)).turn(Head, bend(head));
    arm(&mut pose, -1.0, left);
    arm(&mut pose, 1.0, right);
    pose
}

/// Such a round. It is all too much.
pub fn faint(t: f32) -> Pose {
    let b = beats(t).rem_euclid(24.0);
    let mut pose = Pose::default();
    let sway = (b * PI / 2.0).sin() * soft(part(b, 1.0, 5.0)) * (1.0 - part(b, 7.0, 8.0));
    // Slowly at first, like a tree.
    let fall = part(b, 7.2, 10.0).powi(3);
    let bounce = bump(b, 10.0, 10.7) * 0.09 + bump(b, 10.7, 11.1) * 0.03;
    let rise = soft(part(b, 17.4, 18.8));
    let down = fall - bounce;
    let angle = down * (FRAC_PI_2 - 0.03);
    // Around the heels.
    pose.sink = 1.0 - angle.cos() * 1.0;
    pose.hips = Vec3::new(sway * 0.05, 0.08 * angle.sin(), 0.80 * angle.sin() - 0.4 * angle.sin());
    pose.turn(Hips, Quat::from_rotation_z(-sway * 0.10) * Quat::from_rotation_x(angle));
    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        let twitch = if i == 1 { bump(b, 11.2, 11.8) * 0.55 } else { 0.0 };
        pose.leg(side, twitch * 1.2, 0.07 + sway * side * 0.06 + down * 0.10, twitch);
    }
    pose.turn(Torso, bend([-0.12 * part(b, 2.0, 6.0) * (1.0 - fall), sway * 0.12, 0.0, 0.0]));
    // The back of a hand to the brow, the other one looking for something to hold.
    let brow = soft(part(b, 1.0, 3.0)) * (1.0 - soft(part(b, 9.2, 10.0)));
    let mix = |a: [f32; 4], c: [f32; 4], share: f32| -> [f32; 4] { std::array::from_fn(|i| a[i] + (c[i] - a[i]) * share) };
    let flat = [0.05, 1.45, 0.15, 0.0];
    let lies = soft(part(b, 8.8, 10.0));
    arm(&mut pose, 1.0, mix(mix(EASY, [2.15, 0.35, 1.75, 0.75], brow), flat, lies));
    let grope = (b * 5.0).sin() * 0.18 * part(b, 4.0, 5.0);
    // Is anybody looking? One finger goes up: still alive.
    let finger = soft(part(b, 14.0, 14.6)) * (1.0 - soft(part(b, 16.6, 17.4)));
    let wag = (b * PI * 2.0).sin() * 0.25 * finger;
    let seeks = soft(part(b, 3.5, 5.0)) * (1.0 - fall);
    let held = mix(mix(EASY, [0.55 + grope, 0.95 + grope, 0.35, 0.0], seeks), flat, lies);
    arm(&mut pose, -1.0, mix(held, [1.55, 0.05 + wag, 0.05, 0.0], finger));
    let peek = soft(part(b, 12.4, 12.9)) * (1.0 - soft(part(b, 13.5, 13.8)));
    pose.turn(Head, bend([
        -0.30 * brow * (1.0 - fall) + peek * 0.85,
        0.25 * brow * (1.0 - fall),
        -0.35 * brow * (1.0 - fall) + peek * (0.5 * (b * 4.0).sin()) + lies * (1.0 - peek) * 0.35,
        0.0,
    ]));
    if rise > 0.0 {
        // Up by way of a squat, and nothing ever happened.
        let up = soft(part(b, 18.6, 20.6));
        let dust = bump(b, 20.4, 22.6);
        let mut squat = Pose::default();
        let hips = Vec3::new(0.0, 0.74 * (1.0 - up) + 0.02, 0.30 * (1.0 - up));
        stand(&mut squat, hips, Quat::IDENTITY, [[-0.17, 0.0, 0.0, 0.0], [0.17, 0.0, 0.0, 0.0]]);
        squat.turn(Torso, bend([0.75 * (1.0 - up) + dust * 0.25, 0.0, 0.0, 0.0]));
        squat.turn(Head, bend([-0.45 * (1.0 - up) + dust * 0.3, 0.0, dust * (b * PI).sin() * 0.5, 0.0]));
        for side in [-1.0, 1.0] {
            let reach = [0.95, 0.15, 0.25, 0.0];
            let pat = [0.35 + (b * TAU).sin() * 0.25, 0.10, 0.75, 0.3];
            arm(&mut squat, side, mix(mix(reach, EASY, up), pat, dust));
        }
        pose = pose.blend(&squat, rise);
    }
    pose
}

/// It starts out as a lovely swing.
pub fn perfect_swing(t: f32) -> Pose {
    let b = beats(t).rem_euclid(20.0);
    let mut pose = Pose::default();
    // Waggle, back, down and through, and then nobody stops it.
    let waggle = (b * PI * 1.5).sin() * 0.09 * (1.0 - part(b, 3.2, 3.8));
    let back = soft(part(b, 3.8, 6.0));
    let hit = part(b, 6.4, 7.0).powi(2);
    let spin = part(b, 7.0, 11.0);
    let whirl = 1.0 - (1.0 - spin).powi(2);
    let wobble = soft(part(b, 10.4, 11.4)) * (1.0 - soft(part(b, 14.6, 16.0)));
    let set = 1.0 - soft(part(b, 10.4, 11.6)) + soft(part(b, 17.2, 19.0));
    let turned = if b > 12.0 { 0.0 } else { back * 0.55 - hit * 1.25 - whirl * (TAU * 2.0 - 0.70) };
    // Another go: hands back on the club.
    let again = 1.0 - soft(part(b, 17.0, 19.4));
    let (back, hit) = (back * again, hit * again);
    let (dizzy, dizzy_too) = ((b * 3.1).sin() * wobble, (b * 2.3 + 1.0).cos() * wobble);
    let feet = if (7.0..11.0).contains(&b) {
        // On one heel, the other leg out for balance.
        let out = bump(b, 7.0, 11.0);
        [[-0.17, 0.0, 0.0, 0.0], [0.19 + out * 0.45, -0.05, out * 0.45, 0.0]]
    } else {
        let stagger = |late: f32| ((b * PI + late).sin().max(0.0)) * 0.12 * wobble;
        [[-0.19 + dizzy * 0.10, 0.0, stagger(0.0), 0.0], [0.19 + dizzy * 0.10, dizzy_too * 0.1, stagger(PI), hit * 0.7 * (1.0 - part(b, 11.0, 11.5))]]
    };
    let turn = Quat::from_rotation_y(turned);
    let hips = Vec3::new(-back * 0.05 * (1.0 - hit) + dizzy * 0.16, 0.12 - hit * 0.05 * set + wobble * 0.10, 0.05 * set + dizzy_too * 0.10);
    if (7.0..11.0).contains(&b) {
        // The feet turn along with the rest.
        let turning = feet.map(|[x, z, up, heel]| {
            let p = turn * Vec3::new(x, 0.0, z);
            [p.x, p.z, up, heel]
        });
        stand(&mut pose, hips, turn, turning);
    } else {
        let some = Quat::from_rotation_y(wrap(turned) * if b < 11.0 { 0.45 } else { 1.0 - part(b, 11.0, 12.0) });
        stand(&mut pose, hips, some, feet);
    }
    let arms = back * 1.0 - hit * 2.0;
    pose.turn(Torso, bend([
        0.42 * set.min(1.0) - hit * 0.45 * (1.0 - part(b, 10.0, 11.0)) + wobble * 0.15,
        dizzy * 0.35,
        (back * 0.75 - hit * 1.45) * (1.0 - part(b, 10.0, 11.0)) + dizzy * 0.2,
        0.0,
    ]));
    // Both hands on the club all the way, and out to the sides once it has gone.
    let lost = soft(part(b, 8.6, 9.4)) * (1.0 - soft(part(b, 16.8, 18.6)));
    let mix = |a: [f32; 4], c: [f32; 4], share: f32| -> [f32; 4] { std::array::from_fn(|i| a[i] + (c[i] - a[i]) * share) };
    // Where did it go?
    let look = soft(part(b, 15.2, 15.8)) * (1.0 - soft(part(b, 17.6, 18.2)));
    for side in [-1.0, 1.0] {
        let lift = back * 1.35 * (1.0 - hit) + hit * 1.9;
        let hold = [0.55 + lift, -0.12 + side * (waggle - arms * 0.35), 0.15 + back * (1.0 - hit) * if side > 0.0 { 1.1 } else { 0.2 }, 0.30];
        let out = [0.25 + dizzy * side * 0.6, 1.25 + dizzy_too * 0.4 * side, 0.35, 0.0];
        let mut now = mix(hold, out, lost);
        if side > 0.0 {
            now = mix(now, [2.15, 0.55, 1.95, 0.85], look);
        } else {
            now = mix(now, [-0.35, 0.75, 1.75, 0.9], look);
        }
        arm(&mut pose, side, now);
    }
    pose.turn(Head, bend([
        0.35 * set.min(1.0) * (1.0 - hit) + dizzy_too * 0.35 - look * 0.20,
        dizzy * -0.45,
        -turned.clamp(-0.55, 0.55) * 0.9 * (1.0 - wobble) * (1.0 - hit) + look * (b * 1.9).sin() * 0.8,
        0.0,
    ]));
    pose
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// Down it goes. The floor has never been this clean.
pub fn worm(t: f32) -> Pose {
    let b = beats(t).rem_euclid(24.0);
    let mut pose = Pose::default();
    // Shakes out the arms, dives, goes, and jumps back up.
    let warm = 1.0 - part(b, 3.0, 4.0);
    let dive = soft(part(b, 3.4, 5.2)) * (1.0 - soft(part(b, 20.4, 21.8)));
    let goes = soft(part(b, 4.8, 5.8)) * (1.0 - soft(part(b, 19.6, 20.4)));
    let (air, up) = (bump(b, 3.6, 5.2), bump(b, 20.4, 22.2));
    let bounce = (b * PI).sin().abs();
    let phase = b * PI;
    // Each part of the body follows the one before it.
    let wave = |i: f32| (phase - i * 1.05).sin() * 0.52 * goes;
    let (chest, hip, thigh, shin) = (wave(0.0), wave(1.0), wave(2.0), wave(3.0));
    let flat = FRAC_PI_2 * dive;
    let forward = bump(b, 6.0, 19.0) * 0.10 * (b * 0.8).sin();
    pose.turn(Hips, Quat::from_rotation_x(-flat + hip));
    pose.turn(Torso, Quat::from_rotation_x(chest - hip + 0.18 * goes));
    pose.sink = dive * 0.93 + (1.0 - dive) * 0.08 * bounce * warm - up * 0.10 * (1.0 - dive);
    let catch = bump(b, 4.6, 5.9) * 0.07;
    let crest = (phase - 1.3).sin() * 0.5 + 0.5;
    pose.hips = Vec3::new(0.0, dive * 0.06 + catch + crest * 0.20 * goes + air * 0.28 + up * 0.18, dive * 0.05 - forward);
    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        let (upper, lower, foot, _) = LEGS[i];
        let kick = air * 0.35;
        pose.leg(side, (1.0 - dive) * 0.08 * bounce * warm * 2.0, 0.08, (1.0 - dive) * 0.16 * bounce * warm * 2.0);
        if dive > 0.01 {
            let a = Quat::from_rotation_z(side * 0.08) * Quat::from_rotation_x((thigh - hip) * 0.9 - kick);
            let k = Quat::from_rotation_x((shin - thigh).min(0.1) * 0.9 - 0.12 * goes - up * 0.8);
            let (was, knee) = (pose.joints[upper as usize], pose.joints[lower as usize]);
            pose.turn(upper, was.slerp(a, dive)).turn(lower, knee.slerp(k, dive));
            pose.turn(foot, Quat::from_rotation_x(-0.9 * dive));
        }
        // Loose on the way in, then planted next to the chest.
        let shake = (b * TAU + side).sin() * 0.35 * warm;
        let loose = [0.35 + shake, 0.35, 0.9 + shake, 0.2];
        let press = [-0.3 + chest * 1.8, 0.42, 1.9 - chest * 1.2, 0.0];
        let hail = [2.7, 0.4, 0.3, 0.0];
        let end = soft(part(b, 21.4, 22.2)) * (1.0 - soft(part(b, 23.3, 24.0)));
        arm(&mut pose, side, std::array::from_fn(|n| {
            let a = loose[n] + (press[n] - loose[n]) * dive;
            a + (hail[n] - a) * end
        }));
    }
    // Chin up, or it hurts.
    pose.turn(Head, Quat::from_rotation_x(0.75 * dive - chest * 0.5 * goes - 0.12 * bounce * warm * (1.0 - dive)));
    pose
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::rig::Joint;

    /// Nobody dances through the floor, and no dance jumps, not even where it starts over.
    #[test]
    fn every_dance_stays_on_the_ground_and_in_one_piece() {
        let who = crate::people::Character::default();
        let frame = crate::people::parts::build(&who).0;
        for part in crate::people::parts::table(crate::people::Slot::Celebration) {
            let crate::people::parts::Make::Move(dance) = part.make else { panic!("{} is no dance", part.key) };
            let mut worst = (0.0, 0);
            let mut last: Option<[Transform; crate::people::rig::JOINTS]> = None;
            for i in 0..60 * 16 {
                let places = dance(i as f32 / 60.0).places(&frame);
                for joint in Joint::ALL {
                    let p = places[joint as usize].translation;
                    assert!(p.is_finite() && p.y > -0.01 && p.y < 2.6 && p.xz().length() < 1.7, "{} {joint:?} at {p} after {i}", part.key);
                    if let Some(last) = last {
                        let far = p.distance(last[joint as usize].translation);
                        worst = if far > worst.0 { (far, i) } else { worst };
                    }
                }
                last = Some(places);
            }
            assert!(worst.0 < 0.30, "{} jumps {worst:?}", part.key);
        }
    }
}
