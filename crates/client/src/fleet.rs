//! The bodies of the players' cars other than the coupe, made of the parts in `bodywork`.

use bevy::prelude::*;
use sim::{CarKind, Part};
use std::f32::consts::PI;

use crate::{
    art::{Rgb, Shape, Surface, scatter},
    cart,
    bodywork::{Frame, Hull, IRON, RUBBER, SEAL, Top, housing, lamp, mirror, mirror_from, v},
    garage::{SIREN, TAN},
    lettering::{Face, pressed},
    livery::{self, ink},
    plate,
    spiral::dogleg,
    scene::{ACCENT, CHROME, DARK, GLASS, LAMP, PAINT, TAIL, TEAL},
    trim::mix,
};

const WAFFLE: Rgb = 0xD9964A;
const VANILLA: Rgb = 0xFFF1D6;
const AMBER: Rgb = 0xFFB040;
const CHERRY: Rgb = 0xC65A3A;
/// Dark enough to be read on cream and on mint.
const BERRY: Rgb = 0x9C2F3E;

/// The lower half of a car, except the golf cart, which hardly has one.
pub fn hull(kind: CarKind) -> Option<&'static Hull> {
    match kind {
        CarKind::Coupe => Some(&crate::bodywork::COUPE),
        CarKind::Muscle => Some(&MUSCLE),
        CarKind::Pickup => Some(&PICKUP),
        CarKind::GolfCart | CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck | CarKind::Woodie => None,
        CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike => None,
        CarKind::IceCream => Some(&ICE_CREAM),
        CarKind::Bus => Some(&BUS),
        CarKind::Police => Some(&POLICE),
        CarKind::Dogleg => Some(&dogleg::HULL),
        // These know themselves how they are made.
        CarKind::Albatross | CarKind::Bogetta | CarKind::ShotCaller => None,
    }
}

// --------------------------------------------------------------------- Parts

pub const TRUCK_MIRROR: Frame = (Vec2::new(0.10, 0.11), 0.04);
pub const BUS_MIRROR: Frame = (Vec2::new(0.11, 0.25), 0.05);

/// A box with round corners from above and soft edges on top.
pub fn soft(m: &mut Shape, center: Vec3, half: Vec3, radius: f32, color: Rgb) {
    let mut it = Shape::new();
    let edge = (half.y * 0.5).min(0.05);
    let ring = |inset: f32, y: f32| {
        Top::ring((half.x - inset, -half.z + inset, half.z - inset), y, (radius - inset * 0.5).max(0.01))
    };
    let point = |y: f32| Top::ridge((-half.z * 0.5, half.z * 0.5), y);
    let h = half.y;
    it.skin(
        &[point(-h), ring(edge, -h), ring(0.0, -h + edge), ring(0.0, h - edge), ring(edge * 0.35, h - edge * 0.3), ring(edge, h), point(h)],
        |_, _| Some(color),
    );
    it.mirrored();
    m.add(&it, Transform::from_translation(center));
}

/// Walls that go up and lean in, from `(half width, front, back, height)`. Right half only.
fn shell(m: &mut Shape, rows: &[(f32, f32, f32, f32)], radius: f32, color: impl Fn(usize) -> Rgb) {
    // A roof ends in a ridge, or there would be a slit along its middle.
    let ring = |&(w, front, back, y): &(f32, f32, f32, f32)| if w < 0.02 { Top::ridge((front, back), y) } else { Top::ring((w, front, back), y, radius.min(w)) };
    let rows: Vec<Vec<Vec3>> = rows.iter().map(ring).collect();
    m.surface(Surface::Paint).skin(&rows, |i, _| Some(color(i)));
    m.surface(Surface::Lit);
}

/// Something flat on the back, or on the front when `turned`.
fn on_the_end(m: &mut Shape, flat: &Shape, at: Vec3, turned: bool) {
    let turn = Quat::from_rotation_y(if turned { PI } else { 0.0 });
    m.add(flat, Transform::from_translation(at).with_rotation(turn));
}

fn handle(m: &mut Shape, at: Vec3) {
    m.cube(at + Vec3::X * 0.012, v(0.03, 0.03, 0.15), CHROME);
}

fn pipe(m: &mut Shape, at: Vec3, radius: f32, long: f32) {
    let mut it = Shape::new();
    it.lathe(Vec3::ZERO, &[(radius * 0.96, 0.0), (radius, long), (radius * 0.72, long), (radius * 0.7, 0.02), (0.0, 0.02)], 12, |i| {
        if i < 2 { CHROME } else { RUBBER }
    });
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(PI / 2.0)));
}

/// The windows of every car that is not one of those from the road.
pub fn windows(kind: CarKind) -> Option<Top> {
    if kind == CarKind::Coupe { Some(crate::bodywork::coupe_top()) } else { top(kind) }
}

/// The windows of each car, whose posts only outside views need.
fn top(kind: CarKind) -> Option<Top> {
    if kind == CarKind::Dogleg {
        return Some(dogleg::top(true));
    }
    let (y, low, high, posts): (_, _, _, &'static [f32]) = match kind {
        CarKind::Muscle => ((0.82, 1.34), (0.87, -0.29, 1.80), (0.67, 0.30, 1.05), &[0.02, 0.06, 0.10, 0.15, 0.19]),
        CarKind::Police => ((0.875, 1.44), (0.87, -0.75, 1.62), (0.70, -0.12, 0.98), &[0.10, 0.52]),
        CarKind::Pickup => ((1.12, 1.84), (0.91, -0.97, 0.76), (0.79, -0.40, 0.66), &[0.02]),
        CarKind::IceCream => ((1.10, 1.98), (0.93, -2.40, -1.0), (0.88, -1.98, -1.0), &[]),
        CarKind::Bus => ((1.45, 2.52), (1.11, -4.82, 4.84), (1.11, -4.70, 4.80), &[]),
        _ => return None,
    };
    Some(Top { y, low, high, posts, open: true })
}

/// The posts between body and roof. Nothing is on the glass: whoever looks out from in there would have it before their eyes.
pub fn pillars(m: &mut Shape, kind: CarKind, paint: Rgb) {
    let Some(top) = top(kind) else { return };
    let mut half = Shape::new();
    top.above(&mut half, if kind == CarKind::IceCream { VANILLA } else { paint });
    half.surface(Surface::Lit);
    if kind == CarKind::Bus {
        for i in 1..9 {
            let z = -4.76 + i as f32 * 1.06;
            half.block_at(1.10, (1.44, 2.50), (0.035, z - 0.06, z + 0.06), (0.035, z - 0.06, z + 0.06), paint);
        }
        // The windscreen has a bar down the middle.
        half.bar(v(0.0, 1.45, -4.82), v(0.0, 2.50, -4.70), 0.03, 6, SEAL);
    }
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
}

fn roof(m: &mut Shape, kind: CarKind, paint: Rgb) {
    if let Some(top) = top(kind) {
        top.roof(m, paint);
        m.surface(Surface::Lit);
    }
}

// --------------------------------------------------------------------- Muscle

const MUSCLE: Hull = Hull {
    half: (0.98, 2.34),
    sill: 0.21,
    belt: &[(-2.34, 0.70), (-2.0, 0.79), (-1.49, 0.85), (-0.95, 0.83), (-0.3, 0.815), (0.9, 0.82), (1.5, 0.885), (2.1, 0.89), (2.34, 0.86)],
    crown: 0.045,
    corners: (0.16, 0.16),
    arches: [(-1.488, 0.44), (1.488, 0.47)],
    axle: 0.36,
    flare: 0.05,
    hole: Some((0.84, -0.25, 1.55)),
    bed: None,
};

/// Long bonnet with a scoop, blacked-out nose, side pipes and a big flat wing.
pub fn muscle(paint: Rgb) -> Shape {
    let hull = &MUSCLE;
    let mut m = hull.build(paint);
    m.surface(Surface::Lit);
    hull.seam(&mut m, -0.36, (0.05, 1.0));
    hull.seam(&mut m, 0.92, (0.05, 1.0));
    handle(&mut m, hull.on_side(0.74, 0.84));
    // Bumpers, the chin and a chrome line over the pipes.
    hull.band(&mut m, (0.38, 0.52), 0.06, |z| z.abs() > 2.1, CHROME);
    hull.band(&mut m, (0.17, 0.32), 0.08, |z| z < -2.1, RUBBER);
    hull.band(&mut m, (0.22, 0.30), 0.03, |z| z > 2.1, RUBBER);
    m.bar(v(0.97, 0.25, -0.95), v(0.97, 0.25, 0.92), 0.055, 10, CHROME);
    m.bar(v(0.97, 0.25, 0.92), v(1.0, 0.25, 1.02), 0.062, 10, RUBBER);
    for i in 0..5 {
        m.cube(v(1.022, 0.25, -0.7 + i as f32 * 0.3), v(0.01, 0.05, 0.14), SEAL);
    }
    // Gills behind the front wheel.
    for i in 0..3 {
        m.cube(hull.on_side(-0.62 - i as f32 * 0.08, 0.66) + Vec3::X * 0.004, v(0.02, 0.12, 0.03), RUBBER);
    }
    mirror(&mut m, v(0.97, 0.86, -0.01), paint);
    for x in [0.60, 0.80] {
        lamp(&mut m, v(x, 0.611, -2.35), 0.070, true, LAMP);
    }
    pipe(&mut m, v(0.60, 0.27, 2.26), 0.06, 0.16);
    pipe(&mut m, v(0.74, 0.27, 2.26), 0.06, 0.16);
    // Pins that hold the bonnet down, and the legs of the wing.
    m.bar(v(0.62, 0.79, -2.0), v(0.62, 0.84, -2.0), 0.02, 6, CHROME);
    m.surface(Surface::Paint);
    m.block_at(0.74, (0.86, 1.10), (0.035, 2.02, 2.30), (0.03, 2.14, 2.36), paint);
    m.surface(Surface::Lit);
    roof(&mut m, CarKind::Muscle, paint);
    m.mirrored();
    hull.underneath(&mut m, v(0.62, 0.27, 2.44), true);

    // Nose and tail are dark from side to side, with lamps let into them.
    hull.band(&mut m, (0.525, 0.694), 0.012, |z| z < -2.21, RUBBER);
    m.cube(v(0.0, 0.611, -2.325), v(0.96, 0.165, 0.06), RUBBER);
    for i in 0..13 {
        m.cube(v(-0.42 + i as f32 * 0.07, 0.611, -2.36), v(0.012, 0.15, 0.02), SEAL);
    }
    m.cube(v(0.0, 0.611, -2.375), v(0.16, 0.06, 0.02), ACCENT);
    m.cube(v(0.0, 0.70, 2.32), v(1.80, 0.19, 0.06), RUBBER);
    m.glowing();
    for side in [-1.0, 1.0] {
        for i in 0..4 {
            m.cube(v(side * (0.80 - i as f32 * 0.125), 0.70, 2.355), v(0.10, 0.13, 0.03), TAIL);
        }
    }
    m.surface(Surface::Lit);
    plate::pocket(&mut m, plate::place(CarKind::Muscle), RUBBER);
    // The scoop breathes through an open mouth.
    m.surface(Surface::Paint);
    m.block((0.82, 1.02), (0.30, -1.62, -0.55), (0.23, -1.48, -0.62), paint);
    m.surface(Surface::Lit);
    m.block((0.87, 0.99), (0.24, -1.625, -1.4), (0.20, -1.545, -1.4), RUBBER);
    // A badge along its slope.
    let badge = livery::line(Face::Kanit, "454 YD", 0.055, 0.5, ink(paint, DARK, PAINT));
    livery::sides(&mut m, &badge, (0.925, -1.02), 0.006, |y, _| 0.30 - (y - 0.82) * 0.35);
    // The wing, with its ends turned up.
    soft(&mut m, v(0.0, 1.13, 2.24), v(0.95, 0.032, 0.20), 0.08, RUBBER);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.94, 1.14, 2.24), v(0.03, 0.13, 0.40), paint);
    }
    // Stripes, all the way over.
    for x in [-0.36, 0.36] {
        let x = (x - 0.13, x + 0.13);
        hull.stripe(&mut m, x, (-2.24, -0.33), PAINT);
        hull.stripe(&mut m, x, (1.84, 2.28), PAINT);
        m.block_at((x.0 + x.1) / 2.0, (1.342, 1.354), (0.13, 0.38, 0.98), (0.13, 0.38, 0.98), PAINT);
    }
    for x in [-0.46, 0.12] {
        m.rod(v(x, 0.86, -0.31), v(x + 0.38, 0.91, -0.20), 0.009, 4, RUBBER);
    }
    m
}

// --------------------------------------------------------------------- Police

const POLICE: Hull = Hull {
    half: (0.98, 2.34),
    sill: 0.23,
    belt: &[(-2.34, 0.76), (-2.0, 0.83), (-0.75, 0.87), (1.5, 0.88), (2.1, 0.87), (2.34, 0.81)],
    crown: 0.04,
    corners: (0.22, 0.20),
    arches: [(-1.488, 0.42), (1.488, 0.42)],
    axle: 0.36,
    flare: 0.02,
    hole: Some((0.84, -0.70, 1.45)),
    bed: None,
};

/// By the window of the driver.
pub const SEARCHLIGHT: Vec3 = Vec3::new(-0.86, 1.00, -0.66);

/// Black and white saloon with a light bar, a push bar and a searchlight.
pub fn police(paint: Rgb) -> Shape {
    let hull = &POLICE;
    let mut m = hull.build(paint);
    // White doors, front and back.
    hull.panel(&mut m, (-0.72, 0.98), (0.10, 0.99), PAINT);
    for z in [-0.72, 0.18, 0.98] {
        hull.seam(&mut m, z, (0.05, 1.0));
    }
    for z in [0.04, 0.84] {
        handle(&mut m, hull.on_side(z, 0.88));
    }
    hull.band(&mut m, (0.36, 0.52), 0.07, |z| z.abs() > 2.08, SEAL);
    hull.band(&mut m, (0.505, 0.525), 0.075, |z| z.abs() > 2.08, CHROME);
    hull.band(&mut m, (0.24, 0.31), 0.03, |z| z.abs() < 1.0, SEAL);
    mirror(&mut m, v(0.97, 0.92, -0.46), paint);
    hull.band(&mut m, (0.56, 0.75), 0.012, |z| z < -2.17, SEAL);
    m.glowing();
    m.cube(v(0.65, 0.655, -2.32), v(0.26, 0.13, 0.08), LAMP);
    m.cube(v(0.83, 0.655, -2.30), v(0.07, 0.13, 0.09), AMBER);
    hull.lens(&mut m, (0.627, 0.773), 0.460, crate::bodywork::End::X(0.545), 0.024, AMBER);
    hull.lens(&mut m, (0.627, 0.773), 0.557, crate::bodywork::End::Z(2.130), 0.024, TAIL);
    m.surface(Surface::Lit);
    pipe(&mut m, v(0.62, 0.27, 2.26), 0.05, 0.14);
    // Push bar.
    m.block_at(0.36, (0.30, 0.80), (0.035, -2.48, -2.36), (0.03, -2.45, -2.36), SEAL);
    m.bar(v(0.0, 0.76, -2.45), v(0.56, 0.76, -2.45), 0.03, 8, SEAL);
    m.bar(v(0.0, 0.58, -2.47), v(0.56, 0.58, -2.47), 0.03, 8, SEAL);
    m.bar(v(0.56, 0.76, -2.45), v(0.56, 0.58, -2.47), 0.03, 8, SEAL);
    roof(&mut m, CarKind::Police, PAINT);
    m.mirrored();
    hull.underneath(&mut m, v(0.62, 0.27, 2.44), true);

    for y in [0.61, 0.655, 0.70] {
        m.cube(v(0.0, y, -2.322), v(0.96, 0.012, 0.056), CHROME);
    }
    m.cube(v(0.0, 0.70, 2.30), v(0.86, 0.15, 0.06), SEAL);
    plate::pocket(&mut m, plate::place(CarKind::Police), CHROME);
    // Half of it on each door, so that nothing is torn when one opens. Which half is which depends on the side.
    hull.wear(&mut m, &livery::parted(Face::Block, ("POL", "ICE"), 0.225, 0.066, DARK), (0.56, 0.18), livery::WORDS);
    let on_paint = ink(paint, DARK, PAINT);
    hull.wear(&mut m, &livery::star(0.10, ink(paint, DARK, ACCENT)), (0.62, -0.86), livery::WORDS);
    // Taller than they are wide, because one always looks along the boot.
    let mut boot = Shape::new();
    boot.add(&livery::spaced(Face::Block, "POLICE", 0.165, 0.98, on_paint), Transform::from_xyz(0.0, 0.12, 0.0).with_scale(v(1.0, 1.45, 1.0)));
    boot.add(&livery::line(Face::Road, "TO PUTT AND SERVE", 0.080, 0.98, on_paint), Transform::from_xyz(0.0, -0.12, 0.0).with_scale(v(1.0, 1.35, 1.0)));
    hull.wear_on_top(&mut m, &boot, 1.89);
    // Its number is for the helicopter. As tall as the words on the boot, for whoever looks down on it from behind.
    let number = livery::line(Face::Block, "18", 0.24, 0.6, DARK);
    m.add(&number, Transform::from_xyz(0.0, 1.462, 0.78).with_rotation(Quat::from_rotation_x(-PI / 2.0)).with_scale(v(1.0, 1.55, 1.0)));
    // Light bar, dark until the siren is on.
    let (at, apart) = SIREN;
    soft(&mut m, at - Vec3::Y * 0.085, v(0.68, 0.022, 0.17), 0.05, CHROME);
    for (side, color) in [(1.0, 0x1F3F9E), (-1.0, 0x8E1A2C)] {
        soft(&mut m, at + Vec3::X * side * apart, v(0.29, 0.065, 0.13), 0.06, color);
        for i in 0..3 {
            m.cube(at + v(side * (apart - 0.16 + i as f32 * 0.16), 0.0, 0.132), v(0.012, 0.09, 0.01), SEAL);
        }
    }
    m.cube(at, v(0.10, 0.10, 0.22), CHROME);
    // Searchlight by the driver's window, and aerials.
    let light = SEARCHLIGHT;
    m.bar(light - Vec3::Y * 0.14, light, 0.014, 5, CHROME);
    lamp(&mut m, light + Vec3::Z * -0.02, 0.065, true, 0xFFF6E4);
    m.rod(v(0.55, 0.86, 1.78), v(0.58, 1.75, 2.0), 0.007, 4, SEAL);
    m.rod(v(-0.55, 0.86, 1.78), v(-0.57, 1.40, 1.92), 0.007, 4, SEAL);
    for x in [-0.46, 0.12] {
        m.rod(v(x, 0.92, -0.77), v(x + 0.38, 0.97, -0.66), 0.009, 4, RUBBER);
    }
    m
}

// --------------------------------------------------------------------- Pickup

const PICKUP: Hull = Hull {
    half: (1.02, 2.62),
    sill: 0.46,
    belt: &[(-2.62, 1.00), (-2.3, 1.07), (-0.95, 1.12), (2.62, 1.12)],
    crown: 0.03,
    corners: (0.18, 0.12),
    arches: [(-1.674, 0.56), (1.674, 0.56)],
    axle: 0.46,
    flare: 0.06,
    hole: Some((0.87, -0.92, 0.70)),
    bed: Some((0.88, 2.48)),
};

/// Next to the windshield, from its foot to its tip.
pub const AERIAL: (Vec3, Vec3) = (Vec3::new(0.86, 1.1, -1.0), Vec3::new(0.88, 2.0, -0.72));

/// Tall farm truck with a real bed, a roll bar and lamps on top.
pub fn pickup(paint: Rgb) -> Shape {
    let hull = &PICKUP;
    let mut m = hull.build(paint);
    // A broad cream band between the wheels, between two chrome lines. The doors have a piece of it to themselves.
    for (z, out) in [((-1.06, -0.949), 0.009), ((-0.931, 0.731), 0.006), ((0.749, 1.06), 0.009)] {
        hull.patch(&mut m, z, (0.42, 0.74), out, PAINT);
    }
    hull.band(&mut m, (0.725, 0.75), 0.014, |z| z.abs() < 1.06, CHROME);
    hull.band(&mut m, (0.945, 0.97), 0.014, |z| z.abs() < 1.06, CHROME);
    for z in [-0.94, 0.74] {
        hull.seam(&mut m, z, (0.05, 1.0));
        hull.parts(&mut m, z, (0.725, 0.750), 0.014);
        hull.parts(&mut m, z, (0.945, 0.970), 0.014);
    }
    handle(&mut m, hull.on_side(0.58, 0.86));
    hull.band(&mut m, (0.46, 0.68), 0.09, |z| z.abs() > 2.42, CHROME);
    // Running board.
    m.cube(v(1.0, 0.42, 0.0), v(0.18, 0.05, 1.9), SEAL);
    // Bed: a floor with ribs, and walls that face in.
    let (w, low, high) = (0.872, 0.745, 1.145);
    let (front, back) = (0.88, 2.48);
    m.quad(v(0.0, low, back), v(w, low, back), v(w, low, front), v(0.0, low, front), SEAL);
    m.quad(v(w, low, front), v(w, low, back), v(w, high - 0.02, back), v(w, high - 0.02, front), paint);
    m.quad(v(0.0, low, front), v(w, low, front), v(w, high, front), v(0.0, high, front), paint);
    m.quad(v(w, low, back), v(0.0, low, back), v(0.0, high, back), v(w, high, back), paint);
    for i in 0..5 {
        m.cube(v(0.09 + i as f32 * 0.18, low + 0.004, (front + back) / 2.0), v(0.05, 0.016, back - front - 0.04), DARK);
    }
    // Its rail stands on feet, as the metal under it falls off to the back.
    m.bar(v(0.93, 1.175, 1.0), v(0.93, 1.175, 2.26), 0.02, 6, CHROME);
    for z in [1.04, 1.63, 2.22] {
        m.bar(v(0.93, 1.08, z), v(0.93, 1.175, z), 0.016, 6, CHROME);
    }
    // Roll bar with braces.
    m.bar(v(0.80, 1.12, 0.98), v(0.72, 1.86, 0.93), 0.045, 8, SEAL);
    m.bar(v(0.0, 1.88, 0.93), v(0.72, 1.86, 0.93), 0.045, 8, SEAL);
    m.bar(v(0.76, 1.70, 0.95), v(0.84, 1.14, 1.55), 0.035, 8, SEAL);
    for x in [0.17, 0.51] {
        lamp(&mut m, v(x, 1.98, 0.90), 0.095, true, LAMP);
    }
    // Lamps, front and back.
    lamp(&mut m, v(0.78, 0.86, -2.60), 0.12, true, LAMP);
    m.glowing();
    m.cube(v(0.90, 0.92, 2.60), v(0.13, 0.28, 0.07), TAIL);
    m.cube(v(0.90, 0.74, 2.60), v(0.13, 0.07, 0.07), AMBER);
    m.surface(Surface::Lit);
    // Mirrors on long arms, clear of the door as the driver sees them.
    housing(&mut m, v(1.13, 1.34, -0.75), TRUCK_MIRROR, 0.10, SEAL);
    for (low, high) in [(1.03, 1.28), (1.10, 1.40)] {
        m.bar(v(0.94, low, -0.80), v(1.08, high, -0.76), 0.012, 4, SEAL);
    }
    m.cube(v(1.0, 0.36, 2.36), v(0.24, 0.30, 0.025), RUBBER);
    roof(&mut m, CarKind::Pickup, paint);
    m.mirrored();
    hull.underneath(&mut m, v(0.7, 0.4, 2.72), false);

    // Grille.
    m.cube(v(0.0, 0.86, -2.584), v(1.28, 0.24, 0.08), RUBBER);
    for y in [0.78, 0.86, 0.94] {
        m.cube(v(0.0, y, -2.63), v(1.26, 0.025, 0.02), CHROME);
    }
    for x in [-0.63, 0.63] {
        m.cube(v(x, 0.86, -2.63), v(0.025, 0.24, 0.02), CHROME);
    }
    // A winch on the bumper: a drum between two plates, its cable, and the hook.
    m.bar(v(-0.20, 0.57, -2.70), v(0.20, 0.57, -2.70), 0.040, 10, SEAL);
    for i in 0..7 {
        m.bar(v(-0.165 + i as f32 * 0.050, 0.57, -2.70), v(-0.135 + i as f32 * 0.050, 0.57, -2.70), 0.047, 10, 0xB9B4C4);
    }
    for x in [-0.21, 0.21] {
        m.block_at(x, (0.505, 0.635), (0.018, -2.765, -2.66), (0.018, -2.765, -2.66), SEAL);
    }
    m.bar(v(0.0, 0.545, -2.742), v(0.0, 0.485, -2.765), 0.009, 5, 0xB9B4C4);
    m.cube(v(0.0, 0.470, -2.768), v(0.035, 0.045, 0.022), CHERRY);
    // Tailgate.
    m.surface(Surface::Paint);
    m.cube(v(0.0, 0.93, 2.60), v(1.62, 0.33, 0.05), paint);
    // The name is pressed into its metal.
    let mut name = Shape::new();
    name.surface(Surface::Paint);
    pressed(&mut name, Face::Block, "MASHIE", (0.165, 1.34), (1.60, 0.30), 0.022, (paint, mix(paint, DARK, 0.38)));
    on_the_end(&mut m, &name, v(0.0, 0.945, 2.652), false);
    m.surface(Surface::Lit);
    plate::pocket(&mut m, plate::place(CarKind::Pickup), CHROME);
    pipe(&mut m, v(0.70, 0.40, 2.50), 0.055, 0.2);
    for x in [-0.46, 0.12] {
        m.rod(v(x, 1.16, -0.99), v(x + 0.38, 1.22, -0.88), 0.01, 4, RUBBER);
    }
    m.rod(AERIAL.0, AERIAL.1, 0.007, 4, CHROME);
    m
}

// ------------------------------------------------------------------ Golf cart

pub const CART_NOSE: Hull = Hull {
    half: (0.61, 0.42),
    sill: 0.27,
    belt: &[(-0.42, 0.66), (-0.2, 0.80), (0.42, 0.93)],
    crown: 0.03,
    corners: (0.24, 0.05),
    arches: [(0.0, 0.32), (0.0, 0.32)],
    axle: 0.26,
    flare: 0.04,
    hole: None,
    bed: None,
};

pub const CART_BACK: Hull = Hull {
    half: (0.61, 0.60),
    sill: 0.27,
    belt: &[(-0.6, 0.70), (0.05, 0.70), (0.2, 0.60), (0.6, 0.58)],
    crown: 0.0,
    corners: (0.05, 0.18),
    arches: [(0.18, 0.32), (0.18, 0.32)],
    axle: 0.26,
    flare: 0.04,
    hole: None,
    bed: None,
};

/// Club president's cart: tufted bench, fringed roof, cool box and a flag.
pub fn golf_cart(paint: Rgb) -> Shape {
    let mut m = Shape::new();
    m.add(&CART_NOSE.build(paint), Transform::from_xyz(0.0, 0.0, cart::HALVES.0));
    m.add(&CART_BACK.build(paint), Transform::from_xyz(0.0, 0.0, cart::HALVES.1));
    m.surface(Surface::Lit);
    // Floor with rubber ribs between them, and a step.
    m.block_at(0.29, (0.26, 0.41), (0.29, -0.50, 0.10), (0.29, -0.50, 0.10), PAINT);
    m.block_at(0.29, (0.41, 0.42), (0.27, -0.46, 0.06), (0.27, -0.46, 0.06), SEAL);
    cart::step(&mut m);
    // The dashboard, with a shelf for balls.
    m.block_at(0.29, (0.42, 0.94), (0.29, -0.60, -0.46), (0.28, -0.60, -0.50), DARK);
    cart::bumper(&mut m, Part::Nose, cart::OUT.0, SEAL);
    cart::bumper(&mut m, Part::Tail, cart::OUT.1, SEAL);
    lamp(&mut m, v(0.40, 0.56, -1.25), 0.075, true, LAMP);
    m.glowing();
    m.cube(v(0.44, 0.50, 1.275), v(0.18, 0.08, 0.04), TAIL);
    m.surface(Surface::Lit);
    // Posts, and an arm rest.
    m.bar(v(0.55, 0.88, -0.62), v(0.54, 1.76, -0.42), 0.022, 8, CHROME);
    m.bar(v(0.56, 0.60, 0.80), v(0.55, 1.76, 0.76), 0.022, 8, CHROME);
    m.bar(v(0.56, 0.72, 0.12), v(0.56, 0.98, 0.16), 0.016, 6, CHROME);
    m.bar(v(0.56, 0.98, 0.16), v(0.56, 0.98, 0.56), 0.022, 6, SEAL);
    m.bar(v(0.0, 1.20, -0.546), v(0.546, 1.20, -0.546), 0.012, 6, CHROME);
    // The rail that holds the golf bags.
    m.bar(v(0.555, 1.16, 0.782), v(0.44, 1.16, 1.17), 0.012, 6, CHROME);
    m.bar(v(0.44, 1.16, 1.17), v(0.0, 1.16, 1.19), 0.012, 6, CHROME);
    // The roof has a fringe.
    let (front, back) = (-0.74, 0.96);
    let ring = |grow: f32, y: f32| Top::ring((0.62 + grow, front - grow, back + grow), y, 0.14);
    m.surface(Surface::Paint);
    m.skin(
        &[ring(-0.05, 1.745), ring(0.0, 1.745), ring(0.012, 1.77), ring(0.0, 1.80), ring(-0.10, 1.83), ring(-0.35, 1.845), Top::ridge((-0.1, 0.3), 1.85)],
        |i, _| Some(if i == 1 { paint } else { PAINT }),
    );
    // The ceiling, above the rim that goes round it.
    let (front, back) = (front + 0.04, back - 0.04);
    m.quad(v(0.0, 1.757, front), v(0.58, 1.757, front), v(0.58, 1.757, back), v(0.0, 1.757, back), SEAL);
    m.surface(Surface::Lit);
    // Only where the edge is straight, or it would hang in the air at the round corners.
    for i in 0..14 {
        let z = -0.54 + i as f32 * 0.10;
        m.quad(v(0.625, 1.755, z + 0.045), v(0.625, 1.755, z - 0.045), v(0.625, 1.70, z - 0.03), v(0.625, 1.70, z + 0.03), ACCENT);
        m.quad(v(0.625, 1.70, z + 0.03), v(0.625, 1.70, z - 0.03), v(0.625, 1.755, z - 0.045), v(0.625, 1.755, z + 0.045), ACCENT);
    }
    m.mirrored();
    // Below the floor: the box with the batteries, and the axle that they drive.
    m.tub(0.0, (0.252, 0.265), (0.576, -0.500, 0.100), (0.582, -0.506, 0.106), RUBBER);
    m.tub(0.0, (0.21, 0.255), (0.30, -0.40, 0.18), (0.33, -0.43, 0.21), IRON);
    m.bar(v(-0.52, 0.262, 0.86), v(0.52, 0.262, 0.86), 0.035, 6, IRON);
    m.tub(0.0, (0.20, 0.275), (0.08, 0.78, 0.94), (0.13, 0.72, 1.00), IRON);

    // The bench, in two tufted halves.
    for side in [-1.0, 1.0] {
        soft(&mut m, v(side * 0.285, 0.76, 0.32), v(0.275, 0.065, 0.27), 0.08, TAN);
        soft(&mut m, v(side * 0.285, 1.02, 0.61), v(0.27, 0.20, 0.06), 0.05, TAN);
        for x in [-0.13, 0.0, 0.13] {
            m.cube(v(side * 0.285 + x, 1.02, 0.549), v(0.012, 0.34, 0.01), 0xA8724A);
        }
    }
    // Balls on the shelf, a score card on the post and a cool box.
    for i in 0..3 {
        m.sphere(v(0.20 + i as f32 * 0.09, 0.965, -0.55), Vec3::splat(0.032), (6, 8), |_, _| PAINT);
    }
    soft(&mut m, v(0.0, 0.66, 0.92 - 0.11), v(0.06, 0.07, 0.06), 0.03, 0x5C8FB8);
    on_the_end(&mut m, &livery::roundel("1", 0.10, Face::Slab, (PAINT, DARK)), v(0.0, 0.53, -1.290), true);
    let name = livery::line(Face::Script, "President", 0.075, 0.45, ink(paint, DARK, PAINT));
    livery::sides(&mut m, &name, (0.55, 0.343), livery::WORDS, |y, z| CART_BACK.out(y, z - 0.68));
    // A flag that everybody can see coming.
    m.rod(v(-0.56, 0.58, 1.12), v(-0.58, 2.15, 1.18), 0.01, 5, CHROME);
    for (a, b) in [(0.0, 0.006), (0.006, 0.0)] {
        let (z, x) = (1.18, -0.58);
        let p = [v(x + a, 2.14, z), v(x + b, 1.94, z), v(x + 0.26, 2.04, z + 0.03)];
        if a < b { m.tri(p[0], p[1], p[2], CHERRY) } else { m.tri(p[1], p[0], p[2], CHERRY) };
    }
    plate::pocket(&mut m, plate::place(CarKind::GolfCart), SEAL);
    m
}

// ------------------------------------------------------------- Ice cream van

const ICE_CREAM: Hull = Hull {
    half: (1.02, 2.54),
    sill: 0.30,
    belt: &[(-2.54, 0.94), (-2.3, 1.06), (-2.0, 1.10), (2.54, 1.10)],
    crown: 0.0,
    corners: (0.24, 0.16),
    arches: [(-1.56, 0.44), (1.56, 0.44)],
    axle: 0.36,
    flare: 0.03,
    hole: Some((0.88, -2.28, -1.10)),
    bed: None,
};

/// Mint and cream van with sprinkles, striped awnings and a giant cone on the roof.
pub fn ice_cream(paint: Rgb) -> Shape {
    let hull = &ICE_CREAM;
    let mut m = hull.build(paint);
    livery::finer(&mut m, |p| p.x.abs() > 0.8 && p.z.abs() < 1.1);
    m.surface(Surface::Lit);
    hull.seam(&mut m, -2.1, (0.1, 1.0));
    hull.seam(&mut m, -1.08, (0.1, 1.0));
    handle(&mut m, hull.on_side(-1.22, 0.84));
    hull.band(&mut m, (0.34, 0.52), 0.08, |z| z.abs() > 2.25, CHROME);
    hull.band(&mut m, (1.05, 1.11), 0.02, |_| true, CHROME);
    lamp(&mut m, v(0.74, 0.76, -2.53), 0.125, true, LAMP);
    // The tall cream box, with a round front edge over the cab.
    shell(
        &mut m,
        &[(0.985, -1.12, 2.50, 1.08), (0.985, -1.12, 2.50, 2.22), (0.985, -1.14, 2.50, 2.23), (0.985, -1.16, 2.50, 2.44), (0.95, -1.12, 2.47, 2.52), (0.80, -0.95, 2.30, 2.58), (0.40, -0.5, 1.9, 2.60), (0.004, 0.2, 1.0, 2.60)],
        0.16,
        |i| if i == 2 { paint } else { VANILLA },
    );
    // Serving hatch: a dark opening with shelves, a counter and an awning.
    let x = 0.985;
    m.cube(v(x, 1.60, 0.62), v(0.03, 0.74, 1.84), CHROME);
    m.cube(v(x + 0.008, 1.60, 0.62), v(0.03, 0.66, 1.76), GLASS);
    for i in 0..9 {
        let z = -0.14 + i as f32 * 0.19;
        let color = [CHERRY, 0xF2A7B5, TEAL, WAFFLE][i % 4];
        m.bar(v(x + 0.03, 1.62, z), v(x + 0.03, 1.74, z), 0.035, 6, VANILLA);
        m.sphere(v(x + 0.03, 1.77, z), Vec3::splat(0.05), (5, 7), |_, _| color);
    }
    m.cube(v(x + 0.03, 1.60, 0.62), v(0.05, 0.03, 1.74), CHROME);
    m.cube(v(x + 0.09, 1.24, 0.62), v(0.20, 0.045, 1.92), CHROME);
    for i in 0..10 {
        let color = if i % 2 == 0 { paint } else { PAINT };
        let (a, b) = (-0.33 + i as f32 * 0.19, -0.33 + (i + 1) as f32 * 0.19);
        let (high, low) = ((x + 0.01, 2.17), (x + 0.225, 1.99));
        m.quad(v(low.0, low.1, b), v(low.0, low.1, a), v(high.0, high.1, a), v(high.0, high.1, b), color);
        m.quad(v(high.0, high.1, b), v(high.0, high.1, a), v(low.0, low.1, a), v(low.0, low.1, b), color);
        // A scallop hangs from each stripe.
        let mid = (a + b) / 2.0;
        let tip = [v(low.0, low.1, b), v(low.0, low.1, a), v(low.0, low.1 - 0.08, mid)];
        m.tri(tip[1], tip[0], tip[2], color);
        m.tri(tip[0], tip[1], tip[2], color);
    }
    // Sprinkles.
    for i in 0..44 {
        let y = 1.20 + (i / 4) as f32 * 0.09 + scatter(i, 32) * 0.05;
        let (from, wide) = if i % 2 == 0 { (-0.98, 0.52) } else { (1.78, 0.56) };
        let z = from + (i / 2 % 2) as f32 * wide * 0.5 + scatter(i, 31) * wide * 0.45;
        let mut one = Shape::new();
        one.cube(Vec3::ZERO, v(0.012, 0.036 + (i % 7) as f32 * 0.0015, 0.12), [CHERRY, 0xF2A7B5, TEAL, ACCENT, 0x5C8FB8][i as usize % 5]);
        m.add(&one, Transform::from_xyz(0.988 + (i % 8) as f32 * 0.0015, y, z).with_rotation(Quat::from_rotation_x(scatter(i, 33) * PI)));
    }
    m.glowing();
    m.cube(v(0.85, 0.80, 2.52), v(0.16, 0.32, 0.07), TAIL);
    m.cube(v(0.85, 0.58, 2.52), v(0.16, 0.08, 0.07), AMBER);
    m.cube(v(0.78, 2.35, -1.17), v(0.10, 0.07, 0.03), AMBER);
    m.cube(v(0.80, 2.36, 2.50), v(0.12, 0.08, 0.03), AMBER);
    m.surface(Surface::Lit);
    mirror_from(&mut m, v(0.90, 1.10, -2.22), v(0.94, 1.34, -2.28), paint);
    m.mirrored();
    hull.underneath(&mut m, v(0.7, 0.3, 2.64), true);

    // The cab's own roof is a short lip under the box.
    let mut lip = Shape::new();
    let ring = |grow: f32, y: f32| Top::ring((0.90 + grow, -2.02 - grow, -1.05), y, 0.16);
    lip.surface(Surface::Paint);
    lip.skin(&[ring(0.0, 1.92), ring(0.03, 1.93), ring(0.02, 1.97), ring(-0.08, 2.0), Top::ridge((-1.5, -1.1), 2.02)], |_, _| Some(VANILLA));
    lip.mirrored();
    m.add(&lip, Transform::IDENTITY);
    // Grille like a smile, and a badge.
    for i in 0..9 {
        let x = (i as f32 - 4.0) * 0.11;
        let y = 0.66 + x * x * 0.45;
        m.cube(v(x, y, -2.535), v(0.06, 0.12, 0.05), RUBBER);
    }
    m.surface(Surface::Lit);
    // The bands around the roof, and on the side the one name everybody knows, on a field of its own.
    let red = livery::contrast(paint, BERRY) > 4.2;
    let on_paint = if red { BERRY } else { ink(paint, DARK, PAINT) };
    on_the_end(&mut m, &livery::spaced(Face::Deco, "SOFT SERVE", 0.105, 1.12, on_paint), v(0.0, 2.335, -1.166), true);
    livery::sides(&mut m, &livery::spaced(Face::Deco, "ICE CREAM", 0.125, 1.50, on_paint), (2.335, 0.62), livery::WORDS, |_, _| 0.985);
    hull.wear(&mut m, &livery::field((2.02, 0.56), 0.10, VANILLA), (0.72, 0.0), livery::FIELD);
    hull.wear(&mut m, &livery::line(Face::Script, "Mr Bogey", 0.325, 1.76, BERRY), (0.80, 0.0), livery::OVER);
    // The back door with a lolly on it.
    m.cube(v(0.0, 1.74, 2.51), v(1.16, 1.02, 0.03), PAINT);
    m.cube(v(0.0, 1.89, 2.525), v(0.66, 0.66, 0.02), TEAL);
    let mut lolly = Shape::new();
    for (y, color) in [((-0.20, 0.0), VANILLA), ((0.0, 0.17), 0xF2A7B5)] {
        lolly.block(y, (0.17, -0.02, 0.03), (0.17, -0.02, 0.03), color);
    }
    lolly.block((0.17, 0.27), (0.17, -0.02, 0.03), (0.09, -0.02, 0.03), CHERRY);
    lolly.cube(v(0.0, -0.26, 0.0), v(0.06, 0.16, 0.03), WAFFLE);
    m.add(&lolly, Transform::from_xyz(0.02, 1.915, 2.55).with_rotation(Quat::from_rotation_z(-0.25)).with_scale(v(0.96, 0.96, 1.0)));
    on_the_end(&mut m, &livery::line(Face::Script, "Chill and Putt", 0.185, 1.06, BERRY), v(0.0, 1.385, 2.532), false);
    // Yellow, because this one is meant.
    m.cube(v(0.0, 2.352, 2.495), v(1.36, 0.15, 0.03), ACCENT);
    on_the_end(&mut m, &livery::spaced(Face::Road, "WATCH FOR KIDS", 0.095, 1.18, DARK), v(0.0, 2.352, 2.516), false);
    plate::pocket(&mut m, plate::place(CarKind::IceCream), CHROME);
    // The cone. It stays below the camera, or it would hide the road ahead.
    let base = v(0.0, 2.58, 0.4);
    m.lathe(base, &[(0.10, 0.0), (0.15, 0.03), (0.30, 0.40), (0.33, 0.42), (0.33, 0.47), (0.20, 0.48)], 16, |i| if i >= 2 { 0xC98238 } else { WAFFLE });
    for i in 0..8 {
        let a = i as f32 / 8.0 * PI * 2.0;
        for twist in [-0.8, 0.8] {
            let p = |a: f32, r: f32, y: f32| base + v(a.sin() * r, y, a.cos() * r);
            m.rod(p(a, 0.155, 0.03), p(a + twist * 0.5, 0.225, 0.21), 0.01, 4, 0xB9742E);
            m.rod(p(a + twist * 0.5, 0.232, 0.21), p(a + twist, 0.302, 0.39), 0.01, 4, 0xB9742E);
        }
    }
    m.lathe(
        base + Vec3::Y * 0.44,
        &[(0.30, 0.0), (0.38, 0.05), (0.37, 0.13), (0.29, 0.17), (0.30, 0.20), (0.28, 0.27), (0.20, 0.31), (0.21, 0.34), (0.18, 0.40), (0.08, 0.46), (0.0, 0.50)],
        18,
        |i| if i % 3 == 2 { 0x86C6A8 } else { 0x9ED9BE },
    );
    m.sphere(base + v(0.0, 0.97, 0.0), Vec3::splat(0.075), (6, 9), |_, _| CHERRY);
    m.bar(base + v(0.12, 0.72, -0.06), base + v(0.30, 1.10, -0.14), 0.035, 8, WAFFLE);
    for x in [-0.5, 0.12] {
        m.rod(v(x, 1.13, -2.42), v(x + 0.40, 1.20, -2.36), 0.01, 4, RUBBER);
        m.rod(v(x + 0.01, 1.08, -2.43), v(x + 0.01, 1.135, -2.42), 0.014, 6, RUBBER);
    }
    m
}

// ------------------------------------------------------------------------ Bus

const BUS: Hull = Hull {
    half: (1.21, 4.92),
    sill: 0.42,
    belt: &[(-4.92, 1.40), (-4.6, 1.45), (4.92, 1.45)],
    crown: 0.0,
    corners: (0.22, 0.18),
    arches: [(-3.1, 0.60), (2.75, 0.60)],
    axle: 0.50,
    flare: 0.03,
    hole: Some((1.05, -4.68, 4.70)),
    bed: None,
};

/// The caddie school's bus, with a rounded roof, a destination board and a stop sign.
pub fn bus(paint: Rgb) -> Shape {
    let hull = &BUS;
    let mut m = hull.build(paint);
    m.surface(Surface::Lit);
    for (y, tall) in [(0.70, 0.05), (0.985, 0.035), (1.40, 0.06)] {
        // Not across the nose, or the one in the middle would go through the lamps and the grille.
        let ends = if y == 0.985 { -4.68 } else { f32::MIN };
        hull.band(&mut m, (y, y + tall), 0.03, |z| (-2.45..2.10).contains(&z) || z.abs() > 3.75 && z > ends, DARK);
    }
    hull.band(&mut m, (0.42, 0.66), 0.09, |z| z.abs() > 4.70, SEAL);
    // The doors are on the right, folded shut.
    for z in [-4.45, -4.12, -3.80] {
        hull.seam(&mut m, z, (0.08, 1.0));
    }
    // The roof comes down to the windows and is ribbed.
    let rows = [(1.19, -4.80, 4.88, 2.46), (1.21, -4.84, 4.90, 2.48), (1.205, -4.84, 4.90, 2.62), (1.13, -4.80, 4.86, 2.80), (0.98, -4.70, 4.78, 2.92), (0.70, -4.50, 4.6, 2.985), (0.004, -2.0, 2.0, 3.0)];
    shell(&mut m, &rows, 0.26, |i| if i >= 3 { PAINT } else { paint });
    m.quad(v(0.0, 2.465, -4.7), v(1.17, 2.465, -4.7), v(1.17, 2.465, 4.8), v(0.0, 2.465, 4.8), SEAL);
    // As far forward as the edge of the roof, or one sees the sky above that from inside.
    m.quad(v(0.0, 2.462, -4.80), v(0.93, 2.462, -4.80), v(1.13, 2.462, -4.70), v(0.0, 2.462, -4.70), SEAL);
    m.quad(v(0.0, 2.55, 4.8), v(1.17, 2.55, 4.8), v(1.17, 2.55, -4.7), v(0.0, 2.55, -4.7), SEAL);
    for i in 0..8 {
        let z = -4.2 + i as f32 * 1.2;
        for w in [((1.212, 2.52), (1.21, 2.63)), ((1.21, 2.63), (1.137, 2.805)), ((1.137, 2.805), (0.985, 2.928))] {
            m.bar(v(w.0.0, w.0.1, z), v(w.1.0, w.1.1, z), 0.018, 5, SEAL);
        }
    }
    // Roof rack.
    m.bar(v(0.98, 3.12, -2.2), v(0.98, 3.12, 3.4), 0.025, 6, CHROME);
    for i in 0..6 {
        let z = -2.2 + i as f32 * 1.12;
        m.bar(v(0.98, 2.90, z), v(0.98, 3.12, z), 0.02, 5, CHROME);
    }
    m.bar(v(0.0, 3.12, -2.2), v(0.98, 3.12, -2.2), 0.025, 6, CHROME);
    m.bar(v(0.0, 3.12, 3.4), v(0.98, 3.12, 3.4), 0.025, 6, CHROME);
    // Mirrors on arms, high up.
    housing(&mut m, v(1.41, 1.95, -4.89), BUS_MIRROR, 0.10, SEAL);
    m.bar(v(1.08, 2.40, -4.67), v(1.41, 2.18, -4.89), 0.018, 5, SEAL);
    m.bar(v(1.08, 1.55, -4.77), v(1.41, 1.73, -4.89), 0.018, 5, SEAL);
    // Lamps.
    lamp(&mut m, v(0.92, 0.95, -4.91), 0.14, true, LAMP);
    lamp(&mut m, v(0.92, 1.15, 4.90), 0.12, false, TAIL);
    lamp(&mut m, v(0.64, 1.15, 4.90), 0.09, false, AMBER);
    for (x, color) in [(0.98, TAIL), (0.72, AMBER)] {
        lamp(&mut m, v(x, 2.70, -4.80), 0.085, true, color);
        lamp(&mut m, v(x, 2.70, 4.86), 0.085, false, color);
    }
    m.cube(v(1.12, 0.36, 3.46), v(0.30, 0.42, 0.03), RUBBER);
    m.mirrored();
    hull.underneath(&mut m, v(0.85, 0.45, 5.02), false);

    // Nose: grille, badge and the board over the windscreen.
    m.cube(v(0.0, 0.98, -4.90), v(1.24, 0.42, 0.06), RUBBER);
    for i in 0..6 {
        m.cube(v(0.0, 0.81 + i as f32 * 0.068, -4.935), v(1.20, 0.022, 0.02), CHROME);
    }
    m.cube(v(0.0, 2.66, -4.83), v(1.16, 0.24, 0.06), RUBBER);
    m.glowing();
    on_the_end(&mut m, &livery::spaced(Face::Road, "HOLE 19", 0.15, 0.86, AMBER), v(0.0, 2.66, -4.865), true);
    m.surface(Surface::Lit);
    // As on all of them: narrow, plain and as long as there is room.
    let on_paint = ink(paint, DARK, PAINT);
    hull.wear(&mut m, &livery::spaced(Face::Road, "FAIRWAY CADDIE SCHOOL", 0.27, 3.90, on_paint), (1.21, -0.17), livery::WORDS);
    livery::sides(&mut m, &livery::line(Face::Road, "BUS 18", 0.10, 0.6, on_paint), (2.555, 4.0), 0.012, |_, _| 1.21);
    // Back: the emergency door, with a window in it, and a joke.
    for x in [-0.44, 0.44] {
        m.cube(v(x, 1.06, 4.925), v(0.03, 0.76, 0.02), DARK);
        m.bar(v(x, 1.44, 4.86), v(x, 2.48, 4.83), 0.03, 6, SEAL);
    }
    m.cube(v(0.0, 0.98, 4.935), v(0.20, 0.035, 0.04), CHROME);
    on_the_end(&mut m, &livery::line(Face::Road, "EMERGENCY PUTT", 0.095, 0.76, on_paint), v(0.0, 1.25, 4.928), false);
    on_the_end(&mut m, &livery::line(Face::Road, "STAY BACK 200 YD", 0.125, 1.16, on_paint), v(0.0, 2.70, 4.915), false);
    plate::pocket(&mut m, plate::place(CarKind::Bus), SEAL);
    // The stop sign, folded against the driver's side.
    let mut sign = Shape::new();
    sign.lathe(Vec3::ZERO, &[(0.24, 0.0), (0.24, 0.02), (0.0, 0.02)], 8, |i| if i == 0 { CHROME } else { PAINT });
    sign.lathe(Vec3::Y * 0.004, &[(0.215, 0.018), (0.0, 0.019)], 8, |_| CHERRY);
    m.add(&sign, Transform::from_xyz(-1.23, 1.72, -3.55).with_rotation(Quat::from_rotation_z(PI / 2.0)));
    // Two hinges on the first post behind the driver.
    for y in [1.63, 1.81] {
        m.bar(v(-1.12, y, -3.70), v(-1.236, y, -3.68), 0.016, 6, SEAL);
    }
    let words = livery::line(Face::Road, "FORE", 0.13, 0.34, PAINT);
    m.add(&words, Transform::from_xyz(-1.262, 1.72, -3.55).with_rotation(Quat::from_rotation_y(-PI / 2.0)));
    for x in [-0.95, 0.25] {
        m.bar(v(x, 1.47, -4.86), v(x + 0.62, 1.62, -4.83), 0.014, 4, RUBBER);
    }
    pipe(&mut m, v(0.85, 0.36, 4.80), 0.07, 0.24);
    m
}
