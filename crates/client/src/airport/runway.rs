//! Everything behind the loading ramp: the bed of lost luggage, the tower, the runway and its jet, and the finish.
//! s 1700 to the end.
//!
//! The runway is also the last hole, so a golf course goes on to the left of it, and what planes need is to the right.
//! From s 2200 on the road is straight. `BESIDE` is where the concrete ends there and the grass begins, a little lower.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::{COURSE_LENGTH, FUNNEL_LENGTH, HALF_ROAD, Mode, airport::{BAGS, LIFTS_OFF, RAMPS, TOUCHDOWN}, studio::{SIDES, floor}};

use super::{AMBER, BLUE, CONCRETE, CREAM, DARK, EDGE_LAMP, Job, LAMP, LINE, MINT, ORANGE, PAINT, Paint, ROAD, SEAM, STEEL, YELLOW, hall, jet::{self, Airline}, job, paint, props::{self, SIGN}, rand, shows::Stagehand, slab, strip, there, turned, v, vehicles};
use crate::{
    art::{Rgb, Shape, Surface},
    crowd::{Rows, Seat, Way, beside},
    lettering::Face,
    scene,
    signs::{Corner, Icon, board, hazard, write},
    track::at,
};

mod bends;

pub const RUNWAY: Paint = Paint { lane: [0x59627A, 0x565F77], middle: [0x626B84, 0x5F6881], line: LINE, verge: 0x4A5268, barrier: [ORANGE, CREAM] };

/// The lamps along the middle of the runway.
pub const LAMPS: usize = 27;

pub fn lamp_at(i: usize) -> f32 {
    2215.0 + (LIFTS_OFF - 2215.0) * i as f32 / (LAMPS - 1) as f32
}

/// How high the grass is, and what lies on it.
const FIELD: f32 = -0.3;
const BESIDE: f32 = 30.0;
const WHITE: Rgb = 0xFFFDF2;
const SAND: Rgb = 0xEBD6A2;
const GLASS: Rgb = 0x2B4A78;

pub fn build() -> Vec<Job> {
    let mut jobs = bends::build();
    jobs.extend([
        job(hatching),
        job(numbers),
        job(stairs),
        job(bags),
        job(tower),
        job(behind_the_plane),
        job(signs),
        job(|| edge(2200.0, 2500.0)),
        job(|| edge(2500.0, 2920.0)),
        job(|| mown(2230.0, 2560.0)),
        job(|| mown(2560.0, 2900.0)),
        job(approach),
        job(|| there(114.0, FIELD + 0.1, 2340.0).around(&hangar_with_nose())),
        job(|| there(114.0, FIELD + 0.1, 2412.0).around(&hangar_with_tail())),
        job(hangar_yard),
        job(|| turned(76.0, FIELD + 0.1, 2492.0, FRAC_PI_2 + 0.25).around(&jet::parked(Airline::Divot))),
        job(|| turned(84.0, FIELD + 0.1, 2566.0, FRAC_PI_2 - 0.2).around(&jet::parked(Airline::Mulligan))),
        job(rescue),
        job(practice),
        job(spotters),
        job(small_ones),
        job(circle),
        job(trees),
        job(gate_nineteen),
        job(around_the_green),
        job(|| turned(-72.0, FIELD + 0.1, 3052.0, -FRAC_PI_2 - 0.3).around(&jet::parked(Airline::Bogey))),
        job(|| turned(80.0, FIELD + 0.1, 3075.0, FRAC_PI_2 + 0.5).around(&jet::parked(Airline::Wedge))),
        job(far_end),
        job(campers),
        job(salute),
        job(stand),
    ]);
    jobs
}

/// A shape somewhere else.
trait Around {
    fn around(self, it: &Shape) -> Shape;
}

impl Around for Transform {
    fn around(self, it: &Shape) -> Shape {
        let mut m = Shape::new();
        m.add(it, self);
        m
    }
}

// ----------------------------------------------------------------- Runway

/// The stripes a runway begins with, and which one it is.
fn numbers() -> Shape {
    let mut m = Shape::new();
    // Between the lines of the lanes, and off the road on the concrete.
    for side in [-1.0f32, 1.0] {
        for (x, wide) in [(0.45, 1.15), (2.1, 1.15), (4.4, 1.05), (6.0, 1.05), (8.0, 1.05), (9.6, 1.05), (15.2, 1.5), (17.8, 1.5), (20.4, 1.5), (23.0, 1.5), (25.6, 1.5)] {
            let (a, b) = (side * x, side * (x + wide));
            paint(&mut m, (a.min(b), a.max(b)), (2222.0, 2250.0), LINE);
        }
        // Where to aim, for those with wings.
        for x in [17.0, 21.0] {
            for s in [2310.0, 2400.0] {
                let (a, b) = (side * x, side * (x + 3.0));
                paint(&mut m, (a.min(b), a.max(b)), (s, s + 34.0), LINE);
            }
        }
        let (a, b) = (side * 28.2, side * 28.8);
        paint(&mut m, (a.min(b), a.max(b)), (2215.0, 2920.0), LINE);
    }
    let mut words = Shape::new();
    write(&mut words, Face::Road, "18", Vec3::ZERO, 7.4, 6.4, LINE);
    // Long, as whoever reads it is low and fast.
    m.add(&words, there(0.0, PAINT, 2272.0) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.45, 3.6, 1.0)));
    // It has landed here before. More than once each time.
    for (s, long) in [(TOUCHDOWN + 4.0, 26.0), (TOUCHDOWN + 41.0, 14.0), (TOUCHDOWN + 64.0, 9.0)] {
        for x in [-1.98, -1.42, 1.42, 1.98] {
            let p = |x: f32, s: f32| at(ROAD, x, PAINT + 0.014, s);
            m.quad(p(x - 0.19, s), p(x + 0.19, s), p(x + 0.13, s + long), p(x - 0.13, s + long), 0x3F475C);
        }
    }
    m
}

/// Lamps on both sides of the runway, and how many hundred meters are left.
fn edge(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    let mut s = from + 10.0;
    while s < to {
        for side in [-1.0f32, 1.0] {
            let place = there(side * 15.0, 0.0, s);
            let mut it = Shape::new();
            it.column(Vec3::ZERO, 1.2, (0.22, 0.10), 6, YELLOW);
            it.glowing().sphere(v(0.0, 1.4, 0.0), Vec3::splat(0.26), (4, 6), |_, _| EDGE_LAMP);
            m.add(&it, place);
        }
        s += 20.0;
    }
    for left in 1..=7 {
        let s = COURSE_LENGTH - left as f32 * 100.0;
        if s < from || s >= to {
            continue;
        }
        for side in [-1.0f32, 1.0] {
            let mut it = Shape::new();
            board(&mut it, v(0.0, 2.1, 0.0), (2.6, 2.6), Corner::Round(0.2), (0.5, 0.14), CREAM, DARK);
            let mut number = Shape::new();
            write(number.glowing(), Face::Road, ["1", "2", "3", "4", "5", "6", "7"][left - 1], Vec3::Z * 0.05, 4.2, 2.2, YELLOW);
            it.add(&number, Transform::from_xyz(0.0, 2.1, 0.0));
            // The same from behind, for the mirror.
            crate::signs::sheet(&mut number, Vec3::ZERO, (2.32, 2.32), Corner::Round(0.12), DARK);
            it.add(&number, Transform::from_xyz(0.0, 2.1, -0.52).with_rotation(Quat::from_rotation_y(PI)));
            it.cube(v(0.0, 0.4, -0.25), v(1.6, 0.8, 0.3), STEEL);
            m.add(&it, turned(side * 17.2, 0.0, s, -side * 0.2));
        }
    }
    m
}

/// The grass beside it is mown like a fairway, in long stripes.
fn mown(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    for side in [-1.0f32, 1.0] {
        for k in 0..4 {
            let (a, b) = (side * (BESIDE + k as f32 * 10.0), side * (BESIDE + (k + 1) as f32 * 10.0));
            let mut s = from;
            while s < to {
                strip(&mut m, (a.min(b), a.max(b)), FIELD + 0.05, (s, (s + 60.0).min(to)), if k % 2 == 0 { 0x6DA05A } else { 0x5C9154 });
                s += 60.0;
            }
        }
    }
    m
}

/// Rows of lamps that lead to the runway, straight back from it. The road comes from the side.
fn approach() -> Shape {
    let mut m = Shape::new();
    for i in 0..11 {
        let back = 40.0 + i as f32 * 28.0;
        let place = there(0.0, FIELD, 2205.0) * Transform::from_xyz(0.0, 0.0, back);
        let across = crate::track::on_road(ROAD, place.translation, 2205.0 - back).0.abs();
        if across < 26.0 {
            continue;
        }
        let (high, half) = (1.6 + i as f32 * 0.42, if i % 4 == 3 { 7.0 } else { 3.6 });
        let mut it = Shape::new();
        for x in [-half * 0.7, half * 0.7] {
            it.rod(v(x, 0.0, 0.0), v(x, high, 0.0), 0.12, 5, ORANGE);
        }
        it.cube(v(0.0, high, 0.0), v(half * 2.0, 0.22, 0.3), ORANGE);
        it.glowing();
        for k in -2..=2 {
            it.sphere(v(k as f32 * half / 2.1, high + 0.35, 0.0), Vec3::splat(0.3), (4, 6), |_, _| LAMP);
        }
        m.add(&it, place);
    }
    m
}

fn signs() -> Shape {
    let mut m = Shape::new();
    m.add(&props::standing(SIGN, 3.4, Icon::Flag, "RUNWAY 18", "PLEASE REPLACE ALL DIVOTS"), turned(-24.5, 0.0, 2212.0, 0.2));
    m.add(&props::standing(SIGN, 3.4, Icon::Ticket, "NOW BOARDING ALL ROWS", "MIND THE GAP. IT IS 60 METERS"), turned(-24.0, 0.0, 2668.0, 0.2));
    m.add(&props::standing(SIGN, 3.4, Icon::Plane, "NO STOPPING", "THIS MEANS YOU, STUDENT PILOT"), turned(24.0, 0.0, 2292.0, -0.2));
    m.add(&props::standing(SIGN, 3.4, Icon::Eye, "OBJECTS IN MIRROR", "ARE LANDING"), turned(24.0, 0.0, 2468.0, -0.2));
    m.add(&props::standing((13.0, 3.0), 2.6, Icon::Ball, "END OF RUNWAY", "THE REST IS ROUGH"), turned(-23.0, 0.0, 3052.0, 0.2));
    // What flies here, and why.
    let ads = [
        (2790.0, 1.0, Airline::Mulligan, BLUE, YELLOW, "ALWAYS A SECOND TRY"),
        (2852.0, 1.0, Airline::Bogey, 0x33405E, YELLOW, "ONE MORE THAN PLANNED"),
        (2744.0, -1.0, Airline::Divot, 0x3F7A46, 0xF6EBD2, "WE LEAVE A MARK"),
        (2888.0, -1.0, Airline::Wedge, 0x2F7F78, 0xF6EBD2, "UP. THEN DOWN. SOON"),
    ];
    for (s, side, line, back, bright, small) in ads {
        let mut it = Shape::new();
        board(&mut it, v(0.0, 7.4, 0.0), (17.0, 7.0), Corner::Round(0.5), (0.6, 0.22), CREAM, back);
        if line == Airline::Bogey {
            // Its stripes are as dark as the board, so they get the yellow of its tail.
            crate::signs::sheet(&mut it, v(-5.4, 7.5, 0.03), (5.6, 6.0), Corner::Round(0.3), YELLOW);
        }
        it.add(&jet::emblem(line), Transform::from_xyz(-5.4, 7.5, 0.06).with_scale(Vec3::splat(1.5)));
        write(&mut it, Face::Road, line.name(), v(2.6, 8.6, 0.06), 4.6, 10.0, bright);
        write(&mut it, Face::Road, small, v(2.6, 5.9, 0.06), 2.1, 10.0, CREAM);
        let mut rear = Shape::new();
        props::back(&mut rear, (17.0, 7.0), 0.6, if side > 0.0 { "YOUR BALL IS BEHIND YOU" } else { "" });
        it.add(&rear, Transform::from_xyz(0.0, 7.4, 0.0));
        for x in [-6.0, 6.0] {
            it.cube(v(x, 2.2, -1.15), v(0.5, 9.4, 0.5), STEEL);
        }
        m.add(&it, turned(side * 41.0, FIELD, s, -side * 0.42));
    }
    m
}

// ------------------------------------------------------------ Lost luggage

/// Suitcases that have been driven over so often that they are flat, and what was in them. It brakes, as loose gravel does.
fn bags() -> Shape {
    let mut m = Shape::new();
    let clothes = [CREAM, MINT, YELLOW, 0x5F8FD0, ORANGE, WHITE];
    for i in 0..150 {
        let r = |k: i32| rand(i + 900, k);
        let (x, s) = (-3.0 + 6.0 * r(1), BAGS.0 + 0.8 + (BAGS.1 - BAGS.0 - 1.6) * r(2));
        let mut it = Shape::new();
        if i % 3 == 0 {
            let color = hall::COLORS[(r(3) * 3.99) as usize];
            let (w, l, h) = (0.5 + 0.3 * r(4), 0.7 + 0.4 * r(5), 0.1 + 0.16 * r(6));
            it.block((0.0, h), (w, -l, l), (w * 0.93, -l * 0.95, l * 0.95), color);
            for z in [-l * 0.45, l * 0.45] {
                it.cube(v(0.0, h / 2.0 + 0.01, z), v(w * 2.0 + 0.04, h + 0.03, 0.14), DARK);
            }
        } else {
            // A shirt: a body and two sleeves.
            let color = clothes[(r(3) * 5.99) as usize];
            let y = 0.075 + 0.0055 * (i % 37) as f32;
            it.floor((-0.36, 0.36), (-0.5, 0.5), y, color);
            it.quad(v(-0.85, y, 0.05), v(-0.36, y, -0.12), v(-0.36, y, -0.5), v(-0.95, y, -0.25), color);
            it.quad(v(0.36, y, -0.12), v(0.85, y, 0.05), v(0.95, y, -0.25), v(0.36, y, -0.5), color);
        }
        // None lies quite flat, or they would flicker where one is on the other.
        let tilt = |k: i32| (0.02 + 0.035 * r(k)) * if r(k + 1) > 0.5 { 1.0 } else { -1.0 };
        m.add(&it, turned(x, 0.0, s, r(7) * TAU) * Transform::from_rotation(Quat::from_rotation_x(tilt(8)) * Quat::from_rotation_z(tilt(10))));
    }
    m
}

/// Between the plane and the runway: where lost things end up, and what the planes drink.
fn behind_the_plane() -> Shape {
    let mut m = Shape::new();
    // Two sheds that have run out of room.
    let mut shed = Shape::new();
    shed.block((0.0, 6.0), (15.0, -14.0, 0.0), (15.0, -14.0, 0.0), 0x3E7F9E);
    shed.block((6.0, 7.2), (15.8, -14.8, 0.8), (14.4, -13.0, -0.8), CREAM);
    for (i, x) in [-9.6f32, 0.0, 9.6].into_iter().enumerate() {
        let high = [4.2, 1.8, 3.2][i];
        shed.cube(v(x, 2.3, 0.02), v(8.2, 4.6, 0.12), DARK);
        for k in 0..((4.6 - high) / 0.6) as usize {
            shed.cube(v(x, 4.4 - k as f32 * 0.6, 0.12), v(8.0, 0.5, 0.14), if k % 2 == 0 { 0xC9CFDA } else { 0xB4BCCB });
        }
        shed.add(&props::heap(9 + i * 3, 6.4, 40 + i as i32), Transform::from_xyz(x, 0.0, 2.6));
    }
    shed.add(&props::sign((20.0, 3.4), Icon::Umbrella, "LOST AND FOUND", "MOSTLY LOST"), Transform::from_xyz(0.0, 9.3, 0.3));
    for x in [-7.0, 7.0] {
        shed.cube(v(x, 7.6, 0.0), v(0.4, 2.0, 0.4), STEEL);
    }
    m.add(&shed, turned(-37.0, 0.0, 1812.0, 0.75));
    // Tanks.
    for (i, (x, s, r)) in [(36.0, 1800.0, 6.2f32), (50.0, 1812.0, 6.2), (38.0, 1818.0, 6.2)].into_iter().enumerate() {
        let mut it = Shape::new();
        it.lathe(Vec3::ZERO, &[(r, 0.0), (r, 3.2), (r, 4.6), (r, 9.0), (r - 0.4, 9.5), (0.0, 10.6)], 20, |k| if k == 1 { [BLUE, ORANGE, 0x2F7F78][i] } else { CREAM });
        let mut words = Shape::new();
        write(&mut words, Face::Road, ["HOT AIR", "COLD AIR", "SPARE AIR"][i], Vec3::ZERO, 3.2, 6.6, BLUE);
        // Around the tank and not across it.
        let words = words.refined(1.0).moved(|p| v((p.x / r).sin() * (r + 0.06), p.y, (p.x / r).cos() * (r + 0.06)));
        it.add(&words, Transform::from_xyz(0.0, 6.8, 0.0));
        m.add(&it, turned(x, 0.0, s, -0.5));
    }
    m.add(&props::standing((14.0, 3.0), 2.8, Icon::Drop, "NO SMOKING", "NO TOPPING UP. NO TOPPING"), turned(23.5, 0.0, 1880.0, -0.25));
    for i in 0..5 {
        m.add(&props::container([MINT, ORANGE, BLUE, CREAM, YELLOW][i]), turned(-(19.0 + (i % 2) as f32 * 3.8), 0.0, 1768.0 + i as f32 * 3.4, 0.3 * i as f32));
    }
    m.add(&props::train(4, 33), turned(20.5, 0.0, 1840.0, 0.06));
    m.add(&props::train(2, 34), turned(-20.5, 0.0, 1868.0, -0.1));
    m.add(&props::mast(15.0), turned(-30.0, 0.0, 1770.0, 0.4));
    m.add(&props::mast(15.0), turned(30.0, 0.0, 1862.0, -0.4));
    // Which way it goes on, for those who only look at the tower.
    for i in 0..6 {
        let mut it = Shape::new();
        board(&mut it, v(0.0, 1.9, 0.0), (2.4, 2.4), Corner::Round(0.2), (0.3, 0.0), DARK, YELLOW);
        for x in [0.35, -0.55] {
            let p = |a: f32, b: f32| v(x + a, 1.9 + b, 0.05);
            it.quad(p(0.55, 0.85), p(-0.35, 0.0), p(0.0, 0.0), p(0.9, 0.85), DARK).quad(p(0.0, 0.0), p(-0.35, 0.0), p(0.55, -0.85), p(0.9, -0.85), DARK);
        }
        it.cube(v(0.0, 0.4, -0.15), v(0.3, 0.9, 0.2), STEEL);
        m.add(&it, turned(17.0, 0.0, 1920.0 + i as f32 * 22.0, -0.25));
    }
    m
}

// ------------------------------------------------------------------ Tower

/// Where it stands: straight ahead of whoever comes out of the plane, until the road bends away from it.
const TOWER: (f32, f32) = (60.0, 2055.0);
/// The ball on top: how high its middle is, and half as large.
const BALL: (f32, f32) = (47.0, 11.0);

/// The control tower: a golf ball on a tee. They sit in the cup of the tee, right under the ball, and hope.
fn tower() -> Shape {
    let mut m = Shape::new();
    let (y, r) = BALL;
    let tee = [(4.8, 0.0), (3.5, 1.2), (2.8, 5.0), (2.4, 12.0), (2.4, 19.0), (2.8, 23.5), (4.2, 27.0), (7.2, 30.4), (8.6, 31.6)];
    m.lathe(Vec3::ZERO, &tee, 24, |i| match i { 3 => ORANGE, 0 => DARK, _ => YELLOW });
    let first = m.count();
    m.sphere(v(0.0, y, 0.0), Vec3::splat(r), (18, 32), |_, _| WHITE);
    m.bend(first, |p| p - v(0.0, y, 0.0));
    // Dimples, evenly all over it: each has a shaded upper edge.
    let count = 210;
    for i in 0..count {
        let up = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
        if up < -0.66 {
            continue;
        }
        let (sin, cos) = (i as f32 * 2.399963).sin_cos();
        let out = v(cos * (1.0 - up * up).sqrt(), up, sin * (1.0 - up * up).sqrt());
        let mut it = Shape::new();
        let p = |k: usize, r: f32, dy: f32| Vec2::from_angle(k as f32 / 10.0 * TAU) * r + Vec2::Y * dy;
        for k in 0..10 {
            let (a, b) = (p(k, 0.80, 0.0), p(k + 1, 0.80, 0.0));
            let (c, d) = (p(k, 0.60, -0.16), p(k + 1, 0.60, -0.16));
            it.tri(Vec3::ZERO, a.extend(0.0), b.extend(0.0), 0xA9B4D2);
            it.tri(v(0.0, -0.16, 0.03), c.extend(0.03), d.extend(0.03), 0xD5DBEA);
        }
        // Upright, whichever way it looks.
        let side = Vec3::Y.cross(out).normalize_or(Vec3::X);
        let turn = Quat::from_mat3(&Mat3::from_cols(side, out.cross(side), out));
        m.add(&it, Transform::from_translation(v(0.0, y, 0.0) + out * (r + 0.02)).with_rotation(turn));
    }
    // The room, whose windows lean out, and the rim that holds the ball.
    let sides = 24;
    let (low, high) = (32.4, 36.0);
    let p = |k: usize, r: f32, h: f32| {
        let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
        v(cos * r, h, -sin * r)
    };
    m.lathe(Vec3::ZERO, &[(8.6, 31.6), (9.2, 31.7), (9.2, low)], sides, |_| BLUE);
    m.lathe(Vec3::ZERO, &[(10.4, high), (11.2, high + 0.1), (11.2, high + 1.0), (9.4, high + 1.4), (7.0, high + 1.5)], sides, |i| if i < 2 { ORANGE } else { YELLOW });
    for k in 0..sides {
        let lit = k % 5 == 1;
        if lit {
            m.glowing();
        } else {
            m.surface(Surface::Glass);
        }
        m.quad(p(k, 9.2, low), p(k + 1, 9.2, low), p(k + 1, 10.4, high), p(k, 10.4, high), if lit { LAMP } else { GLASS }).lit();
        if k % 2 == 0 {
            m.rod(p(k, 9.24, low), p(k, 10.44, high), 0.18, 5, CREAM);
        }
        // A gallery around it, for whoever has to see it with their own eyes.
        m.rod(p(k, 11.3, 31.9), p(k, 11.3, 33.1), 0.08, 4, CREAM).rod(p(k, 11.3, 33.1), p(k + 1, 11.3, 33.1), 0.09, 4, CREAM);
    }
    m.lathe(Vec3::ZERO, &[(9.0, 31.3), (11.5, 31.5), (11.5, 31.9), (9.0, 31.9)], sides, |i| if i == 2 { CONCRETE } else { DARK });
    m.rod(v(0.0, y + r - 0.2, 0.0), v(0.0, y + r + 5.0, 0.0), 0.16, 6, DARK);
    m.rod(v(1.6, y + r - 0.4, 0.0), v(1.6, y + r + 2.6, 0.0), 0.1, 5, DARK);
    m.glowing().sphere(v(0.0, y + r + 5.2, 0.0), Vec3::splat(0.45), (5, 8), |_, _| AMBER).lit();
    // A house at its foot, with a door for people.
    m.block((0.0, 4.4), (13.0, -9.0, 8.0), (13.0, -9.0, 8.0), CREAM);
    m.block((4.4, 5.2), (13.6, -9.6, 8.6), (13.0, -9.0, 8.0), BLUE);
    for i in 0..7 {
        let x = -10.8 + i as f32 * 3.6;
        m.cube(v(x, if i == 3 { 1.5 } else { 2.5 }, 8.0), v(if i == 3 { 2.0 } else { 2.6 }, if i == 3 { 3.0 } else { 1.7 }, 0.2), if i == 3 { ORANGE } else { GLASS });
    }
    let mut all = Shape::new();
    all.add(&m, turned(TOWER.0, 0.0, TOWER.1, -0.95));
    // What they say all day.
    for (turn, s) in [(0.0, 15.6), (PI, 15.6)] {
        let it = props::sign((19.0, 4.2), Icon::Flag, "CLEARED TO CHIP", "PUTT WHEN READY");
        all.add(&it, turned(TOWER.0, 0.0, TOWER.1, -0.80 + turn) * Transform::from_xyz(0.0, s, 3.0));
    }
    all
}

// ----------------------------------------------------- What planes need

/// Half of a round roof from the right to the left.
fn arch(w: f32, h: f32, z: f32) -> Vec<Vec3> {
    (0..=18).map(|i| (i as f32 / 18.0 * PI).sin_cos()).map(|(s, c)| v(w * c.signum() * c.abs().powf(0.62), h * s.max(0.0).powf(0.62), z)).collect()
}

const SHED: (f32, f32, f32) = (28.0, 19.5, 44.0);

/// The shell of a hangar, its front at z = 0. Whatever happens to the doors is up to who asks.
fn hangar(color: Rgb, trim: Rgb, (big, small): (&str, &str)) -> Shape {
    let (w, h, deep) = SHED;
    let mut m = Shape::new();
    let rows: Vec<Vec<Vec3>> = (0..=6).map(|i| arch(w, h, -deep + deep * i as f32 / 6.0)).collect();
    m.skin(&rows, |i, j| Some(if (8..10).contains(&j) { 0xDCE6EA } else if i % 2 == 0 { color } else { crate::signs::fade(color, DARK, 0.09) }));
    let (outer, inner) = (arch(w + 0.5, h + 0.5, 0.0), arch(w - 2.2, h - 2.0, 0.0));
    for j in 0..18 {
        m.quad(outer[j], outer[j + 1], inner[j + 1], inner[j], trim);
        m.quad(outer[j] - Vec3::Z * 0.9, outer[j + 1] - Vec3::Z * 0.9, outer[j + 1], outer[j], trim);
    }
    // Its back, for whoever looks round after it.
    let back = arch(w, h, -deep);
    for j in 0..18 {
        m.tri(v(0.0, 0.0, -deep), back[j + 1], back[j], color);
    }
    let mut it = props::sign((24.0, 4.2), Icon::Tire, big, small);
    it.cube(v(-8.0, -2.4, -0.4), v(0.5, 1.6, 0.4), STEEL).cube(v(8.0, -2.4, -0.4), v(0.5, 1.6, 0.4), STEEL);
    m.add(&it, Transform::from_xyz(0.0, h + 2.9, -0.6));
    m
}

/// Which way everything here looks: at the runway.
const TO_ROAD: f32 = -FRAC_PI_2;

fn hangar_with_nose() -> Shape {
    let (w, h, _) = SHED;
    let mut m = hangar(0x8FA9B8, BLUE, ("SLICE AND SONS", "WE REPAIR WHAT YOU PARK"));
    let (w, h) = (w - 2.2, h - 2.0);
    let edge = arch(w, h, -0.7);
    for j in 0..18 {
        m.tri(v(0.0, 0.0, -0.7), edge[j], edge[j + 1], if (j / 3) % 2 == 0 { 0xE3E7EE } else { 0xD3D9E4 });
    }
    // Ribs of the doors.
    for k in -4i32..=4 {
        let x = k as f32 * 5.6;
        let high = h * (1.0 - (x.abs() / w).powf(1.0 / 0.31)).max(0.0).powf(0.31) - 0.3;
        m.cube(v(x, high / 2.0, -0.5), v(0.5, high, 0.4), STEEL);
    }
    let mut stripes = Shape::new();
    hazard(&mut stripes, Vec3::ZERO, (44.0, 1.3), (DARK, YELLOW));
    m.add(&stripes, Transform::from_xyz(0.0, 1.5, -0.24));
    // They shut them a little early. The hole, with its edges bent outwards, and what has made it.
    let around = 14;
    let rim = |k: usize, far: f32, z: f32| {
        let a = k as f32 / around as f32 * TAU;
        let r = 3.0 + far * if k % 2 == 0 { 1.9 } else { 0.5 };
        v(a.cos() * r, 6.8 + a.sin() * r, z)
    };
    for k in 0..around {
        m.tri(v(0.0, 6.8, -0.22), rim(k, 0.0, -0.22), rim(k + 1, 0.0, -0.22), DARK);
        let tip = if k % 2 == 0 { rim(k, 1.0, 0.75) } else { rim(k + 1, 1.0, 0.75) };
        let (a, b) = (rim(k, 0.0, -0.2), rim(k + 1, 0.0, -0.2));
        m.tri(a, tip, b, 0xEDF0F5).tri(b, tip, a, STEEL);
    }
    let (_, mut nose) = jet::parked(Airline::Wedge).split(|p| p.z > -15.8);
    nose.take(|f| f.at.iter().any(|p| p.y < 4.0) && f.at.iter().all(|p| p.y < 5.2));
    m.add(&nose, Transform::from_xyz(0.0, 0.0, -16.0).with_rotation(Quat::from_rotation_y(PI)));
    Transform::from_rotation(Quat::from_rotation_y(TO_ROAD)).around(&m)
}

/// And one whose plane is longer than it is.
fn hangar_with_tail() -> Shape {
    let (w, h, deep) = SHED;
    let mut m = hangar(0xC79A62, ORANGE, ("BOGEY AIR", "FITS WHERE IT TOUCHES"));
    m.indoors();
    let rows: Vec<Vec<Vec3>> = (0..=4).map(|i| arch(w - 2.2, h - 2.0, -deep * i as f32 / 4.02)).collect();
    m.skin(&rows, |i, _| Some(if i % 2 == 0 { 0x9FB4B8 } else { 0x93A9AE }));
    let back = arch(w - 2.2, h - 2.0, -deep + 0.4);
    for j in 0..18 {
        m.tri(v(0.0, 0.0, -deep + 0.4), back[j], back[j + 1], 0x6F8790);
    }
    m.glowing();
    for x in [-9.0, 9.0] {
        for i in 0..3 {
            m.cube(v(x, h - 5.0, -7.0 - i as f32 * 13.0), v(1.2, 0.3, 8.0), LAMP);
        }
    }
    m.lit();
    m.floor((-w + 2.4, w - 2.4), (-deep + 0.5, 0.0), 0.06, 0x8E93A3);
    m.add(&jet::parked(Airline::Bogey), Transform::from_xyz(0.0, 0.06, -4.5));
    Transform::from_rotation(Quat::from_rotation_y(TO_ROAD)).around(&m)
}

/// The concrete in front of them, with a line to roll along, and what always stands on it.
fn hangar_yard() -> Shape {
    let mut m = Shape::new();
    let y = FIELD + 0.09;
    let mut s = 2306.0;
    let mut i = 0;
    while s < 2600.0 {
        for k in 0..6 {
            let x = 50.0 + k as f32 * 20.0;
            if x < 115.0 {
                let r = rand(i * 9 + k, 71);
                strip(&mut m, (x + 0.09, x + 19.91), y, (s + 0.09, s + 19.41), if r > 0.8 { 0xA9ACBA } else { crate::signs::fade(CONCRETE, 0xA9ACBA, r * 0.5) });
            }
        }
        s += 19.5;
        i += 1;
    }
    strip(&mut m, (50.0, 130.0), y - 0.02, (2306.0, 2598.5), SEAM);
    // The way over from the runway.
    for s in [2376.0, 2532.0] {
        for k in 0..2 {
            strip(&mut m, (BESIDE, 50.0), y - 0.01, (s + k as f32 * 12.0, s + k as f32 * 12.0 + 11.9), CONCRETE);
        }
        strip(&mut m, (BESIDE, 104.0), y + 0.02, (s + 11.6, s + 12.2), YELLOW);
    }
    strip(&mut m, (103.4, 104.0), y + 0.02, (2330.0, 2590.0), YELLOW);
    for (s, x) in [(2340.0, 104.0), (2412.0, 104.0), (2492.0, 60.0), (2566.0, 68.0)] {
        strip(&mut m, (x, if x > 100.0 { 114.0 } else { 103.4 }), y + 0.024, (s - 0.3, s + 0.3), YELLOW);
    }
    for (x, s, turn, i) in [(62.0, 2342.0, 1.2, 0), (58.0, 2440.0, 0.4, 1), (120.0, 2378.0, -1.0, 2), (56.0, 2585.0, 2.2, 3)] {
        m.add(&props::train(2 + i % 3, 50 + i as i32), turned(x, y, s, turn));
    }
    for i in 0..7 {
        m.add(&props::container([ORANGE, MINT, CREAM, BLUE][i % 4]), turned(58.0 + (i / 3) as f32 * 4.6, y, 2362.0 + (i % 3) as f32 * 4.2, 0.2 * i as f32));
    }
    // Steps that wait for a plane, and one that somebody has left them for.
    m.add(&vehicles::stairs(vehicles::DOOR, ORANGE), turned(70.0, y, 2532.0, 0.7 + PI));
    m.add(&vehicles::stairs(vehicles::DOOR, BLUE), turned(112.0, y, 2470.0, -2.1 + PI));
    for s in [2304.0, 2452.0, 2594.0] {
        m.add(&props::mast(17.0), turned(52.0, FIELD, s, 0.5));
    }
    m
}

/// Those who come when something burns, which is mostly toast.
fn rescue() -> Shape {
    let mut m = Shape::new();
    let mut house = Shape::new();
    house.block((0.0, 7.4), (17.0, -13.0, 0.0), (17.0, -13.0, 0.0), 0xD9703A);
    house.block((7.4, 8.3), (17.6, -13.6, 0.6), (17.0, -13.0, 0.0), CREAM);
    for i in 0..3 {
        let x = -10.6 + i as f32 * 10.6;
        house.cube(v(x, 2.9, 0.0), v(8.4, 5.8, 0.24), CREAM);
        house.cube(v(x, 2.7, 0.06), v(7.6, 5.4, 0.24), if i == 1 { DARK } else { 0xC9CFDA });
        if i != 1 {
            for y in [1.4, 2.7, 4.0] {
                house.cube(v(x, y, 0.2), v(7.6, 0.14, 0.12), STEEL);
            }
        }
    }
    house.block_at(20.0, (0.0, 15.0), (3.2, -9.0, -2.0), (3.0, -8.8, -2.2), 0xD9703A);
    house.block_at(20.0, (15.0, 15.9), (3.6, -9.4, -1.6), (2.4, -8.0, -3.0), CREAM);
    house.surface(Surface::Glass).cube(v(20.0, 12.8, -2.1), v(3.6, 2.0, 0.24), GLASS).lit();
    house.add(&props::sign((20.0, 3.4), Icon::Bell, "FIRE AND RESCUE", "WE DO NOT DO CATS"), Transform::from_xyz(-3.0, 10.2, 0.2));
    m.add(&house, turned(86.0, FIELD + 0.05, 2664.0, TO_ROAD + 0.35));
    let y = FIELD + 0.07;
    for k in 0..3 {
        strip(&mut m, (BESIDE + 8.0, 84.0), y - 0.01, (2640.0 + k as f32 * 16.0, 2655.9 + k as f32 * 16.0), CONCRETE);
    }
    for (x, s, turn) in [(62.0, 2650.0, 1.25), (50.0, 2666.0, 1.0)] {
        m.add(&vehicles::fire_truck(), turned(x, y, s, turn));
    }
    m
}

// -------------------------------------------------------- What golfers need

/// A patch of something on the grass, round but not too round.
fn patch(m: &mut Shape, (x, s): (f32, f32), (wide, long): (f32, f32), seed: i32, up: f32, color: Rgb) {
    let sides = 22;
    let p = |k: usize| {
        let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
        let r = 1.0 + 0.14 * (k as f32 / sides as f32 * TAU * 2.0 + seed as f32).sin() + 0.08 * (k as f32 / sides as f32 * TAU * 3.0 + seed as f32 * 2.0).cos();
        at(ROAD, x + cos * wide * r, FIELD + up, s + sin * long * r)
    };
    let middle = at(ROAD, x, FIELD + up, s);
    for k in 0..sides {
        m.tri(middle, p(k), p(k + 1), color);
    }
}

/// A hole of the course next door: what is around it, and its flag.
fn hole(m: &mut Shape, (x, s): (f32, f32), size: f32, seed: i32, flag: Rgb) {
    patch(m, (x, s), (size * 1.35, size * 1.8), seed, 0.09, 0x7DB868);
    patch(m, (x, s), (size, size * 1.4), seed, 0.12, 0x9BD07C);
    let mut it = Shape::new();
    it.rod(Vec3::ZERO, v(0.0, 7.0, 0.0), 0.09, 5, CREAM);
    it.glowing();
    let q = [v(0.0, 5.0, 0.0), v(3.0, 5.9, 0.0), v(0.0, 6.9, 0.0)];
    it.tri(q[0], q[1], q[2], flag).tri(q[1], q[0], q[2], flag);
    m.add(&it, there(x, FIELD + 0.1, s));
}

fn bunker(m: &mut Shape, at: (f32, f32), size: (f32, f32), seed: i32) {
    patch(m, at, (size.0 + 0.9, size.1 + 0.9), seed, 0.14, 0x4A7F48);
    patch(m, at, size, seed, 0.17, SAND);
}

fn practice() -> Shape {
    let mut m = Shape::new();
    hole(&mut m, (-88.0, 2432.0), 12.0, 1, YELLOW);
    hole(&mut m, (-128.0, 2540.0), 13.0, 4, ORANGE);
    hole(&mut m, (-84.0, 2700.0), 12.0, 7, YELLOW);
    bunker(&mut m, (-62.0, 2446.0), (6.0, 9.0), 2);
    bunker(&mut m, (-112.0, 2424.0), (7.0, 7.0), 3);
    bunker(&mut m, (-60.0, 2716.0), (5.0, 8.0), 5);
    // Water, and those who have found it.
    patch(&mut m, (-72.0, 2506.0), (19.0, 26.0), 6, 0.10, 0xD9C48E);
    patch(&mut m, (-72.0, 2506.0), (17.4, 24.2), 6, 0.13, 0x5FA9D6);
    patch(&mut m, (-75.0, 2510.0), (10.0, 15.0), 8, 0.16, 0x74B9E2);
    m.add(&props::standing((13.0, 3.0), 2.2, Icon::Wave, "WATER HAZARD", "SEAPLANES YIELD TO BALLS"), turned(-43.0, FIELD, 2534.0, 0.4));
    // One has hit the sand. There is a flag on it, so it counts.
    let mut wreck = Shape::new();
    wreck.add(&small_plane(ORANGE), Transform::from_xyz(0.0, 4.6, 0.0).with_rotation(Quat::from_rotation_z(0.2) * Quat::from_rotation_x(-1.05)).with_scale(Vec3::splat(1.5)));
    m.add(&wreck, turned(-61.0, FIELD, 2446.0, 0.8));
    m.add(&props::standing((12.0, 2.8), 2.4, Icon::Flag, "HOLE IN ONE", "PILOT IS FINE. PLANE IS SCENERY"), turned(-44.0, FIELD, 2466.0, 0.45));
    // Carts that nobody has seen come down.
    for (x, s, turn, color) in [(-60.0, 2562.0, 0.6, MINT), (-70.0, 2424.0, 2.0, CREAM), (-104.0, 2700.0, -0.5, YELLOW)] {
        m.add(&cart(color), turned(x, FIELD, s, turn));
    }
    m
}

fn cart(color: Rgb) -> Shape {
    let mut m = Shape::new();
    for z in [-0.95, 0.95] {
        m.wheel(v(-0.6, 0.3, z), 0.3, 0.24, CREAM).wheel(v(0.6, 0.3, z), 0.3, 0.24, CREAM);
    }
    m.block((0.3, 0.8), (0.68, -1.4, 1.35), (0.62, -1.15, 1.3), color);
    m.cube(v(0.0, 0.95, 0.35), v(1.2, 0.2, 0.6), DARK).cube(v(0.0, 1.3, 0.62), v(1.2, 0.6, 0.14), DARK);
    for (x, z) in [(-0.6, -0.75), (0.6, -0.75), (-0.6, 0.85), (0.6, 0.85)] {
        m.rod(v(x, 0.8, z), v(x, 1.95, z), 0.04, 4, STEEL);
    }
    m.cube(v(0.0, 2.0, 0.05), v(1.5, 0.12, 2.0), CREAM);
    for (x, h) in [(-0.3, 0.8), (0.3, 0.7)] {
        m.column(v(x, 0.7, 1.5), h, (0.17, 0.2), 7, ORANGE);
    }
    m
}

/// A plane for two who know each other well. Its wheels are on the ground, its nose points along -z.
fn small_plane(color: Rgb) -> Shape {
    let mut m = Shape::new();
    let rows: Vec<Vec<Vec3>> = [(-3.1f32, 0.22f32, 1.45f32), (-2.95, 0.5, 1.45), (-1.7, 0.62, 1.5), (-1.2, 0.72, 1.75), (0.5, 0.72, 1.78), (1.4, 0.5, 1.6), (4.4, 0.12, 1.75)]
        .iter()
        .map(|&(z, r, y)| (0..=12).map(|j| ((j % 12) as f32 / 12.0 * TAU - FRAC_PI_2).sin_cos()).map(|(s, c)| v(c * r, y + s * r, z)).collect())
        .collect();
    m.skin(&rows, |i, j| Some(match (i, j.min(11 - j)) { (2 | 3 | 4, 4..) => GLASS, (_, 0..=1) => CREAM, _ => color }));
    slab(&mut m, [v(-5.2, 2.6, 0.55), v(5.2, 2.6, 0.55), v(5.2, 2.6, -0.95), v(-5.2, 2.6, -0.95)], Vec3::NEG_Y * 0.18, color);
    slab(&mut m, [v(-1.7, 1.85, 4.7), v(1.7, 1.85, 4.7), v(1.5, 1.85, 3.8), v(-1.5, 1.85, 3.8)], Vec3::NEG_Y * 0.12, color);
    slab(&mut m, [v(0.07, 1.8, 4.7), v(0.07, 1.8, 3.3), v(0.07, 3.2, 4.4), v(0.07, 3.2, 4.95)], Vec3::NEG_X * 0.14, CREAM);
    for side in [-1.0f32, 1.0] {
        m.rod(v(side * 0.5, 1.15, -0.3), v(side * 2.7, 2.45, -0.3), 0.06, 4, CREAM);
        m.rod(v(side * 0.3, 1.0, -0.5), v(side * 1.05, 0.34, -0.5), 0.07, 4, DARK).wheel(v(side * 1.1, 0.33, -0.5), 0.33, 0.2, CREAM);
    }
    m.wheel(v(0.0, 0.26, -2.6), 0.26, 0.18, CREAM).rod(v(0.0, 0.26, -2.6), v(0.0, 1.0, -2.6), 0.06, 4, DARK);
    m.rod(v(0.0, 1.45, -3.05), v(0.0, 1.45, -3.45), 0.17, 7, DARK);
    slab(&mut m, [v(-0.12, 0.35, -3.3), v(0.12, 0.35, -3.3), v(0.12, 2.55, -3.3), v(-0.12, 2.55, -3.3)], Vec3::NEG_Z * 0.07, CREAM);
    m
}

/// A row of them, waiting for better weather or a better pilot, and the sock that says which.
fn small_ones() -> Shape {
    let mut m = Shape::new();
    let y = FIELD + 0.08;
    for k in 0..5 {
        strip(&mut m, (-62.0, -44.0), y, (2768.0 + k as f32 * 18.0, 2785.9 + k as f32 * 18.0), CONCRETE);
        m.add(&small_plane([YELLOW, MINT, ORANGE, CREAM, 0x5F8FD0][k]), turned(-53.0, y, 2776.0 + k as f32 * 18.0, -FRAC_PI_2 + 0.5));
    }
    m.add(&windsock(9.0, 1.0), turned(-38.0, FIELD, 2722.0, 0.0));
    m.add(&windsock(9.0, 1.0), turned(38.0, FIELD, 2262.0, 0.0));
    // What planes find their way with, and golfers their balls behind.
    for (x, s) in [(-46.0, 2268.0), (44.0, 2706.0)] {
        let mut it = Shape::new();
        it.block((0.0, 2.6), (2.2, -1.6, 1.6), (2.2, -1.6, 1.6), ORANGE);
        it.cube(v(0.0, 2.7, 0.0), v(4.7, 0.24, 3.5), CREAM);
        for k in 0..6 {
            it.cube(v(4.4, 1.0 + k as f32 * 2.0, 0.0), v(0.8, 2.0, 0.8), if k % 2 == 0 { ORANGE } else { CREAM });
        }
        for h in [6.0, 9.0, 12.0] {
            it.cube(v(4.4, h, 0.6), v(3.4, 0.8, 0.3), CREAM);
        }
        m.add(&it, turned(x, FIELD, s, 0.3));
    }
    m.add(&radar_foot(), there(RADAR.0, FIELD, RADAR.2));
    m
}

/// Points to the right in a wind that never stops. `size` 1 is that of an ordinary one.
fn windsock(high: f32, size: f32) -> Shape {
    let mut m = Shape::new();
    m.column(Vec3::ZERO, high, (0.2 * size, 0.12 * size), 8, CREAM);
    m.add(&props::sock(), Transform::from_xyz(0.15 * size, high - 0.8 * size, 0.0).with_rotation(Quat::from_rotation_z(-0.16)).with_scale(Vec3::splat(size)));
    m
}

fn trees() -> Shape {
    let mut m = Shape::new();
    let mut tree = |x: f32, s: f32, seed: i32| {
        let r = |k: i32| rand(seed, k);
        let size = 3.4 + 2.2 * r(1);
        let mut it = Shape::new();
        it.column(Vec3::ZERO, size, (0.42, 0.28), 6, 0x7A5A48);
        it.surface(Surface::Leaves);
        it.blob(v(0.0, size * 1.45, 0.0), v(size, size * 0.86, size), 0.25, seed, [0x4F8F58, 0x5F9E58, 0x79AC58][(r(2) * 2.99) as usize]);
        it.blob(v(size * 0.55, size * 1.1, size * 0.3), Vec3::splat(size * 0.6), 0.25, seed + 5, 0x5A9756).lit();
        m.add(&it, there(x, FIELD, s));
    };
    // In groups, as between the holes of a course, and never where a plane has to roll.
    let groups = [(-150.0, 2420.0), (-112.0, 2486.0), (-160.0, 2590.0), (-108.0, 2612.0), (-126.0, 2742.0), (-88.0, 2850.0), (-140.0, 2890.0), (-120.0, 2320.0), (-90.0, 2350.0), (92.0, 2740.0), (118.0, 2800.0), (84.0, 2870.0), (120.0, 2930.0), (-110.0, 2960.0), (-72.0, 2652.0), (-92.0, 2580.0), (74.0, 2716.0)];
    for (g, (x, s)) in groups.into_iter().enumerate() {
        for i in 0..4 {
            let seed = g as i32 * 10 + i;
            tree(x + 18.0 * (rand(seed, 8) - 0.5), s + 26.0 * (rand(seed, 9) - 0.5), seed);
        }
    }
    m
}

/// Two steps to stand on, the lower one right behind the barrier.
fn planks(side: f32, long: f32) -> Shape {
    let mut m = Shape::new();
    for (x, y) in [(0.0f32, 0.6f32), (2.0, 1.4)] {
        m.cube(v(side * (17.0 + x), y - 0.1, 0.0), v(2.0, 0.2, long), 0xD9AE74);
        for k in 0..6 {
            m.cube(v(side * (17.0 + x), (y - 0.2) / 2.0, (k as f32 / 5.0 - 0.5) * (long - 1.2)), v(1.7, y - 0.2, 0.2), 0x9C7A5A);
        }
    }
    m.cube(v(side * 20.0, 1.5, 0.0), v(0.12, 3.0, long), BLUE);
    m
}

/// The same at the last hole, where everybody stands as close together as they can.
fn stand() -> Shape {
    let mut m = Shape::new();
    for side in [-1.0f32, 1.0] {
        m.add(&planks(side, CLOSE.1), there(0.0, 0.03, CLOSE.0));
        for k in 0..3 {
            let mut it = Shape::new();
            it.rod(Vec3::ZERO, v(0.0, 6.4, 0.0), 0.09, 5, CREAM);
            let color = [YELLOW, ORANGE, MINT][k];
            let q = [v(0.1, 4.7, 0.0), v(2.6, 5.4, 0.15), v(0.1, 6.2, 0.0)];
            it.tri(q[0], q[1], q[2], color).tri(q[1], q[0], q[2], color);
            m.add(&it, there(side * 20.4, 0.0, CLOSE.0 + (k as f32 - 1.0) * CLOSE.1 * 0.45));
        }
    }
    m
}

/// Where that is, and how long.
const CLOSE: (f32, f32) = (2983.0, 15.0);

/// The far end of the runway, painted as its near end is, and which way it goes on. It is worn where wheels have been.
fn far_end() -> Shape {
    let mut m = Shape::new();
    for side in [-1.0f32, 1.0] {
        for (x, wide) in [(4.4, 1.05), (6.0, 1.05), (8.0, 1.05), (9.6, 1.05), (15.2, 1.5), (17.8, 1.5), (20.4, 1.5), (23.0, 1.5), (25.6, 1.5)] {
            let (a, b) = (side * x, side * (x + wide));
            paint(&mut m, (a.min(b), a.max(b)), (2896.0, 2918.0), LINE);
        }
        for x in [4.3, 7.9] {
            let (a, b) = (side * x, side * (x + 2.6));
            paint(&mut m, (a.min(b), a.max(b)), (2776.0, 2798.0), LINE);
        }
        for (s, long) in [(2742.0, 24.0), (2806.0, 30.0), (2858.0, 18.0)] {
            for x in [1.42, 1.98] {
                let p = |x: f32, s: f32| at(ROAD, side * x, PAINT + 0.014, s);
                let q = [p(x - 0.19, s), p(x + 0.19, s), p(x + 0.13, s + long), p(x - 0.13, s + long)];
                if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], 0x3F475C) } else { m.quad(q[1], q[0], q[3], q[2], 0x3F475C) };
            }
        }
    }
    for s in [2816.0, 2844.0, 2872.0] {
        let p = |x: f32, ds: f32| at(ROAD, x, PAINT, s + ds);
        m.quad(p(-0.75, 0.0), p(0.75, 0.0), p(0.75, 9.0), p(-0.75, 9.0), YELLOW).tri(p(-2.7, 9.0), p(2.7, 9.0), p(0.0, 17.0), YELLOW);
    }
    m
}

/// Those who had no ticket for the stand, or have not found their way home since the last time.
fn campers() -> Shape {
    let mut m = Shape::new();
    for i in 0..6 {
        let r = |k: i32| rand(i + 70, k);
        let s = 2742.0 + i as f32 * 11.5;
        let color = [YELLOW, MINT, ORANGE, 0x5F8FD0][i as usize % 4];
        m.add(&camper(color), turned(21.8 + 1.4 * r(1), 0.0, s, FRAC_PI_2 + 0.5 * (r(2) - 0.5)));
        // A roof of cloth beside each, and a flag that says they are for somebody.
        let mut it = Shape::new();
        for (x, z) in [(-1.6, 1.4), (1.6, 1.4)] {
            it.rod(v(x, 0.0, z), v(x, 2.0, z), 0.06, 5, CREAM);
        }
        for k in 0..4 {
            let (a, b) = (-1.8 + k as f32 * 0.9, -0.9 + k as f32 * 0.9);
            slab(&mut it, [v(a, 2.0, 1.6), v(b, 2.0, 1.6), v(b, 2.6, -1.0), v(a, 2.6, -1.0)], v(0.0, 0.07, 0.0), if k % 2 == 0 { color } else { CREAM });
        }
        m.add(&it, turned(18.6, 0.0, s + 5.2, -FRAC_PI_2 + 0.2));
        let mut flag = Shape::new();
        flag.rod(Vec3::ZERO, v(0.0, 4.3, 0.0), 0.08, 5, CREAM);
        let q = [v(0.1, 2.9, 0.0), v(2.2, 3.1, 0.2), v(2.2, 4.2, 0.1), v(0.1, 4.2, 0.0)];
        let cloth = [ORANGE, 0x5F8FD0, YELLOW][i as usize % 3];
        flag.quad(q[0], q[1], q[2], q[3], cloth).quad(q[3], q[2], q[1], q[0], cloth);
        m.add(&flag, there(25.6, 0.0, s + 1.0));
    }
    m
}

/// Two fire trucks greet everybody who arrives, as real ones do for the last flight of an old captain. `ARC` is their water:
/// how far along, how far out it comes down, and how high it goes, which is far over whatever drives below.
const ARC: (f32, f32, f32) = (2834.0, 21.0, 19.0);

fn salute() -> Shape {
    let mut m = Shape::new();
    for (side, s) in [(-1.0f32, ARC.0), (1.0, ARC.0 + 5.0)] {
        m.add(&vehicles::fire_truck(), turned(side * 25.4, 0.0, s, side * FRAC_PI_2));
        // A puddle where the other one's comes down.
        patch(&mut m, (side * 18.6, if side < 0.0 { s + 5.0 } else { s - 5.0 }), (1.9, 1.7), 3, -FIELD + 0.02, 0x7FB6DC);
    }
    m
}

/// The water of one truck: drops on a part of a circle around 0, so that turning it a little moves all of them on by one.
fn water() -> Shape {
    let mut m = Shape::new();
    let (r, _, from, to) = arc();
    let count = ((to - from) / DROPS) as usize;
    for i in 0..count {
        let t = i as f32 / count as f32;
        let a = from + (i as f32 + 0.5) * DROPS;
        // Together at first, then in larger and larger drops.
        for k in 0..3 {
            let q = |n: i32| rand(i as i32 * 3 + k, n) - 0.5;
            let out = r + q(1) * 2.4 * t;
            let a = a + (k as f32 - 1.0) * DROPS / 3.0 + q(2) * DROPS * 0.3 * t;
            let size = (0.34 + 0.26 * t) * (1.0 + 0.7 * q(3));
            m.sphere(v(-a.cos() * out, a.sin() * out, q(4) * 1.6 * t), v(size, size, size), (3, 5), |_, _| if (i as i32 + k) % 3 == 0 { WHITE } else { 0xCFE6F7 });
        }
    }
    m
}

/// How far apart its drops are, as an angle.
const DROPS: f32 = 0.09;

/// The circle that the water is on: how large, how high its middle is, and from which angle to which it goes.
fn arc() -> (f32, f32, f32, f32) {
    let (_, half, high) = ARC;
    let r = (half * half + high * high) / (2.0 * high);
    let middle = high - r;
    let from = ((4.4 - middle) / r).asin();
    (r, middle, from, PI + (middle / r).asin())
}

/// Those who have come to see planes, and have a place for it.
fn spotters() -> Shape {
    let mut m = Shape::new();
    for (side, s) in SPOTS {
        m.add(&planks(side, 26.0), there(0.0, 0.0, s));
        m.add(&props::sign((14.0, 2.8), Icon::Plane, if side < 0.0 { "PLANE SPOTTERS" } else { "WINDY SEATS" }, if side < 0.0 { "THAT IS ONE" } else { "HATS AT OWN RISK" }), turned(side * 20.6, 5.0, s - 12.0, -side * 0.4));
        for x in [-4.0, 4.0] {
            m.add(Shape::new().cube(v(x, 1.8, -0.5), v(0.3, 3.8, 0.3), STEEL), turned(side * 20.6, 0.0, s - 12.0, -side * 0.4));
        }
        // They have been here since yesterday.
        for (i, z) in [-7.0f32, 4.0].into_iter().enumerate() {
            m.add(&camper([MINT, YELLOW, ORANGE, 0x5F8FD0][i + if side > 0.0 { 2 } else { 0 }]), turned(side * 25.5, 0.0, s + z, side * (0.2 + i as f32 * 0.5)));
        }
        for i in 0..3 {
            let mut shade = Shape::new();
            shade.column(Vec3::ZERO, 2.3, (0.05, 0.05), 5, CREAM);
            shade.lathe(v(0.0, 2.0, 0.0), &[(1.5, 0.0), (0.8, 0.42), (0.0, 0.6)], 8, |_| [YELLOW, MINT, ORANGE][i]);
            shade.lathe(v(0.0, 2.0, 0.0), &[(0.0, 0.5), (1.5, 0.0)], 8, |_| CREAM);
            m.add(&shade, there(side * (22.0 + rand(i as i32, 3) * 1.4), 0.0, s + 9.0 + i as f32 * 3.4));
        }
    }
    m
}

/// A home on wheels, from its back.
fn camper(color: Rgb) -> Shape {
    let mut m = Shape::new();
    for z in [-1.9, 1.7] {
        m.wheel(v(-1.0, 0.42, z), 0.42, 0.34, CREAM).wheel(v(1.0, 0.42, z), 0.42, 0.34, CREAM);
    }
    m.block((0.4, 1.35), (1.12, -3.0, 2.9), (1.12, -3.0, 2.85), color);
    m.block((1.35, 2.75), (1.1, -2.6, 2.85), (0.98, -1.7, 2.7), CREAM);
    m.surface(Surface::Glass);
    for side in [-1.0f32, 1.0] {
        for z in [-1.0, 0.4, 1.7] {
            m.cube(v(side * 1.02, 1.95, z), v(0.12, 0.7, 1.0), GLASS);
        }
    }
    m.cube(v(0.0, 2.0, 2.78), v(1.5, 0.7, 0.12), GLASS).lit();
    m.cube(v(0.0, 2.95, 0.3), v(1.4, 0.4, 2.2), color);
    m
}

// ----------------------------------------------------------------- Finish

/// Behind the last hole is where one gets off, and a bar.
fn gate_nineteen() -> Shape {
    let mut m = Shape::new();
    let mut it = Shape::new();
    let (w, deep) = (34.0, 22.0);
    it.block((0.0, 1.2), (w, -deep, 0.0), (w, -deep, 0.0), 0xD8CDB6);
    it.surface(Surface::Glass).block((1.2, 8.0), (w - 0.6, -deep + 0.6, -0.8), (w - 0.6, -deep + 0.6, -0.2), GLASS).lit();
    it.glowing();
    // Somebody is up already.
    for k in [1, 2, 6, 9, 10, 14] {
        let x = -w + 2.1 + k as f32 * 4.2;
        it.quad(v(x - 1.9, 1.4, -0.56), v(x + 1.9, 1.4, -0.56), v(x + 1.9, 4.2, -0.32), v(x - 1.9, 4.2, -0.32), 0xFFD98A);
    }
    it.lit();
    for k in 0..=16 {
        it.cube(v(-w + 0.3 + k as f32 * (w * 2.0 - 0.6) / 16.0, 4.6, -0.2), v(0.36, 7.0, 0.7), CREAM);
    }
    it.cube(v(0.0, 4.6, -0.2), v(w * 2.0, 0.5, 0.8), CREAM);
    // A roof that wants to take off.
    let rows: Vec<Vec<Vec3>> = [(-deep - 2.0, 8.0f32), (-14.0, 8.6), (-6.0, 9.8), (0.0, 11.4), (5.5, 13.6)].iter().map(|&(z, y)| [w + 2.0, -w - 2.0].map(|x| v(x, y, z)).to_vec()).collect();
    let up: Vec<Vec<Vec3>> = rows.iter().rev().map(|r| r.iter().map(|p| *p + Vec3::Y * 0.7).collect()).collect();
    it.skin(&up, |_, _| Some(0x3E7F9E)).skin(&rows, |_, _| Some(CREAM));
    let (front, top) = (&rows[4], &up[0]);
    it.quad(front[1], front[0], top[0], top[1], YELLOW);
    for (k, x) in [w + 2.0, -w - 2.0].into_iter().enumerate() {
        for i in 0..4 {
            let q = [rows[i][k], rows[i + 1][k], rows[i + 1][k] + Vec3::Y * 0.7, rows[i][k] + Vec3::Y * 0.7];
            if x > 0.0 { it.quad(q[1], q[0], q[3], q[2], YELLOW) } else { it.quad(q[0], q[1], q[2], q[3], YELLOW) };
        }
    }
    for x in [-24.0, -8.0, 8.0, 24.0] {
        it.rod(v(x, 0.0, 3.4), v(x - 2.4, 12.6, 4.4), 0.24, 6, CREAM).rod(v(x, 0.0, 3.4), v(x + 2.4, 12.6, 4.4), 0.24, 6, CREAM);
    }
    it.add(&props::sign((30.0, 4.6), Icon::Cup, "GATE 19", "THE BAR IS OPEN"), Transform::from_xyz(0.0, 16.4, 4.4));
    for x in [-10.0, 10.0] {
        it.cube(v(x, 13.8, 4.0), v(0.5, 1.4, 0.5), STEEL);
    }
    m.add(&it, turned(54.0, FIELD, 3015.0, TO_ROAD + 0.5));
    m
}

/// The grass around the last green, and a rope for everybody who hopes that somebody misses.
fn around_the_green() -> Shape {
    let mut m = Shape::new();
    let (from, to) = (COURSE_LENGTH - FUNNEL_LENGTH - 6.0, COURSE_LENGTH + 34.0);
    for side in [-1.0f32, 1.0] {
        for k in 0..5 {
            let s = from + (to - from) * k as f32 / 5.0;
            let (a, b) = (side * 14.0, side * 29.6);
            strip(&mut m, (a.min(b), a.max(b)), 0.03, (s, s + (to - from) / 5.0), if k % 2 == 0 { 0x6FAE62 } else { 0x62A05B });
        }
        for k in 0..9 {
            let s = |k: usize| from + 4.0 + k as f32 * 7.0;
            let p = |k: usize, y: f32| at(ROAD, side * 15.0, y, s(k));
            m.rod(p(k, 0.0), p(k, 1.0), 0.07, 5, YELLOW);
            if k < 8 {
                let middle = (p(k, 0.95) + p(k + 1, 0.95)) / 2.0 - Vec3::Y * 0.22;
                m.rod(p(k, 0.95), middle, 0.045, 4, CREAM).rod(middle, p(k + 1, 0.95), 0.045, 4, CREAM);
            }
        }
        for i in 0..4 {
            let mut tub = Shape::new();
            tub.block((0.0, 0.8), (0.8, -0.8, 0.8), (1.0, -1.0, 1.0), CREAM);
            tub.surface(Surface::Leaves).blob(v(0.0, 1.5, 0.0), v(1.1, 1.0, 1.1), 0.2, i, 0x5F9E58).lit();
            m.add(&tub, there(side * 27.0, 0.0, from + 12.0 + i as f32 * 24.0));
        }
    }
    m
}

/// A flag of checks on its pole, that points to the right in the wind and moves as much as cloth in a picture does.
fn checkered() -> Shape {
    let mut m = Shape::new();
    m.rod(Vec3::ZERO, v(0.0, 4.6, 0.0), 0.1, 6, CREAM);
    let p = |i: usize, j: usize| v(0.1 + i as f32 * 0.7, 2.0 + j as f32 * 0.7 - 0.02 * (i * i) as f32, 0.22 * (i as f32 * 1.1).sin());
    for i in 0..6 {
        for j in 0..3 {
            let color = if (i + j) % 2 == 0 { DARK } else { WHITE };
            m.quad(p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1), color).quad(p(i, j + 1), p(i + 1, j + 1), p(i + 1, j), p(i, j), color);
        }
    }
    m
}

/// The last hole has a windsock for a flag. A race ends between two flights of steps, as if one had arrived somewhere.
pub fn finish(mode: Mode) -> Shape {
    let mut m = Shape::new();
    if mode == Mode::Golf {
        m = scene::green(-HALF_ROAD - 1.5);
        // Its flag, but nothing of the green or the cup.
        m.take(|f| f.at.iter().any(|p| p.y > 1.0));
        m.take(|f| f.at.iter().all(|p| (p.x + HALF_ROAD + 1.5).abs() < 0.5 && p.y > -0.01));
        m.add(&windsock(40.0, 3.4), Transform::from_xyz(-HALF_ROAD - 1.8, 0.0, 0.0));
        return m;
    }
    let size = HALF_ROAD / 10.0;
    for i in 0..20 {
        for row in 0..3 {
            let (x, z) = (-HALF_ROAD + i as f32 * size, row as f32 * size);
            m.floor((x, x + size), (z, z + size), 0.03, if (i + row) % 2 == 0 { WHITE } else { DARK });
        }
    }
    for side in [-1.0f32, 1.0] {
        // They come up from the outside, and end where the banner begins.
        let high = 7.6;
        m.add(&vehicles::stairs(high, if side < 0.0 { ORANGE } else { BLUE }), Transform::from_xyz(side * (17.0 + vehicles::platform(high)), 0.0, 0.0).with_rotation(Quat::from_rotation_y(-side * FRAC_PI_2)));
        m.rod(v(side * 14.7, 0.0, 0.0), v(side * 14.7, 16.0, 0.0), 0.34, 8, STEEL);
        m.add(&checkered(), Transform::from_xyz(side * 14.7, 15.6, 0.0));
        // Small flags over the road on the way there, higher than any camera behind a car.
        for z in [22.0, 42.0] {
            m.rod(v(side * 14.7, 0.0, z), v(side * 14.7, 11.6, z), 0.16, 6, CREAM);
        }
    }
    for z in [22.0, 42.0] {
        let p = |i: usize| {
            let t = i as f32 / 16.0 * 2.0 - 1.0;
            v(t * 14.7, 10.4 + 1.1 * t * t, z)
        };
        for i in 0..16 {
            let (a, b) = (p(i), p(i + 1));
            let (l, r, tip) = (a.lerp(b, 0.12), a.lerp(b, 0.88), a.lerp(b, 0.5) - Vec3::Y * 1.4);
            m.rod(a, b, 0.05, 4, DARK);
            let color = [YELLOW, WHITE, ORANGE, DARK][i % 4];
            m.tri(tip, r, l, color).tri(tip, l, r, color);
        }
    }
    // The banner, as every race has one, and above it where one has got to.
    let (low, rows) = (9.0, 3);
    for i in 0..22 {
        let wide = 28.8 / 22.0;
        for row in 0..rows {
            m.cube(v((i as f32 - 10.5) * wide, low + (row as f32 + 0.5) * wide, 0.0), v(wide, wide, 0.4), if (i + row) % 2 == 0 { WHITE } else { DARK });
        }
    }
    let high = low + rows as f32 * 28.8 / 22.0;
    for y in [low - 0.12, high + 0.12] {
        m.cube(v(0.0, y, 0.0), v(29.4, 0.24, 0.7), YELLOW);
    }
    for (turn, icon, big, small) in [(0.0, Icon::Car, "WELCOME", "TO WHERE YOU PARKED"), (PI, Icon::Ball, "GOODBYE", "YOU FORGOT SOMETHING")] {
        let mut it = Shape::new();
        board(&mut it, v(0.0, (low + high) / 2.0, 0.5), (14.0, 3.5), Corner::Round(0.3), (0.28, 0.2), YELLOW, DARK);
        write(it.glowing(), Face::Fat, "FINISH", v(0.0, (low + high) / 2.0, 0.56), 3.9, 12.6, WHITE);
        it.lit().add(&props::sign((15.0, 2.8), icon, big, small), Transform::from_xyz(0.0, high + 1.75, 0.42));
        m.add(&it, Transform::from_rotation(Quat::from_rotation_y(turn)));
    }
    m
}

// ----------------------------------------------------------- Who watches

/// Where there are planks to stand on: on which side, and where the middle of them is.
const SPOTS: [(f32, f32); 2] = [(-1.0, 2362.0), (1.0, 2716.0)];

pub fn crowd() -> Vec<Vec<Seat>> {
    let ways: &[Way] = &[Way::Film, Way::Spy, Way::Any, Way::Fan, Way::Film, Way::Wave, Way::Call];
    let mut all: Vec<Vec<Seat>> = Vec::new();
    for (n, (side, s)) in SPOTS.into_iter().enumerate() {
        let front = Rows { road: ROAD, x: 16.7, y: 0.6, deep: 0.0, apart: 2.5, ways };
        let back = Rows { x: 18.8, y: 1.4, apart: 2.9, ..front };
        let mut here = front.fill(side, s - 11.0, 8, 61 + n as u32);
        here.extend(back.fill(side, s - 11.0, 7, 71 + n as u32));
        all.push(here);
    }
    // Around the last green, and two who show the way as if there were another.
    for (n, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let front = Rows { road: ROAD, x: 16.6, y: 0.63, deep: 0.0, apart: 2.1, ways: &[Way::Fan, Way::Wave, Way::Dance, Way::Film, Way::Fan] };
        let mut here = front.fill(side, CLOSE.0 - 6.6, 8, 81 + n as u32);
        here.extend(Rows { x: 18.7, y: 1.43, ..front }.fill(side, CLOSE.0 - 5.8, 6, 91 + n as u32));
        here.push(props::marshal(n, beside(ROAD, side * 15.3, 0.0, 2920.0, 1.0)));
        all.push(here);
    }
    let lost = [Way::Call, Way::Nod, Way::Any];
    all.push((0..3).map(|i| Seat::new(props::crew(i), beside(ROAD, -(17.0 + (i % 3) as f32 * 1.6), 0.0, 1786.0 + i as f32 * 2.3, 0.5), lost[i])).collect());
    all.push([-1.0f32, 1.0].into_iter().enumerate().map(|(n, side)| props::marshal(n + 3, beside(ROAD, side * 15.6, 0.0, 2206.0, 1.0))).collect());
    all
}

// ---------------------------------------------------------- What moves here

/// The radar: where, and how high its dish is.
const RADAR: (f32, f32, f32) = (-60.0, 15.0, 2312.0);
/// Where the car that shows the way drives, in a circle, and those who follow it.
const LOST: (f32, f32, f32) = (-54.0, 2618.0, 12.0);

fn radar_foot() -> Shape {
    let mut m = Shape::new();
    m.block((0.0, 3.4), (4.6, -3.6, 3.6), (4.6, -3.6, 3.6), CREAM).block((3.4, 3.9), (5.0, -4.0, 4.0), (4.6, -3.6, 3.6), BLUE);
    let p = |i: usize, y: f32| {
        let half = 2.4 - (y - 3.9) * 0.12;
        v([-1.0, 1.0, 1.0, -1.0][i % 4] * half, y, [1.0, 1.0, -1.0, -1.0][i % 4] * half)
    };
    for i in 0..4 {
        m.rod(p(i, 3.9), p(i, 14.2), 0.2, 5, ORANGE);
        for k in 0..2 {
            let y = 3.9 + k as f32 * 5.1;
            m.rod(p(i, y), p(i + 1, y + 5.1), 0.11, 4, CREAM).rod(p(i, y + 5.1), p(i + 1, y + 5.1), 0.13, 4, ORANGE);
        }
    }
    m.cube(v(0.0, 14.5, 0.0), v(3.6, 0.5, 3.6), DARK);
    m
}

/// An airship on a rope, for whoever looks up although it says not to. Its nose points along -z.
fn airship() -> Shape {
    let mut m = Shape::new();
    let profile = [(0.0, -15.0), (1.9, -14.0), (3.6, -11.0), (4.9, -6.0), (5.2, 0.0), (4.8, 6.0), (3.5, 11.0), (1.9, 14.2), (0.0, 15.6)];
    jet::round(&mut m, Vec3::ZERO, &profile, 20, |i| if i == 0 || i == 7 { ORANGE } else { YELLOW });
    for k in 0..4 {
        let mut fin = Shape::new();
        slab(&mut fin, [v(0.14, 2.4, 14.6), v(0.14, 3.2, 8.4), v(0.14, 7.0, 12.4), v(0.14, 7.0, 15.4)], Vec3::NEG_X * 0.28, ORANGE);
        m.add(&fin, Transform::from_rotation(Quat::from_rotation_z(k as f32 * FRAC_PI_2)));
    }
    m.block((-6.4, -4.8), (1.0, -3.4, 2.4), (1.2, -3.0, 2.6), BLUE);
    m.surface(Surface::Glass).cube(v(0.0, -5.4, -0.4), v(2.3, 0.7, 4.6), GLASS).lit();
    for side in [-1.0f32, 1.0] {
        let mut words = Shape::new();
        write(&mut words, Face::Road, "EYES ON THE ROAD", Vec3::ZERO, 6.4, 19.0, DARK);
        // Around it and not across it.
        let bent = words.refined(1.2).moved(|p| {
            let r = 5.24 - 0.0098 * p.x * p.x;
            v(p.x, (p.y / r).sin() * r, (p.y / r).cos() * r + 0.05)
        });
        m.add(&bent, Transform::from_rotation(Quat::from_rotation_y(side * FRAC_PI_2)));
    }
    m
}

/// Around the circle to the left, so many seconds behind the first.
fn round_again(behind: f32, now: f32) -> Transform {
    let (x, s, r) = LOST;
    let a = (now * 5.0 - behind * 5.0) / r;
    there(x, FIELD + 0.1, s) * Transform::from_xyz(a.cos() * r, 0.0, -a.sin() * r).with_rotation(Quat::from_rotation_y(a))
}

/// What moves here, next to the jet and the lamps, which are in `shows`.
pub fn liven(hand: &mut Stagehand) {
    // Once around in eight seconds.
    hand.add(&props::dish(), 1, true, |_, beat| there(RADAR.0, FIELD + RADAR.1, RADAR.2) * Transform::from_rotation(Quat::from_rotation_y(beat.now * TAU / 8.0)));
    hand.add(&airship(), 1, true, |_, beat| turned(-96.0, 40.0 + 0.8 * (beat.now * 0.5).sin(), 2690.0, -1.2 + 0.12 * (beat.now * 0.21).sin()));
    // Both arcs, one over from each side. Just over one drop a second goes by.
    hand.add(&water(), 2, false, |i, beat| {
        let turn = Quat::from_rotation_z(-(beat.now * 1.2).fract() * DROPS);
        there(0.0, arc().1, ARC.0 + 5.0 * i as f32) * Transform::from_rotation(Quat::from_rotation_y(i as f32 * PI) * turn)
    });
    hand.add(&vehicles::follow(), 1, true, |_, beat| round_again(0.0, beat.now));
    hand.add(&props::tug(MINT), 3, true, |i, beat| round_again(1.5 + i as f32 * 1.3, beat.now));
}

/// What they have worn into the grass by now.
fn circle() -> Shape {
    let mut m = Shape::new();
    let (x, s, r) = LOST;
    let sides = 36;
    let p = |k: usize, r: f32| {
        let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
        at(ROAD, x + cos * r, FIELD + 0.09, s + sin * r)
    };
    for k in 0..sides {
        m.quad(p(k, r - 2.0), p(k, r + 2.0), p(k + 1, r + 2.0), p(k + 1, r - 2.0), CONCRETE);
    }
    m
}

/// Where the wheels are down, with free asphalt between the bars, and what the lamps sit in.
pub fn hatching() -> Shape {
    let mut m = Shape::new();
    let (from, to, half) = (TOUCHDOWN - 20.0, LIFTS_OFF + 10.0, 2.4);
    let p = |x: f32, s: f32| at(ROAD, x, PAINT, s);
    for side in [-1.0f32, 1.0] {
        let (a, b) = (side * (half - 0.2), side * half);
        paint(&mut m, (a.min(b), a.max(b)), (from, to), YELLOW);
    }
    let edge = half - 0.2;
    let bars = ((to - from - 4.0) / 6.0) as usize;
    for k in 0..bars {
        let s = from + 1.0 + k as f32 * 6.0;
        m.quad(p(-edge, s), p(edge, s + 3.0), p(edge, s + 4.4), p(-edge, s + 1.4), YELLOW);
    }
    for i in 0..LAMPS {
        m.add(Shape::new().column(Vec3::ZERO, 0.06, (0.5, 0.42), 8, 0x4A5268), there(0.0, 0.0, lamp_at(i)));
    }
    m
}

/// One lamp in the middle of the runway while it is on.
pub fn lamp() -> Shape {
    let mut m = Shape::new();
    m.glowing().sphere(v(0.0, 0.07, 0.0), v(0.36, 0.13, 0.36), (4, 8), |_, _| AMBER);
    m
}

/// Stairs to board a plane with, as the rules know them. Their sides are open, because trucks pass so close that nothing
/// may stand there.
fn stairs() -> Shape {
    let mut m = Shape::new();
    let (r, inner) = (&RAMPS[1], SIDES.0);
    let across = [-SIDES.1, -3.9, -3.3, -2.8, -inner, 0.0, inner, 2.8, 3.3, 3.9, SIDES.1];
    let steps = r.long as usize / 2;
    // Each tread ends in a dark line.
    let mut along: Vec<f32> = (0..steps).flat_map(|k| [0.0, 1.66].map(|on| r.lip - r.long + 2.0 * k as f32 + on)).chain([r.lip]).collect();
    along.extend((1..=5).map(|k| r.lip + r.back * k as f32 / 5.0));
    for (n, w) in along.windows(2).enumerate() {
        for c in across.windows(2) {
            // Just above the road, which goes on underneath. Right at the lip it is the way up that counts.
            let p = |x: f32, s: f32| at(ROAD, x, floor(ROAD, x, s) + 0.02, s);
            let color = match () {
                _ if n >= 2 * steps => 0x59627A,
                _ if c[0].abs().min(c[1].abs()) >= 3.3 => BLUE,
                _ if n % 2 == 1 => DARK,
                _ => YELLOW,
            };
            m.quad(p(c[0], w[0]), p(c[1], w[0]), p(c[1], w[1]), p(c[0], w[1]), color);
        }
    }
    m
}
