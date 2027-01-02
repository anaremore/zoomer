//! Divot Downs, in plain gray: only what one needs to see to drive it. The rules are in `sim/src/dirt.rs`.
//!
//! All laps are the same place, so it is built once, for the first of them.

pub mod hill;

use bevy::prelude::*;
use sim::{HALF_ROAD, Mode, Road, dirt::{BETWEEN, FORK, HALF, JOIN, LAP, LINE, LONG, OPEN, SHORT, TWISTS, packed}};

use crate::{
    Game,
    art::{Ink, Rgb, Shape, build_all},
    courses::{CourseLook, Piece},
    scene,
    track::{at, facing},
};

const ROAD: Road = Road::DivotDowns;

const PACKED: [Rgb; 2] = [0x74767F, 0x7A7C85];
const LOOSE: [Rgb; 2] = [0x9C9EA7, 0xA2A4AD];
const FIELD: Rgb = 0xC0C2C9;
const WALL: [Rgb; 2] = [0xE4E5EA, 0x4C5160];
/// Meters of the road in one step of its shape, and in one piece.
const STEP: f32 = 4.0;
const PIECE: f32 = 100.0;

/// The short way is in finer steps, as it goes up and down. Its edges are low.
const FINE: f32 = 1.0;
const EDGE: f32 = 0.35;
/// How thick a barrier is, and where there is one on the other side of it as well.
const THICK: f32 = 0.35;
const THIN: f32 = BETWEEN / 2.0;
/// The ground goes on this far under the barriers.
const UNDER: f32 = 0.2;
/// Behind the outer barrier of a turn the bank is level for this far, and goes down this far for every meter of height.
const TOP: f32 = 3.0;
const DOWN: f32 = 2.0;

/// A barrier along one side: the face to the road, the top, and the back down to below the field. `line` is where it is
/// at both ends of the piece, how high the ground is there, and how thick it is.
fn barrier(m: &mut Shape, road: Road, side: f32, high: f32, ends: [(f32, f32, f32, f32); 2], color: Rgb) {
    let p = |(s, x, y, thick): (f32, f32, f32, f32), out: f32, up: bool| {
        at(road, side * (x + if out > 0.0 { thick } else { 0.0 }), if out < 0.0 { y.min(0.0) - 0.1 } else { y } + if up { high } else { 0.0 }, s)
    };
    let foot = |(s, x, y, thick): (f32, f32, f32, f32)| at(road, side * (x + thick), y.min(0.0) - 0.1, s);
    let [a, b] = ends;
    let lines = [[p(a, 0.0, false), p(b, 0.0, false)], [p(a, 0.0, true), p(b, 0.0, true)], [p(a, 1.0, true), p(b, 1.0, true)], [foot(a), foot(b)]];
    for k in 0..3 {
        let ([a, b], [c, d]) = (lines[k], lines[k + 1]);
        if side > 0.0 { m.quad(a, c, d, b, color) } else { m.quad(a, b, d, c, color) };
    }
}

/// The end of one, as somebody sees it who comes along the road, or from the other side.
fn close(m: &mut Shape, (from, to): (f32, f32), high: f32, s: f32, ahead: bool, color: Rgb) {
    let p = |x: f32, y: f32| at(ROAD, x, y, s);
    let q = [p(from, -0.1), p(to, -0.1), p(to, high), p(from, high)];
    if ahead { m.quad(q[1], q[0], q[3], q[2], color) } else { m.quad(q[0], q[1], q[2], q[3], color) };
}

/// The road and its barriers from there on.
fn road(from: f32) -> Shape {
    let mut m = Shape::new();
    for i in 0..(PIECE / STEP) as usize {
        let (a, b) = (from + i as f32 * STEP, from + (i + 1) as f32 * STEP);
        let ((a0, a1), (b0, b1)) = (packed(a), packed(b));
        let edge = HALF_ROAD + UNDER;
        // On the left it is wider where the short way begins and ends, up to where the barrier between them does.
        let shared = |s: f32| (FORK..FORK + OPEN).contains(&s) || (JOIN - OPEN..JOIN).contains(&s);
        let inner = |s: f32| if shared((a + b) / 2.0) { HALF_ROAD } else { ROAD.wall(-1.0, s).0 };
        let (left_a, left_b) = (-inner(a) - UNDER, -inner(b) - UNDER);
        for (a_from, a_to, b_from, b_to, tone) in [(left_a, a0, left_b, b0, LOOSE), (a0, a1, b0, b1, PACKED), (a1, edge, b1, edge, LOOSE)] {
            let p = |x: f32, s: f32| at(ROAD, x, ROAD.floor(x, s), s);
            m.quad(p(a_from, a), p(a_to, a), p(b_to, b), p(b_from, b), tone[i % 2]);
        }
        let color = WALL[i / 2 % 2];
        let (high_a, high_b) = (ROAD.floor(HALF_ROAD, a), ROAD.floor(HALF_ROAD, b));
        barrier(&mut m, ROAD, 1.0, 0.9, [(a, HALF_ROAD, high_a, THICK), (b, HALF_ROAD, high_b, THICK)], color);
        if high_a.max(high_b) > 0.0 {
            let back = |high: f32, s: f32| {
                let x = HALF_ROAD + THICK;
                [at(ROAD, x, high, s), at(ROAD, x + TOP, high, s), at(ROAD, x + TOP + DOWN * high, -0.1, s)]
            };
            let (from, to) = (back(high_a, a), back(high_b, b));
            for k in 0..2 {
                m.quad(from[k], from[k + 1], to[k + 1], to[k], LOOSE[i % 2]);
            }
        }
        if !shared((a + b) / 2.0) {
            barrier(&mut m, ROAD, -1.0, 0.9, [(a, inner(a), 0.0, thick(a)), (b, inner(b), 0.0, thick(b))], color);
        }
        for (s, ahead) in [(FORK + OPEN, false), (JOIN - OPEN, true)] {
            if (a..b).contains(&s) {
                close(&mut m, (-HALF_ROAD - THIN, -HALF_ROAD), 0.9, s, ahead, WALL[1]);
            }
        }
    }
    m
}

/// How thick the inner barrier of the oval is: less where the one of the short way is right behind it.
fn thick(s: f32) -> f32 {
    if s >= FORK + OPEN && s < FORK + OPEN + 16.0 || s > JOIN - OPEN - 16.0 && s <= JOIN - OPEN { THIN } else { THICK }
}

/// The short way with its jumps, from `from` to `to` meters after the fork.
fn short(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    let steps = ((to - from) / FINE).round() as usize;
    let edge = HALF + UNDER;
    let floor = |x: f32, s: f32| ROAD.floor(x, s);
    for i in 0..steps {
        let t = |i: usize| from + (to - from) * i as f32 / steps as f32;
        let (a, b) = (SHORT + FORK + t(i), SHORT + FORK + t(i + 1));
        // The packed part, and finer where the bank is.
        let across = |s: f32| {
            let (left, right) = packed(s);
            let right = right.min(edge - 0.1);
            [-edge, left, left + (right - left) * 0.25, left + (right - left) * 0.5, left + (right - left) * 0.75, right, edge]
        };
        let (xs_a, xs_b) = (across(a), across(b));
        let tone = (t(i) / 2.0) as usize % 2;
        for k in 0..6 {
            let p = |x: f32, s: f32| at(ROAD, x, floor(x, s), s);
            let color = if (1..5).contains(&k) { PACKED[tone] } else { LOOSE[tone] };
            m.quad(p(xs_a[k], a), p(xs_a[k + 1], a), p(xs_b[k + 1], b), p(xs_b[k], b), color);
        }
        let color = WALL[(t(i) / 4.0) as usize % 2];
        barrier(&mut m, ROAD, -1.0, EDGE, [a, b].map(|s| (s, HALF, floor(-HALF, s), THICK)), color);
        // On the right there is none before the two ways part.
        if t(i) >= OPEN - 0.01 && t(i + 1) <= LONG - OPEN + 0.01 {
            let thin = |t: f32| if (OPEN + 16.0..=LONG - OPEN - 16.0).contains(&t) { THICK } else { THIN };
            barrier(&mut m, ROAD, 1.0, EDGE, [(a, HALF, floor(HALF, a), thin(t(i))), (b, HALF, floor(HALF, b), thin(t(i + 1)))], color);
        }
    }
    for (t, ahead) in [(OPEN, false), (LONG - OPEN, true)] {
        if (from..to).contains(&t) {
            close(&mut m, (HALF, HALF + THIN), EDGE, SHORT + FORK + t, ahead, WALL[0]);
        }
    }
    if (from..to).contains(&LINE) {
        // The same line as that of the oval, without an arch of its own.
        for (i, row) in (0..12).flat_map(|i| [(i, 0), (i, 1)]) {
            let (size, s) = (2.0 * HALF / 12.0, SHORT + FORK + LINE);
            let p = |x: usize, row: usize| at(ROAD, x as f32 * size - HALF, 0.02, s + row as f32 * size);
            m.quad(p(i, row), p(i + 1, row), p(i + 1, row + 1), p(i, row + 1), WALL[(i + row) % 2]);
        }
    }
    m
}

/// Grass will be here, with stripes from a mower that say how fast one goes.
fn field() -> Shape {
    let mut m = Shape::new();
    let corners = (0..20).map(|i| at(ROAD, 0.0, 0.0, i as f32 * LAP / 20.0));
    let (low, high) = corners.fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
    m.floor((low.x - 2600.0, high.x + 2600.0), (low.z - 2600.0, high.z + 2600.0), -0.05, FIELD);
    m
}

/// Boards with an arrow before each turn, and posts along the outside to judge the speed by. At the fork they show where
/// the short way goes: along the outside of it, and between the two once there is room for a board.
fn signs() -> Shape {
    let mut m = Shape::new();
    let half = TWISTS[2];
    let beside = |s: f32| ROAD.wall(-1.0, s).0 + 1.8;
    let fork = [340.0, 356.0, 372.0].map(|s| (-beside(s), s, 0.6));
    let around = (0..5).map(|i| (HALF + 4.0, SHORT + FORK + half.0 + 8.0 + i as f32 * 26.0, -0.5));
    for (x, s, turned) in fork.into_iter().chain([(HALF + 2.4, SHORT + FORK + TWISTS[0].1, 0.0)]).chain(around) {
        m.add(&board(1.0), Transform::from_translation(at(ROAD, x, 0.0, s)).with_rotation(facing(ROAD, s, turned)));
    }
    for turn in sim::dirt::BENDS {
        for i in 0..6 {
            let s = turn.0 + 30.0 + i as f32 * 28.0;
            m.add(&board(1.0), Transform::from_translation(at(ROAD, HALF_ROAD + 1.8, ROAD.floor(HALF_ROAD, s), s)).with_rotation(facing(ROAD, s, -0.5)));
        }
    }
    m
}

/// One of them, with an arrow to the left, or to the right with -1.
fn board(left: f32) -> Shape {
    let mut board = Shape::new();
    board.cube(Vec3::new(0.0, 1.9, 0.0), Vec3::new(2.6, 1.4, 0.12), WALL[1]);
    for x in [-0.9, 0.9] {
        board.rod(Vec3::new(x, 0.0, 0.0), Vec3::new(x, 1.3, 0.0), 0.06, 5, WALL[1]);
    }
    for y in [-1.0, 1.0] {
        let (tip, end) = (Vec3::new(-0.6 * left, 1.9, 0.09), Vec3::new(0.35 * left, 1.9 + y * 0.5, 0.09));
        board.rod(tip, end, 0.09, 4, WALL[0]);
    }
    board
}

/// What a wheel throws up there: the dust, and the clods in it.
pub fn flies(road: Road, x: f32, s: f32) -> (Rgb, Rgb) {
    match road {
        Road::BunkerHill if road.ground(x, s) == sim::Ground::Sand => hill::FLIES[1],
        Road::BunkerHill => hill::FLIES[0],
        _ => (0xD9D7D6, 0x5C5E67),
    }
}

/// How long the laps of this race took.
#[derive(Resource, Default)]
pub struct Laps {
    /// In seconds, one after another.
    pub done: Vec<f32>,
    /// The clock and how far they had come, a moment ago.
    before: (f32, f32),
    /// How long one is, in meters.
    long: f32,
}

/// So long one reads about a lap that is over.
const SAID: f32 = 4.0;

impl Laps {
    /// The clock and how far they have come by then. Between two pictures it goes on evenly.
    fn come(&mut self, clock: f32, progress: f32, long: f32) {
        self.long = long;
        let was = std::mem::replace(&mut self.before, (clock, progress));
        if clock < was.0 || clock == 0.0 {
            self.done.clear();
            return;
        }
        let line = (self.done.len() + 1) as f32 * long;
        if progress >= line && line <= sim::COURSE_LENGTH && progress > was.1 {
            let over = was.0 + (clock - was.0) * ((line - was.1) / (progress - was.1)).clamp(0.0, 1.0);
            self.done.push(over - self.done.iter().sum::<f32>());
        }
    }

    pub fn best(&self) -> Option<f32> {
        self.done.iter().copied().min_by(f32::total_cmp)
    }

    /// What there is to say right after the line: how long that lap took, and whether there is only one left.
    pub fn news(&self) -> Option<(&'static str, String)> {
        let last = *self.done.last()?;
        let left = (sim::COURSE_LENGTH / self.long) as usize - self.done.len();
        if left == 0 || self.before.0 - self.done.iter().sum::<f32>() > SAID {
            return None;
        }
        let best = if self.done.len() > 1 && self.best() == Some(last) { ", your best" } else { "" };
        Some((if left == 1 { "LAST LAP" } else { "" }, format!("lap {}   {last:.2} s{best}", self.done.len())))
    }
}

pub fn time_laps(game: Res<Game>, mut laps: ResMut<Laps>) {
    let w = &game.world;
    if let Some(long) = w.road.round().filter(|_| !game.film.is_rolling()) {
        laps.come(w.clock, w.road.progress(w.car.s), long);
    }
}

/// How many there are, for the texts about it.
pub fn many(road: Road) -> &'static str {
    if road.laps(0.0).is_some_and(|l| l.1 == 2) { "two" } else { "three" }
}

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![Box::new(field), Box::new(signs)];
    for i in 0..(LAP / PIECE) as usize {
        jobs.push(Box::new(move || road(i as f32 * PIECE)));
    }
    // Its middle part in even steps from where the barrier between the two begins to where it ends.
    let middle = (LONG - 2.0 * OPEN) / 5.0;
    let parts = (0..5).map(|i| (OPEN + i as f32 * middle, OPEN + (i + 1) as f32 * middle));
    for (from, to) in [(0.0, OPEN), (LONG - OPEN, LONG)].into_iter().chain(parts) {
        jobs.push(Box::new(move || short(from, to)));
    }
    build_all(jobs).into_iter().map(Piece::from).collect()
}

pub fn finish(_: Mode) -> Shape {
    // The lamps of the start hang from the same arch, as everybody comes by here on every lap.
    let mut m = scene::race_arch();
    scene::lamp_box(&mut m);
    m
}

/// What an arch says that every lap goes through: whether that is for the last one.
#[derive(Component)]
pub struct Says(bool);

/// So far behind it nobody sees any more that it says something else now.
const READ: f32 = 60.0;

/// Both words for the arch of a road, of which one is there at a time.
fn speaks(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: scene::Ground, road: Road, words: fn(&str) -> Shape) {
    for (says, last) in [("START", false), ("FINISH", true)] {
        let place = Transform::from_translation(at(road, 0.0, 0.0, 0.0)).with_rotation(facing(road, 0.0, 0.0));
        commands.spawn((tag.clone(), Says(last), Mesh3d(meshes.add(words(says).build())), MeshMaterial3d(ink.clone()), place, Visibility::Hidden));
    }
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: scene::Ground) {
    speaks(commands, meshes, ink, tag, ROAD, scene::race_words);
}

pub fn say(game: Res<Game>, mut words: Query<(&Says, &mut Visibility)>) {
    let w = &game.world;
    let last = w.road.round().is_some_and(|long| w.road.progress(w.car.s) > sim::COURSE_LENGTH - long + READ);
    for (says, mut v) in &mut words {
        v.set_if_neq(if says.0 == last { Visibility::Inherited } else { Visibility::Hidden });
    }
}

pub fn look() -> CourseLook {
    CourseLook { sea: false, ..crate::quarry::look() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Laps add up to the time of the race, whatever the pictures per second, and a new race begins with none.
    #[test]
    fn laps_are_timed_between_two_pictures() {
        for rate in [7.0f32, 60.0] {
            let mut laps = Laps::default();
            for i in 0..=(100.0 * rate) as usize {
                let t = i as f32 / rate;
                laps.come(t, t * 40.0 - 22.0, LAP);
            }
            assert_eq!(laps.done.len(), 3);
            assert!((laps.done[0] - 25.55).abs() < 0.01 && (laps.done[2] - 25.0).abs() < 0.01, "{:?}", laps.done);
            laps.come(0.0, -22.0, LAP);
            assert!(laps.done.is_empty() && laps.news().is_none());
        }
    }
}
