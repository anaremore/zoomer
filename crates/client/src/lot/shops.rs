//! The mall: its front with the way in under the big sign, and the wing with the shops. `fronts` has the store, the pictures
//! and the hall, and `wing` the shops. Everything is built with its front at z = 0, facing +z.

use super::{casino::logos::{Maker, bent, board_around, glows, large_word, lit, word}, craft::{cut_out, slab}, fronts::{PICTURES, PLUM, STORE, TRIM}, *};
use crate::signs::{self, Corner};

/// Each of them by itself, to look for places that flicker and to count what they cost.
#[cfg(test)]
pub const MADE: [(&str, fn(&mut Shape)); 10] = [
    ("front of the mall", fronts::front), ("way into the mall", entrance), ("slush", wing::slush_fund), ("arcade", wing::extra_life), ("records", wing::backspin),
    ("tires", wing::rim_reaper), ("shoes", wing::sole_mates), ("diner", wing::hole_19), ("phones", wing::phone_home), ("snacks", wing::snack_swing),
];

/// The front with the big sign, and the wing along the left of the lot.
pub fn mall(m: &mut Shape, lamps: &mut Vec<Lamp>) {
    let front = meet::TO + WIDE;
    let mut it = Shape::new();
    fronts::front(&mut it);
    entrance(&mut it);
    m.add(&it, stand(0.0, 0.0, front, 0.0));
    // What falls out of the doors and windows onto the ground.
    let mut spill = |x: f32, s: f32, color: Rgb, reach: f32| lamps.push(lamp((x, 2.0, s), color, 1.0, reach));
    spill(0.0, front - 5.0, 0xFFD9A0, 13.0);
    spill(STORE, front - 4.0, 0xF5C070, 9.0);
    spill(PICTURES, front - 4.0, VIOLET, 9.0);
    for (i, (shop, color)) in wing::SHOPS.into_iter().enumerate() {
        let s = meet::TO - 12.0 - i as f32 * wing::UNIT;
        let mut one = Shape::new();
        shop(&mut one);
        let h = [6.2, 5.6, 6.6][i % 3];
        wing::pier(&mut one, -wing::UNIT / 2.0, h);
        if i == 0 {
            wing::pier(&mut one, wing::UNIT / 2.0, h);
        }
        let x = -meet::HALF - WIDE;
        m.add(&one, stand(x, 0.0, s, FRAC_PI_2));
        spill(x + WIDE, s, color, 7.5);
    }
}

/// What carries the name, and four columns under it. The hall behind is in `fronts`.
fn entrance(m: &mut Shape) {
    let (w, h) = (22.0, 12.6);
    m.cube(v(0.0, h - 2.9, -2.0), v(w, 5.8, 6.4), 0x3A2F62);
    m.cube(v(0.0, h + 0.2, -2.0), v(w + 0.7, 0.5, 7.0), TRIM);
    m.cube(v(0.0, h - 5.9, -2.0), v(w + 0.7, 0.4, 7.0), TRIM);
    for side in [-1.0, 1.0] {
        for x in [w / 2.0 - 0.6, w / 2.0 - 3.0] {
            let at = v(side * x, 0.0, 0.6);
            m.rod(at, at + Vec3::Y * (h - 6.0), 0.42, 12, TRIM);
            slab(m, at, (1.16, 1.16), 0.42, Corner::Cut(0.12), 0.05, (0xD9BFA8, 0xD9BFA8));
            m.lathe(at, &[(0.54, 0.42), (0.54, 0.54), (0.43, 0.62)], 14, |_| TRIM);
            m.lathe(at, &[(0.43, h - 6.72), (0.55, h - 6.52), (0.55, h - 6.32), (0.62, h - 6.28), (0.62, h - 6.10)], 14, |_| TRIM);
        }
    }
    name(m, v(0.0, h, 1.2));
    signs::board(m, v(0.0, 5.52, 0.30), (8.4, 0.62), Corner::Round(0.08), (0.14, 0.0), PLUM, 0x3A2F62);
    cut_out(m, Face::Tube, "OPEN LATE   PARK ANYWHERE", v(0.0, 5.52, 0.36), (7.2, 0.30), 0.03, (0xFFD890, 0x8C6A58));
}

/// The name of the place, over its doors. It climbs like the ball of somebody who has hit it well, and all of it stands
/// out over the edge of the roof. `at` is the middle of that edge.
fn name(m: &mut Shape, at: Vec3) {
    let mut k = Maker::new(0.034, false);
    k.backs = true;
    let hill = |x: f32| 1.0 - (x / 9.0).powi(2);
    let on = |x: f32, y: f32| Vec2::new(x, -2.20 + 0.75 * hill(x) + x * 0.03 + y * (2.75 + 0.35 * hill(x)));
    let mut fairway = large_word(Face::Fat, "Fairway", 0.8, 0.04, 0.035);
    // The F has nothing below its arms, so it stands closer.
    fairway[0].iter_mut().flatten().for_each(|p| p.x += 0.014);
    let fairway = bent(&fairway, 0.05, |p| on((p.x - 0.5) * 18.0, p.y));
    let mall = bent(&word(Face::Block, "MALL", 0.42, 0.0), 1.0, |p| Vec2::new((p.x - 0.5) * 7.4, -4.20 + p.y * 1.35));
    // One arch behind them, whatever stands up from a letter.
    let arch: Vec<Vec2> = (0..=24).map(|i| on(i as f32 * 0.75 - 9.0, 0.0)).chain((0..=24).rev().map(|i| on(i as f32 * 0.75 - 9.0, 1.05))).collect();
    k.solid(&board_around(&[&fairway, &mall, &[vec![arch]]], 0.34), (-0.1, 0.42), lit(0x201C44, 0x2C2760, 0.0));
    k.letters(&fairway, (0.42, 1.30), glows(CYAN, 0x1F7C92, 0.10));
    k.letters(&mall, (0.42, 0.90), glows(WARM, 0xB08552, 0.05));
    m.add(&k.m, Transform::from_translation(at));
}
