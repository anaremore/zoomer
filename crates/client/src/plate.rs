//! What a player writes on the license plate of their car.

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    art::{Rgb, Shape, Surface},
    lettering::{Face, blocks},
    livery,
    scene::{DARK, LAMP, PAINT},
    shop::Wear,
    trim::{self, mix},
};

pub const LENGTH: usize = 8;

/// Capitals, digits, spaces, dots and dashes, filled up with zeros.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plate([u8; LENGTH]);

impl Default for Plate {
    fn default() -> Self {
        Self::new("FORE 1")
    }
}

/// How a typed character is written on a plate, if it can be.
pub fn fits(c: char) -> Option<char> {
    (c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '.')).then(|| c.to_ascii_uppercase())
}

impl Plate {
    /// Leaves out whatever a plate can't show.
    pub fn new(text: &str) -> Self {
        let clean: String = text.chars().filter_map(fits).collect();
        let mut bytes = [0; LENGTH];
        for (to, from) in bytes.iter_mut().zip(clean.trim().bytes()) {
            *to = from;
        }
        Self(bytes)
    }

    /// From another player, so it may be anything.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self::new(&String::from_utf8_lossy(bytes))
    }

    pub fn bytes(&self) -> &[u8; LENGTH] {
        &self.0
    }

    pub fn text(&self) -> String {
        self.0.iter().take_while(|b| **b != 0).map(|b| *b as char).collect()
    }

    /// The plate on the back of a car: a sheet of metal with a raised edge and raised letters, held by two screws.
    pub fn shape(&self, kind: CarKind, wear: Wear) -> Shape {
        let look = trim::plate(wear);
        let mut m = Shape::new();
        let (w, h) = (SIZE.0 / 2.0, SIZE.1 / 2.0);
        let rings = [
            ring((w, h), ROUND, -THICK),
            ring((w, h), ROUND, 0.0),
            ring((w - 0.0025, h - 0.0025), ROUND - 0.0025, 0.0035),
            ring((w - 0.0085, h - 0.0085), ROUND - 0.0085, 0.0035),
            ring((w - 0.0085, h - 0.0085), ROUND - 0.0085, -0.001),
        ];
        around(&mut m, &rings, |_| look.rim);
        filled(&mut m, &rings[0], true, DARK);
        // Its middle is lighter at the top, where the lamp shines on it.
        let (w, h) = (w - 0.007, h - 0.007);
        let tone = |x: f32, y: f32| mix(look.base, 0xFFF0C4, 0.45 * (1.0 - (x / w).powi(2)) * (y / h * 0.5 + 0.5).powi(2));
        const STEPS: (i32, i32) = (6, 3);
        let at = |i: i32, k: i32| Vec3::new(w * (2.0 * i as f32 / STEPS.0 as f32 - 1.0), h * (2.0 * k as f32 / STEPS.1 as f32 - 1.0), 0.0);
        for i in 0..STEPS.0 {
            for k in 0..STEPS.1 {
                let from = m.count();
                m.quad(at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1), look.base);
                m.shaded(from, |p| tone(p.x, p.y));
            }
        }
        if let Some(color) = look.screws {
            for x in [-0.225, 0.225] {
                m.rod(Vec3::new(x, 0.056, -0.001), Vec3::new(x, 0.056, 0.0035), 0.0075, 6, color);
            }
        }
        let mut extra = Shape::new();
        (look.extra)(&mut extra);
        m.add(&extra, Transform::from_translation(Vec3::Z * 0.0012));
        let mut ink = Shape::new();
        let wide = blocks(&mut ink, Face::Road, &self.text(), 0.077 / 0.45, Vec3::NEG_Z * 0.006, (look.ink, mix(look.ink, look.base, 0.4)));
        // Long ones are squeezed, like on real plates.
        let squeeze = ((0.44 - look.margin) / wide.max(0.01)).min(1.0);
        let place = Transform::from_translation(Vec3::new(look.margin / 2.0, look.lift, 0.005));
        m.add(&ink, place.with_scale(Vec3::new(squeeze, 1.0, 1.0)));
        // Bikes have small ones.
        let size = if kind.is_bike() { SMALL } else { 1.0 };
        let mut whole = Shape::new();
        whole.add(&m, Transform::from_translation(self::place(kind)).with_scale(Vec3::new(size, size, 1.0)));
        whole
    }
}

/// How large a plate is, how thick, and how round its corners are.
const SIZE: (f32, f32) = (0.52, 0.15);
const THICK: f32 = 0.012;
const ROUND: f32 = 0.022;
/// The size of one on a bike.
const SMALL: f32 = 0.52;
/// How far the front of a plate is behind the edge of its pocket, and how much room is around it.
pub const DEEP: f32 = 0.032;
const ROOM: f32 = 0.013;

/// A rectangle with round corners around the origin, counterclockwise as seen from behind the car.
fn ring((w, h): (f32, f32), round: f32, z: f32) -> Vec<Vec3> {
    const STEPS: usize = 3;
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    let bend = |(i, (x, y)): (usize, (f32, f32))| {
        (0..=STEPS).map(move |k| {
            let (sin, cos) = ((i as f32 + k as f32 / STEPS as f32) * std::f32::consts::FRAC_PI_2).sin_cos();
            Vec3::new(x * (w - round) + cos * round, y * (h - round) + sin * round, z)
        })
    };
    corners.into_iter().enumerate().flat_map(bend).collect()
}

/// Walls from each ring to the next one.
fn around(m: &mut Shape, rings: &[Vec<Vec3>], color: impl Fn(usize) -> Rgb) {
    for (n, two) in rings.windows(2).enumerate() {
        let count = two[0].len();
        for i in 0..count {
            let j = (i + 1) % count;
            m.quad(two[0][i], two[0][j], two[1][j], two[1][i], color(n));
        }
    }
}

fn filled(m: &mut Shape, ring: &[Vec3], back: bool, color: Rgb) {
    for i in 1..ring.len() - 1 {
        let (a, b, c) = (ring[0], ring[i], ring[i + 1]);
        if back { m.tri(a, c, b, color) } else { m.tri(a, b, c, color) };
    }
}

/// Lets a plate into the tail or the bumper of a car: a hole with round corners, dark inside, with an edge of `rim`
/// around it and a small lamp at the top. `at` is as in `place`.
pub fn pocket(m: &mut Shape, at: Vec3, rim: Rgb) {
    pocket_as_deep(m, at, DEEP, rim);
}

pub fn pocket_as_deep(m: &mut Shape, at: Vec3, deep: f32, rim: Rgb) {
    let (w, h) = (SIZE.0 / 2.0 + ROOM, SIZE.1 / 2.0 + ROOM);
    let floor = -THICK - 0.002;
    // Whatever was there goes.
    let (low, high) = (at + Vec3::new(-w, -h, floor), at + Vec3::new(w, h, 0.3));
    let near = m.take(|f| {
        let (from, to) = (f.at[0].min(f.at[1]).min(f.at[2]), f.at[0].max(f.at[1]).max(f.at[2]));
        to.cmpgt(low).all() && from.cmplt(high).all()
    });
    let planes = [(Vec3::X, low.x), (Vec3::NEG_X, -high.x), (Vec3::Y, low.y), (Vec3::NEG_Y, -high.y), (Vec3::Z, low.z)];
    for facet in near {
        let (mut left, mut stays) = (vec![facet], Vec::new());
        for (normal, far) in planes {
            let mut within = Vec::new();
            left.iter().for_each(|f| f.cut(normal, far, &mut within, &mut stays));
            left = within;
        }
        stays.iter().for_each(|f| m.put(f));
    }
    let mut it = Shape::new();
    let rings = [
        ring((w + 0.020, h + 0.020), 0.042, deep - 0.075),
        ring((w + 0.020, h + 0.020), 0.042, deep - 0.005),
        ring((w + 0.015, h + 0.015), 0.037, deep),
        ring((w, h), 0.022, deep),
        ring((w, h), 0.022, floor),
    ];
    const INSIDE: Rgb = 0x2A2440;
    around(&mut it, &rings, |i| if i < 3 { rim } else { INSIDE });
    filled(&mut it, &rings[4], false, INSIDE);
    lamp(&mut it, Vec3::new(0.0, h + 0.004, deep - 0.004), 1.0);
    m.add(&it, Transform::from_translation(at));
    m.surface(Surface::Lit);
}

/// The lamp over a plate: a small dark hood with its light on the lower side.
fn lamp(m: &mut Shape, at: Vec3, size: f32) {
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) * size;
    m.cube(at + v(0.0, 0.004, 0.0), v(0.15, 0.022, 0.030), DARK);
    m.glowing().cube(at + v(0.0, -0.010, -0.001), v(0.12, 0.008, 0.020), LAMP).lit();
}

/// For what has no tail to let a plate into: a bent strip of metal from `from`, down behind the plate, with the
/// lamp on it. `at` is as in `place`, and `size` that of the plate.
pub fn holder(m: &mut Shape, from: Vec3, at: Vec3, size: f32) {
    let half = SIZE.1 / 2.0 * size;
    let back = at.z - THICK - 0.005;
    let path = [from, Vec3::new(from.x, at.y + half + 0.014, back - 0.004), Vec3::new(from.x, at.y + half * 0.4, back), Vec3::new(from.x, at.y - half * 0.6, back)];
    let wide = 0.05 * size.max(0.7);
    for two in path.windows(2) {
        let (a, b) = (two[0], two[1]);
        let out = (b - a).cross(Vec3::X).normalize_or(Vec3::NEG_Z) * 0.004;
        let side = Vec3::X * wide / 2.0;
        let edge = |p: Vec3| [p - side - out, p + side - out, p + side + out, p - side + out];
        let (p, q) = (edge(a), edge(b));
        for i in 0..4 {
            let j = (i + 1) % 4;
            m.quad(p[i], p[j], q[j], q[i], DARK);
        }
        m.quad(p[3], p[2], p[1], p[0], DARK).quad(q[0], q[1], q[2], q[3], DARK);
    }
    lamp(m, Vec3::new(from.x, at.y + half + 0.013, at.z), size);
    m.surface(Surface::Lit);
}

/// One for traffic, in a pocket like the others. Whoever takes the car brings a plate that covers it.
pub fn plain(m: &mut Shape, at: Vec3, text: &str, deep: f32, rim: Rgb) {
    pocket_as_deep(m, at, deep, rim);
    let ring = ring((0.253, 0.069), 0.018, -0.005);
    let from = Transform::from_translation(at);
    let mut it = Shape::new();
    filled(&mut it, &ring, false, PAINT);
    it.add(&livery::plain(Face::Road, text, 0.075, 0.44, DARK), Transform::from_translation(Vec3::NEG_Z * 0.0025));
    m.add(&it, from);
}

/// The middle of the front of a plate.
pub fn place(kind: CarKind) -> Vec3 {
    let (y, z) = match kind {
        CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike => {
            return crate::bikes::make(kind).map_or_else(default, |m| m.plate);
        }
        CarKind::Albatross | CarKind::Bogetta | CarKind::ShotCaller | CarKind::ChipShot => {
            return crate::legends::make(kind).map_or_else(default, |m| m.plate);
        }
        CarKind::Coupe => (0.50, 2.190),
        CarKind::Muscle => (0.70, 2.326),
        CarKind::Police => (0.70, 2.312),
        CarKind::Pickup => (0.57, 2.686),
        CarKind::Dogleg => (0.43, 2.266),
        CarKind::GolfCart => (0.34, 1.296),
        CarKind::IceCream => (0.72, 2.516),
        CarKind::Bus => (0.80, 4.925),
        CarKind::Taxi | CarKind::Sedan => (0.66, 2.146),
        CarKind::Van => (0.70, 2.646),
        CarKind::Woodie => (0.76, 2.440),
        // Under the trailer, on a board between the lamps.
        CarKind::Truck => (0.93, 7.492),
    };
    Vec3::new(0.0, y, z)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Neither a bumper nor a lamp may be in front of one, and it has to be on something.
    #[test]
    fn every_plate_can_be_read_from_behind() {
        for kind in CarKind::EVERY {
            let at = place(kind);
            let size = if kind.is_bike() { SMALL } else { 1.0 };
            let body = crate::garage::loaded(kind, crate::garage::paint(kind));
            let mut behind = false;
            for f in body.faces() {
                // Where a line through the plate along the car meets the face.
                for (x, y) in [(0.0, 0.0), (-0.9, 0.0), (0.9, 0.0), (0.35, 0.0), (0.0, 0.8), (0.0, -0.8), (-0.85, -0.8), (0.85, 0.8), (0.17, -0.3)] {
                    let p = Vec2::new(at.x + x * SIZE.0 / 2.0 * size, at.y + y * SIZE.1 / 2.0 * size);
                    let [a, b, c] = f.at.map(|q| q.truncate() - p);
                    let (u, v, w) = (b.perp_dot(c), c.perp_dot(a), a.perp_dot(b));
                    if (u < 0.0 || v < 0.0 || w < 0.0) && (u > 0.0 || v > 0.0 || w > 0.0) || u + v + w == 0.0 {
                        continue;
                    }
                    let z = (f.at[0].z * u + f.at[1].z * v + f.at[2].z * w) / (u + v + w);
                    assert!(z < at.z - 0.002, "{kind:?} has something at {z} over its plate at {at}");
                    behind |= z > at.z - THICK - 0.02;
                }
            }
            assert!(behind, "the plate of {kind:?} hangs in the air");
        }
    }
}
