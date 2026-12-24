//! Draws the films: flat paper on a flat screen, as from a hand that pushes it about under a camera. All of a picture is
//! one shape that is drawn anew a dozen times a second, so whatever leaves the picture is really cut off at its edge.

use bevy::math::Affine2;

use super::*;

/// Half as wide and high as the picture, in the units of the films.
pub const EDGE: Vec2 = Vec2::new(8.0, 4.5);
/// How far each piece of paper lies above the last one, in meters.
const PAPER: f32 = 0.004;

type Letters = Vec<[Vec2; 3]>;

/// Words that have been cut out once are kept.
#[derive(Default)]
pub struct Words(Vec<((Face, &'static str, u32, u32), Letters)>);

impl Words {
    fn cut(&mut self, face: Face, text: &'static str, size: f32, most: f32) -> &Letters {
        let key = (face, text, (size * 100.0) as u32, (most * 100.0) as u32);
        let i = self.0.iter().position(|w| w.0 == key).unwrap_or_else(|| {
            let mut m = Shape::new();
            write(&mut m, face, text, Vec3::ZERO, size, most, 0xFFFFFF);
            self.0.push((key, m.faces().map(|f| f.at.map(|p| p.truncate())).collect()));
            self.0.len() - 1
        });
        &self.0[i].1
    }
}

pub struct Pen<'a> {
    out: &'a mut Shape,
    words: &'a mut Words,
    /// Meters for one unit, and where the middle of the picture is.
    size: f32,
    place: Affine2,
    layer: u32,
    /// Everything in this color, for the shadow of a piece.
    tint: Option<Rgb>,
    edge: Vec2,
}

impl<'a> Pen<'a> {
    pub fn new(out: &'a mut Shape, words: &'a mut Words, size: f32, edge: Vec2) -> Self {
        Self { out, words, size, place: Affine2::IDENTITY, layer: 0, tint: None, edge }
    }

    /// Draws with its own middle, turned and stretched.
    pub fn at(&mut self, x: f32, y: f32, turn: f32, scale: (f32, f32), draw: impl FnOnce(&mut Self)) {
        let before = self.place;
        self.place = before * Affine2::from_scale_angle_translation(scale.into(), turn, Vec2::new(x, y));
        draw(self);
        self.place = before;
    }

    /// The same with a shadow under it, as the light comes from the upper left.
    pub fn paper(&mut self, x: f32, y: f32, turn: f32, scale: (f32, f32), shadow: Rgb, draw: impl Fn(&mut Self)) {
        let before = self.tint;
        self.tint = Some(before.unwrap_or(shadow));
        self.at(x + 0.07, y - 0.07, turn, scale, &draw);
        self.tint = before;
        self.at(x, y, turn, scale, draw);
    }

    fn put(&mut self, mut points: Vec<Vec2>, color: Rgb) {
        // Cut along all four edges of the picture.
        for (axis, sign) in [(Vec2::X, 1.0), (Vec2::X, -1.0), (Vec2::Y, 1.0), (Vec2::Y, -1.0)] {
            let most = self.edge.dot(axis);
            let over = |p: Vec2| p.dot(axis) * sign - most;
            if points.iter().all(|p| over(*p) <= 0.0) {
                continue;
            }
            let mut kept = Vec::with_capacity(points.len() + 2);
            for (i, &a) in points.iter().enumerate() {
                let b = points[(i + 1) % points.len()];
                let (from, to) = (over(a), over(b));
                if from <= 0.0 {
                    kept.push(a);
                }
                if (from <= 0.0) != (to <= 0.0) {
                    kept.push(a.lerp(b, from / (from - to)));
                }
            }
            points = kept;
        }
        if points.len() < 3 {
            return;
        }
        let area: f32 = (0..points.len()).map(|i| points[i].perp_dot(points[(i + 1) % points.len()])).sum();
        if area < 0.0 {
            points.reverse();
        }
        let z = self.layer as f32 * PAPER;
        let p = |i: usize| (points[i] * self.size).extend(z);
        for i in 1..points.len() - 1 {
            self.out.tri(p(0), p(i), p(i + 1), self.tint.unwrap_or(color));
        }
    }

    /// A piece without corners that go inwards.
    pub fn poly(&mut self, points: &[(f32, f32)], color: Rgb) {
        self.layer += 1;
        let points = points.iter().map(|&p| self.place.transform_point2(p.into())).collect();
        self.put(points, color);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgb) {
        let (w, h) = (w / 2.0, h / 2.0);
        self.poly(&[(x - w, y - h), (x + w, y - h), (x + w, y + h), (x - w, y + h)], color);
    }

    pub fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, color: Rgb) {
        let points: Vec<_> = (0..20).map(|i| Vec2::from_angle(i as f32 / 20.0 * TAU)).map(|p| (x + p.x * rx, y + p.y * ry)).collect();
        self.poly(&points, color);
    }

    pub fn dot(&mut self, x: f32, y: f32, r: f32, color: Rgb) {
        self.oval(x, y, r, r, color);
    }

    /// Part of a ring, from one angle to another.
    pub fn arc(&mut self, x: f32, y: f32, (inner, outer): (f32, f32), (from, to): (f32, f32), color: Rgb) {
        self.layer += 1;
        let steps = (((to - from).abs() / 0.22).ceil() as i32).max(1);
        let p = |r: f32, i: i32| self.place.transform_point2(Vec2::new(x, y) + Vec2::from_angle(mix(from, to, i as f32 / steps as f32)) * r);
        for quad in (0..steps).map(|i| vec![p(inner, i), p(outer, i), p(outer, i + 1), p(inner, i + 1)]).collect::<Vec<_>>() {
            self.put(quad, color);
        }
    }

    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), wide: f32, color: Rgb) {
        let (p, q) = (Vec2::from(a), Vec2::from(b));
        let side = (q - p).normalize_or(Vec2::X).perp() * wide / 2.0;
        self.poly(&[(p - side).into(), (q - side).into(), (q + side).into(), (p + side).into()], color);
    }

    /// Words around their middle.
    pub fn text(&mut self, face: Face, text: &'static str, x: f32, y: f32, size: f32, most: f32, color: Rgb) {
        self.layer += 1;
        let place = self.place * Affine2::from_translation(Vec2::new(x, y));
        // What is on the screen for long is worth the memory, and there are not that many.
        let words: Vec<_> = self.words.cut(face, text, size, most).iter().map(|t| t.map(|p| place.transform_point2(p)).to_vec()).collect();
        for triangle in words {
            self.put(triangle, color);
        }
    }

    pub fn fill(&mut self, color: Rgb) {
        let (x, y) = self.edge.into();
        self.layer += 1;
        self.put(vec![Vec2::new(-x, -y), Vec2::new(x, -y), Vec2::new(x, y), Vec2::new(-x, y)], color);
    }
}
