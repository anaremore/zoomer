//! The Albatross, the legendary car of the Long Drive: a speed record car from the salt
//! flats, as long as a bus. An albatross is three under par, hence the number on its fin.

use super::*;
use sim::Part;

use crate::{
    art::Facet,
    bodywork::{lamp, mirror},
    scene::{ACCENT, DARK, LAMP, PAINT, TAIL},
    tires::tire,
};

const SALT: Rgb = 0xF6F2E8;
/// Under its number and its name. A step off the paint, so that stripes go around them.
const PLATE: Rgb = 0xF8F4EB;
/// Cobalt, and the beacon on the fin, which shows from the far end of the straight.
const OWN: [Rgb; 2] = [0x2450C8, 0x9DF0FF];

const HULL: Tube = Tube {
    wide: &[(-4.58, 0.03), (-4.25, 0.34), (-3.6, 0.52), (-2.4, 0.60), (-0.6, 0.62), (1.6, 0.62), (2.9, 0.56), (3.9, 0.40), (4.5, 0.25)],
    low: &[(-4.58, 0.36), (-4.0, 0.21), (-3.0, 0.16), (2.4, 0.16), (4.5, 0.40)],
    high: &[(-4.58, 0.44), (-4.25, 0.57), (-3.4, 0.72), (-1.2, 0.86), (0.6, 0.90), (2.4, 0.92), (3.6, 0.86), (4.5, 0.74)],
};
/// What the driver leans their head on, which runs into the fin.
const HEADREST: Tube = Tube {
    wide: &[(0.84, 0.16), (0.98, 0.23), (1.9, 0.17), (3.0, 0.03)],
    low: &[(0.84, 0.70), (3.0, 0.72)],
    high: &[(0.84, 1.10), (0.98, 1.20), (1.9, 1.10), (3.0, 0.92)],
};

/// Middle of the front and back wheels.
const AXLES: (f32, f32) = (-2.85, 2.75);

const NUMBER_PLATE: Vec3 = Vec3::new(0.0, 0.305, 4.553);

pub fn make() -> Make {
    Make {
        paint: SALT,
        fit: Fit {
            front: (0.79, AXLES.0, 0.38),
            exhaust: v(0.0, 0.57, 4.72),
            camera: (2.75, 9.3),
            eye: v(0.0, 1.13, 0.30),
            hood: v(0.0, 1.22, -0.95),
        },
        rear: (0.79, AXLES.1, 0.42, 0.26),
        hollow: (0.40, -0.48, 0.92),
        room: (0.24, 0.86, 1.50, 0.78),
        plate: NUMBER_PLATE,
        mirror: v(0.70, 1.06, -0.378),
        open: true,
        body,
        wheel,
    }
}

/// Polished to a mirror, with one mark to see it turn by.
fn wheel(radius: f32, width: f32, side: f32) -> Shape {
    let (r, w) = (radius, width / 2.0);
    let mut it = Shape::new();
    tire(&mut it, r, w, None);
    it.lathe(Vec3::ZERO, &[(r * 0.72, w * 0.96), (r * 0.70, w * 1.05), (r * 0.40, w * 1.14), (0.0, w * 1.18)], 24, |i| {
        if i == 0 { 0x8E88A8 } else { CHROME }
    });
    for x in [-0.45, 0.45] {
        it.lathe(v(x * r, w * 1.08, 0.0), &[(r * 0.10, 0.0), (r * 0.09, 0.02), (0.0, 0.021)], 8, |_| DARK);
    }
    upright(&it, side)
}

/// Where its bonnet begins and ends.
pub const BONNET: (f32, f32) = (-2.6, -1.0);
/// Where its nose comes off: there the second color begins.
const NOSE: f32 = -4.12;
const PIPE: Vec3 = Vec3::new(0.0, 0.58, 4.50);
/// The panel beside the driver, on the right side.
const SIDE: (Vec3, Vec3) = (Vec3::new(0.30, 0.24, -0.80), Vec3::new(0.70, 0.74, 0.95));

fn pipe() -> Shape {
    let mut pipe = Shape::new();
    pipe.lathe(Vec3::ZERO, &[(0.26, -0.12), (0.25, 0.10), (0.215, 0.10), (0.18, -0.10)], 20, |i| if i < 2 { CHROME } else { 0x3B3156 });
    pipe.glowing().lathe(Vec3::ZERO, &[(0.19, -0.06), (0.11, -0.05), (0.0, -0.05)], 20, |i| if i == 0 { 0xF58B3C } else { 0xFFDFA0 });
    let mut it = Shape::new();
    it.add(&pipe, Transform::from_rotation(Quat::from_rotation_x(PI / 2.0)));
    it
}

/// How the pack with the parachute and the plate on it keep their shape, 0..1, whatever happens to the tail around them.
pub fn stays(p: Vec3) -> f32 {
    let far = p - p.clamp(v(-0.40, 0.16, 4.28), v(0.40, 0.44, 4.62));
    1.0 - (far.length() / 0.10).min(1.0)
}

/// Where a loose part of it belongs, how it hangs, and how it lies on the road for whoever puts it back. It has no bumpers
/// and no doors, so it loses the tip of its nose, the panels beside the driver, and its pipe.
pub fn places(part: Part) -> Option<[Transform; 3]> {
    let turned = |at: Vec3, about: Vec3, turn: Quat| Transform::from_translation(about + turn * (at - about)).with_rotation(turn);
    Some(match part {
        Part::Nose => {
            let at = v(0.0, 0.40, -4.30);
            let lies = Transform::from_xyz(-0.08, 0.20, -4.74).with_rotation(Quat::from_rotation_y(1.25) * Quat::from_rotation_x(-0.30));
            [Transform::from_translation(at), turned(at, v(0.0, 0.20, NOSE), Quat::from_rotation_x(-0.60)), lies]
        }
        Part::Tail => {
            let open = turned(PIPE, v(-0.25, 0.58, 4.40), Quat::from_rotation_y(-0.55));
            let lies = Transform::from_xyz(0.44, 0.13, 4.90).with_rotation(Quat::from_rotation_x(-PI / 2.0));
            [Transform::from_translation(PIPE), open, lies]
        }
        Part::Left | Part::Right => {
            let side = part.place().0;
            let at = v(side * 0.60, 0.49, SIDE.0.z);
            let hangs = Transform::from_translation(at + Vec3::X * side * 0.02).with_rotation(Quat::from_rotation_y(side * 0.34) * Quat::from_rotation_x(0.07));
            let lies = Transform::from_translation(at + v(side * 0.16, -0.18, 0.0)).with_rotation(Quat::from_rotation_z(side * 0.20));
            [Transform::from_translation(at), hangs, lies]
        }
        _ => return None,
    })
}

/// Cuts such a part out of the car, and leaves what is behind it in `bare`. The part is as `places` has it.
pub fn take_off(m: &mut Shape, part: Part, bare: Rgb) -> Shape {
    let Some([home, ..]) = places(part) else { return Shape::new() };
    let mut loose = Shape::new();
    if part == Part::Tail {
        let mut own = Shape::new();
        own.add(&pipe(), home);
        let own: Vec<_> = own.faces().collect();
        let is_own = |f: &Facet| own.iter().any(|g| (0..3).all(|k| g.at[k].distance_squared(f.at[k]) < 1e-7));
        m.take(is_own).iter().for_each(|f| loose.put(f));
        // The end of the hull was never closed.
        let mut end = Shape::new();
        end.lathe(Vec3::ZERO, &[(0.24, 0.0), (0.0, 0.0)], 20, |_| bare);
        m.add(&end, Transform::from_xyz(0.0, 0.57, 4.47).with_rotation(Quat::from_rotation_x(PI / 2.0)).with_scale(v(1.0, 1.0, 0.70)));
    } else {
        let side = part.place().0;
        // How far in front of each of these planes everything is that comes off.
        let planes = if part == Part::Nose {
            vec![(Vec3::NEG_Z, -NOSE)]
        } else {
            let (low, high) = SIDE;
            vec![(Vec3::X * side, low.x), (Vec3::NEG_X * side, -high.x), (Vec3::Y, low.y), (Vec3::NEG_Y, -high.y), (Vec3::Z, low.z), (Vec3::NEG_Z, -high.z)]
        };
        let mut all = m.take(|f| planes.iter().all(|(way, far)| f.at.iter().any(|p| p.dot(*way) > *far)));
        for (way, far) in planes {
            let mut within = Vec::new();
            let mut stays = Vec::new();
            all.iter().for_each(|f| f.cut(way, far, &mut within, &mut stays));
            stays.iter().for_each(|f| m.put(f));
            all = within;
        }
        let mut core = Shape::new();
        for f in &all {
            loose.put(f);
            // Not its mouth or its name, which came off with it.
            if crate::art::is_paint(f.colors[0]) {
                core.put(f);
            }
        }
        // Its other side, a little under the metal.
        let middle = |p: Vec3| if part == Part::Nose { v(0.0, home.translation.y, p.z) } else { v(0.0, 0.52, p.z) };
        loose.surface(Surface::Lit);
        for f in &all {
            let [a, b, c] = f.at.map(|p| p - (p - middle(p)).normalize_or_zero() * 0.02);
            loose.tri(a, c, b, DARK);
        }
        core.recolor(crate::art::linear(bare, 1.0));
        // What the nose was on is blunt.
        let core = core.moved(|p| if part == Part::Nose { p.with_z(NOSE + (p.z - NOSE) * 0.35) } else { p });
        core.faces().for_each(|f| m.put(&f));
    }
    let mut it = Shape::new();
    it.add(&loose, Transform::from_translation(-home.translation));
    it
}

/// The covers over the wheels, thin and long like everything on it. Each has a round opening, so that any wheel from
/// the shop stands free in it, and one that is steered too.
fn spat(m: &mut Shape, z: f32, radius: f32, (paint, second): (Rgb, Rgb), front: bool) {
    let (long, open) = (radius * 2.6, radius * 1.10);
    // Back to front: the tail, the arch over the wheel and the nose.
    let mut along: Vec<f32> = (0..6).map(|i| long + (open - long) * i as f32 / 6.0).collect();
    along.extend((0..=12).map(|i| (i as f32 / 12.0 * PI).cos() * open));
    along.extend((1..=6).map(|i| -open + (open - long) * i as f32 / 6.0));
    // The last row is the first one again, and closes it from below.
    let rows: Vec<Vec<Vec3>> = (0..=9)
        .map(|i| {
            let a = (i % 9) as f32 / 8.0 * PI;
            along
                .iter()
                .map(|&at| {
                    let t = (at / long).abs().min(1.0);
                    let thick = (1.0 - t.powf(2.4)).max(0.0).powf(0.6);
                    let low = radius * 0.98 + (open * open - at * at).max(0.0).sqrt();
                    let high = radius + (radius * 1.10 + 0.075) * (1.0 - t.powf(1.7));
                    v(0.79 + a.cos() * 0.165 * thick, low + a.sin().max(0.0) * (high - low).max(0.0), z + at)
                })
                .collect()
        })
        .collect();
    m.surface(Surface::Paint).skin(&rows, |i, _| Some(if i == 3 || i == 4 { second } else { paint }));
    m.surface(Surface::Lit);
    let (y, end) = (radius * 1.12, long * 0.80);
    if front {
        lamp(m, v(0.79, y, z - end), 0.085, true, LAMP);
    } else {
        lamp(m, v(0.79, y, z + end), 0.080, false, TAIL);
    }
    // An arm to hold each of them.
    for dz in [-open - 0.07, open + 0.07] {
        m.bar(v(0.45, 0.42, z + dz), v(0.76, 0.42, z + dz), 0.05, 6, paint);
    }
}

fn body(paint: Rgb) -> Shape {
    let &[second, beacon] = accent(paint, &OWN);
    // What is written on white has to be read there.
    let ink = if livery::contrast(PLATE, second) > 4.0 { second } else { crate::trim::mix(paint, DARK, 0.3) };
    let mut m = Shape::new();
    let hollow = (0.40, -0.48, 0.92);
    let inside = move |p: Vec3| p.x < hollow.0 && p.y > 0.6 && p.z > hollow.1 && p.z < hollow.2;
    m.surface(Surface::Paint);
    HULL.skin(&mut m, |p, up| {
        // A spear in the second color from nose to tail, and a belly in it.
        let spear = up > 0.5 && up < 0.55;
        (!inside(p)).then_some(if spear || up < 0.2 || p.z < -4.12 { second } else { paint })
    });
    HEADREST.skin(&mut m, |_, _| Some(paint));
    m.surface(Surface::Lit);
    // A soft edge round the driver.
    // It covers the corners of the hole, which are square.
    let rim = [(0.0, hollow.1), (0.375, hollow.1), (0.40, hollow.1 + 0.025), (0.40, hollow.2 - 0.012), (0.388, hollow.2), (0.20, hollow.2)];
    for pair in rim.windows(2) {
        // Far enough in and down that it doesn't come out through the flank, which falls away right beside it.
        let on = |(x, z): (f32, f32)| v(x * 0.98, curve(HULL.high, z) - 0.024 - x * x * 0.35, z);
        m.bar(on(pair[0]), on(pair[1]), 0.026, 6, DARK);
    }
    // Up to the seam in the bonnet.
    rise(&mut m, &HULL, v(0.0, 1.13, 0.30), hollow.0, 0.40, |_| paint);
    shield(&mut m);
    mirror(&mut m, v(0.60, 1.03, -0.44), paint);
    m.bar(v(0.40, 0.84, -0.42), v(0.58, 1.03, -0.44), 0.012, 4, CHROME);
    spat(&mut m, AXLES.0, 0.38, (paint, second), true);
    spat(&mut m, AXLES.1, 0.42, (paint, second), false);
    // Twelve short pipes: it burns more fuel than some countries.
    for i in 0..6 {
        let z = -2.3 + i as f32 * 0.24;
        let from = HULL.at(z, 0.70);
        m.bar(from - Vec3::X * 0.05, from + v(0.07, 0.05, 0.05), 0.042, 8, CHROME);
        m.bar(from + v(0.07, 0.05, 0.05), from + v(0.085, 0.055, 0.12), 0.040, 8, RUBBER);
    }
    // The belt of rivets behind the driver.
    for i in 0..7 {
        let p = HULL.at(1.35, 0.24 + i as f32 * 0.075);
        m.cube(p, v(0.02, 0.02, 0.02), CHROME);
    }
    m.mirrored();

    // The fin, with the score on it.
    m.surface(Surface::Paint);
    let mut fin = Shape::new();
    fin.surface(Surface::Paint).block((0.86, 1.72), (0.055, 2.35, 4.40), (0.03, 3.62, 4.48), paint);
    livery::finer(&mut fin, |_| true);
    m.add(&fin, Transform::IDENTITY);
    m.block((1.50, 1.725), (0.045, 3.45, 4.47), (0.034, 3.615, 4.485), second);
    m.surface(Surface::Lit);
    // It leans in as it goes up, and so does its number.
    let fin = |y: f32, _: f32| 0.055 - (y - 0.86) * 0.029;
    livery::sides(&mut m, &livery::roundel("-3", 0.27, Face::Kanit, (PLATE, ink)), (1.19, 3.95), 0.010, fin);
    m.glowing().sphere(v(0.0, 1.79, 4.02), v(0.075, 0.06, 0.13), (6, 10), |_, _| beacon);
    m.cube(v(0.0, 1.28, 4.455), v(0.035, 0.62, 0.02), beacon);
    m.surface(Surface::Lit);
    // One big pipe, still warm, and the pack with the parachute under it.
    m.add(&pipe(), Transform::from_translation(PIPE));
    m.cube(v(0.0, 0.30, 4.44), v(0.76, 0.24, 0.28), 0x55506E);
    for x in [-0.33, 0.33] {
        m.cube(v(x, 0.30, 4.442), v(0.05, 0.25, 0.29), ACCENT);
    }
    crate::plate::pocket(&mut m, NUMBER_PLATE, CHROME);
    // Its name along the sill, on white whatever its paint is.
    HULL.wear(&mut m, &livery::field((3.10, 0.235), 0.02, PLATE), (0.372, -0.10), livery::FIELD);
    let mut name = Shape::new();
    name.add(&livery::spaced(Face::Deco, "ALBATROSS", 0.170, 2.10, ink), Transform::from_scale(v(1.30, 1.0, 1.0)));
    HULL.wear(&mut m, &name, (0.375, -0.10), livery::OVER);
    // The mouth: hardly one at all.
    m.surface(Surface::Lit).cube(v(0.0, 0.40, -4.56), v(0.10, 0.05, 0.06), RUBBER);
    // Seams of the long bonnet, and a badge.
    for z in [BONNET.0, BONNET.1] {
        let points: Vec<Vec3> = (0..=16).map(|i| HULL.at(z, 0.42 + i as f32 / 16.0 * 0.58)).collect();
        for pair in points.windows(2) {
            for side in [-1.0, 1.0] {
                let flip = v(side, 1.0, 1.0);
                m.rod(pair[0] * flip, pair[1] * flip, 0.006, 3, SEAL);
            }
        }
    }
    m.cube(v(0.0, 0.80, -2.0), v(0.10, 0.02, 0.9), PAINT);
    m
}

/// A tall clear shield as on a motorcycle. Glass in this world can't be seen through, so there is
/// only its edge, which passes over the driver's eyes, and two gleams for those who come towards it.
fn shield(m: &mut Shape) {
    // `round` goes from -1 to 1 along it, and `up` from its foot to its top.
    let point = |round: f32, up: f32| {
        let a = round * 1.2;
        let foot = on_the_arch(v(0.0, 1.13, 0.30), 0.40, a.sin() * 0.37, (1.0 - a.cos()) * 0.16);
        // Its top is as high as if it stood on the metal.
        let high = 1.30 - 0.046 * round * round;
        v(foot.x * (1.0 - up * 0.14), foot.y + (high - foot.y) * up, foot.z + up * 0.15)
    };
    m.surface(Surface::Lit);
    const PARTS: i32 = 16;
    for i in 0..PARTS {
        let at = |i: i32| point(i as f32 / PARTS as f32 * 2.0 - 1.0, 1.0);
        m.rod(at(i), at(i + 1), 0.004, 5, CHROME);
    }
    for side in [-1.0, 1.0] {
        m.rod(point(side, 0.0), point(side, 1.0), 0.004, 5, CHROME);
    }
    for (from, wide) in [(-0.62, 0.16), (-0.36, 0.06)] {
        let lean = 0.30;
        for i in 0..4 {
            let (low, high) = (0.08 + i as f32 * 0.20, 0.28 + i as f32 * 0.20);
            let (l, h) = (from + low * lean, from + high * lean);
            m.quad(point(l + wide, low), point(l, low), point(h, high), point(h + wide, high), 0xFFFFFF);
        }
    }
}
