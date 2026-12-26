//! Words made of flat shapes, for signs and the sides of trucks.

use std::sync::LazyLock;

use ab_glyph::{Font, FontRef, OutlineCurve, Point, ScaleFont};
use bevy::prelude::*;

use crate::art::{Rgb, Shape, Surface};

pub static FONT: LazyLock<FontRef<'static>> = LazyLock::new(|| {
    FontRef::try_from_slice(include_bytes!("fonts/Kanit-BoldItalic.ttf")).expect("the font is built in")
});

/// What signs are written in. Everything on the glass is in `Kanit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Kanit,
    /// Narrow and plain, for traffic signs.
    Road,
    Deco,
    Script,
    Hand,
    Comic,
    Block,
    Cinema,
    West,
    Stencil,
    Slab,
    /// Bent out of glass tubes.
    Tube,
    Fat,
}

impl Face {
    /// The font, and how much larger than Kanit it has to be for capitals of the same height.
    fn font(self) -> &'static (FontRef<'static>, f32) {
        static ALL: LazyLock<Vec<(FontRef<'static>, f32)>> = LazyLock::new(|| {
            let files: [&'static [u8]; 12] = [
                include_bytes!("fonts/BarlowCondensed-Bold.ttf"),
                include_bytes!("fonts/Righteous-Regular.ttf"),
                include_bytes!("fonts/Pacifico-Regular.ttf"),
                include_bytes!("fonts/GochiHand-Regular.ttf"),
                include_bytes!("fonts/Bangers-Regular.ttf"),
                include_bytes!("fonts/Bungee-Regular.ttf"),
                include_bytes!("fonts/Limelight-Regular.ttf"),
                include_bytes!("fonts/Rye-Regular.ttf"),
                include_bytes!("fonts/SairaStencilOne-Regular.ttf"),
                include_bytes!("fonts/AlfaSlabOne-Regular.ttf"),
                include_bytes!("fonts/TiltNeon-Regular.ttf"),
                include_bytes!("fonts/Shrikhand-Regular.ttf"),
            ];
            let capital = |font: &FontRef| {
                let curves = font.outline(font.glyph_id('H')).map(|o| o.curves).unwrap_or_default();
                let top = |c: &OutlineCurve| match c {
                    OutlineCurve::Line(a, b) | OutlineCurve::Quad(a, _, b) | OutlineCurve::Cubic(a, _, _, b) => a.y.max(b.y),
                };
                curves.iter().map(top).fold(0.0, f32::max) / font.height_unscaled()
            };
            let usual = capital(&FONT);
            let others = files.into_iter().map(|f| {
                let font = FontRef::try_from_slice(f).expect("the font is built in");
                let more = usual / capital(&font);
                (font, more)
            });
            std::iter::once((FONT.clone(), 1.0)).chain(others).collect()
        });
        &ALL[self as usize]
    }
}

/// Pixels that a line is high while it is cut up.
const DETAIL: f32 = 44.0;
/// How far a straight piece may be from the curve it stands for, in the same pixels.
const ROUND: f32 = 0.12;
/// How much lower a corner may be put to be level with another one, on signs.
const LEVEL: f32 = 0.55;

/// Straight pieces round everything that is ink, with y going up from the baseline, and how wide the line is.
pub fn outline(face: Face, text: &str) -> (Vec<Vec<(Vec2, Vec2)>>, f32) {
    // Signs are never as near as what is written on cars.
    if face == Face::Kanit { traced(face, text, ROUND, None) } else { traced(face, text, ROUND * 5.0, Some(LEVEL)) }
}

/// The same for letters that are bent and thickened before they are drawn, so their corners stay where they are.
/// `round` is how much coarser their curves are than those of flat ones.
pub fn finely(face: Face, text: &str, round: f32) -> Vec<Vec<(Vec2, Vec2)>> {
    traced(face, text, ROUND * round, Some(0.0)).0
}

fn traced(face: Face, text: &str, round: f32, level: Option<f32>) -> (Vec<Vec<(Vec2, Vec2)>>, f32) {
    let (plain, more) = face.font();
    let font = plain.as_scaled(DETAIL * more);
    let scale = DETAIL * more / plain.height_unscaled();
    let (mut x, mut last, mut all) = (0.0, None, Vec::new());
    for c in text.chars() {
        let id = font.glyph_id(c);
        if let Some(last) = last.replace(id) {
            x += font.kern(last, id);
        }
        let at = |p: Point| Vec2::new(p.x * scale + x, p.y * scale);
        let mut edges = Vec::new();
        let mut bend = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| {
            let n = ((a - 2.0 * b + c).length().max((b - 2.0 * c + d).length()) * 0.75 / round).sqrt().ceil().max(1.0) as i32;
            let mut from = a;
            for k in 1..=n {
                let (t, u) = (k as f32 / n as f32, 1.0 - k as f32 / n as f32);
                let to = if k == n { d } else { a * u * u * u + b * 3.0 * u * u * t + c * 3.0 * u * t * t + d * t * t * t };
                edges.push((from, to));
                from = to;
            }
        };
        for curve in plain.outline(id).map(|o| o.curves).unwrap_or_default() {
            match curve {
                OutlineCurve::Line(a, b) => bend(at(a), at(a).lerp(at(b), 1.0 / 3.0), at(a).lerp(at(b), 2.0 / 3.0), at(b)),
                OutlineCurve::Quad(a, b, c) => bend(at(a), at(a).lerp(at(b), 2.0 / 3.0), at(c).lerp(at(b), 2.0 / 3.0), at(c)),
                OutlineCurve::Cubic(a, b, c, d) => bend(at(a), at(b), at(c), at(d)),
            }
        }
        all.push(match level { Some(level) => straightened(&edges, round, level), None => edges });
        x += font.h_advance(id);
    }
    (all, x)
}

/// The same outline without the corners that nobody would miss, of which some fonts have very many.
fn straightened(edges: &[(Vec2, Vec2)], round: f32, level: f32) -> Vec<(Vec2, Vec2)> {
    let mut done: Vec<(Vec2, Vec2)> = Vec::new();
    // Corners that have been left out since the last one that stays.
    let mut skipped: Vec<Vec2> = Vec::new();
    for &(a, b) in edges {
        if let Some(last) = done.last_mut().filter(|l| l.1 == a) {
            let way = (b - last.0).normalize_or_zero();
            let near = |p: &Vec2| (*p - last.0).perp_dot(way).abs() < round && (*p - last.0).dot(way) > 0.0;
            if way != Vec2::ZERO && (last.1 - last.0).dot(b - a) > 0.0 && near(&a) && skipped.iter().all(near) {
                skipped.push(a);
                last.1 = b;
                continue;
            }
        }
        skipped.clear();
        done.push((a, b));
    }
    // Every height with a corner costs a slice, so those that are nearly the same become one.
    let mut heights: Vec<f32> = done.iter().map(|e| e.0.y).collect();
    heights.sort_by(f32::total_cmp);
    let mut levels: Vec<f32> = Vec::new();
    for y in heights {
        if levels.last().is_none_or(|l| y - l > level) {
            levels.push(y);
        }
    }
    let level = |p: Vec2| Vec2::new(p.x, levels[levels.partition_point(|l| *l <= p.y).max(1) - 1]);
    done.iter().map(|&(a, b)| (level(a), level(b))).collect()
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
    letters_in(m, Face::Kanit, text, height, color)
}

pub fn letters_in(m: &mut Shape, face: Face, text: &str, height: f32, color: Rgb) -> f32 {
    filled(m, outline(face, text), height, color)
}

/// The same for large letters that people stand right in front of, with rounder curves.
pub fn letters_near(m: &mut Shape, face: Face, text: &str, height: f32, color: Rgb) -> f32 {
    filled(m, traced(face, text, ROUND * 1.5, Some(LEVEL * 0.4)), height, color)
}

fn filled(m: &mut Shape, (all, wide): (Vec<Vec<(Vec2, Vec2)>>, f32), height: f32, color: Rgb) -> f32 {
    let size = height / DETAIL;
    for s in all.iter().flat_map(|edges| slices(edges)) {
        let [a, b, c, d] = corners(&s).map(|p| place(p, wide, size));
        // Where a slice ends in a point, one half of it has nothing to show.
        for [a, b, c] in [[a, b, c], [a, c, d]] {
            if (b - a).cross(c - a).length() > 1e-9 {
                m.tri(a, b, c, color);
            }
        }
    }
    wide * size
}

/// The same as solid blocks that reach `back` from there, with sides in a second color.
pub fn blocks(m: &mut Shape, face: Face, text: &str, height: f32, back: Vec3, (front, side): (Rgb, Rgb)) -> f32 {
    let wide = letters_in(m, face, text, height, front);
    let (all, line) = outline(face, text);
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

/// A plate of metal `w` by `h` with a word pressed `deep` into it, whose capitals are `high` and which is `wide` from
/// edge to edge. It faces +z around the origin, and `floor` is the color down in the letters.
pub fn pressed(m: &mut Shape, face: Face, text: &str, (high, wide): (f32, f32), (w, h): (f32, f32), deep: f32, (front, floor): (Rgb, Rgb)) {
    let size = high / 0.45 / DETAIL;
    let mut all = traced(face, text, ROUND * 1.5, Some(LEVEL * 0.4)).0;
    all.retain(|edges| !edges.is_empty());
    let ends = |edges: &[(Vec2, Vec2)]| edges.iter().fold((f32::MAX, f32::MIN), |(low, top), e| (low.min(e.0.x), top.max(e.0.x)));
    let ink: f32 = all.iter().map(|edges| ends(edges)).map(|(low, top)| top - low).sum();
    let gap = (wide / size - ink) / (all.len().max(2) - 1) as f32;
    let mut x = -wide / size / 2.0;
    for edges in &mut all {
        let (low, top) = ends(edges);
        let by = Vec2::new(x - low, 0.0);
        edges.iter_mut().for_each(|e| *e = (e.0 + by, e.1 + by));
        x += top - low + gap;
    }
    // What is ink here is the metal around the letters, so they run the other way round.
    let (half, up) = (Vec2::new(w, h) / size / 2.0, DETAIL * 0.225);
    let rim = [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)].map(|(x, y)| Vec2::new(x * half.x, y * half.y + up));
    let mut metal: Vec<(Vec2, Vec2)> = (0..4).map(|i| (rim[i], rim[(i + 1) % 4])).collect();
    metal.extend(all.iter().flatten().map(|e| (e.1, e.0)));
    for s in slices(&metal) {
        let [a, b, c, d] = corners(&s).map(|p| place(p, 0.0, size));
        for [a, b, c] in [[a, b, c], [a, c, d]] {
            if (b - a).cross(c - a).length() > 1e-9 {
                m.tri(a, b, c, front);
            }
        }
    }
    let back = Vec3::NEG_Z * deep;
    for (a, b) in metal {
        let (a, b) = (place(a, 0.0, size), place(b, 0.0, size));
        m.quad(a, b, b + back, a + back, front);
    }
    m.surface(Surface::Lit);
    let [a, d, c, b] = rim.map(|p| place(p, 0.0, size) + back);
    m.quad(a, b, c, d, floor);
}

fn corners(s: &Slice) -> [Vec2; 4] {
    let (l, h) = (s.low, s.high);
    [Vec2::new(l.0, l.2), Vec2::new(l.1, l.2), Vec2::new(h.1, h.2), Vec2::new(h.0, h.2)]
}

/// Capitals reach about 0.45 of the line above the baseline.
fn place(p: Vec2, wide: f32, size: f32) -> Vec3 {
    Vec3::new((p.x - wide / 2.0) * size, (p.y - DETAIL * 0.225) * size, 0.0)
}
