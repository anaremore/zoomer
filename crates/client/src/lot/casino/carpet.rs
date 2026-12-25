//! The floor of the room. It is all flat, so it is what fills the space that has to stay free: a carpet with a pattern,
//! runners that lead to whatever there is to do, and tiles where drinks are spilled.

use sim::{casino::{BAR, BENCHES, CAGE, PITS, POKER, PRIZE, SLOTS, TABLE}, meet::Solid};

use super::*;

const DEEP: Rgb = 0x155450;
const LEAF: Rgb = 0x226E68;
const SHADOW: Rgb = 0x1D6862;
const LINE: Rgb = 0xB07C30;
const RUNNER: Rgb = 0xAC3B2E;
const CHEVRON: Rgb = 0xDB7148;
/// How high the layers lie: the carpet, its pattern, runners, what lies on them.
const PATTERN: f32 = 0.008;
const LAID: f32 = 0.022;

pub fn draw(m: &mut Shape) {
    let (front, back) = (-FRONT - 0.7, -BACK);
    m.floor((-ROOM, ROOM), (back, front), 0.002, DEEP);
    pattern(m);
    // A border along the walls.
    for (x, z) in [((-ROOM, -22.9), (back, front)), ((22.9, ROOM), (back, front)), ((-22.9, 22.9), (back, 73.2)), ((-22.9, 22.9), (106.2, front))] {
        m.floor(x, z, PATTERN + 0.004, 0x5E2440);
    }
    for (x, z) in [((-23.0, -22.84), (73.2, 106.2)), ((22.84, 23.0), (73.2, 106.2)), ((-23.0, 23.0), (73.12, 73.28)), ((-23.0, 23.0), (106.12, 106.28))] {
        m.floor(x, z, PATTERN + 0.008, LINE);
    }
    // From the doors to the cards, and on to the bar, the cage and the machines.
    let pit = PITS[0];
    runner(m, (0.0, 107.4), (0.0, -pit.s + pit.half_length + 0.35), 2.6);
    runner(m, (0.0, -pit.s - pit.half_length - 0.35), (0.0, 79.6), 1.3);
    runner(m, (-5.2, 78.3), (18.3, 78.3), 1.3);
    runner(m, (pit.half_width + 0.35, -TABLE.s), (PRIZE.x - 3.4, -TABLE.s), 1.3);
    runner(m, (-pit.half_width - 0.35, -TABLE.s), (POKER.x + PITS[1].half_width + 0.35, -TABLE.s), 1.3);
    round(m, v(PRIZE.x, LAID, -PRIZE.s), 3.7);
    tiles(m);
    for it in BENCHES {
        let x = it.x - it.x.signum() * 0.9;
        m.floor((x - 0.75, x + 0.75), (-it.s - 1.7, -it.s + 1.7), LAID, LINE);
        m.floor((x - 0.62, x + 0.62), (-it.s - 1.57, -it.s + 1.57), LAID + 0.006, 0x26333F);
    }
}

/// Dimples, one next to the other as on a ball, tone on tone, with a star in a few of them.
fn pattern(m: &mut Shape) {
    let size = 2.2;
    let around = |it: Solid, more: f32| ((it.x - it.half_width - more, it.x + it.half_width + more), (-it.s - it.half_length - more, -it.s + it.half_length + more));
    // The rugs of both tables, the long runner, the tiles, the rug of the lounge, the sand, and what stands on the floor.
    let mut covers = vec![((-2.6, 2.6), (94.85, 107.4)), ((-5.2, 18.3), (77.0, 79.6)), ((BAR.x - 8.6, BAR.x + 8.6), (73.0, 79.6)), ((-22.6, -10.2), (98.9, 106.3)), ((18.4, 21.6), (78.4, 103.6))];
    covers.extend(PITS.map(|p| around(p, 0.35)));
    covers.extend([CAGE, SLOTS[0], SLOTS[1]].map(|p| around(p, 0.0)));
    for i in -10..=10i32 {
        for k in 0..15i32 {
            let c = v(i as f32 * size, PATTERN, 89.7 + (k - 7) as f32 * size);
            let r = 1.04;
            let p = |n: i32, r: f32| c + v((n as f32 / 20.0 * TAU).cos() * r, 0.0, (n as f32 / 20.0 * TAU).sin() * r);
            // Nothing where something else lies on all of it.
            if covers.iter().any(|(x, z)| c.x - r > x.0 && c.x + r < x.1 && c.z - r > z.0 && c.z + r < z.1) {
                continue;
            }
            let odd = (i + k) % 2 != 0;
            for n in 0..20 {
                let ends = [p(n, 0.80), p(n + 1, 0.80), p(n, r), p(n + 1, r)];
                if covers.iter().any(|(x, z)| ends.iter().chain([&c]).all(|e| (x.0..x.1).contains(&e.x) && (z.0..z.1).contains(&e.z))) {
                    continue;
                }
                m.tri(c, p(n + 1, r), p(n, r), if odd { LEAF } else { SHADOW });
            }
            if odd && k % 2 == 0 {
                star(m, c + Vec3::Y * 0.004, 0.66, 0x2F827B);
            }
        }
    }
}

/// Eight thin points, every other one shorter.
fn star(m: &mut Shape, at: Vec3, size: f32, color: Rgb) {
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        let (way, side) = (v(a.cos(), 0.0, a.sin()), v(-a.sin(), 0.0, a.cos()) * 0.07 * size / 0.62);
        m.tri(at + side, at + way * if i % 2 == 0 { size } else { size * 0.6 }, at - side, color);
    }
}

/// From here to there, half as wide, with arrows for those who can't decide.
fn runner(m: &mut Shape, from: (f32, f32), to: (f32, f32), half: f32) {
    let (a, b) = (v(from.0, LAID, from.1), v(to.0, LAID, to.1));
    let way = (b - a).normalize();
    let side = way.cross(Vec3::Y);
    let long = a.distance(b);
    let p = |along: f32, across: f32, up: f32| a + way * along + side * across + Vec3::Y * up;
    let mut strip = |x0: f32, x1: f32, up: f32, color: Rgb| _ = m.quad(p(0.0, x0, up), p(0.0, x1, up), p(long, x1, up), p(long, x0, up), color);
    strip(-half, half, 0.0, RUNNER);
    for s in [-1.0f32, 1.0] {
        let (x0, x1) = (s * (half - 0.08), s * (half - 0.24));
        strip(x0.min(x1), x0.max(x1), 0.004, GOLD);
    }
    let (count, wide) = ((long / 1.5) as i32, half - 0.42);
    let step = long / count.max(1) as f32;
    for i in 0..count {
        let at = (i as f32 + 0.3) * step;
        let (bend, thick) = (wide * 0.42, 0.34);
        if at + bend + thick > long {
            continue;
        }
        for s in [-1.0f32, 1.0] {
            let q = [p(at, s * wide, 0.004), p(at + bend, 0.0, 0.004), p(at + bend + thick, 0.0, 0.004), p(at + thick, s * wide, 0.004)];
            if s < 0.0 { m.quad(q[0], q[1], q[2], q[3], CHEVRON) } else { m.quad(q[1], q[0], q[3], q[2], CHEVRON) };
        }
    }
}

/// A round one, for what stands in the middle of it.
fn round(m: &mut Shape, at: Vec3, r: f32) {
    let p = |i: i32, r: f32, up: f32| at + v((i as f32 / 32.0 * TAU).cos() * r, up, (i as f32 / 32.0 * TAU).sin() * r);
    for i in 0..32 {
        m.quad(p(i + 1, 1.8, 0.0), p(i + 1, r, 0.0), p(i, r, 0.0), p(i, 1.8, 0.0), 0x26333F);
        m.quad(p(i + 1, r - 0.2, 0.005), p(i + 1, r, 0.005), p(i, r, 0.005), p(i, r - 0.2, 0.005), GOLD);
    }
}

/// Along the bar, as carpets and drinks don't get along.
fn tiles(m: &mut Shape) {
    let (x0, x1, z0, z1) = (BAR.x - BAR.half_width - 0.6, BAR.x + BAR.half_width + 0.6, 76.0, 79.6);
    m.floor((x0 - 0.12, x1 + 0.12), (z0, z1 + 0.12), LAID, BRASS);
    let (a, b) = (23, 5);
    for i in 0..a {
        for k in 0..b {
            let x = |i: i32| mix(x0, x1, i as f32 / a as f32);
            let z = |k: i32| mix(z0, z1, k as f32 / b as f32);
            m.floor((x(i), x(i + 1)), (z(k), z(k + 1)), LAID + 0.005, if (i + k) % 2 == 0 { 0x5F837F } else { 0x2A3A48 });
        }
    }
}
