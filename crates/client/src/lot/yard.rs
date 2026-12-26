//! What stands out on the lot of the mall: the truck, the stage, the gas station, the lamps and trees, and the edges.

use super::{craft::*, *};
use crate::{scene::CHROME, signs::{self, Corner}};

/// Each of them by itself, to look for places that flicker and to count what they cost.
#[cfg(test)]
pub const MADE: [(&str, fn(&mut Shape)); 6] = [("Phil's desk", jobs::desk), ("pizza truck", truck::truck), ("stage", stage::stage), ("gas station", gas::station), ("lamps and trees", lamps_and_trees), ("edges", edges)];

/// What stands out on the lot: the gas station, the pizza truck and the booth.
pub fn stands(m: &mut Shape, lamps: &mut Vec<Lamp>) {
    gas::station(m);
    let mut it = Shape::new();
    truck::truck(&mut it);
    m.add(&it, stand(meet::TRUCK.x, 0.0, meet::TRUCK.s, 0.0));
    let mut it = Shape::new();
    stage::stage(&mut it);
    m.add(&it, stand(meet::BOOTH.x, 0.0, meet::BOOTH.s, 0.0));
    let (truck, booth) = (meet::TRUCK, meet::BOOTH);
    lamps.push(lamp((truck.x, 2.0, truck.s - truck.half_length), 0xFFE2A0, 1.2, 7.0));
    lamps.push(lamp((booth.x, 2.6, booth.s - booth.half_length), VIOLET, 1.8, 9.0));
}

/// The tall lamps with their two arms, and the trees in tubs.
pub fn lamps_and_trees(m: &mut Shape) {
    for (i, it) in meet::LAMPS.into_iter().enumerate() {
        let mut one = Shape::new();
        mast(&mut one, it.high, ["A", "B", "C", "D", "E", "F"][i % 6]);
        m.add(&one, stand(it.x, 0.0, it.s, 0.0));
    }
    for (i, it) in meet::TUBS.into_iter().enumerate() {
        let mut one = Shape::new();
        tub(&mut one, it.half_width, i as i32);
        m.add(&one, stand(it.x, 0.0, it.s, 0.0));
    }
}

/// A lamp on a foot of concrete that has met a few cars, with the letter of its row, so that people can say where they are.
fn mast(m: &mut Shape, high: f32, row: &str) {
    let post = |y: f32| mix(0.13, 0.075, y / high);
    m.lathe(Vec3::ZERO, &[(0.54, 0.0), (0.54, 0.10), (0.46, 0.14), (0.46, 0.30)], 14, |_| CONCRETE);
    m.lathe(Vec3::ZERO, &[(0.475, 0.30), (0.475, 0.72)], 14, |_| 0xE0A93A);
    m.lathe(Vec3::ZERO, &[(0.475, 0.72), (0.46, 0.72), (0.46, 0.86), (0.38, 0.95), (0.0, 0.95)], 14, |_| CONCRETE);
    slab(m, Vec3::Y * 0.95, (0.46, 0.46), 0.05, Corner::Cut(0.05), 0.0, (STEEL, STEEL));
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.lathe(v(x * 0.17, 1.0, z * 0.17), &[(0.035, 0.0), (0.035, 0.05), (0.0, 0.055)], 6, |_| CHROME);
    }
    m.lathe(Vec3::ZERO, &[(0.17, 1.0), (0.17, 1.14), (post(1.2), 1.18), (post(high), high), (0.0, high + 0.06)], 10, |_| STEEL);
    m.lathe(Vec3::ZERO, &[(post(high), high - 0.62), (0.13, high - 0.60), (0.13, high - 0.34), (post(high), high - 0.32)], 10, |_| 0x57536E);
    for side in [-1.0f32, 1.0] {
        let arm = [v(side * 0.05, high - 0.47, 0.0), v(side * 0.75, high - 0.40, 0.0), v(side * 1.22, high + 0.02, 0.0)];
        pipe(m, &bow(&arm, 0.35), 0.05, 7, STEEL);
        // Flat in front and thicker where the arm comes in.
        let c = v(side * 1.72, high + 0.04, 0.0);
        let (near, far) = (v(side * -0.62, 0.0, 0.0), v(side * 0.60, 0.0, 0.0));
        let ring = |x: Vec3, w: f32, low: f32, up: f32| [c + x + v(0.0, low, w), c + x + v(0.0, low, -w), c + x + v(0.0, up, -w * 0.72), c + x + v(0.0, up, w * 0.72)];
        let rings = [ring(near, 0.13, -0.05, 0.06), ring(near * 0.55, 0.25, -0.07, 0.13), ring(far, 0.21, -0.07, 0.03)];
        for w in rings.windows(2) {
            for k in 0..4 {
                let (a, b, c, d) = (w[0][k], w[1][k], w[1][(k + 1) % 4], w[0][(k + 1) % 4]);
                if side > 0.0 { m.quad(d, c, b, a, 0x57536E) } else { m.quad(a, b, c, d, 0x57536E) };
            }
        }
        for (r, flip) in [(rings[0], side > 0.0), (rings[2], side < 0.0)] {
            if flip { m.quad(r[0], r[3], r[2], r[1], 0x57536E) } else { m.quad(r[0], r[1], r[2], r[3], 0x57536E) };
        }
        // The lens lies in a frame.
        for z in [-0.185, 0.185] {
            m.cube(c + v(side * 0.12, -0.085, z), v(0.92, 0.05, 0.04), 0x57536E);
        }
        m.glowing().cube(c + v(side * 0.12, -0.075, 0.0), v(0.84, 0.03, 0.33), 0xFFF1CE).lit();
    }
    for turn in [0.0, PI] {
        let mut it = Shape::new();
        signs::board(&mut it, v(0.0, 3.5, 0.17), (0.74, 0.74), Corner::Round(0.12), (0.05, 0.05), CREAM, 0x4A3F6E);
        signs::write(&mut it, Face::Kanit, row, v(0.0, 3.5, 0.20), 0.72, 0.5, CREAM);
        for y in [3.3, 3.7] {
            it.cube(v(0.0, y, 0.08), v(0.2, 0.05, 0.10), STEEL);
        }
        m.add(&it, Transform::from_rotation(Quat::from_rotation_y(turn)));
    }
}

/// A tree in a tub with a bench all around, and a string of lamps in its crown. All of it stays below the signs behind it.
fn tub(m: &mut Shape, half: f32, seed: i32) {
    const WOOD: [Rgb; 2] = [0xA8745A, 0x96664F];
    let (r, inner) = (half - 0.08, half - 0.50);
    slab(m, Vec3::ZERO, (r * 2.0 - 0.24, r * 2.0 - 0.24), 0.40, Corner::Cut(0.30), 0.0, (0x8A8099, CONCRETE));
    // Five slats on each side, that meet in the corners.
    for k in 0..4 {
        let mut it = Shape::new();
        for i in 0..5 {
            let z = r - i as f32 * 0.09;
            let (a, b) = (z - 0.035, z + 0.035);
            let p = |x: f32, y: f32, z: f32| v(x, y, z);
            let (l, h) = (0.42, 0.50);
            it.quad(p(-b, h, b), p(b, h, b), p(a, h, a), p(-a, h, a), WOOD[i % 2]);
            it.quad(p(-b, l, b), p(b, l, b), p(b, h, b), p(-b, h, b), WOOD[i % 2]);
        }
        m.add(&it, Transform::from_rotation(Quat::from_rotation_y(k as f32 * FRAC_PI_2)));
    }
    slab(m, Vec3::Y * 0.36, (inner * 2.0, inner * 2.0), 0.58, Corner::Cut(0.22), 0.05, (CONCRETE, 0xB9AFC4));
    slab(m, Vec3::Y * 0.92, (inner * 2.0 - 0.28, inner * 2.0 - 0.28), 0.045, Corner::Cut(0.18), 0.0, (0x5A4148, 0x5A4148));
    m.surface(Surface::Leaves);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU + seed as f32;
        m.blob(v(a.cos() * 0.46, 1.02, a.sin() * 0.46), v(0.27, 0.19, 0.27), 0.25, seed * 9 + k, HEDGE[k as usize % 2]);
    }
    m.lit();
    // The trunk, and where it forks.
    const BARK: Rgb = 0x6E4F52;
    let fork = v(0.04, 1.95, 0.0);
    pipe(m, &[v(-0.03, 0.90, 0.0), v(0.03, 1.4, 0.02), fork], 0.12, 8, BARK);
    for to in [v(-0.55, 2.75, 0.12), v(0.60, 2.70, -0.10), v(0.05, 2.9, -0.2)] {
        pipe(m, &[fork - Vec3::Y * 0.10, fork.lerp(to, 0.45) + Vec3::Y * 0.05, to], 0.07, 6, BARK);
    }
    m.surface(Surface::Leaves);
    let turn = Quat::from_rotation_y(seed as f32 * 1.7);
    let crown = [
        (v(0.0, 3.62, 0.0), v(0.88, 0.68, 0.88), 0x4E8A66), (v(0.62, 3.02, 0.28), v(0.68, 0.56, 0.68), 0x3F7A60), (v(-0.66, 3.08, 0.12), v(0.66, 0.58, 0.66), 0x3F7A60),
        (v(0.08, 2.96, -0.62), v(0.68, 0.54, 0.66), 0x356A58), (v(-0.10, 2.86, 0.60), v(0.62, 0.48, 0.60), 0x4E8A66),
    ];
    for (k, (at, r, color)) in crown.into_iter().enumerate() {
        m.blob(turn * at, r, 0.16, seed * 5 + k as i32, color);
    }
    m.lit();
    // The string goes once and a half around it from the bottom to the top.
    let on = |t: f32| {
        let a = t * TAU * 1.6 + seed as f32;
        let y = mix(2.75, 4.05, t);
        let out = 1.22 * (1.0 - ((y - 3.05) / 1.32).powi(2)).max(0.05).sqrt();
        v(a.cos() * out, y, a.sin() * out)
    };
    let line: Vec<Vec3> = (0..=27).map(|i| i as f32 / 27.0).map(|t| on(t) - Vec3::Y * 0.05 * (t * 27.0 / 3.0 * PI).sin().abs()).collect();
    pipe(m, &line, 0.014, 3, 0x2F4A48);
    m.glowing();
    for k in 0..10 {
        m.sphere(on(k as f32 / 9.0) - Vec3::Y * 0.05, Vec3::splat(0.062), (4, 6), |_, _| WARM);
    }
    m.lit();
}

/// Hedges towards the street and along the right, on a low wall, and the bar across the way out.
pub fn edges(m: &mut Shape) {
    let (half, from, to) = (meet::HALF, meet::FROM, meet::TO);
    let mut row = |a: Vec3, b: Vec3, seed: i32| {
        let mut it = Shape::new();
        hedge(&mut it, (b - a).length(), seed);
        m.add(&it, Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::X, (b - a).normalize())));
    };
    row(v(-half, 0.0, -from), v(-7.8, 0.0, -from), 0);
    row(v(6.7, 0.0, -from), v(half, 0.0, -from), 100);
    row(v(half + WIDE + 0.6, 0.0, -from), v(half + WIDE + 0.6, 0.0, 163.0), 200);
    row(v(half + WIDE + 0.6, 0.0, 137.0), v(half + WIDE + 0.6, 0.0, -to), 300);
    bar(m, v(0.0, 0.0, -from));
}

/// A hedge that somebody clips on Mondays, on a wall with a coping, with a post at each end. It goes along x from 0.
fn hedge(m: &mut Shape, long: f32, seed: i32) {
    m.cube(v(long / 2.0, 0.22, 0.0), v(long - 0.1, 0.44, 1.02), 0x8A8099);
    m.cube(v(long / 2.0, 0.49, 0.0), v(long - 0.1, 0.12, 1.20), CONCRETE);
    for x in [0.32, long - 0.32] {
        m.cube(v(x, 0.62, 0.0), v(0.64, 1.24, 1.26), 0x8A8099);
        m.cube(v(x, 1.29, 0.0), v(0.78, 0.13, 1.38), CONCRETE);
    }
    // Each bush is a stretch of the same flat top, and stands a little before or behind the next.
    m.surface(Surface::Leaves);
    let ends = (0.60, long - 0.60);
    let count = ((ends.1 - ends.0) / 2.3).round() as i32;
    let step = (ends.1 - ends.0) / count as f32;
    const SIDE: [(f32, f32); 8] = [(0.44, 0.50), (0.52, 0.70), (0.53, 1.12), (0.42, 1.32), (-0.42, 1.32), (-0.53, 1.12), (-0.52, 0.70), (-0.44, 0.50)];
    for i in 0..count {
        let r = |k: i32| rand(seed + i, k);
        let x = ends.0 + i as f32 * step;
        let (up, over) = (0.96 + r(1) * 0.10, 0.95 + r(2) * 0.12);
        let rows: Vec<Vec<Vec3>> = SIDE.iter().enumerate().map(|(k, &(z, y))| {
            (0..=4).map(|j| {
                let t = j as f32 / 4.0;
                let rough = |q: i32| (rand(seed + i * 7 + j, k as i32 * 5 + q) - 0.5) * 0.09;
                let in_ = if j == 0 || j == 4 { 0.90 } else { 1.0 };
                v(x + mix(-0.06, step + 0.06, t), 0.5 + (y - 0.5) * up * in_ + rough(1), z * over * in_ + rough(2))
            }).collect()
        }).collect();
        m.skin(&rows, |_, _| Some(HEDGE[(r(3) * 2.0) as usize % 2]));
    }
    m.lit();
}

/// The bar across the way out, resting in a fork. The machine beside it takes every card but yours.
fn bar(m: &mut Shape, at: Vec3) {
    const HIGH: f32 = 0.98;
    // The machine, which looks at whoever wants to get out.
    let mut it = Shape::new();
    slab(&mut it, Vec3::ZERO, (0.70, 0.62), 0.14, Corner::Round(0.08), 0.03, (CONCRETE, CONCRETE));
    slab(&mut it, Vec3::Y * 0.14, (0.52, 0.44), 1.26, Corner::Round(0.07), 0.0, (0xE0A93A, 0xE0A93A));
    slab(&mut it, v(0.0, 1.40, 0.06), (0.62, 0.66), 0.10, Corner::Round(0.07), 0.03, (CREAM, CREAM));
    under(&mut it, v(0.0, 1.40, 0.06), (0.62, 0.66), Corner::Round(0.07), 0x8A8099);
    it.cube(v(0.0, 0.98, 0.215), v(0.42, 0.72, 0.03), RUBBER);
    it.glowing();
    it.cube(v(0.0, 1.17, 0.232), v(0.31, 0.20, 0.02), 0x8FC7B0);
    signs::write(&mut it, Face::Block, "NO", v(0.0, 1.17, 0.275), 0.17, 0.26, 0x2A3A48);
    it.lit();
    it.cube(v(0.0, 0.93, 0.24), v(0.26, 0.07, 0.05), CHROME);
    it.cube(v(0.0, 0.93, 0.262), v(0.19, 0.02, 0.03), RUBBER);
    turned(&mut it, v(0.0, 0.75, 0.23), &[(0.055, 0.0), (0.055, 0.03), (0.0, 0.035)], 10, |_| 0xC9573C);
    m.add(&it, Transform::from_translation(at + v(-7.15, 0.0, -0.05)).with_rotation(Quat::from_rotation_y(PI)));
    // The post it turns on, with a weight on the short end.
    slab(m, at + v(-6.42, 0.0, 0.0), (0.34, 0.40), 0.80, Corner::Round(0.06), 0.0, (STEEL, STEEL));
    turned(m, at + v(-6.42, HIGH, -0.20), &[(0.17, 0.0), (0.21, 0.02), (0.21, 0.38), (0.17, 0.40), (0.0, 0.40)], 14, |_| STEEL);
    m.add(&{
        let mut cap = Shape::new();
        turned(&mut cap, Vec3::ZERO, &[(0.17, 0.0), (0.0, 0.01)], 14, |_| CHROME);
        cap
    }, Transform::from_translation(at + v(-6.42, HIGH, -0.20)).with_rotation(Quat::from_rotation_y(PI)));
    m.cube(at + v(-6.72, HIGH, 0.0), v(0.36, 0.30, 0.22), 0x57536E);
    let tall = |x: f32| mix(0.21, 0.11, (x + 6.2) / 12.6);
    for i in 0..13 {
        let (a, b) = (-6.22 + i as f32 * 0.97, -6.22 + (i + 1) as f32 * 0.97);
        let color = if i % 2 == 0 { CREAM } else { 0xE0A93A };
        let p = |x: f32, up: f32, z: f32| at + v(x, HIGH + up * tall(x) / 2.0, z);
        for z in [-0.045f32, 0.045] {
            let q = [p(a, -1.0, z), p(b, -1.0, z), p(b, 1.0, z), p(a, 1.0, z)];
            if z > 0.0 { m.quad(q[0], q[1], q[2], q[3], color) } else { m.quad(q[1], q[0], q[3], q[2], color) };
        }
        m.quad(p(a, 1.0, 0.045), p(b, 1.0, 0.045), p(b, 1.0, -0.045), p(a, 1.0, -0.045), color);
        m.quad(p(a, -1.0, -0.045), p(b, -1.0, -0.045), p(b, -1.0, 0.045), p(a, -1.0, 0.045), color);
    }
    // The fork.
    m.cube(at + v(6.36, 0.05, 0.0), v(0.36, 0.10, 0.36), CONCRETE);
    m.cube(at + v(6.36, 0.48, 0.0), v(0.13, 0.78, 0.13), STEEL);
    m.cube(at + v(6.36, 0.88, 0.0), v(0.13, 0.07, 0.30), STEEL);
    for z in [-0.12, 0.12] {
        m.cube(at + v(6.36, 1.01, z), v(0.13, 0.20, 0.06), STEEL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Or one could drive through it.
    #[test]
    fn nothing_as_low_as_a_car_stands_out_over_what_is_solid() {
        let here = |draw: fn(&mut Shape), it: meet::Solid| {
            let (mut m, mut one) = (Shape::new(), Shape::new());
            draw(&mut one);
            m.add(&one, stand(it.x, 0.0, it.s, 0.0));
            m
        };
        let mut snacks = Shape::new();
        super::super::wing::snack_swing(&mut snacks);
        for (name, shape, it) in [("snacks", snacks, meet::SHOP), ("truck", here(truck::truck, meet::TRUCK), meet::TRUCK), ("stage", here(stage::stage, meet::BOOTH), meet::BOOTH)] {
            let out = shape.faces().filter(|f| f.at.iter().any(|p| p.y < 2.2)).flat_map(|f| f.at).filter(|p| p.y < 2.2);
            let out = out.map(|p| ((p.x - it.x).abs() - it.half_width).max((-p.z - it.s).abs() - it.half_length)).fold(f32::MIN, f32::max);
            assert!(out < 0.03, "{name} stands out by {out:.3} m");
        }
    }

    #[test]
    #[ignore = "prints what the lot costs"]
    fn what_the_lot_costs() {
        for (name, draw) in MADE.into_iter().chain(shops::MADE) {
            let mut m = Shape::new();
            draw(&mut m);
            println!("{name}: {} triangles, {:?}", m.triangles(), m.bounds());
        }
        for (i, piece) in build().into_iter().enumerate() {
            println!("piece {i}: {} triangles", piece.shape.triangles());
        }
    }
}
