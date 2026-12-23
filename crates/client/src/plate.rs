//! What a player writes on the license plate of their car.

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    art::Shape,
    lettering::letters,
    shop::Wear,
    trim,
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

    /// The plate on the back of a car.
    pub fn shape(&self, kind: CarKind, wear: Wear) -> Shape {
        let at = place(kind);
        let mut m = Shape::new();
        let look = trim::plate(wear);
        m.cube(Vec3::ZERO, Vec3::new(0.52, 0.15, 0.02), look.base);
        let mut extra = Shape::new();
        (look.extra)(&mut extra);
        m.add(&extra, Transform::from_translation(Vec3::Z * 0.0105));
        let mut ink = Shape::new();
        let wide = letters(&mut ink, &self.text(), 0.105, look.ink);
        // Long ones are squeezed, like on real plates.
        let squeeze = ((0.46 - look.margin) / wide.max(0.01)).min(1.0);
        let place = Transform::from_translation(Vec3::new(look.margin / 2.0, 0.0, 0.015));
        m.add(&ink, place.with_scale(Vec3::new(squeeze, 1.0, 1.0)));
        // Bikes have small ones.
        let size = if kind.is_bike() { 0.52 } else { 1.0 };
        let mut whole = Shape::new();
        whole.add(&m, Transform::from_translation(at).with_scale(Vec3::new(size, size, 1.0)));
        whole
    }
}

/// The middle of the plate, on top of the blank one that is part of the body.
pub fn place(kind: CarKind) -> Vec3 {
    let l = kind.spec().half_length;
    match kind {
        CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket => crate::bikes::make(kind).map_or_else(default, |m| m.plate),
        CarKind::Coupe => Vec3::new(0.0, 0.50, 2.245),
        CarKind::Taxi | CarKind::Sedan | CarKind::Van | CarKind::Truck | CarKind::Woodie => crate::rides::plate(kind),
        CarKind::Dogleg => Vec3::new(0.0, 0.53, l),
        CarKind::Muscle | CarKind::Police => Vec3::new(0.0, 0.62, l + 0.03),
        CarKind::Pickup => Vec3::new(0.0, 0.72, l + 0.03),
        CarKind::GolfCart => Vec3::new(0.0, 0.34, l + 0.04),
        CarKind::IceCream => Vec3::new(0.0, 0.72, l + 0.03),
        CarKind::Bus => Vec3::new(0.0, 0.76, l + 0.03),
        CarKind::Albatross | CarKind::Bogetta | CarKind::ShotCaller => {
            crate::legends::make(kind).map_or_else(default, |m| m.plate)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anything_becomes_a_plate_that_can_be_shown() {
        assert_eq!(Plate::new(" bogey 1 ").text(), "BOGEY 1");
        assert_eq!(Plate::new("much too long").text(), "MUCH TOO");
        assert_eq!(Plate::new("\u{1F697}\n\"x\"").text(), "X");
        assert_eq!(Plate::from_bytes(&[255, 0, b'a', 7]).text(), "A");
        assert_eq!(Plate::from_bytes(&[]).text(), "");
        let p = Plate::new("PUTT-88");
        assert_eq!(Plate::from_bytes(p.bytes()), p);
        for kind in CarKind::EVERY {
            for text in ["", "WWWWWWWW", "1"] {
                let (low, high) = Plate::new(text).shape(kind, Wear::default()).bounds();
                assert!(low.x > -0.27 && high.x < 0.27, "{text} on {kind:?}: {low} to {high}");
            }
        }
    }
}
