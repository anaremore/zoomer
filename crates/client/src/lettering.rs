//! Words made of flat shapes, for signs and the sides of trucks.

use std::sync::LazyLock;

use ab_glyph::{Font, FontRef, OutlineCurve, Point, ScaleFont};
use bevy::prelude::*;

use crate::art::{Rgb, Shape};

pub static FONT: LazyLock<FontRef<'static>> = LazyLock::new(|| {
    FontRef::try_from_slice(include_bytes!("fonts/Kanit-BoldItalic.ttf")).expect("the font is built in")
});

/// Pixels that a line is high while it is cut up.
const DETAIL: f32 = 44.0;
/// How far a straight piece may be from the curve it stands for, in the same pixels.
const ROUND: f32 = 0.12;

/// Straight pieces round everything that is ink, with y going up from the baseline, and how wide the line is.
fn outline(text: &str) -> (Vec<Vec<(Vec2, Vec2)>>, f32) {
    let font = FONT.as_scaled(DETAIL);
    let scale = DETAIL / FONT.height_unscaled();
    let (mut x, mut last, mut all) = (0.0, None, Vec::new());
    for c in text.chars() {
        let id = font.glyph_id(c);
        if let Some(last) = last.replace(id) {
            x += font.kern(last, id);
        }
        let at = |p: Point| Vec2::new(p.x * scale + x, p.y * scale);
        let mut edges = Vec::new();
        let mut bend = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| {
            let n = ((a - 2.0 * b + c).length().max((b - 2.0 * c + d).length()) * 0.75 / ROUND).sqrt().ceil().max(1.0) as i32;
            let mut from = a;
            for k in 1..=n {
                let (t, u) = (k as f32 / n as f32, 1.0 - k as f32 / n as f32);
                let to = if k == n { d } else { a * u * u * u + b * 3.0 * u * u * t + c * 3.0 * u * t * t + d * t * t * t };
                edges.push((from, to));
                from = to;
            }
        };
        for curve in FONT.outline(id).map(|o| o.curves).unwrap_or_default() {
            match curve {
                OutlineCurve::Line(a, b) => bend(at(a), at(a).lerp(at(b), 1.0 / 3.0), at(a).lerp(at(b), 2.0 / 3.0), at(b)),
                OutlineCurve::Quad(a, b, c) => bend(at(a), at(a).lerp(at(b), 2.0 / 3.0), at(c).lerp(at(b), 2.0 / 3.0), at(c)),
                OutlineCurve::Cubic(a, b, c, d) => bend(at(a), at(b), at(c), at(d)),
            }
        }
        all.push(edges);
        x += font.h_advance(id);
    }
    (all, x)
}

/// A slice of a letter between two heights, with its left and right side at both.
struct Slice {
    low: (f32, f32, f32),
    high: (f32, f32, f32),
    /// The pieces of the outline to its left and right.
    sides: (usize, usize),
}

/// Cuts a letter at every corner it has, so that all slices have straight sides and nothing is lost.
fn slices(edges: &[(Vec2, Vec2)]) -> Vec<Slice> {
    let mut cuts: Vec<f32> = edges.iter().map(|e| e.0.y).collect();
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| *a - *b < 1e-3);
    let mut done: Vec<Slice> = Vec::new();
    for cut in cuts.windows(2) {
        let (low, high) = (cut[0], cut[1]);
        let middle = (low + high) / 2.0;
        let x = |e: &(Vec2, Vec2), y: f32| e.0.x + (e.1.x - e.0.x) * ((y - e.0.y) / (e.1.y - e.0.y)).clamp(0.0, 1.0);
        let crosses = |e: &(Vec2, Vec2)| (e.0.y < middle) != (e.1.y < middle);
        let mut across: Vec<usize> = (0..edges.len()).filter(|i| crosses(&edges[*i])).collect();
        across.sort_by(|a, b| x(&edges[*a], middle).total_cmp(&x(&edges[*b], middle)));
        let (mut turns, mut left) = (0, 0);
        for i in across {
            if turns == 0 {
                left = i;
            }
            turns += if edges[i].1.y > edges[i].0.y { 1 } else { -1 };
            if turns == 0 {
                let top = (x(&edges[left], high), x(&edges[i], high), high);
                // A corner elsewhere in the letter is no reason to cut here.
                if let Some(s) = done.iter_mut().find(|s| s.sides == (left, i) && s.high.2 == low) {
                    s.high = top;
                } else {
                    done.push(Slice { low: (x(&edges[left], low), x(&edges[i], low), low), high: top, sides: (left, i) });
                }
            }
        }
    }
    done
}

/// Adds a line of text in the x-y plane facing +z, centered on the origin. `height` is
/// that of the whole line. Returns its width.
pub fn letters(m: &mut Shape, text: &str, height: f32, color: Rgb) -> f32 {
    let (all, wide) = outline(text);
    let size = height / DETAIL;
    for s in all.iter().flat_map(|edges| slices(edges)) {
        let [a, b, c, d] = corners(&s).map(|p| place(p, wide, size));
        m.quad(a, b, c, d, color);
    }
    wide * size
}

/// The same as solid blocks that reach `back` from there, with sides in a second color.
pub fn blocks(m: &mut Shape, text: &str, height: f32, back: Vec3, (front, side): (Rgb, Rgb)) -> f32 {
    let wide = letters(m, text, height, front);
    let (all, line) = outline(text);
    let size = height / DETAIL;
    for edges in &all {
        for s in slices(edges) {
            let [a, b, c, d] = corners(&s).map(|p| place(p, line, size) + back);
            m.quad(b, a, d, c, side);
        }
        // Ink is to the right of an outline.
        for &(a, b) in edges {
            let (a, b) = (place(a, line, size), place(b, line, size));
            m.quad(a, b, b + back, a + back, side);
        }
    }
    wide
}

fn corners(s: &Slice) -> [Vec2; 4] {
    let (l, h) = (s.low, s.high);
    [Vec2::new(l.0, l.2), Vec2::new(l.1, l.2), Vec2::new(h.1, h.2), Vec2::new(h.0, h.2)]
}

/// Capitals reach about 0.45 of the line above the baseline.
fn place(p: Vec2, wide: f32, size: f32) -> Vec3 {
    Vec3::new((p.x - wide / 2.0) * size, (p.y - DETAIL * 0.225) * size, 0.0)
}
