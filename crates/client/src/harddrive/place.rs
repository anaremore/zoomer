//! What makes Hard Drive a place: where a round begins and ends, the boards beside the road, and who stands there.
//!
//! The road is up on a bank, so whatever stands beside it has a post down to the field, and people have a deck.

use bevy::prelude::*;
use sim::{COURSE_LENGTH, FUNNEL_LENGTH, GRID, HALF_ROAD, HOLE_HALF_SIZE, Mode};

use super::{AMBER, CREAM, DARK, LOW, ROAD, TOWER, WALL, stand};
use crate::{
    art::{Rgb, Shape},
    crowd::{Rows, Seat, Way, beside},
    cup,
    people::Character,
    signs::{Corner, Face, bend, board, write},
};

/// The green, in two tones by turns: what runs here is mint, and so is what one putts on.
const FELT: [Rgb; 2] = [0x34A68E, 0x2D9682];
/// Squares of a line or a banner.
const SQUARE: f32 = HALF_ROAD / 10.0;

// ------------------------------------------------------------------ Boards

/// How wide and how high a board is, and how far its lower edge is over the road.
const BOARD: (f32, f32) = (21.0, 6.6);
const RAISED: f32 = 4.4;
/// How far the middle of a board is from that of the road.
const OUT: f32 = HALF_ROAD + 2.4 + BOARD.0 / 2.0;

/// What is written beside the road: where, on which side, a line to read at speed, and one for whoever is slower.
/// Few, and far from each other.
const BOARDS: [(f32, f32, &str, &str); 6] = [
    (305.0, -1.0, "LOOSE BITS", "TAKE THE RAMP FAST"),
    (745.0, 1.0, "ENTER YOUR PIN", "IT IS 1 2 3, LIKE EVERYBODY'S"),
    (1275.0, 1.0, "THIS ROAD TURNS", "NO, REALLY"),
    (1500.0, 1.0, "DEFRAGMENTING", "PLEASE DRIVE AROUND THE PIECES"),
    (1915.0, 1.0, "EJECTING", "THE END OF THE DISK THROWS YOU"),
    (2285.0, 1.0, "KNOWN BUG", "IT SAYS IT IS A FEATURE"),
];

/// Two lines on a dark board, around the middle of its front.
fn lines(m: &mut Shape, (w, h): (f32, f32), big: &str, small: &str) {
    board(m, Vec3::ZERO, (w, h), Corner::Cut(h * 0.11), (0.5, h * 0.035), WALL, DARK);
    m.glowing();
    write(m, Face::Fat, big, Vec3::new(0.0, h * 0.15, 0.05), h * 0.5, w * 0.9, CREAM);
    write(m, Face::Road, small, Vec3::new(0.0, -h * 0.28, 0.05), h * 0.23, w * 0.9, AMBER);
    m.lit();
}

/// A board on one post, which stands on ground that is `deep` below the road. Around the place on the road beside it.
fn sign(big: &str, small: &str, deep: f32) -> Shape {
    let mut m = Shape::new();
    let mid = RAISED + BOARD.1 / 2.0;
    m.cube(Vec3::new(0.0, (mid - deep) / 2.0, -0.9), Vec3::new(2.0, mid + deep, 1.2), DARK);
    let mut it = Shape::new();
    lines(&mut it, BOARD, big, small);
    m.add(&it, Transform::from_xyz(0.0, mid, 0.0));
    m
}

/// Turned a little towards the road.
fn boards() -> Shape {
    let mut m = Shape::new();
    for (s, side, big, small) in BOARDS {
        let mut it = Shape::new();
        it.add(&sign(big, small, ROAD.elevation(s) - LOW), Transform::from_rotation(Quat::from_rotation_y(-side * 0.3)));
        stand(&mut m, &it, side * OUT, ROAD.elevation(s), s);
    }
    m
}

/// Where one has to slow down: from where, on which side the outside of the bend is, and how many boards.
const BENDS: [(f32, f32, usize); 2] = [(652.0, 1.0, 6), (1128.0, -1.0, 6)];

/// The boards with two arrows that every course has, here on top of the wall.
fn arrows() -> Shape {
    let mut m = Shape::new();
    for (from, side, count) in BENDS {
        for i in 0..count {
            let s = from + i as f32 * 23.0;
            let mut it = Shape::new();
            bend(&mut it, Vec3::new(0.0, 2.25, 0.06), (2.7, 2.0), side < 0.0);
            it.cube(Vec3::new(0.0, 1.05, -0.1), Vec3::new(0.3, 0.5, 0.2), DARK);
            let mut turned = Shape::new();
            turned.add(&it, Transform::from_rotation(Quat::from_rotation_y(-side * 0.25)));
            stand(&mut m, &turned, side * (HALF_ROAD + 0.2), ROAD.elevation(s), s);
        }
    }
    m
}

// ------------------------------------------------------------- Start and end

/// Two posts outside the road, around its middle: how far out they are, and how high they reach over it.
const POSTS: f32 = HALF_ROAD + 2.2;

fn posts(m: &mut Shape, high: f32) {
    for side in [-1.0f32, 1.0] {
        m.cube(Vec3::new(side * POSTS, (high + LOW) / 2.0, 0.0), Vec3::new(2.0, high - LOW, 1.8), DARK);
    }
}

/// Where the arch of the start is, a little behind the lamps, and how high one drives through it.
const ARCH: f32 = GRID + 34.0;
const CLEAR: f32 = 9.4;

/// The start: an arch like those of the ports, behind the lamps and above them, with what a computer says first.
fn start() -> Shape {
    let mut it = Shape::new();
    posts(&mut it, CLEAR + 1.2);
    it.cube(Vec3::Y * (CLEAR + 0.8), Vec3::new(2.0 * POSTS + 2.6, 1.6, 1.4), WALL);
    it.glowing().cube(Vec3::Y * (CLEAR - 0.06), Vec3::new(2.0 * POSTS - 2.0, 0.12, 1.5), CREAM).lit();
    let mut words = Shape::new();
    lines(&mut words, (22.0, 6.4), "PRESS ANY KEY", "NOT THAT ONE");
    it.add(&words, Transform::from_xyz(0.0, CLEAR + 1.6 + 3.2, 0.0));
    let mut m = Shape::new();
    stand(&mut m, &it, 0.0, ROAD.elevation(ARCH), ARCH);
    m
}

/// A line of squares across the road.
fn line(m: &mut Shape) {
    for i in 0..20 {
        for row in 0..3 {
            let (x, z) = (-HALF_ROAD + i as f32 * SQUARE, row as f32 * SQUARE);
            m.floor((x, x + SQUARE), (z, z + SQUARE), 0.03, if (i + row) % 2 == 0 { CREAM } else { DARK });
        }
    }
}

/// The end of a race: the line, and over it a banner of the same squares between two posts with a light on each, so
/// that it is found from as far as the ring is. The line is at z = 0, and -z is further down the road.
fn banner() -> Shape {
    let mut m = Shape::new();
    line(&mut m);
    let (low, rows) = (7.2, 3);
    let high = low + rows as f32 * SQUARE;
    posts(&mut m, high + 3.4);
    for side in [-1.0f32, 1.0] {
        m.glowing().cube(Vec3::new(side * POSTS, high + 4.0, 0.0), Vec3::new(2.6, 1.2, 2.4), AMBER).lit();
    }
    for i in 0..22 {
        for row in 0..rows {
            let at = Vec3::new((i as f32 - 10.5) * SQUARE, low + (row as f32 + 0.5) * SQUARE, 0.0);
            m.cube(at, Vec3::new(SQUARE, SQUARE, 0.5), if (i + row) % 2 == 0 { CREAM } else { DARK });
        }
    }
    for y in [low - 0.2, high + 0.2] {
        m.cube(Vec3::Y * y, Vec3::new(2.0 * POSTS - 2.0, 0.4, 0.9), WALL);
    }
    for turn in [0.0, std::f32::consts::PI] {
        let mut it = Shape::new();
        board(&mut it, Vec3::new(0.0, (low + high) / 2.0, 0.5), (14.0, 3.4), Corner::Cut(0.4), (0.22, 0.16), WALL, DARK);
        write(it.glowing(), Face::Fat, "FINISH", Vec3::new(0.0, (low + high) / 2.0, 0.56), 2.5, 12.4, CREAM);
        it.lit();
        m.add(&it, Transform::from_rotation(Quat::from_rotation_y(turn)));
    }
    m
}

/// The last hole: a green with arrows of squares that lead in, and a flag of them on a pole as high as on any course.
fn green() -> Shape {
    let mut m = Shape::new();
    let each = FUNNEL_LENGTH / 7.0;
    for i in 0..7 {
        let z = FUNNEL_LENGTH - i as f32 * each;
        m.floor((-HALF_ROAD, HALF_ROAD), (z - each, z), 0.02, FELT[i % 2]);
    }
    m.floor((-HALF_ROAD, HALF_ROAD), (-30.0, 0.0), 0.02, FELT[0]);
    let h = HOLE_HALF_SIZE;
    m.floor((-h - 0.5, h + 0.5), (-h - 0.5, h + 0.5), 0.03, CREAM);
    for i in 1..5 {
        let z = i as f32 * 14.0;
        for side in [-1.0f32, 1.0] {
            for k in 0..4 {
                let (a, b) = (side * k as f32 * 0.8, side * (k + 1) as f32 * 0.8);
                m.floor((a.min(b), a.max(b)), (z + k as f32 * 0.6, z + k as f32 * 0.6 + 1.3), 0.03, CREAM);
            }
        }
    }
    m.punch(Vec3::ZERO, h);
    cup::inside(&mut m);
    // The flag stands outside the wall, on the field.
    let x = -HALF_ROAD - 1.5;
    m.column(Vec3::new(x, LOW, 0.0), 46.0 - LOW, (0.45, 0.25), 6, CREAM);
    m.glowing();
    for (row, long) in [5.0f32, 10.0, 15.0, 10.0, 5.0].into_iter().enumerate() {
        m.cube(Vec3::new(x + 0.2 + long / 2.0, 44.6 - row as f32 * 1.8, 0.0), Vec3::new(long, 1.8, 0.3), AMBER);
    }
    m.lit();
    m
}

pub fn finish(mode: Mode) -> Shape {
    if mode == Mode::Golf { green() } else { banner() }
}

// ------------------------------------------------------------------ People

/// Where people stand: from where along the road, on which side, and how long their deck is. It is as high over the
/// road as `UP`, so that they see over the wall, and level, though the road is not everywhere.
const DECKS: [(f32, f32, f32); 6] = [
    (GRID - 12.0, -1.0, 26.0), (GRID - 12.0, 1.0, 26.0), (2108.0, 1.0, 14.0), (2338.0, -1.0, 9.0),
    (COURSE_LENGTH - 27.0, -1.0, 24.0), (COURSE_LENGTH - 27.0, 1.0, 24.0),
];
const UP: f32 = 0.6;
/// Where a deck begins beside the road, and how deep it is.
const DECK: (f32, f32) = (HALF_ROAD + 0.8, 4.6);

fn top((from, _, long): (f32, f32, f32)) -> f32 {
    ROAD.elevation(from + long / 2.0) + UP
}

/// A stack of bits like the towers, with a floor on it.
fn decks() -> Shape {
    let mut m = Shape::new();
    for deck in DECKS {
        let (from, side, long) = deck;
        let high = top(deck) - LOW;
        let mut it = Shape::new();
        it.cube(Vec3::Y * (high - 0.4) / 2.0, Vec3::new(DECK.1 - 0.8, high - 0.4, long - 0.8), TOWER[1]);
        it.cube(Vec3::Y * (high - 0.2), Vec3::new(DECK.1, 0.4, long), TOWER[2]);
        stand(&mut m, &it, side * (DECK.0 + DECK.1 / 2.0), LOW, from + long / 2.0);
    }
    m
}

/// Somebody on a deck: so far out from its front edge and along it, turned that much towards whoever comes.
fn on(deck: usize, out: f32, along: f32, turn: f32) -> Transform {
    let (from, side, _) = DECKS[deck];
    let s = from + along;
    beside(ROAD, side * (DECK.0 + 1.0 + out), top(DECKS[deck]) - ROAD.elevation(s), s, turn)
}

/// Few, and all of them have come for something: the start, cars that are thrown off the disk, the bug, and the end.
pub fn crowd() -> Vec<Vec<Seat>> {
    let mut all = Vec::new();
    let mut rows = |deck: usize, count: u32, ways: &'static [Way]| {
        let (from, side, long) = DECKS[deck];
        // From one end of it to the other.
        let apart = (long - 3.4) / (0.8 * (count - 1) as f32 + 0.3);
        let rows = Rows { road: ROAD, x: DECK.0 + 1.0, y: 0.0, deep: 1.7, apart, ways };
        all.push(rows.over(|_, s| top(DECKS[deck]) - ROAD.elevation(s), side, from + 1.6, count, 300 + deck as u32));
    };
    for deck in 0..2 {
        rows(deck, 8, &[Way::Wave, Way::Film, Way::Any, Way::Nod]);
    }
    // They live for whoever comes off the disk sideways.
    rows(2, 5, &[Way::Fan, Way::Film, Way::Fan, Way::Wave]);
    for deck in 4..6 {
        rows(deck, 8, &[Way::Wave, Way::Dance, Way::Film, Way::Fan]);
    }
    // Three who found the bug: one has it in the glasses, one tells somebody on the phone, and one has a picture to prove it.
    let who = |i: u32| Character::bystander(7300 + i * 53);
    all.push(vec![
        Seat::new(who(0), on(3, 0.2, 1.6, -0.9), Way::Spy),
        Seat::new(who(1), on(3, 1.6, 4.4, 0.3), Way::Call),
        Seat::new(who(2), on(3, 0.4, 7.2, -0.8), Way::Film),
    ]);
    all
}

/// Everything here that stands still, but the end, which the scene puts there for the kind of round it is.
pub fn build() -> Vec<Box<dyn FnOnce() -> Shape + Send>> {
    vec![Box::new(boards), Box::new(arrows), Box::new(start), Box::new(decks)]
}

/// What is made by hand here, for `flicker`.
#[cfg(test)]
pub fn samples() -> Vec<(&'static str, Shape)> {
    vec![("board of Hard Drive", sign("KNOWN BUG", "IT SAYS IT IS A FEATURE", 12.0)), ("start of Hard Drive", start()), ("banner of Hard Drive", banner()), ("green of Hard Drive", green()), ("decks", decks())]
}
