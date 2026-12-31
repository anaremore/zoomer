//! What traffic looks like, and what it is like to sit in: the taxi, and the everyday
//! cars, vans and trucks that players can take from the road.

use bevy::prelude::*;
use sim::{CarKind, Kind, studio::PROP};

use crate::{
    art::{Rgb, Shape, Surface},
    bodywork::{self, Hull, Top},
    cabins::{Cabin, Make},
    garage::{self, Fit},
    lettering::{Face, blocks},
    livery, plate,
    rough::crew,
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

/// The wheels of the cars in here: how far out they are, how large, and where along the car. The first pair steers, and
/// the second one is what the rules call the rear tires. A truck has more behind those.
fn axles(kind: CarKind) -> Option<(f32, f32, &'static [f32])> {
    Some(match kind {
        CarKind::Taxi | CarKind::Sedan => (0.80, 0.33, &[-1.364, 1.364]),
        CarKind::Van => (0.90, 0.36, &[-1.62, 1.62]),
        CarKind::Woodie => (0.80, 0.36, &[-1.5, 1.5]),
        CarKind::Truck => (1.11, 0.5, &[-6.3, 5.3, 6.4, 4.2, -4.1]),
        _ => return None,
    })
}

/// The most wheels that anything has.
pub const WHEELS: usize = 10;
const WIDE: f32 = 0.24;

/// Half the distance between the back wheels, z, radius and width, as in `garage::rear`.
pub fn rear(kind: CarKind) -> Option<(f32, f32, f32, f32)> {
    axles(kind).map(|(x, radius, zs)| (x, zs[1], radius, WIDE))
}

/// As `garage::turning`, for the cars in here.
pub fn turning(kind: CarKind) -> Option<Vec<(Vec3, Shape)>> {
    let (x, radius, zs) = axles(kind)?;
    let wheel = |side: f32| match kind {
        CarKind::Woodie => bodywork::steel(Vec3::ZERO, radius, WIDE, side, (CREAM, CHROME)),
        _ => bodywork::alloy(Vec3::ZERO, radius, WIDE, side),
    };
    Some(zs.iter().flat_map(|&z| [-1.0, 1.0].map(|side| (Vec3::new(side * x, radius, z), wheel(side)))).collect())
}

/// The wheels of a vehicle as it is found on the road, each around its own middle.
pub fn wheels(kind: Kind, color: u32) -> Vec<(Vec3, Shape)> {
    if kind == Kind::Dumper {
        return Vec::new();
    }
    let mut wheels = garage::turning(if is_cart(kind, color) { CarKind::GolfCart } else { kind.car() });
    if is_cart(kind, color) {
        for (at, wheel) in &mut wheels {
            let small = std::mem::take(wheel);
            wheel.add(&small, Transform::from_scale(Vec3::splat(LARGER)));
            *at *= LARGER;
        }
    }
    wheels
}

/// One of the larger golf carts of the film studio.
pub fn is_cart(kind: Kind, color: u32) -> bool {
    kind == Kind::Car && color >= PROP && style(kind, color) == PROP + 4
}

/// Puts wheels on something that will never need them to turn.
pub fn rolling(mut m: Shape, wheels: Vec<(Vec3, Shape)>) -> Shape {
    for (at, wheel) in wheels {
        m.add(&wheel, Transform::from_translation(at));
    }
    m
}

/// From how far away (m) on something in the traffic is drawn simpler, and by how much its corners may move for that. It is a
/// pixel or two on a large screen: most of the traffic is that far away, and all of it together was most of what is drawn.
pub const AFAR: [(f32, f32); 2] = [(110.0, 0.08), (350.0, 0.3)];

pub fn afar(whole: &Shape) -> [Shape; 2] {
    // The near one first, so the other has less to look at.
    let mut last = whole.clone();
    AFAR.map(|(_, apart)| {
        last = last.merged(apart).seen(apart * 0.75);
        last.clone()
    })
}

/// A whole vehicle with its wheels, as it stands on the road.
pub fn shape(kind: Kind, color: u32) -> Shape {
    rolling(bare(kind, color), crate::tires::plainly(|| wheels(kind, color)))
}

/// The paint of something in traffic, in this style.
pub fn road_paint(kind: Kind, style: u32) -> Rgb {
    let film = |all: [Rgb; PROPS as usize]| style.checked_sub(PROP).map(|which| all[which as usize % all.len()]);
    match kind {
        Kind::Car => film([PAINT, BLACK, 0xE8792F, 0x2A8C92, 0xF0B93E]),
        Kind::Van => film(TRADES.map(|t| t.0)),
        Kind::Truck => film([0xE8792F, 0x2A8C92, 0x6B4AA8, 0xF0B93E, BLACK]),
        _ => None,
    }.unwrap_or(CAR_PAINTS[style as usize % CAR_PAINTS.len()])
}

const BLACK: Rgb = 0x2B2C3E;
/// What the vans of the film studio are for.
const TRADES: [(Rgb, &str, &str); PROPS as usize] = [
    (0xE8792F, "CATERING", "LUNCH IS A SCENE"),
    (0x6B4AA8, "WIGS & BEARDS", "NOBODY WILL KNOW"),
    (0x2A8C92, "STUDIO TOUR", "ON YOUR LEFT: PAINT"),
    (0xC8553D, "LOST PROPS", "IF FOUND, ACT NATURAL"),
    (0x4F9A5C, "FAKE PLANTS", "NEVER WATERED"),
];

/// The same without its wheels.
fn bare(kind: Kind, color: u32) -> Shape {
    // So that one keeps what is on its roof when somebody takes it.
    let color = style(kind, color);
    let paint = road_paint(kind, color);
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
        Kind::Legend(car) => garage::loaded(car, garage::paint(car)),
        Kind::Own(car) => {
            let paint = own_paint(car, color);
            let mut m = garage::loaded(car, paint);
            garage::pillars(&mut m, car, paint);
            m
        }
    }
}

/// What drives around on the lot of a film studio, no bigger than what it stands for.
fn prop(kind: Kind, which: u32) -> Option<Shape> {
    let paint = road_paint(kind, PROP + which);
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
            let mut m = bodywork::saloon(paint, 1, 2);
            m.lit();
            star(&mut m, 0.905, 0.62, 0.65, 0.2);
            for x in [-0.72f32, 0.72] {
                m.bar(Vec3::new(x, 0.8, -1.9), Vec3::new(x, 1.16, -1.9), 0.014, 4, CHROME);
                let (a, b, c) = (Vec3::new(x, 1.16, -1.9), Vec3::new(x, 0.98, -1.9), Vec3::new(x, 1.06, -1.6));
                m.tri(a, b, c, ACCENT).tri(a, c, b, ACCENT);
            }
            m
        }
        // For stunts: a number, stripes and a cage of cardboard.
        (Kind::Car, 2) => {
            let mut m = bodywork::saloon(paint, 0, 1);
            m.lit();
            // On the roof, and bent where that is.
            let top = bodywork::saloon_top(0);
            let (_, front, back) = top.high;
            let bent = [(front + 0.02, -0.015), (front + 0.16, -0.002), (front + 0.384, 0.008), (back - 0.384, 0.008), (back - 0.16, -0.002), (back - 0.02, -0.015)];
            for x in [-0.22, 0.22] {
                for pair in bent.windows(2) {
                    let p = |x: f32, (z, y): (f32, f32)| Vec3::new(x, top.y.1 + y + livery::WORDS, z);
                    m.quad(p(x - 0.08, pair[1]), p(x + 0.08, pair[1]), p(x + 0.08, pair[0]), p(x - 0.08, pair[0]), PAINT);
                }
            }
            for side in [-1.0f32, 1.0] {
                let turn = Quat::from_rotation_y(side * std::f32::consts::FRAC_PI_2);
                let round = livery::roundel("7", 0.26, Face::Slab, (PAINT, DARK));
                m.add(&round, Transform::from_xyz(side * 0.90, 0.62, 0.55).with_rotation(turn));
            }
            m
        }
        // One of the crew, filming whoever is behind it.
        (Kind::Car, 3) => {
            let mut m = bodywork::saloon(paint, 1, 1);
            m.lit().bar(Vec3::new(0.0, 1.40, 0.7), Vec3::new(0.0, 1.72, 0.7), 0.07, 6, CHROME);
            m.add(&crate::studio::film_camera(), Transform::from_xyz(0.0, 1.95, 0.8).with_scale(Vec3::splat(0.7)));
            m
        }
        // A golf cart of the studio, a size up.
        (Kind::Car, _) => {
            let mut m = Shape::new();
            let cart = garage::loaded(CarKind::GolfCart, paint);
            m.add(&cart, Transform::from_scale(Vec3::splat(LARGER)));
            m
        }
        (Kind::Van, _) => {
            let (_, words, line) = TRADES[which as usize % TRADES.len()];
            let mut m = bodywork::van(paint, which);
            m.lit();
            for side in [-1.0f32, 1.0] {
                let turn = Quat::from_rotation_y(side * std::f32::consts::FRAC_PI_2);
                let mut sign = Shape::new();
                sign.cube(Vec3::new(0.0, 0.0, -0.02), Vec3::new(2.9, 0.42, 0.03), PAINT);
                crate::studio::text(&mut sign, words, Vec3::Z * 0.004, 0.34, 2.7, paint);
                m.add(&sign, Transform::from_xyz(side, 0.86, 0.45).with_rotation(turn));
            }
            let mut back = Shape::new();
            back.cube(Vec3::new(0.0, 0.0, -0.02), Vec3::new(1.5, 0.24, 0.03), PAINT);
            crate::studio::text(&mut back, line, Vec3::Z * 0.004, 0.17, 1.4, paint);
            m.add(&back, Transform::from_xyz(0.0, 1.03, 2.704));
            m
        }
        (Kind::Truck, _) => bodywork::truck(
            paint,
            [(PAINT, 0xC8553D), (0xF0B93E, 0x2A3A5A), (PAINT, 0x6B4AA8), (0xE8D2B0, 0x2A8C92), (PAINT, 0x4F86C2)][which as usize % 5],
            PROP + which,
        ),
        _ => return None,
    })
}

/// The same with a player in it: traffic has dark windows, but whoever took one of these
/// wants to be seen at the wheel. Without its wheels, which turn on their own: see `wheels`.
pub fn driven(kind: Kind, color: u32) -> Shape {
    open(kind, color, Cabin::of(kind, color, None))
}

/// The same around that cabin.
fn open(kind: Kind, color: u32, cabin: Cabin) -> Shape {
    let it = bare(kind, color);
    // Those from a garage are open already.
    let dark = from_the_road(kind.car()) && !is_cart(kind, color) && !matches!(kind, Kind::Own(_) | Kind::Legend(_));
    if dark { it.opened(room(kind.car()).1, cabin.lining()) } else { it }
}

/// How far a point is from a line between two others.
fn off(p: Vec3, (a, b): (Vec3, Vec3)) -> f32 {
    p.distance(a.lerp(b, ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0)))
}

/// Takes the posts beside the windshield off a body. They are as wide as looks right from outside, and right in
/// front of the driver, who has slim ones in the cabin instead. What is on the roof of a wagon goes with them, or its
/// end would hang in the air over the windshield. The searchlight of the police and the aerial of the pickup go right through
/// the slim ones.
pub fn front_posts(cabin: Cabin, body: &Shape) -> Option<(Shape, Shape)> {
    if !has_front_posts(cabin) {
        return None;
    }
    let light = crate::fleet::SEARCHLIGHT;
    match cabin.kind {
        CarKind::Police => return Some(body.split(|p| p.distance(light) < 0.11 || off(p, (light - Vec3::Y * 0.14, light)) < 0.016)),
        CarKind::Pickup => return Some(body.split(|p| off(p, crate::fleet::AERIAL) < 0.010)),
        _ => {}
    }
    let (low, high, out) = windshield(cabin)?;
    // Those of a lowrider have the arms of its mirrors right behind them.
    let (deep, low, high) = match cabin.make {
        Make::Lowrider(_) => (0.15, (low.0 - crew::LOWER, low.1), (high.0 - crew::LOWER, high.1)),
        _ => (0.20, low, high),
    };
    // Those of the truck go through its posts, and stay.
    let ahead = Vec3::Z * (cabin.kind.spec().half_length - 1.2);
    let arm = |p: Vec3| cabin.kind == CarKind::Truck && bodywork::CAB_ARMS.iter().any(|arm| off((p + ahead).with_x(p.x.abs()), *arm) < 0.022);
    Some(body.split(|p| {
        let t = (p.y - low.0) / (high.0 - low.0);
        let z = p.z - (low.1 + (high.1 - low.1) * t);
        cabin.make == Make::Wagon && p.y > high.0 + 0.03 || p.y > low.0 - 0.025 && p.y < high.0 - 0.045 && (-0.06..deep).contains(&z) && p.x.abs() > 0.45 && p.x.abs() < out && !arm(p)
    }))
}

/// Whether there is anything to take off. The carts of the film studio have nothing else in front.
pub fn has_front_posts(cabin: Cabin) -> bool {
    cabin.make != Make::Cart && (matches!(cabin.kind, CarKind::Police | CarKind::Pickup) || windshield(cabin).is_some())
}

/// Where the windshield begins and ends: how high, and how far ahead. Then how far out the posts are: the mirrors
/// come right after them.
pub fn windshield(cabin: impl Into<Cabin>) -> Option<((f32, f32), (f32, f32), f32)> {
    let cabin = cabin.into();
    if let Make::Lowrider(_) = cabin.make {
        return cabin.top().map(|top| ((top.y.0, top.low.1), (top.y.1, top.high.1), 0.82));
    }
    let kind = cabin.kind;
    Some(match kind {
        CarKind::Taxi | CarKind::Sedan => ((0.875, -0.92), (1.43, -0.22), 0.826),
        CarKind::Woodie => ((1.03, -0.78), (1.70, -0.34), 0.856),
        CarKind::Van => ((1.17, -2.52), (2.26, -2.02), 0.966),
        CarKind::Truck => {
            let ahead = kind.spec().half_length - 1.2;
            ((1.73, -1.08 - ahead), (3.0, -0.66 - ahead), 1.166)
        }
        _ => return None,
    })
}

/// The roof: half its width, where it begins and ends, and how high it is.
pub fn roof(cabin: impl Into<Cabin>) -> Option<((f32, f32, f32), f32)> {
    let cabin = cabin.into();
    if let Some(top) = cabin.top() {
        return Some((top.high, top.y.1));
    }
    let kind = cabin.kind;
    let (_, (y, front), _) = windshield(kind)?;
    let (w, long) = match kind {
        CarKind::Truck => (1.02, 1.76),
        CarKind::Van => (0.84, 4.54),
        CarKind::Woodie => (0.74, 2.60),
        _ => (0.64, 1.08),
    };
    Some(((w, front, front + long), y))
}

/// One that a player drives, when all we know is what it drives like.
pub fn body(kind: CarKind) -> Option<Shape> {
    Some(match kind {
        CarKind::Taxi => open(Kind::Taxi, 0, kind.into()),
        CarKind::Woodie => woodie().opened(room(kind).1, Cabin::from(kind).lining()),
        CarKind::Sedan => holiday(),
        CarKind::Van => open(Kind::Van, 0, kind.into()),
        CarKind::Truck => open(Kind::Truck, 0, kind.into()),
        _ => return None,
    })
}

/// Whether a car is one of the closed ones in here.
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
        // The doors open through them.
        for z in [-0.72, 0.34] {
            m.cube(Vec3::new(side * 0.8875, 0.65, z), Vec3::new(0.012, 0.144, 0.018), DARK);
        }
    }
    roof_light(&mut m);
    // A board on the boot, for those who are stuck behind it.
    let z = 1.80;
    let y = bodywork::SALOON.top(0.0, z) + 0.05;
    for x in [-0.3, 0.3] {
        m.cube(Vec3::new(x, y, z), Vec3::new(0.05, 0.14, 0.05), DARK);
    }
    // Round corners in a frame of chrome, and the small print on a band of its own.
    let at = |up: f32, out: f32| Transform::from_xyz(0.0, y + up, z + out);
    let mut plate = |size: (f32, f32), round: f32, up: f32, out: f32, color: Rgb, glows: bool| {
        let mut it = livery::field(size, round, color);
        if glows {
            it.lamplit(1.0);
        }
        m.add(&it, at(up, out));
    };
    plate((1.06, 0.40), 0.07, 0.215, 0.030, CHROME, false);
    plate((1.02, 0.36), 0.055, 0.215, 0.034, DARK, false);
    plate((0.98, 0.205), 0.035, 0.275, 0.038, PAINT, true);
    plate((0.98, 0.095), 0.035, 0.100, 0.038, AMBER, true);
    m.add(&livery::field((1.06, 0.40), 0.07, CHROME), Transform::from_xyz(0.0, y + 0.215, z - 0.030).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)));
    m.cube(Vec3::new(0.0, y + 0.215, z), Vec3::new(1.0, 0.34, 0.056), CHROME);
    let mut word = Shape::new();
    blocks(&mut word, Face::Slab, "FORE HIRE", 0.115 / 0.45, Vec3::NEG_Z * 0.012, (DARK, SHADE));
    let (low, high) = word.bounds();
    m.add(&word, at(0.275, 0.050).with_scale(Vec3::new((0.86 / (high.x - low.x)).min(1.0), 1.0, 1.0)));
    m.add(&livery::plain(Face::Road, "WE TAKE THE LONG WAY", 0.052, 0.86, DARK), at(0.100, 0.044));
    m
}

const AMBER: Rgb = 0xFF9A2E;
/// The edges of raised letters.
const SHADE: Rgb = 0x6B4A2A;

/// The light on the roof: a loaf of milk glass with amber ends, on two feet, with raised letters on both faces.
fn roof_light(m: &mut Shape) {
    const FOOT: f32 = 1.475;
    let z = 0.26;
    m.block((1.442, FOOT), (0.365, z - 0.12, z + 0.12), (0.350, z - 0.11, z + 0.11), CHROME);
    // Its slice from front to back: it leans in, and its shoulders are round.
    let half = [(0.106, 0.0), (0.100, 0.045), (0.086, 0.150), (0.074, 0.180), (0.048, 0.200), (0.0, 0.206)];
    let slice: Vec<(f32, f32)> = half.iter().copied().chain(half[..5].iter().rev().map(|p| (-p.0, p.1))).collect();
    let across = [(-0.350, 0.40), (-0.344, 0.72), (-0.325, 0.93), (-0.300, 1.0), (-0.262, 1.0), (0.262, 1.0), (0.300, 1.0), (0.325, 0.93), (0.344, 0.72), (0.350, 0.40)];
    let rows: Vec<Vec<Vec3>> = across.iter().rev().map(|&(x, size)| slice.iter().map(|p| Vec3::new(x, FOOT + p.1 * size, z + p.0 * size)).collect()).collect();
    let ends = across.len() - 2;
    m.glowing().skin(&rows, |i, j| {
        let top = (3..7).contains(&j);
        Some(match (i == ends / 2, top) {
            (true, false) => PAINT,
            (true, true) => 0xFFDF9A,
            (false, false) => AMBER,
            (false, true) => 0xFFBE5C,
        })
    });
    // Flat ends close it.
    for row in [&rows[0], &rows[ends + 1]] {
        let way = row[0].x.signum();
        for j in 1..row.len() - 1 {
            let (b, c) = if way > 0.0 { (row[j + 1], row[j]) } else { (row[j], row[j + 1]) };
            m.tri(row[0], b, c, AMBER);
        }
    }
    m.lit();
    // Where glass and ends meet.
    for x in [-0.262, 0.262] {
        for two in slice.windows(2) {
            let p = |s: (f32, f32)| Vec3::new(x, FOOT + s.1, z + s.0);
            m.rod(p(two[0]), p(two[1]), 0.0075, 5, CHROME);
        }
    }
    for turn in [0.0, std::f32::consts::PI] {
        let turned = Quat::from_rotation_y(turn);
        let lean = turned * Quat::from_rotation_x(-0.133);
        for (letter, x) in [("T", -0.180), ("A", -0.062), ("X", 0.068), ("I", 0.176)] {
            let mut it = Shape::new();
            blocks(&mut it, Face::Block, letter, 0.112 / 0.45, Vec3::NEG_Z * 0.016, (DARK, SHADE));
            let place = Vec3::new(0.0, FOOT + 0.098, z) + turned * Vec3::new(x, 0.0, 0.107);
            m.add(&it, Transform::from_translation(place).with_rotation(lean));
        }
    }
}

/// The everyday saloon of somebody who has packed for a week by the sea. See `cargo` for what is on the rack.
fn holiday() -> Shape {
    let mut m = open(Kind::Car, 0, CarKind::Sedan.into());
    m.lit();
    let hull = &bodywork::SALOON;
    let high = hull.top(0.0, 1.8) + 0.045;
    for x in [-0.52, -0.26, 0.0, 0.26, 0.52] {
        m.bar(Vec3::new(x, high, 1.50), Vec3::new(x, high, 2.04), 0.013, 5, CHROME);
    }
    for z in [1.50, 2.04] {
        m.bar(Vec3::new(-0.56, high, z), Vec3::new(0.56, high, z), 0.016, 5, CHROME);
        for x in [-0.5, 0.5] {
            m.bar(Vec3::new(x, high - 0.08, z), Vec3::new(x, high, z), 0.013, 4, CHROME);
        }
    }
    // A cream roof line and lower half, as on the good ones.
    hull.panel(&mut m, (-0.90, 0.90), (0.06, 0.44), CREAM);
    // What everybody behind it gets to read.
    m.cube(Vec3::new(-0.44, 0.42, 2.235), Vec3::new(0.44, 0.10, 0.03), TEAL);
    m.add(&livery::line(Face::Road, "OUT OF OFFICE", 0.056, 0.39, PAINT), Transform::from_xyz(-0.44, 0.42, 2.253));
    m
}

const CREAM: Rgb = 0xF4E6C6;
pub const SEAFOAM: Rgb = 0x7CD0C4;
const WOOD: Rgb = 0x9C5A30;
const GRAIN: Rgb = 0x8F5029;
const ASH: Rgb = 0xF0D096;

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

/// The middle of the lower rails, on the doors and at the tail, where the bumper is under them, and that of the upper one.
const LOW: (f32, f32) = (0.375, 0.545);
const HIGH: f32 = 0.955;
/// How wide the pieces of the frame are.
const THICK: f32 = 0.066;

/// A frame of pale ash around calm darker panels, one for each door and one over the back wheel. Its posts stand
/// beside the gaps of the doors and under those of the windows. Right half only.
fn coachwork(m: &mut Shape) {
    let hull = &WAGON;
    let on = |z: f32, y: f32, out: f32| Vec3::new(hull.out(y, z) + out, y, z);
    // A frame around a panel, whose pieces meet in the corners like those around a picture. Points are z and height.
    let frame = |m: &mut Shape, corners: &[Vec2]| {
        let mut path = Vec::new();
        for (i, a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            let steps = (a.distance(b) / 0.12).ceil() as usize;
            path.extend((0..steps).map(|k| a.lerp(b, k as f32 / steps as f32)));
        }
        let n = path.len();
        let edge = |i: usize, share: f32, out: f32| {
            let (before, after) = ((path[i % n] - path[(i + n - 1) % n]).normalize().perp(), (path[(i + 1) % n] - path[i % n]).normalize().perp());
            let p = path[i % n] + (before + after) / (1.0 + before.dot(after)) * share * THICK / 2.0;
            on(p.x, p.y, out)
        };
        for i in 0..n {
            for (a, b) in [((-1.0, 0.0), (-0.72, 0.034)), ((-0.72, 0.034), (0.72, 0.034)), ((0.72, 0.034), (1.0, 0.0))] {
                m.quad(edge(i, a.0, a.1), edge(i, b.0, b.1), edge(i + 1, b.0, b.1), edge(i + 1, a.0, a.1), ASH);
            }
        }
    };
    // A panel between two places, down to wherever `low` says.
    let panel = |m: &mut Shape, (from, to): (f32, f32), low: &dyn Fn(f32) -> f32| {
        let steps = ((to - from) / 0.07).ceil() as usize;
        let z = |i: usize| to + (from - to) * i as f32 / steps as f32;
        for i in 0..steps {
            for k in 0..6 {
                let p = |i: usize, k: usize| on(z(i), low(z(i)) + (HIGH - low(z(i))) * k as f32 / 6.0, 0.012);
                m.quad(p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1), WOOD);
            }
        }
    };
    let half = THICK / 2.0;
    for (from, to) in [(-0.62, 0.22), (0.22, 1.02)] {
        let (from, to) = (from + 0.008, to - 0.008);
        panel(m, (from + half, to - half), &|_| LOW.0);
        // Two long lines of grain, hardly darker.
        for (y, a, b) in [(0.56, 0.10, 0.74), (0.76, 0.30, 0.92)] {
            let z = |t: f32| from + half + (to - from - THICK) * t;
            let p = |t: f32, dy: f32| on(z(t), y + dy + (t - a) * 0.03, 0.017);
            let middle = (a + b) / 2.0;
            m.tri(p(b, 0.0), p(middle, -0.012), p(middle, 0.012), GRAIN);
            m.tri(p(a, 0.0), p(middle, 0.012), p(middle, -0.012), GRAIN);
        }
        frame(m, &[(from + half, LOW.0), (from + half, HIGH), (to - half, HIGH), (to - half, LOW.0)].map(Vec2::from));
    }
    // Over the back wheel one piece is bent like the arch, from the door to the tail.
    let (from, to) = (1.02 + 0.008 + half, 2.215);
    let (at, r) = (hull.arches[1].0, hull.arches[1].1 + 0.055 + half);
    let arch = |z: f32| hull.axle + (r * r - (z - at) * (z - at)).max(0.0).sqrt();
    panel(m, (from, to), &|z| if z < at + r { arch(z).max(LOW.1) } else { LOW.1 });
    let first = ((from - at) / r).acos();
    let last = ((LOW.1 - hull.axle) / r).asin();
    let mut around: Vec<Vec2> = (0..=16).map(|i| {
        let a = last + (first - last) * i as f32 / 16.0;
        Vec2::new(at + a.cos() * r, hull.axle + a.sin() * r)
    }).collect();
    around.extend([(from, HIGH), (to, HIGH), (to, LOW.1)].map(Vec2::from));
    frame(m, &around);
    for z in [-0.62, 0.22, 1.02] {
        hull.seam(m, z, (0.05, 1.0));
    }
}

/// The legend of the beach: an old surf wagon in cream and turquoise, with real wood
/// along its sides and little lights around the roof. The boards on top are cargo.
fn woodie() -> Shape {
    let hull = &WAGON;
    let mut m = hull.build(SEAFOAM);
    let top = Top {
        y: (1.03, 1.70),
        low: (0.84, -0.78, 2.36),
        high: (0.74, -0.34, 2.26),
        posts: &[0.02, 0.44, 0.68],
        open: false,
    };
    top.sides(&mut m, ASH);
    top.roof(&mut m, CREAM);
    m.surface(Surface::Lit);
    coachwork(&mut m);
    m.cube(hull.on_side(0.08, 0.80) + Vec3::X * 0.03, Vec3::new(0.03, 0.03, 0.15), CHROME);
    hull.band(&mut m, (0.33, 0.47), 0.08, |z| z.abs() > 2.12, CHROME);
    bodywork::mirror_from(&mut m, Vec3::new(0.84, 1.025, -0.55), Vec3::new(0.86, 1.16, -0.55), SEAFOAM);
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
        m.bar(Vec3::new(0.0, 1.80, z), Vec3::new(0.78, 1.80, z), 0.025, 5, CHROME);
        m.bar(Vec3::new(0.70, 1.692, z), Vec3::new(0.70, 1.80, z), 0.022, 4, CHROME);
    }
    m.mirrored();
    hull.underneath(&mut m, Vec3::new(0.5, 0.28, 2.49), true);
    // The tailgate is made like the sides, at the same heights.
    m.cube(Vec3::new(0.0, (LOW.1 + HIGH) / 2.0, 2.45), Vec3::new(1.30, HIGH - LOW.1, 0.03), WOOD);
    for y in [LOW.1, HIGH] {
        m.cube(Vec3::new(0.0, y, 2.461), Vec3::new(1.30 + THICK, THICK, 0.048), ASH);
    }
    for x in [-0.65, 0.65] {
        m.cube(Vec3::new(x, (LOW.1 + HIGH) / 2.0, 2.461), Vec3::new(THICK, HIGH - LOW.1 - THICK, 0.048), ASH);
    }
    plate::pocket(&mut m, plate::place(CarKind::Woodie), CHROME);
    for i in 0..7 {
        m.cube(Vec3::new(-0.42 + i as f32 * 0.14, 0.68, -2.445), Vec3::new(0.05, 0.22, 0.03), CHROME);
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
    let front = axles(kind).map_or((w, -l, 0.0), |(x, radius, zs)| (x, zs[0], radius));
    match kind {
        CarKind::Truck => Fit {
            front,
            exhaust: Vec3::new(0.86, 0.42, l + 0.1),
            camera: (6.0, back + 4.5),
            eye: Vec3::new(-0.55, 2.42, -l + 1.25),
            hood: Vec3::new(0.0, 2.1, -l - 0.15),
        },
        CarKind::Van => Fit {
            front,
            exhaust: Vec3::new(0.6, 0.3, l + 0.1),
            camera: (3.5, back + 0.9),
            eye: Vec3::new(-0.42, 1.62, -1.35),
            hood: Vec3::new(0.0, 1.4, -2.75),
        },
        CarKind::Woodie => Fit {
            front,
            exhaust: Vec3::new(0.5, 0.28, l + 0.05),
            camera: (2.8, back + 0.4),
            eye: Vec3::new(-0.38, 1.38, 0.2),
            hood: Vec3::new(0.0, 1.30, -1.05),
        },
        _ => Fit {
            front,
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
        CarKind::Woodie => (0.36, 1.03, 1.63, 0.86),
        _ => (0.3, 0.88, 1.36, 0.8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{shop::Wear, trim};

    #[test]
    fn traffic_is_simpler_from_afar() {
        for kind in [Kind::Car, Kind::Van, Kind::Truck, Kind::Taxi, Kind::Dumper] {
            for style in [0, 5] {
                let whole = shape(kind, style);
                let [near, far] = afar(&whole).map(|it| it.triangles());
                assert!(near * 3 < whole.triangles() * 2 && far * 3 < whole.triangles(), "{kind:?} {style}: {} {near} {far}", whole.triangles());
            }
        }
    }

    /// None may be part of the body as well, or there would be one that stands still inside the one that turns.
    #[test]
    fn whatever_players_drive_has_wheels_that_turn() {
        let plain = Wear::default();
        let mut all: Vec<_> = CarKind::EVERY.map(|k| (format!("{k:?}"), trim::loaded(k, garage::paint(k), plain), trim::turning(k, plain))).into();
        for (kind, color) in [(Kind::Car, 0), (Kind::Car, PROP), (Kind::Car, PROP + 4), (Kind::Van, 1), (Kind::Truck, 2), (Kind::Taxi, 0)] {
            all.push((format!("{kind:?} {color}"), driven(kind, color), wheels(kind, color)));
        }
        all.push(("lowrider".into(), crew::taken(0), crew::wheels()));
        let key = |at: [Vec3; 3]| at.map(|p| (p * 2000.0).round().as_ivec3().to_array());
        for (name, body, wheels) in all {
            assert!(wheels.len() >= 2, "{name}");
            let body: std::collections::HashSet<_> = body.faces().map(|f| key(f.at)).collect();
            for (at, wheel) in wheels {
                let twice = wheel.faces().filter(|f| body.contains(&key(f.at.map(|p| p + at)))).count();
                assert_eq!(twice, 0, "{name} has a wheel in its body at {at}");
            }
        }
    }
}
