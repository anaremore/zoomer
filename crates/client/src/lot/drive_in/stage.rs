//! The screen: a white wall between wings, on a dark foot with a door in it, and a crown with the name on top.

use super::*;

const TOP: f32 = PICTURE.2 + PICTURE.1;
/// The board with the name, and the bulbs around it.
pub const NAME: Vec3 = Vec3::new(0.0, TOP + 3.3, -SCREEN + 0.3);
const SIZE: (f32, f32) = (30.0, 4.4);
pub const BULBS: (f32, f32) = (29.2, 3.6);
pub const APART: f32 = 0.95;
/// How wide each part of a wing is, and where the first one begins.
const WING: f32 = 1.5;
const WINGS: f32 = PICTURE.0 / 2.0 + 1.2;

pub fn build() -> Shape {
    let mut it = Shape::new();
    let m = &mut it;
    let z = -SCREEN;
    let (w, h, low) = PICTURE;
    // The wall, whose front is what the picture falls on.
    m.cube(v(0.0, TOP / 2.0 + 0.7, z - 1.9), v(w + 3.4, TOP + 1.4, 3.0), TOWER);
    m.cube(v(0.0, low + h / 2.0, z - 0.25), v(w + 0.02, h + 0.02, 0.44), 0xD9DED8);
    for y in [TOP + 0.45, low - 0.45] {
        m.cube(v(0.0, y, z + 0.1), v(w + 2.4, 0.9, 1.4), NIGHT);
    }
    m.glowing().cube(v(0.0, low - 0.42, z + 0.82), v(w + 1.6, 0.16, 0.06), MINT).lit();
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * (w / 2.0 + 0.6), low + h / 2.0, z + 0.1), v(1.2, h + 0.02, 1.4), NIGHT);
    }
    // The foot, in boards, and what is written on it.
    for i in 0..32 {
        let wide = (w + 2.2) / 32.0;
        let x = -(w + 2.2) / 2.0 + (i as f32 + 0.5) * wide;
        m.cube(v(x, (low - 0.9) / 2.0, z + 0.12 + (i % 2) as f32 * 0.07), v(wide, low - 0.9, 0.4), FENCE[i % 2]);
    }
    m.cube(v(0.0, 0.3, z + 0.3), v(w + 2.6, 0.6, 0.7), 0x25333F);
    let door = v(-17.0, 1.35, z + 0.42);
    m.cube(door, v(1.3, 2.7, 0.14), TERRA).sphere(door + v(0.48, -0.1, 0.1), Vec3::splat(0.07), (4, 6), |_, _| CHROME);
    for (x, wide, color, big, small) in [(-12.4f32, 6.6, BUTTER, "PROJECTOR ACCESS", "DO NOT CHIP AT THE SCREEN"), (13.0, 7.4, MINT, "PEDESTRIANS AND DECK CHAIRS", "PARKING HERE COUNTS AS A PENALTY STROKE")] {
        signs::board(m, v(x, 2.2, z + 0.52), (wide, 2.0), Corner::Cut(0.2), (0.1, 0.07), color, NIGHT);
        write(m, Face::Road, big, v(x, 2.62, z + 0.54), 0.58, wide - 0.6, CHALK);
        write(m, Face::Road, small, v(x, 1.76, z + 0.54), 0.44, wide - 0.6, color);
        m.cube(v(x, 3.42, z + 0.8), v(wide - 0.4, 0.12, 0.4), BRASS).glowing().cube(v(x, 3.34, z + 0.8), v(wide - 0.6, 0.06, 0.24), BULB).lit();
    }
    // A crown in steps like a sun that is just coming up, and the name in front of it.
    for (k, (wide, top)) in [(20.0f32, 7.2f32), (13.0, 8.6), (6.6, 10.0)].into_iter().enumerate() {
        let deep = 1.0 + k as f32 * 0.24;
        m.cube(v(0.0, TOP + top / 2.0, z - 1.2), v(wide, top, deep), [TEAL, PLASTER, TEAL][k]);
        m.cube(v(0.0, TOP + top + 0.12, z - 1.2), v(wide + 0.3, 0.24, deep + 0.2), BRASS);
    }
    m.glowing();
    for (x, top) in [(-8.2f32, 6.8f32), (-4.9, 8.2), (4.9, 8.2), (8.2, 6.8)] {
        m.cube(v(x, TOP + top - 0.9, z - 0.44), v(0.26, 1.5, 0.08), GOLD);
    }
    m.lit();
    let c = v(0.0, TOP + 7.9, z - 0.42);
    m.glowing();
    signs::icon(m, Icon::Star, c, 3.0, (MINT, NIGHT));
    m.lit();
    for x in [-11.0f32, 11.0] {
        m.cube(v(x, TOP + 1.2, z - 0.4), v(0.6, 1.6, 0.6), TOWER);
    }
    signs::board(m, NAME, SIZE, Corner::Step(0.8), (0.7, 0.26), BRASS, NIGHT);
    signs::bulbs(m, NAME + Vec3::Z * 0.03, BULBS, APART, 0.13, &[BULB, GOLD]);
    neon(m, Face::Cinema, "THE DRIVING RANGE", NAME + Vec3::Z * 0.06, 2.8, 26.0, GOLD);
    it
}

/// Wings that come forward in steps, with a line of light on each.
pub fn wings(m: &mut Shape) {
    let z = -SCREEN;
    let mut it = Shape::new();
    for side in [-1.0f32, 1.0] {
        for (k, (high, deep)) in [(TOP + 1.8, 1.0f32), (TOP - 1.8, 1.8), (TOP - 6.4, 2.6)].into_iter().enumerate() {
            let x = side * (WINGS + (k as f32 + 0.5) * WING);
            it.cube(v(x, high / 2.0, z - 0.7 + deep / 2.0), v(WING - 0.04, high, 2.4 + deep), [PLASTER, TEAL, PLASTER][k]);
            it.cube(v(x, high + 0.14, z - 0.7 + deep / 2.0), v(WING + 0.14, 0.28, 2.6 + deep), BRASS);
            for y in [9.0f32, 9.6, 10.2] {
                it.cube(v(x, y + k as f32 * 0.6, z + 0.52 + deep), v(WING, 0.2, 0.1), BRASS);
            }
        }
    }
    // In pieces, or the light on them would be the same all the way up.
    m.add(&it.refined(3.0), Transform::IDENTITY);
    m.glowing();
    for side in [-1.0f32, 1.0] {
        for (k, (high, deep)) in [(TOP + 1.8, 1.0f32), (TOP - 1.8, 1.8), (TOP - 6.4, 2.6)].into_iter().enumerate() {
            let x = side * (WINGS + (k as f32 + 0.5) * WING);
            m.cube(v(x, high * 0.52, z + 0.6 + deep), v(0.32, high * 0.86, 0.14), [GOLD, MINT, GOLD][k]);
        }
    }
    m.lit();
}
