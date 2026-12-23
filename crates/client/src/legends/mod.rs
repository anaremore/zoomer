//! The legendary cars that are built from scratch, and what all five have in common: a
//! driver with a name and a temper. The Dogleg and the Sandpiper are in `spiral::dogleg`
//! and `rides`.

mod albatross;
mod bogetta;
pub mod caller;
pub mod drivers;
pub mod tricks;

use bevy::prelude::*;
use sim::CarKind;
use std::f32::consts::{PI, TAU};

use crate::{
    Game,
    art::{Rgb, Shape, Surface},
    bodywork::{RUBBER, SEAL, SHADE, Top, curve, v},
    garage::Fit,
    lettering::letters,
    net::Session,
    scene::CHROME,
    settings::Settings,
};

/// It counts as long as it drives, so this can still be put right.
pub const DEAD: &str = "IT WON'T GO ANY FURTHER\nRepair it, or it isn't yours";

pub fn plugin(app: &mut App) {
    app.add_plugins(tricks::plugin).add_systems(Update, claim.before(crate::clips::begin));
}

/// In a match the server says who has won what. It says so for as long as the results
/// are up, so nobody who loses the connection at the finish loses their car.
fn claim(session: Res<Session>, mut settings: ResMut<Settings>, mut game: ResMut<Game>) {
    let mine = session.played().and_then(|r| r.players.iter().find(|p| p.id == r.you));
    let Some(car) = mine.and_then(|p| p.result?.won) else { return };
    if car.spec().special && !settings.owns(car) && !game.bot {
        settings.unlock(car);
        game.prize = Some(car);
    }
}

/// What the results say about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prize {
    None,
    Won(CarKind),
    /// Stolen, but too broken to win it.
    Dead,
    /// This one is still out there. Only said now and then: see `feats::mention`.
    Tip(CarKind),
}

pub fn prize(game: &Game, settings: &Settings) -> Prize {
    let w = &game.world;
    let here = w.road.legend();
    if game.is_watching() {
        Prize::None
    } else if let Some(car) = game.prize {
        Prize::Won(car)
    } else if w.foot.is_none() && w.disabled() && w.prize(w.ride).is_some() {
        Prize::Dead
    } else if game.tip && w.earned().is_none() && !settings.owns(here) {
        Prize::Tip(here)
    } else {
        Prize::None
    }
}

/// Everything there is to know about one of them besides its shape.
pub struct Make {
    pub paint: Rgb,
    pub fit: Fit,
    /// Half the distance between the back wheels, their z, radius and width.
    pub rear: (f32, f32, f32, f32),
    /// The hole for the driver: half width, front and back.
    pub hollow: (f32, f32, f32),
    /// The floor, the edge of that hole, the roof if there was one, and the size of people.
    pub room: (f32, f32, f32, f32),
    pub plate: Vec3,
    /// The glass of the right mirror.
    pub mirror: Vec3,
    /// Nothing over the driver's head.
    pub open: bool,
    pub body: fn(Rgb) -> Shape,
    /// One wheel around its own middle: radius, width and which side.
    pub wheel: fn(f32, f32, f32) -> Shape,
}

/// The ones that are made in here.
pub fn make(kind: CarKind) -> Option<Make> {
    match kind {
        CarKind::Albatross => Some(albatross::make()),
        CarKind::Bogetta => Some(bogetta::make()),
        CarKind::ShotCaller => Some(caller::make()),
        _ => None,
    }
}

// --------------------------------------------------------------------- Parts

/// Half width, bottom and top along a round body, from nose (-z) to tail.
pub struct Tube {
    pub wide: &'static [(f32, f32)],
    pub low: &'static [(f32, f32)],
    pub high: &'static [(f32, f32)],
}

impl Tube {
    /// A point on the right half: `up` runs from the middle of the belly (0) over the
    /// side (0.5) to the middle of the back (1).
    fn at(&self, z: f32, up: f32) -> Vec3 {
        let (w, low, high) = (curve(self.wide, z), curve(self.low, z), curve(self.high, z));
        let (sin, cos) = ((up - 0.5) * PI).sin_cos();
        // Fuller than an ellipse.
        let full = |t: f32| t.abs().powf(0.78) * t.signum();
        v(w * full(cos.max(0.0)), (low + high) / 2.0 + (high - low) / 2.0 * full(sin), z)
    }

    /// The right half. `color` gets the place and how far `up` it is, and leaves out what
    /// it returns nothing for.
    pub fn skin(&self, m: &mut Shape, color: impl Fn(Vec3, f32) -> Option<Rgb>) {
        const ROWS: usize = 18;
        const PARTS: usize = 44;
        let (front, back) = (self.wide[0].0, self.wide[self.wide.len() - 1].0);
        // Closer together at the ends, where it is roundest.
        let along = |j: usize| {
            let t = j as f32 / PARTS as f32;
            back + (front - back) * (t - (t * TAU).sin() * 0.09)
        };
        let rows: Vec<Vec<Vec3>> = (0..=ROWS)
            .map(|i| (0..=PARTS).map(|j| self.at(along(j), i as f32 / ROWS as f32)).collect())
            .collect();
        m.skin(&rows, |i, j| color((rows[i][j] + rows[i + 1][j + 1]) / 2.0, (i as f32 + 0.5) / ROWS as f32));
    }
}

/// A low windscreen that bends round the driver. `at` is the height and z of its foot in the
/// middle. It has no frame, which would lie across the road for whoever sits behind it.
fn screen(m: &mut Shape, half: f32, at: (f32, f32), tall: f32, glass: Rgb) {
    const PARTS: i32 = 10;
    let point = |i: i32, up: f32| {
        let a = i as f32 / PARTS as f32 * 1.25;
        v(a.sin() * half * (1.0 - up * 0.12) / 0.95, at.0 + up * tall, at.1 + (1.0 - a.cos()) * half * 1.3 + up * 0.17)
    };
    for i in 0..PARTS {
        let (a, b, c, d) = (point(i, 0.0), point(i + 1, 0.0), point(i + 1, 1.0), point(i, 1.0));
        m.surface(Surface::Glass).quad(b, a, d, c, glass);
        m.surface(Surface::Lit).rod(a, b, 0.012, 5, SEAL);
    }
}

/// Words on both sides, readable from outside.
fn on_both_sides(m: &mut Shape, text: &str, size: f32, (x, y, z): (f32, f32, f32), color: Rgb) {
    let mut words = Shape::new();
    letters(&mut words, text, size, color);
    for side in [-1.0, 1.0] {
        m.add(&words, Transform::from_xyz(side * x, y, z).with_rotation(Quat::from_rotation_y(side * PI / 2.0)));
    }
}

/// A tire, whose axle runs along y and whose outside is up, to put a wheel into.
fn tire(radius: f32, width: f32, wall: Rgb) -> Shape {
    let (r, w) = (radius, width / 2.0);
    let mut m = Shape::new();
    m.lathe(
        Vec3::ZERO,
        &[(r * 0.6, -w), (r * 0.94, -w), (r, -w * 0.72), (r, w * 0.72), (r * 0.95, w * 0.98), (r * 0.76, w * 1.02), (r * 0.68, w * 0.96)],
        24,
        |i| if i == 4 { wall } else { RUBBER },
    );
    m
}

/// Stands a wheel up, with its outside to `side`.
fn upright(it: &Shape, side: f32) -> Shape {
    let mut m = Shape::new();
    m.add(it, Transform::from_rotation(Quat::from_rotation_z(-side * PI / 2.0)));
    m
}

/// A light underneath. `half` is the size of the car, and the colors are those of the light, its edge and the
/// tubes that it comes from.
pub struct Underglow {
    pub half: (f32, f32),
    pub colors: [Rgb; 3],
}

/// What it does to the road: a pool with a hard edge.
pub fn pool(m: &mut Shape, light: &Underglow) {
    let (half, colors) = (light.half, light.colors);
    let ring = |grow: (f32, f32), y: f32| Top::ring((half.0 + grow.0, -half.1 - grow.1, half.1 + grow.1), y, 0.45);
    let mut it = Shape::new();
    it.glowing();
    it.skin(&[ring((0.18, 0.13), SHADE + 0.0045), ring((-0.14, -0.24), SHADE + 0.0045)], |_, _| Some(colors[0]));
    it.skin(&[ring((0.27, 0.17), SHADE + 0.0045), ring((0.18, 0.13), SHADE + 0.0045)], |_, _| Some(colors[1]));
    it.mirrored();
    m.add(&it, Transform::IDENTITY);
}

pub fn tubes(m: &mut Shape, light: &Underglow) {
    let mut it = Shape::new();
    it.glowing().cube(v(light.half.0 - 0.01, 0.125, 0.0), v(0.04, 0.03, light.half.1 * 0.8), light.colors[2]);
    it.mirrored();
    m.add(&it, Transform::IDENTITY);
}
