//! The boulevard itself: road, sidewalks, side streets, lamps, wires, palms, the
//! freeway that crosses it and the car wash at the end.

use sim::{BACKSTOP, COURSE_LENGTH, HALF_ROAD, HOLE_HALF_SIZE, LANE_WIDTH, LANES, Plate, lane_x};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::*;
use crate::scene::{ACCENT, CHROME, DARK, PAINT, TEAL};

const ASPHALT: [Rgb; 3] = [0x4A4160, 0x453C5A, 0x4F4666];
const WORN: Rgb = 0x3F3658;
const TAR: Rgb = 0x322A4A;
const GUTTER: [Rgb; 2] = [0x7D6C72, 0x73636C];
const WALK: [Rgb; 2] = [0x9C92A4, 0x92889C];
const LOT: Rgb = 0x5A4F68;

/// Where side streets meet the boulevard, blocked off for the night.
pub const CROSSINGS: [f32; 11] = [-420.0, 250.0, 580.0, 945.0, 1200.0, 1700.0, 2130.0, 2560.0, 2880.0, 3300.0, 3700.0];
pub const CROSSING: f32 = 8.0;
/// The front of the car wash is where the ball stops.
const WASH: f32 = BACKSTOP;
/// A lamp stands this often along each side, one side half way between the other.
pub const LAMP_EVERY: f32 = 44.0;
pub const LAMP_HEIGHT: f32 = 8.6;

/// How far from the nearest side street.
pub(super) fn to_crossing(s: f32) -> f32 {
    CROSSINGS.iter().map(|c| (s - c).abs()).fold(f32::MAX, f32::min)
}

pub(super) fn under_deck(s: f32, room: f32) -> bool {
    ROAD.decks().iter().any(|d| s > d.from - room && s < d.to + room)
}

/// Where the lamps are: across and along the road. Their heads hang over the outer lane.
pub fn lamps() -> impl Iterator<Item = (f32, f32)> {
    let count = ((TO - FROM) / LAMP_EVERY) as i32;
    (0..count)
        .flat_map(|i| {
            let s = FROM + i as f32 * LAMP_EVERY;
            [(-1.0, s), (1.0, s + LAMP_EVERY / 2.0)]
        })
        .filter(|&(_, s)| to_crossing(s) > CROSSING + 1.0 && !under_deck(s, 6.0) && !(WASH - 4.0..WASH + 40.0).contains(&s))
}

pub(super) const PARTS: [(&str, fn(&mut Plot)); 10] = [
    ("road", road), ("walks", walks), ("side streets", side_streets), ("lights", lights), ("poles", poles),
    ("palms", palms), ("clutter", clutter), ("road works", road_works), ("freeways", freeways), ("downtown", downtown),
];

pub(super) fn build(plot: &mut Plot) {
    for (_, part) in PARTS {
        part(plot);
    }
}

fn freeways(plot: &mut Plot) {
    for deck in ROAD.decks() {
        freeway(plot, deck);
    }
}

fn road(plot: &mut Plot) {
    let edge = LANES as f32 * LANE_WIDTH / 2.0 + 0.15;
    let steps = ((TO - FROM) / 5.0) as i32;
    for i in 0..steps {
        let s = (FROM + i as f32 * 5.0, FROM + (i + 1) as f32 * 5.0);
        for lane in 0..LANES {
            let x = lane_x(lane);
            let color = any(&ASPHALT, rand((i + lane as i32 * 5) / 9, lane as i32));
            plot.strip((x - LANE_WIDTH / 2.0, x + LANE_WIDTH / 2.0), (0.0, 0.0), s, color);
            for side in [-0.85, 0.85] {
                plot.strip((x + side - 0.33, x + side + 0.33), (0.005, 0.005), s, WORN);
            }
        }
        for side in [-1.0, 1.0] {
            // The broken strip along the curb, which slows cars down like gravel.
            let order = |a: f32, b: f32| (a.min(b), a.max(b));
            plot.strip(order(side * LANES as f32 * LANE_WIDTH / 2.0, side * (HALF_ROAD + 0.4)), (0.0, 0.0), s, GUTTER[(i % 2) as usize]);
            plot.strip(order(side * (edge - 0.11), side * (edge + 0.11)), (0.014, 0.014), s, PAINT);
        }
        for x in [-0.22, 0.22] {
            plot.strip((x - 0.08, x + 0.08), (0.014, 0.014), s, ACCENT);
        }
        // Rubble, bottle caps and the odd lost ball.
        for k in 0..5 {
            let r = |n: i32| rand(i * 5 + k, n);
            let side = if r(2) < 0.5 { -1.0 } else { 1.0 };
            let p = at(ROAD, side * mix(edge + 0.35, HALF_ROAD - 0.15, r(3)), 0.03, s.0 + r(1) * 5.0);
            let color = any(&[0x9A8A90, 0x5D5068, 0xB3A3A0, 0x877780], r(6));
            plot.at(s.0).sphere(p, v(0.11, 0.07, 0.09) * (0.5 + r(5)), (3, 5), |_, _| color);
        }
    }
    let mut s = FROM;
    while s < TO {
        for line in (1..LANES).filter(|l| *l != LANES / 2) {
            let x = (line as f32 - LANES as f32 / 2.0) * LANE_WIDTH;
            plot.line((x - 0.09, x + 0.09), 0.014, (s + 4.0, s + 11.0), PAINT);
            let c = at(ROAD, x, 0.02, s + 17.0);
            plot.at(s + 10.0).cube(c, v(0.2, 0.05, 0.2), CHROME);
        }
        s += 20.0;
    }
    // Cracks filled with tar, and patches where somebody dug.
    for i in 0..230 {
        let r = |k: i32| rand(i + 400, k);
        let (mut x, mut s) = (mix(-10.5, 10.5, r(1)), mix(-300.0, 3150.0, r(2)));
        for k in 0..(4 + (r(3) * 7.0) as i32) {
            let to = (x + (r(10 + k) - 0.5) * 1.6, s + 1.0 + r(30 + k) * 2.2);
            let (a, b) = (at(ROAD, x, 0.009, s), at(ROAD, to.0, 0.009, to.1));
            let wide = facing(ROAD, s, 0.0) * v(0.045, 0.0, 0.0);
            plot.at(s).quad(a - wide, a + wide, b + wide, b - wide, TAR);
            (x, s) = to;
        }
    }
    for i in 0..46 {
        let r = |k: i32| rand(i + 900, k);
        let (x, s) = (lane_x((r(1) * 6.0) as usize) + r(2) - 0.5, mix(-200.0, 2950.0, r(3)));
        plot.strip((x - 0.9, x + 0.9), (0.007, 0.007), (s, s + 2.0 + r(4) * 4.0), any(&[0x3A3150, 0x574D6C], r(5)));
        // Manhole covers.
        let mut lid = Shape::new();
        lid.lathe(Vec3::ZERO, &[(0.42, 0.0), (0.40, 0.012), (0.0, 0.012)], 14, |i| if i == 0 { 0x6B6080 } else { 0x37304C });
        plot.put(&lid, lane_x((r(6) * 6.0) as usize), 0.006, mix(-200.0, 2950.0, r(7)), 0.0);
    }
    for (text, x, s) in [("SLOW", 5.5, 330.0), ("AS IF", 5.5, 360.0), ("KEEP CLEAR", 5.5, 1535.0), ("NO DIVOTS", 5.5, 2500.0)] {
        plot.painted(text, x, s, 2.7, PAINT);
    }
}

fn walks(plot: &mut Plot) {
    // One slab of ground for the whole town. The sidewalks and lots lie on top of it.
    let steps = ((TO - FROM) / 10.0) as i32;
    for i in 0..steps {
        let s = (FROM + i as f32 * 10.0, FROM + (i + 1) as f32 * 10.0);
        let bend = ROAD.curvature(s.0).abs().max(ROAD.curvature(s.1).abs());
        for side in [-1.0_f32, 1.0] {
            // The inside of a bend runs out of room before its middle.
            let far = if bend > 0.0 { (0.85 / bend).min(420.0) } else { 420.0 };
            // Far out, the ground of one bend lies in that of another: there it has only one color.
            for (x, striped) in [((18.9, 60.0_f32.min(far)), true), ((60.0_f32.min(far), far), false)] {
                let x = (side * x.0, side * x.1);
                plot.strip((x.0.min(x.1), x.0.max(x.1)), (-0.04, -0.04), s, if striped && (i / 3) % 2 == 1 { 0x554A64 } else { LOT });
            }
        }
    }
    let steps = ((TO - FROM) / 2.5) as i32;
    for i in 0..steps {
        let s = (FROM + i as f32 * 2.5, FROM + (i + 1) as f32 * 2.5);
        let mid = (s.0 + s.1) / 2.0;
        let open = to_crossing(mid) < CROSSING;
        for side in [-1.0_f32, 1.0] {
            let order = |a: f32, b: f32| (a.min(b), a.max(b));
            if open {
                plot.strip(order(side * 13.4, side * 19.0), (-0.005, -0.005), s, ASPHALT[1]);
                continue;
            }
            for (k, x) in [13.4, 16.2, 19.0].windows(2).enumerate() {
                plot.strip(order(side * x[0], side * x[1]), (0.14, 0.14), s, WALK[(i as usize + k) % 2]);
            }
            // Low concrete barrier, with a curb behind it.
            let mut wall = Shape::new();
            wall.block((0.0, 0.26), (0.30, -2.52, 0.0), (0.22, -2.52, 0.0), CONCRETE[1]);
            wall.block((0.26, 0.78), (0.18, -2.52, 0.0), (0.09, -2.52, 0.0), CONCRETE[(i % 5 == 0) as usize * 2]);
            plot.put(&wall, side * (HALF_ROAD + 0.28), 0.0, s.0, 0.0);
            if i % 8 == 4 {
                let mut eye = Shape::new();
                eye.glowing().cube(Vec3::ZERO, v(0.05, 0.12, 0.16), ACCENT);
                plot.put(&eye, side * (HALF_ROAD + 0.14), 0.6, s.0, 0.0);
            }
        }
    }
    // Tags on the barrier. The Back Nine sign everything they own, and most of what
    // they do not.
    let tags = ["BACK 9", "FORE!", "PAR 4 LIFE", "NO MULLIGANS", "B9CC", "PLAY IT AS IT LIES", "EAT MY DIVOTS"];
    for i in 0..64 {
        let r = |k: i32| rand(i + 1500, k);
        let s = -120.0 + i as f32 * 48.0 + r(1) * 20.0;
        if to_crossing(s) < CROSSING + 6.0 || s > 2980.0 {
            continue;
        }
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let mut tag = Shape::new();
        write(&mut tag, Face::Comic, tags[i as usize % tags.len()], Vec3::ZERO, 0.8, 5.0, any(&[MINT, GOLD, VIOLET, TEAL, CREAM], r(2)));
        let lean = Transform::from_rotation(Quat::from_rotation_x(-0.15));
        let mut it = Shape::new();
        it.add(&tag, lean);
        plot.put(&it, side * (HALF_ROAD + 0.115), 0.5, s, -side * FRAC_PI_2);
    }
}

fn side_streets(plot: &mut Plot) {
    for (n, &s) in CROSSINGS.iter().enumerate() {
        // Stripes for people brave enough to cross.
        for end in [-1.0, 1.0] {
            let from = s + end * 5.6 - 1.3;
            for i in 0..12 {
                let x = -11.1 + i as f32 * 1.85 + 0.45;
                plot.strip((x, x + 0.95), (0.015, 0.015), (from, from + 2.6), PAINT);
            }
        }
        for side in [-1.0_f32, 1.0] {
            let order = |a: f32, b: f32| (a.min(b), a.max(b));
            for k in 0..11 {
                let (a, b) = (side * (19.0 + k as f32 * 9.0), side * (19.0 + (k + 1) as f32 * 9.0));
                plot.strip(order(a, b), (-0.02, -0.02), (s - 6.5, s + 6.5), ASPHALT[1]);
                plot.strip(order(a + side * 2.0, a + side * 6.0), (-0.01, -0.01), (s - 0.1, s + 0.1), ACCENT);
            }
            // A barricade with amber flashers and a row of drums.
            let mut it = Shape::new();
            for x in [-3.4, 0.0, 3.4] {
                for y in [0.55, 1.05] {
                    it.cube(v(x, y, 0.0), v(3.0, 0.3, 0.06), CREAM);
                    for k in 0..5 {
                        let c = -1.2 + k as f32 * 0.6;
                        let p = |dx: f32, dy: f32| v(x + c + dx, y + dy, 0.035);
                        it.quad(p(-0.22, -0.15), p(0.05, -0.15), p(0.22, 0.15), p(-0.05, 0.15), 0xE0733C);
                    }
                }
                for dx in [-1.2, 1.2] {
                    it.rod(v(x + dx, 0.0, 0.3), v(x + dx, 1.25, -0.03), 0.035, 4, STEEL);
                    it.rod(v(x + dx, 0.0, -0.35), v(x + dx, 1.25, -0.03), 0.035, 4, STEEL);
                    it.glowing().sphere(v(x + dx, 1.38, 0.0), Vec3::splat(0.11), (5, 8), |_, _| AMBER).lit();
                }
            }
            // The club has closed its own corner without asking anybody.
            if (side, s) != (1.0, 2560.0) {
                it.cube(v(0.0, 1.70, -0.05), v(3.2, 0.62, 0.05), DARK);
                write(&mut it, Face::Stencil, "ROAD CLOSED", v(0.0, 1.70, -0.015), 0.46, 2.8, CREAM);
            }
            plot.face(&it, side * 14.3, 0.0, s);
            signal(plot, side, s, n);
        }
    }
}

/// Lights over the crossing on a long arm. They only ever blink amber at this hour.
fn signal(plot: &mut Plot, side: f32, s: f32, n: usize) {
    let mut it = Shape::new();
    it.rod(Vec3::ZERO, v(0.0, 6.6, 0.0), 0.13, 8, STEEL);
    it.rod(v(0.0, 6.3, 0.0), v(-side * 9.6, 7.0, 0.0), 0.08, 6, STEEL);
    for x in [5.2, 9.0] {
        let c = v(-side * x, 6.45, 0.0);
        it.cube(c, v(0.42, 1.15, 0.3), DARK);
        for (k, y) in [0.36, 0.0, -0.36].into_iter().enumerate() {
            for face in [-1.0, 1.0] {
                let mut lamp = Shape::new();
                if k == 1 {
                    lamp.glowing();
                }
                lamp.disc(Vec3::ZERO, 0.14, if k == 1 { AMBER } else { 0x3B3350 });
                let turn = if face > 0.0 { 0.0 } else { PI };
                it.add(&lamp, Transform::from_translation(c + v(0.0, y, face * 0.16)).with_rotation(Quat::from_rotation_y(turn)));
            }
        }
    }
    let names = ["SHANK ST", "WHIFF AV", "SLICE ST", "HOOK LN", "DUFFER AV", "YIPS BLVD", "CHUNK ST", "BACK 9 WY", "LAST PUTT", "LIP OUT", "GIMME CT"];
    for turn in [0.0, PI] {
        let mut board = Shape::new();
        signs::board(&mut board, v(0.0, 0.0, 0.03), (2.9, 0.72), Corner::Round(0.12), (0.05, 0.05), CREAM, 0x2F6B55);
        write(&mut board, Face::Road, names[n % names.len()], v(0.0, 0.0, 0.045), 0.8, 2.5, CREAM);
        it.add(&board, Transform::from_xyz(-side * 2.4, 6.0, 0.0).with_rotation(Quat::from_rotation_y(turn)));
    }
    plot.put(&it, side * 14.4, 0.0, s + side * 7.4, 0.0);
}

fn lights(plot: &mut Plot) {
    let mut lamp = Shape::new();
    lamp.lathe(Vec3::ZERO, &[(0.24, 0.0), (0.22, 0.7), (0.12, 0.85), (0.08, LAMP_HEIGHT)], 8, |i| if i < 2 { CONCRETE[1] } else { STEEL });
    lamp.rod(v(0.0, LAMP_HEIGHT - 0.1, 0.0), v(0.0, LAMP_HEIGHT + 0.5, 2.4), 0.06, 6, STEEL);
    lamp.block_at(0.0, (LAMP_HEIGHT + 0.42, LAMP_HEIGHT + 0.62), (0.17, 2.2, 3.1), (0.1, 2.3, 2.95), STEEL);
    lamp.glowing().cube(v(0.0, LAMP_HEIGHT + 0.40, 2.68), v(0.28, 0.07, 0.74), SODIUM).lit();
    for (side, s) in lamps() {
        plot.face(&lamp, side * 14.3, 0.1, s);
        plot.lamp((side * 11.6, LAMP_HEIGHT + 0.5, s), SODIUM, 0.45, 13.0);
    }
}

/// Wooden poles with far too many wires, and what the block has thrown over them.
fn poles(plot: &mut Plot) {
    let mut pole = Shape::new();
    pole.rod(v(0.0, -0.5, 0.0), v(0.0, 10.6, 0.0), 0.16, 7, 0x6B4A45);
    for y in [9.2, 10.1] {
        pole.cube(v(0.0, y, 0.0), v(2.6, 0.14, 0.12), 0x5C3F40);
        for x in [-1.1, -0.45, 0.45, 1.1] {
            pole.column(v(x, y + 0.07, 0.0), 0.18, (0.06, 0.04), 6, 0x9FB8B0);
        }
    }
    pole.lathe(v(0.32, 7.6, 0.0), &[(0.0, 0.0), (0.27, 0.02), (0.27, 0.95), (0.0, 1.02)], 10, |_| 0x8A869C);
    // Old posters, stapled on in layers.
    for (i, y) in [1.3, 1.75, 2.1].into_iter().enumerate() {
        pole.cube(v(0.0, y, 0.165), v(0.26, 0.36, 0.01), [CREAM, 0xE9B43A, 0x8FC7C0][i]);
    }
    let every = 38.0;
    for side in [-1.0_f32, 1.0] {
        let mut last: Option<Transform> = None;
        for i in 0..86 {
            let s = -200.0 + i as f32 * every + if side > 0.0 { 13.0 } else { 0.0 };
            if s > 3000.0 || under_deck(s, 14.0) {
                last = None;
                continue;
            }
            // The wires go on past it.
            if wall::hides(side, s) {
                continue;
            }
            let s = if to_crossing(s) < CROSSING + 1.0 { s + CROSSING * 2.0 } else { s };
            let here = stand(side * 18.2, 0.1, s, 0.0);
            plot.at(s).add(&pole, here);
            if let Some(last) = last {
                for (y, x) in [(9.42, -1.1), (9.42, 1.1), (10.32, -0.45), (10.32, 1.1), (7.3, 0.0)] {
                    let p = v(x, y, 0.0);
                    wire(plot.at(s - every / 2.0), last * p, here * p, 0.9);
                }
                if i % 2 == 0 {
                    let sag = 0.9 * 4.0 * 0.4 * 0.6;
                    let p = (last * v(-side * 1.1, 9.42, 0.0)).lerp(here * v(-side * 1.1, 9.42, 0.0), 0.4) - Vec3::Y * sag;
                    let mut pair = Shape::new();
                    sneakers(&mut pair, any(&[MINT, CREAM, 0xE0733C, VIOLET], rand(i, 8)));
                    plot.at(s).add(&pair, Transform::from_translation(p).with_scale(Vec3::splat(1.5)));
                }
            }
            last = Some(here);
        }
    }
    // Across the road, low enough to see what hangs there.
    for (i, s) in [120.0_f32, 540.0, 830.0, 1110.0, 1460.0, 1735.0, 2170.0, 2530.0, 2740.0].into_iter().enumerate() {
        let (a, b) = (at(ROAD, -18.2, 9.6, s), at(ROAD, 18.2, 9.6, s + 4.0));
        let m = plot.at(s);
        wire(m, a, b, 1.1);
        for k in 0..3 {
            let t = 0.24 + k as f32 * 0.22 + rand(i as i32, k) * 0.1;
            let p = a.lerp(b, t) - Vec3::Y * 1.1 * 4.0 * t * (1.0 - t);
            let mut pair = Shape::new();
            sneakers(&mut pair, [MINT, CREAM, AMBER, VIOLET, TEAL][(i + k as usize) % 5]);
            m.add(&pair, Transform::from_translation(p).with_scale(Vec3::splat(1.7)).with_rotation(Quat::from_rotation_y(rand(i as i32, k + 9) * TAU)));
        }
        for x in [-18.2, 18.2] {
            plot.put(&pole, x, 0.1, if x < 0.0 { s } else { s + 4.0 }, 0.0);
        }
    }
}

/// Two shoes tied together over a wire at the origin. Golf shoes, if you look closely.
fn sneakers(m: &mut Shape, color: Rgb) {
    for (x, drop) in [(-0.07, 0.62), (0.08, 0.85)] {
        m.rod(Vec3::ZERO, v(x, -drop, 0.0), 0.012, 3, CREAM);
        m.block_at(x, (-drop - 0.13, -drop - 0.09), (0.055, -0.17, 0.12), (0.055, -0.17, 0.12), CREAM);
        m.block_at(x, (-drop - 0.09, -drop + 0.02), (0.05, -0.16, 0.11), (0.04, 0.0, 0.1), color);
        for z in [-0.12, -0.04, 0.05] {
            m.cube(v(x, -drop - 0.145, z), v(0.05, 0.03, 0.025), CHROME);
        }
    }
}

/// A Los Angeles palm: a mile of trunk with a small mop on top.
pub fn palm(m: &mut Shape, height: f32, seed: i32) {
    let r = |i: i32| rand(seed, i);
    let lean = (r(0) - 0.5) * 1.8;
    let p = |t: f32| v(lean * t * t, height * t, (r(1) - 0.5) * t * t);
    for i in 0..8 {
        let (a, b) = (i as f32 / 8.0, (i + 1) as f32 / 8.0);
        m.rod(p(a), p(b), 0.25 - 0.012 * i as f32, 7, if i % 2 == 0 { 0x7C5A58 } else { 0x6E4F52 });
    }
    let top = p(1.0);
    m.surface(Surface::Leaves);
    // The skirt of dead leaves nobody has ever cut.
    m.lathe(top - Vec3::Y * 1.9, &[(0.22, 0.0), (0.62, 0.35), (0.7, 1.0), (0.4, 1.8)], 9, |_| 0x9A7A4E);
    for i in 0..15 {
        let up = 0.75 - (i % 3) as f32 * 0.55 + r(i + 5) * 0.2;
        let turn = Quat::from_rotation_y(i as f32 * 2.4 + r(i + 30) * 0.4);
        let way = turn * v(up.cos(), up.sin(), 0.0);
        let side = turn * Vec3::Z;
        let (root, tip) = (top + way * 0.9, top + way * 2.1 - Vec3::Y * 0.35);
        let color = if i % 2 == 0 { 0x4E8568 } else { 0x3B6B58 };
        // A fan: stem, then five blades.
        m.rod(top, root, 0.03, 3, 0x5E7A4E);
        for k in -2..=2 {
            let spread = |k: f32| tip + side * k * 0.52 - way * k.abs() * 0.16;
            let (a, b) = (spread(k as f32 - 0.5), spread(k as f32 + 0.5));
            let end = spread(k as f32) + way * 0.55 - Vec3::Y * 0.3;
            m.tri(root, a, b, color).tri(root, b, a, color).tri(a, end, b, color).tri(b, end, a, color);
        }
    }
    m.lit();
}

fn palms(plot: &mut Plot) {
    for i in 0..118 {
        let r = |k: i32| rand(i + 3000, k);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let s = -260.0 + i as f32 * 29.0 + r(1) * 8.0;
        if to_crossing(s) < CROSSING + 2.0 || under_deck(s, 16.0) || (WASH - 8.0..WASH + 40.0).contains(&s) || wall::hides(side, s) {
            continue;
        }
        let mut tree = Shape::new();
        palm(&mut tree, 10.0 + r(2) * 8.0, i);
        plot.put(&tree, side * 16.7, 0.1, s, r(3) * TAU);
        let mut bed = Shape::new();
        bed.cube(v(0.0, 0.05, 0.0), v(1.3, 0.04, 1.3), 0x6B4A45);
        plot.put(&bed, side * 16.7, 0.1, s, 0.0);
    }
}

/// Whatever ends up on a sidewalk.
fn clutter(plot: &mut Plot) {
    for i in 0..150 {
        let r = |k: i32| rand(i + 5000, k);
        let side = if r(1) < 0.5 { 1.0 } else { -1.0 };
        let s = mix(-230.0, 2990.0, r(2));
        if to_crossing(s) < CROSSING + 2.5 || under_deck(s, 4.0) {
            continue;
        }
        let mut it = Shape::new();
        match i % 9 {
            0 => {
                // Hydrant.
                it.lathe(Vec3::ZERO, &[(0.2, 0.0), (0.2, 0.08), (0.14, 0.1), (0.14, 0.6), (0.19, 0.62), (0.16, 0.76), (0.0, 0.88)], 9, |_| GOLD);
                it.rod(v(-0.26, 0.45, 0.0), v(0.26, 0.45, 0.0), 0.075, 7, GOLD);
            }
            1 | 2 => {
                // Bags and a can.
                it.lathe(Vec3::ZERO, &[(0.28, 0.0), (0.33, 0.9), (0.36, 0.92), (0.0, 0.94)], 10, |_| 0x7C768E);
                for k in 0..3 {
                    it.blob(v(0.55 + r(4 + k) * 0.6, 0.26, r(8 + k) - 0.5), v(0.36, 0.33, 0.36), 0.3, i * 3 + k, [0x3B3350, 0x474060, 0x32504E][k as usize]);
                }
            }
            3 => {
                // A shopping cart far from home, with a bag of clubs in it.
                for z in [-0.4, 0.4] {
                    for x in [-0.24, 0.24] {
                        it.wheel(v(x, 0.08, z), 0.08, 0.04, STEEL);
                        it.rod(v(x, 0.12, z), v(x, 0.5, z), 0.018, 4, CHROME);
                    }
                }
                for k in 0..5 {
                    let y = 0.5 + k as f32 * 0.12;
                    for x in [-0.27, 0.27] {
                        it.rod(v(x, y, -0.5), v(x, y, 0.45), 0.012, 3, CHROME);
                    }
                    for z in [-0.5, 0.45] {
                        it.rod(v(-0.27, y, z), v(0.27, y, z), 0.012, 3, CHROME);
                    }
                }
                it.rod(v(0.0, 0.5, 0.1), v(0.0, 1.25, -0.25), 0.13, 8, MINT);
                for k in 0..4 {
                    let x = -0.09 + k as f32 * 0.06;
                    it.rod(v(x, 1.2, -0.22), v(x * 1.8, 1.7, -0.4), 0.014, 4, CHROME);
                    it.cube(v(x * 1.8, 1.72, -0.45), v(0.05, 0.05, 0.13), DARK);
                }
            }
            4 => {
                // Newspaper boxes.
                for (k, color) in [TEAL, GOLD, 0x8C5F86].into_iter().enumerate() {
                    let x = k as f32 * 0.55 - 0.55;
                    it.cube(v(x, 0.78, 0.0), v(0.46, 0.62, 0.4), color);
                    it.surface(Surface::Glass).cube(v(x, 0.88, 0.2), v(0.34, 0.28, 0.03), 0x2E2A4C).lit();
                    it.rod(v(x, 0.0, 0.0), v(x, 0.5, 0.0), 0.05, 5, STEEL);
                }
            }
            5 | 6 => {
                // Parking meters. All expired.
                for x in [-2.2, 0.0, 2.2] {
                    it.rod(v(x, 0.0, 0.0), v(x, 1.1, 0.0), 0.035, 5, STEEL);
                    it.blob(v(x, 1.25, 0.0), v(0.11, 0.19, 0.09), 0.0, 1, 0x8A869C);
                    it.glowing().cube(v(x, 1.3, 0.09), v(0.1, 0.05, 0.02), AMBER).lit();
                }
            }
            7 => {
                // A sofa, free to a good home since spring.
                let color = any(&[0x8C5F86, 0x4F7F62, 0xC98B5A], r(5));
                it.cube(v(0.0, 0.32, 0.0), v(1.9, 0.34, 0.85), color);
                it.cube(v(0.0, 0.72, -0.36), v(1.9, 0.6, 0.24), color);
                for x in [-0.98, 0.98] {
                    it.cube(v(x, 0.48, 0.0), v(0.2, 0.5, 0.88), color);
                }
                it.cube(v(0.35, 0.53, 0.04), v(0.7, 0.13, 0.66), 0xD9C2A6);
                write(&mut it, Face::Hand, "FREE", v(-0.3, 0.75, -0.23), 0.4, 0.9, CREAM);
            }
            _ => {
                // Bus bench with somebody's face-saving advertisement.
                it.cube(v(0.0, 0.46, 0.0), v(2.2, 0.07, 0.5), 0xB9775A);
                it.cube(v(0.0, 0.82, -0.24), v(2.2, 0.55, 0.06), [CREAM, GOLD][i as usize / 9 % 2]);
                for x in [-0.9, 0.9] {
                    it.cube(v(x, 0.22, 0.0), v(0.1, 0.44, 0.45), CONCRETE[1]);
                }
                let ad = ["SANDY TRAPP, REALTOR", "BAD LIE? GOOD LAWYER.", "LEARN TO PUTT BY MAIL"][i as usize / 9 % 3];
                write(&mut it, Face::Road, ad, v(0.0, 0.83, -0.2), 0.34, 2.0, DARK);
            }
        }
        // Further back where cars stand.
        let full = parked::places().any(|(_, on, at)| on == side && (at - s).abs() < 5.0);
        plot.face(&it, side * if full { 16.6 } else { mix(14.9, 15.6, r(7)) }, 0.14, s);
    }
}

/// Plates over holes the city has been meaning to fill, with cones to show the lane.
fn road_works(plot: &mut Plot) {
    for (i, plate) in ROAD.plates().iter().enumerate() {
        let (w, l) = (Plate::HALF_WIDTH, Plate::HALF_LENGTH);
        let mut it = Shape::new();
        // Ramped, so the ball has something to climb.
        it.block((0.0, 0.10), (w + 0.12, -l - 0.1, l + 0.1), (w - 0.05, -l + 0.5, l - 0.5), 0x9C98B4);
        for end in [-1.0, 1.0] {
            // Arrows and hazard stripes, bright enough to aim at.
            for k in 0..5 {
                let x = -w + 0.3 + k as f32 * 0.6;
                let z = end * (l - 0.75);
                it.floor((x - 0.18, x + 0.18), (z - 0.2, z + 0.2), 0.108, if k % 2 == 0 { ACCENT } else { DARK });
            }
        }
        for z in [0.9, -0.2, -1.3] {
            let p = |x: f32, dz: f32| v(x, 0.11, z + dz);
            it.glowing();
            it.quad(p(-0.9, 0.7), p(-0.9, 0.35), p(0.0, -0.55), p(0.0, -0.2), CYAN);
            it.quad(p(0.0, -0.2), p(0.0, -0.55), p(0.9, 0.35), p(0.9, 0.7), CYAN);
            it.lit();
        }
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            it.column(v(x * (w - 0.2), 0.1, z * (l - 0.35)), 0.05, (0.08, 0.06), 6, STEEL);
        }
        plot.put(&it, plate.x, 0.0, plate.s, 0.0);
        // The warning comes early, on the sidewalk.
        let mut sign = Shape::new();
        sign.rod(v(0.0, 0.0, -0.05), v(0.0, 2.3, -0.05), 0.045, 5, STEEL);
        let p = |x: f32, y: f32| v(x, 2.2 + y, 0.0);
        sign.quad(p(-0.95, 0.0), p(0.0, -0.95), p(0.95, 0.0), p(0.0, 0.95), 0xF0A03A);
        sign.quad(p(0.0, 0.95), p(0.95, 0.0), p(0.0, -0.95), p(-0.95, 0.0), STEEL);
        write(&mut sign, Face::Road, ["BUMP", "HOP", "PLATE", "BOING"][i % 4], v(0.0, 2.3, 0.02), 0.85, 1.3, DARK);
        write(&mut sign, Face::Road, "AHEAD", v(0.0, 1.84, 0.02), 0.5, 0.8, DARK);
        plot.put(&sign, 14.6, 0.1, plate.s - 70.0, 0.15);
        let mut cone = Shape::new();
        traffic_cone(&mut cone);
        for k in 0..5 {
            plot.put(&cone, 13.9, 0.14, plate.s - 24.0 + k as f32 * 12.0, 0.0);
        }
    }
}

pub fn traffic_cone(m: &mut Shape) {
    m.cube(v(0.0, 0.03, 0.0), v(0.44, 0.06, 0.44), DARK);
    m.lathe(v(0.0, 0.05, 0.0), &[(0.17, 0.0), (0.125, 0.25), (0.09, 0.42), (0.04, 0.72), (0.0, 0.73)], 9, |i| if i == 1 { CREAM } else { 0xF0803A });
}

/// The freeway overhead: girders, a parapet with signs, and columns with paintings.
fn freeway(plot: &mut Plot, deck: &sim::Deck) {
    let middle = (deck.from + deck.to) / 2.0;
    let half = (deck.to - deck.from) / 2.0;
    let mut m = Shape::new();
    let long = 260.0;
    m.cube(v(0.0, deck.top - 0.45, 0.0), v(long, 0.9, half * 2.0), CONCRETE[0]);
    let girders = 7;
    for i in 0..girders {
        let z = mix(-half + 1.4, half - 1.4, i as f32 / (girders - 1) as f32);
        m.block_at(0.0, (deck.under, deck.top - 0.88), (long / 2.0, z - 0.45, z + 0.45), (long / 2.0, z - 0.8, z + 0.8), CONCRETE[1]);
    }
    for end in [-1.0, 1.0] {
        let z = end * (half - 0.2);
        m.cube(v(0.0, deck.top + 0.45, z), v(long, 0.95, 0.35), CONCRETE[2]);
        m.cube(v(0.0, deck.top - 0.1, z + end * 0.12), v(long, 0.24, 0.4), CONCRETE[1]);
        for i in 0..14 {
            let x = -123.0 + i as f32 * 19.0;
            m.rod(v(x, deck.top + 0.9, z), v(x, deck.top + 8.0, z), 0.08, 5, STEEL);
            m.rod(v(x, deck.top + 8.0, z), v(x, deck.top + 8.3, z - end * 2.0), 0.05, 5, STEEL);
            m.glowing().cube(v(x, deck.top + 8.2, z - end * 2.2), v(0.3, 0.09, 0.8), SODIUM).lit();
        }
        // Signs for the people up there, and one for those below.
        let turn = Quat::from_rotation_y(if end > 0.0 { 0.0 } else { PI });
        let mut board = Shape::new();
        for (x, text, small) in [(-7.4, "BACK 9", "EXIT ONLY"), (7.4, "FRONT 9", "2 MILES")] {
            let c = v(x, 0.0, 0.08);
            signs::board(&mut board, c, (6.2, 2.9), Corner::Round(0.35), (0.14, 0.0), CREAM, 0x2F6B55);
            signs::rim(&mut board, c + Vec3::Z * 0.015, (6.2, 2.9), Corner::Round(0.35), 0.1, 0.06, CREAM);
            write(&mut board, Face::Road, text, c + v(0.0, 0.4, 0.02), 2.0, 5.2, CREAM);
            write(&mut board, Face::Road, small, c + v(0.0, -0.85, 0.02), 1.0, 5.0, AMBER);
        }
        // Clear height, in the only unit that matters here.
        board.cube(v(0.0, -2.35, -0.25), v(5.4, 0.72, 0.1), AMBER);
        write(&mut board, Face::Road, "CLEARANCE: ONE LOB", v(0.0, -2.35, -0.19), 1.0, 5.0, DARK);
        m.add(&board, Transform::from_xyz(0.0, deck.top + 1.5, end * (half + 0.12)).with_rotation(turn));
    }
    // Lamps between the girders, so nobody drives into the dark.
    for x in [-9.0, 0.0, 9.0] {
        for i in 0..4 {
            let z = mix(-half + 5.0, half - 5.0, i as f32 / 3.0);
            m.glowing().cube(v(x, deck.under + 0.1, z), v(1.5, 0.1, 0.32), SODIUM).lit();
        }
    }
    // Columns stand clear of the sidewalks' edge.
    for (k, x) in [-46.0_f32, -31.0, -16.6, 16.6, 31.0, 46.0].into_iter().enumerate() {
        for i in 0..4 {
            let z = mix(-half + 3.0, half - 3.0, i as f32 / 3.0);
            m.lathe(v(x, -0.1, z), &[(1.05, 0.0), (1.0, 0.3), (1.0, deck.under - 1.3), (1.7, deck.under - 0.2), (1.7, deck.under + 0.1)], 14, |_| CONCRETE[1]);
            // Argyle, painted all the way round by a steady hand.
            for row in 0..3 {
                for j in 0..7 {
                    let a = (j as f32 + 0.5 * (row % 2) as f32) / 7.0 * TAU;
                    let p = |da: f32, y: f32| v(x + (a + da).cos() * 1.03, 1.6 + row as f32 * 0.85 + y, z - (a + da).sin() * 1.03);
                    let color = [MINT, GOLD, VIOLET, TEAL][(k + i + row) % 4];
                    m.quad(p(-0.3, 0.0), p(0.0, -0.7), p(0.3, 0.0), p(0.0, 0.7), color);
                }
            }
        }
        m.cube(v(x, deck.under - 0.1, 0.0), v(2.6, 0.5, half * 2.0 - 1.0), CONCRETE[0]);
    }
    plot.put(&m, 0.0, 0.0, middle, 0.0);
    // Embankments where the deck comes down on both sides.
    for side in [-1.0, 1.0] {
        let mut hill = Shape::new();
        hill.block((-0.1, deck.under), (34.0, -half - 12.0, half + 12.0), (22.0, -half, half), 0x5E5570);
        plot.put(&hill, side * 104.0, 0.0, middle, 0.0);
    }
}

/// Towers on the horizon, too far off to ever get to.
fn downtown(plot: &mut Plot) {
    for i in 0..34 {
        let r = |k: i32| rand(i + 7000, k);
        let (side, s) = (if i % 2 == 0 { 1.0 } else { -1.0 }, -300.0 + i as f32 * 140.0);
        let x = side * (190.0 + r(1) * 170.0);
        if ROAD.curvature(s) != 0.0 {
            continue;
        }
        let (w, h) = (16.0 + r(2) * 16.0, 30.0 + r(3).powi(2) * 85.0);
        let mut m = Shape::new();
        let color = any(&[0x3F3860, 0x484068, 0x373258], r(4));
        m.cube(v(0.0, h / 2.0, 0.0), v(w, h, w), color);
        m.cube(v(0.0, h + 2.0, 0.0), v(w * 0.6, 4.0, w * 0.6), color);
        m.glowing();
        for turn in 0..4 {
            let turn = Quat::from_rotation_y(turn as f32 * FRAC_PI_2);
            for row in 0..(h / 4.0) as i32 {
                for col in 0..6 {
                    if rand(i * 50 + row, col + turn.y as i32 * 9 + 40) > 0.62 {
                        let c = v((col as f32 - 2.5) * w / 6.6, 3.0 + row as f32 * 4.0, w / 2.0 + 0.1);
                        let q = [v(-1.0, -0.9, 0.0), v(1.0, -0.9, 0.0), v(1.0, 0.9, 0.0), v(-1.0, 0.9, 0.0)].map(|d| turn * (c + d));
                        m.quad(q[0], q[1], q[2], q[3], any(&[0xD9A860, 0xE8C98A, 0x8FC7D8], rand(row, col + i)));
                    }
                }
            }
        }
        m.cube(v(0.0, h + 4.6, 0.0), v(0.7, 0.7, 0.7), AMBER).lit();
        plot.put(&m, x, 0.0, s, r(5));
    }
}

/// The 19th Hole car wash. In golf its drain is the hole, with a rug of plastic
/// grass around it; the ball stops at the strips in the doorway.
pub fn finish(race: bool) -> Shape {
    let mut m = Shape::new();
    if race {
        let size = HALF_ROAD / 10.0;
        for i in 0..20 {
            let x = -HALF_ROAD + i as f32 * size;
            for row in 0..3 {
                let z = row as f32 * size;
                m.floor((x, x + size), (z, z + size), 0.02, if (i + row) % 2 == 0 { PAINT } else { DARK });
            }
        }
        // A bedsheet with a checkered edge between two poles.
        for i in 0..36 {
            let (x, y) = (-HALF_ROAD + 0.4 + i as f32 * 0.7, 7.0 + (i as f32 * 0.5).sin() * 0.12);
            for row in 0..2 {
                let color = if (i + row) % 2 == 0 { PAINT } else { DARK };
                m.cube(v(x + 0.35, y + row as f32 * 1.75, 0.0), v(0.7, 0.35, 0.06), color);
            }
            m.cube(v(x + 0.35, y + 0.875, 0.0), v(0.7, 1.4, 0.05), CREAM);
        }
        write(&mut m, Face::Hand, "THAT'S THE BLOCK. SLOW DOWN.", v(0.0, 7.9, 0.06), 2.1, 20.0, DARK);
        for side in [-1.0, 1.0] {
            m.rod(v(side * (HALF_ROAD + 0.8), 0.0, 0.0), v(side * (HALF_ROAD + 0.8), 9.4, 0.0), 0.14, 7, 0x6B4A45);
        }
    } else {
        let len = sim::FUNNEL_LENGTH;
        for i in 0..14 {
            let z = len * (1.0 - i as f32 / 14.0);
            // Unrolled in lengths, not quite straight.
            let off = (rand(i, 3) - 0.5) * 0.5;
            m.floor((-HALF_ROAD + 0.7 + off, HALF_ROAD - 0.7 + off), (z - len / 14.0, z), 0.02, if i % 2 == 0 { 0x3E8F6B } else { 0x358062 });
        }
        m.floor((-HALF_ROAD, HALF_ROAD), (-30.0, 0.0), 0.02, 0x3E8F6B);
        let h = HOLE_HALF_SIZE;
        // The drain, without its grate: a steel frame, striped so that nobody walks in.
        m.floor((-h - 0.7, h + 0.7), (-h - 0.7, h + 0.7), 0.03, 0xA9A4BC);
        for i in 0..14 {
            let x = -h - 0.6 + i as f32 * (h * 2.0 + 1.2) / 14.0;
            for z in [-h - 0.35, h + 0.35] {
                m.floor((x, x + 0.28), (z - 0.33, z + 0.33), 0.036, if i % 2 == 0 { ACCENT } else { DARK });
            }
        }
        for i in 1..5 {
            let z = i as f32 * 14.0;
            for side in [-1.0f32, 1.0] {
                let (a, b) = (v(side * 3.0, 0.03, z + 2.2), v(0.0, 0.03, z));
                let (c, d) = (b + Vec3::Z * 1.3, a + Vec3::Z * 1.3);
                if side < 0.0 { m.quad(d, c, b, a, PAINT) } else { m.quad(a, b, c, d, PAINT) };
            }
        }
        m.punch(Vec3::ZERO, h);
        crate::cup::inside(&mut m);
    }
    m.add(&car_wash(), Transform::from_xyz(0.0, 0.0, -(WASH - COURSE_LENGTH)));
    m
}

/// Spans the whole road. The doorway is z = 0 and it goes back to -z.
fn car_wash() -> Shape {
    let mut m = Shape::new();
    let (half, deep, door) = (HALF_ROAD + 0.4, 26.0, 6.2);
    for side in [-1.0, 1.0] {
        // Tiled sides, with a window to watch your own car go by.
        m.cube(v(side * (half + 1.0), 4.5, -deep / 2.0), v(2.0, 9.0, deep), 0x4F8F96);
        for i in 0..9 {
            for k in 0..2 {
                let color = if (i + k) % 2 == 0 { CREAM } else { TEAL };
                m.cube(v(side * (half + 0.5 + k as f32), 0.45 + i as f32 * 0.72, 0.02), v(0.96, 0.68, 0.08), color);
            }
        }
        m.glowing().cube(v(side * (half + 0.02), 3.6, -deep / 2.0), v(0.1, 0.25, deep - 2.0), CYAN).lit();
        // Brushes just inside.
        for z in [-5.0, -9.0] {
            let c = v(side * (half - 1.6), 0.3, z);
            for i in 0..11 {
                let y = i as f32 * 0.45;
                m.lathe(c + Vec3::Y * y, &[(0.4, 0.0), (1.25, 0.08), (1.25, 0.32), (0.4, 0.44)], 12, |_| if i % 2 == 0 { 0x5C8FB8 } else { MINT });
            }
        }
    }
    m.cube(v(0.0, (door + 9.0) / 2.0, -deep / 2.0), v(half * 2.0, 9.0 - door, deep), 0x4F8F96);
    m.cube(v(0.0, 9.15, -deep / 2.0), v(half * 2.0 + 4.6, 0.35, deep + 0.6), CREAM);
    m.cube(v(0.0, door + 0.1, 0.1), v(half * 2.0 + 0.4, 0.3, 0.5), GOLD);
    // Strips hanging in the doorway: soft enough for a car, too much for a ball.
    let count = 46;
    for i in 0..count {
        let x = mix(-half + 0.3, half - 0.3, i as f32 / (count - 1) as f32);
        let long = door - 0.35 - rand(i, 5) * 0.25;
        let sway = (rand(i, 6) - 0.5) * 0.5;
        let color = [0x5C8FB8, MINT, 0x5C8FB8, CREAM][i as usize % 4];
        let (a, b) = (v(x, door, -0.1), v(x + sway * 0.3, door - long, sway));
        let w = v(0.21, 0.0, 0.0);
        m.quad(b - w, b + w, a + w, a - w, color).quad(a - w, a + w, b + w, b - w, color);
    }
    // The sign, on a crown of steel above the roof.
    for x in [-11.0, -5.5, 0.0, 5.5, 11.0] {
        m.rod(v(x, 9.2, -0.8), v(x, 12.6, -0.8), 0.12, 6, STEEL);
        m.rod(v(x, 9.2, -3.2), v(x, 12.0, -0.8), 0.09, 5, STEEL);
    }
    m.cube(v(0.0, 11.4, -0.45), v(25.0, 3.6, 0.3), DARK);
    m.cube(v(0.0, 11.4, -0.5), v(25.5, 4.1, 0.25), GOLD);
    signs::tube(&mut m, v(0.0, 11.4, -0.28), (24.0, 3.2), Corner::Step(0.5), 0.05, 0.08, CYAN);
    neon(&mut m, Face::Deco, "19TH HOLE", v(0.0, 11.85, -0.24), 3.5, 15.0, CYAN);
    m.glowing();
    for side in [-1.0, 1.0] {
        signs::icon(&mut m, Icon::Drop, v(side * 9.6, 11.4, -0.24), 2.2, (AMBER, DARK));
    }
    m.lit();
    neon(&mut m, Face::Tube, "HAND CAR WASH    BALLS FREE", v(0.0, 10.4, -0.24), 1.2, 16.0, AMBER);
    neon(&mut m, Face::Deco, "PLEASE DO NOT TIP THE CARS", v(0.0, 7.5, 0.03), 1.2, 22.0, LIME);
    // Bulbs all the way round.
    m.glowing();
    for i in 0..52 {
        let x = -12.6 + i as f32 * 0.494;
        for y in [9.5, 13.3] {
            m.sphere(v(x, y, -0.32), Vec3::splat(0.09), (4, 6), |_, _| if i % 2 == 0 { WARM } else { AMBER });
        }
    }
    m.lit();
    // The pole sign you can see from the freeway: a ball on a tee, and an arrow down.
    let x = half + 5.0;
    m.rod(v(x, 0.0, -2.0), v(x, 30.0, -2.0), 0.45, 9, STEEL);
    m.rod(v(x + 1.6, 0.0, -2.0), v(x + 1.6, 24.0, -2.0), 0.3, 8, STEEL);
    m.cube(v(x, 27.0, -1.5), v(9.0, 6.4, 0.6), DARK);
    m.cube(v(x, 27.0, -1.55), v(9.6, 7.0, 0.42), GOLD);
    neon(&mut m, Face::Deco, "19", v(x, 27.3, -1.17), 6.6, 8.0, CYAN);
    neon(&mut m, Face::Tube, "WASH", v(x, 24.6, -1.17), 1.3, 7.0, AMBER);
    m.lathe(v(x, 31.0, -1.8), &[(0.35, 0.0), (0.3, 1.6), (1.1, 2.4), (0.0, 2.5)], 14, |_| GOLD);
    m.glowing().sphere(v(x, 35.3, -1.8), Vec3::splat(2.1), (9, 14), |r, s| if (r + s) % 2 == 0 { 0xFFF6E0 } else { 0xE8DCC8 });
    for k in 0..3 {
        let y = 21.6 - k as f32 * 2.0;
        let p = |dx: f32, dy: f32| v(x + dx, y + dy, -1.2);
        m.quad(p(-1.8, 0.9), p(0.0, -0.9), p(0.0, -0.1), p(-1.8, 1.7), LIME);
        m.quad(p(0.0, -0.9), p(1.8, 0.9), p(1.8, 1.7), p(0.0, -0.1), LIME);
    }
    m.lit();
    m
}
