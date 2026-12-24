//! Movie Studio: a road across the backlot, from one film set into the next, and all of it is fake.
//!
//! `ground` makes the road, the ramps and the hangars between two films, `props` is what every film is made with,
//! `sets` puts the six films together, `cast` is who works there, `shows` is what moves, and `credits` is the screen
//! behind the hole. Where the fronts, feet, ramps and stars are is only written down in `sim::studio`.

use std::sync::atomic::{AtomicI32, Ordering};

use bevy::prelude::*;
use sim::{HALF_ROAD, Mode, Road, studio::HANGARS};

use crate::{
    art::{Palette, Rgb, Shape, tone},
    courses::{CourseLook, Piece},
    scene,
    track::{at, facing, on_road},
};

pub mod alpine;
mod cast;
pub mod credits;
mod ground;
mod keys;
pub mod lunar;
mod props;
mod sets;
pub mod shows;

pub use cast::crowd;
pub use props::{film_camera, star, text};
pub use shows::liven;

pub const ROAD: Road = Road::MovieStudio;
/// Everything between these is made here.
pub const OWN: std::ops::Range<f32> = -2000.0..9000.0;

const CREAM: Rgb = 0xFFF3DA;
const DARK: Rgb = 0x2F2B45;
const ORANGE: Rgb = 0xF0813A;
const BRASS: Rgb = 0xF0B93E;
const TEAL: Rgb = 0x2A8C92;
const STEEL: Rgb = 0x7D869C;
const WOOD: Rgb = 0xD9AE74;
/// How high the sheets of paint lie over the ground.
const PAINT: f32 = 0.016;

/// The avenue, and the six films.
const TITLES: [&str; 7] =
    ["MOVIE STUDIO", "HIGH TEE", "ONE SMALL PUTT", "THE MOLE FROM BELOW", "SNOWED INN", "THE WATER HAZARD", "FORE! THE MUSICAL"];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn rand(a: i32, b: i32) -> f32 {
    crate::art::scatter(a * 19 + 11, b * 7 + 37)
}

/// Along the road from here on.
fn there(x: f32, y: f32, s: f32) -> Transform {
    Transform::from_translation(at(ROAD, x, y, s)).with_rotation(facing(ROAD, s, 0.0))
}

pub fn build() -> Vec<Piece> {
    let mut all = ground::build();
    all.extend(sets::build());
    all
}

pub fn finish(mode: Mode) -> Shape {
    if mode == Mode::Golf { scene::green(-HALF_ROAD - 1.5) } else { scene::race_finish() }
}

// ------------------------------------------------------------------ Light

/// The light changes in this many steps, all of them in the dark of a hangar.
const STEPS: usize = 24;

/// Where the camera is along the road (cm). Every film has a light of its own, and it goes by who looks: in the films of
/// the menu and when somebody else is watched, that isn't the player's car.
static EYE: AtomicI32 = AtomicI32::new(-18000);

/// Whoever moves the camera says where to.
pub fn seen_from(place: Vec3) {
    // The road bends too much to go by a guess.
    let away = |s: f32| at(ROAD, 0.0, 0.0, s).xz().distance_squared(place.xz());
    let near = (-12..140).map(|i| i as f32 * 25.0).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(0.0);
    let (_, s) = on_road(ROAD, place, near);
    EYE.store((s.clamp(near - 25.0, near + 25.0) * 100.0) as i32, Ordering::Relaxed);
}

/// Which film's light it is, and how far it has got on its way there.
pub fn hour() -> usize {
    hour_at(EYE.load(Ordering::Relaxed) as f32 / 100.0)
}

fn hour_at(s: f32) -> usize {
    let done = |h: &(f32, f32)| ((s - h.0 - 8.0) / (h.1 - h.0 - 16.0)).clamp(0.0, 1.0);
    HANGARS.iter().map(|h| (done(h) * STEPS as f32) as usize).sum()
}

pub fn look(hour: usize) -> CourseLook {
    let (film, share) = (hour / STEPS, (hour % STEPS) as f32 / STEPS as f32);
    let (a, b) = (light(film), light((film + 1).min(TITLES.len() - 1)));
    CourseLook { palette: a.palette.mix(b.palette, share), light_from: a.light_from.lerp(b.light_from, share), ..a }
}

fn light(film: usize) -> CourseLook {
    let day = crate::quarry::look().palette;
    let (palette, light_from) = match film {
        // A bright afternoon, as in every town with a studio in it.
        0 => (
            Palette {
                haze: tone(0xF3E3D0, 1500.0),
                hills: [tone(0xC7CBD6, 0.8), tone(0xBFB39C, 0.8), tone(0xB59A72, 0.7)],
                ..day
            },
            v(-4.5, 7.0, 4.0),
        ),
        // Hot dust.
        1 => (
            Palette {
                haze: tone(0xF6DDB4, 1000.0),
                haze_sun: tone(0xFFE3AE, 0.4),
                light: Vec4::new(1.10, 0.98, 0.84, 0.0),
                shade: Vec4::new(0.58, 0.40, 0.50, 0.0),
                deep: Vec4::new(0.030, 0.010, 0.020, 0.0),
                bounce: Vec4::new(1.5, 0.95, 0.55, 0.0),
                // The sunset is on the canvas. Over it, it is noon.
                bands: [tone(0xF4EBCF, 0.0), tone(0xC4E6E2, 0.05), tone(0x86CDE2, 0.15), tone(0x55B2DA, 0.30), tone(0x3C98CC, 0.52)],
                cloud: tone(0xFFF8E6, 1.0),
                cloud_under: tone(0xCFE0E2, 0.03),
                hills: [tone(0xC9CBC4, 0.6), tone(0xC4B08C, 0.6), tone(0xB9966A, 0.5)],
                ..day
            }
            .with_sun(-0.9, 0.42, 1.2, 0.0),
            v(-7.0, 5.0, 3.5),
        ),
        // One hard lamp, and black all around.
        2 => (
            Palette {
                haze: tone(0x1B1A33, 900.0),
                haze_sun: tone(0x2A2950, 0.2),
                light: tone(0xF2F3FF, 0.0),
                shade: Vec4::new(0.27, 0.28, 0.48, 0.0),
                deep: Vec4::new(0.006, 0.006, 0.026, 0.0),
                bounce: Vec4::new(0.8, 0.8, 1.2, 0.0),
                bands: [tone(0x24234A, 0.0), tone(0x1B1A3B, 0.05), tone(0x15142F, 0.15), tone(0x100F26, 0.30), tone(0x0C0B1E, 0.52)],
                cloud: tone(0x1B1A3B, 0.0),
                hills: [tone(0x3A395C, 0.6), tone(0x2E2D4C, 0.5), tone(0x23223C, 0.4)],
                windows: Vec4::ZERO,
                land: Vec4::new(-3.2, 3.2, 0.0, 0.0),
                ..Palette::night()
            }
            .with_sun(1.9, 0.5, 0.5, 0.30),
            v(6.0, 6.5, 5.0),
        ),
        // Something has leaked into the river.
        3 => (
            Palette {
                haze: tone(0x9DBB74, 560.0),
                haze_sun: tone(0xD9E68C, 0.35),
                light: Vec4::new(0.98, 1.05, 0.80, 0.0),
                shade: Vec4::new(0.34, 0.44, 0.52, 0.0),
                deep: Vec4::new(0.006, 0.020, 0.030, 0.0),
                bounce: Vec4::new(0.8, 1.2, 0.7, 0.0),
                bands: [tone(0xD5E07E, 0.0), tone(0xA8C870, 0.05), tone(0x72A26E, 0.15), tone(0x477C70, 0.30), tone(0x2F5668, 0.52)],
                cloud: tone(0xC2D67C, 0.9),
                cloud_under: tone(0x5C8A68, 0.05),
                hills: [tone(0x7FA372, 1.0), tone(0x587F6C, 1.0), tone(0x3D5F62, 1.0)],
                ..day
            }
            .with_sun(0.7, 0.35, 1.3, 0.0),
            v(5.0, 6.0, 4.5),
        ),
        // A cold morning, or so says the script.
        4 => (
            Palette {
                haze: tone(0xE6F0FB, 620.0),
                haze_sun: tone(0xFBEFF0, 0.4),
                light: Vec4::new(1.02, 1.03, 1.07, 0.0),
                shade: Vec4::new(0.52, 0.62, 0.86, 0.0),
                deep: Vec4::new(0.012, 0.022, 0.060, 0.0),
                bounce: Vec4::new(1.0, 1.1, 1.4, 0.0),
                bands: [tone(0xFBEDEF, 0.0), tone(0xE4E8F8, 0.05), tone(0xC2D8F4, 0.15), tone(0x9DC1EC, 0.30), tone(0x7BA7E0, 0.52)],
                hills: [tone(0xD3E1F4, 1.1), tone(0xBCD0EB, 1.0), tone(0xA5BFE1, 0.9)],
                ..day
            }
            .with_sun(-1.2, 0.5, 0.8, 0.0),
            v(-5.5, 5.5, 4.0),
        ),
        // Thunder, from a sheet of tin.
        5 => (
            Palette {
                haze: tone(0x7FB3B0, 520.0),
                haze_sun: tone(0xC9E6CF, 0.3),
                light: Vec4::new(0.92, 1.02, 1.02, 0.0),
                shade: Vec4::new(0.32, 0.42, 0.60, 0.0),
                deep: Vec4::new(0.004, 0.016, 0.040, 0.0),
                bounce: Vec4::new(0.7, 1.1, 1.2, 0.0),
                bands: [tone(0xA9D5C6, 0.0), tone(0x7AB4B2, 0.05), tone(0x4F8C9A, 0.15), tone(0x37687F, 0.30), tone(0x274B66, 0.52)],
                cloud: tone(0x5F8CA0, 1.0),
                cloud_under: tone(0x2C4F6C, 0.08),
                hills: [tone(0x5E98A0, 0.6), tone(0x437D8C, 0.5), tone(0x326678, 0.4)],
                ..day
            }
            .with_sun(0.6, 0.6, 0.7, 0.0),
            v(5.0, 6.5, 4.0),
        ),
        // Opening night.
        _ => (
            Palette {
                haze: tone(0x5B3F92, 900.0),
                haze_sun: tone(0xB478B4, 0.3),
                light: Vec4::new(1.05, 0.97, 0.88, 0.0),
                shade: Vec4::new(0.44, 0.33, 0.66, 0.0),
                deep: Vec4::new(0.016, 0.006, 0.046, 0.0),
                bounce: Vec4::new(1.3, 0.8, 1.3, 0.0),
                bands: [tone(0xD98CA0, 0.0), tone(0xA4659F, 0.05), tone(0x6F4798, 0.15), tone(0x4A3283, 0.30), tone(0x31236A, 0.52)],
                cloud: tone(0x8C5CA8, 0.7),
                cloud_under: tone(0x5A3C8E, 0.0),
                hills: [tone(0x7A4E98, 0.7), tone(0x5B3B84, 0.7), tone(0x41296C, 0.7)],
                windows: Vec4::ZERO,
                land: Vec4::new(-3.2, 3.2, 0.0, 0.0),
                ..Palette::night()
            }
            .with_sun(0.35, 0.5, 0.9, 0.22),
            v(-4.0, 7.5, 5.0),
        ),
    };
    CourseLook { palette, light_from, sea: false, water: scene::SEA }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nobody sees the light change who isn't in a hangar.
    #[test]
    fn light_changes_in_the_dark() {
        for s in -200..3500 {
            let s = s as f32;
            let inside = HANGARS.iter().any(|h| s > h.0 + 7.0 && s < h.1 - 7.0);
            assert!(inside || hour_at(s) == sim::studio::film(s) * STEPS, "{s}");
        }
    }
}
