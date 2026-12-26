//! The mall and its shops. Everything is built with its front at z = 0, facing +z.

use super::{casino::logos::{Maker, bent, board_around, glows, large_word, lit, word}, *};
use crate::{
    rough::{rooms::{Pane, room}, shops::{awning, block, door, frame, hollow}},
    scene::{DARK, TEAL},
    signs::{self, Corner, Front, Icon, neon, write},
};

const WALL: [Rgb; 3] = [0xB79DBE, 0xA58FB8, 0xC4A6B4];
const TRIM: Rgb = 0xF1D9B8;
const PLUM: Rgb = 0x5B4F75;

pub const SHOPS: [Front; 7] = [
    Front { way: 1, face: Face::Fat, name: "Slush Fund", under: "44 FLAVORS OF BLUE", icon: Icon::Soda, color: CYAN },
    Front { way: 0, face: Face::Block, name: "EXTRA LIFE ARCADE", under: "ONE MORE GAME   SINCE 1986", icon: Icon::Star, color: VIOLET },
    Front { way: 2, face: Face::Script, name: "Backspin Records", under: "BOTH SIDES PLAY", icon: Icon::Drum, color: AMBER },
    Front { way: 0, face: Face::Deco, name: "THE RIM REAPER", under: "WHEELS   TIRES   LAST RITES", icon: Icon::Tire, color: LIME },
    Front { way: 1, face: Face::Comic, name: "SOLE MATES", under: "SHOES. ALWAYS IN PAIRS.", icon: Icon::Leg, color: AMBER },
    Front { way: 0, face: Face::Tube, name: "HOLE 19 DINER", under: "PIE UNTIL IT IS GONE", icon: Icon::Cup, color: CYAN },
    Front { way: 2, face: Face::Fat, name: "Phone Home", under: "SCREENS   CASES   THERAPY", icon: Icon::Phone, color: LIME },
];
/// How wide each of them is.
const UNIT: f32 = 20.0;

/// The front with the big sign, and the wing along the left of the lot.
pub fn mall(m: &mut Shape, lamps: &mut Vec<Lamp>) {
    let front = meet::TO + WIDE;
    let mut it = Shape::new();
    facade(&mut it);
    m.add(&it, stand(0.0, 0.0, front, 0.0));
    // What falls out of the doors and windows onto the ground.
    let mut spill = |x: f32, s: f32, color: Rgb, reach: f32| lamps.push(lamp((x, 2.0, s), color, 1.0, reach));
    spill(0.0, front - 5.0, 0xFFD9A0, 13.0);
    spill(-35.0, front - 4.0, 0xF5C070, 9.0);
    spill(35.0, front - 4.0, VIOLET, 9.0);
    for (i, shop) in SHOPS.iter().enumerate() {
        let s = meet::TO - 12.0 - i as f32 * UNIT;
        let mut one = Shape::new();
        unit(&mut one, shop, i as i32);
        let x = -meet::HALF - WIDE;
        m.add(&one, stand(x, 0.0, s, FRAC_PI_2));
        spill(x + WIDE, s, signs::fade(shop.color, 0xFFD890, 0.5), 7.5);
    }
}

/// A shop of the wing: glass, a door, a sign, and a step of its own in the roof.
fn unit(m: &mut Shape, it: &Front, i: i32) {
    let h = [6.2, 5.6, 6.6][i as usize % 3];
    let at = if i % 2 == 0 { 1.0f32 } else { -1.0 };
    let panes = if at > 0.0 {
        [Pane { x: (-9.0, -3.4), y: (0.55, 3.0) }, Pane { x: (-2.6, 5.2), y: (0.55, 3.0) }]
    } else {
        [Pane { x: (-5.2, 2.6), y: (0.55, 3.0) }, Pane { x: (3.4, 9.0), y: (0.55, 3.0) }]
    };
    hollow(m, (UNIT - 0.3, 14.0, h), &panes, WALL[i as usize % 3], [TRIM, PLUM][i as usize % 2]);
    for (k, pane) in panes.into_iter().enumerate() {
        room(m, pane, it.icon, [0xFFD890, 0xFFE7B8, 0xBFE8E0][i as usize % 3], 60 + i * 2 + k as i32);
        frame(m, pane, false);
    }
    door(m, at * 7.4, [TEAL, 0x8C5F86, 0xC98B3A][i as usize % 3], false);
    if i % 3 != 1 {
        for pane in panes {
            awning(m, (pane.x.0 - 0.1, pane.x.1 + 0.1), 3.5, ([TEAL, 0x8C5F86, 0xC98B3A][i as usize % 3], CREAM));
        }
    }
    signs::fascia(m, v(0.0, h - 1.05, 0.28), (13.0, 1.9), it, TRIM);
    // Piers between the shops, each with a light.
    m.cube(v(-UNIT / 2.0, h / 2.0, 0.1), v(0.9, h + 1.0, 0.7), TRIM);
    m.glowing().cube(v(-UNIT / 2.0, 3.1, 0.5), v(0.26, 0.6, 0.14), WARM).lit();
}

/// The front of the mall: the way in under the big sign, a store to the left and the pictures to the right.
fn facade(m: &mut Shape) {
    block(m, (120.0, 40.0, 8.0), WALL[1], TRIM);
    // A band of light all along the wall.
    m.cube(v(0.0, 4.1, 0.6), v(120.0, 0.35, 1.3), PLUM);
    m.glowing();
    for x in [-1.0f32, 1.0] {
        m.cube(v(x * 34.7, 3.98, 1.28), v(50.0, 0.12, 0.05), WARM);
    }
    m.lit();
    for i in 0..13 {
        let x = -57.0 + i as f32 * 9.5;
        if x.abs() > 10.0 {
            m.cube(v(x, 4.0, 0.12), v(1.0, 9.0, 0.5), TRIM);
        }
    }
    // Windows of the store and posters of the pictures.
    for i in 0..4 {
        let x = -51.5 + i as f32 * 9.5;
        m.cube(v(x, 2.0, 0.0), v(7.0, 3.0, 0.2), TRIM);
        m.glowing().cube(v(x, 2.0, 0.04), v(6.6, 2.6, 0.2), [0xF5C070, 0xFFE7B8][i % 2]).lit();
        // Coats on stands, seen against the light.
        for k in 0..3 {
            let x = x - 2.1 + k as f32 * 2.1;
            let coat = [0x8C5F86, TEAL, 0xC98B3A, 0x4456B0][(i + k) % 4];
            m.lathe(v(x, 0.75, 0.36), &[(0.46, 0.0), (0.30, 0.75), (0.36, 1.25), (0.1, 1.45), (0.0, 1.45)], 8, |_| coat);
            m.sphere(v(x, 2.38, 0.36), Vec3::splat(0.17), (5, 8), |_, _| CREAM);
        }
    }
    signs::fascia(m, v(-35.0, 6.2, 0.45), (22.0, 2.5), &Front {
        way: 2, face: Face::Deco, name: "TEE & SONS", under: "FINE ARGYLE FOR EVERY OCCASION", icon: Icon::Flag, color: AMBER,
    }, TRIM);
    pictures(m);
    entrance(m);
}

/// Six screens, and a board with letters that somebody has to change by hand.
fn pictures(m: &mut Shape) {
    let x = 35.0;
    for i in 0..4 {
        let x = 21.5 + i as f32 * 9.5 - 0.6;
        m.cube(v(x, 2.0, 0.05), v(2.6, 3.4, 0.2), AMBER);
        let ad = signs::Ad {
            icon: [Icon::Car, Icon::Moon, Icon::Eye, Icon::Wave][i], face: [Face::Slab, Face::Deco, Face::Cinema, Face::Fat][i],
            big: ["DRIVE", "ORBIT", "THE YIPS", "Mulligan"][i], mid: ["PART THREE", "ONE WAY", "DON'T BLINK", "ONCE MORE"][i], small: "NOW SHOWING",
            colors: [[0x4456B0, 0x5C70D0, CREAM, AMBER], [0x2E2A66, 0x453F8E, CREAM, VIOLET], [0x5E4688, 0x7A5CA8, CREAM, LIME], [0x2F7F88, 0x43A0A6, CREAM, AMBER]][i],
        };
        m.glowing();
        signs::poster(m, v(x, 2.0, 0.17), (2.3, 3.1), &ad, 1);
        m.lit();
        m.cube(v(x + 4.0, 1.5, 0.05), v(3.0, 3.0, 0.16), PLUM);
        m.glowing().cube(v(x + 4.0, 1.5, 0.1), v(2.7, 2.7, 0.16), 0xF5C070).lit();
        m.cube(v(x + 4.0, 1.5, 0.16), v(0.1, 2.7, 0.1), PLUM);
    }
    // The marquee stands out from the wall.
    m.cube(v(x, 5.2, 1.0), v(20.0, 1.9, 2.2), PLUM);
    m.glowing().cube(v(x, 5.2, 2.12), v(19.2, 1.5, 0.05), 0xFFF1CE);
    write(m, Face::Cinema, "DRIVE 3    ORBIT    THE YIPS", v(x, 5.55, 2.17), 0.72, 18.0, DARK);
    write(m, Face::Cinema, "NO PHONES   NO ENGINES", v(x, 4.85, 2.17), 0.6, 18.0, 0x7A3FA0);
    m.lit();
    signs::bulbs(m, v(x, 5.2, 2.14), (19.7, 1.72), 0.62, 0.08, &[0xFFF3CF, AMBER]);
    signs::board(m, v(x, 7.7, 0.7), (12.0, 2.2), Corner::Step(0.35), (0.3, 0.14), AMBER, 0x2A2148);
    neon(m, Face::Cinema, "MATINEE 6", v(x, 7.72, 0.78), 1.9, 10.8, VIOLET);
}

/// Glass doors with a hall behind them, and the name of the place in letters taller than a car.
fn entrance(m: &mut Shape) {
    let (w, h) = (22.0, 12.6);
    m.cube(v(0.0, h - 2.9, -2.0), v(w, 5.8, 6.4), 0x3A2F62);
    m.cube(v(0.0, h + 0.2, -2.0), v(w + 0.7, 0.5, 7.0), TRIM);
    m.cube(v(0.0, h - 5.9, -2.0), v(w + 0.7, 0.4, 7.0), TRIM);
    for side in [-1.0, 1.0] {
        for x in [w / 2.0 - 0.6, w / 2.0 - 3.0] {
            m.rod(v(side * x, 0.0, 0.6), v(side * x, h - 6.0, 0.6), 0.42, 12, TRIM);
        }
    }
    // The hall: a bright room one looks into through the doors.
    m.glowing();
    m.cube(v(0.0, 3.2, 0.03), v(14.4, 6.4, 0.1), 0xFFD9A0);
    m.cube(v(0.0, 5.3, 0.06), v(14.4, 1.4, 0.1), 0xFFECC4);
    m.lit();
    // Two floors of balconies, stairs that move, and the fountain, all flat against the light.
    m.cube(v(0.0, 3.25, 0.1), v(14.4, 0.22, 0.08), 0xC98B5A);
    m.cube(v(0.0, 3.62, 0.1), v(14.4, 0.06, 0.08), 0x8C5848);
    for i in 0..22 {
        m.cube(v(-6.9 + i as f32 * 0.66, 3.45, 0.1), v(0.05, 0.4, 0.06), 0x8C5848);
    }
    for side in [-1.0f32, 1.0] {
        let q = |x: f32, y: f32| v(side * x, y, 0.13);
        let (a, b, c, d) = (q(5.6, 0.1), q(6.3, 0.1), q(2.6, 3.3), q(1.9, 3.3));
        if side > 0.0 { m.quad(a, b, c, d, 0xA86E58) } else { m.quad(b, a, d, c, 0xA86E58) };
    }
    m.lathe(v(0.0, 0.1, 0.12), &[(1.3, 0.0), (1.3, 0.5), (0.3, 0.55), (0.2, 1.3), (0.7, 1.45), (0.0, 1.5)], 14, |_| 0x8FB9C2);
    // Frames of the doors.
    for i in 0..=6 {
        m.cube(v(-7.2 + i as f32 * 2.4, 3.2, 0.22), v(0.16, 6.4, 0.16), PLUM);
    }
    for y in [2.5, 4.6, 6.4] {
        m.cube(v(0.0, y, 0.22), v(14.6, 0.16, 0.16), PLUM);
    }
    name(m, v(0.0, h, 1.2));
    m.cube(v(0.0, h - 6.6, 1.5), v(8.4, 0.75, 0.2), PLUM);
    neon(m, Face::Tube, "OPEN LATE   PARK ANYWHERE", v(0.0, h - 6.6, 1.63), 0.55, 7.8, LIME);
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

/// Behind the pumps, with its front to them.
pub fn snack_swing(m: &mut Shape) {
    let shop = meet::SHOP;
    let mut store = Shape::new();
    let panes = [Pane { x: (-9.6, -1.6), y: (0.6, 2.9) }, Pane { x: (1.6, 9.6), y: (0.6, 2.9) }];
    hollow(&mut store, (shop.half_length * 2.0, shop.half_width * 2.0, shop.high), &panes, 0xC9A9A0, 0xD9902E);
    for (i, pane) in panes.into_iter().enumerate() {
        room(&mut store, pane, [Icon::Soda, Icon::Cup][i], 0xFFE7B8, 80 + i as i32);
        frame(&mut store, pane, false);
    }
    door(&mut store, 0.0, TEAL, false);
    signs::fascia(&mut store, v(0.0, shop.high - 0.85, 0.28), (11.5, 1.5), &Front {
        way: 1, face: Face::Fat, name: "Snack Swing", under: "HOT DOGS OF ALL AGES", icon: Icon::Soda, color: LIME,
    }, CREAM);
    m.add(&store, stand(shop.x - shop.half_width, 0.0, shop.s, -FRAC_PI_2));
}
