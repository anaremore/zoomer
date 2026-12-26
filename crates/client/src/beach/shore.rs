//! The ground: the road, the sand, the boardwalk, the promenade and the water's edge.

use super::*;
use sim::{COVE, COVE_END, LANE_WIDTH, LANES, PLANKS, ROUGH, lane_x};

/// Bleached by the sun.
pub(crate) const ASPHALT: [Rgb; 3] = [0x77738A, 0x737086, 0x7B778E];
pub(crate) const WORN: Rgb = 0x6A667D;
pub const SAND: [Rgb; 3] = [0xFBEBC6, 0xF8E6BD, 0xFDEFCF];
const RIPPLE: Rgb = 0xEBD2A0;
const CORAL: Rgb = 0xF08A62;
const WET: Rgb = 0xDDBF93;
pub(crate) const TILE: [Rgb; 2] = [0xF6EBDA, 0x74CFC6];
pub(crate) const LAWN: [Rgb; 2] = [0x6CBF6B, 0x61B263];
/// Water level.
pub const SEA: f32 = -3.2;
pub const SIDEWALK: f32 = 0.12;
const STEP: f32 = 5.0;

/// How much of the cove there is: 0 on the open boulevard, 1 inside.
pub fn cove(s: f32) -> f32 {
    smooth(COVE + 10.0, COVE + 75.0, s) * (1.0 - smooth(COVE_END - 75.0, COVE_END - 10.0, s))
}

/// The promenade is this wide. It gives way to the sea in the cove.
pub fn deck(s: f32) -> f32 {
    mix(7.0, 0.7, cove(s))
}

/// Where the beach meets the water, measured from the barrier.
pub fn water(s: f32) -> f32 {
    mix(52.0, 15.0, cove(s)) + (s * 0.031).sin() * 2.5 * (1.0 - cove(s))
}

/// Height of the ground beyond the barrier on the side of the sea.
pub fn height(out: f32, s: f32) -> f32 {
    let (deck, water) = (deck(s), water(s));
    if out < deck { 0.06 } else { mix(-0.4, SEA, (out - deck) / (water - deck)).max(-5.0) }
}

pub fn build(plot: &mut Plot) {
    let steps = ((TO - FROM) / STEP) as i32;
    for i in 0..steps {
        let s = (FROM + i as f32 * STEP, FROM + (i + 1) as f32 * STEP);
        road(plot, i, s);
        sands(plot, i, s);
        sea_front(plot, i, s);
        town(plot, i, s);
    }
    boards(plot);
    for i in 0..(TO - FROM) as i32 / 20 {
        let s = FROM + i as f32 * 20.0 + 4.0;
        for line in (1..LANES).filter(|l| *l != LANES / 2) {
            let x = (line as f32 - LANES as f32 / 2.0) * LANE_WIDTH;
            for k in 0..2 {
                let a = s + k as f32 * 3.5;
                plot.strip((x - 0.09, x + 0.09), 0.014, (a, a + 3.5), WHITE);
            }
        }
    }
}

fn road(plot: &mut Plot, i: i32, s: (f32, f32)) {
    plot.strip((-ROUGH, ROUGH), 0.0, s, any(&ASPHALT, rand(i / 3, 1)));
    for lane in 0..LANES {
        for side in [-0.85, 0.85] {
            let x = lane_x(lane) + side;
            plot.strip((x - 0.33, x + 0.33), 0.006, s, WORN);
        }
    }
    let edge = LANES as f32 * LANE_WIDTH / 2.0 + 0.12;
    for side in [-1.0, 1.0] {
        plot.strip((side * edge - 0.1, side * edge + 0.1), 0.014, s, WHITE);
        // Sand that the wind has blown over the edge line.
        let blown = |k: i32| {
            let k = k as f32 + side * 40.0;
            edge - 0.45 * ((k * 0.31).sin() + (k * 0.173).sin()).max(0.0)
        };
        let (a, b) = (blown(i), blown(i + 1));
        if side > 0.0 {
            plot.ribbon((a, b), (ROUGH, ROUGH), 0.010, s, SAND[1]);
        } else {
            plot.ribbon((-ROUGH, -ROUGH), (-a, -b), 0.010, s, SAND[1]);
        }
    }
    for x in [-0.22, 0.22] {
        plot.strip((x - 0.08, x + 0.08), 0.014, s, LEMON);
    }
}

/// The shoulders, and the open sand of the cove. All of it is part of the course.
fn sands(plot: &mut Plot, i: i32, s: (f32, f32)) {
    plot.strip((-13.4, -ROUGH), 0.0, s, SAND[i.rem_euclid(3) as usize]);
    // Up to the barrier, or up to the planks where there are any.
    let edge = |s: f32| match ROAD.boardwalk(s) {
        Some((x, way)) => (x - (PLANKS.0 - 0.1) / way.cos()).max(ROUGH),
        None => 13.4,
    };
    let (a, b) = (edge(s.0 + 0.01), edge(s.1 - 0.01));
    if a <= ROUGH && b <= ROUGH {
        return;
    }
    let columns = (((a.max(b) - ROUGH) / 7.0).ceil() as i32).max(1);
    let x = |edge: f32, k: i32| mix(ROUGH, edge, k as f32 / columns as f32);
    for k in 0..columns {
        let color = any(&SAND, rand(i / 2, k + 40));
        plot.ribbon((x(a, k), x(b, k)), (x(a, k + 1), x(b, k + 1)), 0.0, s, color);
    }
    // Painted stones, level with the sand: one may drive over them, and sees from far off where the road ends.
    for k in 0..2 {
        let (from, to) = (mix(s.0, s.1, k as f32 * 0.5), mix(s.0, s.1, (k + 1) as f32 * 0.5));
        if a.min(b) > ROUGH + 1.2 {
            plot.strip((ROUGH, ROUGH + 0.55), 0.012, (from, to), if k == 0 { CORAL } else { WHITE });
        }
    }
    // Long low waves in the sand, that the wind makes.
    for k in 0..4 {
        let wave = |s: f32| ROUGH + 4.0 + k as f32 * 6.5 + 1.6 * (s * 0.045 + k as f32 * 1.9).sin() + 0.7 * (s * 0.13 + k as f32).sin();
        let wide = |s: f32| 0.75 + 0.6 * (s * 0.06 + k as f32 * 2.4).sin();
        let (p, q) = (wave(s.0), wave(s.1));
        let (u, w) = (wide(s.0).max(0.0), wide(s.1).max(0.0));
        if (p + u).max(q + w) < a.min(b) - 0.5 && u + w > 0.0 {
            plot.ribbon((p, q), (p + u, q + w), 0.006, s, 0xF1DCAE);
        }
    }
    // Ripples, and marks of the rake that cleans it in the morning.
    for k in 0..(a.min(b) - 14.0).max(0.0) as i32 / 3 {
        let r = |n: i32| rand(i * 131 + k, n);
        if r(1) > 0.55 {
            continue;
        }
        let from = 13.6 + (a.min(b) - 14.6) * r(2);
        let (long, at) = (1.5 + 3.0 * r(3), mix(s.0, s.1, r(4)));
        for line in 0..2 + (r(5) * 3.0) as i32 {
            let at = at + line as f32 * 0.34;
            let right = (from + long * (1.0 - 0.15 * line as f32)).min(a.min(b));
            plot.strip((from + 0.2 * line as f32, right), 0.008, (at, at + 0.12), RIPPLE);
        }
    }
}

/// Planks straight across the cove, and the first few on the shoulder.
fn boards(plot: &mut Plot) {
    let mut s = COVE + 0.5;
    let mut i = 0;
    while s < COVE_END - 1.0 {
        let (x, way) = ROAD.boardwalk(s).expect("inside the cove");
        let (from, to) = (((ROUGH + 0.05 - x) * way.cos()).max(-PLANKS.0), PLANKS.1);
        // Plank by plank, half a meter each as the crow flies.
        let mut m = Shape::new();
        m.floor((from, to), (-0.29, 0.29), 0.012, any(&PLANK, rand(i, 11)));
        m.floor((from, to), (0.29, 0.33), 0.012, 0x8A6245);
        for nail in [from + 0.2, to - 0.3] {
            m.floor((nail, nail + 0.07), (-0.05, 0.05), 0.016, 0x8A6245);
        }
        let place = Transform::from_translation(at(ROAD, x, 0.0, s)).with_rotation(facing(ROAD, s, way));
        plot.at(s).add(&m, place);
        // A white line along the drop into soft sand, so that it shows from afar.
        if from <= -PLANKS.0 + 0.01 {
            let mut m = Shape::new();
            m.floor((from, from + 0.16), (-0.33, 0.33), 0.018, WHITE);
            plot.at(s).add(&m, place);
        }
        s += 0.62 * way.cos() * ROAD.gain(x, s);
        i += 1;
    }
    // Arrows on the shoulder lead onto it.
    for i in 0..4 {
        let s = COVE - 44.0 + i as f32 * 11.0;
        for k in 0..6 {
            let (a, b) = (s + k as f32 * 0.5, s + (k + 1) as f32 * 0.5);
            let wide = |k: i32| 0.75 * (1.0 - k as f32 / 6.0);
            plot.ribbon((10.0 - wide(k), 10.0 - wide(k + 1)), (10.0 + wide(k), 10.0 + wide(k + 1)), 0.016, (a, b), LEMON);
        }
        plot.strip((9.75, 10.25), 0.016, (s - 3.0, s), LEMON);
    }
}

/// The barrier, the promenade, the beach and the shallows.
fn sea_front(plot: &mut Plot, i: i32, s: (f32, f32)) {
    use Side::Sea;
    let mid = (s.0 + s.1) / 2.0;
    let inside = cove(mid);
    if inside < 0.02 {
        plot.wall(Sea, (0.05, 0.45), (0.0, 0.62), s, WHITE);
        plot.wall(Sea, (0.0, 0.5), (0.62, 0.76), s, AQUA);
    } else {
        // Timber on the boardwalk, with a rail on top.
        plot.wall(Sea, (0.05, 0.3), (0.0, 0.34), s, TIMBER);
        plot.wall(Sea, (0.08, 0.24), (0.58, 0.76), s, WHITE);
        let count = if inside > 0.9 { 4 } else { 3 };
        for k in 0..count {
            let mut post = Shape::new();
            post.cube(v(0.0, 0.05, 0.0), v(0.2, 1.7, 0.2), TIMBER);
            post.cube(v(0.0, 0.95, 0.0), v(0.26, 0.12, 0.26), WHITE);
            plot.put(&post, Sea, 0.2, 0.0, mix(s.0, s.1, k as f32 / count as f32), 0.0);
        }
    }
    // The barrier's outer edge up to the end of the deck, a few planks at a time.
    for k in 0..4 {
        let part = (mix(s.0, s.1, k as f32 / 4.0), mix(s.0, s.1, (k + 1) as f32 / 4.0));
        let q = |out: f32, s: f32| beyond(Sea, out, 0.06, s).translation;
        let quad = [q(0.3, part.0), q(deck(part.0), part.0), q(deck(part.1), part.1), q(0.3, part.1)];
        plot.at(mid).quad(quad[0], quad[1], quad[2], quad[3], any(&PLANK, rand(i * 4 + k, 21)));
    }
    // Everything further out bends with the water's edge.
    let mut bent = |from: &dyn Fn(f32) -> (f32, f32), to: &dyn Fn(f32) -> (f32, f32), color: Rgb, sea: bool| {
        let q = |f: &dyn Fn(f32) -> (f32, f32), s: f32| {
            let (out, y) = f(s);
            beyond(Sea, out, y, s).translation
        };
        let m = plot.at(mid);
        if sea {
            m.sea();
        }
        m.quad(q(from, s.0), q(to, s.0), q(to, s.1), q(from, s.1), color).lit();
    };
    bent(&|s| (deck(s), 0.06), &|s| (deck(s), -0.6), TIMBER, false);
    // The dry sand in bands, then the wet, then foam, then two shades of shallow water.
    let along = |t: f32| move |s: f32| {
        let (deck, water) = (deck(s), water(s));
        (mix(deck, water, t), mix(-0.4, SEA, t))
    };
    for k in 0..4 {
        let (a, b) = (k as f32 * 0.215, (k + 1) as f32 * 0.215);
        bent(&along(a), &along(b), any(&SAND, rand(i / 2, 60 + k)), false);
    }
    bent(&along(0.86), &along(1.25), WET, false);
    let edge = |far: f32, up: f32| move |s: f32| (water(s) + far + (s * 0.21).sin() * 0.7, SEA + up);
    bent(&edge(-1.6, 0.13), &edge(-0.7, 0.10), WHITE, false);
    let far = mix(1.0, 0.7, inside);
    bent(&edge(-0.7, 0.07), &edge(9.0 * far, 0.05), 0xC4FFF2, true);
    bent(&edge(3.0, 0.075), &edge(3.5, 0.075), WHITE, false);
    bent(&edge(9.0 * far, 0.05), &edge(26.0 * far, 0.04), 0x8CF7E6, true);
    bent(&edge(26.0 * far, 0.04), &edge(58.0 * far, 0.02), 0x5FEBDC, true);
}

/// A wall, a sidewalk laid in waves, lawns, and the blocks behind.
fn town(plot: &mut Plot, i: i32, s: (f32, f32)) {
    use Side::Town;
    plot.wall(Town, (0.05, 0.45), (0.0, 0.62), s, WHITE);
    plot.wall(Town, (0.0, 0.5), (0.62, 0.76), s, TANGERINE);
    // Waves of dark and light stone.
    for k in 0..2 {
        let part = (mix(s.0, s.1, k as f32 / 2.0), mix(s.0, s.1, (k + 1) as f32 / 2.0));
        plot.sheet(Town, (0.5, 6.4), (SIDEWALK, SIDEWALK), part, TILE[0]);
        for row in 0..3 {
            let wave = |s: f32| 1.3 + row as f32 * 1.75 + (s * TAU / 10.0).sin() * 0.55;
            let p = |out: f32, s: f32| beyond(Town, out, SIDEWALK + 0.012, s).translation;
            let (a, b) = (wave(part.0), wave(part.1));
            let q = [p(a + 0.75, part.0), p(a, part.0), p(b, part.1), p(b + 0.75, part.1)];
            plot.at(part.0 + 0.1).quad(q[0], q[1], q[2], q[3], TILE[1]);
        }
    }
    plot.sheet(Town, (6.4, 11.4), (SIDEWALK - 0.012, SIDEWALK - 0.012), s, LAWN[(i.div_euclid(2)).rem_euclid(2) as usize]);
    plot.sheet(Town, (11.4, 34.0), (SIDEWALK, SIDEWALK), s, 0xEADCC6);
    if i % 4 == 0 {
        let long = (s.0, s.0 + 4.0 * STEP);
        for (out, y, color) in [((34.0, 90.0), (0.09, 0.6), LAWN[1]), ((90.0, 170.0), (0.6, 5.0), 0x8CCB79), ((170.0, 420.0), (5.0, 16.0), 0x79BD78)] {
            plot.sheet(Town, out, y, long, color);
        }
    }
}
