//! Beach Boulevard: a long white beach at midday, with turquoise water on the right and
//! pastel hotels on the left. In the middle the road swings inland around a cove while the
//! boardwalk runs straight on across the sand: see `sim::Road::boardwalk`.
//!
//! `shore` is the ground, the road and the sea front, `props` what stands on it, `pier` the
//! pier with its ferris wheel. Everything is placed by distance along the road, in real
//! meters. Hot pink and pure red are left to the ball and to tail lights. All names and
//! signs are made up.

use bevy::prelude::*;
use sim::Road;
use std::f32::consts::{PI, TAU};

use crate::{
    Game,
    art::{Ink, Palette, Rgb, Shape, scatter, tone},
    courses::{CourseLook, Piece},
    lettering::letters,
    scene::Ground,
    track::{at, facing},
};

mod pier;
mod props;
mod shore;

pub const ROAD: Road = Road::BeachBoulevard;
/// The whole course has scenery of its own, from behind the start to past the end.
pub const FROM: f32 = -1000.0;
pub const TO: f32 = 4600.0;
const PIECE: f32 = 100.0;

const WHITE: Rgb = 0xFFF9EA;
const CREAM: Rgb = 0xFBEBCF;
const AQUA: Rgb = 0x2FC4BE;
const SKY_BLUE: Rgb = 0x4FA8DC;
const LEMON: Rgb = 0xFFD24A;
const TANGERINE: Rgb = 0xF58B3C;
const LILAC: Rgb = 0xA48FD6;
const LEAF: Rgb = 0x3FA672;
/// For parasols, flags and awnings.
const BRIGHT: [Rgb; 6] = [AQUA, LEMON, TANGERINE, SKY_BLUE, LILAC, LEAF];
const PLANK: [Rgb; 4] = [0xD9AE7C, 0xCFA272, 0xE2BB8B, 0xC79767];
const TIMBER: Rgb = 0x9A6B47;
const INK_BLUE: Rgb = 0x2A3A66;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rand(a: i32, b: i32) -> f32 {
    scatter(a * 13 + 5, b * 7 + 29)
}

fn any<T: Copy>(from: &[T], r: f32) -> T {
    from[((r * from.len() as f32) as usize).min(from.len() - 1)]
}

/// Words in the x-y plane facing +z, no wider than `most`.
fn words(m: &mut Shape, text: &str, place: Vec3, height: f32, most: f32, color: Rgb) {
    let mut it = Shape::new();
    let wide = letters(&mut it, text, height, color);
    m.add(&it, Transform::from_translation(place).with_scale(v((most / wide).min(1.0), 1.0, 1.0)));
}

/// Which side of the road: the sea is on the right.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Town,
    Sea,
}

/// A place `out` meters beyond the barrier, facing along it.
fn beyond(side: Side, out: f32, y: f32, s: f32) -> Transform {
    match side {
        Side::Town => {
            // The inside of a bend runs out of room before its middle.
            let bend = ROAD.curvature(s);
            let most = if bend < 0.0 { 0.8 / -bend } else { f32::MAX };
            let x = (sim::HALF_ROAD + out).min(most);
            Transform::from_translation(at(ROAD, -x, y, s)).with_rotation(facing(ROAD, s, 0.0))
        }
        Side::Sea => {
            let (edge, way) = ROAD.wall(1.0, s);
            let turn = facing(ROAD, s, way);
            Transform::from_translation(at(ROAD, edge, y, s) + turn * Vec3::X * out).with_rotation(turn)
        }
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

    /// Stands a shape beyond the barrier, its -z along the road, turned `turn` to the left.
    fn put(&mut self, shape: &Shape, side: Side, out: f32, y: f32, s: f32, turn: f32) {
        self.put_scaled(shape, side, out, y, s, turn, 1.0);
    }

    fn put_scaled(&mut self, shape: &Shape, side: Side, out: f32, y: f32, s: f32, turn: f32, size: f32) {
        let mut place = beyond(side, out, y, s);
        place.rotate_local_y(turn);
        self.at(s).add(shape, place.with_scale(Vec3::splat(size)));
    }

    /// The same with its front, which is +z, towards the road.
    fn face(&mut self, shape: &Shape, side: Side, out: f32, y: f32, s: f32) {
        self.put(shape, side, out, y, s, if side == Side::Sea { -PI / 2.0 } else { PI / 2.0 });
    }

    /// Flat ground beyond the barrier: how far out, how high at both edges, and where.
    fn sheet(&mut self, side: Side, out: (f32, f32), y: (f32, f32), s: (f32, f32), color: Rgb) {
        let p = |out: f32, y: f32, s: f32| beyond(side, out, y, s).translation;
        let ((a, ya), (b, yb)) = if side == Side::Sea { ((out.0, y.0), (out.1, y.1)) } else { ((out.1, y.1), (out.0, y.0)) };
        let quad = [p(a, ya, s.0), p(b, yb, s.0), p(b, yb, s.1), p(a, ya, s.1)];
        self.at((s.0 + s.1) / 2.0).quad(quad[0], quad[1], quad[2], quad[3], color);
    }

    /// A low wall that follows the barrier.
    fn wall(&mut self, side: Side, out: (f32, f32), y: (f32, f32), s: (f32, f32), color: Rgb) {
        let p = |out: f32, y: f32, s: f32| beyond(side, out, y, s).translation;
        self.sheet(side, out, (y.1, y.1), s, color);
        let m = self.at((s.0 + s.1) / 2.0);
        for (out, road) in [(out.0, true), (out.1, false)] {
            let (a, b, c, d) = (p(out, y.0, s.0), p(out, y.0, s.1), p(out, y.1, s.1), p(out, y.1, s.0));
            if road == (side == Side::Sea) {
                m.quad(b, a, d, c, color);
            } else {
                m.quad(a, b, c, d, color);
            }
        }
    }

    /// Ground on the course itself, from `x.0` to `x.1` across the road.
    fn strip(&mut self, x: (f32, f32), y: f32, s: (f32, f32), color: Rgb) {
        self.ribbon((x.0, x.0), (x.1, x.1), y, s, color);
    }

    /// The same between two edges that wander: each at the start and at the end.
    fn ribbon(&mut self, left: (f32, f32), right: (f32, f32), y: f32, s: (f32, f32), color: Rgb) {
        let q = [at(ROAD, left.0, y, s.0), at(ROAD, right.0, y, s.0), at(ROAD, right.1, y, s.1), at(ROAD, left.1, y, s.1)];
        self.at((s.0 + s.1) / 2.0).quad(q[0], q[1], q[2], q[3], color);
    }
}

fn plot() -> Plot {
    let mut plot = Plot::new();
    shore::build(&mut plot);
    props::build(&mut plot);
    pier::build(&mut plot);
    plot
}

/// From how far away a simpler version of a piece will do, and the smallest face in it.
const AFAR: [(f32, f32); 2] = [(220.0, 0.03), (600.0, 0.3)];

/// Everything that stands still, in world space.
pub fn build() -> Vec<Piece> {
    let mut pieces = Vec::new();
    for (i, shape) in plot().pieces.into_iter().enumerate() {
        // How far away a piece is goes by its middle, so what lies far to the side must not
        // pull at it.
        let middle = at(ROAD, 0.0, 0.0, FROM + (i as f32 + 0.5) * PIECE);
        let (near, far) = shape.split(|p| p.distance(middle) < 170.0);
        pieces.push(Piece { afar: &AFAR, ..near.into() });
        if far.triangles() > 0 {
            pieces.push(far.into());
        }
    }
    pieces
}

/// How high the ground is beside the road, for whatever falls off a car.
pub fn floor(x: f32, s: f32) -> f32 {
    let (edge, way) = ROAD.wall(1.0, s);
    if x > edge + 0.4 {
        shore::height((x - edge) * way.cos(), s)
    } else if x < -13.4 {
        shore::SIDEWALK
    } else {
        0.0
    }
}

/// High noon: a blue sky full of big white clouds, short shadows and bright haze.
pub fn look() -> CourseLook {
    let sea = tone(0xBFF6EC, 0.0);
    let palette = Palette {
        haze: tone(0xCDEFF5, 1500.0),
        haze_sun: tone(0xE4F7F4, 0.5),
        light: Vec4::new(1.06, 1.04, 0.99, 0.0),
        // Blue shade, and not too dark: the sand throws a lot of light back.
        shade: Vec4::new(0.44, 0.52, 0.74, 0.0),
        deep: Vec4::new(0.010, 0.020, 0.052, 0.0),
        bounce: Vec4::new(1.35, 1.15, 0.80, 0.0),
        leaf_shade: Vec4::new(0.36, 0.55, 0.62, 0.0),
        leaf_deep: Vec4::new(0.006, 0.020, 0.030, 0.0),
        leaf_glow: tone(0xB9DC57, 0.6),
        rim: tone(0xFFFFFF, 0.25),
        shine: tone(0xFFFFFF, 0.0),
        gloss: tone(0x3C97DC, 0.0),
        foam: sea,
        glitter: tone(0xFFFFFF, 0.42),
        bands: [
            tone(0xCDF1F2, 0.0),
            tone(0x9BE0EE, 0.05),
            tone(0x66C6EA, 0.15),
            tone(0x3FA5E0, 0.30),
            tone(0x2A84CF, 0.52),
        ],
        rings: [tone(0x8AD4F2, 0.5), tone(0xD8F3F4, 0.7), tone(0xFFFDF0, 1.0)],
        cloud: tone(0xFFFFFF, 1.0),
        // The last number makes them bigger.
        cloud_under: tone(0xB5D3EE, 0.055),
        hills: [tone(0x8CC9D6, 0.8), tone(0x6DB59F, 0.7), tone(0x4E9C7D, 0.8)],
        // Mirrored: the hills are on the left here.
        land: Vec4::new(-0.05, -0.60, 0.55, 0.0),
        ..Palette::sunset()
    }
    .with_sun(0.55, 0.92, 0.9, 0.0);
    CourseLook { palette, light_from: v(3.4, 9.0, -2.6), sea: true, water: 0x3ADBD0 }
}

// --------------------------------------------------------------- What moves here

/// Things that never stop moving.
#[derive(Component)]
pub enum Moves {
    /// The big wheel turns around its z axis.
    Wheel(Transform),
    /// One of its cabins: where the wheel is, how far round it hangs, and the radius.
    Cabin(Transform, f32, f32),
    /// Rolls up the beach along its x axis, breaks and runs out.
    Breaker(Transform, f32),
    /// Pulls a banner along the beach.
    Plane,
}

pub fn animate(time: Res<Time>, game: Res<Game>, mut things: Query<(&Moves, &mut Transform)>) {
    if game.paused {
        return;
    }
    let now = time.elapsed_secs();
    for (moves, mut t) in &mut things {
        *t = moved(moves, now);
    }
}

fn moved(moves: &Moves, now: f32) -> Transform {
    let turn = now * 0.16;
    match *moves {
        Moves::Wheel(hub) => hub * Transform::from_rotation(Quat::from_rotation_z(turn)),
        Moves::Cabin(hub, round, radius) => {
            let a = turn + round;
            let sway = (now * 1.3 + round * 3.0).sin() * 0.05;
            hub * Transform::from_xyz(a.cos() * radius, a.sin() * radius, 0.0).with_rotation(Quat::from_rotation_z(sway))
        }
        Moves::Breaker(home, phase) => {
            let t = (now * 0.13 + phase).fract();
            // Fast at first, slower up the sand.
            let up = 30.0 * (1.0 - t) * (1.0 - t * 0.3);
            let size = smooth(0.0, 0.25, t) * (1.0 - smooth(0.8, 1.0, t));
            home * Transform::from_xyz(up, 0.0, 0.0).with_scale(v(0.5 + size, size.max(0.01), 0.55 + 0.45 * size))
        }
        Moves::Plane => {
            let s = 3700.0 - (now * 34.0).rem_euclid(4300.0);
            let mut t = beyond(Side::Sea, 34.0, 33.0 + (now * 0.5).sin() * 1.5, s);
            t.rotate_local_y(PI);
            t
        }
    }
}

/// The ferris wheel, waves, boats, gulls and a plane with something to say.
pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    use crate::place::{Drift, gull, sailboat};
    let hub = pier::hub();
    let mut spawn = |mesh: Handle<Mesh>, moves: Moves| {
        let start = moved(&moves, 0.0);
        commands.spawn((tag.clone(), Mesh3d(mesh), MeshMaterial3d(ink.clone()), start, moves));
    };
    spawn(meshes.add(pier::rotor().build()), Moves::Wheel(hub));
    for i in 0..pier::CABINS {
        let round = i as f32 / pier::CABINS as f32 * TAU;
        spawn(meshes.add(pier::cabin(any(&BRIGHT, rand(i, 1))).build()), Moves::Cabin(hub, round, pier::RADIUS));
    }
    let wave = meshes.add(props::breaker().build());
    for i in 0..64 {
        let s = -260.0 + i as f32 * 56.0 + rand(i, 2) * 30.0;
        // Not under the pier.
        if (s - pier::AT).abs() > 34.0 {
            let home = beyond(Side::Sea, shore::water(s) - 6.0, shore::SEA + 0.05, s);
            spawn(wave.clone(), Moves::Breaker(home, rand(i, 3)));
        }
    }
    spawn(meshes.add(props::plane("LESS TALK  MORE SUNSCREEN").build()), Moves::Plane);

    for i in 0..11 {
        let mut m = Shape::new();
        sailboat(&mut m, any(&BRIGHT, rand(i, 4)));
        let s = -100.0 + i as f32 * 330.0;
        let mut home = beyond(Side::Sea, 170.0 + rand(i, 5) * 260.0, shore::SEA + 0.1, s);
        home.rotate_local_y(rand(i, 6) * TAU);
        let home = home.with_scale(Vec3::splat(1.7));
        let drift = Drift::Bob { home, phase: i as f32 };
        commands.spawn((tag.clone(), Mesh3d(meshes.add(m.build())), MeshMaterial3d(ink.clone()), home, drift));
    }
    let gull = meshes.add(gull().build());
    for i in 0..26 {
        let s = -120.0 + i as f32 * 130.0;
        let middle = beyond(Side::Sea, 12.0 + rand(i, 7) * 40.0, 9.0 + rand(i, 8) * 12.0, s).translation;
        let drift = Drift::Glide { middle, wide: 9.0 + rand(i, 9) * 14.0, phase: i as f32 * 2.1 };
        commands.spawn((tag.clone(), Mesh3d(gull.clone()), MeshMaterial3d(ink.clone()), Transform::default(), drift));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::HALF_ROAD;

    /// Not on the road, and not on the sand and the boards that belong to the course.
    #[test]
    fn nothing_stands_on_the_course() {
        let plot = plot();
        let mut total = 0;
        for (i, piece) in plot.pieces.iter().enumerate() {
            total += piece.triangles();
            let from = FROM + i as f32 * PIECE - 60.0;
            let middle: Vec<(f32, Transform)> = (0..=440)
                .map(|k| from + k as f32 * 0.5)
                .map(|s| (s, Transform::from_translation(at(ROAD, 0.0, 0.0, s)).with_rotation(facing(ROAD, s, 0.0)).compute_affine()))
                .map(|(s, a)| (s, Transform::from_matrix(Mat4::from(a.inverse()))))
                .collect();
            for p in piece.points().filter(|p| p.y > 0.2 && p.y < 5.0) {
                for (s, inverse) in &middle {
                    let local = inverse.transform_point(*p);
                    let inside = local.z.abs() < 0.3
                        && local.x > 0.3 - HALF_ROAD
                        && local.x < ROAD.wall(1.0, *s).0 - 0.3;
                    assert!(!inside, "{local} is on the course at {s}");
                }
            }
        }
        println!("{total} triangles");
        assert!(total < 1_800_000, "{total}");
    }

    #[test]
    fn what_moves_stays_in_place() {
        let hub = pier::hub();
        for i in 0..2000 {
            let now = i as f32 * 0.37;
            for moves in [Moves::Wheel(hub), Moves::Cabin(hub, 1.0, pier::RADIUS), Moves::Breaker(hub, 0.3), Moves::Plane] {
                let t = moved(&moves, now);
                assert!(t.is_finite() && t.scale.min_element() > 0.0);
            }
            // Cabins never touch the deck.
            assert!(moved(&Moves::Cabin(hub, 0.0, pier::RADIUS), now).translation.y > 4.0);
        }
    }
}
