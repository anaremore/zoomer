//! Little pictures for signs, of two colors each: what they are drawn in, and what is on top of that.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::art::{Rgb, Shape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Ball,
    Flag,
    Sun,
    Moon,
    Star,
    Palm,
    Wave,
    Cup,
    Cone,
    Fish,
    Cactus,
    Mirror,
    Car,
    Bed,
    Bowl,
    Umbrella,
    Eye,
    Echo,
    Pump,
    Mountain,
    Spiral,
    Spring,
    Tire,
    Drum,
    Coin,
    Phone,
    Drop,
    Leg,
    Polish,
    Paw,
    Tomato,
    Pizza,
    Soda,
    Taco,
    Shovel,
    Plane,
    Cloud,
    Bale,
    Bell,
    Bolt,
    Ticket,
}

/// Draws within a square from -1 to 1.
struct Pen<'a> {
    m: &'a mut Shape,
    at: Vec3,
    size: f32,
}

impl Pen<'_> {
    /// The higher the layer, the further in front.
    fn p(&self, (x, y): (f32, f32), layer: i32) -> Vec3 {
        self.at + Vec3::new(x * self.size, y * self.size, layer as f32 * 0.012)
    }

    /// An area whose first corner sees all the others, counter-clockwise.
    fn area(&mut self, points: &[(f32, f32)], layer: i32, color: Rgb) {
        for i in 1..points.len() - 1 {
            let (a, b, c) = (self.p(points[0], layer), self.p(points[i], layer), self.p(points[i + 1], layer));
            self.m.tri(a, b, c, color);
        }
    }

    fn oval(&mut self, (x, y): (f32, f32), (w, h): (f32, f32), layer: i32, color: Rgb) {
        let count = if w.max(h) > 0.45 { 20 } else { 10 };
        let points: Vec<_> = (0..count).map(|i| i as f32 / count as f32 * TAU).map(|a| (x + a.cos() * w, y + a.sin() * h)).collect();
        self.area(&points, layer, color);
    }

    fn dot(&mut self, at: (f32, f32), r: f32, layer: i32, color: Rgb) {
        self.oval(at, (r, r), layer, color);
    }

    fn line(&mut self, points: &[(f32, f32)], thick: f32, layer: i32, color: Rgb) {
        let more = if points.len() > 6 { 0.12 } else { 0.8 };
        for ends in points.windows(2) {
            let (a, b) = (Vec2::from(ends[0]), Vec2::from(ends[1]));
            let way = (b - a).normalize_or_zero() * thick / 2.0;
            // A little longer, so that there is no gap at a bend.
            let (a, b, out) = (a - way * more, b + way * more, way.perp());
            self.area(&[a - out, b - out, b + out, a + out].map(|p| (p.x, p.y)), layer, color);
        }
    }

    /// Part of a circle, in turns from the right.
    fn arc(&mut self, (x, y): (f32, f32), r: f32, (from, to): (f32, f32), thick: f32, layer: i32, color: Rgb) {
        let steps = ((to - from).abs() * 20.0 * r.max(0.4)).ceil().max(4.0) as i32;
        let points: Vec<_> = (0..=steps).map(|i| (from + (to - from) * i as f32 / steps as f32) * TAU).map(|a| (x + a.cos() * r, y + a.sin() * r)).collect();
        self.line(&points, thick, layer, color);
    }

    fn star(&mut self, at: (f32, f32), r: f32, layer: i32, color: Rgb) {
        let points: Vec<_> = (0..10).map(|i| (i as f32 / 10.0 * TAU + PI / 2.0, if i % 2 == 0 { r } else { r * 0.45 })).map(|(a, r)| (at.0 + a.cos() * r, at.1 + a.sin() * r)).collect();
        for i in 0..10 {
            self.area(&[at, points[i], points[(i + 1) % 10]], layer, color);
        }
    }

    fn steam(&mut self, x: f32, y: f32, layer: i32, color: Rgb) {
        self.line(&[(x, y), (x + 0.1, y + 0.13), (x - 0.02, y + 0.27), (x + 0.08, y + 0.4)], 0.09, layer, color);
    }
}

/// An arrow as long as `size` that points right, turned to the left by `turn`.
pub fn arrow(m: &mut Shape, at: Vec3, size: f32, turn: f32, color: Rgb) {
    let way = Quat::from_rotation_z(turn);
    let p = |x: f32, y: f32| at + way * Vec3::new(x * size, y * size, 0.0);
    m.quad(p(-0.5, -0.11), p(0.08, -0.11), p(0.08, 0.11), p(-0.5, 0.11), color);
    m.tri(p(-0.02, -0.38), p(0.5, 0.0), p(0.08, 0.0), color).tri(p(0.08, 0.0), p(0.5, 0.0), p(-0.02, 0.38), color);
    m.tri(p(-0.02, -0.38), p(0.08, 0.0), p(0.08, -0.11), color).tri(p(0.08, 0.0), p(-0.02, 0.38), p(0.08, 0.11), color);
}

/// Draws a picture as wide and high as `size`, in `ink` with `mark` on top of it.
pub fn icon(m: &mut Shape, which: Icon, at: Vec3, size: f32, (ink, mark): (Rgb, Rgb)) {
    let mut d = Pen { m, at, size: size / 2.0 };
    match which {
        Icon::Ball => {
            d.dot((0.0, 0.0), 0.9, 0, ink);
            for i in 0..12 {
                let (a, r) = (i as f32 * 2.4, 0.2 * (i as f32).sqrt());
                d.dot((a.cos() * r + 0.08, a.sin() * r - 0.08), 0.075, 1, mark);
            }
        }
        Icon::Flag => {
            d.oval((0.0, -0.72), (0.9, 0.24), 0, ink);
            d.oval((-0.2, -0.7), (0.2, 0.07), 1, mark);
            d.line(&[(-0.2, -0.7), (-0.2, 0.92)], 0.11, 2, ink);
            d.area(&[(-0.14, 0.18), (0.78, 0.55), (-0.14, 0.92)], 1, ink);
        }
        Icon::Sun => {
            d.dot((0.0, 0.0), 0.5, 0, ink);
            for i in 0..12 {
                let at = |k: f32, r: f32| {
                    let (sin, cos) = ((i as f32 + k) / 12.0 * TAU).sin_cos();
                    (cos * r, sin * r)
                };
                d.area(&[at(-0.3, 0.6), at(0.0, 0.95), at(0.3, 0.6)], 0, ink);
            }
        }
        Icon::Moon => {
            // Two circles through the same two points.
            for i in 0..14 {
                let edge = |i: i32| {
                    let t = i as f32 / 14.0;
                    let (a, b) = ((0.14 + t * 0.72) * TAU, (0.21 + t * 0.58) * TAU);
                    let outer = Vec2::from_angle(a) * 0.9;
                    let inner = Vec2::from_angle(b);
                    let middle = 0.9 * (0.14 * TAU).cos();
                    let r = 0.9 * (0.14 * TAU).sin() / (0.21 * TAU).sin();
                    ((outer.x, outer.y), (middle - r * (0.21 * TAU).cos() + inner.x * r, inner.y * r))
                };
                let (a, b) = (edge(i), edge(i + 1));
                d.area(&[a.1, a.0, b.0, b.1], 0, ink);
            }
            d.star((0.5, 0.1), 0.3, 0, ink);
        }
        Icon::Star => d.star((0.0, -0.05), 0.98, 0, ink),
        Icon::Palm => {
            d.oval((0.0, -0.84), (0.62, 0.14), 0, ink);
            d.line(&[(0.14, -0.84), (0.04, -0.4), (0.0, 0.0), (0.05, 0.34)], 0.16, 0, ink);
            for (x, y, up) in [(0.95, 0.12, 0.46), (0.72, 0.78, 0.34), (-0.86, 0.12, 0.46), (-0.62, 0.78, 0.34), (0.05, 0.98, 0.0)] {
                let (a, b) = (Vec2::new(0.05, 0.36), Vec2::new(x, y));
                let (middle, out) = (a.lerp(b, 0.5) + Vec2::Y * up * 0.45, (b - a).normalize().perp() * 0.13);
                let q = [a, middle - out, b, middle + out].map(|p| (p.x, p.y));
                d.area(&q, 1, ink);
            }
        }
        Icon::Wave => {
            for (y, layer) in [(0.28, 0), (-0.16, 0), (-0.6, 0)] {
                for x in [-0.6, 0.0, 0.6] {
                    d.arc((x, y), 0.3, (0.5, 1.0), 0.17, layer, ink);
                }
            }
            d.dot((0.42, 0.72), 0.2, 0, ink);
        }
        Icon::Cup => {
            d.oval((-0.1, -0.76), (0.82, 0.13), 0, ink);
            d.arc((0.5, -0.18), 0.27, (-0.25, 0.25), 0.14, 0, ink);
            d.area(&[(-0.34, -0.68), (0.14, -0.68), (0.42, -0.4), (0.5, 0.14), (-0.7, 0.14), (-0.62, -0.4)], 0, ink);
            for x in [-0.42, -0.12, 0.18] {
                d.steam(x, 0.34, 0, ink);
            }
        }
        Icon::Cone => {
            d.area(&[(0.0, -0.98), (0.46, 0.02), (-0.46, 0.02)], 0, mark);
            d.line(&[(-0.3, -0.3), (0.26, -0.04)], 0.06, 1, ink);
            d.line(&[(-0.16, -0.62), (0.4, -0.12)], 0.06, 1, ink);
            d.dot((-0.27, 0.26), 0.36, 2, ink);
            d.dot((0.27, 0.26), 0.36, 2, ink);
            d.dot((0.0, 0.58), 0.36, 2, ink);
            d.dot((0.04, 0.94), 0.11, 3, mark);
        }
        Icon::Fish => {
            d.oval((0.14, 0.0), (0.76, 0.44), 0, ink);
            d.area(&[(-0.42, 0.0), (-0.96, 0.46), (-0.8, 0.0), (-0.96, -0.46)], 0, ink);
            d.dot((0.54, 0.1), 0.09, 1, mark);
            d.arc((0.0, 0.0), 0.3, (-0.15, 0.15), 0.07, 1, mark);
        }
        Icon::Cactus => {
            d.oval((0.0, -0.86), (0.7, 0.12), 0, ink);
            d.line(&[(0.0, -0.84), (0.0, 0.72)], 0.38, 0, ink);
            d.dot((0.0, 0.76), 0.19, 0, ink);
            for (side, low, high) in [(-1.0f32, -0.2, 0.36), (1.0, -0.4, 0.14)] {
                d.line(&[(0.0, low), (side * 0.58, low), (side * 0.58, high)], 0.25, 0, ink);
                d.dot((side * 0.58, high + 0.08), 0.125, 0, ink);
            }
            for y in [-0.5, -0.1, 0.3] {
                d.line(&[(-0.05, y), (-0.05, y + 0.16)], 0.06, 1, mark);
            }
        }
        Icon::Mirror => {
            d.line(&[(-0.95, -0.5), (-0.4, -0.3)], 0.2, 0, ink);
            d.area(&[(-0.5, -0.5), (0.74, -0.6), (0.94, -0.4), (0.94, 0.4), (0.74, 0.6), (-0.4, 0.6), (-0.6, 0.4)], 0, ink);
            d.area(&[(-0.36, -0.34), (0.7, -0.42), (0.76, -0.3), (0.76, 0.3), (0.68, 0.42), (-0.32, 0.42), (-0.42, 0.3)], 1, mark);
            d.line(&[(0.0, -0.2), (0.3, 0.3)], 0.1, 2, ink);
            d.line(&[(0.24, -0.2), (0.44, 0.14)], 0.07, 2, ink);
        }
        Icon::Car => {
            d.area(&[(0.0, -0.42), (0.95, -0.42), (0.95, 0.0), (0.6, 0.12), (0.3, 0.52), (-0.42, 0.52), (-0.66, 0.1), (-0.95, 0.04), (-0.95, -0.42)], 0, ink);
            d.area(&[(-0.02, 0.12), (0.4, 0.12), (0.22, 0.4), (-0.02, 0.4)], 1, mark);
            d.area(&[(-0.5, 0.12), (-0.12, 0.12), (-0.12, 0.4), (-0.35, 0.4)], 1, mark);
            for x in [-0.52, 0.54] {
                d.dot((x, -0.42), 0.27, 2, mark);
                d.dot((x, -0.42), 0.17, 3, ink);
            }
        }
        Icon::Bed => {
            d.line(&[(-0.88, 0.5), (-0.88, -0.6)], 0.16, 0, ink);
            d.line(&[(0.88, 0.0), (0.88, -0.6)], 0.16, 0, ink);
            d.line(&[(-0.88, -0.32), (0.88, -0.32)], 0.24, 0, ink);
            d.area(&[(-0.2, -0.16), (0.8, -0.16), (0.8, 0.1), (0.55, 0.22), (-0.2, 0.22)], 0, ink);
            d.dot((-0.5, 0.08), 0.2, 0, ink);
            for (x, y, r) in [(0.1, 0.5, 0.12), (0.42, 0.72, 0.17)] {
                d.line(&[(x - r, y + r), (x + r, y + r), (x - r, y - r), (x + r, y - r)], 0.08, 0, ink);
            }
        }
        Icon::Bowl => {
            let half: Vec<_> = (0..=12).map(|i| PI + i as f32 / 12.0 * PI).map(|a| (a.cos() * 0.88, a.sin() * 0.72 - 0.02)).collect();
            d.area(&half, 0, ink);
            d.line(&[(-0.36, -0.76), (0.36, -0.76)], 0.16, 0, ink);
            d.line(&[(-0.6, -0.26), (0.6, -0.26)], 0.08, 1, mark);
            d.line(&[(0.1, 0.02), (0.72, 0.94)], 0.08, 0, ink);
            d.line(&[(0.32, 0.02), (0.94, 0.8)], 0.08, 0, ink);
            for x in [-0.6, -0.3] {
                d.steam(x, 0.22, 0, ink);
            }
        }
        Icon::Umbrella => {
            let top: Vec<_> = (0..=14).map(|i| i as f32 / 14.0 * PI).map(|a| (a.cos() * 0.92, a.sin() * 0.82)).collect();
            d.area(&top, 0, ink);
            for x in [-0.31, 0.31] {
                d.line(&[(x, 0.0), (x * 0.5, 0.74)], 0.06, 1, mark);
            }
            d.line(&[(0.0, 0.0), (0.0, -0.7)], 0.11, 0, ink);
            d.arc((-0.16, -0.7), 0.16, (-0.5, 0.0), 0.11, 0, ink);
        }
        Icon::Eye => {
            let lid = |i: i32| i as f32 / 12.0 * 2.0 - 1.0;
            let high = |x: f32| (1.0 - x * x) * 0.56;
            for i in 0..12 {
                let (a, b) = (lid(i), lid(i + 1));
                d.area(&[(a, -high(a)), (b, -high(b)), (b, high(b)), (a, high(a))], 0, ink);
            }
            d.dot((0.0, 0.0), 0.36, 1, mark);
            d.dot((0.1, 0.1), 0.12, 2, ink);
            for x in [-0.55, 0.0, 0.55] {
                d.line(&[(x, 0.74 - x.abs() * 0.4), (x * 1.3, 0.98 - x.abs() * 0.4)], 0.1, 0, ink);
            }
        }
        Icon::Echo => {
            d.dot((-0.6, 0.0), 0.24, 0, ink);
            for r in [0.5, 0.86, 1.22] {
                d.arc((-0.6, 0.0), r, (-0.13, 0.13), 0.14, 0, ink);
            }
        }
        Icon::Pump => {
            d.area(&[(-0.62, -0.8), (0.24, -0.8), (0.24, 0.72), (0.12, 0.84), (-0.5, 0.84), (-0.62, 0.72)], 0, ink);
            d.area(&[(-0.44, 0.2), (0.06, 0.2), (0.06, 0.62), (-0.44, 0.62)], 1, mark);
            d.line(&[(-0.78, -0.86), (0.4, -0.86)], 0.16, 0, ink);
            d.line(&[(0.24, -0.1), (0.44, -0.1), (0.44, -0.5), (0.68, -0.5), (0.68, 0.36), (0.4, 0.66)], 0.12, 0, ink);
        }
        Icon::Mountain => {
            d.area(&[(-0.98, -0.66), (0.5, -0.66), (-0.24, 0.72)], 0, ink);
            d.area(&[(0.0, -0.66), (0.98, -0.66), (0.5, 0.2)], 0, ink);
            d.area(&[(-0.24, 0.52), (-0.5, 0.06), (-0.34, 0.18), (-0.24, 0.04), (-0.12, 0.18), (0.03, 0.06)], 1, mark);
        }
        Icon::Spiral => {
            let points: Vec<_> = (0..=44).map(|i| i as f32 / 44.0).map(|t| (t * TAU * 2.4, 0.12 + t * 0.72)).map(|(a, r)| (a.cos() * r, a.sin() * r)).collect();
            d.line(&points, 0.16, 0, ink);
        }
        Icon::Spring => {
            d.arc((0.0, -0.36), 0.74, (0.42, 1.08), 0.16, 0, ink);
            for (x, more) in [(-0.38, 0.0), (0.0, 0.14), (0.38, 0.0)] {
                d.line(&[(x, -0.4), (x + 0.13, -0.1), (x - 0.07, 0.24 + more), (x + 0.08, 0.6 + more)], 0.14, 0, ink);
            }
        }
        Icon::Tire => {
            d.dot((0.0, 0.0), 0.92, 0, ink);
            d.dot((0.0, 0.0), 0.6, 1, mark);
            d.dot((0.0, 0.0), 0.42, 2, ink);
            for i in 0..5 {
                let a = i as f32 / 5.0 * TAU;
                d.dot((a.cos() * 0.25, a.sin() * 0.25), 0.07, 3, mark);
            }
        }
        Icon::Drum => {
            // A barber's pole.
            d.area(&[(-0.3, -0.6), (0.3, -0.6), (0.3, 0.6), (-0.3, 0.6)], 0, ink);
            for y in [-0.5, -0.1, 0.3] {
                d.area(&[(-0.3, y - 0.1), (0.3, y + 0.14), (0.3, y + 0.34), (-0.3, y + 0.1)], 1, mark);
            }
            for y in [-0.74, 0.74] {
                d.line(&[(-0.36, y), (0.36, y)], 0.2, 0, ink);
            }
            d.dot((0.0, 0.88), 0.13, 0, ink);
        }
        Icon::Coin => {
            d.dot((0.0, 0.0), 0.92, 0, ink);
            d.arc((0.0, 0.0), 0.74, (0.0, 1.0), 0.07, 1, mark);
            d.line(&[(0.3, 0.3), (0.12, 0.42), (-0.2, 0.4), (-0.3, 0.2), (-0.16, 0.04), (0.2, -0.06), (0.3, -0.22), (0.18, -0.42), (-0.14, -0.44), (-0.32, -0.3)], 0.15, 1, mark);
            d.line(&[(0.0, -0.6), (0.0, 0.58)], 0.1, 1, mark);
        }
        Icon::Phone => {
            d.area(&[(-0.4, -0.95), (0.4, -0.95), (0.5, -0.84), (0.5, 0.84), (0.4, 0.95), (-0.4, 0.95), (-0.5, 0.84), (-0.5, -0.84)], 0, ink);
            d.area(&[(-0.38, -0.62), (0.38, -0.62), (0.38, 0.72), (-0.38, 0.72)], 1, mark);
            d.line(&[(-0.1, 0.72), (0.08, 0.36), (-0.12, 0.14), (0.14, -0.22), (0.02, -0.6)], 0.06, 2, ink);
            d.dot((0.0, -0.79), 0.08, 1, mark);
        }
        Icon::Drop => {
            let mut points = vec![(0.0, 0.0), (0.0, 0.96)];
            points.extend((0..=16).map(|i| (0.42 + i as f32 / 16.0 * 0.66) * TAU).map(|a| (a.cos() * 0.58, a.sin() * 0.58 - 0.32)));
            points.push((0.0, 0.96));
            d.area(&points, 0, ink);
            d.arc((0.0, -0.32), 0.36, (0.55, 0.78), 0.1, 1, mark);
        }
        Icon::Leg => {
            d.line(&[(-0.1, -0.14), (-0.66, -0.64)], 0.2, 0, ink);
            d.dot((-0.8, -0.6), 0.17, 0, ink);
            d.dot((-0.62, -0.82), 0.17, 0, ink);
            d.oval((0.26, 0.22), (0.62, 0.56), 1, ink);
            d.arc((0.24, 0.22), 0.38, (0.02, 0.24), 0.1, 2, mark);
        }
        Icon::Polish => {
            d.area(&[(-0.5, -0.9), (0.5, -0.9), (0.56, -0.8), (0.5, -0.12), (0.2, 0.06), (-0.2, 0.06), (-0.5, -0.12), (-0.56, -0.8)], 0, ink);
            d.area(&[(-0.17, 0.06), (0.17, 0.06), (0.12, 0.95), (-0.12, 0.95)], 0, ink);
            d.line(&[(-0.24, 0.1), (0.24, 0.1)], 0.07, 1, mark);
            d.star((0.0, -0.46), 0.26, 1, mark);
        }
        Icon::Paw => {
            d.oval((0.0, -0.36), (0.52, 0.42), 0, ink);
            for (x, y) in [(-0.68, 0.12), (-0.27, 0.56), (0.27, 0.56), (0.68, 0.12)] {
                d.oval((x, y), (0.2, 0.27), 0, ink);
            }
        }
        Icon::Tomato => {
            d.oval((0.0, -0.14), (0.88, 0.74), 0, ink);
            for i in 0..5 {
                let (way, c) = (Vec2::from_angle(PI / 2.0 + (i as f32 - 2.0) * 0.95), Vec2::new(0.0, 0.5));
                let q = [c, c + way * 0.2 - way.perp() * 0.13, c + way * 0.5, c + way * 0.2 + way.perp() * 0.13].map(|p| (p.x, p.y));
                d.area(&q, 1, mark);
            }
            d.arc((0.0, -0.14), 0.62, (0.4, 0.52), 0.1, 1, mark);
        }
        Icon::Pizza => {
            d.area(&[(0.0, -0.95), (0.7, 0.5), (0.36, 0.64), (0.0, 0.68), (-0.36, 0.64), (-0.7, 0.5)], 0, ink);
            d.line(&[(-0.76, 0.56), (-0.38, 0.72), (0.0, 0.78), (0.38, 0.72), (0.76, 0.56)], 0.24, 1, ink);
            for (x, y) in [(-0.26, 0.32), (0.26, 0.24), (0.0, -0.18), (0.02, -0.56)] {
                d.dot((x, y), 0.14 - y.min(0.0).abs() * 0.08, 1, mark);
            }
        }
        Icon::Soda => {
            d.area(&[(-0.36, -0.95), (0.36, -0.95), (0.54, 0.34), (-0.54, 0.34)], 0, ink);
            d.line(&[(-0.6, 0.42), (0.6, 0.42)], 0.2, 0, ink);
            d.line(&[(0.06, 0.42), (0.18, 0.9), (0.5, 0.98)], 0.11, 0, ink);
            d.dot((0.0, -0.28), 0.27, 1, mark);
        }
        Icon::Taco => {
            for (i, x) in [-0.56, -0.2, 0.18, 0.54].into_iter().enumerate() {
                d.dot((x, 0.28 + (i % 2) as f32 * 0.08), 0.3, 0, mark);
            }
            let shell: Vec<_> = (0..=14).map(|i| i as f32 / 14.0 * PI).map(|a| (a.cos() * 0.94, a.sin() * 0.84 - 0.5)).collect();
            d.area(&shell, 1, ink);
            for (x, y) in [(-0.4, -0.2), (0.1, 0.02), (0.46, -0.24)] {
                d.dot((x, y), 0.07, 2, mark);
            }
        }
        Icon::Shovel => {
            d.line(&[(0.44, 0.7), (-0.2, -0.3)], 0.13, 0, ink);
            d.line(&[(0.2, 0.84), (0.68, 0.54)], 0.15, 0, ink);
            d.area(&[(-0.2, -0.3), (-0.5, -0.04), (-0.86, -0.72), (-0.72, -0.95), (-0.46, -0.93), (0.1, -0.42)], 0, ink);
        }
        Icon::Plane => {
            d.line(&[(-0.8, 0.0), (0.76, 0.0)], 0.24, 0, ink);
            d.area(&[(0.98, 0.0), (0.72, 0.12), (0.72, -0.12)], 0, ink);
            for side in [-1.0f32, 1.0] {
                let mut wing = |points: [(f32, f32); 4]| {
                    let mut q = points.map(|(x, y)| (x, y * side));
                    if side < 0.0 {
                        q.reverse();
                    }
                    d.area(&q, 0, ink);
                };
                wing([(0.3, 0.0), (-0.3, 0.9), (-0.52, 0.9), (-0.18, 0.0)]);
                wing([(-0.6, 0.0), (-0.86, 0.42), (-1.0, 0.42), (-0.9, 0.0)]);
            }
        }
        Icon::Cloud => {
            for (x, y, r) in [(-0.48, 0.0, 0.38), (0.06, 0.2, 0.5), (0.56, -0.02, 0.36)] {
                d.dot((x, y), r, 0, ink);
            }
            d.line(&[(-0.5, -0.2), (0.6, -0.2)], 0.36, 0, ink);
            for x in [-0.4, 0.06, 0.5] {
                d.line(&[(x, -0.56), (x - 0.14, -0.9)], 0.11, 0, ink);
            }
        }
        Icon::Bale => {
            d.dot((0.0, 0.0), 0.9, 0, ink);
            let points: Vec<_> = (0..=40).map(|i| i as f32 / 40.0).map(|t| (t * TAU * 2.6, 0.1 + t * 0.6)).map(|(a, r)| (a.cos() * r, a.sin() * r)).collect();
            d.line(&points, 0.09, 1, mark);
        }
        Icon::Bell => {
            let mut points = vec![(0.0, 0.0), (-0.82, -0.52), (0.82, -0.52), (0.56, -0.2)];
            points.extend((0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| (a.cos() * 0.5, a.sin() * 0.5 + 0.24)));
            points.extend([(-0.56, -0.2), (-0.82, -0.52)]);
            d.area(&points, 0, ink);
            d.dot((0.0, 0.8), 0.14, 0, ink);
            d.dot((0.0, -0.68), 0.2, 0, ink);
        }
        Icon::Bolt => {
            d.area(&[(0.14, 0.12), (0.24, 0.96), (-0.56, -0.14), (-0.06, -0.12)], 0, ink);
            d.area(&[(-0.06, -0.12), (-0.24, -0.96), (0.56, 0.14), (0.14, 0.12)], 0, ink);
        }
        Icon::Ticket => {
            d.area(&[(0.0, 0.0), (-0.95, 0.5), (-0.95, 0.18), (-0.76, 0.0), (-0.95, -0.18), (-0.95, -0.5), (0.95, -0.5), (0.95, -0.18), (0.76, 0.0), (0.95, 0.18), (0.95, 0.5), (-0.95, 0.5)], 0, ink);
            d.star((0.1, 0.0), 0.34, 1, mark);
            for y in [-0.3, 0.0, 0.3] {
                d.line(&[(-0.5, y - 0.06), (-0.5, y + 0.06)], 0.06, 1, mark);
            }
        }
    }
}
