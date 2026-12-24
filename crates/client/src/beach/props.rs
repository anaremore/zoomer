//! What stands along the boulevard: palms, hotels, stalls, parasols and lifeguards.

use super::{shore::{SIDEWALK, cove, deck, height, water}, *};
use crate::{
    crowd::{Holds, Seat, Way},
    people::Character,
    place::{hang, lamp_post, palm, table},
    scene::{DARK, GLASS},
};
use crate::lettering::letters_in;
use sim::{COURSE_LENGTH, COVE, COVE_END, HALF_ROAD};

/// The busy part of town. Beyond it there is only what one sees from here.
const BUSY: (f32, f32) = (-420.0, 3420.0);
const PASTEL: [Rgb; 8] = [0xFFE3B8, 0xBFEBDD, 0xF9C9A4, 0xCFE3F7, 0xFFF3DC, 0xDCD0F0, 0xFBE08E, 0xB9E0C0];

pub fn build(plot: &mut Plot) {
    palms(plot);
    hotels(plot);
    promenade(plot);
    beach(plot);
    overhead(plot);
}

/// Whether there is room for something on the promenade.
fn on_deck(s: f32) -> bool {
    deck(s) > 6.9 && (s - COURSE_LENGTH).abs() > 45.0 && !(COVE - 95.0..COVE + 30.0).contains(&s)
}

fn palms(plot: &mut Plot) {
    // A few to choose from. They stand in rows, which gives a strong sense of speed.
    let some: Vec<Shape> = (0..6)
        .map(|i| {
            let mut m = Shape::new();
            palm(&mut m, 1.0 + rand(i, 1) * 0.25, i);
            m
        })
        .collect();
    let mut s = BUSY.0;
    let mut i = 0;
    while s < BUSY.1 {
        let it = &some[(rand(i, 2) * 6.0) as usize % 6];
        plot.put_scaled(it, Side::Town, 3.4, SIDEWALK, s, rand(i, 3) * TAU, 1.0 + rand(i, 4) * 0.3);
        if deck(s) > 6.9 && (s - COURSE_LENGTH).abs() > 12.0 {
            plot.put_scaled(it, Side::Sea, 6.0, 0.0, s + 11.0, rand(i, 5) * TAU, 1.0 + rand(i, 6) * 0.25);
        }
        if i % 3 == 0 {
            plot.put_scaled(it, Side::Town, 9.4, SIDEWALK, s + 12.0, rand(i, 7) * TAU, 0.75);
        }
        s += 24.0;
        i += 1;
    }
}

/// A seaside hotel: rounded ledges, ribbon windows and its name on the roof. The front is
/// z = 0, and it goes back from there.
pub fn hotel(m: &mut Shape, (name, face): (&str, Face), (wide, deep, floors): (f32, f32, i32), seed: i32) {
    let r = |n: i32| rand(seed * 17, n);
    let (wall, trim) = (any(&PASTEL, r(1)), any(&BRIGHT, r(2)));
    let half = wide / 2.0;
    let ground = 4.2;
    let high = ground + floors as f32 * 3.3;
    let slab = |m: &mut Shape, y: (f32, f32), w: f32, z: (f32, f32), color: Rgb| {
        m.block(y, (w, z.0, z.1), (w, z.0, z.1), color);
    };
    slab(m, (0.0, ground), half - 0.4, (-deep, -0.8), CREAM);
    // Shop windows, under an awning in one house out of three.
    let ways = seed.rem_euclid(3);
    let bays = (wide / 4.2) as i32;
    for i in 0..bays {
        let x = -half + (i as f32 + 0.5) * wide / bays as f32;
        let glass = wide / bays as f32 - 0.84;
        m.cube(v(x, 1.6, -0.76), v(glass, 2.5, 0.1), 0x3D7F94);
        // Frames, and in one of them the way in. In the others is what they sell.
        for side in [-1.0, 1.0] {
            m.cube(v(x + side * glass / 2.0, 1.6, -0.70), v(0.16, 2.66, 0.2), WHITE);
        }
        m.cube(v(x, 0.42, -0.70), v(glass - 0.16, 0.3, 0.16), trim);
        if i == bays / 2 {
            for side in [-1.0, 1.0] {
                m.cube(v(x + side * 0.52, 1.72, -0.68), v(0.96, 2.2, 0.14), WHITE);
                m.cube(v(x + side * 0.52, 1.76, -0.64), v(0.70, 1.8, 0.14), 0xBFE3E6);
                m.cube(v(x + side * 0.12, 1.5, -0.55), v(0.05, 0.6, 0.06), trim);
            }
        } else {
            m.cube(v(x, 1.7, -0.665), v(0.1, 2.3, 0.1), WHITE);
            for k in 0..3 {
                let tall = 0.5 + r(50 + i * 3 + k) * 0.8;
                m.cube(v(x + (k as f32 - 0.8) * glass * 0.29, 0.57 + tall / 2.0, -0.71), v(0.5, tall, 0.08), any(&BRIGHT, r(80 + i * 3 + k)));
            }
        }
        for k in 0..if ways == 0 { 4 } else { 0 } {
            let w = (wide / bays as f32 - 0.5) / 4.0;
            let x = x + (k as f32 - 1.5) * w;
            let color = if k % 2 == 0 { trim } else { WHITE };
            m.quad(v(x - w / 2.0, 2.9, 0.9), v(x + w / 2.0, 2.9, 0.9), v(x + w / 2.0, 3.7, -0.8), v(x - w / 2.0, 3.7, -0.8), color);
            m.quad(v(x - w / 2.0, 2.6, 0.9), v(x + w / 2.0, 2.6, 0.9), v(x + w / 2.0, 2.9, 0.9), v(x - w / 2.0, 2.9, 0.9), color);
        }
    }
    match ways {
        1 => front::shops(m, wide, seed / 3),
        2 => front::terrace(m, wide, bays, trim, seed),
        _ => {}
    }
    slab(m, (ground, high), half, (-deep, -0.6), wall);
    slab(m, (ground - 0.15, ground + 0.15), half + 0.25, (-deep - 0.1, 0.0), WHITE);
    let tower = if r(3) > 0.5 { 0.0 } else { (half - 3.0) * (r(4) - 0.5).signum() };
    for f in 0..floors {
        let y = ground + f as f32 * 3.3;
        for part in [-1.0, 1.0] {
            // On both sides of the tower.
            let (a, b) = if part < 0.0 { (-half + 0.5, tower - 1.7) } else { (tower + 1.7, half - 0.5) };
            if b - a < 1.5 {
                continue;
            }
            m.cube(v((a + b) / 2.0, y + 1.75, -0.58), v(b - a, 1.5, 0.12), 0x4E93A8);
            for k in 1..((b - a) / 2.6) as i32 {
                m.cube(v(a + k as f32 * 2.6, y + 1.75, -0.52), v(0.16, 1.46, 0.12), WHITE);
            }
            // A ledge that keeps the sun out, or a balcony.
            if r(5) > 0.45 {
                m.cube(v((a + b) / 2.0, y + 2.75, -0.2), v(b - a + 0.6, 0.16, 0.9), WHITE);
            } else {
                m.cube(v((a + b) / 2.0, y + 0.55, 0.0), v(b - a, 0.8, 0.12), trim);
                m.cube(v((a + b) / 2.0, y + 0.1, -0.3), v(b - a + 0.04, 0.14, 0.8), WHITE);
            }
        }
    }
    // Whoever comes along the road looks at this side for longer than at the front.
    let (x, middle) = (-half, (-deep - 0.6) / 2.0);
    let painted = seed.rem_euclid(4) == 1;
    if painted {
        front::mural(m, x, (middle, deep - 1.6), (ground + 0.5, high - 0.4), seed);
    }
    for f in 0..if painted { 0 } else { floors } {
        let y = ground + f as f32 * 3.3;
        m.cube(v(x - 0.10, y + 0.38, middle), v(0.3, 0.18, deep - 0.8), WHITE);
        for k in [-1.0, 1.0] {
            let z = middle + k * deep * 0.24;
            m.cube(v(x - 0.03, y + 1.75, z), v(0.14, 1.64, 2.7), WHITE);
            m.cube(v(x - 0.08, y + 1.75, z), v(0.14, 1.4, 2.4), 0x4E93A8);
            m.cube(v(x - 0.13, y + 1.75, z), v(0.10, 1.36, 0.12), WHITE);
            m.cube(v(x - 0.30, y + 2.72, z), v(0.62, 0.12, 3.0), trim);
        }
    }
    if !painted {
        m.cube(v(x - 0.10, (ground + high) / 2.0 + 0.2, middle), v(0.4, high - ground - 0.4, 1.1), trim);
    }
    m.cube(v(-half + 0.34, 2.0, middle), v(0.16, 2.5, 5.0), trim);
    // What every roof has.
    for (k, z) in [(0.55, -5.0), (-0.45, -8.5)] {
        m.cube(v(half * k, high + 1.3, z), v(2.6, 1.2, 1.8), 0xD6DCE0);
        m.cube(v(half * k, high + 1.3, z + 0.93), v(1.9, 0.7, 0.08), DARK);
    }
    // The tower, with fins that run up past the roof.
    m.cube(v(tower, (ground + high) / 2.0 + 1.4, -1.0), v(2.9, high - ground + 2.8, 1.6), WHITE);
    for x in [-0.8, 0.0, 0.8] {
        m.cube(v(tower + x, (ground + high) / 2.0 + 2.0, -0.1), v(0.26, high - ground + 4.0, 0.5), trim);
    }
    slab(m, (high, high + 0.7), half + 0.1, (-deep - 0.1, -0.5), WHITE);
    let across = (wide * 0.8).min(name.len() as f32 * 1.35);
    let side = if tower.abs() < 1.0 { 0.0 } else { -tower.signum() * 1.6 };
    let y = if tower.abs() < 1.0 { high + 5.5 } else { high + 2.6 };
    // Letters on rails, with three lines that run out to the side, as every hotel of that age has them.
    signs::shaded(m, face, name, v(side, y, 0.1), 2.3, across, (INK_BLUE, trim));
    let below = if face == Face::Script { 1.3 } else { 1.12 };
    for (k, long) in [1.0, 0.86, 0.7].into_iter().enumerate() {
        m.cube(v(side, y - below - k as f32 * 0.2, 0.02), v(across * long, 0.09, 0.1), if k == 1 { WHITE } else { trim });
    }
    if let Some(which) = on_the_roof(name) {
        let mut it = Shape::new();
        front::landmark(&mut it, which);
        // On the corner where the name is not, turned towards whoever is coming.
        let x = if tower.abs() < 1.0 || tower > 0.0 { half - 3.2 } else { 3.2 - half };
        let x = if tower.abs() < 1.0 { -x } else { x - tower.signum() * 3.4 };
        m.add(&it, Transform::from_xyz(x, high + 0.7, -3.2).with_rotation(Quat::from_rotation_y(-0.75)).with_scale(Vec3::splat(1.4)));
    }
    for k in [-0.4, 0.4] {
        m.cube(v(side + across * k, (high + y) / 2.0, -0.1), v(0.14, y - high, 0.14), DARK);
    }
}

/// Some have ordered something for the roof that goes with their name.
fn on_the_roof(name: &str) -> Option<usize> {
    Some(match name {
        "The Flamingolf" => 0,
        "HOTEL BOGEY" => 1,
        "THE NINETEENTH" => 2,
        "The Sunburn Inn" => 3,
        "SHORE THING" => 4,
        "Motel 18" => 5,
        _ => return None,
    })
}

fn hotels(plot: &mut Plot) {
    const NAMES: [(&str, Face); 14] = [
        ("The Flamingolf", Face::Script), ("HOTEL BOGEY", Face::Cinema), ("SEA BREEZE", Face::Deco), ("The Sand Trap", Face::Script),
        ("OCEAN VIEW-ISH", Face::Cinema), ("THE LAZY PELICAN", Face::Deco), ("Motel 18", Face::Script), ("TIDE & SEEK", Face::Deco),
        ("HOTEL MULLIGAN", Face::Cinema), ("The Sunburn Inn", Face::Script), ("PALM READERS", Face::Deco), ("THE NINETEENTH", Face::Cinema),
        ("Casa Caddie", Face::Script), ("SHORE THING", Face::Deco),
    ];
    let mut s = BUSY.0;
    let mut i = 0;
    while s < BUSY.1 {
        let r = |n: i32| rand(i * 5 + 3, n);
        let wide = 17.0 + (r(1) * 5.0).floor() * 2.5;
        let floors = 2 + (r(2) * r(2) * 6.0) as i32 + i32::from(i % 5 == 2) * 2;
        let mut m = Shape::new();
        hotel(&mut m, NAMES[(i * 5) as usize % NAMES.len()], (wide, 14.0, floors), i);
        // On the inside of a bend they need more room to stand side by side.
        let middle = s + wide / 2.0;
        let squeeze = 1.0 + ROAD.curvature(middle).min(0.0) * -40.0;
        plot.face(&m, Side::Town, 14.5, SIDEWALK, s + wide * squeeze / 2.0);
        s += (wide + 5.0 + r(3) * 7.0) * squeeze;
        i += 1;
    }
    // Taller ones a few streets back, plain and pale.
    for i in 0..58 {
        let r = |n: i32| rand(i * 3 + 700, n);
        let s = BUSY.0 - 100.0 + i as f32 * 70.0 + r(1) * 25.0;
        if ROAD.curvature(s) < -1.0 / 300.0 {
            continue;
        }
        let (w, h) = (16.0 + r(2) * 14.0, 22.0 + r(3) * r(3) * 46.0);
        let mut m = Shape::new();
        m.block((0.0, h), (w / 2.0, -14.0, 0.0), (w / 2.0, -14.0, 0.0), any(&PASTEL, r(4)));
        m.block((h, h + 1.0), (w / 2.0 + 0.4, -14.4, 0.4), (w / 2.0 + 0.4, -14.4, 0.4), WHITE);
        for f in 0..(h / 4.4) as i32 {
            m.cube(v(0.0, 3.0 + f as f32 * 4.4, 0.02), v(w - 2.0, 1.8, 0.2), 0x8FBFCF);
        }
        plot.face(&m, Side::Town, 52.0 + r(5) * 55.0, 0.2, s);
    }
}

/// The picture of what a stall has.
fn sells(name: &str) -> Icon {
    match name {
        "Ice Cold" | "Smoothies" | "Lemonade" => Icon::Soda,
        "Surf Hire" => Icon::Wave,
        "Corn Dogs" => Icon::Leg,
        "Sun Hats" | "Big Shades" => Icon::Sun,
        "Tacos" => Icon::Taco,
        "Sand Castles" => Icon::Shovel,
        "Candy" => Icon::Cone,
        "Hook a Duck" => Icon::Fish,
        "Postcards" => Icon::Palm,
        _ => Icon::Ticket,
    }
}

/// A wooden stall with a striped awning. The front is +z.
pub fn stall(m: &mut Shape, name: &str, color: Rgb, seed: i32) {
    let r = |n: i32| rand(seed * 11, n);
    m.cube(v(0.0, 0.5, 0.75), v(3.4, 1.0, 0.7), WHITE);
    for i in 0..7 {
        m.cube(v(-1.5 + i as f32 * 0.5, 0.5, 1.11), v(0.22, 0.86, 0.03), color);
    }
    m.cube(v(0.0, 1.04, 0.8), v(3.6, 0.08, 0.95), TIMBER);
    m.cube(v(0.0, 1.5, -0.95), v(3.4, 3.0, 0.12), CREAM);
    for x in [-1.65, 1.65] {
        m.cube(v(x, 1.4, 1.0), v(0.1, 2.8, 0.1), WHITE);
        m.cube(v(x, 1.3, -0.1), v(0.08, 2.4, 1.7), CREAM);
    }
    for i in 0..8 {
        let (a, b) = (-1.9 + i as f32 * 0.475, -1.9 + (i + 1) as f32 * 0.475);
        let c = if i % 2 == 0 { color } else { WHITE };
        let (low, high) = (v(0.0, 2.45, 1.75), v(0.0, 3.05, -1.05));
        m.quad(low + Vec3::X * a, low + Vec3::X * b, high + Vec3::X * b, high + Vec3::X * a, c);
        m.quad(high + Vec3::X * a, high + Vec3::X * b, low + Vec3::X * b, low + Vec3::X * a, c);
        let drop = Vec3::Y * 0.3;
        m.quad(low + Vec3::X * a - drop, low + Vec3::X * b - drop, low + Vec3::X * b, low + Vec3::X * a, c);
    }
    // Planks on the walls, and what is on the menu painted on both sides.
    for x in [-1.0, 1.0] {
        for y in [0.45, 0.85, 2.3] {
            m.cube(v(x * 1.70, y, -0.1), v(0.05, 0.10, 1.7), TIMBER);
        }
        m.cube(v(x * 1.71, 1.58, -0.1), v(0.06, 1.1, 1.46), WHITE);
        m.cube(v(x * 1.73, 1.58, -0.1), v(0.06, 0.96, 1.32), color);
        let mut sign = Shape::new();
        signs::write(&mut sign, Face::Fat, name, v(0.0, 0.0, 0.0), 0.36, 1.18, WHITE);
        signs::icon(&mut sign, sells(name), v(0.0, 0.28, 0.0), 0.36, (WHITE, LEMON));
        sign.cube(v(0.0, -0.22, 0.0), v(0.9, 0.05, 0.02), LEMON);
        sign.cube(v(0.0, -0.34, 0.0), v(0.6, 0.05, 0.02), LEMON);
        m.add(&sign, Transform::from_xyz(x * 1.775, 1.58, -0.1).with_rotation(Quat::from_rotation_y(x * PI / 2.0)));
    }
    for i in 0..5 {
        let c = if i % 2 == 0 { color } else { WHITE };
        m.cube(v(-1.34 + i as f32 * 0.67, 1.45, -1.03), v(0.67, 2.6, 0.08), c);
    }
    m.cube(v(-0.95, 0.42, -1.38), v(0.8, 0.84, 0.6), TIMBER);
    m.cube(v(-0.95, 0.42, -1.38), v(0.9, 0.12, 0.7), WHITE);
    // Bulbs along the edge of the roof.
    m.glowing();
    for i in 0..7 {
        m.sphere(v(-1.8 + i as f32 * 0.6, 2.10, 1.79), Vec3::splat(0.075), (4, 6), |_, _| LEMON);
    }
    m.lit();
    let c = v(0.0, 3.5, 0.26);
    signs::board(m, c, (3.8, 1.0), Corner::Round(0.3), (0.12, 0.09), WHITE, INK_BLUE);
    signs::rim(m, c + Vec3::Z * 0.015, (3.8, 1.0), Corner::Round(0.3), 0.15, 0.03, color);
    signs::icon(m, sells(name), c + v(-1.36, 0.0, 0.02), 0.66, (color, WHITE));
    signs::write(m, Face::Fat, name, c + v(0.36, 0.0, 0.02), 0.84, 2.5, LEMON);
    // Whatever they sell.
    for i in 0..9 {
        let at = v(-1.4 + i as f32 * 0.35, 1.2, 0.75 + (r(i) - 0.5) * 0.4);
        m.blob(at, v(0.12, 0.13 + r(i + 20) * 0.1, 0.12), 0.0, i, any(&BRIGHT, r(i + 9)));
    }
}

/// Boards for hire, standing in a rack. They face +z.
fn board_rack(m: &mut Shape, seed: i32) {
    for y in [0.5, 1.3] {
        m.rod(v(-1.9, y, -0.25), v(1.9, y, -0.25), 0.05, 5, TIMBER);
    }
    for x in [-1.9, 1.9] {
        m.rod(v(x, 0.0, -0.4), v(x, 1.6, -0.2), 0.07, 5, TIMBER);
    }
    for i in 0..6 {
        let mut it = Shape::new();
        let (a, b) = (any(&BRIGHT, rand(seed + i, 71)), any(&[WHITE, CREAM, LEMON], rand(seed + i, 72)));
        crate::cargo::surfboard(&mut it, v(0.25, 0.035, 1.15 + rand(seed + i, 73) * 0.25), a, b);
        let stand = Quat::from_rotation_x(PI / 2.0 - 0.14);
        m.add(&it, Transform::from_xyz(-1.5 + i as f32 * 0.6, 1.25, 0.0).with_rotation(stand));
    }
}

fn promenade(plot: &mut Plot) {
    const STALLS: [&str; 10] = [
        "Ice Cold", "Surf Hire", "Corn Dogs", "Lemonade", "Sun Hats", "Postcards", "Tacos", "Big Shades", "Sand Castles", "Smoothies",
    ];
    let mut lamp = Shape::new();
    lamp_post(&mut lamp);
    let mut i = 0;
    let mut s = BUSY.0 + 6.0;
    while s < BUSY.1 {
        if on_deck(s) {
            match i % 5 {
                0 | 3 => {
                    let mut m = Shape::new();
                    stall(&mut m, STALLS[(i / 2) as usize % STALLS.len()], any(&BRIGHT, rand(i, 51)), i);
                    plot.face(&m, Side::Sea, 4.0, 0.06, s);
                }
                1 => {
                    for k in 0..3 {
                        let mut m = Shape::new();
                        table(&mut m, any(&BRIGHT, rand(i + k, 52)));
                        plot.put(&m, Side::Sea, 3.0 + (k % 2) as f32 * 1.2, 0.06, s - 4.0 + k as f32 * 3.6, rand(i + k, 53) * TAU);
                    }
                }
                2 => {
                    let mut m = Shape::new();
                    board_rack(&mut m, i * 7);
                    plot.face(&m, Side::Sea, 4.0, 0.06, s);
                }
                _ => {
                    // A bench with a view of the sea.
                    let mut m = Shape::new();
                    m.cube(v(0.0, 0.48, 0.0), v(2.2, 0.08, 0.5), AQUA);
                    m.cube(v(0.0, 0.85, 0.24), v(2.2, 0.4, 0.07), AQUA);
                    for x in [-0.9, 0.9] {
                        m.cube(v(x, 0.24, 0.0), v(0.1, 0.48, 0.5), DARK);
                    }
                    plot.put(&m, Side::Sea, 4.6, 0.06, s, -PI / 2.0);
                }
            }
        }
        // Never a stretch with nothing on it.
        for (k, on) in [5.0, 13.2].into_iter().enumerate() {
            if on_deck(s + on) && (k == 0 || i % 2 == 0) {
                let mut m = Shape::new();
                front::gap(&mut m, (i * 2 + k as i32) as usize, i * 3 + k as i32);
                plot.face(&m, Side::Sea, 4.4, 0.06, s + on);
            }
        }
        if deck(s + 9.0) > 6.9 {
            plot.put(&lamp, Side::Sea, 1.2, 0.06, s + 9.0, 0.0);
        }
        plot.put(&lamp, Side::Town, 1.2, SIDEWALK, s + 9.0, 0.0);
        s += 17.5;
        i += 1;
    }
}

/// People, all of whom have come to watch the golf, from the promenade, the sidewalk or their towel.
pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 6] = [Way::Wave, Way::Dance, Way::Any, Way::Wave, Way::Film, Way::Dance];
    // One list for every piece of the road.
    let mut all: Vec<Vec<Seat>> = (0..((TO - FROM) / PIECE) as usize).map(|_| Vec::new()).collect();
    let mut put = |s: f32, it: Seat| all[((s - FROM) / PIECE) as usize].push(it);
    // They look at the road, and a little towards whoever is coming.
    let there = |side: Side, out: f32, y: f32, s: f32, turn: f32| {
        let turn = (PI / 2.0 + turn) * if side == Side::Sea { 1.0 } else { -1.0 };
        beyond(side, out, y, s) * Transform::from_rotation(Quat::from_rotation_y(turn))
    };
    let holds = |k: i32| match (rand(k, 57) * 8.0) as i32 {
        0 | 1 => Holds::Cup,
        2 => Holds::Fan,
        _ => Holds::Nothing,
    };
    for i in 0..44 {
        let who = Character::random(i as u32 * 41 + 11);
        let s = -150.0 + (i / 2) as f32 * 148.0 + (i % 2) as f32 * 1.4 + rand(i / 2, 55) * 60.0;
        let (side, y) = if i % 4 < 2 && deck(s) > 6.9 { (Side::Sea, 0.06) } else { (Side::Town, SIDEWALK) };
        let way = WAYS[(i / 2 + i % 2 * 3) as usize % 6];
        put(s, Seat::new(who, there(side, 1.5 + rand(i, 56) * 0.6, y, s, 0.4), way).with(holds(i)));
    }
    // More at the start, at the hole, and dancing where the boardwalk leaves the road.
    for (n, (side, from, count)) in [
        (Side::Town, sim::GRID - 12.0, 11), (Side::Sea, sim::GRID - 12.0, 11), (Side::Town, COURSE_LENGTH - 24.0, 11), (Side::Sea, COURSE_LENGTH - 24.0, 11),
        (Side::Town, COVE - 62.0, 12),
    ].into_iter().enumerate() {
        for i in 0..count {
            let k = (n as i32 + 1) * 100 + i;
            let row = (i % 3 == 1) as i32 as f32;
            let s = from + i as f32 * 1.05 + rand(k, 58) * 0.3;
            let way = if n == 4 { [Way::Dance, Way::Dance, Way::Dance, Way::Wave][i as usize % 4] } else { WAYS[(i + n as i32) as usize % 6] };
            let y = if side == Side::Sea { 0.06 } else { SIDEWALK };
            put(s, Seat::new(Character::random(k as u32 * 29), there(side, 1.4 + row * 0.95 + rand(k, 59) * 0.3, y, s, 0.3 * rand(k, 60)), way).with(holds(k)));
        }
    }
    // On the towels nearest to the road, feet first.
    let mut last = f32::MIN;
    for camp in (0..CAMPS).filter_map(Camp::new) {
        if camp.out > deck(camp.s) + 13.0 || !camp.towels || !(-210.0..COURSE_LENGTH + 40.0).contains(&camp.s) || camp.s < last + 45.0 {
            continue;
        }
        last = camp.s;
        for k in 0..camp.count {
            let on = camp.place() * Transform::from_xyz(1.0, 0.09, camp.row(k)).with_rotation(Quat::from_rotation_y(PI / 2.0));
            let way = if rand(camp.seed + k, 61) < 0.85 { Way::Lie } else { continue };
            put(camp.s, Seat::new(Character::random((camp.seed + k) as u32 * 17 + 3), on, way));
        }
    }
    all.retain(|it| !it.is_empty());
    all
}

/// A big parasol stuck in the sand, tilted against the sun.
pub fn parasol(m: &mut Shape, color: Rgb) {
    const SIDES: i32 = 10;
    m.rod(v(0.0, -0.5, 0.0), v(0.0, 2.35, 0.0), 0.035, 5, WHITE);
    for i in 0..SIDES {
        let p = |i: i32, r: f32, y: f32| {
            let a = i as f32 / SIDES as f32 * TAU;
            v(a.cos() * r, y, -a.sin() * r)
        };
        let c = if i % 2 == 0 { color } else { WHITE };
        let (a, b, d, e, top) = (p(i, 1.7, 1.75), p(i + 1, 1.7, 1.75), p(i + 1, 1.0, 2.25), p(i, 1.0, 2.25), v(0.0, 2.5, 0.0));
        m.quad(a, b, d, e, c).tri(e, d, top, c);
        m.quad(e, d, b, a, c).tri(top, d, e, c);
    }
}

/// A hut on stilts with a ramp. It looks out to sea, which is +x.
fn lifeguard(m: &mut Shape, color: Rgb) {
    for (x, z) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] {
        m.rod(v(x * 1.25, -1.0, z * 1.25), v(x, 2.0, z), 0.1, 6, WHITE);
    }
    m.cube(v(0.3, 2.05, 0.0), v(3.9, 0.16, 3.2), TIMBER);
    m.cube(v(-0.3, 3.2, 0.0), v(2.2, 2.2, 2.4), color);
    m.cube(v(0.85, 3.45, 0.0), v(0.1, 1.0, 1.7), GLASS);
    for z in [-1.24, 1.24] {
        m.cube(v(-0.2, 3.45, z), v(1.2, 0.9, 0.06), GLASS);
    }
    m.block_at(0.1, (4.3, 4.75), (1.7, -1.7, 1.7), (0.9, -0.7, 0.7), WHITE);
    for z in [-1.5, 1.5] {
        m.rod(v(1.0, 2.9, z), v(2.2, 2.9, z), 0.04, 4, WHITE);
        m.rod(v(2.2, 2.1, z), v(2.2, 2.9, z), 0.04, 4, WHITE);
    }
    m.rod(v(2.2, 2.9, -1.5), v(2.2, 2.9, 1.5), 0.04, 4, WHITE);
    // The ramp goes down towards the road.
    m.quad(v(-1.5, 2.1, 0.6), v(-5.2, -0.1, 0.6), v(-5.2, -0.1, -0.6), v(-1.5, 2.1, -0.6), TIMBER);
    m.quad(v(-1.5, 2.1, -0.6), v(-5.2, -0.1, -0.6), v(-5.2, -0.1, 0.6), v(-1.5, 2.1, 0.6), TIMBER);
    m.rod(v(-1.2, 4.4, 1.1), v(-1.2, 6.6, 1.1), 0.05, 5, WHITE);
    let (a, b, c) = (v(-1.2, 6.5, 1.1), v(-1.2, 5.6, 1.1), v(-2.7, 6.0, 1.3));
    m.tri(a, b, c, LEMON).tri(c, b, a, LEMON);
    let mut sign = Shape::new();
    signs::write(&mut sign, Face::Road, "LIFEGUARD", Vec3::ZERO, 0.5, 2.1, WHITE);
    m.add(&sign, Transform::from_xyz(-1.42, 3.7, 0.0).with_rotation(Quat::from_rotation_y(-PI / 2.0)));
}

fn volleyball(m: &mut Shape) {
    for z in [-4.5, 4.5] {
        m.rod(v(0.0, -0.5, z), v(0.0, 2.5, z), 0.07, 6, LEMON);
    }
    for i in 0..5 {
        let y = 1.5 + i as f32 * 0.24;
        m.rod(v(0.0, y, -4.5), v(0.0, y, 4.5), if i % 4 == 0 { 0.035 } else { 0.012 }, 3, WHITE);
    }
    for i in 0..18 {
        let z = -4.25 + i as f32 * 0.5;
        m.rod(v(0.0, 1.5, z), v(0.0, 2.46, z), 0.012, 3, WHITE);
    }
    m.sphere(v(1.7, 2.9, 1.0), Vec3::splat(0.16), (5, 8), |_, s| if s % 2 == 0 { WHITE } else { SKY_BLUE });
}

fn castle(m: &mut Shape, seed: i32) {
    let sand = 0xE9C88E;
    for (x, z) in [(-0.6, -0.6), (0.6, -0.6), (-0.6, 0.6), (0.6, 0.6), (0.0, 0.0)] {
        let h = if x == 0.0 { 1.25 } else { 0.75 };
        m.lathe(v(x, -0.1, z), &[(0.3, 0.0), (0.24, h), (0.3, h), (0.3, h + 0.12), (0.0, h + 0.12)], 9, |_| sand);
    }
    m.cube(v(0.0, 0.2, 0.0), v(1.2, 0.5, 1.2), sand);
    m.rod(v(0.0, 1.2, 0.0), v(0.0, 1.9, 0.0), 0.02, 3, TIMBER);
    let c = any(&BRIGHT, rand(seed, 5));
    m.tri(v(0.0, 1.9, 0.0), v(0.0, 1.6, 0.0), v(0.4, 1.75, 0.0), c).tri(v(0.4, 1.75, 0.0), v(0.0, 1.6, 0.0), v(0.0, 1.9, 0.0), c);
}

const CAMPS: i32 = 430;

/// A parasol with towels or loungers beside it.
struct Camp {
    seed: i32,
    s: f32,
    out: f32,
    turn: f32,
    count: i32,
    towels: bool,
}

impl Camp {
    fn new(i: i32) -> Option<Self> {
        let r = |n: i32| rand(i * 3 + 91, n);
        let s = BUSY.0 + 60.0 + i as f32 * 8.6 + r(1) * 5.0;
        let out = mix(deck(s) + 4.0, water(s) - 7.0, r(2));
        let it = Self { seed: i * 3 + 91, s, out, turn: (r(15) - 0.5) * 0.5, count: 1 + (r(6) * 2.5) as i32, towels: r(12) > 0.5 };
        (cove(s) <= 0.01 && s <= BUSY.1).then_some(it)
    }

    /// Where the parasol stands. The rest is beside it, away from the road.
    fn place(&self) -> Transform {
        beyond(Side::Sea, self.out, height(self.out, self.s), self.s) * Transform::from_rotation(Quat::from_rotation_y(self.turn))
    }

    fn row(&self, k: i32) -> f32 {
        0.4 + k as f32 * 1.15
    }
}

fn beach(plot: &mut Plot) {
    // Parasols with towels and loungers, in loose rows.
    for camp in (0..CAMPS).filter_map(Camp::new) {
        let r = |n: i32| rand(camp.seed, n);
        let color = any(&BRIGHT, r(3));
        let mut m = Shape::new();
        if r(4) > 0.18 {
            let mut shade = Shape::new();
            parasol(&mut shade, color);
            m.add(&shade, Transform::from_rotation(Quat::from_rotation_z(-0.14 - r(5) * 0.12)));
        }
        for k in 0..camp.count {
            let z = camp.row(k);
            let cloth = any(&BRIGHT, r(7 + k));
            if camp.towels {
                m.cube(v(0.9, 0.12, z), v(1.9, 0.05, 0.85), cloth);
                m.cube(v(0.9, 0.15, z), v(0.3, 0.02, 0.87), WHITE);
            } else {
                m.cube(v(1.1, 0.34, z), v(1.3, 0.07, 0.6), cloth);
                m.quad(v(0.45, 0.36, z + 0.3), v(0.45, 0.36, z - 0.3), v(-0.05, 0.85, z - 0.3), v(-0.05, 0.85, z + 0.3), cloth);
                m.quad(v(-0.05, 0.85, z + 0.3), v(-0.05, 0.85, z - 0.3), v(0.45, 0.36, z - 0.3), v(0.45, 0.36, z + 0.3), cloth);
                for (x, dz) in [(0.55, -0.25), (0.55, 0.25), (1.65, -0.25), (1.65, 0.25)] {
                    m.rod(v(x, -0.2, z + dz), v(x, 0.32, z + dz), 0.03, 4, WHITE);
                }
            }
        }
        plot.at(camp.s).add(&m, camp.place());
    }
    for i in 0..27 {
        let s = BUSY.0 + 40.0 + i as f32 * 145.0;
        if cove(s) > 0.01 {
            continue;
        }
        let mut m = Shape::new();
        lifeguard(&mut m, [TANGERINE, AQUA, LEMON, SKY_BLUE][i as usize % 4]);
        plot.put(&m, Side::Sea, 27.0, height(27.0, s), s, 0.0);
        let s = s + 62.0;
        if cove(s) > 0.01 {
            continue;
        }
        let mut m = Shape::new();
        if i % 2 == 0 { volleyball(&mut m) } else { castle(&mut m, i) }
        plot.put(&m, Side::Sea, 20.0, height(20.0, s), s, rand(i, 97) * 0.6);
    }
    // Buoys keep the swimmers in.
    for i in 0..230 {
        let s = BUSY.0 + i as f32 * 16.0;
        if cove(s) < 0.01 {
            let mut m = Shape::new();
            m.blob(Vec3::ZERO, v(0.45, 0.45, 0.45), 0.0, 1, if i % 2 == 0 { LEMON } else { TANGERINE });
            plot.put(&m, Side::Sea, water(s) + 48.0, -3.05, s, 0.0);
        }
    }
}

/// What hangs over the road: flags, and a sign where the boardwalk leaves it.
fn overhead(plot: &mut Plot) {
    for i in 0..21 {
        let s = -80.0 + i as f32 * 160.0;
        if cove(s) > 0.0 || (s - COURSE_LENGTH).abs() < 90.0 || (COVE - 130.0..COVE + 60.0).contains(&s) {
            continue;
        }
        let mut m = Shape::new();
        let x = HALF_ROAD + 0.8;
        for side in [-1.0, 1.0] {
            m.rod(v(side * x, 0.0, 0.0), v(side * x, 8.6, 0.0), 0.11, 7, WHITE);
            m.sphere(v(side * x, 8.7, 0.0), Vec3::splat(0.22), (5, 8), |_, _| LEMON);
        }
        hang(&mut m, v(-x, 8.4, 0.0), v(x, 8.4, 0.0), 1.3, 0.025, 1.1, |m, p, k| {
            let c = BRIGHT[k as usize % BRIGHT.len()];
            let (a, b, d) = (p + Vec3::X * -0.36, p + Vec3::X * 0.36, p - Vec3::Y * 0.85);
            m.tri(d, b, a, c).tri(a, b, d, c);
        });
        plot.at(s).add(&m, Transform::from_translation(at(ROAD, 0.0, 0.0, s)).with_rotation(facing(ROAD, s, 0.0)));
    }
    let s = COVE - 74.0;
    let mut m = Shape::new();
    let x = HALF_ROAD + 0.9;
    for side in [-1.0, 1.0] {
        m.cube(v(side * x, 4.4, 0.0), v(0.45, 8.8, 0.45), WHITE);
    }
    m.cube(v(0.0, 8.5, 0.0), v(x * 2.0, 0.35, 0.35), WHITE);
    for (from, to, back, ink, text) in [(-1.6, 6.6, INK_BLUE, WHITE, "COVE ROAD"), (7.0, 13.4, LEMON, INK_BLUE, "BOARDWALK")] {
        let (middle, wide) = ((from + to) / 2.0, to - from);
        signs::board(&mut m, v(middle, 7.5, 0.2), (wide, 3.0), Corner::Round(0.45), (0.2, 0.0), WHITE, back);
        signs::rim(&mut m, v(middle, 7.5, 0.215), (wide, 3.0), Corner::Round(0.45), 0.12, 0.07, ink);
        signs::write(&mut m, Face::Road, text, v(middle, 6.85, 0.23), 1.4, wide - 0.9, ink);
    }
    // Arrows: round the bend to the left, and straight on.
    let arrow = |m: &mut Shape, at: Vec3, turn: f32, color: Rgb| {
        let q = Quat::from_rotation_z(turn);
        let p = |x: f32, y: f32| at + q * v(x, y, 0.0);
        m.quad(p(-0.13, -0.5), p(0.13, -0.5), p(0.13, 0.15), p(-0.13, 0.15), color);
        m.tri(p(-0.42, 0.1), p(0.42, 0.1), p(0.0, 0.6), color);
    };
    arrow(&mut m, v(2.5, 8.05, 0.23), 0.9, WHITE);
    arrow(&mut m, v(10.2, 8.05, 0.23), 0.0, INK_BLUE);
    plot.at(s).add(&m, Transform::from_translation(at(ROAD, 0.0, 0.0, s)).with_rotation(facing(ROAD, s, 0.0)));
    // Arrows on boards where the road bends away and where it comes back.
    for (s, x) in [(COVE + 235.0, -1.0), (COVE_END - 130.0, -1.0)] {
        for k in 0..3 {
            let mut it = Shape::new();
            it.cube(v(0.0, 1.5, 0.0), v(2.4, 1.0, 0.1), LEMON);
            for i in 0..3 {
                arrow(&mut it, v(-0.7 + i as f32 * 0.7, 1.5, 0.06), x * PI / 2.0, INK_BLUE);
            }
            for x in [-0.9, 0.9] {
                it.rod(v(x, 0.0, -0.06), v(x, 1.2, -0.06), 0.05, 5, WHITE);
            }
            plot.put(&it, Side::Town, 2.0, SIDEWALK, s + k as f32 * 9.0, -0.5);
        }
    }
}

/// A wave about to break, 34 m long, rolling towards -x. Its foot is at y = 0.
pub fn breaker() -> Shape {
    let mut m = Shape::new();
    let rows: Vec<Vec<Vec3>> = [(1.5, 0.0), (0.7, 0.4), (0.0, 0.62), (-0.35, 0.5), (-0.5, 0.0)]
        .iter()
        .map(|&(x, y)| {
            (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    let size = (t * PI).sin().max(0.0).sqrt();
                    v(x * size + (1.0 - size) * 2.2, y * size, 17.0 - 34.0 * t)
                })
                .collect()
        })
        .collect();
    m.sea();
    m.skin(&rows, |i, _| (i < 2).then_some(0x9CFFF0));
    m.lit();
    m.skin(&rows, |i, _| (i >= 2).then_some(WHITE));
    // The same from behind.
    let back: Vec<Vec<Vec3>> = rows.iter().rev().cloned().collect();
    m.skin(&back, |_, _| Some(WHITE));
    m
}

/// A small plane flying to -z with words behind it, to be read from both sides.
pub fn plane(text: &str) -> Shape {
    let mut m = Shape::new();
    m.lathe(Vec3::ZERO, &[(0.0, -3.2), (0.18, -3.1), (0.5, -1.0), (0.62, 1.2), (0.5, 2.4), (0.2, 2.6), (0.0, 2.6)], 10, |i| if i > 3 { WHITE } else { LEMON });
    let mut it = Shape::new();
    it.add(&m, Transform::from_rotation(Quat::from_rotation_x(-PI / 2.0)));
    it.cube(v(0.0, 0.75, -1.0), v(9.4, 0.12, 1.4), LEMON);
    it.cube(v(0.0, -0.45, -1.0), v(8.4, 0.12, 1.3), LEMON);
    it.cube(v(0.0, 0.1, 2.8), v(3.0, 0.08, 0.8), LEMON);
    it.cube(v(0.0, 0.6, 2.9), v(0.08, 1.1, 0.8), TANGERINE);
    for x in [-3.2, 3.2] {
        it.rod(v(x, -0.45, -1.0), v(x, 0.75, -1.0), 0.05, 4, WHITE);
    }
    it.cube(v(0.0, 0.0, -2.75), v(0.16, 2.2, 0.06), DARK);
    it.rod(v(0.0, 0.0, 3.2), v(0.0, 0.0, 9.0), 0.02, 3, DARK);
    let mut banner = Shape::new();
    let wide = letters_in(&mut banner, Face::Comic, text, 3.4, INK_BLUE);
    let middle = 9.0 + wide / 2.0 + 0.5;
    it.cube(v(0.0, 0.0, middle), v(0.05, 3.0, wide + 1.6), WHITE);
    for side in [-1.0, 1.0] {
        it.add(&banner, Transform::from_xyz(side * 0.04, 0.0, middle).with_rotation(Quat::from_rotation_y(side * PI / 2.0)));
    }
    it
}
