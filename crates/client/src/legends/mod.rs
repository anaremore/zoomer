//! The legendary cars that are built from scratch, and what all five have in common: a
//! driver with a name and a temper. The Dogleg and the Sandpiper are in `spiral::dogleg`
//! and `rides`.

pub mod albatross;
mod balls;
pub mod bogetta;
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
    panels::racers,
    scene::{CHROME, DARK},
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

/// How many corners half a ring around it has.
const RING: usize = 18;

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

    /// How high its back is that far out of the middle.
    fn high_at(&self, x: f32, z: f32) -> f32 {
        let (w, low, high) = (curve(self.wide, z), curve(self.low, z), curve(self.high, z));
        let cos = (x / w).abs().min(1.0).powf(1.0 / 0.78);
        (low + high) / 2.0 + (high - low) / 2.0 * (1.0 - cos * cos).sqrt().powf(0.78)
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
        const ROWS: usize = RING;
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

    /// Both ends of the right half, for what ends in the open: one would look into it there.
    pub fn close(&self, m: &mut Shape, color: Rgb) {
        for (z, ahead) in [(self.wide[0].0, true), (self.wide[self.wide.len() - 1].0, false)] {
            let middle = v(0.0, (curve(self.low, z) + curve(self.high, z)) / 2.0, z);
            for i in 0..RING {
                let (a, b) = (self.at(z, i as f32 / RING as f32), self.at(z, (i + 1) as f32 / RING as f32));
                if ahead { m.tri(middle, b, a, color) } else { m.tri(middle, a, b, color) };
            }
        }
    }
}

/// The right half of what the body rises to in front of the dials, so that nothing under their arch is open to the
/// road. It begins that far ahead, and is as wide as the arch.
fn rise(m: &mut Shape, hull: &Tube, eye: Vec3, hole: f32, long: f32, color: impl Fn(f32) -> Rgb) {
    const ROWS: usize = 9;
    let (wide, (wall, front)) = (racers::across(hole), racers::ARCH);
    let (wall, front) = (eye.z + wall, eye.z + front);
    let top = |x: f32| eye.y + racers::crest(x, wide) * 1.02;
    // From the door to the corner, and from there to the middle.
    let mut edge: Vec<(f32, f32)> = (0..3).map(|i| (wide, wall + (front - wall) * i as f32 / 3.0)).collect();
    edge.extend((0..=16).map(|i| (wide * (i as f32 / 16.0 * PI / 2.0).cos().max(0.0), front)));
    let rows: Vec<Vec<Vec3>> = (0..=ROWS)
        .map(|row| {
            let t = row as f32 / ROWS as f32;
            let up = t * t * (3.0 - 2.0 * t);
            edge.iter().map(|&(x, z)| {
                let ahead = long * (1.0 - (x / wide).powi(2)).max(0.0).sqrt() * (1.0 - t);
                let (here, there) = (hull.high_at(x, z - ahead) - 0.006 * (1.0 - t), hull.high_at(x, z));
                v(x, here + (top(x) - there).max(0.0) * if ahead > 0.0 { up } else { t }, z - ahead)
            }).collect()
        })
        .collect();
    m.surface(Surface::Paint);
    m.skin(&rows, |_, j| Some(color((edge[j].0 + edge[j + 1].0) / 2.0)));
    // Nobody looks into it from behind.
    m.surface(Surface::Lit);
    for pair in edge[3..].windows(2) {
        let (a, b) = (pair[0].0, pair[1].0);
        let at = |x: f32, y: f32| v(x, y, front);
        m.quad(at(b, hull.high_at(b, front)), at(a, hull.high_at(a, front)), at(a, top(a) - 0.004), at(b, top(b) - 0.004), DARK);
    }
}

/// Where a windshield stands: on top of the arch and in front of the dials, that far out of the middle and that much
/// further back than its front edge.
fn on_the_arch(eye: Vec3, hole: f32, x: f32, back: f32) -> Vec3 {
    eye + v(x, racers::crest(x, racers::across(hole)) * 1.02 - 0.010, racers::ARCH.1 + 0.010 + back) - Vec3::X * eye.x
}

/// A low windscreen that bends round the dials. It has no frame, which would lie across the road for whoever sits behind it.
fn screen(m: &mut Shape, eye: Vec3, hole: f32, tall: f32, glass: Rgb) {
    const PARTS: i32 = 10;
    let point = |i: i32, up: f32| {
        let a = i as f32 / PARTS as f32 * 1.25;
        let foot = on_the_arch(eye, hole, a.sin() * racers::across(hole) * 0.96, (1.0 - a.cos()) * 0.17);
        let up = up * tall * (1.0 - 0.45 * (a / 1.25).powi(2));
        foot + v(-foot.x * up * 0.5, up, up * 0.62)
    };
    for i in 0..PARTS {
        let (a, b, c, d) = (point(i, 0.0), point(i + 1, 0.0), point(i + 1, 1.0), point(i, 1.0));
        m.surface(Surface::Glass).quad(b, a, d, c, glass);
        m.surface(Surface::Lit).bar(a, b, 0.012, 5, SEAL);
    }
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

/// Right under the sill, however low that is.
pub fn tubes(m: &mut Shape, light: &Underglow, sill: f32) {
    let mut it = Shape::new();
    it.glowing().cube(v(light.half.0 - 0.01, sill - 0.012, 0.0), v(0.04, 0.03, light.half.1 * 0.8), light.colors[1]);
    it.mirrored();
    m.add(&it, Transform::IDENTITY);
}
