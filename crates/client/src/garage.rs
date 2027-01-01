//! Models for the cars players can drive. Forward is -z and the ground is y = 0.

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    bikes, cargo, fleet, legends, panels,
    bodywork::{self, CAB_MIRROR, DOOR_MIRROR, Frame, glass_of, outline},
    cabins::{Cabin, Make},
    art::{Facet, Rgb, Shape},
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

/// The car with everything tied on, but without its wheels.
pub fn loaded(kind: CarKind, paint: Rgb) -> Shape {
    let mut m = sprung(kind, paint);
    for part in bikes::unsprung(kind).into_iter().flatten() {
        m.add(&part, Transform::IDENTITY);
    }
    m
}

/// The same without what goes up and down with the wheels of a bike.
pub fn sprung(kind: CarKind, paint: Rgb) -> Shape {
    let mut m = body(kind, paint);
    if let Some(bars) = bikes::bars(kind, paint) {
        m.add(&bars, Transform::IDENTITY);
    }
    cargo::load(&mut m, kind, Wear::default());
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
    // On the coupe all of it would be under the metal but for a speck in front of the posts, and on the other flat one most.
    if let Some(mut top) = fleet::windows(kind).filter(|_| kind != CarKind::Coupe) {
        if kind == CarKind::Muscle {
            top.y.0 += 0.012;
        }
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
    // Open at the top, with a padded rim, and dark inside.
    let dark = crate::trim::mix(color, DARK, 0.45);
    let rows = [(0.0, 0.0), (0.138, 0.0), (0.142, 0.05), (0.143, 0.052), (0.158, 0.52), (0.162, 0.522), (0.163, 0.56), (0.160, 0.562), (0.164, 0.635), (0.176, 0.645), (0.180, 0.672), (0.168, 0.69), (0.152, 0.682), (0.146, 0.58), (0.0, 0.575)];
    m.lathe(base, &rows, 16, |i| match i { 0..=2 | 5..=6 => dark, 9..=11 => PAINT, 12.. => bodywork::SEAL, _ => color });
    // The bars that keep the clubs apart.
    m.cube(base + v(0.0, 0.668, 0.012), v(0.30, 0.016, 0.014), dark);
    m.cube(base + v(-0.012, 0.668, -0.07), v(0.014, 0.016, 0.15), dark);
    // Two pockets with flaps, one for balls.
    for (y, half) in [(0.335, v(0.092, 0.100, 0.055)), (0.120, v(0.080, 0.062, 0.050))] {
        crate::fleet::soft(m, base + v(0.0, y, 0.148), half, 0.045, color);
        m.cube(base + v(0.0, y + half.y * 0.42, 0.148 + half.z), v(half.x * 1.6, 0.010, 0.006), dark);
        m.cube(base + v(0.0, y + half.y * 0.42 - 0.014, 0.151 + half.z), v(0.020, 0.024, 0.008), PAINT);
    }
    // The strap for whoever has to carry it.
    let strap: Vec<Vec3> = (0..=8).map(|i| {
        let t = i as f32 / 8.0;
        base + v(-0.150 - (t * std::f32::consts::PI).sin() * 0.052, 0.17 + 0.37 * t, 0.03)
    }).collect();
    for pair in strap.windows(2) {
        m.bar(pair[0], pair[1], 0.013, 6, dark);
    }
    // They stand on their grips, so what usually touches the grass is on top.
    let shaft = |m: &mut Shape, x: f32, z: f32, top: f32| {
        m.rod(base + v(x, 0.57, z), base + v(x, top, z), 0.011, 7, CHROME);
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

/// How far the wheel lies down that its driver sees.
pub const TILT: f32 = 0.38;

/// The middle of the steering wheel, also from the eyes. Its rim stays below what is written on the gauges.
pub fn steering(kind: CarKind) -> Vec3 {
    // A large one leans further away at the top.
    let r = wheel_radius(kind);
    v(0.0, -0.170 - r * 1.18, -0.46)
}

/// A place on the column behind it, in the car's own space.
pub fn column(kind: CarKind, far: f32) -> Vec3 {
    fit(kind).eye + steering(kind) + Quat::from_rotation_x(-TILT) * v(0.0, 0.0, -far)
}

/// The inside of the car as the driver sees it, without anything that moves.
/// Measured from the driver's eyes, like everything else in here. Their seat gives way under the `driver`.
pub fn cabin(cabin: impl Into<Cabin>, paint: Rgb, driver: &seat::Weight) -> Shape {
    built(cabin.into(), paint, true, driver).0
}

/// Where a round body is slimmer than the hole on top of it: lines (x, y) up its right side, and nothing may be further out.
fn slim(kind: CarKind) -> &'static [((f32, f32), (f32, f32))] {
    match kind {
        CarKind::Albatross => &[((0.33, 0.17), (0.38, 0.235))],
        CarKind::Bogetta => &[((0.13, 0.18), (0.275, 0.24)), ((0.275, 0.585), (0.235, 0.645))],
        _ => &[],
    }
}

/// The same for those who look in from outside, in the car's own space: without what the body has there anyway, and all
/// of it inside that body.
#[cfg(test)]
pub fn looked_into(cabin: Cabin, paint: Rgb, driver: &seat::Weight) -> Shape {
    let (mut m, doors) = looked_into_by_doors(cabin, paint, driver, true);
    m.add(&doors, Transform::IDENTITY);
    m
}

/// The same with the inner sides of the doors on their own, as doors open. Only what is `parked` has its needles in there,
/// at rest: those of the others move, see `seat::spawn_moving`.
pub fn looked_into_by_doors(cabin: Cabin, paint: Rgb, driver: &seat::Weight, parked: bool) -> (Shape, Shape) {
    let kind = cabin.kind;
    let (inside, dashboard) = built(cabin, paint, false, driver);
    // The slim ones end higher over the road than their floor would be.
    let under = hollow(cabin).map_or(0.0, |(w, front, back)| {
        cabin.metal().faces().flat_map(|f| f.at).filter(|p| p.x.abs() < w - 0.0035 + 0.1 && (front..back).contains(&p.z)).map(|p| p.y).fold(f32::MAX, f32::min) + 0.012
    });
    // Skirts hang lower than that, and so does what is bolted below the floor.
    let hull = match kind {
        _ if matches!(cabin.make, Make::Crew | Make::Lowrider(_)) => None,
        CarKind::Taxi | CarKind::Sedan => Some(&bodywork::SALOON),
        CarKind::Van => Some(&bodywork::VAN),
        CarKind::Woodie => Some(&rides::WAGON),
        CarKind::ShotCaller => Some(&legends::caller::HULL),
        _ => fleet::hull(kind),
    };
    let under = under.max(hull.map_or(0.0, |h| h.sill + 0.022));
    let mut m = within_the_metal(cabin, &inside, dashboard, under);
    // Where a hood ends at the windshield, a needle does, too.
    let eye = fit(kind).eye;
    let planes = panes(cabin, kind.spec().half_width).planes(-eye.x);
    for gauge in panels::gauges(cabin).into_iter().filter(|_| parked) {
        let mut it = Shape::new();
        it.add(&panels::needle(&gauge), panels::shown(cabin) * gauge.shows(0.0));
        let mut all: Vec<_> = it.take(|_| true);
        for (way, out) in &planes {
            all = kept(all, *way, *out);
        }
        let mut it = Shape::new();
        all.iter().for_each(|f| it.put(f));
        m.add(&it, Transform::from_translation(eye));
    }
    (m, within_the_metal(cabin, &door_cards(cabin, paint, false), 0, under))
}

/// What of these fits into the body, where the first corners are those of the dashboard and `under` is as low as it goes.
/// Without a dashboard it is the doors.
fn within_the_metal(cabin: Cabin, inside: &Shape, dashboard: usize, under: f32) -> Shape {
    let kind = cabin.kind;
    let (eye, open) = (fit(kind).eye, roofless(kind));
    let mut m = Shape::new();
    // Where the dashboard of an open one touches the metal, the metal is on top.
    m.add(inside, Transform::from_translation(eye - if open { Vec3::Y * 0.006 } else { Vec3::ZERO }));
    if let Some((w, front, back)) = hollow(cabin) {
        let (w, belt) = (w - 0.0035, crate::people::seat::over_the_side(kind) - 0.007);
        let ceiling = roof(cabin).map_or(f32::MAX, |r| r.1 - 0.2);
        let all: Vec<_> = m.take(|_| true);
        // What holds the mirror at the windshield would come out over the roof.
        let top = roof(cabin).map_or(f32::MAX, |r| r.1 - 0.03);
        for (i, it) in all.into_iter().enumerate() {
            // Nobody sees these but from under the car.
            if it.way().y < -0.9 && it.at.iter().all(|p| p.y < belt - 0.05) {
                continue;
            }
            // The dashboard has its shape already. Only what is lower than the doors has to be between them, too.
            if i * 3 < dashboard {
                let (mut over, mut below) = (Vec::new(), Vec::new());
                it.cut(Vec3::Y, belt - 0.009, &mut over, &mut below);
                for (way, out) in [(Vec3::X, -w), (Vec3::NEG_X, -w), (Vec3::Y, under)] {
                    below = kept(below, way, out);
                }
                over.iter().chain(&below).for_each(|f| m.put(f));
                continue;
            }
            let mut left = vec![it];
            for &((x0, y0), (x1, y1)) in slim(kind) {
                for side in [-1.0, 1.0] {
                    let way = v(side * (y0 - y1), x1 - x0, 0.0).normalize();
                    left = kept(left, way, way.dot(v(side * x0, y0, 0.0)));
                }
            }
            let ends = [(Vec3::NEG_Y, -top), (Vec3::X, -w), (Vec3::NEG_X, -w), (Vec3::Y, under), (Vec3::Z, front + 0.0035), (Vec3::NEG_Z, -back + 0.0035)];
            for (way, out) in ends {
                left = kept(left, way, out);
            }
            // Next to the doors nothing but the ceiling is higher than they are.
            if it.at.iter().any(|p| p.y > belt) && it.at.iter().all(|p| p.y < ceiling) {
                for side in [Vec3::X, Vec3::NEG_X] {
                    let (mut near, mut rest) = (Vec::new(), Vec::new());
                    // The knob on a door would hang in the window without the door.
                    let beside = if dashboard == 0 { f32::MIN } else { w - 0.055 };
                    left.iter().for_each(|f| f.cut(side, beside, &mut near, &mut rest));
                    rest.extend(kept(near, Vec3::NEG_Y, -belt));
                    left = rest;
                }
            }
            left.iter().for_each(|f| m.put(f));
        }
    }
    // The front wheels turn in there.
    let (_, z, axle) = fit(kind).front;
    if !kind.is_bike() {
        let (x, radius) = (kind.spec().half_width * 0.47, axle * 1.22 + 0.01);
        let mut all: Vec<_> = m.take(|_| true);
        for side in [-1.0, 1.0] {
            let mut within = all;
            all = Vec::new();
            let round = (0..=8).map(|i| Vec2::from_angle(i as f32 / 8.0 * std::f32::consts::PI)).map(|a| (v(0.0, a.y, a.x), a.x * z + a.y * axle + radius));
            for (way, out) in round.chain([(v(-side, 0.0, 0.0), -x)]) {
                let mut rest = Vec::new();
                within.iter().for_each(|f| f.cut(way, out, &mut all, &mut rest));
                within = rest;
            }
        }
        all.iter().for_each(|f| m.put(f));
    }
    m
}

/// The windshield and the posts at the ends of a dashboard, as seen from the driver's eyes. Each is a line: where it is at
/// the height of the eyes, and how that changes with each meter up.
pub struct Panes {
    glass: Option<(f32, f32)>,
    /// How much further back the glass is with each meter to the side.
    bent: f32,
    ends: Option<(f32, f32)>,
    /// How much the corners between them are rounded.
    pub round: f32,
    /// How high the body is there.
    pub belt: f32,
}

impl Panes {
    /// How far ahead there is room at that height.
    pub fn ahead(&self, y: f32) -> f32 {
        self.glass.map_or(f32::MIN, |(at, lean)| at + lean * y)
    }

    /// Half the width there is at that height.
    pub fn wide(&self, y: f32) -> f32 {
        self.ends.map_or(f32::MAX, |(at, lean)| at + lean * y)
    }

    pub fn has_ends(&self) -> bool {
        self.ends.is_some()
    }

    /// The same as planes, with their front to the room.
    fn planes(&self, middle: f32) -> Vec<(Vec3, f32)> {
        let mut all = Vec::new();
        let mut put = |way: Vec3, out: f32| all.push((way.normalize(), out / way.length()));
        if let Some((at, lean)) = self.glass {
            for side in [-1.0, 1.0] {
                put(v(-side * self.bent, -lean, 1.0), at - side * self.bent * middle);
            }
        }
        for side in [-1.0, 1.0] {
            let Some((wide, narrower)) = self.ends else { continue };
            put(v(-side, narrower, 0.0), -wide - side * middle);
            if let Some((at, lean)) = self.glass {
                put(v(-side, narrower - lean, 1.0), self.round - wide + at - side * middle);
            }
        }
        all
    }
}

/// The same as others see it from outside.
#[cfg(test)]
pub fn glass(cabin: Cabin) -> Panes {
    panes(cabin, cabin.kind.spec().half_width)
}

/// `w` is half as wide as the dashboard of an open one with doors.
fn panes(cabin: Cabin, w: f32) -> Panes {
    let kind = cabin.kind;
    let eye = fit(kind).eye;
    let line = |(y0, a): (f32, f32), (y1, b): (f32, f32)| {
        let lean = (b - a) / (y1 - y0);
        Some((a + (eye.y - y0) * lean, lean))
    };
    // Into the posts, but not out of them, and behind the glass.
    // That of the coupe stands behind the end of the hood, and one could look through in between from beside it.
    let glass_at = if kind == CarKind::Coupe { -0.012 } else { 0.006 };
    const POST: f32 = 0.022;
    if let Some(top) = cabin.top().or_else(|| fleet::windows(kind)) {
        let (y, low, high) = (bodywork::Top::ends(top.y), top.low, top.high);
        return Panes {
            glass: line((y.0, low.1 + glass_at - eye.z), (y.1, high.1 + glass_at - eye.z)),
            ends: line((y.0, low.0 - POST), (y.1, high.0 - POST)),
            bent: 0.0,
            round: 0.094,
            belt: top.y.0 - eye.y,
        };
    }
    if let (Some(((y0, z0), (y1, z1), out)), Some(((high, _, _), _))) = (rides::windshield(cabin), roof(cabin)) {
        let y = bodywork::Top::ends((y0, y1));
        return Panes {
            glass: line((y.0, z0 + glass_at - eye.z), (y.1, z1 + glass_at - eye.z)),
            ends: line((y.0, out - 2.0 * POST), (y.1, high - POST)),
            bent: 0.0,
            round: 0.08,
            belt: y0 - eye.y,
        };
    }
    match kind {
        CarKind::GolfCart => Panes { glass: Some((-0.80, 0.0)), ends: Some((w, 0.0)), bent: 0.0, round: 0.0, belt: panels::DECK },
        CarKind::ShotCaller => {
            let (at, way) = legends::SCREEN;
            let lean = -way.y / way.z;
            Panes { glass: Some((at.z + glass_at - eye.z + (eye.y - at.y) * lean, lean)), ends: None, bent: 0.09, round: 0.0, belt: panels::DECK }
        }
        _ => Panes { glass: None, ends: hollow(cabin).map(|h| (h.0 + 0.008, 0.0)), bent: 0.0, round: 0.0, belt: panels::DECK },
    }
}

/// What of these is in front of a plane.
fn kept(from: Vec<Facet>, way: Vec3, out: f32) -> Vec<Facet> {
    let (mut front, mut back) = (Vec::new(), Vec::new());
    from.iter().for_each(|f| f.cut(way, out, &mut front, &mut back));
    front
}

/// The inner sides of the doors, and the posts for whoever sits `within`.
fn door_cards(cabin: Cabin, paint: Rgb, within: bool) -> Shape {
    let kind = cabin.kind;
    let eye = fit(kind).eye;
    let corner = roof(cabin).filter(|_| within).map(|((w, front, _), y)| v(w, y, front));
    let mut m = Shape::new();
    m.indoors();
    // A golf cart has none.
    if kind != CarKind::GolfCart && !kind.is_bike() {
        panels::doors(&mut m, cabin, paint, (-eye.x, kind.spec().half_width * 0.9), within, corner.map(|c| c - v(0.0, eye.y, eye.z)));
    }
    m
}

/// `within`: for whoever sits in there. Those who don't get the doors on their own. Also how many corners are those of the
/// dashboard.
fn built(cabin: Cabin, paint: Rgb, within: bool, driver: &seat::Weight) -> (Shape, usize) {
    let kind = cabin.kind;
    let eye = fit(kind).eye;
    let spec = kind.spec();
    let open = roofless(kind);
    let mut m = Shape::new();
    m.indoors();
    // The dashboard runs from door to door, wherever the driver sits.
    let (w, middle) = (spec.half_width * if open { 0.8 } else { 0.9 }, -eye.x);
    // Where there is no windshield frame to hide it, it ends where the hood does. So it does in the muscle car, whose
    // hood is lower than it at the sides.
    let flat = within && kind == CarKind::Muscle;
    let front = hollow(cabin).filter(|_| open || flat).map_or(-1.08, |h| (h.1 - eye.z - if open { 0.0 } else { 0.004 }).max(-1.08));
    if within {
        panels::build(&mut m, cabin, paint, (middle, w, front), Transform::IDENTITY);
        let wide = panels::reach(cabin, spec.half_width * 0.9);
        let mut all: Vec<_> = m.take(|_| true);
        for side in [-1.0, 1.0] {
            all = kept(all, Vec3::X * -side, -wide - side * middle);
        }
        all.iter().for_each(|f| m.put(f));
    } else {
        // From outside it has to fill the room between the windshield and the posts, and not more.
        let panes = panes(cabin, w);
        let front = if open { front } else { panes.ahead(panels::DECK).max(panes.ahead(panes.belt)) };
        panels::build(&mut m, cabin, paint, (middle, if panes.has_ends() { panes.wide(panes.belt.min(panels::DECK)) } else { w }, front), panels::shown(cabin));
        panels::closed(&mut m, cabin, middle, &panes);
        let mut all: Vec<_> = m.take(|_| true);
        for (way, out) in panes.planes(middle) {
            all = kept(all, way, out);
        }
        all.iter().for_each(|f| m.put(f));
        panels::boxed(&mut m, cabin, paint, &panes);
    }
    if within && !kind.is_bike() {
        // Others see the wheel somewhere else, see `seat`.
        m.rod(column(kind, 0.02) - eye, column(kind, 0.09) - eye, 0.024, 12, crate::scene::DARK);
    }
    let dashboard = m.count();
    if within {
        m.add(&door_cards(cabin, paint, true), Transform::IDENTITY);
    }
    // That of the ice cream van would hang over its roof.
    if !open && (within || kind != CarKind::IceCream) {
        inside_mirror(&mut m, cabin, within);
    }
    if !open && within && let Some(hole) = hollow(cabin) {
        let metal = if cabin.make == Make::Usual { body(kind, paint) } else { cabin.metal() };
        // Without the posts of the body, which are not there for them.
        let metal = rides::front_posts(cabin, &metal).map_or(metal, |parts| parts.1);
        panels::cowl(&mut m, cabin, &metal, hole, (eye, front));
    }
    m.add(&crate::people::rear::build(cabin, paint, within, driver), Transform::from_translation(-eye));
    (m, dashboard)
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
/// From outside nobody sees that glass, and it would hang in the air. For them the arm comes from the front of the roof.
fn inside_mirror(m: &mut Shape, cabin: Cabin, within: bool) {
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
    if let Some(((_, front, _), high)) = roof(cabin).filter(|_| !within) {
        m.bar(at + v(0.0, 0.012, -0.012), v(at.x, high - 0.045 - eye.y, front + 0.03 - eye.z), 0.009, 8, DARK);
        return;
    }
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
