//! The road through all of the airport, the barriers beside it, and the concrete and the grass around it.

use bevy::prelude::*;
use sim::{HALF_ROAD, airport::{BAGS, HALL, HULL, RAMPS}};

use super::{CONCRETE, GRASS, Job, PATCH, Paint, ROAD, SEAM, apron, hall, hull, job, rand, runway, strip};
use crate::{art::Shape, signs::fade, track::at};

const FIRST: f32 = -700.0;
const LAST: f32 = 3900.0;
/// How far the concrete goes on either side, on the way to the runway and along it.
const WIDE: f32 = 66.0;
const NARROW: f32 = 30.0;
/// The road ends here, and behind the loading ramp the wide concrete does.
const EDGE: f32 = HALF_ROAD + 0.8;
const WIDE_TO: f32 = 1900.0;
/// How far below the road the concrete and the grass are.
const LOW: f32 = -0.02;
const FIELD: f32 = -0.3;

/// What the road is painted in at `s`.
fn painted(s: f32) -> Paint {
    match s {
        _ if s < HALL.from => hall::CURB,
        _ if s < HALL.to => hall::FLOOR,
        _ if s < HULL.from => apron::TAXIWAY,
        _ if s < HULL.to => hull::DECK,
        _ if s < RAMPS[0].lip => apron::TAXIWAY,
        _ => runway::RUNWAY,
    }
}

fn road(from: f32) -> Shape {
    let mut m = Shape::new();
    for i in 0..20 {
        let ab = (from + i as f32 * 5.0, from + i as f32 * 5.0 + 5.0);
        let (mid, k) = (ab.0 + 2.5, i % 2);
        let paint = painted(mid);
        let tar = paint.lane[k];
        for side in [-1.0f32, 1.0] {
            let mut on = |x0: f32, x1: f32, color| strip(&mut m, if side > 0.0 { (x0, x1) } else { (-x1, -x0) }, 0.0, ab, color);
            on(3.55, 3.85, paint.line);
            on(3.85, 7.3, tar);
            on(7.3, 7.5, if k == 0 { paint.line } else { tar });
            on(7.5, 11.0, tar);
            on(11.0, 11.3, paint.line);
            on(11.3, EDGE, paint.verge);
            // Wider at the foot, as the ones of concrete are. Bent with the road, or they would run into each other.
            let edge = [(0.0, 0.0), (0.0, 0.32), (0.19, 0.92), (0.53, 0.92), (0.72, 0.32), (0.72, 0.0)];
            for w in edge.windows(2) {
                let p = |(x, y): (f32, f32), s: f32| at(ROAD, side * (HALF_ROAD + x), y, s);
                let [a, b, c, d] = [p(w[0], ab.0), p(w[1], ab.0), p(w[1], ab.1), p(w[0], ab.1)];
                if side > 0.0 { m.quad(d, a, b, c, paint.barrier[k]) } else { m.quad(a, d, c, b, paint.barrier[k]) };
            }
        }
        let bags = mid > BAGS.0 && mid < BAGS.1;
        strip(&mut m, (-3.55, 3.55), 0.0, ab, if bags { paint.verge } else { paint.middle[k] });
    }
    m
}

/// Slabs of concrete with tar between them, none of which has dried like the next.
fn slabs(from: f32) -> Shape {
    let mut m = Shape::new();
    let wide = if from < WIDE_TO { WIDE } else { NARROW };
    let columns = ((wide - EDGE) / 13.0).round() as i32;
    let x = |k: i32| EDGE + (wide - EDGE) * k as f32 / columns as f32;
    for i in 0..8 {
        let ab = (from + i as f32 * 12.5, from + i as f32 * 12.5 + 12.5);
        let row = (ab.0 / 12.5).round() as i32;
        for side in [-1.0f32, 1.0] {
            let mut on = |x0: f32, x1: f32, y: f32, ab: (f32, f32), color| {
                // Short enough for a bend.
                for h in 0..2 {
                    let half = (ab.1 - ab.0) / 2.0;
                    let ab = (ab.0 + half * h as f32, ab.0 + half * (h + 1) as f32);
                    strip(&mut m, if side > 0.0 { (x0, x1) } else { (-x1, -x0) }, y, ab, color);
                }
            };
            for k in 0..columns {
                let r = rand(row * 40 + k, side as i32 + 5);
                let color = if r > 0.86 { PATCH } else { fade(CONCRETE, PATCH, r * 0.45) };
                on(x(k), x(k + 1), LOW, ab, color);
                on(x(k + 1) - 0.09, x(k + 1) + 0.09, LOW + 0.012, ab, SEAM);
            }
            on(EDGE, wide, LOW + 0.012, (ab.0, ab.0 + 0.18), SEAM);
        }
    }
    m.as_ground();
    m
}

/// The grass under everything.
fn field() -> Shape {
    let mut m = Shape::new();
    let (a, b) = (at(ROAD, 0.0, 0.0, 0.0), at(ROAD, 0.0, 0.0, 3000.0));
    let (low, high) = (a.min(b) - 2600.0, a.max(b) + 2600.0);
    m.floor((low.x, high.x), (low.z, high.z), FIELD, GRASS);
    // It lies too low for the hole to be cut out of it with the rest. In a race the road is over it.
    m.punch_at(super::there(0.0, FIELD, sim::COURSE_LENGTH), sim::HOLE_HALF_SIZE);
    m.as_ground();
    m
}

pub fn build() -> Vec<Job> {
    let mut jobs = vec![job(field)];
    for i in 0..((LAST - FIRST) / 100.0) as usize {
        let from = FIRST + i as f32 * 100.0;
        jobs.push(job(move || {
            let mut m = road(from);
            m.add(&slabs(from), Transform::IDENTITY);
            m
        }));
    }
    jobs
}
