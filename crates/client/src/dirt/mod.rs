//! Divot Downs: its track and barriers. What stands around them is in `downs.rs`, and the rules are in `sim/src/dirt.rs`.
//!
//! All laps are the same place, so it is built once, for the first of them. Both ways round are always there to see. What
//! differs is where the barriers stand: across both ends of the way through the middle, or across the oval.

pub mod downs;
pub mod hill;

use downs::{LAWN, LOOSE, PACKED, WALL};

use bevy::prelude::*;
use sim::{HALF_ROAD, Mode, Road, dirt::{BEHIND, BETWEEN, FORK, HALF, JOIN, KNOTS, LAP, LINE, LONG, NARROWS, OPEN, SHORT, packed}};

use crate::{
    Game,
    art::{Ink, Rgb, Shape, build_all},
    courses::Piece,
    scene,
    track::{at, facing},
};

const ROAD: Road = Road::DivotDowns;

/// How high the barriers of the oval are.
const HIGH: f32 = 0.9;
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

/// The oval and its barriers from there on, for one of the two ways round.
fn road(way: Road, from: f32) -> Shape {
    let mut m = Shape::new();
    for i in 0..(PIECE / STEP) as usize {
        let (a, b) = (from + i as f32 * STEP, from + (i + 1) as f32 * STEP);
        let ((a0, a1), (b0, b1)) = (packed(ROAD, a), packed(ROAD, b));
        let edge = HALF_ROAD + UNDER;
        // On the left it may be wider where the short way begins and ends, up to where the barrier between them does.
        let shared = |s: f32| way == Road::ShortGame && ((FORK..FORK + OPEN).contains(&s) || (JOIN - OPEN..JOIN).contains(&s));
        let inner = |s: f32| if shared((a + b) / 2.0) { HALF_ROAD } else { way.wall(-1.0, s).0 };
        let (left_a, left_b) = (-inner(a) - UNDER, -inner(b) - UNDER);
        for (a_from, a_to, b_from, b_to, tone) in [(left_a, a0, left_b, b0, LOOSE), (a0, a1, b0, b1, PACKED), (a1, edge, b1, edge, LOOSE)] {
            let p = |x: f32, s: f32| at(ROAD, x, ROAD.floor(x, s), s);
            m.quad(p(a_from, a), p(a_to, a), p(b_to, b), p(b_from, b), tone[i % 2]);
        }
        let color = WALL[i / 2 % 2];
        let (high_a, high_b) = (ROAD.floor(HALF_ROAD, a), ROAD.floor(HALF_ROAD, b));
        barrier(&mut m, ROAD, 1.0, HIGH, [(a, HALF_ROAD, high_a, THICK), (b, HALF_ROAD, high_b, THICK)], color);
        if high_a.max(high_b) > 0.0 {
            let back = |high: f32, s: f32| {
                // Where the bank begins and ends there is nothing to be level on.
                let (x, top) = (HALF_ROAD + THICK, TOP * (high / 0.6).min(1.0));
                [at(ROAD, x, high, s), at(ROAD, x + top, high, s), at(ROAD, x + top + DOWN * high, -0.1, s)]
            };
            let (from, to) = (back(high_a, a), back(high_b, b));
            for k in 0..2 {
                m.quad(from[k], from[k + 1], to[k + 1], to[k], if k == 0 { LOOSE[i % 2] } else { LAWN[0] });
            }
        }
        if !shared((a + b) / 2.0) {
            barrier(&mut m, ROAD, -1.0, HIGH, [(a, inner(a), 0.0, thick(a)), (b, inner(b), 0.0, thick(b))], color);
        }
        for (s, ahead) in [(FORK + OPEN, false), (JOIN - OPEN, true)] {
            if way == Road::ShortGame && (a..b).contains(&s) {
                close(&mut m, (-HALF_ROAD - THIN, -HALF_ROAD), HIGH, s, ahead, WALL[1]);
            }
        }
    }
    m
}

/// How thick the inner barrier of the oval is: less where the one of the short way is right behind it.
fn thick(s: f32) -> f32 {
    if (FORK..FORK + OPEN + 16.0).contains(&s) || s > JOIN - OPEN - 16.0 && s <= JOIN { THIN } else { THICK }
}

/// A barrier across a road, as seen by whoever comes along it, or from the other side.
fn across(m: &mut Shape, (from, to): (f32, f32), s: f32, ahead: bool) {
    let parts = ((to - from) / 4.0).round() as usize;
    let x = |i: usize| from + (to - from) * i as f32 / parts as f32;
    let back = if ahead { -THICK } else { THICK };
    for i in 0..parts {
        let (a, b) = (x(i), x(i + 1));
        let p = |x: f32, y: f32, s: f32| at(ROAD, x, y, s);
        let color = WALL[i % 2];
        let [front, top, behind] = [
            [p(a, -0.1, s), p(b, -0.1, s), p(b, HIGH, s), p(a, HIGH, s)],
            [p(a, HIGH, s), p(b, HIGH, s), p(b, HIGH, s + back), p(a, HIGH, s + back)],
            [p(a, HIGH, s + back), p(b, HIGH, s + back), p(b, -0.1, s + back), p(a, -0.1, s + back)],
        ];
        for q in [front, top, behind] {
            if ahead { m.quad(q[1], q[0], q[3], q[2], color) } else { m.quad(q[0], q[1], q[2], q[3], color) };
        }
    }
}

/// What closes the oval in the Short Game: the barrier that leads everybody off it, with arrows behind that, and one behind the
/// grid.
fn detour() -> Shape {
    let mut m = Shape::new();
    let line = |s: f32| (s, Road::ShortGame.wall(1.0, s).0, 0.0, THICK + (THIN - THICK) * ((s - NARROWS) / (FORK - NARROWS)).clamp(0.0, 1.0));
    let (parts, end) = ((FORK - NARROWS) / 3.0, FORK + OPEN);
    let mut stops: Vec<f32> = (0..=parts as usize).map(|i| NARROWS + i as f32 * 3.0).collect();
    stops.extend([FORK + OPEN * 0.25, FORK + OPEN * 0.5, FORK + OPEN * 0.75, end]);
    for (i, p) in stops.windows(2).enumerate() {
        // The bank goes down to the inside, and it stands on that.
        let ends = [p[0], p[1]].map(|s| { let (s, x, _, thick) = line(s); (s, x, ROAD.floor(x, s), thick) });
        barrier(&mut m, ROAD, 1.0, HIGH, ends, WALL[i / 2 % 2]);
    }
    let left = hill::arrows(false, WALL[1], 0x6E8A92);
    for i in 0..5 {
        let s = NARROWS + 14.0 + i as f32 * 15.0;
        let x = line(s).1 + 2.2;
        m.add(&left, Transform::from_translation(at(ROAD, x, ROAD.floor(x, s), s)).with_rotation(facing(ROAD, s, -0.3)));
    }
    across(&mut m, (-HALF_ROAD, HALF_ROAD), LAP - BEHIND - 6.0, true);
    m
}

/// What closes the way through the middle on the oval alone.
fn shut() -> Shape {
    let mut m = Shape::new();
    for (t, ahead) in [(3.0, false), (LONG - 3.0, true)] {
        across(&mut m, (-HALF, HALF), SHORT + FORK + t, ahead);
    }
    m
}

/// What one passes under at the end of every lap of the Short Game: as wide as the way there, and without lamps.
fn gate() -> Shape {
    let mut m = Shape::new();
    let side = HALF + 1.1;
    for x in [-side, side] {
        m.cube(Vec3::new(x, 3.2, 0.0), Vec3::new(0.5, 7.0, 0.5), WALL[1]);
    }
    m.cube(Vec3::new(0.0, 6.3, 0.0), Vec3::new(2.0 * side + 0.9, 0.7, 0.55), WALL[1]);
    m.cube(Vec3::new(0.0, 5.2, 0.0), Vec3::new(BOARD, 1.5, 0.28), WALL[0]);
    m
}

const BOARD: f32 = 9.0;

fn gate_words(says: &str) -> Shape {
    let mut letters = Shape::new();
    crate::lettering::letters_in(&mut letters, crate::signs::Face::Slab, says, 0.95, WALL[1]);
    let mut m = Shape::new();
    for (z, turn) in [(0.17, 0.0), (-0.17, std::f32::consts::PI)] {
        m.add(&letters, Transform::from_xyz(0.0, 5.2, z).with_rotation(Quat::from_rotation_y(turn)));
    }
    m
}

/// The short way with its jumps, from `from` to `to` meters after the fork.
fn short(way: Road, from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    let steps = ((to - from) / FINE).round() as usize;
    let edge = HALF + UNDER;
    let floor = |x: f32, s: f32| ROAD.floor(x, s);
    for i in 0..steps {
        let t = |i: usize| from + (to - from) * i as f32 / steps as f32;
        let (a, b) = (SHORT + FORK + t(i), SHORT + FORK + t(i + 1));
        // The packed part, and finer where the bank is.
        let across = |s: f32| {
            let (left, right) = packed(ROAD, s);
            let right = right.min(edge - 0.1);
            [-edge, left, left + (right - left) * 0.25, left + (right - left) * 0.5, left + (right - left) * 0.75, right, edge]
        };
        let (xs_a, xs_b) = (across(a), across(b));
        let tone = (t(i) / 2.0) as usize % 2;
        // The flat tops of both big jumps are divots: the grass is still on them, except where everybody rides.
        let sods = [(1, 2), (10, 11)].map(|(from, to)| (KNOTS[from].0 - 0.5, KNOTS[to].0 + 0.5));
        let sod = sods.into_iter().find(|(from, to)| t(i) >= *from && t(i + 1) <= *to);
        for k in 0..6 {
            let p = |x: f32, s: f32| at(ROAD, x, floor(x, s), s);
            let color = if (1..5).contains(&k) { PACKED[tone] } else if sod.is_some() { LAWN[1] } else { LOOSE[tone] };
            m.quad(p(xs_a[k], a), p(xs_a[k + 1], a), p(xs_b[k + 1], b), p(xs_b[k], b), color);
        }
        let color = WALL[(t(i) / 4.0) as usize % 2];
        barrier(&mut m, ROAD, -1.0, EDGE, [a, b].map(|s| (s, HALF, floor(-HALF, s), THICK)), color);
        for side in [-1.0, 1.0] {
            let ends = [a, b].map(|s| (s, floor(side * HALF, s)));
            if ends[0].1.max(ends[1].1) > 0.05 {
                // It hangs over less and less toward both of its ends.
                let hangs = sod.map(|(from, to)| [t(i), t(i + 1)].map(|t| ((t - from).min(to - t) / 4.0).clamp(0.0, 1.0)));
                downs::bank(&mut m, side, ends, hangs, tone);
            }
        }
        // On the right there is none before the two ways part, or the one of the oval is closed there.
        if way == ROAD || t(i) >= OPEN - 0.01 && t(i + 1) <= LONG - OPEN + 0.01 {
            let thin = |t: f32| if (OPEN + 16.0..=LONG - OPEN - 16.0).contains(&t) { THICK } else { THIN };
            barrier(&mut m, ROAD, 1.0, EDGE, [(a, HALF, floor(HALF, a), thin(t(i))), (b, HALF, floor(HALF, b), thin(t(i + 1)))], color);
        }
    }
    for (t, ahead) in [(OPEN, false), (LONG - OPEN, true)] {
        if way == Road::ShortGame && (from..to).contains(&t) {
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

/// What a wheel throws up there: the dust, and the clods in it.
pub fn flies(road: Road, x: f32, s: f32) -> (Rgb, Rgb) {
    match road {
        Road::BunkerHill if road.ground(x, s) == sim::Ground::Sand => hill::FLIES[1],
        Road::BunkerHill => hill::FLIES[0],
        _ => downs::FLIES,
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
    lay(ROAD)
}

pub fn build_short() -> Vec<Piece> {
    lay(Road::ShortGame)
}

fn lay(way: Road) -> Vec<Piece> {
    let closes: fn() -> Shape = if way == ROAD { shut } else { detour };
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![Box::new(closes), Box::new(downs::field), Box::new(move || downs::signs(way)), Box::new(downs::club), Box::new(downs::stand), Box::new(downs::masts), Box::new(downs::park)];
    for i in 0..(LAP / PIECE) as usize {
        jobs.push(Box::new(move || road(way, i as f32 * PIECE)));
    }
    // Its middle part in even steps from where the barrier between the two begins to where it ends.
    let middle = (LONG - 2.0 * OPEN) / 5.0;
    let parts = (0..5).map(|i| (OPEN + i as f32 * middle, OPEN + (i + 1) as f32 * middle));
    for (from, to) in [(0.0, OPEN), (LONG - OPEN, LONG)].into_iter().chain(parts) {
        jobs.push(Box::new(move || short(way, from, to)));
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

/// Over the middle of a road.
fn stands((road, s): (Road, f32)) -> Transform {
    Transform::from_translation(at(road, 0.0, 0.0, s)).with_rotation(facing(road, s, 0.0))
}

/// Both words for an arch, of which one is there at a time: the second on the last lap.
fn speaks(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: scene::Ground, place: (Road, f32), says: [&str; 2], words: fn(&str) -> Shape) {
    for (says, last) in says.into_iter().zip([false, true]) {
        commands.spawn((tag.clone(), Says(last), Mesh3d(meshes.add(words(says).build())), MeshMaterial3d(ink.clone()), stands(place), Visibility::Hidden));
    }
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: scene::Ground) {
    speaks(commands, meshes, ink, tag, (ROAD, 0.0), ["START", "FINISH"], scene::race_words);
}

/// The start is on the oval, and every lap ends beside it, under a gate of its own.
pub fn liven_short(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: scene::Ground) {
    let way = (ROAD, SHORT + FORK + LINE);
    commands.spawn((tag.clone(), Mesh3d(meshes.add(scene::race_words("START").build())), MeshMaterial3d(ink.clone()), stands((ROAD, 0.0))));
    commands.spawn((tag.clone(), Mesh3d(meshes.add(gate().build())), MeshMaterial3d(ink.clone()), stands(way)));
    speaks(commands, meshes, ink, tag, way, ["KEEP GOING", "FINISH"], gate_words);
}

pub fn say(game: Res<Game>, mut words: Query<(&Says, &mut Visibility)>) {
    let w = &game.world;
    let last = w.road.round().is_some_and(|long| w.road.progress(w.car.s) > sim::COURSE_LENGTH - long + READ);
    for (says, mut v) in &mut words {
        v.set_if_neq(if says.0 == last { Visibility::Inherited } else { Visibility::Hidden });
    }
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
