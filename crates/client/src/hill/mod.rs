//! Downhill Lie: a soapbox race down a mountain on a bright morning, from the hut at the top to the village green.
//!
//! `ground` makes the mountain, the road and what keeps the cars on it, `props` is what people have put up beside it,
//! and `shows` is what moves. Where the straw, the ramps and the giant golf balls are is only written down in
//! `sim::downhill`.

use bevy::prelude::*;
use sim::{HALF_ROAD, Mode, Road, Twist, World};

use crate::{
    art::{Palette, Rgb, tone},
    courses::{CourseLook, Piece},
    crowd::{Holds, Rows, Seat, Way, beside},
    people::Character,
    scene,
    track::{at, facing},
};

pub mod ground;
mod props;
pub mod straw;
pub mod shows;
pub mod verge;

pub use shows::liven;

const ROAD: Road = Road::Downhill;
/// Everything between these is made here.
pub const OWN: std::ops::Range<f32> = -2000.0..9000.0;

const CREAM: Rgb = 0xFFF3DA;
const DARK: Rgb = 0x2F2B45;
const ORANGE: Rgb = 0xF0813A;
const BLUE: Rgb = 0x2F6FB5;
const AMBER: Rgb = 0xF2BC45;
const STRAW: Rgb = 0xF0C869;
const TWINE: Rgb = 0xBF8A3C;
const WOOD: Rgb = 0xB9824E;
const BEAM: Rgb = 0x7A4B30;
const SNOW: Rgb = 0xFBFCFF;
/// How high the sheets of paint lie over the ground.
const PAINT: f32 = 0.016;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn rand(a: i32, b: i32) -> f32 {
    crate::art::scatter(a * 23 + 9, b * 11 + 53)
}

/// Along the road from here on.
fn there(x: f32, y: f32, s: f32) -> Transform {
    Transform::from_translation(at(ROAD, x, y, s)).with_rotation(facing(ROAD, s, 0.0))
}

pub fn build() -> Vec<Piece> {
    let mut all = ground::build();
    all.extend(props::build());
    all.extend(verge::build());
    all
}

pub fn finish(mode: Mode) -> crate::art::Shape {
    let flat = if mode == Mode::Golf { scene::green(-HALF_ROAD - 1.5) } else { scene::race_finish() };
    let mut m = crate::art::Shape::new();
    // The road is still coming out of its last dip there, and would show through.
    m.add(&flat, Transform::from_xyz(0.0, 0.03, 0.0));
    m
}

// ------------------------------------------------------------------ Light

/// 1 in the fog.
pub fn hour(w: &World) -> usize {
    usize::from(w.twist == Some(Twist::Fog))
}

/// A clear morning in the mountains, or one on which nobody should drive.
pub fn look(hour: usize) -> CourseLook {
    let day = Palette {
        haze: tone(0xCBE3F1, 5200.0),
        haze_sun: tone(0xEAF1EE, 0.15),
        light: Vec4::new(1.08, 1.04, 0.95, 0.0),
        shade: Vec4::new(0.46, 0.52, 0.76, 0.0),
        deep: Vec4::new(0.010, 0.016, 0.044, 0.0),
        bounce: Vec4::new(1.0, 1.15, 0.75, 0.0),
        leaf_shade: Vec4::new(0.36, 0.54, 0.62, 0.0),
        leaf_deep: Vec4::new(0.006, 0.020, 0.030, 0.0),
        bands: [tone(0xE9F5F4, 0.0), tone(0xBFE3F2, 0.05), tone(0x8ACBEE, 0.15), tone(0x58ABE4, 0.30), tone(0x3A8AD6, 0.52)],
        cloud_under: tone(0xCBDDF0, 0.05),
        // One range behind the other, with snow on the last.
        hills: [tone(0xE4EEF9, 2.0), tone(0xA9C4DD, 1.3), tone(0x7FA9A6, 0.8)],
        ..crate::quarry::look().palette
    }
    .with_sun(0.95, 0.62, 0.9, 0.0);
    let palette = if hour == 0 {
        day
    } else {
        let fog = 0xD9E1E6;
        Palette {
            haze: tone(fog, 62.0),
            haze_sun: tone(0xDEE4E7, 0.1),
            light: Vec4::new(0.92, 0.94, 0.96, 0.0),
            shade: Vec4::new(0.62, 0.66, 0.76, 0.0),
            bands: [tone(fog, 0.0), tone(fog, 0.05), tone(0xDDE5EA, 0.15), tone(0xE4EAEE, 0.30), tone(0xEAEFF2, 0.52)],
            cloud: tone(fog, 0.0),
            hills: [tone(fog, 0.0); 3],
            ..day
        }
        .with_sun(0.95, 0.62, 0.0, 0.0)
    };
    CourseLook { palette, light_from: v(5.0, 6.5, 3.0), sea: false, water: scene::SEA }
}

// ----------------------------------------------------------------- People

/// Where people stand: which side, from where on, how many, and how much they care.
const PLACES: [(f32, f32, u32); 13] = [
    (-1.0, -196.0, 14), (1.0, -196.0, 14),
    (1.0, 118.0, 10),
    (-1.0, 330.0, 14), (1.0, 545.0, 14),
    (-1.0, 842.0, 14), (1.0, 858.0, 14),
    (1.0, 1262.0, 14), (-1.0, 1470.0, 14),
    (-1.0, 1908.0, 14), (1.0, 1922.0, 14),
    (-1.0, 2245.0, 12), (1.0, 2462.0, 12),
];

pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 7] = [Way::Wave, Way::Any, Way::Dance, Way::Film, Way::Wave, Way::Any, Way::Spy];
    let rows = Rows { road: ROAD, x: 14.9, y: 0.0, deep: 1.0, apart: 1.3, ways: &WAYS };
    let mut all: Vec<Vec<Seat>> = PLACES.iter().enumerate().map(|(i, &(side, s, count))| rows.over(ground::lawn, side, s, count, 700 + i as u32)).collect();
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        all.push(rows.over(ground::lawn, side, sim::COURSE_LENGTH - 26.0, 18, 740 + i as u32));
    }
    // Whoever built the ramp, with a cup of tea and no doubts at all.
    let builder = "body=broad; skin=plain:copper; hair=short:silver; face=handlebar:silver; hat=flat_cap:olive/brown; top=polo:teal/cream; bottoms=chinos:brown/tan; shoes=boots:brown/ink";
    // Each a place of his own, as nobody is seen from further away than 200 m.
    all.extend(sim::downhill::RAMPS.iter().map(|r| {
        vec![Seat::new(Character::from_text(builder), beside(ROAD, 14.6, ground::lawn(14.6, r.lip - r.long - 3.0), r.lip - r.long - 3.0, 0.4), Way::Nod).with(Holds::Cup)]
    }));
    all
}

#[cfg(test)]
mod tests {
    /// As many as the graphics card has room for.
    #[test]
    fn everybody_fits() {
        let count: usize = super::crowd().iter().map(Vec::len).sum();
        assert!(count <= 240, "{count}");
    }
}
