//! Models for the cars players can drive. Forward is -z and the ground is y = 0.

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    bikes, cargo, fleet, legends,
    bodywork::{self, CAB_MIRROR, DOOR_MIRROR, Frame, glass_of},
    art::{Rgb, Shape},
    people::Arms,
    rides,
    spiral::dogleg,
    scene::{ACCENT, CHROME, DARK, PAINT, TAIL, TEAL},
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
            camera: (3.9, back + 1.2),
            eye: Vec3::new(-0.42, 1.55, -1.6),
            hood: Vec3::new(0.0, 1.35, -2.55),
        },
        CarKind::Bus => Fit {
            front: (1.08, -l * 0.62, 0.5),
            exhaust: Vec3::new(0.85, 0.45, l + 0.1),
            camera: (4.7, back + 2.2),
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

/// The car and its wheels, for ones that don't need to steer.
pub fn with_front_wheels(kind: CarKind, paint: Rgb) -> Shape {
    let mut m = loaded(kind, paint);
    for (place, wheel) in turning(kind) {
        m.add(&wheel, Transform::from_translation(place));
    }
    m
}

/// The back wheels: half the distance between them, z, radius and width.
fn rear(kind: CarKind) -> (f32, f32, f32, f32) {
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
        // Theirs are part of the body.
        CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck | CarKind::Woodie => (0.0, 0.0, 0.0, 0.0),
    }
}

/// Where the tires touch the ground, across and along, with half their width as `y`: the front ones first, left before
/// right. Bikes have one of each.
pub fn treads(kind: CarKind) -> Vec<Vec3> {
    let (x, z, _) = fit(kind).front;
    if let Some(make) = bikes::make(kind) {
        return vec![v(0.0, make.slim * 0.42, z), v(0.0, make.rear.2 * 0.42, make.rear.0)];
    }
    let front = if kind == CarKind::GolfCart { 0.18 } else { 0.25 };
    // Those that come from the road have wheels that are part of the body.
    let back = if rides::from_the_road(kind) { (x, -z, 0.0, front) } else { rear(kind) };
    [(x, z, front), (back.0, back.1, back.3)].into_iter().flat_map(|(x, z, width)| [-x, x].map(|x| v(x, width * 0.46, z))).collect()
}

/// The wheels that are not part of the body, each around its own middle: the front ones
/// first, left before right. Bikes have one of each.
pub fn turning(kind: CarKind) -> Vec<(Vec3, Shape)> {
    let (x, z, radius) = fit(kind).front;
    let width = if kind == CarKind::GolfCart { 0.18 } else { 0.25 };
    let mut wheels = Vec::new();
    if rides::from_the_road(kind) {
        return wheels;
    }
    if let Some(make) = bikes::make(kind) {
        let wheel = |z: f32, radius: f32, width: f32| (v(0.0, radius, z), (make.wheel)(radius, width));
        return vec![wheel(z, radius, make.slim), wheel(make.rear.0, make.rear.1, make.rear.2)];
    }
    let special = legends::make(kind);
    for (x, z, radius, width) in [(x, z, radius, width), rear(kind)] {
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
pub fn hollow(kind: CarKind) -> Option<(f32, f32, f32)> {
    match kind {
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
    match kind {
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
    }
}

/// Half width, height, half length.
fn size(kind: CarKind) -> (f32, f32, f32) {
    let s = kind.spec();
    (s.half_width, s.height, s.half_length)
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
    for (x, z, top) in [(-0.07, -0.03, 0.98), (0.06, 0.06, 1.04), (0.02, -0.08, 0.93)] {
        m.cube(base + v(x, (0.66 + top) / 2.0, z), v(0.025, top - 0.66, 0.025), CHROME);
        m.cube(base + v(x + 0.03, top, z), v(0.12, 0.09, 0.07), DARK);
    }
}

/// Nothing over the driver's head but the sky.
pub fn roofless(kind: CarKind) -> bool {
    kind == CarKind::GolfCart || kind.is_bike() || legends::make(kind).is_some_and(|m| m.open)
}

/// Where the gauges are, measured from the driver's eyes: revs, then speed.
pub const GAUGES: [Vec3; 2] = [Vec3::new(-0.095, -0.185, -0.70), Vec3::new(0.095, -0.185, -0.70)];
/// The middle of the steering wheel, also from the eyes. Its rim stays below the gauges.
pub fn steering(kind: CarKind) -> Vec3 {
    v(0.0, -0.155 - wheel_radius(kind), -0.46)
}

/// The inside of the car as the driver sees it, without anything that moves.
/// Measured from the driver's eyes, like everything else in here.
pub fn cabin(kind: CarKind, paint: Rgb) -> Shape {
    const TOP: Rgb = 0x3B3156;
    let eye = fit(kind).eye;
    let spec = kind.spec();
    let open = roofless(kind);
    let mut m = Shape::new();
    m.indoors();
    // The dashboard runs from door to door, wherever the driver sits.
    let (w, middle) = (spec.half_width * if open { 0.8 } else { 0.9 }, -eye.x);
    m.block_at(middle, (-0.62, -0.27), (w, -1.02, -0.70), (w, -1.06, -0.66), DARK);
    // Where there is no windshield frame to hide it, it ends where the hood does.
    let front = hollow(kind).filter(|_| open).map_or(-1.08, |h| (h.1 - eye.z).max(-1.08));
    m.block_at(middle, (-0.27, -0.25), (w, front, -0.65), (w, front, -0.67), TOP);
    m.cube(v(middle, -0.33, -0.655), v(w * 1.96, 0.025, 0.02), paint);
    // Hooded gauges.
    m.block((-0.26, -0.095), (0.21, -0.98, -0.71), (0.19, -0.92, -0.69), TOP);
    for at in GAUGES {
        m.glowing().disc(at + Vec3::Z * 0.012, 0.078, CHROME).indoors();
        m.glowing().disc(at + Vec3::Z * 0.014, 0.071, 0x1B1530).indoors();
        m.glowing();
        for i in 0..9 {
            let a = gauge_angle(i as f32 / 8.0);
            let out = v(-a.sin(), a.cos(), 0.0);
            let color = if at.x < 0.0 && i >= 7 { TAIL } else { PAINT };
            m.cube(at + out * 0.058 + Vec3::Z * 0.016, v(0.009, 0.009, 0.002), color);
        }
        m.indoors();
    }
    // Radio and vents.
    m.cube(v(middle, -0.40, -0.69), v(0.34, 0.10, 0.03), TOP);
    m.glowing().cube(v(middle, -0.39, -0.672), v(0.22, 0.035, 0.005), ACCENT).indoors();
    if !open {
        for side in [-1.0, 1.0] {
            let x = middle + side * w;
            // Doors, and pillars leaning back to the roof.
            m.block_at(x, (-0.95, -0.24), (0.05, -1.05, 1.0), (0.03, -1.05, 1.0), DARK);
            m.cube(v(x - side * 0.05, -0.33, -0.2), v(0.06, 0.05, 0.7), paint);
            let up = spec.height - 0.05 - eye.y;
            m.block_at(x * 0.99, (-0.25, up), (0.045, -1.05, -0.95), (0.04, -0.48, -0.40), DARK);
        }
        m.cube(v(middle, -0.95, -0.1), v(w * 2.0, 0.05, 2.0), DARK);
        // Mirror.
        let up = spec.height - 0.16 - eye.y;
        bodywork::housing(&mut m, v(middle, up, -0.52), INSIDE_MIRROR, 0.05, DARK);
        m.rod(v(middle, up + 0.02, -0.53), v(middle, up + 0.12, -0.56), 0.010, 6, DARK);
    }
    m
}

const INSIDE_MIRROR: Frame = (Vec2::new(0.125, 0.038), 0.026);

/// The glass of each mirror, in the car's own space: its middle, its shape, and which part
/// of the view behind it shows, from left (0) to right (1).
pub fn mirrors(kind: CarKind) -> Vec<(Vec3, Frame, (f32, f32))> {
    if kind == CarKind::GolfCart {
        return Vec::new();
    }
    if let Some(make) = bikes::make(kind) {
        let glass = |side: f32, part| (make.mirror * v(side, 1.0, 1.0), (Vec2::new(0.065, 0.041), 0.002), part);
        return vec![glass(-1.0, (0.0, 0.5)), glass(1.0, (0.5, 1.0))];
    }
    let (_, h, _) = size(kind);
    let eye = fit(kind).eye;
    let mut all = Vec::new();
    if !roofless(kind) {
        all.push((v(0.0, h - 0.16, eye.z - 0.499), glass_of(INSIDE_MIRROR), (0.0, 1.0)));
    }
    // The ones on the doors: their middle and size.
    let door = match kind {
        CarKind::Coupe => (v(0.98, 0.89, -0.294), DOOR_MIRROR),
        CarKind::Muscle => (v(1.07, 0.89, 0.036), DOOR_MIRROR),
        CarKind::Dogleg => (v(1.00, 0.96, -0.334), DOOR_MIRROR),
        CarKind::Police => (v(1.07, 0.95, -0.414), DOOR_MIRROR),
        CarKind::Pickup => (v(1.13, 1.22, -0.704), fleet::TRUCK_MIRROR),
        CarKind::Sedan | CarKind::Taxi => (v(0.94, 0.98, -0.614), DOOR_MIRROR),
        CarKind::Van => (v(1.03, 1.39, -2.034), DOOR_MIRROR),
        CarKind::Woodie => (v(0.96, 1.13, -0.504), DOOR_MIRROR),
        CarKind::Truck => (v(1.38, 2.2, 0.396 - kind.spec().half_length), CAB_MIRROR),
        CarKind::Bus => (v(1.41, 1.95, -4.844), fleet::BUS_MIRROR),
        _ => match legends::make(kind) {
            Some(make) => (make.mirror - Vec3::Z * 0.016, DOOR_MIRROR),
            None => return all,
        },
    };
    for (side, part) in [(-1.0, (0.0, 0.38)), (1.0, (0.62, 1.0))] {
        all.push((door.0 * v(side, 1.0, 1.0), glass_of(door.1), part));
    }
    all
}

/// Turns a gauge's needle: 0 is empty and 1 is full.
pub fn gauge_angle(share: f32) -> f32 {
    2.2 - 4.4 * share.clamp(0.0, 1.0)
}

/// Steering wheel with the driver's hands on it, facing +z.
pub fn steering_wheel(kind: CarKind, hands: [Rgb; 2]) -> Shape {
    let r = wheel_radius(kind);
    let mut m = Shape::new();
    m.indoors();
    m.ring(Vec3::ZERO, r, 0.016, 0x1D1830);
    m.cube(Vec3::ZERO, v(0.1, 0.075, 0.03), DARK);
    m.cube(v(0.0, 0.0, 0.016), v(0.035, 0.035, 0.004), ACCENT);
    m.cube(v(0.0, -r / 2.0, -0.004), v(0.03, r, 0.012), CHROME);
    for side in [-1.0, 1.0] {
        m.cube(v(side * r / 2.0, 0.0, -0.004), v(r, 0.028, 0.012), CHROME);
        let (hand, color) = (hand(kind, side), hands[usize::from(side > 0.0)]);
        m.sphere(hand + Vec3::Z * 0.012, v(0.034, 0.045, 0.032), (5, 7), |_, _| color);
        m.cube(hand + v(-side * 0.022, 0.034, 0.024), v(0.034, 0.02, 0.022), color);
    }
    // Shows which way is up.
    m.cube(v(0.0, r, 0.0), v(0.03, 0.036, 0.036), ACCENT);
    m
}

fn wheel_radius(kind: CarKind) -> f32 {
    match kind {
        CarKind::Bus | CarKind::Truck => 0.22,
        CarKind::IceCream | CarKind::Pickup | CarKind::Van => 0.185,
        _ => 0.165,
    }
}

/// Where each hand holds the wheel, a little above the middle.
pub fn hand(kind: CarKind, side: f32) -> Vec3 {
    let r = wheel_radius(kind);
    v(side * r * 0.98, r * 0.17, 0.0)
}

/// Forearm and sleeve, reaching from the elbow at the origin to a hand at z = -1.
pub fn arm(look: Arms) -> Shape {
    let mut m = Shape::new();
    m.indoors();
    let bar = |m: &mut Shape, z: (f32, f32), r: (f32, f32), color: Rgb| {
        let ring = |r: f32, z: f32| [v(-r, -r, z), v(r, -r, z), v(r, r, z), v(-r, r, z)];
        let (near, far) = (ring(r.0, z.0), ring(r.1, z.1));
        for i in 0..4 {
            let j = (i + 1) % 4;
            m.quad(near[j], near[i], far[i], far[j], color);
        }
        m.quad(near[0], near[1], near[2], near[3], color);
    };
    bar(&mut m, (-0.5, -1.0), (0.038, 0.026), look.forearm);
    bar(&mut m, (0.1, -0.62), (0.062, 0.048), look.sleeve);
    m
}
