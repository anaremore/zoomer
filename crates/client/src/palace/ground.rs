//! The holes themselves: felt, walls, steps, pits and cups. All of it is worked out from
//! `sim::putt::Hole`, so whatever is changed there looks right here by itself.

use sim::putt::{Area, CUP_DEPTH, CUP_RADIUS, Hole, PIT_DEPTH, Rise, Spot, WALL_HALF, Wall};

use super::*;
use crate::art::{Facet, linear};

/// Where the lawn is around the holes. A little lower, so that walls stand up from it.
pub const LAWN: f32 = -0.25;
/// Water in a pit is as high as the ball is when it is lost.
pub const WATER: f32 = -PIT_DEPTH / 2.0;
/// Faces on something round are about this long.
const FINE: f32 = 1.0;
/// Sides of a cup.
const ROUND: usize = 32;
/// How far apart two places are on both sides of an edge.
const NUDGE: f32 = 0.002;

const GRASS: [Rgb; 2] = [0x7FA655, 0x769E50];
const FIELD: [Rgb; 3] = [0x6C9450, 0x618A4C, 0x578048];

/// The rectangle that a piece of height is in, and whether it is anything but flat.
fn reach(rise: &Rise) -> (Area, bool) {
    match *rise {
        Rise::Slab { area, corners: [a, b, c, d] } => (area, (a + d - b - c).abs() > 1e-3),
        Rise::Cone { middle: (x, s), outer: r, .. } => (Area { x: (x - r, x + r), s: (s - r, s + r) }, true),
    }
}

/// Lines across and along the hole between which the felt is flat, or as good as flat.
struct Lines {
    x: Vec<f32>,
    s: Vec<f32>,
}

impl Lines {
    fn new(hole: &Hole) -> Self {
        let mut it = Self { x: vec![hole.across.0, hole.across.1], s: vec![hole.from, hole.to] };
        it.s.extend(hole.walls[..hole.outline].iter().map(|w| w.a.1));
        for rise in &hole.rises {
            let (area, curved) = reach(rise);
            it.add(area, curved);
        }
        hole.pits.iter().for_each(|p| it.add(*p, false));
        it.x.retain(|x| (hole.across.0..=hole.across.1).contains(x));
        it.s.retain(|s| (hole.from..=hole.to).contains(s));
        for all in [&mut it.x, &mut it.s] {
            all.sort_by(f32::total_cmp);
            all.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        }
        it
    }

    fn add(&mut self, area: Area, curved: bool) {
        for (all, (from, to)) in [(&mut self.x, area.x), (&mut self.s, area.s)] {
            let n = if curved { ((to - from) / FINE).ceil() as i32 } else { 1 };
            all.extend((0..=n).map(|i| from + (to - from) * i as f32 / n as f32));
        }
    }
}

/// Where the outline is between two distances along the road that have no corner in between:
/// pairs of a left and a right edge, each at the start and at the end.
fn spans(hole: &Hole, s: (f32, f32)) -> Vec<[(f32, f32); 2]> {
    let middle = (s.0 + s.1) / 2.0;
    let mut edges: Vec<(f32, f32)> = hole.walls[..hole.outline]
        .iter()
        .filter(|w| (w.a.1 > middle) != (w.b.1 > middle))
        .map(|w| {
            let x = |s: f32| w.a.0 + (s - w.a.1) / (w.b.1 - w.a.1) * (w.b.0 - w.a.0);
            (x(s.0), x(s.1))
        })
        .collect();
    edges.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
    edges.chunks_exact(2).map(|p| [p[0], p[1]]).collect()
}

/// The part of a flat piece where `x` is more than `at`, or less.
fn beside(face: &[Spot], at: f32, more: bool) -> Vec<Spot> {
    let away = |p: Spot| if more { p.0 - at } else { at - p.0 };
    let mut kept = Vec::with_capacity(6);
    for (i, &a) in face.iter().enumerate() {
        let b = face[(i + 1) % face.len()];
        let (da, db) = (away(a), away(b));
        if da >= 0.0 {
            kept.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            kept.push((at, a.1 + (b.1 - a.1) * da / (da - db)));
        }
    }
    kept
}

/// A place as seen from the piece around `middle`, which may end right there in a cliff.
fn within(p: Spot, middle: Spot) -> Spot {
    let (dx, ds) = (middle.0 - p.0, middle.1 - p.1);
    let share = NUDGE / dx.hypot(ds).max(NUDGE);
    (p.0 + dx * share, p.1 + ds * share)
}

/// Four corners in the order that makes them face `out`.
pub fn face(m: &mut Shape, q: [Vec3; 4], out: Vec3, color: Rgb) {
    if (q[1] - q[0]).cross(q[3] - q[0]).dot(out) + (q[2] - q[1]).cross(q[3] - q[1]).dot(out) > 0.0 {
        m.quad(q[0], q[1], q[2], q[3], color);
    } else {
        m.quad(q[3], q[2], q[1], q[0], color);
    }
}

/// The felt, with the faces of its steps.
pub fn felt(m: &mut Shape, hole: &Hole, style: &Style, paint: impl Fn(f32, f32) -> Rgb) {
    let lines = Lines::new(hole);
    for s in lines.s.windows(2) {
        for [left, right] in spans(hole, (s[0], s[1])) {
            let whole = [(left.0, s[0]), (right.0, s[0]), (right.1, s[1]), (left.1, s[1])];
            for x in lines.x.windows(2) {
                if x[1] <= left.0.min(left.1) || x[0] >= right.0.max(right.1) {
                    continue;
                }
                let piece = beside(&beside(&whole, x[0], true), x[1], false);
                if piece.len() >= 3 {
                    patch(m, hole, style, &piece, &paint);
                }
            }
        }
    }
}

fn patch(m: &mut Shape, hole: &Hole, style: &Style, piece: &[Spot], paint: &impl Fn(f32, f32) -> Rgb) {
    let n = piece.len() as f32;
    let middle = piece.iter().fold((0.0, 0.0), |sum, p| (sum.0 + p.0 / n, sum.1 + p.1 / n));
    let height = |p: Spot| {
        let (x, s) = within(p, middle);
        hole.floor(x, s)
    };
    let wet = hole.pits.iter().any(|p| p.has(middle.0, middle.1));
    if !wet {
        let color = linear(paint(middle.0, middle.1), Surface::Felt.number());
        let corner = |p: Spot| {
            let (x, s) = within(p, middle);
            let (across, along) = hole.slope(x, s);
            (at(p.0, hole.floor(x, s), p.1), v(-across, 1.0, along).normalize())
        };
        let mut faces: Vec<Facet> = Vec::new();
        for i in 1..piece.len() - 1 {
            let three = [corner(piece[0]), corner(piece[i]), corner(piece[i + 1])];
            faces.push(Facet { at: three.map(|c| c.0), normals: three.map(|c| c.1), colors: [color; 3] });
        }
        // A cone bends at its two circles, which hardly ever run along the edge of a piece.
        for rise in &hole.rises {
            let Rise::Cone { middle: (x, s), inner, outer, .. } = *rise else { continue };
            let out = v(middle.0 - x, 0.0, s - middle.1);
            for r in [inner, outer] {
                if (out.length() - r).abs() < FINE {
                    let normal = out.normalize_or(Vec3::X);
                    let (mut front, mut back) = (Vec::new(), Vec::new());
                    for f in &faces {
                        f.cut(normal, normal.dot(at(x, 0.0, s)) + r, &mut front, &mut back);
                    }
                    faces = [front, back].concat();
                    for f in &mut faces {
                        for p in &mut f.at {
                            p.y = height((p.x, -p.z));
                        }
                    }
                }
            }
        }
        // Around the cup.
        let cup = at(hole.cup.0, 0.0, hole.cup.1);
        let near = |f: &Facet| {
            let (low, high) = (f.at[0].min(f.at[1]).min(f.at[2]), f.at[0].max(f.at[1]).max(f.at[2]));
            let r = CUP_RADIUS;
            cup.x + r > low.x && cup.x - r < high.x && cup.z + r > low.z && cup.z - r < high.z
        };
        let (mut over, mut kept): (Vec<Facet>, Vec<Facet>) = faces.into_iter().partition(near);
        for k in 0..ROUND {
            let (sin, cos) = ((k as f32 + 0.5) / ROUND as f32 * TAU).sin_cos();
            let normal = v(cos, 0.0, sin);
            let mut inside = Vec::new();
            for f in &over {
                f.cut(normal, normal.dot(cup) + CUP_RADIUS, &mut kept, &mut inside);
            }
            over = inside;
        }
        kept.iter().for_each(|f| m.put(f));
    }
    // Where the next piece lies lower.
    for (i, &a) in piece.iter().enumerate() {
        let b = piece[(i + 1) % piece.len()];
        let (dx, ds) = (b.0 - a.0, b.1 - a.1);
        if (dx.abs() > 1e-3 && ds.abs() > 1e-3) || dx.hypot(ds) < 0.02 {
            continue;
        }
        let long = dx.hypot(ds);
        let out = (ds / long * NUDGE, -dx / long * NUDGE);
        let half = ((a.0 + b.0) / 2.0 + out.0, (a.1 + b.1) / 2.0 + out.1);
        if !hole.inside(half.0, half.1) {
            continue;
        }
        let beyond = |p: Spot| {
            let (x, s) = within(p, half);
            hole.floor(x + out.0, s + out.1)
        };
        let (high, low) = ((height(a), height(b)), (beyond(a), beyond(b)));
        if high.0 < low.0 + 0.01 && high.1 < low.1 + 0.01 {
            continue;
        }
        let out = v(out.0, 0.0, -out.1);
        let pool = low.0.min(low.1) < -PIT_DEPTH * 0.6;
        // A board along the edge, and below it the side of a pool, or painted wood.
        let lip = |h: f32, l: f32| (h - 0.28).max(l);
        face(m, [at(a.0, lip(high.0, low.0), a.1), at(b.0, lip(high.1, low.1), b.1), at(b.0, high.1, b.1), at(a.0, high.0, a.1)], out, style.cap);
        let under = (lip(high.0, low.0), lip(high.1, low.1));
        let boards = (long / if pool { 1.5 } else { 1.0 }).round().max(1.0) as i32;
        for k in 0..boards {
            let (t, u) = (k as f32 / boards as f32, (k + 1) as f32 / boards as f32);
            let p = |t: f32| (a.0 + dx * t, a.1 + ds * t);
            let y = |of: (f32, f32), t: f32| of.0 + (of.1 - of.0) * t;
            let color = if pool { [0x2F9FB5, 0x2A8FA8][k as usize % 2] } else { style.trim[k as usize % 2] };
            let (p, q) = (p(t), p(u));
            face(m, [at(p.0, y(low, t), p.1), at(q.0, y(low, u), q.1), at(q.0, y(under, u), q.1), at(p.0, y(under, t), p.1)], out, color);
        }
    }
}

/// Water in the pits, and what is under it.
pub fn water(m: &mut Shape, hole: &Hole) {
    for p in &hole.pits {
        m.lit().floor((p.x.0, p.x.1), (-p.s.1, -p.s.0), -PIT_DEPTH, 0x1C6F86);
        m.sea().floor((p.x.0, p.x.1), (-p.s.1, -p.s.0), WATER, 0x25B4C8).lit();
    }
}

/// How high the top of a wall is at `t`, 0..1 on the way along it. The walls that go round
/// stop everything, and are drawn over whatever is beside them.
fn top(hole: &Hole, wall: &Wall, closed: bool, t: f32) -> f32 {
    let (x, s) = (wall.a.0 + (wall.b.0 - wall.a.0) * t, wall.a.1 + (wall.b.1 - wall.a.1) * t);
    let floor = if closed {
        sides(wall, x, s).into_iter().map(|(x, s)| hole.floor(x, s)).fold(0.0, f32::max)
    } else {
        hole.floor(x, s)
    };
    floor + wall.height
}

/// Just off a wall, to both sides.
fn sides(wall: &Wall, x: f32, s: f32) -> [Spot; 2] {
    let (dx, ds) = (wall.b.0 - wall.a.0, wall.b.1 - wall.a.1);
    let far = (WALL_HALF + 0.02) / dx.hypot(ds);
    [(x + ds * far, s - dx * far), (x - ds * far, s + dx * far)]
}

/// All walls of a hole, in painted wood, or in plaster if they are as high as a house.
pub fn walls(m: &mut Shape, hole: &Hole, style: &Style) {
    let lines = Lines::new(hole);
    let level = hole.rises.is_empty() && hole.pits.is_empty();
    for (i, wall) in hole.walls.iter().enumerate() {
        let closed = i < hole.outline;
        let (dx, ds) = (wall.b.0 - wall.a.0, wall.b.1 - wall.a.1);
        let long = dx.hypot(ds);
        let house = wall.height > 2.0;
        // Cut into boards, and wherever the ground under it changes.
        let boards = if house { 1 } else { (long / 4.0).round().max(1.0) as i32 };
        let mut cuts: Vec<f32> = (0..=boards).map(|k| k as f32 / boards as f32).collect();
        if !level {
            cuts.extend(lines.x.iter().filter(|_| dx.abs() > 0.01).map(|x| (x - wall.a.0) / dx));
            cuts.extend(lines.s.iter().filter(|_| ds.abs() > 0.01).map(|s| (s - wall.a.1) / ds));
        }
        cuts.retain(|t| (0.0..=1.0).contains(t));
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() * long < 0.02);
        let (nx, ns) = (ds / long * WALL_HALF, -dx / long * WALL_HALF);
        for t in cuts.windows(2) {
            let nudge = (0.01 / long).min((t[1] - t[0]) / 3.0);
            let y = (top(hole, wall, closed, t[0] + nudge), top(hole, wall, closed, t[1] - nudge));
            let middle = (t[0] + t[1]) / 2.0;
            let deep = sides(wall, wall.a.0 + dx * middle, wall.a.1 + ds * middle).map(|(x, s)| hole.floor(x, s));
            let low = deep[0].min(deep[1]).min(LAWN) - 0.1;
            let p = |t: f32, side: f32, y: f32| at(wall.a.0 + dx * t + nx * side, y, wall.a.1 + ds * t + ns * side);
            let color = if house { style.house } else { style.trim[(middle * boards as f32) as usize % 2] };
            let cap = if house { 0.0 } else { 0.16 };
            for side in [-1.0, 1.0] {
                let out = v(nx, 0.0, -ns) * side;
                let (a, b) = ((y.0 - cap).max(low), (y.1 - cap).max(low));
                face(m, [p(t[0], side, low), p(t[1], side, low), p(t[1], side, b), p(t[0], side, a)], out, color);
                if cap > 0.0 {
                    face(m, [p(t[0], side, a), p(t[1], side, b), p(t[1], side, y.1), p(t[0], side, y.0)], out, style.cap);
                }
            }
            face(m, [p(t[0], -1.0, y.0), p(t[1], -1.0, y.1), p(t[1], 1.0, y.1), p(t[0], 1.0, y.0)], Vec3::Y, style.cap);
        }
        // They are round at the ends.
        for (t, p) in [(0.0, wall.a), (1.0, wall.b)] {
            let y = top(hole, wall, closed, t);
            let low = sides(wall, p.0, p.1).into_iter().map(|(x, s)| hole.floor(x, s)).fold(LAWN, f32::min) - 0.1;
            m.column(at(p.0, low, p.1), y - low + 0.01, (WALL_HALF, WALL_HALF), 10, if house { style.house } else { style.cap });
        }
    }
}

/// A flat ring around a place, a hand above whatever is there.
pub fn ring(m: &mut Shape, hole: &Hole, middle: Spot, r: (f32, f32), up: f32, sides: usize, color: impl Fn(usize) -> Option<Rgb>) {
    let p = |r: f32, k: usize| {
        let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
        let (x, s) = (middle.0 + cos * r, middle.1 + sin * r);
        // From just outside, or the rim of the cup would lie in it.
        at(x, hole.floor(x + cos * NUDGE, s + sin * NUDGE) + up, s)
    };
    for k in 0..sides {
        if let Some(color) = color(k) {
            face(m, [p(r.0, k), p(r.0, k + 1), p(r.1, k + 1), p(r.1, k)], Vec3::Y, color);
        }
    }
}

/// A flat rectangle on the felt.
pub fn mark(m: &mut Shape, hole: &Hole, x: (f32, f32), s: (f32, f32), up: f32, color: Rgb) {
    let y = |x: f32, s: f32| hole.floor(x, s) + up;
    let p = |x: f32, s: f32| at(x, y(x, s), s);
    m.quad(p(x.0, s.0), p(x.1, s.0), p(x.1, s.1), p(x.0, s.1), color);
}

/// The inside of the cup, with a white rim.
pub fn cup(m: &mut Shape, hole: &Hole) {
    let (x, s) = hole.cup;
    let rim = hole.floor(x, s);
    m.lit();
    ring(m, hole, hole.cup, (CUP_RADIUS - 0.04, CUP_RADIUS + 0.26), 0.03, ROUND, |_| Some(WHITE));
    m.indoors();
    for (high, low, color) in [(0.03, -0.45, WHITE), (-0.45, -1.2, 0x4C5A78), (-1.2, -CUP_DEPTH, 0x37405F)] {
        for k in 0..ROUND {
            let p = |k: usize, y: f32| {
                let (sin, cos) = (k as f32 / ROUND as f32 * TAU).sin_cos();
                at(x + cos * CUP_RADIUS, rim + y, s + sin * CUP_RADIUS)
            };
            let out = at(x, 0.0, s) - p(k, 0.0).with_y(0.0);
            face(m, [p(k, low), p(k + 1, low), p(k + 1, high), p(k, high)], out, color);
        }
    }
    m.column(at(x, rim - CUP_DEPTH - 0.1, s), 0.1, (CUP_RADIUS, CUP_RADIUS), ROUND, 0x232A47);
    m.lit();
}

/// How wide the mown lawn is to each side, and the fields after it: how far out, and how high.
const MOWN: f32 = 74.0;
const FIELDS: [(f32, f32); 5] = [(MOWN, LAWN), (104.0, 1.6), (150.0, 7.0), (230.0, 14.0), (460.0, 30.0)];

/// The lawn between two distances, with room for the holes in it.
pub fn lawn(m: &mut Shape, from: f32, to: f32, hole: Option<&Hole>) {
    let mut lines: Vec<f32> = vec![from, to];
    let mut s = (from / 8.0).ceil() * 8.0;
    while s < to {
        lines.push(s);
        s += 8.0;
    }
    if let Some(hole) = hole {
        lines.extend(hole.walls[..hole.outline].iter().map(|w| w.a.1));
    }
    lines.sort_by(f32::total_cmp);
    lines.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    m.lit();
    for s in lines.windows(2) {
        let color = GRASS[((s[0] + s[1]) / 16.0).rem_euclid(2.0) as usize];
        let taken = hole.map_or(Vec::new(), |h| spans(h, (s[0], s[1])));
        let mut left = (-MOWN, -MOWN);
        for right in taken.iter().map(Some).chain([None]) {
            let to = right.map_or((MOWN, MOWN), |r| r[0]);
            m.quad(at(left.0, LAWN, s[0]), at(to.0, LAWN, s[0]), at(to.1, LAWN, s[1]), at(left.1, LAWN, s[1]), color);
            left = right.map_or(left, |r| r[1]);
        }
    }
    for side in [-1.0, 1.0] {
        for (i, w) in FIELDS.windows(2).enumerate() {
            let ((a, low), (b, high)) = (w[0], w[1]);
            let q = [at(side * a, low, from), at(side * b, high, from), at(side * b, high, to), at(side * a, low, to)];
            face(m, q, Vec3::Y, FIELD[i % 3]);
        }
    }
}

/// How high it is next to the holes.
pub fn field(x: f32) -> f32 {
    let x = x.abs();
    let on = FIELDS.windows(2).find(|w| x < w[1].0);
    on.map_or(FIELDS[4].1, |w| w[0].1 + (w[1].1 - w[0].1) * ((x - w[0].0) / (w[1].0 - w[0].0)).max(0.0))
}
