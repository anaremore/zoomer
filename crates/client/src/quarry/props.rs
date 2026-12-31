//! What stands about in the quarry: signs, stones, machines at rest, trees on the rim, and people.

use bevy::prelude::*;
use sim::{
    BACKSTOP, COURSE_LENGTH, GRID, HALF_ROAD, Kind, Mode,
    quarry::{BLASTS, BLAST_REACH, Below, EDGE, JUMPS, Jump, LOADS_END, SIDE, floor},
};

use super::{CREAM, DARK, ORANGE, PAINT, RED, ROAD, benches, giants, machines, rand, there, v};
use crate::{
    art::{Rgb, Shape, build_all},
    courses::Piece,
    crowd::{Holds, Rows, Seat, Way, beside},
    lettering::blocks,
    signs::{self, Corner, Face, Icon, write},
    people::folk::{COUNTRY, clad},
    place::{bush, cypress, umbrella_pine},
    scene,
    steel::{hazard, lattice},
    track::at,
};

const STONES: [Rgb; 3] = [0xF0DBB0, 0xDDB982, 0xC99B62];
const TEAL: Rgb = 0x1F9EA3;
const GREEN: Rgb = 0x7C9A4E;

/// What each jump is called, on the board before it.
const NAMES: [&str; 7] = ["TOE STUBBER", "CONVEYOR BELTER", "THE BIG ONE", "PARKING LOT", "THE BIGGER ONE", "HICCUP", "LAST DROP"];

fn stone(m: &mut Shape, p: Vec3, size: f32, seed: i32) {
    let r = |k: i32| rand(seed, k);
    m.blob(p, v(size * (0.8 + r(1) * 0.5), size * (0.6 + r(2) * 0.4), size * (0.8 + r(3) * 0.5)), 0.6, seed, STONES[(r(4) * 2.99) as usize]);
}

/// Two posts and a board. The front is +z.
fn board(m: &mut Shape, wide: f32, (low, high): (f32, f32), color: Rgb) {
    for x in [-1.0, 1.0] {
        m.cube(v(x * (wide / 2.0 - 0.4), low / 2.0 - 1.0, -0.1), v(0.28, low + 2.2, 0.28), DARK);
    }
    // A plate cut out by the workshop, bolted on, with stripes along the top.
    let (c, size) = (v(0.0, (low + high) / 2.0, 0.09), (wide + 0.4, high - low + 0.5));
    signs::board(m, c, size, Corner::Cut(0.4), (0.16, 0.12), CREAM, color);
    signs::hazard(m, c + v(0.0, size.1 / 2.0 - 0.5, 0.015), (wide - 0.7, 0.42), (DARK, 0xF2C744));
    signs::bolts(m, c + Vec3::Z * 0.015, (size.0 - 0.8, size.1 - 1.9), 0.11, DARK);
}

fn text(m: &mut Shape, line: &str, p: Vec3, size: f32, most: f32, color: Rgb) {
    write(m, Face::Stencil, line, p, size, most, color);
}

/// All that belongs to one jump.
fn jump(i: usize, j: &Jump) -> Shape {
    let mut m = Shape::new();
    // On the side that is open, where no rock is in its way.
    let s = j.from + 26.0;
    let mut it = Shape::new();
    for x in [-4.1, 4.1] {
        it.cube(v(x, -7.0, -0.1), v(0.28, 14.0, 0.28), DARK);
    }
    board(&mut it, 9.0, (2.4, 6.6), if j.dare { RED } else { ORANGE });
    text(&mut it, NAMES[i], v(0.0, 4.85, 0.14), 2.2, 7.6, CREAM);
    text(&mut it, &format!("JUMP {} OF {}: {:.0} M", i + 1, JUMPS.len(), j.land - j.lip), v(0.0, 3.15, 0.14), 1.15, 7.4, CREAM);
    m.add(&it, there(EDGE + 5.6, 1.2, s) * Transform::from_rotation(Quat::from_rotation_y(-0.3)));
    // Poles with pennants on both ends of the lip, so that it is seen in time.
    for (x, y, way) in [(-HALF_ROAD - 0.3, floor(-HALF_ROAD + 0.1, j.lip), 1.0), (SIDE - 0.25, floor(SIDE - 0.1, j.lip), 1.0)] {
        let mut it = Shape::new();
        it.rod(v(0.0, -0.5, 0.0), v(0.0, 7.0, 0.0), 0.11, 6, CREAM);
        for k in 0..2 {
            let (y, c) = (6.9 - k as f32 * 1.7, if k == 0 { ORANGE } else { CREAM });
            for (a, b) in [(0.0, 2.6 * way), (2.6 * way, 0.0)] {
                it.tri(v(a, y - if a == 0.0 { 1.4 } else { 0.7 }, 0.0), v(b, y - if b == 0.0 { 1.4 } else { 0.7 }, 0.0), v(0.0, y, 0.0), c);
            }
        }
        m.add(&it, there(x, y, j.lip - 0.4));
    }
    let long = j.land - j.lip;
    match j.below {
        Below::Rubble => {
            for k in 0..34 {
                let r = |n: i32| rand(k + i as i32 * 100, n);
                let size = 0.35 + r(5).powi(3) * 1.1;
                stone(&mut m, at(ROAD, (r(6) - 0.5) * 24.0, 0.0, j.lip + 2.5 + r(7) * (long - 5.0)), size, k);
            }
        }
        Below::Trucks => {
            let (w, _, l) = Kind::Dumper.size();
            let truck = machines::parked();
            let far = long - LOADS_END;
            // Nose to tail, with the last one at the edge of what holds a car.
            let rows = (far / (2.0 * l)).round();
            let across = (2.0 * HALF_ROAD / (2.0 * w)).floor();
            for row in 0..rows as i32 {
                for k in 0..across as i32 {
                    let (x, s) = (-HALF_ROAD + (k as f32 + 0.5) * 2.0 * HALF_ROAD / across, j.lip + (row as f32 + 0.5) * far / rows);
                    let place = Transform::from_translation(at(ROAD, x, 0.0, s)).with_rotation(crate::track::lying(ROAD, s, 0.0));
                    m.add(&truck, place.with_scale(v(2.0 * HALF_ROAD / across / (2.0 * w), 1.0, far / rows / (2.0 * l))));
                }
            }
        }
        Below::Belt => {
            for x in [-8.0, 0.0, 8.0] {
                let place = Transform::from_translation(at(ROAD, x, 0.0, j.lip + 0.5)).looking_at(at(ROAD, x, 0.0, j.land - 1.0), Vec3::Y);
                m.add(&machines::belt(long - 1.5), place);
            }
            for k in 0..16 {
                let r = |n: i32| rand(k + i as i32 * 100, n);
                let x = [-4.0, 4.0][k as usize % 2] + (r(6) - 0.5) * 3.0;
                stone(&mut m, at(ROAD, x, 0.0, j.lip + 2.5 + r(7) * (long - 5.0)), 0.3 + r(5) * 0.5, k);
            }
        }
        Below::Pond => {}
    }
    m
}

/// Rings around the places where rock is blown up, and boxes that look the part.
fn blasts() -> Shape {
    let mut m = Shape::new();
    for &(x, s) in &BLASTS {
        let parts = 24;
        for k in 0..parts {
            let p = |k: i32, r: f32| {
                let a = k as f32 / parts as f32 * std::f32::consts::TAU;
                let (x, s) = ((x + a.cos() * r).clamp(-HALF_ROAD, SIDE), s + a.sin() * r);
                at(ROAD, x, floor(x.min(SIDE - 0.05), s) + PAINT, s)
            };
            let r = BLAST_REACH - 1.6;
            m.quad(p(k, r), p(k, r + 0.8), p(k + 1, r + 0.8), p(k + 1, r), if k % 2 == 0 { RED } else { CREAM });
        }
        // Bores in the rock, with a few sticks left over.
        let mut it = Shape::new();
        let c = v(0.0, 3.1, 0.11);
        signs::board(&mut it, c, (6.6, 3.2), Corner::Cut(0.35), (0.16, 0.12), CREAM, RED);
        signs::hazard(&mut it, c + v(0.0, -1.2, 0.015), (5.7, 0.4), (DARK, 0xF2C744));
        signs::icon(&mut it, Icon::Bolt, c + v(-2.45, 0.35, 0.02), 1.7, (0xF2C744, RED));
        text(&mut it, "BLASTING", c + v(0.55, 0.75, 0.02), 1.5, 4.3, CREAM);
        text(&mut it, "SIREN MEANS NOW", c + v(0.55, -0.3, 0.02), 0.85, 4.2, CREAM);
        // Flat against the rock.
        let s = s - 9.0;
        m.add(&it, there(-HALF_ROAD - 0.12, floor(-HALF_ROAD + 0.1, s), s) * Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)));
    }
    m
}

/// The way in, over all of the road.
pub fn gate() -> Shape {
    let mut m = Shape::new();
    let (left, right) = (-HALF_ROAD - 2.0, EDGE + 2.0);
    let middle = (left + right) / 2.0;
    for x in [left, right] {
        // Blocks from their own quarry, no two the same.
        for k in 0..6 {
            let (from, to) = (-2.0 + k as f32 * 2.25, -2.0 + (k + 1) as f32 * 2.25);
            let half = |y: f32| 1.4 - (y + 2.0) / 13.5 * 0.35 + rand(k, x as i32) * 0.10;
            let (a, b) = (half(from), half(to - 0.12));
            m.block_at(x, (from, to - 0.12), (a, -a, a), (b, -b, b), [0xF3D7A4, 0xE6C084][(k as usize + usize::from(x > 0.0)) % 2]);
            m.block_at(x, (to - 0.12, to), (b - 0.14, -b + 0.14, b - 0.14), (b - 0.14, -b + 0.14, b - 0.14), 0xA67B4C);
        }
        m.cube(v(x, 11.9, 0.0), v(3.0, 0.8, 3.0), CREAM);
        m.cube(v(x, 12.4, 0.0), v(2.2, 1.7, 2.2), DARK);
        // A lamp on each, for the early shift.
        let inward = (middle - x).signum();
        m.rod(v(x + inward * 1.1, 10.2, 1.0), v(x + inward * 2.4, 10.7, 1.0), 0.09, 5, DARK);
        m.lathe(v(x + inward * 2.4, 9.9, 1.0), &[(0.62, 0.0), (0.24, 0.55), (0.10, 0.85)], 10, |_| ORANGE);
        m.glowing().blob(v(x + inward * 2.4, 9.88, 1.0), Vec3::splat(0.3), 0.0, 1, 0xFFF6DC).lit();
    }
    lattice(&mut m, (left, right), Vec2::new(12.4, 0.0), (1.3, 1.3), ORANGE);
    signs::board(&mut m, v(middle, 12.4, 0.9), (13.6, 1.7), Corner::Cut(0.3), (0.16, 0.12), CREAM, ORANGE);
    signs::bolts(&mut m, v(middle, 12.4, 0.915), (12.8, 1.0), 0.1, DARK);
    text(&mut m, "NO DIVING", v(middle, 12.4, 0.92), 2.0, 11.0, CREAM);
    let mut name = Shape::new();
    blocks(&mut name, Face::Stencil, "QUARRY DROP", 5.2, v(0.0, 0.0, -0.8), (CREAM, DARK));
    m.add(&name, Transform::from_xyz(middle, 16.0, 0.5));
    for i in -4..=4 {
        m.rod(v(middle + i as f32 * 3.4, 12.8, 0.0), v(middle + i as f32 * 3.4, 14.2, 0.0), 0.12, 5, DARK);
    }
    m
}

/// The end of the last straight, where the haul road leaves through the rock.
pub fn portal() -> Shape {
    let mut m = Shape::new();
    let (left, right) = (-HALF_ROAD - 1.0, EDGE + 1.0);
    let middle = (left + right) / 2.0;
    m.cube(v(middle, 5.0, -3.0), v(right - left, 10.4, 0.6), 0x2B2438);
    for x in [left, right] {
        m.cube(v(x, 5.0, 0.0), v(2.4, 12.0, 7.0), CREAM);
        // Joints between the stones, and stripes for those who cut it fine.
        for k in 0..5 {
            m.cube(v(x, 0.9 + k as f32 * 1.95, 0.0), v(2.5, 0.12, 7.1), STONES[1]);
        }
        hazard(&mut m, v(x, 3.0, 3.60), 0.0, (1.5, 3.4));
    }
    // It goes on for longer than it does: lamps that get smaller towards the middle.
    m.glowing();
    for k in 0..7 {
        let near = 1.0 / (1.0 + k as f32 * 0.65);
        for side in [-1.0, 1.0] {
            m.cube(v(middle + side * near * 13.5, 1.6 + near * 7.2, -2.66), v(near * 1.5, near * 0.36, 0.05), 0xFFD98A);
        }
    }
    m.lit();
    m.cube(v(middle, 12.2, 0.0), v(right - left + 4.4, 3.4, 7.4), CREAM);
    m.cube(v(middle, 10.3, 3.5), v(right - left - 2.4, 0.4, 0.5), ORANGE);
    text(&mut m, "THANK YOU FOR DROPPING BY", v(middle, 12.2, 3.72), 2.0, 32.0, DARK);
    m
}

/// Around the hole. The haul road runs past it on the right, so the flag stands on the left.
pub fn finish(mode: Mode) -> Shape {
    if mode == Mode::Race {
        return scene::race_finish();
    }
    let mut m = scene::green(-HALF_ROAD - 2.4);
    let back = -(BACKSTOP - COURSE_LENGTH) - 0.6;
    m.cube(v(0.0, 2.2, back), v(HALF_ROAD * 2.0, 4.4, 0.9), CREAM);
    for i in 0..6 {
        m.cube(v((i as f32 - 2.5) * 4.2, 2.2, back + 0.47), v(2.1, 4.4, 0.06), TEAL);
    }
    m
}

/// Stones, bushes and trees on the terraces and along the rim.
fn growth(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    let mut i = (from / 13.0).ceil() as i32;
    while (i as f32) * 13.0 < to {
        let s = i as f32 * 13.0;
        let one = i;
        let r = |k: i32| rand(one, k + 300);
        i += 1;
        // Only where fields begin beside the road, not where it looks down on the next round.
        let deep = -ROAD.elevation(s);
        // The big wheel is there to be seen.
        if s > 1480.0 || (290.0..400.0).contains(&s) {
            continue;
        }
        let x = -HALF_ROAD - 9.0 - deep * 0.55 - r(1).powi(2) * 42.0;
        let p = at(ROAD, x, deep, s + r(2) * 6.0);
        let mut it = Shape::new();
        let seed = i * 3;
        let size = 1.0 + r(3) * 0.7;
        match (r(4) * 10.0) as i32 {
            0..=2 => umbrella_pine(&mut it, size * 1.15, seed),
            3..=5 => cypress(&mut it, size, seed),
            6..=7 => (0..3).for_each(|k| bush(&mut it, v(k as f32 * 1.6, 0.3, r(k + 9) * 2.0), 1.2 + r(k + 12) * 0.7, seed + k, GREEN)),
            _ => (0..2).for_each(|k| stone(&mut it, v(k as f32 * 2.6, 0.4, r(k + 9)), 1.3 + r(k + 12), seed + k)),
        }
        m.add(&it, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(r(5) * 6.0)));
    }
    m
}

/// Machines at rest, and the works on the rim.
pub fn heavy() -> Shape {
    let mut m = Shape::new();
    // Its heap lies away from the road.
    m.add(&machines::works(), Transform::from_translation(at(ROAD, -52.0, -ROAD.elevation(640.0), 640.0)).with_rotation(Quat::from_rotation_y(-2.3)).with_scale(Vec3::splat(1.5)));
    // Cut blocks, stacked as they are sold.
    for (x, s, high) in [(-21.0, -96.0, 3), (-23.0, -70.0, 2), (-20.5, -42.0, 3)] {
        for y in 0..high {
            for k in 0..(high - y) {
                let r = rand(s as i32 + k, y);
                let c = there(x + (r - 0.5) * 0.5, y as f32 * 2.4 + 1.2, s + (k as f32 + y as f32 * 0.5) * 3.6);
                let mut it = Shape::new();
                let (a, b) = if (k + y) % 2 == 0 { (0xFBF0D6, 0xDCC293) } else { (0xEFD5A2, 0xCFAA6E) };
                it.cube(v(0.0, 0.06, 0.0), v(4.2, 2.24, 3.3), a);
                // Half of each hole that was drilled to split it off, on the two sides that one sees.
                for i in 0..6 {
                    let t = i as f32 / 5.0 - 0.5;
                    it.cube(v(t * 3.5, 0.45, 1.65), v(0.17, 1.3, 0.05), b);
                    it.cube(v(2.1, 0.45, t * 2.7), v(0.05, 1.3, 0.17), b);
                }
                // Wood under it, or nobody would ever get it up again.
                for z in [-1.0, 1.0] {
                    it.cube(v(0.0, -1.12, z), v(4.3, 0.13, 0.3), 0x8A5A3C);
                }
                if (k + y) % 3 == 0 {
                    text(&mut it, ["A1", "B7", "C3"][(y % 3) as usize], v(-1.1, -0.55, 1.67), 0.7, 2.0, RED);
                }
                m.add(&it, c);
            }
        }
    }
    m
}

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = Vec::new();
    for (i, j) in JUMPS.iter().enumerate() {
        jobs.push(Box::new(move || jump(i, j)));
    }
    jobs.push(Box::new(blasts));
    jobs.push(Box::new(heavy));
    jobs.push(Box::new(|| {
        let mut m = Shape::new();
        m.add(&gate(), there(0.0, 0.0, GRID + 46.0));
        m.add(&portal(), there(0.0, 0.0, 3081.0));
        m
    }));
    jobs.extend(benches::build());
    jobs.extend(giants::build());
    for i in 0..9 {
        let from = -300.0 + i as f32 * 200.0;
        jobs.push(Box::new(move || growth(from, from + 200.0)));
    }
    build_all(jobs).into_iter().filter(|m| !m.is_empty()).map(Piece::from).collect()
}

/// They stand where nobody lands.
pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 6] = [Way::Any, Way::Wave, Way::Film, Way::Any, Way::Dance, Way::Wave];
    let rows = Rows { road: ROAD, x: 14.6, y: 0.0, deep: 1.0, apart: 1.3, ways: &WAYS, clothes: &COUNTRY };
    let mut all = vec![rows.fill(-1.0, GRID - 6.0, 16, 71), Rows { x: EDGE + 1.4, ..rows }.fill(1.0, COURSE_LENGTH - 22.0, 14, 72)];
    // Two who came for lunch, with a view of the first jump.
    let two = [(-0.7, Holds::Cup), (0.7, Holds::Nothing)].into_iter().enumerate();
    all.push(two.map(|(i, (ds, holds))| Seat::new(clad(i + 6, &COUNTRY), beside(ROAD, -24.0, -ROAD.elevation(92.0), 92.0 + ds, 0.0), Way::Wave).with(holds)).collect());
    all
}
