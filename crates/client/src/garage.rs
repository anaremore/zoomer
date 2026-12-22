//! Models for the cars players can drive. Forward is -z and the ground is y = 0.

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    bodywork,
    cargo,
    art::{Rgb, Shape},
    people::Arms,
    rides,
    scene::{ACCENT, CHROME, DARK, GLASS, LAMP, PAINT, TAIL, TEAL, add_wheels, open_car_mesh},
};

pub const TAN: Rgb = 0xC98B5A;
const WAFFLE: Rgb = 0xD9964A;
const VANILLA: Rgb = 0xFFF1D6;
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
    let (w, l) = (spec.half_width, spec.half_length);
    let back = l + 4.2;
    match kind {
        CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck => rides::fit(kind),
        CarKind::Coupe => Fit {
            front: (0.84, -l * 0.62, 0.34),
            exhaust: Vec3::new(0.42, 0.27, l + 0.1),
            camera: (2.25, back),
            eye: Vec3::new(-0.38, 1.02, 0.45),
            hood: Vec3::new(0.0, 1.08, -0.75),
        },
        CarKind::Muscle => Fit {
            front: (w - 0.05, -l * 0.62, 0.36),
            exhaust: Vec3::new(0.62, 0.27, l + 0.1),
            camera: (2.35, back),
            eye: Vec3::new(-0.4, 1.09, 0.7),
            hood: Vec3::new(0.0, 1.27, -0.55),
        },
        CarKind::Police => Fit {
            front: (w - 0.05, -l * 0.62, 0.36),
            exhaust: Vec3::new(0.62, 0.27, l + 0.1),
            camera: (2.5, back),
            eye: Vec3::new(-0.4, 1.17, 0.3),
            hood: Vec3::new(0.0, 1.18, -0.85),
        },
        CarKind::Pickup => Fit {
            front: (w - 0.05, -l * 0.62, 0.46),
            exhaust: Vec3::new(0.7, 0.4, l + 0.1),
            camera: (3.0, back + 0.3),
            eye: Vec3::new(-0.42, 1.53, 0.0),
            hood: Vec3::new(0.0, 1.45, -1.1),
        },
        CarKind::GolfCart => Fit {
            front: (w - 0.1, -0.86, 0.26),
            exhaust: Vec3::new(0.3, 0.32, l + 0.1),
            camera: (2.7, back),
            eye: Vec3::new(-0.27, 1.42, 0.12),
            hood: Vec3::new(0.0, 1.2, -0.9),
        },
        CarKind::IceCream => Fit {
            front: (w - 0.06, -l * 0.6, 0.36),
            exhaust: Vec3::new(0.7, 0.3, l + 0.1),
            camera: (3.9, back + 1.2),
            eye: Vec3::new(-0.42, 1.55, -1.6),
            hood: Vec3::new(0.0, 1.35, -2.55),
        },
        CarKind::Bus => Fit {
            front: (w - 0.08, -l * 0.62, 0.5),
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
        CarKind::Coupe => TEAL,
        CarKind::Muscle => 0x4456B0,
        CarKind::Pickup => 0xD9662F,
        CarKind::GolfCart => 0x2F9E6E,
        CarKind::IceCream => MINT,
        CarKind::Bus => ACCENT,
        CarKind::Police => 0x2B2647,
        CarKind::Taxi => ACCENT,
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

/// The wheels that are not part of the body, each around its own middle: the front ones
/// first, left before right.
pub fn turning(kind: CarKind) -> Vec<(Vec3, Shape)> {
    let (x, z, radius) = fit(kind).front;
    let mut wheels = Vec::new();
    if rides::from_the_road(kind) {
        return wheels;
    }
    for side in [-1.0, 1.0] {
        let mut wheel = Shape::new();
        if kind == CarKind::Coupe {
            wheel = bodywork::alloy(Vec3::ZERO, radius, 0.25, side);
        } else {
            wheel.wheel(Vec3::ZERO, radius, 0.26, CHROME);
        }
        wheels.push((v(side * x, radius, z), wheel));
    }
    if kind == CarKind::Coupe {
        let (x, z, radius) = bodywork::COUPE_REAR;
        for side in [-1.0, 1.0] {
            wheels.push((v(side * x, radius, z), bodywork::alloy(Vec3::ZERO, radius, 0.30, side)));
        }
    }
    wheels
}

/// The windows of the cars built on `open_car_mesh`: front and back, at the bottom and
/// at the top.
fn windows(kind: CarKind) -> ((f32, f32), (f32, f32)) {
    match kind {
        CarKind::Muscle => ((-0.25, 1.55), (0.3, 1.0)),
        CarKind::Police => ((-0.7, 1.45), (-0.15, 0.95)),
        _ => ((-0.55, 1.75), (0.05, 0.75)),
    }
}

/// The hole for the people inside: half width, front and back.
pub fn hollow(kind: CarKind) -> Option<(f32, f32, f32)> {
    let (w, _, l) = size(kind);
    match kind {
        CarKind::Coupe | CarKind::Muscle | CarKind::Police => {
            let (front, back) = windows(kind).0;
            Some((w * 0.86, front, back))
        }
        CarKind::Pickup => Some((w * 0.86, -0.92, 0.7)),
        CarKind::IceCream => Some((w * 0.88, -l + 0.2, -l + 1.5)),
        CarKind::Bus => Some((w * 0.9, -l + 0.25, l - 0.2)),
        CarKind::GolfCart | CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck => None,
    }
}

/// A body with a hole in the top for the people inside.
fn hull(m: &mut Shape, kind: CarKind, y: (f32, f32), front: (f32, f32), back: f32, paint: Rgb) {
    let (w, _, _) = size(kind);
    let Some((hole, from, to)) = hollow(kind) else { return };
    let top = w * 0.97;
    m.tub(0.0, y, (w, front.0, back), (top, front.1, back), paint);
    m.floor((-top, top), (front.1, from), y.1, paint);
    m.floor((-top, top), (to, back), y.1, paint);
    m.floor((-top, -hole), (from, to), y.1, paint);
    m.floor((hole, top), (from, to), y.1, paint);
}

/// The posts between the body and the roof, which only outside views need.
pub fn pillars(m: &mut Shape, kind: CarKind, paint: Rgb) {
    if kind == CarKind::Coupe {
        return bodywork::coupe_pillars(m, paint);
    }
    let (w, h, l) = size(kind);
    // Half width, front and back, below and above.
    let (y, low, high, color) = match kind {
        CarKind::Coupe | CarKind::Muscle | CarKind::Police => {
            let (low, high) = windows(kind);
            let y = (h * 0.6 - 0.02, h - 0.05);
            (y, (w * 0.85, low.0 + 0.04, low.1 - 0.05), (w * 0.7, high.0, high.1), paint)
        }
        CarKind::Pickup => {
            ((1.1, h - 0.06), (w * 0.86, -0.9, 0.68), (w * 0.76, -0.38, 0.6), paint)
        }
        CarKind::IceCream => {
            let y = (1.08, 1.88);
            (y, (w * 0.91, -l + 0.17, -l + 1.46), (w * 0.88, -l + 0.6, -l + 1.46), VANILLA)
        }
        CarKind::Bus => {
            ((1.43, 2.42), (w * 0.92, -l + 0.12, l - 0.1), (w * 0.9, -l + 0.32, l - 0.12), paint)
        }
        CarKind::GolfCart | CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck => return,
    };
    let thick = if kind == CarKind::Bus { 0.075 } else { 0.045 };
    for side in [-1.0, 1.0] {
        for (from, to) in [(low.1, high.1), (low.2, high.2)] {
            let ring = |x: f32, y: f32, z: f32| {
                [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
                    .map(|(a, b)| v(side * x + a * thick, y, z + b * thick * 1.3))
            };
            let (b, t) = (ring(low.0, y.0, from), ring(high.0, y.1, to));
            for i in 0..4 {
                let j = (i + 1) % 4;
                m.quad(b[i], b[j], t[j], t[i], color);
            }
        }
    }
}

/// The car with everything tied on, but without its front wheels.
pub fn loaded(kind: CarKind, paint: Rgb) -> Shape {
    let mut m = body(kind, paint);
    cargo::load(&mut m, kind);
    m
}

/// The car without its front wheels and what is tied onto it.
pub fn body(kind: CarKind, paint: Rgb) -> Shape {
    match kind {
        CarKind::Coupe => bodywork::coupe(paint),
        CarKind::Muscle => muscle(paint),
        CarKind::Pickup => pickup(paint),
        CarKind::GolfCart => golf_cart(paint),
        CarKind::IceCream => ice_cream(paint),
        CarKind::Bus => bus(paint),
        CarKind::Police => police(paint),
        CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck => rides::body(kind).unwrap_or_default(),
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

/// Head and tail lights at the four corners.
fn lights(m: &mut Shape, x: f32, front: (f32, f32), back: (f32, f32), size: Vec2) {
    m.glowing();
    for side in [-1.0, 1.0] {
        m.cube(v(side * x, front.0, front.1), v(size.x, size.y, 0.06), LAMP);
        m.cube(v(side * x, back.0, back.1), v(size.x, size.y, 0.06), TAIL);
    }
    m.lit();
}

/// Dark wheel arches, which make the wheels read from far away.
fn arches(m: &mut Shape, w: f32, zs: &[f32], radius: f32) {
    for &z in zs {
        for side in [-1.0, 1.0] {
            m.cube(v(side * (w - 0.08), radius * 1.3, z), v(0.19, radius * 1.6, radius * 2.6), DARK);
        }
    }
}

/// Long bonnet with an air scoop, short cabin and a big flat wing.
fn muscle(paint: Rgb) -> Shape {
    let (w, h, l) = size(CarKind::Muscle);
    let (low, high) = windows(CarKind::Muscle);
    let mut m = open_car_mesh((w, h, l), paint, low, high);
    let belt = h * 0.60;
    for x in [-0.32, 0.32] {
        m.cube(v(x, belt + 0.01, -1.3), v(0.3, 0.03, 2.0), PAINT);
        m.cube(v(x, h + 0.01, 0.65), v(0.3, 0.03, 0.66), PAINT);
    }
    m.block((belt, belt + 0.22), (0.24, -1.55, -0.65), (0.2, -1.4, -0.65), DARK);
    m.cube(v(0.0, belt + 0.34, l - 0.18), v(w * 1.9, 0.07, 0.42), DARK);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.7, belt + 0.17, l - 0.15), v(0.08, 0.32, 0.2), DARK);
        m.cube(v(side * (w + 0.02), 0.32, 0.0), v(0.1, 0.12, 1.8), CHROME);
        m.cube(v(side * 0.62, 0.27, l + 0.04), v(0.22, 0.14, 0.16), DARK);
    }
    add_wheels(&mut m, w + 0.06, &[l * 0.62], 0.39);
    m
}

/// Middle of the roof lights, and how far each side's lamp sits from it.
pub const SIREN: (Vec3, f32) = (Vec3::new(0.0, 1.57, 0.35), 0.36);

/// Two-tone saloon with a light bar and a push bar.
fn police(paint: Rgb) -> Shape {
    let (w, h, l) = size(CarKind::Police);
    let (low, high) = windows(CarKind::Police);
    let mut m = open_car_mesh((w, h, l), paint, low, high);
    let belt = h * 0.60;
    for side in [-1.0, 1.0] {
        // White doors with a gold badge.
        m.cube(v(side * w, belt * 0.72, 0.3), v(0.05, belt * 0.62, 1.7), PAINT);
        m.cube(v(side * (w + 0.02), belt * 0.76, 0.3), v(0.05, 0.24, 0.24), ACCENT);
        m.cube(v(side * 0.42, 0.55, -l - 0.12), v(0.1, 0.5, 0.1), DARK);
        m.cube(v(side * 0.62, 0.27, l + 0.04), v(0.18, 0.12, 0.16), DARK);
    }
    m.cube(v(0.0, 0.68, -l - 0.14), v(1.1, 0.1, 0.08), DARK);
    m.block((h - 0.02, h + 0.02), (w * 0.72, -0.1, 0.9), (w * 0.7, -0.08, 0.88), PAINT);
    // Light bar, dark until the siren is on.
    let (at, apart) = SIREN;
    m.cube(at - Vec3::Y * 0.08, v(1.3, 0.05, 0.3), CHROME);
    m.cube(at + Vec3::X * apart, v(0.56, 0.14, 0.24), 0x1F3F9E);
    m.cube(at - Vec3::X * apart, v(0.56, 0.14, 0.24), 0x8E1A2C);
    add_wheels(&mut m, w + 0.05, &[l * 0.62], 0.36);
    m
}

/// Tall truck with an open bed, roll bar and lamps on top.
fn pickup(paint: Rgb) -> Shape {
    let (w, h, l) = size(CarKind::Pickup);
    let mut m = Shape::new();
    let belt = 1.12;
    hull(&mut m, CarKind::Pickup, (0.42, belt), (-l, -l + 0.1), 0.75, paint);
    m.block((h - 0.08, h), (w * 0.82, -0.46, 0.7), (w * 0.76, -0.36, 0.62), paint);
    // Bed: floor and three walls.
    m.block((0.42, 0.72), (w, 0.75, l), (w, 0.75, l), paint);
    m.cube(v(0.0, 0.73, 1.7), v(w * 1.8, 0.04, 1.8), DARK);
    for side in [-1.0, 1.0] {
        m.cube(v(side * (w - 0.07), 0.92, (0.75 + l) / 2.0), v(0.14, 0.4, l - 0.75), paint);
        m.cube(v(side * w, 0.86, -0.1), v(0.04, 0.16, l * 1.9), PAINT);
        m.cube(v(side * 0.78, 1.45, 0.95), v(0.1, 0.75, 0.1), DARK);
        m.cube(v(side * w * 0.8, belt + 0.35, 0.0), v(0.1, 0.66, 0.1), paint);
        m.cube(v(side * (w + 0.08), belt + 0.1, -0.75), v(0.18, 0.2, 0.12), DARK);
    }
    m.cube(v(0.0, 0.92, l - 0.07), v(w * 2.0, 0.4, 0.14), paint);
    m.cube(v(0.0, 1.85, 0.95), v(1.66, 0.1, 0.1), DARK);
    for z in [-l, l] {
        m.cube(v(0.0, 0.5, z), v(w * 2.0, 0.22, 0.18), CHROME);
    }
    m.cube(v(0.0, 0.74, l + 0.01), v(0.46, 0.14, 0.05), PAINT);
    m.cube(v(0.0, 0.86, -l + 0.02), v(w * 1.1, 0.22, 0.06), DARK);
    arches(&mut m, w, &[-l * 0.62, l * 0.62], 0.46);
    lights(&mut m, w * 0.82, (0.86, -l), (0.92, l + 0.01), Vec2::new(0.26, 0.28));
    m.glowing();
    for x in [-0.51, -0.17, 0.17, 0.51] {
        m.cube(v(x, 1.98, 0.93), v(0.22, 0.16, 0.12), LAMP);
    }
    m.lit();
    add_wheels(&mut m, w + 0.06, &[l * 0.62], 0.46);
    m
}

/// Open sides and a bag of clubs on the back.
fn golf_cart(paint: Rgb) -> Shape {
    let (w, h, l) = size(CarKind::GolfCart);
    let mut m = Shape::new();
    m.block((0.26, 0.42), (w, -l + 0.1, l - 0.1), (w, -l + 0.1, l - 0.1), PAINT);
    // Nose and dashboard.
    m.block((0.42, 0.95), (w * 0.96, -l, -0.55), (w * 0.8, -0.85, -0.6), paint);
    m.cube(v(0.0, 0.34, -l), v(w * 1.9, 0.14, 0.12), DARK);
    m.cube(v(0.0, 0.34, l), v(w * 1.9, 0.14, 0.12), DARK);
    // Bench over the batteries.
    m.block((0.42, 0.7), (w * 0.96, 0.05, l - 0.12), (w * 0.94, 0.08, l - 0.15), paint);
    m.cube(v(0.0, 0.76, 0.3), v(w * 1.8, 0.12, 0.5), TAN);
    m.block((0.8, 1.2), (w * 0.9, 0.5, 0.62), (w * 0.86, 0.58, 0.68), TAN);
    for side in [-1.0, 1.0] {
        m.block_at(side * (w - 0.08), (0.9, h - 0.08), (0.03, -0.72, -0.66), (0.03, -0.48, -0.42), CHROME);
        m.cube(v(side * (w - 0.08), 1.22, 0.74), v(0.06, 1.1, 0.06), CHROME);
    }
    m.block((h - 0.1, h), (w * 1.02, -0.75, 0.98), (w * 0.92, -0.62, 0.86), PAINT);
    m.cube(v(0.0, h - 0.1, 0.1), v(w * 2.06, 0.05, 1.76), paint);
    lights(&mut m, w * 0.72, (0.66, -l + 0.06), (0.52, l - 0.08), Vec2::new(0.2, 0.13));
    add_wheels(&mut m, w, &[0.86], 0.26);
    m
}

/// A golf bag standing on `base`, with its clubs.
pub fn bag(m: &mut Shape, base: Vec3, color: Rgb) {
    m.column(base, 0.68, (0.14, 0.17), 8, color);
    m.cube(base + v(0.0, 0.3, 0.15), v(0.18, 0.3, 0.08), color);
    for (x, z, top) in [(-0.07, -0.03, 0.98), (0.06, 0.06, 1.04), (0.02, -0.08, 0.93)] {
        m.cube(base + v(x, (0.66 + top) / 2.0, z), v(0.025, top - 0.66, 0.025), CHROME);
        m.cube(base + v(x + 0.03, top, z), v(0.12, 0.09, 0.07), DARK);
    }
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
    let open = kind == CarKind::GolfCart;
    let mut m = Shape::new();
    m.indoors();
    // The dashboard runs from door to door, wherever the driver sits.
    let (w, middle) = (spec.half_width * if open { 0.8 } else { 0.9 }, -eye.x);
    m.block_at(middle, (-0.62, -0.27), (w, -1.02, -0.70), (w, -1.06, -0.66), DARK);
    m.block_at(middle, (-0.27, -0.25), (w, -1.08, -0.65), (w, -1.08, -0.67), TOP);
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
        m.cube(v(middle, up, -0.52), v(0.24, 0.075, 0.03), DARK);
        m.cube(v(middle, up, -0.503), v(0.21, 0.052, 0.004), 0x8C5F86);
    }
    m
}

/// The glass of each mirror, in the car's own space: its middle, its size, and which part
/// of the view behind it shows, from left (0) to right (1).
pub fn mirrors(kind: CarKind) -> Vec<(Vec3, Vec2, (f32, f32))> {
    if kind == CarKind::GolfCart {
        return Vec::new();
    }
    let (w, h, l) = size(kind);
    let eye = fit(kind).eye;
    let mut all = vec![(v(0.0, h - 0.16, eye.z - 0.499), Vec2::new(0.21, 0.052), (0.0, 1.0))];
    // The ones on the doors: their middle and size.
    let door = match kind {
        CarKind::Coupe => (v(0.98, 0.89, -0.278), Vec2::new(0.15, 0.09)),
        CarKind::Muscle | CarKind::Police => {
            (v(w + 0.07, h * 0.6 + 0.08, windows(kind).0.0 + 0.302), Vec2::new(0.15, 0.11))
        }
        CarKind::Pickup => (v(w + 0.08, 1.22, -0.688), Vec2::new(0.17, 0.19)),
        CarKind::Bus => (v(w + 0.16, 1.95, -l + 0.172), Vec2::new(0.19, 0.48)),
        _ => return all,
    };
    for (side, part) in [(-1.0, (0.0, 0.38)), (1.0, (0.62, 1.0))] {
        all.push((door.0 * v(side, 1.0, 1.0), door.1, part));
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

/// Mint and cream van with an awning and a giant cone on the roof.
fn ice_cream(paint: Rgb) -> Shape {
    let (w, h, l) = size(CarKind::IceCream);
    let mut m = Shape::new();
    let cab = -l + 1.5;
    hull(&mut m, CarKind::IceCream, (0.3, 1.1), (-l, -l + 0.12), l, paint);
    m.block((1.85, 2.0), (w * 0.94, -l + 0.52, cab), (w * 0.9, -l + 0.62, cab), VANILLA);
    m.block((1.1, h), (w, cab, l), (w * 0.94, cab + 0.1, l - 0.06), VANILLA);
    for side in [-1.0, 1.0] {
        // Serving hatch under a striped awning.
        m.cube(v(side * w, 1.62, 0.55), v(0.06, 0.62, 1.7), GLASS);
        for i in 0..6 {
            let z = -0.42 + i as f32 * 0.32;
            let color = if i % 2 == 0 { paint } else { PAINT };
            m.block_at(side * (w + 0.12), (1.92, 2.12), (0.18, z, z + 0.32), (0.05, z, z + 0.32), color);
        }
        m.cube(v(side * (w + 0.03), 1.28, 0.55), v(0.2, 0.05, 1.8), CHROME);
    }
    // Back doors with a picture of a lolly.
    m.cube(v(0.0, 1.7, l), v(1.2, 1.15, 0.04), PAINT);
    m.cube(v(0.0, 1.85, l + 0.03), v(0.42, 0.62, 0.04), TEAL);
    m.cube(v(0.0, 1.62, l + 0.04), v(0.42, 0.16, 0.04), VANILLA);
    m.cube(v(0.0, 1.4, l + 0.03), v(0.1, 0.3, 0.04), WAFFLE);
    // The cone. It stays below the camera, or it would hide the road ahead.
    m.column(v(0.0, h, 0.4), 0.42, (0.12, 0.32), 9, WAFFLE);
    m.sphere(v(0.0, h + 0.55, 0.4), Vec3::splat(0.38), (6, 10), |_, _| MINT);
    m.sphere(v(0.0, h + 0.95, 0.4), Vec3::splat(0.1), (4, 7), |_, _| 0xC65A3A);
    for z in [-l, l] {
        m.cube(v(0.0, 0.42, z), v(w * 1.95, 0.18, 0.14), CHROME);
    }
    m.cube(v(0.0, 0.72, l + 0.01), v(0.46, 0.14, 0.05), PAINT);
    arches(&mut m, w, &[-l * 0.6, l * 0.6], 0.36);
    lights(&mut m, w * 0.78, (0.78, -l + 0.02), (0.86, l + 0.01), Vec2::new(0.26, 0.26));
    add_wheels(&mut m, w, &[l * 0.6], 0.36);
    m
}

/// A long school-style bus with luggage on the roof.
fn bus(paint: Rgb) -> Shape {
    let (w, h, l) = size(CarKind::Bus);
    let mut m = Shape::new();
    hull(&mut m, CarKind::Bus, (0.42, 1.45), (-l, -l + 0.06), l, paint);
    m.block((2.4, h - 0.12), (w * 0.99, -l + 0.2, l), (w * 0.95, -l + 0.32, l - 0.05), paint);
    m.block((h - 0.12, h), (w * 0.93, -l + 0.36, l - 0.1), (w * 0.8, -l + 0.6, l - 0.25), PAINT);
    for side in [-1.0, 1.0] {
        for i in 0..8 {
            let z = -l + 1.35 + i as f32 * 1.2;
            m.block_at(side * w * 0.955, (1.43, 2.42), (0.07, z - 0.09, z + 0.09), (0.05, z - 0.09, z + 0.09), paint);
        }
        for y in [0.8, 1.2] {
            m.cube(v(side * w, y, 0.0), v(0.05, 0.08, l * 1.96), DARK);
        }
        m.cube(v(side * (w + 0.16), 1.95, -l + 0.12), v(0.2, 0.5, 0.1), DARK);
        m.cube(v(side * w * 0.55, 1.95, l - 0.02), v(0.1, 1.0, 0.08), paint);
        m.cube(v(side * w * 0.9, h + 0.12, 0.6), v(0.06, 0.24, 5.4), CHROME);
    }
    // Back door frame.
    m.cube(v(0.0, 1.45, l + 0.02), v(0.14, 1.7, 0.05), DARK);
    m.cube(v(0.0, 0.98, l + 0.02), v(w * 1.7, 0.1, 0.05), DARK);
    for z in [-l, l] {
        m.cube(v(0.0, 0.52, z), v(w * 2.0, 0.24, 0.2), DARK);
    }
    m.cube(v(0.0, 1.05, -l + 0.01), v(w * 1.2, 0.36, 0.08), DARK);
    m.cube(v(0.0, 0.76, l + 0.02), v(0.46, 0.14, 0.05), PAINT);
    arches(&mut m, w, &[-l * 0.62, l * 0.55], 0.5);
    lights(&mut m, w * 0.82, (0.95, -l), (1.2, l + 0.03), Vec2::new(0.3, 0.26));
    m.glowing();
    for x in [-0.95, 0.95] {
        m.cube(v(x, 2.66, l + 0.01), v(0.26, 0.2, 0.05), ACCENT);
    }
    m.lit();
    add_wheels(&mut m, w, &[l * 0.55], 0.5);
    m
}
