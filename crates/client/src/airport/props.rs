//! What the airport works with: the belt and its suitcases, the engine on test, the windsocks, the stairs, and what is
//! painted and set into the runway. All of it is in plain shapes for now.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;
use sim::airport::{BELT, BLAST, HALL, HUNG, LIFTS_OFF, RAMPS, TOUCHDOWN};
use sim::studio::{SIDES, floor};

use super::{AMBER, BLUE, CREAM, DARK, MINT, PAINT, ROAD, YELLOW, slab, there, v};
use crate::{art::{Rgb, Shape}, track::at};

/// Half as wide as the black of the belt, up to its yellow edges.
const BLACK: f32 = 3.45;
const EDGE: f32 = 3.7;
/// The mouth of the engine on test, and how high its middle is.
pub const MOUTH: (f32, f32, f32) = (-21.0, 3.0, (BLAST.0 + BLAST.1) / 2.0);
/// How far the windsocks are from the middle of the road, how high they hang, and where.
pub const SOCK: (f32, f32) = (14.5, 7.0);
pub const SOCKS: [f32; 2] = [1050.0, 1105.0];
/// The lamps along the middle of the runway.
pub const LAMPS: usize = 27;

pub fn lamp_at(i: usize) -> f32 {
    2215.0 + (LIFTS_OFF - 2215.0) * i as f32 / (LAMPS - 1) as f32
}

fn paint(m: &mut Shape, (x0, x1): (f32, f32), (a, b): (f32, f32), color: Rgb) {
    let p = |x: f32, s: f32| at(ROAD, x, PAINT, s);
    m.quad(p(x0, a), p(x1, a), p(x1, b), p(x0, b), color);
}

// ------------------------------------------------------------------- Belt

/// The black of the belt, its edges, and the hoods over both of its ends.
pub fn belt() -> Shape {
    let mut m = Shape::new();
    paint(&mut m, (-BLACK, BLACK), BELT, DARK);
    for side in [-1.0f32, 1.0] {
        let (a, b) = (side * BLACK, side * EDGE);
        paint(&mut m, (a.min(b), a.max(b)), BELT, YELLOW);
    }
    for s in [BELT.0, BELT.1] {
        m.add(&hood(), there(0.0, 0.0, s));
    }
    m
}

/// One chevron of the belt, pointing the way it runs.
pub fn slat() -> Shape {
    let mut m = Shape::new();
    let (wide, back, deep) = (BLACK - 0.35, 1.5, 0.75);
    for side in [-1.0f32, 1.0] {
        let p = |x: f32, z: f32| v(side * x, 0.0, z);
        let [a, b, c, d] = [p(0.0, 0.0), p(0.0, -deep), p(wide, back - deep), p(wide, back)];
        if side > 0.0 { m.quad(a, d, c, b, 0x7D869C) } else { m.quad(a, b, c, d, 0x7D869C) };
    }
    m
}

/// Half as wide and half as long as a hood.
const HOOD: (f32, f32) = (4.0, 6.0);

/// How high a camera at `x`, `s` may be over the road without being in a hood. It comes down gently on the way there, and
/// beside it is soon left alone.
pub fn headroom(x: f32, s: f32) -> f32 {
    let beside = (x.abs() - HOOD.0 - 0.3).max(0.0);
    // Its rubber strips hang a little lower than the rest.
    let under = |end: f32| HUNG - 0.5 + 3.0 * beside + 0.12 * ((s - end).abs() - HOOD.1 - 0.3).max(0.0);
    under(BELT.0).min(under(BELT.1))
}

/// Hides where the suitcases come from and go to. Tall cars and traffic pass below and beside it.
fn hood() -> Shape {
    let mut m = Shape::new();
    let ((wide, long), low, high) = (HOOD, HUNG, 7.2);
    for way in [-1.0f32, 1.0] {
        m.cube(v(way * (wide - 0.1), (low + high) / 2.0, 0.0), v(0.2, high - low, long * 2.0), YELLOW);
        m.cube(v(0.0, (low + high) / 2.0 + 0.2, way * (long - 0.1)), v(wide * 2.0 - 0.4, high - low - 0.4, 0.2), YELLOW);
        for k in 0..10 {
            m.cube(v((k as f32 - 4.5) * 0.74, low + 0.2, way * (long - 0.35)), v(0.6, 0.6, 0.06), DARK);
        }
        // From a beam under the roof, which stands on both sides of the road.
        m.rod(v(way * 3.0, high, 0.0), v(way * 3.0, HALL.under - 0.5, 0.0), 0.1, 5, DARK);
        m.cube(v(way * 14.6, HALL.under / 2.0, 0.0), v(0.7, HALL.under, 0.7), CREAM);
    }
    m.cube(v(0.0, high + 0.1, 0.0), v(wide * 2.0, 0.2, long * 2.0), YELLOW);
    m.cube(v(0.0, HALL.under - 0.3, 0.0), v(28.5, 0.6, 0.6), CREAM);
    m
}

/// Stands on its wheels, as big as the rules say.
pub fn suitcase(color: Rgb) -> Shape {
    let mut m = Shape::new();
    let (half, long, low, high) = (0.8, 1.2, 0.3, 2.42);
    // Its corners are cut.
    let c = 0.16;
    let ring = |y: f32, off: f32| [(half - off, long - c - off), (half - c - off, long - off), (c - half + off, long - off), (off - half, long - c - off), (off - half, c - long + off), (c - half + off, off - long), (half - c - off, off - long), (half - off, c - long + off)].map(|(x, z)| v(x, y, z));
    let (a, b, top) = (ring(low, 0.0), ring(high - c, 0.0), ring(high, c));
    for i in 0..8 {
        let j = (i + 1) % 8;
        m.quad(a[j], a[i], b[i], b[j], color).quad(b[j], b[i], top[i], top[j], color);
        m.tri(v(0.0, high, 0.0), top[j], top[i], color).tri(v(0.0, low, 0.0), a[i], a[j], color);
    }
    for z in [-0.6, 0.6] {
        m.cube(v(0.0, (low + high) / 2.0, z), v(half * 2.0 + 0.06, high - low + 0.06, 0.22), if color == CREAM { BLUE } else { CREAM });
    }
    for (x, z) in [(-0.55, -0.85), (0.55, -0.85), (-0.55, 0.85), (0.55, 0.85)] {
        m.wheel(v(x, 0.18, z), 0.18, 0.16, CREAM);
    }
    for x in [-0.3, 0.3] {
        m.cube(v(x, 2.5, 0.0), v(0.1, 0.2, 0.12), DARK);
    }
    m.cube(v(0.0, 2.56, 0.0), v(0.7, 0.08, 0.14), DARK);
    m
}

pub const COLORS: [Rgb; 4] = [YELLOW, MINT, BLUE, CREAM];

// ------------------------------------------------------------------ Blast

/// The engine on its trailer, from the road. Its mouth is `MOUTH` and it blows along +x.
pub fn engine() -> Shape {
    let mut m = Shape::new();
    let mut tube = Shape::new();
    // On the outside to the mouth, and back again on the inside.
    tube.lathe(Vec3::ZERO, &[(1.3, 0.0), (1.9, 1.4), (1.95, 5.0), (1.7, 7.0), (1.5, 7.0), (1.5, 5.6), (0.0, 5.6)], 14, |i| if i < 3 { CREAM } else { DARK });
    tube.lathe(Vec3::ZERO, &[(1.72, 6.7), (1.86, 6.7), (1.86, 7.1), (1.6, 7.1)], 14, |_| 0xF0813A);
    m.add(&tube, Transform::from_xyz(-7.0, MOUTH.1, 0.0).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)));
    m.cube(v(-3.7, 0.95, 0.0), v(7.4, 0.35, 3.6), YELLOW);
    for x in [-6.0, -1.4] {
        for z in [-1.0, 1.0] {
            m.rod(v(x, 1.1, z), v(x, 2.0, z * 0.7), 0.16, 5, DARK);
        }
        for side in [-1.0f32, 1.0] {
            m.add(Shape::new().wheel(Vec3::ZERO, 0.5, 0.4, CREAM), Transform::from_xyz(x, 0.5, side * 1.7).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
        }
    }
    m
}

/// Turns around the x axis, just inside the mouth.
pub fn fan() -> Shape {
    let mut m = Shape::new();
    let blades = 9;
    for k in 0..blades {
        let turn = Transform::from_rotation(Quat::from_rotation_x(k as f32 / blades as f32 * TAU));
        let mut one = Shape::new();
        slab(&mut one, [v(0.1, 0.3, 0.12), v(-0.05, 0.3, -0.2), v(-0.05, 1.42, -0.36), v(0.1, 1.42, 0.3)], Vec3::NEG_X * 0.05, 0xA9ACBA);
        m.add(&one, turn);
    }
    m.sphere(Vec3::ZERO, v(0.5, 0.36, 0.36), (4, 8), |_, _| YELLOW);
    m
}

/// What glows behind the fan while it runs, facing the road.
pub fn glow() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let mut disc = Shape::new();
    disc.glowing().disc(Vec3::ZERO, 1.4, AMBER);
    m.add(&disc, Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2)));
    m
}

pub fn poles() -> Shape {
    let mut m = Shape::new();
    for s in SOCKS {
        m.add(Shape::new().rod(Vec3::ZERO, v(0.0, SOCK.1 + 0.3, 0.0), 0.12, 6, CREAM), there(SOCK.0, 0.0, s));
    }
    m
}

/// Five stiff rings that hang on the pole at one end and point along +x.
pub fn sock() -> Shape {
    let mut m = Shape::new();
    let mut cone = Shape::new();
    let wide = |k: usize| 0.75 - 0.075 * k as f32;
    for k in 0..5 {
        cone.lathe(Vec3::ZERO, &[(wide(k), k as f32), (wide(k + 1), k as f32 + 1.0)], 10, |_| if k % 2 == 0 { 0xF0813A } else { CREAM });
    }
    cone.lathe(Vec3::ZERO, &[(0.0, 0.0), (wide(0), 0.0)], 10, |_| DARK);
    cone.lathe(Vec3::ZERO, &[(wide(5), 5.0), (0.0, 5.0)], 10, |_| DARK);
    m.add(&cone, Transform::from_rotation(Quat::from_rotation_z(-FRAC_PI_2)));
    m
}

// ----------------------------------------------------------------- Runway

/// Where the wheels are down, with free asphalt between the bars, and what the lamps sit in.
pub fn hatching() -> Shape {
    let mut m = Shape::new();
    let (from, to, half) = (TOUCHDOWN - 20.0, LIFTS_OFF + 10.0, 2.4);
    let p = |x: f32, s: f32| at(ROAD, x, PAINT, s);
    for side in [-1.0f32, 1.0] {
        let (a, b) = (side * (half - 0.2), side * half);
        paint(&mut m, (a.min(b), a.max(b)), (from, to), YELLOW);
    }
    let edge = half - 0.2;
    let bars = ((to - from - 4.0) / 6.0) as usize;
    for k in 0..bars {
        let s = from + 1.0 + k as f32 * 6.0;
        m.quad(p(-edge, s), p(edge, s + 3.0), p(edge, s + 4.4), p(-edge, s + 1.4), YELLOW);
    }
    for i in 0..LAMPS {
        m.add(Shape::new().column(Vec3::ZERO, 0.06, (0.5, 0.42), 8, 0x4A5268), there(0.0, 0.0, lamp_at(i)));
    }
    m
}

/// One lamp in the middle of the runway while it is on.
pub fn lamp() -> Shape {
    let mut m = Shape::new();
    m.glowing().sphere(v(0.0, 0.07, 0.0), v(0.36, 0.13, 0.36), (4, 8), |_, _| AMBER);
    m
}

/// Both ramps, as the rules know them: one to load a plane, and stairs to board one. Their sides are open, because
/// trucks pass so close that nothing may stand there.
pub fn ramps() -> Shape {
    let mut m = Shape::new();
    let inner = SIDES.0;
    let across = [-SIDES.1, -3.9, -3.3, -2.8, -inner, 0.0, inner, 2.8, 3.3, 3.9, SIDES.1];
    for (which, r) in RAMPS.iter().enumerate() {
        let steps = r.long as usize / 2;
        // On the stairs each tread ends in a dark line.
        let mut along: Vec<f32> = (0..steps).flat_map(|k| [0.0, 1.66].map(|on| r.lip - r.long + 2.0 * k as f32 + on)).chain([r.lip]).collect();
        along.extend((1..=5).map(|k| r.lip + r.back * k as f32 / 5.0));
        for (n, w) in along.windows(2).enumerate() {
            for c in across.windows(2) {
                // Just above the road, which goes on underneath. Right at the lip it is the way up that counts.
                let p = |x: f32, s: f32| at(ROAD, x, floor(ROAD, x, s) + 0.02, s);
                let color = match which {
                    _ if n >= 2 * steps => 0x59627A,
                    0 if c[0].abs().min(c[1].abs()) >= inner => YELLOW,
                    0 if n % 8 == 1 => 0x9A9EAE,
                    0 => 0xB8BAC4,
                    _ if c[0].abs().min(c[1].abs()) >= 3.3 => BLUE,
                    _ if n % 2 == 1 => DARK,
                    _ => YELLOW,
                };
                m.quad(p(c[0], w[0]), p(c[1], w[0]), p(c[1], w[1]), p(c[0], w[1]), color);
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The camera is below the strips of a hood, and left alone in the lanes and further away.
    #[test]
    fn the_camera_stays_below_the_hoods() {
        // Nothing of it but its posts, far outside, is lower than that.
        assert!(hood().points().all(|p| p.y > HUNG - 0.11 || p.x.abs() > 14.0));
        for end in [BELT.0, BELT.1] {
            for i in -60..=60 {
                assert!(headroom(i as f32 / 60.0 * HOOD.0, end + i as f32 / 10.0) < HUNG - 0.4);
            }
            // As high as the camera behind a bus.
            assert!(headroom(5.55, end) > 5.4 && headroom(0.0, end - 30.0) > 5.4 && headroom(0.0, end + 30.0) > 5.4);
        }
    }
}
