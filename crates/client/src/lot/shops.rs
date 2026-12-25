//! The mall and its shops, the gas station, and what is sold and played on the lot. Everything is built with its
//! front at z = 0, facing +z.

use super::{casino::logos::{Maker, bent, board_around, glows, large_word, lit, word}, *};
use crate::{
    rough::{rooms::{Pane, room}, shops::{awning, block, door, frame, hollow}},
    scene::{CHROME, DARK, GLASS, TEAL},
    signs::{self, Corner, Front, Icon, neon, write},
};

/// The roof over the pumps, from below.
pub const CANOPY: f32 = 5.0;

const WALL: [Rgb; 3] = [0xB79DBE, 0xA58FB8, 0xC4A6B4];
const TRIM: Rgb = 0xF1D9B8;
const PLUM: Rgb = 0x5B4F75;

const SHOPS: [Front; 7] = [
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

/// What stands out on the lot: the gas station, the pizza truck and the booth.
pub fn stands(m: &mut Shape, lamps: &mut Vec<Lamp>) {
    gas_station(m);
    let mut it = Shape::new();
    pizza_truck(&mut it);
    m.add(&it, stand(meet::TRUCK.x, 0.0, meet::TRUCK.s, 0.0));
    let mut it = Shape::new();
    booth(&mut it);
    m.add(&it, stand(meet::BOOTH.x, 0.0, meet::BOOTH.s, 0.0));
    let (truck, booth) = (meet::TRUCK, meet::BOOTH);
    lamps.push(lamp((truck.x, 2.0, truck.s - truck.half_length), 0xFFE2A0, 1.2, 7.0));
    lamps.push(lamp((booth.x, 2.6, booth.s - booth.half_length), VIOLET, 1.8, 9.0));
}

fn gas_station(m: &mut Shape) {
    let (left, right) = (meet::PUMPS[0], meet::PUMPS[1]);
    let c = v((left.x + right.x) / 2.0, 0.0, -left.s);
    // The roof, with its edge lit all around.
    m.cube(c + v(0.0, CANOPY + 0.5, 0.0), v(19.0, 1.0, 17.0), CREAM);
    m.cube(c + v(0.0, CANOPY + 0.42, 0.0), v(19.1, 0.4, 17.1), 0xD9902E);
    m.glowing().cube(c + v(0.0, CANOPY + 0.14, 0.0), v(19.14, 0.09, 17.14), CYAN);
    for x in [-6.3, 0.0, 6.3] {
        for z in [-4.5, 4.5] {
            m.cube(c + v(x, CANOPY - 0.03, z), v(3.0, 0.08, 1.3), 0xFFF6E0);
        }
    }
    m.lit();
    for (i, island) in meet::PUMPS.into_iter().enumerate() {
        let at = v(island.x, 0.0, -island.s);
        m.cube(at + Vec3::Y * 0.12, v(island.half_width * 2.0, 0.24, island.half_length * 2.0), CONCRETE);
        for z in [-4.3, 4.3] {
            m.rod(at + v(0.0, 0.2, z), at + v(0.0, CANOPY, z), 0.2, 9, CREAM);
        }
        for (k, z) in [-2.0f32, 2.0].into_iter().enumerate() {
            let p = at + v(0.0, 0.24, z);
            m.cube(p + Vec3::Y * 0.95, v(0.75, 1.9, 1.15), 0xD9902E);
            m.cube(p + Vec3::Y * 1.95, v(0.85, 0.2, 1.25), CREAM);
            m.cube(p + Vec3::Y * 0.12, v(0.8, 0.24, 1.2), PLUM);
            for side in [-1.0f32, 1.0] {
                m.glowing().cube(p + v(side * 0.36, 1.45, 0.0), v(0.06, 0.45, 0.75), [CYAN, LIME][(i + k) % 2]).lit();
                m.cube(p + v(side * 0.38, 1.44, 0.12), v(0.05, 0.1, 0.4), DARK);
                // The handle, and the hose down to the ground and back.
                m.cube(p + v(side * 0.42, 0.95, 0.35), v(0.1, 0.34, 0.12), DARK);
                let hose = [v(0.42, 1.1, 0.35), v(0.6, 0.3, 0.45), v(0.6, 0.12, 0.2), v(0.45, 0.7, -0.35), v(0.4, 1.7, -0.45)];
                for w in hose.windows(2) {
                    let on = |q: Vec3| p + v(q.x * side, q.y, q.z);
                    m.rod(on(w[0]), on(w[1]), 0.035, 4, DARK);
                }
            }
        }
    }
    // Its name on the side towards the ring, and on the one towards the street.
    for (place, turn) in [(c + v(-9.6, CANOPY + 0.52, 0.0), -FRAC_PI_2), (c + v(0.0, CANOPY + 0.52, 8.6), 0.0)] {
        let mut name = Shape::new();
        signs::board(&mut name, Vec3::ZERO, (11.0, 1.7), Corner::Round(0.4), (0.12, 0.1), AMBER, 0x2A2148);
        neon(&mut name, Face::Block, "LONG DRIVE GAS", v(0.0, 0.0, 0.06), 1.25, 10.0, CYAN);
        m.add(&name, Transform::from_translation(place).with_rotation(Quat::from_rotation_y(turn)));
    }
    // The shop, with its front to the pumps.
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
    // What one pays, on a post. Nobody has ever seen the last one come down.
    let it = meet::PRICES;
    for x in [-0.9, 0.9] {
        m.rod(v(it.x + x, 0.0, -it.s), v(it.x + x, 4.6, -it.s), 0.14, 7, STEEL);
    }
    for turn in [0.0, PI] {
        let mut board = Shape::new();
        signs::board(&mut board, v(0.0, 6.7, 0.25), (4.4, 5.0), Corner::Round(0.4), (0.25, 0.14), 0xD9902E, 0x2A2148);
        neon(&mut board, Face::Block, "LONG DRIVE", v(0.0, 8.35, 0.3), 0.85, 3.7, CYAN);
        for (i, (name, price)) in [("PAR", "3.99"), ("BIRDIE", "4.59"), ("EAGLE", "9.99")].into_iter().enumerate() {
            let y = 7.3 - i as f32 * 0.98;
            neon(&mut board, Face::Tube, name, v(-0.9, y, 0.3), 0.6, 1.9, WARM);
            neon(&mut board, Face::Block, price, v(1.05, y, 0.3), 0.74, 1.7, [LIME, AMBER, VIOLET][i]);
        }
        m.add(&board, stand(it.x, 0.0, it.s, turn));
    }
}

/// Parked with its hatch open towards the lot, and a slice on top that no car could finish.
fn pizza_truck(m: &mut Shape) {
    let (long, deep) = (meet::TRUCK.half_length, meet::TRUCK.half_length.min(meet::TRUCK.half_width).min(1.3));
    let (paint, band) = (0x2F9E8C, CREAM);
    let long = long.max(meet::TRUCK.half_width);
    m.cube(v(-0.75, 1.75, 0.0), v(long * 2.0 - 1.6, 2.5, deep * 2.0), paint);
    m.cube(v(-0.75, 0.85, 0.0), v(long * 2.0 - 1.56, 0.3, deep * 2.0 + 0.04), band);
    m.cube(v(long - 0.85, 1.15, 0.0), v(1.6, 1.3, deep * 1.9), paint);
    m.surface(Surface::Glass).cube(v(long - 1.05, 2.15, 0.0), v(1.15, 0.75, deep * 1.8), GLASS).lit();
    m.cube(v(long - 1.1, 2.6, 0.0), v(1.3, 0.14, deep * 1.9), paint);
    m.glowing().cube(v(long - 0.03, 0.95, deep * 0.62), v(0.06, 0.24, 0.34), 0xFFF3CF).cube(v(long - 0.03, 0.95, -deep * 0.62), v(0.06, 0.24, 0.34), 0xFFF3CF).lit();
    for x in [-2.2, 2.35] {
        for side in [-1.0, 1.0] {
            let mut tire = Shape::new();
            tire.wheel(Vec3::ZERO, 0.44, 0.26, CHROME);
            m.add(&tire, Transform::from_xyz(x, 0.44, side * (deep - 0.12)).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
        }
    }
    // The hatch with the light behind it, the oven, and a counter.
    let z = deep + 0.01;
    m.glowing().cube(v(-0.9, 2.05, z), v(4.2, 1.2, 0.05), 0xFFE2A0);
    m.cube(v(0.35, 1.85, z + 0.03), v(0.9, 0.5, 0.04), AMBER).lit();
    m.lathe(v(-1.6, 1.45, z - 0.1), &[(0.3, 0.0), (0.3, 0.75), (0.0, 0.8)], 9, |_| 0x8C5F86);
    m.cube(v(-0.9, 1.4, z + 0.28), v(4.5, 0.08, 0.6), CHROME);
    for x in [-2.6, -0.4] {
        m.lathe(v(x, 1.44, z + 0.3), &[(0.26, 0.0), (0.28, 0.04), (0.0, 0.05)], 12, |_| 0xF0B050);
    }
    let mut roof = Shape::new();
    awning(&mut roof, (-3.2, 1.4), 3.1, (TEAL, CREAM));
    m.add(&roof, Transform::from_xyz(0.0, 0.0, deep - 0.05));
    neon(m, Face::Fat, "Hook & Slice", v(-0.75, 0.86, z + 0.02), 0.36, 4.6, 0x7A3FA0);
    // The slice, held up by its crust. Both sides are worth looking at.
    let (y, wide) = (3.2, 1.9);
    for face in [0.0, PI] {
        let mut slice = Shape::new();
        let p = |x: f32, y: f32| v(x, y, 0.22);
        slice.glowing();
        slice.tri(p(0.0, 0.0), p(wide, 3.0), p(-wide, 3.0), 0xFFCB5C);
        for (x, y, r) in [(0.0, 1.15, 0.32), (-0.75, 2.2, 0.38), (0.7, 2.35, 0.36), (0.0, 2.65, 0.22)] {
            signs::disk(&mut slice, v(x, y, 0.24), r, 0xC96A3E);
        }
        for (x, y) in [(0.35, 1.75), (-0.3, 1.7), (-1.2, 2.75), (1.25, 2.8)] {
            signs::disk(&mut slice, v(x, y, 0.25), 0.11, LIME);
        }
        slice.lit();
        m.add(&slice, Transform::from_xyz(-0.75, y, 0.0).with_rotation(Quat::from_rotation_y(face)));
    }
    for side in [-1.0f32, 1.0] {
        let (a, b) = (v(-0.75, y, 0.22), v(-0.75 + side * wide, y + 3.0, 0.22));
        let (c, d) = (b - Vec3::Z * 0.44, a - Vec3::Z * 0.44);
        if side > 0.0 { m.quad(a, d, c, b, 0xDD9A44) } else { m.quad(a, b, c, d, 0xDD9A44) };
    }
    m.rod(v(-0.75 - wide - 0.1, y + 3.05, 0.0), v(-0.75 + wide + 0.1, y + 3.05, 0.0), 0.34, 10, 0xB8743C);
    m.rod(v(-0.75, 2.9, 0.0), v(-0.75, y + 0.2, 0.0), 0.1, 6, STEEL);
}

/// Records, two walls of loudspeakers and lights on a beam. What is played is the music of the place.
fn booth(m: &mut Shape) {
    let (w, d) = (meet::BOOTH.half_width, meet::BOOTH.half_length);
    m.cube(v(0.0, 0.2, 0.0), v(w * 2.0, 0.4, d * 2.0), 0x3A2F62);
    m.glowing().cube(v(0.0, 0.33, d + 0.01), v(w * 2.0 - 0.1, 0.06, 0.03), CYAN).lit();
    // The table, with its name across the front.
    m.cube(v(0.0, 0.95, 0.7), v(3.5, 1.1, 0.8), 0x2A2148);
    m.cube(v(0.0, 1.53, 0.7), v(3.7, 0.08, 1.0), CHROME);
    neon(m, Face::Block, "DJ MULLIGAN", v(0.0, 1.0, 1.13), 0.55, 3.2, LIME);
    for x in [-0.95, 0.95] {
        m.lathe(v(x, 1.57, 0.7), &[(0.36, 0.0), (0.36, 0.05), (0.13, 0.055), (0.0, 0.055)], 16, |i| if i < 2 { DARK } else { AMBER });
    }
    m.glowing();
    for i in 0..5 {
        m.cube(v(-0.32 + i as f32 * 0.16, 1.6, 0.72), v(0.08, 0.06, 0.3), [LIME, CYAN, AMBER, VIOLET, LIME][i]);
    }
    m.lit();
    for side in [-1.0f32, 1.0] {
        for (y, r) in [(0.95, 0.42), (2.0, 0.42)] {
            let c = v(side * (w - 0.75), y, 0.3);
            m.cube(c, v(1.35, 1.0, 1.1), 0x352C58);
            m.cube(c + Vec3::Z * 0.56, v(1.22, 0.88, 0.04), 0x221B3E);
            m.ring(c + Vec3::Z * 0.6, r, 0.06, CHROME);
            signs::disk(m, c + Vec3::Z * 0.6, r * 0.72, 0x51487A);
            signs::disk(m, c + Vec3::Z * 0.62, r * 0.28, AMBER);
        }
        m.rod(v(side * (w - 0.1), 0.4, -0.5), v(side * (w - 0.1), 3.9, -0.5), 0.08, 6, STEEL);
    }
    for y in [3.5, 3.9] {
        m.rod(v(-w + 0.1, y, -0.5), v(w - 0.1, y, -0.5), 0.06, 5, STEEL);
    }
    for i in 0..14 {
        let x = |i: usize| -w + 0.1 + i as f32 * (w * 2.0 - 0.2) / 14.0;
        let (a, b) = if i % 2 == 0 { (3.5, 3.9) } else { (3.9, 3.5) };
        m.rod(v(x(i), a, -0.5), v(x(i + 1), b, -0.5), 0.03, 4, STEEL);
    }
    for (i, x) in [-2.9f32, -1.45, 0.0, 1.45, 2.9].into_iter().enumerate() {
        let color = [VIOLET, CYAN, LIME, AMBER, VIOLET][i];
        m.rod(v(x, 3.42, -0.5), v(x, 3.1, -0.28), 0.2, 9, DARK);
        m.glowing().sphere(v(x, 3.08, -0.26), Vec3::splat(0.19), (5, 9), |_, _| color).lit();
    }
}
