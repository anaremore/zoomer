//! Rough Side: a boulevard through the rough side of a Los Angeles that never was, at
//! night. The block belongs to the Back Nine Car Club, who wear mint argyle and take
//! their lawn game very seriously.
//!
//! `street` is the road and everything belonging to the city, `shops` the buildings,
//! `crew` the club, its cars and whatever else moves. Everything is placed by distance
//! along the road, in real meters. All names and signs are made up.

use bevy::{camera::visibility::VisibilityRange, prelude::*};
use sim::Road;

use crate::{
    art::{Rgb, Shape, Surface, scatter},
    lettering::letters,
    track::{at, facing},
};

pub mod crew;
mod shops;
mod street;

pub const ROAD: Road = Road::RoughSide;
/// The whole course has scenery of its own, from behind the start to past the end.
const FROM: f32 = -1000.0;
const TO: f32 = 4600.0;
const PIECE: f32 = 100.0;

// Neon and lamps. Never pink or red: those are the ball and tail lights.
const CYAN: Rgb = 0x4FE3EA;
const AMBER: Rgb = 0xFFBE45;
const LIME: Rgb = 0xBDF25A;
const VIOLET: Rgb = 0xB48CFF;
const WARM: Rgb = 0xFFE7B0;
const SODIUM: Rgb = 0xFFB65C;
/// The colors of the club.
const MINT: Rgb = 0x9ED9BE;
const CREAM: Rgb = 0xFBEBCF;
const GOLD: Rgb = 0xE9B43A;

const CONCRETE: [Rgb; 3] = [0xB9AFB4, 0xA89EA8, 0xC7BCBB];
const STEEL: Rgb = 0x6E6A86;
const RUST: Rgb = 0x9A5A3F;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn rand(a: i32, b: i32) -> f32 {
    scatter(a * 11 + 3, b * 5 + 71)
}

fn any<T: Copy>(from: &[T], r: f32) -> T {
    from[((r * from.len() as f32) as usize).min(from.len() - 1)]
}

/// Words in the x-y plane facing +z, no wider than `most`.
fn words(m: &mut Shape, text: &str, place: Vec3, height: f32, most: f32, color: Rgb) {
    let mut it = Shape::new();
    let wide = letters(&mut it, text, height, color);
    m.add(&it, Transform::from_translation(place).with_scale(Vec3::new((most / wide).min(1.0), 1.0, 1.0)));
}

/// The same, lit from inside.
fn neon(m: &mut Shape, text: &str, place: Vec3, height: f32, most: f32, color: Rgb) {
    let mut it = Shape::new();
    it.glowing();
    let wide = letters(&mut it, text, height, color);
    let narrow = (most / wide).min(1.0);
    m.add(&it, Transform::from_translation(place).with_scale(Vec3::new(narrow, 1.0, 1.0)));
}

/// A wire hanging between two places.
fn wire(m: &mut Shape, a: Vec3, b: Vec3, sag: f32) {
    let p = |t: f32| a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
    for i in 0..8 {
        m.rod(p(i as f32 / 8.0), p((i + 1) as f32 / 8.0), 0.022, 3, 0x1D1830);
    }
}

/// Collects shapes in world space, in pieces of 100 m so what is out of sight is skipped.
struct Plot {
    pieces: Vec<Shape>,
}

impl Plot {
    fn new() -> Self {
        Self { pieces: vec![Shape::new(); ((TO - FROM) / PIECE) as usize] }
    }

    fn at(&mut self, s: f32) -> &mut Shape {
        let i = ((s - FROM) / PIECE).floor().clamp(0.0, self.pieces.len() as f32 - 1.0);
        &mut self.pieces[i as usize]
    }

    /// Stands a shape beside the road, its -z along the road, turned `turn` to the left.
    fn put(&mut self, shape: &Shape, x: f32, y: f32, s: f32, turn: f32) {
        self.at(s).add(shape, stand(x, y, s, turn));
    }

    /// Stands a building beside the road, facing it: its front is z = 0, and it goes
    /// back from there to -z.
    fn face(&mut self, shape: &Shape, x: f32, y: f32, s: f32) {
        self.put(shape, x, y, s, -x.signum() * std::f32::consts::FRAC_PI_2);
    }

    /// A strip that follows the road: across, up and along it.
    fn strip(&mut self, x: (f32, f32), y: (f32, f32), s: (f32, f32), color: Rgb) {
        let q = [at(ROAD, x.0, y.0, s.0), at(ROAD, x.1, y.1, s.0), at(ROAD, x.1, y.1, s.1), at(ROAD, x.0, y.0, s.1)];
        self.at((s.0 + s.1) / 2.0).quad(q[0], q[1], q[2], q[3], color);
    }

    /// Paint on the road, cut up so it bends along.
    fn line(&mut self, x: (f32, f32), y: f32, s: (f32, f32), color: Rgb) {
        let steps = ((s.1 - s.0) / 5.0).ceil().max(1.0) as i32;
        for i in 0..steps {
            let p = |i: i32| mix(s.0, s.1, i as f32 / steps as f32);
            self.strip(x, (y, y), (p(i), p(i + 1)), color);
        }
    }

    /// Words lying on the road, stretched to be read from a car.
    fn painted(&mut self, text: &str, x: f32, s: f32, height: f32, color: Rgb) {
        let mut it = Shape::new();
        letters(&mut it, text, height, color);
        let lie = stand(x, 0.017, s, 0.0) * Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
            .with_scale(v(1.0, 3.2, 1.0));
        self.at(s).add(&it, lie);
    }
}

/// A place beside the road, facing along it and turned `turn` to the left.
fn stand(x: f32, y: f32, s: f32, turn: f32) -> Transform {
    Transform::from_translation(at(ROAD, x, y, s))
        .with_rotation(facing(ROAD, s, 0.0) * Quat::from_rotation_y(turn))
}

fn plot() -> Plot {
    let mut plot = Plot::new();
    street::build(&mut plot);
    shops::build(&mut plot);
    crew::build(&mut plot);
    plot
}

/// How far away the next version of a piece takes over, and the smallest face in it, in
/// square meters. The street runs dead straight for a kilometer, so most of it is
/// always in sight, and most of that is smaller than a pixel.
const AFAR: [(f32, f32); 3] = [(0.0, 0.0), (170.0, 0.03), (550.0, 0.3)];

/// Everything that stands still, in world space, and from how far away to show it.
pub fn build() -> Vec<(Mesh, VisibilityRange)> {
    let mut all = Vec::new();
    for piece in &plot().pieces {
        for (i, (from, least)) in AFAR.into_iter().enumerate() {
            let to = AFAR.get(i + 1).map_or(f32::MAX, |next| next.0);
            let range = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(from, to) };
            all.push((if i == 0 { piece.build() } else { piece.from_afar(least).build() }, range));
        }
    }
    all
}

/// What the end of the course looks like, around the hole or under the checkered line.
/// Built like the road: z = 0 is the hole, and -z is further on.
pub fn finish(race: bool) -> Mesh {
    street::finish(race).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::HALF_ROAD;

    #[test]
    #[ignore = "prints what is made of how many triangles"]
    fn weigh() {
        let count = |build: fn(&mut Plot)| {
            let mut plot = Plot::new();
            build(&mut plot);
            plot.pieces.iter().map(Shape::triangles).sum::<usize>()
        };
        println!("street {} shops {} crew {}", count(street::build), count(shops::build), count(crew::build));
        for (name, part) in street::PARTS {
            println!("  {name} {}", count(part));
        }
        shops::weigh();
        for (from, least) in AFAR {
            let left: usize = plot().pieces.iter().map(|p| p.from_afar(least).triangles()).sum();
            println!("beyond {from} m: {left}");
        }
        println!("lowrider {}", crew::lowrider(MINT, 1).triangles());
    }

    #[test]
    fn nothing_stands_on_the_road() {
        let plot = plot();
        let mut total = 0;
        for (i, piece) in plot.pieces.iter().enumerate() {
            total += piece.triangles();
            let from = FROM + i as f32 * PIECE - 60.0;
            let middle: Vec<Vec2> = (0..=220).map(|k| at(ROAD, 0.0, 0.0, from + k as f32).xz()).collect();
            for p in piece.points().filter(|p| p.y > 0.2 && p.y < 5.0) {
                let near = middle.iter().map(|m| m.distance_squared(p.xz())).fold(f32::MAX, f32::min).sqrt();
                assert!(near > HALF_ROAD - 0.3, "{p} is {near} m from the middle of the road, piece {i}");
            }
        }
        println!("{total} triangles");
        assert!(total < 2_500_000, "{total}");
    }
}
