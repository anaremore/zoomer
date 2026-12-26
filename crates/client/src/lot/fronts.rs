//! The front of the mall behind the lot: its wall, the store and the pictures to both sides of the way in, and the hall one
//! looks into there. Built with the wall at z = 0, facing +z. The name of the place is in `shops`.

use super::{craft::*, *};
use crate::{
    rough::rooms::{Pane, inside, someone},
    scene::{CHROME, DARK},
    signs::{self, Ad, Corner, Icon},
};

pub const WALL: [Rgb; 3] = [0xB79DBE, 0xA58FB8, 0xC4A6B4];
pub const TRIM: Rgb = 0xF1D9B8;
pub const PLUM: Rgb = 0x5B4F75;
/// One step darker than the wall between the piers.
const FIELD: Rgb = 0x967FAC;
const MULBERRY: Rgb = 0x5A3557;
const DIAMOND: Rgb = 0x79497A;
const NIGHT: Rgb = 0x352C58;

/// As high as the ground is drawn before all shops, and a hair more for their floors.
pub const STEP: f32 = 0.16;
/// The wall of the mall, and the middles of the store and of the pictures. From where cars start, those are right between
/// the board with the prices and the roof over the pumps.
const HIGH_WALL: f32 = 8.0;
pub const STORE: f32 = -38.0;
pub const PICTURES: f32 = 39.5;

// ------------------------------------------------------------- What all shops have

/// Four walls and a flat roof with a coping, and holes in the front from left to right. What is behind them begins 0.2 back.
pub fn house(m: &mut Shape, (w, d, h): (f32, f32, f32), holes: &[Pane], wall: Rgb, (trim, foot): (Rgb, Rgb)) {
    const THICK: f32 = 0.2;
    let half = w / 2.0;
    m.quad(v(-half, -0.5, -d), v(-half, -0.5, 0.0), v(-half, h, 0.0), v(-half, h, -d), wall);
    m.quad(v(half, -0.5, 0.0), v(half, -0.5, -d), v(half, h, -d), v(half, h, 0.0), wall);
    m.quad(v(half, -0.5, -d), v(-half, -0.5, -d), v(-half, h, -d), v(half, h, -d), wall);
    m.floor((-half, half), (-d, 0.0), h, 0x6E6086);
    let mut part = |x: (f32, f32), y: (f32, f32)| {
        m.quad(v(x.0, y.0, 0.0), v(x.1, y.0, 0.0), v(x.1, y.1, 0.0), v(x.0, y.1, 0.0), wall);
    };
    let mut from = -half;
    for it in holes {
        part((from, it.x.0), (-0.5, h));
        part(it.x, (-0.5, it.y.0));
        part(it.x, (it.y.1, h));
        from = it.x.1;
    }
    part((from, half), (-0.5, h));
    for it in holes {
        let ((a, b), (low, top)) = (it.x, it.y);
        m.quad(v(a, low, 0.0), v(a, low, -THICK), v(a, top, -THICK), v(a, top, 0.0), trim);
        m.quad(v(b, low, -THICK), v(b, low, 0.0), v(b, top, 0.0), v(b, top, -THICK), trim);
        m.quad(v(a, top, -THICK), v(b, top, -THICK), v(b, top, 0.0), v(a, top, 0.0), trim);
        m.floor((a, b), (-THICK, 0.0), low, trim);
    }
    // A plinth between the doors, and a coping that throws a line of shade.
    let mut from = -half;
    for door in holes.iter().filter(|it| it.y.0 < 0.5).map(|it| it.x).chain([(half, half)]) {
        // It ends a little before a door, and goes a little around a corner.
        let (a, b) = (if from == -half { from - 0.04 } else { from + 0.03 }, if door.0 == half { half + 0.04 } else { door.0 - 0.03 });
        m.cube(v((a + b) / 2.0, 0.22, 0.02), v(b - a, 0.6, 0.12), foot);
        m.cube(v((a + b) / 2.0, 0.56, 0.0), v(b - a - 0.02, 0.07, 0.10), trim);
        from = door.1;
    }
    for (c, size) in [(v(0.0, h, -0.05), v(w + 0.2, 0.0, 0.30)), (v(0.0, h, -d + 0.1), v(w + 0.2, 0.0, 0.30)), (v(-half, h, -d / 2.0), v(0.26, 0.0, d)), (v(half, h, -d / 2.0), v(0.26, 0.0, d))] {
        m.cube(c + Vec3::Y * 0.26, size + Vec3::Y * 0.52, trim);
        m.cube(c + Vec3::Y * 0.60, size + v(0.18, 0.18, 0.18), trim);
    }
}

/// The frame of a shop window, with so many panes next to each other.
pub fn casing(m: &mut Shape, it: Pane, panes: usize, color: Rgb) {
    let ((a, b), (low, high)) = (it.x, it.y);
    let (x, y, w, h) = ((a + b) / 2.0, (low + high) / 2.0, b - a, high - low);
    for x in [a, b] {
        m.cube(v(x, y, 0.0), v(0.16, h + 0.16, 0.2), color);
    }
    m.cube(v(x, high, 0.0), v(w, 0.16, 0.2), color);
    m.cube(v(x, low - 0.02, 0.08), v(w + 0.34, 0.14, 0.36), color);
    for i in 1..panes {
        m.cube(v(mix(a, b, i as f32 / panes as f32), y, -0.02), v(0.08, h, 0.1), color);
    }
}

/// A glass door in its frame: rails around nothing, and a bar to pull. `hinge` is the side it does not open at.
pub fn leaf(m: &mut Shape, (a, b): (f32, f32), (low, high): (f32, f32), z: f32, hinge: f32, color: Rgb) {
    let (x, y, w, h) = ((a + b) / 2.0, (low + high) / 2.0, b - a, high - low);
    for x in [a + 0.06, b - 0.06] {
        m.cube(v(x, y, z), v(0.10, h, 0.08), color);
    }
    m.cube(v(x, high - 0.06, z), v(w - 0.22, 0.12, 0.08), color);
    m.cube(v(x, low + 0.16, z), v(w - 0.22, 0.30, 0.08), color);
    let bar = x - hinge * (w / 2.0 - 0.24);
    m.rod(v(bar, low + 0.75, z + 0.11), v(bar, low + 1.45, z + 0.11), 0.028, 6, CHROME);
    for y in [0.82, 1.38] {
        m.cube(v(bar, low + y, z + 0.07), v(0.035, 0.035, 0.07), CHROME);
    }
}

/// The door of a shop: two leaves of glass, set back between cheeks, with a pane over them.
pub fn entry(m: &mut Shape, it: Pane, color: Rgb) {
    const BACK: f32 = -0.85;
    let ((a, b), (low, high)) = (it.x, it.y);
    let mid = (a + b) / 2.0;
    for (x, side) in [(a - 0.05, 1.0f32), (b + 0.05, -1.0)] {
        m.cube(v(x, (low + high) / 2.0, BACK / 2.0 - 0.12), v(0.1, high - low, -BACK - 0.16), color);
        leaf(m, if side > 0.0 { (a, mid - 0.01) } else { (mid + 0.01, b) }, (low, 2.42), BACK, -side, color);
    }
    m.cube(v(mid, 2.48, BACK), v(b - a, 0.12, 0.12), color);
    m.cube(v(mid, high + 0.04, BACK / 2.0 - 0.12), v(b - a, 0.08, -BACK - 0.16), color);
    m.cube(v(mid, low + 0.012, BACK / 2.0 - 0.02), v(b - a - 0.4, 0.024, -BACK - 0.35), DARK);
}

/// Cloth over a window: it falls from `y`, has cheeks at both ends and a border that hangs down.
pub fn shade(m: &mut Shape, (a, b): (f32, f32), y: f32, stripes: usize, (one, two): (Rgb, Rgb)) {
    const OUT: f32 = 1.25;
    let (low, thick) = (y - 0.62, 0.05);
    for i in 0..stripes {
        let p = |i: usize| mix(a, b, i as f32 / stripes as f32);
        let color = if i % 2 == 0 { one } else { two };
        let (l, r) = (p(i), p(i + 1));
        let q = [v(l, low, OUT), v(r, low, OUT), v(r, y, 0.03), v(l, y, 0.03)];
        m.quad(q[0], q[1], q[2], q[3], color);
        m.quad(q[3] - Vec3::Y * thick, q[2] - Vec3::Y * thick, q[1] - Vec3::Y * thick, q[0] - Vec3::Y * thick, signs::fade(color, DARK, 0.25));
        // Its border is cut round.
        let mid = (l + r) / 2.0;
        let ring = dots(&[(l, low), (l, low - 0.17), (mix(l, mid, 0.4), low - 0.25), (mix(r, mid, 0.4), low - 0.25), (r, low - 0.17), (r, low)]);
        plate(m, &[ring], (OUT - 0.03, OUT), (color, color), true);
    }
    for (x, out) in [(a, -1.0f32), (b, 1.0)] {
        let q = [v(x, low, 0.03), v(x, low, OUT - 0.03), v(x, y, 0.03)];
        m.tri(q[0], q[1], q[2], one).tri(q[1], q[0], q[2], one);
        m.rod(v(x + out * 0.03, low, 0.0), v(x + out * 0.03, low, OUT), 0.025, 5, STEEL);
    }
}

// ------------------------------------------------------------------- The wall

/// Everything but the doors of the mall and its name.
pub fn front(m: &mut Shape) {
    let bays = [-14.3, -4.8, 4.7].map(|x| Pane { x: (STORE + x - 3.5, STORE + x + 3.5), y: (0.62, 3.45) });
    let shop = Pane { x: (STORE + 12.7, STORE + 15.7), y: (STEP - 0.02, 3.1) };
    let hall = Pane { x: (-7.2, 7.2), y: (STEP - 0.02, 6.4) };
    let lobby = Pane { x: (PICTURES - 6.0, PICTURES + 6.0), y: (STEP - 0.02, 3.9) };
    house(m, (120.0, 40.0, HIGH_WALL), &[bays[0], bays[1], bays[2], shop, hall, lobby], WALL[1], (TRIM, PLUM));
    piers(m);
    let at = |it: Pane, by: f32| Pane { x: (it.x.0 - by, it.x.1 - by), ..it };
    let mut one = Shape::new();
    store(&mut one, bays.map(|it| at(it, STORE)), at(shop, STORE));
    m.add(&one, Transform::from_xyz(STORE, 0.0, 0.0));
    inner_hall(m, hall);
    let mut one = Shape::new();
    pictures(&mut one, at(lobby, PICTURES));
    m.add(&one, Transform::from_xyz(PICTURES, 0.0, 0.0));
}

/// The doors and the pictures have fronts of their own.
fn has_pier(x: f32) -> bool {
    x.abs() > 10.0 && (x - PICTURES).abs() > 11.5
}

/// Piers with a base and a cap, a quiet panel between them, and a thin roof over the walk on both sides of the doors.
fn piers(m: &mut Shape) {
    for i in 0..13 {
        let x = -57.0 + i as f32 * 9.5;
        if !has_pier(x) {
            continue;
        }
        m.cube(v(x, 4.0, 0.12), v(1.0, 8.4, 0.5), TRIM);
        // The shade of the roof ends at 1.17 on the pier and at 1.71 on its base, which is that thick. So all of one lies in
        // the shade and all of the other in the light, and its edge with its teeth is nowhere to be seen.
        m.cube(v(x, 0.65, 0.215), v(1.24, 1.54, 0.81), TRIM);
        m.cube(v(x, 7.72, 0.14), v(1.24, 0.36, 0.66), TRIM);
    }
    for (x, w) in [(-52.25, 6.8), (-23.75, 6.8), (-14.8, 5.4), (14.8, 5.4), (23.75, 6.8), (52.6, 6.4)] {
        panel(m, x, w, (4.95, 7.15), (FIELD, WALL[0]));
    }
    for (x, w) in [(-14.8, 5.4), (14.8, 5.4), (23.75, 6.8)] {
        panel(m, x, w, (1.0, 3.3), (FIELD, WALL[0]));
    }
    // What a wall has: two pipes for the rain, and grilles for the air.
    for x in [-17.95, 55.95] {
        m.rod(v(x, 0.2, 0.16), v(x, 7.9, 0.16), 0.085, 8, WALL[0]);
        m.cube(v(x, 7.95, 0.16), v(0.36, 0.34, 0.32), WALL[0]);
        for y in [1.0, 3.4, 6.0] {
            m.cube(v(x, y, 0.10), v(0.26, 0.09, 0.2), STEEL);
        }
    }
    for x in [-14.8, 23.75] {
        m.cube(v(x, 6.05, 0.05), v(1.5, 0.9, 0.12), PLUM);
        for k in 0..4 {
            m.cube(v(x, 5.75 + k as f32 * 0.2, 0.11), v(1.34, 0.08, 0.07), FIELD);
        }
    }
    let ends = PICTURES - 9.0..PICTURES + 9.0;
    for (a, b, color) in [(-60.0, -19.0, MULBERRY), (-19.0, -11.4, PLUM), (11.4, ends.start, PLUM), (ends.end, 60.0, PLUM)] {
        roof_over_walk(m, (a, b), color);
    }
}

/// A field in a wall with a frame around it.
pub fn panel(m: &mut Shape, x: f32, w: f32, (low, high): (f32, f32), (field, frame): (Rgb, Rgb)) {
    let (y, h) = ((low + high) / 2.0, high - low);
    m.quad(v(x - w / 2.0, low, 0.03), v(x + w / 2.0, low, 0.03), v(x + w / 2.0, high, 0.03), v(x - w / 2.0, high, 0.03), field);
    for side in [-1.0, 1.0] {
        m.cube(v(x + side * w / 2.0, y, 0.0), v(0.16, h + 0.16, 0.16), frame);
        m.cube(v(x, y + side * h / 2.0, 0.0), v(w - 0.16, 0.16, 0.16), frame);
    }
}

/// As deep as the walk needs it, with a lip in front, a line of light behind that, and a bracket at each pier.
fn roof_over_walk(m: &mut Shape, (a, b): (f32, f32), color: Rgb) {
    let (x, w) = ((a + b) / 2.0, b - a);
    m.cube(v(x, 4.24, 0.80), v(w, 0.12, 1.60), color);
    m.cube(v(x, 4.20, 1.64), v(w, 0.34, 0.10), color);
    m.glowing().cube(v(x, 4.15, 1.52), v(w - 0.3, 0.06, 0.10), WARM).lit();
    let mut i = ((a + 57.0) / 9.5).ceil() as i32;
    while -57.0 + (i as f32) * 9.5 < b {
        let x = -57.0 + i as f32 * 9.5;
        i += 1;
        if !has_pier(x) {
            continue;
        }
        let mut it = Shape::new();
        plate(&mut it, &[dots(&[(0.36, 3.50), (1.40, 4.10), (1.40, 4.18), (0.36, 4.18)])], (-0.07, 0.07), (color, color), true);
        // Its outline goes out from the wall.
        m.add(&it, Transform::from_translation(Vec3::X * x).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)));
    }
}

// ------------------------------------------------------------------- Tee & Sons

/// A men's outfitter since the days when argyle was new. The pattern of its front is the sign.
fn store(m: &mut Shape, bays: [Pane; 3], shop: Pane) {
    // A front that is higher than the wall behind it, in steps.
    let half = [(9.95, 4.62), (9.95, 8.55), (8.7, 8.55), (8.7, 9.05), (5.6, 9.05), (5.6, 9.55)];
    let mut ring = dots(&half);
    ring.extend(half.iter().rev().map(|(x, y)| Vec2::new(-x, *y)));
    plate(m, &[ring], (-0.3, 0.46), (TRIM, TRIM), true);
    for (x, w, y) in [(-9.32, 1.4, 8.55), (9.32, 1.4, 8.55), (-7.15, 3.2, 9.05), (7.15, 3.2, 9.05), (0.0, 11.4, 9.55)] {
        m.cube(v(x, y + 0.10, 0.1), v(w, 0.20, 0.94), 0xD9BFA8);
    }
    let (w, h, y) = (18.4, 3.3, 6.72);
    signs::board(m, v(0.0, y, 0.56), (w, h), Corner::Cut(0.3), (0.12, 0.09), 0x8C5F78, MULBERRY);
    let step = (w - 0.4) / 6.0;
    for i in 0..6 {
        let x = (i as f32 - 2.5) * step;
        let (a, b) = (step / 2.0 - 0.10, h / 2.0 - 0.22);
        plate(m, &[dots(&[(x, y - b), (x + a, y), (x, y + b), (x - a, y)])], (0.56, 0.605), (DIAMOND, 0x4A2A48), false);
    }
    cut_out(m, Face::Deco, "TEE & SONS", v(0.0, y, 0.80), (13.6, 1.7), 0.10, (0xFFF1D6, 0xB58A70));
    // Three windows and what is in them.
    for (i, bay) in bays.into_iter().enumerate() {
        let mut room = Shape::new();
        inside(&mut room, bay, (0.62, 1.7), (0xFFDCA2, 0xC48C64), 0xFFF0D0, true, |m| window(m, i, bay.middle()));
        m.add(&room, Transform::from_xyz(0.0, 0.0, -0.2));
        casing(m, bay, 3 - i / 2, MULBERRY);
        m.cube(v(bay.middle(), 3.72, 0.04), v(7.5, 0.34, 0.14), MULBERRY);
    }
    let mut room = Shape::new();
    let within = Pane { x: (shop.x.0 - 1.2, shop.x.1 + 1.2), y: (STEP, 3.2) };
    inside(&mut room, within, (STEP, 3.4), (0xF0C48E, 0xA8745A), 0xFFF0D0, true, |m| {
        let x = within.middle();
        m.rod(v(x - 1.9, 1.95, -2.7), v(x + 1.9, 1.95, -2.7), 0.03, 6, CHROME);
        for k in 0..9 {
            hanger(m, v(x - 1.7 + k as f32 * 0.42, 1.95, -2.7), [0x5C8FB8, 0x8C5F86, TEAL, 0xC98B3A][k % 4]);
        }
        m.cube(v(x + 1.1, 0.66, -1.9), v(1.5, 1.0, 0.55), 0x8C5848);
        m.cube(v(x + 1.1, 1.19, -1.9), v(1.62, 0.07, 0.66), CREAM);
        someone(m, v(x + 1.2, STEP, -2.35), false, MULBERRY);
    });
    m.add(&room, Transform::from_xyz(0.0, 0.0, -0.2));
    entry(m, shop, MULBERRY);
    shade(m, (shop.x.0 - 0.5, shop.x.1 + 0.5), 3.78, 5, (0x7A4872, CREAM));
}

const TEAL: Rgb = 0x3E8A86;
/// Diamonds on a sweater: its wool, and the two colors in turn.
const ARGYLE: [Rgb; 3] = [0x3E6E8C, 0xF1D9B8, 0xD9902E];

/// What hangs on a rail, from the side.
fn hanger(m: &mut Shape, at: Vec3, color: Rgb) {
    m.cube(at - Vec3::Y * 0.50, v(0.17, 0.80, 0.42), color);
    m.cube(at - Vec3::Y * 0.05, v(0.03, 0.12, 0.03), CHROME);
}

/// One of the three windows: what gentlemen wear, what fathers buy, and what is folded.
fn window(m: &mut Shape, which: usize, x: f32) {
    const FLOOR: f32 = 0.62;
    let stage = |m: &mut Shape, x: f32, w: f32, h: f32| {
        slab(m, v(x, FLOOR, -0.85), (w, 1.0), h, Corner::Round(0.12), 0.03, (0xB98A68, 0xE0BC90));
    };
    match which {
        0 => {
            for (dx, up, wears) in [(-2.15, 0.22, Wears::Jacket(0x4A5E8C)), (0.0, 0.46, Wears::Vest(0x8C5F86)), (2.15, 0.22, Wears::Jacket(0x5C7A5E))] {
                stage(m, x + dx, 1.35, up);
                bust(m, v(x + dx, FLOOR + up, -0.85), 1.36, wears);
            }
        }
        1 => {
            // The same sweater three times. The smallest one had no say in it.
            for (dx, up, size) in [(-2.15, 0.22, 1.50f32), (0.0, 0.22, 1.16), (2.0, 0.22, 0.74)] {
                stage(m, x + dx, 1.35 * size.max(0.8), up);
                bust(m, v(x + dx, FLOOR + up, -0.85), size, Wears::Sweater);
            }
        }
        _ => {
            for dx in [-2.0, -1.05] {
                for side in [-1.0, 1.0] {
                    m.cube(v(x + dx - 0.4 * side + 0.0, FLOOR + 0.40, -0.85), v(0.07, 0.80, 0.6), 0x8C5848);
                }
            }
            m.cube(v(x - 1.52, FLOOR + 0.84, -0.85), v(2.3, 0.09, 0.95), 0xA8745A);
            for (i, dx) in [-2.3, -1.52, -0.74].into_iter().enumerate() {
                for k in 0..4 {
                    let color = [CREAM, 0x5C8FB8, 0xE0B074, 0x8C5F86, 0x7FA890][(i * 2 + k) % 5];
                    m.cube(v(x + dx, FLOOR + 0.945 + k as f32 * 0.115, -0.85), v(0.60, 0.10, 0.62), color);
                    m.cube(v(x + dx, FLOOR + 0.955 + k as f32 * 0.115, -0.53), v(0.20, 0.07, 0.03), signs::fade(color, DARK, 0.25));
                }
            }
            // Ties on a rail, all of them loud enough.
            m.rod(v(x + 0.35, 2.92, -1.2), v(x + 3.0, 2.92, -1.2), 0.03, 6, CHROME);
            for i in 0..5 {
                let (at, color) = (x + 0.62 + i as f32 * 0.52, [0x5C8FB8, 0xD9902E, 0x7A4872, TEAL, 0x4A5E8C][i]);
                let tie = dots(&[(-0.05, 0.0), (-0.17, -1.22), (0.0, -1.42), (0.17, -1.22), (0.05, 0.0), (0.09, 0.16), (-0.09, 0.16)]);
                plate(m, &[tie.iter().map(|p| *p + Vec2::new(at, 2.72)).collect()], (-1.2, -1.15), (color, color), false);
                for k in 0..3 {
                    let (y, w) = (2.42 - k as f32 * 0.36, 0.07 + k as f32 * 0.022);
                    m.quad(v(at - w, y - 0.12, -1.13), v(at + w, y + 0.02, -1.13), v(at + w, y + 0.12, -1.13), v(at - w, y - 0.02, -1.13), CREAM);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Wears {
    Jacket(Rgb),
    Vest(Rgb),
    Sweater,
}

/// A tailor's bust: no head but a cap of wood, no legs but a stand with three. 1.65 high.
fn bust(m: &mut Shape, at: Vec3, size: f32, wears: Wears) {
    const SIDE: [(f32, f32); 9] = [(0.150, 0.78), (0.195, 0.86), (0.180, 0.98), (0.155, 1.09), (0.190, 1.25), (0.205, 1.36), (0.170, 1.44), (0.080, 1.50), (0.075, 1.56)];
    const WIDE: f32 = 1.22;
    const FLAT: f32 = 0.80;
    let mut it = Shape::new();
    let cloth = match wears { Wears::Jacket(c) | Wears::Vest(c) => c, Wears::Sweater => ARGYLE[0] };
    let rows: Vec<Vec<Vec3>> = SIDE.iter().map(|&(r, y)| (0..=14).map(|i| (i % 14) as f32 / 14.0 * TAU).map(|a| v(a.cos() * r * WIDE, y, -a.sin() * r * FLAT)).collect()).collect();
    it.skin(&rows, |i, _| Some(if i < 7 { cloth } else { 0xE9D2B4 }));
    it.lathe(Vec3::ZERO, &[(0.085, 1.56), (0.085, 1.59), (0.045, 1.64), (0.0, 1.65)], 10, |_| 0x8C5848);
    it.rod(Vec3::Y * 0.10, Vec3::Y * 0.80, 0.028, 6, 0x6B4A3A);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + FRAC_PI_2;
        it.rod(Vec3::Y * 0.30, v(a.cos() * 0.27, 0.02, -a.sin() * 0.27), 0.024, 5, 0x6B4A3A);
    }
    // A place on its chest, so far before the cloth.
    let on = |x: f32, y: f32, out: f32| {
        let i = SIDE.iter().rposition(|s| s.1 <= y).unwrap_or(0).min(SIDE.len() - 2);
        let r = mix(SIDE[i].0, SIDE[i + 1].0, ((y - SIDE[i].1) / (SIDE[i + 1].1 - SIDE[i].1)).clamp(0.0, 1.0));
        v(x, y, r * FLAT * (1.0 - (x / (r * WIDE)).powi(2)).max(0.0).sqrt() + out)
    };
    let sleeves = |it: &mut Shape| {
        for side in [-1.0f32, 1.0] {
            pipe(it, &[v(side * 0.17, 1.40, 0.0), v(side * 0.265, 1.30, 0.0), v(side * 0.305, 1.06, 0.015), v(side * 0.30, 0.82, 0.05)], 0.058, 7, cloth);
        }
    };
    // Few corners, but bent with the chest.
    let patch = |it: &mut Shape, p: [(f32, f32); 4], out: f32, color: Rgb| {
        let mid = p.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / 4.0, s.1 + p.1 / 4.0));
        for i in 0..4 {
            let (a, b) = (p[i], p[(i + 1) % 4]);
            it.tri(on(mid.0, mid.1, out), on(a.0, a.1, out), on(b.0, b.1, out), color);
        }
    };
    match wears {
        Wears::Sweater => {
            sleeves(&mut it);
            for (x, y) in [(0.0, 0.93), (0.0, 1.11), (0.0, 1.29), (-0.115, 1.02), (0.115, 1.02), (-0.125, 1.20), (0.125, 1.20), (-0.125, 1.38), (0.125, 1.38)] {
                let middle = x == 0.0;
                patch(&mut it, [(x, y - 0.082), (x + 0.054, y), (x, y + 0.082), (x - 0.054, y)], 0.022, if middle { ARGYLE[2] } else { ARGYLE[1] });
            }
        }
        Wears::Jacket(_) | Wears::Vest(_) => {
            if matches!(wears, Wears::Jacket(_)) {
                sleeves(&mut it);
            }
            let edge = signs::fade(cloth, DARK, 0.35);
            patch(&mut it, [(0.0, 1.10), (0.075, 1.40), (0.0, 1.45), (-0.075, 1.40)], 0.016, CREAM);
            patch(&mut it, [(0.0, 1.14), (0.026, 1.37), (0.0, 1.40), (-0.026, 1.37)], 0.032, 0xD9902E);
            for side in [-1.0f32, 1.0] {
                let q = [(side * 0.004, 1.08), (side * 0.125, 1.30), (side * 0.100, 1.43), (side * 0.070, 1.41)];
                let q = if side > 0.0 { q } else { [q[3], q[2], q[1], q[0]] };
                patch(&mut it, q, 0.034, edge);
            }
            for y in [0.90, 1.0] {
                it.cube(on(0.0, y, 0.012), v(0.028, 0.028, 0.022), 0xF1D9B8);
            }
        }
    }
    m.add(&it, Transform::from_translation(at).with_scale(Vec3::splat(size)));
}

// ------------------------------------------------------------------- The hall

/// What is behind the doors of the mall: two floors with shops, stairs that move, and a fountain that people throw golf
/// balls into.
fn inner_hall(m: &mut Shape, pane: Pane) {
    const DEEP: f32 = 6.4;
    const UP: f32 = 3.3;
    let mut room = Shape::new();
    inside(&mut room, pane, (STEP, DEEP), (0xFFD79C, 0xE0B496), 0xFFF0D0, false, |m| {
        // Tiles: a darker path from the doors to the fountain and around it.
        for x in [-3.6f32, 3.6] {
            m.floor((x - 1.1, x + 1.1), (-3.0, 0.0), STEP + 0.012, 0xA8786C);
        }
        m.floor((-4.7, 4.7), (-3.4, -3.0), STEP + 0.012, 0xA8786C);
        // Three shops on each floor, closed for an hour already.
        for floor in 0..2 {
            for i in 0..3 {
                let (x, y) = ((i as f32 - 1.0) * 4.6, [STEP, UP][floor]);
                let z = -DEEP + 0.06;
                m.cube(v(x, y + 1.22, z), v(3.7, 2.42, 0.12), 0x7E5568);
                m.cube(v(x, y + 0.98, z + 0.05), v(3.3, 1.86, 0.10), [0x9A6E78, 0x8A6A86, 0x9A7A68][(i + floor) % 3]);
                m.cube(v(x, y + 0.98, z + 0.10), v(0.10, 1.70, 0.08), 0x7E5568);
                m.cube(v(x, y + 2.14, z + 0.08), v(3.3, 0.34, 0.14), [0x4F8A86, 0xC98B3A, 0x8C5F86][(i + floor) % 3]);
            }
        }
        // The upper floor: a slab with a rail of glass, open where the stairs arrive.
        m.cube(v(0.0, UP - 0.17, -4.9), v(14.3, 0.34, 3.0), 0xB07E62);
        m.cube(v(0.0, UP - 0.19, -3.37), v(14.22, 0.46, 0.08), 0x8C5848);
        for (a, b) in [(-7.1f32, -2.95f32), (-1.95, 1.95), (2.95, 7.1)] {
            let (x, w) = ((a + b) / 2.0, b - a);
            m.cube(v(x, UP + 0.42, -3.42), v(w - 0.1, 0.62, 0.04), 0xF1D9C0);
            m.cube(v(x, UP + 0.86, -3.42), v(w, 0.09, 0.12), 0x7E5568);
            let count = (w / 1.35).round() as i32;
            for k in 0..=count {
                m.cube(v(mix(a + 0.04, b - 0.04, k as f32 / count as f32), UP + 0.42, -3.40), v(0.07, 0.84, 0.09), 0x7E5568);
            }
        }
        for side in [-1.0f32, 1.0] {
            let mirror = |all: &[(f32, f32)]| -> Vec<Vec2> {
                let ring = all.iter().map(|&(x, y)| Vec2::new(side * x, y));
                if side > 0.0 { ring.collect() } else { ring.rev().collect() }
            };
            let body = mirror(&[(5.75, STEP), (6.95, STEP), (6.95, 0.40), (6.20, 0.40), (2.95, UP), (1.95, UP), (1.95, UP - 0.34), (2.70, UP - 0.34)]);
            plate(m, &[body], (-3.33, -2.42), (0x8C7A92, 0x6E5F80), false);
            // Steps between two sides of glass, and a belt to hold on to.
            for k in 0..9 {
                let t = (k as f32 + 0.5) / 9.0;
                m.cube(v(side * mix(6.1, 3.0, t), mix(0.40, UP - 0.1, t), -2.88), v(0.36, 0.22, 0.74), 0xB9AFB4);
            }
            let glass = mirror(&[(6.20, 0.40), (6.90, 0.40), (6.90, 0.92), (6.32, 1.00), (3.00, 3.98), (1.95, 3.98), (1.95, UP), (2.95, UP)]);
            for z in [-3.30, -2.46] {
                plate(m, &[glass.clone()], (z, z + 0.05), (0xF1D9C0, 0xD9B9A8), false);
                let belt = [(6.98, 0.45), (6.98, 0.98), (6.34, 1.06), (3.02, 4.04), (1.95, 4.04)].map(|(x, y)| v(side * x, y, z + 0.03));
                pipe(m, &bow(&belt, 0.14), 0.05, 6, DARK);
            }
        }
        fountain(m, v(0.0, STEP, -1.75));
        // Those who are still in there.
        someone(m, v(-4.9, UP, -3.9), false, 0x4F8A86);
        someone(m, v(0.7, UP, -3.8), false, 0xC98B3A);
        someone(m, v(4.3, 1.92, -2.9), false, 0x5C8FB8);
        someone(m, v(-2.2, STEP, -3.6), false, 0x8C5F86);
    });
    // Rows of lamps under its ceiling.
    room.glowing();
    for x in [-4.8, 0.0, 4.8] {
        room.cube(v(x, 6.34, -2.2), v(3.0, 0.06, 0.4), 0xFFF6E0);
    }
    m.add(&room, Transform::from_xyz(0.0, 0.0, -0.2));
    // The glass before it: six wide, the second and the fifth are doors.
    let (low, z) = (STEP - 0.02, 0.05);
    for i in 0..=6 {
        m.cube(v(-7.2 + i as f32 * 2.4, 3.27, z), v(0.16, 6.26, 0.18), PLUM);
    }
    for y in [2.62, 4.62, 6.4] {
        m.cube(v(0.0, y, z), v(14.56, 0.16, 0.18), PLUM);
    }
    for i in 0..6 {
        let x = -6.0 + i as f32 * 2.4;
        if i == 1 || i == 4 {
            leaf(m, (x - 1.12, x - 0.01), (low, 2.56), z, -1.0, PLUM);
            leaf(m, (x + 0.01, x + 1.12), (low, 2.56), z, 1.0, PLUM);
            for side in [-1.0, 1.0] {
                m.cube(v(x + side * 0.55, low + 0.17, z + 0.045), v(0.7, 0.16, 0.03), CHROME);
            }
        } else {
            m.cube(v(x, low + 0.19, z - 0.02), v(2.26, 0.38, 0.14), PLUM);
        }
    }
}

fn fountain(m: &mut Shape, at: Vec3) {
    const STONE: Rgb = 0xE0C4AE;
    const WATER: Rgb = 0x8FC4CC;
    m.lathe(at, &[(1.18, 0.0), (1.18, 0.10), (1.06, 0.14), (1.06, 0.40), (1.20, 0.46), (1.20, 0.54), (1.02, 0.54), (1.02, 0.42), (0.0, 0.42)], 18, |i| if i == 7 { WATER } else { STONE });
    m.lathe(at, &[(0.24, 0.42), (0.13, 0.56), (0.11, 1.00), (0.20, 1.10), (0.58, 1.28), (0.62, 1.38), (0.52, 1.38), (0.0, 1.35)], 14, |i| if i == 6 { WATER } else { STONE });
    m.lathe(at, &[(0.07, 1.35), (0.06, 1.62), (0.13, 1.70), (0.0, 1.78)], 10, |_| STONE);
    for k in 0..7 {
        let a = k as f32 / 7.0 * TAU + 0.2;
        let p = |r: f32, y: f32| at + v(a.cos() * r, y, a.sin() * r);
        pipe(m, &[p(0.56, 1.37), p(0.70, 1.33), p(0.78, 1.05), p(0.82, 0.44)], 0.028, 4, 0xC4E4E4);
    }
}

// ------------------------------------------------------------------- Matinee 6

/// Six screens: a front in three steps, a roof with letters that somebody has to change by hand, and a lobby below it.
fn pictures(m: &mut Shape, lobby: Pane) {
    const OUT: f32 = 0.6;
    let base = lobby.y.0;
    let half = [(5.97, base), (9.0, base), (9.0, 9.0), (6.5, 9.0), (6.5, 10.0), (3.5, 10.0), (3.5, 10.8)];
    let mut ring = dots(&half);
    ring.extend(half.iter().rev().map(|(x, y)| Vec2::new(-x, *y)));
    // Around the way in.
    ring.extend(dots(&[(-5.97, lobby.y.1 - 0.03), (5.97, lobby.y.1 - 0.03)]));
    plate(m, &[ring], (-0.4, OUT), (NIGHT, 0x2A2148), true);
    for (x, w, y) in [(-7.75, 2.7, 9.0), (7.75, 2.7, 9.0), (-5.0, 3.2, 10.0), (5.0, 3.2, 10.0), (0.0, 7.2, 10.8)] {
        m.cube(v(x, y + 0.08, 0.1), v(w, 0.16, OUT * 2.0 + 0.2), PLUM);
    }
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * 7.5, 0.42, OUT), v(2.92, 0.56, 0.12), PLUM);
        // Ribs that end one after the other.
        for k in 0..3 {
            let (x, top) = (side * (6.75 + k as f32 * 0.75), 8.7 - k as f32 * 0.55);
            m.cube(v(x, (top + 4.7) / 2.0, OUT + 0.02), v(0.34, top - 4.7, 0.24), PLUM);
        }
    }
    cut_out(m, Face::Cinema, "MATINEE 6", v(0.0, 8.05, OUT + 0.22), (8.8, 1.55), 0.10, (VIOLET, 0x5E4688));
    let mut one = Shape::new();
    marquee(&mut one);
    m.add(&one, Transform::from_xyz(0.0, 4.55, OUT));
    bills(m, OUT);
    let mut room = Shape::new();
    inside(&mut room, lobby, (STEP, 5.4), (0xF0B47C, 0x8C5070), 0xFFEAC4, false, foyer);
    m.add(&room, Transform::from_xyz(0.0, 0.0, -0.2));
}

/// What is on, behind glass on both sides of the way in.
fn bills(m: &mut Shape, out: f32) {
    const ADS: [Ad; 4] = [
        Ad { icon: Icon::Car, face: Face::Slab, big: "DRIVE", mid: "PART THREE", small: "NOW SHOWING", colors: [0x4456B0, 0x5C70D0, CREAM, AMBER] },
        Ad { icon: Icon::Moon, face: Face::Deco, big: "ORBIT", mid: "ONE WAY", small: "NOW SHOWING", colors: [0x2E2A66, 0x453F8E, CREAM, VIOLET] },
        Ad { icon: Icon::Eye, face: Face::Cinema, big: "THE YIPS", mid: "DON'T BLINK", small: "NOW SHOWING", colors: [0x5E4688, 0x7A5CA8, CREAM, 0xC4D88A] },
        Ad { icon: Icon::Wave, face: Face::Fat, big: "Mulligan", mid: "ONCE MORE", small: "NOW SHOWING", colors: [0x2F7F88, 0x43A0A6, CREAM, AMBER] },
    ];
    for (i, x) in [-10.75f32, -7.5, 7.5, 10.75].into_iter().enumerate() {
        let z = if x.abs() < 9.0 { out } else { 0.0 };
        let at = v(x, 2.25, z);
        for side in [-1.0, 1.0] {
            m.cube(at + v(side * 1.08, 0.0, 0.05), v(0.16, 3.16, 0.22), TRIM);
            m.cube(at + v(0.0, side * 1.5, 0.05), v(2.0, 0.16, 0.22), TRIM);
        }
        m.glowing();
        signs::bill(m, at + Vec3::Z * 0.05, (2.0, 2.84), &ADS[i]);
        m.lit();
    }
}

/// A wedge over the walk with a face to each side. Its bottom is at y 0.
fn marquee(m: &mut Shape) {
    let plan = |by: f32| dots(&[(-6.0 - by, -0.1), (-6.0 - by, 0.35 + by), (-0.75, 2.0 + by), (0.75, 2.0 + by), (6.0 + by, 0.35 + by), (6.0 + by, -0.1)]);
    const HIGH: f32 = 1.95;
    prism(m, &plan(0.0), (0.2, HIGH - 0.2), (PLUM, PLUM, PLUM));
    prism(m, &plan(0.12), (0.0, 0.24), (PLUM, PLUM, PLUM));
    prism(m, &plan(0.12), (HIGH - 0.24, HIGH), (PLUM, PLUM, PLUM));
    // Its underside is all light.
    m.glowing();
    let p = |x: f32, z: f32| v(x, -0.03, z);
    m.quad(p(-5.6, 0.05), p(5.6, 0.05), p(0.7, 1.75), p(-0.7, 1.75), 0xF5C070);
    m.lit();
    let edge = plan(0.0);
    for i in [1usize, 2, 3] {
        let (a, b) = (edge[i], edge[i + 1]);
        let (way, mid) = (b - a, (a + b) / 2.0);
        let wide = way.length();
        let mut face = Shape::new();
        if i == 2 {
            // The nose is only ribs.
            for x in [-0.45, 0.0, 0.45] {
                face.cube(v(x, HIGH / 2.0, 0.02), v(0.16, HIGH - 0.5, 0.14), 0x8C7AB0);
            }
        } else {
            face.glowing().quad(v(-wide / 2.0 + 0.12, 0.3, 0.03), v(wide / 2.0 - 0.12, 0.3, 0.03), v(wide / 2.0 - 0.12, HIGH - 0.3, 0.03), v(-wide / 2.0 + 0.12, HIGH - 0.3, 0.03), 0xFFF1CE).lit();
        }
        for x in [-1.0, 1.0] {
            face.cube(v(x * (wide / 2.0 - 0.06), HIGH / 2.0, 0.0), v(0.12, HIGH - 0.4, 0.14), PLUM);
        }
        if i != 2 {
            // The letters stand in rails, two films on each side.
            let two = if i == 1 { [("ORBIT", 2.3), ("DRIVE 3", 3.1)] } else { [("MULLIGAN", 3.5), ("THE YIPS", 3.4)] };
            for (k, (text, w)) in two.into_iter().enumerate() {
                let y = 0.38 + k as f32 * 0.63;
                face.cube(v(0.0, y, 0.05), v(wide - 0.3, 0.045, 0.05), 0xC9A890);
                face.glowing();
                painted(&mut face, Face::Road, text, v(0.0, y + 0.29, 0.08), (w, 0.48), DARK);
                face.lit();
            }
        }
        let count = (wide / 0.62).round() as i32;
        for k in 0..count {
            signs::lamp(&mut face, v(((k as f32 + 0.5) / count as f32 - 0.5) * wide, 0.12, 0.13), 0.075, 0xFFE2A0);
        }
        face.lit();
        m.add(&face, Transform::from_xyz(mid.x, 0.0, mid.y).with_rotation(Quat::from_rotation_y((-way.y).atan2(way.x))));
    }
}

/// The booth one pays at, two pairs of doors behind it, and what one came for: popcorn.
fn foyer(m: &mut Shape) {
    const DOORS: f32 = -1.9;
    // The booth, with somebody in it who has seen the end.
    let at = v(0.0, STEP, -0.55);
    m.lathe(at, &[(0.90, 0.0), (0.90, 0.14), (0.86, 0.16), (0.86, 0.98), (1.02, 1.02), (1.02, 1.10), (0.0, 1.10)], 12, |i| if i > 2 { TRIM } else { 0x7A4872 });
    staff::usher(m, at + v(0.0, 0.12, -0.15));
    for k in 0..6 {
        let a = (k as f32 + 0.5) / 6.0 * TAU;
        m.rod(at + v(a.cos() * 0.84, 1.10, a.sin() * 0.84), at + v(a.cos() * 0.84, 2.16, a.sin() * 0.84), 0.035, 6, TRIM);
    }
    m.lathe(at, &[(0.0, 2.14), (0.98, 2.14), (1.04, 2.18), (1.04, 2.52), (0.90, 2.62), (0.0, 2.70)], 12, |i| if i < 3 { TRIM } else { 0x7A4872 });
    signs::board(m, at + v(0.0, 2.36, 1.08), (1.86, 0.30), Corner::Round(0.05), (0.08, 0.0), NIGHT, NIGHT);
    m.glowing();
    painted(m, Face::Deco, "NO PHONES  NO ENGINES", at + v(0.0, 2.36, 1.11), (1.68, 0.11), 0xFFE7B0);
    m.lit();
    // Behind it glass from wall to wall.
    m.cube(v(0.0, 2.72, DOORS), v(12.0, 0.18, 0.11), PLUM);
    for x in [-5.9f32, -4.3, -1.7, 1.7, 4.3, 5.9] {
        m.cube(v(x, 1.97, DOORS), v(0.16, 3.66, 0.16), PLUM);
    }
    m.cube(v(0.0, 3.79, DOORS), v(12.0, 0.18, 0.11), PLUM);
    for side in [-1.0f32, 1.0] {
        let x = side * 3.0;
        leaf(m, (x - 1.2, x - 0.01), (STEP, 2.63), DOORS, -1.0, 0x9A7A4E);
        leaf(m, (x + 0.01, x + 1.2), (STEP, 2.63), DOORS, 1.0, 0x9A7A4E);
    }
    // The counter with the machine on it.
    let z = -4.2;
    m.cube(v(0.0, STEP + 0.50, z), v(7.4, 1.0, 0.75), 0x7A4872);
    m.cube(v(0.0, STEP + 1.04, z), v(7.6, 0.08, 0.90), TRIM);
    let at = v(-1.9, STEP + 1.08, z);
    m.cube(at + Vec3::Y * 0.08, v(1.25, 0.16, 0.66), 0xC9573C);
    m.cube(at + Vec3::Y * 1.10, v(1.25, 0.20, 0.66), 0xC9573C);
    for (x, z) in [(-0.58, 0.29), (0.58, 0.29)] {
        m.cube(at + v(x, 0.58, z), v(0.07, 0.9, 0.07), 0xC9573C);
    }
    m.cube(at + v(0.0, 0.58, -0.26), v(1.2, 0.9, 0.05), 0xFFE2A0);
    for k in 0..9 {
        let r = |i: i32| rand(k, i + 60);
        m.blob(at + v((r(1) - 0.5) * 0.85, 0.26 + r(2) * 0.16, (r(3) - 0.5) * 0.3), Vec3::splat(0.17), 0.5, k, 0xF6DE9A);
    }
    m.lathe(at + Vec3::Y * 0.72, &[(0.12, 0.0), (0.20, 0.04), (0.20, 0.22), (0.0, 0.24)], 10, |_| CHROME);
    for k in 0..4 {
        m.lathe(v(0.6 + k as f32 * 0.34, STEP + 1.08, z), &[(0.10, 0.0), (0.14, 0.34), (0.0, 0.34)], 9, |i| if i == 0 { CREAM } else { 0xF6DE9A });
    }
    someone(m, v(2.4, STEP, z - 0.55), false, 0xD9902E);
    // To the screens, on both sides of the counter.
    for side in [-1.0f32, 1.0] {
        let at = v(side * 4.75, STEP, -5.36);
        m.cube(at + Vec3::Y * 1.22, v(1.9, 2.44, 0.10), 0x5C3A56);
        for x in [-0.44, 0.44] {
            m.cube(at + v(x, 1.15, 0.06), v(0.82, 2.24, 0.08), 0x9A4A58);
            m.cube(at + v(x * 0.35, 1.10, 0.12), v(0.05, 0.42, 0.05), 0xE0A93A);
        }
    }
}
