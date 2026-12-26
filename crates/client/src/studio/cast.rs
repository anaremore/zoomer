//! Who works here: the crew, and everybody in costume. They stand where nobody drives, and never in front of a set piece.

use std::f32::consts::PI;

use bevy::prelude::*;
use sim::{COURSE_LENGTH, GRID};

use super::{BRASS, CREAM, DARK, ORANGE, ROAD, STEEL, WOOD, props, sets::{self, STAIRS, step}, v};
use crate::{
    art::{Rgb, Shape},
    crowd::{Holds, Rows, Seat, Way, beside},
    people::{Character, rig::Joint},
};

const CREW: [&str; 8] = [
    "body=broad; skin=plain:umber; hair=bald:ink; face=beard:ink; hat=hard_hat:amber/cream; top=hi_vis:orange/navy; bottoms=chinos:tan/ink; shoes=boots:tan/ink",
    "body=compact; skin=plain:honey; hair=ponytail:ink; hat=visor:cream/teal; top=polo:ink/cream; bottoms=shorts:tan/ink; shoes=trainers:sky/cream",
    "body=tall; skin=freckles:porcelain; hair=curls:rust; hat=none; glasses=round:black; top=polo:teal/cream; bottoms=chinos:ink/amber; shoes=trainers:cream/teal",
    "body=round; skin=plain:copper; hair=short:ink; face=handlebar:ink; hat=flat_cap:olive/amber; top=hi_vis:orange/navy; bottoms=chinos:tan/ink; shoes=boots:tan/ink",
    "body=regular; skin=plain:espresso; hair=curls:ink; hat=none; glasses=sunglasses:ink/amber; top=polo:cream/teal; bottoms=chinos:ink/tan; shoes=trainers:cream/teal",
    "body=regular; skin=plain:peach; hair=mullet:blond; face=moustache:blond; hat=bucket:amber/teal; top=polo:amber/ink; bottoms=shorts:olive/tan; shoes=boots:tan/ink",
    "body=broad; skin=rosy:peach; hair=horseshoe:silver; hat=hard_hat:cream/orange; top=hi_vis:orange/navy; bottoms=chinos:navy/ink; shoes=boots:brown/ink",
    "body=compact; skin=plain:chestnut; hair=short:silver; hat=visor:amber/cream; glasses=round:black; top=polo:ink/amber; bottoms=chinos:tan/ink; shoes=trainers:cream/sky",
];

const COWBOYS: [&str; 4] = [
    "body=tall; skin=plain:copper; hair=short:brown; face=handlebar:brown; hat=none; top=polo:rust/cream; bottoms=chinos:navy/brown; shoes=boots:brown/ink",
    "body=regular; skin=plain:umber; hair=ponytail:ink; hat=none; top=polo:cream/rust; bottoms=chinos:brown/ink; shoes=boots:tan/ink",
    "body=round; skin=rosy:peach; hair=short:silver; face=beard:silver; hat=none; top=polo:teal/cream; bottoms=chinos:tan/brown; shoes=boots:brown/ink",
    "body=compact; skin=plain:honey; hair=curls:ink; hat=none; top=polo:amber/ink; bottoms=chinos:ink/brown; shoes=boots:tan/ink",
];

const PIRATES: [&str; 4] = [
    "body=broad; skin=plain:umber; hair=curls:ink; face=beard:ink; hat=none; glasses=eye_patch:black; top=polo:cream/ink; bottoms=shorts:navy/tan; shoes=boots:brown/ink",
    "body=tall; skin=plain:peach; hair=ponytail:rust; hat=none; top=polo:navy/cream; bottoms=chinos:brown/tan; shoes=boots:ink/brown",
    "body=round; skin=plain:copper; hair=bald:ink; face=handlebar:ink; hat=none; glasses=eye_patch:black; top=polo:amber/navy; bottoms=shorts:brown/tan; shoes=boots:brown/ink",
    "body=regular; skin=plain:espresso; hair=short:ink; hat=none; top=polo:teal/cream; bottoms=chinos:navy/tan; shoes=boots:ink/brown",
];

const BATHERS: [&str; 3] = [
    "body=round; skin=sun_cream:peach; hair=bald:ink; hat=none; glasses=sunglasses:ink/teal; top=hawaiian:teal/amber; bottoms=shorts:amber/tan; shoes=sandals:brown/cream",
    "body=regular; skin=plain:honey; hair=ponytail:ink; hat=bucket:amber/teal; glasses=sunglasses:ink/amber; top=hawaiian:amber/teal; bottoms=shorts:sky/tan; shoes=sandals:tan/cream",
    "body=tall; skin=plain:umber; hair=short:ink; hat=visor:cream/teal; glasses=aviators:ink/amber; top=hawaiian:plum/cream; bottoms=shorts:cream/tan; shoes=sandals:brown/amber",
];

const SKINS: [&str; 5] = ["plain:umber", "plain:honey", "freckles:porcelain", "plain:copper", "plain:espresso"];
const HAIRS: [&str; 5] = ["short:ink", "ponytail:ink", "curls:rust", "short:silver", "ponytail:blond"];

fn one(of: &[&str], i: usize) -> Character {
    Character::from_text(of[i % of.len()])
}

fn dancer(i: usize) -> Character {
    let suit = if i.is_multiple_of(2) { "top=tuxedo:cream/amber; bottoms=chinos:cream/tan" } else { "top=tuxedo:ink/cream; bottoms=chinos:ink/tan" };
    let hat = if i.is_multiple_of(2) { "top_hat:cream/amber" } else { "top_hat:ink/amber" };
    Character::from_text(&format!("body=regular; skin={}; hair={}; hat={hat}; {suit}; shoes=golf:cream/ink", SKINS[i % 5], HAIRS[(i / 2) % 5]))
}

// ------------------------------------------------------------------ Things

fn stetson(color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.lathe(v(0.0, 0.275, 0.0), &[(0.14, 0.0), (0.24, 0.0), (0.285, 0.05), (0.24, 0.025), (0.15, 0.03), (0.145, 0.15), (0.11, 0.21), (0.0, 0.18)], 14, |_| color);
    m.lathe(v(0.0, 0.30, 0.0), &[(0.155, 0.0), (0.153, 0.045)], 14, |_| DARK);
    m
}

fn tricorne() -> Shape {
    let mut m = Shape::new();
    m.lathe(v(0.0, 0.275, 0.0), &[(0.15, 0.0), (0.15, 0.10), (0.10, 0.15), (0.0, 0.16)], 12, |_| DARK);
    let p = |k: usize, r: f32, y: f32| {
        let (sin, cos) = (k as f32 / 3.0 * std::f32::consts::TAU - PI / 2.0).sin_cos();
        v(cos * r, y, sin * r)
    };
    for k in 0..3 {
        let (a, b) = (p(k, 0.30, 0.29), p(k + 1, 0.30, 0.29));
        let up = |q: Vec3| v(q.x * 0.72, 0.43, q.z * 0.72);
        m.quad(b, a, up(a), up(b), DARK).quad(a, b, up(b), up(a), DARK);
        m.rod(up(a), up(b), 0.012, 4, BRASS);
    }
    m
}

/// For whoever has to be heard over all of this.
fn megaphone() -> Shape {
    let mut m = Shape::new();
    let mut cone = Shape::new();
    cone.lathe(Vec3::ZERO, &[(0.04, 0.0), (0.06, 0.12), (0.17, 0.42), (0.18, 0.44)], 12, |i| if i == 1 { CREAM } else { ORANGE });
    m.add(&cone, Transform::from_xyz(0.02, 0.16, -0.17).with_rotation(Quat::from_rotation_x(-PI / 2.0)));
    m
}

/// A microphone on a pole, held up high.
fn boom() -> Shape {
    let mut m = Shape::new();
    m.rod(v(0.0, -0.1, 0.0), v(0.3, 1.2, -3.4), 0.025, 5, DARK);
    m.rod(v(0.3, 1.1, -3.3), v(0.32, 1.0, -3.9), 0.12, 8, STEEL);
    m
}

fn board() -> Shape {
    let mut m = Shape::new();
    let mut it = props::slate(0.62, ["", "", ""]);
    it.add(&props::slate_arm(0.62), Transform::from_xyz(-0.31, 0.52, 0.0).with_rotation(Quat::from_rotation_z(0.45)));
    m.add(&it, Transform::from_xyz(0.0, -0.1, -0.12).with_rotation(Quat::from_rotation_y(PI)));
    m
}

fn lounger() -> Shape {
    let mut m = Shape::new();
    // On a stage of its own, or the snow would be all over it.
    m.cube(v(0.0, -0.45, 0.4), v(1.7, 0.9, 2.7), WOOD);
    m.cube(v(0.0, 0.30, 0.4), v(0.75, 0.08, 2.1), ORANGE);
    for (x, z) in [(-0.3, -0.5), (0.3, -0.5), (-0.3, 1.3), (0.3, 1.3)] {
        m.cube(v(x, 0.13, z), v(0.07, 0.26, 0.07), WOOD);
    }
    m
}

/// What the ones in the sun need. The people themselves are in `crowd`.
pub fn sunbeds() -> Shape {
    let mut m = Shape::new();
    for (x, s, turn) in SUN {
        m.add(&lounger(), beside(ROAD, x, DECK, s, turn) * Transform::from_rotation(Quat::from_rotation_y(PI)));
    }
    m
}

/// They wait for their scene in all that snow.
const DECK: f32 = 1.0;
const SUN: [(f32, f32, f32); 5] = [(16.6, 1688.0, 0.0), (18.4, 1691.0, 0.1), (-16.6, 1838.0, 0.0), (-18.5, 1841.0, 0.1), (-16.8, 1844.5, 0.0)];

// ------------------------------------------------------------------ People

pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 6] = [Way::Any, Way::Wave, Way::Film, Way::Any, Way::Nod, Way::Wave];
    let mut all: Vec<Vec<Seat>> = Vec::new();
    let rows = Rows { road: ROAD, x: 14.8, y: 0.0, deep: 1.0, apart: 1.3, ways: &WAYS };
    // Visitors at the start, and everybody who had a part at the end.
    all.push(rows.fill(-1.0, GRID - 8.0, 14, 171));
    all.push(rows.fill(1.0, GRID - 8.0, 14, 172));
    let bows: [Way; 3] = [Way::Wave, Way::Dance, Way::Wave];
    for (n, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        all.push(
            (0..15)
                .map(|i| {
                    let k = i + n * 15;
                    let place = beside(ROAD, side * (14.7 + (i % 3 == 1) as i32 as f32), 0.0, COURSE_LENGTH - 24.0 + i as f32 * 1.25, 0.35);
                    let seat = |who: Character| Seat::new(who, place, bows[i % 3]);
                    match k % 5 {
                        0 => seat(one(&COWBOYS, k)).wearing(Joint::Head, stetson(0x8A5A3A)),
                        1 => seat(one(&PIRATES, k)).wearing(Joint::Head, tricorne()),
                        2 => seat(dancer(k)),
                        3 => seat(one(&CREW, k)),
                        _ => seat(one(&BATHERS, k)),
                    }
                })
                .collect(),
        );
    }
    // The crew of every film: who directs it, who claps, who listens and who films it.
    let crews = [(17.2f32, 206.0), (17.2, 812.0), (-16.8, 1226.0), (-17.0, 1700.0), (18.0, 2960.0)];
    for (n, (x, s)) in crews.into_iter().enumerate() {
        let near = |dx: f32, ds: f32| beside(ROAD, x + x.signum() * dx, 0.0, s + ds, 0.55);
        let boss = "body=regular; skin=plain:honey; hair=curls:silver; face=beard:silver; hat=flat_cap:olive/brown; glasses=sunglasses:ink/teal; top=polo:ink/cream; bottoms=chinos:tan/ink; shoes=golf:brown/cream";
        all.push(vec![
            Seat::new(Character::from_text(boss), near(0.0, 0.0), Way::Wave).wearing(Joint::Head, megaphone()),
            Seat::new(one(&CREW, n), near(0.3, 1.8), Way::Any).wearing(Joint::HandR, board()),
            Seat::new(one(&CREW, n + 3), near(0.8, -1.9), Way::Nod).wearing(Joint::Torso, boom()),
            Seat::new(one(&CREW, n + 5), near(1.4, 0.7), Way::Any).with(Holds::Cup),
        ]);
    }
    // Lunch.
    all.push((0..5).map(|i| Seat::new(one(&CREW, i + 2), beside(ROAD, 18.2 + (i % 2) as f32, 0.0, 34.0 + i as f32 * 3.4, 0.3), Way::Any).with(Holds::Cup)).collect());
    // In front of the saloons.
    all.push(
        (0..8)
            .map(|i| {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let place = beside(ROAD, side * (16.6 + (i % 3) as f32 * 0.4), 0.0, 181.0 + i as f32 * 8.3, 0.3);
                let hat = stetson([0x8A5A3A, 0xE9D3A4, DARK, 0xB8743E][i % 4]);
                Seat::new(one(&COWBOYS, i), place, [Way::Nod, Way::Wave, Way::Any, Way::Lean][i % 4]).wearing(Joint::Head, hat)
            })
            .collect(),
    );
    // Panic in the big city, as rehearsed.
    all.push(
        (0..12)
            .map(|i| {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let place = beside(ROAD, side * (15.0 + (i % 3) as f32 * 0.9), 0.0, 1246.0 + i as f32 * 2.3, 0.5);
                Seat::new(Character::bystander(4100 + i as u32 * 37), place, [Way::Wave, Way::Dance, Way::Film][i % 3])
            })
            .collect(),
    );
    all.push(
        SUN.iter()
            .enumerate()
            .map(|(i, &(x, s, turn))| Seat::new(one(&BATHERS, i), beside(ROAD, x, DECK + 0.36, s, turn), Way::Lie))
            .collect(),
    );
    all.push(
        (0..9)
            .map(|i| {
                let side = if i % 3 == 0 { -1.0 } else { 1.0 };
                let place = beside(ROAD, side * (14.9 + (i % 2) as f32 * 0.8), 0.0, 2152.0 + i as f32 * 1.4, 0.5);
                let seat = Seat::new(one(&PIRATES, i), place, [Way::Wave, Way::Nod, Way::Spy, Way::Dance][i % 4]);
                if i % 2 == 0 { seat.wearing(Joint::Head, tricorne()) } else { seat }
            })
            .collect(),
    );
    // The dancers, on every second step.
    for (n, (x, s)) in STAIRS.into_iter().enumerate() {
        let stairs = sets::beside(x, s, 0.0);
        let mut row = Vec::new();
        for on in 0..3 {
            let (up, back) = step(on);
            for k in 0..4 - on {
                let count = (4 - on) as f32;
                let across = (k as f32 + 0.5 - count / 2.0) * 3.0;
                let place = stairs * Transform::from_xyz(across, up, -back).with_rotation(Quat::from_rotation_y(PI));
                row.push(Seat::new(dancer(n * 9 + (on + k) as usize), place, Way::Dance));
            }
        }
        all.push(row);
    }
    all
}

#[cfg(test)]
mod tests {
    /// As many as the graphics card has room for.
    #[test]
    fn everybody_fits() {
        let count: usize = super::crowd().iter().map(Vec::len).sum();
        assert!(count <= 240, "{count}");
    }
}
