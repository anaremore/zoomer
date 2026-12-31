//! The truck that sells pizza on the lot: a step van with its hatch open towards the lot, and a slice on its roof that no
//! car could finish. It is as long and as deep as `meet::TRUCK`, its nose to +x.

use super::{craft::*, *};
use crate::{lettering::letters_in, people::cast, scene::{CHROME, GLASS}, signs::{self, Corner}};

const PAINT: Rgb = 0x2F9E8C;
const DEEP: Rgb = 0x237A72;
const INK: Rgb = 0x4A2A5E;

/// Its sides, its tail, and where the box ends and the cab begins.
const FRONT: f32 = 1.12;
const BACK: f32 = -1.32;
const TAIL: f32 = -3.5;
const CAB: f32 = 1.9;
/// How much narrower the cab is on both sides.
const LESS: f32 = 0.05;
/// Where the walls of the box bend over into its roof.
const EDGE: f32 = 2.97;
const ROUND: f32 = 0.18;
const WHEELS: [f32; 2] = [-2.2, 2.45];
const ARCH: f32 = 0.56;
const AXLE: f32 = 0.46;
/// The hatch: from left to right and from bottom to top.
const HATCH: ((f32, f32), (f32, f32)) = ((-2.7, 0.9), (1.45, 2.4));

pub fn truck(m: &mut Shape) {
    walls(m);
    roof(m);
    cab(m);
    tail(m);
    for x in WHEELS {
        for side in [0.0, PI] {
            let mut it = Shape::new();
            corner(&mut it);
            let z = if side == 0.0 { FRONT } else { -BACK };
            let x = if side == 0.0 { x } else { -x };
            m.add(&it, Transform::from_rotation(Quat::from_rotation_y(side)) * Transform::from_xyz(x, 0.0, z));
        }
    }
    m.cube(v(0.0, 0.46, (FRONT + BACK) / 2.0), v(6.7, 0.16, 1.5), RUBBER);
    kitchen(m);
    hatch(m);
    // Its name on both sides.
    for side in [0.0, PI] {
        let mut it = Shape::new();
        signs::board(&mut it, v(0.0, 0.0, 0.06), (5.1, 0.62), Corner::Round(0.12), (0.2, 0.0), CREAM, CREAM);
        let mut name = Shape::new();
        let wide = letters_in(&mut name, Face::Fat, "Hook & Slice", 0.62, INK);
        it.add(&name, Transform::from_xyz(0.0, 0.0, 0.09).with_scale(v((4.5 / wide).min(1.15), 1.0, 1.0)));
        let z = if side == 0.0 { FRONT } else { BACK };
        m.add(&it, Transform::from_xyz(-0.85, 2.83, z).with_rotation(Quat::from_rotation_y(side)));
    }
    slice(m);
}

/// The arch of a wheel over the line `low`, from left to right.
fn over(x: f32, r: f32, low: f32) -> Vec<Vec2> {
    let a = ((low - AXLE) / r).asin();
    arc((x, AXLE), r, PI - a, a, 14).collect()
}

/// Both sides of the box: a cream band at the bottom, a rail to be bumped into, and the paint above.
fn walls(m: &mut Shape) {
    const BAND: f32 = 0.83;
    for side in [0.0, PI] {
        let mut it = Shape::new();
        let open = side == 0.0;
        // Seen from behind, the tail is on the right.
        let way = if open { 1.0 } else { -1.0 };
        let (left, right) = if open { (TAIL, CAB) } else { (-CAB, -TAIL) };
        let wheel = WHEELS[0] * way;
        let mut wall = vec![Vec2::new(left, BAND)];
        wall.extend(over(wheel, ARCH, BAND));
        wall.extend(dots(&[(right, BAND), (right, EDGE), (left, EDGE)]));
        let ((a, b), (c, d)) = HATCH;
        let mut rings = vec![wall];
        if open {
            rings.push(dots(&[(a, c), (a, d), (b, d), (b, c)]));
        }
        plate(&mut it, &rings, (-0.06, 0.0), (PAINT, DEEP), false);
        let arch = over(wheel, ARCH, 0.5);
        let low: Vec<Vec2> = arch.iter().copied().filter(|p| p.y < BAND).collect();
        let half = low.len() / 2;
        let end = |x: f32| Vec2::new(x, BAND);
        let (from, to) = over(wheel, ARCH, BAND).into_iter().fold((f32::MAX, f32::MIN), |(l, h), p| if p.y < BAND + 1e-3 { (l.min(p.x), h.max(p.x)) } else { (l, h) });
        let mut one = dots(&[(left, 0.5)]);
        one.extend(&low[..half]);
        one.extend([end(from), end(left)]);
        let mut two = low[half..].to_vec();
        two.extend([Vec2::new(right, 0.5), end(right), end(to)]);
        plate(&mut it, &[one], (-0.06, 0.015), (CREAM, DEEP), false);
        plate(&mut it, &[two], (-0.06, 0.015), (CREAM, DEEP), false);
        // As high as the shadow of the counter ends, whose edge would be ragged on the paint.
        for (a, b) in [(left + 0.02, from - 0.09), (to + 0.09, right - 0.02)] {
            it.cube(v((a + b) / 2.0, BAND + 0.045, 0.0), v(b - a, 0.11, 0.09), RUBBER);
        }
        // Where its sheets meet.
        for x in [-3.0, 1.22] {
            it.cube(v(x * way, 1.88, 0.0), v(0.035, 2.0, 0.024), DEEP);
        }
        if !open {
            // The vent of the fridge, and where one fills in the gas.
            it.cube(v(1.9, 1.6, 0.0), v(0.9, 0.7, 0.06), DEEP);
            for k in 0..4 {
                it.cube(v(1.9, 1.37 + k as f32 * 0.155, 0.03), v(0.78, 0.06, 0.05), PAINT);
            }
            it.cube(v(-0.7, 1.15, 0.0), v(0.36, 0.36, 0.05), CREAM);
        }
        m.add(&it, Transform::from_xyz(0.0, 0.0, if open { FRONT } else { BACK }).with_rotation(Quat::from_rotation_y(side)));
    }
}

/// The roof with its round edges, and both ends of the box.
fn roof(m: &mut Shape) {
    let bend: Vec<Vec2> = arc((FRONT - ROUND, EDGE), ROUND, 0.0, FRAC_PI_2, 3).collect();
    let far: Vec<Vec2> = arc((BACK + ROUND, EDGE), ROUND, FRAC_PI_2, PI, 3).collect();
    let at = |x: f32, p: Vec2| v(x, p.y, p.x);
    for (line, color) in [(&bend, PAINT), (&far, PAINT)] {
        let rows: Vec<Vec<Vec3>> = line.iter().map(|&p| vec![at(TAIL, p), at(CAB, p)]).collect();
        m.skin(&rows, |_, _| Some(color));
    }
    m.floor((TAIL, CAB), (BACK + ROUND, FRONT - ROUND), EDGE + ROUND, PAINT);
    // Seen from the tail, and from the nose where the cab is lower.
    let mut end = dots(&[(BACK, 0.5), (FRONT, 0.5)]);
    end.extend(bend.iter().chain(&far));
    let middle = v(0.0, 2.0, (FRONT + BACK) / 2.0);
    // Just before the edges of the walls.
    let (tail, nose) = (TAIL - 0.01, CAB + 0.01);
    for i in 0..end.len() {
        let (a, b) = (end[i], end[(i + 1) % end.len()]);
        m.tri(middle + Vec3::X * tail, at(tail, a), at(tail, b), PAINT).tri(middle + Vec3::X * nose, at(nose, b), at(nose, a), PAINT);
    }
    // One chimney, for the oven.
    m.lathe(v(1.35, EDGE + ROUND, -0.55), &[(0.17, 0.0), (0.14, 0.05), (0.14, 0.36), (0.25, 0.38), (0.25, 0.46), (0.0, 0.54)], 10, |i| if i < 3 { 0x8C829A } else { CHROME });
}

/// The nose, from the bumper over the hood and the glass to the roof.
const NOSE: [(f32, f32); 11] = [
    (3.42, 0.5), (3.47, 0.6), (3.47, 1.18), (3.43, 1.30), (3.32, 1.38), (2.84, 1.56), (2.44, 2.70), (2.37, 2.83), (2.26, 2.92), (2.12, 2.96), (CAB, 2.97),
];

fn cab(m: &mut Shape) {
    let (front, back) = (FRONT - LESS, BACK + LESS);
    let line = dots(&NOSE);
    let rows: Vec<Vec<Vec3>> = line.iter().map(|p| vec![v(p.x, p.y, front), v(p.x, p.y, back)]).collect();
    for w in [0..5, 4..6, 5..7, 6..11] {
        m.skin(&rows[w], |_, _| Some(PAINT));
    }
    let arch: Vec<Vec2> = over(WHEELS[1], ARCH, 0.5).into_iter().map(|p| p.max(Vec2::new(CAB, 0.0))).collect();
    for side in [1.0f32, -1.0] {
        let way = |ring: &[Vec2]| -> Vec<Vec2> { if side > 0.0 { ring.to_vec() } else { ring.iter().rev().map(|p| Vec2::new(-p.x, p.y)).collect() } };
        let mut it = Shape::new();
        let ring: Vec<Vec2> = line.iter().chain(&arch).copied().collect();
        plate(&mut it, &[way(&ring)], (-0.06, 0.0), (PAINT, PAINT), false);
        // A door with its glass, a handle and a mirror.
        let door = dots(&[(1.97, 1.14), (2.93, 1.14), (2.86, 1.50), (2.40, 2.72), (1.97, 2.76)]);
        let hole = dots(&[(2.06, 1.66), (2.06, 2.62), (2.34, 2.60), (2.69, 1.66)]);
        plate(&mut it, &[way(&door), way(&hole)], (0.0, 0.035), (PAINT, DEEP), false);
        it.surface(Surface::Glass);
        let q: Vec<Vec3> = way(&dots(&[(2.05, 1.65), (2.70, 1.65), (2.35, 2.62), (2.05, 2.63)])).iter().map(|p| p.extend(0.012)).collect();
        it.quad(q[0], q[1], q[2], q[3], GLASS).lit();
        it.cube(v(side * 2.13, 1.46, 0.05), v(0.2, 0.05, 0.05), CHROME);
        // On the side of the mall the mirror is folded in, as there a car passes close by.
        let (x, out, deep) = if side > 0.0 { (2.80, 0.2, 0.17) } else { (-2.66, 0.07, 0.08) };
        for y in [1.95, 2.28] {
            it.rod(v(side * 2.72, y, -0.02), v(x, y, out), 0.02, 5, RUBBER);
        }
        it.cube(v(x, 2.11, out), v(if side > 0.0 { 0.1 } else { 0.17 }, 0.46, deep), RUBBER);
        let turn = if side > 0.0 { 0.0 } else { PI };
        m.add(&it, Transform::from_xyz(0.0, 0.0, if side > 0.0 { front } else { back }).with_rotation(Quat::from_rotation_y(turn)));
    }
    let middle = (front + back) / 2.0;
    // Two panes, in a frame that leans as they do.
    let (low, high) = (line[5], line[6]);
    let lean = (low.x - high.x).atan2(high.y - low.y);
    let long = low.distance(high);
    let place = Transform::from_translation(low.lerp(high, 0.5).extend(middle)).with_rotation(right() * Quat::from_rotation_x(-lean));
    let mut glass = Shape::new();
    let (w, h) = (1.06, long / 2.0);
    let pane = |a: f32, b: f32| dots(&[(a, -h + 0.09), (a, h - 0.05), (b, h - 0.05), (b, -h + 0.09)]);
    plate(&mut glass, &[dots(&[(-w, -h), (w, -h), (w, h), (-w, h)]), pane(-w + 0.08, -0.04), pane(0.04, w - 0.08)], (0.0, 0.035), (DEEP, DEEP), false);
    glass.surface(Surface::Glass);
    for (a, b) in [(-w + 0.07, -0.03), (0.03, w - 0.07)] {
        glass.quad(v(a, -h + 0.08, 0.012), v(b, -h + 0.08, 0.012), v(b, h - 0.04, 0.012), v(a, h - 0.04, 0.012), GLASS);
    }
    glass.lit();
    for x in [-0.55, 0.5] {
        glass.rod(v(x, -h + 0.05, 0.05), v(x + 0.36, -h + 0.36, 0.05), 0.014, 4, RUBBER);
    }
    m.add(&glass, place);
    // The face: a grille of three bars, round lamps in rings, and a bumper.
    let mut face = Shape::new();
    signs::board(&mut face, v(0.0, 0.93, 0.03), (1.08, 0.46), Corner::Round(0.1), (0.05, 0.05), CREAM, RUBBER);
    for k in 0..3 {
        face.cube(v(0.0, 0.81 + k as f32 * 0.12, 0.045), v(0.94, 0.05, 0.03), CREAM);
    }
    for x in [-0.83, 0.83] {
        turned(&mut face, v(x, 0.93, 0.0), &[(0.21, 0.0), (0.21, 0.05), (0.16, 0.06), (0.15, 0.03)], 16, |_| CREAM);
        face.glowing();
        turned(&mut face, v(x, 0.93, 0.0), &[(0.155, 0.03), (0.09, 0.055), (0.0, 0.062)], 14, |_| 0xFFF3CF);
        face.lit();
        face.cube(v(x, 1.20, 0.0), v(0.2, 0.07, 0.05), AMBER);
    }
    m.add(&face, Transform::from_xyz(3.47, 0.0, middle).with_rotation(right()));
    slab(m, v(3.45, 0.40, middle), (0.3, 2.42), 0.2, Corner::Round(0.12), 0.03, (CHROME, CHROME));
    under(m, v(3.45, 0.40, middle), (0.3, 2.42), Corner::Round(0.12), RUBBER);
}

/// Two doors with hinges and a bar, lamps, and a bumper to stand on.
fn tail(m: &mut Shape) {
    let mut it = Shape::new();
    for side in [-1.0f32, 1.0] {
        it.cube(v(side * 0.50, 1.86, 0.0), v(0.94, 2.06, 0.06), PAINT);
        it.surface(Surface::Glass).cube(v(side * 0.50, 2.36, 0.022), v(0.5, 0.44, 0.03), GLASS).lit();
        for (x, y, w, h) in [(0.0, 0.245, 0.62, 0.05), (0.0, -0.245, 0.62, 0.05), (-0.285, 0.0, 0.05, 0.44), (0.285, 0.0, 0.05, 0.44)] {
            it.cube(v(side * 0.50 + x, 2.36 + y, 0.035), v(w, h, 0.04), DEEP);
        }
        for y in [1.1, 1.86, 2.62] {
            it.cube(v(side * 0.98, y, 0.03), v(0.16, 0.1, 0.05), CHROME);
        }
        it.cube(v(side * 1.12, 1.1, 0.01), v(0.13, 0.4, 0.05), RUBBER);
        it.glowing().cube(v(side * 1.12, 1.17, 0.02), v(0.09, 0.2, 0.05), 0xF0202A);
        it.cube(v(side * 1.12, 0.99, 0.02), v(0.09, 0.1, 0.05), AMBER).lit();
    }
    it.rod(v(0.1, 1.0, 0.06), v(0.1, 2.75, 0.06), 0.02, 6, CHROME);
    it.cube(v(0.18, 1.62, 0.07), v(0.24, 0.06, 0.04), CHROME);
    let middle = (FRONT + BACK) / 2.0;
    m.add(&it, Transform::from_xyz(TAIL, 0.0, middle).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)));
    slab(m, v(TAIL - 0.02, 0.42, middle), (0.16, 2.3), 0.16, Corner::Round(0.05), 0.02, (RUBBER, CHROME));
}

/// A wheel in the dark of its arch, which has a lip. The side of the truck is at z 0.
fn corner(m: &mut Shape) {
    const IN: f32 = -0.36;
    let arch: Vec<Vec2> = over(0.0, ARCH + 0.01, 0.5);
    let rows: Vec<Vec<Vec3>> = [-0.06, IN].map(|z| arch.iter().rev().map(|p| p.extend(z)).collect()).into();
    m.skin(&rows, |_, _| Some(0x1D1830));
    for w in arch.windows(2) {
        m.tri(v(0.0, 0.5, IN), w[1].extend(IN), w[0].extend(IN), 0x1D1830);
    }
    let mut lip = over(0.0, ARCH + 0.07, 0.5);
    lip.extend(over(0.0, ARCH, 0.5).into_iter().rev());
    lip.reverse();
    plate(m, &[lip], (0.0, 0.05), (DEEP, DEEP), false);
    wheel(m, v(0.0, AXLE, -0.19), AXLE, 0.27);
}

/// Everything behind the hatch in the light of its lamps: the oven, boxes on a shelf, and the cook.
fn kitchen(m: &mut Shape) {
    let ((a, b), (low, high)) = HATCH;
    let (a, b, low, high, deep) = (a - 0.25, b + 0.25, low - 0.5, high + 0.12, 0.16);
    let z = FRONT - 0.055;
    let mut it = Shape::new();
    let q = |x: f32, y: f32, z: f32| v(x, y, z);
    const WALL: Rgb = 0xE9BC82;
    it.quad(q(a, low, deep), q(b, low, deep), q(b, high, deep), q(a, high, deep), WALL);
    it.quad(q(a, low, z), q(a, low, deep), q(a, high, deep), q(a, high, z), 0xC98F5E);
    it.quad(q(b, low, deep), q(b, low, z), q(b, high, z), q(b, high, deep), 0xC98F5E);
    it.quad(q(a, high, deep), q(b, high, deep), q(b, high, z), q(a, high, z), 0xD9A870);
    // Tiles up to the shoulder.
    it.cube(v((a + b) / 2.0, 1.42, deep + 0.01), v(b - a, 0.9, 0.03), 0xF6E3C0);
    // The oven, with a dark mouth, a fire in it and a pipe.
    let oven = -2.12;
    it.cube(v(oven, 1.45, deep + 0.28), v(1.1, 1.3, 0.56), 0x8C5848);
    it.cube(v(oven, 2.13, deep + 0.28), v(1.2, 0.08, 0.62), 0xB8743C);
    it.rod(v(oven, 2.15, deep + 0.25), v(oven, 2.55, deep + 0.25), 0.1, 8, 0x8C829A);
    let mouth = |grow: f32| -> Vec<Vec2> { arc((oven, 1.68), 0.30 + grow, 0.0, PI, 8).chain(dots(&[(oven - 0.30 - grow, 1.58 - grow), (oven + 0.30 + grow, 1.58 - grow)])).collect() };
    plate(&mut it, &[mouth(0.06)], (deep + 0.55, deep + 0.60), (0xD9A870, 0xB8743C), false);
    plate(&mut it, &[mouth(0.0)], (deep + 0.60, deep + 0.612), (0x2A1A2E, 0x2A1A2E), false);
    plate(&mut it, &[dots(&[(oven - 0.2, 1.62), (oven + 0.2, 1.62), (oven + 0.12, 1.74), (oven + 0.04, 1.69), (oven - 0.05, 1.82), (oven - 0.12, 1.70)])], (deep + 0.61, deep + 0.628), (0xFF9A3C, 0xFF9A3C), false);
    // Boxes to go.
    it.cube(v(0.42, 1.84, deep + 0.2), v(1.15, 0.05, 0.4), 0x9A6A4A);
    for (x, y, turn) in [(0.12, 0, 0.0f32), (0.12, 1, 0.12), (0.12, 2, -0.08), (0.66, 0, 0.05), (0.66, 1, -0.1)] {
        let mut one = Shape::new();
        one.cube(Vec3::ZERO, v(0.44, 0.075, 0.36), if y == 1 { PAINT } else { 0xF6E3C0 });
        it.add(&one, Transform::from_xyz(x, 1.91 + y as f32 * 0.085, deep + 0.2).with_rotation(Quat::from_rotation_y(turn)));
    }
    it.add(&cook(), Transform::from_xyz(-0.72, 0.47, 0.50).with_rotation(Quat::from_rotation_y(PI)));
    it.lamplit(0.94);
    it.glowing().cube(v(-0.9, high - 0.03, 0.6), v(2.4, 0.05, 0.16), 0xFFF6E0).lit();
    m.add(&it, Transform::IDENTITY);
}

/// Leans on the counter and waits for whoever comes. Only what is over it.
fn cook() -> Shape {
    let mut pose = rig::Pose::default();
    pose.arm(-1.0, 0.75, 0.35, 0.75).arm(1.0, 0.95, 0.3, 0.55);
    let mut it = crate::crowd::eased(&rig::figure_near(&cast::look(3), &pose), 0.003);
    it.take(|f| f.at.iter().all(|p| p.y < 0.98));
    it
}

/// The counter, and the short awning over it.
fn hatch(m: &mut Shape) {
    let (a, b) = HATCH.0;
    let (x, wide) = ((a + b) / 2.0, b - a + 0.2);
    slab(m, v(x, 1.42, 1.07), (wide, 0.66), 0.07, Corner::Round(0.08), 0.02, (0x9A8FA0, CHROME));
    under(m, v(x, 1.42, 1.07), (wide, 0.66), Corner::Round(0.08), 0x8C829A);
    for x in [a + 0.3, x, b - 0.3] {
        plate_across(m, x, &[(FRONT, 1.12), (FRONT + 0.22, 1.40), (FRONT, 1.40)], 0.05, DEEP);
    }
    pizza(m, v(-1.75, 1.49, 1.16), 0.21);
    pizza(m, v(-0.02, 1.49, 1.17), 0.21);
    for k in 0..4 {
        m.lathe(v(0.6, 1.49 + k as f32 * 0.03, 1.15), &[(0.09, 0.0), (0.15, 0.028), (0.0, 0.026)], 10, |_| CREAM);
    }
    // Cloth on a frame, hung from under the sign.
    let (from, to, strips) = (a - 0.15, b + 0.15, 10);
    let (hinge, edge) = ((2.50, FRONT + 0.02), (2.40, 1.74));
    let step = (to - from) / strips as f32;
    for i in 0..strips {
        let c = if i % 2 == 0 { PAINT } else { CREAM };
        let (l, r) = (from + i as f32 * step, from + (i + 1) as f32 * step);
        let q = [v(l, edge.0, edge.1), v(r, edge.0, edge.1), v(r, hinge.0, hinge.1), v(l, hinge.0, hinge.1)];
        m.quad(q[0], q[1], q[2], q[3], c);
        let down = Vec3::Y * 0.03;
        m.quad(q[3] - down, q[2] - down, q[1] - down, q[0] - down, if i % 2 == 0 { DEEP } else { 0xC9B9AE });
        // Its front ends in a tongue.
        let mut tongue: Vec<Vec2> = arc(((l + r) / 2.0, 0.0), step / 2.0, PI, TAU, 6).map(|p| Vec2::new(p.x, edge.0 - 0.07 + p.y * 0.4)).collect();
        tongue.extend(dots(&[(r, edge.0), (l, edge.0)]));
        plate(m, &[tongue], (edge.1 - 0.03, edge.1), (c, c), true);
    }
    for x in [from + 0.05, to - 0.05] {
        m.rod(v(x, 2.02, FRONT), v(x, edge.0 - 0.04, edge.1 - 0.06), 0.02, 5, CHROME);
    }
}

/// A plate seen from the side: its outline along z and y, counter-clockwise for whoever looks along -x.
fn plate_across(m: &mut Shape, x: f32, outline: &[(f32, f32)], thick: f32, color: Rgb) {
    let mut it = Shape::new();
    let mut ring: Vec<Vec2> = outline.iter().map(|&(z, y)| Vec2::new(-z, y)).collect();
    if (0..ring.len()).map(|i| ring[i].perp_dot(ring[(i + 1) % ring.len()])).sum::<f32>() < 0.0 {
        ring.reverse();
    }
    plate(&mut it, &[ring], (-thick / 2.0, thick / 2.0), (color, color), true);
    m.add(&it, Transform::from_xyz(x, 0.0, 0.0).with_rotation(right()));
}

/// Lies on its long side along the roof, like the fin of a car from better days, with the tip to the front.
fn slice(m: &mut Shape) {
    const CRUST: Rgb = 0xB8743C;
    const CHEESE: Rgb = 0xF6BE52;
    let mut it = Shape::new();
    // Measured from its lower corner at the crust: the dough, and the cheese on both sides that hangs over the edge.
    let dough = dots(&[(0.0, 0.0), (2.75, 0.06), (2.92, 0.14), (2.90, 0.24), (0.0, 1.16)]);
    plate(&mut it, &[dough], (-0.12, 0.12), (0xDD9A44, 0xD08C3C), true);
    let mut cheese = dots(&[(0.0, 0.05)]);
    for (x, w, long) in [(0.62, 0.15, 0.20), (1.52, 0.12, 0.13)] {
        cheese.extend(dots(&[(x - w - 0.06, 0.04), (x - w, 0.0)]));
        cheese.extend(arc((x, -long + w * 0.75), w * 0.75, PI, TAU, 6));
        cheese.extend(dots(&[(x + w, 0.0), (x + w + 0.06, 0.05)]));
    }
    cheese.extend(dots(&[(2.70, 0.09), (2.83, 0.16), (2.80, 0.22), (0.0, 1.11)]));
    for side in [0.0, PI] {
        let way = |ring: &[Vec2]| -> Vec<Vec2> { if side == 0.0 { ring.to_vec() } else { ring.iter().rev().map(|p| Vec2::new(-p.x, p.y)).collect() } };
        let mut face = Shape::new();
        let mut k = super::casino::logos::Maker::new(0.004, false);
        k.solid(&[way(&cheese)], (0.12, 0.175), super::casino::logos::glows(CHEESE, 0xD9943A, 0.012));
        face.add(&k.m, Transform::IDENTITY);
        let flip = if side == 0.0 { 1.0 } else { -1.0 };
        for (x, y, r) in [(0.42, 0.76, 0.19), (0.62, 0.30, 0.17), (1.18, 0.50, 0.185), (1.78, 0.26, 0.14)] {
            turned(&mut face, v(x * flip, y, 0.17), &[(r, 0.0), (r, 0.03), (r * 0.86, 0.05)], 14, |_| 0x9A3F34);
            face.glowing();
            turned(&mut face, v(x * flip, y, 0.17), &[(r * 0.86, 0.05), (0.0, 0.052)], 14, |_| 0xC9573C);
            face.lit();
        }
        it.add(&face, Transform::from_rotation(Quat::from_rotation_y(side)));
    }
    // The crust: a loaf, thickest in the middle.
    let rows: Vec<Vec<Vec3>> = (0..=10).map(|i| {
        let t = i as f32 / 10.0;
        let r = 0.235 * (1.0 - (t * 2.0 - 1.0).powi(6)).max(0.0).sqrt() * (1.0 + 0.06 * (t * 17.0).sin());
        (0..=10).map(|k| (k % 10) as f32 / 10.0 * TAU).map(|a| v(-0.05 + a.cos() * r * 0.95, -0.10 + t * 1.36, -a.sin() * r)).collect()
    }).collect();
    it.skin(&rows, |_, _| Some(CRUST));
    let foot = v(-2.45, EDGE + ROUND + 0.23, (FRONT + BACK) / 2.0);
    m.add(&it, Transform::from_translation(foot).with_scale(v(1.0, 0.95, 1.0)));
    for x in [0.95, 2.15] {
        let at = v(foot.x + x, EDGE + ROUND, foot.z);
        m.cube(at + v(0.0, 0.02, 0.0), v(0.34, 0.04, 0.44), DEEP);
        m.cube(at + v(0.0, 0.16, 0.0), v(0.1, 0.28, 0.16), RUBBER);
    }
}
