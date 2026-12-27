//! Things folded out of flat sheet: faces by their corners, turned outward by a rough direction, so that nobody has to
//! count round them. For what is all planes and hard edges, which `Hull` and `skin` would only round off.

use bevy::prelude::*;
use std::f32::consts::TAU;

use crate::art::{Rgb, Shape, Surface};

/// What the following faces are made of.
#[derive(Clone, Copy, PartialEq)]
pub enum Of {
    Lit,
    Paint,
    Glass,
    Chrome,
    /// Ignores light: lamps, and what is written in light.
    Glow,
    Indoors,
}

pub struct Fold {
    pub m: Shape,
    /// Whatever is drawn is also drawn on the left, so only the right half has to be.
    pub both: bool,
}

/// The six sides of a box whose corners are counted as `cube` and `block` make them.
const BOX: [[usize; 4]; 6] = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]];

pub fn middle(points: &[Vec3]) -> Vec3 {
    points.iter().sum::<Vec3>() / points.len() as f32
}

/// Where a flat face looks, of the two ways the one that is more like `out`.
pub fn normal(points: &[Vec3], out: Vec3) -> Vec3 {
    let n: Vec3 = (1..points.len() - 1).map(|i| (points[i] - points[0]).cross(points[i + 1] - points[0])).sum();
    let n = n.normalize_or_zero();
    if n.dot(out) >= 0.0 { n } else { -n }
}

/// The part of a flat shape where `keep` is not below zero.
pub fn clip(shape: &[Vec2], keep: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    for (i, &p) in shape.iter().enumerate() {
        let q = shape[(i + 1) % shape.len()];
        let (a, b) = (keep(p), keep(q));
        if a >= 0.0 {
            out.push(p);
        }
        if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
            out.push(p + (q - p) * (a / (a - b)));
        }
    }
    out
}

/// The part of it between two values of its first (0) or second (1) number.
pub fn band(shape: &[Vec2], low: f32, high: f32, which: usize) -> Vec<Vec2> {
    clip(&clip(shape, |p| p[which] - low), |p| high - p[which])
}

pub fn area(shape: &[Vec2]) -> f32 {
    (0..shape.len()).map(|i| shape[i].perp_dot(shape[(i + 1) % shape.len()])).sum::<f32>().abs() / 2.0
}

/// Whether there is anything left of it after a cut.
pub fn is_some(shape: &[Vec2]) -> bool {
    shape.len() > 2 && area(shape) > 1e-5
}

/// The same flat face with every edge moved inward, each by its own distance: the first is that of the edge from the first
/// corner to the second.
pub fn inset(points: &[Vec3], by: &[f32]) -> Vec<Vec3> {
    let (n, m, count) = (normal(points, Vec3::ONE), middle(points), points.len());
    let lines: Vec<(Vec3, Vec3)> = (0..count)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % count]);
            let along = (b - a).normalize();
            let inward = n.cross(along);
            let inward = if inward.dot(m - a) < 0.0 { -inward } else { inward };
            (a + inward * by[i % by.len()], along)
        })
        .collect();
    (0..count)
        .map(|i| {
            let ((a, e), (b, f)) = (lines[(i + count - 1) % count], lines[i]);
            let g = f.cross(n);
            a + e * ((b - a).dot(g) / e.dot(g))
        })
        .collect()
}

/// A flat line of some width through points on a sheet, with its corners cut as a frame's are. `left` and `right` of
/// it, corner by corner.
pub fn stroke(points: &[Vec2], width: f32, closed: bool) -> Vec<[Vec2; 2]> {
    let count = points.len();
    let across = |a: Vec2, b: Vec2| (b - a).normalize().perp();
    (0..count)
        .map(|i| {
            let before = (closed || i > 0).then(|| across(points[(i + count - 1) % count], points[i]));
            let after = (closed || i + 1 < count).then(|| across(points[i], points[(i + 1) % count]));
            let (a, b) = (before.or(after).unwrap_or(Vec2::Y), after.or(before).unwrap_or(Vec2::Y));
            let miter = (a + b).normalize_or(a);
            let out = miter * (1.0 / miter.dot(a).max(1e-3)).min(2.2) * width / 2.0;
            [points[i] + out, points[i] - out]
        })
        .collect()
}

impl Default for Fold {
    fn default() -> Self {
        Self::new()
    }
}

impl Fold {
    pub fn new() -> Self {
        Self { m: Shape::new(), both: false }
    }

    pub fn of(&mut self, what: Of) -> &mut Self {
        match what {
            Of::Lit => self.m.lit(),
            Of::Paint => self.m.surface(Surface::Paint),
            Of::Glass => self.m.surface(Surface::Glass),
            Of::Chrome => self.m.surface(Surface::Chrome),
            Of::Glow => self.m.glowing(),
            Of::Indoors => self.m.indoors(),
        };
        self
    }

    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Rgb) {
        self.m.tri(a, b, c, color);
        if self.both {
            let across = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
            self.m.tri(across(a), across(c), across(b), color);
        }
    }

    /// Any flat face without dents, seen from where `out` roughly is.
    pub fn poly(&mut self, points: &[Vec3], color: Rgb, out: Vec3) -> &mut Self {
        if points.len() < 3 {
            return self;
        }
        let n: Vec3 = (1..points.len() - 1).map(|i| (points[i] - points[0]).cross(points[i + 1] - points[0])).sum();
        let turned = n.dot(out) < 0.0;
        let at = |i: usize| if turned { points[points.len() - 1 - i] } else { points[i] };
        for i in 1..points.len() - 1 {
            self.tri(at(0), at(i), at(i + 1), color);
        }
        self
    }

    /// A closed body without dents: its corners, and its faces as numbers of those.
    pub fn solid(&mut self, corners: &[Vec3], faces: &[&[usize]], color: Rgb) -> &mut Self {
        let mid = middle(corners);
        for face in faces {
            let points: Vec<Vec3> = face.iter().map(|&i| corners[i]).collect();
            self.poly(&points, color, middle(&points) - mid);
        }
        self
    }

    /// A box by its middle and its whole size.
    pub fn cube(&mut self, at: Vec3, size: Vec3, color: Rgb) -> &mut Self {
        self.slanted(at, [Vec3::X, Vec3::Y, Vec3::Z], [(-size.x / 2.0, size.x / 2.0), (-size.y / 2.0, size.y / 2.0), (-size.z / 2.0, size.z / 2.0)], color)
    }

    /// A box in directions of its own: from where, along what, and from where to where along each.
    pub fn slanted(&mut self, from: Vec3, along: [Vec3; 3], reach: [(f32, f32); 3], color: Rgb) -> &mut Self {
        let mut corners = Vec::with_capacity(8);
        for i in [reach[0].0, reach[0].1] {
            for j in [reach[1].0, reach[1].1] {
                for k in [reach[2].0, reach[2].1] {
                    corners.push(from + along[0] * i + along[1] * j + along[2] * k);
                }
            }
        }
        let faces: Vec<&[usize]> = BOX.iter().map(|f| &f[..]).collect();
        self.solid(&corners, &faces, color)
    }

    /// A rod with flat ends, which may be thinner at its far one.
    pub fn rod(&mut self, from: Vec3, to: Vec3, radius: (f32, f32), sides: usize, color: Rgb) -> &mut Self {
        let along = (to - from).normalize();
        let u = along.cross(if along.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize();
        let w = along.cross(u);
        let way = |t: f32| u * t.cos() + w * t.sin();
        let ring = |at: Vec3, r: f32| -> Vec<Vec3> { (0..sides).map(|i| at + way(i as f32 * TAU / sides as f32) * r).collect() };
        let (a, b) = (ring(from, radius.0), ring(to, radius.1));
        for i in 0..sides {
            let j = (i + 1) % sides;
            self.poly(&[a[i], a[j], b[j], b[i]], color, way((i as f32 + 0.5) * TAU / sides as f32));
        }
        self.poly(&a, color, -along).poly(&b, color, along)
    }

    /// Something turned, such as a wheel: rings of (radius, x) from the inside round the outside, and a color for each
    /// step between two of them. Its axle runs along x and its outside is at +x.
    pub fn lathe(&mut self, rings: &[(f32, f32)], colors: &[Rgb], sides: usize) -> &mut Self {
        let at = |(r, x): (f32, f32), i: usize| {
            let a = i as f32 * TAU / sides as f32;
            Vec3::new(x, r * a.cos(), r * a.sin())
        };
        for (k, two) in rings.windows(2).enumerate() {
            let (from, to) = (two[0], two[1]);
            let (up, out) = (to.1 - from.1, from.0 - to.0);
            for i in 0..sides {
                let t = (i as f32 + 0.5) * TAU / sides as f32;
                let mut face = vec![at(from, i), at(from, i + 1), at(to, i + 1), at(to, i)];
                if to.0 < 1e-4 {
                    face.truncate(3);
                }
                if from.0 < 1e-4 {
                    face.remove(1);
                }
                self.poly(&face, colors[k], Vec3::new(out, up * t.cos(), up * t.sin()));
            }
        }
        self
    }

    /// An opening cut into a face: a frame on the surface, as wide as `frame` says for each edge and in its colors, dark
    /// walls, and a floor `deep` below. A frame in the color of the walls is as matt as they are. Leaves paint behind.
    pub fn sunk(&mut self, points: &[Vec3], out: Vec3, deep: f32, floor: (Of, Rgb), wall: Rgb, frame: Option<(&[f32], &[Rgb], Of)>) -> &mut Self {
        let (n, mid, count) = (normal(points, out), middle(points), points.len());
        let inner = match frame {
            Some((wide, colors, of)) => {
                let inner = inset(points, wide);
                for i in 0..count {
                    let (j, color) = ((i + 1) % count, colors[i % colors.len()]);
                    self.of(if color == wall { Of::Lit } else { of });
                    self.poly(&[points[i], points[j], inner[j], inner[i]], color, n);
                }
                inner
            }
            None => points.to_vec(),
        };
        let below: Vec<Vec3> = inner.iter().map(|p| *p - n * deep).collect();
        self.of(Of::Lit);
        for i in 0..count {
            let j = (i + 1) % count;
            let face = [inner[i], inner[j], below[j], below[i]];
            self.poly(&face, wall, mid - middle(&face));
        }
        self.of(floor.0).poly(&below, floor.1, n);
        self.of(Of::Paint)
    }
}
