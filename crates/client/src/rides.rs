//! What traffic looks like, and what it is like to sit in: the taxi, and the everyday
//! cars, vans and trucks that players can take from the road.

use bevy::prelude::*;
use sim::{CarKind, Kind};

use crate::{
    art::{Rgb, Shape},
    bodywork,
    garage::{self, Fit},
    lettering::letters,
    scene::{ACCENT, DARK, PAINT},
    settings::PLAYER_COLORS,
};

/// Every mix of 7 paints and 3 body shapes.
pub const STYLES: u32 = 21;

pub const CAR_PAINTS: [Rgb; 7] = crate::scene::CAR_PAINTS;

/// Vehicles that look the same have the same number.
pub fn style(kind: Kind, color: u32) -> u32 {
    match kind {
        Kind::Taxi | Kind::Legend(_) => 0,
        Kind::Own(_) => color,
        _ => color % STYLES,
    }
}

/// The paint of a player's own car. `color` is 0 for the usual one, or else the number
/// of the player's color plus one.
pub fn own_paint(kind: CarKind, color: u32) -> Rgb {
    let mine = (color as usize).checked_sub(1).and_then(|i| PLAYER_COLORS.get(i));
    mine.map_or(garage::paint(kind), |c| c.1)
}

/// A whole vehicle with its wheels, as it stands on the road.
pub fn shape(kind: Kind, color: u32) -> Shape {
    let paint = CAR_PAINTS[color as usize % CAR_PAINTS.len()];
    let trailers = crate::scene::TRAILERS;
    match kind {
        Kind::Car => bodywork::saloon(paint, color % 3, color),
        Kind::Van => bodywork::van(paint, color),
        Kind::Truck => bodywork::truck(paint, trailers[color as usize % trailers.len()], color),
        Kind::Taxi => taxi(),
        Kind::Legend(car) => {
            let mut m = garage::with_front_wheels(car, garage::paint(car));
            crate::spiral::dogleg::shut(&mut m);
            m
        }
        Kind::Own(car) => {
            let paint = own_paint(car, color);
            let mut m = garage::with_front_wheels(car, paint);
            garage::pillars(&mut m, car, paint);
            m
        }
    }
}

/// The same with a player in it: traffic has dark windows, but whoever took one of these
/// wants to be seen at the wheel.
pub fn driven(kind: Kind, color: u32) -> Shape {
    let it = shape(kind, color);
    if from_the_road(kind.car()) { it.opened(room(kind.car()).1, LINING) } else { it }
}

/// The inside of the posts and the roof.
pub const LINING: Rgb = 0x3B3156;

/// One that a player drives, when all we know is what it drives like.
pub fn body(kind: CarKind) -> Option<Shape> {
    Some(match kind {
        CarKind::Taxi => driven(Kind::Taxi, 0),
        CarKind::Sedan => driven(Kind::Car, 0),
        CarKind::Van => driven(Kind::Van, 0),
        CarKind::Truck => driven(Kind::Truck, 0),
        _ => return None,
    })
}

/// Whether a car is one of the closed ones in here, with wheels that are part of it.
pub fn from_the_road(kind: CarKind) -> bool {
    matches!(kind, CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck)
}

/// A yellow saloon with a sign on the roof and checks along the doors.
fn taxi() -> Shape {
    let mut m = bodywork::saloon(ACCENT, 0, 2);
    m.lit();
    for side in [-1.0, 1.0] {
        for i in 0..14 {
            for row in 0..2 {
                let color = if (i + row) % 2 == 0 { DARK } else { PAINT };
                let at = Vec3::new(side * 0.885, 0.615 + row as f32 * 0.07, -0.84 + i as f32 * 0.13);
                m.cube(at, Vec3::new(0.012, 0.07, 0.13), color);
            }
        }
    }
    m.block((1.43, 1.47), (0.36, 0.1, 0.42), (0.34, 0.12, 0.40), DARK);
    m.glowing().block((1.47, 1.65), (0.33, 0.14, 0.38), (0.29, 0.19, 0.33), PAINT).lit();
    for (z, turn) in [(0.365, 0.0), (0.155, std::f32::consts::PI)] {
        let mut words = Shape::new();
        letters(&mut words, "TAXI", 0.13, DARK);
        let place = Transform::from_xyz(0.0, 1.56, z).with_rotation(Quat::from_rotation_y(turn));
        m.add(&words, place);
    }
    m
}

/// The paint of what somebody drives, whoever it belonged to at first.
pub fn paint_of(world: &sim::World, ride: u32, driven: CarKind) -> Option<Rgb> {
    let v = world.traffic.vehicles.get(ride as usize)?;
    match v.kind {
        Kind::Own(car) if car == driven => Some(own_paint(car, v.color)),
        _ => None,
    }
}

pub fn fit(kind: CarKind) -> Fit {
    let spec = kind.spec();
    let (w, l) = (spec.half_width, spec.half_length);
    let back = l + 4.2;
    match kind {
        CarKind::Truck => Fit {
            front: (w - 0.14, -l + 1.2, 0.5),
            exhaust: Vec3::new(1.02, 3.6, -l + 2.6),
            camera: (6.0, back + 4.5),
            eye: Vec3::new(-0.55, 2.42, -l + 1.25),
            hood: Vec3::new(0.0, 2.1, -l - 0.15),
        },
        CarKind::Van => Fit {
            front: (0.9, -1.62, 0.36),
            exhaust: Vec3::new(0.6, 0.3, l + 0.1),
            camera: (3.5, back + 0.9),
            eye: Vec3::new(-0.42, 1.62, -1.35),
            hood: Vec3::new(0.0, 1.4, -2.75),
        },
        _ => Fit {
            front: (0.8, -1.364, 0.33),
            exhaust: Vec3::new(0.5, 0.27, l + 0.1),
            camera: (2.5, back),
            eye: Vec3::new(-0.36, 1.17, 0.12),
            hood: Vec3::new(0.0, 1.16, -0.95),
        },
    }
}

/// The floor, the bottom of the windows, the roof and the size of the people inside.
pub fn room(kind: CarKind) -> (f32, f32, f32, f32) {
    match kind {
        CarKind::Truck => (1.1, 1.74, 2.95, 1.0),
        CarKind::Van => (0.5, 1.17, 2.2, 0.92),
        _ => (0.3, 0.88, 1.38, 0.8),
    }
}

/// Where the license plate goes.
pub fn plate(kind: CarKind) -> Vec3 {
    let l = kind.spec().half_length;
    match kind {
        CarKind::Truck => Vec3::new(0.0, 1.28, l + 0.05),
        CarKind::Van => Vec3::new(0.0, 0.70, l - 0.015),
        _ => Vec3::new(0.0, 0.66, l + 0.005),
    }
}
