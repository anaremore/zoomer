//! The skeleton: fifteen rigid limbs that hang from named joints, and the poses that
//! move them. A pose is a plain function of time, so walking can be added the same way.
//!
//! People stand at the origin with their feet on y = 0 and face -z, like the cars.
//! Every limb is drawn hanging down from its own joint.

use std::{collections::VecDeque, sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}}};

use bevy::{
    camera::visibility::RenderLayers,
    prelude::*,
    tasks::{Task, block_on, poll_once},
};

use super::{Character, Slot, glasses::Living, fine::Shows, heads, parts};
use crate::art::Shape;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    Hips,
    Torso,
    Head,
    ArmL,
    ArmR,
    ForearmL,
    ForearmR,
    HandL,
    HandR,
    ThighL,
    ThighR,
    ShinL,
    ShinR,
    FootL,
    FootR,
}
use Joint::*;

pub const JOINTS: usize = 15;
/// Upper arm, forearm, hand and side, then the same for thigh, shin and foot.
pub const ARMS: [(Joint, Joint, Joint, f32); 2] =
    [(ArmL, ForearmL, HandL, -1.0), (ArmR, ForearmR, HandR, 1.0)];
pub const LEGS: [(Joint, Joint, Joint, f32); 2] =
    [(ThighL, ShinL, FootL, -1.0), (ThighR, ShinR, FootR, 1.0)];

impl Joint {
    /// Parents come before their children.
    pub const ALL: [Joint; JOINTS] = [
        Hips, Torso, Head, ArmL, ArmR, ForearmL, ForearmR, HandL, HandR, ThighL, ThighR, ShinL,
        ShinR, FootL, FootR,
    ];

    fn parent(self) -> Option<Joint> {
        Some(match self {
            Hips => return None,
            Torso | ThighL | ThighR => Hips,
            Head | ArmL | ArmR => Torso,
            ForearmL => ArmL,
            ForearmR => ArmR,
            HandL => ForearmL,
            HandR => ForearmR,
            ShinL => ThighL,
            ShinR => ThighR,
            FootL => ShinL,
            FootR => ShinR,
        })
    }
}

/// How somebody is built, in meters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub thigh: f32,
    pub shin: f32,
    pub torso: f32,
    /// Half the distance between the shoulders.
    pub shoulders: f32,
    /// Half width and half depth.
    pub chest: (f32, f32),
    pub waist: (f32, f32),
    pub arm: f32,
    pub forearm: f32,
    /// How thick the limbs are.
    pub arm_radius: f32,
    pub leg_radius: f32,
    /// Size of the head compared to a normal one.
    pub head: f32,
}

/// From the ankle to the ground.
pub const ANKLE: f32 = 0.08;

impl Frame {
    /// Where a joint sits, measured from its parent.
    fn rest(&self, joint: Joint) -> Vec3 {
        let v = Vec3::new;
        let hip = self.waist.0 * 0.5;
        match joint {
            Hips => v(0.0, self.thigh + self.shin + ANKLE, 0.0),
            Torso => Vec3::ZERO,
            Head => v(0.0, self.torso, 0.0),
            ArmL => v(-self.shoulders, self.torso - 0.05, 0.0),
            ArmR => v(self.shoulders, self.torso - 0.05, 0.0),
            ForearmL | ForearmR => v(0.0, -self.arm, 0.0),
            HandL | HandR => v(0.0, -self.forearm, 0.0),
            ThighL => v(-hip, 0.0, 0.0),
            ThighR => v(hip, 0.0, 0.0),
            ShinL | ShinR => v(0.0, -self.thigh, 0.0),
            FootL | FootR => v(0.0, -self.shin, 0.0),
        }
    }
}

/// How far every joint is turned, and where the hips are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub joints: [Quat; JOINTS],
    pub hips: Vec3,
    /// Lowers the hips by this share of the legs.
    pub sink: f32,
}

impl Default for Pose {
    /// Standing easy.
    fn default() -> Self {
        let mut pose = Self { joints: [Quat::IDENTITY; JOINTS], hips: Vec3::ZERO, sink: 0.0 };
        for side in [-1.0, 1.0] {
            pose.arm(side, 0.06, 0.14, 0.18);
            pose.leg(side, 0.0, 0.07, 0.0);
        }
        pose
    }
}

fn pick(limbs: [(Joint, Joint, Joint, f32); 2], side: f32) -> (Joint, Joint, Joint) {
    let (a, b, c, _) = limbs[usize::from(side > 0.0)];
    (a, b, c)
}

impl Pose {
    pub fn turn(&mut self, joint: Joint, by: Quat) -> &mut Self {
        self.joints[joint as usize] = by;
        self
    }

    /// Turns the head that far to the right and up, however the body leans, and no further than a neck goes.
    pub fn look(&mut self, (side, up): (f32, f32)) -> &mut Self {
        let body = self.joints[Hips as usize] * self.joints[Torso as usize];
        let around = body.inverse() * Quat::from_rotation_y(-side.clamp(-NECK.0, NECK.0)) * body;
        let head = around * self.joints[Head as usize] * Quat::from_rotation_x(up.clamp(-NECK.1, NECK.1));
        self.turn(Head, head)
    }

    /// Swings an arm forward and out from the side, with the elbow bent. In radians:
    /// half a turn forward points it at the sky.
    pub fn arm(&mut self, side: f32, forward: f32, out: f32, elbow: f32) -> &mut Self {
        let (arm, forearm, _) = pick(ARMS, side);
        self.turn(arm, Quat::from_rotation_z(side * out) * Quat::from_rotation_x(forward));
        self.turn(forearm, Quat::from_rotation_x(elbow))
    }

    /// The same for a leg. The foot stays level with the ground.
    pub fn leg(&mut self, side: f32, forward: f32, out: f32, knee: f32) -> &mut Self {
        let (thigh, shin, foot) = pick(LEGS, side);
        self.turn(thigh, Quat::from_rotation_z(side * out) * Quat::from_rotation_x(forward));
        self.turn(shin, Quat::from_rotation_x(-knee));
        self.turn(foot, Quat::from_rotation_x(knee - forward))
    }

    /// Bends an arm so that its hand is at a point measured from between the feet, or
    /// as near as the arm goes. The elbow hangs down and out.
    pub fn reach(&mut self, frame: &Frame, side: f32, to: Vec3) -> &mut Self {
        self.reach_with(frame, side, to, 0.5)
    }

    /// The same with the elbow that far out: 0 hangs straight down.
    pub fn reach_with(&mut self, frame: &Frame, side: f32, to: Vec3, out: f32) -> &mut Self {
        let (arm, forearm, hand) = pick(ARMS, side);
        let torso = self.places(frame)[Torso as usize].compute_affine().inverse();
        let shoulder = frame.rest(arm);
        // The palm is a little beyond the wrist.
        let (a, b) = (frame.arm, frame.forearm + 0.05);
        let way = torso.transform_point3(to) - shoulder;
        let far = way.length().clamp((a - b).abs() + 0.02, (a + b) * 0.995);
        let way = way.normalize_or(Vec3::NEG_Y);
        let along = (a * a - b * b + far * far) / (2.0 * far);
        let bend = (a * a - along * along).max(0.0).sqrt();
        let down = Vec3::new(side * out, -1.0, 0.15).reject_from(way).normalize_or(Vec3::Z);
        let elbow = way * along + down * bend;
        let first = Quat::from_rotation_arc(Vec3::NEG_Y, elbow.normalize());
        let second = first.inverse() * (way * far - elbow).normalize();
        self.turn(arm, first);
        self.turn(forearm, Quat::from_rotation_arc(Vec3::NEG_Y, second));
        self.turn(hand, Quat::IDENTITY)
    }

    /// Bends an arm by where its elbow goes, and points the forearm at something, both measured as in `reach`.
    pub fn bend(&mut self, frame: &Frame, side: f32, elbow: Vec3, to: Vec3) -> &mut Self {
        let (arm, forearm, hand) = pick(ARMS, side);
        let torso = self.places(frame)[Torso as usize].compute_affine().inverse();
        let way = (torso.transform_point3(elbow) - frame.rest(arm)).normalize_or(Vec3::NEG_Y);
        let first = Quat::from_rotation_arc(Vec3::NEG_Y, way);
        let rest = torso.transform_point3(to) - frame.rest(arm) - way * frame.arm;
        let second = first.inverse() * rest.normalize_or(Vec3::NEG_Y);
        self.turn(arm, first).turn(forearm, Quat::from_rotation_arc(Vec3::NEG_Y, second)).turn(hand, Quat::IDENTITY)
    }

    /// The same for a leg, whose knee goes up and out. `toes` is how the foot stands.
    pub fn step(&mut self, frame: &Frame, side: f32, to: Vec3, toes: Quat) -> &mut Self {
        self.tread(frame, side, to, toes, Vec3::new(side * 0.35, 0.3, -1.0))
    }

    /// The same with the knee going that way.
    pub fn tread(&mut self, frame: &Frame, side: f32, to: Vec3, toes: Quat, knee: Vec3) -> &mut Self {
        let (thigh, shin, foot) = pick(LEGS, side);
        let hips = self.place(frame, Hips).compute_affine().inverse();
        let hip = frame.rest(thigh);
        let (a, b) = (frame.thigh, frame.shin);
        let way = hips.transform_point3(to) - hip;
        let far = way.length().clamp((a - b).abs() + 0.02, (a + b) * 0.998);
        let way = way.normalize_or(Vec3::NEG_Y);
        let along = (a * a - b * b + far * far) / (2.0 * far);
        let bend = (a * a - along * along).max(0.0).sqrt();
        let up = knee.reject_from(way).normalize_or(Vec3::NEG_Z);
        let knee = way * along + up * bend;
        let first = Quat::from_rotation_arc(Vec3::NEG_Y, knee.normalize());
        let second = Quat::from_rotation_arc(Vec3::NEG_Y, first.inverse() * (way * far - knee).normalize());
        let level = (self.joints[Hips as usize] * first * second).inverse();
        self.turn(thigh, first).turn(shin, second).turn(foot, level * toes)
    }

    /// Bends both knees with the feet staying where they are.
    pub fn crouch(&mut self, angle: f32) -> &mut Self {
        for side in [-1.0, 1.0] {
            self.leg(side, angle, 0.08, angle * 2.0);
        }
        self.sink = 1.0 - angle.cos();
        self
    }

    pub fn blend(&self, to: &Pose, share: f32) -> Pose {
        Pose {
            joints: std::array::from_fn(|i| self.joints[i].slerp(to.joints[i], share)),
            hips: self.hips.lerp(to.hips, share),
            sink: self.sink.lerp(to.sink, share),
        }
    }

    /// A joint's place, measured from its parent.
    pub fn place(&self, frame: &Frame, joint: Joint) -> Transform {
        let mut at = frame.rest(joint);
        if joint == Hips {
            at += self.hips - Vec3::Y * self.sink * (frame.thigh + frame.shin);
        }
        let size = if joint == Head { frame.head } else { 1.0 };
        Transform::from_translation(at)
            .with_rotation(self.joints[joint as usize])
            .with_scale(Vec3::splat(size))
    }

    /// Every joint's place, measured from the ground between the feet.
    pub fn places(&self, frame: &Frame) -> [Transform; JOINTS] {
        let mut all = [Transform::IDENTITY; JOINTS];
        for joint in Joint::ALL {
            let parent = joint.parent().map_or(Transform::IDENTITY, |p| all[p as usize]);
            all[joint as usize] = parent * self.place(frame, joint);
        }
        all
    }
}

/// How far a head turns to a side, and up or down.
const NECK: (f32, f32) = (1.15, 0.45);

// ------------------------------------------------------------------- Poses

/// Nobody breathes or looks around, so that pictures of the same card can be compared. See `poised` in `postcards.rs`.
pub static POISED: AtomicBool = AtomicBool::new(false);

pub fn idle(t: f32) -> Pose {
    let t = if POISED.load(Relaxed) { 0.0 } else { t };
    let mut pose = Pose::default();
    let breath = (t * 1.9).sin();
    pose.hips.x = (t * 0.7).sin() * 0.012;
    for side in [-1.0, 1.0] {
        pose.arm(side, 0.06 + breath * 0.02, 0.16 + breath * 0.015, 0.22);
    }
    pose.turn(Torso, Quat::from_rotation_x(breath * 0.012));
    // Looks around, holding each glance for a moment.
    let glance = ((t * 0.6).sin() * 2.5).clamp(-1.0, 1.0) * 0.35;
    pose.turn(Head, Quat::from_rotation_y(glance) * Quat::from_rotation_x(breath * 0.02));
    pose
}

pub fn wave(t: f32) -> Pose {
    let mut pose = idle(t);
    pose.turn(ArmR, Quat::from_rotation_z(2.35));
    pose.turn(ForearmR, Quat::from_rotation_z(0.35 + (t * 9.0).sin() * 0.4));
    pose.turn(Head, Quat::from_rotation_z(-0.12));
    pose
}

pub fn fist_pump(t: f32) -> Pose {
    let mut pose = Pose::default();
    // Up slowly, then down hard.
    let beat = (t * 1.6).fract();
    let up = if beat < 0.6 { (beat / 0.6 * 3.14).sin().powf(0.6) } else { 0.0 };
    pose.crouch(0.38 - up * 0.3);
    pose.arm(1.0, 0.7 + up * 2.0, 0.25, 2.1 - up * 1.4);
    pose.arm(-1.0, 0.2, 0.3, 1.9);
    pose.turn(Torso, Quat::from_rotation_x(-0.22 + up * 0.3));
    pose.turn(Head, Quat::from_rotation_x(0.1 + up * 0.25));
    pose
}

/// Runs in a circle on the spot with both arms out.
pub fn aeroplane(t: f32) -> Pose {
    let mut pose = Pose::default();
    let bank = (t * 2.2).sin() * 0.32;
    for side in [-1.0, 1.0] {
        pose.arm(side, 0.0, 1.5, 0.05);
        let stride = (t * 11.0).sin() * side;
        pose.leg(side, stride * 0.55 + 0.15, 0.04, 0.5 - stride * 0.45);
    }
    pose.turn(Torso, Quat::from_rotation_z(bank) * Quat::from_rotation_x(-0.2));
    pose.turn(Head, Quat::from_rotation_z(-bank * 0.6) * Quat::from_rotation_x(0.15));
    pose.turn(Hips, Quat::from_rotation_y(bank * 1.4));
    pose.hips.y = (t * 22.0).sin().abs() * 0.05;
    // Legs spread wide reach less far down.
    pose.sink = (t * 11.0).sin().powi(2) * 0.17;
    pose
}

/// Sweeps one arm across and bends down, then comes back up for more applause.
pub fn bow(t: f32) -> Pose {
    let mut pose = Pose::default();
    let down = ((t * 1.7 - 1.5).sin() * 0.9 + 0.5).clamp(0.0, 1.0);
    pose.turn(Torso, Quat::from_rotation_x(-1.05 * down));
    pose.turn(Head, Quat::from_rotation_x(-0.25 * down));
    pose.arm(1.0, 0.5 + down * 0.3, 1.5 - down * 1.4, 0.3 + down * 1.3);
    pose.turn(
        ForearmR,
        Quat::from_rotation_y(1.1 * down) * Quat::from_rotation_x(0.3 + down * 1.3),
    );
    pose.arm(-1.0, -0.6 * down, 0.3 + 0.5 * down, 0.4);
    pose.leg(1.0, 0.25 * down, 0.06, 0.0);
    pose.leg(-1.0, -0.12 * down, 0.06, 0.12 * down);
    pose
}

pub fn slow_clap(t: f32) -> Pose {
    let mut pose = Pose::default();
    // Apart for most of it, then together all at once.
    let apart = (t * 0.95).fract().mul_add(3.14, 0.0).sin().powf(0.5);
    for (arm, forearm, _, side) in ARMS {
        pose.turn(arm, Quat::from_rotation_z(side * 0.12) * Quat::from_rotation_x(0.45));
        pose.turn(
            forearm,
            Quat::from_rotation_y(side * (0.72 - apart * 0.6)) * Quat::from_rotation_x(1.35),
        );
    }
    pose.turn(Head, Quat::from_rotation_x((t * 2.98).sin() * 0.06 + 0.05));
    pose.turn(Torso, Quat::from_rotation_x(0.05));
    pose
}

/// One hand behind the head, the other watering the lawn in jerks.
pub fn sprinkler(t: f32) -> Pose {
    let mut pose = Pose::default();
    let turn = (t * 0.45).fract();
    // Five clicks one way, then a quick sweep back.
    let sweep = if turn < 0.8 { (turn / 0.8 * 5.0).floor() / 5.0 } else { (1.0 - turn) * 4.0 };
    let bounce = (t * 11.0).sin().abs();
    pose.crouch(0.12 + bounce * 0.12);
    pose.turn(Torso, Quat::from_rotation_y(0.8 - sweep * 1.6));
    pose.arm(1.0, 1.5, 0.15, 0.05);
    pose.arm(-1.0, 1.0, 1.5, 2.3);
    pose.turn(Head, Quat::from_rotation_y(-0.2));
    pose
}

/// Every joint at right angles, and nothing moves until the next beat.
pub fn robot(t: f32) -> Pose {
    // For each beat: both arms forward, out and bent, then how far the body is turned.
    const MOVES: [([f32; 3], [f32; 3], f32); 6] = [
        ([1.57, 0.1, 0.0], [0.0, 0.1, 1.57], 0.0),
        ([0.0, 0.1, 1.57], [1.57, 0.1, 0.0], 0.0),
        ([0.0, 1.3, 1.57], [0.0, 1.3, 1.57], 0.6),
        ([0.0, 1.3, 1.57], [0.0, 1.3, 1.57], -0.6),
        ([1.57, 0.1, 1.57], [1.57, 0.1, 1.57], 0.0),
        ([0.0, 0.1, 1.57], [0.0, 0.1, 1.57], 0.0),
    ];
    let beat = t / 0.5;
    // A jerk at the start of each beat.
    let share = (beat.fract() * 5.0).min(1.0);
    let read = |i: usize| {
        let (left, right, turn) = MOVES[i % MOVES.len()];
        let mut pose = Pose::default();
        pose.arm(-1.0, left[0], left[1], left[2]);
        pose.arm(1.0, right[0], right[1], right[2]);
        pose.turn(Torso, Quat::from_rotation_y(turn));
        pose.turn(Head, Quat::from_rotation_y(-turn * 0.5));
        pose
    };
    let now = beat as usize;
    let mut pose = read(now + MOVES.len() - 1).blend(&read(now), share);
    pose.hips.y = -0.012 * (share * 3.14).sin();
    pose
}

/// Thumbs in the armpits, elbows up and down.
pub fn chicken(t: f32) -> Pose {
    let mut pose = Pose::default();
    let flap = (t * 12.0).sin();
    // Now and then it finds something on the ground.
    let peck = (t * 1.4).sin().max(0.0).powi(3);
    pose.crouch(0.32 + flap.abs() * 0.10 + peck * 0.15);
    for side in [-1.0, 1.0] {
        pose.arm(side, -0.25, 0.95 + flap * 0.35, 2.45);
    }
    pose.turn(Torso, Quat::from_rotation_y((t * 3.0).sin() * 0.35) * Quat::from_rotation_x(-0.25 - peck * 0.45));
    pose.turn(Head, Quat::from_rotation_x(0.2 - (t * 12.0).cos() * 0.12));
    pose
}

pub fn guitar(t: f32) -> Pose {
    let mut pose = Pose::default();
    let beat = t * 7.0;
    // Leans back for the high notes.
    let solo = (t * 0.9).sin() * 0.5 + 0.5;
    pose.crouch(0.22 + beat.sin().abs() * 0.08);
    pose.arm(-1.0, 0.95, 0.75, 1.0 + (t * 2.3).sin() * 0.25);
    pose.turn(ArmR, Quat::from_rotation_z(0.35) * Quat::from_rotation_x(0.15));
    let strum = (beat * 2.0).sin() * 0.35;
    pose.turn(ForearmR, Quat::from_rotation_y(0.95) * Quat::from_rotation_x(1.35 + strum));
    pose.turn(Torso, Quat::from_rotation_z(0.10) * Quat::from_rotation_x(-0.2 + solo * 0.5));
    pose.turn(Head, Quat::from_rotation_x(beat.sin() * 0.28 * (1.0 - solo) + solo * 0.2));
    pose
}

/// One foot slides back flat while the other waits on its toes.
pub fn moonwalk(t: f32) -> Pose {
    let mut pose = Pose::default();
    let step = t * 1.3;
    let slide = step.fract();
    let side = if step as i32 % 2 == 0 { 1.0 } else { -1.0 };
    let ease = slide * slide * (3.0 - 2.0 * slide);
    // From in front to behind.
    let flat = 0.26 - ease * 0.52;
    pose.leg(side, flat, 0.05, 0.0);
    let bent = 0.55;
    pose.leg(-side, bent - flat * 0.8, 0.05, bent * 1.55);
    let toes = Quat::from_rotation_x(-0.55);
    let foot = LEGS[usize::from(side < 0.0)].2;
    pose.joints[foot as usize] *= toes;
    pose.sink = 0.035;
    pose.hips.x = -side * 0.03 * (slide * 3.14).sin();
    for arm in [-1.0, 1.0] {
        pose.arm(arm, 0.1 + arm * side * (0.5 - ease) * 0.7, 0.18, 0.55);
    }
    pose.turn(Torso, Quat::from_rotation_y(side * (ease - 0.5) * 0.35) * Quat::from_rotation_x(-0.12));
    pose.turn(Head, Quat::from_rotation_x(-0.22));
    pose
}

// ------------------------------------------------------------------ People

/// Someone in the world. Change `pose` and their limbs follow.
#[derive(Component)]
pub struct Person {
    pub frame: Frame,
    pub pose: Pose,
    /// How exciting it is at the moment, 0..1, for glasses that care.
    pub thrill: f32,
    /// How far their mouth is open while they talk, 0..1, and how wide it is, from -1 for "oo" to 1 for "ee". Only those who
    /// were made for a look from close by can.
    pub says: f32,
    pub wide: f32,
}

/// A piece of glasses that never keep still.
#[derive(Component)]
struct Lively(Entity, &'static Living, usize);

/// The lower lip, the chin and the beard of somebody, how far it is open, and how wide their lips are.
#[derive(Component)]
struct Jaw(Entity, f32, f32);

/// The upper or the lower lip of whoever has this jaw, for each of the sounds: see `heads::lips`.
#[derive(Component)]
struct Lip(Entity, Vec<Handle<Mesh>>);

#[derive(Component)]
pub struct Limb(pub Entity, pub Joint);

/// What there is around the head of whoever drives.
#[derive(Clone, Copy, PartialEq)]
pub enum Room {
    Under(f32),
    Open,
}

/// What is to be made of somebody.
#[derive(Clone, Copy, PartialEq)]
pub enum Order {
    /// All their limbs, their jaw, and what moves on their glasses. In a car there is so much room above the chin, and on a bike
    /// nothing is behind the head.
    Whole { near: bool, indoors: Option<Room> },
    /// Their hands with fingers, for all that they show, and how closely those go around what they hold.
    Hands { snug: f32 },
}

impl Order {
    fn count(self, it: &Character) -> usize {
        match self {
            Order::Whole { near, .. } => JOINTS + 1 + it.part(Slot::Glasses).living.map_or(0, |l| l.count) + if near && parts::has_lips(it) { 2 * heads::SPREADS } else { 0 },
            Order::Hands { .. } => 2 * Shows::ALL.len(),
        }
    }

    pub(super) fn make(self, it: &Character) -> Vec<Shape> {
        let (near, indoors) = match self {
            Order::Whole { near, indoors } => (near, indoors),
            Order::Hands { snug } => {
                let hands = parts::hands(it, snug).into_iter().flatten().flatten();
                return hands.map(|mut hand| std::mem::take(hand.brighten())).collect();
            }
        };
        let seated = matches!(indoors, Some(Room::Under(_)));
        let (mut limbs, jaw, lips) = if near {
            parts::talker(it, seated)
        } else if seated {
            let (_, limbs, jaw) = parts::seated(it, false);
            (limbs, jaw, Vec::new())
        } else {
            (parts::build(it).1, Shape::new(), Vec::new())
        };
        if let Some(Room::Under(room)) = indoors {
            let head = &mut limbs[Head as usize];
            // A tall hat keeps its shape and ends at the roof, as if the rest of it went on in there.
            if head.bounds().1.y > room {
                *head = head.cut_off(room);
            }
        }
        let lively = it.part(Slot::Glasses).living.into_iter().flat_map(|living| (0..living.count).map(|i| {
            let mut piece = Shape::new();
            (living.draw)(i, &mut piece, it.paint(Slot::Glasses, 0), it.paint(Slot::Glasses, 1));
            piece
        }));
        let mut all: Vec<_> = limbs.into_iter().chain([jaw]).chain(lively).chain(lips.into_iter().flatten()).collect();
        if indoors.is_some() {
            all.iter_mut().for_each(|shape| _ = shape.brighten());
        }
        all
    }
}

/// Everybody is made on another thread, and is there a moment later: some take longer than a picture may. Whoever was made
/// lately is kept, so that nobody vanishes for that moment when their car changes, and so that twins share what they are.
#[derive(Resource, Default)]
pub struct Wardrobe {
    kept: VecDeque<(Character, Order, Vec<Handle<Mesh>>)>,
    work: Vec<Task<Vec<(Handle<Mesh>, Mesh)>>>,
}

impl Wardrobe {
    const MOST: usize = 24;

    /// Whether somebody is still being made.
    pub fn is_busy(&self) -> bool {
        !self.work.is_empty()
    }
}

/// What somebody looks like, for what is there already to wear it.
pub fn made(world: &mut World, it: &Character, order: Order) -> Vec<Handle<Mesh>> {
    world.init_resource::<Wardrobe>();
    let mut wardrobe = world.resource_mut::<Wardrobe>();
    if let Some(at) = wardrobe.kept.iter().position(|k| k.0 == *it && k.1 == order) {
        let found = wardrobe.kept.remove(at).unwrap();
        let handles = found.2.clone();
        wardrobe.kept.push_front(found);
        return handles;
    }
    let meshes = world.resource::<Assets<Mesh>>();
    let handles: Vec<_> = (0..order.count(it)).map(|_| meshes.reserve_handle()).collect();
    let (who, to) = (*it, handles.clone());
    // Not everybody has everything: in a crowd nobody has a jaw of their own.
    let task = crate::exact::aside(async move { to.into_iter().zip(order.make(&who)).filter(|(_, it)| !it.is_empty()).map(|(to, it)| (to, it.build())).collect() });
    let mut wardrobe = world.resource_mut::<Wardrobe>();
    wardrobe.work.push(task);
    wardrobe.kept.push_front((*it, order, handles.clone()));
    wardrobe.kept.truncate(Wardrobe::MOST);
    handles
}

fn hand_out(mut wardrobe: ResMut<Wardrobe>, mut meshes: ResMut<Assets<Mesh>>) {
    if wardrobe.work.is_empty() {
        return;
    }
    wardrobe.work.retain_mut(|task| {
        let Some(done) = block_on(poll_once(task)) else { return true };
        for (handle, mesh) in done {
            // Whoever it was for may be gone.
            _ = meshes.insert(&handle, mesh);
        }
        false
    });
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Wardrobe>();
    app.add_systems(PostUpdate, hand_out.before(bevy::camera::visibility::VisibilitySystems::CalculateBounds));
    app.add_systems(PostUpdate, (move_limbs, liven, (talk, purse).chain()).before(TransformSystems::Propagate));
}

fn move_limbs(people: Query<&Person>, mut limbs: Query<(&Limb, &mut Transform)>) {
    for (&Limb(who, joint), mut at) in &mut limbs {
        if let Ok(person) = people.get(who) {
            *at = person.pose.place(&person.frame, joint);
        }
    }
}

fn liven(time: Res<Time<Real>>, groove: Res<crate::epic::Groove>, people: Query<&Person>, mut pieces: Query<(&Lively, &mut Transform)>) {
    for (&Lively(who, living, i), mut at) in &mut pieces {
        let thrill = people.get(who).map_or(0.0, |p| p.thrill);
        *at = (living.place)(i, time.elapsed_secs_wrapped(), groove.beat, thrill);
    }
}

/// Everybody says something, for pictures of it.
pub static CHATTER: AtomicBool = AtomicBool::new(false);
/// Everybody holds their mouth that far open and that wide, for pictures of it.
pub static HELD: Mutex<Option<(f32, f32)>> = Mutex::new(None);

fn talk(time: Res<Time>, people: Query<&Person>, mut jaws: Query<(&mut Jaw, &mut Transform)>) {
    let chatter = CHATTER.load(Relaxed).then(|| heads::chatter(time.elapsed_secs_wrapped()));
    let held = *HELD.lock().unwrap();
    let dt = time.delta_secs().min(0.05);
    for (mut jaw, mut at) in &mut jaws {
        // Sound comes in steps, and jaws have some weight. Any slower, and lips would hardly ever meet for a p, a b or an m.
        let says = chatter.unwrap_or_else(|| people.get(jaw.0).map_or(0.0, |p| p.says));
        let now = jaw.1 + (says - jaw.1) * (1.0 - (-60.0 * dt).exp());
        let wide = people.get(jaw.0).map_or(0.0, |p| p.wide);
        jaw.2 += (wide - jaw.2) * (1.0 - (-60.0 * dt).exp());
        jaw.1 = if chatter.is_some() || (now - says).abs() < 0.004 { says } else { now };
        if let Some(held) = held {
            (jaw.1, jaw.2) = held;
        }
        at.set_if_neq(heads::talking(heads::drops(jaw.1, jaw.2)));
    }
}

/// Puts on the lips that go with what somebody says, as one does with a puppet that has several.
fn purse(jaws: Query<&Jaw>, mut lips: Query<(&Lip, &mut Mesh3d)>) {
    for (lip, mut worn) in &mut lips {
        let Ok(jaw) = jaws.get(lip.0) else { continue };
        worn.set_if_neq(Mesh3d(lip.1[heads::nearest(jaw.2)].clone()));
    }
}

/// Puts somebody together under `parent`, limb by limb. Those who are looked at from close by are made with more care, and
/// can open their mouth, see `parts::speaking`.
pub fn spawn<M: Material>(
    commands: &mut Commands,
    ink: &Handle<M>,
    it: &Character,
    parent: Entity,
    layer: usize,
    pose: Option<Pose>,
    indoors: Option<Room>,
    near: bool,
) -> Entity {
    let frame = parts::frame(it);
    let pose = pose.unwrap_or_default();
    let person = commands
        .spawn((
            Person { frame, pose, thrill: 0.0, says: 0.0, wide: 0.0 },
            Transform::default(),
            Visibility::default(),
            ChildOf(parent),
        ))
        .id();
    let mut worn = Vec::new();
    let mut joints = [person; JOINTS];
    let mut lips = None;
    for joint in Joint::ALL {
        joints[joint as usize] = commands
            .spawn((
                Limb(person, joint),
                MeshMaterial3d(ink.clone()),
                pose.place(&frame, joint),
                RenderLayers::layer(layer),
                ChildOf(joint.parent().map_or(person, |p| joints[p as usize])),
            ))
            .id();
        worn.push((joint as usize, joints[joint as usize]));
    }
    if near {
        let jaw = commands.spawn((
            Jaw(person, 0.0, 0.0),
            MeshMaterial3d(ink.clone()),
            heads::talking(0.0),
            RenderLayers::layer(layer),
            ChildOf(joints[Head as usize]),
        )).id();
        worn.push((JOINTS, jaw));
        if parts::has_lips(it) {
            lips = Some([joints[Head as usize], jaw].map(|on| (jaw, commands.spawn((MeshMaterial3d(ink.clone()), Transform::default(), RenderLayers::layer(layer), ChildOf(on))).id())));
        }
    }
    if let Some(living) = it.part(Slot::Glasses).living {
        for i in 0..living.count {
            let piece = commands.spawn((
                Lively(person, living, i),
                MeshMaterial3d(ink.clone()),
                (living.place)(i, 0.0, 0.0, 0.0),
                RenderLayers::layer(layer),
                ChildOf(joints[Head as usize]),
            )).id();
            worn.push((JOINTS + 1 + i, piece));
        }
    }
    let who = *it;
    commands.queue(move |world: &mut World| {
        let all = made(world, &who, Order::Whole { near, indoors });
        for (i, on) in worn {
            // They may be gone again already.
            if let Ok(mut on) = world.get_entity_mut(on) {
                on.insert(Mesh3d(all[i].clone()));
            }
        }
        // They are the last ones, in pairs.
        let pairs = all.len().saturating_sub(2 * heads::SPREADS);
        for (i, (jaw, on)) in lips.into_iter().flatten().enumerate() {
            let its: Vec<_> = all[pairs..].iter().skip(i).step_by(2).cloned().collect();
            if let Ok(mut on) = world.get_entity_mut(on) {
                on.insert((Mesh3d(its[heads::nearest(0.0)].clone()), Lip(jaw, its)));
            }
        }
    });
    person
}

/// How this one celebrates, `t` seconds in.
pub fn celebrate(it: &Character, t: f32) -> Pose {
    match it.part(Slot::Celebration).make {
        parts::Make::Move(f) => f(t),
        _ => idle(t),
    }
}

/// Any of the dances, whoever it belongs to. As with `celebrate`, half a second is one beat.
pub fn dance(which: u8, t: f32) -> Pose {
    match Slot::Celebration.parts().get(usize::from(which)).map(|p| p.make) {
        Some(parts::Make::Move(f)) => f(t),
        _ => idle(t),
    }
}

/// Draws the lively glasses of somebody who is too small to have them move.
pub fn still(it: &Character, head: &mut crate::art::Shape) {
    let Some(living) = it.part(Slot::Glasses).living else { return };
    for i in 0..living.count {
        let mut piece = crate::art::Shape::new();
        (living.draw)(i, &mut piece, it.paint(Slot::Glasses, 0), it.paint(Slot::Glasses, 1));
        head.add(&piece, (living.place)(i, 0.4, 0.4, 0.0));
    }
}

/// Every limb of somebody who is too small to have their glasses move, each hanging from its own joint.
pub fn limbs(it: &Character) -> (Frame, [crate::art::Shape; JOINTS]) {
    let (frame, mut limbs) = parts::build(it);
    still(it, &mut limbs[Head as usize]);
    (frame, limbs)
}

/// The same as one sees them from right beside them.
pub fn limbs_near(it: &Character, holds: bool) -> (Frame, [crate::art::Shape; JOINTS]) {
    let (frame, mut limbs) = parts::met(it, holds);
    still(it, &mut limbs[Head as usize]);
    (frame, limbs)
}

/// Somebody who won't move, as one shape.
pub fn figure(it: &Character, pose: &Pose) -> crate::art::Shape {
    put_together(limbs(it), pose)
}

/// The same for whoever one can stand beside.
pub fn figure_near(it: &Character, pose: &Pose) -> crate::art::Shape {
    put_together(limbs_near(it, false), pose)
}

fn put_together((frame, limbs): (Frame, [crate::art::Shape; JOINTS]), pose: &Pose) -> crate::art::Shape {
    let mut all = crate::art::Shape::new();
    for (limb, place) in limbs.iter().zip(pose.places(&frame)) {
        all.add(limb, place);
    }
    all
}
