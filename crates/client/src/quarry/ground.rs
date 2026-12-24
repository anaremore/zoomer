//! The rock itself: ledges, the haul road, terraces between one round of the road and the next, and the pond.

use bevy::prelude::*;
use sim::{HALF_ROAD, quarry::{self, Below, EDGE, JUMPS, Jump, SIDE, floor}};

use super::{BOTTOM, CREAM, ORANGE, PAINT, RED, ROAD, rand, v};
use crate::{
    art::{Rgb, Shape, build_all},
    courses::Piece,
    track::{at, heading},
};

/// Layers of stone, from the top down. Every ledge cuts through the same ones.
const LAYERS: [Rgb; 4] = [0xE9BE7E, 0xF0D29C, 0xDDA765, 0xEBC78D];
/// The lighter top of each.
const CAPS: [Rgb; 4] = [0xF5D9A4, 0xFAE8C2, 0xEBC083, 0xF5DDAF];
const BENCH: Rgb = 0xF8E8C4;
const DECK: Rgb = 0xE6CC9C;
const WORN: Rgb = 0xDABB85;
const VERGE: Rgb = 0xD8B87F;
const HAUL: Rgb = 0xCFA064;
const HAUL_WORN: Rgb = 0xBF8E55;
const RAMP: Rgb = 0xF7EBCF;
const PIT: Rgb = 0xD9B377;
const FIELD: [Rgb; 2] = [0xC8BE74, 0xB9B467];
const SAND: Rgb = 0xF6E4B4;
const POND: [Rgb; 3] = [0x7FE3D2, 0x3CC7BC, 0x1FA7A9];

/// Meters from one layer to the next.
const LAYER: f32 = 12.0;
/// Where the rock begins on both sides of the road.
pub(super) const LEFT: f32 = -HALF_ROAD - 0.6;
const RIGHT: f32 = EDGE + 0.6;
const FIRST: f32 = -700.0;
/// Here the last straight reaches the rock under the third round.
const LAST: f32 = 3095.0;

/// Distances at which the road is cut into pieces: often on ramps, exactly at every edge.
fn cuts(from: f32, to: f32) -> Vec<f32> {
    let mut all = vec![from, to];
    let mut s = (from / 5.0).ceil() * 5.0;
    while s < to {
        all.push(s);
        s += 5.0;
    }
    for j in &JUMPS {
        let ramp = (1..12).map(|i| j.lip - j.ramp + j.ramp * i as f32 / 12.0);
        all.extend(ramp.chain([j.from, j.lip - j.ramp, j.lip, j.land]).filter(|s| (from..to).contains(s)));
    }
    all.sort_by(f32::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    all
}

/// Strips along the road between two cuts: `x` from left to right, at the height of the ground plus `y`.
struct Way<'a> {
    m: &'a mut Shape,
    a: f32,
    b: f32,
}

impl Way<'_> {
    fn strip(&mut self, x: (f32, f32), y: f32, color: Rgb) {
        // Just inside, as the ground ends at the cuts.
        let p = |x: f32, s: f32, look: f32| at(ROAD, x, floor(x.min(SIDE - 0.01).max(-HALF_ROAD) + if x > SIDE { 99.0 } else { 0.0 }, look) + y, s);
        let (a, b) = (after(self.a), before(self.b));
        self.m.quad(p(x.0, self.a, a), p(x.1, self.a, a), p(x.1, self.b, b), p(x.0, self.b, b), color);
    }

    /// The same on the haul road.
    fn low(&mut self, x: (f32, f32), y: f32, color: Rgb) {
        let p = |x: f32, s: f32| at(ROAD, x, y, s);
        self.m.quad(p(x.0, self.a), p(x.1, self.a), p(x.1, self.b), p(x.0, self.b), color);
    }
}

/// Whether the ground ends there.
fn breaks(s: f32) -> bool {
    JUMPS.iter().any(|j| (j.lip - s).abs() < 0.05 || (j.land - s).abs() < 0.05)
}

/// Where to ask for the height just after a cut, and just before one.
fn after(s: f32) -> f32 {
    if breaks(s) { s + 0.01 } else { s }
}

fn before(s: f32) -> f32 {
    if breaks(s) { s - 0.01 } else { s }
}

fn jump_at(s: f32) -> Option<&'static Jump> {
    quarry::jump_at(s)
}

fn road(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    let cuts = cuts(from, to);
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mid = (a + b) / 2.0;
        let jump = jump_at(mid);
        let gap = jump.filter(|j| mid > j.lip);
        let mut way = Way { m: &mut m, a, b };
        // The haul road, with two lanes worn into it.
        for (x, color) in [
            ((SIDE, 14.6), HAUL), ((14.6, 15.6), HAUL_WORN), ((15.6, 17.0), HAUL), ((17.0, 18.0), HAUL_WORN), ((18.0, 20.3), HAUL),
            ((20.3, 21.3), HAUL_WORN), ((21.3, 22.7), HAUL), ((22.7, 23.7), HAUL_WORN), ((23.7, RIGHT), HAUL),
        ] {
            way.low(x, 0.0, color);
        }
        match gap {
            // Down there it is all broken stone.
            Some(_) => way.low((LEFT, SIDE), 0.0, PIT),
            None => {
                let ramp = jump.filter(|j| mid > j.lip - j.ramp);
                let deck = if ramp.is_some() { RAMP } else { DECK };
                let worn = if ramp.is_some() { RAMP } else { WORN };
                way.strip((LEFT, -11.3), 0.0, VERGE);
                way.strip((-11.3, -10.9), 0.0, CREAM);
                for x in [(-10.9, -9.3), (-9.3, -7.4), (-7.4, -5.0), (-5.0, -4.25), (-4.25, -3.5), (-3.5, -2.75), (-2.75, -2.0), (-2.0, 1.0)] {
                    way.strip(x, 0.0, if x.0 == -9.3 { worn } else { deck });
                }
                for (x, color) in [((1.0, 2.7), worn), ((2.7, 4.7), deck), ((4.7, 6.4), worn), ((6.4, 12.3), deck), ((12.3, SIDE), CREAM)] {
                    way.strip(x, 0.0, color);
                }
            }
        }
        // The face of the ledge above the haul road.
        let (ha, hb) = (floor(SIDE - 0.01, after(a)), floor(SIDE - 0.01, before(b)));
        if gap.is_none() && ha.max(hb) > 0.01 {
            face(&mut m, (SIDE, a, ha), (SIDE, b, hb));
        }
        // Blocks along both edges. They are easy to see, and show how fast one goes.
        let block = (mid / 5.0).floor() as i32;
        let bend = ROAD.curvature(mid).abs() > 0.004;
        let color = match block.rem_euclid(2) {
            0 => CREAM,
            // And where it goes up a ramp soon.
            _ if bend || JUMPS.iter().any(|j| (j.lip - 130.0..j.lip).contains(&mid)) => ORANGE,
            _ => 0xE9C78E,
        };
        for (x, side) in [(-HALF_ROAD - 0.05, -1.0), (EDGE + 0.05, 1.0)] {
            let up = |s: f32| if side < 0.0 { floor(-HALF_ROAD + 0.01, s) } else { 0.0 };
            let (ya, yb) = (up(after(a)), up(before(b)));
            let p = |out: f32, y: f32, s: f32, base: f32| at(ROAD, x + side * out, base + y, s);
            let (inner, outer) = ([p(0.0, 0.0, a, ya), p(0.0, 0.0, b, yb), p(0.08, 0.8, b, yb), p(0.08, 0.8, a, ya)], [p(0.5, 0.8, a, ya), p(0.5, 0.8, b, yb)]);
            let back = [p(0.55, -0.5, a, ya), p(0.55, -0.5, b, yb)];
            if side < 0.0 {
                m.quad(inner[0], inner[1], inner[2], inner[3], color);
                m.quad(inner[3], inner[2], outer[1], outer[0], CREAM);
                m.quad(outer[0], outer[1], back[1], back[0], color);
            } else {
                m.quad(inner[1], inner[0], inner[3], inner[2], color);
                m.quad(inner[2], inner[3], outer[0], outer[1], CREAM);
                m.quad(outer[1], outer[0], back[0], back[1], color);
            }
        }
    }
    for j in JUMPS.iter().filter(|j| (from..to).contains(&j.lip)) {
        lip(&mut m, j);
        paint(&mut m, j);
    }
    m
}

/// A cut through the layers, from one end of an edge to the other as seen from outside: across, along, and how high.
fn face(m: &mut Shape, (xa, a, ha): (f32, f32, f32), (xb, b, hb): (f32, f32, f32)) {
    let (ea, eb) = (ROAD.elevation(a), ROAD.elevation(b));
    let (top, low) = ((ea + ha).max(eb + hb), ea.min(eb));
    let mut layer = (-top / LAYER).floor() as i32;
    loop {
        let from = -layer as f32 * LAYER;
        for (high, deep, color) in [(from, from - 3.0, CAPS[layer.rem_euclid(4) as usize]), (from - 3.0, from - LAYER, LAYERS[layer.rem_euclid(4) as usize])] {
            let cut = |y: f32, e: f32, h: f32| (y - e).clamp(0.0, h.max(0.0));
            let (al, ah, bl, bh) = (cut(deep, ea, ha), cut(high, ea, ha), cut(deep, eb, hb), cut(high, eb, hb));
            if ah - al > 0.001 || bh - bl > 0.001 {
                m.quad(at(ROAD, xa, al, a), at(ROAD, xb, bl, b), at(ROAD, xb, bh, b), at(ROAD, xa, ah, a), color);
            }
        }
        if from - LAYER < low {
            break;
        }
        layer += 1;
    }
}

/// The front of a ledge.
fn lip(m: &mut Shape, j: &Jump) {
    let xs = [-HALF_ROAD, -9.0, -5.0, -4.25, -3.5, -2.75, -2.0, 3.0, 8.0, SIDE - 0.01];
    for w in xs.windows(2) {
        // Seen from the far side, right is left.
        face(m, (w[1], j.lip, floor(w[1], j.lip)), (w[0], j.lip, floor(w[0], j.lip)));
    }
}

/// Arrows up the ramp, an edge one can see, and where it is good to land.
fn paint(m: &mut Shape, j: &Jump) {
    let mut chevron = |x: f32, wide: f32, s: f32, color: Rgb| {
        for side in [-1.0f32, 1.0] {
            let parts = 3;
            for i in 0..parts {
                let t = |i: usize| i as f32 / parts as f32;
                let p = |t: f32, back: f32| {
                    let (x, s) = (x + side * wide * t, s - wide * 0.75 * t - back);
                    at(ROAD, x, floor(x, s) + PAINT, s)
                };
                let (a, b) = (t(i), t(i + 1));
                if side < 0.0 {
                    m.quad(p(b, 1.5), p(a, 1.5), p(a, 0.0), p(b, 0.0), color);
                } else {
                    m.quad(p(a, 1.5), p(b, 1.5), p(b, 0.0), p(a, 0.0), color);
                }
            }
        }
    };
    let (steep, usual) = if j.dare { (Some(-8.6), 4.5) } else { (None, 1.0) };
    for i in 0..6 {
        let s = j.lip - 2.0 - i as f32 * 7.0;
        chevron(usual, 3.0, s, ORANGE);
        if let Some(x) = steep {
            chevron(x, 1.9, s, RED);
        }
    }
    let xs = [-HALF_ROAD, -9.0, -5.0, -4.25, -3.5, -2.75, -2.0, 3.0, 8.0, SIDE - 0.02];
    for (i, w) in xs.windows(2).enumerate() {
        let p = |x: f32, s: f32| at(ROAD, x, floor(x, s) + PAINT, s);
        let red = j.dare && i < 5;
        m.quad(p(w[0], j.lip - 0.9), p(w[1], j.lip - 0.9), p(w[1], j.lip), p(w[0], j.lip), if red { RED } else { ORANGE });
    }
    // Bars across the far side.
    for i in 0..12 {
        let (a, b) = (-HALF_ROAD + 2.0 + i as f32 * 1.9, -HALF_ROAD + 2.95 + i as f32 * 1.9);
        let p = |x: f32, s: f32| at(ROAD, x, PAINT, s);
        m.quad(p(a, j.land + 0.6), p(b, j.land + 0.6), p(b, j.land + 5.0), p(a, j.land + 5.0), CREAM);
    }
}

// ---------------------------------------------------------------- Terraces

/// One cut through the rock beside the road: from its foot to its top.
#[derive(Clone, Copy)]
struct Cut {
    foot: Vec3,
    top: Vec3,
    /// Nothing is drawn below this, where a ledge stands in front of it.
    over: f32,
    /// Layers are a little higher or lower here than elsewhere.
    shift: f32,
    seed: i32,
}

const STEPS: usize = 14;

impl Cut {
    /// Along the ground, three points to a layer: the foot of its face, near its top, and its edge.
    fn line(&self) -> Vec<(Vec3, usize)> {
        let (low, high) = (self.foot.y, self.top.y);
        let flat = (self.top - self.foot).with_y(0.0);
        let long = flat.length().max(0.01);
        let place = |out: f32, y: f32| (self.foot + flat * (out / long).clamp(0.0, 1.0)).with_y(y.max(self.over));
        let mut line = vec![(self.foot.with_y(low.max(self.over)), 0)];
        let mut out = 0.0;
        for k in (0..STEPS).rev() {
            let level = |k: f32| (self.shift - k * LAYER).clamp(low, high);
            let (from, to) = (level(k as f32 + 1.0), level(k as f32));
            let cap = (self.shift - k as f32 * LAYER - 3.0).clamp(from, to);
            // Stone comes off in blocks, so the edges jump back and forth.
            let rough = if to < high && to > low { rand(self.seed, k as i32 * 3 + 1) * 2.6 } else { 0.0 };
            line.push((place(out + (cap - from) * 0.1, cap), k * 2));
            line.push((place(out + (to - from) * 0.1, to), k * 2 + 1));
            let share = if high - low > 0.1 { (to - low) / (high - low) } else { 1.0 };
            out = if to >= high { long } else { (long * share - rough).max(out + (to - from) * 0.1) };
            line.push((place(out, to), 100));
        }
        line
    }
}

fn terraces(m: &mut Shape, cuts: &[Cut]) {
    for w in cuts.windows(2) {
        let (a, b) = (w[0].line(), w[1].line());
        let inward = ((w[0].foot - w[0].top) + (w[1].foot - w[1].top)).with_y(0.0).normalize_or_zero();
        for i in 1..a.len() {
            let q = [a[i - 1].0, b[i - 1].0, b[i].0, a[i].0];
            let way = (q[2] - q[0]).cross(q[3] - q[1]);
            if way.length_squared() < 1e-3 {
                continue;
            }
            let k = a[i].1;
            let color = if k == 100 { BENCH } else if k % 2 == 0 { LAYERS[k / 2 % 4] } else { CAPS[k / 2 % 4] };
            if way.dot(Vec3::Y * 0.6 + inward) > 0.0 {
                m.quad(q[0], q[1], q[2], q[3], color);
            } else {
                m.quad(q[1], q[0], q[3], q[2], color);
            }
        }
    }
}

/// The right side of the first rounds, which look down on the next ones.
struct Above(Vec<(Vec3, f32)>);

impl Above {
    fn new() -> Self {
        Self((-140..=296).map(|i| i as f32 * 5.0).map(|s| (at(ROAD, RIGHT, 0.0, s), s)).collect())
    }

    /// The first of it that is met from there in this direction, and how far away.
    fn meet(&self, from: Vec3, way: Vec3, s: f32) -> Option<(f32, f32)> {
        let hits = self.0.windows(2).filter(|w| w[1].1 < s - 300.0).filter_map(|w| {
            let (a, d) = ((w[0].0 - from).xz(), (w[1].0 - w[0].0).xz());
            let across = way.xz().perp_dot(d);
            if across.abs() < 1e-5 {
                return None;
            }
            let (t, u) = (a.perp_dot(d) / across, a.perp_dot(way.xz()) / across);
            (t > 0.1 && (-0.001..1.001).contains(&u)).then(|| (t, w[0].0.y + (w[1].0.y - w[0].0.y) * u))
        });
        hits.min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// The rock on the left at a distance along the road, and how far the fields above it go.
fn rise(above: &Above, s: f32) -> (Cut, Vec3) {
    let foot = at(ROAD, LEFT, 0.0, s);
    let h = heading(ROAD, s);
    let way = v(-h.cos(), 0.0, -h.sin());
    let met = above.meet(foot, way, s);
    let usual = 6.0 - foot.y * 0.55;
    let (far, top) = match met {
        Some((far, y)) if far < usual + 40.0 => (far, y),
        _ => (usual, 0.0),
    };
    let top = foot + way * far + Vec3::Y * (top - foot.y);
    let field = foot + way * met.map_or(700.0, |m| m.0.min(700.0)).max(far) + Vec3::Y * (top.y - foot.y);
    let over = ROAD.elevation(s) + floor(-HALF_ROAD + 0.01, s - 0.01);
    (Cut { foot, top, over, shift: 0.0, seed: (s / 15.0).floor() as i32 }, field)
}

/// For whatever stands on the rock.
pub(super) struct Ledges(Above);

impl Ledges {
    pub(super) fn new() -> Self {
        Self(Above::new())
    }

    /// Those on the left there, from the lowest one up: the edge that one sees from the road, and the foot of the rock behind.
    pub(super) fn left(&self, s: f32) -> Vec<(Vec3, Vec3)> {
        let (cut, _) = rise(&self.0, s);
        let line = cut.line();
        let flat = line.windows(2).filter(|w| w[1].1 == 100 && w[0].0.y > cut.over + 2.0 && w[0].0.distance(w[1].0) > 1.0);
        flat.map(|w| (w[0].0, w[1].0)).collect()
    }
}

/// To the left of the road: up to the round above it, or to the fields around the quarry.
fn outside(above: &Above, from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    let mut lines: Vec<(Cut, Vec3)> = Vec::new();
    for s in cuts(from, to) {
        let (rock, field) = rise(above, s);
        let deep = |s: f32| ROAD.elevation(s) + floor(-HALF_ROAD + 0.01, s);
        let cut = |over: f32| Cut { over, ..rock };
        lines.push((rock, field));
        if JUMPS.iter().any(|j| (j.lip - s).abs() < 0.05) {
            lines.push((cut(deep(s + 0.01)), field));
        }
    }
    let rock: Vec<Cut> = lines.iter().map(|l| l.0).collect();
    terraces(&mut m, &rock);
    for (i, w) in lines.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        if a.1.distance(a.0.top) > 0.5 || b.1.distance(b.0.top) > 0.5 {
            m.quad(a.0.top, b.0.top, b.1, a.1, FIELD[i / 12 % 2]);
        }
    }
    m
}

/// How far the rock reaches from the right side of the road into the pit.
fn reach(s: f32) -> f32 {
    let deep = ROAD.elevation(s) - BOTTOM;
    // The last straight runs right under the third round, so there the wall is steep.
    let t = ((s - 1545.0) / 90.0).clamp(0.0, 1.0);
    let wide = (7.0 + deep * 0.62).min(48.0);
    12.0 + (wide - 12.0) * t * t * (3.0 - 2.0 * t)
}

/// To the right of the road: down to the bottom of the pit.
fn inside(from: f32, to: f32) -> Shape {
    let mut m = Shape::new();
    let rock: Vec<Cut> = cuts(from, to)
        .into_iter()
        .map(|s| {
            let top = at(ROAD, RIGHT, 0.0, s);
            let h = heading(ROAD, s);
            let foot = (top + v(h.cos(), 0.0, h.sin()) * reach(s)).with_y(BOTTOM);
            // Not at the heights of the terraces across, some of which it runs into.
            Cut { foot, top, over: f32::MIN, shift: -5.0, seed: 7000 + (s / 15.0).floor() as i32 }
        })
        .collect();
    terraces(&mut m, &rock);
    m
}

/// The bottom of the pit, with the big pond in it.
fn bottom() -> Shape {
    let mut m = Shape::new();
    let y = BOTTOM - 0.3;
    m.floor((85.0, 480.0), (-255.0, 245.0), y, PIT);
    let ring = |grow: f32, y: f32| -> Vec<Vec3> {
        (0..56)
            .map(|i| {
                let a = i as f32 / 56.0 * std::f32::consts::TAU;
                // A rounded box rather than an ellipse, with a few bays.
                let (sin, cos) = a.sin_cos();
                let box_ = (cos.abs().powf(2.6) + sin.abs().powf(2.6)).powf(-1.0 / 2.6);
                let wave = 1.0 + 0.06 * (a * 3.0 + 0.7).sin() + 0.035 * (a * 7.0).sin();
                v(282.0 + cos * box_ * wave * (102.0 + grow), y, 8.0 - sin * box_ * wave * (168.0 + grow))
            })
            .collect()
    };
    let mut disc = |grow: f32, up: f32, color: Rgb, water: bool| {
        let ring = ring(grow, y + up);
        if water {
            m.sea();
        }
        for i in 0..ring.len() {
            m.tri(v(282.0, y + up, 8.0), ring[i], ring[(i + 1) % ring.len()], color);
        }
        m.lit();
    };
    disc(9.0, 0.25, SAND, false);
    disc(0.0, 0.5, POND[0], false);
    disc(-9.0, 0.75, POND[1], true);
    disc(-34.0, 1.0, POND[2], true);
    m
}

/// Flat land all around, as far as one sees.
fn country() -> Shape {
    let mut m = Shape::new();
    let (x, z, far) = ((-560.0, 1040.0), (-900.0, 880.0), 4200.0);
    for (x, z, color) in [
        ((-far, x.0), (-far, far), FIELD[1]),
        ((x.1, far), (-far, far), FIELD[1]),
        ((x.0, x.1), (-far, z.0), FIELD[0]),
        ((x.0, x.1), (z.1, far), FIELD[0]),
    ] {
        m.floor(x, z, -2.0, color);
    }
    m
}

/// Water that comes down in steps, right under the last jump.
fn pools(m: &mut Shape) {
    for j in JUMPS.iter().filter(|j| j.below == Below::Pond) {
        let long = 6.3;
        let count = ((j.land - j.lip) / long).round() as i32;
        let long = (j.land - j.lip) / count as f32;
        for i in 0..count {
            let (a, b) = (j.lip + i as f32 * long, j.lip + (i + 1) as f32 * long);
            // As high as the ground in its middle.
            let y = ROAD.elevation((a + b) / 2.0) + 0.42;
            let parts = 9;
            // Its lower edge bulges down the course.
            let edge = |k: i32, s: f32| {
                let x = -HALF_ROAD + (SIDE + HALF_ROAD - 0.4) * k as f32 / parts as f32;
                (x, s + 1.5 * (x * 0.55 + i as f32 * 2.1).sin() - 0.6)
            };
            let p = |(x, s): (f32, f32), y: f32| at(ROAD, x, 0.0, s.min(j.land)).with_y(y);
            for k in 0..parts {
                let start = |k: i32| if i == 0 { (edge(k, a).0, a) } else { edge(k, a) };
                let (a0, a1, b0, b1) = (start(k), start(k + 1), edge(k, b), edge(k + 1, b));
                let back = |(x, s): (f32, f32)| (x, s - 0.5);
                m.sea();
                m.quad(p(a0, y), p(a1, y), p(back(b1), y), p(back(b0), y), POND[(i % 2) as usize]);
                m.lit();
                m.quad(p(back(b0), y + 0.05), p(back(b1), y + 0.05), p(b1, y + 0.05), p(b0, y + 0.05), CREAM);
                m.quad(p(b1, y - 1.3), p(b0, y - 1.3), p(b0, y + 0.05), p(b1, y + 0.05), SAND);
            }
        }
    }
}

pub fn build() -> Vec<Piece> {
    let above = &Above::new();
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = Vec::new();
    let pieces = |from: f32, to: f32, long: f32| {
        let count = ((to - from) / long).ceil() as i32;
        (0..count).map(move |i| (from + i as f32 * long, (from + (i + 1) as f32 * long).min(to)))
    };
    for (a, b) in pieces(FIRST, 3300.0, 100.0) {
        jobs.push(Box::new(move || road(a, b)));
    }
    let above = above.0.clone();
    for (a, b) in pieces(FIRST, LAST, 150.0) {
        let above = Above(above.clone());
        jobs.push(Box::new(move || outside(&above, a, b)));
    }
    for (a, b) in pieces(1395.0, LAST + 5.0, 150.0) {
        jobs.push(Box::new(move || inside(a, b)));
    }
    jobs.push(Box::new(bottom));
    jobs.push(Box::new(country));
    jobs.push(Box::new(|| {
        let mut m = Shape::new();
        pools(&mut m);
        m
    }));
    build_all(jobs).into_iter().filter(|m| !m.is_empty()).map(Piece::from).collect()
}
