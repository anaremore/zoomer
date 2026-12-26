//! Wheels that turn fast. A camera would smear them, and turned a little per picture they seem to stand or to roll
//! backwards. A drawn one is neither: its spokes become calm rings, each in the color that they make together, and a few
//! strokes run around with it. This is made from any wheel there is, so whoever draws a new one has nothing to do here.
//! Only wire wheels stay what they are, and turn slowly instead: they reach far out, and as rings they would be barrels.

use crate::art::{Facet, Shape, is_living};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// From here on a wheel is drawn as a fast one, in radians per second, and below the second it is itself again.
const FAST: (f32, f32) = (34.0, 28.0);
/// How fast the strokes of a fast one run around. The eye can follow that.
const CALM: f32 = 7.0;
/// How finely a wheel is looked at: from the middle to the edge, and around.
const RINGS: usize = 26;
const AROUND: usize = 40;
/// The corners of what is made of it.
const SIDES: usize = 24;

/// How far one axle has turned, and whether it is drawn as a fast one.
#[derive(Clone, Copy, Default)]
pub struct Roll {
    pub angle: f32,
    pub fast: bool,
}

impl Roll {
    /// `rate` is in radians per second.
    pub fn on(&mut self, rate: f32, dt: f32) {
        self.fast = rate.abs() > if self.fast { FAST.1 } else { FAST.0 };
        let shown = if self.fast { CALM * rate.signum() } else { rate };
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

/// The fast one of a wheel from `garage::turning`, that is `x` beside the middle of the car. Those of bikes have two outsides.
pub fn of(wheel: &Shape, x: f32) -> Shape {
    let mut m = Shape::new();
    if wheel.is_empty() {
        return m;
    }
    let radius = wheel.points().map(|p| p.yz().length()).fold(0.0, f32::max);
    let reach = |from: f32| wheel.points().filter(|p| p.yz().length() >= from).map(|p| p.x.abs()).fold(0.0, f32::max);
    if x != 0.0 && reach(0.0) > 2.0 * reach(radius * 0.9) {
        return wheel.clone();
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
        let open = |j: usize| rings.get(j).is_none_or(|r| r.there < 0.5);
        let r = |j: usize| j as f32 / RINGS as f32 * radius;
        for j in (0..RINGS).filter(|&j| !open(j)) {
            let it = rings[j];
            // Slopes go on, steps stay steps.
            let toward = |k: Option<usize>| match k.filter(|&k| !open(k)) {
                Some(k) if (rings[k].out - it.out).abs() < radius * 0.09 => (rings[k].out + it.out) / 2.0,
                _ => it.out,
            };
            let (inner, outer) = (toward(j.checked_sub(1)), toward((j + 1 < RINGS).then_some(j + 1)));
            band(&mut m, side, (r(j), inner), (r(j + 1), outer), 1.0, it.color);
            // The wall of a step belongs to whichever stands out.
            if j + 1 < RINGS && !open(j + 1) && (rings[j + 1].out - it.out).abs() >= radius * 0.09 {
                let next = rings[j + 1];
                let color = if next.out > it.out { next.color } else { it.color };
                band(&mut m, side, (r(j + 1), it.out), (r(j + 1), next.out), 1.0, color);
            }
            for (gap, at, out) in [(j > 0 && open(j - 1), r(j), inner), (j + 1 < RINGS && open(j + 1), r(j + 1), outer)] {
                if gap {
                    // Around a hole, and around what stands alone in the middle.
                    let way = if at == r(j) { -1.0 } else { 1.0 };
                    band(&mut m, side, (at, out * 0.2), (at, out), -way, it.color);
                }
            }
        }
        // What it rolls on, as wide as it is.
        let last = rings[RINGS - 1];
        let back = if x == 0.0 { 0.0 } else { last.out };
        band(&mut m, side, (radius, -back), (radius, last.out), -1.0, last.color);
        if x != 0.0 {
            band(&mut m, side, (0.0, -back), (radius, -back), -1.0, last.color);
        }
        // The strokes, where there is something that turns to be seen.
        let turns = |j: usize| rings[j].mixed || rings[j].there < 0.97 && rings[j].there > 0.0;
        let mut j = 0;
        while j < RINGS {
            if !turns(j) {
                j += 1;
                continue;
            }
            let from = j;
            while j < RINGS && turns(j) {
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
