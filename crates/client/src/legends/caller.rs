//! The Shot Caller, the legendary car of the Rough Side: a long convertible with more
//! coats of paint than the block has windows, that hops on its hydraulics.

use super::*;
use crate::{
    bodywork::{Hull, lamp, mirror},
    lettering::{Face, letters_in},
    rough::crew,
    scene::{DARK, LAMP, TAIL},
    signs,
};

const EMERALD: Rgb = 0x12876A;
const GOLD: Rgb = 0xE8B23A;
const CREAM: Rgb = 0xFFF1D6;
/// The club's cars glow lime, cyan and violet. Nobody else gets gold.
const GLOW: Rgb = 0xFFC23C;
const PLATE: Vec3 = Vec3::new(0.0, 0.62, 2.657);
pub const LIGHT: Underglow = Underglow { half: (0.96, 2.66), colors: [GLOW, 0xFFE9A8] };

pub const HULL: Hull = Hull {
    half: (0.96, 2.68),
    sill: 0.17,
    belt: &[(-2.68, 0.72), (-2.4, 0.79), (-0.9, 0.83), (0.9, 0.84), (2.1, 0.88), (2.68, 0.84)],
    crown: 0.03,
    corners: (0.14, 0.12),
    arches: [(-1.70, 0.36), (1.60, 0.34)],
    axle: 0.31,
    flare: 0.0,
    hole: Some((0.80, -0.55, 1.40)),
    bed: None,
};

pub fn make() -> Make {
    Make {
        paint: EMERALD,
        fit: Fit {
            front: (0.84, -1.70, 0.32),
            exhaust: v(0.62, 0.24, 2.85),
            camera: (2.35, 7.1),
            eye: v(-0.38, 1.10, 0.36),
            hood: v(0.0, 1.16, -0.75),
        },
        rear: (0.84, 1.60, 0.32, 0.20),
        hollow: (0.80, -0.55, 1.40),
        room: (0.30, 0.83, 1.45, 0.82),
        plate: PLATE,
        mirror: v(1.00, 0.96, -0.378),
        open: true,
        body,
        wheel: |radius, _, side| crew::wires(Vec3::ZERO, radius, side),
    }
}

fn body(paint: Rgb) -> Shape {
    let hull = &HULL;
    let mut m = hull.build(paint);
    sides(&mut m);
    for z in [-0.58, 0.72] {
        hull.seam(&mut m, z, (0.05, 1.0));
        let y = curve(SPEAR, z);
        hull.parts(&mut m, z, (y - 0.040, y + 0.030), 0.016);
    }
    m.cube(hull.on_side(0.52, 0.90) + Vec3::X * 0.010, v(0.03, 0.025, 0.16), CHROME);
    hull.band(&mut m, (0.185, 0.25), 0.020, |z| z.abs() < 1.15, CHROME);
    hull.band(&mut m, (0.32, 0.48), 0.085, |z| z.abs() > 2.45, CHROME);
    mirror(&mut m, v(0.90, 0.93, -0.44), 0xE8E2F0);
    for x in [0.52, 0.76] {
        lamp(&mut m, v(x, 0.61, -2.675), 0.078, true, LAMP);
    }
    // Fins, each with two lamps like bullets.
    m.surface(Surface::Paint);
    m.block_at(0.86, (0.80, 1.06), (0.055, 1.55, 2.68), (0.025, 2.38, 2.72), paint);
    m.surface(Surface::Lit);
    m.bar(v(0.86, 0.90, 1.75), v(0.86, 1.065, 2.42), 0.014, 5, CHROME);
    for y in [0.78, 0.93] {
        lamp(&mut m, v(0.86, y, 2.72), 0.055, false, TAIL);
    }
    // The windscreen stands up straight in a chrome frame.
    let (foot, head) = (v(0.82, 0.83, -0.56), v(0.74, 1.24, -0.28));
    m.surface(Surface::Lit);
    m.bar(foot, head, 0.022, 7, CHROME);
    m.bar(head, v(0.0, head.y, head.z - 0.04), 0.022, 7, CHROME);
    // The roof, folded away behind the seats, and the reason for the noise.
    m.block_at(0.0, (0.84, 0.95), (0.80, 1.42, 1.78), (0.74, 1.46, 1.74), CREAM);
    // It is upholstered towards the seats.
    m.block_at(0.0, (0.95, 1.28), (0.80, 1.40, 1.70), (0.72, 1.53, 1.69), CREAM);
    for i in 0..6 {
        let x = 0.065 + i as f32 * 0.125;
        m.bar(v(x, 0.955, 1.392), v(x * 0.917, 1.258, 1.514), 0.011, 4, GOLD);
    }
    let back = |x: f32, y: f32| v(x, y, 1.704 - (y - 0.95) * 0.030);
    m.quad(back(0.0, 0.96), back(0.76, 0.96), back(0.70, 1.265), back(0.0, 1.265), DARK);
    for (x, place) in SPEAKERS {
        m.add(&cone(x), Transform::from_translation(place).with_rotation(Quat::from_rotation_x(PI / 2.0 - 0.030)));
    }
    m.bar(v(0.62, 0.24, 2.52), v(0.62, 0.24, 2.80), 0.045, 9, CHROME);
    m.mirrored();
    hull.underneath(&mut m, v(0.62, 0.24, 2.85), true);

    // Glass in this world can't be seen through, so there are only two gleams on it, for those who come towards it.
    m.surface(Surface::Lit);
    let pane = |x: f32, up: f32| {
        let side = (x / foot.x).abs();
        let (low, high) = (v(x, foot.y + 0.02 * (1.0 - side), foot.z - 0.06 * (1.0 - side)), v(x * head.x / foot.x, head.y, head.z - 0.04 * (1.0 - side)));
        low.lerp(high, up)
    };
    for (from, wide) in [(0.20, 0.10), (0.13, 0.03)] {
        let (low, high) = (0.12, 0.88);
        m.quad(pane(from + wide, low), pane(from, low), pane(from + 0.36, high), pane(from + wide + 0.36, high), 0xFFFFFF);
    }
    m.cube(v(0.0, 0.61, -2.66), v(0.80, 0.16, 0.05), RUBBER);
    for i in 0..13 {
        m.cube(v(-0.37 + i as f32 * 0.062, 0.61, -2.69), v(0.02, 0.15, 0.015), CHROME);
    }
    crate::plate::pocket(&mut m, PLATE, CHROME);
    lids(&mut m);
    // A crown on the nose, because of course.
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU;
        let foot = v(a.sin() * 0.045, 0.80, -2.52 + a.cos() * 0.045);
        m.bar(foot, foot + v(a.sin() * 0.02, 0.09, a.cos() * 0.02), 0.012, 4, GOLD);
    }
    m.lathe(v(0.0, 0.79, -2.52), &[(0.06, 0.0), (0.06, 0.03), (0.0, 0.03)], 10, |_| GOLD);
    // The spare wheel, dressed up, leans on the boot.
    let mut spare = Shape::new();
    spare.lathe(Vec3::ZERO, &[(0.0, -0.07), (0.29, -0.07), (0.30, 0.03), (0.24, 0.08), (0.10, 0.09), (0.0, 0.10)], 20, |i| {
        [CREAM, CREAM, GOLD, paint, GOLD][i.min(4)]
    });
    m.add(&spare, Transform::from_xyz(0.0, 1.17, 2.34).with_rotation(Quat::from_rotation_x(1.15)));
    for side in [-1.0, 1.0] {
        m.rod(v(side * 0.80, 0.86, 2.20), v(side * 0.92, 1.75, 2.55), 0.007, 4, CHROME);
        m.sphere(v(side * 0.92, 1.75, 2.55), Vec3::splat(0.035), (5, 7), |_, _| GOLD);
    }
    tubes(&mut m, &LIGHT, HULL.sill);
    m
}

/// How large the speakers behind the seats are, and where. The other side has the same.
const SPEAKERS: [(f32, Vec3); 2] = [(0.140, Vec3::new(0.47, 1.112, 1.712)), (0.062, Vec3::new(0.19, 1.165, 1.712))];

/// What moves of them, for both sides, as it is without any music.
pub fn cones() -> Shape {
    let mut m = Shape::new();
    for (r, place) in SPEAKERS {
        let mut it = Shape::new();
        it.lathe(Vec3::ZERO, &[(r * 0.71, r * 0.03), (r * 0.30, -r * 0.17), (r * 0.26, -r * 0.07), (0.0, r * 0.05)], 18, |i| [0x5B4C7C, GOLD, GOLD][i]);
        m.add(&it, Transform::from_translation(place).with_rotation(Quat::from_rotation_x(PI / 2.0 - 0.030)));
    }
    m.mirrored();
    m
}

/// What is in the boot: more speakers, the pumps that it hops on, and light.
pub fn load(m: &mut Shape, floor: f32, wide: f32, (front, back): (f32, f32)) {
    let middle = (front + back) / 2.0;
    m.lit();
    // A board at the front, leaning back, so that whoever is behind sees all of it.
    let board = Transform::from_xyz(0.0, floor + 0.20, front + 0.20).with_rotation(Quat::from_rotation_x(-0.42));
    let mut it = Shape::new();
    it.cube(Vec3::ZERO, v(wide * 1.9, 0.34, 0.05), DARK);
    for x in [-1.0, 1.0] {
        it.add(&cone(0.150), Transform::from_xyz(x * wide * 0.56, 0.0, 0.03).with_rotation(Quat::from_rotation_x(PI / 2.0)));
    }
    it.cube(v(0.0, 0.0, 0.035), v(0.24, 0.20, 0.03), CHROME);
    for i in 0..5 {
        it.cube(v(0.0, -0.07 + i as f32 * 0.035, 0.055), v(0.20, 0.014, 0.012), GOLD);
    }
    m.add(&it, board);
    // Two pumps and their batteries.
    for x in [-1.0, 1.0] {
        let z = middle + 0.17;
        m.bar(v(x * 0.10, floor + 0.09, z), v(x * 0.36, floor + 0.09, z), 0.07, 9, CHROME);
        m.bar(v(x * 0.36, floor + 0.09, z), v(x * 0.40, floor + 0.09, z), 0.08, 9, GOLD);
        m.cube(v(x * 0.56, floor + 0.08, z), v(0.17, 0.14, 0.20), CREAM);
        m.cube(v(x * 0.56, floor + 0.155, z), v(0.15, 0.012, 0.18), EMERALD);
    }
    m.glowing();
    for x in [-1.0, 1.0] {
        m.bar(v(x * (wide - 0.03), floor + 0.17, front + 0.05), v(x * (wide - 0.03), floor + 0.17, back - 0.05), 0.012, 4, GLOW);
    }
    m.bar(v(-wide + 0.03, floor + 0.17, back - 0.03), v(wide - 0.03, floor + 0.17, back - 0.03), 0.012, 4, GLOW);
}

/// What the sign in the lid of the boot can say.
pub const WORDS: [[&str; 2]; 6] = [["BOOM", "SERVICE"], ["TRUNK", "FUNK"], ["SUB", "PAR"], ["BASS", "CLASS"], ["LOW &", "SLOW"], ["DROP", "ZONE"]];

/// Hangs it under the lid, which begins at its hinge and ends at its lip.
pub fn sign(lid: &mut Shape, lip: Vec3, words: usize) {
    let (pink, blue) = (0xFF4FA8, 0x4FE3FF);
    let mut m = Shape::new();
    m.lit().cube(v(0.0, 0.0, -0.012), v(1.24, 0.60, 0.02), DARK);
    signs::tube(&mut m, Vec3::ZERO, (1.18, 0.54), signs::Corner::Round(0.09), 0.02, 0.016, GLOW);
    m.glowing();
    for ((text, y), color) in WORDS[words % WORDS.len()].into_iter().zip([0.122, -0.122]).zip([pink, blue]) {
        // The same height for both, unless a long word doesn't fit.
        let mut word = Shape::new();
        word.glowing();
        let wide = letters_in(&mut word, Face::Tube, text, 0.42, color);
        let size = (1.02 / wide).min(1.0);
        m.add(&word, Transform::from_xyz(0.0, y, 0.012).with_scale(Vec3::splat(size)));
    }
    // It lies under the metal and looks down, with its top at the lip.
    let along = lip.normalize();
    let out = along.cross(Vec3::X).normalize();
    let out = if out.y > 0.0 { -out } else { out };
    let turn = Quat::from_mat3(&Mat3::from_cols(Vec3::X, along, Vec3::X.cross(along)));
    lid.add(&m, Transform::from_translation(lip * 0.5 + out * 0.07).with_rotation(turn));
    lid.lit();
}

fn cone(r: f32) -> Shape {
    let mut m = Shape::new();
    m.lathe(Vec3::ZERO, &[(r, 0.0), (r * 0.93, r * 0.17), (r * 0.80, r * 0.13), (r * 0.72, r * 0.02)], 18, |i| if i < 2 { GOLD } else { RUBBER });
    m.lathe(Vec3::ZERO, &[(r * 0.72, r * 0.02), (r * 0.30, -r * 0.20), (r * 0.26, -r * 0.10), (0.0, r * 0.02)], 18, |i| [0x4A3D66, GOLD, GOLD][i]);
    m
}

/// The chrome line along the side: over the front wheel, down through the door, and up over the back wheel.
const SPEAR: &[(f32, f32)] = &[(-2.68, 0.640), (-1.72, 0.728), (0.42, 0.405), (1.52, 0.742), (2.68, 0.690)];
/// From gold to dusk, like the sky behind the last hole.
const FADE: [Rgb; 6] = [0xFFE08A, 0xFFC23C, 0xFF9A45, 0xF56A5C, 0xC8478A, 0x7A3C9A];
const CANDY: Rgb = 0x0A5560;

/// A place on the side by its height, `out` in front of the paint.
fn on(z: f32, y: f32, out: f32) -> Vec3 {
    let low = HULL.bottom(0.0, z);
    let high = curve(HULL.belt, z);
    HULL.on_side(z, ((y - low) / (high - low)).clamp(0.0, 1.0)) + Vec3::X * out
}

fn sides(m: &mut Shape) {
    let zs: Vec<f32> = (0..=64).map(|i| 2.60 - i as f32 * 5.20 / 64.0).collect();
    let mut along = |from: &dyn Fn(f32) -> f32, to: &dyn Fn(f32) -> f32, out: f32, steps: usize, color: Rgb| {
        let rows: Vec<Vec<Vec3>> = (0..=steps)
            .map(|k| zs.iter().map(|&z| on(z, from(z) + (to(z) - from(z)) * k as f32 / steps as f32, out + bent(z))).collect())
            .collect();
        m.skin(&rows, |_, _| Some(color));
    };
    let spear = |z: f32| curve(SPEAR, z);
    // Darker below, the way a sunset has the ground.
    along(&|z| HULL.bottom(0.0, z) + 0.02, &spear, 0.005, 6, CANDY);
    along(&|z| spear(z) - 0.004, &|z| spear(z) + 0.024, 0.016, 1, GOLD);
    along(&|z| spear(z) - 0.034, &|z| spear(z) - 0.020, 0.0135, 1, CREAM);
    // Scales that grow out of the line, and get lost towards the back.
    const R: f32 = 0.058;
    for row in 0..5 {
        for i in 0..32 {
            let z = -2.40 + (i as f32 + if row % 2 == 0 { 0.0 } else { 0.5 }) * R * 2.0;
            let share = (z + 2.40) / 3.35;
            let up = 0.028 + R + row as f32 * R;
            // More of them where there is more room.
            let ragged = ((i * 7 + row * 5) % 4) as f32 * 0.16;
            let most = 4.4 * (1.0 - share.min(1.0)).powf(0.55) + ragged;
            if [-R, 0.0, R].iter().any(|d| curve(SPEAR, z + d) + up + R > curve(HULL.belt, z + d) - 0.012) || row as f32 > most - 0.7 {
                continue;
            }
            let k = (share * 5.4 + row as f32 * 0.15) as usize;
            scale(m, z, up, R, FADE[k.min(5)], FADE[(k + 1).min(5)]);
        }
    }
}

/// Near the wheels the side is made of larger pieces, and what is painted on it has to stay in front of them.
fn bent(z: f32) -> f32 {
    if HULL.arches.iter().any(|(at, r)| (z - at).abs() < r + 0.25) || z.abs() > 2.1 { 0.007 } else { 0.0 }
}

/// One scale, round on top, `up` over the line. It leaves room for those beside and below it.
fn scale(m: &mut Shape, z: f32, up: f32, r: f32, color: Rgb, edge: Rgb) {
    let mut around = Vec::new();
    for i in 0..=8 {
        let a = i as f32 / 8.0 * PI;
        around.push((a.cos(), a.sin()));
    }
    for (side, up) in [(-1.0, [0.0, 0.5, 1.0]), (1.0, [1.0, 0.5, 0.0])] {
        for (n, share) in up.into_iter().enumerate() {
            if side > 0.0 && n == 0 {
                continue;
            }
            // Around the middle of a neighbor in the row below.
            let a: f32 = share * PI / 2.0;
            around.push((side * (1.0 - a.sin()), -1.0 + a.cos()));
        }
    }
    let at = |(dz, dy): (f32, f32), size: f32| {
        let z = z + dz * r * size;
        on(z, curve(SPEAR, z) + up + dy * r * size, 0.005 + bent(z))
    };
    let middle = at((0.0, 0.0), 1.0);
    for i in 0..around.len() - 1 {
        let (a, b) = (around[i], around[i + 1]);
        if i < 8 {
            m.quad(at(a, 0.95), at(a, 0.66), at(b, 0.66), at(b, 0.95), edge);
            m.tri(middle, at(b, 0.66), at(a, 0.66), color);
        } else {
            m.tri(middle, at(b, 0.95), at(a, 0.95), color);
        }
    }
}

/// Painted onto the lids in front and at the back: rays of the same evening.
fn lids(m: &mut Shape) {
    let on = |x: f32, z: f32, out: f32| {
        let bow = HULL.crown * (1.0 - (x / (HULL.half.0 * 0.925)).powi(2));
        v(x, curve(HULL.belt, z) + bow + out, z)
    };
    // Each is a strip from `z.0` to `z.1` that gets wider, or narrower.
    let mut ray = |z: (f32, f32), x: (f32, f32), w: (f32, f32), out: f32, color: Rgb| {
        for side in [-1.0, 1.0] {
            for i in 0..14 {
                let p = |k: usize, e: f32| {
                    let t = k as f32 / 14.0;
                    on((x.0 + (x.1 - x.0) * t) * side + e * (w.0 + (w.1 - w.0) * t) / 2.0, z.0 + (z.1 - z.0) * t, out)
                };
                m.quad(p(i + 1, -1.0), p(i + 1, 1.0), p(i, 1.0), p(i, -1.0), color);
            }
        }
    };
    for (i, color) in FADE.into_iter().enumerate().take(5) {
        let x = 0.10 + i as f32 * 0.145;
        ray((-2.44, -0.72 - i as f32 * 0.17), (x * 0.86, x), (0.105, 0.012), 0.010, color);
        ray((1.86, 2.60 - i as f32 * 0.05), (x * 1.04, x * 0.72), (0.120, 0.070), 0.010, color);
    }
}
