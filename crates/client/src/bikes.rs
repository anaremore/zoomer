//! Bikes: their shapes, how they lean, and how somebody rides them. Forward is -z and the
//! ground is y = 0, as for the cars in `garage.rs`. How they handle is in `sim::bike`.

mod cruiser;
mod dirt;
pub mod mirrors;
mod rocket;
mod saddle;

use bevy::prelude::*;
use sim::{Car, CarKind};
use std::f32::consts::PI;

use crate::{
    art::{Rgb, Shape, Surface},
    bodywork::{RUBBER, SEAL, curve, grounded, lamp, v},
    fleet::soft,
    garage::{Fit, TAN, gauge_angle},
    legends::Tube,
    people::rig::{ANKLE, Frame, Joint, Pose},
    scene::{ACCENT, CHROME, DARK, LAMP, PAINT, TAIL},
};

/// Where hands go when something on it is broken: on the right side, or in the middle.
#[derive(Clone, Copy, Debug)]
pub struct Bench {
    pub engine: Vec3,
    pub chain: Vec3,
    pub side: Vec3,
    pub nose: Vec3,
    pub tail: Vec3,
    /// How far ahead somebody stands who takes the handlebars with both hands.
    pub ahead: f32,
}

/// Everything there is to know about one of them besides its shape.
pub struct Make {
    pub paint: Rgb,
    pub fit: Fit,
    /// The z, radius and width of the back wheel. The front one is in `fit`.
    pub rear: (f32, f32, f32),
    /// The width of that one.
    pub slim: f32,
    /// Either of them around its own middle, from its radius and width.
    pub wheel: fn(f32, f32) -> Shape,
    /// Where the steering turns: a point on that line, and how far back it leans.
    head: (Vec3, f32),
    /// The right grip, on handlebars that point straight ahead.
    pub grip: Vec3,
    /// The dial, and how far it faces up.
    dial: (Vec3, f32),
    /// Its nose is a part of the body, and so are the dial and the passenger on that. On the others, both turn with
    /// the handlebars.
    nose: bool,
    /// Where the rider sits, and where the right foot goes.
    pub seat: Vec3,
    peg: Vec3,
    /// Where a buddy stands behind the rider. A smaller one stands on the dial, see `shelf`.
    pub pillion: Vec3,
    /// How far forward the rider always leans, and how much of the way down onto the tank they go
    /// at speed.
    leans: f32,
    tucks: f32,
    /// The size of people on it.
    pub scale: f32,
    /// What it lies on when it lies on its side: how far out and how high up those are.
    rests: [(f32, f32); 2],
    /// How high and how far back the end of a long tail is, that touches the road before the bike goes over.
    drags: Option<(f32, f32)>,
    pub bench: Bench,
    pub plate: Vec3,
    /// The right mirror. Its shape is in `mirrors.rs`.
    pub mirror: Vec3,
    pub body: fn(Rgb) -> Shape,
    /// Everything that turns with the front wheel but doesn't roll.
    bars: fn(Rgb) -> Shape,
    /// The lower half of the fork, which slides up and down on the upper one and turns with the handlebars too.
    legs: fn() -> Shape,
    /// What holds the back wheel, and where that turns: how high and how far back.
    arm: fn() -> Shape,
    hinge: (f32, f32),
}

pub fn make(kind: CarKind) -> Option<Make> {
    match kind {
        CarKind::Scooter => Some(scooter()),
        CarKind::Cruiser => Some(cruiser::make()),
        CarKind::Rocket => Some(rocket::make()),
        CarKind::DirtBike => Some(dirt::make()),
        _ => None,
    }
}

/// How a bike stands at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stance {
    /// To the right, in radians.
    pub lean: f32,
    /// The front wheel in the air, or the back one below zero.
    pub pitch: f32,
    /// How far the left foot is on the ground, 0..1.
    pub foot: f32,
    /// How far the rider is down behind the handlebars, 0..1.
    pub tuck: f32,
    /// Where the front wheel points, to the right.
    pub steered: f32,
    /// Both wheels are in the air.
    pub flying: bool,
    /// Where the rider has their weight, to the right and ahead, -1..1.
    pub weight: (f32, f32),
    /// How far the rider is up from the seat, in meters.
    pub rises: f32,
}

impl Stance {
    /// Waiting, with a foot on the ground.
    pub const PARKED: Self = Self { lean: 0.0, pitch: 0.0, foot: 1.0, tuck: 0.0, steered: 0.0, flying: false, weight: (0.0, 0.0), rises: 0.0 };

    pub fn of(car: &Car) -> Self {
        let b = car.balance();
        let speed = car.speed.abs();
        let ease = |from: f32, to: f32| ((speed - from) / (to - from)).clamp(0.0, 1.0);
        let foot = 1.0 - ease(0.8, 2.6);
        // Sits up into the wind to brake.
        let tuck = ease(18.0, 45.0) * (1.0 + car.pull.0 / 8.0).clamp(0.0, 1.0);
        Self { lean: b.lean - 0.11 * foot, pitch: b.pitch, foot, tuck, steered: car.steered, flying: b.flying, weight: b.weight, rises: 0.0 }
    }

    /// Leans it over the line between its tires, and tips it around the axle of one of them, as the tire is round and
    /// stays on the road, or in the air around its own middle.
    pub fn place(&self, kind: CarKind) -> Transform {
        let Some(make) = make(kind) else { return Transform::IDENTITY };
        let (z, radius) = if self.pitch > 0.0 { (make.rear.0, make.rear.1) } else { (make.fit.front.1, make.fit.front.2) };
        let over = if self.flying { Vec3::Y * sim::turns_around(kind) } else { v(0.0, radius, z) };
        // The rules count from where the tire touches the road. This is what a round one adds as it leaves and lands.
        let round = if self.flying { radius * (1.0 - self.pitch.cos()) } else { 0.0 };
        // On its tail the wheel comes off the road a little.
        let tail = make.drags.map_or(0.0, |(y, z)| (y - make.rear.1) * self.pitch.cos() - (z - make.rear.0) * self.pitch.sin() + make.rear.1);
        Transform::from_rotation(Quat::from_rotation_z(-self.lean))
            * Transform::from_translation(over + Vec3::Y * (round - tail.min(0.0)))
            * Transform::from_rotation(Quat::from_rotation_x(self.pitch))
            * Transform::from_translation(-over)
    }
}

/// Where a bike in the air is. How it is tilted has nothing to do with the ground any more.
pub fn flying(road: sim::Road, car: &Car) -> Transform {
    Transform::from_translation(crate::track::at(road, car.x, car.fall.y, car.s)).with_rotation(crate::track::lying(road, car.s, car.heading()))
        * Stance::of(car).place(car.kind)
}

/// How far a bike that lies on its side has to come up to lie on the road and not in it.
pub fn lifted(kind: CarKind, roll: f32) -> f32 {
    let (sin, cos) = (roll.sin().abs(), roll.cos());
    make(kind).map_or([(0.0, 0.0); 2], |m| m.rests).iter().fold(0.0, |most: f32, (x, y)| most.max(x * sin - y * cos))
}

/// Where the lower half of the fork and the arm of the back wheel are when both ends have given that far.
pub fn slides(kind: CarKind, [front, back]: [f32; 2]) -> [Transform; 2] {
    let Some(make) = make(kind) else { return default() };
    let (up, out) = (make.hinge.0, make.rear.0 - make.hinge.1);
    let (long, down) = (out.hypot(make.rear.1 - up), make.rear.1 - up);
    let turned = ((down + back) / long).clamp(-1.0, 1.0).asin() - (down / long).asin();
    let at = v(0.0, up, make.hinge.1);
    [
        Transform::from_translation(Quat::from_rotation_x(make.head.1) * Vec3::Y * front / make.head.1.cos()),
        Transform::from_translation(at) * Transform::from_rotation(Quat::from_rotation_x(-turned)) * Transform::from_translation(-at),
    ]
}

/// Where the middles of both wheels are then, in the bike's own space.
pub fn hubs(kind: CarKind, gives: [f32; 2]) -> [Vec3; 2] {
    let Some(make) = make(kind) else { return default() };
    let homes = [v(0.0, make.fit.front.2, make.fit.front.1), v(0.0, make.rear.1, make.rear.0)];
    std::array::from_fn(|i| slides(kind, gives)[i].transform_point(homes[i]))
}

/// Puts the bike down by that much at both ends, so that its wheels are on the road again.
pub fn sinks(kind: CarKind, gives: [f32; 2]) -> Transform {
    if make(kind).is_none() {
        return Transform::IDENTITY;
    }
    let ([front, back], home) = (hubs(kind, gives), hubs(kind, [0.0; 2]));
    let (apart, higher) = (front - back, home[0].y - home[1].y);
    // Turned until one is as much higher than the other as it should be.
    let turn = Quat::from_rotation_x((higher / apart.y.hypot(apart.z)).asin() - apart.y.atan2(-apart.z));
    Transform::from_translation(home[1] - turn * back).with_rotation(turn)
}

/// The lower half of the fork, and the arm of the back wheel.
pub fn unsprung(kind: CarKind) -> Option<[Shape; 2]> {
    make(kind).map(|m| [(m.legs)(), (m.arm)()])
}

/// Turns whatever is on the handlebars, in the bike's own space.
pub fn steer(kind: CarKind, steered: f32) -> Transform {
    let Some(make) = make(kind) else { return Transform::IDENTITY };
    let (at, rake) = make.head;
    let axis = Quat::from_rotation_x(rake) * Vec3::Y;
    // Low ones stop before a hand is between them and the tank, and long ones while both hands still get there.
    let most = if make.nose { 0.5 } else if kind == CarKind::Cruiser { 0.36 } else { f32::INFINITY };
    let steered = if most.is_finite() { most * (steered / most).tanh() } else { steered };
    Transform::from_translation(at)
        * Transform::from_rotation(Quat::from_axis_angle(axis, -steered))
        * Transform::from_translation(-at)
}

/// Moves the dial, and who is in front of it: with the handlebars, or not at all.
pub fn ahead(kind: CarKind, steered: f32) -> Transform {
    if make(kind).is_some_and(|m| m.nose) { Transform::IDENTITY } else { steer(kind, steered) }
}

/// The needle of the only dial, for something that turns with the handlebars.
pub fn needle(kind: CarKind, steered: f32, share: f32) -> Transform {
    let (at, up) = make(kind).map_or((Vec3::ZERO, 0.0), |m| m.dial);
    let on = Transform::from_isometry(steer(kind, steered).to_isometry().inverse()) * ahead(kind, steered);
    on * Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-up) * Quat::from_rotation_z(gauge_angle(share)))
        * Transform::from_xyz(0.0, 0.0, 0.009)
}

pub fn grip(kind: CarKind, side: f32) -> Vec3 {
    make(kind).map_or(Vec3::ZERO, |m| m.grip * v(side, 1.0, 1.0))
}

/// Which way a grip runs, from the outer end to the inner one.
pub fn along(kind: CarKind, side: f32) -> Vec3 {
    // Those of the cruiser point back and out: straight back at the rider would break their wrists.
    if kind == CarKind::Cruiser { v(-side * 0.80, 0.06, -0.597) } else { v(-side * 0.99, 0.0, -0.14) }
}

pub fn bars(kind: CarKind, paint: Rgb) -> Option<Shape> {
    make(kind).map(|m| (m.bars)(paint))
}

/// Dark spots where its tires meet the road, which stay there when it leans. Nothing hides a longer one,
/// and the sun throws the shadow of the rest. `up` is the tire that is in the air, if one is: -1 the front one, 1 the other.
pub fn shade(kind: CarKind, up: i8) -> Shape {
    let mut m = Shape::new();
    let Some(make) = make(kind) else { return m };
    for z in [make.fit.front.1, make.rear.0].into_iter().filter(|z| z * f32::from(up) <= 0.0) {
        let mut spot = Shape::new();
        grounded(&mut spot, 0.05, 0.11);
        m.add(&spot, Transform::from_xyz(0.0, 0.0, z));
    }
    m
}

/// What is between the driver's own hands, for the view from the saddle. In the bike's space.
pub fn switches(kind: CarKind) -> Shape {
    make(kind).map_or_else(Shape::new, |_| saddle::switches(kind))
}

/// The dial as somebody sees it who sits right behind it.
pub fn clock(kind: CarKind) -> Shape {
    make(kind).map_or_else(Shape::new, |m| saddle::clock(kind, m.dial))
}

// ----------------------------------------------------------------- The rider

/// From the rider's own space, feet at the origin, to the bike's.
pub fn sits(kind: CarKind, frame: &Frame) -> Transform {
    let Some(make) = make(kind) else { return Transform::IDENTITY };
    let s = make.scale;
    let hips = make.seat + Vec3::Y * frame.waist.1.min(0.16) * 0.75 * s;
    let standing = frame.thigh + frame.shin + ANKLE;
    Transform::from_translation(hips - Vec3::Y * standing * s).with_scale(Vec3::splat(s))
}

/// Hands on the grips, feet up or one of them down, and into the turn with the shoulders.
pub fn rides(kind: CarKind, frame: &Frame, toes: f32, stance: &Stance) -> Pose {
    let mut pose = Pose::default();
    let Some(make) = make(kind) else { return pose };
    let place = sits(kind, frame);
    let from_bike = place.compute_affine().inverse();
    let tuck = stance.tuck * make.tucks;
    // Slides to the inside, and back to make room.
    let ease = |t: f32| t.clamp(0.0, 1.0) * t.clamp(0.0, 1.0) * (3.0 - 2.0 * t.clamp(0.0, 1.0));
    // Low over the tank to turn over in the air.
    let curled = if stance.flying { ease((stance.pitch.abs() - 0.35) / 0.8) } else { 0.0 };
    // And over the back wheel to hold it down there.
    let behind = ease(-stance.pitch / 0.5) * (1.0 - curled);
    // Their own weight is how far they hang off one side, and how far ahead they sit.
    let free = (1.0 - behind.max(curled)) * (1.0 - stance.foot);
    let (aside, ahead) = (stance.weight.0 * free, stance.weight.1 * free);
    pose.hips = Vec3::new(stance.lean * 0.05 + aside * 0.11, 0.05 * behind + 0.02 * aside.abs() + stance.rises, tuck * 0.07 + 0.16 * behind - ahead * 0.09);
    // Hangs in a little further than the bike does, but looks at the road with level eyes.
    let grips = [-1.0, 1.0].map(|side| {
        from_bike.transform_point3(steer(kind, stance.steered).transform_point(grip(kind, side)))
    });
    let mut forward = 0.10 + make.leans + tuck * (0.62 - make.leans * 0.4) + stance.pitch.clamp(0.0, 0.9) * 0.6 * (1.0 - curled) + 0.45 * curled + ahead * 0.16 + stance.rises * 1.6;
    // And as far forward as it takes to get hold of both ends of the handlebars.
    let arms = (frame.arm + frame.forearm + 0.05) * 0.97;
    for _ in 0..16 {
        pose.turn(Joint::Torso, Quat::from_rotation_z(-stance.lean * 0.14 - aside * 0.20) * Quat::from_rotation_x(-forward));
        let places = pose.places(frame);
        let far = |joint: Joint, to: Vec3| places[joint as usize].translation.distance(to);
        if far(Joint::ArmL, grips[0]).max(far(Joint::ArmR, grips[1])) < arms {
            break;
        }
        forward += 0.05;
    }
    let turn = (stance.lean * 0.35 + stance.steered * 0.4).clamp(-0.5, 0.5);
    pose.turn(
        Joint::Head,
        Quat::from_rotation_x(forward * 0.85) * Quat::from_rotation_y(-turn) * Quat::from_rotation_z(stance.lean * 0.55 + aside * 0.16),
    );
    // Who comes in flippers has to turn them out, past the shield of the scooter.
    let out = 0.12 + if kind == CarKind::Scooter { (toes - 0.23).max(0.0) * 3.4 } else { 0.0 };
    for side in [-1.0, 1.0] {
        let mut to = make.peg * v(side, 1.0, 1.0);
        let mut toes = Quat::from_rotation_y(-side * out);
        if side < 0.0 && stance.foot > 0.0 {
            // On the road next to it, wherever the bike leans.
            let upright = Quat::from_rotation_z(stance.lean);
            to = to.lerp(upright * v(-0.36, ANKLE * make.scale, make.peg.z + 0.10), stance.foot);
            to.y += (stance.foot * PI).sin() * 0.05;
            toes = upright * Quat::from_rotation_y(out + stance.foot * 0.3);
        }
        pose.step(frame, side, from_bike.transform_point3(to), toes);
    }
    for (side, at) in [-1.0, 1.0].into_iter().zip(grips) {
        pose.reach(frame, side, at);
    }
    pose
}

// -------------------------------------------------------------------- Parts

/// One wheel around its own middle, the same from both sides. The axle runs along x.
fn wheel(radius: f32, width: f32, [rim, wall, dish]: [Rgb; 3]) -> Shape {
    let (r, w) = (radius, width / 2.0);
    let mut it = Shape::new();
    it.lathe(
        Vec3::ZERO,
        &[(r * 0.66, -w * 0.8), (r * 0.80, -w), (r * 0.93, -w * 0.82), (r, -w * 0.3), (r, w * 0.3), (r * 0.93, w * 0.82), (r * 0.80, w), (r * 0.66, w * 0.8)],
        28,
        |i| if i == 0 || i == 6 { wall } else { RUBBER },
    );
    let mut face = Shape::new();
    face.lathe(
        Vec3::ZERO,
        &[(r * 0.67, w * 0.72), (r * 0.64, w * 0.92), (r * 0.58, w * 0.86), (r * 0.50, w * 0.55), (r * 0.26, w * 0.80)],
        24,
        |i| if i < 2 { rim } else { dish },
    );
    face.lathe(Vec3::ZERO, &[(r * 0.27, w * 0.74), (r * 0.25, w * 1.0), (r * 0.10, w * 1.14), (0.0, w * 1.16)], 14, |_| CHROME);
    for i in 0..5 {
        let a = i as f32 / 5.0 * PI * 2.0;
        face.cube(v(a.sin() * r * 0.42, w * 0.68, a.cos() * r * 0.42), v(r * 0.13, w * 0.16, r * 0.13), DARK);
    }
    it.add(&face, Transform::IDENTITY);
    it.add(&face, Transform::from_rotation(Quat::from_rotation_x(PI)));
    let mut m = Shape::new();
    m.add(&it, Transform::from_rotation(Quat::from_rotation_z(-PI / 2.0)));
    m
}

/// A speedometer in a cup, facing back and up.
fn dial(m: &mut Shape, (at, up): (Vec3, f32), radius: f32) {
    let mut it = Shape::new();
    let mut cup = Shape::new();
    cup.lathe(Vec3::ZERO, &[(0.0, -0.05), (radius * 0.9, -0.045), (radius * 1.14, 0.0), (radius * 1.10, 0.008), (radius, 0.002)], 20, |_| CHROME);
    it.add(&cup, Transform::from_rotation(Quat::from_rotation_x(PI / 2.0)));
    it.glowing().disc(Vec3::Z * 0.003, radius * 1.01, 0x1B1530);
    for i in 0..9 {
        let a = gauge_angle(i as f32 / 8.0);
        let mut mark = Shape::new();
        mark.glowing().cube(v(0.0, radius * 0.84, 0.005), v(0.006, radius * if i % 2 == 0 { 0.22 } else { 0.12 }, 0.002), if i >= 7 { TAIL } else { PAINT });
        it.add(&mark, Transform::from_rotation(Quat::from_rotation_z(a)));
    }
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-up)));
}

pub fn dial_at(kind: CarKind) -> Option<Vec3> {
    make(kind).map(|m| m.dial.0)
}

/// A place for something that nods: level, on the back of the cup that holds the dial.
fn shelf(kind: CarKind, (at, up): (Vec3, f32)) -> Vec3 {
    // Far enough behind the glass for paws and clubs.
    at + Quat::from_rotation_x(-up) * v(0.0, saddle::reach(kind), -0.034) + Vec3::Y * 0.006
}

pub fn perch(kind: CarKind) -> Option<Vec3> {
    make(kind).map(|m| shelf(kind, m.dial))
}

/// The foot that it stands on there, seen from that place: down into the cup.
pub fn stand(kind: CarKind) -> Option<Shape> {
    let (at, up) = make(kind)?.dial;
    let down = at + Quat::from_rotation_x(-up) * v(0.0, 0.0, -0.026) - shelf(kind, (at, up));
    let ring = |share: f32, r: f32| -> Vec<Vec3> {
        let mut all: Vec<Vec3> = (0..16).map(|i| i as f32 / 16.0 * PI * 2.0).map(|a| down * share + v(a.sin() * r, 0.0, a.cos() * r)).collect();
        all.push(all[0]);
        all
    };
    let mut m = Shape::new();
    m.skin(&[ring(0.9, 0.024), ring(0.12, 0.027), ring(0.04, 0.029), ring(0.0, 0.029)], |_, _| Some(DARK));
    Some(m)
}

/// A tube through several points.
fn pipe(m: &mut Shape, points: &[Vec3], radius: f32, color: Rgb) {
    for pair in points.windows(2) {
        m.bar(pair[0], pair[1], radius, 8, color);
    }
    for at in &points[1..points.len() - 1] {
        m.sphere(*at, Vec3::splat(radius * 1.01), (5, 8), |_, _| color);
    }
}

// ------------------------------------------------------------- The scooter

const FRONT: (f32, f32) = (-0.66, 0.23);
const REAR: (f32, f32) = (0.64, 0.23);
/// The line it steers about goes through the axle and the handlebars.
const HEAD: (Vec3, f32) = (Vec3::new(0.0, 0.23, -0.66), 0.31);
const GRIP: Vec3 = Vec3::new(0.285, 1.045, -0.315);
const DIAL: (Vec3, f32) = (Vec3::new(0.0, 1.105, -0.385), 0.75);
const MIRROR: Vec3 = Vec3::new(0.275, 1.245, -0.365);
const PLATE: Vec3 = Vec3::new(0.0, 0.455, 0.93);

fn scooter() -> Make {
    Make {
        paint: 0xE4553B,
        fit: Fit {
            front: (0.0, FRONT.0, FRONT.1),
            exhaust: v(0.17, 0.27, 0.90),
            camera: (1.95, 3.9),
            eye: v(0.0, 1.40, 0.24),
            hood: v(0.0, 1.16, -0.62),
        },
        rear: (REAR.0, REAR.1, 0.12),
        slim: 0.12,
        wheel: |radius, width| wheel(radius, width, [CHROME, PAINT, PAINT]),
        head: HEAD,
        grip: GRIP,
        dial: DIAL,
        nose: false,
        seat: v(0.0, 0.80, 0.23),
        peg: v(0.135, 0.325 + ANKLE * 0.86, -0.10),
        pillion: v(0.0, 0.825, 0.66),
        leans: 0.0,
        tucks: 0.75,
        scale: 0.86,
        // The end of the handlebars, and the edge of the floor.
        rests: [(0.36, 1.03), (0.21, 0.28)],
        drags: None,
        bench: Bench {
            engine: v(0.15, 0.32, 0.30),
            chain: v(0.13, 0.27, 0.50),
            side: v(0.19, 0.52, 0.40),
            nose: v(0.0, 0.50, -0.80),
            tail: v(0.0, 0.64, 0.88),
            ahead: -1.02,
        },
        plate: PLATE,
        mirror: MIRROR,
        body: scooter_body,
        bars: scooter_bars,
        legs: scooter_legs,
        arm: scooter_arm,
        hinge: (0.30, 0.24),
    }
}

/// Rounded at the back, with room for a fuel can and a sandwich.
const HIPS: Tube = Tube {
    wide: &[(0.03, 0.06), (0.10, 0.135), (0.32, 0.195), (0.60, 0.19), (0.80, 0.125), (0.89, 0.03)],
    low: &[(0.03, 0.30), (0.20, 0.265), (0.45, 0.34), (0.70, 0.415), (0.89, 0.55)],
    high: &[(0.03, 0.56), (0.14, 0.69), (0.60, 0.715), (0.80, 0.68), (0.89, 0.60)],
};
const FENDER: Tube = Tube {
    wide: &[(-0.93, 0.015), (-0.86, 0.07), (-0.66, 0.095), (-0.50, 0.085), (-0.42, 0.02)],
    low: &[(-0.93, 0.30), (-0.80, 0.345), (-0.66, 0.36), (-0.52, 0.345), (-0.42, 0.29)],
    high: &[(-0.93, 0.33), (-0.80, 0.47), (-0.66, 0.525), (-0.52, 0.49), (-0.42, 0.34)],
};

/// The shield in front of the legs: a point on it by height, and across from -1 to 1.
fn shield(y: f32, across: f32) -> Vec3 {
    let wide = curve(&[(0.30, 0.20), (0.42, 0.255), (0.66, 0.245), (0.84, 0.19), (0.93, 0.09)], y);
    let z = curve(&[(0.30, -0.36), (0.45, -0.385), (0.93, -0.44)], y);
    v(across * wide, y, z + across * across * 0.085)
}

/// How far ahead of the back of the shield something is, if that is in the way at all.
#[cfg(test)]
pub fn past_the_shield(at: Vec3) -> f32 {
    let edge = shield(at.y, 1.0).x;
    if !(0.30..0.93).contains(&at.y) || at.x.abs() > edge + 0.013 {
        return -1.0;
    }
    shield(at.y, (at.x / edge).clamp(-1.0, 1.0)).z + 0.016 - at.z
}

fn scooter_body(paint: Rgb) -> Shape {
    let mut m = Shape::new();
    // The back, with a cream flash along each side.
    m.surface(Surface::Paint);
    HIPS.skin(&mut m, |at, up| Some(if (0.30..0.42).contains(&up) && (0.16..0.78).contains(&at.z) { PAINT } else { paint }));
    HIPS.close(&mut m, paint);
    m.mirrored();
    // The shield, painted in front and cream behind.
    const ROWS: usize = 12;
    const ACROSS: usize = 12;
    let sheet = |way: f32, back: f32| -> Vec<Vec<Vec3>> {
        let row = |i: usize| 0.30 + 0.63 * i as f32 / ROWS as f32;
        let across = |j: usize| way * (j as f32 / ACROSS as f32 * 2.0 - 1.0);
        (0..=ROWS).map(|i| (0..=ACROSS).map(|j| shield(row(i), across(j)) + Vec3::Z * back).collect()).collect()
    };
    m.skin(&sheet(-1.0, 0.0), |_, _| Some(paint));
    m.surface(Surface::Lit).skin(&sheet(1.0, 0.016), |_, _| Some(PAINT));
    let edge: Vec<Vec3> = (0..=ROWS).map(|i| shield(0.30 + 0.63 * i as f32 / ROWS as f32, 1.0) + Vec3::Z * 0.008).collect();
    let mut trim = Shape::new();
    pipe(&mut trim, &edge, 0.013, CHROME);
    trim.bar(edge[ROWS], edge[ROWS] * v(0.0, 1.0, 1.0) - Vec3::Z * 0.06, 0.013, 8, CHROME);
    trim.mirrored();
    m.add(&trim, Transform::IDENTITY);
    // The tube that the handlebars turn in.
    let along = Quat::from_rotation_x(HEAD.1) * Vec3::Y;
    let tube = |y: f32| HEAD.0 + along * ((y - HEAD.0.y) / along.y);
    m.surface(Surface::Paint).bar(tube(0.56), tube(0.95), 0.052, 12, paint);
    m.surface(Surface::Lit).bar(tube(0.53), tube(0.575), 0.057, 12, CHROME);
    // The horn behind its grille.
    let badge = v(0.0, 0.47, -0.405);
    let mut horn = Shape::new();
    horn.lathe(Vec3::ZERO, &[(0.052, -0.02), (0.05, 0.02), (0.038, 0.026)], 16, |_| CHROME);
    horn.lathe(Vec3::Y * 0.02, &[(0.039, 0.0), (0.0, 0.004)], 16, |_| DARK);
    m.add(&horn, Transform::from_translation(badge).with_rotation(Quat::from_rotation_x(-PI / 2.0)));
    // A glove box, just big enough for gloves. The shield curves back beside it, so it ends where that is at its
    // sides, and has no front that a dent would push through.
    let mut gloves = Shape::new();
    gloves.block((0.56, 0.76), (0.135, -0.36, -0.30), (0.125, -0.378, -0.31), paint);
    gloves.take(|f| f.way().z < -0.9);
    m.add(&gloves, Transform::IDENTITY);
    m.cube(v(0.0, 0.735, -0.3065), v(0.05, 0.018, 0.012), CHROME);
    // The floor, with ribs so that feet stay on it.
    m.block((0.265, 0.305), (0.19, -0.375, 0.12), (0.205, -0.385, 0.12), paint);
    // They end behind the shield, which curves back at its sides.
    for (x, half, front) in [(0.0, 0.10, -0.32), (-0.14, 0.04, -0.265), (0.14, 0.04, -0.265)] {
        m.block_at(x, (0.305, 0.312), (half, front, 0.06), (half, front, 0.06), SEAL);
    }
    for (x, front) in [(-0.14, -0.27), (-0.07, -0.32), (0.0, -0.33), (0.07, -0.32), (0.14, -0.27)] {
        m.cube(v(x, 0.316, (front + 0.05) / 2.0), v(0.018, 0.012, 0.05 - front), CHROME);
    }
    pipe(&mut m, &[v(0.08, 0.35, 0.15), v(0.10, 0.25, 0.20), v(0.155, 0.225, 0.36), v(0.16, 0.235, 0.50)], 0.018, CHROME);
    m.bar(v(0.16, 0.235, 0.48), v(0.17, 0.265, 0.86), 0.045, 12, CHROME);
    m.bar(v(0.17, 0.264, 0.852), v(0.1705, 0.267, 0.885), 0.026, 10, DARK);
    // The stand, folded away.
    m.rod(v(-0.10, 0.225, 0.10), v(-0.17, 0.205, 0.32), 0.011, 6, SEAL);
    // Room for one, and for somebody small.
    soft(&mut m, v(0.0, 0.745, 0.29), v(0.145, 0.055, 0.20), 0.10, TAN);
    soft(&mut m, v(0.0, 0.765, 0.63), v(0.135, 0.06, 0.155), 0.09, TAN);
    for side in [-1.0, 1.0] {
        pipe(&mut m, &[v(side * 0.15, 0.66, 0.62), v(side * 0.155, 0.77, 0.76), v(side * 0.09, 0.79, 0.86), v(0.0, 0.79, 0.88)], 0.012, CHROME);
    }
    // Lamp and plate.
    lamp(&mut m, v(0.0, 0.615, 0.885), 0.048, false, TAIL);
    m.surface(Surface::Lit);
    crate::plate::holder(&mut m, v(0.0, 0.545, 0.86), PLATE, 0.52);
    // The putter it is named after, in a holster.
    let (hand, head) = (v(0.232, 0.40, -0.04), v(0.232, 0.62, 0.86));
    m.rod(hand, head, 0.009, 6, CHROME);
    m.bar(hand, hand.lerp(head, 0.24), 0.0145, 8, DARK);
    m.cube(head + v(0.0, 0.035, 0.0), v(0.026, 0.115, 0.045), CHROME);
    for t in [0.36, 0.72] {
        m.cube(hand.lerp(head, t) - Vec3::X * 0.018, v(0.062, 0.05, 0.035), DARK);
    }
    m
}

fn scooter_legs() -> Shape {
    let mut m = Shape::new();
    m.bar(v(0.082, 0.23, -0.655), v(0.062, 0.62, -0.548), 0.021, 8, CHROME);
    m.sphere(v(0.083, 0.23, -0.655), Vec3::splat(0.032), (6, 8), |_, _| CHROME);
    m.mirrored();
    m
}

fn scooter_arm() -> Shape {
    let mut m = Shape::new();
    // What drives it, which is not much.
    m.bar(v(-0.115, 0.235, 0.66), v(-0.115, 0.30, 0.24), 0.05, 10, 0x8E879C);
    m.sphere(v(-0.115, 0.235, 0.66), v(0.045, 0.07, 0.07), (7, 10), |_, _| 0x8E879C);
    m.bar(v(-0.15, 0.30, 0.25), v(-0.10, 0.30, 0.25), 0.065, 12, DARK);
    // The spring.
    m.bar(v(0.075, 0.26, 0.62), v(0.075, 0.48, 0.56), 0.024, 8, ACCENT);
    m
}

fn scooter_bars(paint: Rgb) -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Paint);
    FENDER.skin(&mut m, |_, up| Some(if up > 0.93 { PAINT } else { paint }));
    FENDER.close(&mut m, paint);
    m.mirrored();
    m.surface(Surface::Lit);
    let mut half = Shape::new();
    // Handlebars, swept back a little.
    let (root, bend) = (v(0.05, 1.03, -0.42), v(0.17, 1.05, -0.375));
    pipe(&mut half, &[root, bend, GRIP + v(0.068, 0.0, 0.006)], 0.0145, CHROME);
    half.bar(GRIP - v(0.062, 0.0, 0.004), GRIP + v(0.058, 0.0, 0.004), 0.0215, 10, SEAL);
    half.bar(GRIP + v(0.056, 0.0, 0.004), GRIP + v(0.074, 0.0, 0.0045), 0.0245, 10, ACCENT);
    pipe(&mut half, &[v(0.165, 1.04, -0.392), v(0.215, 1.035, -0.405), GRIP + v(0.055, -0.012, -0.065)], 0.007, CHROME);
    // Mirrors on stalks.
    mirrors::mirror(&mut half, CarKind::Scooter, v(0.185, 1.05, -0.369), MIRROR, [CHROME; 3]);
    // Indicators.
    half.glowing().sphere(v(0.128, 1.0, -0.445), v(0.024, 0.022, 0.03), (6, 8), |_, _| ACCENT);
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
    // The housing with the lamp in it.
    m.surface(Surface::Paint);
    m.blob(v(0.0, 1.0, -0.455), v(0.118, 0.092, 0.115), 0.0, 1, paint);
    m.surface(Surface::Lit);
    lamp(&mut m, v(0.0, 0.995, -0.566), 0.07, true, LAMP);
    m.surface(Surface::Lit);
    dial(&mut m, DIAL, 0.056);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As far as a bike can go over the back or over the handlebars, nothing of it is in the road.
    #[test]
    fn no_wheelie_and_no_endo_goes_into_the_road() {
        let mut deep = Vec::new();
        for kind in [CarKind::Scooter, CarKind::Cruiser, CarKind::Rocket, CarKind::DirtBike] {
            for pitch in (-21..=26).map(|p| p as f32 * 0.05) {
                let place = Stance { pitch, ..Stance::default() }.place(kind);
                let body = crate::garage::body(kind, Rgb::default());
                let wheels = crate::garage::turning(kind);
                let parts = std::iter::once((Vec3::ZERO, &body)).chain(wheels.iter().map(|(at, m)| (*at, m)));
                for (part, (at, m)) in parts.enumerate() {
                    let low = m.points().map(|p| place.transform_point(at + *p).y).fold(f32::MAX, f32::min);
                    if low < -0.02 {
                        deep.push(format!("{kind:?} at {pitch:.2}: {} {low:.3}", ["body", "front wheel", "back wheel"][part]));
                    }
                }
            }
        }
        assert!(deep.is_empty(), "{}", deep.join("\n"));
    }
}
