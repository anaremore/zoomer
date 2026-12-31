//! What a sign painter does to a car: words, numbers and the fields under them, made flat and then laid onto
//! its metal, so that they follow every curve.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::{
    art::{Facet, Rgb, Shape, linear},
    lettering::{Face, letters_near},
    signs,
};

/// How much of its line a capital fills.
const CAPITAL: f32 = 0.45;
/// How far words are in front of the metal, and what is painted under them.
pub const WORDS: f32 = 0.014;
pub const FIELD: f32 = 0.008;
/// And words on such a field. Closer to it a dent would push it through them.
pub const OVER: f32 = 0.024;

/// A line with capitals this high and no wider than `most`, around the origin.
pub fn line(face: Face, text: &str, high: f32, most: f32, color: Rgb) -> Shape {
    let (mut it, mut m) = (Shape::new(), Shape::new());
    let wide = letters_near(&mut it, face, text, high / CAPITAL, color);
    m.add(&it, Transform::from_scale(Vec3::new((most / wide).min(1.0), (most / wide / 0.86).min(1.0), 1.0)));
    m
}

/// The same for traffic, of which there is a lot: its curves are coarser.
pub fn plain(face: Face, text: &str, high: f32, most: f32, color: Rgb) -> Shape {
    let mut m = Shape::new();
    signs::write(&mut m, face, text, Vec3::ZERO, high / CAPITAL, most, color);
    m
}

/// The same with room between the letters, so that it is `wide` from edge to edge.
pub fn spaced(face: Face, text: &str, high: f32, wide: f32, color: Rgb) -> Shape {
    let each: Vec<(Shape, f32)> = text.chars().map(|c| {
        let mut it = Shape::new();
        let long = letters_near(&mut it, face, &c.to_string(), high / CAPITAL, color);
        (it, long)
    }).collect();
    let all: f32 = each.iter().map(|e| e.1).sum();
    let gap = (wide - all) / (each.len().max(2) - 1) as f32;
    let (mut m, mut x) = (Shape::new(), -wide / 2.0);
    for (it, long) in each {
        m.add(&it, Transform::from_xyz(x + long / 2.0, 0.0, 0.0));
        x += long + gap;
    }
    m
}

/// A word that leaves room for the gap between two doors, `apart` wide, which goes through the origin.
pub fn parted(face: Face, (left, right): (&str, &str), high: f32, apart: f32, color: Rgb) -> Shape {
    let mut m = Shape::new();
    for (text, way) in [(left, -1.0f32), (right, 1.0)] {
        let it = line(face, text, high, f32::MAX, color);
        let (low, top) = it.bounds();
        let edge = if way > 0.0 { low.x } else { top.x };
        m.add(&it, Transform::from_xyz(way * apart / 2.0 - edge, 0.0, 0.0));
    }
    m
}

/// A sign on two doors: `plain` letters with room for the gap between them, `apart` wide, which goes through the origin.
/// It is where the words leave room for it, or else in the middle of the only one.
pub fn halves(face: Face, text: &str, high: f32, most: f32, apart: f32, color: Rgb) -> Shape {
    let middle = text.len() / 2;
    let at = text.match_indices(' ').map(|(i, _)| i).min_by_key(|i| i.abs_diff(middle)).unwrap_or(middle);
    let (left, right) = text.split_at(at);
    let both = [(left, -1.0f32), (right.trim_start(), 1.0)].map(|(text, way)| {
        let it = plain(face, text, high, f32::MAX, color);
        let (low, top) = it.bounds();
        (it, way, low.x, top.x)
    });
    let widest = both.iter().fold(0.0f32, |wide, (.., low, top)| wide.max(top - low));
    let scale = ((most - apart) / 2.0 / widest).min(1.0);
    let mut m = Shape::new();
    for (it, way, low, top) in both {
        let edge = if way > 0.0 { low } else { top };
        m.add(&it, Transform::from_xyz(way * apart / 2.0 - edge * scale, 0.0, 0.0).with_scale(Vec3::new(scale, scale, 1.0)));
    }
    m
}

/// A painted field with round corners, in pieces small enough to be bent and dented like the words on it.
pub fn field((w, h): (f32, f32), round: f32, color: Rgb) -> Shape {
    const CORNER: usize = 4;
    let mut rows: Vec<(f32, f32)> = (0..=CORNER).map(|i| {
        let (sin, cos) = (i as f32 / CORNER as f32 * TAU / 4.0).sin_cos();
        (h / 2.0 - round + sin * round, w / 2.0 - round + cos * round)
    }).collect();
    rows.reverse();
    let steps = ((h - round * 2.0) / 0.12).ceil().max(1.0);
    let straight = h - round * 2.0;
    rows.extend((1..steps as usize).map(|i| (straight / 2.0 - straight * i as f32 / steps, w / 2.0)));
    let lower: Vec<(f32, f32)> = rows[..=CORNER].iter().rev().map(|r| (-r.0, r.1)).collect();
    rows.extend(lower);
    let parts = (w / 0.14).ceil().max(1.0) as usize;
    let mut m = Shape::new();
    for two in rows.windows(2) {
        for i in 0..parts {
            let p = |(y, half): (f32, f32), i: usize| Vec3::new((i as f32 / parts as f32 * 2.0 - 1.0) * half, y, 0.0);
            m.quad(p(two[1], i), p(two[1], i + 1), p(two[0], i + 1), p(two[0], i), color);
        }
    }
    m
}

/// A number on a round plate with a ring around it, which don't lie on each other: all of it has to survive a dent.
pub fn roundel(text: &str, radius: f32, face: Face, (plate, ink): (Rgb, Rgb)) -> Shape {
    let mut m = Shape::new();
    const SIDES: usize = 20;
    let at = |i: usize, r: f32| (Vec2::from_angle(i as f32 / SIDES as f32 * TAU) * radius * r).extend(0.0);
    for i in 0..SIDES {
        for (inner, outer, color) in [(0.88, 1.0, ink), (0.44, 0.88, plate)] {
            m.quad(at(i, inner), at(i, outer), at(i + 1, outer), at(i + 1, inner), color);
        }
        m.tri(Vec3::ZERO, at(i, 0.44), at(i + 1, 0.44), plate);
    }
    m.add(&line(face, text, radius * 1.05, radius * 1.42, ink), Transform::from_xyz(0.0, 0.0, OVER - FIELD));
    m
}

/// A star with five points.
pub fn star(radius: f32, color: Rgb) -> Shape {
    let mut m = Shape::new();
    let at = |i: usize| {
        let r = if i.is_multiple_of(2) { radius } else { radius * 0.46 };
        (Vec2::from_angle(TAU / 4.0 + i as f32 / 10.0 * TAU) * r).extend(0.0)
    };
    for i in 0..10 {
        m.tri(Vec3::ZERO, at(i), at(i + 1), color);
    }
    m
}

/// Makes the pieces of metal smaller whose middle `under` picks. Large flat ones fold elsewhere than what is painted on
/// them, and a dent would show them through it.
pub fn finer(m: &mut Shape, under: impl Fn(Vec3) -> bool) {
    let mut metal = Shape::new();
    m.take(|f| under((f.at[0] + f.at[1] + f.at[2]) / 3.0)).iter().for_each(|f| metal.put(f));
    m.add(&metal.refined(0.15), Transform::IDENTITY);
}

/// Lays something flat onto both sides of a car, to be read from there. `y` and `z` say where its middle goes,
/// and `skin` how far out the metal is at any height and place along the car.
pub fn sides(m: &mut Shape, flat: &Shape, (y, z): (f32, f32), out: f32, skin: impl Fn(f32, f32) -> f32) {
    let flat = cut_up(flat);
    for side in [-1.0f32, 1.0] {
        let on = flat.moved(|p| {
            let (y, z) = (y + p.y, z - side * p.x);
            Vec3::new(side * (skin(y, z) + out + p.z), y, z)
        });
        m.add(&on, Transform::IDENTITY);
    }
}

/// Cuts tall pieces into slices, or they would disappear in a metal that bulges between their ends.
fn cut_up(flat: &Shape) -> Shape {
    const TALL: f32 = 0.08;
    let mut m = Shape::new();
    for facet in flat.faces() {
        let ys = facet.at.map(|p| p.y);
        let (low, high) = (ys.into_iter().fold(f32::MAX, f32::min), ys.into_iter().fold(f32::MIN, f32::max));
        let mut left: Vec<Facet> = vec![facet];
        let mut at = (low / TALL).floor() * TALL + TALL;
        while at < high - 1e-4 {
            let (mut over, mut under) = (Vec::new(), Vec::new());
            left.iter().for_each(|f| f.cut(Vec3::Y, at, &mut over, &mut under));
            under.iter().for_each(|f| m.put(f));
            left = over;
            at += TALL;
        }
        left.iter().for_each(|f| m.put(f));
    }
    m
}

/// How much one color stands out from a darker one: 1 is not at all, and from about 2.5 on it can be read.
pub fn contrast(pale: Rgb, dark: Rgb) -> f32 {
    let light = |c: Rgb| {
        let [r, g, b, _] = linear(c, 0.0);
        r * 0.21 + g * 0.72 + b * 0.07 + 0.05
    };
    light(pale) / light(dark)
}

/// The one of two inks that can be read on this paint. The pale one is preferred, as long as it can be.
pub fn ink(paint: Rgb, dark: Rgb, pale: Rgb) -> Rgb {
    if contrast(pale, paint) > 2.4 { pale } else { dark }
}
