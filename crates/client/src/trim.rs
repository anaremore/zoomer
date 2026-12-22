//! The shapes of what the shop sells for cars and balls. All of it is worked into the
//! mesh that is drawn anyway, so it costs nothing while driving.

use bevy::prelude::*;
use sim::{BALL_RADIUS, CarKind};
use std::f32::consts::{PI, TAU};

use crate::{
    art::{Facet, Rgb, Shape, linear, scatter},
    bodywork::RUBBER,
    cargo, fleet, garage, rides,
    scene::{self, ACCENT, CHROME, DARK, PAINT},
    shop::{Make, Shelf, Wear},
};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn mix(a: Rgb, b: Rgb, share: f32) -> Rgb {
    [16, 8, 0].into_iter().fold(0, |all, at| {
        let (a, b) = ((a >> at & 255) as f32, (b >> at & 255) as f32);
        all | ((a + (b - a) * share) as u32) << at
    })
}

// ------------------------------------------------------------------- Cars

/// The paint of a car: what was bought, or else `usual`.
pub fn paint(wear: Wear, usual: Rgb) -> Rgb {
    match wear.on(Shelf::Paint).map(|i| i.make) {
        Some(Make::Paint(color)) => color,
        _ => usual,
    }
}

/// Finish and stripes, on everything of a car that has its paint. `usual` is the paint
/// it would have without a bought one.
pub fn finish(m: &mut Shape, kind: CarKind, usual: Rgb, wear: Wear) {
    let color = paint(wear, usual);
    // The taxi only comes in one color, so it is painted over.
    let from = if rides::from_the_road(kind) { garage::paint(kind) } else { color };
    let works = [Shelf::Finish, Shelf::Stripes].map(|s| wear.on(s).map(|i| i.make));
    if works.iter().all(Option::is_none) && from == color {
        return;
    }
    let mut painter = Painter::new(m, kind, from, color);
    for work in works {
        if let Some(Make::Finish(draw) | Make::Stripes(draw)) = work {
            draw(&mut painter);
        }
    }
    painter.facets.iter().for_each(|f| m.put(f));
}

/// The light under a car, for those that have it. It lies on the road.
pub fn underglow(kind: CarKind, wear: Wear) -> Option<Shape> {
    let Some(Make::Glow(colors)) = wear.on(Shelf::Glow).map(|i| i.make) else { return None };
    let mut m = Shape::new();
    glow(&mut m, kind, colors);
    Some(m)
}

/// `garage::body` with everything on it, except the light under it.
pub fn body(kind: CarKind, usual: Rgb, wear: Wear) -> Shape {
    let mut m = garage::body(kind, paint(wear, usual));
    finish(&mut m, kind, usual, wear);
    m
}

/// The same with that light, and with what is tied onto the car.
pub fn loaded(kind: CarKind, usual: Rgb, wear: Wear) -> Shape {
    let mut m = body(kind, usual, wear);
    cargo::load(&mut m, kind);
    if let Some(light) = underglow(kind, wear) {
        m.add(&light, Transform::IDENTITY);
    }
    m
}

/// And with its wheels, for a car that stands still.
pub fn whole(kind: CarKind, usual: Rgb, wear: Wear) -> Shape {
    let mut m = loaded(kind, usual, wear);
    for (place, wheel) in turning(kind, wear) {
        m.add(&wheel, Transform::from_translation(place));
    }
    m
}

/// And with its posts, for one that nobody sits in.
pub fn parked(kind: CarKind, usual: Rgb, wear: Wear) -> Shape {
    let mut posts = Shape::new();
    garage::pillars(&mut posts, kind, paint(wear, usual));
    finish(&mut posts, kind, usual, wear);
    let mut m = whole(kind, usual, wear);
    m.add(&posts, Transform::IDENTITY);
    m
}

/// `garage::turning` with the wheels that were bought. The taxi keeps its own.
pub fn turning(kind: CarKind, wear: Wear) -> Vec<(Vec3, Shape)> {
    let mut wheels = garage::turning(kind);
    if let Some(Make::Wheels(draw)) = wear.on(Shelf::Wheels).map(|i| i.make) {
        for (place, wheel) in &mut wheels {
            let (low, high) = wheel.bounds();
            let half = (high.x - low.x) / 2.0 / 1.1;
            let turn = Quat::from_rotation_z(-place.x.signum() * PI / 2.0);
            *wheel = Shape::new();
            wheel.add(&draw(place.y, half), Transform::from_rotation(turn));
        }
    }
    wheels
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// Both sides of the car, seen as z and height. The nose is at -z.
    Sides,
    /// Only the left (-1) or the right (1) one.
    Side(i8),
    /// Everything that doesn't look up, also seen from the side.
    Around,
    /// Bonnet, roof and boot from above: x and z.
    Top,
}

/// Works on the painted parts of a car. Marks are cut out of the surface that is there,
/// so they follow every curve and never flicker.
pub struct Painter {
    facets: Vec<Facet>,
    /// The painted part of the sides: bottom and top, then half the length and width.
    low: f32,
    high: f32,
    long: f32,
    wide: f32,
    paint: Rgb,
    kind: CarKind,
}

impl Painter {
    /// Takes everything out of `m` that is painted in `from`.
    fn new(m: &mut Shape, kind: CarKind, from: Rgb, paint: Rgb) -> Self {
        let old = linear(from, 0.0);
        let mut facets = m.take(|f| f.colors[0][..3] == old[..3] && f.colors[0][3] > 0.9);
        if from != paint {
            let new = linear(paint, 0.0);
            facets.iter_mut().flat_map(|f| &mut f.colors).for_each(|c| *c = [new[0], new[1], new[2], c[3]]);
        }
        let spec = kind.spec();
        let (low, high) = match fleet::hull(kind) {
            Some(h) => (h.sill, h.belt.iter().map(|b| b.1).sum::<f32>() / h.belt.len() as f32),
            None if kind == CarKind::GolfCart => (0.27, 0.80),
            None => (0.25, 0.88),
        };
        Self { facets, low, high, long: spec.half_length, wide: spec.half_width, paint, kind }
    }

    /// A point on the side: from nose (0) to tail (1), and from the sill (0) to the
    /// bottom of the windows (1).
    fn at(&self, along: f32, up: f32) -> Vec2 {
        Vec2::new(self.long * (along * 2.0 - 1.0), self.low + self.tall() * up)
    }

    fn tall(&self) -> f32 {
        self.high - self.low
    }

    /// Dark on a light car and cream on a dark one.
    fn ink(&self) -> Rgb {
        if self.is_light() { DARK } else { PAINT }
    }

    fn is_light(&self) -> bool {
        let [r, g, b, _] = linear(self.paint, 0.0);
        r * 0.3 + g * 0.6 + b * 0.1 > 0.22
    }

    /// Fills a shape without dents, given by its corners in order.
    fn mark(&mut self, face: Face, corners: &[Vec2], color: Rgb) {
        let count = corners.len();
        let edges = (0..count).map(|i| (corners[i], corners[(i + 1) % count]));
        let area: f32 = edges.clone().map(|(a, b)| a.perp_dot(b)).sum();
        // Each edge as a plane, with the inside in front of it.
        let planes: Vec<(Vec3, f32)> = edges
            .filter(|(a, b)| a.distance_squared(*b) > 1e-10)
            .map(|(a, b)| {
                let n = (b - a).perp().normalize() * area.signum();
                let normal = if face == Face::Top { v(n.x, 0.0, n.y) } else { v(0.0, n.y, n.x) };
                (normal, n.dot(a))
            })
            .collect();
        let flat = |p: Vec3| if face == Face::Top { Vec2::new(p.x, p.z) } else { Vec2::new(p.z, p.y) };
        let (low, high) = corners.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
        let new = linear(color, 0.0);
        let mut done = Vec::with_capacity(self.facets.len() + 64);
        let (mut inside, mut next) = (Vec::new(), Vec::new());
        for facet in &self.facets {
            let p = facet.at.map(flat);
            let (from, to) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            let near = to.cmpgt(low).all() && from.cmplt(high).all();
            let way = facet.way();
            let seen = near && match face {
                Face::Sides => way.x.abs() > 0.4,
                Face::Side(side) => way.x * f32::from(side) > 0.4,
                Face::Around => way.y < 0.7,
                Face::Top => way.y > 0.45,
            };
            if !seen {
                done.push(*facet);
                continue;
            }
            inside.clear();
            inside.push(*facet);
            for &(normal, out) in &planes {
                next.clear();
                for piece in &inside {
                    piece.cut(normal, out, &mut next, &mut done);
                }
                std::mem::swap(&mut inside, &mut next);
            }
            for mut piece in inside.drain(..) {
                piece.colors = piece.colors.map(|c| [new[0], new[1], new[2], c[3]]);
                done.push(piece);
            }
        }
        self.facets = done;
    }

    fn disc(&mut self, face: Face, middle: Vec2, radius: f32, sides: usize, color: Rgb) {
        let corners: Vec<Vec2> =
            (0..sides).map(|i| middle + Vec2::from_angle(i as f32 / sides as f32 * TAU) * radius).collect();
        self.mark(face, &corners, color);
    }

    /// Changes the color corner by corner, from its place, which way it looks and what
    /// it was.
    fn tone(&mut self, new: impl Fn(Vec3, Vec3, [f32; 4]) -> [f32; 4]) {
        for f in &mut self.facets {
            f.colors = std::array::from_fn(|i| new(f.at[i], f.normals[i], f.colors[i]));
        }
    }
}

fn blend(a: [f32; 4], b: Rgb, share: f32) -> [f32; 4] {
    let b = linear(b, a[3]);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * share)
}

// ---------------------------------------------------------------- Finishes

pub fn matte(p: &mut Painter) {
    p.tone(|_, _, c| [c[0], c[1], c[2], 1.0]);
}

pub fn two_tone(p: &mut Painter) {
    let (a, b) = (p.at(-0.1, -1.0), p.at(1.1, 0.56));
    let color = if p.is_light() { 0x4A4166 } else { PAINT };
    p.mark(Face::Around, &[a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)], color);
}

pub fn dusk(p: &mut Painter) {
    let long = p.long;
    p.tone(|at, _, c| {
        let along = (at.z / long * 0.5 + 0.5).clamp(0.0, 1.0);
        blend(c, 0x241A48, ((along - 0.2) / 0.7).clamp(0.0, 1.0) * 0.93)
    });
}

pub fn halftone(p: &mut Painter) {
    let color = if p.is_light() { mix(0, p.paint, 0.6) } else { mix(p.paint, PAINT, 0.45) };
    let step = p.long * 2.0 / 20.0;
    let size = |z: f32| (z / p.long * 0.5 + 0.5).clamp(0.0, 1.0).powf(1.3) * step * 0.52;
    let mut dots = Vec::new();
    for i in 3..21 {
        let z = -p.long + (i as f32 + 0.5) * step;
        let shift = if i % 2 == 0 { 0.5 } else { 0.0 };
        for row in 0..(p.tall() / step).ceil() as i32 + 1 {
            dots.push((Face::Sides, Vec2::new(z, p.low + (row as f32 + shift) * step), size(z)));
        }
        let across = (p.wide / step).ceil() as i32;
        for row in -across..=across {
            dots.push((Face::Top, Vec2::new((row as f32 + shift) * step, z), size(z)));
        }
    }
    for (face, middle, radius) in dots {
        p.disc(face, middle, radius, 8, color);
    }
}

pub fn pearl(p: &mut Painter) {
    p.tone(|_, n, c| {
        let up = blend(c, 0xFFF1D0, n.y.max(0.0).powi(2) * 0.42);
        let ends = blend(up, 0x6A4FE0, n.z.max(0.0) * 0.62);
        blend(ends, 0x3FE0D0, (-n.z).max(0.0) * 0.6)
    });
}

// ----------------------------------------------------------------- Stripes

pub fn swoosh(p: &mut Painter) {
    let ink = p.ink();
    for (up, thick, color) in [(0.36, 0.30, ink), (0.20, 0.10, ACCENT)] {
        let (kink, end) = (0.60, 0.72);
        p.mark(Face::Sides, &[p.at(-0.02, up), p.at(kink, up), p.at(kink + 0.035, up + thick), p.at(-0.02, up + thick * 0.55)], color);
        // Up behind the door, then on to the tail.
        p.mark(Face::Sides, &[p.at(kink, up), p.at(kink + thick * 0.32, up), p.at(end + thick * 0.32, up + 0.42), p.at(end, up + 0.42)], color);
        let far = p.at(end + thick * 0.2, up + 0.42 - thick);
        p.mark(Face::Sides, &[far, p.at(1.02, up + 0.42 - thick * 0.75), p.at(1.02, up + 0.42), p.at(end, up + 0.42)], color);
    }
}

pub fn number(p: &mut Painter) {
    // No room on these doors, so it goes on the bonnet and the boot.
    if matches!(p.kind, CarKind::Police | CarKind::Pickup | CarKind::GolfCart) {
        for (z, r) in [(-0.62, 0.52), (0.80, 0.34)] {
            let (middle, r) = (Vec2::new(0.0, p.long * z), p.wide * r);
            one(p, Face::Top, middle, r, |x, y| Vec2::new(x, -y));
        }
        return;
    }
    let middle = p.at(0.5, 0.52);
    let r = p.tall() * 0.44;
    for side in [-1, 1] {
        // The nose is on the right when seen from the right.
        one(p, Face::Side(side), middle, r, |x, y| Vec2::new(x * -f32::from(side), y));
    }
}

/// A 1 on a round plate. `way` turns right and up into the two directions of the face.
fn one(p: &mut Painter, face: Face, middle: Vec2, r: f32, way: impl Fn(f32, f32) -> Vec2) {
    p.disc(face, middle, r, 28, DARK);
    p.disc(face, middle, r * 0.88, 28, PAINT);
    let to = |x: f32, y: f32| middle + way(x, y) * r;
    p.mark(face, &[to(-0.10, -0.42), to(0.16, -0.42), to(0.16, 0.56), to(-0.10, 0.56)], DARK);
    p.mark(face, &[to(-0.10, 0.56), to(-0.40, 0.30), to(-0.40, 0.08), to(-0.10, 0.28)], DARK);
    p.mark(face, &[to(-0.32, -0.56), to(0.38, -0.56), to(0.38, -0.36), to(-0.32, -0.36)], DARK);
}

pub fn argyle(p: &mut Painter) {
    let (half, tall) = (p.tall() * 0.40, p.tall() * 0.5);
    let count = (p.long / half).ceil() as i32;
    let middle = p.at(0.5, 0.5);
    let ink = p.ink();
    for i in -count..=count {
        let at = middle + Vec2::X * i as f32 * half * 2.0;
        let color = if i % 2 == 0 { ink } else { ACCENT };
        p.mark(Face::Sides, &[at + Vec2::Y * tall, at - Vec2::X * half, at - Vec2::Y * tall, at + Vec2::X * half], color);
    }
    // Thin lines cross in the middle of every diamond.
    let line = if p.is_light() { PAINT } else { DARK };
    for i in -count..=count {
        let at = middle + Vec2::new((i as f32 * 2.0 - 1.0) * half, 0.0);
        for way in [-1.0, 1.0] {
            let (a, b) = (at + Vec2::new(0.0, -tall * way), at + Vec2::new(half * 2.0, tall * way));
            let off = Vec2::X * 0.011;
            p.mark(Face::Sides, &[a - off, a + off, b + off, b - off], line);
        }
    }
}

pub fn checks(p: &mut Painter) {
    let size = p.tall() / 4.0;
    for column in 0..12 {
        for row in -1..5 {
            // They break up towards the front.
            let kept = column < 7 || scatter(column, row + 40) > (column - 6) as f32 / 6.0;
            if !kept {
                continue;
            }
            let color = if (column + row) % 2 == 0 { DARK } else { PAINT };
            let (z, y) = (p.long - column as f32 * size, p.low + row as f32 * size);
            let square = [Vec2::new(z - size, y), Vec2::new(z, y), Vec2::new(z, y + size), Vec2::new(z - size, y + size)];
            p.mark(Face::Sides, &square, color);
        }
    }
    let across = (p.wide / size).ceil() as i32;
    for column in 0..3 {
        for row in -across..across {
            let color = if (column + row) % 2 == 0 { DARK } else { PAINT };
            let (x, z) = (row as f32 * size, p.long - column as f32 * size);
            p.mark(Face::Top, &[Vec2::new(x, z - size), Vec2::new(x + size, z - size), Vec2::new(x + size, z), Vec2::new(x, z)], color);
        }
    }
}

pub fn flames(p: &mut Painter) {
    // Each is a tongue that bends and ends in a point.
    fn tongue(p: &mut Painter, face: Face, from: Vec2, to: Vec2, wide: f32, bend: f32, color: Rgb) {
        const STEPS: usize = 9;
        let way = to - from;
        let side = way.perp().normalize_or_zero();
        let spine = |t: f32| from + way * t + side * bend * (t * PI * 1.3).sin();
        let half = |t: f32| wide * (1.0 - t).powf(0.75) * (1.0 + 0.25 * (t * PI).sin());
        for i in 0..STEPS {
            let (a, b) = (i as f32 / STEPS as f32, (i + 1) as f32 / STEPS as f32);
            let (m, n) = (spine(a), spine(b));
            p.mark(face, &[m - side * half(a), n - side * half(b), n + side * half(b), m + side * half(a)], color);
        }
    }
    let t = p.tall();
    // As long as fits, but not all along a bus.
    let far = (p.long * 1.35).min(t * 5.5);
    let start = -p.long - 0.05;
    let tongues = [(0.12, 0.62, 0.15, 0.10), (0.38, 1.0, 0.17, -0.09), (0.66, 0.78, 0.16, 0.10), (0.92, 0.95, 0.14, -0.06)];
    for (size, color) in [(1.0, 0xEE8A2A), (0.52, 0xFFD658)] {
        for (up, reach, wide, bend) in tongues {
            let from = Vec2::new(start, p.low + t * up);
            let to = from + Vec2::new(far * reach * (0.35 + 0.65 * size), t * 0.05);
            tongue(p, Face::Sides, from, to, t * wide * size, t * bend, color);
        }
        for (i, reach) in [0.55, 0.85, 0.7, 1.0, 0.7, 0.85, 0.55].into_iter().enumerate() {
            let x = (i as f32 - 3.0) / 3.5 * p.wide;
            let from = Vec2::new(x, start);
            let to = from + Vec2::new(0.0, far * 0.55 * reach * (0.35 + 0.65 * size));
            let bend = if i < 3 { 0.05 } else { -0.05 };
            tongue(p, Face::Top, from, to, p.wide * 0.14 * size, bend, color);
        }
    }
}

pub fn cow(p: &mut Painter) {
    let ink = p.ink();
    let (tall, long, wide, low) = (p.tall(), p.long, p.wide, p.low);
    let mut blob = |face, middle: Vec2, size: f32, seed: i32| {
        // A few round spots together make one with dents.
        for i in 0..3 {
            let off = Vec2::from_angle(scatter(seed, i) * TAU) * size * 0.55;
            let r = size * (0.5 + 0.35 * scatter(seed, i + 9));
            p.disc(face, middle + off, r, 12, ink);
        }
    };
    let count = (long * 2.0 / (tall * 0.95)) as i32;
    for i in 0..count {
        let z = -long + (i as f32 + 0.3 + 0.4 * scatter(i, 51)) * long * 2.0 / count as f32;
        for side in [-1, 1] {
            let y = low + tall * (0.15 + 0.75 * scatter(i, 52 + side));
            blob(Face::Side(side as i8), Vec2::new(z, y), tall * (0.24 + 0.16 * scatter(i, 53 + side)), i * 7 + side);
        }
        let x = (scatter(i, 57) * 1.6 - 0.8) * wide;
        blob(Face::Top, Vec2::new(x, z), tall * (0.26 + 0.14 * scatter(i, 58)), i * 7 + 3);
    }
}

pub fn shark(p: &mut Painter) {
    let t = p.tall();
    let nose = p.at(0.0, 0.0);
    let to = |x: f32, y: f32| nose + Vec2::new(x, y) * t;
    // The mouth: a slice that ends in a corner, which turns up.
    let (long, low, high) = (1.55, 0.12, 0.60);
    let top = |x: f32| high - 0.10 * (x / long) - 0.04 * (x / long * PI).sin();
    let bottom = |x: f32| low + (top(long) - low) * (x / long).powf(1.6);
    const TEETH: usize = 7;
    let x = |i: f32| i / TEETH as f32 * long;
    let strips = |p: &mut Painter, grow: f32, color: Rgb| {
        for i in 0..TEETH {
            let (a, b) = (x(i as f32), x(i as f32 + 1.0));
            let (a, b) = (if i == 0 { -0.2 } else { a }, if i + 1 == TEETH { b + grow } else { b });
            p.mark(Face::Sides, &[to(a, bottom(a.max(0.0)) - grow), to(b, bottom(b.min(long)) - grow), to(b, top(b.min(long)) + grow), to(a, top(a.max(0.0)) + grow)], color);
        }
    };
    strips(p, 0.05, PAINT);
    strips(p, 0.0, 0x4A2545);
    for i in 0..TEETH {
        let (a, m, b) = (x(i as f32), x(i as f32 + 0.5), x(i as f32 + 1.0));
        let deep = (top(m) - bottom(m)) * 0.52;
        p.mark(Face::Sides, &[to(a, top(a)), to(m, top(m) - deep), to(b, top(b))], PAINT);
        if i + 1 < TEETH {
            p.mark(Face::Sides, &[to(m, bottom(m)), to(b, bottom(b) + deep * 0.8), to(b + b - m, bottom((b + b - m).min(long)))], PAINT);
        }
    }
    // Eyes on the bonnet, with a frown, and gills.
    for side in [-1.0, 1.0] {
        let eye = Vec2::new(side * p.wide * 0.60, -p.long + t * 1.15);
        let r = p.wide * 0.21;
        let to = |x: f32, z: f32| eye + Vec2::new(x * side, z) * r;
        p.disc(Face::Top, eye, r, 18, PAINT);
        p.disc(Face::Top, to(-0.15, -0.35), r * 0.45, 12, DARK);
        p.mark(Face::Top, &[to(-1.2, -0.25), to(1.2, 0.75), to(1.2, 1.25), to(-1.2, 0.25)], DARK);
    }
    let ink = p.ink();
    for i in 0..3 {
        let at = to(3.05 + i as f32 * 0.2, 0.36);
        p.mark(Face::Sides, &[at, at + Vec2::new(0.07, 0.0) * t, at + Vec2::new(0.20, 0.42) * t, at + Vec2::new(0.13, 0.42) * t], ink);
    }
}

// ------------------------------------------------------------------ Wheels

/// The rubber, and a color for the ring on its side.
fn tire(m: &mut Shape, r: f32, w: f32, wall: Rgb) {
    let profile = [(r * 0.6, -w), (r * 0.94, -w), (r, -w * 0.72), (r, w * 0.72), (r * 0.95, w * 0.98), (r * 0.90, w * 1.02), (r * 0.74, w * 1.02), (r * 0.68, w * 0.96)];
    m.lathe(Vec3::ZERO, &profile, 24, |i| if i == 5 { wall } else { RUBBER });
}

pub fn whitewall(r: f32, w: f32) -> Shape {
    let mut m = Shape::new();
    tire(&mut m, r, w, PAINT);
    m.lathe(Vec3::ZERO, &[(r * 0.70, w * 0.95), (r * 0.66, w * 1.02), (r * 0.60, w * 0.8), (r * 0.46, w * 0.75)], 24, |_| 0x3E6E86);
    m.lathe(Vec3::ZERO, &[(r * 0.48, w * 0.7), (r * 0.45, w * 1.0), (r * 0.24, w * 1.14), (0.0, w * 1.16)], 20, |_| CHROME);
    m
}

pub fn golden(r: f32, w: f32) -> Shape {
    const GOLD: Rgb = 0xE8B23A;
    let mut m = Shape::new();
    tire(&mut m, r, w, 0x2E2743);
    m.lathe(Vec3::ZERO, &[(r * 0.78, w * 0.95), (r * 0.76, w * 1.06), (r * 0.66, w * 1.03), (r * 0.63, w * 0.3)], 24, |_| GOLD);
    m.lathe(Vec3::ZERO, &[(r * 0.64, w * 0.3), (0.0, w * 0.3)], 16, |_| RUBBER);
    m.lathe(Vec3::ZERO, &[(r * 0.17, w * 0.3), (r * 0.17, w * 1.0), (r * 0.1, w * 1.1), (0.0, w * 1.1)], 10, |i| if i == 0 { GOLD } else { DARK });
    for i in 0..8 {
        let mut spoke = Shape::new();
        spoke.block((w * 0.45, w * 0.96), (r * 0.055, -r * 0.66, -r * 0.1), (r * 0.038, -r * 0.66, -r * 0.1), GOLD);
        m.add(&spoke, Transform::from_rotation(Quat::from_rotation_y(i as f32 / 8.0 * TAU)));
    }
    m
}

pub fn turbofan(r: f32, w: f32) -> Shape {
    let mut m = Shape::new();
    tire(&mut m, r, w, 0x2E2743);
    m.lathe(Vec3::ZERO, &[(r * 0.80, w * 0.95), (r * 0.78, w * 1.06), (r * 0.30, w * 1.13), (0.0, w * 1.13)], 24, |_| PAINT);
    for i in 0..14 {
        let mut slit = Shape::new();
        slit.block((w * 1.03, w * 1.10), (r * 0.03, -r * 0.72, -r * 0.42), (r * 0.03, -r * 0.72, -r * 0.42), DARK);
        let turn = Quat::from_rotation_y(i as f32 / 14.0 * TAU);
        m.add(&slit, Transform::from_rotation(turn));
    }
    m.lathe(Vec3::ZERO, &[(r * 0.14, w * 1.1), (r * 0.12, w * 1.2), (0.0, w * 1.2)], 6, |_| ACCENT);
    m
}

pub fn citrus(r: f32, w: f32) -> Shape {
    let mut m = Shape::new();
    tire(&mut m, r, w, 0xEE8A2A);
    let flat = |a: f32, b: f32, y: f32| [(r * a, w * (y - 0.06)), (r * a, w * y), (r * b, w * y)];
    m.lathe(Vec3::ZERO, &flat(0.78, 0.0, 1.03), 24, |_| 0xFFF1D6);
    // Eight pieces with rounded backs.
    for i in 0..8 {
        let turn = Quat::from_rotation_y((i as f32 + 0.5) / 8.0 * TAU);
        let p = |x: f32, z: f32| turn * v(x * r, w * 1.06, -z * r);
        let edge = [p(0.0, 0.10), p(0.20, 0.56), p(0.12, 0.655), p(0.0, 0.68), p(-0.12, 0.655), p(-0.20, 0.56)];
        for k in 1..5 {
            m.tri(edge[0], edge[k], edge[k + 1], if k % 2 == 0 { 0xFFB03A } else { 0xFFA42E });
        }
    }
    m
}

pub fn donut(r: f32, w: f32) -> Shape {
    let mut m = Shape::new();
    tire(&mut m, r, w, 0xC98B4A);
    let ring = [(r * 0.86, w * 0.9), (r * 0.80, w * 1.12), (r * 0.66, w * 1.3), (r * 0.50, w * 1.34), (r * 0.34, w * 1.22), (r * 0.26, w * 0.9)];
    m.lathe(Vec3::ZERO, &ring, 24, |i| if i == 0 { 0xD9A05A } else { 0xCDB2EE });
    m.lathe(Vec3::ZERO, &[(r * 0.27, w * 0.92), (0.0, w * 0.92)], 12, |_| RUBBER);
    for i in 0..15 {
        let (turn, out) = (i as f32 / 15.0 * TAU, [0.42, 0.58, 0.72][i % 3]);
        let mut one = Shape::new();
        one.cube(Vec3::ZERO, v(r * 0.045, w * 0.07, r * 0.14), [PAINT, ACCENT, 0x17A398, 0xEE8A2A][i % 4]);
        let at = v(turn.sin() * out * r, w * if i % 3 == 2 { 1.25 } else { 1.34 }, turn.cos() * out * r);
        m.add(&one, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(scatter(i as i32, 77) * PI)));
    }
    m
}

// -------------------------------------------------------------- Underglow

/// Light on the road around the car: a solid edge that breaks up into printed dots.
fn glow(m: &mut Shape, kind: CarKind, colors: &[Rgb]) {
    const Y: f32 = 0.018;
    let spec = kind.spec();
    let (w, l) = (spec.half_width, spec.half_length);
    // A round rectangle this far outside the car, walked at an even pace.
    let path = |out: f32, pieces: usize| -> Vec<Vec3> {
        let r = 0.35 + out;
        let (x, z) = (w + out - r, l + out - r);
        let corner = r * PI / 2.0;
        let sides = [2.0 * z, corner, 2.0 * x, corner, 2.0 * z, corner, 2.0 * x, corner];
        let all: f32 = sides.iter().sum();
        (0..pieces)
            .map(|i| {
                let mut left = i as f32 / pieces as f32 * all;
                let mut side = 0;
                while side < 7 && left > sides[side] {
                    left -= sides[side];
                    side += 1;
                }
                // Up the right side first, then round over the nose.
                let turn = (side / 2) as f32 * PI / 2.0;
                let (straight, half) = if side / 2 % 2 == 0 { (z, x) } else { (x, z) };
                let p = if side % 2 == 0 {
                    v(half + r, Y, straight - left)
                } else {
                    let a = left / r;
                    v(half + a.cos() * r, Y, -straight - a.sin() * r)
                };
                Quat::from_rotation_y(turn) * p
            })
            .collect()
    };
    const PIECES: usize = 96;
    let color = |i: usize, count: usize| colors[i * colors.len() * if colors.len() > 1 { 3 } else { 1 } / count % colors.len()];
    m.glowing();
    let (inner, outer) = (path(-0.12, PIECES), path(0.17, PIECES));
    for i in 0..PIECES {
        let j = (i + 1) % PIECES;
        m.quad(outer[i], outer[j], inner[j], inner[i], color(i, PIECES));
    }
    for (out, size) in [(0.29, 0.075), (0.44, 0.05), (0.57, 0.03)] {
        let count = ((w + l) * 4.0 / 0.21) as usize;
        let ring = path(out, count * 2);
        let shift = usize::from(out > 0.4 && out < 0.5);
        for i in 0..count {
            let at = ring[i * 2 + shift];
            let p = |k: usize| at + Quat::from_rotation_y(k as f32 / 6.0 * TAU) * Vec3::X * size;
            for k in 1..5 {
                m.tri(p(0), p(k), p(k + 1), color(i, count));
            }
        }
    }
    m.lit();
}

// ------------------------------------------------------------------ Plates

#[derive(Clone, Copy)]
pub struct PlateLook {
    pub base: Rgb,
    pub ink: Rgb,
    /// How much of the left the text stays out of.
    pub margin: f32,
    /// What else is on it, drawn around the middle of its front.
    pub extra: fn(&mut Shape),
}

/// How a plate looks.
pub fn plate(wear: Wear) -> PlateLook {
    match wear.on(Shelf::Plate).map(|i| i.make) {
        Some(Make::Plate(look)) => look,
        _ => PlateLook { base: PAINT, ink: DARK, margin: 0.0, extra: |_| {} },
    }
}

/// Flat on a plate: middle and size.
fn sticker(m: &mut Shape, (x, y): (f32, f32), (w, h): (f32, f32), color: Rgb) {
    m.cube(v(x, y, 0.0), v(w, h, 0.004), color);
}

pub fn frame(m: &mut Shape) {
    for side in [-1.0, 1.0] {
        sticker(m, (0.0, side * 0.068), (0.51, 0.008), ACCENT);
        sticker(m, (side * 0.252, 0.0), (0.008, 0.144), ACCENT);
    }
}

pub fn flag(m: &mut Shape) {
    sticker(m, (0.0, -0.064), (0.52, 0.022), 0x9CCB5A);
    sticker(m, (-0.225, -0.005), (0.007, 0.11), PAINT);
    m.tri(v(-0.221, 0.052, 0.003), v(-0.221, 0.006, 0.003), v(-0.172, 0.029, 0.003), 0xEE8A2A);
}

pub fn continental(m: &mut Shape) {
    sticker(m, (-0.225, 0.0), (0.07, 0.15), 0x2F4FA8);
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        m.cube(v(-0.225 + a.cos() * 0.021, 0.022 + a.sin() * 0.021, 0.003), v(0.008, 0.008, 0.002), ACCENT);
    }
    m.cube(v(-0.225, -0.042, 0.003), v(0.026, 0.02, 0.002), PAINT);
}

pub fn sunset(m: &mut Shape) {
    m.glowing();
    let p = |a: f32| v(a.cos() * 0.075, -0.045 + a.sin() * 0.075, 0.001);
    for i in 0..12 {
        let (a, b) = (i as f32 / 12.0 * PI, (i + 1) as f32 / 12.0 * PI);
        m.tri(v(0.0, -0.045, 0.001), p(a), p(b), 0xFFF0B8);
    }
    m.lit();
    sticker(m, (0.0, -0.052), (0.52, 0.018), 0xEE8A2A);
    sticker(m, (0.0, -0.069), (0.52, 0.014), 0x2A7C86);
}

pub fn bolts(m: &mut Shape) {
    for x in [-0.235, 0.235] {
        for y in [-0.052, 0.052] {
            sticker(m, (x, y), (0.02, 0.02), 0x8A5A1C);
        }
    }
    sticker(m, (0.0, 0.069), (0.5, 0.006), 0xFFE9A0);
    sticker(m, (0.0, -0.069), (0.5, 0.006), 0xB98326);
}

// ------------------------------------------------------------------- Balls

/// A ball with the marks that were bought. Without any it is the usual one.
pub fn ball(color: Rgb, glowing: bool, wear: Wear) -> Mesh {
    let Some(Make::Ball(mark)) = wear.on(Shelf::Ball).map(|i| i.make) else {
        return scene::ball_mesh(color, glowing);
    };
    marked(color, glowing, mark).build()
}

const GRID: (usize, usize) = (30, 48);

fn marked(color: Rgb, glowing: bool, mark: fn(Vec3, Rgb) -> Option<Rgb>) -> Shape {
    let mut m = Shape::new();
    if glowing {
        m.glowing();
    }
    m.sphere(Vec3::ZERO, Vec3::splat(BALL_RADIUS), GRID, |r, s| {
        let a = (r as f32 + 0.5) / GRID.0 as f32 * PI;
        let b = (s as f32 + 0.5) / GRID.1 as f32 * TAU;
        mark(v(a.sin() * b.cos(), -a.cos(), -a.sin() * b.sin()), color).unwrap_or(color)
    });
    m
}

/// Points spread evenly over a ball.
fn spread(i: usize, count: usize) -> Vec3 {
    let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
    let turn = i as f32 * PI * (3.0 - 5.0_f32.sqrt());
    let r = (1.0 - y * y).sqrt();
    v(turn.cos() * r, y, turn.sin() * r)
}

pub fn dimples(way: Vec3, ball: Rgb) -> Option<Rgb> {
    const COUNT: usize = 70;
    let near = (0..COUNT).map(|i| spread(i, COUNT).dot(way)).fold(-1.0, f32::max);
    (near > 0.13_f32.cos()).then_some(mix(0, ball, 0.68))
}

pub fn stars(way: Vec3, _: Rgb) -> Option<Rgb> {
    const COUNT: usize = 11;
    (0..COUNT).any(|i| {
        let middle = spread(i, COUNT);
        let (right, up) = middle.any_orthonormal_pair();
        let (x, y) = (way.dot(right), way.dot(up));
        if way.dot(middle) < 0.5 {
            return false;
        }
        // From a point (0) to a dent (1) and back.
        let around = ((y.atan2(x) / TAU * 5.0).rem_euclid(1.0) * 2.0 - 1.0).abs();
        x.hypot(y) < 0.40 - 0.24 * (1.0 - around).powf(0.7)
    })
    .then_some(PAINT)
}

pub fn swirl(way: Vec3, _: Rgb) -> Option<Rgb> {
    let turn = way.z.atan2(way.x) / TAU + way.y * 0.42;
    ((turn * 5.0).rem_euclid(1.0) < 0.36).then_some(PAINT)
}

pub fn smile(way: Vec3, _: Rgb) -> Option<Rgb> {
    // One on each side, so somebody is always smiling at you.
    if way.z.abs() < 0.25 {
        return None;
    }
    let (x, y) = (way.x, way.y);
    let eye = ((x.abs() - 0.30) / 0.12).hypot((y - 0.28) / 0.22) < 1.0;
    let r = x.hypot(y - 0.02);
    let mouth = y < -0.12 && (0.42..0.60).contains(&r);
    (eye || mouth).then_some(DARK)
}

pub fn eight(way: Vec3, _: Rgb) -> Option<Rgb> {
    if way.z.abs() < 0.3 {
        return None;
    }
    let (x, y) = (way.x, way.y);
    let loops = [(0.15, 0.13), (-0.14, 0.16)].iter().any(|(up, r)| (x.hypot(y - up) - r).abs() < 0.052);
    if loops {
        return Some(DARK);
    }
    (x.hypot(y) < 0.50).then_some(PAINT)
}

// ------------------------------------------------------------------ Trails

/// How many different pieces a trail has at most.
pub const PIECES: usize = 6;

/// One piece of the trail behind a ball.
pub fn piece(which: usize, ball: Rgb, wear: Wear) -> Mesh {
    match wear.on(Shelf::Trail).map(|i| i.make) {
        Some(Make::Trail(draw)) => draw(which % PIECES, ball).build(),
        _ => scene::puff(ball, true),
    }
}

/// Where a bought piece goes, `size` large, for a ball that was at `past` and moved on
/// `ahead`. It stays down on the road, or it would hide the ball from those who follow it,
/// and it is gone before it gets to the camera.
pub fn trail_place(past: Vec3, ahead: Vec3, size: f32, camera: Vec3) -> Transform {
    let near = ((camera.distance(past) - 11.0) / 9.0).clamp(0.0, 1.0);
    let size = size * near;
    let way = ahead - past;
    Transform::from_translation(past - Vec3::Y * (BALL_RADIUS - size).max(0.0))
        .with_rotation(Quat::from_rotation_y((-way.x).atan2(-way.z)))
        .with_scale(Vec3::splat(size))
}

pub fn trail_stars(i: usize, _: Rgb) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let tilt = i as f32 * 0.45;
    let p = |k: usize, z: f32| {
        let a = k as f32 / 10.0 * TAU + tilt;
        let r = if k % 2 == 0 { 1.0 } else { 0.42 };
        v(a.sin() * r, a.cos() * r, z)
    };
    let color = [0xFFD658, 0xFFF0B8][i % 2];
    for k in 0..10 {
        // Clockwise seen from behind, so both sides show.
        m.tri(v(0.0, 0.0, 0.22), p(k + 1, 0.0), p(k, 0.0), color);
        m.tri(v(0.0, 0.0, -0.22), p(k, 0.0), p(k + 1, 0.0), color);
    }
    m
}

pub fn trail_rings(i: usize, _: Rgb) -> Shape {
    let mut m = Shape::new();
    m.glowing().ring(Vec3::ZERO, 0.85, 0.17, [0xE6DDF2, 0xC9BCE2][i % 2]);
    m
}

pub fn trail_confetti(i: usize, _: Rgb) -> Shape {
    const COLORS: [Rgb; 5] = [0xFFD658, 0x25E0D0, 0xFFF1D6, 0x8A62FF, 0xA8F03C];
    let mut m = Shape::new();
    m.glowing();
    for k in 0..6 {
        let roll = |n: i32| scatter(i as i32 * 13 + k, n) * 2.0 - 1.0;
        let mut one = Shape::new();
        one.glowing().cube(Vec3::ZERO, v(0.44, 0.30, 0.03), COLORS[(k as usize + i) % 5]);
        let turn = Quat::from_euler(EulerRot::XYZ, roll(4) * 0.9, roll(5) * 0.9, roll(6) * PI);
        m.add(&one, Transform::from_translation(v(roll(1), roll(2), roll(3)) * 1.1).with_rotation(turn));
    }
    m
}

pub fn trail_ducks(_: usize, _: Rgb) -> Shape {
    const DOWN: Rgb = 0xFFD23F;
    let mut m = Shape::new();
    m.glowing();
    // Swimming forward, tails up.
    m.sphere(v(0.0, -0.25, 0.05), v(0.62, 0.48, 0.80), (6, 9), |r, _| if r < 2 { 0xF0B429 } else { DOWN });
    m.sphere(v(0.0, 0.42, -0.42), Vec3::splat(0.42), (6, 9), |_, _| DOWN);
    m.block((-0.12, 0.16), (0.22, 0.55, 0.95), (0.06, 0.95, 1.05), DOWN);
    m.block((0.28, 0.42), (0.17, -1.05, -0.75), (0.12, -0.98, -0.75), 0xEE8A2A);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.27, 0.52, -0.70), v(0.12, 0.13, 0.12), DARK);
        m.sphere(v(side * 0.56, -0.18, 0.12), v(0.14, 0.26, 0.44), (4, 6), |_, _| 0xF0B429);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bought_trail_hides_neither_the_ball_nor_the_road() {
        // Seen from behind, over the roof of a car.
        let camera = v(0.0, 2.6, 0.0);
        let up = |p: Vec3| (p.y - camera.y) / -p.z;
        for away in [15.0, 25.0, 60.0_f32] {
            for behind in [2.0, 4.0, 8.0] {
                let ball = v(0.0, BALL_RADIUS, -away);
                let t = trail_place(ball + Vec3::Z * behind, ball, BALL_RADIUS * 0.6, camera);
                assert!(t.translation.y - t.scale.y > -0.01, "in the road");
                let top = up(t.translation + Vec3::Y * t.scale.y);
                assert!(t.scale.y == 0.0 || top < up(ball) + 0.5 * BALL_RADIUS / away, "{away} {behind}");
            }
        }
        let close = trail_place(v(0.0, 1.0, -5.0), v(0.0, 1.0, -9.0), 1.0, camera);
        assert_eq!(close.scale, Vec3::ZERO);
        // Ducks look where they go.
        let nose = trail_place(Vec3::ZERO, Vec3::X * 3.0, 1.0, Vec3::Y * 90.0).rotation * Vec3::NEG_Z;
        assert!(nose.abs_diff_eq(Vec3::X, 1e-4));
    }
    use crate::shop::{ITEMS, Outfit};
    use crate::people::Character;

    fn with(key: &str) -> Wear {
        let mut it = Outfit { driver: Character::default(), wear: Wear::default() };
        it.put_on(crate::shop::find(key).unwrap());
        it.wear
    }

    fn area(m: &Shape) -> f32 {
        m.faces().map(|(_, n)| n.length() / 2.0).sum()
    }

    #[test]
    fn marks_are_cut_out_of_the_paint_and_change_nothing_else() {
        for kind in CarKind::GARAGE {
            let plain = garage::body(kind, garage::paint(kind));
            let (low, high) = plain.bounds();
            for item in ITEMS.iter().filter(|i| matches!(i.shelf(), Shelf::Finish | Shelf::Stripes)) {
                let m = body(kind, garage::paint(kind), with(item.key));
                let (a, b) = m.bounds();
                assert!(a.distance(low) < 1e-3 && b.distance(high) < 1e-3, "{} on {kind:?}", item.key);
                let (now, was) = (area(&m), area(&plain));
                assert!((now / was - 1.0).abs() < 0.002, "{} on {kind:?}: {was} m2 became {now}", item.key);
                assert!(m.triangles() < 90_000, "{} on {kind:?}: {}", item.key, m.triangles());
                assert!(m.points().chain(m.normals()).all(|p| p.is_finite()));
            }
        }
    }

    #[test]
    fn everything_for_cars_shows_on_every_car() {
        for kind in CarKind::GARAGE {
            let build = |wear| {
                let mesh = whole(kind, garage::paint(kind), wear).build();
                let colors = mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap().get_bytes().to_vec();
                (mesh.count_vertices(), colors)
            };
            let plain = build(Wear::default());
            assert!(build(Wear::from_bytes(&[])) == plain);
            for item in &ITEMS {
                let own_wheels = rides::from_the_road(kind) && item.shelf() == Shelf::Wheels;
                let on_car = matches!(item.shelf(), Shelf::Paint | Shelf::Finish | Shelf::Stripes | Shelf::Wheels | Shelf::Glow);
                if on_car && !own_wheels {
                    assert!(build(with(item.key)) != plain, "{} doesn't show on {kind:?}", item.key);
                }
            }
        }
    }

    /// Everybody has to know at a glance which ball is theirs.
    #[test]
    fn a_marked_ball_is_still_mostly_its_own_color() {
        for item in Shelf::Ball.items() {
            let Make::Ball(mark) = item.make else { panic!() };
            let count = 4000;
            let marked = (0..count).filter(|i| mark(spread(*i, count), scene::PINK).is_some()).count();
            let share = marked as f32 / count as f32;
            assert!((0.05..0.45).contains(&share), "{}: {share}", item.key);
        }
    }

    #[test]
    fn wheels_stay_round_and_the_same_size() {
        for item in Shelf::Wheels.items() {
            for kind in CarKind::GARAGE {
                for ((at, new), (_, old)) in turning(kind, with(item.key)).into_iter().zip(garage::turning(kind)) {
                    let (new, old) = (new.bounds(), old.bounds());
                    assert!((new.1.y - old.1.y).abs() < 0.02, "{} on {kind:?}", item.key);
                    let out = |b: (Vec3, Vec3)| b.0.x.abs().max(b.1.x.abs());
                    assert!(out(new) < out(old) + 0.05, "{} on {kind:?} at {at}: {} sticks out", item.key, out(new));
                }
            }
        }
    }

    #[test]
    fn the_glow_lies_flat_around_the_car() {
        for kind in CarKind::GARAGE {
            let mut m = Shape::new();
            glow(&mut m, kind, &[0x25E0D0]);
            let spec = kind.spec();
            let (low, high) = m.bounds();
            assert!(low.y > 0.0 && high.y < 0.05);
            assert!(high.x > spec.half_width + 0.3 && high.x < spec.half_width + 0.8);
            assert!(high.z > spec.half_length + 0.3 && high.z < spec.half_length + 0.8);
            assert!(m.normals().all(|n| n.y > 0.9), "{kind:?} glows downwards");
        }
    }
}
