//! Kazemachi, the city of Midnight Spiral: neon streets after the rain, a ramp that winds
//! twice around a parking tower, and a mountain road down to the lanterns in the valley.
//! The course is built here from end to end. Everything is placed by distance along the
//! road, and stands on `ground_at`.

pub mod dogleg;
mod kana;
pub mod night;
pub mod pass;
pub use night::animate as animate_night;

use std::f32::consts::{PI, TAU};
use std::ops::Range;
use std::sync::LazyLock;

use bevy::prelude::*;
use sim::{BACKSTOP, COURSE_LENGTH, HALF_ROAD, LANE_WIDTH, LANES, Mode, Road};

use crate::{
    Game,
    art::{Ink, Lamp, Rgb, Shape, Surface, scatter},
    courses::{CourseLook, Less, Piece},
    crowd::{Holds, Rows, Seat, Way, beside},
    lettering::{Face, letters_in},
    signs::{self, Corner, Front, Icon},
    people::Character,
    scene::{self, CHROME, DARK, GLASS, Ground, PAINT},
    track::{at, facing},
};
use kana::kana;

pub const OWN: Range<f32> = -1000.0..4600.0;
/// What is really built. Both ends are out of sight, behind a bridge and in a tunnel.
const FROM: f32 = -500.0;
const TO: f32 = 3400.0;
const PIECE: f32 = 100.0;
const ROAD: Road = Road::MidnightSpiral;

/// The ramp leaves the ground here and meets the mountain there.
const RAMP: (f32, f32) = (664.0, 1590.0);
/// Where the mountain road begins, and where it comes out among the houses.
const PASS: (f32, f32) = (1590.0, 2830.0);
/// Side streets with a crossing.
const CROSSINGS: [f32; 4] = [-120.0, 75.0, 372.0, 625.0];
const RAILWAY: f32 = 322.0;

/// Every word on the signs: noodles, coffee, golf, hotel, karaoke, ball, sushi,
/// mountain, exit, goal.
const WORDS: [&str; 10] = ["ラーメン", "コーヒー", "ゴルフ", "ホテル", "カラオケ", "ボール", "スシ", "山", "出口", "ゴール"];

const ASPHALT: [Rgb; 3] = [0x35325A, 0x322F55, 0x38355F];
/// Where the wheels of everybody run, where somebody dug, and the tar around that.
const WORN: Rgb = 0x2B2849;
const PATCH: Rgb = 0x413D6B;
const TAR: Rgb = 0x211E3C;
const DECK: [Rgb; 2] = [0x4B4A78, 0x474673];
const CONCRETE: [Rgb; 3] = [0x7C7AA6, 0x74729E, 0x8482AE];
const PAVING: [Rgb; 2] = [0x57527F, 0x4F4A76];
const WALLS: [Rgb; 7] = [0x5E5890, 0x4C4A80, 0x74649A, 0x40467C, 0x86789E, 0x54648E, 0x6A5080];
/// From the hollows up. Lighter than the trees, so that they stand out from it.
const EARTH: [Rgb; 3] = [0x2F4E64, 0x35586E, 0x3C627A];
/// What holds the slopes along the mountain road, and the stones on top of it.
const WALL: Rgb = 0x4A4C7A;
const CAP: Rgb = 0x8482AE;
/// Those in front are darker than those behind, like layers of a print.
const CEDAR: [[Rgb; 3]; 2] = [[0x1D3F52, 0x1A394C, 0x224659], [0x34637A, 0x2F5B72, 0x3A6B80]];
const MAPLE: [Rgb; 3] = [0xE08A34, 0xD0702C, 0xEBAA48];
const TRUNK: Rgb = 0x4C3A5C;
const TIMBER: Rgb = 0x5C4258;
const NEON: [Rgb; 7] = [0x35E0E8, 0xFFB638, 0x9A6BFF, 0x5CF0A8, 0xFFF0C8, 0x4E8CFF, 0xFF8A3C];
const CYAN: Rgb = NEON[0];
const AMBER: Rgb = NEON[1];
const WARM: Rgb = 0xFFD58A;
const COOL: Rgb = 0xCFE4FF;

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
    scatter(a * 7 + 31, b * 3 + 11)
}

fn any<T: Copy>(from: &[T], r: f32) -> T {
    from[((r * from.len() as f32) as usize).min(from.len() - 1)]
}

/// Turns the front of a shape, its +z, to the road from this side of it.
fn inward(side: f32) -> f32 {
    -side * PI / 2.0
}

// --------------------------------------------------------------- The lie of the land

/// Places on the road: where, how high the land under it is, how wild, and how far along.
static ROUTE: LazyLock<Vec<(Vec2, f32, f32, f32)>> = LazyLock::new(|| {
    let count = ((TO - FROM) / 5.0) as i32;
    (0..=count)
        .map(|i| {
            let s = FROM + i as f32 * 5.0;
            // The land stays down in the city until the ramp reaches the mountain.
            let height = ROAD.elevation(s) * smooth(RAMP.1 - 70.0, RAMP.1 + 5.0, s);
            let wild = smooth(1480.0, 1680.0, s) * (1.0 - 0.8 * smooth(2780.0, 2900.0, s));
            (at(ROAD, 0.0, 0.0, s).xz(), height, wild, s)
        })
        .collect()
});

/// Eight points of `ROUTE` side by side.
#[derive(Default)]
struct Row {
    x: [f32; 8],
    z: [f32; 8],
    height: [f32; 8],
    wild: [f32; 8],
    /// 0 for what only fills up the last row, a copy of the point before it.
    real: [f32; 8],
}

static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    let row = |points: &[(Vec2, f32, f32, f32)]| {
        let mut row = Row::default();
        for i in 0..8 {
            let (at, height, wild, _) = points[i.min(points.len() - 1)];
            (row.x[i], row.z[i], row.height[i], row.wild[i]) = (at.x, at.y, height, wild);
            row.real[i] = if i < points.len() { 1.0 } else { 0.0 };
        }
        row
    };
    ROUTE.chunks(8).map(row).collect()
});

fn noise(p: Vec2) -> f32 {
    let (c, f) = (p.floor(), p.fract_gl());
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let n = |x: f32, y: f32| scatter((c.x + x) as i32, (c.y + y) as i32 + 900);
    mix(mix(n(0.0, 0.0), n(1.0, 0.0), f.x), mix(n(0.0, 1.0), n(1.0, 1.0), f.x), f.y)
}

/// Height of the land, and how far it is to the nearest road, whatever its height.
fn land(p: Vec2) -> (f32, f32) {
    // This is asked hundreds of thousands of times. Eight at once is what processors are good at.
    let (mut heights, mut wilds, mut totals, mut nears) = ([0.0; 8], [0.0; 8], [0.0; 8], [f32::MAX; 8]);
    for r in ROWS.iter() {
        for i in 0..8 {
            let (x, z) = (r.x[i] - p.x, r.z[i] - p.y);
            let d2 = x * x + z * z;
            nears[i] = if d2 < nears[i] { d2 } else { nears[i] };
            let far = d2 + 60.0;
            let weight = r.real[i] / (far * far);
            heights[i] += r.height[i] * weight;
            wilds[i] += r.wild[i] * weight;
            totals[i] += weight;
        }
    }
    let sum = |v: [f32; 8]| v.iter().sum::<f32>();
    let (height, wild, total) = (sum(heights), sum(wilds), sum(totals));
    let near = nears.into_iter().fold(f32::MAX, f32::min).sqrt();
    let rough = noise(p / 120.0) * 0.7 + noise(p / 47.0 + Vec2::splat(9.0)) * 0.3;
    let ridge = noise(p / 170.0 + Vec2::splat(31.0));
    let hills = (rough - 0.44) * 130.0 * smooth(10.0, 95.0, near) + (30.0 + 190.0 * ridge * ridge) * smooth(80.0, 330.0, near);
    (height / total + hills * wild / total - 17.0 * night::gorge(p), near)
}

fn far_from_road(p: Vec2) -> f32 {
    let mut nears = [f32::MAX; 8];
    for r in ROWS.iter() {
        for i in 0..8 {
            let (x, z) = (r.x[i] - p.x, r.z[i] - p.y);
            let d2 = x * x + z * z;
            nears[i] = if d2 < nears[i] { d2 } else { nears[i] };
        }
    }
    nears.into_iter().fold(f32::MAX, f32::min).sqrt()
}

/// The strip of land that follows the mountain road ends here, on both sides.
const VERGE: f32 = 30.0;

/// Where the land meets the strip, above the road.
fn shoulder(side: f32, s: f32) -> f32 {
    let edge = at(ROAD, side * VERGE, 0.0, s);
    land(edge.xz()).0 - ROAD.elevation(s)
}

/// Height above the road of the strip beside it, for the land at its end.
fn verge(x: f32, end: f32) -> f32 {
    let wall = (end * 0.7).clamp(0.0, 5.5) * f32::from(end > 1.2);
    if x < 15.6 {
        0.0
    } else if x < 16.0 {
        wall * (x - 15.6) / 0.4
    } else {
        mix(wall, end, smooth(16.0, VERGE, x) * 0.6 + 0.4 * (x - 16.0) / (VERGE - 16.0))
    }
}

/// The ground anywhere beside the road, above the road's own surface.
fn ground_at(x: f32, s: f32) -> f32 {
    let side = if x < 0.0 { -1.0 } else { 1.0 };
    if x.abs() < HALF_ROAD + 0.6 {
        0.0
    } else if s < RAMP.0 {
        0.15
    } else if s < RAMP.1 {
        -ROAD.elevation(s) + land(at(ROAD, x, 0.0, s).xz()).0
    } else if x.abs() < VERGE {
        verge(x.abs(), shoulder(side, s))
    } else {
        land(at(ROAD, x, 0.0, s).xz()).0 - ROAD.elevation(s)
    }
}

/// For what falls off cars.
pub fn floor(x: f32, s: f32) -> f32 {
    ground_at(x, s)
}

/// A rectangle of land that is taken.
struct Lot {
    middle: Vec2,
    along: Vec2,
    half: Vec2,
}

impl Lot {
    fn beside(x: f32, s: f32, across: f32, along: f32) -> Self {
        let way = facing(ROAD, s, 0.0) * Vec3::X;
        Self { middle: at(ROAD, x, 0.0, s).xz(), along: way.xz(), half: Vec2::new(across, along) / 2.0 }
    }

    fn corners(&self) -> [Vec2; 4] {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(a, b)| self.middle + self.along * self.half.x * a + self.along.perp() * self.half.y * b)
    }

    fn overlaps(&self, other: &Lot) -> bool {
        let (a, b) = (self.corners(), other.corners());
        [self.along, self.along.perp(), other.along, other.along.perp()].iter().all(|axis| {
            let reach = |c: &[Vec2; 4]| {
                let on = c.map(|p| p.dot(*axis));
                (on.iter().copied().fold(f32::MAX, f32::min), on.iter().copied().fold(f32::MIN, f32::max))
            };
            let ((a0, a1), (b0, b1)) = (reach(&a), reach(&b));
            a0 < b1 && b0 < a1
        })
    }

    /// Distance from its edge to the nearest road.
    fn room(&self) -> f32 {
        let c = self.corners();
        (0..4)
            .flat_map(|i| (0..5).map(move |k| c[i].lerp(c[(i + 1) % 4], k as f32 / 5.0)))
            .map(far_from_road)
            .fold(f32::MAX, f32::min)
    }
}

/// Collects shapes and lamps for each piece of the course, in world space.
struct Plot {
    pieces: Vec<Piece>,
}

impl Plot {
    fn new() -> Self {
        let count = ((TO - FROM) / PIECE) as usize;
        Self { pieces: (0..count).map(|_| Shape::new().into()).collect() }
    }

    fn piece(&mut self, s: f32) -> &mut Piece {
        let i = ((s - FROM) / PIECE).floor().clamp(0.0, self.pieces.len() as f32 - 1.0);
        &mut self.pieces[i as usize]
    }

    fn at(&mut self, s: f32) -> &mut Shape {
        &mut self.piece(s).shape
    }

    /// Stands a shape beside the road. Its -z points along the road, and `turn` turns it
    /// to the left.
    fn put(&mut self, shape: &Shape, x: f32, y: f32, s: f32, turn: f32) {
        self.put_scaled(shape, x, y, s, turn, 1.0);
    }

    fn put_scaled(&mut self, shape: &Shape, x: f32, y: f32, s: f32, turn: f32, size: f32) {
        let place = Transform::from_translation(at(ROAD, x, y, s))
            .with_rotation(facing(ROAD, s, 0.0) * Quat::from_rotation_y(turn))
            .with_scale(Vec3::splat(size));
        self.at(s).add(shape, place);
    }

    /// A strip that follows the road, facing up or to the left of `x.0` to `x.1`.
    fn strip(&mut self, x: (f32, f32), y: (f32, f32), s: (f32, f32), color: Rgb) {
        let steps = ((s.1 - s.0) / 5.0).ceil().max(1.0) as i32;
        for i in 0..steps {
            let (a, b) = (mix(s.0, s.1, i as f32 / steps as f32), mix(s.0, s.1, (i + 1) as f32 / steps as f32));
            let p = |x: f32, y: f32, s: f32| at(ROAD, x, y, s);
            let q = [p(x.0, y.0, a), p(x.1, y.1, a), p(x.1, y.1, b), p(x.0, y.0, b)];
            self.at((s.0 + s.1) / 2.0).quad(q[0], q[1], q[2], q[3], color);
        }
    }

    /// A beam along the road with a square end: x from and to, y from and to.
    fn beam(&mut self, x: (f32, f32), y: (f32, f32), s: (f32, f32), color: Rgb) {
        self.strip(x, (y.1, y.1), s, color);
        self.strip((x.1, x.0), (y.0, y.0), s, color);
        self.strip((x.0, x.0), (y.0, y.1), s, color);
        self.strip((x.1, x.1), (y.1, y.0), s, color);
    }

    fn lamp(&mut self, x: f32, y: f32, s: f32, color: Rgb, wide: f32, reach: f32) {
        let place = at(ROAD, x, y, s);
        self.piece(s).lamps.push(Lamp { place, color, wide, reach });
    }
}

// -------------------------------------------------------------------------- The road

fn road(plot: &mut Plot) {
    let mut s = FROM;
    let mut n = 0;
    while s < TO {
        let to = s + 5.0;
        let on_ramp = s >= RAMP.0 && s < RAMP.1 - 1.0;
        plot.at(s).surface(Surface::Wet);
        let color = if on_ramp { DECK[(n / 2) as usize % 2] } else { ASPHALT[(rand(n / 4, 1) * 3.0) as usize % 3] };
        for x in [(-13.6, -11.2), (11.2, 13.6)] {
            plot.strip(x, (0.0, 0.0), (s, to), color);
        }
        for lane in 0..LANES {
            let left = (lane as f32 - LANES as f32 / 2.0) * LANE_WIDTH;
            let dug = |n: i32| rand(n / 3, 40 + lane as i32) < 0.07;
            let (base, worn) = match (on_ramp, dug(n)) {
                (true, _) => (color, color),
                (_, true) => (PATCH, PATCH),
                _ => (color, WORN),
            };
            // Two tracks in every lane.
            let across = [0.0, 0.62, 1.22, LANE_WIDTH - 1.22, LANE_WIDTH - 0.62, LANE_WIDTH].map(|x| left + x);
            for (i, x) in across.windows(2).enumerate() {
                plot.strip((x[0], x[1]), (0.0, 0.0), (s, to), if i % 2 == 1 { worn } else { base });
            }
            if !on_ramp && dug(n) != dug(n - 1) {
                plot.strip((left + 0.1, left + LANE_WIDTH - 0.1), (0.01, 0.01), (s - 0.08, s + 0.08), TAR);
            }
        }
        for side in [-1.0, 1.0] {
            plot.strip((side * 11.2 - 0.1, side * 11.2 + 0.1), (0.014, 0.014), (s, to), PAINT);
        }
        for x in [-0.22, 0.22] {
            plot.strip((x - 0.09, x + 0.09), (0.014, 0.014), (s, to), AMBER);
        }
        if n % 4 == 1 {
            for line in (1..LANES).filter(|l| *l != LANES / 2) {
                let x = (line as f32 - LANES as f32 / 2.0) * LANE_WIDTH;
                plot.strip((x - 0.09, x + 0.09), (0.014, 0.014), (s, s + 7.0), PAINT);
            }
        }
        if ROAD.flow(s + 2.5).is_some() {
            // The gutter that carries a slow ball round the bend.
            plot.strip((11.35, 13.0), (0.012, 0.012), (s, to), 0x28547E);
            let p = |x: f32, s: f32| at(ROAD, x, 0.02, s);
            plot.at(s).glowing();
            for from in [s + 0.6, s + 3.1] {
                let q = [p(11.6, from), p(12.18, from + 0.9), p(12.18, from + 1.4), p(11.6, from + 0.5)];
                let r = [p(12.18, from + 0.9), p(12.76, from), p(12.76, from + 0.5), p(12.18, from + 1.4)];
                plot.at(s).quad(q[0], q[1], q[2], q[3], CYAN).quad(r[0], r[1], r[2], r[3], CYAN);
            }
        }
        plot.at(s).surface(Surface::Lit);
        if n % 4 == 0 {
            // Studs that glow: on the outer lines, and between the dashes.
            for x in [-11.5, -3.7, 3.7, 11.2] {
                let c = at(ROAD, x, 0.03, s);
                plot.at(s).glowing().cube(c, v(0.16, 0.05, 0.16), if x.abs() > 11.0 { AMBER } else { COOL });
            }
            plot.at(s).surface(Surface::Lit);
        }
        s = to;
        n += 1;
    }
    for (text, x, s) in [("SLOW", 5.5, 125.0), ("SLOWER", 5.5, 400.0), ("UP", 5.5, 660.0), ("DOWN", 5.5, 1505.0), ("FORE!", 5.5, 2860.0)] {
        let mut words = Shape::new();
        words.surface(Surface::Wet);
        letters_in(&mut words, Face::Road, text, 3.2, PAINT);
        let lie = Transform::from_translation(at(ROAD, x, 0.02, s))
            .with_rotation(crate::track::lying(ROAD, s, 0.0) * Quat::from_rotation_x(-PI / 2.0))
            .with_scale(v(1.0, 3.2, 1.0));
        plot.at(s).add(&words, lie);
    }
}

/// A wall lower than this has no light along it.
const LOW: f32 = 1.3;

/// The barrier along the edge, which is where cars and the ball bounce back.
fn edges(plot: &mut Plot) {
    let mut fence = Shape::new();
    for y in [0.45, 0.85] {
        fence.rod(v(0.0, y, 0.0), v(0.0, y, -5.02), 0.05, 5, PAINT);
    }
    for z in [0.0, -2.5] {
        fence.rod(v(0.0, -0.1, z), v(0.0, 0.92, z), 0.06, 5, PAINT);
    }
    let mut n = 0;
    let mut s = FROM;
    while s < TO {
        for side in [-1.0, 1.0] {
            let x = side * (HALF_ROAD + 0.3);
            if s >= RAMP.0 && s < RAMP.1 {
                // A parapet with a line of light along it.
                plot.beam((x - 0.2, x + 0.2), (-0.2, 0.95), (s, s + 5.0), any(&CONCRETE, rand(n / 3, 5)));
                let inner = x - side * 0.22;
                plot.at(s).glowing();
                let color = if s < 1100.0 { CYAN } else { AMBER };
                plot.beam((inner - 0.03, inner + 0.03), (0.66, 0.78), (s, s + 5.0), color);
                plot.at(s).surface(Surface::Lit);
            } else if s < RAMP.0 {
                plot.put(&fence, x, 0.0, s, 0.0);
            } else {
                // A steel rail in the mountains, with reflectors, and light along it where there is no wall for that.
                if let Some(color) = night::light(side, s + 2.5).filter(|_| verge(16.0, shoulder(side, s)).min(verge(16.0, shoulder(side, s + 5.0))) < LOW) {
                    plot.at(s).glowing();
                    plot.beam((x - 0.03, x + 0.03), (0.84, 0.91), (s, s + 5.0), color);
                    plot.at(s).surface(Surface::Lit);
                }
                plot.beam((x - 0.05, x + 0.05), (0.42, 0.80), (s, s + 5.0), 0xB9BCD8);
                plot.beam((x - 0.09, x + 0.09), (0.56, 0.66), (s, s + 5.0), 0x8B8EB4);
                let c = at(ROAD, x + side * 0.1, 0.35, s);
                plot.at(s).cube(c, v(0.14, 0.9, 0.14), 0x8B8EB4);
                let c = at(ROAD, x - side * 0.02, 0.92, s);
                plot.at(s).glowing().cube(c, v(0.12, 0.14, 0.12), AMBER).surface(Surface::Lit);
            }
        }
        s += 5.0;
        n += 1;
    }
    // Arrows on the outside of every bend. They glow.
    for (from, to, outside) in [
        (185.0, 285.0, -1.0),
        (455.0, 555.0, 1.0),
        (1560.0, 1715.0, -1.0),
        (1805.0, 1960.0, 1.0),
        (2050.0, 2205.0, -1.0),
        (2295.0, 2380.0, 1.0),
        (2445.0, 2575.0, -1.0),
        (2660.0, 2765.0, 1.0),
    ] {
        let mut arrow = Shape::new();
        arrow.cube(v(0.0, 1.75, 0.0), v(2.1, 1.0, 0.12), DARK);
        arrow.rod(v(0.0, 0.0, -0.05), v(0.0, 1.3, -0.05), 0.07, 5, CHROME);
        arrow.glowing();
        // Points away from the outside.
        for k in [-0.5_f32, 0.35] {
            let p = |x: f32, y: f32| v((x + k) * -outside, 1.75 + y, 0.07);
            for up in [-1.0, 1.0] {
                let q = [p(-0.25, 0.38 * up), p(0.05, 0.38 * up), p(0.35, 0.0), p(0.05, 0.0)];
                arrow.quad(q[0], q[1], q[2], q[3], AMBER).quad(q[3], q[2], q[1], q[0], AMBER);
            }
        }
        let mut s = from;
        while s < to {
            plot.put(&arrow, outside * (HALF_ROAD + 0.95), 0.0, s, outside * -0.25);
            s += 14.0;
        }
    }
}

// -------------------------------------------------------------------------- The city

/// Lit and dark windows on a wall that faces +z, `wide` across, from floor to floor.
fn windows(m: &mut Shape, wide: f32, y: (f32, f32), z: f32, seed: i32, share: f32) {
    let floors = ((y.1 - y.0) / 3.2) as i32;
    let across = ((wide - 0.8) / 2.3).floor().max(1.0) as i32;
    let step = (wide - 0.8) / across as f32;
    let shade = any(&[WARM, WARM, COOL, 0xFFE9BE, 0xBFF2E6], rand(seed, 70));
    for f in 0..floors {
        let b = y.0 + f as f32 * 3.2 + 0.9;
        let (l, r) = (-wide / 2.0 + 0.4, wide / 2.0 - 0.4);
        m.surface(Surface::Glass);
        m.quad(v(l, b, z), v(r, b, z), v(r, b + 1.7, z), v(l, b + 1.7, z), GLASS);
        m.glowing();
        for i in 0..across {
            if rand(seed * 5 + f, i) < share {
                let x = l + i as f32 * step;
                let color = if rand(seed * 5 + f, i + 50) < 0.8 { shade } else { 0x8C7CC8 };
                m.quad(v(x + 0.14, b + 0.1, z + 0.03), v(x + step - 0.14, b + 0.1, z + 0.03), v(x + step - 0.14, b + 1.6, z + 0.03), v(x + 0.14, b + 1.6, z + 0.03), color);
            }
        }
        m.surface(Surface::Lit);
    }
}

/// What keeps the front of a house by the road from being flat: ledges, posts or balconies, boxes that cool it,
/// and a shop that one could walk into.
fn front(m: &mut Shape, (w, h, low): (f32, f32, f32), floors: i32, seed: i32) {
    let r = |i: i32| rand(seed, i + 300);
    let trim = CONCRETE[usize::from(r(0) < 0.5)];
    let level = |f: i32| low + f as f32 * 3.2;
    let style = (r(1) * 3.0) as i32;
    for f in 0..floors {
        let y = level(f) + 0.42;
        match style {
            0 => {
                m.cube(v(0.0, y, 0.16), v(w - 0.9, 0.26, 0.32), trim);
            }
            1 if f % 2 == 1 => {
                // A balcony, with somebody's washing on some.
                m.cube(v(0.0, y, 0.45), v(w * 0.62, 0.16, 0.9), trim);
                m.cube(v(0.0, y + 1.0, 0.86), v(w * 0.62, 0.09, 0.09), CHROME);
                let bars = (w * 0.62 / 0.9) as i32;
                for i in 0..=bars {
                    m.cube(v((i as f32 / bars as f32 - 0.5) * w * 0.61, y + 0.52, 0.86), v(0.08, 0.96, 0.07), CHROME);
                }
                if r(20 + f) < 0.4 {
                    let c = any(&[0xE8DCC8, 0x5C8FB8, 0xC65A3A, 0x2F9E78], r(40 + f));
                    m.cube(v((r(60 + f) - 0.5) * w * 0.35, y + 0.66, 0.93), v(1.3, 0.8, 0.05), c);
                }
            }
            _ => {}
        }
    }
    let posts = (w / 4.6).round().max(2.0) as i32;
    if style == 2 {
        for i in 0..=posts {
            let x = (i as f32 / posts as f32 - 0.5) * (w - 0.5);
            m.cube(v(x, (low + h) / 2.0 + 0.1, 0.17), v(0.46, h - low - 0.4, 0.34), trim);
        }
    }
    for i in 0..(floors * 2 / 3).clamp(2, 6) {
        // Under a window, and not where a balcony is.
        let f = (r(80 + i) * floors as f32) as i32 / 2 * 2;
        let along = match style {
            // In the middle between two posts.
            2 => ((r(90 + i) * posts as f32).floor() + 0.5) / posts as f32 - 0.5,
            _ => r(90 + i) - 0.5,
        };
        let (x, y) = (along * if style == 2 { w - 0.5 } else { w - 3.2 }, level(f) + if style == 0 { 0.95 } else { 0.45 });
        m.cube(v(x, y, 0.40), v(1.15, 0.78, 0.55), 0x8C89B4);
        let mut fan = Shape::new();
        fan.lathe(Vec3::ZERO, &[(0.30, 0.0), (0.0, 0.0)], 8, |_| DARK);
        m.add(&fan, Transform::from_xyz(x - 0.18, y, 0.70).with_rotation(Quat::from_rotation_x(PI / 2.0)));
    }
    // The shop stands on a step between two posts, with a pipe down one of them.
    m.cube(v(0.0, 0.18, 0.16), v(w - 0.2, 0.36, 0.32), trim);
    for side in [-1.0, 1.0] {
        m.cube(v(side * (w / 2.0 - 0.28), 1.75, 0.16), v(0.5, 3.0, 0.40), trim);
    }
    m.rod(v(w / 2.0 - 0.10, 4.3, 0.12), v(w / 2.0 - 0.10, h, 0.12), 0.09, 5, CHROME);
    let door = (r(2) - 0.5) * (w - 5.0);
    m.cube(v(door, 1.52, 0.24), v(1.9, 2.6, 0.24), DARK);
    m.glowing();
    for side in [-1.0, 1.0] {
        let (a, b) = (door + side * 0.44 - 0.36, door + side * 0.44 + 0.36);
        m.quad(v(a, 0.42, 0.38), v(b, 0.42, 0.38), v(b, 2.6, 0.38), v(a, 2.6, 0.38), 0xFFE9BE);
        m.surface(Surface::Lit).cube(v(door + side * 0.13, 1.4, 0.42), v(0.05, 0.5, 0.05), DARK).glowing();
    }
    m.surface(Surface::Lit);
    // Short curtains over the door, or an awning over the window.
    let cloth = any(&[0xB8483C, 0x2F6E9E, 0x2F9E78, 0xD98F1F], r(3));
    if r(4) < 0.55 {
        for i in 0..4 {
            let x = door - 0.93 + i as f32 * 0.47;
            m.cube(v(x + 0.225, 2.44, 0.52), v(0.42, 0.72, 0.05), if i % 2 == 0 { cloth } else { 0xE8DCC8 });
        }
        m.cube(v(door, 2.83, 0.52), v(2.1, 0.07, 0.07), DARK);
    } else {
        let bays = ((w - 1.2) / 1.1) as i32;
        let wide = (w - 1.2) / bays as f32;
        for i in 0..bays {
            let (a, b) = (-w / 2.0 + 0.6 + i as f32 * wide, -w / 2.0 + 0.6 + (i + 1) as f32 * wide);
            let c = if i % 2 == 0 { cloth } else { 0xE8DCC8 };
            let (up, out) = ((3.18, 0.42), (2.72, 1.25));
            m.quad(v(a, out.0, out.1), v(b, out.0, out.1), v(b, up.0, up.1), v(a, up.0, up.1), c);
            m.quad(v(b, out.0, out.1), v(a, out.0, out.1), v(a, up.0, up.1), v(b, up.0, up.1), DARK);
            m.quad(v(a, out.0 - 0.26, out.1), v(b, out.0 - 0.26, out.1), v(b, out.0, out.1), v(a, out.0, out.1), c);
        }
    }
}

/// A block whose front is at z = 0 and faces +z. `street` is set for those by the road,
/// which have shops, and says from which side one comes along: -1 or 1 along x.
pub fn building(m: &mut Shape, (w, d, floors): (f32, f32, i32), seed: i32, street: Option<f32>) {
    let r = |i: i32| rand(seed, i);
    let wall = any(&WALLS, r(0));
    let low = if street.is_some() { 4.4 } else { 1.0 };
    let h = low + floors as f32 * 3.2 + 0.5;
    m.cube(v(0.0, h / 2.0 - 2.0, -d / 2.0), v(w, h + 4.0, d), wall);
    let share = 0.22 + 0.4 * r(1);
    windows(m, w, (low, h), 0.05, seed, share);
    for side in [-1.0, 1.0] {
        let mut flank = Shape::new();
        windows(&mut flank, d, (low, h), 0.05, seed + 991, share * 0.7);
        m.add(&flank, Transform::from_xyz(side * w / 2.0, 0.0, -d / 2.0).with_rotation(Quat::from_rotation_y(side * PI / 2.0)));
    }
    // The roof: a rim, tanks, and a light for the helicopters.
    m.cube(v(0.0, h + 0.2, -0.15), v(w + 0.3, 0.7, 0.4), CONCRETE[1]);
    m.cube(v(w * (r(3) - 0.5) * 0.5, h + 1.2, -d * 0.5), v(3.2, 2.4, 3.0), CONCRETE[0]);
    if r(4) > 0.5 {
        m.column(v(w * 0.25, h, -d * 0.3), 2.6, (1.1, 1.1), 8, 0x6D8AA0);
    }
    if floors > 12 {
        m.rod(v(0.0, h, -d / 2.0), v(0.0, h + 9.0, -d / 2.0), 0.12, 5, CHROME);
        m.glowing().sphere(v(0.0, h + 9.0, -d / 2.0), Vec3::splat(0.4), (4, 6), |_, _| AMBER).surface(Surface::Lit);
    }
    let Some(from) = street else { return };
    front(m, (w, h, low), floors, seed);
    // The shop on the ground floor: a bright window, a sign over it and things for sale.
    let color = any(&NEON, r(10));
    let inside = any(&[0xFFE3A8, 0xDDF3FF, 0xFFD08C], r(11));
    m.glowing();
    m.quad(v(-w / 2.0 + 0.5, 0.5, 0.06), v(w / 2.0 - 0.5, 0.5, 0.06), v(w / 2.0 - 0.5, 3.0, 0.06), v(-w / 2.0 + 0.5, 3.0, 0.06), inside);
    m.surface(Surface::Lit);
    let panes = (w / 1.7) as i32;
    for i in 0..=panes {
        m.cube(v(mix(-w / 2.0 + 0.45, w / 2.0 - 0.45, i as f32 / panes as f32), 1.75, 0.1), v(0.14, 2.6, 0.12), DARK);
    }
    for i in 0..(panes * 2) {
        let x = mix(-w / 2.0 + 0.9, w / 2.0 - 0.9, r(100 + i));
        let tall = 0.5 + r(140 + i) * 1.1;
        m.cube(v(x, 0.5 + tall / 2.0, 0.097 + i as f32 * 0.006), v(0.45, tall, 0.06), any(&WALLS, r(180 + i)));
    }
    let board = v(0.0, 3.72, 0.7);
    if r(12) < 0.4 {
        signs::board(m, board, (w - 0.4, 1.15), Corner::Round(0.2), (0.7, 0.0), 0x34306A, DARK);
        signs::tube(m, board + Vec3::Z * 0.02, (w - 0.4, 1.15), Corner::Round(0.2), 0.07, 0.035, any(&NEON, r(22)));
        let mut words = Shape::new();
        words.glowing();
        kana(&mut words, any(&WORDS[..7], r(13)), 0.72, false, color);
        m.add(&words, Transform::from_translation(board + Vec3::Z * 0.05));
    } else {
        let names = [
            ("NOODLE BAR", Face::Block, Icon::Bowl), ("Late Bogey", Face::Script, Icon::Moon), ("MOON COFFEE", Face::Deco, Icon::Cup),
            ("TYRES & TEA", Face::Stencil, Icon::Tire), ("GOLF ALL NIGHT", Face::Tube, Icon::Flag), ("RECORDS", Face::Deco, Icon::Tire),
            ("KAZE HOTEL", Face::Cinema, Icon::Bed), ("Par 5 Curry", Face::Fat, Icon::Bowl), ("ARCADE", Face::Block, Icon::Bolt),
            ("WET SOCKS?", Face::Comic, Icon::Drop),
        ];
        let (name, face, icon) = any(&names, r(13));
        let it = Front { way: if r(22) < 0.5 { 0 } else { 2 }, face, name, under: "", icon, color };
        signs::fascia(m, board, (w - 0.4, 1.15), &it, 0x34306A);
        m.cube(board - Vec3::Z * 0.45, v(w - 0.6, 0.9, 0.5), DARK);
    }
    m.surface(Surface::Lit);
    // A tall sign that sticks out, for whoever comes along the road.
    if r(14) < 0.72 {
        let word = any(&WORDS[..7], r(15));
        let size = 1.25;
        let tall = word.chars().count() as f32 * size * 1.12 + 0.7;
        let color = any(&NEON, r(16));
        let y = 5.0 + r(17) * (h - 6.0 - tall).clamp(0.0, 9.0) + tall / 2.0;
        let c = v(-from * (w / 2.0 - 1.0), y, 1.1);
        m.cube(c, v(0.36, tall, 1.7), 0x201C44);
        m.cube(c - Vec3::Z * 0.9, v(0.12, tall * 0.8, 0.5), CHROME);
        let mut face = Shape::new();
        face.glowing();
        signs::tube(&mut face, Vec3::ZERO, (1.7, tall), Corner::Round(0.32), 0.09, 0.07, color);
        face.glowing();
        let mut line = Shape::new();
        line.glowing();
        kana(&mut line, word, size, true, if r(18) < 0.5 { NEON[4] } else { color });
        face.add(&line, Transform::from_xyz(0.0, 0.0, 0.05).with_scale(v(0.9, 0.9, 1.0)));
        for side in [-1.0, 1.0] {
            let turn = Quat::from_rotation_y(side * PI / 2.0);
            m.add(&face, Transform::from_translation(c + Vec3::X * side * 0.2).with_rotation(turn));
        }
    }
    if r(19) < 0.3 {
        // Tubes of light up the corner of the house.
        let x = w / 2.0 - 0.3;
        m.glowing().cube(v(x, (low + h) / 2.0, 0.12), v(0.12, h - low, 0.12), color).surface(Surface::Lit);
    }
    if r(20) < 0.25 && floors < 9 {
        // A billboard on the roof.
        let (icon, text, small) = any(
            &[
                (Icon::Umbrella, "STAY IN LANE", "OR DO NOT. KAZE INSURANCE"),
                (Icon::Bowl, "HOT NOODLES", "FASTER THAN YOU"),
                (Icon::Tire, "SOFT TYRES", "HARD FACTS"),
                (Icon::Ball, "LOST A BALL?", "WE FOUND FORTY"),
                (Icon::Bed, "SLEEP HERE", "KAZE HOTEL. MOSTLY QUIET"),
            ],
            r(21),
        );
        let y = h + 3.6;
        for x in [-0.35, 0.35] {
            m.rod(v(x * w, h, -1.2), v(x * w, y, -1.2), 0.12, 5, CHROME);
        }
        signs::night(m, v(0.0, y, -0.65), (w.min(12.0), 4.6), icon, (text, small), (color, AMBER));
        m.surface(Surface::Lit);
    }
}

/// Cans and bottles behind glass, with a lit sign over them. Its window is a box with depth, not a picture.
fn vending_machine(m: &mut Shape, color: Rgb, seed: i32) {
    let shade = |by: f32| {
        let part = |shift: u32| (((color >> shift) & 255) as f32 * by) as u32;
        part(16) << 16 | part(8) << 8 | part(0)
    };
    let dark = shade(0.62);
    // Feet, the body with a window cut into it, and a lid that stands out a little.
    for x in [-0.42, 0.42] {
        m.cube(v(x, 0.05, 0.0), v(0.14, 0.1, 0.6), DARK);
    }
    let (front, back) = (0.375, 0.12);
    let (left, right, low, top) = (-0.47, 0.47, 0.90, 1.66);
    m.cube(v(0.0, 0.98, (back - 0.375) / 2.0), v(1.1, 1.8, back + 0.375), color);
    m.cube(v(0.0, (0.08 + low) / 2.0, (front + back) / 2.0), v(1.1, low - 0.08, front - back), color);
    m.cube(v(0.0, (1.88 + top) / 2.0, (front + back) / 2.0), v(1.1, 1.88 - top, front - back), color);
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * 0.51, (low + top) / 2.0, (front + back) / 2.0), v(0.08, top - low, front - back), color);
    }
    m.cube(v(0.0, 1.915, 0.02), v(1.16, 0.07, 0.83), dark);
    // Grooves in its sides, and a stripe around its foot.
    for side in [-1.0f32, 1.0] {
        for z in [-0.2, 0.05] {
            m.cube(v(side * 0.55, 1.0, z), v(0.02, 1.5, 0.05), dark);
        }
    }
    m.cube(v(0.0, 0.16, 0.0), v(1.12, 0.14, 0.77), dark);
    m.glowing();
    m.quad(v(left, low, back + 0.005), v(right, low, back + 0.005), v(right, top, back + 0.005), v(left, top, back + 0.005), COOL);
    // What one can buy: one kind next to the other, two of each.
    const KINDS: [Rgb; 6] = [CYAN, AMBER, 0x5C50A8, 0x2F9E78, 0xFF8A3C, 0xE84A5F];
    for row in 0..2 {
        let shelf = low + 0.03 + row as f32 * 0.38;
        for i in 0..6 {
            let (x, paint) = (-0.385 + i as f32 * 0.154, any(&KINDS, rand(seed, row * 6 + i / 2)));
            let z = 0.24;
            if row == 1 {
                // Bottles, with a label and a cap.
                m.column(v(x, shelf, z), 0.17, (0.05, 0.05), 6, paint);
                m.column(v(x, shelf + 0.17, z), 0.07, (0.05, 0.02), 6, paint);
                m.column(v(x, shelf + 0.24, z), 0.03, (0.025, 0.025), 6, 0xF6EBD9);
                m.column(v(x, shelf + 0.06, z), 0.06, (0.053, 0.053), 6, 0xF6EBD9);
            } else {
                m.column(v(x, shelf, z), 0.19, (0.052, 0.052), 6, paint);
                m.column(v(x, shelf + 0.075, z), 0.045, (0.055, 0.055), 6, 0xF6EBD9);
            }
            // The button for it.
            m.cube(v(x, shelf - 0.035, front - 0.005), v(0.07, 0.03, 0.03), if rand(seed, 40 + row * 6 + i) < 0.2 { 0xE84A5F } else { 0x9FF0B0 });
        }
    }
    // The sign: a drop and two waves on a bright band.
    m.quad(v(left, 1.70, front + 0.004), v(right, 1.70, front + 0.004), v(right, 1.86, front + 0.004), v(left, 1.86, front + 0.004), 0xF6EBD9);
    m.surface(Surface::Lit);
    m.disc(v(-0.36, 1.78, front + 0.008), 0.055, color);
    for (x, wide) in [(-0.13, 0.26), (0.2, 0.3)] {
        m.cube(v(x, 1.78, front + 0.008), v(wide, 0.05, 0.01), dark);
    }
    // The boards that the rows stand on, and the frame of the glass.
    for row in 0..2 {
        m.cube(v(0.0, low - 0.005 + row as f32 * 0.38, (front + back) / 2.0), v(right - left, 0.07, front - back - 0.02), 0xD8DCEB);
    }
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * 0.475, (low + top) / 2.0, front), v(0.03, top - low, 0.03), 0xD8DCEB);
    }
    m.cube(v(0.0, top, front), v(0.98, 0.03, 0.03), 0xD8DCEB);
    // Where the money goes in, the change, and the flap that things fall behind.
    m.cube(v(0.36, 0.66, front + 0.01), v(0.24, 0.30, 0.03), 0xB9BED2);
    m.cube(v(0.36, 0.74, front + 0.03), v(0.12, 0.02, 0.02), DARK);
    m.cube(v(0.42, 0.62, front + 0.03), v(0.04, 0.08, 0.02), DARK);
    m.cube(v(0.31, 0.56, front + 0.03), v(0.09, 0.06, 0.02), DARK);
    m.cube(v(-0.1, 0.38, front + 0.005), v(0.72, 0.26, 0.03), 0xB9BED2);
    m.cube(v(-0.1, 0.37, front + 0.02), v(0.64, 0.18, 0.02), DARK);
    m.cube(v(-0.1, 0.44, front + 0.03), v(0.64, 0.03, 0.03), dark);
}

pub fn street_lamp(m: &mut Shape, color: Rgb) {
    m.rod(v(0.0, -0.2, 0.0), v(0.0, 7.6, 0.0), 0.10, 6, 0x6B6A96);
    m.rod(v(0.0, 7.6, 0.0), v(0.0, 8.0, 3.2), 0.07, 5, 0x6B6A96);
    m.cube(v(0.0, 8.0, 3.2), v(0.4, 0.16, 1.3), 0x6B6A96);
    m.glowing().cube(v(0.0, 7.88, 3.2), v(0.34, 0.1, 1.2), color).surface(Surface::Lit);
}

fn city(plot: &mut Plot) {
    // Pavement on both sides, up to the houses.
    let mut n = 0;
    let mut s = FROM;
    while s < RAMP.0 {
        let crossing = CROSSINGS.iter().any(|c| (s + 2.5 - c).abs() < 8.0);
        for side in [-1.0, 1.0] {
            plot.at(s).surface(Surface::Wet);
            let (a, b): (f32, f32) = (side * 13.6, side * 24.0);
            let y = if crossing { 0.02 } else { 0.15 };
            let color = if crossing { ASPHALT[0] } else { PAVING[n % 2] };
            plot.strip((a.min(b), a.max(b)), (y, y), (s, s + 5.0), color);
            plot.at(s).surface(Surface::Lit);
            if !crossing {
                plot.beam((side * 13.7 - 0.12, side * 13.7 + 0.12), (-0.1, 0.17), (s, s + 5.0), CONCRETE[2]);
            }
        }
        s += 5.0;
        n += 1;
    }
    let mut taken = Vec::new();
    for c in CROSSINGS {
        taken.push(Lot::beside(0.0, c, 260.0, 15.0));
        crossing(plot, c);
    }
    taken.push(Lot::beside(0.0, RAILWAY, 420.0, 12.0));
    // The middle of the spiral belongs to the tower.
    taken.push(Lot { middle: center().xz(), along: Vec2::X, half: Vec2::splat(44.0) });
    // Houses: the first row along the street, then ever taller ones behind.
    n = 0;
    for (row, front) in [19.4, 42.0, 68.0, 102.0, 145.0, 200.0].into_iter().enumerate() {
        for side in [-1.0, 1.0] {
            let mut s = FROM + 6.0;
            while s < RAMP.1 - 40.0 {
                n += 1;
                let r = |k: i32| rand(n as i32 + 3000, k);
                let grow = 1.0 + row as f32 * 0.28;
                let (w, d) = ((8.5 + r(1) * 7.0) * grow, (11.0 + r(2) * 6.0) * grow);
                let gap = if r(5) < 0.2 { 4.0 } else { 0.6 };
                let on_ground = s < RAMP.0 - 25.0;
                let front = if on_ground || row > 0 { front } else { 24.0 };
                let x = side * (front + d / 2.0);
                let lot = Lot::beside(x, s + w / 2.0, d, w);
                let height = land(lot.middle).0;
                if height.abs() < 1.5 && lot.room() > 17.5 && !taken.iter().any(|t| t.overlaps(&lot)) {
                    let floors = match row {
                        0 => 2 + (r(3) * r(3) * 9.0) as i32,
                        1 => 4 + (r(3) * 9.0) as i32,
                        _ => 6 + (r(3) * r(4) * (12.0 + row as f32 * 6.0)) as i32,
                    };
                    let mid = s + w / 2.0;
                    let street = (row == 0 && on_ground).then_some(side);
                    let mut it = Shape::new();
                    building(&mut it, (w, d, floors), n as i32, street);
                    plot.put(&it, side * front, height - ROAD.elevation(mid) + 0.1, mid, inward(side));
                    if street.is_some() && n % 2 == 0 {
                        plot.lamp(side * front, 6.0, mid, any(&NEON, rand(n as i32, 16)), 0.8, 0.0);
                    }
                    taken.push(lot);
                }
                s += w + gap;
            }
        }
    }
    // Lamps, machines and small things on the pavement.
    let mut lamp = Shape::new();
    street_lamp(&mut lamp, COOL);
    n = 0;
    s = FROM + 15.0;
    while s < RAMP.0 {
        let side = if n % 2 == 0 { -1.0 } else { 1.0 };
        if CROSSINGS.iter().all(|c| (s - c).abs() > 9.0) && (s - RAILWAY).abs() > 8.0 {
            plot.put(&lamp, side * 14.6, 0.15, s, inward(side));
            plot.lamp(side * 11.4, 8.0, s, COOL, 0.7, 11.0);
        }
        let r = |k: i32| rand(n as i32 + 700, k);
        let spot = s + 9.0 + r(1) * 6.0;
        if CROSSINGS.iter().all(|c| (spot - c).abs() > 11.0) {
            for k in 0..(1 + (r(2) * 3.0) as i32) {
                let mut it = Shape::new();
                vending_machine(&mut it, any(&[0x4E8CFF, PAINT, 0x2F9E78, 0xFFB638], r(3 + k)), n as i32 * 4 + k);
                plot.put(&it, side * 18.3, 0.15, spot + k as f32 * 1.25, inward(side));
            }
            plot.lamp(side * 17.6, 1.3, spot, COOL, 0.5, 4.0);
        }
        s += 22.0;
        n += 1;
    }
    railway(plot);
}

/// A side street with zebra stripes on all sides, and signals over it.
fn crossing(plot: &mut Plot, s: f32) {
    plot.at(s).surface(Surface::Wet);
    for i in 0..14 {
        let x = -11.0 + i as f32 * 1.7;
        for from in [s - 7.6, s + 4.4] {
            plot.strip((x - 0.45, x + 0.45), (0.02, 0.02), (from, from + 3.2), PAINT);
        }
    }
    for side in [-1.0, 1.0] {
        let (mut a, b) = (24.0, 128.0);
        while a < b {
            let p = |x: f32, s: f32| at(ROAD, side * x, 0.03, s);
            if far_from_road(p(a + 13.0, s).xz()) > a - 2.0 {
                let q = [p(a, s - 7.0), p(a + 13.0, s - 7.0), p(a + 13.0, s + 7.0), p(a, s + 7.0)];
                let m = plot.at(s);
                if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], ASPHALT[1]) } else { m.quad(q[3], q[2], q[1], q[0], ASPHALT[1]) };
            }
            a += 13.0;
        }
        for i in 0..7 {
            let from = s - 5.4 + i as f32 * 1.7;
            let (a, b): (f32, f32) = (side * 15.0, side * 18.4);
            plot.strip((a.min(b), a.max(b)), (0.035, 0.035), (from, from + 0.9), PAINT);
        }
    }
    plot.at(s).surface(Surface::Lit);
    // Signals on long arms, high above the traffic. They are green for the player.
    for side in [-1.0, 1.0] {
        let mut it = Shape::new();
        it.rod(v(0.0, -0.1, 0.0), v(0.0, 7.4, 0.0), 0.14, 7, 0x6B6A96);
        it.rod(v(0.0, 7.0, 0.0), v(-side * 7.5, 7.0, 0.0), 0.09, 6, 0x6B6A96);
        it.cube(v(-side * 6.4, 7.0, 0.1), v(2.3, 0.8, 0.4), DARK);
        for i in 0..3 {
            let c = v(-side * 6.4 + (i as f32 - 1.0) * 0.7, 7.0, 0.32);
            if i == 0 { it.glowing() } else { it.surface(Surface::Lit) };
            it.disc(c, 0.27, if i == 0 { 0x4FF0C0 } else { 0x4A4470 });
        }
        it.surface(Surface::Lit);
        plot.put(&it, side * 14.4, 0.0, s + 8.8, 0.0);
        plot.lamp(side * 8.0, 7.0, s + 8.8, 0x4FF0C0, 0.4, 0.0);
    }
}

/// The line across the street, on legs. Its train is in `liven`.
fn railway(plot: &mut Plot) {
    let mut it = Shape::new();
    it.cube(v(0.0, 9.6, 0.0), v(400.0, 1.2, 8.4), CONCRETE[1]);
    for z in [-4.1, 4.1] {
        it.cube(v(0.0, 10.6, z), v(400.0, 1.1, 0.25), CONCRETE[0]);
        it.glowing().cube(v(0.0, 9.3, z * 1.03), v(32.0, 0.14, 0.12), CYAN).surface(Surface::Lit);
    }
    let mut x = 16.6;
    while x < 200.0 {
        for side in [-1.0, 1.0] {
            if far_from_road(at(ROAD, side * x, 0.0, RAILWAY).xz()) > 15.5 {
                it.cube(v(side * x, 4.4, 0.0), v(1.5, 9.4, 5.0), CONCRETE[2]);
            }
        }
        x += 26.0;
    }
    // The name of the station, on a board like those of every station here.
    let c = v(0.0, 11.0, 4.6);
    signs::board(&mut it, c, (13.0, 2.7), Corner::Round(0.2), (0.3, 0.1), 0x6B6A96, 0xF4E8CC);
    it.glowing();
    signs::sheet(&mut it, c + Vec3::Z * 0.015, (12.8, 2.5), Corner::Round(0.12), 0xF4E8CC);
    it.cube(c + v(0.0, -0.72, 0.03), v(12.8, 0.42, 0.04), CYAN).cube(c + v(0.0, -0.72, 0.04), v(0.7, 0.42, 0.06), AMBER);
    signs::write(&mut it, Face::Road, "KAZEMACHI", c + v(-0.9, 0.36, 0.03), 2.6, 8.6, DARK);
    let mut sign = Shape::new();
    sign.glowing();
    kana(&mut sign, "山", 1.1, false, DARK);
    it.add(&sign, Transform::from_translation(c + v(4.9, 0.36, 0.03)));
    it.surface(Surface::Lit);
    plot.put(&it, 0.0, 0.0, RAILWAY, 0.0);
}

// ------------------------------------------------------------------------ The spiral

/// The middle of the circle the ramp goes round, on the ground.
fn center() -> Vec3 {
    let (a, b) = (at(ROAD, 0.0, 0.0, 860.0), at(ROAD, 0.0, 0.0, 1050.0));
    let (p, q) = (facing(ROAD, 860.0, 0.0) * Vec3::X, facing(ROAD, 1050.0, 0.0) * Vec3::X);
    // Both lines across the road meet there.
    let (a, b, p, q) = (a.xz(), b.xz(), p.xz(), q.xz());
    let t = (b - a).perp_dot(q) / p.perp_dot(q);
    (a + p * t).extend(0.0).xzy()
}

fn ramp(plot: &mut Plot) {
    let mut n = 0;
    let mut s = RAMP.0;
    while s < RAMP.1 {
        // The slab: its underside is what one sees from the deck below.
        let next = s + 5.0;
        let high = ROAD.elevation(s) - land(at(ROAD, 0.0, 0.0, s).xz()).0;
        let deep = if high < 4.5 { -high - 1.0 } else { -1.0 };
        let color = CONCRETE[n % 3];
        plot.strip((13.8, -13.8), (deep.max(-1.0), deep.max(-1.0)), (s, next), 0x5C5A88);
        for side in [-1.0, 1.0] {
            let x = side * 13.8;
            let y = if side > 0.0 { (0.0, deep) } else { (deep, 0.0) };
            plot.strip((x, x), y, (s, next), color);
        }
        // Ribs with lights between them, over the lower deck.
        if n % 2 == 0 && high > 5.0 {
            let mut rib = Shape::new();
            rib.cube(v(0.0, -1.15, 0.0), v(26.0, 0.4, 0.7), CONCRETE[0]);
            if n % 4 == 0 {
                rib.glowing();
                for x in [-7.4, 7.4] {
                    rib.cube(v(x, -1.42, 0.0), v(5.0, 0.12, 0.3), if s < 1250.0 { CYAN } else { WARM });
                }
                rib.surface(Surface::Lit);
            }
            plot.put(&rib, 0.0, 0.0, s, 0.0);
        }
        s = next;
        n += 1;
    }
    // Columns on both sides, wherever they do not stand on a road below.
    s = RAMP.0 + 40.0;
    while s < RAMP.1 {
        for side in [-1.0, 1.0] {
            let p = at(ROAD, side * 15.0, 0.0, s);
            let foot = land(p.xz()).0;
            if p.y - foot > 5.0 && far_from_road(p.xz()) > 14.6 {
                let m = plot.at(s);
                m.column(p.with_y(foot - 1.0), p.y - foot + 0.2, (0.95, 0.8), 10, CONCRETE[2]);
                m.glowing().column(p.with_y(foot + 2.6), 0.18, (0.98, 0.98), 10, CYAN).surface(Surface::Lit);
                let inside = at(ROAD, side * 13.0, -0.9, s);
                m.surface(Surface::Lit).rod(p - Vec3::Y * 0.9, inside, 0.45, 6, CONCRETE[2]);
            }
        }
        s += 24.0;
    }
    // Light on the deck: from the ribs above on the way in, from lamps up on top.
    let mut lamp = Shape::new();
    street_lamp(&mut lamp, WARM);
    s = RAMP.0 + 10.0;
    n = 0;
    while s < RAMP.1 {
        let side = if n % 2 == 0 { 1.0 } else { -1.0 };
        if ROAD.ceiling(s).is_some() {
            plot.lamp(side * 7.4, 9.0, s, CYAN, 0.9, 10.0);
        } else {
            plot.put(&lamp, side * 13.75, 0.6, s, inward(side));
            plot.lamp(side * 10.6, 8.5, s, WARM, 0.7, 11.0);
        }
        s += 20.0;
        n += 1;
    }
    tower(plot);
    // Signs over the way in and the way out.
    for (s, text, word, color) in [(655.0, "SPIRAL", "山", CYAN), (1492.0, "MOUNTAIN ROAD", "出口", AMBER)] {
        let mut it = Shape::new();
        for x in [-14.6, 14.6] {
            it.rod(v(x, -1.0, 0.0), v(x, 8.6, 0.0), 0.22, 8, 0x6B6A96);
        }
        it.cube(v(0.0, 8.5, 0.0), v(29.6, 0.3, 0.3), 0x6B6A96);
        let c = v(0.0, 7.4, 0.3);
        signs::board(&mut it, c, (14.0, 2.7), Corner::Round(0.4), (0.3, 0.0), PAINT, 0x1E3C5C);
        it.glowing();
        signs::rim(&mut it, c + Vec3::Z * 0.02, (14.0, 2.7), Corner::Round(0.4), 0.12, 0.07, PAINT);
        signs::write(&mut it, Face::Road, text, c + v(0.6, 0.0, 0.03), 2.8, 7.2, PAINT);
        signs::icon(&mut it, if text == "SPIRAL" { Icon::Spiral } else { Icon::Mountain }, c + v(5.5, 0.0, 0.03), 1.8, (color, 0x1E3C5C));
        let mut sign = Shape::new();
        sign.glowing();
        kana(&mut sign, word, 1.25, false, color);
        it.add(&sign, Transform::from_xyz(-5.1, 7.4, 0.33));
        it.surface(Surface::Lit);
        plot.put(&it, 0.0, 0.0, s, 0.0);
    }
}

/// One of the cars in the tower, nose to the right: hatchback, sedan, coupe, pickup or van. They are seen from the side
/// and from far below, so what counts is their outline, their windows and their wheels.
fn bay_car(m: &mut Shape, kind: usize, paint: Rgb) {
    // Along the car and up: the body, and what is on it. The windows are between the pillars.
    type Line = &'static [(f32, f32)];
    let (body, roof, pillars): (Line, Line, &[f32]) = [
        (&[(-1.85, 0.62), (-1.80, 0.98), (0.75, 0.94), (1.70, 0.80), (1.85, 0.55)][..], &[(-1.72, 0.96), (-1.45, 1.46), (0.05, 1.50), (0.85, 0.94)][..], &[-0.62][..]),
        (&[(-2.15, 0.60), (-2.10, 0.92), (0.90, 0.92), (2.00, 0.78), (2.15, 0.52)], &[(-1.55, 0.92), (-0.95, 1.40), (0.30, 1.42), (1.05, 0.92)], &[-0.25]),
        (&[(-2.10, 0.62), (-2.05, 0.90), (0.60, 0.84), (1.95, 0.70), (2.15, 0.48)], &[(-1.75, 0.89), (-0.75, 1.24), (-0.05, 1.25), (0.85, 0.83)], &[-0.70]),
        (&[(-2.30, 0.62), (-2.30, 1.02), (0.95, 1.02), (2.10, 0.94), (2.25, 0.55)], &[(-0.55, 1.02), (-0.45, 1.62), (0.55, 1.62), (1.10, 1.02)], &[]),
        (&[(-2.10, 0.55), (-2.10, 1.05), (1.45, 1.05), (2.00, 0.85), (2.10, 0.50)], &[(-2.08, 1.05), (-2.00, 1.86), (0.95, 1.88), (1.60, 1.05)], &[-1.05, 0.10]),
    ][kind.min(4)];
    let up = |line: Line, x: f32| {
        let at = line.windows(2).find(|w| x <= w[1].0).unwrap_or(&line[line.len() - 2..]);
        let (a, b) = (at[0], at[1]);
        a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0).max(1e-3)).clamp(0.0, 1.0)
    };
    // Whatever is under such a line, this wide.
    let fill = |m: &mut Shape, line: Line, low: f32, half: f32| {
        for w in line.windows(2) {
            let ((ax, ay), (bx, by)) = (w[0], w[1]);
            if bx - ax > 1e-3 {
                m.quad(v(ax, low, half), v(bx, low, half), v(bx, by, half), v(ax, ay, half), paint);
                m.quad(v(bx, low, -half), v(ax, low, -half), v(ax, ay, -half), v(bx, by, -half), paint);
            }
            m.quad(v(ax, ay, half), v(bx, by, half), v(bx, by, -half), v(ax, ay, -half), paint);
        }
        let (a, b) = (line[0], line[line.len() - 1]);
        m.quad(v(a.0, low, -half), v(a.0, low, half), v(a.0, a.1, half), v(a.0, a.1, -half), paint);
        m.quad(v(b.0, low, half), v(b.0, low, -half), v(b.0, b.1, -half), v(b.0, b.1, half), paint);
    };
    m.surface(Surface::Paint);
    fill(m, body, 0.34, 0.72);
    fill(m, roof, 0.8, 0.62);
    m.surface(Surface::Lit);
    let (from, to) = (roof[0].0, roof[roof.len() - 1].0);
    let (tail, nose) = (body[0].0, body[body.len() - 1].0);
    let sill = up(body, (from + to) / 2.0) + 0.05;
    let mut cuts = vec![from + 0.16];
    cuts.extend(pillars);
    cuts.push(to - 0.12);
    for side in [-1.0f32, 1.0] {
        let z = side * 0.63;
        for pair in cuts.windows(2) {
            let (a, b) = (pair[0] + 0.04, pair[1] - 0.04);
            // Cut where the roof bends, so that the glass follows it.
            let mut stops = vec![a];
            stops.extend(roof.iter().map(|p| p.0).filter(|x| *x > a + 0.02 && *x < b - 0.02));
            stops.push(b);
            for w in stops.windows(2) {
                let top = |x: f32| (up(roof, x) - 0.09).max(sill);
                let (p, q) = (v(w[0], sill, z), v(w[1], sill, z));
                let (r, t) = (v(w[1], top(w[1]), z), v(w[0], top(w[0]), z));
                if side > 0.0 { m.quad(p, q, r, t, GLASS) } else { m.quad(q, p, t, r, GLASS) };
            }
        }
        // A line along the doors, a handle, and wheels in dark arches.
        m.cube(v((tail + nose) / 2.0, 0.40, side * 0.725), v((nose - tail) * 0.94, 0.10, 0.02), DARK);
        m.cube(v(pillars.first().copied().unwrap_or(-0.35) + 0.22, sill - 0.14, side * 0.73), v(0.2, 0.04, 0.02), CHROME);
        for x in [tail + 0.78, nose - 0.78] {
            let turned = if side > 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(PI) };
            let mut wheel = Shape::new();
            wheel.disc(v(0.0, 0.0, 0.725), 0.43, 0x1C1830).disc(v(0.0, -0.02, 0.735), 0.34, DARK).disc(v(0.0, -0.02, 0.745), 0.19, CHROME);
            m.add(&wheel, Transform::from_xyz(x, 0.36, 0.0).with_rotation(turned));
        }
        m.cube(v(nose - 0.06, 0.62, side * 0.52), v(0.16, 0.14, 0.42), 0xFFF3D0);
        m.cube(v(tail + 0.05, 0.76, side * 0.54), v(0.14, 0.16, 0.38), 0xD8384C);
    }
    for x in [tail - 0.03, nose + 0.03] {
        m.cube(v(x, 0.44, 0.0), v(0.14, 0.14, 1.4), CHROME);
    }
    if kind == 3 {
        // What the bed of a pickup looks like from outside: dark.
        m.cube(v(-1.42, 1.03, 0.0), v(1.6, 0.02, 1.2), DARK);
    }
}

/// A tower of parked cars in lit boxes, with the biggest golf ball in the world on top.
fn tower(plot: &mut Plot) {
    const SIDES: usize = 10;
    const FLOORS: usize = 15;
    let (inner, tall) = (13.0_f32, 4.2_f32);
    let mut m = Shape::new();
    m.column(v(0.0, -1.0, 0.0), 3.0, (30.0, 30.0), 30, PAVING[0]);
    m.column(v(0.0, 0.0, 0.0), FLOORS as f32 * tall + 6.0, (inner - 1.6, inner - 1.6), SIDES, 0x2A2658);
    let wide = 2.0 * inner * (PI / SIDES as f32).tan();
    for floor in 0..FLOORS {
        let y = 5.0 + floor as f32 * tall;
        for i in 0..SIDES {
            let r = |k: i32| rand((floor * SIDES + i) as i32, k + 300);
            let mut bay = Shape::new();
            bay.cube(v(0.0, -0.15, -0.6), v(wide, 0.35, 2.6), CONCRETE[1]);
            let glow = if (floor + i) % 5 == 0 { AMBER } else if r(1) < 0.7 { WARM } else { COOL };
            bay.glowing();
            bay.quad(v(-wide / 2.0 + 0.3, 0.1, -1.4), v(wide / 2.0 - 0.3, 0.1, -1.4), v(wide / 2.0 - 0.3, 3.4, -1.4), v(-wide / 2.0 + 0.3, 3.4, -1.4), glow);
            bay.surface(Surface::Lit);
            if r(2) < 0.75 {
                // Somebody's car, seen from the side.
                let paint = any(&[0x3F6FC0, 0xEFE6D8, 0x2F9E78, 0xE8A23A, 0x5C50A8, 0x3A3560], r(3));
                let mut car = Shape::new();
                bay_car(&mut car, (r(4) * 5.0) as usize, paint);
                // Some of them backed in, so to speak.
                let way = if r(5) < 0.5 { 1.0 } else { -1.0 };
                let turned = if way > 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(PI) };
                bay.add(&car, Transform::from_xyz((r(6) - 0.5) * 0.7, 0.03, -0.6).with_rotation(turned));
            }
            let turn = Quat::from_rotation_y((i as f32 + 0.5) / SIDES as f32 * TAU);
            m.add(&bay, Transform::from_translation(turn * v(0.0, y, inner) ).with_rotation(turn));
            let post = Quat::from_rotation_y(i as f32 / SIDES as f32 * TAU) * v(0.0, y - 0.2, inner + 1.1);
            m.rod(post, post + Vec3::Y * tall, 0.22, 5, CONCRETE[2]);
        }
    }
    let top = 5.0 + FLOORS as f32 * tall;
    m.column(v(0.0, top - 0.3, 0.0), 1.0, (inner + 1.8, inner + 1.2), 20, CONCRETE[0]);
    m.lathe(v(0.0, top + 0.6, 0.0), &[(5.0, 0.0), (2.0, 1.2), (1.6, 3.4), (4.0, 5.2)], 16, |_| 0x3A3570);
    m.glowing();
    for y in [top + 0.5, top - 4.2 * 5.0 - 0.1, top - 4.2 * 10.0 - 0.1] {
        for i in 0..40 {
            let p = |i: i32| Quat::from_rotation_y(i as f32 / 40.0 * TAU) * v(0.0, y, inner + 1.9);
            m.rod(p(i), p(i + 1), 0.16, 4, CYAN);
        }
    }
    // The ball: dimples are a shade darker, so it reads as one from far off.
    let (c, big) = (v(0.0, top + 13.4, 0.0), 9.0);
    m.sphere(c, Vec3::splat(big), (20, 32), |_, _| 0xFFF3D6);
    for ring in 1..11 {
        let up = ring as f32 / 11.0 * PI;
        let count = (up.sin() * 20.0).round().max(1.0) as i32;
        for i in 0..count {
            let around = (i as f32 + 0.5 * (ring % 2) as f32) / count as f32 * TAU;
            let way = v(up.sin() * around.cos(), up.cos(), up.sin() * around.sin());
            let mut dimple = Shape::new();
            dimple.glowing().disc(Vec3::ZERO, 0.72, 0xDCC9B4);
            let turn = Quat::from_rotation_arc(Vec3::Z, way);
            m.add(&dimple, Transform::from_translation(c + way * (big + 0.03)).with_rotation(turn));
        }
    }
    let mut words = Shape::new();
    words.glowing();
    for i in 0..6 {
        let turn = Quat::from_rotation_y(i as f32 / 6.0 * TAU);
        let mut word = Shape::new();
        word.glowing();
        kana(&mut word, "ゴルフ", 2.2, false, AMBER);
        words.add(&word, Transform::from_translation(turn * v(0.0, top + 2.4, inner + 0.8)).with_rotation(turn));
    }
    m.add(&words, Transform::default());
    let place = center();
    plot.at(1010.0).add(&m, Transform::from_translation(place));
}

// ---------------------------------------------------------------------- The mountain

fn cedar(m: &mut Shape, size: f32, seed: i32, behind: bool) {
    m.surface(Surface::Lit).column(v(0.0, -1.5, 0.0), 4.0 * size, (0.3 * size, 0.2 * size), 5, TRUNK);
    m.surface(Surface::Leaves);
    let color = any(&CEDAR[usize::from(behind)], rand(seed, 1));
    for i in 0..4 {
        let t = i as f32 / 4.0;
        let wide = (2.5 - 1.7 * t) * (0.9 + 0.25 * rand(seed, i + 2));
        m.column(v(0.0, (1.6 + t * 9.5) * size, 0.0), 4.6 * size, (wide * size, 0.0), 7, color);
    }
    m.surface(Surface::Lit);
}

fn maple(m: &mut Shape, size: f32, seed: i32) {
    let r = |i: i32| rand(seed, i);
    m.surface(Surface::Lit);
    let fork = v(r(1) - 0.5, 2.4, r(2) - 0.5) * size;
    m.rod(v(0.0, -1.2, 0.0), fork, 0.2 * size, 6, TRUNK);
    m.surface(Surface::Leaves);
    for i in 0..4 {
        let way = Quat::from_rotation_y(i as f32 * 1.9 + r(3) * 3.0) * Vec3::X;
        let c = fork + (way * 1.3 + Vec3::Y * (1.0 + 0.7 * r(10 + i))) * size;
        m.surface(Surface::Lit).rod(fork, c, 0.09 * size, 4, TRUNK);
        m.surface(Surface::Leaves).blob(c, v(1.55, 1.3, 1.55) * size, 0.42, seed * 5 + i, any(&MAPLE, r(20 + i)));
    }
    m.surface(Surface::Lit);
}

/// Five roofs, one over the other, with the lights on.
fn pagoda(m: &mut Shape) {
    m.cube(v(0.0, -3.0, 0.0), v(12.0, 8.0, 12.0), CONCRETE[0]);
    for i in 0..5 {
        let (y, w) = (1.0 + i as f32 * 4.4, 3.6 - i as f32 * 0.42);
        m.cube(v(0.0, y + 1.5, 0.0), v(w * 2.0, 3.2, w * 2.0), TIMBER);
        for side in 0..4 {
            let turn = Quat::from_rotation_y(side as f32 * PI / 2.0);
            let mut wall = Shape::new();
            wall.glowing();
            for k in -1..=1 {
                wall.cube(v(k as f32 * w * 0.6, y + 1.4, w + 0.02), v(w * 0.42, 1.9, 0.08), WARM);
            }
            m.add(&wall, Transform::from_rotation(turn));
        }
        let (out, top) = (w + 2.2, w * 0.72);
        m.block((y + 2.9, y + 3.25), (out, -out, out), (out + 0.25, -out - 0.25, out + 0.25), 0xC98040);
        m.block((y + 3.25, y + 4.7), (out + 0.25, -out - 0.25, out + 0.25), (top, -top, top), 0x3C4674);
    }
    m.rod(v(0.0, 22.0, 0.0), v(0.0, 29.0, 0.0), 0.16, 6, AMBER);
    for i in 0..5 {
        m.column(v(0.0, 24.0 + i as f32 * 0.9, 0.0), 0.25, (0.6, 0.6), 8, AMBER);
    }
}

fn mountain(plot: &mut Plot) {
    // The strip along the road: a wall where the hill is cut, a slope where it falls away.
    let columns = [HALF_ROAD + 0.6, 15.6, 16.0, 16.7, 18.5, 22.0, 26.0, VERGE, VERGE + 1.5];
    let mut s = RAMP.1 - 5.0;
    let mut n = 0;
    while s < TO {
        let next = s + 5.0;
        for side in [-1.0, 1.0] {
            let ends = [shoulder(side, s), shoulder(side, next)];
            for (k, x) in columns.windows(2).enumerate() {
                let p = |x: f32, i: usize| {
                    let y = if x > VERGE { ends[i] - 5.0 } else { verge(x, ends[i]) };
                    at(ROAD, side * x, y, [s, next][i])
                };
                let high = verge(16.0, ends[0]).min(verge(16.0, ends[1]));
                let color = match k {
                    0 | 3.. if night::littered(s) && rand(n as i32, k as i32 + side as i32) < 0.7 => any(&[0xA8482E, 0xC9622C, 0x8E3B34], rand(n as i32, k as i32 + 60)),
                    0 => PAVING[n % 2],
                    1 => WALL,
                    2 if high > 0.4 => CAP,
                    _ => EARTH[(rand(n as i32 / 2, k as i32) * 3.0) as usize % 3],
                };
                let q = [p(x[0], 0), p(x[1], 0), p(x[1], 1), p(x[0], 1)];
                let m = plot.at(s);
                if side < 0.0 {
                    m.quad(q[1], q[0], q[3], q[2], color);
                } else {
                    m.quad(q[0], q[1], q[2], q[3], color);
                }
                // On the outside of a bend one line of light runs under the top of the wall, and what it falls on has its color.
                let Some(light) = night::light(side, s + 2.5).filter(|_| k == 1 && high >= LOW) else { continue };
                m.glowing();
                for (low, top, out, color) in [(0.62, 1.0, 0.03, signs::fade(WALL, light, 0.18)), (0.85, 0.91, 0.07, light)] {
                    let p = |t: f32, i: usize| at(ROAD, side * (15.6 + 0.4 * t - out), verge(16.0, ends[i]) * t, [s, next][i]);
                    let q = [p(low, 0), p(top, 0), p(top, 1), p(low, 1)];
                    if side < 0.0 { m.quad(q[1], q[0], q[3], q[2], color) } else { m.quad(q[0], q[1], q[2], q[3], color) };
                }
                m.surface(Surface::Lit);
            }
        }
        s = next;
        n += 1;
    }
    // The land beyond, on a grid. It dives under the strips.
    let (low, high) = ROUTE.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), r| (l.min(r.0), h.max(r.0)));
    let (low, high) = (low - Vec2::splat(330.0), high + Vec2::splat(330.0));
    const CELL: f32 = 16.0;
    let count = ((high - low) / CELL).ceil().as_ivec2();
    // In the city the land is flat and stays. Where the road down comes past the same height it has to dive all the same,
    // or it lies on the road.
    let level = at(ROAD, 0.0, 0.0, 1995.0).xz();
    let points: Vec<Vec3> = (0..=count.y)
        .flat_map(|j| (0..=count.x).map(move |i| (i, j)))
        .map(|(i, j)| {
            let p = low + Vec2::new(i as f32, j as f32) * CELL;
            let (h, d) = land(p);
            v(p.x, h - 0.1 - 6.0 * (1.0 - smooth(18.0, VERGE + 4.0, d)) * smooth(2.0, 6.0, h.abs()).max(1.0 - smooth(100.0, 140.0, p.distance(level))), p.y)
        })
        .collect();
    for j in 0..count.y {
        for i in 0..count.x {
            let p = |i: i32, j: i32| points[(j * (count.x + 1) + i) as usize];
            let q = [p(i, j + 1), p(i + 1, j + 1), p(i + 1, j), p(i, j)];
            let middle = (q[0] + q[2]) / 2.0;
            let near = ROUTE.iter().min_by(|a, b| a.0.distance_squared(middle.xz()).total_cmp(&b.0.distance_squared(middle.xz())));
            let s = near.map_or(0.0, |r| r.3);
            let flat = q.iter().all(|p| p.y.abs() < 0.6);
            // By height, so that the hills have layers instead of a pattern of squares.
            let band = ((middle.y + 90.0 + 7.0 * noise(middle.xz() / 60.0)) / 11.0) as usize;
            let color = if flat { PAVING[1] } else { EARTH[[0, 1, 2, 1][band % 4]] };
            plot.at(s).quad(q[0], q[1], q[2], q[3], color);
        }
    }
    // Trees, up to where the haze takes them.
    for i in 0..1450 {
        let r = |k: i32| rand(i + 5000, k);
        let s = mix(PASS.0 - 40.0, TO - 5.0, r(1));
        let side = if r(2) < 0.5 { -1.0 } else { 1.0 };
        let by_road = i % 6 == 0;
        let x = side * if by_road { 19.0 + r(3) * 7.0 } else { 26.0 + r(3).powi(2) * 170.0 };
        let village = s > PASS.1 + 10.0 && x.abs() < 62.0;
        // Where the land falls away one can look out over it.
        let drop = shoulder(side, s) < -2.5 && x.abs() < 60.0 && r(7) < 0.75;
        let p = at(ROAD, x, 0.0, s);
        if village || drop || pass::taken(x, s) || far_from_road(p.xz()) < x.abs().min(40.0) - 1.5 || s < RAMP.1 && x.abs() < 60.0 {
            continue;
        }
        let mut tree = Shape::new();
        if by_road && r(4) < 0.62 && night::red_leaves(s) {
            maple(&mut tree, 0.9 + r(5) * 0.6, i);
        } else {
            cedar(&mut tree, 0.9 + r(5) * 0.8, i, x.abs() > 60.0);
        }
        plot.put(&tree, x, ground_at(x, s), s, r(6) * TAU);
    }
    // Lamps on the outside, the color of old streetlights.
    let mut lamp = Shape::new();
    street_lamp(&mut lamp, AMBER);
    s = RAMP.1 + 15.0;
    n = 0;
    while s < PASS.1 {
        let bend = ROAD.curvature(s);
        let side = if bend.abs() > 0.002 { -bend.signum() } else if n % 2 == 0 { -1.0 } else { 1.0 };
        if !night::has_own_lamps(s) {
            plot.put(&lamp, side * 14.7, 0.0, s, inward(side));
            plot.lamp(side * 11.5, 8.0, s, AMBER, 0.7, 13.0);
        }
        s += 27.0;
        n += 1;
    }
    // A sign for those who look, in a frame of old beams with a little roof, as it is the country.
    let mut it = Shape::new();
    for x in [-3.4, 3.4] {
        it.rod(v(x, -6.0, 0.0), v(x, 3.4, 0.0), 0.12, 6, TIMBER);
    }
    for y in [2.0, 4.95] {
        it.cube(v(0.0, y, 0.0), v(10.4, 0.24, 0.5), TIMBER);
    }
    it.block((5.07, 5.5), (5.6, -0.7, 0.8), (5.2, -0.05, 0.1), 0x3E3A62);
    signs::night(&mut it, v(0.0, 3.47, 0.3), (9.8, 2.6), Icon::Moon, ("SLIDE KINDLY", ""), (AMBER, CYAN));
    it.surface(Surface::Lit);
    plot.put(&it, 18.6, ground_at(15.0, 1500.0).max(0.0) + 1.6, 1500.0, -0.3);
}

// ------------------------------------------------------------------------ The valley

/// A paper lantern, hanging from its place.
fn lantern(m: &mut Shape, p: Vec3, size: f32, color: Rgb) {
    m.surface(Surface::Lit);
    m.column(p - Vec3::Y * 0.12 * size, 0.12 * size, (0.2 * size, 0.2 * size), 6, DARK);
    m.column(p - Vec3::Y * 1.1 * size, 0.12 * size, (0.2 * size, 0.2 * size), 6, DARK);
    m.glowing();
    m.lathe(p - Vec3::Y * size, &[(0.2, 0.0), (0.42, 0.2), (0.46, 0.45), (0.42, 0.7), (0.2, 0.9)].map(|(r, y)| (r * size, y * size)), 9, |i| if i % 2 == 0 { color } else { 0xFFC070 });
    m.surface(Surface::Lit);
}

/// A timber house with a deep roof, its front at z = 0 facing +z.
fn inn(m: &mut Shape, w: f32, d: f32, floors: i32, seed: i32) {
    let r = |i: i32| rand(seed, i);
    let h = floors as f32 * 3.0;
    m.cube(v(0.0, h / 2.0 - 2.0, -d / 2.0), v(w, h + 4.0, d), any(&[0x7A6480, 0x6C5A7C, 0x8A7488], r(1)));
    for f in 0..floors {
        let y = f as f32 * 3.0;
        m.glowing();
        let panes = (w / 1.5) as i32;
        for i in 0..panes {
            let x = -w / 2.0 + 0.4 + i as f32 * (w - 0.8) / panes as f32;
            let wide = (w - 0.8) / panes as f32 - 0.16;
            if r(20 + f * 20 + i) < 0.75 {
                m.quad(v(x, y + 0.5, 0.05), v(x + wide, y + 0.5, 0.05), v(x + wide, y + 2.3, 0.05), v(x, y + 2.3, 0.05), any(&[WARM, 0xFFE3B0, 0xFFC878], r(60 + f * 20 + i)));
            }
        }
        m.surface(Surface::Lit);
        for i in 0..=panes * 2 {
            let x = -w / 2.0 + 0.3 + i as f32 * (w - 0.6) / (panes * 2) as f32;
            m.cube(v(x, y + 1.4, 0.1), v(0.08, 2.0, 0.08), TIMBER);
        }
        m.cube(v(0.0, y + 1.4, 0.1), v(w - 0.5, 0.08, 0.08), TIMBER);
        // The small roof over every floor.
        let (top, out) = (y + 2.9, if f + 1 == floors { 1.6 } else { 1.1 });
        let (l, rr) = (-w / 2.0 - 0.9, w / 2.0 + 0.9);
        let q = [v(l, top - 0.45, out), v(rr, top - 0.45, out), v(rr, top + 0.25, -0.2), v(l, top + 0.25, -0.2)];
        m.quad(q[0], q[1], q[2], q[3], 0x3C4674).quad(q[3], q[2], q[1], q[0], TIMBER);
        for i in 0..(w / 2.2) as i32 {
            lantern(m, v(-w / 2.0 + 1.1 + i as f32 * 2.2, top - 0.45, out - 0.2), 0.55, 0xFFDC9C);
        }
    }
    // The main roof, sweeping up at the ends.
    let rise = d * 0.34;
    for side in [-1.0, 1.0] {
        let row = |t: f32| -> Vec<Vec3> {
            (0..=8)
                .map(|i| {
                    let u = i as f32 / 4.0 - 1.0;
                    let x = u * (w / 2.0 + 1.3) * side;
                    let y = h - 0.1 + rise * t.powf(1.4) + 0.5 * u.powi(4) * (1.0 - t);
                    v(x, y, -d / 2.0 + side * (d / 2.0 + 1.5) * (1.0 - t))
                })
                .collect()
        };
        let rows: Vec<_> = (0..=4).map(|i| row(i as f32 / 4.0)).collect();
        m.skin(&rows, |_, _| Some(0x3C4674));
        let under: Vec<Vec<Vec3>> = rows.iter().map(|r| r.iter().rev().map(|p| *p - Vec3::Y * 0.2).collect()).collect();
        m.skin(&under, |_, _| Some(TIMBER));
        let x = side * w / 2.0;
        m.tri(v(x, h, if side > 0.0 { 0.0 } else { -d }), v(x, h, if side > 0.0 { -d } else { 0.0 }), v(x, h + rise * 0.9, -d / 2.0), 0x8A7488);
    }
    m.rod(v(-w / 2.0 - 1.0, h + rise + 0.05, -d / 2.0), v(w / 2.0 + 1.0, h + rise + 0.05, -d / 2.0), 0.22, 6, 0x2E3560);
}

fn valley(plot: &mut Plot) {
    let mut n = 0;
    for (row, front) in [21.0_f32, 42.0].into_iter().enumerate() {
        for side in [-1.0, 1.0] {
            let mut s = PASS.1 + 22.0 + row as f32 * 6.0;
            while s < TO - 80.0 {
                n += 1;
                let r = |k: i32| rand(n + 8000, k);
                let (w, d) = (9.0 + r(1) * 6.0, 9.0 + r(2) * 3.0);
                let mid = s + w / 2.0;
                let mut it = Shape::new();
                inn(&mut it, w, d, 1 + (r(3) * 2.6) as i32, n);
                let x = side * front;
                plot.put(&it, x, ground_at(x, mid) + 0.2, mid, inward(side));
                if row == 0 {
                    plot.lamp(side * 19.0, 3.0, mid, 0xFFC070, 0.7, 7.0);
                }
                s += w + 3.5 + r(5) * 4.0;
            }
        }
    }
    // Strings of lanterns over the road, high enough for any truck.
    let mut s = PASS.1 + 25.0;
    while s < TO - 90.0 {
        // The view of the flag stays open.
        if !(2976.0..3046.0).contains(&s) {
            let mut it = Shape::new();
            for x in [-15.2, 15.2] {
                it.rod(v(x, -0.5, 0.0), v(x, 9.2, 0.0), 0.13, 6, TIMBER);
            }
            let p = |t: f32| v(mix(-15.2, 15.2, t), 9.0 - 1.4 * 4.0 * t * (1.0 - t), 0.0);
            for i in 0..14 {
                it.rod(p(i as f32 / 14.0), p((i + 1) as f32 / 14.0), 0.025, 3, DARK);
                if i > 0 {
                    lantern(&mut it, p(i as f32 / 14.0), 0.8, if i % 3 == 0 { AMBER } else { 0xFFE3B0 });
                }
            }
            plot.put(&it, 0.0, 0.0, s, 0.0);
            for x in [-8.0, 0.0, 8.0] {
                plot.lamp(x, 7.4, s, 0xFFC070, 0.5, 9.0);
            }
        }
        s += 36.0;
    }
    // The road leaves through a tunnel, and nobody looks into it.
    let mut it = Shape::new();
    it.cube(v(0.0, 7.0, -14.0), v(64.0, 22.0, 26.0), CONCRETE[1]);
    it.glowing();
    let arch = |r: f32, i: i32| {
        let a = i as f32 / 16.0 * PI;
        v(a.cos() * r, a.sin() * r * 0.72, 0.0)
    };
    for i in 0..16 {
        let (a, b) = (arch(14.6, i), arch(14.6, i + 1));
        it.tri(v(0.0, 0.0, -0.95), a - Vec3::Z * 0.95, b - Vec3::Z * 0.95, 0x141236);
        let (a, b, c, d) = (arch(14.6, i), arch(15.2, i), arch(15.2, i + 1), arch(14.6, i + 1));
        it.quad(a - Vec3::Z * 0.9, b - Vec3::Z * 0.9, c - Vec3::Z * 0.9, d - Vec3::Z * 0.9, AMBER);
    }
    it.surface(Surface::Lit);
    plot.put(&it, 0.0, 0.0, TO - 30.0, 0.0);
    // The other end is closed by a big hotel across the street.
    let mut it = Shape::new();
    building(&mut it, (70.0, 20.0, 16), 4711, None);
    plot.put(&it, 0.0, 0.0, FROM + 12.0, PI);
}

/// A timber gate with a deep roof and big lanterns, across the whole road at z = 0.
fn gate(m: &mut Shape, word: &str) {
    for x in [-15.0, 15.0] {
        m.column(v(x, -0.5, 0.0), 11.5, (0.75, 0.62), 12, 0xC98040);
        m.cube(v(x, 0.4, 0.0), v(2.0, 1.4, 2.0), CONCRETE[0]);
    }
    m.cube(v(0.0, 9.2, 0.0), v(34.0, 0.9, 0.9), 0xC98040);
    for i in 0..12 {
        let x = |i: i32| -19.0 + i as f32 * 38.0 / 12.0;
        let y = |i: i32| 11.9 + 1.0 * (x(i) / 19.0).powi(4);
        m.rod(v(x(i), y(i), 0.0), v(x(i + 1), y(i + 1), 0.0), 0.62, 6, 0x3C4674);
    }
    m.cube(v(0.0, 10.0, 0.4), v(8.4, 2.6, 0.5), 0x201C44);
    let mut words = Shape::new();
    words.glowing();
    kana(&mut words, word, 1.9, false, AMBER);
    m.add(&words, Transform::from_xyz(0.0, 10.0, 0.68));
    for x in [-12.0, -8.4, 8.4, 12.0] {
        lantern(m, v(x, 8.75, 0.0), 2.2, 0xFFE3B0);
    }
}

/// What stands at the end. The hole or the line is at z = 0.
pub fn finish(mode: Mode) -> Shape {
    if mode == Mode::Golf {
        let mut m = scene::green(sim::HALF_ROAD + 2.4);
        let mut it = Shape::new();
        gate(&mut it, "ゴルフ");
        m.add(&it, Transform::from_xyz(0.0, 0.0, COURSE_LENGTH - BACKSTOP - 0.6));
        return m;
    }
    let mut m = Shape::new();
    let size = HALF_ROAD / 10.0;
    for i in 0..20 {
        let x = -HALF_ROAD + i as f32 * size;
        for row in 0..3 {
            let z = row as f32 * size;
            m.floor((x, x + size), (z, z + size), 0.03, if (i + row) % 2 == 0 { PAINT } else { DARK });
        }
    }
    gate(&mut m, "ゴール");
    m
}

/// The ramp and the mountain are in sight from nearly everywhere, but not their studs,
/// leaves and window frames.
const AFAR: [(f32, Less); 2] = [(200.0, Less::Faces(0.03)), (550.0, Less::Faces(0.25))];

/// Everything that stands still.
/// The painted skyline is lower than elsewhere, so that the mountains hide it: the city is where one drives through it.
pub fn look() -> CourseLook {
    let mut look = CourseLook::night();
    look.palette.land.w = 0.6;
    look
}

pub fn build() -> Vec<Piece> {
    let mut plot = Plot::new();
    road(&mut plot);
    edges(&mut plot);
    city(&mut plot);
    ramp(&mut plot);
    mountain(&mut plot);
    pass::build(&mut plot);
    night::build(&mut plot);
    valley(&mut plot);
    for piece in &mut plot.pieces {
        piece.afar = &AFAR;
    }
    plot.pieces
}

// --------------------------------------------------------------------- What moves here

#[derive(Component)]
pub struct Train {
    phase: f32,
}

/// Where the crowd stands: middle of a bend, outside, and how many.
const CROWDS: [(f32, f32, i32); 10] = [
    (75.0, -1.0, 9),
    (84.0, 1.0, 8),
    (232.0, -1.0, 9),
    (505.0, 1.0, 9),
    (1640.0, -1.0, 10),
    (1900.0, 1.0, 11),
    (2130.0, -1.0, 11),
    (2340.0, 1.0, 9),
    (2512.0, -1.0, 10),
    (2715.0, 1.0, 10),
];

/// Everybody behind the rails lives for a car that comes by sideways, and films it.
pub fn crowd() -> Vec<Vec<Seat>> {
    let mut seed = 0;
    let mut all: Vec<Vec<Seat>> = CROWDS
        .into_iter()
        .map(|(middle, side, count)| {
            (0..count)
                .map(|i| {
                    seed += 1;
                    let r = |k: i32| rand(seed + 60, k);
                    let s = middle + (i as f32 - count as f32 / 2.0) * 1.25 + r(1) * 0.5;
                    let x = side * (14.1 + r(2) * 0.3 + 0.35 * (i % 2) as f32);
                    let way = [Way::Film, Way::Fan, Way::Film, Way::Fan, Way::Wave][i as usize % 5];
                    // It has only just stopped raining in the city.
                    let holds = if s < RAMP.0 && r(4) < 0.45 { Holds::Umbrella } else { Holds::Nothing };
                    Seat::new(Character::random(seed as u32 * 53 + 9), beside(ROAD, x, ground_level(s), s, 0.5), way).with(holds)
                })
                .collect()
        })
        .collect();
    let rows = |s: f32| Rows { road: ROAD, x: 14.1, y: ground_level(s), deep: if s > 0.0 { 0.55 } else { 0.95 }, apart: 1.3, ways: &[Way::Film, Way::Fan, Way::Any, Way::Fan, Way::Wave] };
    for (side, s, count, seed) in [(-1.0, sim::GRID - 14.0, 12, 3), (1.0, sim::GRID - 14.0, 12, 4), (-1.0, 2972.0, 10, 5), (1.0, 2972.0, 10, 6)] {
        all.push(rows(s).fill(side, s, count, seed));
    }
    all
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    // Four cars on the line over the street.
    let mut train = Shape::new();
    for i in 0..4 {
        let x = (i as f32 - 1.5) * 19.0;
        train.surface(Surface::Paint).cube(v(x, 1.9, 0.0), v(18.4, 3.0, 2.9), 0xE6E2F0).surface(Surface::Lit);
        train.cube(v(x, 0.3, 0.0), v(17.4, 0.6, 2.4), DARK);
        for z in [-1.0, 1.0] {
            train.surface(Surface::Lit).cube(v(x, 1.05, z * 1.46), v(18.4, 0.35, 0.05), 0x2F9E78);
            train.glowing();
            for k in 0..8 {
                train.cube(v(x - 7.7 + k as f32 * 2.2, 2.3, z * 1.46), v(1.7, 1.0, 0.05), 0xFFEFC4);
            }
            train.surface(Surface::Lit);
        }
    }
    commands.spawn((tag.clone(), Mesh3d(meshes.add(train.build())), MeshMaterial3d(ink.clone()), Transform::default(), Train { phase: 0.0 }));
    night::liven(commands, meshes, ink, tag);
}

/// Of the first meter and a half behind the rail.
fn ground_level(s: f32) -> f32 {
    if s < RAMP.0 { 0.15 } else { 0.0 }
}

pub fn animate(time: Res<Time>, game: Res<Game>, mut trains: Query<(&Train, &mut Transform)>) {
    if game.paused || game.world.road != ROAD {
        return;
    }
    let now = time.elapsed_secs();
    for (train, mut t) in &mut trains {
        let x = 330.0 - ((now * 24.0 + train.phase) % 660.0);
        *t = Transform::from_translation(at(ROAD, 0.0, 10.2, RAILWAY) + facing(ROAD, RAILWAY, 0.0) * Vec3::X * x)
            .with_rotation(facing(ROAD, RAILWAY, 0.0));
    }
}
