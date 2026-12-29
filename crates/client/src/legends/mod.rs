//! The legendary cars that are built from scratch, and what all five have in common: a
//! driver with a name and a temper. The Dogleg and the Sandpiper are in `spiral::dogleg`
//! and `rides`.

mod albatross;
mod balls;
mod bogetta;
pub mod caller;
pub mod drivers;
pub mod tricks;

/// A place on the windshield of the Shot Caller, and which way it looks.
pub use balls::GLASS as SCREEN;

use bevy::prelude::*;
use sim::CarKind;
use std::f32::consts::{PI, TAU};

use crate::{
    Game,
    art::{Rgb, Shape, Surface},
    bodywork::{RUBBER, SEAL, curve, v},
    garage::Fit,
    lettering::Face,
    livery::{self, ink},
    net::Session,
    scene::CHROME,
    settings::Settings,
};

/// It counts as long as it drives, so this can still be put right.
pub const DEAD: &str = "IT WON'T GO ANY FURTHER\nRepair it, or it isn't yours";

pub fn plugin(app: &mut App) {
    app.add_plugins((tricks::plugin, balls::plugin)).add_systems(Update, claim.before(crate::clips::begin));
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

    /// How far out it is at this height, and the same upside down: see `at`.
    fn out(&self, y: f32, z: f32) -> f32 {
        let (w, low, high) = (curve(self.wide, z), curve(self.low, z), curve(self.high, z));
        let sin = ((y - (low + high) / 2.0) / (high - low) * 2.0).abs().min(1.0).powf(1.0 / 0.78);
        w * (1.0 - sin * sin).sqrt().powf(0.78)
    }

    /// Lays something flat onto both sides. See `livery`.
    fn wear(&self, m: &mut Shape, flat: &Shape, at: (f32, f32), out: f32) {
        livery::sides(m, flat, at, out, |y, z| self.out(y, z));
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
        m.surface(Surface::Lit).bar(a, b, 0.012, 5, SEAL);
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

/// A light underneath. `half` is the size of the car, and the colors are those of the light and the
/// tubes that it comes from.
pub struct Underglow {
    pub half: (f32, f32),
    pub colors: [Rgb; 2],
}

/// What goes with every paint, on a car that has a second color of its own: that color, and a light to match.
/// On a dark paint it is a pale one, and on a pale paint a deep one of the same family.
static ACCENTS: [(Rgb, [Rgb; 2]); 14] = [
    // From the shop.
    (0x2A2F63, [0x7C9BFF, 0x5C84FF]),
    (0x9FE0C4, [0x17806A, 0x4FF0C0]),
    (0xB99AE0, [0x5B2FA0, 0xA978FF]),
    (0xB6E03A, [0x3F6B1E, 0xB9F53C]),
    (0xE3A92B, [0x7A4310, 0xFFC23C]),
    (0x3B2F87, [0xB59CFF, 0x9A6CFF]),
    (0x55303B, [0xFF8A3C, 0xFF7A2E]),
    (0xB4BFD3, [0x3E5C94, 0x9CC4FF]),
    (0xE9AE2F, [0x7A4310, 0xFFC23C]),
    // Of the players. On white it keeps its own.
    (0xFF1E8C, [0x5E1048, 0xFF5CB0]),
    (0xFFC928, [0x8A4B0E, 0xFFC23C]),
    (0x22D3C5, [0x0E5A66, 0x4FF0E0]),
    (0x8A5CFF, [0xE0CCFF, 0xB08AFF]),
    (0x5FD35A, [0x1F5E2E, 0x7CF070]),
];

/// The second color of a car in this paint and its light, or else its `own`.
pub fn accent(paint: Rgb, own: &'static [Rgb; 2]) -> &'static [Rgb; 2] {
    ACCENTS.iter().find(|a| a.0 == paint).map_or(own, |a| &a.1)
}

pub fn tubes(m: &mut Shape, light: &Underglow) {
    let mut it = Shape::new();
    it.glowing().cube(v(light.half.0 - 0.01, 0.125, 0.0), v(0.04, 0.03, light.half.1 * 0.8), light.colors[1]);
    it.mirrored();
    m.add(&it, Transform::IDENTITY);
}
