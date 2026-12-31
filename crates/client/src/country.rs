//! People along the ordinary road in the country, which is all of Long Drive and both ends of Coast Bends: at the start, at
//! the hole, and the Long Drive Fan Club. They wave at everybody. Nothing else ever happens here.

use bevy::prelude::*;
use sim::{COURSE_LENGTH, GRID, Road};

use crate::{
    art::{Rgb, Shape, scatter},
    courses::Piece,
    crowd::{Holds, Rows, Seat, Way, beside},
    place::AFAR,
    signs::{Corner, Face, Icon, board, icon, write},
    people::folk::{COUNTRY, clad},
    track::{at, facing},
};

const VERGE: f32 = -0.05;
const STRAW: Rgb = 0xE5BE62;
const TWINE: Rgb = 0xB9863C;
const BOARD: Rgb = 0xFFF3DA;
const POST: Rgb = 0x8A5A3C;
const PAINT: Rgb = 0x2A3A66;

/// Where the fan club meets: at the side of the road, and along it.
const CLUB: f32 = 1690.0;
/// Across from it.
const PICNIC: f32 = 1702.0;
/// How high two bales are.
const HIGH: f32 = 1.0;

/// Families at the start and at the hole.
pub fn crowd(road: Road, clothes: &'static [&'static str], seed: u32) -> Vec<Vec<Seat>> {
    const WAYS: [Way; 7] = [Way::Wave, Way::Any, Way::Wave, Way::Film, Way::Any, Way::Any, Way::Wave];
    let rows = Rows { road, x: 14.4, y: VERGE, deep: 0.95, apart: 1.25, ways: &WAYS, clothes };
    let start = |side: f32, seed: u32| rows.fill(side, GRID - 14.0, 13, seed);
    let end = |side: f32, seed: u32| rows.fill(side, COURSE_LENGTH - 26.0, 13, seed);
    vec![start(-1.0, seed), start(1.0, seed + 1), end(-1.0, seed + 2), end(1.0, seed + 3)]
}

/// Those of Long Drive.
pub fn fans() -> Vec<Vec<Seat>> {
    let mut all = crowd(Road::LongDrive, &COUNTRY, 11);
    let place = |x: f32, y: f32, s: f32, turn: f32| beside(Road::LongDrive, x, y, s, turn);
    // Both members, on their bales.
    let members = [(-0.75, Way::Sit, Holds::Cup), (0.75, Way::Sit, Holds::Nothing)];
    let mut club: Vec<Seat> = members
        .into_iter()
        .enumerate()
        .map(|(i, (ds, way, holds))| Seat::new(clad(i * 7, &COUNTRY), place(15.0, HIGH + VERGE, CLUB + ds, 0.25), way).with(holds))
        .collect();
    // Everybody else has more fun.
    for i in 0..8 {
        let (row, k) = (i % 2, i / 2);
        let way = [Way::Dance, Way::Wave, Way::Dance, Way::Any][(i % 4) as usize];
        let holds = if i % 3 == 0 { Holds::Cup } else { Holds::Nothing };
        club.push(Seat::new(clad(i as usize + 21, &COUNTRY), place(14.6 + row as f32 * 1.3, VERGE, CLUB + 6.5 + k as f32 * 1.7 + row as f32 * 0.7, 0.2), way).with(holds));
    }
    all.push(club);
    // A family across the road, on a blanket and around it.
    let ways = [Way::Lie, Way::Lie, Way::Sit, Way::Wave, Way::Wave];
    let spots = [(15.2, 0.0), (15.2, 1.1), (15.6, 2.7), (14.6, -1.6), (14.7, 4.2)];
    let family = ways.into_iter().zip(spots).enumerate().map(|(i, (way, (x, ds)))| {
        let y = match way {
            Way::Sit => 0.5,
            Way::Lie => 0.02,
            _ => VERGE,
        };
        Seat::new(clad(i + 33, &COUNTRY), place(-x, y, PICNIC + ds, 0.0), way)
    });
    all.push(family.collect());
    all
}

/// Planks on two posts, with a line on each, painted by hand by whoever put them up. The front is +z.
pub fn sign(lines: &[&str], wide: f32, size: f32, what: Icon) -> Shape {
    let mut m = Shape::new();
    let step = size * 1.42;
    let high = step * lines.len() as f32;
    for x in [-1.0, 1.0] {
        m.rod(Vec3::new(x * (wide / 2.0 - 0.7), -0.4, -0.1), Vec3::new(x * (wide / 2.0 - 0.7) * 1.02, 2.2 + high, -0.1), 0.07, 5, POST);
    }
    for (i, line) in lines.iter().enumerate() {
        let r = |k: i32| scatter(line.len() as i32 * 7 + i as i32, k) - 0.5;
        // No two planks are as long, and none is level.
        let mut it = Shape::new();
        let long = wide + r(1) * 0.7;
        board(&mut it, Vec3::ZERO, (long, step * 0.93), Corner::Cut(size * 0.12), (0.08, 0.0), POST, if i % 2 == 0 { BOARD } else { 0xF7E2B8 });
        for (x, y) in [(-1.0, 0.24), (1.0, 0.24), (-1.0, -0.24), (1.0, -0.24)] {
            it.cube(Vec3::new(x * (wide / 2.0 - 0.7), y * step, 0.01), Vec3::splat(0.07), 0x6B4A45);
        }
        let ends = [(-1.0f32, i == 0), (1.0, i + 1 == lines.len())];
        let room = size * 1.1;
        let mut middle = 0.0;
        for (side, used) in ends {
            if used {
                icon(&mut it, what, Vec3::new(side * (long / 2.0 - 0.3 - room / 2.0), 0.0, 0.03), room, (0xE0733C, BOARD));
                middle -= side * room / 2.0;
            }
        }
        let most = long - 0.7 - room * ends.iter().filter(|e| e.1).count() as f32;
        write(&mut it, Face::Hand, line, Vec3::new(middle, 0.0, 0.03), size * 1.35, most, PAINT);
        let tilt = Quat::from_rotation_z(r(2) * 0.05);
        m.add(&it, Transform::from_xyz(r(3) * 0.2, 2.15 + high - step * (i as f32 + 0.5), 0.0).with_rotation(tilt));
    }
    m
}

fn bale(m: &mut Shape, c: Vec3) {
    m.cube(c + Vec3::Y * 0.25, Vec3::new(0.62, 0.49, 1.25), STRAW);
    for z in [-0.35, 0.35] {
        m.cube(c + Vec3::new(0.0, 0.25, z), Vec3::new(0.64, 0.51, 0.04), TWINE);
    }
}

/// What the fan club has put up.
pub fn build() -> Vec<Piece> {
    let road = Road::LongDrive;
    let stand = |x: f32, s: f32, turn: f32| Transform::from_translation(at(road, x, VERGE, s)).with_rotation(facing(road, s, 0.0) * Quat::from_rotation_y(turn));
    let mut m = Shape::new();
    for ds in [-0.65, 0.65] {
        for y in [0.0, 0.5] {
            let mut it = Shape::new();
            bale(&mut it, Vec3::new(0.0, y, 0.0));
            m.add(&it, stand(15.25, CLUB + ds, 0.0));
        }
    }
    // The boards face whoever is coming.
    m.add(&sign(&["LONG DRIVE FAN CLUB", "BOTH MEMBERS"], 7.6, 0.8, Icon::Flag), stand(18.6, CLUB + 1.4, -0.6));
    m.add(&sign(&["NON-MEMBERS"], 6.0, 0.76, Icon::Ball), stand(18.2, CLUB + 13.5, -0.6));
    // A rope keeps them apart.
    for ds in [2.6, 5.0] {
        m.add(Shape::new().rod(Vec3::ZERO, Vec3::Y * 0.95, 0.04, 6, POST), stand(14.6, CLUB + ds, 0.0));
        m.add(Shape::new().rod(Vec3::ZERO, Vec3::Y * 0.95, 0.04, 6, POST), stand(17.4, CLUB + ds, 0.0));
        m.add(Shape::new().rod(Vec3::new(-1.4, 0.88, 0.0), Vec3::new(1.4, 0.88, 0.0), 0.02, 4, 0xF58B3C), stand(16.0, CLUB + ds, 0.0));
    }
    // The picnic.
    let mut it = Shape::new();
    for i in 0..5 {
        for k in 0..5 {
            let c = if (i + k) % 2 == 0 { 0x2FB5C4 } else { BOARD };
            it.cube(Vec3::new(i as f32 * 0.46 - 0.92, 0.015, k as f32 * 0.46 - 0.92), Vec3::new(0.46, 0.03, 0.46), c);
        }
    }
    m.add(&it, stand(-15.4, PICNIC + 0.55, 0.0));
    let mut cooler = Shape::new();
    cooler.cube(Vec3::new(0.0, 0.25, 0.0), Vec3::new(0.5, 0.42, 0.75), 0x4FA8DC).cube(Vec3::new(0.0, 0.50, 0.0), Vec3::new(0.54, 0.09, 0.79), BOARD);
    m.add(&cooler, stand(-15.7, PICNIC + 2.7, 0.0));
    m.add(&sign(&["DAD, WE MOVED TO", "THE OTHER SIDE"], 6.2, 0.74, Icon::Sun), stand(-17.6, PICNIC + 8.0, 0.6));
    let mut all = crate::coast::build(road);
    all.extend(crate::fairway::build().into_iter().map(|shape| Piece { afar: &AFAR, ..shape.into() }));
    all.push(m.into());
    all
}
