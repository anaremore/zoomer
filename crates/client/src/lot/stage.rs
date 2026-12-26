//! The stage of DJ Mulligan, on `meet::BOOTH`: a deck with one giant record at its back, loudspeakers on both sides and
//! lamps on a beam. Whoever plays is somebody of `liven`, with their feet at `STAND`. What is played is the music of the place.

use super::{craft::*, *};
use crate::{scene::{CHROME, DARK}, signs::{self, Corner, neon}};

const DECK: f32 = 0.42;
/// A box behind the table, so that one sees more than a hat.
pub const STAND: f32 = 0.80;
const CLOTH: Rgb = 0x352C58;
const CURTAIN: Rgb = 0x54448A;
const CASE: Rgb = 0x443A6B;
const HOLLOW: Rgb = 0x1D1830;
const METAL: Rgb = 0x8C829A;
const LIGHT: Rgb = 0xFFD890;
/// The towers of the beam, how far out and back, and how high its lower and upper edge are.
const TOWER: (f32, f32) = (3.92, -0.52);
const BEAM: (f32, f32) = (3.92, 4.20);

pub fn stage(m: &mut Shape) {
    deck(m);
    back(m);
    table(m);
    for side in [-1.0f32, 1.0] {
        let mut it = Shape::new();
        speakers(&mut it, side);
        m.add(&it, Transform::from_xyz(side * 3.02, DECK, 0.42));
    }
    beam(m);
}

/// Boards on a dark skirt, round in front, with steps cut into a corner at the back.
fn deck(m: &mut Shape) {
    let (w, d) = (meet::BOOTH.half_width, meet::BOOTH.half_length);
    const R: f32 = 0.55;
    // From above, with the back at the top.
    let edge = |by: f32| -> Vec<Vec2> {
        let (w, d, r) = (w - by, d - by, R - by);
        let (x, z) = (3.45, 0.86);
        arc((-w + r, -d + r), r, PI, PI * 1.5, 5).chain(arc((w - r, -d + r), r, PI * 1.5, TAU, 5)).chain(dots(&[(w, z), (x, z), (x, d), (-w, d)])).collect()
    };
    let up = Quat::from_rotation_x(-FRAC_PI_2);
    let mut it = Shape::new();
    plate(&mut it, &[edge(0.10)], (0.0, 0.34), (CLOTH, 0x3A2F62), false);
    plate(&mut it, &[edge(0.0)], (0.34, DECK), (0x6B5C8C, CASE), false);
    m.add(&it, Transform::from_rotation(up));
    m.cube(v(0.0, 0.355, -0.5), v(w * 2.0 - 0.3, 0.02, 1.9), CASE);
    // Four panels, a thin light under the edge, and the seams of the boards.
    for i in 0..4 {
        let x = -2.67 + i as f32 * 1.78;
        m.cube(v(x, 0.165, d - 0.10), v(1.62, 0.23, 0.06), CASE);
    }
    m.glowing().cube(v(0.0, 0.312, d - 0.085), v(w * 2.0 - 1.3, 0.035, 0.05), LIGHT).lit();
    for i in 1..6 {
        m.cube(v(0.0, DECK, -d + i as f32 * 0.52), v(w * 2.0 - 1.4, 0.012, 0.03), CASE);
    }
    for (k, high) in [(0, 0.28), (1, 0.14)] {
        m.cube(v(3.62 + k as f32 * 0.36, high / 2.0, -1.24), v(0.36, high, 0.68), 0x6B5C8C);
    }
}

/// A curtain on a rail, the record before it, and what holds both up behind.
fn back(m: &mut Shape) {
    const WIDE: f32 = 2.6;
    const HIGH: f32 = 2.9;
    let (n, z) = (40, -1.40);
    let rows: Vec<Vec<Vec3>> = [DECK, HIGH - 0.03].map(|y| (0..=n).map(|i| {
        let t = i as f32 / n as f32;
        v(mix(-WIDE, WIDE, t), y, z + (t * TAU * 5.0).cos() * 0.10)
    }).collect()).into();
    // The light of the evening only grazes these two, and would draw stripes on them.
    m.indoors().skin(&rows, |_, _| Some(CURTAIN)).lit();
    m.cube(v(0.0, (DECK + HIGH) / 2.0 - 0.01, -1.54), v(WIDE * 2.0, HIGH - DECK - 0.02, 0.06), 0x2A2350);
    for x in [-WIDE, 0.0, WIDE] {
        m.cube(v(x, (DECK + HIGH) / 2.0, -1.56), v(0.10, HIGH - DECK, 0.08), METAL);
    }
    m.cube(v(0.0, 1.7, -1.56), v(WIDE * 2.0, 0.08, 0.06), METAL);
    m.rod(v(-WIDE - 0.12, HIGH, -1.46), v(WIDE + 0.12, HIGH, -1.46), 0.055, 8, METAL);
    for x in [-WIDE - 0.12, WIDE + 0.12] {
        m.sphere(v(x, HIGH, -1.46), Vec3::splat(0.09), (5, 8), |_, _| METAL);
    }
    let c = v(0.0, 2.28, -1.24);
    let r = 1.55;
    m.indoors();
    // Its edge, the space between two songs twice, and the label.
    turned(m, c, &[(r - 0.03, -0.05), (r, -0.03), (r, 0.03), (r - 0.03, 0.05), (1.20, 0.05)], 40, |_| HOLLOW);
    turned(m, c, &[(1.20, 0.05), (1.19, 0.075), (1.13, 0.075), (1.12, 0.05)], 40, |_| 0x4B4272);
    turned(m, c, &[(1.12, 0.05), (0.84, 0.05)], 40, |_| HOLLOW);
    turned(m, c, &[(0.84, 0.05), (0.83, 0.075), (0.77, 0.075), (0.76, 0.05)], 40, |_| 0x4B4272);
    turned(m, c, &[(0.76, 0.05), (0.54, 0.05)], 40, |_| HOLLOW);
    turned(m, c, &[(0.54, 0.05), (0.52, 0.09), (0.0, 0.09)], 28, |_| AMBER);
    turned(m, c, &[(0.30, 0.09), (0.29, 0.105), (0.25, 0.105), (0.24, 0.09)], 24, |_| 0xB8743C);
    turned(m, c, &[(0.07, 0.09), (0.07, 0.14), (0.0, 0.15)], 10, |_| METAL);
    m.lit();
    // Its other side, for the people on the sidewalk.
    let mut it = Shape::new();
    signs::disk(&mut it, Vec3::ZERO, r - 0.03, HOLLOW);
    m.add(&it, Transform::from_translation(c - Vec3::Z * 0.05).with_rotation(Quat::from_rotation_y(PI)));
}

/// A box with wheels under it and metal on every edge, what he plays with on it, and his name in front.
fn table(m: &mut Shape) {
    m.cube(v(0.0, (DECK + STAND) / 2.0, -0.80), v(1.9, STAND - DECK, 0.95), CASE);
    let (w, back, front) = (1.8, -0.25, 0.79);
    let (low, high) = (DECK + 0.07, 1.46);
    let (z, d) = ((back + front) / 2.0, front - back);
    m.cube(v(0.0, (low + high) / 2.0, z), v(w * 2.0, high - low, d), 0x2A2148);
    for x in [-w + 0.25, w - 0.25] {
        for z in [back + 0.2, front - 0.2] {
            m.cube(v(x, DECK + 0.035, z), v(0.22, 0.07, 0.22), RUBBER);
        }
    }
    let t = 0.06;
    for (y, h) in [(low + t / 2.0, t), (high, 0.09)] {
        m.cube(v(0.0, y, z), v(w * 2.0 + 0.05, h, d + 0.05), CHROME);
    }
    for x in [-w, w] {
        for z in [back, front] {
            m.cube(v(x, (low + high) / 2.0, z), v(t, high - low, t), CHROME);
            for y in [low + 0.03, high] {
                m.sphere(v(x, y, z), Vec3::splat(0.075), (4, 8), |_, _| METAL);
            }
        }
    }
    for x in [-1.25, 1.25] {
        m.cube(v(x, high - 0.05, front + 0.03), v(0.2, 0.17, 0.05), METAL);
        m.cube(v(x, high - 0.06, front + 0.065), v(0.08, 0.1, 0.03), CHROME);
    }
    logo(m, v(0.0, 0.955, front));
    // Two decks, seen by him with the arm on the right.
    let top = high + 0.045;
    for x in [-0.98, 0.98] {
        slab(m, v(x, top, z), (0.62, 0.50), 0.09, Corner::Round(0.05), 0.02, (CASE, 0x6B5C8C));
        let p = v(x + 0.06, top + 0.09, z);
        m.lathe(p, &[(0.21, 0.0), (0.21, 0.025), (0.075, 0.027)], 20, |_| HOLLOW);
        m.lathe(p + Vec3::Y * 0.027, &[(0.08, 0.0), (0.0, 0.008)], 12, |_| if x < 0.0 { AMBER } else { VIOLET });
        let pivot = v(x - 0.24, top + 0.09, z + 0.17);
        m.lathe(pivot, &[(0.045, 0.0), (0.045, 0.05), (0.0, 0.06)], 8, |_| CHROME);
        pipe(m, &[pivot + Vec3::Y * 0.055, pivot + v(0.02, 0.055, -0.22), pivot + v(0.11, 0.05, -0.28)], 0.012, 5, CHROME);
    }
    // The mixer, a little higher, with five sliders and two rows of knobs.
    slab(m, v(0.0, top, z), (0.62, 0.52), 0.12, Corner::Round(0.03), 0.015, (CASE, DARK));
    let top_of = top + 0.12;
    for i in 0..5 {
        let x = -0.22 + i as f32 * 0.11;
        m.cube(v(x, top_of, z - 0.10), v(0.018, 0.012, 0.22), METAL);
        m.cube(v(x, top_of + 0.012, z - 0.15 + 0.10 * ((i * 3) % 4) as f32 / 3.0), v(0.05, 0.035, 0.03), CREAM);
        m.lathe(v(x, top_of, z + 0.11), &[(0.026, 0.0), (0.022, 0.03), (0.0, 0.032)], 7, |_| if i % 2 == 0 { AMBER } else { CREAM });
    }
    // Headphones, taken off and lying there.
    let at = v(1.52, top, z + 0.12);
    let band: Vec<Vec3> = (0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| at + v(a.cos() * 0.10, 0.03, -a.sin() * 0.13)).collect();
    pipe(m, &band, 0.014, 5, CREAM);
    for x in [-0.10, 0.10] {
        let mut cup = Shape::new();
        cup.lathe(Vec3::ZERO, &[(0.05, 0.0), (0.06, 0.02), (0.05, 0.05), (0.0, 0.055)], 10, |i| if i < 1 { RUBBER } else { AMBER });
        m.add(&cup, Transform::from_translation(at + v(x, 0.055, 0.02)).with_rotation(Quat::from_rotation_z(if x < 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 })));
    }
}

/// A golf ball that listens to music, with what he is on it as others have a number there, and his name in light.
fn logo(m: &mut Shape, at: Vec3) {
    const R: f32 = 0.31;
    const DEEP: f32 = 0.11;
    neon(m, Face::Script, "Mulligan", at + v(0.46, 0.055, 0.03), 0.94, 2.2, LIME);
    let c = at + v(-1.20, -0.06, 0.0);
    m.indoors().sphere(c, v(R, R, DEEP), (14, 32), |_, _| CREAM);
    // Dimples, where there is no word: they lie on the ball, however it bends.
    for i in 0..81 {
        let (row, k) = (i / 9 - 4, i % 9 - 4);
        let q = Vec2::new(k as f32 + if row % 2 == 0 { 0.0 } else { 0.5 }, row as f32 * 0.87) * 0.235;
        if q.length() > 0.88 || q.x.abs() < 0.62 && q.y.abs() < 0.40 {
            continue;
        }
        let up = v(q.x / R, q.y / R, (1.0 - q.length_squared()).sqrt() / DEEP).normalize();
        let mut it = Shape::new();
        signs::disk(it.indoors(), Vec3::ZERO, 0.021, 0xD3C3AC);
        let on = c + v(q.x * R, q.y * R, (1.0 - q.length_squared()).sqrt() * DEEP) + up * 0.004;
        m.add(&it, Transform::from_translation(on).with_rotation(Quat::from_rotation_arc(Vec3::Z, up)));
    }
    signs::write(m, Face::Block, "DJ", c + Vec3::Z * (DEEP + 0.004), 0.27, 0.34, 0x2A2148);
    // The headphones: a band over it, and a cup on each ear.
    m.glowing();
    let band: Vec<Vec3> = (0..=16).map(|i| i as f32 / 16.0 * PI).map(|a| c + v(a.cos() * (R + 0.045), a.sin() * (R + 0.055), 0.05)).collect();
    pipe(m, &band, 0.024, 8, LIME);
    m.lit();
    for side in [-1.0f32, 1.0] {
        slab_up(m, c + v(side * (R - 0.005), -0.02, 0.0), (0.07, 0.23), 0.115, HOLLOW);
        m.glowing();
        slab_up(m, c + v(side * (R + 0.06), -0.02, 0.0), (0.10, 0.27), 0.12, LIME);
        m.lit();
    }
}

/// A round-cornered piece that stands out of a wall, towards +z.
fn slab_up(m: &mut Shape, at: Vec3, size: (f32, f32), deep: f32, color: Rgb) {
    let mut it = Shape::new();
    it.numbered(m.number());
    plate(&mut it, &[Corner::Round(0.035).outline(size)], (0.0, deep), (color, signs::fade(color, 0x1E1838, 0.35)), false);
    m.add(&it, Transform::from_translation(at));
}

/// A bass box as wide as it can be, and on it a narrower one, turned to those who listen.
fn speakers(m: &mut Shape, side: f32) {
    let feet = |m: &mut Shape, w: f32, z: f32| for x in [-w, w] {
        m.cube(v(x, 0.025, z), v(0.16, 0.05, 0.16), RUBBER);
    };
    let cone = |m: &mut Shape, at: Vec3, r: f32| {
        turned(m, at, &[(r, 0.0), (r, 0.095), (r * 0.88, 0.115), (r * RIM, 0.10), (r * RIM, 0.02)], 22, |_| 0x6B5C8C);
    };
    let cabinet = |m: &mut Shape, (w, h, d): (f32, f32, f32)| {
        // Its sides, and a frame before a face that lies deeper.
        let rim = |by: f32| Corner::Round(0.07).inside(by).outline((w - by * 2.0, h - by * 2.0));
        let hole: Vec<Vec2> = rim(0.075).into_iter().rev().collect();
        plate(m, &[rim(0.0)], (-d / 2.0, d / 2.0 - 0.13), (HOLLOW, CLOTH), true);
        plate(m, &[rim(0.0), hole], (d / 2.0 - 0.13, d / 2.0), (CASE, CLOTH), false);
    };
    // The bass, with a handle on the outside.
    let (w, h, d) = (1.5, 1.02, 1.08);
    feet(m, w / 2.0 - 0.16, d / 2.0 - 0.18);
    feet(m, w / 2.0 - 0.16, -d / 2.0 + 0.18);
    let mut it = Shape::new();
    cabinet(&mut it, (w, h, d));
    for x in [-0.34, 0.34] {
        cone(&mut it, v(x, 0.0, d / 2.0 - 0.125), 0.31);
    }
    it.cube(v(side * w / 2.0, 0.14, 0.0), v(0.03, 0.16, 0.40), HOLLOW);
    it.cube(v(side * (w / 2.0 + 0.02), 0.17, 0.0), v(0.03, 0.045, 0.30), METAL);
    m.add(&it, Transform::from_xyz(0.0, 0.05 + h / 2.0, 0.0));
    // The top: a horn over a cone.
    let (w, high, d) = (1.12, 1.18, 0.80);
    let mut it = Shape::new();
    feet(&mut it, w / 2.0 - 0.14, 0.24);
    feet(&mut it, w / 2.0 - 0.14, -0.24);
    let mut top = Shape::new();
    cabinet(&mut top, (w, high, d));
    let face = d / 2.0 - 0.125;
    cone(&mut top, v(0.0, -0.18, face), 0.34);
    let out = |by: f32| (0.90 - by * 2.0, 0.26 - by * 1.1);
    let (outer, inner) = (Corner::Round(0.05).outline(out(0.0)), Corner::Round(0.03).outline(out(0.09)));
    let y = 0.37;
    for i in 0..outer.len() {
        let j = (i + 1) % outer.len();
        let p = |q: Vec2, z: f32| v(q.x, q.y + y, z);
        top.quad(p(outer[i], face), p(outer[j], face), p(outer[j], face + 0.07), p(outer[i], face + 0.07), 0x6B5C8C);
        top.quad(p(outer[i], face + 0.07), p(outer[j], face + 0.07), p(inner[j], face + 0.012), p(inner[i], face + 0.012), 0x6B5C8C);
        top.tri(v(0.0, y, face + 0.012), p(inner[i], face + 0.012), p(inner[j], face + 0.012), 0x2A2350);
    }
    top.cube(v(side * w / 2.0, 0.1, 0.0), v(0.03, 0.16, 0.34), HOLLOW);
    top.cube(v(side * (w / 2.0 + 0.02), 0.13, 0.0), v(0.03, 0.045, 0.24), METAL);
    it.add(&top, Transform::from_xyz(0.0, 0.05 + high / 2.0, 0.0));
    m.add(&it, Transform::from_xyz(-side * 0.02, 0.05 + h, 0.02).with_rotation(Quat::from_rotation_y(-side * 0.21)));
}

/// How wide a cone is in the ring that holds it.
const RIM: f32 = 0.84;

/// Where the cones of the loudspeakers are, and how large, for they move with the bass. Each looks along its +z.
pub fn cones() -> impl Iterator<Item = (Transform, f32)> {
    [-1.0f32, 1.0].into_iter().flat_map(|side| {
        let foot = Transform::from_xyz(side * 3.02, DECK, 0.42);
        let top = Transform::from_xyz(-side * 0.02, 1.07, 0.02).with_rotation(Quat::from_rotation_y(-side * 0.21));
        [
            (foot * Transform::from_xyz(-0.34, 0.56, 0.415), 0.31),
            (foot * Transform::from_xyz(0.34, 0.56, 0.415), 0.31),
            (foot * top * Transform::from_xyz(0.0, 0.46, 0.275), 0.34),
        ]
    })
}

/// One of them, at rest.
pub fn cone(r: f32) -> Shape {
    let mut m = Shape::new();
    turned(&mut m, Vec3::ZERO, &[(r * RIM, 0.055), (r * 0.30, 0.008)], 22, |_| 0x3A3352);
    m
}

/// What is in the middle of it, which jumps the most.
pub fn cap(r: f32) -> Shape {
    let mut m = Shape::new();
    turned(&mut m, Vec3::ZERO, &[(r * 0.36, 0.01), (r * 0.24, 0.05), (0.0, 0.07)], 14, |_| 0x7A6C9C);
    m
}

/// Four pipes with others across, from one place to another. `out` is where one of its sides looks.
fn lattice(m: &mut Shape, from: Vec3, to: Vec3, out: Vec3, bays: usize) {
    const HALF: f32 = 0.14;
    let way = (to - from).normalize();
    let side = way.cross(out);
    let at = |t: f32, k: usize| {
        let (a, b) = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)][k % 4];
        from.lerp(to, t) + (out * a + side * b) * HALF
    };
    for k in 0..4 {
        m.rod(at(0.0, k), at(1.0, k), 0.036, 6, METAL);
        for i in 0..bays {
            let (a, b) = (i as f32 / bays as f32, (i + 1) as f32 / bays as f32);
            let up = (i + k) % 2 == 0;
            m.rod(at(a, if up { k } else { k + 1 }), at(b, if up { k + 1 } else { k }), 0.021, 4, METAL);
        }
    }
}

/// The beam on its two towers, and four lamps that hang from it.
fn beam(m: &mut Shape) {
    let (x, z) = TOWER;
    let y = (BEAM.0 + BEAM.1) / 2.0;
    for side in [-1.0f32, 1.0] {
        let foot = v(side * x, DECK, z);
        slab(m, foot, (0.5, 0.5), 0.05, Corner::Cut(0.06), 0.0, (METAL, METAL));
        lattice(m, foot + Vec3::Y * 0.05, v(side * x, BEAM.0, z), Vec3::Z, 7);
        m.cube(v(side * x, y, z), v(0.36, 0.36, 0.36), METAL);
        m.cube(v(side * x, y, z), v(0.24, 0.24, 0.38), CASE);
    }
    lattice(m, v(-x + 0.18, y, z), v(x - 0.18, y, z), Vec3::Y, 13);
    for (x, color) in [(-2.7, VIOLET), (-1.1, LIGHT), (1.1, LIGHT), (2.7, VIOLET)] {
        let mut it = Shape::new();
        // Its lens looks along +z.
        turned(&mut it, Vec3::ZERO, &[(0.0, -0.24), (0.12, -0.20), (0.17, -0.10), (0.17, 0.16), (0.19, 0.17), (0.19, 0.21), (0.155, 0.21), (0.15, 0.17)], 12, |i| if i == 4 || i == 3 { CASE } else { HOLLOW });
        it.glowing();
        turned(&mut it, Vec3::ZERO, &[(0.15, 0.17), (0.08, 0.195), (0.0, 0.20)], 12, |_| color);
        it.lit();
        for k in 0..4 {
            let turn = Transform::from_rotation(Quat::from_rotation_z(k as f32 * FRAC_PI_2));
            let mut flap = Shape::new();
            let (a, b, c, d) = (v(-0.12, 0.175, 0.20), v(0.12, 0.175, 0.20), v(0.19, 0.30, 0.38), v(-0.19, 0.30, 0.38));
            flap.quad(a, b, c, d, CASE).quad(d, c, b, a, HOLLOW);
            it.add(&flap, turn);
        }
        for side in [-0.205, 0.205] {
            it.cube(v(side, 0.0, 0.0), v(0.03, 0.09, 0.09), METAL);
        }
        let hang = v(x, BEAM.0 - 0.40, z + 0.06);
        m.add(&it, Transform::from_translation(hang).with_rotation(Quat::from_rotation_y(-x * 0.10) * Quat::from_rotation_x(0.62)));
        // What it hangs in.
        let mut yoke = Shape::new();
        for side in [-0.225, 0.225] {
            yoke.cube(v(side, 0.12, 0.0), v(0.025, 0.30, 0.06), METAL);
        }
        yoke.cube(v(0.0, 0.27, 0.0), v(0.475, 0.03, 0.06), METAL);
        yoke.cube(v(0.0, 0.36, 0.0), v(0.08, 0.18, 0.12), HOLLOW);
        m.add(&yoke, Transform::from_translation(hang).with_rotation(Quat::from_rotation_y(-x * 0.10)));
    }
}
