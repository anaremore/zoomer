//! Final Approach: from departures over the apron and through a cargo plane onto a runway that is in use.
//!
//! The course lies in four places, each in a file of its own that makes, moves and peoples everything there: `hall`, `apron`,
//! `hull` and `runway`. `ground` is the road and the concrete through all of them, `props` is what more than one of them
//! needs, `vehicles` drives and stands around, `jet` is the plane that lands, and `shows` is what goes by the rules and is heard. Where that is stands in
//! `sim::airport`.
//!
//! It is the blue hour until the cargo plane, and morning behind it. The light changes under a roof: see `light`.

use std::sync::atomic::{AtomicI32, Ordering};

use bevy::prelude::*;
use sim::Road;

use crate::{
    art::{Palette, Rgb, Shape, build_all, tone},
    courses::{CourseLook, Less, Piece},
    crowd::Seat,
    scene,
    track::{at, facing, on_road},
};

mod apron;
mod ground;
pub mod hall;
mod hull;
pub mod jet;
mod props;
mod runway;
pub mod shows;
mod vehicles;

pub use runway::finish;
pub use shows::liven;

const ROAD: Road = Road::FinalApproach;
/// Everything between these is made here.
pub const OWN: std::ops::Range<f32> = -2000.0..9000.0;

// Pink is for the ball and pure red for tail lights, so there is none of either.
const LINE: Rgb = 0xF4EBD6;
const CONCRETE: Rgb = 0xB8BAC4;
const SEAM: Rgb = 0x9A9EAE;
const PATCH: Rgb = 0xA9ACBA;
const TAR: Rgb = 0x4A5268;
const YELLOW: Rgb = 0xF2C230;
const ORANGE: Rgb = 0xF0813A;
const DARK: Rgb = 0x23283A;
const STEEL: Rgb = 0x7D869C;
const BLUE: Rgb = 0x1E4F9C;
const MINT: Rgb = 0x9FD8C4;
const CREAM: Rgb = 0xF6EBD2;
const GRASS: Rgb = 0x4F8550;
/// What lamps glow in, and those along the edge of a runway or taxiway.
const AMBER: Rgb = 0xFFA63C;
const LAMP: Rgb = 0xFFE3A6;
const EDGE_LAMP: Rgb = 0x6FB4FF;
/// How high the sheets of paint lie over the ground.
const PAINT: f32 = 0.016;

/// What the road is painted in at one place.
#[derive(Clone, Copy)]
pub struct Paint {
    /// Lanes in two tones by turns, and the same for the middle, which belongs to the airport.
    pub lane: [Rgb; 2],
    pub middle: [Rgb; 2],
    pub line: Rgb,
    pub verge: Rgb,
    /// Blocks of the barrier, by turns.
    pub barrier: [Rgb; 2],
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn rand(a: i32, b: i32) -> f32 {
    crate::art::scatter(a * 23 + 3, b * 11 + 59)
}

/// Along the road from here on.
fn there(x: f32, y: f32, s: f32) -> Transform {
    Transform::from_translation(at(ROAD, x, y, s)).with_rotation(facing(ROAD, s, 0.0))
}

/// The same, turned to the left by so much.
fn turned(x: f32, y: f32, s: f32, by: f32) -> Transform {
    there(x, y, s) * Transform::from_rotation(Quat::from_rotation_y(by))
}

/// A flat thing from its front, counter-clockwise, and how far back it goes.
fn slab(m: &mut Shape, front: [Vec3; 4], back: Vec3, color: Rgb) {
    let [a, b, c, d] = front;
    let rear = front.map(|p| p + back);
    m.quad(a, b, c, d, color).quad(rear[3], rear[2], rear[1], rear[0], color);
    for i in 0..4 {
        let j = (i + 1) % 4;
        m.quad(front[j], front[i], rear[i], rear[j], color);
    }
}

/// A flat piece of ground along the road. In a bend it has to be short.
fn strip(m: &mut Shape, x: (f32, f32), y: f32, (a, b): (f32, f32), color: Rgb) {
    let p = |x: f32, s: f32| at(ROAD, x, y, s);
    m.quad(p(x.0, a), p(x.1, a), p(x.1, b), p(x.0, b), color);
}

/// The same as a sheet of paint on the road.
fn paint(m: &mut Shape, x: (f32, f32), s: (f32, f32), color: Rgb) {
    strip(m, x, PAINT, s, color);
}

/// Makes one part of the course that stands still. All of them are made at the same time.
type Job = Box<dyn FnOnce() -> Piece + Send>;

/// From here on small things go, and then all but the large ones. The first still throws a shadow.
const AFAR: [(f32, Less); 2] = [(200.0, Less::Faces(0.05)), (500.0, Less::Faces(0.6))];

fn job(make: impl FnOnce() -> Shape + Send + 'static) -> Job {
    Box::new(move || Piece { afar: &AFAR, ..make().into() })
}

pub fn build() -> Vec<Piece> {
    build_all([ground::build(), hall::build(), apron::build(), hull::build(), runway::build()].into_iter().flatten())
}

pub fn crowd() -> Vec<Vec<Seat>> {
    [hall::crowd(), apron::crowd(), hull::crowd(), runway::crowd()].into_iter().flatten().collect()
}

// ------------------------------------------------------------------ Light

/// The light changes in so many steps from one to the next.
const STEPS: usize = 24;
/// Where it does, always under a roof: into the hall and out of it, and twice in the cargo plane, where the sun comes up.
const COVERS: [(f32, f32); 4] = [(468.0, 498.0), (822.0, 852.0), (1500.0, 1545.0), (1565.0, 1618.0)];

/// Where the camera is along the road (cm). It goes by who looks, and not by the player's car: see `studio`.
static EYE: AtomicI32 = AtomicI32::new(-18000);

/// Whoever moves the camera says where to.
pub fn seen_from(place: Vec3) {
    let away = |s: f32| at(ROAD, 0.0, 0.0, s).xz().distance_squared(place.xz());
    let near = (-12..140).map(|i| i as f32 * 25.0).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(0.0);
    let (_, s) = on_road(ROAD, place, near);
    EYE.store((s.clamp(near - 25.0, near + 25.0) * 100.0) as i32, Ordering::Relaxed);
}

/// How far along the road the camera is (m).
fn eye() -> f32 {
    EYE.load(Ordering::Relaxed) as f32 / 100.0
}

/// Which light it is, and how far it has got on its way there.
pub fn hour() -> usize {
    hour_at(eye())
}

fn hour_at(s: f32) -> usize {
    COVERS.iter().map(|c| (((s - c.0) / (c.1 - c.0)).clamp(0.0, 1.0) * STEPS as f32) as usize).sum()
}

pub fn look(hour: usize) -> CourseLook {
    let (which, share) = (hour / STEPS, (hour % STEPS) as f32 / STEPS as f32);
    let (a, b) = (light(which), light((which + 1).min(COVERS.len())));
    CourseLook { palette: a.palette.mix(b.palette, share), light_from: a.light_from.lerp(b.light_from, share), ..a }
}

/// The sun comes up between the way the cargo plane points and the way the runway does, so one sees it from both.
const EAST: f32 = 0.33;

fn light(which: usize) -> CourseLook {
    let blue = Palette {
        haze: tone(0x4E7FAE, 1200.0),
        haze_sun: tone(0xF6C27A, 0.35),
        light: tone(0xDCE6F5, 0.30),
        shade: Vec4::new(0.30, 0.42, 0.70, 0.0),
        deep: Vec4::new(0.004, 0.012, 0.040, 0.0),
        bounce: Vec4::new(0.8, 1.0, 1.4, 0.0),
        leaf_shade: Vec4::new(0.26, 0.40, 0.62, 0.0),
        leaf_deep: Vec4::new(0.004, 0.012, 0.030, 0.0),
        rim: tone(0xFFDDA6, 0.7),
        gloss: tone(0x1F5FA8, 0.0),
        bands: [tone(0xF6C27A, 0.0), tone(0x8FB8C4, 0.035), tone(0x3F86B8, 0.11), tone(0x1F5FA8, 0.27), tone(0x143F86, 0.50)],
        rings: [tone(0xF6D9A0, 0.35), tone(0xFFE0A8, 0.6), tone(0xFFF3D2, 1.0)],
        cloud: tone(0x6F93BE, 0.9),
        cloud_under: tone(0xF6C27A, 0.02),
        hills: [tone(0x3E6CA0, 0.5), tone(0x2C5688, 0.45), tone(0x1E4170, 0.4)],
        // Low hills all around, and a town that is still asleep, but for a few.
        land: Vec4::new(-3.2, 3.2, 0.0, 0.30),
        windows: tone(0xFFD48A, 0.30),
        wet: Vec4::ZERO,
        ..Palette::night()
    }
    .with_sun(EAST, -0.10, 1.0, 0.08);
    let (palette, light_from) = match which {
        0 | 2 => (blue, v(-5.0, 7.0, 3.0)),
        // Tubes of light, and everything looks a little unwell.
        1 => (
            Palette {
                light: tone(0xEEF7F3, 0.0),
                shade: Vec4::new(0.50, 0.66, 0.66, 0.0),
                deep: Vec4::new(0.010, 0.026, 0.026, 0.0),
                bounce: Vec4::new(0.9, 1.2, 1.1, 0.0),
                ..blue
            },
            v(-3.0, 8.0, 2.0),
        ),
        // Halfway through the plane: gold at the end of it.
        3 => (
            Palette {
                haze: tone(0xD8B48E, 1200.0),
                haze_sun: tone(0xFFD48C, 0.40),
                light: Vec4::new(1.06, 0.98, 0.84, 0.0),
                shade: Vec4::new(0.48, 0.48, 0.70, 0.0),
                deep: Vec4::new(0.010, 0.014, 0.044, 0.0),
                bounce: Vec4::new(1.3, 1.0, 0.8, 0.0),
                rim: tone(0xFFE6A8, 1.0),
                bands: [tone(0xFFD07A, 0.0), tone(0xFBC48C, 0.05), tone(0xD9BFC0, 0.13), tone(0x93A6D2, 0.28), tone(0x5F82C0, 0.52)],
                rings: [tone(0xFFDC96, 0.6), tone(0xFFE9B4, 0.8), tone(0xFFF9E2, 1.0)],
                cloud: tone(0xFFE2B4, 1.0),
                cloud_under: tone(0xDE9F8C, 0.03),
                hills: [tone(0xC99E92, 0.5), tone(0x9C84A0, 0.45), tone(0x6E6C9A, 0.4)],
                windows: tone(0xFFD48A, 0.06),
                ..blue
            }
            .with_sun(EAST, 0.045, 1.25, 0.0),
            v(-6.0, 5.4, 1.0),
        ),
        _ => (
            Palette {
                haze: tone(0xE9D9DC, 1300.0),
                haze_sun: tone(0xFFE9BE, 0.40),
                light: Vec4::new(1.04, 1.00, 0.93, 0.0),
                shade: Vec4::new(0.46, 0.54, 0.84, 0.0),
                deep: Vec4::new(0.008, 0.018, 0.055, 0.0),
                bounce: Vec4::new(1.2, 1.05, 1.1, 0.0),
                leaf_shade: Vec4::new(0.36, 0.50, 0.62, 0.0),
                leaf_glow: tone(0xD8D860, 0.6),
                rim: tone(0xFFF0C8, 0.9),
                gloss: tone(0x879FDB, 0.0),
                bands: [tone(0xFFE6B0, 0.0), tone(0xF5D2C4, 0.05), tone(0xD3C9E6, 0.14), tone(0xAEB8E6, 0.29), tone(0x879FDB, 0.52)],
                rings: [tone(0xFFE9BE, 0.5), tone(0xFFF3D2, 0.75), tone(0xFFFDF0, 1.0)],
                cloud: tone(0xFFF4E4, 1.0),
                cloud_under: tone(0xE9C7CE, 0.045),
                hills: [tone(0xC9CBE4, 0.5), tone(0xA9B4DA, 0.45), tone(0x8B9CCB, 0.4)],
                windows: tone(0xFFE6B0, 0.0),
                ..blue
            }
            .with_sun(EAST, 0.11, 1.3, 0.0),
            v(-7.0, 4.6, -1.5),
        ),
    };
    CourseLook { palette, light_from, sea: false, water: scene::SEA }
}

/// What one gets close to, for `flicker`.
#[cfg(test)]
pub fn samples() -> Vec<(&'static str, Shape)> {
    use crate::signs::Icon;
    let mut all = vec![
        ("sign", props::standing(props::SIGN, 3.0, Icon::Wave, "JET BLAST", "HOLD ON TO YOUR TEE")),
        ("container", props::container(BLUE)),
        ("tug", props::tug(YELLOW)),
        ("train", props::train(2, 3)),
        ("mast", props::mast(15.0)),
        ("cone", props::cone()),
        ("crate", props::crate_(v(4.0, 3.0, 3.0), CREAM, "SOCKS")),
        ("slat", hall::slat()),
        ("Wedge Jet", jet::parked(jet::Airline::Wedge)),
    ];
    all.extend(["yellow case", "mint case", "blue case", "cream case"].into_iter().zip(hall::COLORS.map(hall::suitcase)));
    all.extend(jet::versions().into_iter().map(|(_, plane)| ("jet", plane)));
    // Nobody sees what they stand on.
    all.iter_mut().for_each(|(_, m)| drop(m.take(|f| f.way().y < -0.9)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::airport::{HALL, HULL};

    /// Nobody sees the light change who isn't under a roof, and well inside.
    #[test]
    fn light_changes_under_a_roof() {
        for s in -200..3500 {
            let s = s as f32;
            let inside = [HALL, HULL].iter().any(|d| s > d.from + 7.0 && s < d.to - 7.0);
            assert!(inside || hour_at(s) == hour_at(s + 1.0), "{s}");
            assert!(inside || hour_at(s) % STEPS == 0, "{s}");
        }
        assert_eq!(hour_at(3000.0), COVERS.len() * STEPS);
        let morning = look(COVERS.len() * STEPS).palette;
        assert!(morning.sun.y > 0.05 && look(0).palette.sun.y < 0.0);
    }

    /// The graphics card has room for 240. This many are enough to look busy, and a small laptop can draw them.
    #[test]
    fn everybody_fits() {
        assert!(crowd().iter().map(Vec::len).sum::<usize>() <= 160);
    }
}
