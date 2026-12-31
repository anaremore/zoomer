//! La Bogetta, the legendary car of the Coast Bends: a tiny open racer from Porto Bogey,
//! about 1962. It weighs nothing, and carries lunch for four.

use super::*;
use sim::Part;

use crate::{
    art::Facet,
    bodywork::{lamp, mirror},
    scene::{DARK, GLASS, LAMP, PAINT, TAIL},
    tires::tire,
};

const PISTACHIO: Rgb = 0xA9D06C;
const CREAM: Rgb = 0xFFF1D6;
const PINE: Rgb = 0x1E5A4A;
/// The lantern on a hook over the basket, which gives it away at dusk.
const LANTERN: Rgb = 0xFFC65A;

const HULL: Tube = Tube {
    wide: &[(-1.60, 0.17), (-1.35, 0.25), (-0.9, 0.32), (-0.2, 0.37), (0.6, 0.38), (1.1, 0.33), (1.45, 0.22), (1.60, 0.10)],
    low: &[(-1.60, 0.27), (-1.2, 0.20), (-0.6, 0.17), (0.8, 0.17), (1.60, 0.34)],
    high: &[(-1.60, 0.47), (-1.2, 0.56), (-0.4, 0.68), (0.4, 0.72), (1.0, 0.72), (1.60, 0.52)],
};

const PLATE: Vec3 = Vec3::new(0.0, 0.50, 1.70);

pub fn make() -> Make {
    Make {
        paint: PISTACHIO,
        fit: Fit {
            front: (0.59, -1.02, 0.27),
            exhaust: v(0.17, 0.36, 1.85),
            camera: (1.95, 5.5),
            eye: v(0.0, 0.94, 0.26),
            hood: v(0.0, 0.92, -0.55),
        },
        rear: (0.57, 0.98, 0.30, 0.26),
        hollow: (0.28, -0.36, 0.60),
        room: (0.22, 0.66, 1.30, 0.72),
        plate: PLATE,
        mirror: v(0.52, 0.83, -0.258),
        open: true,
        body,
        wheel,
    }
}

/// Wire wheels with a big nut in the middle.
fn wheel(radius: f32, width: f32, side: f32) -> Shape {
    let (r, w) = (radius, width / 2.0);
    let mut it = Shape::new();
    tire(&mut it, r, w, None);
    it.lathe(Vec3::ZERO, &[(r * 0.72, w * 0.96), (r * 0.70, w * 1.04), (r * 0.63, w * 0.9), (r * 0.60, w * 0.35), (0.0, w * 0.35)], 20, |i| {
        if i < 3 { CHROME } else { RUBBER }
    });
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        it.rod(v(a.sin() * r * 0.63, w * 0.8, a.cos() * r * 0.63), v(a.sin() * 0.03, w * 1.02, a.cos() * 0.03), 0.006, 3, CHROME);
    }
    it.lathe(Vec3::ZERO, &[(0.05, w * 0.5), (0.05, w * 1.08), (0.0, w * 1.2)], 6, |_| LANTERN);
    upright(&it, side)
}

/// Its two trumpets, around where the first bends begin.
fn trumpets() -> Shape {
    let mut pipe = Shape::new();
    pipe.lathe(Vec3::ZERO, &[(0.030, 0.0), (0.034, 0.5), (0.068, 0.86), (0.055, 0.86), (0.03, 0.5)], 12, |i| if i < 3 { CHROME } else { RUBBER });
    let mut m = Shape::new();
    m.add(&pipe, Transform::from_xyz(0.17, 0.33, 0.94).with_rotation(Quat::from_rotation_x(PI / 2.0 - 0.04)));
    m
}

/// Where the cream of its nose begins.
const TIP: f32 = -1.28;

/// As `albatross::places`. It has no bumpers, so it loses the tip of its nose and its trumpets.
pub fn places(part: Part) -> Option<[Transform; 3]> {
    let turned = |at: Vec3, about: Vec3, turn: Quat| Transform::from_translation(about + turn * (at - about)).with_rotation(turn);
    Some(match part {
        Part::Nose => {
            let at = v(0.0, 0.37, -1.46);
            let lies = Transform::from_xyz(-0.05, 0.17, -1.90).with_rotation(Quat::from_rotation_y(1.0));
            [Transform::from_translation(at), turned(at, v(0.0, 0.24, TIP), Quat::from_rotation_x(-0.50)), lies]
        }
        Part::Tail => {
            let at = v(0.0, 0.33, 1.40);
            let hangs = turned(at, v(0.0, 0.33, 0.94), Quat::from_rotation_y(0.10) * Quat::from_rotation_x(0.26));
            let lies = Transform::from_xyz(0.0, 0.08, 1.98).with_rotation(Quat::from_rotation_y(PI / 2.0 - 0.2));
            [Transform::from_translation(at), hangs, lies]
        }
        _ => return None,
    })
}

/// As `albatross::take_off`.
pub fn take_off(m: &mut Shape, part: Part, bare: Rgb) -> Shape {
    let Some([home, ..]) = places(part) else { return Shape::new() };
    let mut loose = Shape::new();
    if part == Part::Tail {
        let mut own = trumpets();
        own.mirrored();
        let own: Vec<Facet> = own.faces().collect();
        let is_own = crate::losses::among(own, 0.001, |a, b| a.distance_squared(b) < 1e-7);
        m.take(is_own).iter().for_each(|f| loose.put(f));
    } else {
        // Not the wheels.
        let mut within = Vec::new();
        let mut stays = Vec::new();
        m.take(|f| f.at.iter().any(|p| p.z < TIP) && f.at.iter().all(|p| p.x.abs() < 0.43)).iter().for_each(|f| f.cut(Vec3::NEG_Z, -TIP, &mut within, &mut stays));
        stays.iter().for_each(|f| m.put(f));
        within.iter().for_each(|f| loose.put(f));
        // Both are closed where they part.
        let edge: Vec<Vec3> = (0..=super::RING).map(|i| HULL.at(TIP, i as f32 / super::RING as f32)).collect();
        for side in [-1.0, 1.0] {
            for pair in edge.windows(2) {
                let p = |q: Vec3, dz: f32| v(q.x * side, q.y, q.z + dz);
                let (a, b) = if side > 0.0 { (pair[0], pair[1]) } else { (pair[1], pair[0]) };
                m.lit().quad(p(b, 0.004), p(a, 0.004), p(a, 0.004).with_x(0.0), p(b, 0.004).with_x(0.0), bare);
                loose.lit().quad(p(a, -0.004), p(b, -0.004), p(b, -0.004).with_x(0.0), p(a, -0.004).with_x(0.0), DARK);
            }
        }
    }
    let mut it = Shape::new();
    it.add(&loose, Transform::from_translation(-home.translation));
    it
}

fn body(paint: Rgb) -> Shape {
    let mut m = Shape::new();
    let hollow = (0.28, -0.36, 0.60);
    let inside = move |p: Vec3| p.x < hollow.0 && p.y > 0.5 && p.z > hollow.1 && p.z < hollow.2;
    m.surface(Surface::Paint);
    HULL.skin(&mut m, |p, up| {
        let stripe = up > 0.94;
        (!inside(p)).then_some(if p.z < -1.28 || stripe { CREAM } else { paint })
    });
    m.surface(Surface::Lit);
    let rim = [(0.0, hollow.1), (0.20, hollow.1), (0.28, hollow.1 + 0.10), (0.28, hollow.2 - 0.10), (0.18, hollow.2), (0.0, hollow.2)];
    for pair in rim.windows(2) {
        let on = |(x, z): (f32, f32)| v(x, curve(HULL.high, z) - x * x * 0.9, z);
        m.bar(on(pair[0]), on(pair[1]), 0.022, 6, 0x8A5A34);
    }
    // The stripe runs up to the dials.
    rise(&mut m, &HULL, v(0.0, 0.94, 0.26), hollow.0, 0.34, |x| if x < 0.093 { CREAM } else { paint });
    screen(&mut m, v(0.0, 0.94, 0.26), hollow.0, 0.115, GLASS);
    mirror(&mut m, v(0.42, 0.80, -0.32), paint);
    m.rod(HULL.at(-0.32, 0.72) * v(0.98, 1.0, 1.0), v(0.40, 0.79, -0.32), 0.012, 5, CHROME);
    // Lamps for the road home, on little stalks.
    m.bar(v(0.20, 0.42, -1.34), v(0.31, 0.50, -1.42), 0.014, 5, CHROME);
    lamp(&mut m, v(0.31, 0.51, -1.47), 0.075, true, LAMP);
    lamp(&mut m, v(0.20, 0.60, 1.50), 0.045, false, TAIL);
    m.surface(Surface::Lit);
    m.bar(HULL.at(1.40, 0.72) * v(0.94, 1.0, 1.0), v(0.20, 0.60, 1.475), 0.014, 5, CHROME);
    // Arms and springs out to the wheels.
    for (z, x, y) in [(-1.02, 0.50, 0.27), (0.98, 0.46, 0.30)] {
        let hub = v(x, y, z);
        for (dy, dz) in [(0.09, -0.22), (0.09, 0.20), (-0.07, -0.20), (-0.07, 0.18)] {
            m.bar(v(0.24, 0.38 + dy, z + dz), hub + Vec3::Y * dy, 0.014, 5, CHROME);
        }
        m.bar(v(0.22, 0.52, z + 0.06), hub - Vec3::Y * 0.04, 0.032, 7, LANTERN);
    }
    // The engine is too big for it, and sticks out at the sides.
    for i in 0..4 {
        let z = 0.78 + i as f32 * 0.13;
        m.bar(v(0.20, 0.62, z), v(0.33, 0.73, z), 0.036, 8, CHROME);
        m.bar(v(0.33, 0.73, z), v(0.335, 0.735, z), 0.028, 8, RUBBER);
    }
    // Two trumpets for an exhaust.
    m.add(&trumpets(), Transform::IDENTITY);
    // The hoop behind the driver.
    m.bar(v(0.20, 0.66, 0.68), v(0.17, 1.03, 0.70), 0.020, 7, CHROME);
    m.bar(v(0.17, 1.03, 0.70), v(0.0, 1.10, 0.70), 0.020, 7, CHROME);
    // The rack for the basket.
    m.bar(v(0.0, 0.735, 0.90), v(0.29, 0.735, 0.90), 0.012, 4, CHROME);
    m.bar(v(0.0, 0.735, 1.30), v(0.29, 0.735, 1.30), 0.012, 4, CHROME);
    m.bar(v(0.27, 0.735, 0.88), v(0.27, 0.735, 1.32), 0.012, 4, CHROME);
    m.bar(v(0.27, 0.735, 1.30), v(0.18, 0.60, 1.30), 0.012, 4, CHROME);
    // The tail ends in a small flat plate, or one sees the seat from behind.
    m.surface(Surface::Paint);
    let end: Vec<Vec3> = (0..=super::RING).map(|i| HULL.at(1.60, i as f32 / super::RING as f32)).collect();
    for pair in end.windows(2) {
        let middle = |p: Vec3| p.with_x(0.0);
        m.quad(middle(pair[0]), pair[0], pair[1], middle(pair[1]), paint);
    }
    m.surface(Surface::Lit);
    m.mirrored();

    // The mouth.
    let mut mouth = Shape::new();
    mouth.lathe(Vec3::ZERO, &[(1.0, 0.0), (0.86, 0.05), (0.74, 0.0), (0.0, -0.02)], 20, |i| if i < 2 { CHROME } else { RUBBER });
    let place = Transform::from_xyz(0.0, 0.37, -1.60).with_rotation(Quat::from_rotation_x(-PI / 2.0));
    m.add(&mouth, place.with_scale(v(0.17, 0.6, 0.10)));
    // Its number: 6, and never on a scorecard.
    HULL.wear(&mut m, &livery::roundel("6", 0.145, Face::Deco, (PAINT, PINE)), (0.46, -0.60), livery::FIELD);
    HULL.wear(&mut m, &livery::line(Face::Script, "Bogetta", 0.105, 0.70, ink(paint, PINE, CREAM)), (0.46, 0.16), livery::WORDS);
    // A cap for fuel, or for olive oil.
    m.lathe(v(-0.17, HULL.high_at(0.17, -1.06) - 0.018, -1.06), &[(0.05, 0.0), (0.05, 0.03), (0.0, 0.035)], 10, |_| CHROME);
    for x in [-0.09, 0.09] {
        crate::plate::holder(&mut m, v(x, 0.50, 1.50), PLATE, 1.0);
    }
    // The lantern swings from a hook over the basket.
    m.bar(v(0.0, HULL.high_at(0.0, 1.42) - 0.03, 1.42), v(0.0, 1.30, 1.44), 0.012, 5, CHROME);
    m.bar(v(0.0, 1.30, 1.44), v(0.0, 1.34, 1.30), 0.012, 5, CHROME);
    m.lathe(v(0.0, 1.13, 1.30), &[(0.0, 0.0), (0.06, 0.0), (0.06, 0.03)], 8, |_| DARK);
    m.glowing().lathe(v(0.0, 1.16, 1.30), &[(0.05, 0.0), (0.062, 0.05), (0.045, 0.11)], 8, |i| if i == 0 { LANTERN } else { 0xFFE3A0 });
    m.surface(Surface::Lit);
    m.lathe(v(0.0, 1.27, 1.30), &[(0.03, -0.005), (0.07, 0.0), (0.03, 0.05), (0.0, 0.06)], 8, |_| DARK);
    m
}
