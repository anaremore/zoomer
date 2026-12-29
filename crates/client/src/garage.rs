//! Models for the cars players can drive. Forward is -z and the ground is y = 0.

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    bikes, cargo, fleet, legends, panels,
    bodywork::{self, CAB_MIRROR, DOOR_MIRROR, Frame, glass_of, outline},
    cabins::{Cabin, Make},
    art::{Rgb, Shape},
    people::seat,
    rides,
    rough::crew,
    spiral::dogleg,
    scene::{ACCENT, CHROME, DARK, PAINT, TEAL},
    shop::Wear,
};

pub const TAN: Rgb = 0xC98B5A;
const MINT: Rgb = 0x9ED9BE;

/// Where the moving parts go, and how far back the camera sits.
pub struct Fit {
    /// Half the distance between the front wheels, their z and radius.
    pub front: (f32, f32, f32),
    pub exhaust: Vec3,
    /// Height, and distance behind the middle of the car.
    pub camera: (f32, f32),
    /// The driver's eyes, and where the camera on the hood sits.
    pub eye: Vec3,
    pub hood: Vec3,
}

pub fn fit(kind: CarKind) -> Fit {
    let spec = kind.spec();
    let l = spec.half_length;
    let back = l + 4.2;
    if let Some(make) = legends::make(kind) {
        return make.fit;
    }
    if let Some(make) = bikes::make(kind) {
        return make.fit;
    }
    match kind {
        CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck | CarKind::Woodie => rides::fit(kind),
        CarKind::Albatross | CarKind::Bogetta | CarKind::ShotCaller | CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike => unreachable!("made above"),
        CarKind::Coupe => Fit {
            front: (0.84, -l * 0.62, 0.34),
            exhaust: Vec3::new(0.42, 0.27, l + 0.1),
            camera: (2.25, back),
            eye: Vec3::new(-0.38, 1.02, 0.45),
            hood: Vec3::new(0.0, 1.08, -0.75),
        },
        CarKind::Muscle => Fit {
            front: (0.88, -l * 0.62, 0.36),
            exhaust: Vec3::new(0.62, 0.27, l + 0.1),
            camera: (2.35, back),
            eye: Vec3::new(-0.4, 1.09, 0.7),
            hood: Vec3::new(0.0, 1.27, -0.55),
        },
        CarKind::Dogleg => Fit {
            front: (0.86, -1.395, 0.35),
            exhaust: Vec3::new(0.56, 0.27, l + 0.1),
            camera: (2.25, back),
            eye: Vec3::new(-0.38, 1.02, 0.40),
            hood: Vec3::new(0.0, 1.10, -0.75),
        },
        CarKind::Police => Fit {
            front: (0.88, -l * 0.62, 0.36),
            exhaust: Vec3::new(0.62, 0.27, l + 0.1),
            camera: (2.5, back),
            eye: Vec3::new(-0.4, 1.17, 0.3),
            hood: Vec3::new(0.0, 1.18, -0.85),
        },
        CarKind::Pickup => Fit {
            front: (0.93, -l * 0.62, 0.46),
            exhaust: Vec3::new(0.7, 0.4, l + 0.1),
            camera: (3.0, back + 0.3),
            eye: Vec3::new(-0.42, 1.53, 0.0),
            hood: Vec3::new(0.0, 1.45, -1.1),
        },
        CarKind::GolfCart => Fit {
            front: (0.55, -0.86, 0.26),
            exhaust: Vec3::new(0.3, 0.32, l + 0.1),
            camera: (2.7, back),
            eye: Vec3::new(-0.27, 1.42, 0.12),
            hood: Vec3::new(0.0, 1.2, -0.9),
        },
        CarKind::IceCream => Fit {
            front: (0.93, -l * 0.6, 0.36),
            exhaust: Vec3::new(0.7, 0.3, l + 0.1),
            camera: (4.6, back + 2.3),
            eye: Vec3::new(-0.42, 1.55, -1.6),
            hood: Vec3::new(0.0, 1.35, -2.55),
        },
        CarKind::Bus => Fit {
            front: (1.08, -l * 0.62, 0.5),
            exhaust: Vec3::new(0.85, 0.45, l + 0.1),
            camera: (5.4, back + 3.3),
            eye: Vec3::new(-0.6, 2.02, -3.95),
            hood: Vec3::new(0.0, 1.75, -4.95),
        },
    }
}

/// The color used when nobody has picked one.
pub fn paint(kind: CarKind) -> Rgb {
    match kind {
        CarKind::Albatross | CarKind::Bogetta | CarKind::ShotCaller => legends::make(kind).map_or(PAINT, |m| m.paint),
        CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike => bikes::make(kind).map_or(PAINT, |m| m.paint),
        CarKind::Coupe => TEAL,
        CarKind::Muscle => 0x4456B0,
        CarKind::Pickup => 0xD9662F,
        CarKind::GolfCart => 0x2F9E6E,
        CarKind::IceCream => MINT,
        CarKind::Bus => ACCENT,
        CarKind::Police => 0x2B2647,
        CarKind::Taxi => ACCENT,
        CarKind::Dogleg => dogleg::PEARL,
        CarKind::Woodie => rides::SEAFOAM,
        CarKind::Sedan | CarKind::Van | CarKind::Truck => rides::CAR_PAINTS[0],
    }
}

/// One that nobody sits in, for all to look into: with its posts, its seats and the walls behind the doors.
pub fn empty(kind: CarKind, paint: Rgb) -> Shape {
    let mut m = with_front_wheels(kind, paint);
    m.add(&seat::vacant(kind, paint, Wear::default()), Transform::IDENTITY);
    m
}

/// The car and its wheels, for ones that don't need to steer. One can see through it: that takes `empty`, or a driver.
pub fn with_front_wheels(kind: CarKind, paint: Rgb) -> Shape {
    let mut m = loaded(kind, paint);
    for (place, wheel) in turning(kind) {
        m.add(&wheel, Transform::from_translation(place));
    }
    m
}

/// The back wheels: half the distance between them, z, radius and width.
pub fn rear(kind: CarKind) -> (f32, f32, f32, f32) {
    match kind {
        CarKind::Albatross | CarKind::Bogetta | CarKind::ShotCaller => legends::make(kind).map_or_else(default, |m| m.rear),
        CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike => bikes::make(kind).map_or_else(default, |m| (0.0, m.rear.0, m.rear.1, m.rear.2)),
        CarKind::Coupe => (0.86, 1.364, 0.36, 0.30),
        CarKind::Muscle => (0.88, 1.488, 0.39, 0.34),
        CarKind::Police => (0.88, 1.488, 0.36, 0.26),
        CarKind::Dogleg => (0.87, 1.395, 0.36, 0.30),
        CarKind::Pickup => (0.93, 1.674, 0.46, 0.30),
        CarKind::GolfCart => (0.55, 0.86, 0.26, 0.20),
        CarKind::IceCream => (0.93, 1.56, 0.36, 0.26),
        CarKind::Bus => (1.04, 2.75, 0.50, 0.42),
        CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck | CarKind::Woodie => rides::rear(kind).unwrap_or_default(),
    }
}

fn front_width(kind: CarKind) -> f32 {
    if matches!(kind, CarKind::GolfCart | CarKind::ShotCaller) { 0.18 } else { 0.25 }
}

/// The front and the back wheels of a car: half the distance between them, z, radius and width.
pub fn axles(kind: CarKind) -> [(f32, f32, f32, f32); 2] {
    let (x, z, radius) = fit(kind).front;
    [(x, z, radius, front_width(kind)), rear(kind)]
}

/// Where the tires touch the ground, across and along, with half their width as `y`: the front ones first, left before
/// right. Bikes have one of each.
pub fn treads(kind: CarKind) -> Vec<Vec3> {
    let (x, z, _) = fit(kind).front;
    if let Some(make) = bikes::make(kind) {
        return vec![v(0.0, make.slim * 0.42, z), v(0.0, make.rear.2 * 0.42, make.rear.0)];
    }
    let front = front_width(kind);
    let back = rear(kind);
    [(x, z, front), (back.0, back.1, back.3)].into_iter().flat_map(|(x, z, width)| [-x, x].map(|x| v(x, width * 0.46, z))).collect()
}

/// The wheels, which are never part of the body, each around its own middle: the front ones
/// first, left before right. Bikes have one of each, and a truck has more after the first four.
pub fn turning(kind: CarKind) -> Vec<(Vec3, Shape)> {
    if let Some(theirs) = rides::turning(kind) {
        return theirs;
    }
    let mut wheels = Vec::new();
    if let Some(make) = bikes::make(kind) {
        let (_, z, radius) = fit(kind).front;
        let wheel = |z: f32, radius: f32, width: f32| (v(0.0, radius, z), (make.wheel)(radius, width));
        return vec![wheel(z, radius, make.slim), wheel(make.rear.0, make.rear.1, make.rear.2)];
    }
    let special = legends::make(kind);
    for (x, z, radius, width) in axles(kind) {
        for side in [-1.0, 1.0] {
            let steel = |colors| bodywork::steel(Vec3::ZERO, radius, width, side, colors);
            let wheel = match kind {
                _ if let Some(make) = &special => (make.wheel)(radius, width, side),
                CarKind::Coupe | CarKind::Muscle | CarKind::Dogleg => bodywork::alloy(Vec3::ZERO, radius, width, side),
                CarKind::Police => steel((0x4A4166, CHROME)),
                CarKind::Pickup => steel((PAINT, CHROME)),
                CarKind::GolfCart => steel((PAINT, ACCENT)),
                CarKind::IceCream => steel((0xFFF1D6, 0xC65A3A)),
                CarKind::Bus => steel((PAINT, DARK)),
                _ => Shape::new(),
            };
            wheels.push((v(side * x, radius, z), wheel));
        }
    }
    wheels
}

/// The hole for the people inside: half width, front and back.
pub fn hollow(cabin: impl Into<Cabin>) -> Option<(f32, f32, f32)> {
    let Cabin { kind, make, .. } = cabin.into();
    match kind {
        _ if matches!(make, Make::Lowrider(_)) => crew::BOAT.hole,
        CarKind::Taxi | CarKind::Sedan => bodywork::SALOON.hole,
        CarKind::Woodie => rides::WAGON.hole,
        CarKind::Van => bodywork::VAN.hole,
        // The cab is all the way at the front.
        CarKind::Truck => {
            let (w, front, back) = bodywork::CAB.hole?;
            let ahead = kind.spec().half_length - 1.2;
            Some((w, front - ahead, back - ahead))
        }
        _ => legends::make(kind).map(|m| m.hollow).or_else(|| fleet::hull(kind)?.hole),
    }
}

/// The roof, for those who sit under it: half its width, where it begins and ends, and how high it is.
pub fn roof(cabin: impl Into<Cabin>) -> Option<((f32, f32, f32), f32)> {
    let cabin = cabin.into();
    fleet::windows(cabin.kind).map(|top| (top.high, top.y.1)).or_else(|| rides::roof(cabin))
}

/// The posts between the body and the roof, which only outside views need.
pub fn pillars(m: &mut Shape, kind: CarKind, paint: Rgb) {
    if kind == CarKind::Coupe {
        bodywork::coupe_pillars(m, paint);
    } else {
        fleet::pillars(m, kind, paint);
    }
}

/// The car with everything tied on, but without its front wheels.
pub fn loaded(kind: CarKind, paint: Rgb) -> Shape {
    let mut m = body(kind, paint);
    if let Some(bars) = bikes::bars(kind, paint) {
        m.add(&bars, Transform::IDENTITY);
    }
    cargo::load(&mut m, kind);
    m
}

/// The car without its front wheels and what is tied onto it.
pub fn body(kind: CarKind, paint: Rgb) -> Shape {
    let mut m = match kind {
        CarKind::Albatross | CarKind::Bogetta | CarKind::ShotCaller => legends::make(kind).map(|m| (m.body)(paint)).unwrap_or_default(),
        CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike => bikes::make(kind).map(|m| (m.body)(paint)).unwrap_or_default(),
        CarKind::Coupe => bodywork::coupe(paint),
        CarKind::Muscle => fleet::muscle(paint),
        CarKind::Pickup => fleet::pickup(paint),
        CarKind::GolfCart => fleet::golf_cart(paint),
        CarKind::IceCream => fleet::ice_cream(paint),
        CarKind::Bus => fleet::bus(paint),
        CarKind::Police => fleet::police(paint),
        CarKind::Dogleg => dogleg::body(paint),
        CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck | CarKind::Woodie => rides::body(kind).unwrap_or_default(),
    };
    if let Some(top) = fleet::windows(kind) {
        let mut half = Shape::new();
        top.seal(&mut half);
        half.mirrored();
        m.add(&half, Transform::IDENTITY);
    }
    m
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Middle of the roof lights, and how far each side's lamp sits from it.
pub const SIREN: (Vec3, f32) = (Vec3::new(0.0, 1.57, 0.35), 0.36);

/// A golf bag standing on `base`, with its clubs.
pub fn bag(m: &mut Shape, base: Vec3, color: Rgb) {
    m.column(base, 0.68, (0.14, 0.17), 8, color);
    m.cube(base + v(0.0, 0.3, 0.15), v(0.18, 0.3, 0.08), color);
    // They stand on their grips, so what usually touches the grass is on top.
    let shaft = |m: &mut Shape, x: f32, z: f32, top: f32| {
        m.rod(base + v(x, 0.66, z), base + v(x, top, z), 0.011, 7, CHROME);
        base + v(x, top, z)
    };
    // A driver, round and heavy, with a metal sole.
    let at = shaft(m, -0.06, -0.03, 0.98);
    m.rod(at - Vec3::Y * 0.05, at + Vec3::Y * 0.02, 0.017, 7, DARK);
    m.sphere(at + v(-0.045, 0.030, 0.0), v(0.080, 0.056, 0.066), (8, 14), |ring, _| if ring > 5 { CHROME } else { DARK });
    // An iron: a blade that gets higher to its toe, with grooves in its face.
    let at = shaft(m, 0.06, 0.06, 1.01);
    let edge = [(-0.016, -0.012), (0.018, -0.016), (0.100, -0.058), (0.122, -0.040), (0.126, 0.030), (0.104, 0.052), (-0.004, 0.044), (-0.018, 0.026)];
    let blade = |i: usize, z: f32| at + v(edge[i % 8].0, edge[i % 8].1, z);
    for i in 0..8 {
        m.quad(blade(i, 0.014), blade(i, -0.014), blade(i + 1, -0.014), blade(i + 1, 0.014), CHROME);
        if (1..7).contains(&i) {
            m.tri(blade(0, 0.014), blade(i, 0.014), blade(i + 1, 0.014), CHROME);
            m.tri(blade(0, -0.014), blade(i + 1, -0.014), blade(i, -0.014), CHROME);
        }
    }
    for side in [-1.0, 1.0] {
        for i in 0..3 {
            m.cube(at + v(0.070, -0.018 + i as f32 * 0.020, side * 0.0145), v(0.060, 0.006, 0.002), DARK);
        }
    }
    // A putter, which is flat and has its shaft in the middle.
    let at = shaft(m, 0.0, -0.09, 0.90);
    m.block_at(at.x, (at.y - 0.005, at.y + 0.036), (0.068, at.z - 0.020, at.z + 0.020), (0.074, at.z - 0.028, at.z + 0.028), ACCENT);
}

/// Nothing over the driver's head but the sky.
pub fn roofless(kind: CarKind) -> bool {
    kind == CarKind::GolfCart || kind.is_bike() || legends::make(kind).is_some_and(|m| m.open)
}

/// The middle of the steering wheel, also from the eyes. Its rim stays below what is written on the gauges.
pub fn steering(kind: CarKind) -> Vec3 {
    // A large one leans further away at the top.
    let r = wheel_radius(kind);
    v(0.0, -0.170 - r * 1.18, -0.46)
}

/// The inside of the car as the driver sees it, without anything that moves.
/// Measured from the driver's eyes, like everything else in here.
pub fn cabin(cabin: impl Into<Cabin>, paint: Rgb) -> Shape {
    let cabin = cabin.into();
    let kind = cabin.kind;
    let eye = fit(kind).eye;
    let spec = kind.spec();
    let open = roofless(kind);
    let mut m = Shape::new();
    m.indoors();
    // The dashboard runs from door to door, wherever the driver sits.
    let (w, middle) = (spec.half_width * if open { 0.8 } else { 0.9 }, -eye.x);
    // Where there is no windshield frame to hide it, it ends where the hood does.
    let front = hollow(cabin).filter(|_| open).map_or(-1.08, |h| (h.1 - eye.z).max(-1.08));
    panels::build(&mut m, cabin, paint, (middle, w, front));
    let corner = roof(cabin).map(|((w, front, _), y)| v(w, y, front));
    // A golf cart has none.
    if kind != CarKind::GolfCart && !kind.is_bike() {
        panels::doors(&mut m, cabin, paint, (middle, spec.half_width * 0.9), corner.map(|c| c - v(0.0, eye.y, eye.z)));
    }
    if !open {
        inside_mirror(&mut m, cabin);
    }
    if !open && let Some(hole) = hollow(cabin) {
        let metal = if cabin.make == Make::Usual { body(kind, paint) } else { cabin.metal() };
        panels::cowl(&mut m, cabin, &metal, hole, (eye, front));
    }
    m.add(&crate::people::rear::build(cabin, paint), Transform::from_translation(-eye));
    m
}

const INSIDE_MIRROR: Frame = (Vec2::new(0.106, 0.032), 0.022);

/// The middle of the inside mirror, as seen from the driver's eyes. It is a little on their side of the car, and far
/// enough from the windshield for what holds it.
fn mirror_at(kind: CarKind) -> Vec3 {
    if kind == CarKind::Bus {
        return v(0.35, 0.28, -0.62);
    }
    let eye = fit(kind).eye;
    v(-eye.x, kind.spec().height - 0.16 - eye.y, -0.52) * 0.85
}

/// The mirror hangs on a short arm from a pad that is glued to the windshield, behind the arm and as steep as the glass.
fn inside_mirror(m: &mut Shape, cabin: Cabin) {
    let kind = cabin.kind;
    let (eye, at) = (fit(kind).eye, mirror_at(kind));
    if kind == CarKind::Bus {
        // As in a school bus: wide, to see every row of seats, and on two arms from the ceiling.
        bodywork::housing(m, at, WIDE_MIRROR, 0.042, DARK);
        for x in [-0.12, 0.12] {
            let up = 2.465 - eye.y;
            m.bar(at + v(x, 0.030, -0.012), v(at.x + x, up, at.z - 0.030), 0.008, 8, DARK);
            m.cube(v(at.x + x, up - 0.005, at.z - 0.030), v(0.050, 0.010, 0.036), PAD);
        }
        return;
    }
    bodywork::housing(m, at, INSIDE_MIRROR, 0.042, DARK);
    let glass = fleet::windows(kind).map(|t| ((t.y.0, t.low.1), (t.y.1, t.high.1))).or_else(|| rides::windshield(cabin).map(|w| (w.0, w.1)));
    let Some((low, high)) = glass else { return };
    // How far the glass comes back with each meter up, and where that is a little above the mirror from here.
    let lean = (high.1 - low.1) / (high.0 - low.0);
    let ahead = high.1 - eye.z - (high.0 - eye.y) * lean;
    let up = (at.y + INSIDE_MIRROR.0.y) / -(at.z + 0.021) + 0.055;
    let z = ahead / (1.0 + lean * up);
    let foot = v(at.x, -z * up, z);
    let place = Transform::from_translation(foot).with_rotation(Quat::from_rotation_x(lean.atan()));
    let ring = |size: f32, z: f32| {
        let mut all: Vec<Vec3> = bodywork::outline((Vec2::new(0.030, 0.021) * size, 0.019 * size)).into_iter().map(|p| p.extend(z)).collect();
        all.push(all[0]);
        all
    };
    let mut pad = Shape::new();
    pad.indoors();
    pad.skin(&[ring(1.0, 0.0), ring(1.0, 0.006), ring(0.8, 0.010), ring(0.01, 0.010)], |_, _| Some(PAD));
    m.add(&pad, place);
    m.bar(at + v(0.0, 0.012, -0.012), place.transform_point(Vec3::Z * 0.008), 0.009, 8, DARK);
}

/// The one in the bus.
const WIDE_MIRROR: Frame = (Vec2::new(0.19, 0.055), 0.026);
const PAD: Rgb = 0x3A3158;

/// The glass of each mirror, in the car's own space: its middle, the outline around that, and which part
/// of the view behind it shows, from left (0) to right (1).
pub fn mirrors(cabin: impl Into<Cabin>) -> Vec<(Vec3, Vec<Vec2>, (f32, f32))> {
    let Cabin { kind, make, .. } = cabin.into();
    if kind == CarKind::GolfCart {
        return Vec::new();
    }
    if let Some(make) = bikes::make(kind) {
        return [(-1.0, (0.0, 0.5)), (1.0, (0.5, 1.0))].map(|(side, part)| {
            let (at, edge) = bikes::mirrors::glass(kind, make.mirror, side);
            (at, edge, part)
        }).into();
    }
    let eye = fit(kind).eye;
    let mut all = Vec::new();
    if !roofless(kind) {
        let frame = if kind == CarKind::Bus { WIDE_MIRROR } else { INSIDE_MIRROR };
        all.push((eye + mirror_at(kind) + Vec3::Z * 0.017, outline(glass_of(frame)), (0.0, 1.0)));
    }
    // The ones on the doors: their middle and size.
    let door = match kind {
        _ if matches!(make, Make::Lowrider(_)) => (crew::MIRROR + v(0.10, 0.03 + crew::LOWER, 0.046), DOOR_MIRROR),
        CarKind::Coupe => (v(0.98, 0.89, -0.294), DOOR_MIRROR),
        CarKind::Muscle => (v(1.07, 0.89, 0.036), DOOR_MIRROR),
        CarKind::Dogleg => (v(1.00, 0.93, -0.334), DOOR_MIRROR),
        CarKind::Police => (v(1.07, 0.95, -0.414), DOOR_MIRROR),
        CarKind::Pickup => (v(1.13, 1.34, -0.704), fleet::TRUCK_MIRROR),
        CarKind::Sedan | CarKind::Taxi => (v(0.94, 0.98, -0.614), DOOR_MIRROR),
        CarKind::Van => (v(1.03, 1.44, -2.034), DOOR_MIRROR),
        CarKind::IceCream => (v(1.04, 1.37, -2.234), DOOR_MIRROR),
        CarKind::Woodie => (v(0.96, 1.19, -0.504), DOOR_MIRROR),
        CarKind::Truck => (v(1.38, 2.39, 0.396 - kind.spec().half_length), CAB_MIRROR),
        CarKind::Bus => (v(1.41, 1.95, -4.844), fleet::BUS_MIRROR),
        _ => match legends::make(kind) {
            Some(make) => (make.mirror - Vec3::Z * 0.016, DOOR_MIRROR),
            None => return all,
        },
    };
    for (side, part) in [(-1.0, (0.0, 0.38)), (1.0, (0.62, 1.0))] {
        all.push((door.0 * v(side, 1.0, 1.0), outline(glass_of(door.1)), part));
    }
    all
}

/// Where the driver's elbow is, from their eyes.
pub fn elbow(side: f32) -> Vec3 {
    v(side * 0.27, -0.50, 0.02)
}

/// Turns a gauge's needle: 0 is empty and 1 is full.
pub fn gauge_angle(share: f32) -> f32 {
    2.2 - 4.4 * share.clamp(0.0, 1.0)
}

pub fn wheel_radius(kind: CarKind) -> f32 {
    match kind {
        CarKind::Bus | CarKind::Truck => 0.22,
        CarKind::IceCream | CarKind::Pickup | CarKind::Van => 0.185,
        _ => 0.165,
    }
}

/// Where each hand holds the wheel, well above the middle.
pub fn hand(kind: CarKind, side: f32) -> Vec3 {
    let r = wheel_radius(kind);
    v(side * r * 0.90, r * 0.43, 0.0)
}
