//! The shapes of what the shop sells for cars and balls. All of it is worked into the
//! mesh that is drawn anyway, so it costs nothing while driving.

use bevy::prelude::*;
use sim::{BALL_RADIUS, CarKind};
use std::f32::consts::{PI, TAU};

use crate::{
    art::{Facet, MATTE, POLISHED, Rgb, Shape, Surface, is_living, linear, scatter},
    bodywork::RUBBER,
    bikes, cargo, fleet, garage, rides,
    scene::{self, ACCENT, CHROME, DARK, PAINT},
    shop::{Make, Shelf, Wear},
    tires::{SIDE, rolling, tire},
    tuning::{self, Sits},
};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn mix(a: Rgb, b: Rgb, share: f32) -> Rgb {
    [16, 8, 0].into_iter().fold(0, |all, at| {
        let (a, b) = ((a >> at & 255) as f32, (b >> at & 255) as f32);
        all | ((a + (b - a) * share) as u32) << at
    })
}

// ------------------------------------------------------------------- Cars

/// The paint of a car: what was bought, or else `usual`.
pub fn paint(wear: Wear, usual: Rgb) -> Rgb {
    match wear.on(Shelf::Paint).map(|i| i.make) {
        _ if let Some(color) = wear.mixed() => plain(color),
        Some(Make::Paint(color) | Make::Living(color, _)) => color,
        _ => usual,
    }
}

/// A mixed color as it is on a car: never to the last step like something else there, or finish and stripes would go over that too.
pub fn plain(color: Rgb) -> Rgb {
    if [PAINT, CHROME, ACCENT, DARK, RUBBER].contains(&color) { color ^ 1 } else { color }
}

/// Finish and stripes, on everything of a car that has its paint. `usual` is the paint
/// it would have without a bought one.
pub fn finish(m: &mut Shape, kind: CarKind, usual: Rgb, wear: Wear) {
    // The taxi and the surf wagon only come in one color, so they are painted over.
    let only = rides::from_the_road(kind).then(|| garage::paint(kind));
    let color = paint(wear, only.unwrap_or(usual));
    let from = only.unwrap_or(color);
    let works = [Shelf::Finish, Shelf::Stripes].map(|s| wear.on(s).map(|i| i.make));
    let living = match wear.on(Shelf::Paint).map(|i| i.make) {
        Some(Make::Living(_, surface)) => Some(surface),
        _ => None,
    };
    if works.iter().all(Option::is_none) && from == color && living.is_none() {
        return;
    }
    let mut painter = Painter::new(m, kind, from, color);
    if let Some(surface) = living {
        painter.facets.iter_mut().for_each(|f| f.live(surface));
    }
    for work in works {
        if let Some(Make::Finish(draw) | Make::Stripes(draw)) = work {
            draw(&mut painter);
        }
    }
    painter.facets.iter().for_each(|f| m.put(f));
}

/// The colors of the light under a car, for those that have bought one.
pub fn underglow(wear: Wear) -> Option<&'static [Rgb]> {
    let Some(Make::Glow(colors)) = wear.on(Shelf::Glow).map(|i| i.make) else { return None };
    Some(colors)
}

/// The handlebars of a bike, with what turns with them.
pub fn bars(kind: CarKind, usual: Rgb, wear: Wear) -> Option<Shape> {
    let mut m = bikes::bars(kind, paint(wear, usual))?;
    finish(&mut m, kind, usual, wear);
    Some(m)
}

/// `garage::body` with everything on it.
pub fn body(kind: CarKind, usual: Rgb, wear: Wear) -> Shape {
    let mut m = tuning::roomy(garage::body(kind, paint(wear, usual)), kind, &Sits::of(kind, wear));
    finish(&mut m, kind, usual, wear);
    m
}

/// The same with what is tied onto the car.
pub fn loaded(kind: CarKind, usual: Rgb, wear: Wear) -> Shape {
    let mut m = sprung(kind, usual, wear);
    for part in bikes::unsprung(kind).into_iter().flatten() {
        m.add(&part, Transform::IDENTITY);
    }
    m
}

/// But without what goes up and down with the wheels of a bike.
pub fn sprung(kind: CarKind, usual: Rgb, wear: Wear) -> Shape {
    let mut m = body(kind, usual, wear);
    if let Some(bars) = bars(kind, usual, wear) {
        m.add(&bars, Transform::IDENTITY);
    }
    cargo::load(&mut m, kind, wear);
    m
}

/// And with its wheels, as they stand. Whoever draws it has to put it lower by `Sits::drop`. What lies on the road under it
/// is in `shade`.
pub fn whole(kind: CarKind, usual: Rgb, wear: Wear) -> Shape {
    let mut m = loaded(kind, usual, wear);
    for (place, wheel) in standing(kind, wear) {
        m.add(&wheel, Transform::from_translation(place));
    }
    if let Some(raise) = tuning::raise(kind, wear) {
        m.add(&raise.under(kind), Transform::IDENTITY);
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

/// `garage::turning` with the wheels that were bought and on the tires that were chosen. Bikes keep theirs.
pub fn turning(kind: CarKind, wear: Wear) -> Vec<(Vec3, Shape)> {
    crate::tires::on(crate::tuning::tires(kind, wear), || dressed(kind, wear))
}

fn dressed(kind: CarKind, wear: Wear) -> Vec<(Vec3, Shape)> {
    let mut wheels = garage::turning(kind);
    if kind.is_bike() {
        return wheels;
    }
    let draws = match wear.on(Shelf::Wheels).map(|i| i.make) {
        Some(Make::Wheels(draw)) => Some((draw, draw)),
        Some(Make::WheelsButOne(draw, odd)) => Some((draw, odd)),
        _ => None,
    };
    if let Some((draw, odd)) = draws {
        for (i, ((place, wheel), (_, _, radius, width))) in wheels.iter_mut().zip(garage::axles(kind).into_iter().flat_map(|a| [a; 2])).enumerate() {
            let turn = Quat::from_rotation_z(-place.x.signum() * PI / 2.0);
            // The front left one, as the shop shows a car from that side.
            let draw = if i == 0 { odd } else { draw };
            *wheel = Shape::new();
            wheel.add(&draw(radius, width / 2.0), Transform::from_rotation(turn));
        }
    }
    match tuning::raise(kind, wear) {
        Some(raise) => raise.wheels(kind, wheels),
        None => wheels,
    }
}

/// The same where they are on a car that stands still, and leaning as they do there.
pub fn standing(kind: CarKind, wear: Wear) -> Vec<(Vec3, Shape)> {
    let (sits, mut wheels) = (Sits::of(kind, wear), turning(kind, wear));
    if sits == Sits::default() {
        return wheels;
    }
    for (i, (place, wheel)) in wheels.iter_mut().enumerate() {
        let at = sits.wheel(*place, i > 1, sits.drop);
        let upright = std::mem::take(wheel);
        wheel.add(&upright, Transform::from_rotation(at.rotation));
        *place = at.translation;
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
            None if kind.is_bike() => (0.28, 0.86),
            None if kind == CarKind::Woodie => (0.27, 1.02),
            None if kind == CarKind::Albatross => (0.16, 0.86),
            None if kind == CarKind::Bogetta => (0.17, 0.70),
            None if kind == CarKind::ShotCaller => (0.17, 0.84),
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
                // Marks on paint that moves stay where they are.
                piece.colors = piece.colors.map(|c| [new[0], new[1], new[2], if is_living(c[3]) { 2.0 } else { c[3] }]);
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

    /// Whether a spot this large would lie under dark words that are right on the paint.
    fn is_written(&self, face: Face, middle: Vec2, radius: f32) -> bool {
        let (at, half) = match (self.kind, face) {
            (CarKind::Bus, Face::Side(_)) => (Vec2::new(-0.17, 1.21), Vec2::new(1.95, 0.14)),
            (CarKind::Bogetta, Face::Side(_)) => (Vec2::new(0.16, 0.46), Vec2::new(0.36, 0.07)),
            (CarKind::Police, Face::Top) => (Vec2::new(0.0, 1.89), Vec2::new(0.50, 0.26)),
            _ => return false,
        };
        ((middle - at).abs() - half).max(Vec2::ZERO).length() < radius
    }

    /// Changes the color corner by corner, from its place, which way it looks and what
    /// it was. Paint that moves has a shine of its own.
    fn tone(&mut self, new: impl Fn(Vec3, Vec3, [f32; 4]) -> [f32; 4]) {
        for f in self.facets.iter_mut().filter(|f| !is_living(f.colors[0][3])) {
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
    p.tone(|_, _, c| [c[0], c[1], c[2], MATTE]);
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
    // Its doors already say what it is, and its bonnet is dark.
    if p.kind == CarKind::Dogleg {
        let middle = Vec2::new(0.0, p.long * 0.25);
        return one(p, Face::Top, middle, p.wide * 0.33, |x, y| Vec2::new(x, -y));
    }
    // No room on these doors, so it goes on the bonnet and the boot.
    if matches!(p.kind, CarKind::Police | CarKind::Pickup | CarKind::GolfCart | CarKind::Woodie) {
        // The boot of the police has words on it.
        let places: &[(f32, f32)] = if p.kind == CarKind::Police { &[(-0.62, 0.52)] } else { &[(-0.62, 0.52), (0.80, 0.34)] };
        for &(z, r) in places {
            let (middle, r) = (Vec2::new(0.0, p.long * z), p.wide * r);
            one(p, Face::Top, middle, r, |x, y| Vec2::new(x, -y));
        }
        return;
    }
    // Beside the names and numbers these already have.
    let (middle, r) = match p.kind {
        CarKind::Albatross => (Vec2::new(0.95, 0.71), 0.115),
        // Away from the 6, or together they would be a 16.
        CarKind::Bogetta => (Vec2::new(1.425, 0.46), 0.09),
        CarKind::Bus => (Vec2::new(4.0, 1.21), 0.165),
        CarKind::ShotCaller => (Vec2::new(0.98, 0.45), 0.19),
        CarKind::IceCream => (Vec2::new(2.22, 0.80), 0.13),
        CarKind::Scooter => (Vec2::new(0.40, 0.55), 0.115),
        CarKind::Cruiser => (Vec2::new(-0.24, 0.82), 0.075),
        CarKind::Rocket => (Vec2::new(-0.50, 0.79), 0.085),
        CarKind::DirtBike => (Vec2::new(0.42, 0.775), 0.078),
        _ => (p.at(0.5, 0.52), p.tall() * 0.44),
    };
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
            if !p.is_written(face, middle + off, r) {
                p.disc(face, middle + off, r, 12, ink);
            }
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
    let mut nose = p.at(0.0, 0.0);
    // The tips of these keep their own color.
    nose.x += match p.kind {
        CarKind::Albatross => 0.45,
        CarKind::Bogetta => 0.35,
        _ => 0.0,
    };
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

const GOLD: Rgb = 0xE8B23A;

/// As `Shape::lathe`, but not the same all around: `at` gets the row and which of the `sides` it is, and says how far out
/// and how high that corner is.
fn pressed(m: &mut Shape, rows: usize, sides: usize, at: impl Fn(usize, usize) -> (f32, f32), color: impl Fn(usize, usize) -> Option<Rgb>) {
    let corner = |row: usize, i: usize| {
        let ((r, y), a) = (at(row, i % sides), (i % sides) as f32 / sides as f32 * TAU);
        v(a.cos() * r, y, -a.sin() * r)
    };
    let rows: Vec<Vec<Vec3>> = (0..rows).map(|row| (0..=sides).map(|i| corner(row, i)).collect()).collect();
    m.skin(&rows, color);
}

/// Of the fifties: a rounded white band, a painted rim, and a chrome cap with a high dome and eight flutes around it.
pub fn whitewall(r: f32, w: f32) -> Shape {
    const BLUE: Rgb = 0x3E6E86;
    // Darker than elsewhere, or it would be lost beside so much white.
    const STEEL: Rgb = 0xBDB1B4;
    let mut m = Shape::new();
    rolling(&mut m, r, w, SIDE);
    m.lathe(Vec3::ZERO, &[(r * 0.91, w * 1.0), (r * 0.87, w * 1.07), (r * 0.77, w * 1.07), (r * 0.735, w * 0.97), (r * 0.70, w * 0.90)], 24, |i| if i == 3 { RUBBER } else { PAINT });
    m.numbered(POLISHED);
    m.lathe(Vec3::ZERO, &[(r * 0.705, w * 0.88), (r * 0.695, w * 1.06), (r * 0.665, w * 1.06), (r * 0.65, w * 0.84)], 24, |_| STEEL);
    m.lit();
    m.lathe(Vec3::ZERO, &[(r * 0.655, w * 0.86), (r * 0.62, w * 0.66), (r * 0.40, w * 0.62)], 24, |i| if i == 0 { 0x2C5068 } else { BLUE });
    // The flutes are pressed into the slope between the edge of the cap and its dome.
    m.numbered(POLISHED);
    let cap = [(0.46, 0.62, 0.0), (0.455, 0.88, 0.0), (0.42, 0.96, 0.0), (0.38, 0.92, 0.06), (0.27, 0.91, 0.07), (0.17, 1.10, 0.0), (0.0, 1.15, 0.0)];
    pressed(&mut m, cap.len(), 24, |row, i| {
        let (out, y, deep) = cap[row];
        (r * out, w * (y - if i % 3 == 0 { deep * 2.0 } else { 0.0 }))
    }, |row, i| Some(if row == 0 || (row == 3 && i % 3 != 1) { 0x857A90 } else { STEEL }));
    m.lit();
    m
}

/// Eight open spokes with a ridge along each, over a deep dish with the brake in it.
pub fn golden(r: f32, w: f32) -> Shape {
    const DEEP: Rgb = 0xA06A22;
    let mut m = Shape::new();
    tire(&mut m, r, w, None);
    m.numbered(POLISHED);
    m.lathe(Vec3::ZERO, &[(r * 0.79, w * 0.95), (r * 0.775, w * 1.10), (r * 0.72, w * 1.12), (r * 0.69, w * 1.00)], 24, |_| GOLD);
    m.lit();
    m.lathe(Vec3::ZERO, &[(r * 0.69, w * 1.00), (r * 0.67, w * 0.62), (r * 0.65, -w * 0.10)], 24, |i| if i == 0 { DEEP } else { DARK });
    m.lathe(Vec3::ZERO, &[(r * 0.66, -w * 0.08), (0.0, -w * 0.08)], 16, |_| RUBBER);
    m.lathe(Vec3::ZERO, &[(r * 0.50, -w * 0.08), (r * 0.49, w * 0.12), (r * 0.16, w * 0.12)], 16, |i| if i == 1 { 0x6A6385 } else { DARK });
    // Wide where they leave the hub and where they meet the rim. Each side of the ridge catches the light at its own time.
    let along = [(0.13, 0.072, 1.02), (0.42, 0.048, 1.03), (0.695, 0.085, 0.93)];
    for i in 0..8 {
        let turn = Quat::from_rotation_y(i as f32 / 8.0 * TAU);
        for two in along.windows(2) {
            let [a, b] = [two[0], two[1]].map(|(out, wide, y)| {
                [(-1.0, y - 0.42), (-1.0, y - 0.10), (0.0, y), (1.0, y - 0.10), (1.0, y - 0.42)].map(|(x, y)| turn * v(x * wide * r, y * w, -out * r))
            });
            for k in 0..4 {
                m.quad(a[k], a[k + 1], b[k + 1], b[k], [DEEP, GOLD, 0xF6CC60, DEEP][k]);
            }
        }
    }
    m.numbered(POLISHED);
    m.lathe(Vec3::ZERO, &[(r * 0.19, w * 0.02), (r * 0.19, w * 1.02), (r * 0.16, w * 1.08), (r * 0.125, w * 1.08)], 14, |_| GOLD);
    m.lit();
    m.lathe(Vec3::ZERO, &[(r * 0.13, w * 1.08), (r * 0.115, w * 1.00), (r * 0.04, w * 1.00)], 12, |_| DARK);
    m.lathe(Vec3::ZERO, &[(r * 0.075, w * 0.98), (r * 0.065, w * 1.12), (0.0, w * 1.15)], 6, |_| GOLD);
    m
}

/// Wires that stick far out of the side, as on the slow parades of Houston.
pub fn poke(r: f32, w: f32) -> Shape {
    const WIRES: usize = 20;
    let mut m = Shape::new();
    tire(&mut m, r, w, Some(0xF7F1E3));
    let out = w + r * 0.82;
    m.lathe(Vec3::ZERO, &[(r * 0.78, w * 0.95), (r * 0.76, w * 1.12), (r * 0.70, w * 1.12), (r * 0.67, w * 0.4)], 24, |i| if i == 1 { GOLD } else { CHROME });
    m.lathe(Vec3::ZERO, &[(r * 0.68, w * 0.4), (0.0, w * 0.4)], 16, |_| RUBBER);
    // Out to the elbow, and from there to the hub.
    for i in 0..WIRES {
        let way = |a: f32, r: f32, y: f32| v(a.sin() * r, y, a.cos() * r);
        let a = i as f32 / WIRES as f32 * TAU;
        let bend = a + 0.10 * if i % 2 == 0 { 1.0 } else { -1.0 };
        let elbow = way(bend, r * 0.47, out * 0.86);
        m.bar(way(a, r * 0.69, w * 0.9), elbow, r * 0.020, 4, CHROME);
        m.bar(elbow, way(bend, r * 0.16, out), r * 0.020, 4, CHROME);
    }
    m.lathe(Vec3::ZERO, &[(r * 0.13, w * 0.4), (r * 0.13, out * 0.94), (r * 0.19, out * 0.96), (r * 0.19, out * 1.03), (r * 0.10, out * 1.08), (0.0, out * 1.09)], 12, |i| if i > 2 { GOLD } else { CHROME });
    // The nut has two ears.
    let mut ears = Shape::new();
    ears.cube(v(0.0, out * 1.08, 0.0), v(r * 0.56, r * 0.07, r * 0.10), GOLD);
    m.add(&ears, Transform::IDENTITY);
    m
}

/// A cover that is a little domed, with twelve vents. The edge before each is raised to push the air out.
pub fn turbofan(r: f32, w: f32) -> Shape {
    const SIDES: usize = 36;
    let mut m = Shape::new();
    tire(&mut m, r, w, None);
    let cover = [(0.80, 0.95), (0.785, 1.07), (0.745, 1.08), (0.71, 1.02), (0.45, 1.04), (0.39, 1.09), (0.17, 1.12)];
    let at = |row: usize, i: usize| (r * cover[row].0, w * (cover[row].1 + if i % 3 == 2 && (3..5).contains(&row) { 0.10 } else { 0.0 }));
    pressed(&mut m, cover.len(), SIDES, at, |row, i| match (row, i % 3) {
        (3, 2) => None,
        (0 | 2, _) => Some(0xB9A9A8),
        (3, 1) => Some(0xDCC8B4),
        _ => Some(PAINT),
    });
    // Down through the cover on all four sides of a vent.
    for i in (2..SIDES).step_by(3) {
        let corner = |row: usize, i: usize, deep: f32| {
            let ((out, y), a) = (at(row, i % SIDES), i as f32 / SIDES as f32 * TAU);
            v(a.cos() * out, y - deep * w, -a.sin() * out)
        };
        let edge = [(3, i), (3, i + 1), (4, i + 1), (4, i)];
        for k in 0..4 {
            let ((a, b), (c, d)) = (edge[k], edge[(k + 1) % 4]);
            let side = if k == 1 { 0x8F83A0 } else { DARK };
            m.quad(corner(a, b, 0.0), corner(c, d, 0.0), corner(c, d, 0.45), corner(a, b, 0.45), side);
        }
        let [a, b, c, d] = edge.map(|(row, i)| corner(row, i, 0.45));
        m.quad(a, b, c, d, RUBBER);
    }
    m.lathe(Vec3::ZERO, &[(r * 0.175, w * 1.10), (r * 0.15, w * 1.04), (0.0, w * 1.04)], 12, |_| DARK);
    m.lathe(Vec3::ZERO, &[(r * 0.12, w * 1.04), (r * 0.115, w * 1.15), (r * 0.09, w * 1.17), (0.0, w * 1.17)], 6, |i| if i == 0 { 0xB97F1E } else { ACCENT });
    m
}

/// Half an orange: the rind around it, and eight pieces so full of juice that they bulge.
pub fn citrus(r: f32, w: f32) -> Shape {
    let mut m = Shape::new();
    rolling(&mut m, r, w, SIDE);
    let rind = [(r * 0.915, w * 0.98), (r * 0.90, w * 1.08), (r * 0.85, w * 1.13), (r * 0.80, w * 1.12), (r * 0.785, w * 1.02)];
    m.lathe(Vec3::ZERO, &rind, 24, |i| if i == 0 { 0xC9651C } else { 0xEE8A2A });
    m.lathe(Vec3::ZERO, &[(r * 0.79, w * 1.05), (r * 0.72, w * 0.99), (0.0, w * 0.97)], 24, |_| 0xFFF1D6);
    m.numbered(POLISHED);
    for i in 0..8 {
        let turn = Quat::from_rotation_y((i as f32 + 0.5) / 8.0 * TAU);
        let edge = [(0.0, 0.09), (0.125, 0.36), (0.205, 0.57), (0.13, 0.675), (0.0, 0.70), (-0.13, 0.675), (-0.205, 0.57), (-0.125, 0.36)];
        let ring = |size: f32, y: f32| edge.map(|(x, out)| turn * v(x * size * r, w * y, -(0.46 + (out - 0.46) * size) * r));
        let (low, high, top) = (ring(1.0, 0.96), ring(0.80, 1.09), turn * v(0.0, w * 1.14, -r * 0.47));
        let from = m.count();
        for k in 0..8 {
            let next = (k + 1) % 8;
            m.quad(low[k], low[next], high[next], high[k], 0xE98A1C).tri(high[k], high[next], top, if k % 2 == 0 { 0xFFB03A } else { 0xFFA42E });
        }
        // Round like a cushion.
        let middle = turn * v(0.0, w * 0.96 - r * 0.10, -r * 0.45);
        m.bend(from, |p| p - middle);
    }
    m.lit();
    m
}

/// A thick ring of dough. The icing has run down over its edge, further in some places than in others.
pub fn donut(r: f32, w: f32) -> Shape {
    const SIDES: usize = 28;
    let mut m = Shape::new();
    // The rubber ends lower than usual, under the dough, or one could see through between them.
    rolling(&mut m, r, w, (0.89, 0.96));
    // Across the ring, from its outer edge at 0 over the top to the hole at PI.
    let on = |a: f32, more: f32| (r * (0.575 + a.cos() * (0.325 + more * 0.3)), w * (0.94 + a.sin() * (0.24 + more)));
    let from = m.count();
    m.lathe(Vec3::ZERO, &[(r * 0.915, w * 0.95), on(0.28, 0.0), on(0.70, 0.0), on(1.25, -0.03)], SIDES, |i| if i == 0 { 0xA86C34 } else { 0xD39A55 });
    m.lathe(Vec3::ZERO, &[on(2.3, 0.0), on(2.85, 0.0), (r * 0.25, w * 0.90), (r * 0.27, w * 0.40)], 14, |i| if i == 2 { 0xA86C34 } else { 0xD39A55 });
    let drops = [1.05, 0.45, 0.30, 0.95, 1.10, 0.90, 0.25, 0.50, 1.00, 1.08, 0.35, 0.60, 1.05, 0.75];
    let icing = |row: usize, i: usize| {
        let first = if i % 2 == 0 { drops[i / 2] } else { (drops[i / 2] + drops[(i / 2 + 1) % 14]) / 2.0 };
        let last = 2.62 + (i as f32 / SIDES as f32 * TAU * 3.0).sin() * 0.20;
        match row {
            0 => on(first, 0.005),
            1 => on(first + 0.07, 0.05),
            2 => on((first + 1.55) / 2.0, 0.06),
            3 => on(1.95, 0.06),
            4 => on(last - 0.07, 0.05),
            _ => on(last, 0.005),
        }
    };
    pressed(&mut m, 6, SIDES, icing, |row, _| Some(if row == 0 || row == 4 { 0xA98AD0 } else { 0xCDB2EE }));
    // As round to the light as it would be if a tire were not so flat.
    m.bend(from, |p| {
        let out = v(p.x, 0.0, p.z);
        out.normalize_or_zero() * ((out.length() / r - 0.575) / 0.35) + Vec3::Y * ((p.y / w - 0.80) / 0.45).max(0.0)
    });
    m.lathe(Vec3::ZERO, &[(r * 0.28, w * 0.42), (0.0, w * 0.42)], 12, |_| RUBBER);
    // They have sunk in a little.
    for i in 0..12 {
        let (turn, a) = ((i as f32 + scatter(i as i32, 31) * 0.5) / 12.0 * TAU, [1.38, 2.05, 1.66][i % 3]);
        let mut one = Shape::new();
        let (wide, long) = ((r * 0.030, r * 0.075), (r * 0.020, r * 0.065));
        one.block_at(0.0, (0.0, w * 0.075), (wide.0, -wide.1, wide.1), (long.0, -long.1, long.1), [PAINT, ACCENT, 0x17A398, 0xEE8A2A][i % 4]);
        let (out, y) = on(a, 0.015);
        let lean = Quat::from_rotation_arc(Vec3::Y, v(a.cos() * w * 0.35, r * 0.40, 0.0).normalize());
        let at = Transform::from_translation(v(out, y, 0.0)).with_rotation(lean * Quat::from_rotation_y(scatter(i as i32, 77) * PI));
        m.add(&one, Transform::from_rotation(Quat::from_rotation_y(turn)) * at);
    }
    m
}

/// What nobody sees until a wheel lies beside the car: its back is closed.
fn backed(m: &mut Shape, r: f32, w: f32) {
    m.lathe(Vec3::ZERO, &[(0.0, -w * 0.96), (r * 0.6, -w)], 24, |_| RUBBER);
}

/// Bright metal, and what is further and further in.
const SILVER: [Rgb; 4] = [0xEFECF0, 0xCBC8D4, 0xA6A5B9, 0x7F7F99];

/// A deep dish: polished steps go down and down, and all the way in there is a small center of gold.
pub fn cup(r: f32, w: f32) -> Shape {
    let mut m = Shape::new();
    backed(&mut m, r, w);
    tire(&mut m, r, w, None);
    m.numbered(POLISHED);
    m.lathe(Vec3::ZERO, &[(r * 0.79, w * 0.95), (r * 0.775, w * 1.10), (r * 0.725, w * 1.10)], 24, |_| SILVER[0]);
    m.lit();
    // Each step on its own, or the light would make one round funnel of them. What looks out is lighter than the way down to it.
    let steps = [(0.725, 1.10), (0.705, 0.72), (0.640, 0.68), (0.620, 0.26), (0.555, 0.22), (0.535, -0.20), (0.470, -0.24), (0.455, -0.62)];
    let tones = [0x8F8DA6, 0xD3D0DB, 0x77758F, 0xB0AEC2, 0x5F5C78, 0x8E8CA6, 0x4C4866];
    for (i, two) in steps.windows(2).enumerate() {
        m.lathe(Vec3::ZERO, &[(r * two[0].0, w * two[0].1), (r * two[1].0, w * two[1].1)], 24, |_| tones[i]);
    }
    m.lathe(Vec3::ZERO, &[(r * 0.455, -w * 0.62), (0.0, -w * 0.62)], 24, |_| RUBBER);
    // Wide where they meet the last step, with a ridge along each.
    let along = [(0.12, 0.030, -0.18), (0.46, 0.082, -0.30)];
    for i in 0..6 {
        let turn = Quat::from_rotation_y(i as f32 / 6.0 * TAU);
        let [a, b] = along.map(|(out, wide, y)| {
            [(-1.0, -0.62), (-1.0, y - 0.08), (0.0, y), (1.0, y - 0.08), (1.0, -0.62)].map(|(x, y)| turn * v(x * wide * r, y * w, -out * r))
        });
        for k in 0..4 {
            m.quad(a[k], a[k + 1], b[k + 1], b[k], [0xA06A22, GOLD, 0xF6CC60, 0xA06A22][k]);
        }
    }
    m.numbered(POLISHED);
    m.lathe(Vec3::ZERO, &[(r * 0.155, -w * 0.62), (r * 0.155, -w * 0.12), (r * 0.125, -w * 0.04), (r * 0.07, -w * 0.04)], 14, |_| GOLD);
    m.lathe(Vec3::ZERO, &[(r * 0.07, -w * 0.06), (r * 0.06, w * 0.10), (0.0, w * 0.13)], 10, |_| SILVER[0]);
    m.lit();
    m
}

/// A net of gold: straps that lean one way over straps that lean the other way, in a polished rim.
pub fn nets(r: f32, w: f32) -> Shape {
    const STRAPS: usize = 12;
    const DEEP: Rgb = 0x9A6420;
    let mut m = Shape::new();
    backed(&mut m, r, w);
    tire(&mut m, r, w, None);
    m.numbered(POLISHED);
    m.lathe(Vec3::ZERO, &[(r * 0.79, w * 0.95), (r * 0.775, w * 1.10), (r * 0.715, w * 1.12), (r * 0.69, w * 0.96)], 24, |i| SILVER[i / 2]);
    m.lit();
    m.lathe(Vec3::ZERO, &[(r * 0.69, w * 0.96), (r * 0.67, w * 0.10)], 24, |_| DARK);
    m.lathe(Vec3::ZERO, &[(r * 0.67, w * 0.10), (0.0, w * 0.10)], 24, |_| RUBBER);
    // The upper ones lie right on the lower ones, wherever they cross.
    for (lean, lower) in [(-0.785, 0.12), (0.785, 0.0)] {
        for i in 0..STRAPS {
            let a = i as f32 / STRAPS as f32 * TAU;
            let at = |a: f32, out: f32| v(a.sin() * out * r, 0.0, -a.cos() * out * r);
            let (from, to) = (at(a, 0.16), at(a + lean, 0.685));
            let wide = (to - from).cross(Vec3::Y).normalize() * r * 0.024;
            let across = |p: Vec3, y: f32| {
                let y = y - lower;
                [(-1.0, y - 0.22), (-1.0, y), (1.0, y), (1.0, y - 0.22)].map(|(x, y)| p + wide * x + Vec3::Y * y * w)
            };
            let (a, b) = (across(from, 1.02), across(to, 0.90));
            for k in 0..3 {
                m.quad(a[k], a[k + 1], b[k + 1], b[k], if k == 1 { if lower > 0.0 { 0xCF9830 } else { 0xEDBB45 } } else { DEEP });
            }
        }
    }
    m.numbered(POLISHED);
    m.lathe(Vec3::ZERO, &[(r * 0.215, w * 0.10), (r * 0.215, w * 1.03), (r * 0.185, w * 1.10), (r * 0.10, w * 1.10)], 16, |_| 0xF0C452);
    m.lathe(Vec3::ZERO, &[(r * 0.10, w * 1.10), (r * 0.095, w * 1.02), (0.0, w * 1.02)], 12, |_| DEEP);
    m.lathe(Vec3::ZERO, &[(r * 0.065, w * 1.00), (r * 0.055, w * 1.12), (0.0, w * 1.15)], 8, |_| SILVER[0]);
    m.lit();
    m
}

/// Five broad spokes, each with a slot down into it.
pub fn five_spoke(r: f32, w: f32) -> Shape {
    let mut m = Shape::new();
    backed(&mut m, r, w);
    tire(&mut m, r, w, None);
    m.numbered(POLISHED);
    m.lathe(Vec3::ZERO, &[(r * 0.79, w * 0.95), (r * 0.775, w * 1.10), (r * 0.72, w * 1.12), (r * 0.69, w * 1.00)], 24, |i| SILVER[i / 2]);
    m.lathe(Vec3::ZERO, &[(r * 0.69, w * 1.00), (r * 0.66, w * 0.55)], 24, |_| SILVER[2]);
    m.lit();
    m.lathe(Vec3::ZERO, &[(r * 0.66, w * 0.55), (r * 0.64, -w * 0.10)], 24, |_| DARK);
    m.lathe(Vec3::ZERO, &[(r * 0.64, -w * 0.10), (0.0, -w * 0.10)], 24, |_| RUBBER);
    // Half of a spoke from the hub to the rim: how far out, half as wide as it is there, and how high.
    let edge = [(0.17, 0.115, 0.99), (0.31, 0.078, 0.97), (0.675, 0.112, 0.88)];
    let slot = [(0.33, 0.034, 0.966), (0.60, 0.040, 0.899)];
    for i in 0..5 {
        let turn = Quat::from_rotation_y(i as f32 / 5.0 * TAU);
        let at = |side: f32, (out, wide, y): (f32, f32, f32)| turn * v(side * wide * r, y * w, -out * r);
        let low = |p: Vec3, y: f32| p.with_y(y * w);
        let [l, q] = [-1.0, 1.0].map(|side| edge.map(|e| at(side, e)));
        let [s, t] = [-1.0, 1.0].map(|side| slot.map(|e| at(side, e)));
        m.quad(l[0], q[0], q[1], l[1], SILVER[1]).quad(l[1], q[1], t[0], s[0], SILVER[1]).quad(s[1], t[1], q[2], l[2], SILVER[1]);
        m.quad(l[1], s[0], s[1], l[2], SILVER[1]).quad(t[0], q[1], q[2], t[1], SILVER[1]);
        for k in 0..2 {
            m.quad(low(l[k], 0.30), l[k], l[k + 1], low(l[k + 1], 0.30), SILVER[3]);
            m.quad(q[k], low(q[k], 0.30), low(q[k + 1], 0.30), q[k + 1], SILVER[3]);
        }
        let hole = [s[0], t[0], t[1], s[1]];
        let floor = hole.map(|p| p - Vec3::Y * w * 0.24);
        for k in 0..4 {
            let n = (k + 1) % 4;
            m.quad(hole[k], hole[n], floor[n], floor[k], 0x4C4768);
        }
        m.quad(floor[0], floor[1], floor[2], floor[3], 0x5F5B7C);
    }
    m.numbered(POLISHED);
    m.lathe(Vec3::ZERO, &[(r * 0.235, w * 0.30), (r * 0.235, w * 0.99), (r * 0.215, w * 1.04), (r * 0.115, w * 1.04)], 20, |_| SILVER[1]);
    m.lathe(Vec3::ZERO, &[(r * 0.115, w * 1.02), (r * 0.105, w * 1.12), (0.0, w * 1.15)], 14, |_| SILVER[0]);
    m.lit();
    nuts(&mut m, r * 0.170, w * 1.03, (r * 0.026, w * 0.07), DARK);
    m
}

/// Five of them around the hub, from this height, that thick and high.
fn nuts(m: &mut Shape, out: f32, y: f32, (thick, high): (f32, f32), color: Rgb) {
    for i in 0..5 {
        let (sin, cos) = ((i as f32 + 0.5) / 5.0 * TAU).sin_cos();
        m.lathe(v(sin * out, y, -cos * out), &[(thick, 0.0), (thick * 0.9, high), (0.0, high)], 6, |_| color);
    }
}

/// What both kinds of steel wheel have: ten windows pressed through a plain dish, as far as the hub.
fn steelie(r: f32, w: f32) -> Shape {
    const SIDES: usize = 30;
    const STEEL: Rgb = 0x6C6D8A;
    let mut m = Shape::new();
    backed(&mut m, r, w);
    tire(&mut m, r, w, None);
    m.lathe(Vec3::ZERO, &[(r * 0.79, w * 0.95), (r * 0.775, w * 1.08), (r * 0.72, w * 1.08), (r * 0.655, w * 0.60)], 24, |i| if i < 2 { 0x8B8BA6 } else { 0x4F4D6B });
    let dish = [(0.68, 0.64), (0.565, 0.74), (0.445, 0.82), (0.36, 0.80)];
    pressed(&mut m, dish.len(), SIDES, |row, _| (r * dish[row].0, w * dish[row].1), |row, i| (row != 1 || i % 3 != 2).then_some(STEEL));
    for i in (2..SIDES).step_by(3) {
        let corner = |row: usize, i: usize, deep: f32| {
            let a = i as f32 / SIDES as f32 * TAU;
            v(a.cos() * r * dish[row].0, w * (dish[row].1 - deep), -a.sin() * r * dish[row].0)
        };
        let edge = [(1, i), (1, i + 1), (2, i + 1), (2, i)];
        for k in 0..4 {
            let ((a, b), (c, d)) = (edge[k], edge[(k + 1) % 4]);
            m.quad(corner(a, b, 0.0), corner(c, d, 0.0), corner(c, d, 0.4), corner(a, b, 0.4), DARK);
        }
    }
    m.lathe(Vec3::ZERO, &[(r * 0.58, w * 0.36), (r * 0.42, w * 0.44)], 15, |_| RUBBER);
    m
}

/// Plain steel under a cap that is still there.
pub fn capped(r: f32, w: f32) -> Shape {
    let mut m = steelie(r, w);
    m.numbered(POLISHED);
    m.lathe(Vec3::ZERO, &[(r * 0.385, w * 0.78), (r * 0.38, w * 0.94), (r * 0.35, w * 1.00), (r * 0.27, w * 0.96)], 20, |_| SILVER[0]);
    m.lathe(Vec3::ZERO, &[(r * 0.27, w * 0.96), (r * 0.25, w * 1.06), (r * 0.12, w * 1.10)], 16, |_| SILVER[1]);
    m.lathe(Vec3::ZERO, &[(r * 0.12, w * 1.10), (r * 0.10, w * 1.15), (0.0, w * 1.16)], 14, |_| SILVER[0]);
    m.lit();
    m
}

/// The one that has lost it: what was under there all along, and it has seen some rain.
pub fn uncapped(r: f32, w: f32) -> Shape {
    const RUST: Rgb = 0xA35B3C;
    let mut m = steelie(r, w);
    // The rust has spread from the hub, further in some places than in others.
    let bowl = [(0.36, 0.80), (0.335, 0.58), (0.25, 0.54), (0.15, 0.54)];
    pressed(&mut m, bowl.len(), 30, |row, _| (r * bowl[row].0, w * bowl[row].1), |row, i| {
        let far = [1, 2, 1, 0, 0, 0, 1, 0, 0, 0][i / 3];
        Some(if row + far > 2 { RUST } else { 0x4F4D6B })
    });
    m.lathe(Vec3::ZERO, &[(r * 0.155, w * 0.54), (r * 0.15, w * 0.86), (r * 0.12, w * 0.94), (0.0, w * 0.96)], 10, |i| if i == 0 { 0x7E4230 } else { RUST });
    nuts(&mut m, r * 0.245, w * 0.53, (r * 0.034, w * 0.16), SILVER[1]);
    m
}

// ------------------------------------------------------------------ Plates

#[derive(Clone, Copy)]
pub struct PlateLook {
    pub base: Rgb,
    pub ink: Rgb,
    /// The raised edge, and the screws if they are to be seen.
    pub rim: Rgb,
    pub screws: Option<Rgb>,
    /// How much of the left the text stays out of, and how far up it is.
    pub margin: f32,
    pub lift: f32,
    /// What else is on it, drawn around the middle of its front.
    pub extra: fn(&mut Shape),
}

/// How a plate looks.
pub fn plate(wear: Wear) -> PlateLook {
    match wear.on(Shelf::Plate).map(|i| i.make) {
        Some(Make::Plate(look)) => look,
        _ => PlateLook { base: PAINT, ink: DARK, rim: 0xE2D3BC, screws: Some(SCREW), margin: 0.0, lift: 0.0, extra: |_| {} },
    }
}

pub const SCREW: Rgb = 0x8E879C;

/// Flat on a plate: middle and size. Its raised edge goes over whatever reaches that far.
fn sticker(m: &mut Shape, (x, y): (f32, f32), (w, h): (f32, f32), color: Rgb) {
    let (low, high) = ((x - w / 2.0).max(-0.253), (x + w / 2.0).min(0.253));
    let (foot, head) = ((y - h / 2.0).max(-0.068), (y + h / 2.0).min(0.068));
    m.quad(v(low, foot, 0.001), v(high, foot, 0.001), v(high, head, 0.001), v(low, head, 0.001), color);
}

pub fn flag(m: &mut Shape) {
    sticker(m, (0.0, -0.063), (0.516, 0.020), 0x9CCB5A);
    sticker(m, (-0.225, -0.012), (0.007, 0.10), PAINT);
    m.tri(v(-0.221, 0.038, 0.001), v(-0.221, -0.006, 0.001), v(-0.172, 0.016, 0.001), 0xEE8A2A);
}

pub fn continental(m: &mut Shape) {
    sticker(m, (-0.224, 0.0), (0.068, 0.146), 0x2F4FA8);
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        m.cube(v(-0.225 + a.cos() * 0.021, 0.014 + a.sin() * 0.021, 0.0015), v(0.008, 0.008, 0.002), ACCENT);
    }
    m.cube(v(-0.225, -0.042, 0.0015), v(0.026, 0.02, 0.002), PAINT);
}

pub fn sunset(m: &mut Shape) {
    m.glowing();
    let p = |a: f32| v(a.cos() * 0.075, -0.045 + a.sin() * 0.075, 0.0);
    for i in 0..12 {
        let (a, b) = (i as f32 / 12.0 * PI, (i + 1) as f32 / 12.0 * PI);
        m.tri(v(0.0, -0.045, 0.0), p(a), p(b), 0xF59A45);
    }
    m.lit();
    sticker(m, (0.0, -0.052), (0.516, 0.018), 0xEE8A2A);
    sticker(m, (0.0, -0.067), (0.516, 0.012), 0x2A7C86);
}

pub fn bolts(m: &mut Shape) {
    for x in [-0.235, 0.235] {
        for y in [-0.052, 0.052] {
            sticker(m, (x, y), (0.02, 0.02), 0x8A5A1C);
        }
    }
}

// ------------------------------------------------------------------- Balls

/// A ball with the marks that were bought. Without any it is the usual one.
pub fn ball(color: Rgb, own: bool, wear: Wear) -> Mesh {
    let Some(Make::Ball(draw)) = wear.on(Shelf::Ball).map(|i| i.make) else {
        return scene::ball_mesh(color, own);
    };
    let mut m = Shape::new();
    if own {
        m.surface(Surface::Ball);
    }
    draw(&mut m, color);
    m.build()
}

/// Rows of flat mirrors, most of them in the color of the ball, on something darker.
pub fn disco(m: &mut Shape, color: Rgb) {
    const ROWS: usize = 11;
    m.glowing().sphere(Vec3::ZERO, Vec3::splat(BALL_RADIUS * 0.955), (ROWS, 20), |_, _| mix(color, 0x1A1030, 0.62));
    m.surface(Surface::Mirror);
    for row in 0..ROWS {
        let up = |k: f32| ((row as f32 + 0.5 + k) / ROWS as f32 - 0.5) * PI;
        let count = ((up(0.0).cos() * 21.0).round() as usize).max(4);
        for i in 0..count {
            let p = |x: f32, y: f32| {
                let (a, b) = ((i as f32 + 0.5 + x) / count as f32 * TAU, up(y));
                v(a.cos() * b.cos(), b.sin(), a.sin() * b.cos()) * BALL_RADIUS * 1.02
            };
            let r = scatter(row as i32 * 40 + i as i32, 77);
            let tint = if r > 0.86 { mix(color, PAINT, 0.55) } else if r < 0.2 { mix(color, 0x1A1030, 0.25) } else { color };
            m.quad(p(0.44, -0.43), p(-0.44, -0.43), p(-0.44, 0.43), p(0.44, 0.43), tint);
        }
    }
}

const GRID: (usize, usize) = (32, 52);

type Mark = dyn Fn(Vec3) -> Rgb;

/// The faces are cut along the edge of every mark, so it is sharp from close by as well.
pub fn marked(m: &mut Shape, color: Rgb, mark: fn(Vec3, Rgb) -> Option<Rgb>) {
    let from = m.count();
    let mark = move |way: Vec3| mark(way.normalize(), color).unwrap_or(color);
    let point = |r: usize, s: usize| {
        let (a, b) = (r as f32 / GRID.0 as f32 * PI, (s % GRID.1) as f32 / GRID.1 as f32 * TAU);
        v(a.sin() * b.cos(), -a.cos(), -a.sin() * b.sin()) * BALL_RADIUS
    };
    for r in 0..GRID.0 {
        for s in 0..GRID.1 {
            if r > 0 {
                cut(m, [point(r, s), point(r, s + 1), point(r + 1, s + 1)], &mark, 0);
            }
            if r + 1 < GRID.0 {
                cut(m, [point(r, s), point(r + 1, s + 1), point(r + 1, s)], &mark, 0);
            }
        }
    }
    m.bend(from, |at| at);
}

fn cut(m: &mut Shape, at: [Vec3; 3], mark: &Mark, depth: u32) {
    let middle = |i: usize| (at[i] + at[(i + 1) % 3]) / 2.0;
    let (own, mid) = (at.map(mark), [middle(0), middle(1), middle(2)]);
    let same = |colors: &[Rgb]| colors.iter().all(|c| *c == own[0]);
    if same(&own) && same(&mid.map(mark)) {
        m.tri(at[0], at[1], at[2], own[0]);
        return;
    }
    // In the end there is a corner on one side of the edge and two on the other.
    let alone = (0..3).find(|&i| own[(i + 1) % 3] == own[(i + 2) % 3]);
    if depth < 2 || (alone.is_none() && depth < 5) {
        for part in [[at[0], mid[0], mid[2]], [mid[0], at[1], mid[1]], [mid[2], mid[1], at[2]], mid] {
            cut(m, part, mark, depth + 1);
        }
        return;
    }
    let i = alone.unwrap_or(0);
    let (tip, b, c) = (at[i], at[(i + 1) % 3], at[(i + 2) % 3]);
    let (ink, rest) = (own[i], own[(i + 1) % 3]);
    if ink == rest {
        m.tri(tip, b, c, ink);
        return;
    }
    let edge = |far: Vec3| {
        let (mut near, mut off) = (0.0, 1.0);
        for _ in 0..8 {
            let half = (near + off) / 2.0;
            if mark(tip.lerp(far, half)) == ink { near = half } else { off = half }
        }
        tip.lerp(far, near)
    };
    let (d, e) = (edge(b), edge(c));
    m.tri(tip, d, e, ink).quad(d, b, c, e, rest);
}

/// Points spread evenly over a ball.
fn spread(i: usize, count: usize) -> Vec3 {
    let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
    let turn = i as f32 * PI * (3.0 - 5.0_f32.sqrt());
    let r = (1.0 - y * y).sqrt();
    v(turn.cos() * r, y, turn.sin() * r)
}

/// Fewer and larger than on a real one, so they are still there from down the road.
pub fn dimples(m: &mut Shape, ball: Rgb) {
    const COUNT: usize = 92;
    const AROUND: usize = 14;
    marked(m, ball, |_, _| None);
    let (side, floor) = (mix(ball, DARK, 0.26), mix(ball, DARK, 0.12));
    let own = m.number();
    for middle in (0..COUNT).map(|i| spread(i, COUNT)) {
        let right = middle.any_orthonormal_vector();
        let up = middle.cross(right);
        // Just above the ball, whose faces are a little inside of it.
        let p = |i: usize, r: f32| {
            let (sin, cos) = (i as f32 / AROUND as f32 * TAU).sin_cos();
            (middle * r.cos() + (right * cos + up * sin) * r.sin()) * BALL_RADIUS * 1.004
        };
        let from = m.count();
        if own == Surface::Ball.number() {
            m.surface(Surface::Bowl);
        }
        for i in 0..AROUND {
            m.quad(p(i, 0.080), p(i, 0.138), p(i + 1, 0.138), p(i + 1, 0.080), side);
        }
        // The light falls into it as into a bowl.
        m.bend(from, |at| at.normalize() * 1.6 - (at.normalize() - middle).normalize());
        if own == Surface::Ball.number() {
            m.surface(Surface::Ball);
        }
        let from = m.count();
        for i in 0..AROUND {
            m.tri(p(0, 0.0), p(i, 0.080), p(i + 1, 0.080), floor);
        }
        m.bend(from, |at| at);
    }
}

/// Craters, still hot at the bottom.
pub fn comet(way: Vec3, ball: Rgb) -> Option<Rgb> {
    const COUNT: usize = 13;
    (0..COUNT).find_map(|i| {
        let r = 0.19 + 0.19 * scatter(i as i32, 31);
        let far = spread(i, COUNT).dot(way).clamp(-1.0, 1.0).acos();
        (far < r).then(|| if far < r * 0.55 { mix(ball, 0xFFB347, 0.8) } else { mix(0x3A0A2E, ball, 0.45) })
    })
}

/// Where a ball has twelve big stars and twenty small ones between them: the corners and the
/// faces of a die with twenty sides.
fn die() -> impl Iterator<Item = (Vec3, bool)> {
    const GOLD: f32 = 1.618_034;
    let signs = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
    let round = |a: f32, b: f32| [v(0.0, a, b), v(a, b, 0.0), v(b, 0.0, a)];
    let big = signs.into_iter().flat_map(move |(p, q)| round(p, q * GOLD)).map(|c| (c, true));
    let small = signs.into_iter().flat_map(move |(p, q)| round(q * GOLD, p / GOLD).into_iter().chain([v(p, q, 1.0), v(p, q, -1.0)]));
    // One of them looks at whoever looks at the ball.
    let turn = Quat::from_rotation_arc(v(0.0, 1.0, GOLD).normalize(), Vec3::Z);
    big.chain(small.map(|c| (c, false))).map(move |(c, big)| (turn * c.normalize(), big))
}

pub fn stars(way: Vec3, _: Rgb) -> Option<Rgb> {
    die().find_map(|(middle, big)| {
        if way.dot(middle) < 0.8 {
            return None;
        }
        let right = if middle.y.abs() > 0.95 { Vec3::X } else { Vec3::Y.cross(middle).normalize() };
        let (x, y) = (way.dot(right), way.dot(middle.cross(right)));
        // One half of one point is like all the others.
        let a = (x.atan2(y) / TAU * 5.0 + 0.5).rem_euclid(1.0) - 0.5;
        let (sin, cos) = (a.abs() * TAU / 5.0).sin_cos();
        let (px, py) = (x.hypot(y) * cos, x.hypot(y) * sin);
        let long = if big { 0.36 } else { 0.15 };
        // How far outside the line from its tip to the dent beside it.
        let dent = Vec2::from_angle(PI / 5.0) * long * 0.55;
        let line = dent - Vec2::X * long;
        let out = (Vec2::new(px, py) - Vec2::X * long).perp_dot(line) / line.length();
        (out < 0.0).then_some(if big { PAINT } else { 0xFFD658 })
    })
}

/// Ribbons of candy that turn around the middle, the same from both sides. The faces follow
/// the ribbons, so every edge is one clean line up to the middle.
pub fn swirl(m: &mut Shape, ball: Rgb) {
    const ARMS: usize = 4;
    const ROWS: usize = 40;
    let from = m.count();
    let bands = [(0.0, 0.42, PAINT), (0.42, 0.56, mix(ball, DARK, 0.30)), (0.56, 1.0, ball)];
    let p = |row: usize, turn: f32| {
        let out = row as f32 / ROWS as f32 * PI;
        let a = (turn - out * 1.35) / ARMS as f32 * TAU;
        v(out.sin() * a.cos(), out.sin() * a.sin(), out.cos()) * BALL_RADIUS
    };
    for (arm, row) in (0..ARMS).flat_map(|arm| (0..ROWS).map(move |row| (arm as f32, row))) {
        for (from, to, color) in bands {
            let parts = ((to - from) / 0.1_f32).ceil();
            for part in 0..parts as usize {
                let at = |i: usize| arm + from + (to - from) * i as f32 / parts;
                let (a, b) = (at(part), at(part + 1));
                // All ribbons meet in one point at both ends.
                if row > 0 {
                    m.tri(p(row, a), p(row + 1, b), p(row, b), color);
                }
                if row + 1 < ROWS {
                    m.tri(p(row, a), p(row + 1, a), p(row + 1, b), color);
                }
            }
        }
    }
    m.bend(from, |at| at);
}

pub fn smile(way: Vec3, ball: Rgb) -> Option<Rgb> {
    // One on each side, so somebody is always smiling at you.
    if way.z.abs() < 0.25 {
        return None;
    }
    let (x, y) = (way.x * way.z.signum(), way.y);
    let oval = |mx: f32, my: f32, w: f32, h: f32| ((x - mx) / w).hypot((y - my) / h) < 1.0;
    for side in [-1.0, 1.0] {
        if oval(side * 0.27 + 0.030, 0.38, 0.050, 0.070) {
            return Some(PAINT);
        }
        if oval(side * 0.27, 0.29, 0.115, 0.20) {
            return Some(DARK);
        }
        if oval(side * 0.57, 0.03, 0.125, 0.085) {
            return Some(mix(ball, PAINT, 0.38));
        }
    }
    // Laughing out loud: teeth on top, and a tongue.
    if y < -0.08 && oval(0.0, -0.08, 0.48, 0.52) {
        return Some(if y > -0.19 { PAINT } else if oval(0.0, -0.58, 0.27, 0.20) { 0xFF6F61 } else { DARK });
    }
    None
}

/// The flag of the hole that it went into at once.
pub fn ace(way: Vec3, _: Rgb) -> Option<Rgb> {
    if way.z.abs() < 0.25 {
        return None;
    }
    // The same way round from both sides.
    let (x, y) = (way.x * way.z.signum(), way.y);
    // The cloth waves a little.
    let wave = 0.035 * (x * 11.0).sin();
    let cloth = (0.0..0.58).contains(&x) && (y - 0.36 - wave).abs() < 0.25 * (1.0 - x / 0.62);
    let pole = (-0.055..0.015).contains(&x) && (-0.50..0.66).contains(&y);
    let knob = (x + 0.02).hypot(y - 0.68) < 0.062;
    let green = |r: f32| (x + 0.02).hypot((y + 0.50) * 2.3) < r;
    if pole || knob {
        Some(PAINT)
    } else if cloth {
        Some(0xF5B82E)
    } else if green(0.17) {
        Some(DARK)
    } else {
        green(0.50).then_some(0x3F9A63)
    }
}

pub fn eight(way: Vec3, _: Rgb) -> Option<Rgb> {
    if way.z.abs() < 0.3 {
        return None;
    }
    let (x, y) = (way.x * way.z.signum(), way.y);
    let ring = |up: f32, r: f32, thick: f32| (x.hypot(y - up) - r).abs() < thick;
    if ring(0.135, 0.108, 0.047) || ring(-0.125, 0.138, 0.052) {
        return Some(DARK);
    }
    match x.hypot(y) {
        0.0..0.46 => Some(PAINT),
        0.46..0.51 => Some(DARK),
        _ => None,
    }
}

// ------------------------------------------------------------------ Trails

/// How many different pieces a trail has at most.
pub const PIECES: usize = 6;

/// One piece of the trail behind a ball.
pub fn piece(which: usize, ball: Rgb, wear: Wear) -> Mesh {
    match wear.on(Shelf::Trail).map(|i| i.make) {
        Some(Make::Trail(draw)) => draw(which % PIECES, ball).build(),
        _ => streak(ball).build(),
    }
}

/// What everybody has: a ribbon of light, flat on the road, so it never hides ball or car.
fn streak(color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    for (wide, up, tint) in [(0.85, -0.93, color), (0.32, -0.90, mix(color, PAINT, 0.55))] {
        m.quad(v(-wide, up, 0.6), v(wide, up, 0.6), v(wide, up, -0.6), v(-wide, up, -0.6), tint);
    }
    m
}

/// Where a bought piece goes, `size` large, for a ball that was at `past` and moved on
/// `ahead`. It stays down on the road, or it would hide the ball from those who follow it,
/// and it is gone before it gets to the camera. Without a bought one, each piece of the ribbon
/// runs into the next.
pub fn trail_place(past: Vec3, ahead: Vec3, size: f32, camera: Vec3, bought: bool) -> Transform {
    let near = ((camera.distance(past) - 11.0) / 9.0).clamp(0.0, 1.0);
    let size = size * near;
    let way = ahead - past;
    Transform::from_translation(past - Vec3::Y * (BALL_RADIUS - size).max(0.0))
        .with_rotation(Quat::from_rotation_y((-way.x).atan2(-way.z)))
        .with_scale(v(size, size, if bought { size } else { past.distance(ahead) }))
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
    use crate::shop::ITEMS;

    /// There are four on each of up to six cars, and they turn right beside the bodywork.
    #[test]
    fn wheels_from_the_shop_are_light_and_stay_in_their_arches() {
        let most = poke(0.36, 0.125).triangles();
        let all = ITEMS.iter().flat_map(|i| match i.make {
            Make::Wheels(draw) => vec![(i, draw)],
            Make::WheelsButOne(draw, odd) => vec![(i, draw), (i, odd)],
            _ => Vec::new(),
        });
        for (item, draw) in all {
            // From the golf cart to the bus.
            for (r, w) in [(0.26, 0.09), (0.36, 0.125), (0.50, 0.21)] {
                let wheel = draw(r, w);
                let out = wheel.bounds().1.y / w;
                println!("{}: {} triangles, {out:.2} of half its width", item.key, wheel.triangles());
                assert!(wheel.triangles() <= most, "{} is heavier than the wires", item.key);
                assert!(wheel.points().all(|p| p.x.hypot(p.z) < r * 1.001), "{} is larger than its tire", item.key);
                assert!(out < match item.key { "poke" => 9.0, "donut" => 1.3, _ => 1.18 }, "{} stands out too far", item.key);
            }
        }
    }
}
