//! Turns course coordinates (across and along the road) into places in the world.

use std::sync::LazyLock;

use bevy::prelude::*;
use sim::{Road, cutup::LAP, dirt};

const FROM: f32 = -1600.0;
const TO: f32 = 5400.0;
const STEP: f32 = 2.0;

/// The middle of each road, sampled every `STEP` meters: x, z and heading.
static TRACKS: LazyLock<Vec<Vec<Vec3>>> = LazyLock::new(|| {
    // In the order of their numbers.
    (0..=Road::DivotDowns.index()).map(Road::from_index).map(|road| {
        let count = ((TO - FROM) / STEP) as usize;
        let (mut x, mut z, mut heading) = (0.0_f64, -(FROM as f64), 0.0_f64);
        let mut points = Vec::with_capacity(count + 1);
        for i in 0..=count {
            points.push(Vec3::new(x as f32, z as f32, heading as f32));
            for k in 0..8 {
                let step = STEP as f64 / 8.0;
                let s = FROM + (i as f32 + (k as f32 + 0.5) / 8.0) * STEP;
                heading += road.curvature(s) as f64 * step;
                x += heading.sin() * step;
                z -= heading.cos() * step;
            }
        }
        points
    })
    .collect()
});

/// The same for the way through the middle of the dirt track, in this many parts from one end to the other.
const PARTS: usize = 512;
static SHORT: LazyLock<Vec<Vec3>> = LazyLock::new(|| {
    let step = f64::from(dirt::LONG) / PARTS as f64;
    let (start, heading) = beside(dirt::FORK);
    let (mut x, mut z, mut heading) = (f64::from(start.x), f64::from(start.y), f64::from(heading));
    let mut points = Vec::with_capacity(PARTS + 1);
    for i in 0..=PARTS {
        points.push(Vec3::new(x as f32, z as f32, heading as f32));
        for k in 0..8 {
            let t = (i as f64 + (f64::from(k) + 0.5) / 8.0) * step;
            heading += f64::from(Road::DivotDowns.curvature(dirt::SHORT + dirt::FORK + t as f32)) * step / 8.0;
            x += heading.sin() * step / 8.0;
            z -= heading.cos() * step / 8.0;
        }
    }
    // What is missing at its end is less than a centimeter, and nobody sees that along all of it.
    let (end, heading) = beside(dirt::LAP + dirt::JOIN);
    let off = end.extend(heading) - points[PARTS];
    points.iter_mut().enumerate().for_each(|(i, p)| *p += off * (i as f32 / PARTS as f32));
    points
});

/// The middle of the short way, where that runs beside the oval.
fn beside(s: f32) -> (Vec2, f32) {
    let (p, h) = middle(Road::DivotDowns, s);
    (p - Vec2::new(h.cos(), h.sin()) * dirt::ASIDE, h)
}

/// The middle of the road and its heading, which is positive to the right.
fn middle(road: Road, s: f32) -> (Vec2, f32) {
    if road == Road::DivotDowns && let Some((lap, t)) = dirt::short(s) {
        let (p, heading) = match t {
            t if t <= 0.0 => beside(dirt::FORK + t),
            t if t >= dirt::LONG => beside(dirt::LAP + dirt::JOIN + t - dirt::LONG),
            t => {
                let at = t / dirt::LONG * PARTS as f32;
                let i = (at as usize).min(PARTS - 1);
                let p = SHORT[i].lerp(SHORT[i + 1], at - i as f32);
                (p.xy(), p.z)
            }
        };
        return (p, heading - lap * std::f32::consts::TAU);
    }
    if road == Road::DivotDowns && !(0.0..dirt::LAP).contains(&s) {
        // Every lap is the same place, to the last digit. The heading goes on, as nobody turns back at the line.
        let (p, heading) = middle(road, s.rem_euclid(dirt::LAP).min(dirt::LAP.next_down()));
        return (p, heading - (s / dirt::LAP).floor() * std::f32::consts::TAU);
    }
    // Every lap begins where the last one ended, with the same heading.
    let laps = if road == Road::CutUp { (s / LAP).floor() } else { 0.0 };
    if laps != 0.0 {
        let points = &TRACKS[road.index() as usize];
        let on = |s: f32| points[((s - FROM) / STEP) as usize].xy();
        let (p, heading) = middle(road, s - laps * LAP);
        return (p + (on(LAP) - on(0.0)) * laps, heading);
    }
    let points = &TRACKS[road.index() as usize];
    let t = ((s - FROM) / STEP).clamp(0.0, (points.len() - 2) as f32);
    let (a, b) = (points[t as usize], points[t as usize + 1]);
    let p = a.lerp(b, t.fract());
    // Past the ends, carry on straight.
    let extra = s - s.clamp(FROM, TO - STEP);
    (Vec2::new(p.x + p.z.sin() * extra, p.y - p.z.cos() * extra), p.z)
}

pub fn heading(road: Road, s: f32) -> f32 {
    middle(road, s).1
}

/// `x` across the road (right is positive), `y` up from its surface, `s` along it.
pub fn at(road: Road, x: f32, y: f32, s: f32) -> Vec3 {
    let (p, h) = middle(road, s);
    Vec3::new(p.x + h.cos() * x, road.elevation(s) + y, p.y + h.sin() * x)
}

/// Faces along the road, turned `yaw` radians to the right, and stands upright.
pub fn facing(road: Road, s: f32, yaw: f32) -> Quat {
    Quat::from_rotation_y(-(heading(road, s) + yaw))
}

/// The same for things that lie on the road and tilt with it, like cars.
pub fn lying(road: Road, s: f32, yaw: f32) -> Quat {
    let slope = road.climb(s);
    if slope == 0.0 {
        return facing(road, s, yaw);
    }
    facing(road, s, 0.0) * Quat::from_rotation_x(slope.atan()) * Quat::from_rotation_y(-yaw)
}

/// Across and along the road for a place in the world, starting from a guess.
pub fn on_road(road: Road, place: Vec3, mut s: f32) -> (f32, f32) {
    let mut x = 0.0;
    for _ in 0..3 {
        let local = facing(road, s, 0.0).inverse() * (place - at(road, 0.0, 0.0, s));
        (x, s) = (local.x, s - local.z);
    }
    (x, s)
}
