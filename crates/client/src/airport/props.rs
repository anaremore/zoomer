//! What stands about in more than one place of the airport: signs, containers, tugs, lamps, cones, and who works here.
//! The front of everything is +z, which is where the drivers come from, and its foot is at 0.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::{AMBER, BLUE, CREAM, DARK, LAMP, MINT, ORANGE, STEEL, TAR, YELLOW, hall, rand, v};
use crate::{
    art::{Rgb, Shape},
    crowd::{Seat, Way},
    lettering::Face,
    people::{Character, rig::Joint},
    signs::{Corner, Icon, board, icon, write},
};

/// As large as most signs here are.
pub const SIGN: (f32, f32) = (17.0, 3.2);

/// A sign as they hang in airports, around its middle: a picture on yellow, a big line, and a small one that is no help.
pub fn sign((w, h): (f32, f32), which: Icon, big: &str, small: &str) -> Shape {
    let mut m = Shape::new();
    board(&mut m, Vec3::ZERO, (w, h), Corner::Round(h * 0.08), (0.4, h * 0.05), CREAM, DARK);
    let tile = h * 0.76;
    let x = -w / 2.0 + h / 2.0;
    crate::signs::sheet(&mut m, v(x, 0.0, 0.02), (tile, tile), Corner::Round(h * 0.06), YELLOW);
    icon(&mut m, which, v(x, 0.0, 0.05), tile * 0.8, (DARK, YELLOW));
    let (from, to) = (-w / 2.0 + h, w / 2.0 - h * 0.18);
    let (middle, most) = ((from + to) / 2.0, to - from);
    // Bright in any light, as they are lit from within.
    m.glowing();
    if small.is_empty() {
        write(&mut m, Face::Road, big, v(middle, 0.0, 0.05), h * 0.9, most, YELLOW);
    } else {
        write(&mut m, Face::Road, big, v(middle, h * 0.14, 0.05), h * 0.90, most, YELLOW);
        write(&mut m, Face::Road, small, v(middle, -h * 0.31, 0.05), h * 0.37, most, CREAM);
    }
    m.lit();
    back(&mut m, (w, h), 0.4, BEHIND.iter().find(|b| b.0 == big).map_or("", |b| b.1));
    m
}

/// What some of the signs say to whoever comes the other way, looks into the mirror, or has turned round for a ball.
const BEHIND: [(&str, &str); 9] = [
    ("DEPARTURES", "YOU HAVE JUST LEFT"),
    ("KISS AND DRIVE", "WRONG WAY, RIGHT IDEA"),
    ("JET BLAST", "THAT TICKLED"),
    ("LOST LUGGAGE", "NOT YOURS EITHER"),
    ("NO SMOKING", "YOUR BALL IS BEHIND YOU"),
    ("RUNWAY 18", "TAKE OFF YOUR HAT"),
    ("NO STOPPING", "WRONG WAY, RIGHT IDEA"),
    ("OBJECTS IN MIRROR", "HELLO, MIRROR"),
    ("NOW BOARDING ALL ROWS", "YOUR BALL IS BEHIND YOU"),
];

/// The other side of a board that is so thick: a sheet of steel, two ribs, and a brace or a few words between them.
pub fn back(m: &mut Shape, (w, h): (f32, f32), thick: f32, says: &str) {
    let mut it = Shape::new();
    crate::signs::sheet(&mut it, Vec3::Z * 0.02, (w * 0.985, h * 0.94), Corner::Round(h * 0.06), 0x55607A);
    for y in [-h * 0.32, h * 0.32] {
        it.cube(v(0.0, y, 0.09), v(w * 0.96, h * 0.07, 0.18), STEEL);
    }
    if says.is_empty() {
        it.rod(v(-w * 0.33, -h * 0.3, 0.1), v(w * 0.33, h * 0.3, 0.1), h * 0.03, 5, STEEL);
    } else {
        write(&mut it, Face::Road, says, v(0.0, 0.0, 0.04), h * 0.52, w * 0.66, YELLOW);
    }
    m.add(&it, Transform::from_xyz(0.0, 0.0, -thick).with_rotation(Quat::from_rotation_y(PI)));
}

/// The same on two legs, with its lower edge at `low`.
pub fn standing(size: (f32, f32), low: f32, which: Icon, big: &str, small: &str) -> Shape {
    let mut m = Shape::new();
    m.add(&sign(size, which, big, small), Transform::from_xyz(0.0, low + size.1 / 2.0, 0.0));
    for x in [-size.0 * 0.36, size.0 * 0.36] {
        m.cube(v(x, (low + size.1) / 2.0, -0.6), v(0.36, low + size.1, 0.36), STEEL);
        m.cube(v(x, 0.15, -0.6), v(1.0, 0.3, 1.4), TAR);
    }
    m
}

/// A flat outline, counter-clockwise from the front and seen whole from its first corner, from `back` to `front`.
pub fn prism(m: &mut Shape, outline: &[(f32, f32)], (back, front): (f32, f32), color: Rgb) {
    let p = |i: usize, z: f32| v(outline[i % outline.len()].0, outline[i % outline.len()].1, z);
    for i in 0..outline.len() {
        m.quad(p(i, back), p(i + 1, back), p(i + 1, front), p(i, front), color);
        if i > 0 && i + 1 < outline.len() {
            m.tri(p(0, front), p(i, front), p(i + 1, front), color).tri(p(0, back), p(i + 1, back), p(i, back), color);
        }
    }
}

/// A container for the belly of a plane, with one corner cut off.
pub fn container(color: Rgb) -> Shape {
    let mut m = Shape::new();
    let outline = [(1.6, 0.12), (1.6, 2.6), (-1.6, 2.6), (-1.6, 1.0), (-0.95, 0.12)];
    prism(&mut m, &outline, (-1.2, 1.2), color);
    m.cube(v(0.2, 0.06, 0.0), v(2.9, 0.12, 2.5), TAR);
    for z in [-1.2f32, 1.2] {
        let trim = if color == CREAM { BLUE } else { CREAM };
        m.cube(v(0.32, 1.5, z), v(2.2, 0.36, 0.06), trim).cube(v(0.32, 0.7, z), v(0.14, 1.0, 0.06), trim);
        m.cube(v(0.0, 2.54, z), v(3.24, 0.14, 0.1), trim);
    }
    m
}

/// What pulls everything here.
pub fn tug(color: Rgb) -> Shape {
    let mut m = Shape::new();
    for z in [-1.1, 1.15] {
        m.wheel(v(-0.95, 0.42, z), 0.42, 0.36, CREAM).wheel(v(0.95, 0.42, z), 0.42, 0.36, CREAM);
    }
    m.block((0.3, 0.95), (0.98, -2.0, 1.9), (0.92, -1.9, 1.8), color);
    m.block((0.95, 1.2), (0.86, -1.8, -0.5), (0.78, -1.6, -0.55), color);
    m.cube(v(0.0, 0.5, 1.95), v(1.7, 0.3, 0.12), DARK).cube(v(0.0, 0.5, -2.02), v(1.7, 0.3, 0.12), DARK);
    m.cube(v(0.0, 1.05, 0.55), v(1.3, 0.24, 0.6), DARK).cube(v(0.0, 1.45, 0.9), v(1.3, 0.7, 0.16), DARK);
    for (x, z) in [(-0.8, -0.45), (0.8, -0.45), (-0.8, 1.1), (0.8, 1.1)] {
        m.rod(v(x, 0.9, z), v(x, 2.15, z), 0.06, 4, DARK);
    }
    m.cube(v(0.0, 2.2, 0.32), v(1.9, 0.1, 1.9), color);
    m.glowing();
    m.cube(v(0.0, 2.34, 0.32), v(0.3, 0.18, 0.3), AMBER);
    for x in [-0.6, 0.6] {
        m.cube(v(x, 0.75, -2.0), v(0.3, 0.18, 0.06), LAMP);
    }
    m.lit();
    m
}

/// A flat cart for a container.
pub fn dolly() -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 0.55, 0.0), v(2.6, 0.2, 3.4), YELLOW);
    for (x, z) in [(-1.0, -1.1), (1.0, -1.1), (-1.0, 1.1), (1.0, 1.1)] {
        m.wheel(v(x, 0.28, z), 0.28, 0.24, STEEL);
    }
    m.rod(v(0.0, 0.5, -1.7), v(0.0, 0.42, -2.9), 0.07, 4, DARK);
    m
}

/// A tug with so many carts behind it, driving away.
pub fn train(carts: usize, seed: i32) -> Shape {
    let mut m = Shape::new();
    m.add(&tug(YELLOW), Transform::IDENTITY);
    for i in 0..carts {
        let z = 4.9 + i as f32 * 4.6;
        m.add(&dolly(), Transform::from_xyz(0.0, 0.0, z));
        let color = [MINT, CREAM, BLUE, ORANGE][(rand(seed, i as i32) * 3.99) as usize];
        m.add(&container(color), Transform::from_xyz(0.0, 0.65, z).with_rotation(Quat::from_rotation_y(if rand(seed, i as i32 + 9) > 0.5 { PI } else { 0.0 })));
    }
    m
}

/// A pole with lamps on it that look towards +z.
pub fn mast(high: f32) -> Shape {
    let mut m = Shape::new();
    m.column(Vec3::ZERO, high, (0.34, 0.2), 8, STEEL);
    m.cube(v(0.0, 0.5, 0.0), v(1.3, 1.0, 1.3), YELLOW);
    m.cube(v(0.0, high, 0.1), v(5.0, 0.3, 0.4), DARK);
    for i in 0..4 {
        let x = -1.8 + i as f32 * 1.2;
        let mut lamp = Shape::new();
        lamp.cube(Vec3::ZERO, v(1.0, 0.8, 0.5), DARK);
        lamp.glowing().quad(v(-0.42, -0.32, 0.27), v(0.42, -0.32, 0.27), v(0.42, 0.32, 0.27), v(-0.42, 0.32, 0.27), LAMP);
        m.add(&lamp, Transform::from_xyz(x, high + 0.5, 0.35).with_rotation(Quat::from_rotation_x(0.5)));
    }
    m
}

pub fn cone() -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 0.05, 0.0), v(0.7, 0.1, 0.7), DARK);
    m.lathe(v(0.0, 0.1, 0.0), &[(0.27, 0.0), (0.19, 0.35), (0.12, 0.65), (0.06, 0.9), (0.0, 0.92)], 9, |i| if i == 1 { CREAM } else { ORANGE });
    m
}

/// A wooden crate with boards around its edges, and what is said to be in it. As wide, high and deep as `size`.
pub fn crate_(size: Vec3, color: Rgb, says: &str) -> Shape {
    let mut m = Shape::new();
    let (h, t) = (size / 2.0, 0.22);
    m.cube(v(0.0, h.y, 0.0), size - Vec3::splat(0.12), color);
    let edge = crate::signs::fade(color, 0x6B4A2E, 0.45);
    for y in [t / 2.0, size.y - t / 2.0] {
        m.cube(v(0.0, y, 0.0), v(size.x, t, size.z), edge);
    }
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.cube(v(x * (h.x - t / 2.0), h.y, z * (h.z - t / 2.0)), v(t, size.y - 2.0 * t, t), edge);
    }
    if !says.is_empty() {
        for (k, turn) in [0.0, PI].into_iter().enumerate() {
            let mut words = Shape::new();
            let lines: Vec<&str> = says.split('\n').collect();
            // High enough to be read over the barrier.
            let (high, middle) = (((size.y - 2.0 * t) / lines.len() as f32).min(1.5), h.y + size.y * 0.10);
            for (i, line) in lines.iter().enumerate() {
                let y = middle + (lines.len() as f32 / 2.0 - 0.5 - i as f32) * high * 0.86;
                write(&mut words, Face::Stencil, line, v(0.0, y, h.z + 0.01), high * 0.82, size.x - 2.6 * t, DARK);
            }
            if k == 0 || size.z > 1.8 {
                m.add(&words, Transform::from_rotation(Quat::from_rotation_y(turn)));
            }
        }
    }
    m
}

/// Suitcases that somebody still looks for, in a heap this wide.
pub fn heap(count: usize, wide: f32, seed: i32) -> Shape {
    let mut m = Shape::new();
    // Only the ones on top show who they are. Of the rest one sees a corner.
    let (whole, plain) = (hall::COLORS.map(hall::suitcase), hall::COLORS.map(hall::plain));
    for i in 0..count {
        let cases = if i + 3 < count { &plain } else { &whole };
        let r = |k: i32| rand(seed * 31 + i as i32, k);
        // The later ones lie on top of the others, nearer to the middle.
        let up = i as f32 / count as f32;
        let (sin, cos) = (r(1) * TAU).sin_cos();
        let out = wide / 2.0 * (1.0 - up * 0.8) * r(2).sqrt();
        let lies = if r(3) > 0.4 { FRAC_PI_2 } else { 0.25 * r(6) };
        let place = Transform::from_xyz(cos * out, 0.35 + up * wide * 0.28, sin * out)
            .with_rotation(Quat::from_rotation_y(r(4) * TAU) * Quat::from_rotation_z(lies))
            .with_scale(Vec3::splat(0.55 + 0.3 * r(5)));
        m.add(&cases[(r(7) * 3.99) as usize], place);
    }
    m
}

/// A dish that turns, looking along +z.
pub fn dish() -> Shape {
    let mut m = Shape::new();
    m.column(v(0.0, -0.4, 0.0), 1.8, (0.7, 0.5), 8, STEEL);
    let p = |i: usize, j: usize, back: f32| {
        let (a, b) = (i as f32 / 8.0 * 2.0 - 1.0, j as f32 / 3.0 * 2.0 - 1.0);
        v(a * 5.4, 3.1 + b * (1.7 - 0.5 * a * a), 1.7 * a * a + 0.3 * b * b - 0.4 - back)
    };
    let front: Vec<Vec<Vec3>> = (0..=3).map(|j| (0..=8).map(|i| p(i, j, 0.0)).collect()).collect();
    let back: Vec<Vec<Vec3>> = (0..=3).map(|j| (0..=8).rev().map(|i| p(i, j, 0.22)).collect()).collect();
    m.skin(&front, |_, i| Some(if i % 4 < 2 { ORANGE } else { CREAM })).skin(&back, |_, _| Some(STEEL));
    m.rod(v(0.0, 1.5, -0.2), v(0.0, 2.6, 3.0), 0.12, 5, DARK).cube(v(0.0, 2.8, 3.1), v(0.7, 0.7, 0.5), YELLOW);
    m
}

/// Five stiff rings of a windsock, from the end that hangs on its pole along +x.
pub fn sock() -> Shape {
    let mut m = Shape::new();
    let mut cone = Shape::new();
    let wide = |k: usize| 0.75 - 0.075 * k as f32;
    for k in 0..5 {
        cone.lathe(Vec3::ZERO, &[(wide(k), k as f32), (wide(k + 1), k as f32 + 1.0)], 10, |_| if k % 2 == 0 { ORANGE } else { CREAM });
    }
    cone.lathe(Vec3::ZERO, &[(0.0, 0.0), (wide(0), 0.0)], 10, |_| DARK);
    cone.lathe(Vec3::ZERO, &[(wide(5), 5.0), (0.0, 5.0)], 10, |_| DARK);
    m.add(&cone, Transform::from_rotation(Quat::from_rotation_z(-FRAC_PI_2)));
    m
}

// ------------------------------------------------------------------ People

const CREW: [&str; 6] = [
    "body=broad; skin=plain:umber; hair=bald:ink; face=beard:ink; hat=hard_hat:amber/cream; top=hi_vis:orange/navy; bottoms=chinos:navy/ink; shoes=boots:tan/ink",
    "body=compact; skin=plain:honey; hair=ponytail:ink; hat=visor:cream/teal; top=hi_vis:orange/navy; bottoms=shorts:navy/ink; shoes=boots:brown/ink",
    "body=tall; skin=freckles:porcelain; hair=curls:rust; hat=none; glasses=aviators:ink/amber; top=hi_vis:orange/navy; bottoms=chinos:ink/amber; shoes=boots:tan/ink",
    "body=round; skin=plain:copper; hair=short:ink; face=handlebar:ink; hat=hard_hat:cream/orange; top=hi_vis:orange/navy; bottoms=chinos:tan/ink; shoes=boots:tan/ink",
    "body=regular; skin=plain:espresso; hair=curls:ink; hat=hard_hat:amber/cream; top=hi_vis:orange/navy; bottoms=chinos:navy/tan; shoes=trainers:cream/teal",
    "body=broad; skin=rosy:peach; hair=horseshoe:silver; face=moustache:silver; hat=none; glasses=round:black; top=hi_vis:orange/navy; bottoms=chinos:tan/ink; shoes=boots:brown/ink",
];

/// Somebody of the ground crew.
pub fn crew(i: usize) -> Character {
    Character::from_text(CREW[i % CREW.len()])
}

/// One of the crew who waves at every driver with two paddles, as if that helped.
pub fn marshal(i: usize, at: Transform) -> Seat {
    let paddle = || {
        let mut m = Shape::new();
        m.rod(v(0.0, -0.04, 0.04), v(0.0, -0.10, -0.22), 0.022, 5, DARK);
        m.rod(v(-0.012, -0.12, -0.38), v(0.012, -0.12, -0.38), 0.19, 12, ORANGE);
        m
    };
    Seat::new(crew(i), at, Way::Wave).wearing(Joint::HandR, paddle()).wearing(Joint::HandL, paddle())
}
