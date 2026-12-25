//! What the signs of all places are made of: boards with frames, rays, bulbs, tubes of light, words and little
//! pictures. All of it is flat, faces +z and stands around `at`, which is the middle of its front.
//! How a place writes its signs is up to that place.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

pub use crate::lettering::Face;
use crate::{
    art::{Rgb, Shape},
    lettering::letters_in,
};

mod pictures;

pub use pictures::{Icon, arrow, icon};

const WARM: Rgb = 0xFFE9B0;

/// What the corners of a board look like, and how much of each side that takes.
#[derive(Clone, Copy, Debug)]
pub enum Corner {
    Round(f32),
    Cut(f32),
    /// Bitten off, as on a ticket.
    Notch(f32),
    /// Two steps, as on a cinema.
    Step(f32),
}

impl Corner {
    /// For a board that is smaller by `by` on each side.
    pub fn inside(self, by: f32) -> Self {
        match self {
            Corner::Round(r) => Corner::Round((r - by).max(0.02)),
            // So that the slanted side is as far in as the straight ones.
            Corner::Cut(r) => Corner::Cut((r - by * 0.59).max(0.02)),
            it => it,
        }
    }

    /// The outline of a board, counter-clockwise from the lower right. It has as many points whatever its size.
    pub fn outline(self, (w, h): (f32, f32)) -> Vec<Vec2> {
        let mut all = Vec::with_capacity(24);
        for i in 0..4 {
            let way = |k: usize| [Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X][k % 4];
            let (a, b) = (way(i), way(i + 1));
            let edge = (a + b) * Vec2::new(w, h) / 2.0;
            let r = match self {
                Corner::Round(r) | Corner::Cut(r) | Corner::Notch(r) | Corner::Step(r) => r.min(w * 0.49).min(h * 0.49),
            };
            let c = edge - (a + b) * r;
            match self {
                Corner::Round(_) => all.extend((0..=5).map(|k| c + (a * (k as f32 / 5.0 * FRAC_PI_2).cos() + b * (k as f32 / 5.0 * FRAC_PI_2).sin()) * r)),
                Corner::Cut(_) => all.extend([c + a * r, c + b * r]),
                Corner::Notch(_) => all.extend((0..=5).map(|k| edge - (b * (k as f32 / 5.0 * FRAC_PI_2).cos() + a * (k as f32 / 5.0 * FRAC_PI_2).sin()) * r)),
                Corner::Step(_) => all.extend([c + a * r, c + a * r * 0.5, c + (a + b) * r * 0.5, c + b * r * 0.5, c + b * r]),
            }
        }
        all
    }
}

fn on(at: Vec3, p: Vec2) -> Vec3 {
    at + p.extend(0.0)
}

/// Fills an outline whose every corner can be seen from `at`.
fn fill(m: &mut Shape, points: &[Vec2], at: Vec3, color: Rgb) {
    for (i, a) in points.iter().enumerate() {
        m.tri(at, on(at, *a), on(at, points[(i + 1) % points.len()]), color);
    }
}

/// A flat board without a frame.
pub fn sheet(m: &mut Shape, at: Vec3, size: (f32, f32), corner: Corner, color: Rgb) {
    fill(m, &corner.outline(size), at, color);
}

/// A line around a board, from `far` within its edge to `far + wide`.
pub fn rim(m: &mut Shape, at: Vec3, (w, h): (f32, f32), corner: Corner, far: f32, wide: f32, color: Rgb) {
    let line = |by: f32| corner.inside(by).outline((w - by * 2.0, h - by * 2.0));
    let (outer, inner) = (line(far), line(far + wide));
    for i in 0..outer.len() {
        let j = (i + 1) % outer.len();
        m.quad(on(at, inner[i]), on(at, outer[i]), on(at, outer[j]), on(at, inner[j]), color);
    }
}

/// A board as thick as `deep`, with a frame of `edge` as wide as `frame`. What is written on it goes 0.05 before it.
pub fn board(m: &mut Shape, at: Vec3, (w, h): (f32, f32), corner: Corner, (deep, frame): (f32, f32), edge: Rgb, face: Rgb) {
    let around = corner.outline((w, h));
    let back = -Vec3::Z * deep;
    for (i, a) in around.iter().enumerate() {
        let (a, b) = (on(at, *a), on(at, around[(i + 1) % around.len()]));
        m.quad(a + back, b + back, b, a, edge);
        m.tri(at + back, b + back, a + back, edge);
    }
    if frame > 0.0 {
        rim(m, at, (w, h), corner, 0.0, frame, edge);
    }
    fill(m, &corner.inside(frame).outline((w - frame * 2.0, h - frame * 2.0)), at, face);
}

/// Rays from a place on a board out to its edges.
pub fn rays(m: &mut Shape, at: Vec3, (w, h): (f32, f32), from: Vec2, count: usize, color: Rgb) {
    let edge = |a: f32| {
        let way = Vec2::from_angle(a);
        let far = |from: f32, way: f32, half: f32| if way.abs() < 1e-4 { f32::MAX } else { (half.copysign(way) - from) / way };
        from + way * far(from.x, way.x, w / 2.0).min(far(from.y, way.y, h / 2.0))
    };
    for i in 0..count {
        let (a, b) = ((i as f32 - 0.25) / count as f32 * TAU, (i as f32 + 0.25) / count as f32 * TAU);
        let (p, q) = (edge(a), edge(b));
        // Around the corner of the board where there is one in between.
        let corner = Vec2::new(w / 2.0 * (p.x + q.x).signum(), h / 2.0 * (p.y + q.y).signum());
        let between = (p.x - q.x).abs() > 1e-3 && (p.y - q.y).abs() > 1e-3;
        m.tri(on(at, from), on(at, p), on(at, if between { corner } else { q }), color);
        if between {
            m.tri(on(at, from), on(at, corner), on(at, q), color);
        }
    }
}

/// What stands in a bend on every course, so that it is known without thinking: a dark board with two yellow arrows.
pub fn bend(m: &mut Shape, at: Vec3, (w, h): (f32, f32), right: bool) {
    const DARK: Rgb = 0x23203A;
    const YELLOW: Rgb = 0xF5B82E;
    board(m, at, (w, h), Corner::Round(h * 0.08), (0.12, h * 0.05), YELLOW, DARK);
    // Half as high as an arrow, and from one to the other.
    let tall = (h * 0.36).min(w * 0.27);
    let apart = (w * 0.74 - tall * 1.35).min(tall * 2.1);
    let way = if right { 1.0 } else { -1.0 };
    m.glowing();
    for x in [-0.5, 0.5] {
        for up in [-1.0, 1.0] {
            let p = |dx: f32, dy: f32| at + Vec3::new(way * (x * apart + dx * tall), up * dy * tall, 0.03);
            let q = [p(-0.675, 1.0), p(0.0, 1.0), p(0.675, 0.0), p(0.0, 0.0)];
            if up * way < 0.0 { m.quad(q[0], q[1], q[2], q[3], YELLOW) } else { m.quad(q[3], q[2], q[1], q[0], YELLOW) };
        }
    }
    m.lit();
}

/// Slanted stripes from side to side, as where one should watch out.
pub fn hazard(m: &mut Shape, at: Vec3, (w, h): (f32, f32), (dark, bright): (Rgb, Rgb)) {
    m.quad(on(at, Vec2::new(-w, -h) / 2.0), on(at, Vec2::new(w, -h) / 2.0), on(at, Vec2::new(w, h) / 2.0), on(at, Vec2::new(-w, h) / 2.0), bright);
    let count = ((w - h) / (h * 1.7)).round().max(1.0);
    let step = (w - h) / count;
    let at = at + Vec3::Z * 0.012;
    for i in 0..count as i32 {
        let x = -w / 2.0 + step * (i as f32 + 0.25);
        let p = |dx: f32, y: f32| on(at, Vec2::new(x + dx, y));
        m.quad(p(0.0, -h / 2.0), p(step * 0.5, -h / 2.0), p(step * 0.5 + h, h / 2.0), p(h, h / 2.0), dark);
    }
}

/// Bulbs along the edge of a board, about `apart` from each other. They glow in turn in these colors.
pub fn bulbs(m: &mut Shape, at: Vec3, (w, h): (f32, f32), apart: f32, size: f32, colors: &[Rgb]) {
    around(at, (w, h), apart, |k, p| lamp(m, p, size, colors[k % colors.len()]));
    m.lit();
}

/// Only every other one of them, to shine over the rest for a moment.
pub fn every_other(m: &mut Shape, at: Vec3, size: (f32, f32), apart: f32, bulb: f32, color: Rgb, odd: bool) {
    around(at, size, apart, |k, p| {
        if (k % 2 == 1) == odd {
            lamp(m, p, bulb, color);
        }
    });
    m.lit();
}

/// Where the bulbs along an edge are.
pub fn around(at: Vec3, (w, h): (f32, f32), apart: f32, mut each: impl FnMut(usize, Vec3)) {
    let (across, up) = ((w / apart).round().max(1.0) as i32, (h / apart).round().max(1.0) as i32);
    let mut k = 0;
    let mut bulb = |x: f32, y: f32| {
        each(k, on(at, Vec2::new(x, y)));
        k += 1;
    };
    for i in 0..across {
        bulb(-w / 2.0 + i as f32 * w / across as f32, -h / 2.0);
    }
    for i in 0..up {
        bulb(w / 2.0, -h / 2.0 + i as f32 * h / up as f32);
    }
    for i in 0..across {
        bulb(w / 2.0 - i as f32 * w / across as f32, h / 2.0);
    }
    for i in 0..up {
        bulb(-w / 2.0, h / 2.0 - i as f32 * h / up as f32);
    }
}

/// One bulb, with as few faces as it takes to look round.
pub fn lamp(m: &mut Shape, at: Vec3, size: f32, color: Rgb) {
    m.glowing();
    let p = |i: usize| on(at, Vec2::from_angle(i as f32 / 6.0 * TAU) * size);
    for i in 0..6 {
        m.tri(p(i), p(i + 1), at + Vec3::Z * size, color);
    }
}

/// Four heads of bolts in the corners.
pub fn bolts(m: &mut Shape, at: Vec3, (w, h): (f32, f32), size: f32, color: Rgb) {
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let at = on(at, Vec2::new(x * w, y * h) / 2.0);
        let p = |i: usize| on(at, Vec2::from_angle(i as f32 / 6.0 * TAU) * size);
        for i in 0..6 {
            m.tri(at + Vec3::Z * size * 0.5, p(i), p(i + 1), color);
        }
    }
}

/// A tube of light along the edge of a board, and what the board shows of it.
pub fn tube(m: &mut Shape, at: Vec3, size: (f32, f32), corner: Corner, far: f32, thick: f32, color: Rgb) {
    m.glowing();
    rim(m, at, size, corner, (far - thick).max(0.0), thick * 3.0, fade(color, 0x1E1838, 0.72));
    rim(m, at + Vec3::Z * 0.03, size, corner, far, thick, color);
    m.lit();
}

/// A color on its way to another.
pub fn fade(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [16, 8, 0].into_iter().map(|shift| {
        let part = |c: Rgb| (c >> shift & 0xFF) as f32;
        ((part(a) + (part(b) - part(a)) * t).round() as Rgb) << shift
    }).sum()
}

/// A line of text no wider than `most`. Returns how wide it is. Letters are squeezed a little if it has to be
/// narrower, and beyond that all of it is smaller.
pub fn write(m: &mut Shape, face: Face, text: &str, at: Vec3, size: f32, most: f32, color: Rgb) -> f32 {
    let mut it = Shape::new();
    if m.number() != 1.0 {
        it.numbered(m.number());
    }
    let wide = letters_in(&mut it, face, text, size, color);
    let narrow = (most / wide).min(1.0);
    m.add(&it, Transform::from_translation(at).with_scale(Vec3::new(narrow, (narrow / 0.86).min(1.0), 1.0)));
    wide * narrow
}

/// The same with a shade below and to the right of it.
pub fn shaded(m: &mut Shape, face: Face, text: &str, at: Vec3, size: f32, most: f32, (color, shade): (Rgb, Rgb)) -> f32 {
    write(m, face, text, at + Vec3::new(size * 0.032, -size * 0.036, 0.0), size, most, shade);
    write(m, face, text, at + Vec3::Z * 0.02, size, most, color)
}

/// Letters of light, whose tubes throw a faint second line on the board.
pub fn neon(m: &mut Shape, face: Face, text: &str, at: Vec3, size: f32, most: f32, color: Rgb) -> f32 {
    m.glowing();
    let wide = shaded(m, face, text, at, size, most, (color, fade(color, 0x1E1838, 0.78)));
    m.lit();
    wide
}

/// A band with its ends cut like those of a flag, folded back at both sides.
pub fn ribbon(m: &mut Shape, at: Vec3, (w, h): (f32, f32), color: Rgb, fold: Rgb) {
    for side in [-1.0f32, 1.0] {
        let p = |x: f32, y: f32, z: f32| at + Vec3::new(side * (w / 2.0 + x * h), y * h, z);
        let q = [p(-0.55, -0.72, -0.02), p(0.75, -0.72, -0.02), p(0.42, -0.22, -0.02), p(0.75, 0.28, -0.02), p(-0.55, 0.28, -0.02)];
        for (a, b, c) in [(0, 1, 2), (0, 2, 4), (2, 3, 4)] {
            if side > 0.0 { m.tri(q[a], q[b], q[c], fold) } else { m.tri(q[a], q[c], q[b], fold) };
        }
    }
    m.quad(on(at, Vec2::new(-w, -h) / 2.0), on(at, Vec2::new(w, -h) / 2.0), on(at, Vec2::new(w, h) / 2.0), on(at, Vec2::new(-w, h) / 2.0), color);
}

/// An advertisement: something to look at, a few big words, and two lines for whoever is slower.
#[derive(Clone, Copy)]
pub struct Ad {
    pub icon: Icon,
    pub face: Face,
    pub big: &'static str,
    pub mid: &'static str,
    pub small: &'static str,
    /// The ground, what is brighter on it, the words, and what stands out.
    pub colors: [Rgb; 4],
}

/// Prints one, in one of three ways.
pub fn poster(m: &mut Shape, at: Vec3, (w, h): (f32, f32), ad: &Ad, way: usize) {
    let [back, light, ink, spot] = ad.colors;
    let dark = fade(back, 0x1E1838, 0.55);
    let p = |x: f32, y: f32, z: f32| at + Vec3::new(x * w, y * h, z);
    let r = Corner::Round(h * 0.05);
    sheet(m, at, (w, h), r, back);
    match way % 3 {
        0 => {
            // Rays from behind the picture, and a strip along the bottom.
            let c = Vec2::new(-0.335 * w, 0.10 * h);
            rays(m, p(0.0, 0.0, 0.012), (w * 0.985, h * 0.985), c, 18, light);
            disk(m, on(p(0.0, 0.0, 0.024), c), h * 0.33, spot);
            icon(m, ad.icon, on(p(0.0, 0.0, 0.036), c), h * 0.5, (ink, dark));
            shaded(m, ad.face, ad.big, p(0.155, 0.20, 0.03), h * 0.52, w * 0.62, (ink, dark));
            write(m, Face::Deco, ad.mid, p(0.155, -0.115, 0.03), h * 0.27, w * 0.6, ink);
            m.quad(p(-0.5, -0.46, 0.03), p(0.5, -0.46, 0.03), p(0.5, -0.27, 0.03), p(-0.5, -0.27, 0.03), dark);
            write(m, Face::Deco, ad.small, p(0.0, -0.365, 0.042), h * 0.21, w * 0.92, spot);
        }
        1 => {
            // The picture on ground of its own that ends in a slant.
            let q = [p(0.21, -0.5, 0.012), p(0.5, -0.5, 0.012), p(0.5, 0.5, 0.012), p(0.31, 0.5, 0.012)];
            m.quad(q[0], q[1], q[2], q[3], spot);
            let (a, b) = (p(0.175, -0.5, 0.012), p(0.195, -0.5, 0.012));
            m.quad(a, b, p(0.295, 0.5, 0.012), p(0.275, 0.5, 0.012), light);
            icon(m, ad.icon, p(0.385, 0.02, 0.03), h * 0.46, (ink, dark));
            shaded(m, ad.face, ad.big, p(-0.135, 0.21, 0.03), h * 0.55, w * 0.62, (ink, dark));
            write(m, Face::Script, ad.mid, p(-0.145, -0.115, 0.03), h * 0.32, w * 0.56, light);
            write(m, Face::Deco, ad.small, p(-0.155, -0.36, 0.03), h * 0.19, w * 0.54, ink);
        }
        _ => {
            // All in the middle, with a ribbon.
            for (y, top) in [(-0.5, -0.31), (0.37, 0.5)] {
                m.quad(p(-0.5, y, 0.012), p(0.5, y, 0.012), p(0.5, top, 0.012), p(-0.5, top, 0.012), light);
            }
            shaded(m, ad.face, ad.big, p(0.0, 0.13, 0.03), h * 0.58, w * 0.72, (ink, dark));
            ribbon(m, p(0.0, -0.17, 0.05), (w * 0.56, h * 0.2), spot, fade(spot, dark, 0.45));
            write(m, Face::Deco, ad.mid, p(0.0, -0.17, 0.062), h * 0.25, w * 0.52, dark);
            write(m, Face::Deco, ad.small, p(0.0, -0.39, 0.03), h * 0.17, w * 0.86, ink);
            for side in [-1.0, 1.0] {
                icon(m, ad.icon, p(side * 0.43, 0.09, 0.03), h * 0.27, (ink, dark));
            }
        }
    }
}

/// The same upright, as for a show: the picture above, the words under it.
pub fn bill(m: &mut Shape, at: Vec3, (w, h): (f32, f32), ad: &Ad) {
    let [back, light, ink, spot] = ad.colors;
    let dark = fade(back, 0x1E1838, 0.55);
    let p = |x: f32, y: f32, z: f32| at + Vec3::new(x * w, y * h, z);
    m.quad(p(-0.5, -0.5, 0.0), p(0.5, -0.5, 0.0), p(0.5, 0.5, 0.0), p(-0.5, 0.5, 0.0), back);
    let c = Vec2::new(0.0, 0.18 * h);
    rays(m, p(0.0, 0.0, 0.012), (w * 0.94, h * 0.955), c, 16, light);
    disk(m, on(p(0.0, 0.0, 0.024), c), w * 0.36, spot);
    icon(m, ad.icon, on(p(0.0, 0.0, 0.036), c), w * 0.56, (ink, dark));
    m.quad(p(-0.5, -0.5, 0.030), p(0.5, -0.5, 0.030), p(0.5, -0.13, 0.030), p(-0.5, -0.10, 0.030), dark);
    m.quad(p(-0.5, -0.10, 0.034), p(0.5, -0.13, 0.034), p(0.5, -0.105, 0.034), p(-0.5, -0.075, 0.034), spot);
    write(m, ad.face, ad.big, p(0.0, -0.215, 0.042), h * 0.17, w * 0.86, ink);
    write(m, Face::Deco, ad.mid, p(0.0, -0.335, 0.042), h * 0.075, w * 0.84, spot);
    write(m, Face::Deco, ad.small, p(0.0, -0.425, 0.042), h * 0.055, w * 0.84, ink);
}

/// A round flat piece.
pub fn disk(m: &mut Shape, at: Vec3, radius: f32, color: Rgb) {
    let around: Vec<Vec2> = (0..20).map(|i| Vec2::from_angle(i as f32 / 20.0 * TAU) * radius).collect();
    fill(m, &around, at, color);
}

/// A dark box with tubes all around it and words of light, for the night.
pub fn night(m: &mut Shape, at: Vec3, (w, h): (f32, f32), what: Icon, (big, small): (&str, &str), (color, second): (Rgb, Rgb)) {
    const BOX: Rgb = 0x201C44;
    let corner = Corner::Round(h * 0.16);
    board(m, at, (w, h), corner, (0.4, 0.0), 0x34306A, BOX);
    let front = at + Vec3::Z * 0.02;
    tube(m, front, (w, h), corner, h * 0.045, h * 0.022, color);
    tube(m, front, (w, h), corner, h * 0.115, h * 0.012, second);
    let x = -w / 2.0 + h * 0.52;
    m.glowing();
    icon(m, what, front + Vec3::new(x, 0.0, 0.02), h * 0.56, (second, BOX));
    m.lit();
    // The words have the rest of it to themselves.
    let (left, right) = (x + h * 0.36, w / 2.0 - h * 0.24);
    let (c, room) = ((left + right) / 2.0, right - left);
    if small.is_empty() {
        neon(m, Face::Tube, big, front + Vec3::new(c, 0.0, 0.02), h * 0.66, room, WARM);
        return;
    }
    neon(m, Face::Tube, big, front + Vec3::new(c, h * 0.13, 0.02), h * 0.56, room, WARM);
    neon(m, Face::Tube, small, front + Vec3::new(c, -h * 0.2, 0.02), h * 0.32, room * 0.96, color);
}

/// The sign over a shop: its name, what is under it if anything, and a picture before it. The styles are those of a
/// street where everybody ordered their own: tubes, bulbs, or a box that is lit from inside.
pub struct Front<'a> {
    pub way: usize,
    pub face: Face,
    pub name: &'a str,
    pub under: &'a str,
    pub icon: Icon,
    pub color: Rgb,
}

pub fn fascia(m: &mut Shape, at: Vec3, (w, h): (f32, f32), it: &Front, trim: Rgb) {
    const DARK: Rgb = 0x1E1838;
    let front = at + Vec3::Z * 0.02;
    let (corner, second) = (Corner::Round(h * 0.2), !it.under.is_empty());
    let x = -w / 2.0 + h * 0.62;
    // What is left for the words, beside the picture.
    let (left, right) = (x + h * 0.42, w / 2.0 - h * 0.3);
    let (c, room) = ((left + right) / 2.0, right - left);
    let (y, size) = match (second, it.face) {
        // Its tails need room.
        (true, Face::Script) => (h * 0.17, h * 0.78),
        (true, _) => (h * 0.13, h * 0.92),
        _ => (0.0, h * 1.05),
    };
    let words = front + Vec3::new(c, y, 0.02);
    let below = front + Vec3::new(c, -h * 0.29, 0.02);
    match it.way % 3 {
        0 => {
            board(m, at, (w, h), corner, (0.2, 0.0), trim, DARK);
            tube(m, front, (w, h), corner, h * 0.06, h * 0.03, it.color);
            m.glowing();
            icon(m, it.icon, front + Vec3::new(x, 0.0, 0.02), h * 0.62, (WARM, DARK));
            m.lit();
            neon(m, it.face, it.name, words, size, room, it.color);
            m.glowing();
            write(m, Face::Deco, it.under, below, h * 0.36, room, WARM);
        }
        1 => {
            let corner = Corner::Step(h * 0.2);
            board(m, at, (w, h), corner, (0.2, h * 0.09), it.color, fade(it.color, DARK, 0.78));
            bulbs(m, front + Vec3::Z * 0.02, (w - h * 0.44, h * 0.91), h * 0.36, h * 0.034, &[0xFFF3CF, WARM]);
            m.glowing();
            icon(m, it.icon, front + Vec3::new(x + h * 0.06, 0.0, 0.02), h * 0.56, (it.color, DARK));
            shaded(m, it.face, it.name, words, size * 0.94, room - h * 0.1, (WARM, fade(it.color, DARK, 0.45)));
            write(m, Face::Deco, it.under, below + Vec3::Y * h * 0.03, h * 0.32, room - h * 0.2, it.color);
        }
        _ => {
            board(m, at, (w, h), corner, (0.26, h * 0.06), trim, 0xF2D9A8);
            m.glowing();
            let inside = (w - h * 0.12, h * 0.88);
            sheet(m, front, inside, Corner::Round(h * 0.15), 0xF6DFAE);
            // The picture has a field of its own.
            disk(m, front + Vec3::new(x, 0.0, 0.012), h * 0.36, fade(it.color, DARK, 0.62));
            icon(m, it.icon, front + Vec3::new(x, 0.0, 0.024), h * 0.5, (0xFFF3CF, fade(it.color, DARK, 0.3)));
            write(m, it.face, it.name, words, size, room, DARK);
            write(m, Face::Deco, it.under, below, h * 0.36, room, fade(it.color, DARK, 0.62));
        }
    }
    m.lit();
}
