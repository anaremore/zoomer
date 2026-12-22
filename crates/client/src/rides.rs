//! What traffic looks like, and what it is like to sit in: the taxi, and the everyday
//! cars, vans and trucks that players can take from the road.

use bevy::prelude::*;
use sim::{CarKind, Kind};

use crate::{
    art::{Rgb, Shape, Surface},
    bodywork::{self, Hull, Top},
    garage::{self, Fit},
    lettering::letters,
    scene::{ACCENT, CHROME, DARK, LAMP, PAINT, TAIL},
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
        Kind::Legend(CarKind::Woodie) => {
            let mut m = woodie();
            crate::cargo::load(&mut m, CarKind::Woodie);
            m
        }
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
        CarKind::Woodie => woodie().opened(room(kind).1, LINING),
        CarKind::Sedan => driven(Kind::Car, 0),
        CarKind::Van => driven(Kind::Van, 0),
        CarKind::Truck => driven(Kind::Truck, 0),
        _ => return None,
    })
}

/// Whether a car is one of the closed ones in here, with wheels that are part of it.
pub fn from_the_road(kind: CarKind) -> bool {
    matches!(kind, CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck | CarKind::Woodie)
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

const CREAM: Rgb = 0xF4E6C6;
pub const SEAFOAM: Rgb = 0x7CD0C4;
const WOOD: Rgb = 0xB8743E;
const WOOD_DARK: Rgb = 0x9C5E31;
const ASH: Rgb = 0xEBC68C;

pub const WAGON: Hull = Hull {
    half: (0.93, 2.44),
    sill: 0.27,
    belt: &[(-2.44, 0.78), (-2.2, 0.93), (-1.0, 1.02), (0.0, 1.03), (2.44, 1.03)],
    crown: 0.05,
    corners: (0.34, 0.16),
    arches: [(-1.5, 0.42), (1.5, 0.42)],
    axle: 0.36,
    flare: 0.035,
    hole: Some((0.76, -0.62, 2.2)),
    bed: None,
};

/// The legend of the beach: an old surf wagon in cream and turquoise, with real wood
/// along its sides and little lights around the roof. The boards on top are cargo.
fn woodie() -> Shape {
    let hull = &WAGON;
    let mut m = hull.build(SEAFOAM);
    let top = Top {
        y: (1.03, 1.70),
        low: (0.84, -0.78, 2.36),
        high: (0.74, -0.34, 2.26),
        posts: &[0.02, 0.36, 0.68],
        open: false,
    };
    top.sides(&mut m, ASH);
    top.roof(&mut m, CREAM);
    m.surface(Surface::Lit);
    let on = |z: f32, t: f32| hull.on_side(z, t) + Vec3::X * 0.016;
    // Around the back wheel, not across it.
    for (from, to, low) in [(-0.62, 0.22, 0.10), (0.22, 1.02, 0.10), (1.02, 1.98, 0.74), (1.98, 2.24, 0.10)] {
        let steps = 5;
        for i in 0..steps {
            let z = |i: i32| to + (from - to) * i as f32 / steps as f32;
            let q = |i: i32, t: f32| on(z(i), t);
            let color = if i % 2 == 0 { WOOD } else { WOOD_DARK };
            for k in 0..8 {
                let (a, b) = (low + (0.93 - low) * k as f32 / 8.0, low + (0.93 - low) * (k + 1) as f32 / 8.0);
                m.quad(q(i, a), q(i + 1, a), q(i + 1, b), q(i, b), color);
            }
        }
        for z in [from, to] {
            m.rod(on(z, low), on(z, 0.94), 0.026, 5, ASH);
        }
        for t in [low, 0.94] {
            m.rod(on(from, t), on(to, t), 0.026, 5, ASH);
        }
    }
    m.cube(hull.on_side(0.08, 0.84) + Vec3::X * 0.03, Vec3::new(0.03, 0.03, 0.15), CHROME);
    hull.band(&mut m, (0.33, 0.47), 0.08, |z| z.abs() > 2.12, CHROME);
    bodywork::mirror(&mut m, Vec3::new(0.86, 1.10, -0.55), SEAFOAM);
    // Big round eyes, and small round lights at the back.
    m.surface(Surface::Lit);
    bodywork::lamp(&mut m, Vec3::new(0.62, 0.70, -2.43), 0.15, true, LAMP);
    m.lit();
    bodywork::lamp(&mut m, Vec3::new(0.76, 0.66, 2.45), 0.075, false, TAIL);
    m.lit();
    // A string of lights under the gutter. This is what gives it away from afar.
    for i in 0..9 {
        let z = -0.30 + i as f32 * 0.31;
        m.glowing().sphere(Vec3::new(0.775, 1.63, z), Vec3::splat(0.042), (4, 6), |_, _| if i % 2 == 0 { ACCENT } else { 0x8FF5E6 }).lit();
    }
    // The rack.
    for z in [-0.05, 1.0, 2.0] {
        m.rod(Vec3::new(0.0, 1.80, z), Vec3::new(0.78, 1.80, z), 0.025, 5, CHROME);
        m.rod(Vec3::new(0.72, 1.66, z), Vec3::new(0.72, 1.80, z), 0.022, 4, CHROME);
    }
    m.mirrored();
    // The tailgate is wood as well.
    m.cube(Vec3::new(0.0, 0.78, 2.45), Vec3::new(1.24, 0.40, 0.03), WOOD);
    for y in [0.58, 0.98] {
        m.cube(Vec3::new(0.0, y, 2.46), Vec3::new(1.30, 0.05, 0.04), ASH);
    }
    for i in 0..7 {
        m.cube(Vec3::new(-0.42 + i as f32 * 0.14, 0.68, -2.445), Vec3::new(0.05, 0.22, 0.03), CHROME);
    }
    for z in [-1.5, 1.5] {
        for side in [-1.0, 1.0] {
            m.add(&bodywork::steel(Vec3::ZERO, 0.36, 0.24, side, (CREAM, CHROME)), Transform::from_xyz(side * 0.80, 0.36, z));
        }
    }
    bodywork::grounded(&mut m, 0.9, 2.42);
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
        CarKind::Woodie => Fit {
            front: (0.8, -1.5, 0.36),
            exhaust: Vec3::new(0.5, 0.28, l + 0.05),
            camera: (2.8, back + 0.4),
            eye: Vec3::new(-0.38, 1.38, 0.2),
            hood: Vec3::new(0.0, 1.30, -1.05),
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
        CarKind::Woodie => (0.36, 1.03, 1.66, 0.86),
        _ => (0.3, 0.88, 1.38, 0.8),
    }
}

/// Where the license plate goes.
pub fn plate(kind: CarKind) -> Vec3 {
    let l = kind.spec().half_length;
    match kind {
        CarKind::Truck => Vec3::new(0.0, 1.28, l + 0.05),
        CarKind::Van => Vec3::new(0.0, 0.70, l - 0.015),
        CarKind::Woodie => Vec3::new(0.0, 0.78, l + 0.0),
        _ => Vec3::new(0.0, 0.66, l + 0.005),
    }
}
