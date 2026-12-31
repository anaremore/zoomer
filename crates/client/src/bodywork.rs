//! Car bodies with round corners, open wheel arches and proper glass.
//!
//! A body is a sheet that runs round the car from the middle of the tail to the middle
//! of the nose, and a lid from shoulder to shoulder. Only the right half is described.

use bevy::prelude::*;
use sim::CarKind;
use std::f32::consts::{PI, TAU};

use crate::{
    art::{Rgb, Shape, Surface},
    cargo::surfboard,
    lettering::Face,
    livery, plate,
    scene::{ACCENT, CHROME, DARK, GLASS, LAMP, PAINT, TAIL},
    tires::tire,
};

pub const RUBBER: Rgb = 0x1A152B;
pub const SEAL: Rgb = 0x2B2440;
/// Below a car, in the dust: what is bolted there, and its pipes.
pub const IRON: Rgb = 0x46405E;
const STEEL: Rgb = 0x6E6787;

pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Reads a curve given as points, easing between them.
pub fn curve(points: &[(f32, f32)], at: f32) -> f32 {
    let last = points.len() - 1;
    if at <= points[0].0 {
        return points[0].1;
    }
    for w in points.windows(2) {
        if at <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * smooth((at - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    points[last].1
}

/// The lower half of a car, up to the windows.
pub struct Hull {
    /// Half width and half length.
    pub half: (f32, f32),
    pub sill: f32,
    /// Height of the shoulders at points along the car, from nose (-z) to tail.
    pub belt: &'static [(f32, f32)],
    /// How much higher the middle of the bonnet is.
    pub crown: f32,
    /// Radius of the corners seen from above, at the nose and at the tail.
    pub corners: (f32, f32),
    /// Middle (z) and radius of each wheel arch.
    pub arches: [(f32, f32); 2],
    pub axle: f32,
    /// How far the arches stand out.
    pub flare: f32,
    /// Opening for the cabin: half width, front and back.
    pub hole: Option<(f32, f32, f32)>,
    /// Front and back of a second opening of the same width, for a truck's bed.
    pub bed: Option<(f32, f32)>,
}

/// Where a lens ends, see `Hull::lens`.
#[derive(Clone, Copy)]
pub enum End {
    X(f32),
    Z(f32),
}

/// Where the top of the housing over a wheel begins and ends across the car, as a share of half its width, and how long it is
/// to each side, as a share of the radius of its arch.
pub const HOUSING: (f32, f32, f32) = (0.42, 0.90, 0.8);

impl Hull {
    /// How high the housing over a wheel is, which one sees from the cabin.
    pub fn housing(&self, r: f32) -> f32 {
        self.axle + r * 0.98
    }

    /// How far from the middle the wall behind a front wheel is at that height.
    pub fn well(&self, y: f32) -> f32 {
        self.half.0 * (0.50 + 0.22 * ((y - self.axle) / self.arches[0].1).clamp(0.0, 1.0))
    }

    /// The outline seen from above, from the middle of the tail round to the nose.
    fn outline(&self) -> Vec<(f32, f32)> {
        let ((w, l), (nose, tail)) = (self.half, self.corners);
        let mut path = Vec::new();
        for i in 0..5 {
            path.push(((w - tail) * i as f32 / 5.0, l));
        }
        for i in 0..=6 {
            let a = i as f32 / 6.0 * PI / 2.0;
            path.push((w - tail + a.sin() * tail, l - tail + a.cos() * tail));
        }
        let mut along: Vec<f32> = (1..30).map(|i| l - tail - (2.0 * l - tail - nose) * i as f32 / 30.0).collect();
        for (z, r) in self.arches {
            along.retain(|p| (p - z).abs() > r + 0.03);
            along.extend((0..=14).map(|k| z + r * (k as f32 / 14.0 * PI).cos()));
            along.extend([z + r * 1.12, z + r * 1.3, z - r * 1.12, z - r * 1.3]);
        }
        for (from, to) in self.hole.map(|h| (h.1, h.2)).into_iter().chain(self.bed) {
            along.retain(|p| (p - from).abs() > 0.02 && (p - to).abs() > 0.02);
            along.extend([from, to]);
        }
        along.retain(|z| *z < l - tail - 0.01 && *z > -l + nose + 0.01);
        along.sort_by(|a, b| b.total_cmp(a));
        path.extend(along.into_iter().map(|z| (w, z)));
        for i in 0..=6 {
            let a = i as f32 / 6.0 * PI / 2.0;
            path.push((w - nose + a.cos() * nose, -l + nose - a.sin() * nose));
        }
        for i in 1..=5 {
            path.push(((w - nose) * (1.0 - i as f32 / 5.0), -l));
        }
        path
    }

    pub fn bottom(&self, x: f32, z: f32) -> f32 {
        let mut y = self.sill;
        if x > self.half.0 * 0.9 {
            for (at, r) in self.arches {
                let d = (z - at).abs();
                if d < r + 1e-3 {
                    y = y.max(self.axle + (r * r - d * d).max(0.0).sqrt());
                }
            }
        }
        y
    }

    /// A point on the side: `t` runs from the sill (0) to the shoulder (1).
    fn side(&self, (x, z): (f32, f32), t: f32) -> Vec3 {
        let (low, high) = (self.bottom(x, z), curve(self.belt, z));
        self.at((x, z), low + (high - low) * t)
    }

    /// The same by its height.
    fn at(&self, (x, z): (f32, f32), y: f32) -> Vec3 {
        let high = curve(self.belt, z);
        // Widest a little below the windows, and tucked in under the doors.
        let up = (y - self.sill) / (high - self.sill);
        let bulge = if up > 0.62 {
            1.0 - 0.075 * ((up - 0.62) / 0.38).powi(2)
        } else {
            1.0 - 0.055 * ((0.62 - up) / 0.62).powi(2)
        };
        let mut out = 0.0;
        for (at, r) in self.arches {
            let d = (z - at).hypot(y - self.axle) / r;
            out += self.flare * smooth((1.42 - d) / 0.36);
        }
        let share = x / self.half.0;
        let squeeze = (1.0 - bulge) * self.half.0;
        v(x * bulge + out * share, y, z - z.signum() * squeeze * (1.0 - share))
    }

    /// The bonnet, what is over the cabin, and the boot: half of it, in rows from the tail forward.
    fn lid(&self, path: &[(f32, f32)]) -> Vec<Vec<Vec3>> {
        let mut edge: Vec<Vec3> = path
            .iter()
            .filter(|p| p.0 >= self.half.0 - self.corners.0.max(self.corners.1) - 1e-3)
            .map(|&p| self.side(p, 1.0))
            .collect();
        // Both ends bend in towards the middle. The lid stops before that, or it would be folded.
        let last = (0..edge.len()).max_by(|&a, &b| edge[a].z.total_cmp(&edge[b].z)).unwrap_or(0);
        edge.drain(..last);
        let first = (0..edge.len()).min_by(|&a, &b| edge[a].z.total_cmp(&edge[b].z)).unwrap_or(0);
        edge.truncate(first + 1);
        let wide = self.hole.map_or(self.half.0 * 0.8, |h| h.0);
        edge.iter()
            .map(|e| {
                let inner = wide.min(e.x * 0.94);
                [0.0, inner * 0.5, inner, (inner + e.x) / 2.0, e.x]
                    .map(|x| v(x, e.y + self.crown * (1.0 - (x / e.x).powi(2)), e.z))
                    .to_vec()
            })
            .collect()
    }

    pub fn build(&self, paint: Rgb) -> Shape {
        const ROWS: [f32; 9] = [0.0, 0.1, 0.25, 0.42, 0.56, 0.66, 0.8, 0.92, 1.0];
        let mut m = Shape::new();
        m.surface(Surface::Paint);
        let path = self.outline();
        let rows: Vec<Vec<Vec3>> =
            ROWS.iter().map(|t| path.iter().map(|&p| self.side(p, *t)).collect()).collect();
        m.skin(&rows, |_, _| Some(paint));

        // The lid, from the tail forward, with the cabin left out.
        let hole = self.hole.unwrap_or((0.0, 9.0, -9.0));
        let lid = self.lid(&path);
        let open = |i: usize, j: usize| {
            let z = (lid[i][0].z + lid[i + 1][0].z) / 2.0;
            let inside = |(from, to): (f32, f32)| z > from && z < to;
            j < 2 && (inside((hole.1, hole.2)) || self.bed.is_some_and(inside))
        };
        m.skin(&lid, |i, j| (!open(i, j)).then_some(paint));
        // It is a little higher in the middle than the tail and the nose, which are straight. What is between them would
        // be a slit to look into the car through.
        let flat = |row: &[Vec3]| -> Vec<Vec3> { row.iter().map(|p| p.with_y(row[row.len() - 1].y)).collect() };
        if let [tail, .., nose] = &lid[..] {
            m.skin(&[flat(tail), tail.clone()], |_, _| Some(paint));
            m.skin(&[nose.clone(), flat(nose)], |_, _| Some(paint));
        }

        // Lips round the arches, and darkness inside them.
        m.surface(Surface::Lit);
        for (i, (at, r)) in self.arches.into_iter().enumerate() {
            // Half a body has one arch, and says so twice.
            if i > 0 && self.arches[0] == self.arches[1] {
                continue;
            }
            let ring = |grow: f32, out: f32| -> Vec<Vec3> {
                (0..=14)
                    .map(|k| {
                        let a = k as f32 / 14.0 * PI;
                        let z = at + a.cos() * r;
                        let p = self.side((self.half.0, z), 0.0);
                        v(p.x + out, p.y.max(self.sill) + a.sin() * grow, z + a.cos() * grow)
                    })
                    .collect()
            };
            m.skin(&[ring(0.0, -0.02), ring(0.0, 0.022), ring(0.045, 0.018), ring(0.055, -0.03)], |_, _| Some(SEAL));
            let w = self.half.0;
            // The well: from the lip straight in, down to the sill at both ends, and a wall behind the wheel. Without it
            // one looks past the darkness into the empty body. In front it is so far in that a wheel can turn all the way.
            let lip = ring(0.0, -0.02);
            // The side comes down to the sill a little further away, and the well has to meet it there.
            let ends = |k: usize| self.side((w, at + (lip[k].z - at) * 1.12), 0.0) - Vec3::X * 0.004;
            let edge: Vec<Vec3> = [ends(0)].into_iter().chain(lip.iter().copied()).chain([ends(14)]).collect();
            // Over the wheel it comes back out, since that is where the driver's legs are.
            let deep: Vec<Vec3> = edge.iter().map(|p| p.with_x(if i == 0 { self.well(p.y) } else { w * 0.905 })).collect();
            let foot: Vec<Vec3> = deep.iter().map(|p| v(w * if i == 0 { 0.50 } else { 0.905 }, self.sill, p.z)).collect();
            m.skin(&[foot, deep, edge], |_, _| Some(RUBBER));
            // What is seen of it from the cabin: the same from its other side, open to the wheel.
            let (inner, outer, low, high) = (w * HOUSING.0, w * HOUSING.1, self.sill, self.housing(r));
            let end = |x: f32, side: f32| {
                // A low bonnet comes down in front of the wheel, and it would look out of that.
                let z = at + side * r * HOUSING.2;
                [v(x, low, at + side * r * 0.98), v(x, high.min(self.top(x, z) - 0.03), z)]
            };
            let ([a, b], [c, d]) = (end(inner, -1.0), end(inner, 1.0));
            let ([e, f], [g, h]) = (end(outer, -1.0), end(outer, 1.0));
            m.quad(a, c, d, b, RUBBER).quad(e, a, b, f, RUBBER).quad(c, g, h, d, RUBBER).quad(d, h, f, b, RUBBER);
        }
        self.floor(&mut m);
        m
    }

    /// The right half of the underside. It goes out to the bodywork all the way round, and to the walls of the wells at the
    /// wheels. Any less, and one looks into the empty body of a car that lies on its roof.
    fn floor(&self, m: &mut Shape) {
        // Bumpers and sills end just below it.
        const UP: f32 = 0.006;
        let mut path = self.outline();
        // Where a well ends it may be round a corner already, and without a point there.
        for z in self.arches.iter().flat_map(|(at, r)| [at + r * 1.12, at - r * 1.12]) {
            if let Some(i) = path.windows(2).position(|p| p[0].1 > z + 1e-3 && p[1].1 < z - 1e-3) {
                let (a, b) = (path[i], path[i + 1]);
                path.insert(i + 1, (a.0 + (b.0 - a.0) * (z - a.1) / (b.1 - a.1), z));
            }
        }
        // Between two points of the outline: how far out both are, and their z.
        let mut parts: Vec<[Vec2; 2]> = Vec::new();
        for pair in path.windows(2) {
            let middle = (pair[0].1 + pair[1].1) / 2.0;
            let well = self.arches.iter().position(|(at, r)| pair[0].0 > self.half.0 * 0.95 && (middle - at).abs() < r * 1.12);
            let [a, b] = [pair[0], pair[1]].map(|p| {
                let edge = self.at(p, self.sill + UP);
                Vec2::new(well.map_or(edge.x, |i| self.half.0 * if i == 0 { 0.50 } else { 0.905 }), edge.z)
            });
            // Straight on is the same part.
            if let Some(last) = parts.last_mut().filter(|l| l[1].distance(a) < 1e-4) {
                let (one, two) = ((last[1] - last[0]).normalize_or_zero(), (b - a).normalize_or_zero());
                if one.dot(two) > 0.99999 {
                    last[1] = b;
                    continue;
                }
            }
            parts.push([a, b]);
        }
        for [a, b] in parts.into_iter().filter(|[a, b]| a.y - b.y > 1e-4) {
            for (y, up) in [(self.sill + UP, false), (self.sill + 0.013, true)] {
                let [p, q, r, s] = [(0.0, a.y), (a.x, a.y), (b.x, b.y), (0.0, b.y)].map(|(x, z)| v(x, y, z));
                if up { m.quad(p, q, r, s, RUBBER) } else { m.quad(s, r, q, p, RUBBER) };
            }
        }
    }

    /// What hangs below the floor, for when the car lies on its roof: the pans under the seats, the gearbox, a shaft to the
    /// axle at the back, a tank, and a pipe with a muffler to where each exhaust comes out. `tip` is that place on the right.
    pub fn underneath(&self, m: &mut Shape, tip: Vec3, twin: bool) {
        let ((w, _), low, z) = (self.half, self.sill, self.arches[1].0);
        self.but_the_axle(m, tip, twin);
        m.bar(v(-w * 0.90, low, z), v(w * 0.90, low, z), 0.045, 6, IRON);
    }

    /// The same for a body that rises off its wheels: the axle stays down there with them.
    pub fn but_the_axle(&self, m: &mut Shape, tip: Vec3, twin: bool) {
        let ((w, l), low) = (self.half, self.sill);
        let [(front, r), (rear, back)] = self.arches;
        let into = low + 0.009;
        for side in [-1.0, 1.0] {
            let (from, to) = (front + r + 0.16, rear - back - 0.12);
            m.tub(side * w * 0.50, (low - 0.035, into), (w * 0.31, from + 0.03, to - 0.03), (w * 0.34, from, to), SEAL);
        }
        m.tub(0.0, (low - 0.06, into), (w * 0.17, front - 0.22, front + r + 0.02), (w * 0.21, front - 0.28, front + r + 0.10), IRON);
        m.rod(v(0.0, low - 0.012, front + r), v(0.0, low - 0.012, rear), 0.035, 6, STEEL);
        m.tub(0.0, (low - 0.075, into), (0.09, rear - 0.09, rear + 0.09), (0.15, rear - 0.16, rear + 0.16), IRON);
        let ends = l - 0.12;
        let tank = if twin { (0.0, w * 0.26) } else { (-w * 0.36, w * 0.34) };
        m.tub(tank.0, (low - 0.055, into), (tank.1 - 0.03, rear + 0.27, ends - 0.17), (tank.1, rear + 0.24, ends - 0.14), IRON);
        for side in [1.0, -1.0].into_iter().take(if twin { 2 } else { 1 }) {
            let (inner, x, y) = (side * w * 0.12, side * tip.x, low - 0.04);
            let (starts, can) = (front + r + 0.55, (rear + 0.22, ends - 0.10));
            let bend = [v(inner, y, front + r - 0.05), v(x.clamp(-w * 0.62, w * 0.62), y, starts), v(x, y, can.0)];
            for pair in bend.windows(2) {
                m.rod(pair[0], pair[1], 0.028, 6, STEEL);
            }
            m.bar(v(x, low - 0.025, can.0), v(x, low - 0.025, can.1), 0.075, 8, STEEL);
            m.bar(v(x, low - 0.02, can.1), v(x, tip.y, l + 0.02), 0.028, 6, STEEL);
        }
    }

    /// A strip that follows the outline, for bumpers and trim: heights, how far it
    /// stands out, and which part of the outline by z.
    pub fn band(&self, m: &mut Shape, y: (f32, f32), out: f32, keep: impl Fn(f32) -> bool, color: Rgb) {
        // Bumpers at both ends are two strips, not one that crosses the wheels.
        let outline = self.outline();
        for part in outline.split(|p| !keep(p.1)) {
            self.strip(m, part, y, out, color);
        }
    }

    /// Glass at the back that follows the outline round the corner: heights, how far from the middle it begins, where it
    /// ends, as another distance from the middle or by its z on the side, and how far it stands out. Both ends are closed.
    pub fn lens(&self, m: &mut Shape, y: (f32, f32), from: f32, to: End, out: f32, color: Rgb) {
        let outline = self.outline();
        let beyond = |p: &(f32, f32)| match to {
            End::X(x) => p.0 > x,
            End::Z(z) => p.1 < z,
        };
        let mut part: Vec<(f32, f32)> = Vec::new();
        for pair in outline.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let share = |k: f32| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
            if part.is_empty() && b.0 > from {
                part.push(share((from - a.0) / (b.0 - a.0)));
            }
            if part.is_empty() {
                continue;
            }
            if beyond(&b) {
                part.push(share(match to {
                    End::X(x) => (x - a.0) / (b.0 - a.0),
                    End::Z(z) => (z - a.1) / (b.1 - a.1),
                }));
                break;
            }
            part.push(b);
        }
        self.strip(m, &part, y, out, color);
        // The ends: a strip is open there.
        let middle = (y.0 + y.1) / 2.0;
        let path: Vec<Vec3> = part.iter().map(|&p| self.at(p, middle)).collect();
        for (i, j, k) in [(0, 0, 1), (path.len() - 1, path.len() - 2, path.len() - 1)] {
            let away = (path[k] - path[j]).with_y(0.0).normalize_or(Vec3::X).cross(Vec3::Y);
            let p = |far: f32, y: f32| (path[i] + away * far).with_y(y);
            let edge = ((y.1 - y.0) * 0.25).min(0.03);
            let rows = [(out * 0.7, y.0), (out, y.0 + edge), (out, y.1 - edge), (out * 0.7, y.1)];
            for pair in rows.windows(2) {
                let ((low, from), (high, to)) = (pair[0], pair[1]);
                let [a, b, c, d] = [p(-0.03, from), p(low, from), p(high, to), p(-0.03, to)];
                if i == 0 { m.quad(a, b, c, d, color) } else { m.quad(b, a, d, c, color) };
            }
        }
    }

    fn strip(&self, m: &mut Shape, part: &[(f32, f32)], y: (f32, f32), out: f32, color: Rgb) {
        let path: Vec<Vec3> = part
            .iter()
            .map(|&p| {
                // By height, not by share: over a wheel the side starts higher, and the strip would sink into the flare.
                let low = self.bottom(p.0, p.1);
                self.at(p, ((y.0 + y.1) / 2.0).clamp(low, curve(self.belt, p.1).max(low)))
            })
            .collect();
        if path.len() < 2 {
            return;
        }
        let row = |height: f32, out: f32| -> Vec<Vec3> {
            path.iter()
                .enumerate()
                .map(|(i, p)| {
                    let (a, b) = (path[i.saturating_sub(1)], path[(i + 1).min(path.len() - 1)]);
                    let along = (b - a).with_y(0.0).normalize_or(Vec3::NEG_Z);
                    (*p + along.cross(Vec3::Y) * out).with_y(height)
                })
                .collect()
        };
        let edge = ((y.1 - y.0) * 0.25).min(0.03);
        m.skin(
            &[row(y.0, -0.03), row(y.0, out * 0.7), row(y.0 + edge, out), row(y.1 - edge, out), row(y.1, out * 0.7), row(y.1, -0.03)],
            |_, _| Some(color),
        );
    }

    /// The gap around a door: a dark line from sill to shoulder at `z`.
    pub fn seam(&self, m: &mut Shape, z: f32, t: (f32, f32)) {
        for k in 0..6 {
            let at = |i: usize| t.0 + (t.1 - t.0) * i as f32 / 6.0;
            let p = |z: f32, i: usize| self.side((self.half.0, z), at(i)) + Vec3::X * 0.010;
            m.quad(p(z + 0.009, k), p(z - 0.009, k), p(z - 0.009, k + 1), p(z + 0.009, k + 1), SEAL);
        }
    }

    /// The same gap where it goes through a strip that stands out that far, between two heights.
    pub fn parts(&self, m: &mut Shape, z: f32, y: (f32, f32), out: f32) {
        let x = self.at((self.half.0, z), (y.0 + y.1) / 2.0).x + out + 0.002;
        let (low, high) = (y.0 - 0.002, y.1 + 0.002);
        m.quad(v(x, low, z + 0.009), v(x, low, z - 0.009), v(x, high, z - 0.009), v(x, high, z + 0.009), SEAL);
    }

    /// A painted patch on the side, such as a door in another color.
    pub fn panel(&self, m: &mut Shape, z: (f32, f32), t: (f32, f32), color: Rgb) {
        self.patch(m, z, t, 0.006, color);
    }

    /// The same that far in front of the metal, which is made of larger pieces near the wheels.
    pub fn patch(&self, m: &mut Shape, z: (f32, f32), t: (f32, f32), out: f32, color: Rgb) {
        let rows: Vec<Vec<Vec3>> = (0..=6)
            .map(|k| {
                let t = t.0 + (t.1 - t.0) * k as f32 / 6.0;
                let at = |i: i32| self.on_side(z.1 + (z.0 - z.1) * i as f32 / 12.0, t) + Vec3::X * out;
                (0..=12).map(at).collect()
            })
            .collect();
        m.surface(Surface::Paint).skin(&rows, |_, _| Some(color));
        m.surface(Surface::Lit);
    }

    /// A stripe along the lid, from `z.0` in front to `z.1`. The lid is made of flat pieces, and the stripe has its
    /// folds where those have theirs: over a smooth line it would float above the metal.
    pub fn stripe(&self, m: &mut Shape, x: (f32, f32), z: (f32, f32), color: Rgb) {
        let lid = self.lid(&self.outline());
        let across = |row: &[Vec3], x: f32| {
            let x = x.abs();
            let k = (1..row.len() - 1).find(|&k| x <= row[k].x).unwrap_or(row.len() - 1);
            row[k - 1].y + (row[k].y - row[k - 1].y) * (x - row[k - 1].x) / (row[k].x - row[k - 1].x)
        };
        for rows in lid.windows(2) {
            // From the tail forward.
            let (back, front) = (rows[0][0].z, rows[1][0].z);
            let (from, to) = (z.0.max(front), z.1.min(back));
            if to - from < 1e-4 {
                continue;
            }
            let at = |x: f32, z: f32| {
                let t = (z - front) / (back - front);
                v(x, across(&rows[1], x) * (1.0 - t) + across(&rows[0], x) * t + 0.005, z)
            };
            let mut cuts = vec![x.0, x.1];
            cuts.extend([-1.0, 1.0].map(|side| side * rows[0][1].x).into_iter().chain([0.0]).filter(|c| *c > x.0 + 0.002 && *c < x.1 - 0.002));
            cuts.sort_by(f32::total_cmp);
            for c in cuts.windows(2) {
                m.quad(at(c[0], to), at(c[1], to), at(c[1], from), at(c[0], from), color);
            }
        }
    }

    /// Height of the bonnet or the boot there.
    pub fn top(&self, x: f32, z: f32) -> f32 {
        curve(self.belt, z) + self.crown * (1.0 - (x / (self.half.0 * 0.925)).powi(2))
    }

    /// Lays something flat onto the bonnet or the boot, to be read from behind.
    pub fn wear_on_top(&self, m: &mut Shape, flat: &Shape, z: f32) {
        m.add(&flat.moved(|p| v(p.x, self.top(p.x, z - p.y) + livery::WORDS + p.z, z - p.y)), Transform::IDENTITY);
    }

    pub fn on_side(&self, z: f32, t: f32) -> Vec3 {
        self.side((self.half.0, z), t)
    }

    /// How far out the metal is at this height. Near the wheels the side is made of larger pieces, and what is
    /// painted on it has to stay in front of them.
    pub fn out(&self, y: f32, z: f32) -> f32 {
        let bent = |(at, r): (f32, f32)| smooth((r + 0.25 - (z - at).abs()) / 0.18) * 0.007;
        self.at((self.half.0, z), y).x + self.arches.into_iter().map(bent).fold(0.0, f32::max)
    }

    /// Lays something flat onto both sides. See `livery`.
    pub fn wear(&self, m: &mut Shape, flat: &Shape, at: (f32, f32), out: f32) {
        livery::sides(m, flat, at, out, |y, z| self.out(y, z));
    }
}

/// The windows and the roof.
pub struct Top {
    /// Height of the shoulder and of the roof.
    pub y: (f32, f32),
    /// Half width, front and back, at the bottom and at the top.
    pub low: (f32, f32, f32),
    pub high: (f32, f32, f32),
    /// Pillars between the windows, as shares of the way from back to front.
    pub posts: &'static [f32],
    /// Real openings instead of dark glass.
    pub open: bool,
}

const SIDE_STEPS: usize = 24;

impl Top {
    /// A rectangle with round corners from above, starting in the middle of the back.
    pub fn ring((w, front, back): (f32, f32, f32), y: f32, radius: f32) -> Vec<Vec3> {
        let r = radius.min(w * 0.9).min((back - front) * 0.45);
        let mut p = vec![v(0.0, y, back), v((w - r) * 0.5, y, back)];
        let corner = |p: &mut Vec<Vec3>, c: Vec3, from: f32| {
            for i in 0..=4 {
                let a = from + i as f32 / 4.0 * PI / 2.0;
                p.push(c + v(a.sin(), 0.0, a.cos()) * r);
            }
        };
        corner(&mut p, v(w - r, y, back - r), 0.0);
        for i in 1..SIDE_STEPS {
            p.push(v(w, y, back - r + (front + r - (back - r)) * i as f32 / SIDE_STEPS as f32));
        }
        corner(&mut p, v(w - r, y, front + r), PI / 2.0);
        p.push(v((w - r) * 0.5, y, front));
        p.push(v(0.0, y, front));
        p
    }

    /// As many points on a line in the middle, where a ring closes. A narrow ring there would leave a slit.
    pub fn ridge((front, back): (f32, f32), y: f32) -> Vec<Vec3> {
        Self::ring((0.001, front, back), y, 0.001).into_iter().map(|p| p.with_x(0.0)).collect()
    }

    /// Whether a strip of the ring is bodywork rather than glass.
    fn solid(&self, j: usize) -> bool {
        // Two steps across the back, four round the corner, then the side.
        let side = j as i32 - 6;
        (2..6).contains(&j)
            || (0..SIDE_STEPS as i32).contains(&side)
                && self.posts.iter().any(|p| ((side as f32 + 0.5) / SIDE_STEPS as f32 - p).abs() < 0.6 / SIDE_STEPS as f32)
            || (0..4).contains(&(side - SIDE_STEPS as i32))
    }

    /// Where its posts stand along the car: at both ends, and between the windows.
    pub fn feet(&self) -> Vec<f32> {
        let (_, front, back) = self.low;
        [front, back].into_iter().chain(self.posts.iter().map(|share| back + (front - back) * share)).collect()
    }

    /// How high the posts begin and end, between a shoulder and a roof that high: they reach a little into both.
    pub fn ends(y: (f32, f32)) -> (f32, f32) {
        (y.0 - 0.02, y.1 - 0.05)
    }

    /// All around the windows, from the body (0) to the roof (1).
    fn around(&self, t: f32, bow: f32) -> Vec<Vec3> {
        let l = |a: f32, b: f32| a + (b - a) * t;
        let ring = (l(self.low.0, self.high.0) + bow, l(self.low.1, self.high.1) - bow, l(self.low.2, self.high.2) + bow);
        let y = Self::ends(self.y);
        Self::ring(ring, l(y.0, y.1), 0.13)
    }

    fn rows(&self) -> [Vec<Vec3>; 4] {
        [self.around(0.0, 0.0), self.around(0.33, 0.012), self.around(0.66, 0.012), self.around(1.0, 0.0)]
    }

    /// The inside of the posts, on the right. Only those that stand further back than `from`.
    fn inner(&self, m: &mut Shape, from: f32, color: Rgb) {
        let rows: Vec<Vec<Vec3>> = self.rows().iter().rev().map(|r| r.iter().map(|p| v(p.x * 0.965, p.y, p.z * 0.975)).collect()).collect();
        m.skin(&rows, |_, j| (self.solid(j) && rows[3][j].z > from).then_some(color));
    }

    /// The same on both sides, for whoever sits in it.
    pub fn lining(&self, m: &mut Shape, from: f32, color: Rgb) {
        let mut half = Shape::new();
        half.indoors();
        self.inner(&mut half, from, color);
        half.mirrored();
        m.add(&half, Transform::IDENTITY);
    }

    /// The posts and glass between body and roof, and the line under them.
    pub fn sides(&self, m: &mut Shape, paint: Rgb) {
        self.above(m, paint);
        self.seal(m);
    }

    /// The same without the line.
    pub fn above(&self, m: &mut Shape, paint: Rgb) {
        let rows = self.rows();
        m.surface(Surface::Paint).skin(&rows, |_, j| self.solid(j).then_some(paint));
        if self.open {
            m.surface(Surface::Lit);
            self.inner(m, f32::MIN, SEAL);
        } else {
            m.surface(Surface::Glass).skin(&rows, |_, j| (!self.solid(j)).then_some(GLASS));
        }
    }

    /// A rubber line under the glass. It belongs to the body, or it would stay where it is when a door opens.
    pub fn seal(&self, m: &mut Shape) {
        self.line(m, 0.012);
    }

    /// The same for a body with a belt of its own there, which it only just looks out of.
    fn line(&self, m: &mut Shape, out: f32) {
        let seal = [self.around(0.0, out), self.around(0.045, out)];
        m.surface(Surface::Lit).skin(&seal, |_, _| Some(SEAL));
    }

    pub fn roof(&self, m: &mut Shape, paint: Rgb) {
        let (w, front, back) = self.high;
        let grow = |by: f32, y: f32| Self::ring((w + by, front - by, back + by), y, 0.16);
        let y = self.y.1;
        // A short roof has a short top, or its last rings would be folded over each other.
        let long = (back - front) / 2.0;
        let flat = (w * 0.6).min(long * 0.8);
        let tip = (long - flat).min(0.3);
        let rows = [
            grow(0.0, y - 0.055),
            grow(0.03, y - 0.05),
            grow(0.028, y - 0.035),
            grow(-0.02, y - 0.015),
            grow(-0.16, y - 0.002),
            grow(-flat, y + 0.008),
            Self::ridge(((front + back) / 2.0 - tip, (front + back) / 2.0 + tip), y + 0.01),
        ];
        m.surface(Surface::Paint).skin(&rows, |_, _| Some(paint));
    }
}

/// A lamp set in a chrome ring, facing forward or back.
pub fn lamp(m: &mut Shape, at: Vec3, radius: f32, front: bool, color: Rgb) {
    let mut it = Shape::new();
    it.lathe(Vec3::ZERO, &[(0.0, -0.05), (radius * 1.2, -0.04), (radius * 1.22, 0.02), (radius, 0.03)], 16, |_| CHROME);
    // The glass sits a little deeper than its ring, and is darker where the reflector shows, so that it looks into the car.
    // Red and amber glass hides what is behind it and only has a soft edge.
    let clear = if color & 0xFF > 0x80 { 1.0 } else { 0.25 };
    let shade = |much: f32| crate::trim::mix(color, if color == LAMP { 0xE09A48 } else { DARK }, much * clear);
    it.glowing().lathe(Vec3::Y * 0.02, &[(radius, 0.010), (radius * 0.86, -0.006), (radius * 0.80, 0.004), (radius * 0.46, 0.015), (0.0, 0.018)], 16, |i| {
        shade([0.75, 0.42, 0.20, 0.0][i.min(3)])
    });
    let turn = Quat::from_rotation_x(if front { -PI / 2.0 } else { PI / 2.0 });
    m.add(&it, Transform::from_translation(at).with_rotation(turn));
}

/// A tire on an alloy wheel. The axle runs along x and the outside faces `side`.
pub fn alloy(center: Vec3, radius: f32, width: f32, side: f32) -> Shape {
    let mut it = Shape::new();
    let (r, w) = (radius, width / 2.0);
    tire(&mut it, r, w, None);
    // A deep dark dish, with a bright rim and five spokes standing in it.
    it.lathe(Vec3::ZERO, &[(r * 0.70, w * 0.95), (r * 0.67, w * 1.05), (r * 0.60, w * 1.02), (r * 0.57, w * 0.3)], 24, |_| CHROME);
    it.lathe(Vec3::ZERO, &[(r * 0.58, w * 0.3), (0.0, w * 0.3)], 16, |_| RUBBER);
    it.lathe(Vec3::ZERO, &[(r * 0.15, w * 0.3), (r * 0.15, w * 0.95), (r * 0.09, w * 1.05), (0.0, w * 1.05)], 10, |i| {
        if i == 0 { CHROME } else { ACCENT }
    });
    for i in 0..5 {
        let mut spoke = Shape::new();
        spoke.block((w * 0.4, w * 0.92), (r * 0.085, -r * 0.60, -r * 0.08), (r * 0.06, -r * 0.60, -r * 0.08), CHROME);
        it.add(&spoke, Transform::from_rotation(Quat::from_rotation_y(i as f32 / 5.0 * TAU)));
    }
    let mut m = Shape::new();
    let turn = Quat::from_rotation_z(-side * PI / 2.0);
    m.add(&it, Transform::from_translation(center).with_rotation(turn));
    m
}

/// A plain pressed wheel with a hub cap, for working vehicles.
pub fn steel(center: Vec3, radius: f32, width: f32, side: f32, (dish, cap): (Rgb, Rgb)) -> Shape {
    let mut it = Shape::new();
    let (r, w) = (radius, width / 2.0);
    tire(&mut it, r, w, None);
    it.lathe(
        Vec3::ZERO,
        &[(r * 0.67, w * 0.96), (r * 0.65, w * 1.06), (r * 0.59, w * 0.98), (r * 0.54, w * 0.55), (r * 0.36, w * 0.75), (r * 0.30, w * 0.75)],
        24,
        |_| dish,
    );
    it.lathe(Vec3::ZERO, &[(r * 0.32, w * 0.70), (r * 0.31, w * 0.98), (r * 0.18, w * 1.12), (0.0, w * 1.16)], 16, |_| cap);
    for i in 0..8 {
        let a = (i as f32 + 0.5) / 8.0 * TAU;
        it.cube(v(a.sin() * r * 0.46, w * 0.66, a.cos() * r * 0.46), v(r * 0.12, w * 0.1, r * 0.12), RUBBER);
    }
    let mut m = Shape::new();
    let turn = Quat::from_rotation_z(-side * PI / 2.0);
    m.add(&it, Transform::from_translation(center).with_rotation(turn));
    m
}

/// How high the dark patch under a car lies: over everything that is painted on a road and what tires leave there.
pub const SHADE: f32 = 0.027;

/// The soft dark patch where a car meets the road.
pub fn grounded(m: &mut Shape, w: f32, l: f32) {
    let mut patch = Shape::new();
    let half = [Top::ring((w, -l, l), SHADE, 0.4), Top::ridge((-l * 0.5, l * 0.5), SHADE)];
    patch.glowing().skin(&half, |_, _| Some(0x251C3C));
    patch.mirrored();
    m.add(&patch, Transform::IDENTITY);
    m.surface(Surface::Lit);
}

pub fn mirror(m: &mut Shape, at: Vec3, paint: Rgb) {
    mirror_from(m, at - v(0.10, 0.09, 0.0), at, paint);
}

/// The same for a driver who sits high: its arm comes up from `foot`, as far as it takes to see it over the door.
pub fn mirror_from(m: &mut Shape, foot: Vec3, at: Vec3, paint: Rgb) {
    m.surface(Surface::Paint);
    housing(m, at + v(0.10, 0.03, 0.0), DOOR_MIRROR, 0.10, paint);
    m.surface(Surface::Lit);
    // From the inside it is seen over the edge of the door, so it has to get there.
    m.bar(foot, at + v(0.06, 0.02, 0.0), 0.018, 5, SEAL);
}

/// Half the size of a mirror from edge to edge, and how round its corners are.
pub type Frame = (Vec2, f32);
/// As tall as those of big trucks are.
pub const CAB_MIRROR: Frame = (Vec2::new(0.11, 0.30), 0.05);
pub const DOOR_MIRROR: Frame = (Vec2::new(0.10, 0.065), 0.048);
/// How much of a mirror is glass, the rest is its rim. And how far in from the rim that lies.
const INNER: f32 = 0.88;
const DEEP: f32 = 0.010;

/// The outline of something with round corners, against the clock as seen from behind.
pub fn outline((half, round): Frame) -> Vec<Vec2> {
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    corners.iter().zip(0..).flat_map(|(&(x, y), i)| (0..=3).map(move |k| {
        let a = (i as f32 + k as f32 / 3.0) * std::f32::consts::FRAC_PI_2;
        Vec2::new(x * (half.x - round), y * (half.y - round)) + Vec2::from_angle(a) * round
    })).collect()
}

/// The glass that fits into it.
pub fn glass_of((half, round): Frame) -> Frame {
    (half * INNER, round * INNER)
}

/// A mirror around `center` that faces back: a round shell, flat behind, with a dark rim and the glass a little
/// deeper. The picture in the glass is put in by `mirror`.
pub fn housing(m: &mut Shape, center: Vec3, frame: Frame, long: f32, paint: Rgb) {
    let ring = |share: f32, z: f32| {
        let mut all: Vec<Vec3> = outline((frame.0 * share, frame.1 * share)).into_iter().map(|p| center + p.extend(z)).collect();
        all.push(all[0]);
        all
    };
    let back = long / 2.0;
    m.skin(&[ring(0.02, -back), ring(0.55, -back * 0.90), ring(0.86, -back * 0.45), ring(1.0, back * 0.2), ring(1.0, back)], |_, _| Some(paint));
    m.skin(&[ring(1.0, back), ring(INNER, back)], |_, _| Some(SEAL));
    m.skin(&[ring(INNER, back), ring(INNER, back - DEEP)], |_, _| Some(SEAL));
    m.skin(&[ring(INNER, back - DEEP), ring(0.01, back - DEEP)], |_, _| Some(0x8FA7C4));
}

// ------------------------------------------------------------------ The coupe

pub const COUPE: Hull = Hull {
    half: (0.93, 2.16),
    sill: 0.2,
    belt: &[(-2.16, 0.63), (-1.8, 0.75), (-1.36, 0.815), (-0.95, 0.79), (-0.55, 0.768), (0.9, 0.79), (1.5, 0.84), (2.0, 0.86), (2.16, 0.84)],
    crown: 0.045,
    corners: (0.42, 0.34),
    arches: [(-1.364, 0.42), (1.364, 0.43)],
    axle: 0.34,
    flare: 0.055,
    hole: Some((0.8, -0.55, 1.75)),
    bed: None,
};

pub fn coupe_top() -> Top {
    Top {
        y: (0.768, 1.28),
        low: (0.84, -0.58, 1.86),
        high: (0.62, 0.10, 0.72),
        posts: &[0.36],
        open: true,
    }
}

/// Low fastback with a wide stance, two stripes and a ducktail.
pub fn coupe(paint: Rgb) -> Shape {
    let hull = &COUPE;
    let mut m = hull.build(paint);
    m.surface(Surface::Lit);
    hull.seam(&mut m, -0.52, (0.05, 1.0));
    hull.seam(&mut m, 0.66, (0.05, 1.0));
    // A handle, a side vent and a chrome line under the doors.
    m.cube(hull.on_side(0.5, 0.82) + Vec3::X * 0.01, v(0.03, 0.03, 0.15), CHROME);
    for i in 0..3 {
        m.cube(hull.on_side(-0.66 - i as f32 * 0.07, 0.62) + Vec3::X * 0.002, v(0.02, 0.13, 0.028), RUBBER);
    }
    hull.band(&mut m, (0.21, 0.28), 0.03, |z| z.abs() < 0.86, SEAL);
    // Bumpers and lips, body-colored above and dark below.
    m.surface(Surface::Paint);
    hull.band(&mut m, (0.36, 0.56), 0.055, |z| z < -1.86, paint);
    hull.band(&mut m, (0.40, 0.60), 0.055, |z| z > 1.86, paint);
    m.surface(Surface::Lit);
    hull.band(&mut m, (0.19, 0.30), 0.075, |z| z < -1.86, RUBBER);
    hull.band(&mut m, (0.20, 0.33), 0.05, |z| z > 1.86, RUBBER);
    hull.band(&mut m, (0.345, 0.375), 0.065, |z| z.abs() > 1.86, CHROME);
    // On the metal, which is higher than the door in here.
    mirror_from(&mut m, v(0.825, 0.775, -0.34), v(0.88, 0.86, -0.34), paint);
    // Lamps, and slim indicators at the corners.
    lamp(&mut m, v(0.66, 0.60, -2.125), 0.085, true, LAMP);
    lamp(&mut m, v(0.44, 0.60, -2.165), 0.085, true, LAMP);
    m.glowing();
    m.cube(v(0.60, 0.46, -2.21), v(0.24, 0.05, 0.03), 0xFFB040);
    m.surface(Surface::Lit);
    // Exhausts.
    for x in [0.38, 0.5] {
        let mut pipe = Shape::new();
        pipe.lathe(Vec3::ZERO, &[(0.048, 0.0), (0.05, 0.16), (0.036, 0.16), (0.034, 0.02), (0.0, 0.02)], 10, |i| {
            if i < 2 { CHROME } else { RUBBER }
        });
        m.add(&pipe, Transform::from_xyz(x, 0.27, 2.12).with_rotation(Quat::from_rotation_x(PI / 2.0)));
    }
    coupe_top().roof(&mut m, paint);
    m.surface(Surface::Lit);
    m.mirrored();
    hull.underneath(&mut m, v(0.42, 0.27, 2.26), true);

    // The dark band across the tail, full of lamps.
    m.cube(v(0.0, 0.70, 2.15), v(1.42, 0.17, 0.05), RUBBER);
    m.glowing();
    for side in [-1.0, 1.0] {
        for i in 0..3 {
            m.cube(v(side * (0.62 - i as f32 * 0.145), 0.70, 2.175), v(0.125, 0.115, 0.03), TAIL);
        }
    }
    // A thin one more, high up under the edge.
    m.cube(v(0.0, 0.895, 2.218), v(0.56, 0.022, 0.03), TAIL);
    m.surface(Surface::Lit);
    m.add(&livery::spaced(Face::Deco, "DRIVER GT", 0.052, 0.44, CHROME), Transform::from_xyz(0.0, 0.70, 2.178));
    // Fins under the bumper, between the exhausts.
    for i in 0..5 {
        m.cube(v((i as f32 - 2.0) * 0.125, 0.275, 2.215), v(0.026, 0.10, 0.12), 0x55506E);
    }
    plate::pocket(&mut m, plate::place(CarKind::Coupe), RUBBER);
    m.cube(v(0.0, 0.60, -2.15), v(0.62, 0.11, 0.05), RUBBER);
    for y in [0.57, 0.60, 0.63] {
        m.cube(v(0.0, y, -2.178), v(0.60, 0.008, 0.02), CHROME);
    }
    m.cube(v(0.0, 0.605, -2.19), v(0.10, 0.07, 0.02), ACCENT);
    // Stripes up the bonnet and over the tail.
    for x in [-0.17, 0.17] {
        for (from, to) in [(-2.02, -0.62), (1.93, 2.08)] {
            COUPE.stripe(&mut m, (x - 0.095, x + 0.095), (from, to), PAINT);
        }
    }
    // Ducktail.
    m.surface(Surface::Paint);
    let tail = |y: f32, z: f32, w: f32| -> Vec<Vec3> {
        (0..=10).map(|i| { let x = (i as f32 / 5.0 - 1.0) * w; v(x, y - x * x * 0.03, z - x * x * 0.07) }).collect()
    };
    m.skin(&[tail(0.80, 2.17, 0.80), tail(0.97, 2.25, 0.77), tail(0.975, 2.22, 0.77), tail(0.86, 1.94, 0.80)], |_, _| Some(paint));
    // Its edge is dark, or it would be lost against the boot from behind.
    m.surface(Surface::Lit);
    m.skin(&[tail(0.957, 2.246, 0.772), tail(0.957, 2.266, 0.772), tail(1.0, 2.262, 0.772), tail(1.0, 2.222, 0.772), tail(0.972, 2.222, 0.772)], |_, _| Some(SEAL));
    // Wipers and an aerial.
    m.surface(Surface::Lit);
    for x in [-0.42, 0.12] {
        m.rod(v(x, 0.815, -0.60), v(x + 0.36, 0.86, -0.47), 0.009, 4, RUBBER);
    }
    m.rod(v(0.74, 0.8, 1.88), v(0.78, 1.42, 2.06), 0.007, 4, CHROME);
    for x in [-0.17, 0.17] {
        m.block_at(x, (1.281, 1.293), (0.095, 0.16, 0.66), (0.095, 0.16, 0.66), PAINT);
    }
    m
}

pub fn coupe_pillars(m: &mut Shape, paint: Rgb) {
    let mut half = Shape::new();
    coupe_top().above(&mut half, paint);
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
}

// -------------------------------------------------------------------- Traffic

/// A name, what it is written in, and what they do.
type Hauler = (&'static str, Face, &'static str);

/// Names on the trucks. None of these companies exist.
const HAULERS: [Hauler; 6] = [
    ("DIVOT & SONS", Face::Slab, "WE MOVE EARTH"),
    ("19th Hole", Face::Fat, "COLD DRINKS"),
    ("SLOW & STEADY", Face::Block, "FREIGHT"),
    ("Bogey Bros", Face::Script, "REMOVALS"),
    ("MULLIGAN", Face::Deco, "SECOND HAND GOODS"),
    ("THE ROUGH", Face::West, "GARDEN SUPPLIES"),
];

/// Those that drive around in the film studio.
const FILM_HAULERS: [Hauler; 5] = [
    ("PROPS", Face::Stencil, "THIS WAY UP, OR NOT"),
    ("SUNSETS", Face::Deco, "HANDLE WITH GLOVES"),
    ("FAKE ROCKS", Face::Stencil, "LIFT WITH ONE HAND"),
    ("SCENERY", Face::Cinema, "MOUNTAINS, FOLDED"),
    ("SNOW", Face::Slab, "100% PAPER"),
];

fn hauler(style: u32) -> Hauler {
    match style.checked_sub(sim::studio::PROP) {
        Some(which) => FILM_HAULERS[which as usize % FILM_HAULERS.len()],
        None => HAULERS[style as usize % HAULERS.len()],
    }
}

pub const SALOON: Hull = Hull {
    half: (0.88, 2.17),
    sill: 0.24,
    belt: &[(-2.17, 0.70), (-1.9, 0.80), (-0.8, 0.86), (1.4, 0.89), (2.0, 0.87), (2.17, 0.80)],
    crown: 0.035,
    corners: (0.26, 0.24),
    arches: [(-1.364, 0.39), (1.364, 0.39)],
    axle: 0.33,
    flare: 0.02,
    // Under the windows, for when a player sits in it.
    hole: Some((0.74, -0.78, 1.3)),
    bed: None,
};

/// The windows of a saloon, a hatchback or an estate.
pub fn saloon_top(body: u32) -> Top {
    let (low, high, posts): (_, _, &'static [f32]) = match body {
        0 => ((0.80, -0.92, 1.42), (0.64, -0.22, 0.86), &[0.5]),
        1 => ((0.80, -0.92, 2.02), (0.65, -0.22, 1.42), &[0.34, 0.62]),
        _ => ((0.80, -0.92, 2.10), (0.67, -0.22, 1.92), &[0.32, 0.64]),
    };
    Top { y: (0.875, 1.43), low, high, posts, open: false }
}

/// Saloon, hatchback or estate. Like all of them, without its wheels: see `rides::wheels`.
pub fn saloon(paint: Rgb, body: u32, style: u32) -> Shape {
    let hull = &SALOON;
    let mut m = hull.build(paint);
    let top = saloon_top(body);
    top.sides(&mut m, paint);
    top.roof(&mut m, if style % 5 == 3 { PAINT } else { paint });
    m.surface(Surface::Lit);
    for z in [-0.72, 0.34, 1.02] {
        hull.seam(&mut m, z, (0.05, 1.0));
    }
    for z in [0.18, 0.9] {
        m.cube(hull.on_side(z, 0.84) + Vec3::X * 0.008, v(0.03, 0.028, 0.14), CHROME);
    }
    hull.band(&mut m, (0.53, 0.575), 0.012, |z| z.abs() < 0.92, if style % 2 == 0 { CHROME } else { SEAL });
    for z in [-0.72, 0.34] {
        hull.parts(&mut m, z, (0.53, 0.575), 0.012);
    }
    let bumper = if style % 3 == 0 { CHROME } else { SEAL };
    hull.band(&mut m, (0.34, 0.50), 0.07, |z| z.abs() > 1.86, bumper);
    mirror_from(&mut m, v(0.81, 0.87, -0.66), v(0.84, 0.95, -0.66), paint);
    // Lamps, let into a dark strip that ends below the bonnet and goes round the corners.
    hull.band(&mut m, (0.515, 0.692), 0.012, |z| z < -1.98, SEAL);
    m.glowing();
    if style % 2 == 0 {
        m.surface(Surface::Lit);
        lamp(&mut m, v(0.64, 0.604, -2.155), 0.066, true, LAMP);
        m.glowing();
    } else {
        m.cube(v(0.62, 0.604, -2.135), v(0.32, 0.115, 0.10), LAMP);
    }
    hull.lens(&mut m, (0.612, 0.738), 0.415, End::X(0.485), 0.024, 0xFFB040);
    hull.lens(&mut m, (0.612, 0.738), 0.497, End::Z(1.965), 0.024, TAIL);
    m.surface(Surface::Lit);
    hull.lens(&mut m, (0.600, 0.750), 0.403, End::Z(1.950), 0.012, SEAL);
    m.mirrored();
    hull.underneath(&mut m, v(0.5, 0.27, 2.27), true);
    m.cube(v(0.0, 0.604, -2.16), v(0.84, 0.13, 0.04), RUBBER);
    for i in 0..9 {
        m.cube(v(-0.36 + i as f32 * 0.09, 0.604, -2.185), v(0.012, 0.12, 0.015), CHROME);
    }
    let text = ["GOLF 18", "TEE 4 2", "PUTT 88", "BOGEY 1"][style as usize % 4];
    plate::plain(&mut m, plate::place(CarKind::Sedan), text, plate::DEEP, SEAL);
    if body == 2 {
        // Roof rack, sometimes with something on it.
        for x in [-0.5, 0.5] {
            m.bar(v(x, 1.50, -0.05), v(x, 1.50, 1.75), 0.022, 5, CHROME);
            for z in [0.0, 0.85, 1.7] {
                m.bar(v(x, 1.42, z), v(x, 1.50, z), 0.018, 4, CHROME);
            }
        }
        // Across, for what lies on it.
        for z in [0.35, 1.25] {
            m.bar(v(-0.5, 1.50, z), v(0.5, 1.50, z), 0.018, 5, CHROME);
        }
        if style % 2 == 0 {
            m.block((1.515, 1.76), (0.36, 0.1, 1.3), (0.33, 0.14, 1.26), 0xB9775A);
            m.cube(v(0.0, 1.64, 0.4), v(0.74, 0.26, 0.05), DARK);
            m.cube(v(0.0, 1.64, 1.0), v(0.74, 0.26, 0.05), DARK);
        } else {
            surfboard(&mut m, v(0.0, 1.561, 0.525), v(0.25, 0.045, 1.375), 0x17A398, PAINT);
        }
    }
    m
}

pub const VAN: Hull = Hull {
    half: (0.98, 2.66),
    sill: 0.28,
    belt: &[(-2.66, 1.06), (-2.3, 1.16), (2.66, 1.18)],
    crown: 0.0,
    corners: (0.36, 0.16),
    arches: [(-1.62, 0.44), (1.62, 0.44)],
    axle: 0.36,
    flare: 0.015,
    hole: Some((0.82, -2.3, 2.4)),
    bed: None,
};

/// Two-tone camper with a rounded nose, curtains and a loaded roof.
pub fn van(paint: Rgb, style: u32) -> Shape {
    let hull = &VAN;
    let mut m = hull.build(paint);
    let top = Top {
        y: (1.17, 2.26),
        low: (0.94, -2.52, 2.62),
        high: (0.84, -2.02, 2.52),
        posts: &[0.03, 0.27, 0.51, 0.74],
        open: false,
    };
    top.above(&mut m, PAINT);
    top.line(&mut m, 0.004);
    top.roof(&mut m, PAINT);
    m.surface(Surface::Lit);
    // The wall between the tops of the windows and the roof.
    hull.band(&mut m, (1.10, 1.185), 0.07, |_| true, PAINT);
    hull.seam(&mut m, -1.0, (0.05, 1.0));
    hull.seam(&mut m, 0.2, (0.05, 1.0));
    hull.band(&mut m, (0.38, 0.56), 0.07, |z| z.abs() > 2.3, CHROME);
    hull.band(&mut m, (0.44, 0.50), 0.082, |z| z.abs() > 2.3, RUBBER);
    // A line of another color around it, the rail of the sliding door, and handles.
    let around = |z: f32| z.abs() < 1.1 || z.abs() > 2.15;
    hull.band(&mut m, (0.74, 0.80), 0.012, around, if style % 2 == 0 { ACCENT } else { PAINT });
    for z in [-1.0, 0.2] {
        hull.parts(&mut m, z, (0.74, 0.80), 0.012);
    }
    hull.band(&mut m, (1.0, 1.03), 0.014, |z| (0.25..2.1).contains(&z), SEAL);
    for z in [-1.18, 0.02] {
        m.cube(hull.on_side(z, 0.80) + Vec3::X * 0.012, v(0.035, 0.035, 0.17), CHROME);
    }
    mirror_from(&mut m, v(0.945, 1.18, -2.08), v(0.93, 1.41, -2.08), SEAL);
    lamp(&mut m, v(0.62, 0.84, -2.65), 0.13, true, LAMP);
    // Lamps at the back, three in a frame.
    m.cube(v(0.80, 0.90, 2.64), v(0.21, 0.42, 0.06), SEAL);
    m.glowing();
    m.cube(v(0.80, 0.99, 2.66), v(0.16, 0.19, 0.06), TAIL);
    m.cube(v(0.80, 0.825, 2.66), v(0.16, 0.09, 0.06), 0xFFB040);
    m.cube(v(0.80, 0.735, 2.66), v(0.16, 0.05, 0.06), LAMP);
    m.cube(v(0.62, 0.645, -2.665), v(0.20, 0.06, 0.04), 0xFFB040);
    m.surface(Surface::Lit);
    // The gap around the tailgate, and its hinges.
    m.cube(v(0.665, 0.84, 2.658), v(0.022, 0.52, 0.03), SEAL);
    m.cube(v(0.33, 0.585, 2.658), v(0.68, 0.022, 0.03), SEAL);
    m.cube(v(0.45, 2.285, 2.49), v(0.12, 0.06, 0.10), SEAL);
    m.bar(v(0.55, 2.24, 2.0), v(0.55, 2.34, 2.0), 0.02, 4, CHROME);
    m.bar(v(0.55, 2.24, -1.2), v(0.55, 2.34, -1.2), 0.02, 4, CHROME);
    m.mirrored();
    hull.underneath(&mut m, v(0.6, 0.30, 2.76), true);
    m.cube(v(0.0, 0.92, 2.67), v(0.34, 0.05, 0.05), CHROME);
    m.cube(v(0.0, 1.01, 2.66), v(0.60, 0.03, 0.03), CHROME);
    m.bar(v(0.04, 1.23, 2.64), v(0.52, 1.36, 2.63), 0.013, 4, RUBBER);
    m.bar(v(0.05, 1.165, 2.655), v(0.05, 1.236, 2.64), 0.017, 6, RUBBER);
    // A mouth under the badge, and wipers.
    m.cube(v(0.0, 0.61, -2.655), v(0.86, 0.08, 0.05), RUBBER);
    for i in 0..7 {
        m.cube(v(-0.36 + i as f32 * 0.12, 0.61, -2.685), v(0.02, 0.075, 0.02), CHROME);
    }
    for x in [-0.50, 0.08] {
        m.bar(v(x, 1.22, -2.535), v(x + 0.40, 1.36, -2.47), 0.012, 4, RUBBER);
        m.bar(v(x + 0.01, 1.165, -2.55), v(x + 0.01, 1.226, -2.535), 0.016, 6, RUBBER);
    }
    m.bar(v(0.6, 0.30, 2.45), v(0.6, 0.30, 2.72), 0.045, 8, CHROME);
    for z in [-1.2, -0.15, 0.9, 1.95] {
        m.bar(v(-0.58, 2.325, z), v(0.58, 2.325, z), 0.02, 4, CHROME);
    }
    if style % 3 == 1 {
        // The ladder to what is on the roof.
        for x in [0.42, 0.66] {
            m.bar(v(x, 1.06, 2.70), v(x, 2.36, 2.60), 0.018, 5, CHROME);
        }
        for i in 0..5 {
            let t = i as f32 / 5.0 + 0.1;
            m.bar(v(0.42, 1.06 + t * 1.3, 2.70 - t * 0.1), v(0.66, 1.06 + t * 1.3, 2.70 - t * 0.1), 0.015, 4, CHROME);
        }
    }
    // A round badge on the nose, spare wheel on some.
    let mut badge = Shape::new();
    badge.lathe(Vec3::ZERO, &[(0.21, 0.0), (0.208, 0.034), (0.186, 0.034), (0.182, 0.026), (0.0, 0.026)], 24, |i| if i < 3 { CHROME } else { paint });
    let mut flag = Shape::new();
    crate::signs::icon(&mut flag, crate::signs::Icon::Flag, Vec3::Z * 0.030, 0.25, (CHROME, CHROME));
    badge.add(&flag, Transform::from_rotation(Quat::from_rotation_x(-PI / 2.0) * Quat::from_rotation_z(PI)));
    m.add(&badge, Transform::from_xyz(0.0, 0.86, -2.65).with_rotation(Quat::from_rotation_x(-PI / 2.0)));
    plate::plain(&mut m, plate::place(CarKind::Van), ["VAN GOLF", "WIDE 4", "SLOW 1"][style as usize % 3], plate::DEEP, CHROME);
    for x in [-0.55, 0.55] {
        m.bar(v(x, 2.34, -1.4), v(x, 2.34, 2.2), 0.025, 5, CHROME);
    }
    if style % 2 == 0 {
        surfboard(&mut m, v(-0.265, 2.384, -0.2), v(0.25, 0.042, 1.5), ACCENT, 0x2A3A66);
        surfboard(&mut m, v(0.265, 2.384, 0.3), v(0.24, 0.042, 1.4), 0x17A398, PAINT);
    } else {
        // Each on two of the bars, and strapped down.
        for (x, wide, high, from, to, color) in [(-0.1, 0.42, 0.30, 0.75, 2.10, 0xC65A3A), (0.15, 0.36, 0.22, -1.35, 0.0, 0x5C8FB8)] {
            m.block_at(x, (2.343, 2.343 + high), (wide, from, to), (wide - 0.02, from + 0.02, to - 0.02), color);
            for z in [from + 0.33, to - 0.33] {
                m.cube(v(x, 2.343 + high / 2.0, z), v(wide * 2.0 + 0.02, high + 0.01, 0.05), DARK);
            }
        }
    }
    m
}

pub const CAB: Hull = Hull {
    half: (1.2, 1.2),
    sill: 0.5,
    belt: &[(-1.2, 1.62), (-0.9, 1.72), (1.2, 1.74)],
    crown: 0.0,
    corners: (0.32, 0.08),
    arches: [(0.0, 0.62), (0.0, 0.62)],
    axle: 0.5,
    flare: 0.03,
    hole: Some((1.0, -0.95, 1.0)),
    bed: None,
};

/// What holds the mirrors of the truck, on the right, from the middle of its cab.
pub const CAB_ARMS: [(Vec3, Vec3); 2] = [(Vec3::new(1.08, 1.99, -0.82), Vec3::new(1.34, 2.15, -0.88)), (Vec3::new(1.08, 2.62, -0.82), Vec3::new(1.34, 2.63, -0.88))];

/// A truck with a sleeper cab and a ribbed trailer that says who it works for.
pub fn truck(paint: Rgb, (body, stripe): (Rgb, Rgb), style: u32) -> Shape {
    let (w, h, l) = (1.25, 3.8, 7.5);
    let mut cab = CAB.build(paint);
    // One window in the door, and behind it the wall of the sleeper.
    let posts = &[0.02, 0.06, 0.10, 0.15, 0.19, 0.23, 0.27, 0.31, 0.35, 0.40, 0.44, 0.48];
    let top = Top { y: (1.73, 3.0), low: (1.14, -1.08, 1.16), high: (1.02, -0.66, 1.1), posts, open: false };
    top.sides(&mut cab, paint);
    // It is wider than the shoulder there, so the line has an underside.
    cab.skin(&[top.around(0.0, -0.07), top.around(0.0, 0.012)], |_, _| Some(SEAL));
    top.roof(&mut cab, paint);
    cab.surface(Surface::Lit);
    CAB.seam(&mut cab, -0.72, (0.1, 1.0));
    CAB.band(&mut cab, (0.48, 0.84), 0.10, |z| z < -0.6, CHROME);
    CAB.band(&mut cab, (1.26, 1.34), 0.014, |z| z.abs() < 0.85, stripe);
    lamp(&mut cab, v(0.86, 0.98, -1.19), 0.12, true, LAMP);
    housing(&mut cab, v(1.38, 2.39, -0.86), CAB_MIRROR, 0.12, SEAL);
    for (from, to) in CAB_ARMS {
        cab.bar(from, to, 0.018, 4, SEAL);
    }
    cab.mirrored();
    cab.cube(v(0.0, 1.22, -1.2), v(1.3, 0.62, 0.05), RUBBER);
    for i in 0..6 {
        cab.cube(v(0.0, 0.98 + i as f32 * 0.096, -1.235), v(1.26, 0.03, 0.03), CHROME);
    }
    // Lamps along the roof, and a deflector that carries the air over the trailer.
    cab.glowing();
    for i in 0..5 {
        cab.cube(v(-0.6 + i as f32 * 0.3, 3.02, -0.55), v(0.13, 0.07, 0.08), 0xFFB040);
    }
    cab.surface(Surface::Paint);
    cab.block((2.98, 3.62), (0.98, -0.5, 1.1), (0.92, 0.75, 1.1), paint);

    let mut m = Shape::new();
    m.add(&cab, Transform::from_xyz(0.0, 0.0, -l + 1.2));
    m.surface(Surface::Lit);
    let (front, back) = (-l + 2.75, l);
    m.cube(v(0.0, 0.88, 0.7), v(w * 1.0, 0.3, l * 1.74), RUBBER);
    // The floor of the trailer, and the axles, each hung from the frame.
    m.tub(0.0, (1.01, 1.085), (w - 0.08, front + 0.04, back - 0.04), (w - 0.05, front + 0.01, back - 0.01), SEAL);
    for z in [-4.1, 4.2, 5.3, 6.4] {
        m.bar(v(-1.0, 0.5, z), v(1.0, 0.5, z), 0.07, 6, IRON);
        for side in [-1.0, 1.0] {
            m.tub(side * 0.50, (0.42, 0.74), (0.05, z - 0.09, z + 0.09), (0.05, z - 0.26, z + 0.26), IRON);
        }
    }
    m.block((1.08, h), (w, front, back), (w, front, back), body);
    m.block((h, h + 0.03), (w * 0.97, front + 0.05, back - 0.05), (w * 0.95, front + 0.1, back - 0.1), PAINT);
    let long = back - front;
    for side in [-1.0, 1.0] {
        // Ribs above and below a painted panel.
        for i in 0..23 {
            let z = front + 0.3 + i as f32 * (long - 0.6) / 22.0;
            for (y, tall) in [(1.42, 0.52), (3.36, 0.62)] {
                m.cube(v(side * (w + 0.008), y, z), v(0.03, tall, 0.06), body);
            }
        }
        m.cube(v(side * (w + 0.015), 2.36, (front + back) / 2.0), v(0.03, 1.30, long - 0.24), stripe);
        for y in [1.12, h - 0.04] {
            m.cube(v(side * w, y, (front + back) / 2.0), v(0.06, 0.1, long + 0.02), CHROME);
        }
        // The name is as high as the panel lets it be. What they do is only for those who drive beside it.
        // It is two centimeters in front of it, or dents would push the panel through letters this large.
        let (name, face, line) = hauler(style);
        let turn = Quat::from_rotation_y(side * PI / 2.0);
        for (words, y) in [(livery::plain(face, name, 0.72, 9.0, body), 2.50), (livery::plain(Face::Road, line, 0.17, 8.0, body), 1.89)] {
            m.add(&words, Transform::from_xyz(side * (w + 0.050), y, (front + back) / 2.0).with_rotation(turn));
        }
        // A guard rail on posts, mud flaps that hang from the floor, and tank.
        for z in [-0.7, 1.2, 3.1] {
            m.cube(v(side * (w - 0.065), 0.90, z), v(0.03, 0.40, 0.07), RUBBER);
        }
        m.cube(v(side * (w - 0.06), 0.72, 1.2), v(0.05, 0.08, 4.6), CHROME);
        m.cube(v(side * (w - 0.22), 0.60, l - 0.52), v(0.42, 0.98, 0.03), RUBBER);
        m.bar(v(side * 0.86, 0.72, -l + 4.1), v(side * 0.86, 0.72, -l + 5.3), 0.26, 12, CHROME);
        m.bar(v(side * 1.02, 0.9, -l + 2.55), v(side * 1.02, 3.75, -l + 2.55), 0.07, 8, CHROME);
        m.bar(v(side * 1.02, 1.45, -l + 2.55), v(side * 1.0, 1.45, -l + 2.36), 0.025, 6, RUBBER);
        m.bar(v(side * 1.02, 2.70, -l + 2.55), v(side * 0.94, 2.70, -l + 2.27), 0.025, 6, RUBBER);
    }
    // The back doors, with bars, and over them boards with a warning and the name again.
    m.cube(v(0.0, 2.42, l + 0.01), v(w * 1.9, 2.5, 0.03), body);
    m.cube(v(0.0, 2.42, l + 0.025), v(0.03, 2.49, 0.02), SEAL);
    // Each door has its half of them.
    for side in [-1.0, 1.0] {
        let half = |wide: f32| (side * (wide + 0.03) / 4.0, (wide - 0.03) / 2.0);
        let ((name, long), (joke, short)) = (half(w * 1.8), half(1.9));
        m.cube(v(name, 2.72, l + 0.07), v(long, 0.80, 0.06), stripe);
        m.cube(v(joke, 1.62, l + 0.07), v(short, 0.30, 0.06), PAINT);
    }
    let (name, face, _) = hauler(style);
    m.add(&livery::halves(face, name, 0.34, 1.98, 0.11, body), Transform::from_xyz(0.0, 2.72, l + 0.112));
    let joke = ["PLAYING THROUGH", "HONK IF PAR", "CADDIE ON BOARD"][style as usize % 3];
    m.add(&livery::halves(Face::Road, joke, 0.15, 1.7, 0.09, DARK), Transform::from_xyz(0.0, 1.62, l + 0.112));
    for x in [-0.72, -0.3, 0.3, 0.72] {
        m.bar(v(x, 1.2, l + 0.06), v(x, 3.62, l + 0.06), 0.022, 5, CHROME);
    }
    // The end of its frame carries the bumper, the lamps and the plate.
    m.cube(v(0.0, 0.90, l - 0.07), v(w * 1.88, 0.40, 0.16), RUBBER);
    m.cube(v(0.0, 0.66, l - 0.02), v(w * 1.92, 0.15, 0.12), CHROME);
    // The two up at the cab are for show: behind the trailer nobody would see what comes out of them.
    for side in [-1.0, 1.0] {
        m.bar(v(side * 0.86, 0.42, l - 0.7), v(side * 0.86, 0.42, l + 0.06), 0.08, 8, CHROME);
    }
    for i in 0..8 {
        m.cube(v(-1.05 + i as f32 * 0.3, 0.66, l + 0.045), v(0.15, 0.13, 0.01), if i % 2 == 0 { ACCENT } else { DARK });
    }
    m.cube(v(0.0, 0.94, l - 0.05), v(0.68, 0.26, 0.14), SEAL);
    plate::pocket(&mut m, plate::place(CarKind::Truck), SEAL);
    m.glowing();
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.95, 0.92, l + 0.03), v(0.44, 0.16, 0.05), TAIL);
        m.cube(v(side * 0.60, 0.92, l + 0.03), v(0.16, 0.16, 0.05), 0xFFB040);
        for i in 0..5 {
            m.cube(v(side * (w + 0.02), 1.02, front + 0.6 + i as f32 * 2.6), v(0.03, 0.08, 0.14), 0xFFB040);
        }
    }
    m.surface(Surface::Lit);
    m
}
