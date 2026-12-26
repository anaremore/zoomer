//! What traffic looks like, and what it is like to sit in: the taxi, and the everyday
//! cars, vans and trucks that players can take from the road.

use bevy::prelude::*;
use sim::{CarKind, Kind, studio::PROP};

use crate::{
    art::{Rgb, Shape, Surface},
    bodywork::{self, Hull, Top},
    garage::{self, Fit},
    lettering::letters,
    scene::{ACCENT, CHROME, DARK, LAMP, PAINT, TAIL, TEAL},
    settings::PLAYER_COLORS,
};

/// How much larger the golf carts of the film studio are.
pub const LARGER: f32 = 1.28;
/// Every mix of 7 paints and 3 body shapes.
pub const STYLES: u32 = 21;
/// How many different ones there are of each in the film studio.
pub const PROPS: u32 = 5;

pub const CAR_PAINTS: [Rgb; 7] = crate::scene::CAR_PAINTS;

/// Vehicles that look the same have the same number.
pub fn style(kind: Kind, color: u32) -> u32 {
    match kind {
        Kind::Taxi | Kind::Dumper | Kind::Legend(_) => 0,
        Kind::Own(_) => color,
        // Those of the film studio say so.
        _ if color >= PROP => PROP + (color - PROP) % PROPS,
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
    // So that one keeps what is on its roof when somebody takes it.
    let color = style(kind, color);
    let paint = CAR_PAINTS[color as usize % CAR_PAINTS.len()];
    let trailers = crate::scene::TRAILERS;
    if color >= PROP && let Some(it) = prop(kind, color - PROP) {
        return it;
    }
    match kind {
        Kind::Car => bodywork::saloon(paint, color % 3, color),
        Kind::Van => bodywork::van(paint, color),
        Kind::Truck => bodywork::truck(paint, trailers[color as usize % trailers.len()], color),
        Kind::Taxi => taxi(),
        Kind::Dumper => crate::quarry::machines::dumper(),
        // Made to be looked into, because their drivers want to be seen.
        Kind::Legend(car) => garage::with_front_wheels(car, garage::paint(car)),
        Kind::Own(car) => {
            let paint = own_paint(car, color);
            let mut m = garage::with_front_wheels(car, paint);
            garage::pillars(&mut m, car, paint);
            m
        }
    }
}

/// What drives around on the lot of a film studio, no bigger than what it stands for.
fn prop(kind: Kind, which: u32) -> Option<Shape> {
    const BLACK: Rgb = 0x2B2C3E;
    let star = |m: &mut Shape, x: f32, y: f32, z: f32, size: f32| {
        for side in [-1.0f32, 1.0] {
            let mut it = Shape::new();
            crate::studio::star(&mut it, Vec3::ZERO, size, 0xF0B93E);
            m.add(&it, Transform::from_xyz(side * x, y, z).with_rotation(Quat::from_rotation_y(side * std::f32::consts::FRAC_PI_2)));
        }
    };
    Some(match (kind, which) {
        // Limousines of the stars, with little flags.
        (Kind::Car, 0 | 1) => {
            let mut m = bodywork::saloon(if which == 0 { PAINT } else { BLACK }, 1, 2);
            m.lit();
            star(&mut m, 0.905, 0.62, 0.65, 0.2);
            for x in [-0.72f32, 0.72] {
                m.rod(Vec3::new(x, 0.8, -1.9), Vec3::new(x, 1.16, -1.9), 0.014, 4, CHROME);
                let (a, b, c) = (Vec3::new(x, 1.16, -1.9), Vec3::new(x, 0.98, -1.9), Vec3::new(x, 1.06, -1.6));
                m.tri(a, b, c, ACCENT).tri(a, c, b, ACCENT);
            }
            m
        }
        // For stunts: a number, stripes and a cage of cardboard.
        (Kind::Car, 2) => {
            let mut m = bodywork::saloon(0xE8792F, 0, 1);
            m.lit();
            for x in [-0.22, 0.22] {
                m.cube(Vec3::new(x, 1.44, 0.3), Vec3::new(0.16, 0.02, 1.0), PAINT);
            }
            for side in [-1.0f32, 1.0] {
                let turn = Quat::from_rotation_y(side * std::f32::consts::FRAC_PI_2);
                let mut round = Shape::new();
                round.disc(Vec3::ZERO, 0.24, PAINT);
                letters(&mut round, "7", 0.34, DARK);
                m.add(&round, Transform::from_xyz(side * 0.90, 0.62, 0.55).with_rotation(turn));
            }
            m
        }
        // One of the crew, filming whoever is behind it.
        (Kind::Car, 3) => {
            let mut m = bodywork::saloon(0x2A8C92, 1, 1);
            m.lit().rod(Vec3::new(0.0, 1.40, 0.7), Vec3::new(0.0, 1.72, 0.7), 0.07, 6, CHROME);
            m.add(&crate::studio::film_camera(), Transform::from_xyz(0.0, 1.95, 0.8).with_scale(Vec3::splat(0.7)));
            m
        }
        // A golf cart of the studio, a size up.
        (Kind::Car, _) => {
            let mut m = Shape::new();
            let cart = garage::with_front_wheels(CarKind::GolfCart, 0xF0B93E);
            m.add(&cart, Transform::from_scale(Vec3::splat(LARGER)));
            m
        }
        (Kind::Van, _) => {
            let (paint, words, line) = [
                (0xE8792F, "CATERING", "LUNCH IS A SCENE"),
                (0x6B4AA8, "WIGS & BEARDS", "NOBODY WILL KNOW"),
                (0x2A8C92, "STUDIO TOUR", "ON YOUR LEFT: PAINT"),
                (0xC8553D, "LOST PROPS", "IF FOUND, ACT NATURAL"),
                (0x4F9A5C, "FAKE PLANTS", "NEVER WATERED"),
            ][which as usize % 5];
            let mut m = bodywork::van(paint, which);
            m.lit();
            for side in [-1.0f32, 1.0] {
                let turn = Quat::from_rotation_y(side * std::f32::consts::FRAC_PI_2);
                let mut sign = Shape::new();
                sign.cube(Vec3::new(0.0, 0.0, -0.02), Vec3::new(2.9, 0.42, 0.03), PAINT);
                crate::studio::text(&mut sign, words, Vec3::Z * 0.004, 0.34, 2.7, paint);
                m.add(&sign, Transform::from_xyz(side * 0.985, 0.86, 0.45).with_rotation(turn));
            }
            let mut back = Shape::new();
            back.cube(Vec3::new(0.0, 0.0, -0.02), Vec3::new(1.5, 0.24, 0.03), PAINT);
            crate::studio::text(&mut back, line, Vec3::Z * 0.004, 0.17, 1.4, paint);
            m.add(&back, Transform::from_xyz(0.0, 1.03, 2.70));
            m
        }
        (Kind::Truck, _) => bodywork::truck(
            [0xE8792F, 0x2A8C92, 0x6B4AA8, 0xF0B93E, BLACK][which as usize % 5],
            [(PAINT, 0xC8553D), (0xF0B93E, 0x2A3A5A), (PAINT, 0x6B4AA8), (0xE8D2B0, 0x2A8C92), (PAINT, 0x4F86C2)][which as usize % 5],
            PROP + which,
        ),
        _ => return None,
    })
}

/// The same with a player in it: traffic has dark windows, but whoever took one of these
/// wants to be seen at the wheel.
pub fn driven(kind: Kind, color: u32) -> Shape {
    let it = shape(kind, color);
    if from_the_road(kind.car()) { it.opened(room(kind.car()).1, LINING) } else { it }
}

/// Takes the posts beside the windshield off a body. They are as wide as looks right from outside, and right in
/// front of the driver, who has slim ones in the cabin instead.
pub fn front_posts(kind: CarKind, body: &Shape) -> Option<(Shape, Shape)> {
    // Where the windshield begins and ends: how high, and how far ahead. Then how far out the posts are: the mirrors
    // come right after them.
    let (low, high, out) = match kind {
        CarKind::Taxi | CarKind::Sedan => ((0.875, -0.92), (1.43, -0.22), 0.826),
        CarKind::Woodie => ((1.03, -0.78), (1.70, -0.34), 0.856),
        CarKind::Van => ((1.17, -2.52), (2.26, -2.02), 0.966),
        CarKind::Truck => {
            let ahead = kind.spec().half_length - 1.2;
            ((1.73, -1.08 - ahead), (3.0, -0.66 - ahead), 1.166)
        }
        _ => return None,
    };
    Some(body.split(|p| {
        let t = (p.y - low.0) / (high.0 - low.0);
        let z = p.z - (low.1 + (high.1 - low.1) * t);
        p.y > low.0 - 0.025 && p.y < high.0 - 0.045 && (-0.06..0.20).contains(&z) && p.x.abs() > 0.45 && p.x.abs() < out
    }))
}

/// The inside of the posts and the roof.
pub const LINING: Rgb = 0x3B3156;

/// One that a player drives, when all we know is what it drives like.
pub fn body(kind: CarKind) -> Option<Shape> {
    Some(match kind {
        CarKind::Taxi => driven(Kind::Taxi, 0),
        CarKind::Woodie => woodie().opened(room(kind).1, LINING),
        CarKind::Sedan => holiday(),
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
    // A board on the boot, for those who are stuck behind it.
    let z = 1.80;
    let y = bodywork::SALOON.top(0.0, z) + 0.05;
    for x in [-0.3, 0.3] {
        m.cube(Vec3::new(x, y, z), Vec3::new(0.05, 0.14, 0.05), DARK);
    }
    m.cube(Vec3::new(0.0, y + 0.21, z), Vec3::new(1.04, 0.36, 0.06), DARK);
    m.glowing().cube(Vec3::new(0.0, y + 0.21, z + 0.02), Vec3::new(0.97, 0.29, 0.05), PAINT).lit();
    for (text, up, size) in [("FORE HIRE", 0.26, 0.15), ("WE TAKE THE LONG WAY", 0.13, 0.062)] {
        let mut words = Shape::new();
        letters(&mut words, text, size, DARK);
        m.add(&words, Transform::from_xyz(0.0, y + up, z + 0.05));
    }
    m
}

/// The everyday saloon of somebody who has packed for a week by the sea. See `cargo` for what is on the rack.
fn holiday() -> Shape {
    let mut m = driven(Kind::Car, 0);
    m.lit();
    let hull = &bodywork::SALOON;
    let high = hull.top(0.0, 1.8) + 0.045;
    for x in [-0.52, -0.26, 0.0, 0.26, 0.52] {
        m.rod(Vec3::new(x, high, 1.50), Vec3::new(x, high, 2.04), 0.013, 5, CHROME);
    }
    for z in [1.50, 2.04] {
        m.rod(Vec3::new(-0.56, high, z), Vec3::new(0.56, high, z), 0.016, 5, CHROME);
        for x in [-0.5, 0.5] {
            m.rod(Vec3::new(x, high - 0.08, z), Vec3::new(x, high, z), 0.013, 4, CHROME);
        }
    }
    // A cream roof line and lower half, as on the good ones.
    hull.panel(&mut m, (-0.90, 0.90), (0.06, 0.44), CREAM);
    // What everybody behind it gets to read.
    m.cube(Vec3::new(-0.44, 0.42, 2.235), Vec3::new(0.44, 0.10, 0.03), TEAL);
    let mut words = Shape::new();
    letters(&mut words, "OUT OF OFFICE", 0.062, PAINT);
    m.add(&words, Transform::from_xyz(-0.44, 0.42, 2.253));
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
    bodywork::mirror_from(&mut m, Vec3::new(0.76, 1.01, -0.55), Vec3::new(0.86, 1.16, -0.55), SEAFOAM);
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
