//! Drivers in their cars: the seat, the steering wheel and the character holding it.
//! Only seen from outside. The cockpit view draws its own, larger version of these.
//!
//! `spawn_car` makes a whole car of any kind with any character in it.

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};
use sim::CarKind;

use super::{
    Character,
    gestures::{self, Gesture},
    rear,
    rig::{self, ARMS, Joint, Limb, Person, Pose},
};
use crate::{
    clips::Cast,
    bikes::{self, Stance},
    plate::Plate,
    Game,
    art::{Rgb, Shape},
    doors::swing::Doors,
    emotes::Emotes,
    garage,
    panels::wheels::{self, Shows},
    scene::{CHROME, DARK},
    shade,
    shop::Wear,
    trim,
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

/// A free place on top of the dashboard, next to the driver, as seen from outside.
pub fn dash(kind: CarKind) -> Vec3 {
    let eye = garage::fit(kind).eye;
    let Some((w, front, _)) = garage::hollow(kind) else { return eye + Vec3::new(0.40, -0.25, -0.80) };
    let edge = (seat(kind, &Character::default()).wheel.z - 0.1).min(front + 0.55);
    Vec3::new((eye.x + 0.58).min(w - 0.16), room(kind).belt + 0.03, edge - 0.13)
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
    /// Somebody sits next to them and sees the wheel of this car as it is, turned that far.
    seen: Option<(CarKind, f32)>,
}

fn seat(kind: CarKind, who: &Character) -> Seat {
    if kind.is_bike() {
        return saddle(kind, &super::parts::build(who).0, Stance::PARKED);
    }
    let (room, eye) = (room(kind), garage::fit(kind).eye);
    let frame = super::parts::build(who).0;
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
        Vec3::new(-half - 0.24, hips.y, wheel.z - 0.05),
        Vec3::new(eye.x + 0.45, room.roof - 0.07, hips.z + 0.1),
    );
    let mut seat = Seat { place, wheel, reach, pose, bike: None, seen: None };
    for (.., side) in ARMS {
        let at = seat.grip(side);
        seat.hand(&frame, side, at);
    }
    seat
}

/// The same for somebody who is looked at from the next seat. The wheel is where the driver has it, and not where it shows
/// best through the windows, so they sit as close to it as their arms need.
fn close(kind: CarKind, who: &Character) -> Seat {
    let mut seat = seat(kind, who);
    let frame = super::parts::build(who).0;
    seat.wheel = garage::fit(kind).eye + garage::steering(kind);
    seat.seen = Some((kind, 0.0));
    seat.pose.turn(Joint::Torso, Quat::from_rotation_x(-0.08));
    let arm = (frame.arm + frame.forearm + 0.05) * seat.place.scale.x * 0.93;
    let near = |seat: &Seat| {
        let places = seat.pose.places(&frame);
        ARMS.iter().all(|(joint, .., side)| {
            seat.place.transform_point(places[*joint as usize].translation).distance(seat.grip(*side)) < arm
        })
    };
    for _ in 0..30 {
        if near(&seat) {
            break;
        }
        seat.place.translation.z -= 0.01;
    }
    seat.hold(&frame);
    seat
}

/// The same on a bike.
fn saddle(kind: CarKind, frame: &rig::Frame, stance: Stance) -> Seat {
    let place = bikes::sits(kind, frame);
    let wheel = (bikes::grip(kind, -1.0) + bikes::grip(kind, 1.0)) / 2.0;
    let reach = (Vec3::new(-1.3, 0.75, -1.0), Vec3::new(1.3, 2.4, 1.0));
    Seat { place, wheel, reach, pose: bikes::rides(kind, frame, &stance), bike: Some((kind, stance)), seen: None }
}

/// Somebody at the wheel: from their own space to the car's, their limbs, and how they are built.
pub fn seated(kind: CarKind, who: &Character) -> (Transform, Pose, rig::Frame) {
    let seat = seat(kind, who);
    (seat.place, seat.pose, super::parts::build(who).0)
}

/// What the driver sees of themselves when they look down, in the car's own space: everything but the head, and the arms
/// only as far as `panels::arm` goes on from the elbows.
pub fn lap(kind: CarKind, who: &Character) -> Shape {
    let mut seat = seat(kind, who);
    let (frame, limbs) = rig::limbs(who);
    if !kind.is_bike() {
        let low = if kind == CarKind::GolfCart { room(kind).floor } else { rear::floor(kind) };
        let [gas, brake] = rear::pedals(kind);
        let up = rig::ANKLE * seat.place.scale.x;
        let own = seat.place.compute_affine().inverse();
        let rest = Vec3::new(brake.x - 0.14, low + up + 0.05, brake.z + 0.10);
        for (side, to, toes) in [(1.0, gas + Vec3::new(0.0, 0.03, 0.10), 0.62), (-1.0, rest, 0.50)] {
            seat.pose.step(&frame, side, own.transform_point3(to), Quat::from_rotation_y(-side * 0.10) * Quat::from_rotation_x(toes));
        }
    }
    let places = seat.pose.places(&frame);
    let mut m = Shape::new();
    for joint in [Joint::Hips, Joint::Torso].into_iter().chain(rig::LEGS.iter().flat_map(|leg| [leg.0, leg.1, leg.2])) {
        m.add(&limbs[joint as usize], places[joint as usize]);
    }
    let mut all = Shape::new();
    all.indoors();
    all.add(m.brighten(), seat.place);
    let eye = garage::fit(kind).eye;
    for (arm, .., side) in ARMS {
        let shoulder = seat.place.transform_point(places[arm as usize].translation);
        all.rod(shoulder, eye + garage::elbow(side) + Vec3::Z * 0.06, 0.062, 10, who.arms().sleeve);
    }
    all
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
pub fn vacant(kind: CarKind, usual: Rgb, wear: Wear) -> Shape {
    let seat = seat(kind, &Character::default());
    furnished(kind, usual, wear, &seat, room(kind).floor)
}

/// How a wheel stands that is turned that far to the right, seen from the driver.
fn tilted(turned: f32) -> Quat {
    Quat::from_rotation_x(-0.38) * Quat::from_rotation_z(-turned)
}

/// The same for the hands on it. Before the arms would cross, it slips through them.
fn held(turned: f32) -> Quat {
    tilted(turned.clamp(-0.9, 0.9))
}

impl Seat {
    /// Where a hand holds the wheel, in the car.
    fn grip(&self, side: f32) -> Vec3 {
        if let Some((kind, stance)) = self.bike {
            return bikes::steer(kind, stance.steered).transform_point(bikes::grip(kind, side));
        }
        if let Some((kind, turned)) = self.seen {
            return self.wheel + held(turned) * garage::hand(kind, side);
        }
        self.wheel + Vec3::new(side * WHEEL * 0.92, WHEEL * 0.4, 0.05)
    }

    /// Both hands on it.
    fn hold(&mut self, frame: &rig::Frame) {
        for (.., side) in ARMS {
            let at = self.grip(side);
            self.hand(frame, side, at);
        }
    }

    /// Puts a hand somewhere in the car, or as near as the arm goes.
    fn hand(&mut self, frame: &rig::Frame, side: f32, at: Vec3) {
        let at = self.place.compute_affine().inverse().transform_point3(at);
        self.pose.reach(frame, side, at);
    }
}

/// A place for the `n`th ghost who rides along, in the car's own space: next to the driver,
/// in the back, and then on the roof. Nobody can look through `dark` windows, so there they
/// sit in them.
pub fn perch(kind: CarKind, who: &Character, n: usize, dark: bool) -> (Transform, Pose) {
    let mut seat = seat(kind, who);
    let frame = super::parts::build(who).0;
    if kind.is_bike() {
        // Behind the rider, holding on, and the next one behind that.
        let feet = Stance::default();
        seat = saddle(kind, &frame, feet);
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
            free.extend([Vec3::Z * 0.95, Vec3::new(-2.0 * hips.x, 0.0, 0.95)]);
        }
    }
    let moved = free.get(n).map(|moved| {
        let x = hips.x + moved.x;
        let sill = Vec3::new(x.signum() * kind.spec().half_width, room(kind).belt + 0.12, hips.z + moved.z);
        if dark { sill - hips } else { *moved }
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
        seat.hand(&frame, side, hips + Vec3::new(side * 0.16, 0.14, -0.3) * s);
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
    // Their hands rest in their lap, as if there were a wheel.
    let wheel = hips + Vec3::new(0.0, 0.14, -0.3) * s - Vec3::new(0.0, WHEEL * 0.4, 0.05);
    let reach = (hips - Vec3::ONE, Vec3::new(hips.x + 1.0, room(kind).roof - 0.07, hips.z + 0.1));
    let mut seat = Seat { place, wheel, reach, pose, bike: None, seen: None };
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
            now.hand(frame, -1.0, seat.grip(-1.0).lerp(out, settle));
            let wrist = Quat::from_rotation_z(-0.5) * Quat::from_rotation_x(shake * 0.5);
            now.pose.turn(Joint::HandL, wrist);
        }
        Act::Taunt => {
            let show = rig::celebrate(who, t);
            now.pose.joints[head] = show.joints[head];
            let torso = Joint::Torso as usize;
            now.pose.joints[torso] = seat.pose.joints[torso].slerp(show.joints[torso], 0.4);
            // The hands follow the dance but stay out of the roof and the doors.
            let mut sitting = now.pose;
            for (arm, forearm, hand, _) in ARMS {
                for joint in [arm, forearm, hand] {
                    sitting.joints[joint as usize] = show.joints[joint as usize];
                }
            }
            let places = sitting.places(frame);
            let (low, high) = seat.reach;
            for (_, _, hand, side) in ARMS {
                let want = seat.place.transform_point(places[hand as usize].translation);
                now.hand(frame, side, seat.grip(side).lerp(want.clamp(low, high), settle));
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
            now.pose.hips.x = -0.08 * settle;
            let out = Vec3::new(seat.reach.0.x - 0.18, seat.reach.1.y + 0.04 + hit * 0.18, seat.wheel.z + 0.14);
            now.hand(frame, -1.0, seat.grip(-1.0).lerp(out, settle));
            now.hand(frame, 1.0, seat.grip(1.0));
        }
    }
    now.pose
}

/// The left hand goes out of the window, where others can see it.
fn gesture(now: &mut Seat, frame: &rig::Frame, which: Gesture, t: f32) {
    let (grip, out, up) = (now.grip(-1.0), now.reach.0.x, gestures::swing(t));
    let (roof, wheel) = (now.reach.1.y, now.wheel);
    let v = Vec3::new;
    let (turn, nod) = (Quat::from_rotation_y, Quat::from_rotation_x);
    // Over to the window with the shoulder, or the hand would hardly get out of it.
    let windows = now.bike.is_none();
    let lean = Quat::from_rotation_z(if windows { 0.2 * up.min(1.0) } else { 0.0 });
    let outside = windows && !matches!(which, Gesture::Laugh | Gesture::Facepalm);
    now.pose.hips.x = if outside { -0.1 * up.min(1.0) } else { 0.0 };
    match which {
        Gesture::Wave => {
            let sway = (t * 8.5).sin();
            now.pose.turn(Joint::Head, turn(0.7 * up)).turn(Joint::Torso, lean);
            now.hand(frame, -1.0, grip.lerp(v(out - 0.2 + sway * 0.14, roof + 0.12 - sway.abs() * 0.05, wheel.z + 0.14), up));
            gestures::aim(&mut now.pose, frame, -1.0, v(-0.3 + sway * 0.7, 1.0, 0.0), v(0.4, 0.0, 1.0));
        }
        Gesture::ThumbsUp => {
            let pump = (t * 6.5).sin().max(0.0) * 0.1;
            now.pose.turn(Joint::Head, turn(0.5 * up)).turn(Joint::Torso, lean);
            now.hand(frame, -1.0, grip.lerp(v(out - 0.4, wheel.y + 0.22 + pump, wheel.z + 0.16), up));
            gestures::aim(&mut now.pose, frame, -1.0, v(-1.0, 0.1, -0.25), Vec3::Y);
        }
        Gesture::Clap => {
            // On the outside of the door, as one hand is all there is.
            let apart = (t * 2.6 * std::f32::consts::PI).sin().abs();
            now.pose.turn(Joint::Head, turn(0.35) * nod(-0.05 + apart * 0.12)).turn(Joint::Torso, lean);
            now.hand(frame, -1.0, grip.lerp(v(out + 0.1 - apart * 0.5, wheel.y - 0.12 + apart * 0.24, wheel.z + 0.16), up));
            gestures::aim(&mut now.pose, frame, -1.0, v(-0.5 * apart, -1.0 + apart * 0.6, -0.3), v(0.0, 0.2, -1.0));
        }
        Gesture::Laugh => {
            let (shake, rock) = ((t * 21.0).sin(), (t * 2.6).sin());
            now.pose.turn(Joint::Torso, nod(0.06 + rock * 0.12 + shake * 0.03));
            now.pose.turn(Joint::Head, nod(0.38 + rock * 0.1 + shake * 0.09) * turn(rock * 0.25));
            // Slaps the wheel.
            let slap = (t * 7.0).sin().max(0.0) * 0.17;
            now.hand(frame, -1.0, grip + Vec3::Y * slap);
        }
        Gesture::Point => {
            let jab = (t * 5.0).sin().max(0.0).powi(3) * 0.12;
            now.pose.turn(Joint::Torso, turn(-0.2) * lean).turn(Joint::Head, turn(0.12));
            now.hand(frame, -1.0, grip.lerp(v(out - 0.3, wheel.y + 0.3, wheel.z - 0.3 + jab), up));
            gestures::aim(&mut now.pose, frame, -1.0, v(-0.5, 0.15, -1.0), Vec3::Y);
        }
        Gesture::Facepalm => {
            let shake = if t > 0.6 { ((t - 0.6) * 5.5).sin() * 0.25 } else { 0.0 };
            now.pose.turn(Joint::Torso, nod(-0.08 * up)).turn(Joint::Head, turn(shake) * nod(-0.35 * up));
            let head = now.pose.places(frame)[Joint::Head as usize].transform_point(v(-0.05, 0.2, -0.2));
            let face = now.place.transform_point(head);
            now.hand(frame, -1.0, grip.lerp(face, up.min(1.0)));
            gestures::aim(&mut now.pose, frame, -1.0, v(0.7, 0.75, 0.1), v(0.3, 0.6, 0.6));
        }
        Gesture::Shrug => {
            let up = up * (1.0 - ((t - 1.7) * 2.5).clamp(0.0, 1.0));
            now.pose.turn(Joint::Head, Quat::from_rotation_z(0.28 * up) * turn(0.3 * up));
            now.hand(frame, -1.0, grip.lerp(v(out - 0.4, wheel.y + 0.14, wheel.z + 0.14), up));
            if up > 0.3 {
                gestures::aim(&mut now.pose, frame, -1.0, v(-1.0, 0.3, -0.2), v(0.0, 0.2, 1.0));
            }
        }
        Gesture::Fist => {
            let shake = (t * 17.0).sin();
            now.pose.turn(Joint::Torso, lean * nod(-0.08)).turn(Joint::Head, turn(0.45 * up) * nod(0.08 + shake * 0.03));
            now.hand(frame, -1.0, grip.lerp(v(out - 0.16, roof + 0.06 + shake * 0.13, wheel.z + 0.06 + shake * 0.08), up));
        }
    }
    let right = now.grip(1.0);
    now.hand(frame, 1.0, right);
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
            now.pose.turn(Joint::Torso, nod(-0.10 + rock * 0.07 + shake * 0.02));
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
    let (other, at) = (-side, now.grip(-side));
    now.hand(frame, other, at);
}

/// Someone at the wheel. Set `act` and `since` to have them do something.
#[derive(Component)]
pub struct Driver {
    who: Character,
    seat: Seat,
    /// How the bike stands that they are on, if they are.
    pub stance: Stance,
    person: Entity,
    pub act: Act,
    /// Seconds into it.
    pub since: f32,
    /// How far they turn the wheel to the right, for the player who rides along with them. `None` if they don't.
    pub turned: Option<f32>,
}

/// What moves on the wheel that somebody in the next seat sees: the wheel, and the hands on it, of the driver in there.
#[derive(Component)]
enum Holds {
    Wheel(Entity),
    Hand(Entity, f32),
    Free(Entity, f32, Shows),
}

/// The driver of the player's own car, who follows what happens in the game.
#[derive(Component)]
pub struct Me;

/// Drivers who go through what they do on the grid over and over, for the menus.
#[derive(Component)]
pub struct ShowOff;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (follow_game, show_off, act, holds).chain().in_set(Cast));
}

fn follow_game(game: Res<Game>, groove: Res<crate::epic::Groove>, emotes: Res<Emotes>, doors: Res<Doors>, mut me: Query<&mut Driver, With<Me>>, mut start: Local<f32>) {
    let w = &game.world;
    for mut driver in &mut me {
        driver.stance = Stance::of(&w.car);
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
    game: Res<Game>,
    mut close: MessageReader<crate::audio::GameEvent>,
) {
    let near = close.read().any(|e| matches!(e.0, sim::Event::NearMiss(..)));
    let dt = time.delta_secs().min(0.05);
    for (mut driver, me, show) in &mut drivers {
        if !me && !show {
            driver.since += dt;
        }
        let Ok(mut person) = people.get_mut(driver.person) else { continue };
        let (steers, along) = (driver.turned.unwrap_or_default(), driver.turned.is_some());
        if let Some((kind, was)) = driver.seat.bike
            && was != driver.stance
        {
            driver.seat = saddle(kind, &person.frame, driver.stance);
        }
        if let Some((_, turned)) = &mut driver.seat.seen {
            let now = *turned + (steers - *turned) * (dt * 20.0).min(1.0);
            *turned = now;
            driver.seat.hold(&person.frame);
        }
        let want = perform(&driver.seat, &person.frame, &driver.who, driver.act, driver.since, along);
        // Smooths over the change from one act to the next. A dance has to be sharper.
        let quick = if matches!(driver.act, Act::Taunt | Act::Groove | Act::Gesture(_) | Act::Shut(_)) { 20.0 } else { 14.0 };
        person.pose = person.pose.blend(&want, (dt * quick).min(1.0));
        if me {
            let slides = game.world.phase == sim::Phase::Playing && game.world.car.is_drifting();
            let least = if near { 1.0 } else if slides { 0.7 } else { 0.0 };
            person.thrill = (person.thrill - dt * 0.8).max(least);
        }
    }
}

fn hand_of(act: Act) -> Shows {
    match act {
        Act::Gesture(Gesture::ThumbsUp) => Shows::Thumb,
        Act::Gesture(Gesture::Point) => Shows::Finger,
        Act::Gesture(Gesture::Fist) | Act::Groove => Shows::Fist,
        _ => Shows::Open,
    }
}

/// Turns the wheel for whoever sits next to the driver. That close their hands need fingers: around the rim while they hold
/// it, and as what they show asks for once they let go.
fn holds(
    drivers: Query<&Driver>,
    people: Query<&Person>,
    mut parts: Query<(&Holds, &mut Transform, &mut Visibility), Without<Limb>>,
    mut limbs: Query<(&Limb, &mut Visibility)>,
) {
    for (part, mut t, mut visible) in &mut parts {
        let (Holds::Wheel(inside) | Holds::Hand(inside, _) | Holds::Free(inside, ..)) = *part;
        let Ok(driver) = drivers.get(inside) else { continue };
        let Some((_, turned)) = driver.seat.seen else { continue };
        let (Holds::Hand(_, side) | Holds::Free(_, side, _)) = *part else {
            t.rotation = tilted(turned);
            continue;
        };
        let Ok(person) = people.get(driver.person) else { continue };
        let hand = ARMS[usize::from(side > 0.0)].2;
        let place = driver.seat.place * person.pose.places(&person.frame)[hand as usize];
        let on = place.transform_point(Vec3::NEG_Y * 0.05).distance(driver.seat.grip(side)) < 0.05;
        let on = match *part {
            Holds::Free(.., shows) => {
                *t = place.with_scale(Vec3::ONE);
                !on && shows == hand_of(driver.act)
            }
            _ => {
                t.rotation = held(turned);
                on
            }
        };
        visible.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        for (_, mut own) in limbs.iter_mut().filter(|(limb, _)| limb.0 == driver.person && limb.1 == hand) {
            own.set_if_neq(Visibility::Hidden);
        }
    }
}

// --------------------------------------------------------------- Building

/// Pillars, seats, dashboard and steering wheel: what the windows of a car show, apart
/// from the driver.
fn interior(kind: CarKind, usual: Rgb, wear: Wear, seat: &Seat) -> Shape {
    // The floor would only be seen through an open door.
    furnished(kind, usual, wear, seat, floors(kind).1)
}

fn furnished(kind: CarKind, usual: Rgb, wear: Wear, seat: &Seat, floor: f32) -> Shape {
    let room = room(kind);
    let mut m = Shape::new();
    if kind.is_bike() {
        // All of it can be seen from everywhere, so it is part of the bike.
        return m;
    }
    garage::pillars(&mut m, kind, trim::paint(wear, usual));
    trim::finish(&mut m, kind, usual, wear);
    m.indoors();
    if let Some((w, front, back)) = garage::hollow(kind) {
        // Walls facing in, because the doors can only be seen from outside.
        let (low, high) = (floor, room.belt);
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        m.floor((-w, w), (front, back), low, DARK);
        m.quad(p(-w, low, back), p(-w, low, front), p(-w, high, front), p(-w, high, back), INSIDE);
        m.quad(p(w, low, front), p(w, low, back), p(w, high, back), p(w, high, front), INSIDE);
        m.quad(p(-w, low, front), p(w, low, front), p(w, high, front), p(-w, high, front), INSIDE);
        // A little higher at the back, where the lid behind the windows bulges.
        let top = high + 0.045;
        m.quad(p(w, low, back), p(-w, low, back), p(-w, top, back), p(w, top, back), INSIDE);
        // Dashboard, up to the steering column.
        let dash = (seat.wheel.z - 0.1).min(front + 0.55);
        let shell = crate::panels::covers(kind, usual).0;
        m.block((high - 0.18, high + 0.03), (w, front, dash), (w, front, dash - 0.06), crate::panels::shade(shell, 1.12));
    }
    // Seats up to the shoulders, so the driver's head stands out from behind too.
    let s = room.scale;
    let shoulder = seat.wheel.y + 0.045;
    let sit = shoulder - 0.44 * s;
    if kind != CarKind::GolfCart {
        for (x, z) in places(kind) {
            m.block_at(x, (sit - 0.14, sit), (0.24 * s, z - 0.3 * s, z + 0.2 * s), (0.23 * s, z - 0.3 * s, z + 0.2 * s), LEATHER);
            m.block_at(x, (sit, shoulder), (0.24 * s, z + 0.17 * s, z + 0.27 * s), (0.2 * s, z + 0.24 * s, z + 0.33 * s), LEATHER);
        }
        if let Some((w, back)) = garage::hollow(kind).and_then(|(w, _, back)| Some((w - 0.06, rear::bench(kind, garage::fit(kind).eye.z, back)?))) {
            let (sit, top) = (room.belt - 0.16, room.belt + 0.09);
            m.block((sit - 0.12, sit), (w, back - 0.42, back), (w * 0.98, back - 0.40, back), LEATHER);
            m.block((sit, top), (w, back - 0.18, back - 0.05), (w * 0.94, back - 0.09, back), LEATHER);
        }
    }
    furnish(&mut m, kind);
    // The steering wheel, tilted towards the driver.
    let mut wheel = Shape::new();
    wheel.indoors();
    wheel.ring(Vec3::ZERO, WHEEL, 0.017, 0x1D1830);
    wheel.cube(Vec3::ZERO, Vec3::new(WHEEL * 2.0, 0.035, 0.015), CHROME);
    wheel.cube(Vec3::Z * -0.12, Vec3::new(0.05, 0.05, 0.24), DARK);
    m.add(&wheel, Transform::from_translation(seat.wheel).with_rotation(Quat::from_rotation_x(-0.35)));
    m
}

/// The same as `spawn_driver` for somebody who sits in there too: with all that the driver sees, instead of what is enough
/// from outside, and with their hands on the wheel.
pub fn spawn_within<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ink: &Handle<M>,
    kind: CarKind,
    who: &Character,
    wear: Wear,
    car: Entity,
) -> Entity {
    let seat = close(kind, who);
    let mut cabin = Shape::new();
    cabin.add(&garage::cabin(kind, trim::paint(wear, garage::paint(kind))), Transform::from_translation(garage::fit(kind).eye));
    let inside = commands.spawn((Transform::default(), Visibility::default(), Mesh3d(meshes.add(cabin.build())), MeshMaterial3d(ink.clone()), ChildOf(car))).id();
    spawn_person(commands, meshes, ink, who, seat, inside, 0);
    let at = Transform::from_translation(seat.wheel).with_rotation(tilted(0.0));
    commands.spawn((Holds::Wheel(inside), Mesh3d(meshes.add(wheels::bare(kind).build())), MeshMaterial3d(ink.clone()), at, Visibility::default(), ChildOf(inside)));
    // Boxing gloves are too thick for that.
    if who.part(super::Slot::Gloves).key != "boxing" {
        for (.., side) in ARMS {
            let hand = wheels::grips(kind, side, who.arms().hands[usize::from(side > 0.0)]);
            for shows in [Shows::Open, Shows::Fist, Shows::Thumb, Shows::Finger] {
                let free = wheels::free(shows, side, who.arms().hands[usize::from(side > 0.0)]);
                commands.spawn((Holds::Free(inside, side, shows), Mesh3d(meshes.add(free.build())), MeshMaterial3d(ink.clone()), at, Visibility::Hidden, ChildOf(inside)));
            }
            commands.spawn((Holds::Hand(inside, side), Mesh3d(meshes.add(hand.build())), MeshMaterial3d(ink.clone()), at, Visibility::Hidden, ChildOf(inside)));
        }
    }
    inside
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
pub(super) fn furnish(m: &mut Shape, kind: CarKind) {
    let room = room(kind);
    let v = Vec3::new;
    match kind {
        CarKind::Van => {
            // A sofa across the back, a kitchen along one side, and the clubs.
            m.block((room.floor, 1.12), (0.78, 1.55, 2.3), (0.76, 1.55, 2.3), LEATHER);
            m.block((1.12, 1.58), (0.76, 2.08, 2.3), (0.72, 2.16, 2.3), LEATHER);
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
            // The wall to the trailer, and a bunk under it.
            let back = -kind.spec().half_length + 2.2;
            let w = 1.08;
            m.quad(v(w, room.floor, back), v(-w, room.floor, back), v(-w, room.roof, back), v(w, room.roof, back), INSIDE);
            m.block((room.floor, 1.86), (1.0, back - 0.5, back), (1.0, back - 0.5, back), DARK);
            m.block((1.86, 2.0), (0.98, back - 0.5, back), (0.96, back - 0.47, back), 0x5C8FB8);
            m.block_at(-0.7, (2.0, 2.12), (0.22, back - 0.44, back - 0.06), (0.17, back - 0.38, back - 0.1), 0xFBEBCF);
            // Somebody's trophy shelf.
            m.cube(v(0.45, 2.5, back - 0.1), v(0.7, 0.03, 0.18), LEATHER);
            for x in [0.25, 0.45, 0.65] {
                m.cube(v(x, 2.58, back - 0.1), v(0.07, 0.13, 0.07), 0xF5B82E);
            }
        }
        _ => {}
    }
}

/// All of what `spawn_driver` makes but the plate, as one shape.
#[cfg(test)]
pub fn occupied(kind: CarKind, usual: Rgb, who: &Character, wear: Wear) -> Shape {
    let seat = seat(kind, who);
    let mut m = interior(kind, usual, wear, &seat);
    m.add(rig::figure(who, &seat.pose).brighten(), seat.place);
    m
}

/// Everything behind the windows of a car, driver included, and its license plate, as a
/// child of the car.
/// Hide the entity this returns while the camera is inside.
pub fn spawn_driver<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ink: &Handle<M>,
    (kind, paint): (CarKind, Rgb),
    who: &Character,
    (plate, wear): (Plate, Wear),
    car: Entity,
    layer: usize,
) -> Entity {
    let seat = seat(kind, who);
    let inside = spawn_inside(commands, meshes, ink, (kind, paint), &seat, (plate, wear), car, layer);
    spawn_person(commands, meshes, ink, who, seat, inside, layer);
    inside
}

fn spawn_inside<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ink: &Handle<M>,
    (kind, paint): (CarKind, Rgb),
    seat: &Seat,
    (plate, wear): (Plate, Wear),
    car: Entity,
    layer: usize,
) -> Entity {
    let inside = commands.spawn((Transform::default(), Visibility::default(), RenderLayers::layer(layer), ChildOf(car))).id();
    let furniture = interior(kind, paint, wear, seat);
    if furniture.triangles() > 0 {
        commands.entity(inside).insert((Mesh3d(meshes.add(furniture.build())), MeshMaterial3d(ink.clone())));
    }
    commands.spawn((
        Mesh3d(meshes.add(plate.shape(kind, wear).build())),
        MeshMaterial3d(ink.clone()),
        Transform::default(),
        RenderLayers::layer(layer),
        ChildOf(inside),
    ));
    inside
}

fn spawn_person<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ink: &Handle<M>,
    who: &Character,
    seat: Seat,
    inside: Entity,
    layer: usize,
) -> Entity {
    let person = rig::spawn(commands, meshes, ink, who, inside, layer, Some(seat.pose), true);
    commands.entity(person).insert(seat.place);
    commands
        .entity(inside)
        .insert(Driver { who: *who, seat, stance: Stance::PARKED, person, act: Act::Drive, since: 0.0, turned: None });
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
    let seat = seat(car.0, who);
    let inside = spawn_inside(commands, meshes, ink, car, &seat, (plate, Wear::default()), on, 0);
    let person = spawn_person(commands, meshes, ink, who, seat, inside, 0);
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
    let car = commands
        .spawn((
            Mesh3d(meshes.add(trim::whole(kind, paint, wear).build())),
            MeshMaterial3d(ink.clone()),
            Transform::default(),
            RenderLayers::layer(layer),
        ))
        .id();
    commands.spawn((
        (shade::OnStage, shade::Glow::of(kind, paint, wear)),
        Mesh3d(meshes.add(shade::shape(sim::Kind::Own(kind)).build())),
        MeshMaterial3d(ink.clone()),
        Transform::default(),
        RenderLayers::layer(layer),
        NotShadowCaster,
        ChildOf(car),
    ));
    let driver = spawn_driver(commands, meshes, ink, (kind, paint), who, (plate, wear), car, layer);
    (car, driver)
}
