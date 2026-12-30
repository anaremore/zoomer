//! Wheels that turn fast. A camera would smear them, and turned a little per picture they seem to stand or to roll
//! backwards. A drawn one is neither: its spokes become calm rings, each in the color that they make together, and a few
//! strokes run around with it. This is made from any wheel there is, so whoever draws a new one has nothing to do here.
//! Only wire wheels stay what they are, and turn slowly instead: they reach far out, and as rings they would be barrels.

use crate::art::{Facet, Shape, is_living};
use bevy::prelude::*;
use std::{collections::HashMap, f32::consts::TAU};

/// From here on a wheel is drawn as a fast one, in radians per second, and below the second it is itself again.
const FAST: (f32, f32) = (34.0, 28.0);
/// The same for the tread alone. Blocks and cuts are so close together that they would seem to roll backwards long before spokes do.
const CALMED: (f32, f32) = (4.0, 3.0);
/// How fast the strokes of a fast one run around. The eye can follow that.
const CALM: f32 = 7.0;
/// How finely a wheel is looked at: from the middle to the edge, and around.
const RINGS: usize = 26;
const AROUND: usize = 40;
/// How finely the tread is looked at, across.
const ACROSS: usize = 14;
/// The corners of what is made of it.
const SIDES: usize = 24;

/// A wheel as it is, with a calm tread, and turning fast.
pub type Looks = [Handle<Mesh>; 3];

/// Those of a wheel from `garage::turning`, that is `x` beside the middle of the car.
pub fn looks(meshes: &mut Assets<Mesh>, wheel: &Shape, x: f32) -> Looks {
    let still = meshes.add(wheel.build());
    let calm = calm(wheel, x).map_or(still.clone(), |calm| meshes.add(calm.build()));
    [still, calm, meshes.add(of(wheel, x).build())]
}

/// How far one axle has turned, and which of its `Looks` it has.
#[derive(Clone, Copy, Default)]
pub struct Roll {
    pub angle: f32,
    pub look: usize,
}

impl Roll {
    /// `rate` is in radians per second.
    pub fn on(&mut self, rate: f32, dt: f32) {
        let over = |(up, down): (f32, f32), had: bool| rate.abs() > if had { down } else { up };
        self.look = if over(FAST, self.look == 2) { 2 } else { usize::from(over(CALMED, self.look > 0)) };
        let shown = if self.look == 2 { CALM * rate.signum() } else { rate };
        self.angle = (self.angle + shown * dt) % TAU;
    }
}

/// What one ring of a wheel looks like from its outside.
#[derive(Clone, Copy)]
struct Ring {
    /// How much of it is there at all: there is nothing between the spokes of a bike.
    there: f32,
    /// All of it together, and what stands out the most.
    color: [f32; 4],
    bright: [f32; 4],
    /// Whether it looks different on its way around.
    mixed: bool,
    out: f32,
    top: f32,
}

fn apart(a: [f32; 4], b: [f32; 4]) -> f32 {
    (0..3).map(|i| (a[i].max(0.0).sqrt() - b[i].max(0.0).sqrt()).abs()).fold(0.0, f32::max)
}

fn bright(c: [f32; 4]) -> f32 {
    c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1
}

/// Looks at a wheel along its axle, from the side where x has the sign of `side`.
fn look(wheel: &Shape, side: f32, radius: f32) -> Vec<Ring> {
    let faces: Vec<(Facet, Vec2, Vec2)> = wheel
        .faces()
        .filter(|f| f.way().x * side > 0.02)
        .map(|f| {
            let flat = f.at.map(|p| p.yz());
            (f, flat[0].min(flat[1]).min(flat[2]), flat[0].max(flat[1]).max(flat[2]))
        })
        .collect();
    let hit = |p: Vec2| {
        let mut best: Option<(f32, [f32; 4])> = None;
        for (f, low, high) in &faces {
            if p.x < low.x || p.y < low.y || p.x > high.x || p.y > high.y {
                continue;
            }
            let [a, b, c] = f.at.map(|q| q.yz());
            let all = (b - a).perp_dot(c - a);
            let (v, w) = ((p - a).perp_dot(c - a) / all, (b - a).perp_dot(p - a) / all);
            if v < 0.0 || w < 0.0 || v + w > 1.0 {
                continue;
            }
            let out = (f.at[0].x * (1.0 - v - w) + f.at[1].x * v + f.at[2].x * w) * side;
            if best.is_none_or(|(had, _)| out > had) {
                best = Some((out, f.colors[0]));
            }
        }
        best
    };
    (0..RINGS)
        .map(|j| {
            let r = (j as f32 + 0.5) / RINGS as f32 * radius * 0.985;
            let seen: Vec<_> = (0..AROUND).filter_map(|i| hit(Vec2::from_angle((i as f32 + 0.37) / AROUND as f32 * TAU) * r)).collect();
            let n = seen.len().max(1) as f32;
            let mut color = [0.0, 0.0, 0.0, 1.0];
            (0..3).for_each(|k| color[k] = seen.iter().map(|s| s.1[k]).sum::<f32>() / n);
            let bright = seen.iter().map(|s| s.1).max_by(|a, b| bright(*a).total_cmp(&bright(*b))).unwrap_or(color);
            if seen.first().is_some_and(|s| !is_living(s.1[3]) && seen.iter().all(|t| t.1[3] == s.1[3])) {
                color[3] = seen[0].1[3];
            }
            Ring {
                there: seen.len() as f32 / AROUND as f32,
                color,
                bright: [bright[0], bright[1], bright[2], color[3]],
                mixed: seen.iter().filter(|s| apart(s.1, color) > 0.09).count() > 2,
                out: seen.iter().map(|s| s.0).sum::<f32>() / n,
                top: seen.iter().map(|s| s.0).fold(0.0, f32::max),
            }
        })
        .collect()
}

/// A point on the wheel. Going forward, the angle grows.
fn on(side: f32, out: f32, r: f32, angle: f32) -> Vec3 {
    Vec3::new(side * out, r * angle.cos(), -r * angle.sin())
}

fn quad(m: &mut Shape, [a, b, c, d]: [Vec3; 4], normals: [Vec3; 4], color: [f32; 4]) {
    for [i, j, k] in [[0, 1, 2], [0, 2, 3]] {
        let (mut at, mut looks) = ([a, b, c, d], normals);
        let way = (at[j] - at[i]).cross(at[k] - at[i]);
        if way.length_squared() < 1e-14 {
            continue;
        }
        if way.dot(looks[i] + looks[k]) < 0.0 {
            at.swap(j, k);
            looks.swap(j, k);
        }
        m.put(&Facet { at: [at[i], at[j], at[k]], normals: [looks[i], looks[j], looks[k]], colors: [color; 3] });
    }
}

/// A band around the axle between two radii and how far out it is there.
fn band(m: &mut Shape, side: f32, (r, out): (f32, f32), (r2, out2): (f32, f32), outward: f32, color: [f32; 4]) {
    // Square to it, and away from the axle or along it, whichever it is.
    let (dr, dx) = (r2 - r, out2 - out);
    let way = Vec2::new(dr, -dx).normalize_or(Vec2::X) * outward;
    let looks = |a: f32| Vec3::new(side * way.x, way.y * a.cos(), -way.y * a.sin());
    for i in 0..SIDES {
        let (a, b) = (i as f32 / SIDES as f32 * TAU, (i + 1) as f32 / SIDES as f32 * TAU);
        let at = [on(side, out, r, a), on(side, out, r, b), on(side, out2, r2, b), on(side, out2, r2, a)];
        quad(m, at, [looks(a), looks(b), looks(b), looks(a)], color);
    }
}

/// One stroke of a brush around the axle: it starts thin and ends blunt, ahead.
fn stroke(m: &mut Shape, side: f32, out: f32, r: f32, thick: f32, (from, long): (f32, f32), color: [f32; 4]) {
    let steps = (long * 6.0).ceil() as usize;
    let edge = |i: usize| {
        let t = i as f32 / steps as f32;
        let half = thick / 2.0 * t.powf(0.7) * if i == steps { 0.45 } else { 1.0 };
        (from + long * t, half)
    };
    for i in 0..steps {
        let ((a, h), (b, k)) = (edge(i), edge(i + 1));
        let at = [on(side, out, r - h, a), on(side, out, r + h, a), on(side, out, r + k, b), on(side, out, r - k, b)];
        quad(m, at, [Vec3::X * side; 4], color);
    }
}

/// Whether this belongs to what rolls on the road, and not to the side of a tire or to what is in it.
fn is_tread(f: &Facet, radius: f32) -> bool {
    f.at.iter().all(|p| p.yz().length() > radius * 0.885)
}

/// What rolls on the road, the same all the way round, and where its outer and its inner end are: how far from the axle, and how far out.
/// Rings and grooves that go around stay as they are. The flag says whether there was anything else.
fn tread(wheel: &Shape, side: f32, radius: f32) -> (Shape, [(f32, f32); 2], bool) {
    let faces: Vec<Facet> = wheel.faces().filter(|f| is_tread(f, radius)).collect();
    let points = || faces.iter().flat_map(|f| f.at).map(|p| (p.yz().length(), p.x * side));
    let ends = [1.0, -1.0].map(|way| points().filter(|p| p.1 * way > 0.0).min_by(|a, b| (a.0 - a.1 * way * 0.01).total_cmp(&(b.0 - b.1 * way * 0.01))).unwrap_or((radius, 0.0)));
    // Something stands up from it, or places as far out as each other don't have the same color.
    let mut rows: HashMap<[i32; 2], [f32; 4]> = HashMap::new();
    let varies = faces.iter().any(|f| {
        let (middle, way) = ((f.at[0] + f.at[1] + f.at[2]) / 3.0, f.way());
        let along = Vec3::new(0.0, -middle.z, middle.y).normalize_or_zero();
        let x = f.at.map(|p| (p.x * 5000.0).round() as i32);
        let row = [x[0].min(x[1]).min(x[2]), x[0].max(x[1]).max(x[2])];
        way.dot(along).abs() > 0.4 || apart(*rows.entry(row).or_insert(f.colors[0]), f.colors[0]) > 0.02
    });
    let mut m = Shape::new();
    if !varies {
        faces.iter().for_each(|f| m.put(f));
        return (m, ends, false);
    }
    // Flattened out: how far round, how far out, and how high.
    let flat: Vec<([Vec3; 3], [f32; 4])> = faces.iter().filter(|f| f.way().yz().dot(f.at[0].yz()) > 0.0).map(|f| {
        let first = f.at[0].z.atan2(f.at[0].y);
        let on = |p: Vec3| Vec3::new(first + Vec2::from_angle(first).angle_to(Vec2::new(p.y, p.z)), p.x * side, p.yz().length());
        (f.at.map(on), f.colors[0])
    }).collect();
    let hit = |around: f32, out: f32| {
        let mut best: Option<(f32, [f32; 4])> = None;
        for ([a, b, c], color) in &flat {
            let p = Vec2::new(a.x + (around - a.x + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0, out);
            let (ab, ac, ap) = ((*b - *a).truncate(), (*c - *a).truncate(), p - a.truncate());
            let all = ab.perp_dot(ac);
            let (v, w) = (ap.perp_dot(ac) / all, ab.perp_dot(ap) / all);
            if all.abs() < 1e-9 || v < 0.0 || w < 0.0 || v + w > 1.0 {
                continue;
            }
            let high = a.z + (b.z - a.z) * v + (c.z - a.z) * w;
            if best.is_none_or(|(had, _)| high > had) {
                best = Some((high, *color));
            }
        }
        best
    };
    let (from, to) = (ends[1].1, ends[0].1);
    let mut last = ends[1];
    let mut color = [0.0, 0.0, 0.0, 1.0];
    for i in 0..ACROSS {
        let out = from + (to - from) * (i as f32 + 0.5) / ACROSS as f32;
        let seen: Vec<_> = (0..AROUND * 2).filter_map(|k| hit((k as f32 + 0.37) / (AROUND * 2) as f32 * TAU, out)).collect();
        if seen.is_empty() {
            continue;
        }
        color = seen[0].1;
        (0..3).for_each(|k| color[k] = seen.iter().map(|s| s.1[k]).sum::<f32>() / seen.len() as f32);
        let next = (seen.iter().map(|s| s.0).fold(0.0, f32::max), out);
        band(&mut m, side, last, next, -1.0, color);
        last = next;
    }
    band(&mut m, side, last, ends[0], -1.0, color);
    (m, ends, true)
}

/// The same wheel with nothing on its tread that goes by, or nothing if there was none.
pub fn calm(wheel: &Shape, x: f32) -> Option<Shape> {
    if x == 0.0 || wheel.is_empty() {
        return None;
    }
    let radius = wheel.points().map(|p| p.yz().length()).fold(0.0, f32::max);
    let (mut m, _, varies) = tread(wheel, x.signum(), radius);
    wheel.faces().filter(|f| !is_tread(f, radius)).for_each(|f| m.put(&f));
    varies.then_some(m)
}

/// The fast one of a wheel from `garage::turning`, that is `x` beside the middle of the car. Those of bikes have two outsides.
pub fn of(wheel: &Shape, x: f32) -> Shape {
    let mut m = Shape::new();
    if wheel.is_empty() {
        return m;
    }
    let radius = wheel.points().map(|p| p.yz().length()).fold(0.0, f32::max);
    let reach = |from: f32| wheel.points().filter(|p| p.yz().length() >= from).map(|p| p.x.abs()).fold(0.0, f32::max);
    if x != 0.0 && reach(0.0) > 2.0 * reach(radius * 0.9) {
        return calm(wheel, x).unwrap_or_else(|| wheel.clone());
    }
    let sides: &[f32] = if x == 0.0 { &[-1.0, 1.0] } else if x < 0.0 { &[-1.0] } else { &[1.0] };
    for &side in sides {
        let mut rings = look(wheel, side, radius);
        // Neighbors that are nearly the same are one ring, so that there are few of them.
        let mut start = 0;
        for j in 1..=RINGS {
            let new = j == RINGS || apart(rings[start].color, rings[j].color) > 0.07 || (rings[j].there < 0.5) != (rings[start].there < 0.5);
            if new {
                let mut color = rings[start].color;
                (0..3).for_each(|k| color[k] = rings[start..j].iter().map(|r| r.color[k]).sum::<f32>() / (j - start) as f32);
                rings[start..j].iter_mut().for_each(|r| r.color = color);
                start = j;
            }
        }
        // Cars have a tread, and the rings end where it begins.
        let (rolls, [end, inner], _) = if x == 0.0 { (Shape::new(), [(radius, 0.0); 2], false) } else { tread(wheel, side, radius) };
        let count = if x == 0.0 { RINGS } else { (0..RINGS).filter(|&j| (j as f32 + 0.5) / RINGS as f32 * radius < end.0).count() };
        let open = |j: usize| rings.get(j).is_none_or(|r| r.there < 0.5);
        let r = |j: usize| if j == count { end.0 } else { j as f32 / RINGS as f32 * radius };
        for j in (0..count).filter(|&j| !open(j)) {
            let it = rings[j];
            // Slopes go on, steps stay steps.
            let toward = |k: Option<usize>| match k.filter(|&k| !open(k)) {
                Some(k) if (rings[k].out - it.out).abs() < radius * 0.09 => (rings[k].out + it.out) / 2.0,
                _ => it.out,
            };
            let (inner, outer) = (toward(j.checked_sub(1)), if j + 1 == count && x != 0.0 { end.1 } else { toward((j + 1 < count).then_some(j + 1)) });
            band(&mut m, side, (r(j), inner), (r(j + 1), outer), 1.0, it.color);
            // The wall of a step belongs to whichever stands out.
            if j + 1 < count && !open(j + 1) && (rings[j + 1].out - it.out).abs() >= radius * 0.09 {
                let next = rings[j + 1];
                let color = if next.out > it.out { next.color } else { it.color };
                band(&mut m, side, (r(j + 1), it.out), (r(j + 1), next.out), 1.0, color);
            }
            for (gap, at, out) in [(j > 0 && open(j - 1), r(j), inner), (j + 1 < count && open(j + 1), r(j + 1), outer)] {
                if gap {
                    // Around a hole, and around what stands alone in the middle.
                    let way = if at == r(j) { -1.0 } else { 1.0 };
                    band(&mut m, side, (at, out * 0.2), (at, out), -way, it.color);
                }
            }
        }
        // What it rolls on, as wide as it is.
        let last = rings[RINGS - 1];
        if x == 0.0 {
            band(&mut m, side, (radius, 0.0), (radius, last.out), -1.0, last.color);
        } else {
            rolls.faces().for_each(|f| m.put(&f));
            // Closed behind, all the way to where the tread begins.
            band(&mut m, side, (0.0, inner.1), inner, -1.0, last.color);
        }
        // The strokes, where there is something that turns to be seen.
        let turns = |j: usize| rings[j].mixed || rings[j].there < 0.97 && rings[j].there > 0.0;
        let mut j = 0;
        while j < count {
            if !turns(j) {
                j += 1;
                continue;
            }
            let from = j;
            while j < count && turns(j) {
                j += 1;
            }
            let (low, high) = (r(from), r(j));
            if j - from < 3 {
                continue;
            }
            let color = rings[from..j].iter().map(|r| r.bright).max_by(|a, b| bright(*a).total_cmp(&bright(*b))).unwrap();
            for (i, (share, long)) in [(0.74, 1.5), (0.45, 1.15), (0.66, 0.95)].into_iter().enumerate() {
                let thick = ((high - low) * 0.17).min(radius * 0.07);
                // Right on what is there: some reach out to a hub that stands far off.
                let at = low + (high - low) * share;
                let on = ((at / radius * RINGS as f32) as usize).min(RINGS - 1);
                let near = &rings[on.saturating_sub(1).max(from)..(on + 2).min(j)];
                let out = near.iter().map(|r| if r.there < 0.5 { r.out } else { r.top }).fold(0.0, f32::max).min(rings[on].out + radius * 0.12) + 0.006;
                stroke(&mut m, side, out, at, thick, (i as f32 * TAU / 3.0 + i as f32 * 0.35, long), color);
            }
        }
    }
    m
}
