//! Departures, from the kerb to the end of the terminal, and the baggage hall behind it: s -210 to 890. `departures` is
//! everything before the hall and `cases` the luggage. The belt and its suitcases are where `sim::airport` says. Side
//! belts, chutes and whoever works here stay behind the barriers.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::airport::{BELT, HALL, HUNG};

use super::{AMBER, BLUE, CREAM, DARK, Job, LINE, MINT, ORANGE, PAINT, Paint, ROAD, STEEL, TAR, YELLOW, job, paint, props::{self, SIGN}, shows::{Beat, Stagehand}, slab, strip, there, turned, v};
use crate::{
    art::{Rgb, Shape},
    crowd::{Seat, Way, beside},
    lettering::Face,
    signs::{Corner, Icon, hazard, write},
};

mod cases;
mod departures;

pub use cases::{COLORS, plain, suitcase};

/// The road past departures, and through the hall.
pub const KERB: Paint = Paint { lane: [0x59627A, 0x565F77], middle: [0x626B84, 0x5F6881], line: LINE, verge: 0x4A5268, barrier: [CREAM, YELLOW] };
pub const FLOOR: Paint = Paint { lane: [0x5F6A80, 0x5C667C], middle: [0x68738B, 0x657088], line: LINE, verge: 0x4A5268, barrier: [YELLOW, DARK] };

/// Half as wide as the black of the belt, up to its yellow edges.
const BLACK: f32 = 3.45;
const EDGE: f32 = 3.7;

pub fn build() -> Vec<Job> {
    let mut jobs = departures::build();
    jobs.push(job(belt));
    jobs.extend((0..PARTS).map(|k| job(move || here(&part(k)))));
    jobs.push(job(front));
    jobs.push(job(back));
    jobs
}

pub fn crowd() -> Vec<Vec<Seat>> {
    let mut all = departures::crowd();
    let ways = [Way::Call, Way::Any, Way::Nod, Way::Film, Way::Any];
    for (n, s) in [548.0, 690.0].into_iter().enumerate() {
        all.push((0..5).map(|i| {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let at = beside(ROAD, side * 18.6, 0.0, s + i as f32 * 13.0, 0.5);
            // One of them has a room of his own.
            let at = if (n, i) == (0, 1) { beside(ROAD, 16.0, ROOM.0, BOOTH + 0.6, 0.7) } else { at };
            if i == 2 { props::marshal(n * 3 + i, at) } else { Seat::new(props::crew(n * 5 + i), at, ways[i]) }
        }).collect());
    }
    all
}

/// What moves here, next to the belt and the cases, which are in `shows`.
pub fn liven(hand: &mut Stagehand) {
    departures::liven(hand);
    let mut bags = |kind: usize, place: fn(usize, &Beat) -> Transform| hand.near(&cases::bag(kind), 8, 250.0, place);
    bags(0, carried::<0>);
    bags(1, carried::<1>);
    bags(2, carried::<2>);
    bags(3, carried::<3>);
    bags(4, carried::<4>);
    bags(5, carried::<5>);
    hand.near(&cases::bag(0), 5, 200.0, |i, beat| {
        let t = (beat.now * 0.16 + i as f32 / 5.0).fract();
        let size = (t.min(1.0 - t) * 20.0).min(0.9);
        there(SLIDE.0, 0.0, SLIDE.1) * Transform::from_translation(sliding(t)).with_rotation(Quat::from_rotation_y(-t * WINDS.0 * TAU)).with_scale(Vec3::splat(size))
    });
    // Over the way in, on for a second and off for the next.
    let mut lamp = Shape::new();
    lamp.glowing().sphere(Vec3::ZERO, v(0.55, 0.5, 0.55), (5, 8), |_, _| AMBER);
    hand.add(&lamp, 2, false, |i, beat| {
        let on = ((beat.tick % 480) as f32 + beat.part + 240.0 * i as f32).rem_euclid(480.0) < 240.0;
        there([-12.0, 12.0][i], FRONT + 0.85, HALL.from + 0.2).with_scale(Vec3::splat(if on { 1.0 } else { 0.0 }))
    });
}

// ------------------------------------------------------------------- Belt

/// The black of the belt, its edges, and the hoods over both of its ends.
pub fn belt() -> Shape {
    let mut m = Shape::new();
    paint(&mut m, (-BLACK, BLACK), BELT, DARK);
    for side in [-1.0f32, 1.0] {
        let (a, b) = (side * BLACK, side * EDGE);
        paint(&mut m, (a.min(b), a.max(b)), BELT, YELLOW);
        // The rail it runs in.
        let (a, b) = (side * (BLACK - 0.16), side * (BLACK - 0.02));
        strip(&mut m, (a.min(b), a.max(b)), PAINT * 1.4, BELT, STEEL);
    }
    // They come in from the left, and go wherever it is that they go.
    m.add(&hood(-1.0, "BAG DROP", "HEAVY ONES FIRST"), there(0.0, 0.0, BELT.0));
    m.add(&hood(1.0, "BAG LIFT", "SEE YOU IN ANOTHER TOWN"), there(0.0, 0.0, BELT.1));
    m
}

/// One chevron of the belt, pointing the way it runs, and the joints between it and the next ones. Those are quiet, as they
/// go by three times as often.
pub fn slat() -> Shape {
    let mut m = Shape::new();
    let (wide, back, deep) = (BLACK - 0.35, 1.7, 1.6);
    for side in [-1.0f32, 1.0] {
        let p = |x: f32, z: f32| v(side * x, 0.0, z);
        let [a, b, c, d] = [p(0.0, 0.0), p(0.0, -deep), p(wide, back - deep), p(wide, back)];
        if side > 0.0 { m.quad(a, d, c, b, YELLOW) } else { m.quad(a, b, c, d, YELLOW) };
    }
    for z in [-6.0, -3.2, 3.2] {
        m.floor((0.25 - BLACK, BLACK - 0.25), (z - 0.09, z + 0.09), 0.0, 0x3A4356);
    }
    m
}

/// Half as wide and half as long as a hood.
const HOOD: (f32, f32) = (4.0, 6.0);

/// Something over the road: from where to where along it and across it, and its lower edge.
type Hangs = ((f32, f32), (f32, f32), f32);

/// Everything here that hangs so low that the camera behind a large car would go through it.
fn hanging() -> [Hangs; 9] {
    // The rubber strips of a hood hang a little lower than the rest.
    let hood = |end: f32| ((end - HOOD.1, end + HOOD.1), (-HOOD.0, HOOD.0), HUNG - 0.1);
    // The chute from it to the wall.
    let chute = |end: f32, across: (f32, f32)| ((end - 2.6, end + 2.6), across, 5.95);
    let [bar, left, right, far] = departures::HANGING;
    [hood(BELT.0), hood(BELT.1), chute(BELT.0, (-20.0, -4.0)), chute(BELT.1, (4.0, 20.0)), bar, left, right, far, ((CLUBS - 0.5, CLUBS + 0.5), (-7.6, 7.6), 6.5)]
}

/// How high a camera at `x`, `s` may be over the road without being in any of that. It comes down gently on the way there,
/// and beside it is soon left alone.
pub fn headroom(x: f32, s: f32) -> f32 {
    let off = |at: f32, (a, b): (f32, f32)| ((a - 0.3 - at).max(at - b - 0.3)).max(0.0);
    hanging().into_iter().map(|(along, across, low)| low - 0.4 + 3.0 * off(x, across) + 0.12 * off(s, along)).fold(f32::MAX, f32::min)
}

/// So high up is the edge that cases pass on their way in or out.
const OPENS: f32 = 5.4;

/// Hides where the suitcases come from and go to, with a chute through the wall on one side. Tall cars and traffic pass
/// below and beside it.
fn hood(side: f32, says: &str, small: &str) -> Shape {
    let mut m = Shape::new();
    m.indoors();
    let ((wide, long), low, high) = (HOOD, HUNG, 7.2);
    for way in [-1.0f32, 1.0] {
        m.cube(v(way * (wide - 0.1), (low + high) / 2.0, 0.0), v(0.2, high - low, long * 2.0), YELLOW);
        // Through one of its ends the cases come and go, half let down. There it is open further up, behind longer strips.
        let (edge, strip) = if way == side { (OPENS, OPENS + 0.1) } else { (low + 0.4, low + 0.5) };
        m.cube(v(0.0, (edge + high) / 2.0, way * (long - 0.1)), v(wide * 2.0 - 0.4, high - edge, 0.2), YELLOW);
        for k in 0..10 {
            m.cube(v((k as f32 - 4.5) * 0.74, (low - 0.1 + strip) / 2.0, way * (long - 0.35)), v(0.6, strip - low + 0.1, 0.06), DARK);
        }
        // Ribs, as it has to hold out a lot.
        for z in [-3.0, 0.0, 3.0] {
            m.cube(v(way * (wide + 0.08), (low + high) / 2.0, z), v(0.16, high - low, 0.4), 0xD9A21E);
        }
        for z in [-4.6, 4.6] {
            m.rod(v(way * 3.0, high, z), v(way * 3.0, HALL.under + 0.3, z), 0.12, 5, DARK);
        }
    }
    m.cube(v(0.0, high + 0.1, 0.0), v(wide * 2.0, 0.2, long * 2.0), YELLOW);
    let mut words = Shape::new();
    crate::signs::board(&mut words, Vec3::ZERO, (7.0, 2.1), crate::signs::Corner::Round(0.2), (0.12, 0.08), DARK, DARK);
    words.glowing();
    write(&mut words, Face::Road, says, v(0.0, 0.28, 0.05), 1.55, 6.4, YELLOW);
    write(&mut words, Face::Road, small, v(0.0, -0.68, 0.05), 0.55, 6.4, CREAM);
    m.add(&words, Transform::from_xyz(0.0, if side > 0.0 { OPENS + 1.15 } else { 6.0 }, long + 0.13));
    // The chute stays high above the lanes.
    let p = |x: f32, y: f32| v(side * x, y, 2.4);
    let mut front = [p(3.9, 6.1), p(9.5, 6.9), p(19.9, 7.3), p(19.9, 9.2), p(9.5, 8.8), p(3.9, 7.2)];
    if side < 0.0 {
        front.reverse();
    }
    let back = v(0.0, 0.0, -4.8);
    let rear = front.map(|p| p + back);
    let c = 0xE3E9E4;
    for (a, b, c0, d) in [(0, 1, 4, 5), (1, 2, 3, 4)] {
        m.quad(front[a], front[b], front[c0], front[d], c).quad(rear[d], rear[c0], rear[b], rear[a], c);
    }
    for i in 0..6 {
        let j = (i + 1) % 6;
        m.quad(front[j], front[i], rear[i], rear[j], 0xC2CFCB);
    }
    for (x, y, h) in [(4.4, 6.72, 1.5), (9.5, 7.85, 2.15), (14.7, 8.05, 2.15), (19.3, 8.25, 2.15)] {
        m.cube(v(side * x, y, 0.0), v(0.35, h, 5.1), BLUE);
    }
    m
}

// ------------------------------------------------------------------- Hall

/// How long a part of the hall is, and how many there are.
const LONG: f32 = 50.0;
const PARTS: usize = ((HALL.to - HALL.from) / LONG) as usize;
/// Half as wide as it is inside, where its roof is, and how high its front is.
const WALL: f32 = 20.0;
const ROOF: f32 = 11.6;
const FRONT: f32 = 14.8;
/// Half as wide as the light in the roof.
const SKY: f32 = 2.9;
/// The belts along the walls: their middle, half as wide, and how high.
const SIDE: (f32, f32, f32) = (16.4, 0.95, 1.12);
/// Where they begin and end.
const RUNS: (f32, f32) = (468.0, 852.0);

const WHITE: [Rgb; 2] = [0xEEF3EC, 0xE3EBE4];
/// The band along the walls, in each third of the hall.
const BANDS: [[Rgb; 2]; 3] = [[MINT, 0x93CDB9], [0x7FA8DC, 0x749DD2], [0xF09A5E, 0xE68F54]];

/// Moves something from the way into the hall to where it is in the world.
fn here(m: &Shape) -> Shape {
    let mut all = Shape::new();
    all.add(m, there(0.0, 0.0, HALL.from));
    all
}

/// A flat piece of wall along the road that looks to the middle from `side`, at `x`, from `z.0` on ahead to `z.1`.
fn wall(m: &mut Shape, side: f32, x: f32, z: (f32, f32), y: (f32, f32), color: Rgb) {
    let p = |z: f32, y: f32| v(x, y, z);
    let [a, b, c, d] = [p(z.0, y.0), p(z.1, y.0), p(z.1, y.1), p(z.0, y.1)];
    if side < 0.0 { m.quad(a, b, c, d, color) } else { m.quad(b, a, d, c, color) };
}

/// The same overhead, seen from below.
fn ceiling(m: &mut Shape, x: (f32, f32), z: (f32, f32), y: f32, color: Rgb) {
    m.quad(v(x.0, y, z.0), v(x.0, y, z.1), v(x.1, y, z.1), v(x.1, y, z.0), color);
}

/// What a sign on a wall is turned by, to look at the road.
fn on_wall(side: f32) -> Quat {
    Quat::from_rotation_y(-side * FRAC_PI_2)
}

fn part(k: usize) -> Shape {
    let mut m = Shape::new();
    let (near, far) = (-(k as f32) * LONG, -(k as f32 + 1.0) * LONG);
    for side in [-1.0f32, 1.0] {
        // From outside.
        wall(&mut m, -side, side * (WALL + 0.6), (near, far), (0.0, 3.0), BLUE);
        wall(&mut m, -side, side * (WALL + 0.6), (near, far), (3.0, 12.0), 0xC9D2DA);
        let (a, b) = (side * (SKY - 0.3), side * (WALL + 0.6));
        m.floor((a.min(b), a.max(b)), (far, near), 12.0, 0x8C97AC);
        m.indoors();
        m.floor(if side < 0.0 { (-WALL, -13.82) } else { (13.82, WALL) }, (far, near), 0.0, 0x8FA6A8);
        for i in 0..10 {
            let z = (near - i as f32 * 5.0, near - (i + 1) as f32 * 5.0);
            wall(&mut m, side, side * WALL, z, (0.0, 1.5), 0x2A5F9E);
            wall(&mut m, side, side * WALL, z, (1.5, 1.8), YELLOW);
            wall(&mut m, side, side * WALL, z, (1.8, 6.6), WHITE[i % 2]);
            wall(&mut m, side, side * WALL, z, (6.6, 8.6), BANDS[k * 3 / PARTS][i % 2]);
            wall(&mut m, side, side * WALL, z, (8.6, ROOF), WHITE[(i + 1) % 2]);
        }
        let x = |a: f32, b: f32| if side < 0.0 { (-b, -a) } else { (a, b) };
        for i in 0..4 {
            let z = (near - i as f32 * 12.5, near - (i + 1) as f32 * 12.5);
            ceiling(&mut m, x(SKY, WALL), z, ROOF, [0xB9D3CB, 0xAFCAC2][i % 2]);
            let (mid, tube) = ((z.0 + z.1) / 2.0, side * 8.4);
            m.cube(v(tube, 10.25, mid), v(1.5, 0.3, 9.4), DARK);
            m.glowing().cube(v(tube, 10.05, mid), v(0.9, 0.14, 8.9), 0xF2FFF6).indoors();
        }
        // The edge of the skylight, and what runs under every roof.
        wall(&mut m, side, side * SKY, (near, far), (ROOF, 12.0), CREAM);
        m.cube(v(side * 18.6, 9.9, (near + far) / 2.0), v(1.3, 0.5, LONG - if k == 0 || k + 1 == PARTS { 0.4 } else { 0.0 }), STEEL);
        m.rod(v(side * 17.2, 10.1, near), v(side * 17.2, 10.1, far), 0.22, 7, ORANGE);
    }
    // The sky as one sees it through panes that nobody has cleaned.
    for i in 0..10 {
        let z = (near - i as f32 * 5.0, near - (i + 1) as f32 * 5.0);
        m.glowing();
        for side in [-1.0f32, 1.0] {
            ceiling(&mut m, if side < 0.0 { (-SKY, 0.0) } else { (0.0, SKY) }, z, 11.9, [0x8CC8E0, 0x7DBAD8, 0x9AD2E4][(i + (side > 0.0) as usize + k) % 3]);
        }
        m.indoors();
        m.cube(v(0.0, 11.76, z.0), v(SKY * 2.0, 0.25, 0.2), CREAM);
    }
    m.cube(v(0.0, 11.76, (near + far) / 2.0), v(0.2, 0.25, LONG), CREAM);
    // Level with the rest of the roof, as balls roll over it.
    m.floor((0.3 - SKY, SKY - 0.3), (far, near), 12.0, 0x6FA0C0);
    for i in 0..2 {
        m.add(&truss(), Transform::from_xyz(0.0, 0.0, near - 12.5 - i as f32 * 25.0));
    }
    side_belts(&mut m, k);
    words(&mut m, k);
    m
}

/// A beam across the hall on two posts. Balls bounce off its lower edge.
fn truss() -> Shape {
    let mut m = Shape::new();
    let (low, high) = (HALL.under + 0.2, ROOF - 0.15);
    m.indoors();
    for y in [low, high] {
        m.cube(v(0.0, y, 0.0), v(WALL * 2.0 - 0.1, 0.36, 0.5), YELLOW);
    }
    let bays = 10;
    let wide = (WALL * 2.0 - 1.6) / bays as f32;
    for i in 0..bays {
        let x = -WALL + 0.8 + i as f32 * wide;
        m.rod(v(x, low, 0.0), v(x + wide / 2.0, high, 0.0), 0.13, 5, YELLOW).rod(v(x + wide / 2.0, high, 0.0), v(x + wide, low, 0.0), 0.13, 5, YELLOW);
    }
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * (WALL - 0.35), low / 2.0, 0.0), v(0.7, low, 0.9), CREAM);
        m.cube(v(side * (WALL - 0.36), 1.2, 0.0), v(0.76, 2.4, 0.96), YELLOW);
        m.rod(v(side * (WALL - 0.7), 7.4, 0.0), v(side * (WALL - 3.4), low, 0.0), 0.2, 6, YELLOW);
    }
    m
}

/// Belts for ordinary luggage along both walls, and the chutes that feed them.
fn side_belts(m: &mut Shape, k: usize) {
    let s = HALL.from + k as f32 * LONG;
    let (from, to) = (s.max(RUNS.0), (s + LONG).min(RUNS.1));
    let (near, far) = (HALL.from - from, HALL.from - to);
    let (x, half, y) = SIDE;
    for (n, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        m.cube(v(side * x, y - 0.12, (near + far) / 2.0), v(half * 2.0 - 0.3, 0.2, near - far), DARK);
        for off in [-half, half] {
            m.cube(v(side * x + off, y - 0.08, (near + far) / 2.0), v(0.22, 0.44, near - far), if off * side < 0.0 { YELLOW } else { STEEL });
        }
        for i in 0..10 {
            let z = near - (i as f32 + 0.5) * (near - far) / 10.0;
            m.cube(v(side * x, y / 2.0 - 0.15, z), v(half * 1.6, y - 0.3, 0.3), STEEL);
        }
        for (end, at) in [(from == RUNS.0, near), (to == RUNS.1, far)] {
            if end {
                // Bags come out of here, or go in, and nobody asks.
                m.cube(v(side * x, 1.4, at), v(half * 2.0 + 0.7, 2.8, 2.6), BLUE);
                m.cube(v(side * x, 2.86, at), v(half * 2.0 + 0.9, 0.14, 2.8), YELLOW);
            }
        }
        // One chute on each side by turns, down from a hole in the wall.
        for i in 0..2 {
            let z = -(k as f32) * LONG - 6.0 - i as f32 * 25.0 - n as f32 * 12.5;
            let which = k * 4 + i * 2 + n;
            if !(RUNS.0 + 4.0..RUNS.1 - 4.0).contains(&(HALL.from - z)) {
                continue;
            }
            m.add(&chute(which), Transform::from_xyz(side * WALL, 0.0, z).with_rotation(on_wall(side)));
        }
    }
    // Carts that wait to be filled, or have given up.
    let mut cart = Shape::new();
    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
    cart.add(&cases::trolley(k % 4), Transform::from_xyz(side * 18.5, 0.0, -(k as f32) * LONG - 22.0).with_rotation(Quat::from_rotation_y(0.4)));
    m.add(cart.brighten(), Transform::IDENTITY);
}

/// A slide out of the wall. The wall is at z = 0 and the hall is where it looks, at +z.
fn chute(which: usize) -> Shape {
    let mut m = Shape::new();
    m.indoors();
    let (top, foot, half) = (v(0.0, 4.5, 0.0), v(0.0, 1.35, 2.75), 1.3);
    m.cube(v(0.0, 5.4, 0.05), v(3.6, 2.7, 0.3), BLUE).cube(v(0.0, 5.3, 0.14), v(3.0, 2.1, 0.2), DARK);
    for i in 0..5 {
        m.cube(v((i as f32 - 2.0) * 0.58, 5.75, 0.3), v(0.5, 1.1, 0.06), 0x3A4258);
    }
    // Steel, and yellow along both edges.
    slab(&mut m, [foot - Vec3::X * half, foot + Vec3::X * half, top + Vec3::X * half, top - Vec3::X * half], v(0.0, -0.2, -0.14), 0xA9B4C6);
    for x in [-half, half] {
        let (a, b) = (foot + Vec3::X * x, top + Vec3::X * x);
        slab(&mut m, [a + v(-0.12, -0.2, 0.0), a + v(0.12, -0.2, 0.0), a + v(0.12, 0.42, 0.1), a + v(-0.12, 0.42, 0.1)], b - a, YELLOW);
    }
    m.rod(v(0.0, 3.0, 1.2), v(0.0, 0.0, 0.7), 0.14, 6, STEEL);
    // Something is on its way down more often than not.
    let mut stuck = Shape::new();
    let down = Quat::from_rotation_arc(Vec3::Y, (top - foot).cross(Vec3::X).normalize() * -1.0);
    for (i, t) in [0.24f32, 0.7].into_iter().enumerate() {
        if (which + i) % 3 != 0 {
            let at = foot.lerp(top, t) + v([-0.35, 0.4][i], 0.03, 0.0);
            stuck.add(&cases::bag((super::rand(which as i32, i as i32 + 3) * 5.99) as usize), Transform::from_translation(at).with_rotation(down * Quat::from_rotation_y(which as f32 * 1.3 + i as f32)));
        }
    }
    m.add(stuck.brighten(), Transform::IDENTITY);
    let mut number = Shape::new();
    number.indoors();
    crate::signs::sheet(&mut number, Vec3::ZERO, (1.7, 1.5), crate::signs::Corner::Round(0.15), YELLOW);
    write(&mut number, Face::Road, &format!("{}", which + 1), v(0.0, 0.0, 0.02), 1.5, 1.4, DARK);
    m.add(&number, Transform::from_xyz(-2.9, 5.6, 0.03));
    m
}

/// What the hall has to say. Along the road, on which side, and what, always between two trusses and two chutes.
const RULES: [(f32, f32, [&str; 2]); 5] = [
    (489.0, 1.0, ["DO NOT RIDE", "THE BELT"]),
    (531.0, -1.0, ["THIS SIDE UP", "THE OTHER, TOO"]),
    (589.0, 1.0, ["YOU ARE", "RIDING THE BELT"]),
    (681.0, -1.0, ["NO SLEEPING", "IN THE LUGGAGE"]),
    (781.0, -1.0, ["LAST CHANCE", "TO REPACK"]),
];
/// Where the sign over the belt is, the room of whoever watches it, the club on the wall, and the slide from the roof.
const CLUBS: f32 = 660.0;
const BOOTH: f32 = 566.0;
const CLUB: f32 = 656.0;
const SLIDE: (f32, f32) = (16.5, 738.0);

fn words(m: &mut Shape, k: usize) {
    let s = HALL.from + k as f32 * LONG;
    for (at, side, says) in RULES.into_iter().filter(|r| r.0 >= s && r.0 < s + LONG) {
        // A board that sticks out of the wall a little towards whoever comes, or one couldn't read it from a car.
        let (mut it, wide) = (Shape::new(), 11.0);
        it.indoors();
        crate::signs::board(&mut it, Vec3::ZERO, (wide, 4.0), Corner::Round(0.35), (0.3, 0.16), DARK, YELLOW);
        for (line, y) in says.into_iter().zip([0.9, -0.95]) {
            write(&mut it, Face::Road, line, v(0.0, y, 0.05), 2.35, wide - 0.9, DARK);
        }
        let turn = Quat::from_rotation_y(-side * (FRAC_PI_2 - 0.36));
        let place = Transform::from_xyz(side * (WALL - 0.4 - wide / 2.0 * 0.352), 7.4, HALL.from - at).with_rotation(turn);
        m.add(&it, place);
        // Its outer end hangs from the roof.
        m.rod(place * v(-side * 5.0, 1.9, -0.15), (place * v(-side * 5.0, 1.9, -0.15)).with_y(ROOF), 0.08, 5, DARK);
    }
    for (at, make) in [(BOOTH, booth as fn() -> Shape), (CLUB, club), (SLIDE.1, slide)] {
        if (s..s + LONG).contains(&at) {
            m.add(&make(), Transform::from_xyz(0.0, 0.0, HALL.from - at));
        }
    }
    if (s..s + LONG).contains(&CLUBS) {
        let z = HALL.from - CLUBS;
        m.add(&props::sign((15.0, 2.8), Icon::Drum, "OVERSIZE CLUBS", "SO IS YOUR SWING"), Transform::from_xyz(0.0, 7.9, z));
        for x in [-5.0, 5.0] {
            m.rod(v(x, 9.2, z - 0.2), v(x, ROOF, z - 0.2), 0.12, 5, DARK);
        }
    }
}

/// How high the floor of the booth is, how far it goes in from the wall, and half as long as it is.
const ROOM: (f32, f32, f32) = (5.4, 5.6, 4.4);

/// Hangs under the roof on the right, so that somebody can watch the belt all day. Its windows are open.
fn booth() -> Shape {
    let mut m = Shape::new();
    m.indoors();
    let (floor, deep, half) = ROOM;
    let (inner, outer, top) = (WALL - deep, WALL - 0.05, floor + 3.6);
    let middle = (inner + outer) / 2.0;
    m.cube(v(middle, floor - 0.2, 0.0), v(outer - inner, 0.4, half * 2.0), DARK).cube(v(middle, top, 0.0), v(outer - inner + 0.5, 0.4, half * 2.0 + 0.5), YELLOW);
    m.cube(v(outer - 0.1, floor + 1.7, 0.0), v(0.16, 3.4, half * 2.0 - 0.1), 0xF6DDA8);
    // Its front, and the end that whoever comes looks at.
    m.cube(v(inner + 0.12, floor + 0.55, 0.0), v(0.24, 1.1, half * 2.0), ORANGE);
    for z in [half - 0.12, 0.12 - half] {
        m.cube(v(middle, floor + 0.55, z), v(outer - inner, 1.1, 0.24), ORANGE);
        for x in [inner + 0.14, middle, outer - 0.3] {
            m.cube(v(x, floor + 1.8, z), v(0.32, 3.4, 0.32), CREAM);
        }
    }
    m.cube(v(inner + 0.14, floor + 1.8, 0.0), v(0.24, 3.4, 0.24), CREAM);
    m.glowing().cube(v(middle, top - 0.26, 0.0), v(2.6, 0.12, 6.0), 0xFFE9B8).indoors();
    // A row of screens on the back wall, all of which show the same bag.
    for i in 0..3 {
        let z = -2.4 + i as f32 * 2.4;
        m.cube(v(outer - 0.35, floor + 2.2, z), v(0.35, 1.3, 1.9), DARK);
        m.glowing().cube(v(outer - 0.54, floor + 2.2, z), v(0.06, 1.05, 1.6), 0x9BE0D0).indoors();
        m.cube(v(outer - 0.6, floor + 2.0, z), v(0.05, 0.5, 0.42), ORANGE);
    }
    let mut sign = Shape::new();
    crate::signs::board(&mut sign, Vec3::ZERO, (5.0, 1.5), Corner::Round(0.15), (0.14, 0.07), DARK, DARK);
    sign.glowing();
    write(&mut sign, Face::Road, "SECURITY", v(0.0, 0.25, 0.05), 1.0, 4.5, YELLOW);
    write(&mut sign, Face::Road, "ONE EYE IS OPEN", v(0.0, -0.45, 0.05), 0.46, 4.5, CREAM);
    // Below it, as pipes run past above.
    m.add(&sign, Transform::from_xyz(middle, floor - 1.2, half - 0.2));
    for (x, z) in [(inner + 0.4, half - 0.4), (inner + 0.4, 0.4 - half)] {
        m.rod(v(x, top, z), v(x, ROOF, z), 0.1, 5, DARK);
    }
    m
}

/// The largest club that has ever been checked in, on the left wall. It is over the limit by eleven meters.
fn club() -> Shape {
    let mut m = Shape::new();
    m.indoors();
    // The wall around it is yellow, so that one sees its shape.
    m.cube(v(0.0, 0.0, 0.0), v(14.6, 4.4, 0.16), YELLOW).cube(v(0.0, -2.5, 0.05), v(14.6, 0.7, 0.2), DARK);
    write(&mut m, Face::Road, "FRAGILE. SO IS ITS OWNER", v(0.0, -2.5, 0.17), 0.62, 13.6, CREAM);
    let (grip, neck) = (v(-6.6, 1.25, 0.65), v(4.5, -0.75, 0.65));
    let at = |t: f32| grip.lerp(neck, t);
    m.rod(at(0.0), at(0.3), 0.27, 9, DARK).rod(at(0.29), at(1.0), 0.14, 8, 0xE3E9F2);
    for i in 0..5 {
        m.rod(at(0.03 + i as f32 * 0.055), at(0.045 + i as f32 * 0.055), 0.31, 9, 0x4A5268);
    }
    m.rod(at(-0.012), at(0.004), 0.36, 9, ORANGE).rod(at(0.92), at(1.02), 0.24, 8, DARK);
    let first = m.count();
    m.sphere(v(5.5, -0.75, 0.75), v(1.45, 1.05, 0.72), (9, 16), |r, _| if r == 5 { CREAM } else { ORANGE });
    m.bend(first, |p| (p - v(5.5, -0.75, 0.75)) / v(1.45, 1.05, 0.72).powf(2.0));
    for t in [0.12, 0.62] {
        m.cube(at(t) + v(0.0, 0.0, -0.3), v(0.4, 0.9, 0.8), BLUE);
    }
    let mut all = Shape::new();
    all.add(&m, Transform::from_xyz(0.09 - WALL, 6.2, 0.0).with_rotation(on_wall(-1.0)));
    all
}

/// How often the slide goes round, how wide it is and from where to where it goes.
const WINDS: (f32, f32, (f32, f32)) = (3.0, 2.0, (1.7, 9.3));

/// Where something on it is, 0 at the top and 1 at the belt.
fn sliding(t: f32) -> Vec3 {
    let (sin, cos) = (t * WINDS.0 * TAU).sin_cos();
    v(cos * WINDS.1 * 0.7, WINDS.2.1 + (WINDS.2.0 - WINDS.2.1) * t, sin * WINDS.1 * 0.7)
}

/// Bags from the roof go round and round on their way to the belt, and are the only ones that enjoy it.
fn slide() -> Shape {
    let mut m = Shape::new();
    m.indoors();
    let steps = 60;
    let p = |k: usize, r: f32, up: f32| {
        let t = k as f32 / steps as f32;
        let (sin, cos) = (t * WINDS.0 * TAU).sin_cos();
        v(cos * r, sliding(t).y + up, sin * r)
    };
    let (out, half) = (WINDS.1, 0.32);
    for k in 0..steps {
        let color = if k / 5 % 2 == 0 { YELLOW } else { ORANGE };
        // It turns to the right on its way down, seen from above. The trough, its outer side from both sides, and its underside.
        for (a, b, c, d, color) in [
            (p(k, half, 0.0), p(k + 1, half, 0.0), p(k + 1, out, 0.0), p(k, out, 0.0), 0xA9B4C6),
            (p(k, out, -0.2), p(k, out, 0.55), p(k + 1, out, 0.55), p(k + 1, out, -0.2), color),
            (p(k, out - 0.08, 0.0), p(k + 1, out - 0.08, 0.0), p(k + 1, out - 0.08, 0.55), p(k, out - 0.08, 0.55), 0xD9A21E),
            (p(k, half, -0.2), p(k, out, -0.2), p(k + 1, out, -0.2), p(k + 1, half, -0.2), 0x8FA0B8),
            (p(k, out - 0.08, 0.55), p(k + 1, out - 0.08, 0.55), p(k + 1, out, 0.55), p(k, out, 0.55), CREAM),
        ] {
            m.quad(d, c, b, a, color);
        }
    }
    m.column(Vec3::ZERO, ROOF, (0.34, 0.34), 10, BLUE);
    // The box under the roof that they fall out of.
    m.cube(v(0.0, 10.7, 0.0), v(4.4, 1.75, 4.4), BLUE).cube(v(0.0, 9.86, 0.0), v(4.6, 0.2, 4.6), YELLOW);
    let mut all = Shape::new();
    all.add(&m, Transform::from_xyz(SLIDE.0, 0.0, 0.0));
    all
}

// ------------------------------------------------------------- Both ends

/// Where one drives in: like the machine that looks into bags, only for all of you.
fn front() -> Shape {
    let mut m = Shape::new();
    let open = 14.3;
    let mut it = Shape::new();
    for side in [-1.0f32, 1.0] {
        it.cube(v(side * (open + WALL + 0.9) / 2.0, FRONT / 2.0, -0.6), v(WALL + 0.9 - open, FRONT, 1.2), CREAM);
        // Posts one doesn't want to hit.
        it.cube(v(side * (open + 0.85), HALL.under / 2.0, 0.15), v(1.8, HALL.under, 0.9), YELLOW);
        let mut post = Shape::new();
        hazard(&mut post, Vec3::ZERO, (HALL.under, 1.8), (DARK, YELLOW));
        it.add(&post, Transform::from_xyz(side * (open + 0.9), HALL.under / 2.0, 0.62).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
        // What may not come in.
        it.cube(v(side * 18.7, 5.6, 0.06), v(3.2, 7.6, 0.2), BLUE);
        let (what, lines) = if side < 0.0 { (Icon::Drop, ["NO", "WATER", "HAZARDS"]) } else { (Icon::Shovel, ["NO", "SAND", "TRAPS"]) };
        crate::signs::disk(&mut it, v(side * 18.7, 7.7, 0.17), 1.3, CREAM);
        crate::signs::icon(&mut it, what, v(side * 18.7, 7.7, 0.19), 1.9, (DARK, CREAM));
        for (i, line) in lines.into_iter().enumerate() {
            write(&mut it, Face::Road, line, v(side * 18.7, 5.5 - i as f32 * 1.25, 0.18), 1.3, 2.7, if i == 0 { YELLOW } else { CREAM });
        }
        // The wings, with doors where vans have been waiting since Tuesday.
        let (a, b) = (WALL + 0.9, 46.0);
        it.cube(v(side * (a + b) / 2.0, 4.5, -9.0), v(b - a, 9.0, 14.0), 0xC9D2DA);
        it.cube(v(side * (a + b) / 2.0, 0.8, -8.98), v(b - a + 0.1, 1.6, 14.2), BLUE);
        it.cube(v(side * (a + b) / 2.0, 9.1, -9.0), v(b - a + 0.6, 0.5, 14.8), YELLOW);
        for i in 0..3 {
            let x = side * (26.0 + i as f32 * 7.4);
            it.cube(v(x, 3.0, -1.95), v(5.6, 5.4, 0.3), DARK);
            it.glowing().cube(v(x, 2.8, -1.86), v(4.8, 4.6, 0.3), [0xFFD98C, 0xF7C873, 0xFFE3A6][i]).lit();
            it.cube(v(x, 6.0, -1.0), v(6.0, 0.25, 1.9), YELLOW);
            let mut words = Shape::new();
            write(&mut words, Face::Road, ["OVERWEIGHT", "OVERNIGHT", "OVER THERE"][i], Vec3::ZERO, 1.35, 5.6, DARK);
            it.add(&words, Transform::from_xyz(x, 7.3, -1.97));
        }
        // Up on the corner, for the pilots.
        it.cube(v(side * (WALL - 0.6), FRONT + 0.25, -0.6), v(3.4, 0.5, 1.8), YELLOW);
    }
    it.cube(v(0.0, (HALL.under + FRONT) / 2.0, -0.6), v(open * 2.0, FRONT - HALL.under, 1.2), CREAM);
    // The dark hood of the machine, and its curtain, which has seen hats go by.
    it.cube(v(0.0, HALL.under + 0.45, 0.35), v(open * 2.0 + 3.6, 0.9, 1.4), YELLOW);
    let mut edge = Shape::new();
    hazard(&mut edge, Vec3::ZERO, (open * 2.0 + 3.6, 0.9), (DARK, YELLOW));
    it.add(&edge, Transform::from_xyz(0.0, HALL.under + 0.45, 1.07));
    for i in 0..26 {
        let x = (i as f32 - 12.5) * 1.1;
        it.cube(v(x, HALL.under - 0.35, 0.1), v(1.0, 0.9 + 0.1 * (i % 2) as f32, 0.08), if i % 2 == 0 { DARK } else { 0x343B52 });
    }
    // Two steps up over the middle, where the sign is.
    it.cube(v(0.0, FRONT + 0.4, -0.6), v(22.0, 0.8, 1.2), CREAM).cube(v(0.0, FRONT + 0.95, -0.6), v(22.6, 0.3, 1.6), YELLOW);
    m.add(&it, there(0.0, 0.0, HALL.from));
    m.add(&props::sign((21.0, 3.7), Icon::Eye, "ANYTHING TO DECLARE?", "FOUR STROKES AND A BOGEY"), there(0.0, 12.75, HALL.from - 0.5));
    for x in [-12.0, 12.0] {
        m.add(Shape::new().column(Vec3::ZERO, 0.4, (0.7, 0.6), 8, DARK), there(x, FRONT, HALL.from + 0.2));
    }
    // And who is there before it opens.
    for side in [-1.0f32, 1.0] {
        m.add(&props::train(3, 40 + side as i32), turned(side * 30.0, 0.0, 440.0, PI / 2.0 + 0.5 * side));
        m.add(&props::heap(12, 5.0, 31 + side as i32), there(side * 18.6, 0.0, 452.0));
        for i in 0..3 {
            m.add(&props::cone(), there(side * 15.4, 0.0, 438.0 + i as f32 * 5.0));
        }
    }
    m
}

/// The way out, from both sides, and the warning behind it.
fn back() -> Shape {
    let mut m = Shape::new();
    let open = 14.3;
    let mut it = Shape::new();
    it.indoors();
    for side in [-1.0f32, 1.0] {
        it.cube(v(side * (open + WALL + 0.9) / 2.0, 6.3, 0.5), v(WALL + 0.9 - open, 12.6, 1.0), 0x2A5F9E);
        let mut post = Shape::new();
        post.indoors();
        hazard(&mut post, Vec3::ZERO, (HALL.under, 1.4), (DARK, YELLOW));
        it.add(&post, Transform::from_xyz(side * (open + 0.7), HALL.under / 2.0, 1.02).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
        let mut words = Shape::new();
        words.glowing();
        crate::signs::arrow(&mut words, v(0.0, 1.3, 0.0), 2.4, FRAC_PI_2, YELLOW);
        write(&mut words, Face::Road, "OUT", v(0.0, -0.9, 0.0), 1.7, 3.4, CREAM);
        it.add(&words, Transform::from_xyz(side * 17.9, 5.6, 1.04));
    }
    it.cube(v(0.0, (HALL.under + 12.6) / 2.0, 0.5), v(open * 2.0, 12.6 - HALL.under, 1.0), 0x2A5F9E);
    let mut words = Shape::new();
    words.indoors();
    write(&mut words, Face::Road, "PLANES HAVE RIGHT OF WAY", Vec3::ZERO, 1.8, 24.0, CREAM);
    it.add(&words, Transform::from_xyz(0.0, 10.55, 1.03));
    // From outside, for those who come the other way.
    let mut out = Shape::new();
    out.cube(v(0.0, 12.75, 0.5), v(43.0, 0.5, 1.8), YELLOW);
    let mut edge = Shape::new();
    hazard(&mut edge, Vec3::ZERO, (open * 2.0, 0.8), (DARK, YELLOW));
    out.add(&edge, Transform::from_xyz(0.0, HALL.under + 0.4, -0.04).with_rotation(Quat::from_rotation_y(PI)));
    let mut words = Shape::new();
    write(&mut words, Face::Road, "BAGS THIS WAY. PEOPLE, TOO", Vec3::ZERO, 1.7, 26.0, CREAM);
    out.add(&words, Transform::from_xyz(0.0, 11.4, -0.04).with_rotation(Quat::from_rotation_y(PI)));
    for side in [-1.0f32, 1.0] {
        out.cube(v(side * 17.6, 3.0, -0.05), v(4.0, 5.4, 0.2), DARK);
        out.glowing().cube(v(side * 17.6, 2.8, -0.1), v(3.2, 4.6, 0.2), 0xFFD98C).lit();
        out.cube(v(side * 17.6, 6.0, -0.9), v(4.4, 0.25, 1.8), YELLOW);
    }
    it.add(&out, Transform::IDENTITY);
    m.add(&it, there(0.0, 0.0, HALL.to + 0.05));
    m.add(&props::standing(SIGN, 3.0, Icon::Wave, "JET BLAST", "HOLD ON TO YOUR TEE"), turned(25.5, 0.0, 893.0, -0.16));
    m.add(Shape::new().cube(v(0.0, 0.5, 0.0), v(2.2, 1.0, 1.0), TAR), there(18.0, 0.0, 878.0));
    m
}

/// Where a loose bag is: there are eight of each kind, half of them on either side, and no two of a kind follow each other.
fn carried<const KIND: usize>(i: usize, beat: &Beat) -> Transform {
    let (side, n) = (if i % 2 == 0 { -1.0 } else { 1.0 }, (i / 2 * cases::KINDS + KIND) as f32);
    let long = RUNS.1 - RUNS.0;
    let ran = (n * long / 24.0 + (beat.tick as f32 + beat.part) / 240.0 * 1.8).rem_euclid(long);
    // The two belts run against each other, or one side would be full by now.
    let s = if side < 0.0 { RUNS.0 + ran } else { RUNS.1 - ran };
    let hidden = ran.min(long - ran) < 0.6;
    there(side * SIDE.0, SIDE.2, s) * Transform::from_rotation(Quat::from_rotation_y(n * 1.7)).with_scale(Vec3::splat(if hidden { 0.0 } else { 0.95 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The camera is below everything that hangs over the road, behind whichever car and from wherever, and left alone in the
    /// lanes and further away.
    #[test]
    fn the_camera_stays_below_what_hangs() {
        // Nothing of a hood is lower than that, and its chute is higher than any truck.
        let hoods = [hood(-1.0, "A", "B"), hood(1.0, "A", "B")];
        assert!(hoods.iter().flat_map(|h| h.points()).all(|p| p.y > HUNG - 0.11 && (p.y > 5.9 || p.x.abs() < HOOD.0 + 0.2)));
        for (along, across, low) in hanging() {
            for i in 0..=60 {
                let on = |(a, b): (f32, f32)| a + (b - a) * i as f32 / 60.0;
                assert!(headroom(on(across), on(along)) < low - 0.3);
            }
        }
        // As high as the camera behind a bus.
        for end in [BELT.0, BELT.1] {
            assert!(headroom(5.55, end) > 5.4 && headroom(0.0, end - 30.0) > 5.4 && headroom(0.0, end + 30.0) > 5.4);
        }
        // And nothing else hangs so low that the highest camera of all gets there.
        let highest = sim::CarKind::ALL.into_iter().map(|kind| crate::garage::fit(kind).camera.0 * 1.35 + 1.2).fold(0.0, f32::max);
        for piece in build() {
            for p in piece().shape.points().filter(|p| p.y > 1.3 && p.y < highest + 0.1) {
                let near = (-9..36).map(|i| i as f32 * 25.0).min_by(|a, b| crate::track::at(ROAD, 0.0, 0.0, *a).distance(*p).total_cmp(&crate::track::at(ROAD, 0.0, 0.0, *b).distance(*p))).unwrap();
                let (x, s) = crate::track::on_road(ROAD, *p, near);
                assert!(x.abs() > 13.4 || headroom(x, s) < p.y, "{x} {} {s}", p.y);
            }
        }
    }

    /// Whatever stands in the hall stays behind the barriers.
    #[test]
    fn the_road_through_the_hall_is_free() {
        for k in 0..PARTS {
            assert!(part(k).points().all(|p| p.x.abs() > 13.7 || p.y > 6.0), "part {k}");
        }
    }
}
