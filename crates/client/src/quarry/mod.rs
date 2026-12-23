//! Quarry Drop: ledges and jumps down into an old stone quarry, with a teal pond at the bottom.
//!
//! `ground` makes the rock, the ledges and the roads out of `sim::quarry`, `machines` and `digger` are what works here, `props`
//! is everything else that stands about, and `shows` is what moves. Heights and places of ledges are never
//! written down here.

use bevy::prelude::*;
use sim::{
    COURSE_LENGTH, Fall, Road, World,
    quarry::hop,
};

use crate::{
    art::{Palette, Rgb, tone},
    courses::{CourseLook, Piece},
    track::{at, facing, on_road},
};

pub mod digger;
mod ground;
pub mod machines;
pub mod props;
pub mod shows;

pub use props::{crowd, finish};
pub use shows::liven;

pub const ROAD: Road = Road::QuarryDrop;
/// Everything between these is made here. The road goes on through a tunnel at the end.
pub const OWN: std::ops::Range<f32> = -2000.0..9000.0;

const CREAM: Rgb = 0xFFF3DA;
const DARK: Rgb = 0x3B3350;
const ORANGE: Rgb = 0xF5822E;
const RED: Rgb = 0xE2453C;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn rand(a: i32, b: i32) -> f32 {
    crate::art::scatter(a * 17 + 5, b * 7 + 91)
}

/// A clear summer morning. The rock is warm, so the shade is cool, but never dark: pale stone throws light back.
pub fn look() -> CourseLook {
    let palette = Palette {
        haze: tone(0xD9EDEF, 1900.0),
        haze_sun: tone(0xF6EFDC, 0.4),
        light: Vec4::new(1.05, 1.03, 0.98, 0.0),
        shade: Vec4::new(0.50, 0.50, 0.68, 0.0),
        deep: Vec4::new(0.014, 0.014, 0.040, 0.0),
        bounce: Vec4::new(1.35, 1.05, 0.75, 0.0),
        leaf_shade: Vec4::new(0.38, 0.52, 0.58, 0.0),
        leaf_deep: Vec4::new(0.006, 0.018, 0.026, 0.0),
        leaf_glow: tone(0xC3D45C, 0.5),
        rim: tone(0xFFF6E0, 0.25),
        shine: tone(0xFFFFFF, 0.0),
        gloss: tone(0x4C9FD8, 0.0),
        foam: tone(0xC8FBEF, 0.0),
        glitter: tone(0xFFFFFF, 0.35),
        bands: [
            tone(0xE3F3EE, 0.0),
            tone(0xB4E3EA, 0.05),
            tone(0x7CCBE8, 0.15),
            tone(0x4FAEE0, 0.30),
            tone(0x358FD2, 0.52),
        ],
        rings: [tone(0x9ADAF0, 0.5), tone(0xE4F5EE, 0.7), tone(0xFFFDF0, 1.0)],
        cloud: tone(0xFFFFFF, 1.0),
        cloud_under: tone(0xC4DCEE, 0.045),
        hills: [tone(0xA9CDD2, 0.7), tone(0xC2BE97, 0.6), tone(0xC9AE78, 0.5)],
        land: Vec4::new(-3.2, 3.2, 0.0, 0.0),
        ..Palette::sunset()
    }
    .with_sun(-2.47, 0.83, 0.9, 0.0);
    CourseLook { palette, light_from: v(-4.0, 7.0, 5.0), sea: false, water: 0x36C2B8 }
}

pub fn build() -> Vec<Piece> {
    let mut all = ground::build();
    all.extend(props::build());
    all
}

// ----------------------------------------------------------------- What drives here

/// How something lies on the ground of a hilly road, or in the air: its nose goes where it is going. `ahead` is how much it
/// rises for each meter. Comes on top of `track::lying`, which only knows the road
/// itself. Movie Studio has ramps, and uses all of this too.
pub fn tilt(road: Road, p: sim::Vec3, yaw: f32, ahead: f32) -> Quat {
    let high = ((p.y - road.floor(p.x, p.s) - 0.1) / 1.7).clamp(0.0, 1.0);
    let air = high * high * (3.0 - 2.0 * high);
    let ((dx, ds), (sin, cos)) = (road.slope(p.x, p.s), yaw.sin_cos());
    let nose = (dx * sin + ds * cos) * (1.0 - air) + ahead.clamp(-0.5, 0.5) * air;
    let side = (dx * cos - ds * sin) * (1.0 - air);
    Quat::from_rotation_x(nose.atan()) * Quat::from_rotation_z(side.atan())
}

/// The player's car: how high it is and how it is tilted.
pub fn riding(road: Road, car: &sim::Car) -> (f32, Quat) {
    let p = sim::Vec3 { x: car.x, y: car.fall.y, s: car.s };
    (car.fall.y, tilt(road, p, car.heading(), car.fall.rise / car.speed.abs().max(8.0)))
}

/// The same for other players. Nobody sends how high they are, but it follows from where they drove off.
pub fn theirs(road: Road, fall: &mut Fall, (x, s): (f32, f32), yaw: f32, speed: f32, springy: f32, steps: u32) -> (f32, Quat) {
    let (dx, ds) = road.slope(x, s);
    let ground = road.floor(x, s);
    let was = s - speed * yaw.cos() * steps as f32 * sim::DT;
    if springy > 0.0 && fall.rise > 0.0 && road.over_lip(x, was, s).is_some() {
        fall.rise *= hop(springy);
    }
    for _ in 0..steps {
        fall.rise -= (road.gravity(s) + road.crest(s) * speed * speed) * sim::DT;
        fall.y += fall.rise * sim::DT;
        if fall.y <= ground {
            *fall = Fall { y: ground, rise: (dx * yaw.sin() + ds * yaw.cos()) * speed };
        }
    }
    // Somebody who joined, or was put back.
    if fall.y > ground + 25.0 {
        *fall = Fall { y: ground, rise: 0.0 };
    }
    (fall.y, tilt(road, sim::Vec3 { x, y: fall.y, s }, yaw, fall.rise / speed.abs().max(8.0)))
}

/// What the camera behind the car keeps in mind.
#[derive(Default)]
pub struct View {
    /// The height it follows, from the start line, and how steep.
    level: f32,
    nose: f32,
    /// How much of its distance to the car it may take.
    out: f32,
}

impl View {
    /// How high above the haul road the camera takes the car to be, and which way it looks. It is a little behind,
    /// so that one sees the car rise and drop.
    pub fn follow(&mut self, w: &World, look: f32, dt: f32) -> (f32, Quat) {
        let (car, road) = (&w.car, w.road);
        let base = road.elevation(car.s);
        let now = base + car.fall.y.max(0.0);
        let far = (now - self.level).abs() > 9.0;
        self.level += (now - self.level) * if far { 1.0 } else { (dt * 9.0).min(1.0) };
        self.level = self.level.clamp(now - 1.0, now + 1.0);
        let flies = car.fall.y > road.floor(car.x, car.s) + 0.3;
        // Down there is where it lands.
        let along = if flies { car.fall.rise / car.speed.abs().max(12.0) * 0.5 } else { road.slope(car.x, car.s).1 };
        let nose = (road.climb(car.s) + along).clamp(-0.45, 0.35);
        self.nose += (nose - self.nose) * if far { 1.0 } else { (dt * 5.0).min(1.0) };
        (self.level - base, facing(road, car.s, look) * Quat::from_rotation_x(self.nose.atan()))
    }

    /// Comes closer to the car rather than going into the rock.
    pub fn behind(&mut self, w: &World, up: f32, eye: Vec3, dt: f32) -> Vec3 {
        let (car, road) = (&w.car, w.road);
        let right = if road == ROAD { 24.8 } else { 12.7 };
        let head = at(road, car.x, up + 1.7, car.s);
        let free = |p: Vec3| {
            let (x, s) = on_road(road, p, car.s);
            x > -12.7 && x < right && p.y > road.elevation(s) + road.floor(x, s) + 0.3
        };
        let steps = 14;
        let clear = (1..=steps).map(|i| i as f32 / steps as f32).take_while(|&t| free(head.lerp(eye, t))).last();
        let want = clear.unwrap_or(0.0).max(0.22);
        self.out = if want < self.out { want } else { self.out + (want - self.out) * (dt * 3.0).min(1.0) };
        head.lerp(eye, self.out) + Vec3::Y * (1.0 - self.out) * 1.2
    }
}

/// How deep the pit is. The hole lies a little above it.
const BOTTOM: f32 = -146.0;
/// How high the sheets of paint lie over the ground.
const PAINT: f32 = 0.016;

/// Along the road from here on.
fn there(x: f32, y: f32, s: f32) -> Transform {
    Transform::from_translation(at(ROAD, x, y, s)).with_rotation(facing(ROAD, s, 0.0))
}

const _: () = assert!(COURSE_LENGTH == 3000.0);
