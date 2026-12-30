//! Cars that have stood here for a while, and what the street has done to them since.

use std::f32::consts::{PI, TAU};

use super::{street::{CROSSING, lamps, to_crossing, under_deck}, *};
use crate::{
    bodywork::{self, SALOON, SHADE, VAN},
    scene::{CHROME, DARK},
};

/// What is left of the paint.
const TIRED: [Rgb; 8] = [0x7E8FA8, 0xA8845E, 0x6F9088, 0x9A7A98, 0xB9A07E, 0x6A6F98, 0x8C9A70, 0xB07A5C];
const PRIMER: Rgb = 0x8A7F8C;
const BRICKS: Rgb = 0xA8604C;
/// How far from the middle of the road they stand, right behind the barrier.
const CURB: f32 = 14.75;

/// A car as long as it takes: with its lamps off, and one story to tell.
pub fn car(seed: i32) -> Shape {
    let r = |i: i32| rand(seed, i + 40);
    let paint = any(&TIRED, r(1));
    let story = (r(2) * 7.0) as i32;
    if story == 0 {
        return covered(any(&[0x8E93B8, 0xA89A86, 0x7C9A98], r(3)));
    }
    let van = r(4) > 0.86;
    let style = (r(5) * 30.0) as u32;
    let (hull, axles, wheel) = if van { (&VAN, [-1.62, 1.62], (0.90, 0.36)) } else { (&SALOON, [-1.364, 1.364], (0.80, 0.33)) };
    let whole = if van { bodywork::van(paint, style) } else { bodywork::saloon(paint, (r(6) * 3.0) as u32, style) };
    let whole = crate::rides::rolling(whole, crate::tires::plainly(|| crate::garage::turning(if van { sim::CarKind::Van } else { sim::CarKind::Sedan })));
    // Without its wheels, if they were good ones.
    let bricks = story == 1;
    let gone = |p: Vec3| p.x.abs() > wheel.0 - 0.17 && axles.iter().any(|z| v(0.0, p.y - wheel.1, p.z - z).length() < wheel.1 + 0.012);
    let mut m = Shape::new();
    for mut face in whole.faces() {
        if bricks && face.at.iter().all(|&p| gone(p)) {
            continue;
        }
        if face.colors[0][3] == 0.0 {
            face.colors.iter_mut().for_each(|c| *c = [c[0] * 0.30, c[1] * 0.30, c[2] * 0.34, 1.0]);
        }
        m.put(&face);
    }
    let mut on = Shape::new();
    match story {
        1 => {
            for z in axles {
                for i in 0..3 {
                    on.cube(v(wheel.0 - 0.12, 0.05 + i as f32 * 0.105, z), v(0.24, 0.09, if i % 2 == 0 { 0.42 } else { 0.36 }), BRICKS);
                }
                on.rod(v(wheel.0 - 0.06, 0.36, z), v(wheel.0 + 0.02, 0.36, z), 0.11, 9, RUST);
            }
            on.mirrored();
        }
        2 | 3 => {
            // A door from another car, a wing from a third.
            let doors = if van { [(-1.0, 0.2), (-2.3, -2.02)] } else { [(-0.72, 0.34), (1.76, 2.06)] };
            hull.panel(&mut on, doors[0], (0.06, 0.98), any(&TIRED, (r(1) + 0.4).fract()));
            if story == 3 {
                hull.panel(&mut on, doors[1], (0.2, 0.96), PRIMER);
            }
            on.mirrored();
        }
        4 => {
            // It is not going anywhere, and it has been told so a few times.
            let z = axles[0];
            let mut clamp = Shape::new();
            clamp.lathe(Vec3::ZERO, &[(wheel.1 * 0.80, 0.0), (wheel.1 * 0.78, 0.07), (0.0, 0.09)], 14, |_| AMBER);
            let turn = Quat::from_rotation_z(-PI / 2.0);
            on.add(&clamp, Transform::from_xyz(wheel.0 + 0.13, wheel.1, z).with_rotation(turn));
            on.cube(v(wheel.0 + 0.1, wheel.1, z), v(0.2, 0.13, wheel.1 * 2.3), AMBER);
            on.cube(v(wheel.0 + 0.2, wheel.1, z), v(0.08, 0.2, 0.2), DARK);
            on.mirrored();
            let (y, z) = if van { (1.42, -2.44) } else { (1.03, -0.78) };
            for i in 0..4 {
                let mut ticket = Shape::new();
                ticket.quad(v(-0.08, -0.12, 0.0), v(-0.08, 0.12, 0.0), v(0.08, 0.12, 0.0), v(0.08, -0.12, 0.0), CREAM);
                let lean = Quat::from_rotation_y(0.0) * Quat::from_rotation_x(if van { 0.4 } else { 0.95 }) * Quat::from_rotation_z((i - 2) as f32 * 0.16);
                on.add(&ticket, Transform::from_xyz(-0.52 + i as f32 * 0.21, y, z - 0.03).with_rotation(lean));
            }
        }
        5 => {
            // Signed on both sides.
            let (at, size, tilt) = if van { (v(0.0, 0.86, 0.0), Vec2::new(2.3, 0.62), 0.03) } else { (v(0.0, 0.60, 0.0), Vec2::new(1.75, 0.42), 0.02) };
            for side in [-1.0_f32, 1.0] {
                let mut name = Shape::new();
                wall::throw_up(&mut name, Vec3::ZERO, size, tilt, any(&shops::NAMES, r(8)), any(&shops::CANS, r(9)));
                let x = hull.on_side(0.0, 0.7).x + 0.025;
                on.add(&name, Transform::from_translation(at + Vec3::X * side * x).with_rotation(Quat::from_rotation_y(side * PI / 2.0)));
            }
        }
        _ => {}
    }
    m.add(&on, Transform::IDENTITY);
    m.add(&bottom(hull.half.0 + 0.05, hull.half.1 + 0.05), Transform::IDENTITY);
    m
}

/// The dark patch under it.
fn bottom(w: f32, l: f32) -> Shape {
    let mut m = Shape::new();
    bodywork::grounded(&mut m, w, l);
    m
}

/// Somebody's treasure under a cloth, tied down with a rope.
fn covered(cloth: Rgb) -> Shape {
    // Half its width, front and back, how high, and how deep the folds are.
    let rings = [
        (0.97, -2.27, 2.25, 0.14, 0.055), (0.95, -2.25, 2.23, 0.45, 0.035), (0.91, -2.18, 2.20, 0.74, 0.012), (0.85, -2.02, 2.12, 0.90, 0.0),
        (0.80, -1.05, 1.75, 0.98, 0.0), (0.74, -0.62, 1.42, 1.22, 0.0), (0.64, -0.30, 1.05, 1.42, 0.0), (0.45, -0.10, 0.85, 1.48, 0.0), (0.0, 0.35, 0.4, 1.49, 0.0),
    ];
    const AROUND: usize = 56;
    let soft = |a: f32, power: f32| a.signum() * a.abs().powf(power);
    let ring = |(w, front, back, y, fold): (f32, f32, f32, f32, f32)| -> Vec<Vec3> {
        (0..=AROUND).map(|i| {
            let a = (i % AROUND) as f32 / AROUND as f32 * TAU;
            let out = 1.0 + fold * (a * 14.0).sin();
            let (middle, long) = ((front + back) / 2.0, (back - front) / 2.0);
            v(soft(a.cos(), 0.42) * w * out, y, middle - soft(a.sin(), 0.42) * long * out)
        }).collect()
    };
    let mut m = Shape::new();
    m.skin(&rings.map(ring), |_, _| Some(cloth));
    for z in [-1.36, 1.36] {
        for x in [-0.78, 0.78] {
            m.wheel(v(x, 0.32, z), 0.32, 0.2, CHROME);
        }
    }
    let mut rope = Shape::new();
    for z in [-1.15, 1.45] {
        let path = [v(0.95, 0.42, z), v(0.90, 0.80, z), v(0.80, 0.99, z), v(0.0, 1.03, z)];
        for pair in path.windows(2) {
            rope.rod(pair[0], pair[1], 0.022, 5, CREAM);
        }
    }
    rope.mirrored();
    m.add(&rope, Transform::IDENTITY);
    m.add(&bottom(0.98, 2.3), Transform::IDENTITY);
    m
}

/// Where the ones along the curb stand: side, and distance along the road. The rest of the block leaves them room.
pub fn places() -> impl Iterator<Item = (i32, f32, f32)> {
    /// Where the club stands about, or others have their own things out.
    const TAKEN: [(f32, f32, f32); 9] = [
        (1.0, 236.0, 274.0), (1.0, 1040.0, 1078.0), (1.0, 1180.0, 1232.0), (1.0, 2108.0, 2166.0), (-1.0, 2108.0, 2146.0),
        (1.0, 2530.0, 2620.0), (-1.0, 2536.0, 2596.0), (-1.0, 1704.0, 1722.0), (1.0, 1462.0, 1498.0),
    ];
    (0..2 * 440).filter_map(|i| {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let s = 60.0 + (i / 2) as f32 * 6.4 + (rand(i, 21) - 0.5) * 0.8;
        // They stand in threes and fours, then there is room again.
        let full = rand((s / 52.0) as i32 * 2 + i % 2, 22) < 0.42 && rand(i, 23) < 0.80;
        let free = full && s < 2940.0 && to_crossing(s) > CROSSING + 7.0 && !under_deck(s, 8.0) && !wall::hides(side, s)
            && !lamps().any(|(x, at)| x == side && (at - s).abs() < 3.1)
            && !TAKEN.iter().any(|t| t.0 == side && (t.1..t.2).contains(&s));
        free.then_some((i, side, s))
    })
}

pub(super) fn build(plot: &mut Plot) {
    let clear = std::mem::take(&mut plot.clear);
    for (i, side, s) in places() {
        if clear.iter().any(|c| c.0 == side && (c.1..c.2).contains(&s)) {
            continue;
        }
        let turn = if side > 0.0 { 0.0 } else { PI } + (rand(i, 24) - 0.5) * 0.05;
        plot.later(side * (CURB + rand(i, 25) * 0.15), 0.14 - SHADE + 0.03, s, turn, move || car(i + 7));
    }
}
