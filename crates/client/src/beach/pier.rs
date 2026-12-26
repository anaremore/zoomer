//! The pier: from the middle of the cove straight out to sea, with a big wheel on it.

use super::*;

/// The outermost point of the road's detour, where the boardwalk runs level with it.
pub const AT: f32 = (sim::COVE + sim::COVE_END) / 2.0;
pub const RADIUS: f32 = 17.0;
pub const CABINS: i32 = 14;
const LONG: f32 = 128.0;
const HALF: f32 = 5.0;
/// Where the wheel stands: out along the pier, and beside it.
const WHEEL: (f32, f32) = (44.0, -10.5);
const HUB: f32 = 23.5;

/// The middle of the wheel. It turns around its z axis, so it faces whoever drives in.
pub fn hub() -> Transform {
    let base = beyond(Side::Sea, 0.0, 0.0, AT);
    base * Transform::from_xyz(WHEEL.0, HUB, WHEEL.1)
}

pub fn build(plot: &mut Plot) {
    // Out to sea is +x, and further along the road is -z.
    let mut m = Shape::new();
    platform(&mut m, (0.6, LONG), (-HALF, HALF));
    platform(&mut m, (WHEEL.0 - 11.0, WHEEL.0 + 11.0), (-HALF - 11.0, -HALF));
    railing(&mut m, (1.4, LONG), HALF);
    railing(&mut m, (1.4, WHEEL.0 - 11.0), -HALF);
    railing(&mut m, (WHEEL.0 + 11.0, LONG), -HALF);
    railing(&mut m, (WHEEL.0 - 11.0, WHEEL.0 + 11.0), -HALF - 11.0);
    legs(&mut m);
    gate(&mut m);
    for (i, x) in [18.0, 26.0, 66.0, 74.0].into_iter().enumerate() {
        let mut it = Shape::new();
        let (text, color) = [("Tickets", LEMON), ("Corn Dogs", TANGERINE), ("Hook a Duck", AQUA), ("Candy", LILAC)][i];
        props::stall(&mut it, text, color, i as i32);
        m.add(&it, Transform::from_xyz(x, 0.0, 2.8).with_rotation(Quat::from_rotation_y(PI)));
    }
    carousel(&mut m, v(90.0, 0.0, 0.0));
    pavilion(&mut m, v(114.0, 0.0, 0.0));
    plot.at(AT).add(&m, beyond(Side::Sea, 0.0, 0.06, AT));
}

fn platform(m: &mut Shape, x: (f32, f32), z: (f32, f32)) {
    let count = ((x.1 - x.0) / 0.8) as i32;
    for i in 0..count {
        let a = x.0 + i as f32 * 0.8;
        m.floor((a, a + 0.74), z, 0.0, any(&PLANK, rand(i, 31)));
    }
    let middle = v((x.0 + x.1) / 2.0, -0.32, (z.0 + z.1) / 2.0);
    m.cube(middle, v(x.1 - x.0, 0.6, z.1 - z.0), TIMBER);
    let mut a = x.0 + 3.0;
    while a < x.1 {
        for z in [z.0 + 0.6, z.1 - 0.6] {
            m.rod(v(a, -7.0, z), v(a, -0.4, z), 0.24, 7, 0x7C5439);
        }
        m.rod(v(a, -3.0, z.0 + 0.6), v(a, -0.7, z.1 - 0.6), 0.09, 4, 0x7C5439);
        a += 6.0;
    }
}

fn railing(m: &mut Shape, x: (f32, f32), z: f32) {
    let long = x.1 - x.0;
    for y in [0.55, 1.05] {
        m.cube(v((x.0 + x.1) / 2.0, y, z), v(long, 0.08, 0.08), WHITE);
    }
    for i in 0..=(long / 2.5) as i32 {
        m.cube(v(x.0 + i as f32 * 2.5, 0.55, z), v(0.1, 1.1, 0.1), WHITE);
    }
    for i in 0..(long / 14.0) as i32 {
        let x = x.0 + 7.0 + i as f32 * 14.0;
        m.rod(v(x, 0.0, z), v(x, 4.4, z), 0.06, 6, WHITE);
        m.glowing().sphere(v(x, 4.6, z), Vec3::splat(0.26), (5, 8), |_, _| 0xFFF3CF).lit();
        flag(m, v(x, 4.3, z), any(&BRIGHT, rand(i, 33)));
    }
}

fn flag(m: &mut Shape, at: Vec3, color: Rgb) {
    let (a, b, c) = (at, at - Vec3::Y * 0.8, at + v(1.3, -0.35, 0.3));
    m.tri(a, b, c, color).tri(c, b, a, color);
}

/// Two A-frames that hold the axle.
fn legs(m: &mut Shape) {
    let hub = v(WHEEL.0, HUB, WHEEL.1);
    for z in [-2.1, 2.1] {
        let top = hub + Vec3::Z * z;
        for x in [-9.0, 9.0] {
            m.rod(v(WHEEL.0 + x, 0.0, WHEEL.1 + z * 1.6), top, 0.38, 8, WHITE);
        }
        m.rod(v(WHEEL.0 - 4.7, HUB * 0.48, WHEEL.1 + z * 1.31), v(WHEEL.0 + 4.7, HUB * 0.48, WHEEL.1 + z * 1.31), 0.2, 6, WHITE);
        m.cube(v(WHEEL.0, 0.5, WHEEL.1 + z * 1.6), v(20.0, 1.0, 0.8), AQUA);
    }
    m.rod(hub - Vec3::Z * 2.4, hub + Vec3::Z * 2.4, 0.55, 10, TANGERINE);
}

/// The wheel as it stands when nobody turns it, for where it is only driven past: on a piece of pier that
/// reaches `back` toward -x, its feet at y = 0, around the origin, and seen best along z.
pub(crate) fn wheel(back: f32) -> Shape {
    let mut m = Shape::new();
    platform(&mut m, (WHEEL.0 - back, WHEEL.0 + 11.0), (WHEEL.1 - 5.5, WHEEL.1 + 5.5));
    legs(&mut m);
    let hub = v(WHEEL.0, HUB, WHEEL.1);
    m.add(&rotor(), Transform::from_translation(hub));
    for i in 0..CABINS {
        let a = i as f32 / CABINS as f32 * TAU;
        m.add(&cabin(BRIGHT[i as usize % BRIGHT.len()]), Transform::from_translation(hub + v(a.cos(), a.sin(), 0.0) * RADIUS));
    }
    let mut it = Shape::new();
    it.add(&m, Transform::from_xyz(-WHEEL.0, 0.0, -WHEEL.1));
    it
}

/// Rims, spokes and bulbs, around the origin and its z axis.
pub fn rotor() -> Shape {
    let mut m = Shape::new();
    for z in [-1.15, 1.15] {
        m.ring(Vec3::Z * z, RADIUS, 0.20, WHITE);
        m.ring(Vec3::Z * z, RADIUS * 0.62, 0.11, AQUA);
        for i in 0..CABINS {
            let a = i as f32 / CABINS as f32 * TAU;
            let way = v(a.cos(), a.sin(), 0.0);
            m.rod(Vec3::Z * z + way * 0.6, Vec3::Z * z + way * RADIUS, 0.10, 5, if i % 2 == 0 { WHITE } else { LEMON });
        }
    }
    for i in 0..CABINS * 2 {
        let a = (i as f32 + 0.5) / (CABINS * 2) as f32 * TAU;
        let way = v(a.cos(), a.sin(), 0.0) * RADIUS;
        m.rod(way - Vec3::Z * 1.15, way + Vec3::Z * 1.15, 0.07, 4, WHITE);
        for z in [-1.4, 1.4] {
            m.glowing().sphere(way + Vec3::Z * z, Vec3::splat(0.24), (4, 6), |_, _| if i % 2 == 0 { LEMON } else { 0xFFFFFF }).lit();
        }
    }
    m
}

/// Hangs from the origin.
pub fn cabin(color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.rod(v(0.0, 0.0, -1.1), v(0.0, 0.0, 1.1), 0.07, 5, WHITE);
    m.lathe(v(0.0, -2.75, 0.0), &[(0.0, 0.0), (0.7, 0.06), (1.05, 0.4), (1.1, 1.0), (1.02, 1.02), (0.95, 0.5), (0.0, 0.45)], 12, |i| {
        if i == 2 { WHITE } else { color }
    });
    for i in 0..4 {
        let a = (i as f32 + 0.5) / 4.0 * TAU;
        m.rod(v(a.cos() * 1.0, -1.75, a.sin() * 1.0), v(a.cos() * 0.9, -0.75, a.sin() * 0.9), 0.035, 4, WHITE);
    }
    m.lathe(v(0.0, -0.8, 0.0), &[(0.0, 0.0), (1.25, 0.0), (0.7, 0.45), (0.0, 0.7)], 12, |_| color);
    m
}

/// The way in from the boardwalk, to be read from the road.
fn gate(m: &mut Shape) {
    for z in [-HALF + 0.4, HALF - 0.4] {
        m.cube(v(2.2, 2.9, z), v(0.8, 5.8, 0.8), AQUA);
        m.sphere(v(2.2, 6.2, z), Vec3::splat(0.55), (6, 9), |_, _| LEMON);
    }
    let mut sign = Shape::new();
    let c = v(0.0, 5.4, 0.2);
    signs::board(&mut sign, c, (10.6, 2.5), Corner::Step(0.7), (0.4, 0.16), WHITE, INK_BLUE);
    signs::rim(&mut sign, c + Vec3::Z * 0.015, (10.6, 2.5), Corner::Step(0.7), 0.3, 0.05, AQUA);
    signs::shaded(&mut sign, Face::Cinema, "SANDY BOTTOM", c + v(0.0, 0.26, 0.02), 1.7, 8.4, (LEMON, 0xB9571F));
    signs::write(&mut sign, Face::Deco, "PIER", c + v(0.0, -0.68, 0.02), 0.72, 2.0, WHITE);
    for side in [-1.0, 1.0] {
        signs::icon(&mut sign, Icon::Wave, c + v(side * 2.1, -0.7, 0.02), 0.6, (AQUA, WHITE));
    }
    signs::bulbs(&mut sign, c + Vec3::Z * 0.02, (9.0, 2.34), 0.6, 0.09, &[0xFFF3CF]);
    m.add(&sign, Transform::from_xyz(2.2, 0.0, 0.0).with_rotation(Quat::from_rotation_y(-PI / 2.0)));
}

/// A round striped roof over horses that nobody has ever seen up close.
fn carousel(m: &mut Shape, at: Vec3) {
    m.lathe(at, &[(4.4, 0.0), (4.4, 0.35), (0.0, 0.36)], 20, |_| CREAM);
    m.lathe(at, &[(0.9, 0.3), (0.9, 4.0)], 12, |_| LEMON);
    tent(m, at + Vec3::Y * 3.9, 4.8, 2.6, [AQUA, WHITE]);
    for i in 0..10 {
        let a = i as f32 / 10.0 * TAU;
        let (x, z) = (a.cos() * 3.4, a.sin() * 3.4);
        let up = 1.3 + 0.35 * (i as f32 * 2.0).sin();
        m.rod(at + v(x, 0.3, z), at + v(x, 4.0, z), 0.04, 5, LEMON);
        let color = any(&BRIGHT, rand(i, 41));
        m.blob(at + v(x, up, z), v(0.36, 0.3, 0.36), 0.1, i, color);
        m.blob(at + v(x - a.sin() * 0.45, up + 0.4, z + a.cos() * 0.45), v(0.16, 0.34, 0.16), 0.1, i, color);
    }
}

/// A pointed roof in stripes with a scalloped edge.
fn tent(m: &mut Shape, base: Vec3, radius: f32, high: f32, colors: [Rgb; 2]) {
    const SIDES: i32 = 20;
    for i in 0..SIDES {
        let p = |i: i32, r: f32, y: f32| {
            let a = i as f32 / SIDES as f32 * TAU;
            base + v(a.cos() * r, y, -a.sin() * r)
        };
        let color = colors[i as usize % 2];
        let (a, b, top) = (p(i, radius, 0.0), p(i + 1, radius, 0.0), base + Vec3::Y * high);
        m.tri(a, b, top, color).tri(top, b, a, color);
        let low = (a + b) / 2.0 - Vec3::Y * 0.7;
        m.quad(a, a - Vec3::Y * 0.3, low, b, color).quad(b, low, a - Vec3::Y * 0.3, a, color);
    }
    m.rod(base + Vec3::Y * (high - 0.2), base + Vec3::Y * (high + 1.5), 0.05, 5, WHITE);
    flag(m, base + Vec3::Y * (high + 1.5), LEMON);
}

/// The hall at the far end.
fn pavilion(m: &mut Shape, at: Vec3) {
    m.cube(at + v(0.0, 2.4, 0.0), v(16.0, 4.8, 8.6), CREAM);
    m.cube(at + v(0.0, 4.9, 0.0), v(17.0, 0.4, 9.6), WHITE);
    for i in 0..6 {
        let x = -6.5 + i as f32 * 2.6;
        for z in [-4.35, 4.35] {
            m.cube(at + v(x, 2.0, z), v(1.5, 2.7, 0.12), 0x3D7F94);
        }
    }
    for x in [-6.4, 6.4] {
        tent(m, at + v(x, 5.1, 0.0), 2.6, 3.4, [TANGERINE, WHITE]);
    }
    m.lathe(at + Vec3::Y * 5.0, &[(4.2, 0.0), (4.0, 1.6), (3.0, 3.0), (1.4, 4.0), (0.0, 4.3)], 18, |i| if i % 2 == 0 { AQUA } else { WHITE });
    m.rod(at + Vec3::Y * 9.0, at + Vec3::Y * 13.0, 0.08, 6, WHITE);
    flag(m, at + Vec3::Y * 13.0, LEMON);
}
