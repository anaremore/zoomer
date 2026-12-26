//! The Nineteenth Reel: the snack bar of the drive-in, with the projectionist on its roof. As in the casino, everything
//! inside is painted as the lamps show it, in three tones: see `casino::light`. But this is a friendly place: it is only
//! dark under things, and light where people eat, order and wait.

use std::sync::atomic::{AtomicUsize, Ordering};

use sim::drive_in::{BIN, BOOTHS, COUNTER, DOOR, DOOR_HIGH, HIGH, HOUSE, ISLAND, PLANTS, STOOLS, STOOLS_AT, TABLES};

use super::{*, films::FILMS};
use crate::{
    lot::casino::light::{falls, fine_in, lamplight_in, near},
    people::rig::{Joint, Pose},
};

const WALL: Rgb = 0xE6D4B2;
const SPLASH: Rgb = 0x3E8E8A;
const SEAT: Rgb = 0xC8643E;

/// Lamps: where, how far they reach, and how strong.
const LAMPS: [(Vec3, f32, f32); 6] = [
    // The ring in the middle, those over the counter, and those over the booths.
    (Vec3::new(0.0, 4.4, 220.8), 7.0, 1.00), (Vec3::new(-6.5, 4.4, 227.0), 7.0, 1.35), (Vec3::new(0.0, 4.4, 227.0), 7.0, 1.35), (Vec3::new(6.5, 4.4, 227.0), 7.0, 1.35),
    (Vec3::new(-12.4, 3.6, 222.4), 8.0, 1.45), (Vec3::new(12.4, 3.6, 222.4), 8.0, 1.45),
];

/// What the ring gives to those who stand at the high tables on both sides of it.
const ASIDE: [(Vec3, f32, f32); 2] = [(Vec3::new(-6.4, 4.4, 221.9), 6.7, 1.5), (Vec3::new(6.4, 4.4, 221.9), 6.7, 1.5)];

/// What the lamps do to something at `p` that faces `way`, and what the shelf behind the counter adds.
fn lit(p: Vec3, way: Vec3) -> (f32, Vec3) {
    // Everything has some of the light, the ceiling a little less.
    let mut much = if way.y < -0.5 { 0.38 } else { 0.42 };
    for (at, reach, strong) in LAMPS.into_iter().chain(ASIDE) {
        // They have shades: nothing of it goes up.
        much += falls(at, reach, p, way) * strong * ((at.y + 0.55 - p.y) / 0.2).clamp(0.0, 1.0);
    }
    if p.y > LAMPS[0].0.y + 0.2 {
        // Only the bulbs of the ring have none.
        much += falls(LAMPS[0].0, 3.8, p, way);
    }
    if p.y < 0.06 {
        much -= 0.34 * (1.0 - near(&[COUNTER, ISLAND, BIN], p).min(near(&BOOTHS, p)).min(near(&TABLES, p) + 0.2) / 0.6).max(0.0);
    }
    let shelf: f32 = [-6.0, -2.0, 2.0, 6.0].map(|x| falls(v(x, 1.6, -HOUSE.2 - 1.0), 2.6, p, way)).into_iter().sum();
    // Not on the boards over it, which are there to be read.
    let board = p.y > 2.02 && p.z < -HOUSE.2 - 0.41 && way.z < -0.5;
    (much, v(1.0, 0.45, 0.07) * if board { 0.0 } else { shelf })
}

/// How far in the camera is, in steps, as in the casino: people are lit by the moon, so they are lit anew in here.
static EYE: AtomicUsize = AtomicUsize::new(0);
const STEPS: usize = 12;

/// Whoever moves the camera says where to.
pub fn seen_from(eye: Vec3) {
    let inside = eye.x.abs() < HOUSE.0 && eye.y < HIGH && -eye.z > HOUSE.2;
    let share = if inside { (eye.z + HOUSE.1 + 1.0) / 4.0 } else { 0.0 };
    EYE.store((share.clamp(0.0, 1.0) * STEPS as f32) as usize, Ordering::Relaxed);
}

pub fn hour() -> usize {
    EYE.load(Ordering::Relaxed)
}

/// The night outside, on its way to the light in here.
pub fn look(hour: usize) -> CourseLook {
    let lot = super::look();
    let night = lot.palette;
    let room = Palette {
        light: Vec4::new(1.10, 0.92, 0.72, night.light.w),
        shade: Vec4::new(0.80, 0.66, 0.60, 0.0),
        deep: Vec4::new(0.016, 0.008, 0.014, 0.0),
        bounce: Vec4::new(4.0, 3.2, 2.2, 0.0),
        ..night
    };
    CourseLook { palette: night.mix(room, hour.min(STEPS) as f32 / STEPS as f32), ..lot }
}

/// All of it as those lamps show it.
fn lamplit(m: &Shape) -> Shape {
    lamplight_in(&fine_in(m, lit), lit)
}

/// The green tiles where no lamp gets to: teal there, as the shade of the room would turn them gray.
fn cool(m: &Shape) -> Shape {
    let mut out = Shape::new();
    for mut face in m.faces() {
        if face.at.iter().all(|p| p.y < 0.02) {
            for color in face.colors.iter_mut().filter(|c| c[1] > c[0]) {
                let shade = ((0.70 - (color[3] - Surface::Lamplit.number())) / 0.12).clamp(0.0, 1.0);
                for (i, tint) in [0.66, 1.04, 1.20].into_iter().enumerate() {
                    color[i] *= mix(1.0, tint, shade);
                }
            }
        }
        out.put(&face);
    }
    out
}

/// The room, which no moon gets into, and the house around it.
pub fn build() -> [Shape; 2] {
    let mut inside = Shape::new();
    room(&mut inside);
    counter(&mut inside);
    booths(&mut inside);
    extras(&mut inside);
    let glows = inside.take(|f| f.colors[0][3] == 0.0);
    let mut inside = cool(&lamplit(&inside));
    glows.iter().for_each(|f| inside.put(f));
    let mut house = Shape::new();
    outside(&mut house);
    [inside, house]
}

/// Floor, walls and ceiling as seen from inside.
fn room(m: &mut Shape) {
    let (w, front, back) = (HOUSE.0 - 0.32, -HOUSE.1, -HOUSE.2 - 0.32);
    // Tiles, with a border along the walls.
    let tiles = |m: &mut Shape, x: (f32, f32), z: (f32, f32), size: f32, y: f32, color: &dyn Fn(i32, i32) -> Rgb| {
        let (across, along) = (((x.1 - x.0) / size).round().max(1.0) as i32, ((z.1 - z.0) / size).round().max(1.0) as i32);
        let (dx, dz) = ((x.1 - x.0) / across as f32, (z.1 - z.0) / along as f32);
        for a in 0..across {
            for b in 0..along {
                let (p, q) = (x.0 + a as f32 * dx, z.0 + b as f32 * dz);
                m.floor((p, p + dx), (q, q + dz), y, color(a, b));
            }
        }
    };
    tiles(m, (-w, w), (front, back), 0.85, 0.012, &|a, b| {
        if a == 0 || b == 0 || a == 35 { TERRA } else if (a + b) % 2 == 0 { 0x8CB7A6 } else { 0x7DA998 }
    });
    // Boards below, plaster above, and a band of teal between them. The light of the booths ends within one row.
    let mut wall = |from: Vec3, along: Vec3, long: f32, holes: &[(f32, f32, f32, f32)]| {
        let count = (long / 0.75).ceil() as i32;
        let up = [0.0, 1.0, 1.12, 2.0, 3.0, 3.95, 4.15, HIGH];
        let out = along.cross(Vec3::Y);
        for i in 0..count {
            let (a, b) = (long * i as f32 / count as f32, long * (i + 1) as f32 / count as f32);
            for k in 0..7 {
                let middle = ((a + b) / 2.0, (up[k] + up[k + 1]) / 2.0);
                if holes.iter().any(|h| middle.0 > h.0 && middle.0 < h.1 && middle.1 > h.2 && middle.1 < h.3) {
                    continue;
                }
                let p = |x: f32, y: f32| from + along * x + Vec3::Y * y + out * if k == 1 { 0.03 } else { 0.0 };
                m.quad(p(a, up[k]), p(b, up[k]), p(b, up[k + 1]), p(a, up[k + 1]), [SPLASH, BRASS, WALL, WALL, WALL, WALL, 0xE8D5B0][k]);
            }
        }
    };
    let deep = back - front - 0.32;
    wall(v(-w, 0.0, back), Vec3::NEG_Z, deep, &[]);
    wall(v(w, 0.0, front + 0.32), Vec3::Z, deep, &[]);
    wall(v(w, 0.0, back), Vec3::NEG_X, w * 2.0, &[]);
    // The front, with a window on each side of the way in through which one sees the screen.
    let side = w - DOOR;
    wall(v(-w, 0.0, front + 0.32), Vec3::X, side, &[(1.0, side - 1.0, 1.0, 3.0)]);
    wall(v(DOOR, 0.0, front + 0.32), Vec3::X, side, &[(1.0, side - 1.0, 1.0, 3.0)]);
    wall(v(-DOOR, 0.0, front + 0.32), Vec3::X, DOOR * 2.0, &[(-1.0, 99.0, 0.0, DOOR_HIGH)]);
    // Small pieces over the ring, or its light would have corners.
    let ring = LAMPS[0].0;
    let (across, along) = ([-w, ring.x - 3.0, ring.x + 3.0, w], [front, ring.z - 3.0, ring.z + 3.0, back]);
    for a in 0..3 {
        for b in 0..3 {
            let parts = if a == 1 && b == 1 { 10 } else { 1 };
            let p = |i: i32, k: i32| v(mix(across[a], across[a + 1], i as f32 / parts as f32), HIGH, mix(along[b], along[b + 1], k as f32 / parts as f32));
            for i in 0..parts {
                for k in 0..parts {
                    m.quad(p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1), 0xFFF4DE);
                }
            }
        }
    }
    // Beams across and along, and a rail all around.
    for z in [216.6f32, 220.8, 225.0, 229.2] {
        m.cube(v(0.0, HIGH - 0.14, z), v(w * 2.0, 0.28, 0.32), 0xD6C6A8).cube(v(0.0, HIGH - 0.29, z), v(w * 2.0, 0.03, 0.12), BRASS);
    }
    for x in [-10.2f32, -5.1, 5.1, 10.2] {
        m.cube(v(x, HIGH - 0.13, (front + back) / 2.0), v(0.32, 0.26, back - front - 0.4), 0xD6C6A8);
    }
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * (w - 0.09), HIGH - 0.2, (front + back) / 2.0), v(0.18, 0.4, back - front - 0.5), TEAL).cube(v(side * (w - 0.1), HIGH - 0.43, (front + back) / 2.0), v(0.22, 0.06, back - front - 0.5), BRASS);
    }
    m.cube(v(0.0, HIGH - 0.2, back - 0.09), v(w * 2.0, 0.4, 0.18), TEAL).cube(v(0.0, HIGH - 0.43, back - 0.1), v(w * 2.0, 0.06, 0.22), BRASS);
    m.cube(v(0.0, HIGH - 0.2, front + 0.41), v(w * 2.0, 0.4, 0.18), TEAL).cube(v(0.0, HIGH - 0.43, front + 0.42), v(w * 2.0, 0.06, 0.22), BRASS);
    // A ring of lamps over the middle.
    let c = LAMPS[0].0;
    m.lathe(c, &[(1.95, 0.0), (2.05, 0.0), (2.05, 0.14), (1.95, 0.14), (1.95, 0.0)], 32, |_| BRASS);
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        let p = c + v(a.cos() * 2.0, 0.0, a.sin() * 2.0);
        m.glowing().sphere(p - Vec3::Y * 0.12, Vec3::splat(0.17), (6, 8), |_, _| BULB).lit();
        if i % 2 == 0 {
            m.rod(p, v(c.x + (p.x - c.x) * 0.3, HIGH - 0.26, c.z + (p.z - c.z) * 0.06), 0.02, 4, BRASS);
        }
    }
    // What one sees from in here, and a place for the cup.
    for side in [-1.0f32, 1.0] {
        let (a, b) = (DOOR + 1.0, w - 1.0);
        let (x, z) = (side * (a + b) / 2.0, front + 0.36);
        for y in [1.0f32, 3.0] {
            m.cube(v(x, y, z), v(b - a + 0.24, 0.14, 0.12), TEAL);
        }
        for x in [a, b] {
            m.cube(v(side * x, 2.0, z), v(0.14, 2.0, 0.12), TEAL);
        }
        m.cube(v(x, 1.09, z + 0.12), v(b - a + 0.3, 0.06, 0.36), 0xF7EEDB);
        write(m, Face::Deco, "WATCH WHILE YOU CHEW", v(x, 3.42, front + 0.35), 0.32, 7.0, TEAL);
    }
    // Lamps like flying saucers.
    for (at, _, _) in LAMPS.into_iter().skip(1) {
        m.rod(at, v(at.x, HIGH, at.z), 0.02, 4, BRASS);
        m.lathe(at - Vec3::Y * 0.08, &[(0.2, 0.0), (0.62, 0.06), (0.3, 0.2), (0.0, 0.26)], 12, |i| if i == 0 { BRASS } else { TERRA });
        m.glowing().sphere(at - Vec3::Y * 0.1, v(0.22, 0.12, 0.22), (5, 10), |_, _| BULB).lit();
    }
    // What was on, and is on tonight, and will be on tomorrow.
    let bills: [(&str, &str, &str, Icon, [Rgb; 4]); 4] = [
        ("GIMME", FILMS[0].title, "A TRAGEDY IN ONE STROKE", Icon::Flag, [0x3A3A44, 0x5C5C68, 0xF2EFE6, 0xB8B8C0]),
        ("PAR 4", FILMS[1].title, "SEE IT BEFORE YOUR TEST", Icon::Car, [0x1E4A66, 0x2A5A78, 0xF2EAD8, 0x84C6D8]),
        ("SAND!", FILMS[2].title, "IT CAME FOR THE BUNKER", Icon::Moon, [0x2C4634, 0x3C5240, 0xECF2D8, 0x8FBC8C]),
        ("KEYS", FILMS[3].title, "HE PARKS ALONE", Icon::Bell, [0x3A2C2A, 0x524946, 0xF4EAD5, 0xE2A242]),
    ];
    for (i, (big, mid, small, icon, colors)) in bills.into_iter().enumerate() {
        let (side, z) = (if i % 2 == 0 { -1.0f32 } else { 1.0 }, if i < 2 { 220.0 } else { 224.8 });
        let mut frame = Shape::new();
        frame.cube(v(0.0, 0.0, 0.04), v(1.5, 2.0, 0.08), BRASS);
        signs::bill(&mut frame, v(0.0, 0.0, 0.1), (1.34, 1.84), &signs::Ad { icon, face: Face::Cinema, big, mid, small, colors });
        m.add(&frame, Transform::from_xyz(side * w, 3.0, z).with_rotation(Quat::from_rotation_y(-side * FRAC_PI_2)));
    }
}

fn counter(m: &mut Shape) {
    let (w, h, z) = (COUNTER.half_width, COUNTER.high, -COUNTER.s);
    // Fluted, with a foil edge.
    for i in 0..34 {
        let wide = w * 2.0 / 34.0;
        m.cube(v(-w + (i as f32 + 0.5) * wide, h / 2.0, z), v(wide, h - 0.1, 1.06 + (i % 2) as f32 * 0.06), if i % 2 == 0 { TEAL } else { 0x3A918E });
    }
    for i in 0..10 {
        m.cube(v(-w + (i as f32 + 0.5) * w / 5.0, h, z), v(w / 5.0, 0.1, 1.4), 0xF7EEDB);
    }
    m.cube(v(0.0, h - 0.02, z - 0.71), v(w * 2.0 + 0.04, 0.05, 0.03), CHROME).rod(v(-w, 0.22, z - 0.72), v(w, 0.22, z - 0.72), 0.035, 6, BRASS);
    let top = h + 0.05;
    // Popcorn, more than anybody has ever asked for.
    let c = v(-5.6, top, z);
    m.cube(c + Vec3::Y * 0.12, v(1.3, 0.24, 0.9), TERRA).cube(c + Vec3::Y * 1.42, v(1.4, 0.2, 1.0), TERRA);
    for (x, k) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.rod(c + v(x * 0.6, 0.24, k * 0.4), c + v(x * 0.6, 1.34, k * 0.4), 0.03, 5, BRASS);
    }
    m.glowing().cube(c + v(0.0, 0.8, 0.38), v(1.1, 1.06, 0.03), 0xFFE3A0).lit();
    for i in 0..70 {
        let r = |k: i32| rand(i + 2900, k);
        let (x, y) = (r(1) - 0.5, r(2) * (0.42 - (r(1) - 0.5).abs() * 0.4));
        m.sphere(c + v(x * 1.05, 0.28 + y, (r(3) - 0.5) * 0.6), Vec3::splat(0.05 + r(4) * 0.02), (3, 5), |_, _| [0xFFF3C4, 0xF7E6A8, 0xFFEDB4][(r(5) * 3.0) as usize % 3]);
    }
    let mut name = Shape::new();
    write(&mut name, Face::Fat, "POP", v(0.0, 1.42, 0.52), 0.2, 1.2, BULB);
    m.add(&name, Transform::from_translation(c).with_rotation(Quat::from_rotation_y(PI)));
    // Soda, and cups for it.
    let c = v(0.0, top, z);
    m.cube(c + Vec3::Y * 0.36, v(1.7, 0.72, 0.6), CHROME).cube(c + v(0.0, 0.76, 0.0), v(1.8, 0.1, 0.7), TEAL);
    for i in 0..4 {
        let x = -0.6 + i as f32 * 0.4;
        m.rod(c + v(x, 0.5, -0.3), c + v(x, 0.5, -0.46), 0.03, 5, 0x9FB0B8).rod(c + v(x, 0.5, -0.46), c + v(x, 0.38, -0.46), 0.03, 5, 0x9FB0B8);
        m.cube(c + v(x, 0.62, -0.34), v(0.12, 0.16, 0.06), [TERRA, BRASS, MINT, 0x6E8FA8][i]);
    }
    for i in 0..3 {
        let at = c + v(1.3 + i as f32 * 0.24, 0.0, -0.1);
        m.lathe(at, &[(0.08, 0.0), (0.1, 0.5), (0.0, 0.5)], 8, |_| [PLASTER, TERRA, PLASTER][i]);
    }
    // Hot dogs that have been turning since noon, and a box that keeps cheese at the temperature of the sun.
    let c = v(5.4, top, z);
    m.cube(c + Vec3::Y * 0.1, v(1.5, 0.2, 0.8), CHROME);
    for i in 0..6 {
        let k = c + v(-0.62 + i as f32 * 0.25, 0.26, 0.0);
        m.rod(k - Vec3::Z * 0.3, k + Vec3::Z * 0.3, 0.06, 7, 0xB5603A);
    }
    m.cube(c + v(1.35, 0.3, 0.0), v(0.8, 0.6, 0.6), 0x3A3F48).glowing().cube(c + v(1.35, 0.32, -0.3), v(0.6, 0.36, 0.03), 0xFFB848).lit();
    m.cube(v(2.9, top + 0.2, z), v(0.6, 0.4, 0.5), 0x8A5A48).cube(v(2.9, top + 0.52, z + 0.05), v(0.5, 0.26, 0.2), BRASS).glowing().cube(v(2.9, top + 0.53, z - 0.06), v(0.38, 0.14, 0.03), MINT).lit();
    m.cube(v(2.9, top + 0.12, z - 0.27), v(0.5, 0.14, 0.05), BRASS);
    candy(m, v(-2.6, top, z));
    behind(m);
    // Boards on the wall behind it. They have been changed as often as the hot dogs.
    let boards: [(&str, [(&str, &str); 5]); 3] = [
        ("SNACKS", [("POPCORN, SMALL", "50"), ("POPCORN, TRUNK-SIZED", "150"), ("EXTRA BUTTER (REAL?)", "FREE"), ("THE SAND WEDGE", "90"), ("PRETZEL, SLIGHTLY SLICED", "75")]),
        ("HOT FOOD", [("HOT DOG (PAR 4)", "80"), ("FOOT-LONG (PAR 5)", "120"), ("NACHOS WITH WATER HAZARD", "110"), ("CARHOP BURGER", "140"), ("MULLIGAN FRIES", "60")]),
        ("DRINKS", [("FOUNTAIN SODA", "40"), ("ICED TEE", "50"), ("DECAF, SINCE 1978", "25"), ("NO CHECKS, NO SPOILERS", ""), ("LOUD CHEWERS SIT IN ROW 4", "")]),
    ];
    for (i, (title, lines)) in boards.into_iter().enumerate() {
        let mut it = Shape::new();
        signs::board(&mut it, Vec3::Z * 0.1, (4.4, 1.9), Corner::Round(0.14), (0.1, 0.07), BRASS, 0x24323B);
        it.glowing();
        write(&mut it, Face::Slab, title, v(0.0, 0.69, 0.12), 0.34, 3.6, GOLD);
        for (k, (what, price)) in lines.into_iter().enumerate() {
            let y = 0.35 - k as f32 * 0.28;
            let mut words = Shape::new();
            words.glowing();
            let wide = write(&mut words, Face::Road, what, Vec3::ZERO, 0.245, 3.35, BULB);
            it.add(&words, Transform::from_xyz(if price.is_empty() { 0.0 } else { -2.0 + wide / 2.0 }, y, 0.12));
            if !price.is_empty() {
                write(&mut it, Face::Road, price, v(1.75, y, 0.12), 0.245, 0.7, MINT);
            }
        }
        // Its front looks to the way in.
        m.add(&it, Transform::from_xyz(4.9 - i as f32 * 4.9, 3.0, -HOUSE.2 - 0.34).with_rotation(Quat::from_rotation_y(PI)));
    }
    let mut name = Shape::new();
    signs::board(&mut name, Vec3::Z * 0.14, (9.6, 0.94), Corner::Round(0.3), (0.12, 0.06), BRASS, NIGHT);
    neon(&mut name, Face::Script, "The Nineteenth Reel", v(0.0, 0.0, 0.17), 0.80, 7.6, GOLD);
    m.add(&name, Transform::from_xyz(0.0, 4.46, -HOUSE.2 - 0.34).with_rotation(Quat::from_rotation_y(PI)));
    // Two doors nobody goes through.
    for (x, words) in [(11.2f32, ["RESTROOMS", "OUT OF ORDER SINCE REEL 2"]), (-11.2, ["PROJECTION BOOTH", "DO NOT FEED THE PROJECTIONIST"])] {
        let mut it = Shape::new();
        it.cube(v(0.0, 1.15, 0.05), v(1.3, 2.3, 0.1), TERRA).cube(v(0.0, 1.15, 0.09), v(1.0, 2.0, 0.06), 0xD67A52).sphere(v(0.48, 1.05, 0.15), Vec3::splat(0.05), (4, 6), |_, _| CHROME);
        signs::board(&mut it, v(0.0, 2.72, 0.1), (2.6, 0.62), Corner::Round(0.08), (0.06, 0.04), BRASS, NIGHT);
        write(&mut it, Face::Road, words[0], v(0.0, 2.83, 0.12), 0.24, 2.3, GOLD);
        write(&mut it, Face::Road, words[1], v(0.0, 2.58, 0.12), 0.16, 2.3, CHALK);
        m.add(&it, Transform::from_xyz(x, 0.0, -HOUSE.2 - 0.34).with_rotation(Quat::from_rotation_y(PI)));
    }
    let c = v(BIN.x, 0.0, -BIN.s);
    m.lathe(c, &[(0.3, 0.0), (0.32, 0.9), (0.24, 1.1), (0.0, 1.12)], 12, |i| if i == 1 { BRASS } else { TEAL });
    let mut label = Shape::new();
    write(&mut label, Face::Road, "SPOILERS", v(0.0, 0.66, 0.34), 0.15, 0.56, BULB);
    m.add(&label, Transform::from_translation(c).with_rotation(Quat::from_rotation_y(0.5)));
}

/// A glass box on the counter with everything a dentist dreams of.
fn candy(m: &mut Shape, c: Vec3) {
    const COLORS: [Rgb; 5] = [TERRA, MINT, 0xF2C96B, 0x6E8FA8, PLASTER];
    m.cube(c + Vec3::Y * 0.05, v(1.6, 0.1, 0.7), BRASS);
    for k in 0..3 {
        let (y, z) = (0.12 + k as f32 * 0.2, -0.2 + k as f32 * 0.17);
        m.cube(c + v(0.0, y, z), v(1.5, 0.03, 0.2), CHROME);
        for i in 0..9 {
            m.cube(c + v(-0.64 + i as f32 * 0.16, y + 0.09, z), v(0.12, 0.15, 0.09), COLORS[(i * 2 + k) % 5]);
        }
    }
    for x in [-0.77f32, 0.77] {
        m.cube(c + v(x, 0.36, 0.0), v(0.03, 0.64, 0.62), CHROME);
    }
    m.cube(c + Vec3::Y * 0.7, v(1.6, 0.05, 0.6), BRASS);
}

/// The wall behind the counter: wood, a shelf with light in it, and all that has not been sold yet.
fn behind(m: &mut Shape) {
    const COLORS: [Rgb; 6] = [TERRA, TEAL, 0xF2C96B, PLASTER, 0x6E8FA8, 0xB5603A];
    let z = -HOUSE.2 - 0.36;
    for i in 0..76 {
        let x = -9.375 + i as f32 * 0.25;
        m.cube(v(x, 2.5, z), v(0.24, 5.0, if i % 2 == 0 { 0.05 } else { 0.08 }), [0x7A4E38, 0x8A5A40][i % 2]);
    }
    for side in [-1.0f32, 1.0] {
        m.lathe(v(side * 9.62, 0.0, z), &[(0.28, 0.0), (0.28, 0.3), (0.2, 0.36), (0.2, 4.3), (0.28, 4.4), (0.28, 4.7), (0.0, 4.7)], 12, |i| if matches!(i, 2 | 3) { TEAL } else { BRASS });
    }
    m.glowing();
    for i in 0..8 {
        m.cube(v(-7.35 + i as f32 * 2.1, 1.58, z - 0.06), v(1.9, 0.72, 0.03), 0xFFDF98);
    }
    m.lit();
    for y in [1.2f32, 1.96] {
        m.cube(v(0.0, y, z - 0.18), v(17.0, 0.06, 0.34), BRASS);
    }
    for i in 0..58 {
        let r = |k: i32| rand(i + 3050, k);
        let x = -8.2 + i as f32 * 0.285;
        let color = COLORS[(r(1) * 5.99) as usize];
        match (r(2) * 3.0) as i32 {
            0 => m.cube(v(x, 1.42, z - 0.2), v(0.2, 0.38, 0.12), color),
            1 => m.lathe(v(x, 1.23, z - 0.2), &[(0.07, 0.0), (0.08, 0.26), (0.03, 0.36), (0.03, 0.48), (0.0, 0.48)], 7, |_| color),
            _ => m.lathe(v(x, 1.23, z - 0.2), &[(0.07, 0.0), (0.11, 0.3), (0.0, 0.3)], 7, |_| color),
        };
    }
}

/// What makes it a room and not a hall: butter, stools, and something green.
fn extras(m: &mut Shape) {
    let c = v(ISLAND.x, 0.0, -ISLAND.s);
    for i in 0..10 {
        m.cube(c + v(-1.08 + i as f32 * 0.24, 0.48, 0.0), v(0.24, 0.94, 0.72 + (i % 2) as f32 * 0.05), if i % 2 == 0 { TEAL } else { 0x3A918E });
    }
    m.cube(c + Vec3::Y * 1.0, v(2.6, 0.08, 1.0), 0xF7EEDB).cube(c + Vec3::Y * 0.94, v(2.62, 0.04, 1.02), CHROME);
    let top = c + Vec3::Y * 1.04;
    m.cube(top + v(0.0, 0.14, 0.0), v(0.3, 0.28, 0.24), CHROME).cube(top + v(0.0, 0.29, 0.0), v(0.2, 0.06, 0.16), PLASTER);
    for (x, z, color) in [(-0.5f32, 0.1f32, TERRA), (-0.66, -0.12, TERRA), (0.5, -0.1, 0xF2C96B), (0.68, 0.12, 0xF2C96B)] {
        m.lathe(top + v(x, 0.0, z), &[(0.06, 0.0), (0.06, 0.2), (0.02, 0.26), (0.01, 0.34), (0.0, 0.34)], 8, |_| color);
    }
    for turn in [0.0, PI] {
        let mut face = Shape::new();
        signs::board(&mut face, v(0.0, 0.62, 0.42), (1.9, 0.42), Corner::Round(0.08), (0.03, 0.03), BRASS, NIGHT);
        write(&mut face, Face::Road, "EXTRA BUTTER", v(0.0, 0.70, 0.435), 0.17, 1.7, GOLD);
        write(&mut face, Face::Road, "WE SAID IT IS FREE. WE DID NOT SAY IT IS BUTTER", v(0.0, 0.53, 0.435), 0.10, 1.7, CHALK);
        m.add(&face, stand(ISLAND.x, 0.0, ISLAND.s, turn));
    }
    for x in STOOLS {
        let c = v(x, 0.0, -STOOLS_AT);
        m.lathe(c, &[(0.22, 0.0), (0.2, 0.05), (0.04, 0.08), (0.04, 0.6), (0.2, 0.62), (0.24, 0.66), (0.24, 0.72), (0.18, 0.76), (0.0, 0.76)], 12, |i| if i >= 5 { SEAT } else { CHROME });
        m.ring(c + Vec3::Y * 0.3, 0.17, 0.02, BRASS);
    }
    for (i, (x, s)) in PLANTS.into_iter().enumerate() {
        let c = v(x, 0.0, -s);
        m.lathe(c, &[(0.24, 0.0), (0.36, 0.5), (0.36, 0.58), (0.3, 0.58), (0.28, 0.5), (0.0, 0.5)], 12, |i| if i == 1 { BRASS } else if i >= 4 { 0x3A2A24 } else { TERRA });
        for k in 0..9 {
            let r = |j: i32| rand(k + i as i32 * 9 + 3120, j);
            let a = r(1) * TAU;
            let (foot, tip) = (c + v(a.cos() * 0.1, 0.5, a.sin() * 0.1), c + v(a.cos() * 0.34, 1.0 + r(2) * 0.55, a.sin() * 0.34));
            let side = v(-a.sin(), 0.0, a.cos()) * 0.07;
            let middle = foot.lerp(tip, 0.55) - v(a.cos(), 0.0, a.sin()) * 0.05;
            let color = [0x2F6650, 0x43866A][(k % 2) as usize];
            for s in [side, -side] {
                m.quad(foot - s * 0.6, foot + s * 0.6, middle + s, middle - s, color).tri(middle - s, middle + s, tip, color);
            }
        }
    }
}

/// Tables along both walls, and what people have left on them.
fn booths(m: &mut Shape) {
    for (i, it) in TABLES.into_iter().enumerate() {
        let c = v(it.x, 0.0, -it.s);
        m.lathe(c, &[(0.32, 0.0), (0.30, 0.05), (0.05, 0.1), (0.05, 1.04), (0.45, 1.05), (0.45, 1.1), (0.0, 1.1)], 16, |k| if k >= 4 { [TERRA, TEAL][i % 2] } else { CHROME });
        // A tub of popcorn, and as much of it beside the tub.
        m.lathe(c + v(0.1, 1.1, 0.1), &[(0.11, 0.0), (0.15, 0.3), (0.0, 0.3)], 8, |_| TERRA);
        for k in 0..16 {
            let r = |j: i32| rand(k + i as i32 * 20 + 2980, j);
            let (a, far) = (r(1) * TAU, r(2) * if k < 9 { 0.12 } else { 0.34 });
            m.sphere(c + v(0.1 + a.cos() * far, if k < 9 { 1.43 } else { 1.13 }, 0.1 + a.sin() * far), Vec3::splat(0.035), (3, 5), |_, _| 0xFFF0BC);
        }
    }
    for (i, it) in BOOTHS.into_iter().enumerate() {
        let (c, side) = (v(it.x, 0.0, -it.s), it.x.signum());
        m.rod(c, c + Vec3::Y * 0.74, 0.07, 7, CHROME).cube(c + Vec3::Y * 0.76, v(2.5, 0.07, 0.95), 0x9A6A48).cube(c + Vec3::Y * 0.76, v(2.54, 0.04, 0.99), CHROME);
        for k in [-1.0f32, 1.0] {
            m.cube(c + v(0.0, 0.24, k * 0.98), v(2.7, 0.44, 0.56), 0x8E4A34);
            m.cube(c + v(0.0, 0.5, k * 0.96), v(2.7, 0.12, 0.6), SEAT);
            for j in 0..6 {
                m.cube(c + v(-1.125 + j as f32 * 0.45, 0.82, k * 1.24), v(0.44, 0.62, 0.12), if j % 2 == 0 { SEAT } else { 0xD8794F });
            }
        }
        let r = |k: i32| rand(i as i32 + 2950, k);
        for k in 0..2 {
            let at = c + v(-side * (0.2 + r(k) * 0.7), 0.8, (k as f32 - 0.5) * 0.45);
            m.lathe(at, &[(0.05, 0.0), (0.065, 0.2), (0.0, 0.2)], 7, |_| [TEAL, PLASTER, TERRA][(i + k as usize) % 3]);
        }
        m.cube(c + v(side * 0.9, 0.86, 0.0), v(0.12, 0.13, 0.2), CHROME);
        if i % 2 == 0 {
            let at = c + v(side * 0.2, 0.8, 0.12);
            m.cube(at + Vec3::Y * 0.02, v(0.42, 0.04, 0.3), TERRA).rod(at + v(-0.16, 0.07, 0.0), at + v(0.16, 0.07, 0.0), 0.045, 6, 0xB5603A);
        }
    }
}

/// The house as one sees it from the lot, with the projectionist's place on the roof.
fn outside(m: &mut Shape) {
    let (w, front, back) = (HOUSE.0, -HOUSE.1, -HOUSE.2);
    let top = HIGH + 0.6;
    for side in [-1.0f32, 1.0] {
        // Only their outer halves: the inside is painted on its own.
        m.cube(v(side * (w + 0.16), top / 2.0, (front + back) / 2.0), v(0.28, top, back - front + 0.6), PLASTER);
        m.cube(v(side * (w + 0.2), 0.5, (front + back) / 2.0), v(0.3, 1.0, back - front + 0.64), TERRA);
        // The front beside the way in: a low wall, a window, and what is over it.
        let (inner, outer) = (DOOR, w);
        let (c, wide) = (side * (inner + outer) / 2.0, outer - inner);
        m.cube(v(c, 0.5, front - 0.05), v(wide, 1.0, 0.5), TERRA);
        m.cube(v(c, 1.05, front - 0.1), v(wide + 0.1, 0.12, 0.7), BRASS);
        m.cube(v(c, (3.0 + top) / 2.0, front - 0.05), v(wide, top - 3.0, 0.5), PLASTER);
        for x in [inner + 0.5, outer - 0.5] {
            m.cube(v(side * x, 2.0, front - 0.05), v(1.0, 2.0, 0.5), PLASTER);
        }
        for k in 1..4 {
            m.cube(v(side * (inner + 1.0 + (wide - 2.0) * k as f32 / 4.0), 2.05, front - 0.05), v(0.09, 1.9, 0.12), TEAL);
        }
        // An awning in stripes.
        for k in 0..12 {
            let (a, b) = (inner + 0.4 + k as f32 * (wide - 0.8) / 12.0, inner + 0.4 + (k + 1) as f32 * (wide - 0.8) / 12.0);
            let (a, b) = if side > 0.0 { (a, b) } else { (-b, -a) };
            let color = if k % 2 == 0 { TEAL } else { 0xF7EEDB };
            let p = |x: f32, out: f32, y: f32| v(x, y, front - 0.3 - out);
            // Its front is the side of the screen, so left and right change places.
            m.quad(p(b, 1.3, 3.4), p(a, 1.3, 3.4), p(a, 0.0, 3.95), p(b, 0.0, 3.95), color);
            m.quad(p(b, 0.0, 3.93), p(a, 0.0, 3.93), p(a, 1.3, 3.38), p(b, 1.3, 3.38), signs::fade(color, NIGHT, 0.45));
            m.quad(p(b, 1.3, 3.16), p(a, 1.3, 3.16), p(a, 1.3, 3.4), p(b, 1.3, 3.4), color);
        }
        for x in [5.55f32, 15.35] {
            m.cube(v(side * x, 2.5, front - 0.42), v(0.4, 5.0, 0.24), TEAL).cube(v(side * x, 4.62, front - 0.44), v(0.54, 0.16, 0.34), BRASS).cube(v(side * x, 0.2, front - 0.44), v(0.54, 0.4, 0.34), BRASS);
            m.rod(v(side * x, 4.2, front - 0.5), v(side * x, 4.2, front - 0.8), 0.03, 5, BRASS);
            m.glowing().sphere(v(side * x, 4.22, front - 0.86), Vec3::splat(0.17), (6, 8), |_, _| BULB).lit();
        }
        m.cube(v(side * DOOR, DOOR_HIGH / 2.0, front - 0.05), v(0.4, DOOR_HIGH, 0.7), BRASS);
    }
    m.cube(v(0.0, (DOOR_HIGH + top) / 2.0, front - 0.05), v(DOOR * 2.0, top - DOOR_HIGH, 0.5), PLASTER);
    m.cube(v(0.0, 4.95, front - 0.34), v(w * 2.0 + 0.3, 0.36, 0.14), TERRA).cube(v(0.0, 4.74, front - 0.36), v(w * 2.0 + 0.3, 0.07, 0.18), BRASS);
    m.cube(v(0.0, top / 2.0, back + 0.16), v(w * 2.0 + 0.6, top, 0.3), PLASTER);
    m.cube(v(0.0, 0.5, back + 0.2), v(w * 2.0 + 0.64, 1.0, 0.32), TERRA);
    // The roof reaches over the front.
    m.cube(v(0.0, top + 0.2, (front + back) / 2.0 - 0.7), v(w * 2.0 + 1.6, 0.4, back - front + 2.4), TEAL);
    m.glowing().cube(v(0.0, top + 0.04, front - 1.92), v(w * 2.0 + 1.5, 0.09, 0.06), GOLD).lit();
    // Its sign, towards the lot and the screen.
    let mut sign = Shape::new();
    signs::fascia(&mut sign, Vec3::ZERO, (13.0, 2.0), &signs::Front { way: 1, face: Face::Cinema, name: "SNACK BAR", under: "HOT BUTTER, COLD TIRES", icon: Icon::Cup, color: MINT }, BRASS);
    m.add(&sign, Transform::from_xyz(0.0, top + 1.45, front - 1.7).with_rotation(Quat::from_rotation_y(PI)));
    // On the way in from the highway one sees its back.
    let mut sign = Shape::new();
    neon(&mut sign, Face::Tube, "SNACKS ON THE OTHER SIDE", v(8.0, 4.4, 0.34), 1.2, 12.6, 0x2B7A78);
    write(&mut sign, Face::Road, "THIS IS THE BACK OF A SNACK BAR", v(8.0, 3.3, 0.34), 0.62, 11.6, 0x8A6A50);
    // An arrow around the corner.
    sign.glowing().cube(v(9.0, 2.4, 0.36), v(8.0, 0.16, 0.05), GOLD).tri(v(13.0, 2.0, 0.38), v(14.2, 2.4, 0.38), v(13.0, 2.8, 0.38), GOLD).lit();
    // Where things are carried in that are not on the boards.
    sign.cube(v(-10.6, 1.2, 0.36), v(1.5, 2.4, 0.1), 0x4A6272).cube(v(-10.6, 2.55, 0.5), v(1.8, 0.1, 0.4), BRASS).sphere(v(-10.1, 1.1, 0.44), Vec3::splat(0.06), (4, 6), |_, _| CHROME);
    sign.glowing().sphere(v(-10.6, 2.84, 0.46), Vec3::splat(0.14), (5, 8), |_, _| BULB).lit();
    for (x, y, color) in [(-13.6f32, 0.0f32, TERRA), (-13.0, 0.0, TEAL), (-13.3, 0.46, 0xF2C96B)] {
        sign.cube(v(x, y + 0.23, 0.64), v(0.5, 0.44, 0.44), color);
    }
    for x in [-15.3f32, -5.4, 0.8, 15.3] {
        sign.cube(v(x, 2.7, 0.36), v(0.44, 5.4, 0.14), TEAL);
    }
    m.add(&sign, Transform::from_xyz(0.0, 0.0, back));
    // Where the films come from: two eyes, and somebody's silhouette.
    let c = v(0.0, top + 0.4, front + 5.4);
    m.cube(c + Vec3::Y * 2.2, v(11.0, 4.4, 7.0), 0xD9CCB2).cube(c + Vec3::Y * 4.5, v(11.8, 0.36, 7.8), TERRA);
    m.cube(c + v(0.0, 3.2, -3.52), v(9.0, 1.6, 0.1), NIGHT);
    // A rim around the roof, and machines that keep the cheese in one piece.
    let (deep, z) = (back - front + 2.4, (front + back) / 2.0 - 0.7);
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * (w + 0.66), top + 0.55, z), v(0.28, 0.4, deep), PLASTER);
        let at = v(side * 10.4, top + 0.4, front + 11.0);
        m.cube(at + Vec3::Y * 0.6, v(2.4, 1.2, 1.8), POST).cube(at + v(0.0, 1.24, 0.0), v(2.6, 0.12, 2.0), 0x54636F).cube(at + v(-side * 2.2, 0.35, 0.0), v(2.2, 0.5, 0.6), 0x8E9AA6);
        for k in 0..5 {
            m.cube(at + v(0.0, 0.25 + k as f32 * 0.18, 0.92), v(1.9, 0.08, 0.06), 0x2C3E4C);
        }
    }
    m.cube(v(0.0, top + 0.55, z + deep / 2.0 - 0.14), v(w * 2.0 + 1.6, 0.4, 0.28), PLASTER);
    for side in [-1.0f32, 1.0] {
        let at = c + v(side * 2.4, 3.2, -3.6);
        let mut eye = Shape::new();
        eye.lathe(Vec3::ZERO, &[(0.5, 0.0), (0.5, 0.18), (0.36, 0.18), (0.32, 0.05)], 16, |_| BRASS);
        eye.glowing().lathe(Vec3::Y * 0.06, &[(0.33, 0.0), (0.0, 0.01)], 16, |_| 0xFFFBE8);
        m.add(&eye, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
    }
    m.lathe(c + v(4.0, 4.6, 1.5), &[(0.3, 0.0), (0.3, 1.4), (0.5, 1.5), (0.0, 2.0)], 10, |_| POST);
    // Posts that stop cars.
    for i in 0..7 {
        let at = v((i as f32 - 3.0) * 1.6, 0.0, front - 0.9);
        m.lathe(at, &[(0.16, 0.0), (0.16, 0.7), (0.2, 0.74), (0.2, 0.86), (0.0, 0.95)], 10, |i| if i > 1 { BRASS } else { TEAL });
    }
}

pub fn crowd() -> Vec<Seat> {
    let who = |i: i32| Character::bystander(i as u32 * 59 + 9301);
    let on = |i: usize, along: f32, k: f32, turn: f32| stand(BOOTHS[i].x + along, 0.56, BOOTHS[i].s - k * 0.9, turn);
    let gordy = Character::from_text("body=tall; skin=plain:peach; hair=short:blond; hat=visor:mint/cream; top=argyle:mint/navy; bottoms=chinos:stone/stone; shoes=golf:cream/ink");
    vec![
        // On the bench that has the screen in the window, who has an opinion on it, and two who have not looked at it yet.
        Seat::new(who(2), on(3, -0.4, 1.0, 0.0), Way::Sit).with(Holds::Cup), Seat::new(who(3), on(3, -0.4, -1.0, PI), Way::Sit).with(Holds::Cup),
        Seat::new(who(4), on(5, -0.2, 1.0, 0.0), Way::Sit), Seat::new(who(5), on(1, 0.3, 1.0, 0.0), Way::Sit).with(Holds::Cup),
        // The one who has been reading the same line for an hour, and those who wait behind.
        Seat::new(who(9), stand(-7.3, 0.012, -220.5, -1.3), Way::Any), Seat::new(who(10), stand(-5.5, 0.012, -221.2, 1.6), Way::Call),
        Seat::new(gordy, stand(3.4, 0.012, -225.6, PI), Way::Any), Seat::new(who(6), stand(-1.2, 0.012, -226.6, PI + 0.2), Way::Call), Seat::new(who(7), stand(-6.0, 0.012, -226.4, PI - 0.2), Way::Any).with(Holds::Cup),
        // The projectionist, who is not up there right now.
        Seat::new(who(8), stand(-10.0, 0.012, -230.6, -0.7), Way::Nod).with(Holds::Cup),
    ]
}

/// Wipes the same place on the counter, and looks up when the bell rings.
fn wipes(t: f32) -> Pose {
    let mut pose = Pose::default();
    let rub = (t * 3.2).sin();
    pose.arm(1.0, 0.62 + rub * 0.05, 0.10 + rub * 0.16, 0.7);
    pose.arm(-1.0, 0.5, 0.12, 0.6);
    pose.turn(Joint::Torso, Quat::from_rotation_x(-0.16) * Quat::from_rotation_y(rub * 0.05));
    pose.turn(Joint::Head, Quat::from_rotation_y((t * 0.37).sin() * 0.5) * Quat::from_rotation_x((t * 0.21).sin() * 0.12));
    pose
}

/// Half as fast as the music would like.
fn sways(t: f32) -> Pose {
    crate::people::rig::sprinkler(t * 0.5)
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: &Ground) {
    let staff: [(&str, f32, fn(f32) -> Pose); 2] = [
        ("body=regular; skin=plain:honey; hair=curls:silver; hat=visor:teal/amber; top=scoop:cream/teal; bottoms=chinos:ink/ink; shoes=boots:black/amber", -2.6, wipes),
        ("body=tall; skin=plain:chestnut; hair=short:ink; hat=paper:cream/mint; top=scoop:mint/cream; bottoms=chinos:navy/navy; shoes=boots:black/amber", 7.4, sways),
    ];
    for (i, (text, x, step)) in staff.into_iter().enumerate() {
        let spot = commands.spawn((tag.clone(), stand(x, 0.012, COUNTER.s - 1.3, 0.0), Visibility::default())).id();
        let person = rig::spawn(commands, meshes, ink, &Character::from_text(text), spot, 0, None, false);
        commands.entity(person).insert(Moves(How::Dance { step, phase: i as f32 }));
    }
}

/// The kettle in the glass box.
pub(super) fn moving() -> Vec<(Shape, Transform, How)> {
    let mut kettle = Shape::new();
    kettle.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.2, 0.02), (0.24, 0.2), (0.16, 0.28), (0.0, 0.3)], 10, |i| if i == 2 { BRASS } else { CHROME });
    let home = Transform::from_xyz(-5.6, COUNTER.high + 0.95, -COUNTER.s);
    let mut all = vec![(kettle, home, How::Sway { home, wide: 0.18, speed: 1.4 })];
    for side in [-1.0f32, 1.0] {
        let mut fan = Shape::new();
        fan.lathe(Vec3::ZERO, &[(0.0, -0.1), (0.14, -0.06), (0.16, 0.08), (0.05, 0.14), (0.03, 0.4), (0.0, 0.4)], 10, |_| BRASS);
        for k in 0..4 {
            let mut blade = Shape::new();
            blade.cube(v(0.85, 0.0, 0.0), v(1.1, 0.03, 0.26), 0x8E5A3C);
            fan.add(&blade, Transform::from_rotation(Quat::from_rotation_y(k as f32 * FRAC_PI_2) * Quat::from_rotation_x(0.16)));
        }
        let home = Transform::from_xyz(side * 7.6, HIGH - 0.4, 222.9);
        all.push((lamplit(&fan.moved(|p| p + home.translation)).moved(|p| p - home.translation), home, How::Turn { home, speed: 1.5 }));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One face lit by the sun would be enough to put all of it into the shadows of the house.
    #[test]
    fn only_lamps_light_the_room() {
        let [inside, house] = build();
        println!("inside: {} triangles, the house: {}", inside.triangles(), house.triangles());
        assert!(inside.is_lamplit() && !house.is_lamplit());
    }
}
