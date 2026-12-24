//! The holes themselves: felt, walls, steps, pits and cups. All of it is worked out from
//! `sim::putt::Hole`, so whatever is changed there looks right here by itself.

use std::sync::OnceLock;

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
    // As high as in the pieces beside it, or there would be cracks between them, unless one ends in a step here.
    let height = |p: Spot| {
        let (x, s) = within(p, middle);
        let (here, inside) = (hole.floor(p.0, p.1), hole.floor(x, s));
        if (here - inside).abs() < 0.01 { here } else { inside }
    };
    let wet = hole.pits.iter().any(|p| p.has(middle.0, middle.1));
    if !wet {
        let color = linear(paint(middle.0, middle.1), Surface::Felt.number());
        let corner = |p: Spot| {
            let (x, s) = within(p, middle);
            let (across, along) = hole.slope(x, s);
            (at(p.0, height(p), p.1), v(-across, 1.0, along).normalize())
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

/// The felt of a hole as it is drawn, without its colors and the sides of its steps. Something round has flat faces,
/// so this is not quite as high as the rules say.
fn drawn(hole: &Hole) -> &'static [Facet] {
    static ALL: OnceLock<Vec<Vec<Facet>>> = OnceLock::new();
    let all = ALL.get_or_init(|| putt::holes().iter().map(|hole| {
        let mut m = Shape::new();
        felt(&mut m, hole, style(hole), |_, _| WHITE);
        m.take(|f| f.way().y > 0.1)
    }).collect());
    putt::holes().iter().position(|h| h.from == hole.from).map_or(&[], |i| &all[i])
}

/// A flat piece of paint on the felt with four corners, this far up. Where the felt bends, so does the paint: it is cut
/// out of the very faces that are drawn under it, or they would come through it.
pub fn lay(m: &mut Shape, hole: &Hole, q: [Spot; 4], up: f32, color: Rgb) {
    let raised = |(x, s): Spot| at(x, hole.floor(x, s) + up, s);
    lay_on(m, hole, q.map(raised), up, color);
}

/// The same for corners whose height is known.
fn lay_on(m: &mut Shape, hole: &Hole, q: [Vec3; 4], up: f32, color: Rgb) {
    if hole.rises.is_empty() {
        face(m, q, Vec3::Y, color);
        return;
    }
    let mut whole = Shape::new();
    face(&mut whole, q, Vec3::Y, color);
    let paint = linear(color, m.number());
    for mut three in whole.take(|_| true) {
        three.colors = [paint; 3];
        let [a, b, c] = three.at;
        let flat = (b - a).with_y(0.0).cross((c - a).with_y(0.0)).y;
        if flat < 1e-6 {
            continue;
        }
        let (low, high) = (a.min(b).min(c), a.max(b).max(c));
        let mut cut: Vec<Facet> = Vec::new();
        for f in drawn(hole) {
            let (l, h) = (f.at[0].min(f.at[1]).min(f.at[2]), f.at[0].max(f.at[1]).max(f.at[2]));
            if l.x >= high.x || h.x <= low.x || l.z >= high.z || h.z <= low.z {
                continue;
            }
            let mut inside = vec![*f];
            for (p, q) in [(a, b), (b, c), (c, a)] {
                let into = Vec3::Y.cross(q - p).normalize_or_zero();
                let (mut front, mut back) = (Vec::new(), Vec::new());
                inside.iter().for_each(|f| f.cut(into, into.dot(p), &mut front, &mut back));
                inside = front;
            }
            cut.extend(inside);
        }
        for f in &mut cut {
            f.at.iter_mut().for_each(|p| p.y += up);
            f.colors = [paint; 3];
        }
        // As it is where the felt is flat.
        let way = three.way();
        if cut.iter().flat_map(|f| f.at).all(|p| way.dot(p - a).abs() < 5e-4) {
            m.put(&three);
        } else {
            cut.iter().for_each(|f| m.put(f));
        }
    }
}

/// How high the felt is drawn at a place.
pub fn shown(hole: &Hole, x: f32, s: f32) -> f32 {
    let floor = hole.floor(x, s);
    if hole.rises.is_empty() {
        return floor;
    }
    let p = at(x, 0.0, s);
    let over = |f: &&Facet| (0..3).all(|k| (f.at[(k + 1) % 3] - f.at[k]).with_y(0.0).cross(p - f.at[k].with_y(0.0)).y >= -1e-5);
    let height = |f: &Facet| {
        let way = f.way();
        f.at[0].y - (way.x * (p.x - f.at[0].x) + way.z * (p.z - f.at[0].z)) / way.y
    };
    let near = |a: &f32, b: &f32| (a - floor).abs().total_cmp(&(b - floor).abs());
    drawn(hole).iter().filter(over).map(height).min_by(near).unwrap_or(floor)
}

/// How far a place is from the middle of a wall.
pub fn distance(w: &putt::Wall, p: Spot) -> f32 {
    let (dx, ds) = (w.b.0 - w.a.0, w.b.1 - w.a.1);
    let t = (((p.0 - w.a.0) * dx + (p.1 - w.a.1) * ds) / (dx * dx + ds * ds)).clamp(0.0, 1.0);
    (p.0 - w.a.0 - dx * t).hypot(p.1 - w.a.1 - ds * t)
}

/// Water that nobody takes for felt. One sees through it to the bottom: see `shows::pool`.
pub const DEEP: Rgb = 0x1D4A86;

/// Water in the pits, and what is under it.
pub fn water(m: &mut Shape, hole: &Hole) {
    for p in &hole.pits {
        m.lit().floor((p.x.0, p.x.1), (-p.s.1, -p.s.0), -PIT_DEPTH, 0x2F6F8E);
        // A few lines of light on it, and dark all round where it is deep.
        let (wide, long) = (p.x.1 - p.x.0, p.s.1 - p.s.0);
        for k in 0..(wide * long / 9.0) as i32 {
            let (half, x) = (0.5 + rand(k, 61) * 0.9, rand(k, 62));
            let half = half.min(wide * 0.3);
            let (x, s) = (p.x.0 + half + x * (wide - half * 2.0), p.s.0 + 0.5 + rand(k, 63) * (long - 1.0));
            let c = |dx: f32, ds: f32| at(x + dx, WATER + 0.02, s + ds);
            m.quad(c(-half, 0.0), c(0.0, -0.09), c(half, 0.0), c(0.0, 0.09), 0x4E86B8);
        }
        // Stripes on the felt say where it ends.
        let mut edge = |from: Spot, to: Spot, out: Spot| {
            let long = (to.0 - from.0).hypot(to.1 - from.1);
            let n = (long / 0.9).round().max(1.0) as i32;
            for k in 0..n {
                let p = |t: f32, far: f32| {
                    let t = (k as f32 + t) / n as f32;
                    (from.0 + (to.0 - from.0) * t + out.0 * far, from.1 + (to.1 - from.1) * t + out.1 * far)
                };
                let middle = p(0.5, 0.3);
                let walled = hole.walls.iter().any(|w| w.height > 0.0 && distance(w, middle) < WALL_HALF);
                if !hole.inside(middle.0, middle.1) || walled || hole.pits.iter().any(|q| q.has(middle.0, middle.1)) {
                    continue;
                }
                lay(m, hole, [p(0.0, 0.02), p(1.0, 0.02), p(1.0, 0.55), p(0.0, 0.55)], 0.02, if k % 2 == 0 { LEMON } else { NAVY });
            }
        };
        edge((p.x.0, p.s.0), (p.x.1, p.s.0), (0.0, -1.0));
        edge((p.x.0, p.s.1), (p.x.1, p.s.1), (0.0, 1.0));
        edge((p.x.0, p.s.0), (p.x.0, p.s.1), (-1.0, 0.0));
        edge((p.x.1, p.s.0), (p.x.1, p.s.1), (1.0, 0.0));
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
            // A house has the last word where it meets another wall.
            // Any other end stays just within the walls that it lies in.
            let (more, color): (f32, Rgb) = if house { (0.022, style.house) } else { (-0.005, style.cap) };
            m.column(at(p.0, low, p.1), y - low + 0.01 + more.max(0.0), (WALL_HALF + more, WALL_HALF + more), 10, color);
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
            lay_on(m, hole, [p(r.0, k), p(r.0, k + 1), p(r.1, k + 1), p(r.1, k)], up, color);
        }
    }
}

/// A flat rectangle on the felt.
pub fn mark(m: &mut Shape, hole: &Hole, x: (f32, f32), s: (f32, f32), up: f32, color: Rgb) {
    lay(m, hole, [(x.0, s.0), (x.1, s.0), (x.1, s.1), (x.0, s.1)], up, color);
}

/// The inside of the cup, with a white rim.
pub fn cup(m: &mut Shape, hole: &Hole) {
    let (x, s) = hole.cup;
    let rim = hole.floor(x, s);
    m.lit();
    ring(m, hole, hole.cup, (CUP_RADIUS - 0.04, CUP_RADIUS + 0.26), 0.03, ROUND, |_| Some(WHITE));
    m.indoors();
    // Staves all round, darker further down, so that one sees how deep it is.
    let bands = [(0.03, -0.3, [WHITE; 2]), (-0.3, -0.9, [0xE3CFA0, 0xD2BB88]), (-0.9, -1.5, [0xB79C72, 0xA88C66]), (-1.5, -CUP_DEPTH, [0x87705F, 0x796456])];
    for (high, low, colors) in bands {
        for k in 0..ROUND {
            let color = colors[k / 2 % 2];
            let p = |k: usize, y: f32| {
                let (sin, cos) = (k as f32 / ROUND as f32 * TAU).sin_cos();
                at(x + cos * CUP_RADIUS, rim + y, s + sin * CUP_RADIUS)
            };
            let out = at(x, 0.0, s) - p(k, 0.0).with_y(0.0);
            face(m, [p(k, low), p(k + 1, low), p(k + 1, high), p(k, high)], out, color);
        }
    }
    let bottom = rim - CUP_DEPTH;
    m.column(at(x, bottom - 0.1, s), 0.1, (CUP_RADIUS, CUP_RADIUS), ROUND, 0x574A5C);
    m.column(at(x, bottom - 0.09, s), 0.1, (1.35, 1.35), ROUND, 0x6E5F70);
    m.lit();
}

/// How wide the mown lawn is to each side, and the fields after it: how far out, and how high.
const MOWN: f32 = 100.0;
const FIELDS: [(f32, f32); 5] = [(MOWN, LAWN), (128.0, 5.0), (175.0, 13.0), (250.0, 24.0), (460.0, 46.0)];
/// On the left the land ends here, and further down there is sand before the sea.
pub const SHORE: f32 = 52.0;
const BEACH: [(f32, f32); 4] = [(SHORE, -1.0), (SHORE + 12.0, -2.2), (SHORE + 24.0, -3.4), (SHORE + 60.0, -6.0)];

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
    m.surface(Surface::Felt);
    for s in lines.windows(2) {
        let color = GRASS[((s[0] + s[1]) / 16.0).rem_euclid(2.0) as usize];
        let taken = hole.map_or(Vec::new(), |h| spans(h, (s[0], s[1])));
        let mut left = (-SHORE, -SHORE);
        for right in taken.iter().map(Some).chain([None]) {
            let to = right.map_or((MOWN, MOWN), |r| r[0]);
            m.quad(at(left.0, LAWN, s[0]), at(to.0, LAWN, s[0]), at(to.1, LAWN, s[1]), at(left.1, LAWN, s[1]), color);
            left = right.map_or(left, |r| r[1]);
        }
    }
    m.lit();
    for (i, w) in FIELDS.windows(2).enumerate() {
        let ((a, low), (b, high)) = (w[0], w[1]);
        face(m, [at(a, low, from), at(b, high, from), at(b, high, to), at(a, low, to)], Vec3::Y, FIELD[i % 3]);
    }
    face(m, [at(-SHORE, -1.2, from), at(-SHORE, LAWN, from), at(-SHORE, LAWN, to), at(-SHORE, -1.2, to)], Vec3::NEG_X, CREAM);
    for (i, w) in BEACH.windows(2).enumerate() {
        let ((a, high), (b, low)) = (w[0], w[1]);
        face(m, [at(-a, high, from), at(-b, low, from), at(-b, low, to), at(-a, high, to)], Vec3::Y, [0xF2D9A6, 0xE9CB93, 0xD9B988][i]);
    }
}

/// How high it is next to the holes.
pub fn field(x: f32) -> f32 {
    let (x, line) = if x < 0.0 { (-x, &BEACH[..]) } else { (x, &FIELDS[..]) };
    if x < line[0].0 {
        return LAWN;
    }
    let on = line.windows(2).find(|w| x < w[1].0);
    on.map_or(line[line.len() - 1].1, |w| w[0].1 + (w[1].1 - w[0].1) * ((x - w[0].0) / (w[1].0 - w[0].0)).max(0.0))
}

/// Darker by a fifth.
fn darker(color: Rgb) -> Rgb {
    [16, 8, 0].into_iter().map(|shift| ((color >> shift & 0xFF) * 4 / 5) << shift).sum()
}

/// What makes the outer wall more than a board: a step of brick on the side of the lawn, a groove along the
/// boards, posts with something on top, and a darker edge on the felt, all the way round.
pub fn rims(m: &mut Shape, hole: &Hole, style: &Style, theme: Theme) {
    for (i, w) in hole.walls[..hole.outline].iter().enumerate() {
        // The steps of two walls overlap where they meet.
        let step = (i % 2) as f32 * 0.012;
        let (dx, ds) = (w.b.0 - w.a.0, w.b.1 - w.a.1);
        let long = dx.hypot(ds);
        let (dx, ds) = (dx / long, ds / long);
        let middle = (w.a.0 + dx * long / 2.0, w.a.1 + ds * long / 2.0);
        let sign = if hole.inside(middle.0 + ds * 0.9, middle.1 - dx * 0.9) { -1.0 } else { 1.0 };
        // Away from the felt.
        let (nx, ns) = (ds * sign, -dx * sign);
        let out = v(nx, 0.0, -ns);
        let spot = |along: f32, far: f32| (w.a.0 + dx * along + nx * far, w.a.1 + ds * along + ns * far);
        let p = |along: f32, far: f32, y: f32| {
            let (x, s) = spot(along, far);
            at(x, y, s)
        };
        let n = (long / 1.15).round().max(1.0) as i32;
        for k in 0..n {
            let (a, b) = (k as f32 / n as f32 * long, (k + 1) as f32 / n as f32 * long);
            let color = style.step[(rand(k, (middle.1 * 3.0) as i32) * 2.0) as usize % 2];
            let far = WALL_HALF + 0.55;
            face(m, [p(a + 0.03, WALL_HALF, 0.34 + step), p(b - 0.03, WALL_HALF, 0.34 + step), p(b - 0.03, far, 0.28 + step), p(a + 0.03, far, 0.28 + step)], Vec3::Y, color);
            face(m, [p(a + 0.03, far, LAWN - 0.1), p(b - 0.03, far, LAWN - 0.1), p(b - 0.03, far, 0.28 + step), p(a + 0.03, far, 0.28 + step)], out, color);
            face(m, [p(a, far - 0.06, LAWN - 0.1), p(b, far - 0.06, LAWN - 0.1), p(b, far - 0.06, 0.24), p(a, far - 0.06, 0.24)], out, CREAM);
            // The edge of the felt.
            let q = [(a, -WALL_HALF), (b, -WALL_HALF), (b, -WALL_HALF - 0.55), (a, -WALL_HALF - 0.55)].map(|(along, far)| spot(along, far));
            let heights = q.map(|(x, s)| hole.floor(x, s));
            let flat = heights.into_iter().fold(f32::MIN, f32::max) - heights.into_iter().fold(f32::MAX, f32::min);
            if flat < 0.9 {
                m.surface(Surface::Felt);
                lay(m, hole, q, 0.010, darker(style.felt));
                m.lit();
            }
            // Boards have a groove, and the sun has got at some of them.
            let y = |along: f32| top(hole, w, true, (along / long).clamp(0.001, 0.999));
            for side in [-1.0, 1.0] {
                let far = side * (WALL_HALF + 0.012);
                face(m, [p(a, far, y(a) - 0.64), p(b, far, y(b) - 0.64), p(b, far, y(b) - 0.58), p(a, far, y(a) - 0.58)], out * side, darker(darker(style.trim[1])));
            }
        }
        let posts = (long / 15.0).ceil() as i32;
        for k in 0..posts {
            let along = k as f32 / posts as f32 * long;
            let t = (along / long).clamp(0.001, 0.999);
            let high = top(hole, w, true, t) + 0.22;
            let place = p(along, 0.0, 0.0);
            m.column(place.with_y(LAWN - 0.1), high - LAWN + 0.1, (0.46, 0.46), 8, style.cap);
            m.column(place.with_y(high), 0.12, (0.58, 0.58), 8, style.trim[0]);
            let top = place.with_y(high + 0.12);
            match theme {
                Theme::Volcano => {
                    // Torches.
                    m.lathe(top, &[(0.2, 0.0), (0.42, 0.6), (0.0, 0.5)], 8, |_| 0x5A3A2A);
                    m.glowing();
                    m.lathe(top + Vec3::Y * 0.45, &[(0.0, 0.0), (0.36, 0.25), (0.3, 0.6), (0.0, 1.35)], 7, |k| if k < 1 { 0xF58B3C } else { 0xFFC94A });
                    m.lit();
                }
                Theme::Castle | Theme::Casino | Theme::Bath => {
                    m.glowing().sphere(top + Vec3::Y * 0.34, Vec3::splat(0.38), (6, 10), |_, _| BULB).lit();
                    m.column(top + Vec3::Y * 0.66, 0.16, (0.24, 0.05), 8, style.trim[0]);
                }
                Theme::Plain => props::white_ball(m, top + Vec3::Y * 0.36, 0.42),
                Theme::Bank => {
                    // Half towards the felt and half along it, for whoever comes from the tee.
                    let way = (out + v(dx, 0.0, -ds).normalize_or_zero()).normalize_or(out);
                    let c = top + Vec3::Y * 0.52;
                    m.rod(c - way * 0.09, c + way * 0.09, 0.52, 14, 0xF2BE35).rod(c - way * 0.11, c + way * 0.11, 0.34, 12, 0xFFDF7A);
                }
                // Tulips.
                Theme::Mill => {
                    m.rod(top, top + Vec3::Y * 0.4, 0.06, 5, 0x3E8A48);
                    let color = [TANGERINE, LEMON, WHITE][k as usize % 3];
                    m.lathe(top + Vec3::Y * 0.35, &[(0.05, 0.0), (0.36, 0.2), (0.3, 0.75), (0.0, 0.6)], 7, |_| color);
                }
                Theme::Gap => {
                    m.column(top, 0.95, (0.4, 0.07), 10, TANGERINE);
                    m.column(top + Vec3::Y * 0.3, 0.24, (0.33, 0.25), 10, WHITE);
                }
                // They all look into the hole.
                Theme::Tunnel => {
                    let c = top + Vec3::Y * 0.4;
                    m.sphere(c, Vec3::splat(0.46), (7, 12), |_, _| WHITE);
                    m.sphere(c - out * 0.3, Vec3::splat(0.24), (5, 9), |_, _| SKY_BLUE);
                    m.sphere(c - out * 0.44, Vec3::splat(0.13), (4, 7), |_, _| NAVY);
                }
            }
        }
    }
    // Rings that say from far off where it goes, with little lamps in the felt.
    for (r, color) in [((2.55, 2.85), LEMON), ((3.7, 3.88), WHITE)] {
        ring(m, hole, hole.cup, r, 0.025, 40, |_| Some(color));
    }
    m.glowing();
    for k in 0..16 {
        let a = k as f32 / 16.0 * TAU;
        let (x, s) = (hole.cup.0 + a.cos() * 2.2, hole.cup.1 + a.sin() * 2.2);
        m.column(at(x, hole.floor(x, s), s), 0.05, (0.13, 0.1), 7, BULB);
    }
    m.lit();
}
