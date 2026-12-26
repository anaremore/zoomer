//! What a chunk of the endless road looks like. Everything follows from its number, so that
//! it can be built on any thread and neighbors fit together.
//!
//! Places are given across the road, up from it, and along the lap.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::{HALF_ROAD, LANE_WIDTH, LANES, lane_x};

use super::{CHUNK, COUNT, LAP, ROAD, TUNNEL, Theme, theme};
use crate::{
    art::{Lamp, Rgb, Shape, Surface, scatter},
    beach,
    coast,
    courses::Piece,
    lettering::{Face, letters_in},
    signs::{self, Ad, Corner, Icon},
    place::{self, agave, billboard, bush, cypress, house, olive, rock, umbrella_pine},
    rough,
    scene::{ACCENT, CHROME, DARK, PAINT, ground},
    spiral,
    track::{at, facing},
};

/// Where the paved ground ends and the land begins.
const EDGE: f32 = HALF_ROAD + 0.55;
/// The sea, against the start of the lap.
const SEA: f32 = -3.2;

const CONCRETE: [Rgb; 2] = [0xE3C8B0, 0xD8BBA6];
const STONE: [Rgb; 3] = [0xDDB48C, 0xCFA07C, 0xC4926F];
const GRASS: [Rgb; 3] = [0x9A8A3C, 0x86803A, 0xAD9844];
const EARTH: Rgb = 0xB98554;
const SAND: Rgb = 0xEDB878;
const NIGHT_EARTH: [Rgb; 2] = [0x34416A, 0x303C62];
const PAVING: [Rgb; 2] = [0x57527F, 0x4F4A76];
const NIGHT_CONCRETE: [Rgb; 2] = [0x7C7AA6, 0x74729E];
const NEON: [Rgb; 6] = [0x35E0E8, 0xFFB638, 0x9A6BFF, 0x5CF0A8, 0xFFF0C8, 0x4E8CFF];
const WARM: Rgb = 0xFFC870;
const COOL: Rgb = 0xCFE4FF;
/// Layers of rock, from the bottom up, and what lies on the ground.
const LAYERS: [Rgb; 6] = [0xC4694A, 0xD98457, 0xB9573F, 0xE3A06D, 0xCB7049, 0xEDC08F];
const DUST: [Rgb; 3] = [0xDDA06C, 0xD39461, 0xE5AD79];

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

fn any<T: Copy>(from: &[T], r: f32) -> T {
    from[((r * from.len() as f32) as usize).min(from.len() - 1)]
}

struct Plot {
    n: i64,
    /// Where it starts on the lap.
    from: f32,
    theme: Theme,
    /// The scenery that the run began in, see `theme`.
    begins: u8,
    /// It is part of the tunnel.
    covered: bool,
    piece: Piece,
}

impl Plot {
    /// The same number for the same chunk every time.
    fn r(&self, i: i32, k: i32) -> f32 {
        scatter((self.n as i32).wrapping_mul(331).wrapping_add(i), k + 17)
    }

    /// A number for the seeds of shapes.
    fn seed(&self, i: i32) -> i32 {
        ((self.n.rem_euclid(5000) as i32) * 97 + i) % 100_000
    }

    fn m(&mut self) -> &mut Shape {
        &mut self.piece.shape
    }

    /// Whether the lamps are on.
    fn night(&self) -> bool {
        matches!(self.theme, Theme::City | Theme::Mountain)
    }

    /// Meters into the tunnel, or how far away it is where that is less than nothing.
    fn inside(&self, s: f32) -> f32 {
        let lap = self.n.div_euclid(COUNT);
        let ahead = s - TUNNEL.0;
        // There is none behind the start.
        let into = if self.n < 0 { -1000.0 } else if lap == 0 { ahead } else { ahead.max(TUNNEL.1 - s) };
        // Its ends are where chunks end, and belong to it only as seen from inside.
        if self.covered { into.max(0.5) } else { into.min(0.0) }
    }

    /// Meters from the start of the run, for hills that go on from chunk to chunk. Counted
    /// anew now and then, inside a tunnel, as they lose their digits in the end.
    fn far(&self, s: f32) -> f32 {
        self.n.rem_euclid(COUNT * 500) as f32 * CHUNK - self.from + s
    }

    /// Height of the land over the road.
    fn land(&self, x: f32, s: f32) -> f32 {
        let (out, u) = (x.abs(), self.far(s));
        let base = match self.theme {
            Theme::City | Theme::Rough => -0.05,
            Theme::Mountain => {
                let up = lean(u) * x.signum();
                if up > 0.0 {
                    // Cut into the hill: a wall to hold it, and the slope with its ridges behind.
                    let slope = 58.0 + 22.0 * (u / 230.0 + x * 0.01).sin() + 9.0 * (u / 61.0).sin();
                    up * (5.2 * smooth(15.5, 17.0, out) + slope * smooth(17.0, 150.0, out)) - 0.05
                } else {
                    // Down into the valley, and far off the next ridge stands up again.
                    up * 26.0 * smooth(18.5, 70.0, out) + 48.0 * smooth(110.0, 230.0, out) - 0.05
                }
            }
            Theme::Boulevard if x > 0.0 => {
                // The promenade, then the beach down to the water, however high the road is.
                let deep = SEA - 1.4 - ROAD.elevation(s);
                mix(-0.05, deep, smooth(PROMENADE, 34.0 - deep * 2.6, out))
            }
            // Lawns that rise a little behind the town.
            Theme::Boulevard => -0.05 + 16.0 * smooth(60.0, 220.0, out),
            Theme::Canyon => {
                // Walls in three steps that come close and draw back again, on each side by itself.
                let turn = if x > 0.0 { 0.6 } else { 3.4 };
                let high = ((u / 210.0 + turn).sin() * 1.5 + 0.55 + 0.35 * (u / 47.0 + turn).sin()).clamp(0.05, 1.0);
                let back = 3.0 * (u / 31.0 + turn).sin() + 14.0 * (1.0 - high);
                let step = |from: f32, wide: f32| smooth(from + back, from + back + wide, out);
                (high * (15.0 * step(20.5, 4.0) + 12.0 * step(36.0, 6.0) + 13.0 * step(62.0, 9.0))).max(0.0) - 0.05
            }
            Theme::Coast if x > 0.0 => {
                let hills = smooth(40.0, 190.0, x) * (20.0 + 13.0 * (u / 310.0).sin() + 8.0 * (u / 127.0 + 2.0).sin());
                // Now and then the road is cut into the rock.
                let cliff = ((u / 330.0 + 0.8).sin() * 3.0 - 1.1).clamp(0.0, 1.0) * smooth(15.6, 18.6, x) * 6.5;
                ground(x) + hills + cliff * (1.0 - 0.35 * smooth(24.0, 70.0, x))
            }
            Theme::Coast => {
                // Down to the water, however high the road is.
                let deep = SEA - 1.4 - ROAD.elevation(s);
                mix(-0.05, deep, smooth(18.5, 21.0 - deep * 2.6, out))
            }
        };
        let into = self.inside(s);
        let over = if into > 0.0 { 1.0 } else { smooth(15.0, 19.5, out) };
        let hill = 13.4 + 1.6 * (u / 23.0 + x * 0.09).sin() + 1.1 * (u / 11.0 - x * 0.2).sin();
        let share = smooth(-55.0, -1.0, into) * over * (1.0 - smooth(52.0, 118.0, out));
        mix(base, base.max(hill), share)
    }

    /// A flat strip that follows the road, facing up, or to the left of the way from `x.0`
    /// to `x.1`.
    fn strip(&mut self, x: (f32, f32), y: (f32, f32), s: (f32, f32), color: Rgb) {
        let p = |x: f32, y: f32, s: f32| at(ROAD, x, y, s);
        let q = [p(x.0, y.0, s.0), p(x.1, y.1, s.0), p(x.1, y.1, s.1), p(x.0, y.0, s.1)];
        self.m().quad(q[0], q[1], q[2], q[3], color);
    }

    /// The same for its whole length or part of it, cut up so it bends along.
    fn long(&mut self, x: (f32, f32), y: (f32, f32), s: (f32, f32), color: Rgb) {
        let steps = ((s.1 - s.0) / 10.0).ceil().max(1.0) as i32;
        for i in 0..steps {
            let p = |i: i32| mix(s.0, s.1, i as f32 / steps as f32);
            self.strip(x, y, (p(i), p(i + 1)), color);
        }
    }

    /// Something long with a square end.
    fn beam(&mut self, x: (f32, f32), y: (f32, f32), s: (f32, f32), color: Rgb) {
        self.long(x, (y.1, y.1), s, color);
        self.long((x.1, x.0), (y.0, y.0), s, color);
        self.long((x.0, x.0), (y.0, y.1), s, color);
        self.long((x.1, x.1), (y.1, y.0), s, color);
    }

    /// Stands a shape beside the road, its -z along it, turned `turn` to the left.
    fn put(&mut self, shape: &Shape, x: f32, y: f32, s: f32, turn: f32) {
        let place = Transform::from_translation(at(ROAD, x, y, s)).with_rotation(facing(ROAD, s, 0.0) * Quat::from_rotation_y(turn));
        self.m().add(shape, place);
    }

    /// Stands something there whose front is z = 0 and looks at the road.
    fn face(&mut self, shape: &Shape, x: f32, s: f32) {
        self.put(shape, x, 0.0, s, -x.signum() * FRAC_PI_2);
    }

    /// Every so many meters on the lap that are in this chunk.
    fn every(&self, step: f32, first: f32) -> impl Iterator<Item = f32> + use<> {
        let from = self.from;
        (0..(CHUNK / step).round() as i32).map(move |i| from + first + i as f32 * step)
    }
}

/// The chunk of that number in a run that began in the scenery `begins`.
pub fn chunk(n: i64, begins: u8) -> Piece {
    let from = n.rem_euclid(COUNT) as f32 * CHUNK;
    let covered = n >= 0 && from >= TUNNEL.0 || n >= COUNT && from < TUNNEL.1;
    let mut plot = Plot { n, from, theme: theme(n.div_euclid(COUNT), begins), begins, covered, piece: Shape::new().into() };
    road(&mut plot);
    land(&mut plot);
    if covered {
        tunnel(&mut plot);
    } else {
        edges(&mut plot);
        match plot.theme {
            Theme::Coast => coast(&mut plot),
            Theme::City => city(&mut plot),
            Theme::Mountain => mountain(&mut plot),
            Theme::Canyon => canyon(&mut plot),
            Theme::Boulevard => boulevard(&mut plot),
            Theme::Rough => rough_side(&mut plot),
        }
        over_the_road(&mut plot);
    }
    portal(&mut plot);
    lamps(&mut plot);
    plot.piece
}

// ------------------------------------------------------------------ The road

fn road(plot: &mut Plot) {
    let night = plot.night();
    let (tones, worn, shoulder) = match plot.theme {
        _ if night => ([0x35325A, 0x322F55, 0x38355F], 0x2B2849, 0x413D6B),
        // Bleached by the sun.
        Theme::Boulevard => (beach::shore::ASPHALT, beach::shore::WORN, 0x8A869C),
        _ => ([0x4A4160, 0x463D5C, 0x4E4565], 0x40375A, 0x5B4B66),
    };
    let all = (plot.from, plot.from + CHUNK);
    plot.m().surface(Surface::Wet);
    for i in 0..10 {
        let s = (plot.from + i as f32 * 10.0, plot.from + (i + 1) as f32 * 10.0);
        for lane in 0..LANES {
            // Each lane was laid in its own long slabs, of slightly different ages.
            let color = any(&tones, plot.r((i + lane as i32 * 2) / 5, lane as i32));
            let left = lane_x(lane) - LANE_WIDTH / 2.0;
            let across = [0.0, 0.62, 1.30, LANE_WIDTH - 1.30, LANE_WIDTH - 0.62, LANE_WIDTH].map(|x| left + x);
            for (k, x) in across.windows(2).enumerate() {
                plot.strip((x[0], x[1]), (0.0, 0.0), s, if k % 2 == 1 { worn } else { color });
            }
        }
    }
    let edge = LANES as f32 * LANE_WIDTH / 2.0;
    for side in [-1.0, 1.0] {
        let (a, b): (f32, f32) = (side * edge, side * (EDGE + 0.1));
        plot.long((a.min(b), a.max(b)), (0.0, 0.0), all, shoulder);
        // One way only: yellow on the left, as everywhere on such roads.
        let color = if side < 0.0 { ACCENT } else { PAINT };
        plot.long((side * (edge + 0.15) - 0.12, side * (edge + 0.15) + 0.12), (0.014, 0.014), all, color);
        // Grooves that wake whoever drifts off.
        for s in plot.every(2.5, 0.4) {
            plot.strip((side * (edge + 0.72) - 0.28, side * (edge + 0.72) + 0.28), (0.012, 0.012), (s, s + 0.9), worn);
        }
    }
    for line in 1..LANES {
        let x = (line as f32 - LANES as f32 / 2.0) * LANE_WIDTH;
        for s in plot.every(12.5, 2.0) {
            plot.strip((x - 0.09, x + 0.09), (0.014, 0.014), (s, s + 4.6), PAINT);
        }
    }
    plot.m().surface(Surface::Lit);
    for line in 1..LANES {
        let x = (line as f32 - LANES as f32 / 2.0) * LANE_WIDTH;
        for s in plot.every(12.5, 10.4) {
            let c = at(ROAD, x, 0.02, s);
            plot.m().glowing().cube(c, v(0.15, 0.05, 0.15), if night { COOL } else { 0xFFD58A }).surface(Surface::Lit);
        }
    }
    // Words for people who read the road.
    let text = match plot.n.rem_euclid(17) {
        4 => ["KEEP", "MIND", "ZIP"][plot.n.rem_euclid(3) as usize],
        5 => ["GOING", "THE GAP", "UP"][(plot.n - 1).rem_euclid(3) as usize],
        _ => return,
    };
    let mut words = Shape::new();
    words.surface(Surface::Wet);
    letters_in(&mut words, Face::Road, text, 1.0, PAINT);
    let (low, high) = words.bounds();
    let size = (3.0 / (high.x - low.x)).min(1.5);
    let s = plot.from + if plot.n.rem_euclid(17) == 4 { 76.0 } else { 4.0 };
    let lie = Transform::from_translation(at(ROAD, lane_x(3), 0.017, s))
        .with_rotation(crate::track::lying(ROAD, s, 0.0) * Quat::from_rotation_x(-FRAC_PI_2))
        .with_scale(v(size, size * 4.0, 1.0));
    plot.m().add(&words, lie);
}

fn edges(plot: &mut Plot) {
    let night = plot.night();
    let tone = match plot.theme {
        _ if night => NIGHT_CONCRETE,
        // The boulevard keeps its white walls, and the color on top of them.
        Theme::Boulevard => [beach::WHITE, 0xF8EEDA],
        Theme::Rough => [rough::CONCRETE[0], rough::CONCRETE[1]],
        _ => CONCRETE,
    };
    for i in 0..10 {
        let s = (plot.from + i as f32 * 10.0, plot.from + (i + 1) as f32 * 10.0);
        let color = tone[(i % 2) as usize];
        let cap = if plot.theme == Theme::Boulevard { beach::TANGERINE } else { color };
        for side in [-1.0_f32, 1.0] {
            // Wide at its foot, so that wheels ride up on it.
            let (foot, top, behind) = (side * (HALF_ROAD + 0.12), side * (HALF_ROAD + 0.3), side * (HALF_ROAD + 0.55));
            let (a, b) = ((foot, 0.0), (top, 0.86));
            if side < 0.0 {
                plot.strip((behind, behind), (-0.3, 0.86), s, color);
                plot.strip((behind, top), (0.86, 0.86), s, cap);
                plot.strip((b.0, a.0), (b.1, a.1), s, color);
            } else {
                plot.strip((a.0, b.0), (a.1, b.1), s, color);
                plot.strip((top, behind), (0.86, 0.86), s, cap);
                plot.strip((behind, behind), (0.86, -0.3), s, color);
            }
        }
    }
    if matches!(plot.theme, Theme::Coast | Theme::Canyon) {
        let all = (plot.from, plot.from + CHUNK);
        let x = -(HALF_ROAD + 0.42);
        plot.beam((x - 0.05, x + 0.05), (1.14, 1.24), all, CHROME);
    }
    for s in plot.every(12.5, 6.0) {
        for side in [-1.0_f32, 1.0] {
            let x = side * (HALF_ROAD + 0.42);
            let mut post = Shape::new();
            if side < 0.0 && matches!(plot.theme, Theme::Coast | Theme::Canyon) {
                post.cube(v(0.0, 1.0, 0.0), v(0.09, 0.4, 0.09), DARK);
            }
            post.glowing().cube(v(-side * 0.13, 0.7, 0.0), v(0.10, 0.16, 0.10), if side < 0.0 { ACCENT } else { COOL });
            plot.put(&post, x, 0.0, s, 0.0);
        }
    }
}

// ------------------------------------------------------------------ The land

fn land(plot: &mut Plot) {
    let right = [EDGE, 15.4, 17.2, 19.4, 24.0, 32.0, 44.0, 58.0, 74.0, 94.0, 118.0, 150.0, 200.0, 290.0, 430.0];
    let left = [EDGE, 15.4, 17.2, 19.4, 24.0, 30.0, 38.0, 48.0, 62.0, 80.0, 100.0, 118.0, 150.0, 220.0];
    let covered = plot.covered;
    let steps = if covered { 10 } else { 20 };
    let long = CHUNK / steps as f32;
    for i in 0..steps {
        let s = (plot.from + i as f32 * long, plot.from + (i + 1) as f32 * long);
        for (side, columns) in [(1.0_f32, &right[..]), (-1.0, &left[..])] {
            for (k, x) in columns.windows(2).enumerate() {
                let x = if side > 0.0 { (x[0], x[1]) } else { (-x[1], -x[0]) };
                let p = |x: f32, s: f32| at(ROAD, x, plot.land(x, s), s);
                let q = [p(x.0, s.0), p(x.1, s.0), p(x.1, s.1), p(x.0, s.1)];
                let foot = at(ROAD, 0.0, 0.0, s.0).y;
                if plot.theme == Theme::Canyon && (q[0].y - q[1].y).abs().max((q[3].y - q[2].y).abs()) > 1.5 {
                    // In layers, which shows how high it is.
                    let parts = 5;
                    for part in 0..parts {
                        let t = [part, part + 1].map(|p| p as f32 / parts as f32);
                        let (a, b) = (t.map(|t| q[0].lerp(q[1], t)), t.map(|t| q[3].lerp(q[2], t)));
                        let up = (a[0].y + a[1].y) / 2.0 - foot;
                        let color = LAYERS[((up / 2.6).max(0.0) as usize) % LAYERS.len()];
                        plot.m().quad(a[0], a[1], b[1], b[0], color);
                    }
                    continue;
                }
                let steep = (plot.land(x.1, s.0) - plot.land(x.0, s.0)).abs() / (x.1 - x.0);
                let high = q[0].y.max(q[2].y);
                let r = plot.r(i / 2, k as i32 + if side > 0.0 { 0 } else { 40 });
                let near = x.0.abs().max(x.1.abs()) < 20.0;
                let color = match plot.theme {
                    Theme::Mountain if steep > 0.8 && near => spiral::WALL,
                    Theme::Mountain if k == 2 && high - foot > 1.5 => spiral::CAP,
                    Theme::Mountain if near && (high - foot).abs() < 0.5 => PAVING[(i / 2 % 2) as usize],
                    // In layers by height, as on a print.
                    Theme::Mountain => spiral::EARTH[[0, 1, 2, 1][((high - foot + 90.0 + 5.0 * r) / 11.0) as usize % 4]],
                    // The hills behind the town, a step paler than its lawns.
                    Theme::Boulevard if high - foot > 0.6 => [0x8CCB79, 0x79BD78][(i / 4 % 2) as usize],
                    Theme::Boulevard if side > 0.0 && x.0 < PROMENADE - 0.1 => beach::shore::TILE[0],
                    Theme::Boulevard if side > 0.0 => any(&beach::shore::SAND, r),
                    Theme::Boulevard if near => beach::shore::TILE[0],
                    Theme::Boulevard if k == 3 || k > 6 => beach::shore::LAWN[(i / 4 % 2) as usize],
                    Theme::Boulevard => 0xEADCC6,
                    Theme::Rough if q[0].y - foot > 0.3 => any(&GRASS, r),
                    Theme::Rough if near => rough::CONCRETE[(i / 2 % 2) as usize],
                    Theme::Rough => 0x8E8494,
                    Theme::City if q[0].y - at(ROAD, 0.0, 0.0, s.0).y > 0.3 => any(&NIGHT_EARTH, r),
                    Theme::City if x.0.abs().max(x.1.abs()) < 20.0 => PAVING[(i / 2 % 2) as usize],
                    Theme::City => 0x2A2650,
                    Theme::Canyon if high - foot > 6.0 => LAYERS[5],
                    Theme::Canyon => any(&DUST, r),
                    Theme::Coast if side < 0.0 && high < -0.6 => SAND,
                    Theme::Coast if steep > 0.8 => any(&STONE, r),
                    Theme::Coast if side > 0.0 && k == 2 => EARTH,
                    _ => any(&GRASS, r),
                };
                let wet = plot.night() && color == PAVING[(i / 2 % 2) as usize];
                plot.m().surface(if wet { Surface::Wet } else { Surface::Lit });
                plot.m().quad(q[0], q[1], q[2], q[3], color).surface(Surface::Lit);
            }
        }
        if covered {
            // And over the top of the tunnel.
            let p = |x: f32, s: f32| at(ROAD, x, plot.land(x, s), s);
            let q = [p(-EDGE, s.0), p(EDGE, s.0), p(EDGE, s.1), p(-EDGE, s.1)];
            let color = match plot.theme {
                Theme::City => NIGHT_EARTH[0],
                Theme::Mountain => spiral::EARTH[1],
                Theme::Canyon => DUST[0],
                Theme::Boulevard => 0x8CCB79,
                Theme::Coast | Theme::Rough => GRASS[0],
            };
            plot.m().quad(q[0], q[1], q[2], q[3], color);
        }
    }
}

fn coast(plot: &mut Plot) {
    let clear = |plot: &Plot, s: f32| plot.inside(s) < -58.0;
    let middle = plot.from + 46.5;
    let village = matches!(plot.n.rem_euclid(11), 1 | 2 | 6);
    // Without rocks or hills beside the road there is room for what people build.
    let flat = clear(plot, plot.from) && clear(plot, plot.from + CHUNK) && (0..=5).all(|i| {
        let s = plot.from + i as f32 * CHUNK / 5.0;
        plot.land(24.0, s) < 0.4 && plot.land(40.0, s) < 3.0
    });
    let bay = plot.n.rem_euclid(7) == 2 && flat;
    if flat && !village && matches!(plot.n.rem_euclid(5), 0 | 3) {
        let mut m = Shape::new();
        let seed = plot.seed(7);
        coast::vineyard(&mut m, ROAD, |x, s| plot.land(x, s), (plot.from + 5.0, plot.from + 95.0), seed);
        plot.m().add(&m, Transform::IDENTITY);
    }
    if flat && matches!(plot.n.rem_euclid(9), 3 | 4) {
        let which = plot.n.div_euclid(9).rem_euclid(3) as usize;
        if plot.n.rem_euclid(9) == 3 {
            plot.put(&coast::soon(which), 18.6, plot.land(18.6, middle), middle, -0.45);
        } else {
            let mut stall = Shape::new();
            coast::stall(&mut stall, which);
            plot.put(&stall, 21.0, plot.land(21.0, middle), middle, -0.62);
        }
    }
    if bay {
        let mut it = Shape::new();
        coast::overlook(&mut it);
        plot.put(&it, 0.0, 0.0, middle, 0.0);
    }
    // Trees at even distances close to the road make the speed felt.
    let mut n = 0;
    for s in plot.every(25.0, 9.0) {
        n += 1;
        let cut = plot.land(19.0, s) > 1.5;
        let mut tree = Shape::new();
        match (cut, plot.n.rem_euclid(9)) {
            (true, _) => cypress(&mut tree, 0.75 + plot.r(n, 1) * 0.3, plot.seed(n)),
            (_, 3..=5) => place::palm(&mut tree, 0.95 + plot.r(n, 1) * 0.35, plot.seed(n)),
            (_, 6 | 7) => olive(&mut tree, 1.1 + plot.r(n, 1) * 0.5, plot.seed(n)),
            _ => umbrella_pine(&mut tree, 1.0 + plot.r(n, 1) * 0.45, plot.seed(n)),
        }
        let x = if cut { 21.5 } else { 17.6 } + plot.r(n, 2) * 2.4;
        if clear(plot, s) {
            plot.put(&tree, x, plot.land(x, s) - 0.1, s, plot.r(n, 3) * TAU);
        }
        // On the other side there are few, so that the sea stays in sight.
        let s = s + 12.0;
        if bay && (s - middle).abs() < 13.0 {
            continue;
        }
        if clear(plot, s) && plot.r(n, 7) < 0.18 {
            let mut tree = Shape::new();
            coast::wind_pine(&mut tree, 1.0 + plot.r(n, 5) * 0.4, plot.seed(n + 50));
            plot.put(&tree, -18.7, plot.land(-18.7, s) - 0.1, s, 0.0);
        } else if clear(plot, s) && plot.r(n, 4) < if plot.n.rem_euclid(5) == 2 { 0.95 } else { 0.22 } {
            let mut tree = Shape::new();
            place::palm(&mut tree, 0.8 + plot.r(n, 5) * 0.4, plot.seed(n + 50));
            plot.put(&tree, -16.6, plot.land(-16.6, s) - 0.1, s, plot.r(n, 6) * TAU);
        }
    }
    for i in 0..14 {
        let s = plot.from + plot.r(i, 10) * CHUNK;
        let side = if i % 3 == 0 { -1.0 } else { 1.0 };
        let x = side * (15.0 + plot.r(i, 11) * 3.6);
        let y = plot.land(x, s);
        if !clear(plot, s) || bay && side < 0.0 && (s - middle).abs() < 10.0 {
            continue;
        }
        let c = at(ROAD, x, y + 0.1, s);
        let (size, seed) = (0.5 + plot.r(i, 12) * 0.6, plot.seed(i + 100));
        if plot.r(i, 13) < 0.7 {
            let color = any(&[0x46795C, 0x7D8F68, 0xAD9844], plot.r(i, 14));
            bush(plot.m(), c, size, seed, color);
        } else {
            let mut it = Shape::new();
            agave(&mut it, 0.9 + size * 0.5, seed);
            plot.put(&it, x, y, s, plot.r(i, 15) * TAU);
        }
    }
    // Woods up the hill.
    for i in 0..13 {
        let s = plot.from + plot.r(i, 20) * CHUNK;
        let x = 32.0 + plot.r(i, 21).powi(2) * 120.0;
        let mut tree = Shape::new();
        if plot.r(i, 22) < 0.45 {
            cypress(&mut tree, 0.9 + plot.r(i, 23) * 0.6, plot.seed(i + 200));
        } else {
            umbrella_pine(&mut tree, 0.9 + plot.r(i, 23) * 0.6, plot.seed(i + 200));
        }
        if clear(plot, s) {
            plot.put(&tree, x, plot.land(x, s) - 0.2, s, plot.r(i, 24) * TAU);
        }
    }
    // A village every now and then.
    if village {
        let tower = clear(plot, middle);
        if tower {
            let mut it = Shape::new();
            coast::bell_tower(&mut it, plot.seed(299));
            plot.put(&it, 63.0, plot.land(63.0, middle), middle, 0.0);
        }
        for i in 0..7 {
            let s = plot.from + 8.0 + i as f32 * 13.0;
            for (row, x) in [36.0, 54.0, 73.0].into_iter().enumerate() {
                let k = i * 3 + row as i32;
                if plot.r(k, 30) < 0.3 || !clear(plot, s) || tower && i == 3 && row > 0 {
                    continue;
                }
                let mut it = Shape::new();
                house(&mut it, (6.5 + plot.r(k, 31) * 4.0, 6.5 + plot.r(k, 32) * 2.0, 1 + (plot.r(k, 33) * 2.7) as usize), plot.seed(k + 300));
                let x = x + (plot.r(k, 34) - 0.5) * 6.0;
                plot.put(&it, x, plot.land(x, s) + 0.3, s, -0.75 - (plot.r(k, 35) - 0.5) * 0.7);
            }
        }
    }
    let level = |s: f32| SEA - ROAD.elevation(s);
    for i in 0..4 {
        let s = plot.from + plot.r(i, 40) * CHUNK;
        let x = -(38.0 + plot.r(i, 41) * 34.0);
        let c = at(ROAD, x, level(s) - 0.2, s);
        let size = v(1.8, 1.3, 1.6) * (0.6 + plot.r(i, 42) * 1.6);
        let seed = plot.seed(i + 400);
        rock(plot.m(), c, size, seed);
    }
    if plot.n.rem_euclid(3) == 1 {
        let s = plot.from + 50.0;
        let mut boat = Shape::new();
        place::sailboat(&mut boat, any(&[0xF3E3C8, 0xE0733C, 0x5C8FB8], plot.r(1, 50)));
        plot.put(&boat, -(85.0 + plot.r(1, 51) * 120.0), level(s), s, plot.r(1, 52) * TAU);
    }
    if plot.n.rem_euclid(COUNT) == 11 {
        let mut tower = Shape::new();
        coast::watchtower(&mut tower, plot.seed(500));
        plot.put(&tower, -76.0, level(middle), middle, 0.0);
    }
    if plot.n.rem_euclid(COUNT) == 24 {
        let mut light = Shape::new();
        place::lighthouse(&mut light);
        plot.put(&light, -78.0, level(plot.from) + 0.6, plot.from + 50.0, 0.0);
    }
    if plot.n.rem_euclid(6) == 5 && clear(plot, plot.from + 60.0) {
        const ADS: [Ad; 8] = [
            Ad { icon: Icon::Palm, face: Face::Script, big: "Do Nothing Beach", mid: "NEXT EXIT", small: "AND THE ONE AFTER", colors: [0x2F8F98, 0x45A6A8, PAINT, 0xF5B82E] },
            Ad { icon: Icon::Fish, face: Face::Fat, big: "Slow Food", mid: "Fast parking", small: "ON THE RIGHT", colors: [0xD96A3B, 0xF5B82E, PAINT, 0x2F6F78] },
            Ad { icon: Icon::Mirror, face: Face::Slab, big: "MIRRORS", mid: "USE THEM", small: "WE SELL THEM TOO", colors: [0x2A3A66, 0x3C5088, PAINT, 0xF5B82E] },
            Ad { icon: Icon::Sun, face: Face::Cinema, big: "Hotel Mirage", mid: "STILL 2 MINUTES AWAY", small: "ALWAYS", colors: [0xD98A3A, 0xE8A24E, PAINT, 0x2F6F78] },
            Ad { icon: Icon::Cone, face: Face::Fat, big: "Ice Cream", mid: "It melts", small: "HURRY SAFELY", colors: [0x7A5FA8, 0xF5B82E, PAINT, 0x3FA5A0] },
            coast::ADS[0],
            coast::ADS[1],
            coast::ADS[2],
        ];
        let which = (plot.n.div_euclid(6)).rem_euclid(ADS.len() as i64) as usize;
        let mut sign = Shape::new();
        billboard(&mut sign, &ADS[which], [0, 1, 2, 0, 1, 0, 1, 2][which]);
        let s = plot.from + 60.0;
        plot.put(&sign, 21.5, plot.land(21.5, s), s, -0.32);
    }
}

// ---------------------------------------------------------------- The canyon

fn cactus(m: &mut Shape, size: f32, r: f32) {
    let green = any(&[0x5C8A5A, 0x4F7D57, 0x6E9A5E], r);
    let mut limb = |a: Vec3, b: Vec3, wide: f32| {
        m.rod(a * size, b * size, wide * size, 8, green);
        m.sphere(b * size, Vec3::splat(wide * size), (6, 8), |_, _| green);
    };
    limb(v(0.0, -0.4, 0.0), v(0.0, 4.6, 0.0), 0.36);
    for (side, low, tip) in [(1.0, 1.7 + r * 0.6, 3.7), (-1.0, 2.5 - r * 0.5, 4.1)] {
        limb(v(0.0, low, 0.0), v(side * 1.15, low + 0.15, 0.0), 0.24);
        limb(v(side * 1.15, low + 0.15, 0.0), v(side * 1.2, tip, 0.0), 0.24);
    }
}

fn canyon(plot: &mut Plot) {
    let clear = |plot: &Plot, s: f32| plot.inside(s) < -58.0;
    // At even distances again, where the walls leave room.
    let mut n = 0;
    for s in plot.every(20.0, 7.0) {
        for side in [-1.0, 1.0] {
            n += 1;
            let x = side * (15.6 + plot.r(n, 2) * 2.6);
            if !clear(plot, s) || plot.r(n, 1) < 0.3 {
                continue;
            }
            let mut it = Shape::new();
            cactus(&mut it, 0.75 + plot.r(n, 3) * 0.6, plot.r(n, 4));
            plot.put(&it, x, plot.land(x, s), s + plot.r(n, 5) * 6.0, plot.r(n, 6) * TAU);
        }
    }
    for i in 0..20 {
        let (s, side) = (plot.from + plot.r(i, 10) * CHUNK, if i % 2 == 0 { -1.0 } else { 1.0 });
        let x = side * (15.2 + plot.r(i, 11).powi(2) * 30.0);
        if !clear(plot, s) {
            continue;
        }
        let y = plot.land(x, s);
        let (size, seed) = (0.4 + plot.r(i, 12) * 0.6, plot.seed(i + 100));
        let c = at(ROAD, x, y + 0.1, s);
        match i % 5 {
            0 | 1 => {
                let color = any(&LAYERS, plot.r(i, 14));
                plot.m().blob(c, v(1.7, 1.1, 1.4) * size, 0.55, seed, color);
            }
            2 => {
                let mut it = Shape::new();
                agave(&mut it, 0.9 + size * 0.5, seed);
                plot.put(&it, x, y, s, plot.r(i, 15) * TAU);
            }
            _ => {
                let color = any(&[0xA8A05E, 0x8E9A62, 0xC2A765], plot.r(i, 14));
                bush(plot.m(), c, size * 0.8, seed, color);
            }
        }
    }
    // Towers of rock, far off where the walls draw back.
    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        let (i, s) = (i as i32, plot.from + plot.r(i as i32, 40) * CHUNK);
        let x = side * (110.0 + plot.r(i, 41) * 90.0);
        if plot.r(i, 42) < 0.45 || !clear(plot, s) {
            continue;
        }
        let y = plot.land(x, s) - 2.0;
        let (mut it, wide, high) = (Shape::new(), 9.0 + plot.r(i, 43) * 13.0, 5.0 + plot.r(i, 44) * 4.0);
        for k in 0..7 {
            let k = k as f32;
            let r = wide * if k < 1.0 { 1.35 } else { 1.0 - 0.03 * k + 0.08 * plot.r(i, 45 + k as i32) };
            it.column(v(0.0, k * high, 0.0), high, (r, r * 0.95), 9, LAYERS[k as usize % LAYERS.len()]);
        }
        plot.put(&it, x, y, s, plot.r(i, 53) * TAU);
    }
    if plot.n.rem_euclid(6) == 4 && clear(plot, plot.from + 60.0) {
        const ADS: [Ad; 4] = [
            Ad { icon: Icon::Pump, face: Face::Slab, big: "LAST GAS", mid: "For 4 km", small: "EVERY 4 KM", colors: [0xC4532F, 0xF5B82E, PAINT, 0x2F6F78] },
            Ad { icon: Icon::Eye, face: Face::Cinema, big: "Scenic View", mid: "PLEASE DON'T LOOK", small: "AT THIS SPEED", colors: [0x2F6F78, 0x3E8890, PAINT, 0xF5B82E] },
            Ad { icon: Icon::Cactus, face: Face::West, big: "Cactus Petting", mid: "OPEN DAILY", small: "BANDAGES EXTRA", colors: [0xE2A23C, 0xEDB658, 0x4A2E3E, 0xFFF3DA] },
            Ad { icon: Icon::Echo, face: Face::Deco, big: "ECHO POINT", mid: "Point", small: "POINT", colors: [0x7A4A8C, 0xF5B82E, PAINT, 0xE0733C] },
        ];
        let which = plot.n.div_euclid(6).rem_euclid(ADS.len() as i64) as usize;
        let mut sign = Shape::new();
        billboard(&mut sign, &ADS[which], [1, 0, 2, 1][which]);
        let s = plot.from + 60.0;
        plot.put(&sign, 21.0, 0.0, s, -0.32);
    }
}

/// A bow of rock that the road goes through.
fn arch(plot: &mut Plot, s: f32) {
    for i in 0..=12 {
        let turn = i as f32 / 12.0 * PI;
        let foot = 1.0 - turn.sin();
        let c = at(ROAD, turn.cos() * 21.5, turn.sin() * 17.0 - 2.0, s + 2.0 * (i as f32 * 1.7).sin());
        let size = v(4.0 + 1.6 * foot, 4.2, 5.0 + 2.0 * foot);
        let (seed, color) = (plot.seed(i + 500), LAYERS[(i % 3) as usize]);
        plot.m().blob(c, size, 0.5, seed, color);
    }
}

// -------------------------------------------------------------- The mountain

/// Where the hill is up there: 1 for all of it on the right, -1 on the left. Now and then they change over.
fn lean(u: f32) -> f32 {
    ((u / 640.0 + 0.4).sin() * 2.2).clamp(-1.0, 1.0)
}

/// The side of the hill. The other one looks out over the valley.
fn hill(u: f32) -> f32 {
    if lean(u) >= 0.0 { 1.0 } else { -1.0 }
}

/// Where the pagoda stands, once a lap: which chunk, and how far from the road.
const PAGODA: (i64, f32) = (21, 58.0);

/// Midnight Spiral where it is highest: cedars before a paler hill, maples under the lamps.
fn mountain(plot: &mut Plot) {
    let clear = |plot: &Plot, s: f32| plot.inside(s) < -58.0;
    let middle = plot.from + 50.0;
    let star = (plot.n.rem_euclid(COUNT) == PAGODA.0 && clear(plot, middle)).then(|| hill(plot.far(middle)) * PAGODA.1);
    // Nothing grows in front of it.
    let open = |x: f32, s: f32| star.is_none_or(|at| x * at < 0.0 || (s - middle).abs() > 30.0);
    // At even distances along the road, which makes the speed felt.
    let red = matches!(plot.n.rem_euclid(7), 2 | 3 | 6);
    let mut n = 0;
    for s in plot.every(12.5, 4.0) {
        for side in [-1.0, 1.0] {
            n += 1;
            let x = side * (19.8 + plot.r(n, 2) * 4.6);
            if !clear(plot, s) || plot.r(n, 1) < 0.2 || !open(x, s) {
                continue;
            }
            let mut tree = Shape::new();
            if red && plot.r(n, 3) < 0.45 {
                spiral::maple(&mut tree, 1.1 + plot.r(n, 4) * 0.6, plot.seed(n));
            } else {
                spiral::cedar(&mut tree, 0.9 + plot.r(n, 4) * 0.8, plot.seed(n), false);
            }
            plot.put(&tree, x, plot.land(x, s) - 0.1, s, plot.r(n, 5) * TAU);
        }
    }
    // The woods up the hill and down in the valley.
    for i in 0..44 {
        let (s, side) = (plot.from + plot.r(i, 20) * CHUNK, if i % 2 == 0 { -1.0 } else { 1.0 });
        let x = side * (27.0 + plot.r(i, 21).powi(2) * 150.0);
        if !clear(plot, s) || !open(x, s) {
            continue;
        }
        let mut tree = Shape::new();
        spiral::cedar(&mut tree, 1.0 + plot.r(i, 22) * 0.9, plot.seed(i + 200), x.abs() > 60.0);
        plot.put(&tree, x, plot.land(x, s) - 0.2, s, plot.r(i, 23) * TAU);
    }
    if let Some(x) = star {
        let mut it = Shape::new();
        spiral::pagoda(&mut it);
        plot.put(&it, x, plot.land(x, middle) + 1.5, middle, 0.0);
    }
}

// ------------------------------------------------------------ The boulevard

/// How far out the promenade goes, where the sand begins.
const PROMENADE: f32 = 19.4;
/// Front of the hotels, from the middle of the road: as far behind the wall as on Beach Boulevard.
const HOTELS: f32 = HALF_ROAD + 14.5;
/// The chunk in which the big wheel stands, once a lap.
const WHEEL: i64 = 14;

/// Beach Boulevard: palms in rows, pastel hotels on the left, the beach on the right.
fn boulevard(plot: &mut Plot) {
    let clear = |plot: &Plot, s: f32| plot.inside(s) < -62.0;
    let level = |s: f32| SEA - ROAD.elevation(s);
    let mut n = 0;
    for s in plot.every(25.0, 6.0) {
        n += 1;
        let palm = |plot: &mut Plot, x: f32, s: f32, k: i32, size: f32| {
            if !clear(plot, s) {
                return;
            }
            let mut tree = Shape::new();
            place::palm(&mut tree, (1.0 + plot.r(n, k) * 0.25) * size, plot.seed(n * 7 + k));
            plot.put(&tree, x, plot.land(x, s), s, plot.r(n, k + 1) * TAU);
        };
        palm(plot, -(HALF_ROAD + 3.4), s, 1, 1.0 + plot.r(n, 3) * 0.3);
        palm(plot, HALF_ROAD + 5.4, s + 12.5, 4, 1.0 + plot.r(n, 6) * 0.25);
        if n % 3 == 0 {
            palm(plot, -(HALF_ROAD + 9.4), s + 12.5, 7, 0.75);
        }
    }
    // Hotels side by side, each with its name on the roof.
    let (mut s, mut i) = (plot.from + 2.0, 0);
    loop {
        i += 1;
        let wide = 17.0 + (plot.r(i, 30) * 5.0).floor() * 2.5;
        // On the inside of a bend they need more room to stand side by side.
        let room = 1.0 / (1.0 + ROAD.curvature(s + wide / 2.0) * HOTELS).clamp(0.6, 1.0);
        let step = (wide + 5.0 + plot.r(i, 31) * 7.0) * room;
        if s + step > plot.from + CHUNK {
            break;
        }
        let middle = s + wide * room / 2.0;
        s += step;
        if !clear(plot, middle - wide / 2.0) || !clear(plot, middle + wide / 2.0) {
            continue;
        }
        let which = (plot.n * 3 + i64::from(i)) * 5;
        let floors = 2 + (plot.r(i, 32) * plot.r(i, 33) * 6.0) as i32 + i32::from(which % 4 == 2) * 2;
        let mut it = Shape::new();
        beach::props::hotel(&mut it, beach::props::NAMES[which.rem_euclid(beach::props::NAMES.len() as i64) as usize], (wide, 14.0, floors), plot.seed(i + 30));
        plot.face(&it, -HOTELS, middle);
    }
    // Taller ones a few streets back, plain and pale.
    for i in 0..2 {
        let s = plot.from + 25.0 + i as f32 * 50.0 + plot.r(i, 40) * 20.0;
        if !clear(plot, s) || plot.r(i, 41) < 0.25 {
            continue;
        }
        let (w, h) = (16.0 + plot.r(i, 42) * 14.0, 22.0 + plot.r(i, 43) * plot.r(i, 44) * 46.0);
        let mut it = Shape::new();
        it.block((0.0, h), (w / 2.0, -14.0, 0.0), (w / 2.0, -14.0, 0.0), any(&beach::props::PASTEL, plot.r(i, 45)));
        it.block((h, h + 1.0), (w / 2.0 + 0.4, -14.4, 0.4), (w / 2.0 + 0.4, -14.4, 0.4), beach::WHITE);
        for f in 0..(h / 4.4) as i32 {
            it.cube(v(0.0, 3.0 + f as f32 * 4.4, 0.02), v(w - 2.0, 1.8, 0.2), 0x8FBFCF);
        }
        plot.face(&it, -(HALF_ROAD + 52.0 + plot.r(i, 46) * 55.0), s);
    }
    let wheel = plot.n.rem_euclid(COUNT) == WHEEL && clear(plot, plot.from + 50.0);
    // Parasols in the sand, in the colors of the place, and somebody who watches the water.
    for i in 0..9 {
        let s = plot.from + plot.r(i, 50) * CHUNK;
        let x = PROMENADE + 3.5 + plot.r(i, 51) * 15.0;
        let y = plot.land(x, s);
        if !clear(plot, s) || y < level(s) + 0.5 || wheel && (s - plot.from - 50.0).abs() < 14.0 {
            continue;
        }
        let mut it = Shape::new();
        beach::props::parasol(&mut it, any(&beach::BRIGHT, plot.r(i, 52)));
        let tilt = Quat::from_rotation_z(0.18) * Quat::from_rotation_y(plot.r(i, 53) * TAU);
        plot.m().add(&it, Transform::from_translation(at(ROAD, x, y, s)).with_rotation(tilt).with_scale(Vec3::splat(1.5)));
    }
    if plot.n.rem_euclid(4) == 1 && !wheel {
        let (x, s) = (PROMENADE + 9.0, plot.from + 50.0);
        let y = plot.land(x, s);
        if clear(plot, s) && y > level(s) + 0.8 {
            let mut it = Shape::new();
            beach::props::lifeguard(&mut it, any(&beach::BRIGHT, plot.r(1, 54)));
            plot.put(&it, x, y, s, 0.0);
        }
    }
    if wheel {
        // On its piece of the pier, out over the water, so that no cabin hangs over the lanes.
        let out = beach::pier::RADIUS + 3.6;
        plot.put(&beach::pier::wheel(out), PROMENADE + out, 0.06, plot.from + 50.0, 0.0);
    }
}

// ----------------------------------------------------------- The rough side

/// Front of the houses, from the middle of the road, and where the poles stand.
const STREET: (f32, f32) = (19.4, 18.2);
/// Meters from one pole to the next: three in a chunk.
const POLES: f32 = CHUNK / 3.0;
/// The chunk with the wall that the block is proud of, once a lap.
const WALL: i64 = 23;

/// Rough Side: its storefronts wall to wall, poles with too many wires, and palms far above all of it.
fn rough_side(plot: &mut Plot) {
    let clear = |plot: &Plot, s: f32, x: f32| plot.inside(s) < if x > 30.0 { -75.0 } else { -62.0 };
    let middle = plot.from + 50.0;
    let star = plot.n.rem_euclid(COUNT) == WALL && clear(plot, middle, 40.0);
    let mut n = 0;
    for side in [-1.0_f32, 1.0] {
        let mut s = plot.from + 1.0;
        let mut last = usize::MAX;
        loop {
            n += 1;
            // No flats over their own parking here: nobody would see the cars.
            // And a painted warehouse only now and then, or the wall would be one of many.
            let kind = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2][(plot.r(n, 1) * 16.0) as usize % 16];
            let w = [13.0 + plot.r(n, 2) * 6.0, 15.0 + plot.r(n, 2) * 6.0, 20.0 + plot.r(n, 2) * 6.0][kind];
            // Along the inside of a bend there is less room than the distance says.
            let long = w / (1.0 - ROAD.curvature(s + w / 2.0) * side * STREET.0).clamp(0.6, 1.0) + 0.8;
            if s + long > plot.from + CHUNK {
                break;
            }
            let mid = s + long / 2.0;
            s += long;
            // The wall stands alone, turned to whoever comes.
            if !clear(plot, mid, STREET.0) || star && side < 0.0 && (mid - middle).abs() < 26.0 {
                continue;
            }
            let seed = plot.seed(n);
            let mut it = Shape::new();
            match kind {
                0 => {
                    let mut which = (plot.r(n, 3) * rough::shops::SHOPS.len() as f32) as usize % rough::shops::SHOPS.len();
                    if which == last {
                        which = (which + 5) % rough::shops::SHOPS.len();
                    }
                    last = which;
                    rough::shops::shop_front(&mut it, &rough::shops::SHOPS[which], w, seed);
                }
                1 => rough::shops::tenement(&mut it, w, seed),
                _ => rough::shops::warehouse(&mut it, w, seed),
            }
            plot.face(&it, side * STREET.0, mid);
            // Behind the front row, roofs and windows of the next street.
            if kind != 1 {
                let mut far = Shape::new();
                rough::shops::back_row(&mut far, w + 1.0, seed);
                plot.face(&far, side * (STREET.0 + 24.0 + (n % 3) as f32 * 0.5), mid);
            }
        }
    }
    if star {
        let mut it = Shape::new();
        rough::wall::build(&mut it);
        plot.put(&it, -(STREET.0 + 9.0), 0.0, middle, FRAC_PI_2 - 0.62);
    }
    // Poles at the same places in every chunk, so that the wires go on from one to the next.
    let (pole, lamp) = (rough::pole(), rough::lamp_post());
    for (side, first, lamps, palms) in [(-1.0_f32, 8.0, [20.0, 70.0], [30.0, 88.0]), (1.0, 21.0, [45.0, 95.0], [8.0, 68.0])] {
        let place = |s: f32| Transform::from_translation(at(ROAD, side * STREET.1, 0.0, s)).with_rotation(facing(ROAD, s, 0.0));
        // None in front of the wall: the wires go on past it.
        let stands = |plot: &Plot, s: f32| plot.inside(s) < -58.0 && !(star && side < 0.0 && (s - middle).abs() < 16.0);
        for k in 0..3 {
            let s = plot.from + first + k as f32 * POLES;
            if !stands(plot, s) {
                continue;
            }
            plot.m().add(&pole, place(s));
            if let Some(last) = [s - POLES, s - 2.0 * POLES].into_iter().find(|s| stands(plot, *s)) {
                for (y, x) in rough::WIRES {
                    rough::wire(plot.m(), place(last) * v(x, y, 0.0), place(s) * v(x, y, 0.0), 0.9);
                }
            }
        }
        for (k, s) in lamps.into_iter().enumerate() {
            let s = plot.from + s;
            if plot.inside(s) < -12.0 {
                plot.face(&lamp, side * 14.3, s);
            }
            // A mile of trunk with a small mop on top, between them.
            let (s, k) = (plot.from + palms[k], k as i32 * 2 + i32::from(side > 0.0));
            if clear(plot, s, 0.0) {
                let mut tree = Shape::new();
                rough::palm(&mut tree, 11.0 + plot.r(k, 61) * 8.0, plot.seed(k + 500));
                plot.put(&tree, side * 16.7, 0.0, s, plot.r(k, 62) * TAU);
            }
        }
    }
}

// ------------------------------------------------------------------ The city

fn city(plot: &mut Plot) {
    let clear = |plot: &Plot, s: f32, x: f32| plot.inside(s) < if x > 30.0 { -75.0 } else { -62.0 };
    let mut n = 0;
    // Shops along the road, then ever taller houses behind.
    for (row, front) in [19.4, 43.0, 74.0, 116.0].into_iter().enumerate() {
        for side in [-1.0_f32, 1.0] {
            let mut s = plot.from + 1.0;
            loop {
                n += 1;
                let grow = 1.0 + row as f32 * 0.3;
                let (w, d) = ((9.0 + plot.r(n, 1) * 7.0) * grow, (11.0 + plot.r(n, 2) * 5.0) * grow);
                // The inside of a bend has less room.
                let room = 1.0 + front * side * ROAD.curvature(s).signum().max(0.0) * ROAD.curvature(s).abs();
                let step = (w + if plot.r(n, 5) < 0.25 { 5.0 } else { 0.8 }) * room.max(1.0);
                if s + step > plot.from + CHUNK {
                    break;
                }
                let mid = s + w / 2.0;
                s += step + if row == 3 { 9.0 } else { 0.0 };
                if !clear(plot, mid, front) || row == 0 && plot.r(n, 6) < 0.12 {
                    continue;
                }
                let floors = match row {
                    0 => 2 + (plot.r(n, 3).powi(2) * 8.0) as i32,
                    1 => 4 + (plot.r(n, 3) * 10.0) as i32,
                    _ => 8 + (plot.r(n, 3) * plot.r(n, 4) * (20.0 + row as f32 * 8.0)) as i32,
                };
                let mut it = Shape::new();
                spiral::building(&mut it, (w, d, floors), plot.seed(n), (row == 0).then_some(side));
                plot.face(&it, side * front, mid);
            }
        }
    }
    for (i, s) in plot.every(20.0, 5.0).enumerate() {
        let i = i as i32;
        for side in [-1.0_f32, 1.0] {
            if clear(plot, s, 0.0) && plot.n.rem_euclid(4) < 2 {
                let mut tree = Shape::new();
                rough::palm(&mut tree, 9.0 + plot.r(i, 61) * 5.0, plot.seed(i + 500));
                plot.put(&tree, side * 16.4, 0.0, s + side * 3.0, plot.r(i, 62) * TAU);
            }
        }
    }
    if plot.n.rem_euclid(5) == 3 && clear(plot, plot.from + 60.0, 40.0) {
        const SIGNS: [(Icon, &str, &str); 6] = [
            (Icon::Moon, "SLEEP IS FOR SUNDAYS", "OPEN ALL NIGHT"),
            (Icon::Umbrella, "INSURANCE?", "ASK A FRIEND"),
            (Icon::Star, "YOU ARE HERE", "NOT FOR LONG"),
            (Icon::Eye, "BLINK", "TWICE FOR LEFT"),
            (Icon::Bowl, "NOODLES 24/7", "FORKS ON REQUEST"),
            (Icon::Mirror, "LOST A MIRROR?", "WE HAVE 400"),
        ];
        let (what, big, small) = SIGNS[plot.n.div_euclid(5).rem_euclid(SIGNS.len() as i64) as usize];
        let side = if plot.r(3, 70) < 0.5 { -1.0 } else { 1.0 };
        let colors = (any(&NEON, plot.r(3, 71)), any(&[NEON[1], NEON[3], NEON[0]], plot.r(3, 72)));
        let mut sign = Shape::new();
        for x in [-5.0, 5.0] {
            sign.rod(v(x, 0.0, -0.5), v(x, 13.0, -0.5), 0.22, 7, 0x4C4A80);
        }
        signs::night(&mut sign, v(0.0, 13.0, 0.25), (15.0, 5.6), what, (big, small), colors);
        plot.put(&sign, side * 23.0, 0.0, plot.from + 60.0, -side * 0.3);
    }
}

/// Lights along the road, and their pools on the ground. Every chunk knows those of
/// its neighbors, so that no pool of light ends where a chunk does.
fn lamps(plot: &mut Plot) {
    let mut all = Vec::new();
    if plot.covered {
        for s in plot.every(20.0, -10.0).chain([plot.from + 90.0, plot.from + 110.0]) {
            for x in [-6.4, 6.4] {
                all.push(Lamp { place: at(ROAD, x, 7.0, s), color: glow(plot, s), wide: 0.4, reach: 12.0 });
            }
        }
    } else if plot.night() {
        // In the mountains they are the color of old streetlights, and only where the road looks out over the valley.
        let old = plot.theme == Theme::Mountain;
        let mut post = Shape::new();
        spiral::street_lamp(&mut post, if old { spiral::AMBER } else { COOL });
        for s in [-10.0_f32, 23.0, 57.0, 90.0, 123.0] {
            for side in [-1.0, 1.0] {
                let s = plot.from + s + if side > 0.0 { 6.0 } else { -6.0 };
                if plot.inside(s) > -12.0 || old && side == hill(plot.far(s)) {
                    continue;
                }
                if (plot.from..plot.from + CHUNK).contains(&s) {
                    plot.face(&post, side * 14.4, s);
                }
                let (color, wide) = if old { (spiral::AMBER, 0.7) } else { (0xFFD9A0, 0.5) };
                all.push(Lamp { place: at(ROAD, side * 11.2, 7.9, s), color, wide, reach: 13.0 });
            }
        }
    }
    plot.piece.lamps = all;
}

// ------------------------------------------------------------ Over the road

/// Signs and bridges. They are what one passes under, which is felt the most.
fn over_the_road(plot: &mut Plot) {
    let s = plot.from + 50.0;
    if plot.inside(s) > -70.0 || plot.n < 2 {
        return;
    }
    let night = plot.night();
    match plot.n.rem_euclid(COUNT) {
        14 | 28 if plot.theme == Theme::Canyon => arch(plot, s),
        14 if plot.theme == Theme::Coast => {
            let mut it = Shape::new();
            let floor: Vec<f32> = (-60..=80).map(|x| plot.land(x as f32, s)).collect();
            place::aqueduct(&mut it, |x| if x.abs() < 16.0 { 0.0 } else { floor[(x as i32 + 60).clamp(0, 140) as usize] });
            plot.put(&it, 0.0, 0.0, s, 0.0);
        }
        i if i % 9 == 7 => {
            // A road over ours.
            let it = overpass(plot.n.div_euclid(9).rem_euclid(4) as usize, night.then(|| NEON[(plot.n.rem_euclid(3) * 2) as usize % 6]));
            plot.put(&it, 0.0, 0.0, s, 0.12);
        }
        i if i % 5 == 2 => gantry(plot, s),
        _ => {}
    }
}

/// Slab, girders and a parapet, and on the front a few words of no use.
pub fn overpass(which: usize, neon: Option<Rgb>) -> Shape {
    const WORDS: [[&str; 2]; 4] = [["LOW CLUBS ONLY", "HIGH BALLS WELCOME"], ["THIS BRIDGE", "GOES SOMEWHERE ELSE"], ["DUCK", "OR DO NOT. YOU FIT."], ["SHADE", "COURTESY OF THE CITY"]];
    let night = neon.is_some();
    let tone = if night { NIGHT_CONCRETE } else { CONCRETE };
    let (steel, dark, cap) = if night { (0x4F4C80, 0x5E5C8C, 0x8E8CB8) } else { (0x2F7F86, 0xBFA08F, 0xF3E3CC) };
    let mut it = Shape::new();
    it.cube(v(0.0, 9.05, 0.0), v(70.0, 0.5, 11.0), tone[0]);
    // Steel below, back from the edge, so that the slab throws a shadow on it.
    for z in [-4.3, -1.45, 1.45, 4.3] {
        it.cube(v(0.0, 8.42, z), v(66.0, 0.76, 0.24), steel);
        it.cube(v(0.0, 8.08, z), v(66.0, 0.1, 0.62), steel);
        for i in -8..=8 {
            it.cube(v(i as f32 * 4.0, 8.46, z), v(0.14, 0.66, 0.5), steel);
        }
    }
    for side in [-1.0, 1.0] {
        // Fields between posts, under a coping that sticks out.
        it.cube(v(0.0, 9.78, side * 5.3), v(70.0, 0.96, 0.26), dark);
        for i in -14..=14 {
            it.cube(v(i as f32 * 2.5, 9.78, side * 5.36), v(0.42, 0.96, 0.42), tone[1]);
        }
        it.cube(v(0.0, 10.36, side * 5.36), v(70.0, 0.2, 0.66), cap);
        // Lamps for those up there.
        for x in [-24.0, -8.0, 8.0, 24.0] {
            it.rod(v(x, 10.4, side * 5.36), v(x, 14.2, side * 5.36), 0.09, 6, steel);
            it.rod(v(x, 14.2, side * 5.36), v(x, 14.5, side * 3.9), 0.07, 5, steel);
            it.cube(v(x, 14.46, side * 3.7), v(0.34, 0.14, 0.8), steel);
            if night {
                it.glowing().cube(v(x, 14.36, side * 3.7), v(0.26, 0.05, 0.66), WARM).lit();
            }
        }
    }
    for x in [-16.2, 16.2] {
        for z in [-3.2, 3.2] {
            it.column(v(x, -4.0, z), 11.4, (0.8, 0.8), 10, tone[1]);
            it.column(v(x, 6.9, z), 0.55, (0.84, 1.15), 10, tone[0]);
            // Paint where cars might touch it.
            it.column(v(x, 0.3, z), 1.1, (0.86, 0.86), 10, if night { 0x6B6A96 } else { ACCENT });
        }
        it.block_at(x, (7.45, 8.03), (1.0, -4.3, 4.3), (1.25, -5.0, 5.0), tone[1]);
    }
    for x in [-33.0, 33.0] {
        it.block_at(x, (-5.0, 8.75), (4.5, -6.0, 6.0), (2.4, -5.45, 5.45), tone[1]);
    }
    let [big, small] = WORDS[which % WORDS.len()];
    let (c, size, corner) = (v(0.0, 9.75, 5.98), (15.0, 2.3), Corner::Round(0.35));
    for x in [-5.0, 5.0] {
        it.cube(v(x, 9.75, 5.68), v(0.3, 1.5, 0.4), steel);
    }
    let (back, ink) = if night { (0x201C44, neon.unwrap()) } else { (0x24717A, PAINT) };
    signs::board(&mut it, c, size, corner, (0.16, 0.0), if night { 0x4C4A80 } else { PAINT }, back);
    if night {
        signs::tube(&mut it, c + Vec3::Z * 0.02, size, corner, 0.14, 0.07, ink);
        signs::neon(&mut it, Face::Tube, big, c + v(0.0, 0.36, 0.03), 1.25, 13.4, NEON[4]);
        signs::neon(&mut it, Face::Tube, small, c + v(0.0, -0.58, 0.03), 0.8, 13.0, ink);
    } else {
        signs::rim(&mut it, c + Vec3::Z * 0.02, size, corner, 0.1, 0.07, PAINT);
        signs::write(&mut it, Face::Road, big, c + v(0.0, 0.38, 0.03), 1.5, 13.6, ink);
        signs::write(&mut it, Face::Road, small, c + v(0.0, -0.62, 0.03), 0.92, 13.2, 0xF7D98A);
    }
    it.lit();
    it
}

fn gantry(plot: &mut Plot, s: f32) {
    const SIGNS: [[&str; 2]; 9] = [
        ["LEFT LANES: LATE", "RIGHT LANES: LATER"],
        ["ZIPPER MERGE", "MIND YOUR FINGERS"],
        ["NO EXIT", "FOR A VERY LONG TIME"],
        ["ALL DESTINATIONS", "STRAIGHT ON"],
        ["GAPS AHEAD", "PLEASE SHARE"],
        ["KEEP CALM", "KEEP LEFT, KEEP RIGHT"],
        ["YOUR SPEED:", "RUDE"],
        ["NEXT REST AREA", "SOMEDAY"],
        ["ENDS", "NOT YET"],
    ];
    let [big, small] = SIGNS[plot.n.div_euclid(5).rem_euclid(SIGNS.len() as i64) as usize];
    let night = plot.night();
    let steel = if night { 0x6B6A96 } else { 0x5B4F75 };
    let mut m = Shape::new();
    let x = HALF_ROAD + 1.1;
    for side in [-1.0, 1.0] {
        m.cube(v(side * x, 3.8, 0.0), v(0.42, 8.6, 0.42), steel);
    }
    for y in [6.7, 8.0] {
        m.cube(v(0.0, y, 0.0), v(x * 2.0, 0.2, 0.2), steel);
    }
    for i in 0..14 {
        let from = -x + i as f32 * x / 7.0;
        let (a, b) = if i % 2 == 0 { (6.7, 8.0) } else { (8.0, 6.7) };
        m.rod(v(from, a, 0.0), v(from + x / 7.0, b, 0.0), 0.06, 4, steel);
    }
    let (back, ink) = if night { (0x201C44, NEON[0]) } else { (0x2F6B55, PAINT) };
    let (c, size, corner) = (v(3.2, 7.6, 0.35), (12.8, 3.2), Corner::Round(0.45));
    let (d, small_size) = (v(-7.4, 7.6, 0.35), (4.3, 3.2));
    // The number of the exit sits on top, as if there were one.
    let tab = v(7.4, 9.48, 0.33);
    signs::board(&mut m, tab, (3.6, 0.9), Corner::Round(0.2), (0.16, 0.08), PAINT, back);
    signs::board(&mut m, c, size, corner, (0.2, 0.0), if night { 0x4C4A80 } else { PAINT }, back);
    signs::board(&mut m, d, small_size, corner, (0.2, 0.0), if night { 0x4C4A80 } else { DARK }, if night { back } else { ACCENT });
    let exit = format!("EXIT {}", ["0", "19", "19 B", "NONE", "SOON"][plot.n.rem_euclid(5) as usize]);
    if night {
        signs::tube(&mut m, c + Vec3::Z * 0.02, size, corner, 0.16, 0.07, ink);
        signs::tube(&mut m, d + Vec3::Z * 0.02, small_size, corner, 0.16, 0.07, NEON[1]);
        signs::neon(&mut m, Face::Tube, big, c + v(0.0, 0.52, 0.03), 1.55, 11.4, NEON[4]);
        signs::neon(&mut m, Face::Tube, small, c + v(0.0, -0.72, 0.03), 1.05, 11.2, ink);
        m.glowing();
        signs::write(&mut m, Face::Tube, &exit, tab + Vec3::Z * 0.03, 0.66, 3.0, NEON[1]);
    } else {
        signs::rim(&mut m, c + Vec3::Z * 0.02, size, corner, 0.12, 0.07, PAINT);
        signs::rim(&mut m, d + Vec3::Z * 0.02, small_size, corner, 0.12, 0.07, DARK);
        signs::write(&mut m, Face::Road, big, c + v(0.0, 0.55, 0.03), 1.95, 11.6, ink);
        m.cube(c + v(0.0, -0.22, 0.01), v(11.6, 0.05, 0.03), ink);
        signs::write(&mut m, Face::Road, small, c + v(0.0, -0.82, 0.03), 1.25, 11.2, 0xF7D98A);
        signs::write(&mut m, Face::Road, &exit, tab + Vec3::Z * 0.03, 0.8, 3.0, PAINT);
    }
    // Arrows down to the lanes for people in a hurry.
    for x in [-1.0, 1.0] {
        signs::arrow(&mut m, d + v(x, 0.0, 0.03), 2.1, -FRAC_PI_2, if night { NEON[1] } else { DARK });
    }
    m.lit();
    plot.put(&m, 0.0, 0.0, s, 0.0);
}

// ----------------------------------------------------------------- The tunnel

/// Half the opening: across and up, from the foot of the wall to the middle of the roof.
const OPENING: [(f32, f32); 4] = [(EDGE, 0.0), (EDGE + 0.35, 4.4), (10.4, 7.6), (0.0, 7.9)];

/// The light in there turns from that of the one scenery to that of the other.
fn glow(plot: &Plot, s: f32) -> Rgb {
    let into = if s > LAP / 2.0 { s - TUNNEL.0 } else { s + LAP - TUNNEL.0 };
    let lap = (plot.n + COUNT / 2).div_euclid(COUNT);
    let end = |lap: i64| match theme(lap, plot.begins) {
        Theme::City => NEON[0],
        Theme::Mountain => spiral::AMBER,
        _ => WARM,
    };
    let ends = [end(lap - 1), 0xE59CFF, end(lap)];
    ends[((into / (LAP - TUNNEL.0 + TUNNEL.1) * 3.0) as usize).min(2)]
}

fn tunnel(plot: &mut Plot) {
    let tones: [Rgb; 3] = if plot.night() { [0x8A86B4, 0x5A568C, 0x3F3B6C] } else { [0xD6B9AC, 0x8C7391, 0x5B4C74] };
    for i in 0..20 {
        let s = (plot.from + i as f32 * 5.0, plot.from + (i + 1) as f32 * 5.0);
        // A paler rib every so often, which is what rushes by.
        let rib = i % 4 == 0;
        for (k, p) in OPENING.windows(2).enumerate() {
            let color = if rib && k < 2 { tones[0] } else if k == 0 { tones[(i / 2 % 2) as usize] } else { tones[2] };
            plot.m().indoors();
            plot.strip((p[0].0, p[1].0), (p[0].1, p[1].1), s, color);
            plot.strip((-p[1].0, -p[0].0), (p[1].1, p[0].1), s, color);
        }
        plot.m().surface(Surface::Lit);
        let color = glow(plot, s.0);
        plot.m().glowing();
        for side in [-1.0_f32, 1.0] {
            // Along the walls without a gap, and under the roof with one.
            let x = side * (EDGE + 0.02);
            let y = if side < 0.0 { (1.28, 1.12) } else { (1.12, 1.28) };
            plot.strip((x, x), y, s, color);
            if i % 2 == 0 {
                let x = side * 6.4;
                plot.strip((x + 0.36, x - 0.36), (7.5, 7.5), (s.0, s.1 - 0.4), color);
            }
        }
        plot.m().surface(Surface::Lit);
        if i % 2 == 0 {
            for side in [-1.0, 1.0] {
                let c = at(ROAD, side * 6.4, 7.62, s.0 + 2.3);
                let turn = facing(ROAD, s.0, 0.0);
                let mut it = Shape::new();
                it.cube(Vec3::ZERO, v(1.0, 0.2, 5.0), DARK);
                plot.m().add(&it, Transform::from_translation(c).with_rotation(turn));
            }
        }
    }
}

/// The face of the hill with the opening in it. It says what comes behind.
fn portal(plot: &mut Plot) {
    let lap = plot.n.div_euclid(COUNT);
    let place = plot.n.rem_euclid(COUNT);
    let (first, last) = ((TUNNEL.0 / CHUNK) as i64, (TUNNEL.1 / CHUNK) as i64);
    // One belongs to the chunk before the tunnel, the other to the one after it.
    let (s, turn, title) = if lap >= 0 && place == first - 1 {
        (TUNNEL.0, 0.0, match theme(lap + 1, plot.begins) {
            Theme::City => "NIGHT SHIFT",
            Theme::Mountain => "MIDNIGHT",
            Theme::Canyon => "DAYBREAK",
            Theme::Boulevard => "HIGH NOON",
            Theme::Rough => "RUSH HOUR",
            Theme::Coast => "GOLDEN HOUR",
        })
    } else if lap > 0 && place == last {
        (TUNNEL.1, PI, "BACK THERE")
    } else {
        return;
    };
    let night = plot.night();
    let tone = if night { NIGHT_CONCRETE } else { CONCRETE };
    let mut m = Shape::new();
    // Slightly in front, or the land would show through.
    let z = 0.5;
    let (wide, high) = (21.5, 15.2);
    let around = |out: f32| OPENING.map(|(x, y)| (if x > 0.0 { x + out * if y < 5.0 { 1.0 } else { 0.6 } } else { x }, if y > 5.0 { y + out } else { y }));
    let (inner, rim) = (around(0.0), around(0.55));
    for side in [-1.0_f32, 1.0] {
        let p = |(x, y): (f32, f32), z: f32| v(side * x, y, z);
        let mut quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Rgb| {
            if side > 0.0 { m.quad(a, b, c, d, color) } else { m.quad(d, c, b, a, color) };
        };
        for k in 0..3 {
            let (a, b) = (rim[k], rim[k + 1]);
            // From the opening out to the edge of the wall.
            let to = |k: usize| [(wide, -1.0), (wide, 6.0), (wide * 0.62, high), (0.0, high)][k];
            quad(p(a, z), p(to(k), z), p(to(k + 1), z), p(b, z), tone[k % 2]);
            // And how thick it is.
            quad(p(inner[k], -0.4), p(inner[k], z + 0.1), p(inner[k + 1], z + 0.1), p(inner[k + 1], -0.4), tone[1]);
        }
        let top = |k: usize| [(wide, -1.0), (wide, 6.0), (wide * 0.62, high), (0.0, high)][k];
        for k in 0..3 {
            quad(p(top(k), z), p(top(k), -3.0), p(top(k + 1), -3.0), p(top(k + 1), z), tone[1]);
        }
    }
    let color = glow(plot, s);
    m.glowing();
    for side in [-1.0_f32, 1.0] {
        for k in 0..3 {
            let p = |(x, y): (f32, f32)| v(side * x, y, z + 0.1);
            let q = [p(inner[k]), p(rim[k]), p(rim[k + 1]), p(inner[k + 1])];
            if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], color) } else { m.quad(q[3], q[2], q[1], q[0], color) };
        }
    }
    m.surface(Surface::Lit);
    let at = v(0.0, 11.5, z + 0.08);
    if night {
        for side in [-1.0f32, 1.0] {
            // Lines of light that come from the middle.
            for (k, long) in [(0, 9.5), (1, 8.0), (2, 6.5)] {
                let y = 12.6 - k as f32 * 1.1;
                m.glowing().cube(v(side * (wide * 0.62 - long * 0.12), y, z + 0.1), v(long * 0.22, 0.16, 0.06), color).lit();
            }
        }
        signs::neon(&mut m, Face::Tube, title, at, 4.6, 18.0, color);
    } else {
        signs::shaded(&mut m, Face::Deco, title, at, 4.4, 17.0, (DARK, 0xF2D3B4));
        for side in [-1.0, 1.0] {
            signs::icon(&mut m, Icon::Sun, at + v(side * 11.0, 0.0, 0.0), 2.6, (0xE0733C, DARK));
        }
    }
    plot.put(&m, 0.0, 0.0, s, turn);
}

#[cfg(test)]
mod tests {
    use super::{super::{AFAR, THEMES}, *};

    /// Triangles of a lap in the scenery of that number: of every third chunk, and of those with something big in them.
    /// Each as it is from near, from further away and from far away.
    fn weigh(which: usize) -> Vec<[usize; 3]> {
        // Not the first lap, which has no tunnel behind it.
        let lap = (THEMES.len() + which) as i64;
        (0..COUNT)
            .filter(|i| i % 3 == 0 || [WHEEL, PAGODA.0, WALL].contains(i))
            .map(|i| {
                let mut shape = chunk(lap * COUNT + i, 0).shape;
                shape.as_ground();
                [shape.triangles(), shape.from_afar(AFAR[0].1).triangles(), shape.from_afar(AFAR[1].1).triangles()]
            })
            .collect()
    }

    /// The city is the heaviest of the first three, and what a computer has to manage here. Run with
    /// `--nocapture` for the numbers.
    #[test]
    fn no_scenery_is_heavier_than_the_city() {
        let all: Vec<_> = (0..THEMES.len()).map(weigh).collect();
        let sum = |which: usize, version: usize| all[which].iter().map(|c| c[version]).sum::<usize>() / all[which].len();
        let most = |which: usize, version: usize| all[which].iter().map(|c| c[version]).max().unwrap_or(0);
        let city = THEMES.iter().position(|t| *t == Theme::City).unwrap();
        for (which, theme) in THEMES.iter().enumerate() {
            println!("{theme:?}: {:?} a chunk, at most {:?}", [0, 1, 2].map(|v| sum(which, v)), [0, 1, 2].map(|v| most(which, v)));
        }
        for which in [Theme::Mountain, Theme::Boulevard, Theme::Rough].map(|t| THEMES.iter().position(|o| *o == t).unwrap()) {
            for version in 0..3 {
                assert!(sum(which, version) <= sum(city, version), "{:?} from {version}", THEMES[which]);
                assert!(most(which, version) <= most(city, version), "the heaviest of {:?} from {version}", THEMES[which]);
            }
        }
    }

    /// Where a run begins only shifts the order: every scenery still comes once in six laps, in the same row.
    #[test]
    fn a_run_that_begins_later_has_the_sceneries_some_laps_on() {
        for begins in 0..protocol::SCENERIES {
            assert_eq!(theme(0, begins), THEMES[usize::from(begins)]);
            // Behind the start it looks as it does at the start.
            assert_eq!(theme(-1, begins), theme(0, begins));
            for lap in 0..8 {
                assert_eq!(theme(lap, begins), theme(lap + i64::from(begins), 0));
            }
        }
    }
}
