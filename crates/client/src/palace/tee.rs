//! Where a hole begins: what is painted on the felt there, and the sign. A tee fills half of what the driver sees, so
//! each has a pattern of its own, and a sign built like the rest of its hole.

use super::{
    ground::{face, mark, ring},
    props::{duck, edges, pencil, white_ball},
    *,
};
use crate::scene::{CHROME, DARK};

/// How high the middle of a sign is.
const SIGN_AT: f32 = 5.0;

/// Which side of the tee the sign is on: -1 is left.
pub fn side(theme: Theme) -> f32 {
    if matches!(theme, Theme::Mill | Theme::Tunnel | Theme::Castle) { 1.0 } else { -1.0 }
}

// ------------------------------------------------------------------------ Paint

/// How far up the layers of paint are, so none flickers through another.
const PATTERN: f32 = 0.018;
const MAT: f32 = 0.030;
const NUMBER: f32 = 0.052;

/// A flat piece of paint with four corners, across and along.
fn flat(m: &mut Shape, hole: &Hole, q: [(f32, f32); 4], up: f32, color: Rgb) {
    face(m, q.map(|(x, s)| at(x, hole.floor(x, s) + up, s)), Vec3::Y, color);
}

/// A ribbon along some places, this wide.
fn ribbon(m: &mut Shape, hole: &Hole, line: &[(f32, f32)], wide: f32, up: f32, color: Rgb) {
    for w in line.windows(2) {
        let (dx, ds) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let k = wide / 2.0 / dx.hypot(ds).max(0.01);
        let (nx, ns) = (ds * k, -dx * k);
        flat(m, hole, [(w[0].0 - nx, w[0].1 - ns), (w[0].0 + nx, w[0].1 + ns), (w[1].0 + nx, w[1].1 + ns), (w[1].0 - nx, w[1].1 - ns)], up, color);
    }
}

fn dot(m: &mut Shape, hole: &Hole, c: (f32, f32), r: f32, up: f32, color: Rgb) {
    ring(m, hole, c, (0.0, r), up, 14, |_| Some(color));
}

/// Everything painted between the first wall and a little past the ball. The pink of the ball is nowhere in it.
pub fn paint(m: &mut Shape, hole: &Hole, style: &Style) {
    let theme = theme(hole);
    let tee = hole.tee.1;
    let (from, to) = (hole.from + 1.0, tee + 13.0);
    let (left, right) = edges(hole, tee);
    let (left, right) = (left + 1.1, right - 1.1);
    let felt = style.felt;
    let light = mix(felt, WHITE, 0.30);
    let dark = mix(felt, NAVY, 0.24);
    m.surface(Surface::Felt);
    match theme {
        // Mown in broad stripes, with daisies that nobody had the heart to mow.
        Theme::Plain => {
            for k in 0..5 {
                let x = left + (right - left) * (2 * k) as f32 / 9.0;
                mark(m, hole, (x, x + (right - left) / 9.0), (from, to + 8.0), PATTERN, mix(felt, 0xBFE07A, 0.36));
            }
            for k in 0..13 {
                let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                let c = (side * (6.3 + 2.0 * rand(k, 401)), from + 1.5 + k as f32 * 2.9);
                for p in 0..6 {
                    let (sin, cos) = (p as f32 / 6.0 * TAU).sin_cos();
                    dot(m, hole, (c.0 + cos * 0.42, c.1 + sin * 0.55), 0.27, NUMBER, WHITE);
                }
                dot(m, hole, c, 0.25, NUMBER + 0.012, LEMON);
            }
        }
        // Coins on both sides.
        Theme::Bank => {
            for k in 0..7 {
                for side in [-1.0, 1.0] {
                    let c = (side * 7.0, from + 3.0 + k as f32 * 5.3);
                    dot(m, hole, c, 1.75, PATTERN, 0xE9B53A);
                    ring(m, hole, c, (1.2, 1.38), MAT, 18, |_| Some(0xFFDF7A));
                    lying(m, hole, "$", c, (1.9, 1.9), MAT + 0.012, 0xA9761C);
                }
            }
        }
        // Tiles, as in a kitchen up north.
        Theme::Mill => {
            for k in 0..((to + 6.0 - from) / 2.2) as i32 {
                for side in [-1.0, 1.0] {
                    for row in 0..2 {
                        let (x, s) = (side * (8.0 - row as f32 * 2.2), from + k as f32 * 2.2);
                        let blue = (k + row) % 2 == 0;
                        mark(m, hole, (x - 1.05, x + 1.05), (s, s + 2.1), PATTERN, if blue { 0x4C9CD2 } else { 0xF3F0E2 });
                        let ink = if blue { 0xF3F0E2 } else { 0x3F7FC0 };
                        flat(m, hole, [(x - 0.6, s + 1.05), (x, s + 0.45), (x + 0.6, s + 1.05), (x, s + 1.65)], MAT, ink);
                    }
                }
            }
        }
        // Arrows as wide as the hole, and where somebody has practiced.
        Theme::Gap => {
            for k in 0..7 {
                let s = from + k as f32 * 6.0;
                let color = if k % 2 == 0 { LEMON } else { 0x33466F };
                for side in [-1.0, 1.0] {
                    flat(m, hole, [(0.0, s + 4.2), (side * right, s), (side * right, s + 2.0), (0.0, s + 6.2)], PATTERN, mix(felt, color, 0.78));
                }
            }
        }
        // Look into my eyes.
        Theme::Tunnel => {
            for k in 0..5 {
                let r = 2.4 + k as f32 * 1.45;
                ring(m, hole, (0.0, tee), (r, r + 0.78), PATTERN, 44, |_| Some(if k % 2 == 0 { mix(felt, 0x9A82D6, 0.86) } else { light }));
            }
        }
        // Teeth all round, and cracks with a glow in them.
        Theme::Volcano => {
            for k in 0..((to + 8.0 - from) / 2.0) as i32 {
                let s = from + k as f32 * 2.0;
                for (x, way) in [(left, 1.0), (right, -1.0)] {
                    flat(m, hole, [(x, s), (x + way * 2.0, s + 1.0), (x + way * 2.0, s + 1.0), (x, s + 2.0)], PATTERN, 0xD9853B);
                    flat(m, hole, [(x, s + 0.5), (x + way * 1.0, s + 1.0), (x + way * 1.0, s + 1.0), (x, s + 1.5)], MAT, 0x4C3B46);
                }
            }
            for k in 0..7 {
                let turn = k as f32 / 7.0 * TAU + 0.3;
                let line: Vec<_> = (0..5).map(|j| {
                    let (r, a) = (2.6 + j as f32 * 1.0, turn + (rand(k * 5 + j, 402) - 0.5) * 0.5);
                    (a.cos() * r, tee + a.sin() * r)
                }).collect();
                ribbon(m, hole, &line, 0.62, PATTERN + 0.006, 0x4C3B46);
                ribbon(m, hole, &line, 0.26, MAT, 0xFFB23E);
            }
        }
        // Harlequin.
        Theme::Casino => {
            let (w, h) = ((right - left) / 6.0, 3.6);
            for row in 0..((to + 4.0 - from) / h) as i32 {
                for col in 0..6 {
                    let (x, s) = (left + (col as f32 + 0.5) * w, from + (row as f32 + 0.5) * h);
                    let color = if (row + col) % 2 == 0 { mix(felt, 0x1F7F86, 0.7) } else { mix(felt, LEMON, 0.42) };
                    flat(m, hole, [(x - w / 2.0, s), (x, s - h / 2.0), (x + w / 2.0, s), (x, s + h / 2.0)], PATTERN, color);
                }
            }
        }
        // Tiles round the edge, and somebody walked off without a towel.
        Theme::Bath => {
            for k in 0..((to + 8.0 - from) / 1.3) as i32 {
                for side in [-1.0, 1.0] {
                    for row in 0..3 {
                        let (x, s) = (side * (8.35 - row as f32 * 1.3), from + k as f32 * 1.3);
                        if (k + row) % 2 == 0 {
                            mark(m, hole, (x - 0.62, x + 0.62), (s, s + 1.24), PATTERN, if row == 1 { 0x5FA9DA } else { WHITE });
                        }
                    }
                }
            }
            for k in 0..11 {
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let (x, s) = (-3.6 + side * 0.75 + (k as f32 * 0.5).sin() * 0.5, from + 2.0 + k as f32 * 3.0);
                let print = mix(felt, WHITE, 0.62);
                for (dx, ds, r) in [(0.0, 0.0, 0.34), (0.03, 0.45, 0.30), (0.04, 0.85, 0.42), (-0.3, 1.42, 0.19), (0.0, 1.5, 0.14), (0.2, 1.45, 0.12), (0.38, 1.33, 0.1)] {
                    dot(m, hole, (x + dx * side, s + ds), r, MAT, print);
                }
            }
        }
        // A carpet up to the gate.
        Theme::Castle => {
            let end = hole.walls[hole.outline..].iter().map(|w| w.a.1).fold(to + 12.0, f32::min) - 1.2;
            mark(m, hole, (-5.0, 5.0), (from, end), PATTERN, 0xE9B53A);
            mark(m, hole, (-4.55, 4.55), (from, end), MAT, 0x5A3C9C);
            for side in [-1.0, 1.0] {
                mark(m, hole, (side * 3.9 - 0.12, side * 3.9 + 0.12), (from, end), MAT + 0.01, 0xE9B53A);
                let mut s = from;
                while s < end - 1.0 {
                    mark(m, hole, (side * 5.3 - 0.2, side * 5.3 + 0.2), (s, s + 0.5), PATTERN, 0xE9B53A);
                    s += 1.0;
                }
            }
            let mut s = from + 3.0;
            while s < end - 2.0 {
                if (s - tee).abs() > 3.0 {
                    flat(m, hole, [(-1.2, s), (0.0, s - 1.7), (1.2, s), (0.0, s + 1.7)], MAT + 0.01, 0x7C5CC4);
                }
                s += 5.0;
            }
        }
    }
    // The mat that one drives off from.
    if !matches!(theme, Theme::Castle | Theme::Tunnel) {
        mark(m, hole, (-3.3, 3.3), (tee - 21.0, tee + 2.3), MAT + 0.006, style.trim[0]);
        mark(m, hole, (-3.05, 3.05), (tee - 20.75, tee + 2.05), MAT + 0.014, dark);
    }
    // Everybody before us has turned their wheels here, straight on, and then as the hole made them feel.
    let own = hole.name.len() as i32;
    let (lean, long) = (rand(own, 405) - 0.5, 9.0 + 5.0 * rand(own, 406));
    let mut wheels = |path: &dyn Fn(f32) -> (f32, f32), steps: usize, under: Rgb| {
        let color = mix(under, NAVY, 0.3);
        for side in [-0.72, 0.72] {
            let line: Vec<_> = (0..=steps).map(|j| {
                let t = j as f32 / steps as f32;
                let (a, b) = (path(t - 0.01), path(t + 0.01));
                let ((x, s), (dx, ds)) = (path(t), (b.0 - a.0, b.1 - a.1));
                let k = side / dx.hypot(ds).max(1e-4);
                (x + ds * k, s - dx * k)
            }).collect();
            ribbon(m, hole, &line, 0.34, NUMBER, color);
        }
    };
    let straight = |t: f32| (lean * (0.5 + t), tee - 19.0 + long * t);
    wheels(&straight, 6, match theme {
        Theme::Castle => 0x5A3C9C,
        Theme::Tunnel => felt,
        _ => dark,
    });
    let circle = |c: (f32, f32), r: f32, a: f32| (c.0 + r * a.cos(), c.1 + r * a.sin());
    match theme {
        Theme::Plain => wheels(&|t| (5.0 - 4.8 * t * t, tee - 19.0 + 26.0 * t), 9, felt),
        // Round and round, as if that brought interest.
        Theme::Bank => wheels(&|t| circle((-5.6, tee - 7.0), 1.6 + 0.7 * t, 9.0 * t), 34, felt),
        Theme::Mill => wheels(&|t| (5.3 + 1.2 * (t * 9.0).sin(), tee - 18.0 + 25.0 * t), 18, felt),
        // A long run-up, and brakes.
        Theme::Gap => wheels(&|t| (-6.0, tee - 19.0 + 30.0 * t * t), 6, felt),
        // Hypnotized.
        Theme::Tunnel => wheels(&|t| circle((0.0, tee), 7.6 - 3.4 * t, 0.6 + 6.5 * t), 34, felt),
        // Turned back, just in time.
        Theme::Volcano => wheels(&|t| (6.6 - 26.0 * t * (1.0 - t) * t, tee - 17.0 + 60.0 * t * (1.0 - t)), 20, felt),
        Theme::Casino => wheels(&|t| (5.6 + 1.5 * (t * 2.0 * TAU).sin(), tee - 8.0 + 6.0 * (t * TAU).sin()), 36, felt),
        // It is slippery when wet.
        Theme::Bath => wheels(&|t| (5.4 - 3.0 * t * t * (t * 7.0).cos(), tee - 16.0 + 22.0 * t), 16, felt),
        Theme::Castle => {}
    }
    // The number, as long as a bus, to be read from the tee.
    let number = putt::holes().iter().position(|h| h.name == hole.name).unwrap_or(0) + 1;
    let c = (0.0, tee + 16.5);
    let edge = if theme == Theme::Castle { 0xFFD766 } else { style.trim[0] };
    oval(m, hole, c, (3.9, 6.3), NUMBER, edge);
    oval(m, hole, c, (3.5, 5.9), NUMBER + 0.014, if theme == Theme::Castle { 0x3A2466 } else { mix(felt, 0x1C2E55, 0.62) });
    for line in digit(number) {
        let line: Vec<_> = line.into_iter().map(|(x, s)| (c.0 + x * 1.55, c.1 + s * 3.7)).collect();
        ribbon(m, hole, &line, 0.95, NUMBER + 0.03, WHITE);
        for &p in &line {
            dot(m, hole, p, 0.475, NUMBER + 0.03, WHITE);
        }
    }
    m.lit();
}

/// Something quiet for the long way between the tee and the cup, along the route that the hole recommends.
pub fn along(m: &mut Shape, hole: &Hole, style: &Style) {
    let theme = theme(hole);
    if !matches!(theme, Theme::Casino | Theme::Castle) {
        return;
    }
    m.surface(Surface::Felt);
    let (soft, bold) = (mix(style.felt, WHITE, 0.16), mix(style.felt, LEMON, 0.34));
    let mut next = 34.0;
    for w in hole.route.windows(2) {
        let long = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        while next < long {
            let t = next / long;
            let c = (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
            next += 13.0;
            let room = |r: f32| hole.walls.iter().all(|w| super::ground::distance(w, c) > r + WALL_HALF);
            if (c.0 - hole.cup.0).hypot(c.1 - hole.cup.1) < 9.0 || !room(2.4) || !hole.inside(c.0, c.1) {
                continue;
            }
            if theme == Theme::Casino {
                // A chip.
                ring(m, hole, c, (1.7, 2.3), PATTERN, 24, |k| Some(if k % 4 < 2 { bold } else { soft }));
                flat(m, hole, [(c.0 - 0.8, c.1), (c.0, c.1 - 1.1), (c.0 + 0.8, c.1), (c.0, c.1 + 1.1)], PATTERN, soft);
            } else {
                // A star.
                for k in 0..5 {
                    let p = |a: f32, r: f32| ((c.0 + (a * TAU / 5.0).sin() * r), c.1 + (a * TAU / 5.0).cos() * r);
                    let k = k as f32;
                    flat(m, hole, [c, p(k - 0.5, 0.95), p(k, 2.2), p(k + 0.5, 0.95)], PATTERN, if k as i32 % 2 == 0 { bold } else { soft });
                }
            }
        }
        next -= long;
    }
    m.lit();
}

/// A digit as lines, from -1 to 1 across and along.
fn digit(n: usize) -> Vec<Vec<(f32, f32)>> {
    // Part of a circle, from one angle to another in quarter turns. 0 is to the right and 1 ahead.
    let arc = |c: (f32, f32), r: (f32, f32), from: f32, to: f32| -> Vec<(f32, f32)> {
        let n = ((to - from).abs() * 7.0).ceil() as i32;
        (0..=n).map(|k| {
            let (sin, cos) = ((from + (to - from) * k as f32 / n as f32) * FRAC_PI_2).sin_cos();
            (c.0 + cos * r.0, c.1 + sin * r.1)
        }).collect()
    };
    match n {
        1 => vec![vec![(-0.7, 0.45), (0.1, 1.0), (0.1, -1.0)], vec![(-0.65, -1.0), (0.85, -1.0)]],
        2 => {
            let mut line = arc((0.0, 0.45), (0.95, 0.55), 1.9, -0.6);
            line.extend([(-1.0, -1.0), (1.0, -1.0)]);
            vec![line]
        }
        3 => vec![arc((-0.05, 0.5), (0.9, 0.5), 1.8, -1.0), arc((-0.05, -0.5), (1.0, 0.5), 1.0, -1.8)],
        4 => vec![vec![(0.45, -1.0), (0.45, 1.0), (-1.0, -0.4), (1.0, -0.4)]],
        5 => {
            let mut line = vec![(0.85, 1.0), (-0.75, 1.0), (-0.85, 0.12)];
            line.extend(arc((-0.05, -0.36), (1.0, 0.64), 1.3, -1.75));
            vec![line]
        }
        6 => {
            let mut line = vec![(0.6, 1.0)];
            line.extend(arc((0.0, -0.4), (0.95, 0.6), 1.9, 6.0));
            vec![line]
        }
        7 => vec![vec![(-0.95, 1.0), (0.95, 1.0), (-0.25, -1.0)]],
        8 => vec![arc((0.0, 0.52), (0.8, 0.48), -1.0, 3.0), arc((0.0, -0.48), (0.98, 0.52), -1.0, 3.0)],
        9 => {
            let mut line = vec![(-0.6, -1.0)];
            line.extend(arc((0.0, 0.4), (0.95, 0.6), -0.1, 4.0));
            vec![line]
        }
        _ => Vec::new(),
    }
}

/// Long rather than round, as it is seen from low down.
fn oval(m: &mut Shape, hole: &Hole, c: (f32, f32), r: (f32, f32), up: f32, color: Rgb) {
    let p = |k: i32| {
        let (sin, cos) = (k as f32 / 32.0 * TAU).sin_cos();
        (c.0 + cos * r.0, c.1 + sin * r.1)
    };
    for k in 0..32 {
        flat(m, hole, [c, p(k), p(k + 1), c], up, color);
    }
}

/// Letters that lie on level felt, read by whoever comes from the tee: how wide at most, and how long.
fn lying(m: &mut Shape, hole: &Hole, text: &str, c: (f32, f32), (wide, long): (f32, f32), up: f32, color: Rgb) {
    let mut it = Shape::new();
    it.surface(Surface::Felt);
    words(&mut it, text, Vec3::ZERO, long, wide, color);
    let place = at(c.0, hole.floor(c.0, c.1) + up, c.1);
    m.add(&it, Transform::from_translation(place).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
}

// ------------------------------------------------------------------------- Sign

/// The board at a tee, as tall as a house: number, name, par, and what to do. What holds it up and what sits on it goes
/// with the hole.
pub fn sign(m: &mut Shape, i: usize, hole: &Hole) {
    let (style, theme) = (style(hole), theme(hole));
    let (w, h, y) = (7.6, 4.7, SIGN_AT);
    let (low, high) = (y - h / 2.0, y + h / 2.0);
    let back = match theme {
        Theme::Plain | Theme::Gap => NAVY,
        Theme::Bank => 0x1F5B49,
        Theme::Mill => 0x2C6AA8,
        Theme::Tunnel => 0x54449A,
        Theme::Volcano => 0x573629,
        Theme::Casino => 0x1C6670,
        Theme::Bath => 0x2B7FA6,
        Theme::Castle => 0x43308A,
    };
    for x in [-w / 2.0 - 0.1, w / 2.0 + 0.1] {
        let (foot, top) = (v(x, -0.4, -0.2), v(x, high + 0.6, -0.2));
        match theme {
            Theme::Plain => _ = pencil(m, foot, top + Vec3::Y, 0.24, style.trim[0]),
            // Columns with gold on their heads.
            Theme::Bank => {
                m.lathe(foot, &[(0.62, 0.0), (0.62, 0.6), (0.4, 0.8), (0.34, high + 0.4), (0.6, high + 0.7), (0.6, high + 1.0), (0.0, high + 1.0)], 10, |_| WHITE);
            }
            Theme::Mill => {
                m.cube(foot.lerp(top, 0.5), v(0.42, top.y - foot.y, 0.42), 0x7A4E3A);
            }
            Theme::Gap => {
                for k in 0..10 {
                    let p = |k: i32| foot.lerp(top, k as f32 / 10.0);
                    m.column(p(k), p(k + 1).y - p(k).y, (0.3, 0.3), 9, if k % 2 == 0 { LEMON } else { NAVY });
                }
            }
            Theme::Tunnel => _ = m.column(foot, top.y - foot.y, (0.4, 0.22), 9, style.trim[0]),
            // Bamboo, with a torch.
            Theme::Volcano => {
                for k in 0..6 {
                    let p = |k: i32| foot.lerp(top, k as f32 / 6.0);
                    m.rod(p(k), p(k + 1), 0.2, 7, 0xC79A5A).rod(p(k + 1) - Vec3::Y * 0.08, p(k + 1), 0.27, 7, 0x8A6240);
                }
                m.glowing().lathe(top, &[(0.2, 0.0), (0.42, 0.35), (0.34, 0.8), (0.0, 1.6)], 7, |k| if k < 1 { 0xF58B3C } else { 0xFFC94A }).lit();
            }
            Theme::Casino => {
                m.column(foot, top.y - foot.y, (0.22, 0.22), 8, CHROME);
                m.glowing().sphere(top + Vec3::Y * 0.3, Vec3::splat(0.45), (6, 10), |_, _| LEMON).lit();
            }
            // Pipes with a shower.
            Theme::Bath => {
                let side = x.signum();
                m.rod(foot, top, 0.2, 9, CHROME).rod(top, top - v(side * 1.0, -0.4, -0.5), 0.2, 9, CHROME);
                m.lathe(top - v(side * 1.0, 0.0, -0.5), &[(0.62, 0.0), (0.2, 0.42), (0.0, 0.42)], 11, |_| CHROME);
            }
            Theme::Castle => {
                m.column(foot, top.y - foot.y, (0.5, 0.46), 10, 0xE9DDF2);
                m.column(top, 0.5, (0.68, 0.68), 10, LEMON).column(top + Vec3::Y * 0.5, 1.8, (0.66, 0.0), 10, style.trim[0]);
            }
        }
    }
    m.cube(v(0.0, y, 0.0), v(w, h, 0.24), if theme == Theme::Volcano { 0xC79A5A } else { WHITE });
    m.cube(v(0.0, y, 0.02), v(w - 0.3, h - 0.3, 0.26), back);
    crest(m, theme, high);
    // The number, on a ball.
    let ball = v(-w / 2.0 + 1.45, y + 0.72, 0.0);
    m.disc(ball + Vec3::Z * 0.17, 1.22, style.trim[0]);
    m.disc(ball + Vec3::Z * 0.19, 1.08, WHITE);
    words(m, &(i + 1).to_string(), ball + Vec3::Z * 0.21, 2.0, 1.6, NAVY);
    let x = 1.25;
    let name = hole.name.to_uppercase();
    match cut(&name, 13) {
        Some(at) => {
            words(m, &name[..at], v(x, y + 1.42, 0.17), 1.05, 4.5, WHITE);
            words(m, &name[at + 1..], v(x, y + 0.52, 0.17), 1.05, 4.5, WHITE);
        }
        None => words(m, &name, v(x, y + 0.95, 0.17), 1.25, 4.5, WHITE),
    }
    m.cube(v(0.0, y - 1.38, 0.06), v(w - 0.24, 1.42, 0.24), LEMON);
    words(m, &format!("PAR {}", hole.par), v(-w / 2.0 + 1.45, y - 1.36, 0.2), 1.25, 2.1, NAVY);
    if !has_speed(hole) {
        advice(m, hole, Units::Standard);
    }
    m.glowing();
    for k in 0..=12 {
        let x = (k as f32 / 12.0 - 0.5) * w;
        for y in [low, high] {
            m.sphere(v(x, y, 0.16), Vec3::splat(0.11), (4, 6), |_, _| BULB);
        }
    }
    m.lit();
}

/// A long text goes on two lines: where it is cut.
fn cut(text: &str, most: usize) -> Option<usize> {
    let half = text.len() / 2;
    text.match_indices(' ').map(|(at, _)| at).min_by_key(|at| at.abs_diff(half)).filter(|_| text.len() > most)
}

/// Whether the advice on the sign names a speed. Then `shows` hangs it up in the units of the player.
pub fn has_speed(hole: &Hole) -> bool {
    hint(hole, Units::Standard) != hole.hint
}

/// The last lines on a sign.
pub fn advice(m: &mut Shape, hole: &Hole, units: Units) {
    let (x, y) = (1.25, SIGN_AT);
    let hint = hint(hole, units).to_uppercase();
    match cut(&hint, 22) {
        Some(at) => {
            words(m, &hint[..at], v(x, y - 1.08, 0.2), 0.56, 4.3, NAVY);
            words(m, &hint[at + 1..], v(x, y - 1.66, 0.2), 0.56, 4.3, NAVY);
        }
        None => words(m, &hint, v(x, y - 1.36, 0.2), 0.62, 4.6, NAVY),
    }
}

/// What sits on top of a sign.
fn crest(m: &mut Shape, theme: Theme, high: f32) {
    let top = v(0.0, high, 0.0);
    match theme {
        Theme::Plain => {
            m.lathe(top, &[(0.0, 0.0), (0.2, 0.0), (0.26, 0.6), (0.7, 1.0), (0.7, 1.1), (0.0, 1.0)], 10, |_| TANGERINE);
            white_ball(m, top + Vec3::Y * 1.75, 0.95);
        }
        // A gable with a coin in it.
        Theme::Bank => {
            let (a, b, c) = (v(-4.6, high + 0.45, 0.2), v(4.6, high + 0.45, 0.2), v(0.0, high + 2.5, 0.2));
            m.cube(v(0.0, high + 0.25, 0.0), v(9.2, 0.45, 0.7), WHITE).tri(a, b, c, WHITE).tri(b, a, c, WHITE);
            m.disc(v(0.0, high + 1.2, 0.24), 0.72, 0xF2BE35);
            words(m, "$", v(0.0, high + 1.2, 0.27), 1.1, 1.0, 0x8A5F14);
        }
        Theme::Mill => {
            m.block((high, high + 1.9), (1.0, -0.7, 0.7), (0.7, -0.5, 0.5), CREAM).block((high + 1.9, high + 2.7), (0.95, -0.7, 0.7), (0.1, -0.1, 0.1), SKY_BLUE);
            for k in 0..4 {
                let mut it = Shape::new();
                it.cube(v(0.0, 1.05, 0.0), v(0.1, 2.1, 0.08), TIMBER).cube(v(0.24, 1.25, 0.0), v(0.46, 1.6, 0.05), if k % 2 == 0 { TANGERINE } else { WHITE });
                m.add(&it, Transform::from_xyz(0.0, high + 1.5, 0.85).with_rotation(Quat::from_rotation_z(k as f32 * FRAC_PI_2 + 0.5)));
            }
        }
        Theme::Gap => {
            for x in [-2.6, 0.0, 2.6] {
                m.cube(v(x, high + 0.08, 0.0), v(1.2, 0.16, 0.9), TANGERINE).column(v(x, high + 0.1, 0.0), 1.5, (0.45, 0.08), 10, TANGERINE);
                m.column(v(x, high + 0.6, 0.0), 0.34, (0.34, 0.26), 10, WHITE);
            }
        }
        Theme::Tunnel => {
            for x in [-1.05, 1.05] {
                let c = v(x, high + 0.8, 0.0);
                m.sphere(c, Vec3::splat(0.95), (8, 14), |_, _| WHITE);
                m.sphere(c + v(-x * 0.12, -0.05, 0.66), v(0.44, 0.44, 0.34), (6, 10), |_, _| SKY_BLUE);
                m.sphere(c + v(-x * 0.14, -0.06, 0.88), v(0.22, 0.22, 0.18), (5, 8), |_, _| DARK);
                m.ring(c + Vec3::Z * 0.82, 1.02, 0.12, NAVY);
            }
        }
        Theme::Volcano => {
            m.lathe(top, &[(2.1, 0.0), (0.8, 1.9), (0.6, 1.9), (0.5, 1.6), (0.0, 1.6)], 9, |k| if k == 0 { 0x6B5668 } else { 0xF58B3C });
            m.glowing();
            for k in 0..5 {
                let a = k as f32 / 5.0 * TAU + 0.6;
                m.blob(v(a.cos() * 0.8, high + 2.5 + 0.5 * rand(k, 403), a.sin() * 0.4), Vec3::splat(0.24), 0.2, k, 0xFFB23E);
            }
            m.lit();
        }
        // An arrow of bulbs that points at the hole.
        Theme::Casino => {
            for (z, color, more) in [(0.0, LEMON, 0.0), (0.1, 0x1C6670, -0.28)] {
                let y = high + 1.4;
                m.cube(v(-0.6, y, z), v(5.6 + more, 1.3 + more, 0.3), color);
                let (a, b, c) = (v(2.1, y - 1.3 - more, z + 0.16), v(2.1, y + 1.3 + more, z + 0.16), v(4.0 + more, y, z + 0.16));
                m.tri(a, b, c, color).tri(b, a, c, color);
            }
            words(m, "LUCKY 7", v(-0.7, high + 1.4, 0.28), 0.95, 4.6, LEMON);
            m.glowing();
            for k in 0..8 {
                for y in [high + 0.75, high + 2.05] {
                    m.sphere(v(1.9 - k as f32 * 0.74, y, 0.2), Vec3::splat(0.13), (4, 6), |_, _| BULB);
                }
            }
            m.lit();
        }
        Theme::Bath => {
            let mut it = Shape::new();
            duck(&mut it, 1.25);
            m.add(&it, Transform::from_xyz(0.0, high + 0.5, 0.0).with_rotation(Quat::from_rotation_y(0.5)));
            for k in 0..9 {
                let r = 0.25 + rand(k, 404) * 0.35;
                m.sphere(v(k as f32 * 0.85 - 3.4, high + r * 0.6, 0.1), Vec3::splat(r), (5, 9), |a, _| if a < 2 { WHITE } else { 0xCFF0F0 });
            }
        }
        Theme::Castle => {
            for k in 0..7 {
                m.cube(v(k as f32 * 1.1 - 3.3, high + 0.4, 0.0), v(0.62, 0.8, 0.4), 0xE9DDF2);
            }
            // A crown.
            m.glowing();
            m.column(v(0.0, high + 0.9, 0.0), 0.5, (0.95, 1.05), 10, 0xFFC94A);
            for k in 0..5 {
                let a = k as f32 / 5.0 * TAU + 0.3;
                let p = v(a.cos() * 0.95, high + 1.35, a.sin() * 0.95);
                m.column(p, 0.85, (0.3, 0.0), 5, 0xFFD766).sphere(p + Vec3::Y * 0.9, Vec3::splat(0.15), (4, 6), |_, _| WHITE);
            }
            m.lit();
        }
    }
}
