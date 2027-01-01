//! Drivers in their cars: the seat, the steering wheel and the character holding it.
//! Only seen from outside. The cockpit view draws its own, larger version of these.
//!
//! `spawn_car` makes a whole car of any kind with any character in it.

use bevy::{camera::visibility::{RenderLayers, VisibilityRange}, light::NotShadowCaster, prelude::*};
use sim::CarKind;

use super::{
    Character,
    fine::Shows,
    gestures::{self, Gesture},
    grip::{Feet, Grip},
    parts, rear,
    rig::{self, ARMS, Joint, Limb, Person, Pose},
};
use crate::{
    clips::Cast,
    bikes::{self, Stance},
    cabins::{self, Cabin, Make},
    cargo,
    plate::Plate,
    Game,
    art::{Rgb, Shape},
    doors::swing::Doors,
    emotes::Emotes,
    garage,
    input::Controls,
    panels::{self, wheels},
    scene::{CHROME, DARK},
    settings::Settings,
    shade,
    shop::Wear,
    trim,
    voice::Voice,
    tuning,
};

const INSIDE: Rgb = 0x3B3156;
const LEATHER: Rgb = 0xC98B5A;
const WHEEL: f32 = 0.17;

/// The room around the driver, in the car's own space.
pub(super) struct Room {
    pub floor: f32,
    /// Bottom of the windows.
    pub belt: f32,
    pub roof: f32,
    /// Everybody shrinks a little in a small car, or no hat would ever fit.
    scale: f32,
}

pub(super) fn room(kind: CarKind) -> Room {
    let h = kind.spec().height;
    let (floor, belt, roof, scale) = match kind {
        CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck | CarKind::Woodie => crate::rides::room(kind),
        CarKind::Coupe | CarKind::Muscle | CarKind::Police | CarKind::Dogleg => (0.3, h * 0.6, h - 0.07, 0.8),
        CarKind::Pickup => (0.55, 1.12, h - 0.08, 0.86),
        CarKind::GolfCart => (0.42, 0.85, h - 0.13, 0.82),
        CarKind::IceCream => (0.4, 1.1, 1.85, 0.92),
        CarKind::Bus => (0.55, 1.45, 2.4, 1.08),
        // Nothing around you but the road.
        CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike => (0.0, 0.3, h + 1.5, bikes::make(kind).map_or(1.0, |m| m.scale)),
        CarKind::Albatross | CarKind::Bogetta | CarKind::ShotCaller => crate::legends::make(kind).map_or_else(default, |m| m.room),
    };
    Room { floor, belt, roof, scale }
}

/// Where one character sits in one car.
#[derive(Clone, Copy)]
struct Seat {
    /// From the character's own space, feet at the origin, to the car's.
    place: Transform,
    /// The middle of the steering wheel, in the car.
    wheel: Vec3,
    /// How far left, up and forward hands may go, in the car.
    reach: (Vec3, Vec3),
    /// Holding the wheel.
    pose: Pose,
    /// On this bike, which stands like that.
    bike: Option<(CarKind, Stance)>,
    /// Their wheel turns, and this is where their hands are on it. In traffic it is only part of the furniture.
    rim: Option<Rim>,
    grip: Grip,
    /// Somebody can see what their feet do, in this car.
    pedals: Option<Cabin>,
    feet: Feet,
    /// As they would sit if their hands had nothing to hold.
    rest: Pose,
    /// The driver's window: how far left the door is, and how high it goes. On a bike only a height, for a clap.
    window: (f32, f32),
    /// How far from that an elbow at the wheel stays: more if one can see what is on the door inside.
    room: f32,
    /// They only ride along, with their hands in their lap. The wheel is where their hips are.
    lap: bool,
    /// They have fingers that close around what they hold.
    fingers: bool,
}

/// A steering wheel: its size, and how far it lies down.
#[derive(Clone, Copy, PartialEq)]
struct Rim {
    radius: f32,
    tilt: f32,
    /// How much closer it is than a small one. The far side of a large one that lies down has to be within reach, too.
    near: f32,
}

impl Rim {
    /// As others see it.
    fn of(kind: CarKind) -> Self {
        let tilt = match kind {
            CarKind::Bus | CarKind::Truck => 0.75,
            CarKind::Van | CarKind::IceCream | CarKind::Pickup => 0.50,
            _ => 0.35,
        };
        Self { radius: garage::wheel_radius(kind), tilt, near: (garage::wheel_radius(kind) - 0.165) * 1.5 }
    }

    /// As those see it who are in there.
    fn within(kind: CarKind) -> Self {
        Self { radius: garage::wheel_radius(kind), tilt: garage::TILT, near: 0.0 }
    }

    fn turned(self, by: f32) -> Quat {
        Quat::from_rotation_x(-self.tilt) * Quat::from_rotation_z(-by)
    }
}

/// How far it is from the chin of whoever drives that up to the roof, on their own scale.
fn headroom(kind: CarKind, frame: &rig::Frame) -> f32 {
    if kind.is_bike() || garage::roofless(kind) && kind != CarKind::GolfCart {
        return f32::MAX;
    }
    let room = room(kind);
    let size = frame.head * room.scale;
    let eyes = garage::fit(kind).eye.y.min(room.roof - 0.25 * size);
    // The lining is a little higher than the room that heads have. The cut must not show under it, and not over it.
    let lining = if kind == CarKind::GolfCart { 0.035 } else { 0.012 };
    (0.225 + (room.roof + lining - eyes) / size).max(0.39)
}

fn seat(kind: CarKind, who: &Character) -> Seat {
    sitting(kind, who, true)
}

/// Those of traffic have a wheel that stands still, and most of them no fingers.
fn sitting(kind: CarKind, who: &Character, player: bool) -> Seat {
    let fingers = if player { parts::has_fingers(who) } else { parts::always(who) };
    if kind.is_bike() {
        return Seat { fingers, ..saddle(kind, who, Stance::PARKED) };
    }
    let (room, eye) = (room(kind), garage::fit(kind).eye);
    let frame = parts::frame(who);
    let s = room.scale;
    // Everybody looks out at the same height, so long people sit lower.
    let eyes = eye.y.min(room.roof - 0.25 * frame.head * s);
    let shoulder = eyes - (0.225 * frame.head + 0.05) * s;
    let hips = Vec3::new(eye.x, eyes - (0.225 * frame.head + frame.torso) * s, eye.z + 0.14);
    let standing = frame.thigh + frame.shin + rig::ANKLE;
    let place = Transform::from_translation(hips - Vec3::Y * standing * s).with_scale(Vec3::splat(s));

    let hands = (shoulder - 0.07).max(room.belt + 0.07);
    let wheel = Vec3::new(eye.x, hands - WHEEL * 0.35, hips.z - 0.44 * s.max(0.85) - frame.waist.1 * 0.2);

    let mut pose = Pose::default();
    pose.turn(Joint::Torso, Quat::from_rotation_x(0.05));
    // In a low car the legs go forward instead of down.
    let drop = ((hips.y - room.floor) / s - rig::ANKLE).clamp(0.02, frame.shin);
    let shin = (drop / frame.shin).acos();
    for side in [-1.0, 1.0] {
        pose.leg(side, 1.5, 0.12, 1.5 - shin);
    }
    let half = kind.spec().half_width;
    let reach = (
        Vec3::new(-half - 0.24, hips.y + if matches!(kind, CarKind::GolfCart | CarKind::IceCream) { 0.07 } else { 0.0 }, wheel.z - 0.05),
        Vec3::new(eye.x + 0.45, room.roof - 0.07, hips.z + 0.1),
    );
    let door = garage::hollow(kind).map_or(half * 0.9, |h| h.0);
    // The Dogleg's windows start higher than its belt line.
    let sill = room.belt + if kind == CarKind::Dogleg { 0.16 } else { 0.0 };
    let mut seat = Seat {
        place, wheel, reach, pose, bike: None, rim: player.then(|| Rim::of(kind)), grip: Grip::default(), pedals: None, feet: Feet::default(), rest: pose,
        window: (-door, sill), room: if kind == CarKind::Albatross { 0.13 } else { 0.02 }, lap: false, fingers,
    };
    seat.hold(&frame);
    seat
}

/// What a cushion gives way to: the thighs of whoever sits there and what is between them, each from one end to the other
/// and how thick it is. In the car's own space. And how deep the cushion gives way at most: without end under whoever
/// is there, and only a little where nobody has to be.
#[derive(Clone)]
pub struct Weight([(Vec3, Vec3, f32); 5], f32);

impl Weight {
    /// How much wider trousers are than the legs in them.
    const CLOTH: f32 = 0.037;
    /// How deep the thighs lie in the cushion.
    const DEEP: f32 = 0.055;
    /// How deep the hollow in a seat is that is free.
    const FREE: f32 = 0.022;

    fn of(seat: &Seat, frame: &rig::Frame) -> Self {
        let (places, s) = (seat.pose.places(frame), seat.place.scale.x);
        let at = |joint: Joint| seat.place.transform_point(places[joint as usize].translation);
        let [left, right] = rig::LEGS.map(|(thigh, shin, ..)| (at(thigh), at(shin), (frame.leg_radius + Self::CLOTH) * s));
        let (hips, wide) = (at(Joint::Hips), Vec3::X * frame.waist.0 * 0.55 * s);
        // What one sits on is lower than the thighs, and most of it behind the joint.
        let behind = hips + Vec3::Z * 0.05 * s;
        // Between them, up to where they part.
        let between = hips - Vec3::Z * 0.16 * s;
        // And what would be left standing between their knees.
        let ahead = (left.1 + right.1) / 2.0;
        Self([left, right, (behind - wide, behind + wide, 0.185 * s), (behind, between, 0.205 * s), (between, ahead, left.2)], f32::INFINITY)
    }

    /// Of whoever sits in this chair: the driver, or somebody of the usual size. All that ride along sit as high as they do.
    pub(super) fn on(driver: &Self, kind: CarKind, (x, z): (f32, f32), up: f32) -> Self {
        let hips = driver.hips();
        if vec2(hips.x - x, hips.z - z).length() < 0.40 {
            return driver.clone();
        }
        let usual = Self::usual(kind);
        let hips = usual.hips();
        Self(usual.0.map(|(a, b, r)| (a + vec3(x - hips.x, up, z - hips.z), b + vec3(x - hips.x, up, z - hips.z), r)), Self::FREE)
    }

    /// How far this chair is moved, so that whoever has it sits in the middle of it: ahead for those with short legs.
    pub(super) fn moved(&self, kind: CarKind, (x, z): (f32, f32)) -> f32 {
        let (hips, usual) = (self.hips(), Self::usual(kind).hips());
        if self.1.is_finite() || vec2(hips.x - x, hips.z - z).length() > 0.40 { 0.0 } else { (hips.z - usual.z).clamp(-0.22, 0.05) }
    }

    pub fn usual(kind: CarKind) -> Self {
        let who = Character::default();
        Self::of(&seat(kind, &who), &parts::frame(&who))
    }

    fn hips(&self) -> Vec3 {
        (self.0[2].0 + self.0[2].1) / 2.0
    }

    /// The lowest that their thighs are where they begin.
    fn low(&self) -> f32 {
        self.0[..2].iter().map(|(a, _, r)| a.y - r).fold(f32::MAX, f32::min)
    }

    /// How high the seat is set for them, if it would be this high. Never down to the `floor`.
    pub(super) fn sit(&self, usual: f32, floor: f32) -> f32 {
        // Riding along on one that hardly gives way, one still doesn't go through it.
        usual.min(self.low() + Self::DEEP.min(self.1 / 2.0)).max(floor)
    }

    /// How high a cushion is there that would be this high without them: always below them.
    pub(super) fn under(&self, x: f32, z: f32, high: f32) -> f32 {
        if self.1.is_finite() {
            // Nobody has to be there: one soft hollow, whatever they would sit like.
            let hips = self.hips();
            return high - self.1 * (-((x - hips.x) / 0.13).powi(2) - ((z - hips.z + 0.06) / 0.17).powi(2)).exp();
        }
        self.0.iter().fold(high, |high, &(a, b, r)| {
            let (way, to) = (vec2(b.x - a.x, b.z - a.z), vec2(x - a.x, z - a.z));
            let t = (to.dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let beside = (to - way * t).length_squared();
            high.min(a.y.lerp(b.y, t) - r - 0.005 + beside / (2.0 * r))
        })
    }
}

/// What one sits on, from its front to its back and as wide to both sides of `x`: soft at the front, and with a dent under
/// whoever sits there, however low that is over the `floor`. `raised` is how much higher it is at the sides, and what color that has. How high it is at a point is
/// what this returns.
pub(super) fn cushion<'a>(m: &mut Shape, on: &'a [Weight], (x, w): (f32, f32), (floor, low, sit): (f32, f32, f32), (front, back): (f32, f32), raised: (f32, Rgb), color: Rgb) -> impl Fn(f32, f32) -> f32 + use<'a> {
    const ACROSS: usize = 16;
    const ALONG: usize = 10;
    let high = move |px: f32, pz: f32| {
        let side = (((px - x).abs() / w - 0.62) / 0.26).clamp(0.0, 1.0);
        let round = (1.0 - (pz - front) / 0.13).clamp(0.0, 1.0);
        let flat = sit + raised.0 * side * ((pz - front) / 0.16).clamp(0.0, 1.0) - (0.042 + 0.045 * side) * round * round;
        let under = on.iter().fold(flat, |high, weight| weight.under(px, pz, high));
        // Its corners in front don't stand up beside somebody's legs.
        let beside = x + (px - x).clamp(-0.7 * w, 0.7 * w);
        let under = under.min(on.iter().fold(flat, |high, weight| weight.under(beside, pz, high)) + 0.02 + 0.35 * (pz - front));
        // Its edges are firm: whoever sinks in does it between them.
        let firm = (((px - x).abs() / w - 0.70) / 0.28).clamp(0.0, 1.0);
        // In front long legs press down the corners too.
        let front = 0.12 * (1.0 - (pz - front) / 0.24).clamp(0.0, 1.0);
        let under = under.max(flat - 0.015 - front - 0.25 * (1.0 - firm));
        // The closer to the floor the harder, and never down to it: one would see the floor through the seat.
        let last = floor + 0.02;
        if under < last + 0.03 { last + 0.03 * ((under - last) / 0.03 - 1.0).exp() } else { under }
    };
    // Even the deepest dent has something below it.
    let point = |i: usize, k: usize| {
        let (px, pz) = (x + w * (1.0 - 2.0 * i as f32 / ACROSS as f32), front + (back - front) * (k as f32 / ALONG as f32).powf(1.3));
        Vec3::new(px, high(px, pz), pz)
    };
    let mut rows: Vec<Vec<Vec3>> = (0..=ALONG).map(|k| (0..=ACROSS).map(|i| point(i, k)).collect()).collect();
    let deep = rows.iter().flatten().map(|p| p.y).fold(low + 0.02, f32::min) - 0.02;
    let base = |p: &Vec3| p.with_y(deep);
    for pair in rows.windows(2) {
        for (i, right) in [(0, true), (ACROSS, false)] {
            let (near, far) = (pair[0][i], pair[1][i]);
            if right { m.quad(base(&far), base(&near), near, far, color) } else { m.quad(base(&near), base(&far), far, near, color) };
        }
    }
    let edge: Vec<Vec3> = rows[0].iter().map(base).collect();
    rows.insert(0, edge);
    let bolster = |i: usize| raised.0 > 0.0 && !(2..ACROSS - 2).contains(&i);
    m.skin(&rows, |_, i| Some(if bolster(i) { raised.1 } else { color }));
    high
}

/// The same for somebody who is looked at from the next seat. The wheel is where the driver has it, and not where it shows
/// best through the windows, so they sit closer to it.
fn close(cabin: Cabin, who: &Character) -> Seat {
    let kind = cabin.kind;
    let mut seat = Seat { pedals: Some(cabin), room: if kind == CarKind::Bus { 0.14 } else { 0.09 }, ..seat(kind, who) };
    let frame = parts::frame(who);
    seat.wheel = garage::fit(kind).eye + garage::steering(kind);
    seat.rim = Some(Rim::within(kind));
    seat.pose = seat.rest;
    seat.pose.turn(Joint::Torso, Quat::from_rotation_x(-0.08));
    let arm = (frame.arm + frame.forearm + 0.05) * seat.place.scale.x * 0.93;
    let near = |seat: &Seat| {
        let places = seat.pose.places(&frame);
        ARMS.iter().all(|(joint, .., side)| {
            seat.place.transform_point(places[*joint as usize].translation).distance(seat.grip(*side)) < arm
        })
    };
    let back = seat.place.translation.z;
    seat.place.translation.z -= seat.short_of(&frame);
    // Only so far for their arms, or their knees are in the way: the rest is up to their back, see `hold`.
    while !near(&seat) && back - seat.place.translation.z < 0.06 {
        seat.place.translation.z -= 0.01;
    }
    seat.rest = seat.pose;
    seat.hold(&frame);
    seat
}

/// How far somebody's shoes reach ahead of the ankle.
fn toes(who: &Character) -> f32 {
    -parts::SOLES[who.picks[super::Slot::Shoes as usize].part as usize].toe
}

/// The same on a bike.
fn saddle(kind: CarKind, who: &Character, stance: Stance) -> Seat {
    let frame = &parts::frame(who);
    let place = bikes::sits(kind, frame);
    let wheel = (bikes::grip(kind, -1.0) + bikes::grip(kind, 1.0)) / 2.0;
    let reach = (Vec3::new(-1.3, 0.75, -1.0), Vec3::new(1.3, 2.4, 1.0));
    let fingers = parts::has_fingers(who);
    let pose = bikes::rides(kind, frame, toes(who), &stance);
    let mut seat = Seat {
        place, wheel, reach, pose, bike: Some((kind, stance)), rim: None, grip: Grip::default(), pedals: None, feet: Feet::default(), rest: pose,
        window: (0.0, wheel.y - 0.22), room: 0.0, lap: false, fingers,
    };
    if fingers {
        seat.hold(frame);
    }
    seat
}

/// Somebody at the wheel: from their own space to the car's, their limbs, and how they are built.
pub fn seated(kind: CarKind, who: &Character) -> (Transform, Pose, rig::Frame) {
    let seat = seat(kind, who);
    (seat.place, seat.pose, parts::frame(who))
}

/// How far out an elbow is at the wheel, see `Pose::reach_with`: if it hung down, the wrist would be bent a lot.
const ELBOW: f32 = 2.0;
/// And if the door is in its way.
const TUCKED: f32 = 0.2;

/// Where the ankle is of a foot on a pedal.
const ON_PEDAL: Vec3 = Vec3::new(0.0, 0.03, 0.10);

/// How far below the eyes a rider's own chest stays: this much, and that much more for each meter in front of them. It
/// is just under the picture then, and there for whoever looks down.
const CHEST_BELOW: (f32, f32) = (0.10, 0.95);

/// What drivers see of themselves, in the car's own space.
#[derive(Component, Clone)]
pub struct Own {
    seat: Seat,
    frame: rig::Frame,
    /// Both shoulders.
    shoulders: [Vec3; 2],
}

/// That, with what they see of it when they look down and that never moves, and the limbs that do. Those of a rider's legs
/// don't, either.
pub fn lap(cabin: Cabin, who: &Character) -> (Own, Shape, Vec<(Joint, Shape)>) {
    let kind = cabin.kind;
    let mut seat = seat(kind, who);
    let (frame, mut limbs) = parts::below(who);
    limbs.iter_mut().for_each(|limb| _ = limb.brighten());
    if !kind.is_bike() {
        (seat.rim, seat.pedals) = (Some(Rim::within(kind)), Some(cabin));
        seat.wheel = garage::fit(kind).eye + garage::steering(kind);
        // As they sit back, whatever others see: only the shoulders go along, see `arm`. Those with short legs do it with
        // their hips further ahead.
        seat.pose = seat.rest;
        let ahead = seat.short_of(&frame) / seat.place.scale.x;
        seat.pose.hips.z -= ahead;
        seat.pose.turn(Joint::Torso, Quat::from_rotation_x(0.05 + (ahead / frame.torso).min(0.5)));
        seat.tread(&frame);
    }
    let mut places = seat.pose.places(&frame);
    let eye = garage::fit(kind).eye;
    if kind.is_bike() {
        // The own chest stays below the line from the eyes to the handlebars, whoever sits there and whatever they wear.
        let eye = seat.place.compute_affine().inverse().transform_point3(eye);
        let chest = places[Joint::Torso as usize];
        let over = |at: &Vec3| {
            let at = chest.transform_point(*at) - eye;
            -at.z + (at.y + CHEST_BELOW.0) / CHEST_BELOW.1
        };
        let back = limbs[Joint::Torso as usize].points().map(over).fold(0.0, f32::max);
        for joint in [Joint::Torso, Joint::ArmL, Joint::ArmR] {
            places[joint as usize].translation.z += back;
        }
    }
    let legs = rig::LEGS.iter().flat_map(|leg| [leg.0, leg.1, leg.2]);
    let (still, moving): (Vec<_>, Vec<_>) = legs.partition(|_| kind.is_bike());
    let mut all = Shape::new();
    all.indoors();
    for joint in [Joint::Hips, Joint::Torso].into_iter().chain(still) {
        all.add(&limbs[joint as usize], seat.place * places[joint as usize]);
    }
    let shoulders = ARMS.map(|arm| seat.place.transform_point(places[arm.0 as usize].translation));
    let arms = ARMS.iter().flat_map(|arm| [arm.0, arm.1]);
    // Boxing gloves have no fingers, and look the same whatever they do.
    let hands = ARMS.iter().map(|arm| arm.2).filter(|_| !seat.fingers);
    let moving = arms.chain(hands).chain(moving).map(|joint| (joint, std::mem::take(&mut limbs[joint as usize]))).collect();
    (Own { seat, frame, shoulders }, all, moving)
}

impl Own {
    pub fn weight(&self) -> Weight {
        Weight::of(&self.seat, &self.frame)
    }

    /// Their hands, see `parts::hands`.
    pub fn hands(&self, who: &Character) -> Option<[[Shape; 2]; Shows::ALL.len()]> {
        parts::hands(who, self.seat.snug(&self.frame))
    }

    /// How the player holds the wheel or the handlebars, and what their feet do.
    pub fn follow(&mut self, grip: Grip, feet: Feet, steered: f32) {
        (self.seat.grip, self.seat.feet) = (grip, feet);
        if let Some((_, stance)) = &mut self.seat.bike {
            stance.steered = steered;
        }
    }

    /// Where a hand is that holds on, and how it is turned.
    pub fn holds(&self, side: f32) -> (Vec3, Quat) {
        let (at, along) = (self.seat.grip(side), self.seat.along(side));
        let bar = super::fine::bar(&self.frame, side) * self.seat.place.scale.x;
        let (mut wrist, mut hand) = (at, Quat::IDENTITY);
        for _ in 0..4 {
            let [_, forearm, _] = self.arm(side, wrist, hand);
            hand = clasp(self.seat.over(side, forearm.rotation * Vec3::NEG_Y), along);
            wrist = at - hand * bar;
        }
        (wrist, hand)
    }

    /// The upper arm, the forearm and the hand of whoever has their wrist there. If an arm is too short, the shoulder comes
    /// along, and then the arm gets as long as it takes: from here nobody sees that, but everybody would see a hand next to
    /// the wheel.
    pub fn arm(&self, side: f32, wrist: Vec3, hand: Quat) -> [Transform; 3] {
        let [out, less] = [ELBOW, TUCKED].map(|out| self.arm_with(side, wrist, hand, out));
        let share = self.seat.fits(&self.frame, side, [less[1].translation.x, out[1].translation.x]);
        if share == 1.0 { out } else { self.arm_with(side, wrist, hand, TUCKED.lerp(ELBOW, share)) }
    }

    fn arm_with(&self, side: f32, wrist: Vec3, hand: Quat, out: f32) -> [Transform; 3] {
        let (own, s) = (self.shoulders[usize::from(side > 0.0)], self.seat.place.scale.x);
        let (from, short) = (own, self.frame.arm * s);
        let (a, b) = (self.frame.arm * s, self.frame.forearm * s);
        let way = wrist - from;
        let from = from + way.normalize_or_zero() * (way.length() - (a + b) * 0.95).clamp(0.0, 0.16);
        let way = wrist - from;
        let far = way.length().max((a - b).abs() + 0.02);
        let more = (far / ((a + b) * 0.985)).max(1.0);
        let (a, b) = (a * more, b * more);
        let way = way.normalize_or(Vec3::NEG_Z);
        let along = (a * a - b * b + far * far) / (2.0 * far);
        let down = Vec3::new(side * out, -1.0, 0.15).reject_from(way).normalize_or(Vec3::Z);
        let elbow = way * along + down * (a * a - along * along).max(0.0).sqrt();
        let first = Quat::from_rotation_arc(Vec3::NEG_Y, elbow.normalize());
        let second = Quat::from_rotation_arc(Vec3::NEG_Y, first.inverse() * (way * far - elbow).normalize());
        let long = Vec3::new(s, s * more, s);
        // Nobody sees where the upper arm begins, so it goes on all the way back.
        let upper = from + elbow - own;
        [
            Transform::from_translation(own).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, upper.normalize_or(Vec3::NEG_Y))).with_scale(Vec3::new(s, s * upper.length() / short, s)),
            Transform::from_translation(from + elbow).with_rotation(first * second).with_scale(long),
            Transform::from_translation(wrist).with_rotation(hand).with_scale(Vec3::splat(s)),
        ]
    }

    /// The thighs, shins and feet, and all else that hangs from a joint, as `lap` has put it.
    pub fn legs(&mut self) -> [Transform; rig::JOINTS] {
        self.seat.tread(&self.frame);
        self.seat.pose.places(&self.frame).map(|place| self.seat.place * place)
    }
}

/// All that drivers see of themselves while they hold on.
#[cfg(test)]
pub fn themselves(cabin: Cabin, who: &Character) -> Shape {
    let (mut own, mut all, limbs) = lap(cabin, who);
    let mut places = own.legs();
    for (arm, forearm, hand, side) in ARMS {
        let (wrist, way) = own.holds(side);
        for (joint, place) in [arm, forearm, hand].into_iter().zip(own.arm(side, wrist, way)) {
            places[joint as usize] = place;
        }
    }
    let hands = own.hands(who).into_iter().flat_map(|all| all.into_iter().nth(Shows::Shut as usize)).flatten().zip(ARMS).map(|(mut hand, arm)| {
        hand.brighten();
        (arm.2, hand)
    });
    for (joint, limb) in limbs.into_iter().chain(hands) {
        all.add(&limb, places[joint as usize]);
    }
    all
}

/// How a hand is turned that is shut around something: as that runs `along`, from the last finger to the thumb, with the
/// fingers pointing as much as they can that `way`.
fn clasp(way: Vec3, along: Vec3) -> Quat {
    let fingers = way.reject_from(along).normalize_or(Vec3::NEG_Z);
    Quat::from_mat3(&Mat3::from_cols(fingers.cross(along), -fingers, -along)) * Quat::from_rotation_x(super::fine::ASKEW)
}

/// How high the side of a car without doors is, where one climbs in. On a bike it is the saddle.
pub fn over_the_side(kind: CarKind) -> f32 {
    if let Some(bike) = bikes::make(kind) {
        return bike.seat.y;
    }
    if kind == CarKind::GolfCart { room(kind).floor } else { room(kind).belt }
}

/// Where feet stand, and where the inside of a car that others look into begins.
pub fn floors(kind: CarKind) -> (f32, f32) {
    let room = room(kind);
    (room.floor, room.floor.max(room.belt - 0.35))
}

/// What is behind the windows of a car that nobody sits in, down to where the feet go.
pub fn vacant(cabin: impl Into<Cabin>, usual: Rgb, wear: Wear) -> Shape {
    let cabin = cabin.into();
    let seat = sitting(cabin.kind, &Character::default(), false);
    furnished(cabin, usual, wear, &seat, &Weight::usual(cabin.kind), room(cabin.kind).floor)
}

/// The same with everything in there, for those who stand close to it.
#[cfg(test)]
pub fn vacant_close(cabin: impl Into<Cabin>, usual: Rgb, wear: Wear) -> Shape {
    let cabin = cabin.into();
    detailed(cabin, usual, wear, &sitting(cabin.kind, &Character::default(), false), &Weight::usual(cabin.kind))
}

/// The same without the inner sides of its doors, and those: the left one, and the right one. See `doors::cards`.
pub fn vacant_by_doors(cabin: impl Into<Cabin>, usual: Rgb, wear: Wear) -> (Shape, [Shape; 2]) {
    let cabin = cabin.into();
    detailed_by_doors(cabin, usual, wear, &sitting(cabin.kind, &Character::default(), false), &Weight::usual(cabin.kind))
}

/// The inner side of a door that can open, -1 for the left.
#[derive(Component)]
pub struct Card(pub f32);

/// From where to where one sees `vacant_close`, and from where on `vacant` is enough.
pub fn ranges() -> [VisibilityRange; 2] {
    [VisibilityRange::abrupt(0.0, CLOSE), VisibilityRange::abrupt(CLOSE, f32::INFINITY)]
}

const CLOSE: f32 = 22.0;

/// How a wheel stands that never turns.
fn stands() -> Quat {
    Quat::from_rotation_x(-0.35)
}

impl Seat {
    /// See `fine::snug`.
    fn snug(&self, frame: &rig::Frame) -> f32 {
        if self.bike.is_some() { 1.0 } else { super::fine::snug(frame, self.place.scale.x) }
    }

    /// Where a hand holds the wheel, in the car.
    fn grip(&self, side: f32) -> Vec3 {
        if let Some((kind, stance)) = self.bike {
            return bikes::steer(kind, stance.steered).transform_point(bikes::grip(kind, side));
        }
        if self.lap {
            return self.wheel + LAP * Vec3::new(side, 1.0, 1.0) * self.place.scale.x;
        }
        if let Some(rim) = self.rim {
            let (at, up) = self.grip.hand(side);
            // On its way back a hand goes over the rim. A thick glove only leans on it.
            let out = Vec3::new(at.sin(), at.cos(), 0.0) * (rim.radius + 0.012 * up);
            return self.hub() + rim.turned(0.0) * (out + Vec3::Z * (0.05 * up + if self.fingers { 0.0 } else { 0.05 }));
        }
        let at = Vec3::new(side * WHEEL * 0.917, WHEEL * 0.4, 0.0);
        // Without fingers a hand is behind the rim.
        self.wheel + if self.fingers { stands() * at } else { at + Vec3::Z * 0.05 }
    }

    /// The middle of the steering wheel, which is where it shows best from outside.
    fn hub(&self) -> Vec3 {
        self.wheel + Vec3::Z * self.rim.map_or(0.0, |rim| rim.near)
    }

    /// The wheel when it is straight.
    fn stands(&self) -> Transform {
        Transform::from_translation(self.hub()).with_rotation(self.rim.map_or(stands(), |rim| rim.turned(0.0)))
    }

    /// What it turns on, straight from its middle to where that goes into something else. It is part of a dashboard in this color.
    /// Others see the wheel closer to the driver than it is for them, and lying flatter, so it sits on this a little askew.
    fn shaft(&self, to: Vec3, shell: crate::art::Rgb) -> Shape {
        const SIDES: usize = 12;
        let from = self.hub();
        let up = Vec3::X.cross(to - from).normalize();
        let rows = [(from, 0.030), (to, 0.036)].map(|(at, r)| {
            (0..=SIDES).map(|k| {
                let (sin, cos) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                at + (Vec3::X * cos + up * sin) * r
            }).collect::<Vec<_>>()
        });
        let mut m = Shape::new();
        m.indoors().skin(&rows, |_, k| Some(crate::panels::shade(shell, if (1..5).contains(&k) { 0.72 } else { 0.58 })));
        m
    }

    /// Where it meets the column the driver has in front of them, and not right below the wheel of someone short.
    fn column(&self, kind: CarKind) -> Vec3 {
        let near = |far: &f32| garage::column(kind, *far).z < self.hub().z - 0.13;
        garage::column(kind, [0.11, 0.14, 0.17, 0.20].into_iter().find(near).unwrap_or(0.23))
    }

    /// Which way that runs there, from the last finger to the thumb.
    fn along(&self, side: f32) -> Vec3 {
        if let Some((kind, stance)) = self.bike {
            return bikes::steer(kind, stance.steered).rotation * bikes::along(kind, side);
        }
        match self.rim {
            Some(rim) => {
                let (sin, cos) = self.grip.hand(side).0.sin_cos();
                rim.turned(0.0) * Vec3::new(-side * cos, side * sin, 0.0)
            }
            None => stands() * Vec3::new(-side * 0.4, 0.917, 0.0).normalize(),
        }
    }

    /// Where fingers point that go around it there, if the arm comes this `way`. They go over a handlebar from the inside and
    /// from behind, as it may point right at the elbow. Around a rim they go on from the arm, but always to its far side.
    fn over(&self, side: f32, way: Vec3) -> Vec3 {
        match (self.bike, self.rim) {
            (Some((kind, stance)), _) => bikes::steer(kind, stance.steered).rotation * Vec3::new(side * 0.7, -0.25, -0.7),
            (_, Some(rim)) => way + rim.turned(0.0) * Vec3::NEG_Z * 0.6,
            _ => way,
        }
    }

    /// How far ahead somebody has to sit to press the pedals with their knees still a little bent.
    fn short_of(&self, frame: &rig::Frame) -> f32 {
        let Some(cabin) = self.pedals else { return 0.0 };
        let hip = self.place.transform_point(self.pose.places(frame)[Joint::ThighR as usize].translation);
        let way = rear::pad(cabin, 0, 1.0) + ON_PEDAL - hip;
        let leg = (frame.thigh + frame.shin) * self.place.scale.x * 0.97;
        (-way.z - (leg * leg - way.x * way.x - way.y * way.y).max(0.0).sqrt()).max(0.0)
    }

    /// Feet on the pedals, for whoever can be seen doing that.
    fn tread(&mut self, frame: &rig::Frame) {
        let Some(cabin) = self.pedals else { return };
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let feet = self.feet;
        let up = rig::ANKLE * self.place.scale.x;
        let on = |which: usize| rear::pad(cabin, which, feet.down[which]) + ON_PEDAL;
        let brake = rear::pedals(cabin)[1];
        let rest = Vec3::new(brake.x - 0.14, rear::floor(cabin) + up + 0.05, brake.z + 0.10);
        // From one to the other it comes off a little.
        let over = |share: f32| Vec3::new(0.0, 0.015, 0.03) * (share * std::f32::consts::PI).sin();
        let (right, left) = (ease(feet.right), ease(feet.left));
        let own = self.place.compute_affine().inverse();
        for (side, to, toes) in [(1.0, on(0).lerp(on(1), right) + over(right), 0.62 - 0.12 * feet.down[0] * (1.0 - right)), (-1.0, rest.lerp(on(1) - Vec3::X * 0.02, left) + over(left), 0.50 + 0.12 * left)] {
            let toes = Quat::from_rotation_y(-side * 0.10) * Quat::from_rotation_x(toes);
            self.pose.tread(frame, side, own.transform_point3(to), toes, Vec3::new(side * 0.10, 1.0, -0.6));
        }
    }

    /// Both hands on it. If an arm is too short for that, they lean forward, turn that shoulder to it and slide a little
    /// ahead on the seat, and look ahead all the same.
    fn hold(&mut self, frame: &rig::Frame) {
        let mut best: Option<(f32, Pose)> = None;
        let from = self.pose.hips.z;
        for _ in 0..16 {
            for (.., side) in ARMS {
                self.grab(frame, side);
            }
            if !self.fingers {
                return;
            }
            let [left, right] = [-1.0, 1.0].map(|side| self.misses(frame, &self.pose, side).max(self.strains(frame, side)));
            let missing = left.max(right);
            // Bars that come close on one side only get further away on the other.
            if self.rim.is_some() || best.is_none_or(|(before, _)| missing < before) {
                best = Some((missing, self.pose));
            }
            if missing < 0.002 {
                break;
            }
            let [torso, head] = [Joint::Torso, Joint::Head].map(|joint| self.pose.joints[joint as usize]);
            let lean = Quat::from_rotation_y((right - left) * 0.4 / frame.shoulders) * Quat::from_rotation_x(-missing * 0.7 / frame.torso);
            self.pose.turn(Joint::Torso, lean * torso).turn(Joint::Head, lean.inverse() * head);
            self.pose.hips.z = (self.pose.hips.z - missing * 0.5).max(from - if self.bike.is_some() { 0.24 } else { 0.12 });
        }
        if let Some((_, pose)) = best {
            self.pose = pose;
        }
    }

    /// How much further an arm reaches for a wheel than it does at ease. The elbow of one that is straight jumps about.
    fn strains(&self, frame: &rig::Frame, side: f32) -> f32 {
        if self.rim.is_none() {
            return 0.0;
        }
        let (arm, _, hand, _) = ARMS[usize::from(side > 0.0)];
        let places = self.pose.places(frame);
        let far = places[arm as usize].translation.distance(places[hand as usize].translation);
        (far - (frame.arm + frame.forearm) * 0.965).max(0.0) * self.place.scale.x
    }

    /// How far what they hold is from where closed fingers would be around it.
    fn misses(&self, frame: &rig::Frame, pose: &Pose, side: f32) -> f32 {
        let hand = ARMS[usize::from(side > 0.0)].2;
        let at = pose.places(frame)[hand as usize].transform_point(super::fine::bar(frame, side));
        self.place.transform_point(at).distance(self.grip(side))
    }

    /// How far an elbow can go from the first of these places to the second, before the side of the car is in its way.
    fn fits(&self, frame: &rig::Frame, side: f32, [less, out]: [f32; 2]) -> f32 {
        let most = -self.window.0 - (frame.arm_radius + self.room) * self.place.scale.x;
        let (less, out) = (side * less, side * out);
        if self.bike.is_some() || out <= most { 1.0 } else { ((most - less) / (out - less).max(1e-4)).clamp(0.0, 1.0) }
    }

    /// One hand on it. With fingers it turns as the rim or the handlebar runs there, which then goes right through it.
    fn grab(&mut self, frame: &rig::Frame, side: f32) {
        let grip = self.grip(side);
        if !self.fingers {
            return self.hand(frame, side, grip);
        }
        let own = self.place.compute_affine().inverse();
        let (at, along) = (own.transform_point3(grip), own.transform_vector3(self.along(side)).normalize());
        let (_, forearm, hand, _) = ARMS[usize::from(side > 0.0)];
        let mut to = at;
        let mut turned = Quat::IDENTITY;
        let most = if self.bike.is_some() { 1.6 } else { ELBOW };
        // Where the wrist is depends on how the arm gets there.
        for _ in 0..5 {
            let x = [TUCKED, most].map(|out| {
                self.pose.reach_with(frame, side, to, out);
                self.place.transform_point(self.pose.places(frame)[forearm as usize].translation).x
            });
            let share = self.fits(frame, side, x);
            if share < 1.0 {
                self.pose.reach_with(frame, side, to, TUCKED.lerp(most, share));
            }
            let arm = self.pose.places(frame)[forearm as usize].rotation;
            let way = arm * Vec3::NEG_Y;
            let hand = clasp(self.over(side, way), along);
            turned = arm.inverse() * hand;
            to = at - hand * super::fine::bar(frame, side) + way * 0.05;
        }
        self.pose.turn(hand, turned);
    }

    /// Puts the left arm out of the window: the elbow lies on the door, and the hand points somewhere from there. `up` is how
    /// much of that has happened.
    fn out(&mut self, frame: &rig::Frame, to: Vec3, up: f32) {
        let up = up.min(1.0);
        if self.bike.is_some() {
            let grip = self.grip(-1.0);
            return self.hand(frame, -1.0, grip.lerp(to, up));
        }
        let (door, sill) = self.window;
        let s = self.place.scale.x;
        let shoulder = |seat: &Seat| seat.place.transform_point(seat.pose.places(frame)[Joint::ArmL as usize].translation);
        // Whoever sits low gets up a little for it, as far as the roof allows.
        let head = self.place.transform_point(self.pose.places(frame)[Joint::Head as usize].translation).y;
        let room = self.reach.1.y + 0.06 - head - 0.475 * frame.head * s;
        let lifted = (up * 2.0).min(1.0);
        self.pose.hips.y += (sill + 0.05 - shoulder(self).y).min(room).max(0.0) / s * lifted;
        let from = shoulder(self);
        let elbow = Vec3::new(door - 0.02, (sill + 0.12).max(from.y), from.z - if from.y > sill + 0.12 { 0.34 } else { 0.21 });
        let elbow = from + (elbow - from).normalize_or(Vec3::NEG_X) * frame.arm * s;
        self.grab(frame, -1.0);
        let own = self.place.compute_affine().inverse();
        let mut there = self.pose;
        // It lets go of the wheel.
        there.turn(Joint::HandL, Quat::IDENTITY);
        // Up first and then out, or it would take the way through the door.
        // Whose hand is around the rim, and not behind it, needs a little more room there.
        let inside = Vec3::new(door + if self.fingers { 0.17 } else { 0.08 }, sill + 0.24, from.z - 0.34);
        // In front of the post behind the window, too.
        let to = to.with_z(to.z.min(elbow.z - 0.03));
        let to = inside.lerp(to.with_y(to.y.max(sill + 0.14)), (up * 2.0 - 1.0).max(0.0));
        there.bend(frame, -1.0, own.transform_point3(elbow), own.transform_point3(to));
        self.pose = self.pose.blend(&there, lifted);
    }

    /// Bows and leans back only as far from how they `sat` as the steering wheel and the headrest let them.
    fn keep_back(&mut self, frame: &rig::Frame, who: &Character, sat: &Pose) {
        if self.bike.is_some() {
            return;
        }
        let (to, radius) = (self.pose, self.rim.map_or(WHEEL, |rim| rim.radius));
        let bow = |share: f32| {
            let mut pose = to;
            for joint in [Joint::Torso as usize, Joint::Head as usize] {
                pose.joints[joint] = sat.joints[joint].slerp(to.joints[joint], share);
            }
            pose
        };
        // And with what they have on the back of their head, off the headrest behind them.
        let hair = match who.part(super::Slot::Hair).key {
            "ponytail" | "afro" | "curls" => 0.205,
            _ => 0.175,
        };
        // Here there is a wall right behind it, and not only as high as that.
        let wall = self.pedals.is_some_and(|cabin| cabin.kind == CarKind::IceCream);
        let behind = |pose: &Pose| {
            let head = self.place * pose.places(frame)[Joint::Head as usize];
            let all = [(0.0, 0.0), (0.0, 0.10), (0.0, 0.20), (-0.10, 0.12), (0.10, 0.12)];
            all.map(|(x, y)| head.transform_point(Vec3::new(x, y, hair - x.abs() * 0.4))).map(|p| p.z - if wall { 0.0 } else { (p.y - self.wheel.y - 0.24).max(0.0) * 2.0 }).into_iter().fold(f32::MIN, f32::max)
        };
        let rest = behind(sat).max(self.place.translation.z + 0.30 * self.place.scale.x - 0.03);
        let clear = |pose: &Pose| {
            if behind(pose) > rest + 0.002 {
                return false;
            }
            let head = self.place * pose.places(frame)[Joint::Head as usize];
            [Vec3::new(0.0, 0.05, -0.13), Vec3::new(0.0, 0.18, -0.20), Vec3::new(0.0, 0.29, -0.22)].into_iter().all(|p| {
                let off = head.transform_point(p) - self.wheel;
                off.z > 0.05 || off.y > radius + 0.03
            })
        };
        if clear(&to) {
            return;
        }
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..6 {
            let share = (low + high) / 2.0;
            if clear(&bow(share)) { low = share } else { high = share }
        }
        self.pose = bow(low);
    }

    /// How much thicker a hand is than one with fingers.
    fn bulk(&self) -> f32 {
        if self.fingers { 0.0 } else { 0.05 }
    }

    /// The place next to this one where a hand is neither in the door, the wheel nor their own head.
    fn free(&self, frame: &rig::Frame, side: f32, mut at: Vec3) -> Vec3 {
        let ((door, sill), s, bulk) = (self.window, self.place.scale.x, self.bulk());
        if self.bike.is_none() {
            if at.y < sill + 0.16 + bulk {
                // Further down there is something to lean an arm on.
                let door = if at.y < sill { door + 0.14 } else { door };
                let wide = (-door - 0.14 - bulk).max(0.0);
                at.x = at.x.clamp(-wide, wide);
            }
            if (at - self.wheel).truncate().length() < self.rim.map_or(WHEEL, |rim| rim.radius) + 0.08 + bulk {
                at.z = at.z.max(self.wheel.z + 0.14 + bulk * 2.0);
            }
        }
        // Each hand stays on its own side of the face.
        let head = self.place * self.pose.places(frame)[Joint::Head as usize] * (Vec3::Y * 0.2);
        let size = frame.head * s;
        if at.y > head.y - 0.26 * size {
            at.x = head.x + side * ((at.x - head.x) * side).max((0.11 + 0.5 * (at.y - head.y).clamp(0.0, 0.16 * size)) * size + bulk);
            let away = at - head;
            at = head + away * ((0.27 * size + bulk) / away.length()).max(1.0);
        }
        at
    }

    /// Puts a hand somewhere in the car, or as near as the arm goes.
    fn hand(&mut self, frame: &rig::Frame, side: f32, at: Vec3) {
        let at = self.place.compute_affine().inverse().transform_point3(at);
        self.pose.reach(frame, side, at);
    }
}

/// Where hands rest that have nothing to do, from the hips.
const LAP: Vec3 = Vec3::new(0.07, 0.31, -0.27);

/// How far those on the bench in the back are from who sits in front of them.
const BEHIND: Vec3 = Vec3::new(0.0, 0.065, 0.90);

/// A place for the `n`th ghost who rides along, in the car's own space: next to the driver,
/// in the back, and then on the roof. Nobody can look through `dark` windows, so there they
/// sit in them.
pub fn perch(kind: CarKind, who: &Character, n: usize, dark: bool) -> (Transform, Pose) {
    let mut seat = seat(kind, who);
    let frame = parts::frame(who);
    if kind.is_bike() {
        // Behind the rider, holding on, and the next one behind that.
        let feet = Stance::default();
        seat = saddle(kind, who, feet);
        let hips = seat.place.translation;
        seat.place.translation += Vec3::new(0.0, 0.03, 0.34 + n as f32 * 0.3);
        for side in [-1.0, 1.0] {
            seat.hand(&frame, side, Vec3::new(side * 0.17, 1.02, hips.z + 0.10 + n as f32 * 0.3));
        }
        return (seat.place, seat.pose);
    }
    let s = seat.place.scale.x;
    let hips = seat.place.translation + Vec3::Y * (frame.thigh + frame.shin + rig::ANKLE) * s;
    let mut free = Vec::new();
    if hips.x.abs() > 0.2 {
        free.push(Vec3::X * -2.0 * hips.x);
        if kind.guests() > 1 {
            // The bench in the back is a bit higher.
            free.extend([BEHIND, BEHIND - 2.0 * hips.x * Vec3::X]);
        }
    }
    let moved = free.get(n).map(|moved| {
        let x = hips.x + moved.x;
        let sill = Vec3::new(x.signum() * kind.spec().half_width, room(kind).belt + 0.12, hips.z + moved.z);
        // The seat is not set for them, so they are as high as anybody of the usual size, if there is room for their head.
        let up = Weight::usual(kind).low() - Weight::of(&seat, &frame).low();
        let room = room(kind).roof - 0.03 - (hips.y + moved.y + (frame.torso + 0.375 * frame.head) * s);
        if dark { sill - hips } else { *moved + Vec3::Y * up.min(room.max(0.0)) }
    });
    let moved = moved.unwrap_or_else(|| {
        let up = n - free.len();
        for side in [-1.0, 1.0] {
            seat.pose.leg(side, 1.45, 0.2, 0.0);
        }
        let x = if up % 2 == 0 { -0.35 } else { 0.35 };
        let row = (up / 2) as f32 * 0.9;
        // Without a roof they sit on the tail, behind the seats.
        let (y, z) = match crate::legends::make(kind) {
            Some(make) if make.open => (room(kind).belt + 0.16, hips.z + 0.8 + row * 0.55),
            _ => (kind.spec().height + 0.1, 0.3 + row),
        };
        Vec3::new(x, y, z) - hips
    });
    for side in [-1.0, 1.0] {
        seat.hand(&frame, side, hips + LAP * Vec3::new(side, 1.0, 1.0) * s);
    }
    seat.place.translation += moved;
    (seat.place, seat.pose)
}

/// What somebody in the `n`th of these places does with the hand next to the driver, who could not see the other one. `None` is a
/// dance. There is nothing where they have more room than in a car.
pub fn shows(kind: CarKind, (place, pose): (Transform, Pose), frame: &rig::Frame, n: usize, which: Option<Gesture>, t: f32) -> Option<Pose> {
    let places = if garage::fit(kind).eye.x.abs() > 0.2 { kind.guests() } else { 0 };
    if kind.is_bike() || n >= places {
        return None;
    }
    let s = place.scale.x;
    let hips = place.translation + Vec3::Y * (frame.thigh + frame.shin + rig::ANKLE) * s;
    let reach = (hips - Vec3::ONE, Vec3::new(hips.x + 1.0, room(kind).roof - 0.12, hips.z + 0.1));
    let mut seat = Seat {
        place, wheel: hips, reach, pose, bike: None, rim: None, grip: Grip::default(), pedals: None, feet: Feet::default(), rest: pose,
        window: (0.0, 0.0), room: 0.0, lap: true, fingers: false,
    };
    across(&mut seat, frame, which, t);
    Some(seat.pose)
}

/// The eyes of whoever sits in the `n`th of these places, in the car's own space.
pub fn beside(kind: CarKind, n: usize) -> Vec3 {
    let eye = garage::fit(kind).eye;
    if kind.is_bike() {
        // Past the one in front of them, with all of their hair.
        return eye + Vec3::new(0.36, 0.22, 0.42 + n as f32 * 0.3);
    }
    if kind == CarKind::GolfCart && n > 0 {
        // Their bags are in the back, so the others are on the roof.
        return Vec3::new(if n % 2 == 1 { -0.35 } else { 0.35 }, kind.spec().height + 0.85, 0.3);
    }
    // Those in the back look out between the seats.
    match n {
        0 => Vec3::new(-eye.x, eye.y, eye.z),
        1 => eye + Vec3::new(0.12, 0.05, 0.95),
        _ => Vec3::new(-eye.x - 0.12, eye.y + 0.05, eye.z + 0.95),
    }
}

// ----------------------------------------------------------------- Acting

/// What a driver is up to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Eyes on the road.
    Drive,
    /// Waiting, looking around.
    Idle,
    /// A look over at whoever is on the left (-1) or the right (1).
    Glance(f32),
    /// Out of the driver's window.
    Wave,
    /// Their own celebration, as far as the car leaves room for it.
    Taunt,
    /// Something the player chose to say, with one hand and the head. The other one steers.
    Gesture(Gesture),
    /// A dance, as far as it goes with one hand on the wheel.
    Groove,
    /// Pulls the door shut, the one on the left (-1) or the right (1).
    Shut(f32),
}

/// What somebody does while the cars wait for the start, by seconds since the grid
/// came up: a wave when the camera comes down the side, a taunt as the lights come on.
pub fn on_grid(t: f32) -> (Act, f32) {
    let t = t.rem_euclid(12.0);
    match t {
        ..0.5 => (Act::Idle, t),
        ..2.2 => (Act::Glance(1.0), t - 0.5),
        ..4.9 => (Act::Wave, t - 2.2),
        ..7.2 => (Act::Idle, t),
        ..9.8 => (Act::Taunt, t - 7.2),
        _ => (Act::Idle, t),
    }
}

/// The pose `t` seconds into an act. With whoever looks at it `near`, on the next seat or behind them, it is for them.
fn perform(seat: &Seat, frame: &rig::Frame, who: &Character, act: Act, t: f32, near: bool) -> Pose {
    let mut now = *seat;
    let easy = rig::idle(t);
    let head = Joint::Head as usize;
    let settle = (t * 5.0).min(1.0);
    match act {
        Act::Drive => {}
        Act::Idle => {
            now.pose.joints[head] = easy.joints[head];
            // Drums on the wheel with one hand.
            let tap = (t * 13.0).sin().max(0.0) * 0.035;
            now.hand(frame, 1.0, seat.grip(1.0) + Vec3::Y * tap);
        }
        Act::Glance(side) => {
            now.pose.turn(
                Joint::Head,
                Quat::from_rotation_y(-side * 0.7 * settle) * Quat::from_rotation_x(-0.05),
            );
            if seat.bike.is_none() {
                now.pose.turn(Joint::Torso, Quat::from_rotation_y(-side * 0.18 * settle));
            }
        }
        Act::Wave if seat.bike.is_some() => {
            // One hand stays on the handlebars.
            let shake = (t * 10.0).sin();
            now.pose.turn(Joint::Head, Quat::from_rotation_x(0.1) * Quat::from_rotation_y(0.9 * settle));
            let out = seat.grip(-1.0) + Vec3::new(-0.36, 0.50 + shake * 0.05, 0.22 + shake * 0.07);
            now.hand(frame, -1.0, seat.grip(-1.0).lerp(out, settle));
            now.pose.turn(Joint::HandL, Quat::from_rotation_z(-0.5) * Quat::from_rotation_x(shake * 0.5));
        }
        Act::Wave => {
            let shake = (t * 10.0).sin();
            now.pose.turn(Joint::Head, Quat::from_rotation_y(0.9 * settle));
            now.pose.turn(Joint::Torso, Quat::from_rotation_z(0.10 * settle));
            let window = seat.reach.0.x + 0.06;
            let up = (seat.wheel.y + 0.30).min(seat.reach.1.y);
            let out = Vec3::new(window, up, seat.wheel.z + 0.12 + shake * 0.07);
            now.out(frame, out, settle);
            let wrist = Quat::from_rotation_z(-0.5) * Quat::from_rotation_x(shake * 0.5);
            now.pose.turn(Joint::HandL, wrist);
        }
        Act::Taunt => {
            let show = rig::celebrate(who, t);
            now.pose.joints[head] = show.joints[head];
            let torso = Joint::Torso as usize;
            now.pose.joints[torso] = seat.pose.joints[torso].slerp(show.joints[torso], 0.4);
            now.keep_back(frame, who, &seat.pose);
            // The hands follow the dance but stay out of the roof and the doors.
            let mut sitting = now.pose;
            for (arm, forearm, hand, _) in ARMS {
                for joint in [arm, forearm, hand] {
                    sitting.joints[joint as usize] = show.joints[joint as usize];
                }
            }
            let places = sitting.places(frame);
            let bulk = seat.bulk();
            let (low, high) = (seat.reach.0 + Vec3::Y * (0.10 + bulk * 2.0), seat.reach.1 - Vec3::new(0.0, bulk, 0.10 + bulk));
            for (_, _, hand, side) in ARMS {
                let want = seat.place.transform_point(places[hand as usize].translation);
                let want = now.free(frame, side, want.clamp(low, high));
                now.hand(frame, side, seat.grip(side).lerp(want, settle));
            }
        }
        Act::Shut(side) => {
            // `t` is how far open it still is.
            let pull = Vec3::new(side * (seat.reach.0.x.abs() - 0.36 + 0.4 * t), seat.wheel.y - 0.06, seat.wheel.z + 0.16 + 0.1 * t);
            now.pose.turn(Joint::Torso, Quat::from_rotation_z(-side * 0.25 * t));
            now.hand(frame, side, seat.grip(side).lerp(pull, (t * 4.0).min(1.0)));
        }
        Act::Gesture(which) if near => across(&mut now, frame, Some(which), t),
        Act::Groove if near => across(&mut now, frame, None, t),
        Act::Gesture(which) => gesture(&mut now, frame, which, t),
        Act::Groove => {
            let show = gestures::groove(t);
            for joint in [Joint::Torso, Joint::Head] {
                now.pose.joints[joint as usize] = show.joints[joint as usize];
            }
            // Out of the window and up to the edge of the roof, on every beat.
            let hit = (t * 2.0 * std::f32::consts::PI).cos();
            now.pose.joints[Joint::Torso as usize] = Quat::from_rotation_z(-0.14 * settle) * now.pose.joints[Joint::Torso as usize];
            let out = Vec3::new(seat.reach.0.x - 0.18, seat.reach.1.y + 0.04 + hit * 0.18, seat.wheel.z + 0.14);
            now.out(frame, out, settle);
            now.grab(frame, 1.0);
        }
    }
    now.pose
}

/// The left hand goes out of the window, where others can see it.
fn gesture(now: &mut Seat, frame: &rig::Frame, which: Gesture, t: f32) {
    let (grip, out, up) = (now.grip(-1.0), now.reach.0.x, gestures::swing(t));
    let (roof, wheel, sill) = (now.reach.1.y, now.wheel, now.window.1);
    let v = Vec3::new;
    let (turn, nod) = (Quat::from_rotation_y, Quat::from_rotation_x);
    // The shoulder goes up at the window, as the elbow has to get over the door, and the head stays under the roof.
    let windows = now.bike.is_none();
    let lean = Quat::from_rotation_z(if windows { -0.14 * up.min(1.0) } else { 0.0 });
    let outside = windows && !matches!(which, Gesture::Laugh | Gesture::Facepalm);
    now.pose.hips.x = if outside { -0.04 * up.min(1.0) } else { 0.0 };
    let held = now.pose.joints[Joint::HandL as usize];
    match which {
        Gesture::Wave => {
            let sway = (t * 8.5).sin();
            now.pose.turn(Joint::Head, turn(0.7 * up)).turn(Joint::Torso, lean);
            now.out(frame, v(out - 0.2 + sway * 0.14, roof + 0.12 - sway.abs() * 0.05, wheel.z + 0.14), up);
            gestures::aim(&mut now.pose, frame, -1.0, v(-0.3 + sway * 0.7, 1.0, 0.0), v(0.4, 0.0, 1.0));
        }
        Gesture::ThumbsUp => {
            let pump = (t * 6.5).sin().max(0.0) * 0.1;
            now.pose.turn(Joint::Head, turn(0.5 * up)).turn(Joint::Torso, lean);
            now.out(frame, v(out - 0.4, wheel.y + 0.22 + pump, wheel.z + 0.16), up);
            gestures::aim(&mut now.pose, frame, -1.0, v(-1.0, 0.1, -0.25), Vec3::Y);
        }
        Gesture::Clap => {
            // On the top of the door, as one hand is all there is.
            let apart = (t * 2.6 * std::f32::consts::PI).sin().abs();
            now.pose.turn(Joint::Head, turn(0.35) * nod(-0.05 + apart * 0.12)).turn(Joint::Torso, lean);
            now.out(frame, v(out - 0.1, sill + 0.10 + apart * 0.42, wheel.z - 0.1), up);
            gestures::aim(&mut now.pose, frame, -1.0, v(-0.4, apart * 0.7, -1.0), v(1.0, 0.0, 0.0));
        }
        Gesture::Laugh => {
            let (shake, rock) = ((t * 21.0).sin(), (t * 2.6).sin());
            // With that much hair there is no room to lean back in, so it goes forward over the wheel.
            let (back, up) = if now.fingers { (-0.15, 0.14) } else { (0.09, 0.38) };
            now.pose.turn(Joint::Torso, nod(back + rock * 0.09 + shake * 0.03));
            now.pose.turn(Joint::Head, nod(up + rock * 0.1 + shake * 0.09) * turn(rock * 0.25));
            // Slaps the wheel.
            let slap = (t * 7.0).sin().max(0.0) * 0.17;
            now.hand(frame, -1.0, grip + Vec3::Y * slap);
        }
        Gesture::Point => {
            let jab = (t * 5.0).sin().max(0.0).powi(3) * 0.12;
            now.pose.turn(Joint::Torso, turn(-0.2) * lean).turn(Joint::Head, turn(0.12));
            now.out(frame, v(out - 0.3, wheel.y + 0.3, wheel.z - 0.3 + jab), up);
            gestures::aim(&mut now.pose, frame, -1.0, v(-0.5, 0.15, -1.0), Vec3::Y);
        }
        Gesture::Facepalm => {
            let shake = if t > 0.6 { ((t - 0.6) * 5.5).sin() * 0.25 } else { 0.0 };
            now.pose.turn(Joint::Torso, nod(-0.08 * up)).turn(Joint::Head, turn(shake) * nod(if now.fingers { -0.32 } else { -0.15 } * up));
            let head = now.pose.places(frame)[Joint::Head as usize].transform_point(v(-0.05, 0.2, -0.2 - now.bulk() * 2.0));
            let face = now.place.transform_point(head);
            now.hand(frame, -1.0, grip.lerp(face, up.min(1.0)));
            gestures::aim(&mut now.pose, frame, -1.0, v(0.7, 0.75, 0.1), v(0.3, 0.6, 0.6));
        }
        Gesture::Shrug => {
            let up = up * (1.0 - ((t - 1.7) * 2.5).clamp(0.0, 1.0));
            now.pose.turn(Joint::Head, Quat::from_rotation_z(0.28 * up) * turn(0.3 * up));
            now.out(frame, v(out - 0.4, wheel.y + 0.14, wheel.z + 0.14), up);
            if up > 0.3 {
                gestures::aim(&mut now.pose, frame, -1.0, v(-1.0, 0.3, -0.2), v(0.0, 0.2, 1.0));
            }
        }
        Gesture::Fist => {
            let shake = (t * 17.0).sin();
            now.pose.turn(Joint::Torso, lean * nod(-0.08)).turn(Joint::Head, turn(0.45 * up) * nod(0.08 + shake * 0.03));
            now.out(frame, v(out - 0.16, roof + 0.06 + shake * 0.13, wheel.z + 0.06 + shake * 0.08), up);
        }
    }
    if now.fingers {
        // It comes off the wheel as it was around it.
        let hand = &mut now.pose.joints[Joint::HandL as usize];
        *hand = held.slerp(*hand, (up * 2.0).clamp(0.0, 1.0));
    }
    now.grab(frame, 1.0);
}

/// The same for whoever sits next to them: with the hand on that side, in front of the windshield. `None` is a dance.
fn across(now: &mut Seat, frame: &rig::Frame, which: Option<Gesture>, t: f32) {
    let v = Vec3::new;
    let (turn, nod) = (Quat::from_rotation_y, Quat::from_rotation_x);
    let side = if now.wheel.x > 0.05 { -1.0 } else { 1.0 };
    let up = gestures::swing(t);
    let joint = if side > 0.0 { Joint::ArmR } else { Joint::ArmL };
    let shoulder = now.place.transform_point(now.pose.places(frame)[joint as usize].translation);
    let arm = (frame.arm + frame.forearm) * now.place.scale.x;
    let (grip, roof) = (now.grip(side), now.reach.1.y);
    // To the side, up and ahead, in lengths of an arm.
    let show = |now: &mut Seat, x: f32, y: f32, z: f32| {
        let to = shoulder + v(side * x, y, -z) * arm;
        now.hand(frame, side, grip.lerp(to.with_y(to.y.min(roof)), up));
    };
    let looks = |far: f32| turn(-side * far * up);
    match which {
        Some(Gesture::Wave) => {
            let sway = (t * 8.5).sin();
            now.pose.turn(Joint::Head, looks(1.2));
            show(now, 0.50 + sway * 0.12, 0.66, 0.56);
            gestures::aim(&mut now.pose, frame, side, v(side * sway * 0.6, 1.0, -0.1), v(-side * 0.3, 0.0, -1.0));
        }
        Some(Gesture::ThumbsUp) => {
            let pump = (t * 6.5).sin().max(0.0) * 0.16;
            now.pose.turn(Joint::Head, looks(1.15) * nod(-pump * 0.6));
            show(now, 0.50, 0.34 + pump, 0.68);
            gestures::aim(&mut now.pose, frame, side, v(-side * 0.9, 0.0, -0.8), v(0.0, 1.0, 0.15));
        }
        Some(Gesture::Clap) => {
            // Knees can steer for a moment.
            let apart = (t * 3.2 * std::f32::consts::PI).sin().abs().powf(0.7);
            now.pose.turn(Joint::Head, looks(0.5) * nod(-0.05 + apart * 0.1));
            let middle = v(now.wheel.x + side * 0.06, shoulder.y + 0.15, shoulder.z - arm * 0.72);
            for (.., s) in ARMS {
                let from = now.grip(s);
                now.hand(frame, s, from.lerp(middle + Vec3::X * s * (0.025 + apart * 0.13), up));
                gestures::aim(&mut now.pose, frame, s, v(-s * 0.15, 1.0, -0.35), v(-s * 0.2, 0.0, 1.0));
            }
            return;
        }
        Some(Gesture::Laugh) => {
            let (shake, rock) = ((t * 21.0).sin(), (t * 2.6).sin());
            now.pose.turn(Joint::Torso, nod(-0.10 + rock * 0.04 + shake * 0.02));
            now.pose.turn(Joint::Head, looks(0.9) * nod(0.24 + rock * 0.1 + shake * 0.09));
            // Slaps the wheel.
            now.hand(frame, side, grip + Vec3::Y * (t * 7.0).sin().max(0.0) * 0.17);
        }
        Some(Gesture::Point) => {
            let jab = (t * 5.0).sin().max(0.0).powi(3) * 0.14;
            now.pose.turn(Joint::Head, looks(0.25));
            show(now, 0.34, 0.42, 0.90 - jab);
            gestures::aim(&mut now.pose, frame, side, v(side * 0.05, 0.08, -1.0), Vec3::Y);
        }
        Some(Gesture::Facepalm) => {
            let shake = if t > 0.6 { ((t - 0.6) * 5.5).sin() * 0.25 } else { 0.0 };
            now.pose.turn(Joint::Head, turn(shake) * nod(-0.35 * up));
            let head = now.pose.places(frame)[Joint::Head as usize].transform_point(v(side * 0.05, 0.25, -0.18));
            let face = now.place.transform_point(head);
            now.hand(frame, side, grip.lerp(face, up.min(1.0)));
            gestures::aim(&mut now.pose, frame, side, v(-side * 0.7, 0.75, 0.1), v(-side * 0.3, 0.6, 0.6));
        }
        Some(Gesture::Shrug) => {
            let back = 1.0 - ((t - 1.7) * 2.5).clamp(0.0, 1.0);
            now.pose.turn(Joint::Head, Quat::from_rotation_z(-side * 0.28 * up * back) * looks(1.0 * back));
            let to = shoulder + v(side * 0.54, 0.28, -0.66) * arm;
            now.hand(frame, side, grip.lerp(to, up * back));
            if up * back > 0.3 {
                gestures::aim(&mut now.pose, frame, side, v(side, 0.3, -0.5), v(side * 0.5, 0.1, 1.0));
            }
        }
        Some(Gesture::Fist) => {
            let shake = (t * 17.0).sin();
            now.pose.turn(Joint::Head, looks(0.2) * nod(0.05 + shake * 0.03));
            show(now, 0.40, 0.56 + shake * 0.10, 0.66);
        }
        None => {
            let dance = gestures::groove(t);
            for joint in [Joint::Torso, Joint::Head] {
                now.pose.joints[joint as usize] = dance.joints[joint as usize];
            }
            // Up to the roof on every beat.
            let hit = (t * 2.0 * std::f32::consts::PI).cos();
            show(now, 0.44, 0.50 + hit * 0.18, 0.62);
        }
    }
    now.grab(frame, -side);
}

/// Someone at the wheel. Set `act` and `since` to have them do something.
#[derive(Component)]
pub struct Driver {
    who: Character,
    kind: CarKind,
    seat: Seat,
    /// How the bike stands that they are on, if they are.
    pub stance: Stance,
    person: Entity,
    pub act: Act,
    /// Seconds into it.
    pub since: f32,
    /// How far they turn the wheel to the right.
    pub turned: f32,
    /// Somebody rides along with them, whom they turn to.
    pub along: bool,
    /// Where they look: to the right and up, from straight ahead.
    pub gaze: (f32, f32),
    /// How fast their car goes, from which one can tell what their feet do.
    pub speed: f32,
    /// What the two needles in front of them show, see `panels::Gauge`: the revs, and the speed.
    pub dials: [f32; 2],
    /// How far their mouth is open, see `rig::Person`.
    pub says: f32,
    /// Which lips go with it, see `rig::Person`.
    pub wide: f32,
    before: f32,
    pull: f32,
    /// How firmly each hand holds on, 0..1, after it did something else.
    firm: [f32; 2],
    hands: Option<Hands>,
}

/// The hands of a driver who has fingers: how they look for all that they do, and what they do.
struct Hands {
    looks: [[Handle<Mesh>; 2]; Shows::ALL.len()],
    shows: [Shows; 2],
}

/// What this driver moves in there: the steering wheel, or a pedal.
#[derive(Component, Clone, Copy)]
enum Moves {
    Wheel(Entity),
    Pedal(Entity, Cabin, usize),
    /// A needle: that of the revs is the first one.
    Needle(Entity, usize),
}

/// What the player's own hands and feet do. It is the same from everywhere.
#[derive(Resource, Default)]
pub struct Limbs {
    pub grip: Grip,
    pub feet: Feet,
}

impl Act {
    /// Which hands have let go of the wheel for it: it is the one at the window, or for whoever is `near` the one on that side.
    pub fn busy(self, near: bool, inner: f32) -> [bool; 2] {
        let one = |side: f32| [side < 0.0, side > 0.0];
        match self {
            Act::Drive | Act::Glance(_) => [false; 2],
            Act::Idle => one(1.0),
            Act::Taunt => [true; 2],
            Act::Shut(side) => one(side),
            Act::Gesture(Gesture::Clap) if near => [true; 2],
            Act::Gesture(_) | Act::Groove if near => one(inner),
            Act::Wave | Act::Gesture(_) | Act::Groove => one(-1.0),
        }
    }
}

/// The driver of the player's own car, who follows what happens in the game.
#[derive(Component)]
pub struct Me;

/// Drivers who go through what they do on the grid over and over, for the menus.
#[derive(Component)]
pub struct ShowOff;

pub fn plugin(app: &mut App) {
    app.init_resource::<Limbs>().add_systems(Update, (follow_game, show_off, act, (close_hands, moves)).chain().in_set(Cast));
}

fn follow_game(game: Res<Game>, groove: Res<crate::epic::Groove>, emotes: Res<Emotes>, doors: Res<Doors>, (voice, settings, springs): (Option<Res<Voice>>, Res<Settings>, Res<crate::springs::Springs>), mut me: Query<&mut Driver, With<Me>>, mut start: Local<f32>) {
    let w = &game.world;
    // From outside one's own mouth moves just as others see it.
    let says = voice.map_or(0.0, |v| v.own_mouth(&settings));
    for mut driver in &mut me {
        driver.says = says;
        driver.stance = Stance { rises: springs.own.rises, ..Stance::of(&w.car) };
        driver.dials = dials(w.car.kind, w.car.revs, w.car.speed);
        if let Some(t) = game.ending().and_then(|f| f.applause()) {
            // Starts on a beat, and stays on it.
            if driver.act != Act::Taunt || t < 0.02 {
                *start = groove.beat.round();
            }
            (driver.act, driver.since) = (Act::Taunt, ((groove.beat - *start) * 0.5).max(0.0));
            continue;
        }
        (driver.act, driver.since) =
            if w.clock > 0.0 { (Act::Drive, w.clock) } else { on_grid(w.time) };
        if let Some(shown) = &emotes.me {
            (driver.act, driver.since) = shown.act();
        }
        if let Some((side, open)) = doors.closing(w.ride) {
            (driver.act, driver.since) = (Act::Shut(side), open);
        }
    }
}

fn show_off(time: Res<Time<Real>>, mut drivers: Query<&mut Driver, With<ShowOff>>) {
    for mut driver in &mut drivers {
        (driver.act, driver.since) = on_grid(time.elapsed_secs());
    }
}

fn act(
    time: Res<Time<Real>>,
    mut drivers: Query<(&mut Driver, Has<Me>, Has<ShowOff>)>,
    mut people: Query<&mut Person>,
    (game, limbs, controls): (Res<Game>, Res<Limbs>, Option<Res<Controls>>),
    mut close: MessageReader<crate::audio::GameEvent>,
) {
    let near = close.read().any(|e| matches!(e.0, sim::Event::NearMiss(..)));
    let dt = time.delta_secs().min(0.05);
    for (mut driver, me, show) in &mut drivers {
        if !me && !show {
            driver.since += dt;
        }
        let Ok(mut person) = people.get_mut(driver.person) else { continue };
        (person.says, person.wide) = (driver.says, driver.wide);
        let (along, side) = (driver.along, inner(driver.kind));
        let busy = driver.act.busy(along, side);
        if let Some((kind, was)) = driver.seat.bike
            && was != driver.stance
        {
            driver.seat = Seat { fingers: driver.seat.fingers, ..saddle(kind, &driver.who, driver.stance) };
        }
        if driver.seat.rim.is_some() {
            let was = [-1.0, 1.0].map(|side| driver.seat.grip.hand(side));
            let trod = driver.seat.feet;
            if me {
                (driver.seat.grip, driver.seat.feet) = (limbs.grip, limbs.feet);
            } else {
                let now = driver.seat.grip.turned + (driver.turned - driver.seat.grip.turned) * (dt * 20.0).min(1.0);
                driver.seat.grip.step(now, busy, dt);
                driver.treads(dt);
            }
            if was != [-1.0, 1.0].map(|side| driver.seat.grip.hand(side)) || trod != driver.seat.feet {
                driver.seat.pose = driver.seat.rest;
                driver.seat.hold(&person.frame);
                driver.seat.tread(&person.frame);
            }
        }
        if me {
            driver.gaze = controls.as_ref().filter(|_| !game.film.is_clip()).map_or((0.0, 0.0), |c| c.gaze(None));
        }
        let mut want = perform(&driver.seat, &person.frame, &driver.who, driver.act, driver.since, along);
        driver.looks(&mut want);
        // Smooths over the change from one act to the next. A dance has to be sharper.
        let quick = if matches!(driver.act, Act::Taunt | Act::Groove | Act::Gesture(_) | Act::Shut(_)) { 20.0 } else { 14.0 };
        person.pose = person.pose.blend(&want, (dt * quick).min(1.0));
        if driver.seat.fingers && (driver.seat.rim.is_some() || driver.seat.bike.is_some()) {
            // But what is held is held, however quickly it turns.
            let mut firm = Seat { pose: person.pose, ..driver.seat };
            for (i, (arm, forearm, hand, side)) in ARMS.into_iter().enumerate() {
                driver.firm[i] = if busy[i] { 0.0 } else { (driver.firm[i] + dt * 4.0).min(1.0) };
                if driver.firm[i] == 0.0 {
                    continue;
                }
                firm.grab(&person.frame, side);
                let share = driver.firm[i] * driver.firm[i];
                for joint in [arm, forearm, hand] {
                    let to = firm.pose.joints[joint as usize];
                    let own = &mut person.pose.joints[joint as usize];
                    *own = own.slerp(to, share);
                }
            }
        }
        if me {
            let slides = game.world.phase == sim::Phase::Playing && game.world.car.is_drifting();
            let least = if near { 1.0 } else if slides { 0.7 } else { 0.0 };
            person.thrill = (person.thrill - dt * 0.8).max(least);
        }
    }
}

/// Which hand is next to the passenger: the left (-1) or the right one (1).
pub fn inner(kind: CarKind) -> f32 {
    if garage::fit(kind).eye.x > 0.05 { -1.0 } else { 1.0 }
}

/// What drivers see of their own gesture or dance, `t` seconds in: where a wrist is, from their eyes, and how the hand is
/// turned. It stays low and off the road ahead. `None` for a hand that holds on. `grip` is where that would be.
pub fn own(act: Act, t: f32, side: f32, inner: f32, grip: Vec3, tight: bool) -> Option<(Vec3, Quat)> {
    let v = |x: f32, y: f32, z: f32| Vec3::new(side * x, y, z);
    if side != inner && act != Act::Gesture(Gesture::Clap) {
        return None;
    }
    let (at, fingers, thumb) = match act {
        Act::Gesture(Gesture::Wave) => {
            let sway = (t * 8.5).sin();
            (v(0.29 + sway * 0.035, -0.17, -0.47), v(sway * 0.45, 1.0, -0.1), v(-1.0, 0.0, 0.0))
        }
        Act::Gesture(Gesture::ThumbsUp) => {
            let pump = (t * 6.5).sin().max(0.0) * 0.04;
            (v(0.29, -0.18 + pump, -0.42), v(-0.7, 0.0, -0.7), Vec3::Y)
        }
        Act::Gesture(Gesture::Clap) => {
            let apart = (t * 3.2 * std::f32::consts::PI).sin().abs().powf(0.7);
            (v(0.022 + apart * 0.10, -0.27, -0.40), v(-0.1, 1.0, -0.5), v(-0.2, 0.0, 1.0))
        }
        Act::Gesture(Gesture::Laugh) => {
            let slap = (t * 7.0).sin().max(0.0) * 0.12;
            (grip + v(0.0, 0.03 + slap, 0.07), v(-0.1, 0.1, -1.0), v(-1.0, 0.0, 0.0))
        }
        Act::Gesture(Gesture::Point) => {
            let jab = (t * 5.0).sin().max(0.0).powi(3) * 0.06;
            (v(0.23, -0.17, -0.46 + jab), v(-0.12, 0.15, -1.0), Vec3::Y)
        }
        // Over the eyes there would be nothing left to see.
        Act::Gesture(Gesture::Facepalm) => (v(0.23, -0.17, -0.28), v(-0.35, 1.0, 0.1), v(1.0, 0.0, 0.0)),
        Act::Gesture(Gesture::Shrug) => (v(if tight { 0.16 } else { 0.29 }, -0.20, -0.42), v(0.6, 0.15, -0.8), v(0.8, 0.1, 0.6)),
        Act::Gesture(Gesture::Fist) => (v(0.27, -0.15 + (t * 17.0).sin() * 0.025, -0.44), v(-0.2, 1.0, -0.3), v(-1.0, 0.0, 0.0)),
        Act::Groove => {
            let hit = (t * 2.0 * std::f32::consts::PI).cos();
            (v(0.27, -0.18 + hit * 0.05, -0.44), v(-0.2, 1.0, -0.3), v(-1.0, 0.0, 0.0))
        }
        _ => return None,
    };
    // Between the narrow sides of the smallest one there is less room, and the windshield is closer.
    let at = if tight { at * Vec3::new(0.5, 1.0, 0.62) + Vec3::Y * 0.07 } else { at };
    Some((at, gestures::pointing(fingers, thumb)))
}

/// The hand for it.
pub fn hand_of(act: Act) -> Shows {
    match act {
        Act::Gesture(Gesture::ThumbsUp) => Shows::Thumb,
        Act::Gesture(Gesture::Point) => Shows::Finger,
        Act::Gesture(Gesture::Fist) | Act::Groove => Shows::Fist,
        _ => Shows::Open,
    }
}

impl Driver {
    /// Whoever looks around has their head turned, and whoever only drives looks a little into the bend.
    fn looks(&self, pose: &mut Pose) {
        if !matches!(self.act, Act::Drive | Act::Idle | Act::Glance(_)) {
            return;
        }
        let (side, up) = self.gaze;
        let own = (side.hypot(up) / 0.12).min(1.0);
        let head = Joint::Head as usize;
        pose.joints[head] = pose.joints[head].slerp(self.seat.pose.joints[head], own);
        let bend = if self.seat.rim.is_some() && self.act == Act::Drive { (self.seat.grip.turned * 0.13).clamp(-0.26, 0.26) } else { 0.0 };
        pose.look((side + bend * (1.0 - own), up));
    }

    /// Whoever gets faster is on the gas, and whoever gets slower quicker than the air and the engine do is on the brake.
    fn treads(&mut self, dt: f32) {
        if self.seat.pedals.is_none() || dt <= 0.0 {
            return;
        }
        let pull = ((self.speed - self.before) / dt).clamp(-30.0, 30.0);
        self.before = self.speed;
        self.pull += (pull - self.pull) * (dt * 9.0).min(1.0);
        let gas = if self.speed.abs() > 1.0 && self.pull > -2.0 { (0.35 + self.pull / 9.0).clamp(0.0, 1.0) } else { 0.0 };
        self.seat.feet.step(gas, ((-self.pull - 3.0) / 9.0).clamp(0.0, 1.0), dt);
    }
}

/// Hands are shut as long as they are on the wheel or the handlebars. Once they let go, they show what is asked for.
fn close_hands(wardrobe: Res<rig::Wardrobe>, mut drivers: Query<&mut Driver>, people: Query<&Person>, mut limbs: Query<(&Limb, &mut Mesh3d)>) {
    // Until theirs are made they keep the hands they have, instead of none.
    if wardrobe.is_busy() {
        return;
    }
    for mut driver in &mut drivers {
        if driver.hands.is_none() {
            continue;
        }
        let Ok(person) = people.get(driver.person) else { continue };
        for (i, (_, _, hand, side)) in ARMS.into_iter().enumerate() {
            let lifted = driver.seat.rim.is_some() && driver.seat.grip.hand(side).1 > 0.35;
            let on = !lifted && driver.seat.misses(&person.frame, &person.pose, side) < 0.03;
            let busy = driver.act.busy(driver.along, inner(driver.kind))[i];
            let shows = if on { Shows::Shut } else if busy { hand_of(driver.act) } else { Shows::Open };
            let who = driver.person;
            let Some(hands) = driver.hands.as_mut().filter(|h| h.shows[i] != shows) else { continue };
            hands.shows[i] = shows;
            for (_, mut mesh) in limbs.iter_mut().filter(|(limb, _)| limb.0 == who && limb.1 == hand) {
                mesh.0 = hands.looks[shows as usize][i].clone();
            }
        }
    }
}

/// What the needles show then: the revs, and the speed.
pub fn dials(kind: CarKind, revs: f32, speed: f32) -> [f32; 2] {
    [revs / 1.12, speed.abs() / kind.spec().boost_top_speed]
}

/// Turns the wheels and the needles, and presses the pedals that others see.
fn moves(drivers: Query<&Driver>, mut parts: Query<(&Moves, &mut Transform)>) {
    for (part, mut t) in &mut parts {
        let (Moves::Wheel(inside) | Moves::Pedal(inside, ..) | Moves::Needle(inside, _)) = *part;
        let Ok((seat, dials)) = drivers.get(inside).map(|d| (&d.seat, d.dials)) else { continue };
        let now = match *part {
            Moves::Wheel(_) => seat.rim.map_or(t.rotation, |rim| rim.turned(seat.grip.turned)),
            Moves::Pedal(_, cabin, which) => rear::pressed(cabin, which, seat.feet.down[which]).rotation,
            Moves::Needle(_, which) => Quat::from_rotation_z(garage::gauge_angle(dials[which])),
        };
        if t.rotation != now {
            t.rotation = now;
        }
    }
}

// --------------------------------------------------------------- Building

/// Pillars, seats, dashboard and steering wheel: what the windows of a car show, apart
/// from the driver.
fn interior(cabin: Cabin, usual: Rgb, wear: Wear, seat: &Seat, who: &Character) -> Shape {
    // The floor would only be seen through an open door, or without a roof.
    let floor = if garage::roofless(cabin.kind) && seat.rim.is_some() { rear::floor(cabin) } else { floors(cabin.kind).1 };
    furnished(cabin, usual, wear, seat, &Weight::of(seat, &parts::frame(who)), floor)
}

/// Those on the bench behind the seats.
pub(super) fn in_the_back(kind: CarKind) -> [Weight; 2] {
    let hips = Weight::usual(kind).hips();
    [-1.0, 1.0].map(|side| Weight::on(&Weight::usual(kind), kind, (side * hips.x.abs(), hips.z + BEHIND.z), BEHIND.y))
}

/// All of the inside, as those see it who are close to the car.
#[cfg(test)]
fn detailed(cabin: Cabin, usual: Rgb, wear: Wear, seat: &Seat, driver: &Weight) -> Shape {
    let (mut m, cards) = detailed_by_doors(cabin, usual, wear, seat, driver);
    cards.iter().for_each(|card| _ = m.add(card, Transform::IDENTITY));
    m
}

/// That without the inner sides of its doors, and those.
fn detailed_by_doors(cabin: Cabin, usual: Rgb, wear: Wear, seat: &Seat, driver: &Weight) -> (Shape, [Shape; 2]) {
    let kind = cabin.kind;
    if kind.is_bike() {
        return default();
    }
    let mut m = Shape::new();
    if kind == CarKind::GolfCart {
        // Its seats belong to what is outside.
        furnish(&mut m, cabin);
    }
    garage::pillars(&mut m, kind, trim::paint(wear, usual));
    trim::finish(&mut m, kind, usual, wear);
    let (inside, doors) = garage::looked_into_by_doors(cabin, trim::paint(wear, cabin.paint), driver, seat.rim.is_none());
    m.add(&inside, Transform::IDENTITY);
    let (stays, cards) = crate::doors::cards(cabin, &doors);
    m.add(&stays, Transform::IDENTITY);
    if seat.rim.is_none() {
        m.add(&wheels::bare(cabin), seat.stands());
    }
    m.add(&seat.shaft(seat.column(kind), crate::panels::covers(cabin, usual).0), Transform::IDENTITY);
    (m, cards)
}

/// Where the steering column of the simple dashboard ends, a little way into it.
fn onto(cabin: Cabin, seat: &Seat) -> Vec3 {
    let Vec3 { x, y, z } = seat.hub();
    let (high, face) = match garage::hollow(cabin) {
        Some((_, front, _)) => (room(cabin.kind).belt - 0.07, (seat.wheel.z - 0.1).min(front + 0.55) - 0.06),
        // The cart brings its own.
        None => (0.86, -0.53),
    };
    Vec3::new(x, (y - 0.06).min(high), face.min(z - 0.12))
}

fn furnished(cabin: Cabin, usual: Rgb, wear: Wear, seat: &Seat, driver: &Weight, floor: f32) -> Shape {
    let kind = cabin.kind;
    // As much of what is in there as one makes out from outside.
    let (walls, leather) = cabin.colors().map_or((INSIDE, LEATHER), |c| (c.shell, c.seats));
    let room = room(kind);
    let mut m = Shape::new();
    if kind.is_bike() {
        // All of it can be seen from everywhere, so it is part of the bike.
        return m;
    }
    garage::pillars(&mut m, kind, trim::paint(wear, usual));
    trim::finish(&mut m, kind, usual, wear);
    m.indoors();
    if let Some((w, front, back)) = garage::hollow(cabin) {
        // Walls facing in, because the doors can only be seen from outside.
        let (low, high) = (floor, room.belt);
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        m.floor((-w, w), (front, back), low, DARK);
        m.quad(p(-w, low, back), p(-w, low, front), p(-w, high, front), p(-w, high, back), walls);
        m.quad(p(w, low, front), p(w, low, back), p(w, high, back), p(w, high, front), walls);
        m.quad(p(-w, low, front), p(w, low, front), p(w, high, front), p(-w, high, front), walls);
        // A little higher at the back, where the lid behind the windows bulges.
        let top = high + 0.045;
        m.quad(p(w, low, back), p(-w, low, back), p(-w, top, back), p(w, top, back), walls);
        // Dashboard, up to the steering column.
        let dash = (seat.wheel.z - 0.1).min(front + 0.55);
        let shell = crate::panels::covers(cabin, usual).0;
        m.block((high - 0.18, high + 0.03), (w, front, dash), (w, front, dash - 0.06), crate::panels::shade(shell, 1.12));
    }
    // Seats up to the shoulders, so the driver's head stands out from behind too.
    let s = room.scale;
    let shoulder = seat.wheel.y + 0.045;
    let sit = shoulder - 0.44 * s;
    if kind != CarKind::GolfCart {
        for (x, z) in places(kind) {
            let on = [Weight::on(driver, kind, (x, z), 0.0)];
            let sit = on[0].sit(sit, floor.min(room.floor) + 0.10);
            let z = z + on[0].moved(kind, (x, z));
            let _ = cushion(&mut m, &on, (x, 0.24 * s), (floor.min(room.floor), sit - 0.14, sit), (z - 0.3 * s, z + 0.2 * s), (0.0, leather), leather);
            m.block_at(x, (sit - 0.14, shoulder), (0.24 * s, z + 0.17 * s, z + 0.27 * s), (0.2 * s, z + 0.24 * s, z + 0.33 * s), leather);
        }
        if let Some((w, back)) = garage::hollow(cabin).and_then(|(w, _, back)| Some((w - 0.06, rear::bench(kind, garage::fit(kind).eye.z, back)?))) {
            let on = in_the_back(kind);
            let (sit, top) = (on[0].sit(room.belt - 0.16, floor + 0.10), room.belt + 0.09);
            let _ = cushion(&mut m, &on, (0.0, w), (floor, sit - 0.12, sit), (back - 0.42, back), (0.0, leather), leather);
            m.block((sit - 0.10, top), (w, back - 0.18, back - 0.05), (w * 0.94, back - 0.09, back), leather);
        }
    }
    furnish(&mut m, cabin);
    // The steering wheel, tilted towards the driver, or only what it sits on, if it turns.
    let mut wheel = Shape::new();
    wheel.indoors();
    if seat.rim.is_none() {
        wheel.ring(Vec3::ZERO, WHEEL, 0.017, 0x1D1830);
        wheel.cube(Vec3::ZERO, Vec3::new(WHEEL * 2.0, 0.035, 0.015), CHROME);
    }
    m.add(&wheel, seat.stands());
    m.indoors().add(&seat.shaft(onto(cabin, seat), crate::panels::covers(cabin, usual).0), Transform::IDENTITY);
    m
}

/// The same as `spawn_driver` for somebody who sits in there too: with all that the driver sees, instead of what is enough
/// from outside, and with their hands on the wheel.
pub fn spawn_within<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ink: &Handle<M>,
    cabin: Cabin,
    who: &Character,
    wear: Wear,
    car: Entity,
) -> Entity {
    let kind = cabin.kind;
    let mut seat = close(cabin, who);
    let frame = parts::frame(who);
    seat.pose = seat.rest;
    seat.hold(&frame);
    seat.tread(&frame);
    let mut room = Shape::new();
    room.add(&garage::cabin(cabin, trim::paint(wear, cabin.paint), &Weight::of(&seat, &frame)), Transform::from_translation(garage::fit(kind).eye));
    let inside = commands.spawn((cabin.frame(), Visibility::default(), Mesh3d(meshes.add(room.build())), MeshMaterial3d(ink.clone()), ChildOf(car))).id();
    spawn_person(commands, ink, kind, who, seat, true, inside, 0);
    spawn_moving(commands, meshes, ink, cabin, (&seat, Transform::IDENTITY), inside, 0);
    inside
}

/// The steering wheel of somebody who turns it, and the pedals and the needles, where one sees them. `dials` is where those
/// are moved to, see `panels::shown`.
fn spawn_moving<M: Material>(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<M>, cabin: Cabin, (seat, dials): (&Seat, Transform), inside: Entity, layer: usize) {
    let Some(rim) = seat.rim else { return };
    let wheel = (wheels::bare(cabin), Transform::from_translation(seat.hub()).with_rotation(rim.turned(0.0)), Moves::Wheel(inside));
    let pedals = seat.pedals.iter().flat_map(|_| [0, 1]).map(|i| (rear::pedal(cabin, i), rear::pressed(cabin, i, 0.0), Moves::Pedal(inside, cabin, i)));
    for (shape, at, what) in [wheel].into_iter().chain(pedals) {
        commands.spawn((Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), at, what, RenderLayers::layer(layer), ChildOf(inside)));
    }
    let eye = Transform::from_translation(garage::fit(cabin.kind).eye);
    for (i, gauge) in crate::panels::gauges(cabin).into_iter().enumerate() {
        let mesh = Mesh3d(meshes.add(crate::panels::needle(&gauge).build()));
        commands.spawn((mesh, MeshMaterial3d(ink.clone()), eye * dials * gauge.shows(0.0), Moves::Needle(inside, i), NotShadowCaster, ranges()[0].clone(), RenderLayers::layer(layer), ChildOf(inside)));
    }
}

/// Where the seats are: across, and along where somebody's hips are. The bus has more than one row of them.
pub(super) fn places(kind: CarKind) -> Vec<(f32, f32)> {
    let eye = garage::fit(kind).eye;
    if kind == CarKind::GolfCart || kind.is_bike() {
        return Vec::new();
    }
    let across: &[f32] = if eye.x.abs() < 0.05 { &[1.0] } else { &[1.0, -1.0] };
    let rows = if kind == CarKind::Bus { 7 } else { 1 };
    (0..rows).flat_map(|row| across.iter().map(move |side| (side * eye.x, eye.z + 0.14 + row as f32 * 1.15))).collect()
}

/// How high one sits in them, where the shoulders are, and the size of people. For the one who looks at them from inside.
pub(super) fn chair(kind: CarKind) -> (f32, f32, f32) {
    let (seat, s) = (seat(kind, &Character::default()), room(kind).scale);
    let shoulder = seat.wheel.y + 0.045;
    (shoulder - 0.44 * s, shoulder, s)
}

/// What people keep in the back of a camper and in a sleeper cab.
pub(super) fn furnish(m: &mut Shape, cabin: Cabin) {
    let kind = cabin.kind;
    let room = room(kind);
    let v = Vec3::new;
    let (walls, leather) = cabin.colors().map_or((INSIDE, LEATHER), |c| (c.shell, c.seats));
    match kind {
        _ if cabin.make == Make::Wagon => cargo::holidays(m),
        _ if cabin.make == Make::Limousine => {
            // What the driver doesn't hear is on the other side of this. Low enough to look over.
            m.block((room.floor - 0.03, 0.95), (0.70, 0.60, 0.65), (0.70, 0.60, 0.65), panels::shade(walls, 1.18));
            m.block((0.95, 0.962), (0.70, 0.597, 0.612), (0.70, 0.597, 0.612), cabins::BRASS);
        }
        _ if cabin.make == Make::Stunt => {
            // One hoop behind the seats, on the floor and right under the roof.
            let bar = |m: &mut Shape, a: Vec3, b: Vec3| {
                m.rod(a, b, 0.022, 10, CHROME);
            };
            let (z, foot, bend, top) = (0.66, 0.655, v(0.585, 1.25, 0.66), 1.318);
            for side in [-1.0, 1.0] {
                let p = |x: f32, y: f32| v(side * x, y, z);
                let points = [p(foot, room.floor - 0.03), p(foot, 0.90), p(bend.x, bend.y), p(0.50, top), p(0.0, top)];
                points.windows(2).for_each(|two| bar(m, two[0], two[1]));
                points[1..4].iter().for_each(|at| {
                    m.sphere(*at, Vec3::splat(0.022), (6, 10), |_, _| CHROME);
                });
            }
        }
        _ if cabin.make == Make::Cases => cases(m, room.floor),
        CarKind::Van => {
            // A sofa across the back, a kitchen along one side, and the clubs.
            m.block((room.floor, 1.12), (0.78, 1.55, 2.3), (0.76, 1.55, 2.3), leather);
            m.block((1.12, 1.58), (0.76, 2.08, 2.3), (0.72, 2.16, 2.3), leather);
            for (x, color) in [(-0.5, 0x17A398), (0.44, 0xF5B82E)] {
                m.block_at(x, (1.13, 1.42), (0.17, 1.86, 2.04), (0.15, 1.96, 2.08), color);
            }
            m.block_at(0.56, (room.floor, 1.3), (0.22, -0.35, 1.0), (0.22, -0.35, 1.0), 0x2F8F83);
            m.block_at(0.56, (1.3, 1.34), (0.24, -0.38, 1.03), (0.24, -0.38, 1.03), 0xFBEBCF);
            m.cube(v(0.56, 1.42, 0.0), v(0.17, 0.16, 0.17), CHROME);
            m.block_at(-0.6, (room.floor, 1.36), (0.13, 0.35, 0.6), (0.14, 0.34, 0.62), 0x5C8FB8);
            for (i, x) in [-0.67, -0.6, -0.53].into_iter().enumerate() {
                let top = v(x, 1.62 + i as f32 * 0.05, 0.48);
                m.rod(v(x, 1.3, 0.48), top, 0.012, 4, CHROME);
                m.cube(top, v(0.05, 0.05, 0.1), DARK);
            }
        }
        CarKind::Truck => {
            // The wall to the trailer, and a bunk under it. What is right at the end of the cab is cut off for those outside.
            let back = -kind.spec().half_length + 2.19;
            let w = 1.08;
            m.block((room.floor, room.roof), (w, back - 0.02, back), (w, back - 0.02, back), walls);
            m.block((room.floor, 1.86), (1.0, back - 0.5, back - 0.02), (1.0, back - 0.5, back - 0.02), DARK);
            m.block((1.86, 2.0), (0.98, back - 0.5, back - 0.02), (0.96, back - 0.47, back - 0.02), 0x5C8FB8);
            m.block_at(-0.7, (2.0, 2.12), (0.22, back - 0.44, back - 0.06), (0.17, back - 0.38, back - 0.1), 0xFBEBCF);
            // Somebody's trophy shelf.
            m.cube(v(0.45, 2.5, back - 0.105), v(0.7, 0.03, 0.18), leather);
            for x in [0.25, 0.45, 0.65] {
                m.cube(v(x, 2.58, back - 0.1), v(0.07, 0.13, 0.07), 0xF5B82E);
            }
        }
        _ => {}
    }
}

/// What a film crew has in its vans: black cases with metal corners, strapped to the wall. The way through stays free, and
/// so does the rear window.
fn cases(m: &mut Shape, floor: f32) {
    let v = Vec3::new;
    const SKIN: Rgb = 0x3D4152;
    const EDGE: Rgb = 0xA3A8B8;
    for (x, z, half, low, high) in [(0.50, 0.42, 0.50, floor, 0.98), (0.52, 0.42, 0.44, 0.98, 1.34), (0.48, 1.62, 0.56, floor, 1.12), (-0.50, 1.70, 0.48, floor, 1.04)] {
        let w = 0.27;
        m.block_at(x, (low, high), (w, z - half, z + half), (w, z - half, z + half), SKIN);
        // A rail along its upper edge, and a handle.
        for side in [-1.0f32, 1.0] {
            m.cube(v(x + side * w, high - 0.02, z), v(0.026, 0.052, half * 2.0 + 0.026), EDGE);
            m.cube(v(x, high - 0.02, z + side * half), v(w * 2.0 - 0.026, 0.052, 0.026), EDGE);
        }
        let inner = x - x.signum() * (w + 0.012);
        m.cube(v(inner, (low.max(0.80) + high) / 2.0 - 0.01, z), v(0.024, 0.036, 0.20), EDGE);
    }
    // One strap over each stack, down to the floor and up to the wall.
    for (side, z, x, high) in [(1.0, 0.30, 0.52, 1.34), (1.0, 1.50, 0.48, 1.12), (-1.0, 1.62, 0.50, 1.04)] {
        let (inner, outer) = (side * (x - 0.27 - 0.020), side * 0.80);
        m.cube(v((inner + outer) / 2.0, high + 0.012, z), v((outer - inner).abs(), 0.010, 0.060), 0xF5B82E);
        m.cube(v(inner, (floor + high) / 2.0 + 0.006, z), v(0.010, high - floor + 0.022, 0.060), 0xF5B82E);
    }
}

/// All of what `spawn_driver` makes but the plate, as one shape.
#[cfg(test)]
pub fn occupied(cabin: impl Into<Cabin>, usual: Rgb, who: &Character, wear: Wear) -> Shape {
    let cabin = cabin.into();
    let seat = out_there(cabin, who);
    let mut m = detailed(cabin, usual, wear, &seat, &Weight::of(&seat, &parts::frame(who)));
    if let Some(rim) = seat.rim {
        m.add(&wheels::bare(cabin), Transform::from_translation(seat.hub()).with_rotation(rim.turned(0.0)));
    }
    for i in seat.pedals.iter().flat_map(|_| [0, 1]) {
        m.add(&rear::pedal(cabin, i), rear::pressed(cabin, i, 0.0));
    }
    let (frame, mut limbs) = parts::handy(who);
    rig::still(who, &mut limbs[Joint::Head as usize]);
    if let Some(hands) = parts::hands(who, seat.snug(&frame)) {
        let [left, right] = hands.into_iter().nth(Shows::Shut as usize).unwrap();
        (limbs[Joint::HandL as usize], limbs[Joint::HandR as usize]) = (left, right);
    }
    for (limb, place) in limbs.iter_mut().zip(seat.pose.places(&frame)) {
        m.add(limb.brighten(), seat.place * place);
    }
    m
}

/// Whoever others see at the wheel of their own car, with their feet on the pedals.
fn out_there(cabin: Cabin, who: &Character) -> Seat {
    let mut seat = seat(cabin.kind, who);
    if !cabin.kind.is_bike() {
        seat.pedals = Some(cabin);
        let frame = parts::frame(who);
        seat.pose = seat.rest;
        let ahead = seat.short_of(&frame);
        seat.place.translation.z -= ahead;
        // Those with the shortest legs would have the wheel at their chest.
        seat.wheel.z -= (ahead - 0.12).max(0.0);
        seat.hold(&frame);
        seat.tread(&frame);
    }
    seat
}

/// Everything behind the windows of a car, driver included, and its license plate, as a
/// child of the car.
/// Hide the entity this returns while the camera is inside.
pub fn spawn_driver<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ink: &Handle<M>,
    (cabin, paint): (Cabin, Rgb),
    who: &Character,
    (plate, wear): (Plate, Wear),
    car: Entity,
    layer: usize,
) -> Entity {
    let seat = out_there(cabin, who);
    let inside = spawn_inside(commands, meshes, ink, (cabin, paint), (&seat, who), (plate, wear), car, layer);
    spawn_person(commands, ink, cabin.kind, who, seat, true, inside, layer);
    spawn_moving(commands, meshes, ink, cabin, (&seat, crate::panels::shown(cabin)), inside, layer);
    inside
}

fn spawn_inside<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ink: &Handle<M>,
    (cabin, paint): (Cabin, Rgb),
    (seat, who): (&Seat, &Character),
    (plate, wear): (Plate, Wear),
    car: Entity,
    layer: usize,
) -> Entity {
    let inside = commands.spawn((cabin.frame(), Visibility::default(), RenderLayers::layer(layer), ChildOf(car))).id();
    let furniture = interior(cabin, paint, wear, seat, who);
    if furniture.triangles() > 0 {
        let (close, cards) = detailed_by_doors(cabin, paint, wear, seat, &Weight::of(seat, &parts::frame(who)));
        for (card, side) in cards.into_iter().zip([-1.0, 1.0]).filter(|(card, _)| !card.is_empty()) {
            commands.spawn((Card(side), Mesh3d(meshes.add(card.build())), MeshMaterial3d(ink.clone()), Transform::default(), ranges()[0].clone(), RenderLayers::layer(layer), ChildOf(inside)));
        }
        for (it, range) in [close, furniture].into_iter().zip(ranges()) {
            commands.spawn((Mesh3d(meshes.add(it.build())), MeshMaterial3d(ink.clone()), Transform::default(), range, RenderLayers::layer(layer), ChildOf(inside)));
        }
    }
    commands.spawn((
        Mesh3d(meshes.add(plate.shape(cabin.kind, wear).build())),
        MeshMaterial3d(ink.clone()),
        Transform::default(),
        RenderLayers::layer(layer),
        ChildOf(inside),
    ));
    inside
}

fn spawn_person<M: Material>(
    commands: &mut Commands,
    ink: &Handle<M>,
    kind: CarKind,
    who: &Character,
    seat: Seat,
    near: bool,
    inside: Entity,
    layer: usize,
) -> Entity {
    let person = rig::spawn(commands, ink, who, inside, layer, Some(seat.pose), Some(if kind.is_bike() { rig::Room::Open } else { rig::Room::Under(headroom(kind, &parts::frame(who))) }), near);
    commands.entity(person).insert(seat.place);
    let snug = seat.snug(&parts::frame(who));
    let fingers = seat.fingers && parts::has_fingers(who);
    let hands = fingers.then(|| Hands { looks: default(), shows: [Shows::Open; 2] });
    commands
        .entity(inside)
        .insert(Driver {
            who: *who, kind, seat, stance: Stance::PARKED, person, act: Act::Drive, since: 0.0, turned: 0.0, along: false, says: 0.0, wide: 0.0, gaze: (0.0, 0.0),
            speed: 0.0, dials: [0.0; 2], before: 0.0, pull: 0.0, firm: [1.0; 2], hands,
        });
    if fingers {
        let who = *who;
        commands.queue(move |world: &mut World| {
            let all = rig::made(world, &who, rig::Order::Hands { snug });
            let hands = world.get_mut::<Driver>(inside).and_then(|driver| Some(driver.into_inner().hands.as_mut()?));
            if let Some(hands) = hands {
                hands.looks = std::array::from_fn(|i| std::array::from_fn(|k| all[i * 2 + k].clone()));
            }
        });
    }
    person
}

/// The same for somebody in traffic. Returns what is inside the car, and the driver.
pub fn spawn_stranger<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ink: &Handle<M>,
    car: (CarKind, Rgb),
    who: &Character,
    plate: Plate,
    on: Entity,
) -> (Entity, Entity) {
    let seat = sitting(car.0, who, false);
    let inside = spawn_inside(commands, meshes, ink, (car.0.into(), car.1), (&seat, who), (plate, Wear::default()), on, 0);
    let person = spawn_person(commands, ink, car.0, who, seat, false, inside, 0);
    (inside, person)
}

/// A car of this kind and color with this character at the wheel, on its own. Returns
/// the car, and its driver to give something to do.
pub fn spawn_car<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ink: &Handle<M>,
    (kind, paint): (CarKind, Rgb),
    who: &Character,
    (plate, wear): (Plate, Wear),
    layer: usize,
) -> (Entity, Entity) {
    let place = tuning::down(tuning::Sits::of(kind, wear).drop);
    let car = commands
        .spawn((
            Mesh3d(meshes.add(trim::whole(kind, paint, wear).build())),
            MeshMaterial3d(ink.clone()),
            place,
            RenderLayers::layer(layer),
        ))
        .id();
    commands.spawn((
        (shade::OnStage, shade::Glow::of(kind, paint, wear)),
        Mesh3d(meshes.add(shade::shape(sim::Kind::Own(kind)).build())),
        MeshMaterial3d(ink.clone()),
        shade::on_stage(&place),
        RenderLayers::layer(layer),
        NotShadowCaster,
        ChildOf(car),
    ));
    let driver = spawn_driver(commands, meshes, ink, (kind.into(), paint), who, (plate, wear), car, layer);
    (car, driver)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::{cast, each};

    /// The first place where an edge of one goes through a face of the other.
    fn hits(edges: &[[Vec3; 2]], walls: &[Wall]) -> Option<Vec3> {
        let points = || edges.iter().flatten();
        let (low, high) = points().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
        let near: Vec<_> = walls.iter().filter(|w| w.low.cmple(high).all() && w.high.cmpge(low).all()).map(|w| w.at).collect();
        edges.iter().find_map(|[from, to]| near.iter().find_map(|[a, b, c]| {
            let (way, ab, ac) = (*to - *from, *b - *a, *c - *a);
            let p = way.cross(ac);
            let det = ab.dot(p);
            if det.abs() < 1e-10 {
                return None;
            }
            let to_a = *from - *a;
            let q = to_a.cross(ab);
            let (u, v, t) = (to_a.dot(p) / det, way.dot(q) / det, ac.dot(q) / det);
            (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)).then(|| *from + way * t)
        }))
    }

    fn edges(m: &Shape, at: Transform) -> Vec<[Vec3; 2]> {
        m.faces().flat_map(|f| {
            let [a, b, c] = f.at.map(|p| at.transform_point(p));
            // Faces that share an edge have it the other way around.
            [[a, b], [b, c], [c, a]].into_iter().filter(|[a, b]| (a.x, a.y, a.z) < (b.x, b.y, b.z))
        }).collect()
    }

    /// A face, and the box around it.
    #[derive(Clone, Copy)]
    struct Wall {
        low: Vec3,
        high: Vec3,
        at: [Vec3; 3],
    }

    fn walls(m: &Shape, at: Vec3) -> Vec<Wall> {
        m.faces().map(|f| f.at.map(|p| p + at)).map(|at| Wall { low: at[0].min(at[1]).min(at[2]), high: at[0].max(at[1]).max(at[2]), at }).collect()
    }

    /// However far the handlebars or the wheel are turned, and whoever does it, closed hands stay around them. The same from the next seat, and for what drivers see of themselves.
    #[test]
    fn closed_hands_hold_on() {
        let mut bad = Vec::new();
        for kind in (0..20).map(CarKind::from_index) {
            for (n, who) in (0..cast::CAST.len()).map(cast::look).enumerate().filter(|(_, who)| parts::has_fingers(who)) {
                let frame = parts::frame(&who);
                if kind.is_bike() {
                    for steered in (-4..=4).map(|i| i as f32 / 4.0 * sim::LOCK) {
                        for lean in [-0.6, 0.0, 0.6] {
                            let seat = saddle(kind, &who, Stance { lean, steered, foot: 0.0, ..Stance::PARKED });
                            for (.., side) in ARMS {
                                let off = seat.misses(&frame, &seat.pose, side);
                                if off > 0.01 {
                                    bad.push(format!("{kind:?} {n} {steered:.2} {lean} {side}: {off:.3}"));
                                }
                            }
                        }
                    }
                    continue;
                }
                let mut own = lap(kind.into(), &who).0;
                let mut seats = [("outside", out_there(kind.into(), &who)), ("beside", close(kind.into(), &who))];
                let mut grip = Grip::default();
                // Lock to lock and back in five seconds.
                for i in 0..300 {
                    grip.step((i as f32 / 60.0 * std::f32::consts::TAU / 5.0).sin() * 900f32.to_radians() / 2.0, [false; 2], 1.0 / 60.0);
                    for (what, seat) in &mut seats {
                        (seat.grip, seat.pose) = (grip, seat.rest);
                        seat.hold(&frame);
                        for (.., side) in ARMS {
                            let off = seat.misses(&frame, &seat.pose, side);
                            if off > 0.02 {
                                bad.push(format!("{kind:?} {n} {what} {:.2} {side} at {:?}: {off:.3}", grip.turned, grip.hand(side)));
                            }
                        }
                    }
                    own.follow(grip, Feet::default(), 0.0);
                    for (.., side) in ARMS {
                        let (wrist, way) = own.holds(side);
                        let off = (wrist + way * super::super::fine::bar(&frame, side) * own.seat.place.scale.x).distance(own.seat.grip(side));
                        let long = own.arm(side, wrist, way)[1].scale;
                        if off > 0.005 || long.y > long.x * 1.45 {
                            bad.push(format!("{kind:?} {n} own {:.2} {side} at {:?}: {off:.3} {:.2}", grip.turned, grip.hand(side), long.y / long.x));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.iter().step_by((bad.len() / 60).max(1)).cloned().collect::<Vec<_>>().join("\n"));
    }

    /// Every wheel is on a column that goes straight on from it, more or less, and nobody's legs are in its way.
    #[test]
    fn wheels_are_on_something() {
        let mut bad = Vec::new();
        for kind in (0..20).map(CarKind::from_index).filter(|k| !k.is_bike()) {
            for (n, who) in (0..cast::CAST.len()).map(cast::look).enumerate() {
                let (frame, limbs) = parts::handy(&who);
                for (what, seat) in [("driver", out_there(kind.into(), &who)), ("stranger", sitting(kind, &who, false))] {
                    let from = seat.stands();
                    for (where_to, to) in [("column", seat.column(kind)), ("dashboard", onto(kind.into(), &seat))] {
                        let way = to - from.translation;
                        let bend = way.angle_between(from.rotation * Vec3::NEG_Z).to_degrees();
                        if n == 0 {
                            println!("{kind:?} {what} {where_to}: {:.2} m, {bend:.0} degrees", way.length());
                        }
                        // The large ones of a bus and a truck lie almost flat.
                        if bend > if kind == CarKind::Bus || kind == CarKind::Truck { 55.0 } else { 40.0 } {
                            bad.push(format!("{kind:?} {n} {what} {where_to}: bent by {bend:.0} degrees"));
                        }
                        let shaft = walls(&seat.shaft(to, DARK), Vec3::ZERO);
                        let mut held = seat;
                        for turned in [0.0f32, 7.8, -7.8] {
                            if seat.rim.is_some() {
                                (held.grip, held.pose) = (Grip::default(), seat.rest);
                                for i in 1..=120 {
                                    held.grip.step(turned * i as f32 / 120.0, [false; 2], 1.0 / 60.0);
                                }
                                held.hold(&frame);
                                if held.pedals.is_some() {
                                    held.tread(&frame);
                                }
                            }
                            let places = held.pose.places(&frame);
                            for joint in Joint::ALL {
                                if let Some(p) = hits(&edges(&limbs[joint as usize], held.place * places[joint as usize]), &shaft) {
                                    bad.push(format!("{kind:?} {n} {what} {where_to} {turned}: {joint:?} at {p:.2}"));
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
    }

    /// No shoe looks out from under a car.
    #[test]
    fn feet_stay_in_the_car() {
        const FINE: f32 = 0.02;
        let mut bad = Vec::new();
        for kind in (0..20).map(CarKind::from_index).filter(|k| !k.is_bike() && !matches!(k, CarKind::GolfCart | CarKind::Bus)) {
            let eye = garage::fit(kind).eye;
            let cell = |x: f32, z: f32| [((x - eye.x + 0.6) / FINE).round() as i32, ((z - eye.z + 1.4) / FINE).round() as i32];
            // How low the body is, wherever feet may be.
            let mut under = [[f32::MAX; 70]; 60];
            for [a, b, c] in garage::loaded(kind, garage::paint(kind)).faces().map(|f| f.at) {
                let (b, c) = (b - a, c - a);
                let area = b.x * c.z - b.z * c.x;
                let (low, high) = [a + b, a + c].iter().fold((a, a), |(l, h), p| (l.min(*p), h.max(*p)));
                let ([x0, z0], [x1, z1]) = (cell(low.x, low.z), cell(high.x, high.z));
                for i in x0.max(0)..=x1.min(59) {
                    for k in z0.max(0)..=z1.min(69) {
                        let (px, pz) = (i as f32 * FINE - 0.6 + eye.x - a.x, k as f32 * FINE - 1.4 + eye.z - a.z);
                        let (u, w) = ((px * c.z - pz * c.x) / area, (b.x * pz - b.z * px) / area);
                        if area.abs() > 1e-7 && u >= -1e-4 && w >= -1e-4 && u + w <= 1.0001 {
                            let it = &mut under[i as usize][k as usize];
                            *it = it.min(a.y + b.y * u + c.y * w);
                        }
                    }
                }
            }
            for n in 0..cast::CAST.len() {
                let who = cast::look(n);
                let (frame, limbs) = parts::handy(&who);
                let mut seat = out_there(kind.into(), &who);
                for down in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]] {
                    (seat.feet.down, seat.feet.right) = (down, down[1]);
                    seat.tread(&frame);
                    let places = seat.pose.places(&frame);
                    for joint in [Joint::FootL, Joint::FootR, Joint::ShinL, Joint::ShinR] {
                        let place = seat.place * places[joint as usize];
                        let deep = limbs[joint as usize].points().map(|p| place.transform_point(*p)).filter_map(|p| {
                            let [i, k] = cell(p.x, p.z);
                            Some(under.get(i as usize)?.get(k as usize)? - p.y).filter(|d| *d < 9.0)
                        }).fold(0.0, f32::max);
                        if deep > 0.0 {
                            bad.push(format!("{kind:?} {n} {down:?} {joint:?}: {deep:.3} too low"));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
    }

    /// And no toes through the shield of the scooter, on the road or waiting.
    #[test]
    fn toes_stay_behind_the_shield() {
        let mut bad = Vec::new();
        for (n, shoes) in (0..cast::CAST.len()).flat_map(|n| (0..parts::SOLES.len()).map(move |s| (n, s))) {
            let mut who = cast::look(n);
            who.picks[crate::people::Slot::Shoes as usize].part = shoes as u8;
            let (frame, limbs) = parts::handy(&who);
            for foot in [0.0, 0.5, 1.0] {
                let stance = Stance { foot, ..Stance::PARKED };
                let places = bikes::rides(CarKind::Scooter, &frame, toes(&who), &stance).places(&frame);
                for joint in [Joint::FootL, Joint::FootR, Joint::ShinL, Joint::ShinR] {
                    let place = bikes::sits(CarKind::Scooter, &frame) * places[joint as usize];
                    let out = limbs[joint as usize].points().map(|p| bikes::past_the_shield(place.transform_point(*p))).fold(-1.0, f32::max);
                    if out > 0.0 {
                        bad.push(format!("{n} in {shoes}, {foot} {joint:?}: {out:.3} too far ahead"));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
    }

    /// Whoever drives straight ahead has wrists that look as if they didn't hurt.
    #[test]
    fn no_wrist_is_bent_too_far() {
        let mut bad = Vec::new();
        for kind in (0..20).map(CarKind::from_index) {
            for (n, who) in (0..cast::CAST.len()).map(cast::look).enumerate().filter(|(_, who)| parts::has_fingers(who)) {
                let frame = parts::frame(&who);
                let mut check = |what: &str, side: f32, forearm: Quat, hand: Quat, most: f32| {
                    let bent = (forearm * Vec3::NEG_Y).angle_between(hand * Vec3::NEG_Y).to_degrees();
                    if bent > most {
                        bad.push(format!("{kind:?} {n} {what} {side}: {bent:.0}"));
                    }
                };
                let seats = if kind.is_bike() { vec![("saddle", 45.0, saddle(kind, &who, Stance::PARKED))] } else {
                    // Seen from outside, everybody sits lower, and the arms go up to the wheel.
                    vec![("outside", 60.0, out_there(kind.into(), &who)), ("beside", 50.0, close(kind.into(), &who))]
                };
                for (what, most, seat) in seats {
                    let places = seat.pose.places(&frame);
                    for (_, forearm, hand, side) in ARMS {
                        check(what, side, places[forearm as usize].rotation, places[hand as usize].rotation, most);
                    }
                }
                if !kind.is_bike() {
                    let own = lap(kind.into(), &who).0;
                    for side in [-1.0, 1.0] {
                        let (wrist, way) = own.holds(side);
                        let [_, forearm, hand] = own.arm(side, wrist, way);
                        check("own", side, forearm.rotation, hand.rotation, 25.0);
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
    }

    /// Nobody twitches: from one moment to the next nothing of an arm gets far, however fast the wheel is turned.
    #[test]
    fn arms_never_jump() {
        let mut bad = Vec::new();
        for kind in [CarKind::Coupe, CarKind::Bus, CarKind::GolfCart, CarKind::Truck] {
            for (n, who) in (0..cast::CAST.len()).map(cast::look).enumerate() {
                let frame = parts::frame(&who);
                for (what, mut seat) in [("outside", out_there(kind.into(), &who)), ("beside", close(kind.into(), &who))] {
                    let mut before = None;
                    for i in 0..1200 {
                        seat.grip.step((i as f32 / 240.0 * std::f32::consts::TAU / 5.0).sin() * 450f32.to_radians(), [false; 2], 1.0 / 240.0);
                        seat.pose = seat.rest;
                        seat.hold(&frame);
                        let places = seat.pose.places(&frame);
                        let then = before.replace(places).unwrap_or(places);
                        for joint in [Joint::Head, Joint::ForearmL, Joint::ForearmR, Joint::HandL, Joint::HandR] {
                            let jump = places[joint as usize].translation.distance(then[joint as usize].translation);
                            if jump > 0.04 {
                                bad.push(format!("{kind:?} {n} {what} {:.2} {joint:?} {jump:.3}", seat.grip.turned));
                            }
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.iter().step_by((bad.len() / 60).max(1)).cloned().collect::<Vec<_>>().join("\n"));
    }

    /// Nothing of a seat goes through the legs of whoever sits in it, whatever they wear and wherever they are seen from.
    #[test]
    fn seats_give_way() {
        let mut bad = Vec::new();
        for kind in (0..20).map(CarKind::from_index).filter(|k| !k.is_bike()) {
            for n in 0..cast::CAST.len() {
                let who = cast::look(n);
                let (frame, limbs) = parts::handy(&who);
                let own = lap(kind.into(), &who).0;
                for (what, seat) in [("own", own.seat), ("within", close(kind.into(), &who)), ("outside", out_there(kind.into(), &who))] {
                    let weight = Weight::of(&seat, &frame);
                    let places = seat.pose.places(&frame);
                    // As high as the cushion ever is for them.
                    let sit = weight.low() + Weight::DEEP;
                    for joint in [Joint::ThighL, Joint::ThighR, Joint::Hips] {
                        let place = seat.place * places[joint as usize];
                        let deep = |p: &Vec3| weight.under(p.x, p.z, sit) - p.y;
                        let worst = limbs[joint as usize].points().map(|p| place.transform_point(*p)).max_by(|a, b| deep(a).total_cmp(&deep(b)));
                        let Some(p) = worst.filter(|p| deep(p) > 0.004) else { continue };
                        bad.push(format!("{kind:?} {n} {what} {joint:?} {:.3} at {:.2} from the hips", deep(&p), p - weight.hips()));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
    }

    /// Whatever anybody does with their hands in a car, seen from in there, they stay out of the dashboard, the roof, the
    /// doors and the windshield.
    #[test]
    fn no_hand_goes_through_the_car() {
        let acts = Gesture::ALL.map(|g| (Some(g), Act::Gesture(g))).into_iter().chain([(None, Act::Groove)]).collect::<Vec<_>>();
        let only = std::env::var("ONLY").unwrap_or_default();
        let cars = (0..20).map(CarKind::from_index).filter(|k| !k.is_bike() && (only.is_empty() || only.contains(&format!("{k:?}"))));
        // People and cars are made once: it takes much longer than looking at them.
        let people = each((0..cast::CAST.len()).map(cast::look), |who| (who, parts::handy(&who), parts::hands(&who, 1.0)));
        let cars = each(cars, |kind| {
            let eye = garage::fit(kind).eye;
            let paint = garage::paint(kind);
            let mut all = walls(&garage::cabin(kind, paint, &Weight::usual(kind)), eye);
            // From outside nobody sees the cabin, which is only there for those in it.
            let body = walls(&trim::loaded(kind, paint, Wear::default()), Vec3::ZERO);
            all.extend(&body);
            // No arm gets any further than this from where somebody sits.
            let far = |w: &Wall| (w.low - eye).cmplt(Vec3::new(2.0, 1.5, 2.2)).all() && (w.high - eye).cmpgt(Vec3::new(-2.0, -1.5, -1.6)).all();
            all.retain(far);
            (kind, eye, all, body.into_iter().filter(far).collect::<Vec<_>>())
        });
        let times = |act: Act| (0..24).map(move |i| i as f32 * if let Act::Gesture(g) = act { g.length() } else { 3.0 } / 24.0);
        let pairs = cars.iter().flat_map(|car| people.iter().enumerate().map(move |who| (car, who)));
        let bad = each(pairs, |((kind, eye, all, body), (look, (who, (frame, limbs), hands)))| {
            let (kind, eye) = (*kind, *eye);
            let mut bad = std::collections::BTreeMap::<String, String>::new();
            let s = room(kind).scale;
            let mine = lap(kind.into(), who).0;
            let sat = out_there(kind.into(), who);
            let beside = (kind.guests() > 0).then(|| close(kind.into(), who));
            let guests: Vec<_> = (0..kind.guests()).map(|n| perch(kind, who, n, false)).collect();
            for &(which, act) in &acts {
                for t in times(act) {
                    for side in [-1.0, 1.0] {
                        let Some((at, way)) = own(act, t, side, inner(kind), mine.holds(side).0 - eye, kind == CarKind::Bogetta) else { continue };
                        let Some(hands) = hands else { continue };
                        let hand = &hands[hand_of(act) as usize][usize::from(side > 0.0)];
                        if let Some(p) = hits(&edges(hand, Transform::from_translation(eye + at).with_rotation(way).with_scale(Vec3::splat(s))), all) {
                            bad.entry(format!("{kind:?} own {act:?}")).or_insert(format!("{look} {t:.2} {:.2}", p - eye));
                        }
                    }
                    let mut check = |what: &str, place: Transform, pose: Pose, seat: Option<&Seat>| {
                        let places = pose.places(frame);
                        for (arm, forearm, hand, side) in ARMS {
                            let at = place * places[hand as usize];
                            let on = |seat: &&Seat| if seat.misses(frame, &pose, side) < 0.03 { Shows::Shut } else { hand_of(act) };
                            let shown = hands.as_ref().zip(seat.as_ref()).map(|(all, seat)| &all[on(seat) as usize][usize::from(side > 0.0)]);
                            let palm = shown.unwrap_or(&limbs[hand as usize]);
                            let part = |joint: Joint| (&limbs[joint as usize], place * places[joint as usize]);
                            let upper = (side < 0.0 && what == "outside").then(|| part(arm));
                            let head = (side < 0.0 && what == "outside").then(|| part(Joint::Head));
                            for (limb, it) in [("arm", Some(part(forearm))), ("hand", Some((palm, at))), ("upper", upper), ("head", head)] {
                                let Some((shape, at)) = it else { continue };
                                // An arm may lie on something and lean on the seat, and it goes out over the door and back in quickly.
                                let settled = (0.24..1.7).contains(&t);
                                if limb != "hand" && what == "outside" && !settled { continue }
                                // Between the narrow sides of this one the arms always touch something.
                                if limb != "hand" && what == "outside" && kind == CarKind::Bogetta { continue }
                                let soft = if limb == "hand" { 0.0 } else { 0.04 };
                                let lines = edges(shape, Transform::from_translation(Vec3::Y * if limb == "head" { -soft } else { soft }) * at);
                                if let Some(p) = hits(&lines, if what == "outside" { body } else { all }).filter(|p| match limb { "head" => p.y > eye.y + 0.05, "hand" => true, _ => !(p.y < eye.y - 0.42 && p.z > eye.z - 0.1 || p.y < eye.y - 0.25 && p.z > eye.z + 0.9) }) {
                                    bad.entry(format!("{kind:?} {what} {act:?} {limb} {side} {}", if t == 0.0 { "rest" } else { "" })).or_insert(format!("{look} {t:.2} {:.2}", p - eye));
                                }
                            }
                        }
                    };
                    check("outside", sat.place, perform(&sat, frame, who, act, t, false), Some(&sat));
                    if let Some(seat) = &beside {
                        check("driver", seat.place, perform(seat, frame, who, act, t, true), Some(seat));
                    }
                    for (n, &there) in guests.iter().enumerate() {
                        if let Some(pose) = shows(kind, there, frame, n, which, t) {
                            check(&format!("guest {n}"), there.0, pose, None);
                        }
                    }
                }
            }
            bad
        });
        // One of each is enough to know.
        let bad: std::collections::BTreeMap<_, _> = bad.into_iter().rev().flatten().collect();
        let bad: Vec<_> = bad.into_iter().map(|(a, b)| format!("{a}: {b}")).collect();
        assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
    }

    /// By hand: what of a driver goes through the car or through themselves, whatever they wear. All of it takes long: `ONLY` is
    /// for the cars and `WHO` for the people, like `regular ponytail|gus`.
    #[test]
    #[ignore = "by hand, after changes to clothes, gestures or cars"]
    fn nobody_goes_through_a_roof() {
        use crate::people::Slot;
        let only = std::env::var("ONLY").unwrap_or_default();
        let cars = (0..20).map(CarKind::from_index).filter(|k| !k.is_bike() && (only.is_empty() || only.contains(&format!("{k:?}"))));
        let mut people = Vec::new();
        for body in 0..Slot::Body.parts().len() as u8 {
            for (slot, n) in [(Slot::Hat, Slot::Hat.parts().len()), (Slot::Hair, Slot::Hair.parts().len()), (Slot::Gloves, Slot::Gloves.parts().len())] {
                for part in 0..n as u8 {
                    let mut who = Character::from_text("");
                    who.wear_part(Slot::Body, body);
                    who.wear_part(slot, part);
                    people.push((format!("{} {}", Slot::Body.parts()[body as usize].key, slot.parts()[part as usize].key), who, slot));
                }
            }
        }
        for n in 0..cast::CAST.len() {
            people.push((cast::CAST[n].key.into(), cast::look(n), Slot::Body));
        }
        let some = std::env::var("WHO").unwrap_or_default();
        people.retain(|(name, ..)| some.split('|').any(|part| name.contains(part)));
        let people = each(people.into_iter(), |(name, who, slot)| (name, who, slot, (parts::frame(&who), rig::Order::Whole { near: true, indoors: Some(rig::Room::Under(f32::MAX)) }.make(&who)), parts::hands(&who, 1.0)));
        let cars = each(cars, |kind| {
            let paint = garage::paint(kind);
            let mut m = trim::loaded(kind, paint, Wear::default());
            m.add(&detailed(kind.into(), paint, Wear::default(), &out_there(kind.into(), &cast::look(0)), &Weight::usual(kind)), Transform::IDENTITY);
            let eye = garage::fit(kind).eye;
            let mut all = walls(&m, Vec3::ZERO);
            all.retain(|w| (w.low - eye).cmplt(Vec3::new(1.2, 1.2, 1.2)).all() && (w.high - eye).cmpgt(Vec3::new(-1.6, -0.6, -1.2)).all());
            (kind, all)
        });
        let mut acts: Vec<(String, Act, f32, Option<u8>)> = vec![("rest".into(), Act::Drive, 0.0, None), ("idle".into(), Act::Idle, 3.0, None), ("glanceL".into(), Act::Glance(-1.0), 0.6, None), ("glanceR".into(), Act::Glance(1.0), 0.6, None), ("wave".into(), Act::Wave, 2.7, None), ("groove".into(), Act::Groove, 3.0, None)];
        acts.extend(Gesture::ALL.map(|g| (format!("{g:?}"), Act::Gesture(g), g.length(), None)));
        acts.extend((0..Slot::Celebration.parts().len() as u8).map(|i| (format!("taunt {}", Slot::Celebration.parts()[i as usize].key), Act::Taunt, 2.6, Some(i))));
        let pairs = cars.iter().flat_map(|car| people.iter().map(move |who| (car, who)));
        let bad = each(pairs, |((kind, all), (name, who, slot, (frame, limbs), hands))| {
            let mut bad = std::collections::BTreeMap::<String, (usize, String)>::new();
            let mut heads = limbs[Joint::Head as usize].clone();
            // Only what is a little below it: a hat may touch the roof.
            heads = heads.cut_off(headroom(*kind, frame) - 0.05);
            for (what, act, long, taunt) in &acts {
                let mut who = *who;
                if let Some(i) = taunt { who.wear_part(Slot::Celebration, *i); }
                let sat = out_there((*kind).into(), &who);
                let steps = if *long == 0.0 { 1 } else { 10 };
                for i in 0..steps {
                    let t = *long * (i as f32 + 0.5) / steps as f32;
                    let pose = perform(&sat, frame, &who, *act, t, false);
                    let places = pose.places(frame);
                    let at = |j: Joint| sat.place * places[j as usize];
                    let mut tell = |a: &str, b: &str, p: Vec3| {
                        let it = bad.entry(format!("{kind:?} | {name} | {what} | {a} in {b}")).or_insert((0, format!("t {t:.2} at {p:.2}")));
                        it.0 += 1;
                    };
                    let head = &heads;
                    if *slot != Slot::Gloves && let Some(p) = hits(&edges(head, at(Joint::Head) * less(head, 0.012)), all) { tell("head", "car", p); }
                    if *slot == Slot::Hair { continue }
                    let skull: Vec<Wall> = walls_at(head, at(Joint::Head));
                    for (_, forearm, hand, side) in ARMS {
                        let holds = sat.misses(frame, &pose, side) < 0.03;
                        let on = if holds { Shows::Shut } else { hand_of(*act) };
                        let palm = hands.as_ref().map_or(&limbs[hand as usize], |all| &all[on as usize][usize::from(side > 0.0)]);
                        for (limb, shape, joint) in [("hand", palm, hand), ("forearm", &limbs[forearm as usize], forearm)] {
                            let lines = edges(shape, at(joint) * less(shape, 0.012));
                            if let Some(p) = hits(&lines, &skull) { tell(&format!("{limb} {side}"), "head", p); }
                            if !holds && limb == "hand" && let Some(p) = hits(&lines, all) { tell(&format!("{limb} {side}"), "car", p); }
                        }
                    }
                }
            }
            bad
        });
        for (k, (n, v)) in bad.into_iter().flatten() {
            println!("HIT {k} | {n} | {v}");
        }
    }

    /// Makes a limb thinner by this much on every side, as whoever touches something isn't in it yet.
    fn less(m: &Shape, by: f32) -> Transform {
        let (low, high) = m.bounds();
        let (middle, size) = ((low + high) / 2.0, (high - low).max(Vec3::splat(0.001)));
        let scale = ((size - by * 2.0) / size).max(Vec3::splat(0.1));
        Transform::from_translation(middle * (Vec3::ONE - scale)).with_scale(scale)
    }

    fn walls_at(m: &Shape, at: Transform) -> Vec<Wall> {
        m.faces().map(|f| f.at.map(|p| at.transform_point(p))).map(|at| Wall { low: at[0].min(at[1]).min(at[2]), high: at[0].max(at[1]).max(at[2]), at }).collect()
    }
}
