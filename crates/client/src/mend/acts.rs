//! What a repair looks like: a plain function of how far it is, in the car's own space. The rules say how
//! long each takes, so all of it is told in shares of that, and only what goes back and forth is in seconds.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use sim::Part;

use super::tools::{ARM, CUP, HAMMER, LEVER, STAND, Thing, WRENCH};
use crate::{
    bikes,
    doors::entry::{along, ease, number, step, touch},
    people::rig::{ANKLE, Frame, Joint, Pose, idle},
};

/// Where somebody stands, and which way the car is.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub at: Vec3,
    pub to: Vec3,
}

impl Site {
    pub fn new(at: Vec3, to: Vec3) -> Self {
        Self { at: at.with_y(0.0), to: to.with_y(0.0).normalize_or(Vec3::Z) }
    }

    fn right(&self) -> Vec3 {
        self.to.cross(Vec3::Y)
    }

    /// A place as whoever stands here sees it.
    fn v(&self, right: f32, up: f32, ahead: f32) -> Vec3 {
        self.at + self.right() * right + Vec3::Y * up + self.to * ahead
    }

    pub fn yaw(&self) -> f32 {
        (-self.to.x).atan2(-self.to.z)
    }
}

/// The hole under an open hood.
#[derive(Clone, Copy, Debug)]
pub struct Bay {
    pub hinge: Vec3,
    /// Its front edge, from the hinge.
    pub lip: Vec3,
    pub wide: f32,
}

impl Bay {
    pub fn lid(&self, share: f32) -> Transform {
        Transform::from_translation(self.hinge).with_rotation(Quat::from_rotation_x(0.95 * share))
    }
}

/// What is different about a bike.
#[derive(Clone, Copy, Debug)]
pub struct Bike {
    pub bench: bikes::Bench,
    /// The right one.
    pub grip: Vec3,
    pub seat: f32,
    /// Where the wheels are, front and back.
    pub axles: [f32; 2],
}

impl Bike {
    pub fn new(kind: sim::CarKind) -> Option<Self> {
        let m = bikes::make(kind)?;
        Some(Self { bench: m.bench, grip: m.grip, seat: m.seat.y, axles: [m.fit.front.1, m.rear.0] })
    }
}

/// All there is to know about one repair before it begins.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub part: Part,
    pub step: u8,
    pub site: Site,
    /// Half the width, the height and half the length of the car.
    pub size: Vec3,
    /// Half its width without wheels that stand far out.
    pub girth: f32,
    /// Where its dents are, if that is not in the middle of the side. See `wear::flank`.
    pub flank: Option<Vec3>,
    /// How much lower it stands than others of its kind. Below zero for lifted ones.
    pub drop: f32,
    /// The middle of the wheel, its radius and its width.
    pub hub: (Vec3, f32, f32),
    pub bay: Option<Bay>,
    pub bike: Option<Bike>,
    /// Where a loose panel is, and where it belongs.
    pub piece: (Transform, Transform),
    /// There is a hole behind that panel, so it has to stay.
    pub hole: bool,
    /// How much room there is behind them to throw things, 0..1.
    pub room: f32,
}

/// What is heard and seen at one moment of a repair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Open,
    /// It has been hot in there.
    Steam,
    /// On metal, with sparks.
    Hit,
    Pump,
    Toss,
    /// The old wheel lands.
    Bounce,
    /// Something is where it belongs.
    Clonk,
    /// The car is back on its wheels.
    Drop,
    Pop,
    Slam,
    Roll,
    Pat,
}

/// One picture of it.
pub struct Show {
    pub body: (Pose, Transform),
    pub things: Vec<(Thing, Transform)>,
    pub lid: f32,
    /// How the car stands on a jack.
    pub tilt: Transform,
    /// Which of the shapes that the car goes through.
    pub stage: usize,
}

// ------------------------------------------------------------------ Bodies

struct Man<'a> {
    frame: &'a Frame,
    site: Site,
}

impl Man<'_> {
    fn standing(&self) -> f32 {
        self.frame.thigh + self.frame.shin + ANKLE
    }

    /// Puts somebody together who has both hands on something, or on nothing. `hips`, `feet` and `hands` are
    /// as `Site::v` has them. Whoever can't reach that leans over further, and then comes closer.
    fn body(&self, hips: Vec3, (lean, twist): (f32, f32), feet: [Vec3; 2], hands: [Option<Vec3>; 2]) -> (Pose, Transform) {
        let s = &self.site;
        let mut hips = s.v(hips.x, hips.y, hips.z);
        let mut lean = lean;
        let long = (self.frame.arm + self.frame.forearm + 0.05) * 0.97;
        let mut it = self.bare(hips, lean, twist, feet);
        for _ in 0..6 {
            let places = it.0.places(self.frame);
            let mut pull = Vec3::ZERO;
            for (hand, joint) in hands.iter().zip([Joint::ArmL, Joint::ArmR]) {
                let Some(to) = hand else { continue };
                let way = *to - it.1.transform_point(places[joint as usize].translation);
                let short = way.length() - long;
                if short > pull.length() {
                    pull = way.normalize_or_zero() * short;
                }
            }
            if pull.length() < 0.01 {
                break;
            }
            let ahead = pull.dot(s.to);
            // Down with the shoulders for what is low, and the rest of the way with the whole body.
            lean = (lean + (ahead.max(0.0) + (-pull.y).max(0.0)) * 0.7).min(1.25);
            hips += Vec3::new(pull.x * 0.6, pull.y * 0.35, pull.z * 0.6);
            it = self.bare(hips, lean, twist, feet);
        }
        for (side, hand) in [-1.0, 1.0].into_iter().zip(hands) {
            if let Some(to) = hand {
                touch(&mut it, self.frame, side, to, 1.0);
            }
        }
        it
    }

    fn bare(&self, hips: Vec3, lean: f32, twist: f32, feet: [Vec3; 2]) -> (Pose, Transform) {
        let turned = Quat::from_rotation_y(self.site.yaw());
        let place = Transform::from_translation(hips) * Transform::from_rotation(turned) * Transform::from_xyz(0.0, -self.standing(), 0.0);
        let mut pose = idle(0.0);
        pose.hips = Vec3::ZERO;
        pose.turn(Joint::Torso, Quat::from_rotation_y(twist) * Quat::from_rotation_x(-lean));
        pose.turn(Joint::Head, Quat::from_rotation_x(lean * 0.45));
        let into = place.compute_affine().inverse();
        for (side, foot) in [-1.0, 1.0].into_iter().zip(feet) {
            step(&mut pose, self.frame, side, into.transform_point3(self.site.v(foot.x, foot.y, foot.z)));
        }
        (pose, place)
    }

    fn feet(&self, apart: f32) -> [Vec3; 2] {
        [Vec3::new(-apart, ANKLE, 0.02), Vec3::new(apart, ANKLE, -0.05)]
    }

    /// Hands that are done with it: they wipe each other clean.
    fn wipe(&self, t: f32) -> (Pose, Transform) {
        let up = self.standing();
        let slap = (t * 17.0).sin();
        let at = |side: f32| self.site.v(side * 0.035, up + 0.24 + side * slap * 0.085, 0.27);
        self.body(Vec3::new(0.0, up - 0.02, 0.0), (0.04, 0.0), self.feet(0.12), [Some(at(-1.0)), Some(at(1.0))])
    }
}

fn mix(a: &(Pose, Transform), b: &(Pose, Transform), share: f32) -> (Pose, Transform) {
    let place = Transform {
        translation: a.1.translation.lerp(b.1.translation, share),
        rotation: a.1.rotation.slerp(b.1.rotation, share),
        scale: a.1.scale.lerp(b.1.scale, share),
    };
    (a.0.blend(&b.0, share), place)
}

/// Winds up before `at`, and is there then: 0 is on the spot, 1 is as far away as it gets.
fn blow(q: f32, at: f32, long: f32) -> f32 {
    if q > at || q < at - long { 0.0 } else { number([(at - long, 0.0), (at - long * 0.3, 1.0), (at, 0.0)], q) }
}

/// Something long that is held at `from` and points at `to`.
fn pointing(from: Vec3, to: Vec3) -> Transform {
    Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)))
}

// -------------------------------------------------------------------- Acts

/// When the hammer or the cup has done one of its three jobs, by how badly the panel was off.
fn pops(step: u8) -> [f32; 3] {
    if step >= 2 { [0.62, 0.77, 0.90] } else { [0.34, 0.62, 0.90] }
}
const KICKS: [f32; 2] = [0.36, 0.46];
const BANGS: [f32; 3] = [0.44, 0.62, 0.80];
const HEAVES: [f32; 3] = [0.40, 0.58, 0.78];
const PUMPS: [f32; 3] = [0.12, 0.165, 0.21];
const BONKS: [f32; 3] = [0.36, 0.55, 0.74];

/// Into how many shapes the car is brought on the way, as shares of the dents that are left. Without one it
/// is as broken as it was.
pub fn stages(part: Part, step: u8) -> Vec<Option<f32>> {
    match (part.is_panel(), step) {
        (false, _) => vec![None],
        (true, 1) => vec![None, Some(0.62), Some(0.3), Some(0.0)],
        (true, _) => vec![None, Some(1.0), Some(0.62), Some(0.3), Some(0.0)],
    }
}

impl Plan {
    /// Where the hands are busy.
    pub fn focus(&self) -> Vec3 {
        let (w, h, l) = (self.girth, self.size.y, self.size.z);
        if let Some(b) = self.bike.filter(|_| !self.part.is_tire()) {
            let side = Vec3::new(if self.side() == 0.0 { self.site.at.x.signum() } else { self.side() }, 1.0, 1.0);
            return match self.part {
                Part::Engine => b.bench.engine * side,
                Part::Drivetrain => b.bench.chain * side,
                Part::Steering => b.grip.with_x(0.0),
                Part::Nose => b.bench.nose,
                Part::Tail => b.bench.tail,
                _ => b.bench.side * side,
            };
        }
        match self.part {
            Part::Engine | Part::Steering => self.bolt(),
            Part::Drivetrain => Vec3::new(0.0, 0.3, l - 0.35),
            Part::Nose | Part::Tail => Vec3::new(0.0, self.piece.1.translation.y, l * self.end()),
            Part::Left | Part::Right if let Some(at) = self.flank => at,
            Part::Left | Part::Right => Vec3::new(self.side() * w * 0.98, (h * 0.42).clamp(0.5, 1.0) - self.drop, self.site.at.z),
            _ => self.hub.0 + Vec3::X * self.side() * self.hub.2 * 0.5,
        }
    }

    /// To which side of it they are. The wheel of a bike can be reached from both.
    fn side(&self) -> f32 {
        if self.bike.is_some() && self.part.is_tire() { self.site.at.x.signum() } else { self.part.place().0 }
    }

    fn end(&self) -> f32 {
        -self.part.place().1.signum()
    }

    /// The spot in the engine that needs it, or on the front of a car without a hood.
    fn bolt(&self) -> Vec3 {
        let s = &self.site;
        match &self.bay {
            Some(b) => s.v(0.05, b.hinge.y + b.lip.y - 0.08, self.rim() + 0.24),
            None => {
                let near = Vec3::new(s.at.x, 0.0, -self.size.z);
                Vec3::new(near.x + 0.05, (self.size.y * 0.42).clamp(0.55, 1.05) - self.drop, near.z + 0.02)
            }
        }
    }

    /// How far ahead the hole begins.
    fn rim(&self) -> f32 {
        let Some(b) = &self.bay else { return 0.3 };
        let edge = if self.site.to.x.abs() > 0.7 { Vec3::X * self.site.at.x.signum() * b.wide } else { Vec3::Z * (b.hinge.z + b.lip.z) };
        (edge - self.site.at).dot(self.site.to)
    }

    /// The way the car is tipped by a jack at this part, `high` meters.
    fn raised(&self, high: f32) -> Transform {
        if let Some(b) = self.bike {
            let [front, back] = b.axles;
            let pivot = Vec3::Z * if self.end() < 0.0 { back } else { front };
            let pitch = Quat::from_rotation_x(-self.end() * high / (back - front));
            return Transform::from_translation(pivot) * Transform::from_rotation(pitch) * Transform::from_translation(-pivot);
        }
        if self.part.is_tire() {
            let (x, front) = (self.side(), self.end());
            let pivot = Vec3::X * -x * self.size.x * 0.85;
            let roll = Quat::from_rotation_z(x * high / (self.size.x * 1.75)) * Quat::from_rotation_x(-front * high * 0.25 / self.size.z);
            Transform::from_translation(pivot) * Transform::from_rotation(roll) * Transform::from_translation(-pivot)
        } else {
            let pivot = Vec3::Z * -self.size.z * 0.62;
            let pitch = Quat::from_rotation_x(-high / (self.size.z * 1.62));
            Transform::from_translation(pivot) * Transform::from_rotation(pitch) * Transform::from_translation(-pivot)
        }
    }

    /// What happens when, and where.
    pub fn cues(&self) -> Vec<(f32, Cue, Vec3)> {
        let at = self.focus();
        let mut all = Vec::new();
        let mut add = |when: &[f32], cue: Cue, at: Vec3| all.extend(when.iter().map(|q| (*q, cue, at)));
        match self.part {
            Part::Engine | Part::Steering => {
                if self.bay.is_some() {
                    add(&[0.05], Cue::Open, at);
                    add(&[0.93], Cue::Slam, at);
                }
                if self.bike.is_none() || self.part == Part::Engine {
                    add(&[0.12], Cue::Steam, at);
                }
                if self.part == Part::Engine { add(&BANGS, Cue::Hit, at) } else { add(&HEAVES, Cue::Clonk, at) }
            }
            Part::Drivetrain => {
                if self.bike.is_none() {
                    add(&[0.16, 0.86], Cue::Roll, at.with_y(0.05));
                }
                add(&BONKS, Cue::Hit, at);
            }
            _ if self.part.is_panel() => {
                if self.step >= 2 {
                    add(&KICKS, Cue::Clonk, at);
                }
                add(&pops(self.step), if self.side() == 0.0 || self.bike.is_some() { Cue::Hit } else { Cue::Pop }, at);
            }
            _ => {
                add(&PUMPS, Cue::Pump, at.with_y(0.1));
                add(&[0.42], Cue::Toss, at);
                add(&[0.505, 0.57], Cue::Bounce, self.site.v(0.3, 0.1, -1.6 * self.room));
                add(&[0.60], Cue::Clonk, at);
                add(&[0.845], Cue::Drop, at.with_y(0.05));
                add(&[0.89, 0.93], Cue::Pat, at + Vec3::Y * 0.2);
            }
        }
        all
    }

    /// Whether something is being screwed right now.
    pub fn turns(&self, q: f32) -> bool {
        match self.part {
            Part::Engine => (0.28..0.86).contains(&q) && BANGS.iter().all(|at| blow(q, *at, 0.09) == 0.0),
            Part::Steering => false,
            Part::Drivetrain => (0.24..0.84).contains(&q),
            _ if self.part.is_tire() => (0.26..0.36).contains(&q) || (0.62..0.78).contains(&q),
            _ => false,
        }
    }

    /// `q` of the way through it, 0..1. `t` is any clock in seconds.
    pub fn show(&self, frame: &Frame, q: f32, t: f32) -> Show {
        let man = Man { frame, site: self.site };
        let mut show = match self.part {
            Part::Steering if self.bike.is_some() => self.handlebars(&man, q, t),
            Part::Engine | Part::Drivetrain if self.bike.is_some() => self.on_one_knee(&man, q, t),
            Part::Engine | Part::Steering => self.under_the_hood(&man, q, t),
            Part::Drivetrain => self.from_below(&man, q, t),
            Part::Nose | Part::Tail | Part::Left | Part::Right => self.panel(&man, q, t),
            _ => self.wheel(&man, q, t),
        };
        let clean = ease(0.945, 0.985, q);
        if clean > 0.0 {
            show.body = mix(&show.body, &man.wipe(t), clean);
        }
        show
    }

    fn under_the_hood(&self, man: &Man, q: f32, t: f32) -> Show {
        let s = &self.site;
        let up = man.standing();
        let has_hood = self.bay.is_some();
        // It bounces at the top, and falls the last bit by itself.
        let lid = number([(0.05, 0.0), (0.115, 0.86), (0.135, 0.76), (0.155, 0.80), (0.87, 0.80), (0.90, 0.72), (0.93, 0.0)], q);
        let grip = |hand: f32| {
            let b = self.bay?;
            let front = s.to.x.abs() < 0.7;
            let on = if front { Vec3::new(s.at.x + s.right().x * hand * 0.24, 0.0, 0.0) + b.lip } else { Vec3::new(s.at.x.signum() * b.wide, b.lip.y * 0.5, b.lip.z * 0.55 + hand * 0.16 * s.right().z) };
            Some(b.lid(lid).transform_point(on))
        };
        let bolt = self.bolt();
        let rim = self.bay.map_or_else(|| bolt + s.right() * -0.32 + Vec3::Y * 0.1, |b| s.v(-0.27, b.hinge.y + b.lip.y + 0.015, self.rim() + 0.02));
        let hips = |back: f32, down: f32| Vec3::new(0.0, up - 0.03 - down, -back);
        let feet = man.feet(0.15);
        let mut things = Vec::new();
        let mut body = if has_hood && q < 0.13 {
            man.body(hips(0.0, 0.06 * (1.0 - lid)), (0.25 * (1.0 - lid), 0.0), feet, [None, grip(1.0)])
        } else if q > 0.86 && has_hood {
            // Down with it, with all their weight.
            let down = 1.0 - lid / 0.8;
            let hold = ease(0.86, 0.885, q);
            let hands = [-1.0, 1.0].map(|h| grip(h).map(|to| (s.v(h * 0.2, up + 0.3, 0.3)).lerp(to, hold)));
            man.body(hips(0.0, 0.10 * down), (0.5 * down, 0.0), feet, hands)
        } else if q < 0.27 {
            // What comes out of there gets a wave of the hand.
            let wave = Vec3::new(0.10 + 0.2 * (t * 15.0).sin(), up + 0.56, 0.36);
            let cough = (t * 21.0).sin().max(0.0) * 0.12;
            man.body(hips(0.10, 0.02), (-0.16 + cough, 0.12), feet, [Some(s.v(-0.05, up + 0.50, 0.17)), Some(s.v(wave.x, wave.y, wave.z))])
        } else if self.part == Part::Engine {
            let far = BANGS.iter().map(|at| blow(q, *at, 0.09)).fold(0.0, f32::max);
            let swing = (t * 10.0).sin();
            let handle = (s.right() * (0.35 + swing * 0.75) + Vec3::Y * 0.65 - s.to * 0.65).normalize();
            let work = bolt + handle * WRENCH;
            let high = bolt + Vec3::Y * 0.66 - s.to * 0.22 + s.right() * 0.12;
            let hand = work.lerp(high, far);
            let head = bolt.lerp(high + Vec3::Y * 0.2 - s.to * 0.12, far);
            things.push((Thing::Wrench, pointing(hand, head)));
            let busy = 1.0 - far;
            man.body(hips(0.0, 0.02), (0.30 + 0.35 * busy, swing * 0.08 * busy), feet, [Some(rim), Some(hand)])
        } else {
            // Both hands on something that won't come loose, a foot against the car, and all their weight.
            let next = HEAVES.iter().copied().find(|at| q < *at);
            let begins = HEAVES.iter().copied().rev().find(|at| q >= *at).unwrap_or(0.27);
            let pull = next.map_or(0.0, |at| ease(begins + 0.03, at - 0.01, q));
            let last = HEAVES[2];
            let gives = ease(last, last + 0.025, q) * (1.0 - ease(last + 0.05, last + 0.075, q));
            let strain = pull * (t * 38.0).sin() * 0.012;
            let hold = bolt + Vec3::Y * (0.10 + 0.07 * pull) - s.to * (0.10 * pull + 0.42 * gives) + s.right() * strain + Vec3::Y * 0.28 * gives;
            things.push((Thing::Wrench, pointing(hold, hold + (bolt - hold).lerp(s.to * 0.2 + Vec3::Y * 0.2, gives))));
            let mut feet = feet;
            let push = ease(0.27, 0.32, q) * (1.0 - ease(last, last + 0.02, q));
            if push > 0.0 {
                let against = Vec3::new(0.16, 0.36, (self.rim() - 0.30).max(0.06));
                feet[1] = feet[1].lerp(against, push);
            }
            feet[0].z -= 0.22 * gives;
            let hands = [-1.0, 1.0].map(|h| Some(hold + s.right() * h * 0.035));
            man.body(hips(0.05 + 0.20 * pull + 0.20 * gives, 0.10 * pull), (0.55 - 0.55 * pull - 0.25 * gives, 0.0), feet, hands)
        };
        // From one thing to the next without a jump.
        let rest = man.body(hips(0.0, 0.02), (0.1, 0.0), feet, [None, None]);
        let gap = [0.13, 0.27, 0.86].iter().map(|at| 1.0 - ((q - at).abs() / 0.018).min(1.0)).fold(0.0, f32::max);
        if has_hood || q > 0.2 {
            body = mix(&body, &rest, gap * 0.6);
        }
        if let Some(b) = self.bay.filter(|_| lid > 0.5 && (0.14..0.875).contains(&q)) {
            let foot = Vec3::new(b.wide * 0.93, b.hinge.y + b.lip.y * 0.8 - 0.03, b.hinge.z + b.lip.z * 0.72);
            let head = b.lid(lid).transform_point(Vec3::new(b.wide * 0.90, b.lip.y * 0.6 - 0.03, b.lip.z * 0.66));
            things.push((Thing::Prop, pointing(foot, head).with_scale(Vec3::new(1.0, foot.distance(head), 1.0))));
        }
        Show { body, things, lid: if has_hood { lid } else { 0.0 }, tilt: default(), stage: 0 }
    }

    /// Down beside a bike, where its engine and its chain are in plain sight.
    fn on_one_knee(&self, man: &Man, q: f32, t: f32) -> Show {
        let s = &self.site;
        let up = man.standing();
        let hot = self.part == Part::Engine;
        let (from, to) = if hot { (0.17, 0.25) } else { (0.03, 0.12) };
        let down = ease(from, to, q) * (1.0 - ease(0.87, 0.945, q));
        let bolt = self.focus();
        let hits = if hot { BANGS } else { BONKS };
        let far = hits.iter().map(|at| blow(q, *at, 0.09)).fold(0.0, f32::max);
        let swing = (t * 10.0).sin();
        let handle = (s.right() * (0.45 + swing * 0.65) + Vec3::Y * 0.55 - s.to * 0.65).normalize();
        let high = bolt + Vec3::Y * 0.46 - s.to * 0.26 + s.right() * 0.16;
        let hand = (bolt + handle * WRENCH).lerp(high, far);
        let head = bolt.lerp(high + Vec3::Y * 0.2 - s.to * 0.12, far);
        let holds = bolt - s.right() * 0.27 + Vec3::Y * 0.10 - s.to * 0.02;
        // One foot is ahead, and the other knee on the road.
        let feet = [Vec3::new(-0.17, ANKLE, 0.10), Vec3::new(0.15, ANKLE + 0.05, -0.42)];
        let kneels = man.body(Vec3::new(0.0, 0.45, -0.14), (0.32 - 0.22 * far, swing * 0.06 * (1.0 - far)), feet, [Some(holds), Some(hand)]);
        let stands = if hot && q < 0.5 {
            // What comes out of there gets a wave of the hand.
            let wave = Vec3::new(0.10 + 0.2 * (t * 15.0).sin(), up + 0.56, 0.36);
            let cough = (t * 21.0).sin().max(0.0) * 0.12;
            man.body(Vec3::new(0.0, up - 0.05, -0.10), (-0.16 + cough, 0.12), man.feet(0.15), [Some(s.v(-0.05, up + 0.50, 0.17)), Some(s.v(wave.x, wave.y, wave.z))])
        } else {
            man.body(Vec3::new(0.0, up - 0.03, 0.0), (0.1, 0.0), man.feet(0.13), [None, None])
        };
        let shown = Vec3::splat(ease(0.6, 1.0, down).max(1e-3));
        let things = vec![(Thing::Wrench, pointing(hand, head).with_scale(shown))];
        Show { body: mix(&stands, &kneels, down), things, lid: 0.0, tilt: default(), stage: 0 }
    }

    /// Bent handlebars: the wheel between their knees, both hands on the grips, and then they pull this way
    /// and that until it points ahead.
    fn handlebars(&self, man: &Man, q: f32, t: f32) -> Show {
        let Some(b) = self.bike else { return self.under_the_hood(man, q, t) };
        let up = man.standing();
        let mut twist = 0.0;
        for (i, at) in HEAVES.iter().enumerate() {
            let begins = if i == 0 { 0.20 } else { HEAVES[i - 1] + 0.05 };
            let way = if i % 2 == 0 { 1.0 } else { -1.0 };
            twist += way * ease(begins, at - 0.01, q) * (1.0 - ease(at - 0.01, at + 0.025, q));
        }
        let strain = twist.abs() * (t * 38.0).sin() * 0.006;
        // The whole bike comes with it, around its back wheel.
        let pivot = Vec3::Z * b.axles[1];
        let turn = Quat::from_rotation_y(twist * 0.085 + strain) * Quat::from_rotation_z(twist * -0.07);
        let tilt = Transform::from_translation(pivot) * Transform::from_rotation(turn) * Transform::from_translation(-pivot);
        let grabs = ease(0.04, 0.16, q) * (1.0 - ease(0.88, 0.94, q));
        // They look at the bike, so its right is their left.
        let grips = [1.0, -1.0].map(|side| tilt.transform_point(b.grip * Vec3::new(side, 1.0, 1.0)));
        let feet = [Vec3::new(-0.24, ANKLE, 0.10), Vec3::new(0.24, ANKLE, 0.10)];
        let pulls = man.body(Vec3::new(-twist * 0.12, up - 0.10 - 0.06 * twist.abs(), -0.02), (0.30, twist * 0.22), feet, grips.map(Some));
        let stands = man.body(Vec3::new(0.0, up - 0.03, 0.0), (0.05, 0.0), man.feet(0.18), [None, None]);
        Show { body: mix(&stands, &pulls, grabs), things: Vec::new(), lid: 0.0, tilt, stage: 0 }
    }

    /// Where a stand is that holds up the end with this axle, and its bar. `share` is how far it is down.
    fn stand(&self, axle: Vec3, high: f32, share: f32) -> (Thing, Transform, Vec3) {
        let (pin, bar) = STAND;
        let size = (self.hub.0.y + high) / pin.y;
        let faces = if self.end() < 0.0 { PI } else { 0.0 };
        let turn = Quat::from_rotation_y(faces) * Quat::from_rotation_x(-0.31 * (1.0 - share));
        let near = self.side() * self.end();
        let place = Transform { translation: axle.with_x(0.0) - turn * (pin * size), rotation: turn, scale: Vec3::splat(size) };
        (Thing::Stand(near < 0.0), place, place.transform_point(bar + Vec3::X * near * 0.12))
    }

    /// On their back, with the head under the car and the legs in the open.
    fn from_below(&self, man: &Man, q: f32, t: f32) -> Show {
        let s = &self.site;
        let l = self.size.z;
        let jolt = BONKS.iter().map(|at| 1.0 - ((q - at) / 0.03).clamp(0.0, 1.0)).zip(BONKS).filter(|(_, at)| q >= *at).map(|k| k.0).fold(0.0, f32::max);
        let high = 0.20 * ease(0.08, 0.17, q) * (1.0 - ease(0.86, 0.92, q)) + 0.035 * jolt;
        // How far down they are, and how far under it.
        let lies = ease(0.03, 0.13, q) * (1.0 - ease(0.87, 0.945, q));
        let under = ease(0.14, 0.22, q) * (1.0 - ease(0.80, 0.87, q));
        // The right way round for whoever stands behind the car and falls back: head towards it.
        let hips = Vec3::new(s.at.x, 0.235, l + 0.95 - 0.62 * under);
        let on_back = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_X, Vec3::NEG_Z, Vec3::NEG_Y));
        let place = Transform::from_translation(hips) * Transform::from_rotation(on_back) * Transform::from_xyz(0.0, -man.standing(), 0.0);
        let mut pose = Pose::default();
        let into = place.compute_affine().inverse();
        for side in [-1.0, 1.0] {
            // One foot keeps time, and both fly up when it hits back.
            let tap = if side > 0.0 { (t * 9.0).sin().max(0.0) * 0.07 * under } else { 0.0 };
            let foot = hips + Vec3::new(-side * 0.15, ANKLE - hips.y + tap + 0.26 * jolt, 0.52 + 0.16 * jolt);
            step(&mut pose, man.frame, side, into.transform_point3(foot));
        }
        let mut lying = (pose, place);
        let work = Vec3::new(s.at.x + 0.05, 0.42 + high * 0.5, hips.z - man.frame.torso * 0.85);
        let swing = (t * 11.0).sin() * 0.10;
        let hand = work + Vec3::new(swing, 0.0, 0.05);
        touch(&mut lying, man.frame, 1.0, hand, 1.0);
        touch(&mut lying, man.frame, -1.0, work + Vec3::new(0.14, 0.02, 0.0), 1.0);
        let up = man.standing();
        let sits = man.body(Vec3::new(0.0, up * 0.45, -0.15), (0.35, 0.0), man.feet(0.16), [Some(s.v(-0.26, 0.4, 0.15)), Some(s.v(0.26, 0.4, 0.15))]);
        let stands = man.body(Vec3::new(0.0, up - 0.03, 0.0), (0.1, 0.0), man.feet(0.13), [None, None]);
        let body = if lies < 0.5 { mix(&stands, &sits, lies * 2.0) } else { mix(&sits, &lying, lies * 2.0 - 1.0) };
        let shown = ease(0.0, 0.04, q) * (1.0 - ease(0.95, 1.0, q));
        let board = Transform::from_xyz(s.at.x, 0.0, hips.z - 0.12).with_scale(Vec3::splat(shown));
        let jack = Vec3::new(s.at.x + 0.62 * self.size.x.min(1.0), 0.0, l - 0.30);
        let things = vec![(Thing::Board, board), (Thing::Jack, self.jack(jack, Vec3::Z, shown)), (Thing::Post, self.post(jack, high, shown)), (Thing::Wrench, pointing(hand, work + Vec3::Y * 0.2).with_scale(Vec3::splat(ease(0.85, 1.0, lies).max(1e-3))))];
        Show { body, things, lid: 0.0, tilt: self.raised(high), stage: 0 }
    }

    fn jack(&self, at: Vec3, out: Vec3, shown: f32) -> Transform {
        Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, out)).with_scale(Vec3::splat(shown))
    }

    fn post(&self, at: Vec3, high: f32, shown: f32) -> Transform {
        let tall = ((self.size.y * 0.21).clamp(0.2, 0.62) - self.drop).max(0.14) + high;
        Transform::from_translation(at + Vec3::Y * 0.09).with_scale(Vec3::new(1.0, tall - 0.09, 1.0) * shown.max(1e-3))
    }

    fn wheel(&self, man: &Man, q: f32, t: f32) -> Show {
        let s = &self.site;
        let (hub, r, width) = self.hub;
        let out = Vec3::X * self.side();
        let high = number([(0.10, 0.0), (PUMPS[0], 0.05), (0.145, 0.05), (PUMPS[1], 0.10), (0.19, 0.10), (PUMPS[2], 0.15), (0.80, 0.15), (0.845, 0.0), (0.87, 0.022), (0.89, 0.0)], q);
        // A bike is off the road sooner.
        let most = if self.bike.is_some() { 0.11 } else { 0.15 };
        let high = high * most / 0.15;
        let tilt = self.raised(high);
        let hub = tilt.transform_point(hub);
        let face = hub + out * (width * 0.5 + 0.02);
        // Low, but higher for the wheels of a truck.
        let low = 0.46 + (r - 0.36).max(0.0) * 0.6;
        let feet = [Vec3::new(-0.18, ANKLE, 0.05), Vec3::new(0.18, ANKLE, -0.16)];
        let squat = |back: f32, lean: f32, twist: f32, hands: [Option<Vec3>; 2]| man.body(Vec3::new(0.0, low, -0.08 - back), (lean, twist), feet, hands);
        let mut things = Vec::new();

        // The jack is towards the middle of the car, and so is the lever.
        let way = -hub.z.signum();
        let shown = ease(0.0, 0.05, q) * (1.0 - ease(0.93, 0.98, q));
        let foot = Vec3::new(hub.x - self.side() * 0.17, 0.0, hub.z + way * (r + 0.24));
        let beat = PUMPS.iter().map(|at| blow(q, *at, 0.045)).fold(0.0, f32::max);
        let pivot = foot + out * 0.42 + Vec3::Y * 0.13;
        let angle = 0.55 + 0.75 * beat;
        let mut bar = pivot + (out * angle.cos() + Vec3::Y * angle.sin()) * LEVER;
        if self.bike.is_some() {
            let (stand, mut place, grip) = self.stand(hub, most, high / most);
            place.scale *= shown;
            things.push((stand, place));
            bar = grip;
        } else {
            things.push((Thing::Jack, self.jack(foot, out, shown)));
            things.push((Thing::Post, self.post(foot, high, shown)));
            things.push((Thing::Lever, pointing(pivot, bar).with_scale(Vec3::splat(shown))));
        }

        // The old one: off, over the shoulder, and away.
        let turned = |a: f32| Quat::from_axis_angle(s.right(), a);
        let chest = s.v(0.0, 0.72, 0.36);
        let far = |x: f32| -x * self.room;
        let worn = along(
            [
                (0.365, hub),
                (0.395, chest),
                (0.425, s.v(0.05, 1.45, 0.02)),
                (0.465, s.v(0.18, 1.25, far(0.8))),
                (0.505, s.v(0.28, r, far(1.5))),
                (0.54, s.v(0.34, r + 0.42, far(1.9))),
                (0.57, s.v(0.40, r, far(2.2))),
                (0.70, s.v(0.62, r, far(2.7))),
                (0.76, s.v(0.70, 0.13, far(2.8))),
            ],
            q,
        );
        // It lies down on its side in the end.
        let spin = number([(0.385, 0.0), (0.425, -0.9), (0.505, -4.0), (0.57, -6.0), (0.70, -TAU - 1.2), (0.76, -TAU - 1.2)], q);
        let falls = Quat::from_axis_angle(s.to, ease(0.67, 0.76, q) * 1.5);
        let gone = 1.0 - ease(0.90, 0.95, q);
        let flat = Vec3::new(1.25, 0.8, 0.8);
        {
            let at = if q < 0.365 { hub - Vec3::Y * r * 0.2 * (1.0 - high / most) } else { worn };
            let lean = if q < 0.365 { tilt.rotation } else { falls * turned(spin) };
            let size = if self.step >= 2 { flat } else { Vec3::ONE };
            things.push((Thing::Worn, Transform { translation: at, rotation: lean, scale: size * gone.max(1e-3) }));
        }

        // The new one waits beside them.
        // The stand of a bike is where the jack of a car is not.
        let beyond = if self.bike.is_some() { way } else { -way };
        let waits = Vec3::new(s.at.x - self.side() * 0.02, r, s.at.z + beyond * (r + 0.42));
        let spare = along([(0.47, waits), (0.52, chest + Vec3::Y * (r - 0.36).max(0.0)), (0.575, hub + out * 0.16), (0.60, hub)], q);
        let there = ease(0.0, 0.05, q);
        let lean = tilt.rotation.slerp(Quat::from_rotation_z(self.side() * -0.10), 1.0 - ease(0.47, 0.55, q));
        things.push((Thing::Spare, Transform { translation: spare, rotation: lean, scale: Vec3::splat(there) }));

        let on_wheel = |at: Vec3| [-1.0, 1.0].map(|h| Some(at + s.right() * h * (r + 0.01) * 0.94 - s.to * 0.04));
        let crank = |angle: f32| {
            let axis = Transform::from_translation(face + out * 0.07).with_rotation(Quat::from_rotation_arc(Vec3::Z, out) * Quat::from_rotation_z(angle));
            let hands = if s.right().dot(axis.rotation * Vec3::X) < -2.0 { [1.0, -1.0] } else { [-1.0, 1.0] };
            (axis, hands.map(|h| Some(axis.transform_point(Vec3::new(h * ARM, 0.0, 0.02)))))
        };
        let looks = (t * 1.3).sin() * 0.04;
        let body = if q < 0.235 {
            squat(0.0, 0.25 + 0.25 * (1.0 - beat), way * -s.right().z * 0.25, {
                let free = Some(s.v(0.0, low + 0.02, 0.10) + Vec3::Z * -way * 0.2);
                if (bar - s.at).dot(s.right()) > 0.0 { [free, Some(bar)] } else { [Some(bar), free] }
            })
        } else if q < 0.36 || (0.605..0.80).contains(&q) {
            // Loose or tight, faster and faster, and the last bit takes all they have.
            let (from, to, sense) = if q < 0.5 { (0.235, 0.36, -1.0) } else { (0.605, 0.80, 1.0) };
            let share = (q - from) / (to - from);
            let turns = if q < 0.5 { 3.2 * share * share + 0.25 * (share * 9.0).min(1.0) } else { 4.0 * (1.0 - (1.0 - share).powi(2)) };
            let (axis, hands) = crank(sense * self.side() * turns * TAU);
            things.push((Thing::Cross, axis));
            squat(0.0, 0.32, 0.0, hands)
        } else if q < 0.47 {
            let toss = ease(0.395, 0.43, q);
            let lets_go = ease(0.43, 0.47, q);
            let mut feet = feet;
            feet[1].z -= 0.10 * toss;
            let hips = Vec3::new(0.0, low + 0.26 * toss * (1.0 - lets_go), -0.10 - 0.05 * toss);
            let hold = if q < 0.43 { worn } else { s.v(0.0, 1.45 - 0.7 * lets_go, 0.05 + 0.25 * lets_go) };
            let hands = if q < 0.365 { on_wheel(hub) } else { on_wheel(hold) };
            man.body(hips, (0.25 - 0.45 * toss * (1.0 - lets_go), 0.0), feet, hands)
        } else if q < 0.605 {
            squat(0.0, 0.25, 0.0, on_wheel(spare))
        } else if q < 0.86 {
            // Lets it down.
            let hand = Some(bar);
            let free = Some(s.v(0.0, low + 0.02, 0.10) + Vec3::Z * -way * 0.2);
            squat(0.0, 0.3, 0.0, if (bar - s.at).dot(s.right()) > 0.0 { [free, hand] } else { [hand, free] })
        } else {
            let slap = [0.89, 0.93].iter().map(|at| blow(q, *at, 0.035)).fold(0.0, f32::max);
            let top = hub + Vec3::Y * r + out * 0.02;
            squat(0.02, 0.2 + looks, 0.0, [None, Some(top + Vec3::Y * 0.22 * slap - s.to * 0.12 * slap)])
        };
        let up = ease(0.935, 0.975, q);
        let stands = man.body(Vec3::new(0.0, man.standing() - 0.02, 0.0), (0.05, 0.0), man.feet(0.13), [None, None]);
        Show { body: if up > 0.0 { mix(&body, &stands, up) } else { body }, things, lid: 0.0, tilt, stage: 0 }
    }

    fn panel(&self, man: &Man, q: f32, t: f32) -> Show {
        let s = &self.site;
        let pops = pops(self.step);
        let loose = self.step >= 2;
        let mut stage = pops.iter().filter(|at| q >= **at).count();
        if loose {
            stage += usize::from(q >= KICKS[1]);
        }
        let mut things = Vec::new();
        let across = self.side() != 0.0;
        let up = man.standing();
        let (from, to) = self.piece;
        let wall = self.focus();
        let near = (wall - s.at).dot(s.to);
        if loose && (q < KICKS[1] + 0.005 || self.hole) {
            // Lifted, held against the car, and driven home by two kicks.
            let lift = ease(0.09, 0.27, q);
            let left = KICKS.iter().filter(|at| q < **at).count() as f32;
            let place = Transform {
                translation: from.translation.lerp(to.translation, lift) - s.to * (0.05 * left + 0.12 * (lift * PI).sin()),
                rotation: from.rotation.slerp(to.rotation, lift),
                scale: Vec3::ONE,
            };
            things.push((Thing::Piece, place));
        }
        let body = if loose && q < 0.50 {
            let place = things.first().map_or(to, |p| p.1);
            // Both ends of a bumper, as far as arms go, or the edges of a door.
            let hold = |h: f32| {
                let right = place.rotation.inverse() * s.right();
                let far = if across { 0.30 } else { 0.34 };
                let on = if across { Vec3::new(0.0, 0.04, 0.0) + Vec3::Z * right.z.signum() * h * far } else { Vec3::new(right.x.signum() * h * far, 0.0, 0.0) };
                // The step of a cart is so short that it is held at its ends.
                let on = if across && self.flank.is_none() { on + Vec3::Z * s.at.z - Vec3::Z * to.translation.z } else { on };
                place.transform_point(on) - s.to * 0.05
            };
            let kick = KICKS.iter().map(|at| blow(q, *at, 0.075)).fold(0.0, f32::max);
            let kicks = ease(0.28, 0.30, q) * (1.0 - ease(0.47, 0.50, q));
            let height = (if self.flank.is_some() { to.translation.y } else { wall.y * 0.9 }).clamp(0.3, 0.7);
            let mut feet = man.feet(0.14);
            feet[1] = feet[1].lerp(Vec3::new(0.10, height, near - 0.10 - 0.42 * kick), kicks);
            let grabs = ease(0.02, 0.09, q);
            let reach = |h: f32| Some(s.v(h * 0.25, up, 0.25).lerp(hold(h), grabs));
            let low = (1.0 - ease(0.10, 0.27, q)) * grabs;
            let hands = if kicks > 0.5 { [Some(s.v(-0.42, up + 0.30, 0.05)), Some(s.v(0.40, up + 0.22, -0.10))] } else { [reach(-1.0), reach(1.0)] };
            let calm = man.body(Vec3::new(0.0, up - 0.03 - 0.42 * low, -0.05), (0.15 + 0.35 * low, 0.0), man.feet(0.17), [reach(-1.0), reach(1.0)]);
            let kicking = man.body(Vec3::new(-0.05, up - 0.05, -0.08 - 0.05 * kick), (-0.18 - 0.10 * kick, 0.0), feet, hands);
            mix(&calm, &kicking, kicks)
        } else {
            let begins = if loose { 0.50 } else { 0.03 };
            let last = pops.iter().rev().find(|at| q >= **at).copied().unwrap_or(begins);
            let next = pops.iter().find(|at| q < **at).copied();
            let i = pops.iter().filter(|at| q >= **at).count();
            // Not three times on the same spot.
            let aside = [0.02, -0.17, 0.15, 0.0][i];
            if across && self.bike.is_none() {
                let spot = wall + s.right() * aside + Vec3::Y * [0.0, 0.10, -0.06, 0.0][i];
                let (set, pull) = next.map_or((0.0, 0.0), |at| {
                    let long = at - last;
                    (ease(last + long * 0.18, last + long * 0.34, q), ease(last + long * 0.40, at - 0.012, q))
                });
                let flies = if i > 0 { (1.0 - ease(last + 0.015, last + 0.06, q)) * ease(last - 0.001, last + 0.012, q) } else { 0.0 };
                let shakes = (t * 40.0).sin() * 0.010 * pull;
                let away = 0.26 * (1.0 - set) + 0.10 * pull + 0.30 * flies;
                let cup = spot - s.to * (away - 0.10 * pull) + Vec3::Y * 0.14 * flies;
                // The rubber stretches before it lets go.
                let long = 1.0 + 0.75 * pull;
                let turn = Quat::from_rotation_arc(Vec3::NEG_Z, s.to);
                if next.is_some() || flies > 0.0 {
                    things.push((Thing::Cup, Transform { translation: cup, rotation: turn, scale: Vec3::new(1.0, 1.0, long) }));
                }
                let grip = cup - s.to * CUP * long + s.right() * shakes;
                let mut feet = man.feet(0.16);
                feet[1] = feet[1].lerp(Vec3::new(0.13, 0.30, near - 0.09), ease(0.0, 0.25, pull) * f32::from(i < 3));
                feet[0].z -= 0.12 * pull + 0.20 * flies;
                let hands = [-1.0, 1.0].map(|h| Some(grip + s.right() * h * 0.11));
                let back = 0.05 + 0.30 * pull + 0.26 * flies;
                man.body(Vec3::new(aside * 0.7, up - 0.12 - 0.16 * pull, -back), (0.30 - 0.52 * pull - 0.25 * flies, 0.0), feet, hands)
            } else {
                // Taps, looks, and then a real one.
                // There is not much to hit on a bike.
                let (spread, apart) = match (self.bike, across) {
                    (None, _) => (2.0, 0.34),
                    (_, true) => (0.8, 0.26),
                    _ => (0.25, 0.13),
                };
                let spot = wall + s.right() * (aside * spread) + Vec3::Y * 0.06 - s.to * 0.02;
                let big = next.map_or(0.0, |at| blow(q, at, 0.09));
                let far = if big > 0.0 { big } else { 0.22 * (t * 17.0).sin().abs() * f32::from(next.is_some()) };
                let hand = spot - s.to * (0.10 + 0.30 * far) + Vec3::Y * (HAMMER * 0.8 + 0.34 * far) + s.right() * 0.05;
                // The head comes down on it, with the handle upright at the end.
                let down = (spot - s.to * 0.04 - hand).normalize_or(Vec3::NEG_Y);
                let handle = down.lerp(-s.to * 0.4 + Vec3::Y, far).normalize_or(Vec3::Y);
                let head = Quat::from_mat3(&{
                    let ahead = s.to.reject_from(handle).normalize_or(Vec3::Y.reject_from(handle).normalize_or(Vec3::X));
                    Mat3::from_cols(handle.cross(-ahead), handle, -ahead)
                });
                if next.is_some() || q < pops[2] + 0.02 {
                    things.push((Thing::Hammer, Transform::from_translation(hand).with_rotation(head)));
                }
                let holds = spot - s.right() * apart + Vec3::Y * 0.02;
                let low = (up - wall.y - 0.02).clamp(0.05, 0.42);
                man.body(Vec3::new(aside, up - low, -0.05 - 0.05 * far), (0.45 - 0.2 * far, 0.10 * far), man.feet(0.19), [Some(holds), Some(hand)])
            }
        };
        Show { body, things, lid: 0.0, tilt: default(), stage }
    }

    /// `t` seconds after it is done: they wipe their hands, and the car gets a pat.
    pub fn after(&self, frame: &Frame, t: f32) -> (Pose, Transform) {
        let man = Man { frame, site: self.site };
        let up = man.standing();
        let near = (self.focus() - self.site.at).dot(self.site.to).clamp(0.2, 0.6);
        let tap = [PATS[0], PATS[1]].iter().map(|at| blow(t, *at, 0.16)).fold(0.0, f32::max);
        // The bike gets it on the saddle, or where it is in reach.
        let slim = self.bike.map(|b| match self.site.at.z {
            z if self.site.at.x.abs() < 0.3 => (self.focus().y + 0.08, (self.focus().z - z).abs()),
            z if z < -0.3 => (b.grip.y, self.site.at.x.abs() - b.grip.x),
            _ => (b.seat + 0.08, self.site.at.x.abs()),
        });
        let near = slim.map_or(near, |s| s.1);
        let high = match self.bay {
            _ if slim.is_some() => slim.map_or(0.0, |s| s.0),
            Some(b) => b.hinge.y + b.lip.y + 0.03,
            None => (self.size.y * 0.8 - self.drop).min(up + 0.25),
        };
        let on = self.site.v(0.16, high + 0.20 * tap, near + if self.bay.is_some() { self.rim() - near + 0.12 } else { 0.0 });
        let pat = man.body(Vec3::new(0.0, up - 0.03, 0.0), (0.12, 0.0), man.feet(0.12), [None, Some(on)]);
        let share = ease(0.42, 0.56, t) * (1.0 - ease(LASTS - 0.14, LASTS, t));
        let rest = if t < 0.6 { man.wipe(t) } else { man.body(Vec3::new(0.0, up - 0.02, 0.0), (0.02, 0.0), man.feet(0.12), [None, None]) };
        mix(&rest, &pat, share)
    }
}

/// When the pats land, and until when they are proud of it.
pub const PATS: [f32; 2] = [0.70, 0.90];
pub const LASTS: f32 = 1.15;
