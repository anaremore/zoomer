//! The buildings along the boulevard. Everyone faces +z, with their front at z = 0.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::{street::{CROSSING, CROSSINGS, palm}, *};
use crate::{
    art::Surface,
    scene::{CHROME, DARK, GLASS, PAINT, TEAL},
};

const STUCCO: [Rgb; 8] = [0xC9A58E, 0xB48F96, 0x8E9BA8, 0xD2B48C, 0x9A86A8, 0x86A39A, 0xBF8D70, 0xA8A0B0];
const TRIM: [Rgb; 4] = [0xF1D9B8, 0x5B4F75, 0x3E6E70, 0x7A4C50];
const BRICK: [Rgb; 3] = [0x8C5850, 0x7C4C4A, 0x9A655A];
const LIT: [Rgb; 4] = [0xFFD890, 0xFFE7B8, 0xF5C070, 0xBFE8E0];
const UNLIT: Rgb = 0x2E2A4C;

/// Front of the buildings, from the middle of the road.
const FRONT: f32 = 19.4;

/// Everybody on the block has had a sign made by somebody else.
const SHOPS: [Front; 16] = [
    Front { way: 0, face: Face::Deco, name: "SPIN CYCLE LAUNDRY", under: "BACKSPIN ONLY", icon: Icon::Drop, color: CYAN },
    Front { way: 1, face: Face::Fat, name: "Fairway Fades", under: "BARBER   WALK-INS   SHANK-INS", icon: Icon::Drum, color: LIME },
    Front { way: 2, face: Face::Stencil, name: "FLAT LIE TIRES", under: "NEW   USED   MOSTLY ROUND", icon: Icon::Tire, color: AMBER },
    Front { way: 0, face: Face::Slab, name: "OUT OF BOUNDS", under: "BAIL BONDS   OPEN ALL NIGHT", icon: Icon::Bell, color: LIME },
    Front { way: 1, face: Face::Slab, name: "SAND TRAP LOANS", under: "EASY TO GET INTO", icon: Icon::Coin, color: AMBER },
    Front { way: 0, face: Face::Tube, name: "CLUB 9 IRON", under: "NO SPIKES ON THE DANCE FLOOR", icon: Icon::Star, color: VIOLET },
    Front { way: 2, face: Face::Script, name: "Lay-Up Mattress", under: "PLAY IT SAFE", icon: Icon::Bed, color: CYAN },
    Front { way: 0, face: Face::Block, name: "CADDY'S PHONES", under: "UNLOCKED   CRACKED   BOTH", icon: Icon::Phone, color: LIME },
    Front { way: 1, face: Face::Deco, name: "THE WATER HAZARD", under: "AQUARIUMS AND PLUMBING", icon: Icon::Fish, color: CYAN },
    Front { way: 2, face: Face::Comic, name: "GIMME DISCOUNT", under: "CLOSE ENOUGH IS GOOD ENOUGH", icon: Icon::Ticket, color: AMBER },
    Front { way: 1, face: Face::Fat, name: "Chip Shot Chicken", under: "CRISPY   LOW   SPINNING", icon: Icon::Leg, color: AMBER },
    Front { way: 0, face: Face::Script, name: "Nails by Tee", under: "ACRYLIC   GEL   TITANIUM", icon: Icon::Polish, color: VIOLET },
    Front { way: 1, face: Face::Cinema, name: "MADAME YIPS", under: "SEES YOUR NEXT PUTT. IS SORRY.", icon: Icon::Eye, color: VIOLET },
    Front { way: 2, face: Face::Block, name: "DOGLEG VET", under: "LEFT LEGS   RIGHT LEGS", icon: Icon::Paw, color: LIME },
    Front { way: 0, face: Face::Deco, name: "GREENSKEEPER HYDRO", under: "TOMATOES. REALLY.", icon: Icon::Tomato, color: LIME },
    Front { way: 1, face: Face::Fat, name: "Wedge Pizza", under: "PITCHED TO YOUR DOOR", icon: Icon::Pizza, color: AMBER },
];

/// A window with something behind it, and bars in front if the owner has been here long.
fn window(m: &mut Shape, x: (f32, f32), y: (f32, f32), light: Option<Rgb>, bars: bool) {
    let (cx, cy, w, h) = ((x.0 + x.1) / 2.0, (y.0 + y.1) / 2.0, x.1 - x.0, y.1 - y.0);
    m.cube(v(cx, cy, 0.0), v(w + 0.2, h + 0.2, 0.12), TRIM[0]);
    match light {
        Some(color) => m.glowing().cube(v(cx, cy, 0.04), v(w, h, 0.1), color).lit(),
        None => m.surface(Surface::Glass).cube(v(cx, cy, 0.04), v(w, h, 0.1), UNLIT).lit(),
    };
    m.cube(v(cx, y.0 - 0.13, 0.1), v(w + 0.3, 0.1, 0.26), TRIM[0]);
    if bars {
        let count = (w / 0.24).round().max(2.0) as i32;
        for i in 0..=count {
            m.cube(v(mix(x.0, x.1, i as f32 / count as f32), cy, 0.17), v(0.035, h + 0.1, 0.035), DARK);
        }
        for t in [0.12, 0.5, 0.88] {
            m.cube(v(cx, mix(y.0, y.1, t), 0.18), v(w + 0.12, 0.04, 0.03), DARK);
        }
    } else {
        m.cube(v(cx, cy, 0.10), v(0.06, h, 0.03), TRIM[0]);
    }
}

fn door(m: &mut Shape, x: f32, color: Rgb, barred: bool) {
    m.cube(v(x, 1.15, 0.0), v(1.3, 2.36, 0.14), TRIM[1]);
    m.cube(v(x, 1.1, 0.05), v(1.05, 2.2, 0.1), color);
    if barred {
        for i in 0..5 {
            m.cube(v(x - 0.4 + i as f32 * 0.2, 1.1, 0.13), v(0.035, 2.1, 0.035), DARK);
        }
        for y in [0.4, 1.2, 2.0] {
            m.cube(v(x, y, 0.14), v(1.0, 0.045, 0.03), DARK);
        }
    }
    m.glowing().cube(v(x, 2.62, 0.18), v(0.5, 0.16, 0.18), WARM).lit();
}

/// A shutter pulled down over a shop that is closed, and has been signed for it.
fn shutter(m: &mut Shape, x: (f32, f32), high: f32, seed: i32) {
    let (cx, w) = ((x.0 + x.1) / 2.0, x.1 - x.0);
    let slats = (high / 0.2) as i32;
    for i in 0..slats {
        let y = i as f32 * 0.2;
        let q = |y: f32, z: f32| [v(x.0, y, z), v(x.1, y, z)];
        let (a, b, c) = (q(y, 0.04), q(y + 0.15, 0.10), q(y + 0.2, 0.04));
        m.quad(a[0], a[1], b[1], b[0], 0x8A869C).quad(b[0], b[1], c[1], c[0], 0x6E6A86);
    }
    m.cube(v(cx, high + 0.12, 0.12), v(w + 0.2, 0.34, 0.34), STEEL);
    let text = any(&["B9", "FORE", "PAR 4", "BACK 9", "PUTT"], rand(seed, 4));
    let mut tag = Shape::new();
    write(&mut tag, Face::Comic, text, Vec3::ZERO, 2.0, w * 0.8, any(&[MINT, GOLD, VIOLET, CREAM], rand(seed, 5)));
    m.add(&tag, Transform::from_xyz(cx, high * 0.52, 0.115).with_rotation(Quat::from_rotation_z(0.08)));
}

fn awning(m: &mut Shape, x: (f32, f32), y: f32, colors: (Rgb, Rgb)) {
    let strips = ((x.1 - x.0) / 0.42).round() as i32;
    for i in 0..strips {
        let p = |i: i32| mix(x.0, x.1, i as f32 / strips as f32);
        let c = if i % 2 == 0 { colors.0 } else { colors.1 };
        let q = [v(p(i), y - 0.55, 1.3), v(p(i + 1), y - 0.55, 1.3), v(p(i + 1), y, 0.05), v(p(i), y, 0.05)];
        m.quad(q[0], q[1], q[2], q[3], c).quad(q[3], q[2], q[1], q[0], c);
        let drop = Vec3::Y * 0.24;
        m.quad(q[0] - drop, q[1] - drop, q[1], q[0], c);
    }
}

/// What stands on a flat roof: machines, pipes, a water tank, somebody's chair.
fn on_roof(m: &mut Shape, (w, d, h): (f32, f32, f32), seed: i32) {
    let r = |i: i32| rand(seed, i + 60);
    for i in 0..2 {
        let (x, z) = ((r(i) - 0.5) * w * 0.7, -d * (0.3 + 0.4 * r(i + 3)));
        m.cube(v(x, h + 0.55, z), v(1.5, 0.9, 1.2), CONCRETE[1]);
        m.lathe(v(x, h + 1.0, z), &[(0.45, 0.0), (0.45, 0.12), (0.0, 0.12)], 10, |_| DARK);
    }
    if r(9) > 0.72 {
        let c = v((r(10) - 0.5) * w * 0.5, h, -d * 0.6);
        for (x, z) in [(-0.8, -0.8), (0.8, -0.8), (0.8, 0.8), (-0.8, 0.8)] {
            m.rod(c + v(x, 0.0, z), c + v(x * 0.8, 2.6, z * 0.8), 0.07, 5, RUST);
        }
        m.lathe(c + Vec3::Y * 2.6, &[(1.3, 0.0), (1.35, 2.0), (1.45, 2.05), (0.0, 2.9)], 14, |_| 0x9A6A58);
    }
    m.rod(v(w * 0.38, h, -1.0), v(w * 0.38, h + 1.5, -1.0), 0.09, 6, STEEL);
}

/// Four walls with a flat roof and a parapet around it.
fn block(m: &mut Shape, (w, d, h): (f32, f32, f32), wall: Rgb, trim: Rgb) {
    m.cube(v(0.0, h / 2.0 - 0.5, -d / 2.0), v(w, h + 1.0, d), wall);
    let top = h + 0.35;
    for (c, size) in [
        (v(0.0, top, -0.05), v(w + 0.24, 0.7, 0.34)),
        (v(0.0, top, -d + 0.1), v(w + 0.24, 0.7, 0.34)),
        (v(-w / 2.0, top, -d / 2.0), v(0.3, 0.7, d)),
        (v(w / 2.0, top, -d / 2.0), v(0.3, 0.7, d)),
    ] {
        m.cube(c, size, trim);
    }
    m.cube(v(0.0, 0.22, 0.02), v(w + 0.06, 0.6, 0.12), trim);
}

/// One floor, a sign across the front, and glass or shutters below it.
fn shop(m: &mut Shape, it: &Front, w: f32, seed: i32) {
    let r = |i: i32| rand(seed, i);
    let (d, h) = (12.0 + r(1) * 5.0, 5.0 + r(2) * 1.3);
    let (wall, trim) = (any(&STUCCO, r(3)), any(&TRIM, r(4)));
    block(m, (w, d, h), wall, trim);
    let open = r(5) > 0.22;
    let at = if r(6) < 0.5 { -1.0 } else { 1.0 };
    door(m, at * w * 0.32, any(&[0x3E6E70, 0x6B4A3A, 0x5B4F75], r(7)), true);
    let glass = (-at * w * 0.44).min(at * w * 0.18)..(-at * w * 0.44).max(at * w * 0.18);
    if open {
        let light = any(&LIT, r(8));
        let half = (glass.start + glass.end) / 2.0;
        for x in [(glass.start, half - 0.15), (half + 0.15, glass.end)] {
            window(m, x, (0.8, 2.7), Some(light), r(9) > 0.3);
            // Goods in the window, dark against the light.
            for i in 0..5 {
                let tall = 0.25 + rand(seed + i, 30) * 0.6;
                m.cube(v(mix(x.0 + 0.3, x.1 - 0.3, i as f32 / 4.0), 0.8 + tall / 2.0, 0.09), v(0.3, tall, 0.03), any(&[0x5B4F75, 0x3E6E70, 0x8C5F48], rand(seed + i, 31)));
            }
        }
        let mut small = Shape::new();
        neon(&mut small, Face::Tube, any(&["OPEN", "24 HRS", "ATM", "ABIERTO"], r(10)), Vec3::ZERO, 0.62, 1.4, any(&[LIME, CYAN, AMBER], r(11)));
        m.add(&small, Transform::from_xyz(glass.end - 1.0, 2.2, 0.24));
        if r(12) > 0.5 {
            awning(m, (glass.start - 0.2, glass.end + 0.2), 3.35, (any(&[TEAL, 0x8C5F86, 0xC98B3A], r(13)), CREAM));
        }
    } else {
        shutter(m, (glass.start, glass.end), 2.8, seed);
    }
    // The sign. The dark board keeps the letters readable whatever is behind them.
    let y = h - 0.75;
    signs::fascia(m, v(0.0, y, 0.28), (w * 0.94, 1.8), it, trim);
    on_roof(m, (w, d, h), seed);
}

/// Three or four floors of windows, a fire escape, and shops nobody opened below.
fn tenement(m: &mut Shape, w: f32, seed: i32) {
    let r = |i: i32| rand(seed, i);
    let floors = 3 + (r(1) * 2.4) as i32;
    let (d, h) = (14.0, 0.9 + floors as f32 * 3.1);
    let brick = r(2) > 0.45;
    let wall = if brick { any(&BRICK, r(3)) } else { any(&STUCCO, r(3)) };
    block(m, (w, d, h), wall, any(&TRIM, r(4)));
    if brick {
        for i in 0..70 {
            let c = v((rand(seed + i, 11) - 0.5) * (w - 0.5), 0.8 + rand(seed + i, 12) * (h - 1.0), 0.01);
            m.cube(c, v(0.42, 0.14, 0.05), any(&BRICK, rand(seed + i, 13)));
        }
    }
    let across = (w / 2.7) as i32;
    for floor in 0..floors {
        let y = 1.0 + floor as f32 * 3.1;
        m.cube(v(0.0, y - 0.55, 0.04), v(w + 0.1, 0.18, 0.16), TRIM[0]);
        for i in 0..across {
            let x = (i as f32 - (across as f32 - 1.0) / 2.0) * 2.7;
            let n = seed * 40 + floor * 9 + i;
            if floor == 0 && i == across / 2 {
                door(m, x, 0x6B4A3A, true);
                continue;
            }
            let light = (rand(n, 1) > 0.5).then(|| any(&LIT, rand(n, 2)));
            window(m, (x - 0.62, x + 0.62), (y, y + 1.6), light, floor == 0 || rand(n, 3) > 0.75);
            if light.is_some() && rand(n, 4) > 0.6 {
                // Somebody watching.
                m.glowing();
                m.cube(v(x + 0.15, y + 0.5, 0.1), v(0.44, 0.5, 0.02), 0x4A3A5C).disc(v(x + 0.15, y + 0.95, 0.115), 0.17, 0x4A3A5C);
                m.lit();
            } else if rand(n, 5) > 0.7 {
                m.cube(v(x, y + 0.2, 0.4), v(0.8, 0.5, 0.7), 0x9A95A8);
            }
        }
    }
    // The fire escape zigzags up one side.
    let x = w * 0.5 - 1.7;
    for floor in 1..floors {
        let y = 0.7 + floor as f32 * 3.1;
        m.cube(v(x, y, 0.75), v(2.7, 0.08, 1.2), DARK);
        for i in 0..=9 {
            m.cube(v(x - 1.3 + i as f32 * 0.289, y + 0.5, 1.33), v(0.03, 0.95, 0.03), DARK);
        }
        m.cube(v(x, y + 1.0, 1.33), v(2.7, 0.05, 0.05), DARK);
        let way = if floor % 2 == 0 { 1.0 } else { -1.0 };
        for z in [0.45, 0.85] {
            m.rod(v(x - way, y - 3.0, z), v(x + way, y, z), 0.035, 4, DARK);
        }
    }
    on_roof(m, (w, d, h), seed);
}

/// The dingbat: flats on stilts over their own parking, with a name to live up to.
fn dingbat(m: &mut Shape, w: f32, seed: i32) {
    let r = |i: i32| rand(seed, i);
    let (d, h) = (15.0, 8.4);
    let wall = any(&STUCCO, r(1));
    m.cube(v(0.0, 5.7, -d / 2.0), v(w, 5.4, d), wall);
    m.cube(v(0.0, 1.5, -d + 2.0), v(w, 3.0, 4.0), wall);
    m.cube(v(0.0, h + 0.15, -d / 2.0), v(w + 0.5, 0.3, d + 0.5), TRIM[1]);
    for i in 0..=4 {
        m.rod(v(mix(-w / 2.0 + 0.3, w / 2.0 - 0.3, i as f32 / 4.0), 0.0, -0.4), v(mix(-w / 2.0 + 0.3, w / 2.0 - 0.3, i as f32 / 4.0), 3.0, -0.4), 0.09, 6, CHROME);
    }
    m.glowing().cube(v(0.0, 2.9, -5.0), v(w * 0.7, 0.08, 0.3), 0xBFE8E0).lit();
    let across = (w / 3.0) as i32;
    for floor in 0..2 {
        for i in 0..across {
            let x = (i as f32 - (across as f32 - 1.0) / 2.0) * 3.0;
            let n = seed * 31 + floor * 7 + i;
            let y = 3.7 + floor as f32 * 2.5;
            window(m, (x - 0.9, x + 0.9), (y, y + 1.2), (rand(n, 1) > 0.45).then(|| any(&LIT, rand(n, 2))), false);
        }
    }
    let name = any(&["The Bunker Arms", "Casa Bogey", "Putters Palms", "La Mulligan"], r(3));
    let mut sign = Shape::new();
    signs::shaded(&mut sign, Face::Script, name, Vec3::ZERO, 1.6, w * 0.7, (CREAM, DARK));
    m.add(&sign, Transform::from_xyz(-w * 0.08, 5.55, 0.08).with_rotation(Quat::from_rotation_z(0.03)));
    // A star over the name, as the law required in 1961.
    let c = v(w * 0.37, 6.2, 0.1);
    for i in 0..4 {
        let turn = Quat::from_rotation_z(i as f32 * PI / 4.0);
        let long = if i % 2 == 0 { 1.1 } else { 0.55 };
        m.add(Shape::new().cube(Vec3::ZERO, v(0.09, long * 2.0, 0.06), GOLD), Transform::from_translation(c).with_rotation(turn));
    }
    // Residents' parking.
    for (i, x) in [-w * 0.27, w * 0.2].into_iter().enumerate() {
parked(m, x, any(&[0x8C5F86, 0x4F7F62, 0xC98B5A], rand(seed + i as i32, 6)), i == 0);
    }
}

/// A car back in the shadows, sometimes under a cover: only as much of it as shows.
fn parked(m: &mut Shape, x: f32, paint: Rgb, covered: bool) {
    let at = Transform::from_xyz(x, 0.0, -5.5);
    let mut it = Shape::new();
    let color = if covered { 0xA9A9BC } else { paint };
    it.block((0.28, 0.86), (0.86, -2.1, 2.1), (0.80, -2.0, 2.0), color);
    it.block((0.86, 1.40), (0.78, -0.9, 1.6), (0.62, -0.2, 1.1), if covered { color } else { GLASS });
    it.cube(v(0.0, 1.41, 0.45), v(1.22, 0.05, 1.3), color);
    for side in [-1.0, 1.0] {
        for z in [-1.36, 1.36] {
            it.cube(v(side * 0.74, 0.28, z), v(0.2, 0.52, 0.56), 0x1A152B);
        }
        if !covered {
            it.cube(v(side * 0.6, 0.66, 2.08), v(0.34, 0.13, 0.06), 0x8C3A3A);
        }
    }
    m.add(&it, at);
}

/// A warehouse with a painting on it. See `mural`.
fn warehouse(m: &mut Shape, w: f32, seed: i32) {
    let (d, h) = (18.0, 8.2);
    block(m, (w, d, h), any(&STUCCO, rand(seed, 1)), TRIM[1]);
    let mut art = Shape::new();
    mural(&mut art, w - 1.6, h - 1.7, seed);
    m.add(&art, Transform::from_xyz(0.0, 0.85 + (h - 1.7) / 2.0, 0.06));
    for x in [-w * 0.3, 0.0, w * 0.3] {
        m.rod(v(x, h + 0.2, 0.0), v(x, h + 0.7, 1.3), 0.04, 4, DARK);
        m.glowing().cube(v(x, h + 0.62, 1.35), v(0.7, 0.1, 0.25), WARM).lit();
    }
    on_roof(m, (w, d, h), seed);
}

/// Paintings the size of a building, centered on the origin and facing +z.
pub fn mural(m: &mut Shape, w: f32, h: f32, which: i32) {
    let (hw, hh) = (w / 2.0, h / 2.0);
    let flat = |m: &mut Shape, x: (f32, f32), y: (f32, f32), z: f32, color: Rgb| {
        m.quad(v(x.0, y.0, z), v(x.1, y.0, z), v(x.1, y.1, z), v(x.0, y.1, z), color);
    };
    // Rays that end at the edge of the wall.
    let rays = |m: &mut Shape, c: Vec3, colors: [Rgb; 2]| {
        let edge = |a: f32| {
            let (x, y) = (a.cos(), a.sin());
            let far = |from: f32, way: f32, half: f32| if way.abs() < 1e-4 { f32::MAX } else { (half.copysign(way) - from) / way };
            let t = far(c.x, x, hw).min(far(c.y, y, hh));
            v(c.x + x * t, c.y + y * t, c.z)
        };
        for i in 0..64 {
            let (a, b) = (i as f32 / 64.0 * TAU, (i + 1) as f32 / 64.0 * TAU);
            m.tri(c, edge(a), edge(b), colors[(i / 2) % 2]);
        }
    };
    match which.rem_euclid(4) {
        0 => {
            // The holy ball: rays, wings and a banner.
            flat(m, (-hw, hw), (-hh, hh), 0.0, 0x3E6E70);
            rays(m, v(0.0, hh * 0.15, 0.01), [0x3E6E70, 0x4F8F8C]);
            let c = v(0.0, hh * 0.18, 0.03);
            let r = hh * 0.52;
            for side in [-1.0_f32, 1.0] {
                for k in 0..6 {
                    let a = 0.95 - k as f32 * 0.24;
                    let long = r * (3.0 - k as f32 * 0.3);
                    // One feather over the other, all of them behind the ball.
                    let c = c + Vec3::Z * (k as f32 * 0.003 - 0.01);
                    let tip = c + v(side * a.cos() * long, a.sin() * long * 0.75, 0.0);
                    let wide = v(0.0, r * 0.2, 0.0);
                    let q = [c - wide, tip - wide * 0.4, tip + wide * 0.4, c + wide];
                    let color = if k % 2 == 0 { CREAM } else { MINT };
                    if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], color) } else { m.quad(q[3], q[2], q[1], q[0], color) };
                }
            }
            m.disc(c + Vec3::Z * 0.01, r * 1.12, GOLD).disc(c + Vec3::Z * 0.02, r, CREAM);
            for i in 0..19 {
                let a = i as f32 * 2.4;
                m.disc(c + v(a.cos(), a.sin(), 0.0) * r * 0.2 * (i as f32).sqrt() + Vec3::Z * 0.03, r * 0.07, 0xD8C4BE);
            }
            flat(m, (-hw * 0.82, hw * 0.82), (-hh * 0.88, -hh * 0.45), 0.07, DARK);
            write(m, Face::West, "IN PAR WE TRUST", v(0.0, -hh * 0.66, 0.08), hh * 0.44, hw * 1.5, GOLD);
        }
        1 => {
            // The boss, four times life size, in shades with the course in them.
            flat(m, (-hw, hw), (-hh, hh), 0.0, 0x6E4E88);
            rays(m, v(-hw * 0.35, -hh * 0.1, 0.01), [0x6E4E88, 0x8563A0]);
            let c = v(-hw * 0.35, hh * 0.08, 0.02);
            let r = hh * 0.5;
            let p = |x: f32, y: f32, z: f32| c + v(x * r, y * r, z);
            // Shoulders in argyle.
            m.quad(p(-1.8, -2.1, 0.0), p(1.8, -2.1, 0.0), p(0.9, -0.95, 0.0), p(-0.9, -0.95, 0.0), MINT);
            for i in 0..5 {
                let (x, y) = (-1.0 + i as f32 * 0.5, -1.6);
                m.quad(p(x - 0.22, y, 0.01), p(x, y - 0.38, 0.01), p(x + 0.22, y, 0.01), p(x, y + 0.38, 0.01), if i % 2 == 0 { CREAM } else { GOLD });
            }
            m.quad(p(-0.35, -1.2, 0.015), p(0.35, -1.2, 0.015), p(0.35, -0.6, 0.015), p(-0.35, -0.6, 0.015), 0x7A4A3A);
            m.disc(p(0.0, 0.0, 0.02), r * 0.95, 0x94593F);
            // Visor, shades and an unimpressed mouth.
            m.quad(p(-0.98, 0.28, 0.03), p(0.98, 0.28, 0.03), p(0.86, 0.72, 0.03), p(-0.86, 0.72, 0.03), CREAM);
            m.quad(p(-1.25, 0.16, 0.035), p(1.25, 0.16, 0.035), p(1.0, 0.36, 0.035), p(-1.0, 0.36, 0.035), GOLD);
            for side in [-1.0, 1.0] {
                let x = side * 0.42;
                m.quad(p(x - 0.36, -0.22, 0.04), p(x + 0.36, -0.22, 0.04), p(x + 0.4, 0.12, 0.04), p(x - 0.4, 0.12, 0.04), DARK);
                m.quad(p(x - 0.3, -0.18, 0.045), p(x - 0.1, -0.18, 0.045), p(x + 0.12, 0.08, 0.045), p(x - 0.08, 0.08, 0.045), CYAN);
            }
            m.quad(p(-0.3, -0.58, 0.03), p(0.3, -0.52, 0.03), p(0.3, -0.45, 0.03), p(-0.3, -0.5, 0.03), 0x4A2C28);
            write(m, Face::Fat, "BIG", v(hw * 0.42, hh * 0.48, 0.03), hh * 0.8, hw * 0.95, GOLD);
            write(m, Face::Fat, "BIRDIE", v(hw * 0.42, -hh * 0.12, 0.03), hh * 0.8, hw * 1.0, CREAM);
            write(m, Face::Deco, "MAYOR OF THE BACK NINE", v(hw * 0.42, -hh * 0.6, 0.03), hh * 0.26, hw * 1.0, MINT);
        }
        2 => {
            // A lowrider under a very large moon.
            flat(m, (-hw, hw), (-hh, hh), 0.0, 0x34417A);
            for (r, color) in [(0.86, 0x44528C), (0.7, 0x5C6AA6), (0.55, CREAM)] {
                m.disc(v(hw * 0.3, hh * 0.1, 0.01 + (1.0 - r) * 0.02), hh * r, color);
            }
            for i in 0..5 {
                let (x, tall) = (-hw * 0.85 + i as f32 * hw * 0.3, hh * (0.9 + rand(i, which) * 0.5));
                m.quad(v(x, -hh, 0.03), v(x + 0.14, -hh, 0.03), v(x + 0.1, tall - hh * 0.4, 0.03), v(x + 0.04, tall - hh * 0.4, 0.03), 0x1E2A4C);
                for k in 0..7 {
                    let a = k as f32 * PI / 6.0;
                    let c = v(x + 0.07, tall - hh * 0.4, 0.03);
                    let (d, e) = (v(a.cos(), a.sin() * 0.7, 0.0) * hh * 0.35, v(-a.sin(), a.cos(), 0.0) * 0.1);
                    m.tri(c - e, c + d, c + e, 0x1E2A4C).tri(c + e, c + d, c - e, 0x1E2A4C);
                }
            }
            flat(m, (-hw, hw), (-hh, -hh * 0.62), 0.04, 0x232B55);
            let l = hw * 0.55;
            let p = |x: f32, y: f32| v(hw * 0.12 + x * l, -hh * 0.55 + (y + 0.12 * x) * hh, 0.05);
            m.quad(p(-1.0, 0.0), p(1.0, 0.0), p(1.0, 0.3), p(-1.0, 0.3), 0x17A398);
            m.quad(p(-0.45, 0.3), p(0.6, 0.3), p(0.42, 0.56), p(-0.2, 0.56), 0x17A398);
            let glass = |x: f32, y: f32| p(x, y) + Vec3::Z * 0.004;
            m.quad(glass(-0.32, 0.31), glass(0.5, 0.31), glass(0.37, 0.51), glass(-0.16, 0.51), DARK);
            for x in [-0.62, 0.62] {
                let c = p(x, -0.02) + Vec3::Z * 0.01;
                m.disc(c, hh * 0.17, DARK).disc(c + Vec3::Z * 0.01, hh * 0.12, CREAM).disc(c + Vec3::Z * 0.02, hh * 0.08, GOLD);
            }
            write(m, Face::Fat, "Low and slow, except on greens", v(0.0, -hh * 0.83, 0.06), hh * 0.26, w * 0.9, AMBER);
        }
        _ => {
            // Argyle from end to end, and the name of the block.
            flat(m, (-hw, hw), (-hh, hh), 0.0, 0x2F6B55);
            let (nx, ny) = ((w / 1.9) as i32, 2);
            for i in 0..nx {
                for j in 0..ny {
                    let c = v(mix(-hw, hw, (i as f32 + 0.5) / nx as f32), mix(-hh, hh, (j as f32 + 0.5) / ny as f32), 0.01);
                    let (a, b) = (hw / nx as f32, hh / ny as f32);
                    m.quad(c - Vec3::X * a, c - Vec3::Y * b, c + Vec3::X * a, c + Vec3::Y * b, [MINT, 0x4F9478][((i + j) % 2) as usize]);
                }
            }
            flat(m, (-hw * 0.88, hw * 0.88), (-hh * 0.5, hh * 0.5), 0.03, DARK);
            write(m, Face::Slab, "THE BACK NINE", v(0.0, hh * 0.1, 0.04), hh * 0.72, hw * 1.65, CREAM);
            write(m, Face::Deco, "CAR CLUB   EST. LAST TUESDAY", v(0.0, -hh * 0.3, 0.04), hh * 0.25, hw * 1.6, GOLD);
        }
    }
}

// -------------------------------------------------------------- One of each kind

/// The corner everything on the block happens in front of.
fn liquor(m: &mut Shape) {
    let (w, d, h) = (17.0, 15.0, 5.4);
    block(m, (w, d, h), 0xD2B48C, 0x3E6E70);
    door(m, 0.0, 0x3E6E70, true);
    for (x, n) in [((-7.6, -4.6), 0), ((-4.2, -1.2), 1), ((1.2, 4.2), 2), ((4.6, 7.6), 3)] {
        window(m, x, (0.8, 2.9), Some(LIT[1]), true);
        // Bottles on two shelves.
        m.glowing();
        for row in 0..2 {
            let y = 0.85 + row as f32 * 1.0;
            for i in 0..9 {
                let c = mix(x.0 + 0.2, x.1 - 0.2, i as f32 / 8.0);
                let color = any(&[0x4F7F62, 0xB0702E, 0x6E4E88, 0x3E6E70], rand(n * 20 + i, row));
                m.cube(v(c, y + 0.24, 0.1), v(0.15, 0.48, 0.02), color).cube(v(c, y + 0.56, 0.1), v(0.05, 0.2, 0.02), color);
            }
        }
        m.lit();
    }
    m.cube(v(0.0, 4.35, 0.3), v(w * 0.96, 1.9, 0.7), DARK);
    neon(m, Face::Block, "TRIPLE BOGEY", v(-1.0, 4.6, 0.67), 1.6, 9.6, LIME);
    neon(m, Face::Script, "Liquor", v(6.0, 4.62, 0.67), 1.7, 3.6, WARM);
    neon(m, Face::Tube, "ICE    SNACKS    TEES    EXCUSES", v(0.0, 3.72, 0.67), 0.66, 14.0, AMBER);
    m.glowing();
    signs::icon(m, Icon::Soda, v(-7.1, 4.4, 0.69), 1.3, (AMBER, DARK));
    m.lit();
    signs::bulbs(m, v(0.0, 4.35, 0.66), (w * 0.94, 1.76), 0.8, 0.07, &[WARM, AMBER]);
    m.glowing().cube(v(0.0, 3.3, 0.68), v(w * 0.96, 0.07, 0.06), CYAN).lit();
    // The pole sign on the corner: an arrow bent round to the door.
    let x = -w / 2.0 - 1.6;
    m.rod(v(x, 0.0, 0.6), v(x, 11.0, 0.6), 0.2, 8, STEEL);
    m.cube(v(x, 9.4, 0.6), v(3.6, 3.4, 0.5), 0x3E6E70);
    for face in [0.0, PI] {
        let mut board = Shape::new();
        signs::tube(&mut board, v(0.0, 0.0, 0.27), (3.6, 3.4), Corner::Round(0.4), 0.12, 0.06, LIME);
        neon(&mut board, Face::Script, "Liquor", v(0.0, 0.75, 0.29), 1.5, 2.9, LIME);
        neon(&mut board, Face::Tube, "COLD", v(0.0, -0.3, 0.29), 1.1, 2.4, CYAN);
        neon(&mut board, Face::Tube, "WARM TOO", v(0.0, -1.1, 0.29), 0.6, 2.6, AMBER);
        m.add(&board, Transform::from_xyz(x, 9.4, 0.6).with_rotation(Quat::from_rotation_y(face)));
    }
    m.glowing();
    for i in 0..9 {
        let a = PI + i as f32 / 8.0 * FRAC_PI_2 * 1.15;
        m.sphere(v(x + 2.3 + a.cos() * 2.3, 7.6 + a.sin() * 1.9, 0.6), Vec3::splat(0.14), (5, 7), |_, _| if i % 2 == 0 { AMBER } else { WARM });
    }
    m.lit();
    // An ice chest by the wall.
    m.cube(v(6.9, 1.0, 0.9), v(2.4, 2.0, 0.9), 0xA9C7C0);
    write(m, Face::Slab, "ICE", v(6.9, 1.2, 1.37), 0.9, 1.6, 0x34417A);
    on_roof(m, (w, d, h), 5);
}

fn pawn(m: &mut Shape) {
    let (w, d, h) = (15.0, 14.0, 5.6);
    block(m, (w, d, h), 0x9A655A, TRIM[0]);
    door(m, 5.4, 0x6B4A3A, true);
    for x in [(-6.9, -3.2), (-2.8, 0.9), (1.3, 4.2)] {
        window(m, x, (0.8, 2.9), Some(LIT[0]), true);
        // Pledged and never collected: clubs, a guitar, a trophy.
        m.glowing();
        for i in 0..6 {
            let c = mix(x.0 + 0.3, x.1 - 0.3, i as f32 / 5.0);
            m.rod(v(c, 0.9, 0.11), v(c + 0.18, 2.4, 0.11), 0.02, 3, 0x6B4A3A);
            m.cube(v(c - 0.06, 0.95, 0.11), v(0.24, 0.12, 0.02), 0x4A3A5C);
        }
        m.lit();
    }
    m.cube(v(0.0, 4.4, 0.25), v(w * 0.95, 1.8, 0.5), DARK);
    signs::tube(m, v(0.0, 4.4, 0.52), (w * 0.95, 1.8), Corner::Notch(0.25), 0.1, 0.05, AMBER);
    neon(m, Face::Slab, "SECOND SWING PAWN", v(0.6, 4.62, 0.54), 1.5, 11.6, AMBER);
    neon(m, Face::Tube, "WE BUY CLUBS.  WE HEARD YOU THROW THEM.", v(0.6, 3.82, 0.54), 0.6, 11.6, CYAN);
    // Three balls, on tees naturally.
    let x = -w / 2.0 + 1.6;
    m.rod(v(x, 4.8, 0.2), v(x, 6.4, 1.9), 0.06, 5, GOLD);
    for (dx, y) in [(-0.8, 6.9), (0.8, 6.9), (0.0, 5.6)] {
        m.glowing().sphere(v(x + dx, y, 1.9), Vec3::splat(0.52), (8, 12), |r, s| if (r + s) % 2 == 0 { AMBER } else { 0xF0AC34 }).lit();
        m.lathe(v(x + dx, y - 0.86, 1.9), &[(0.0, 0.0), (0.07, 0.2), (0.24, 0.4)], 8, |_| CREAM);
    }
    on_roof(m, (w, d, h), 8);
}

/// Two floors of doors around a car park, with a pool that is mostly leaves.
fn motel(m: &mut Shape) {
    let (w, d) = (44.0, 9.0);
    let back = -13.0;
    let wall = 0x86A39A;
    m.cube(v(0.0, 3.1, back - d / 2.0), v(w, 7.0, d), wall);
    m.cube(v(0.0, 6.75, back - d / 2.0 + 0.8), v(w + 0.6, 0.3, d + 2.4), CREAM);
    m.cube(v(0.0, 3.2, back + 0.85), v(w, 0.16, 1.8), CREAM);
    // A wing at the end, with the office.
    m.cube(v(-w / 2.0 + 3.5, 2.2, back + 5.0), v(7.0, 4.6, 10.0), 0xC9A58E);
    m.cube(v(-w / 2.0 + 3.5, 4.65, back + 5.0), v(7.6, 0.3, 10.6), CREAM);
    m.glowing().cube(v(-w / 2.0 + 3.5, 1.7, back + 10.0), v(4.6, 1.9, 0.12), LIT[1]).lit();
    neon(m, Face::Tube, "OFFICE", v(-w / 2.0 + 3.5, 3.5, back + 10.1), 0.9, 4.0, CYAN);
    let rooms = 11;
    for floor in 0..2 {
        let y = floor as f32 * 3.3;
        for i in 0..rooms {
            let x = mix(-w / 2.0 + 9.4, w / 2.0 - 2.0, i as f32 / (rooms - 1) as f32);
            let n = floor * 20 + i;
            let mut room = Shape::new();
            room.cube(v(-0.8, 1.05, 0.0), v(0.95, 2.1, 0.1), [GOLD, TEAL, 0x8C5F86][n as usize % 3]);
            room.glowing().cube(v(-0.8, 2.4, 0.1), v(0.22, 0.14, 0.14), WARM).lit();
            window(&mut room, (0.0, 1.5), (0.8, 2.0), (rand(n, 77) > 0.4).then(|| any(&LIT, rand(n, 78))), false);
            m.add(&room, Transform::from_xyz(x, y, back + 0.03));
        }
        for i in 0..=(w / 1.1) as i32 {
            let x = -w / 2.0 + i as f32 * 1.1;
            if floor == 1 {
                m.cube(v(x, y + 0.45, back + 1.7), v(0.04, 0.9, 0.04), CREAM);
            }
            if i % 5 == 0 {
                m.rod(v(x, y, back + 1.7), v(x, y + 3.3, back + 1.7), 0.06, 5, CREAM);
            }
        }
    }
    m.cube(v(0.0, 4.25, back + 1.7), v(w, 0.07, 0.07), CREAM);
    // Stairs.
    for i in 0..14 {
        m.cube(v(w / 2.0 - 1.0, 0.12 + i as f32 * 0.23, back + 5.4 - i as f32 * 0.27), v(1.5, 0.1, 0.32), CREAM);
    }
    // The pool, glowing for no one.
    let (px, pz) = (-4.0, -4.6);
    m.cube(v(px, 0.0, pz), v(10.4, 0.34, 5.6), CREAM);
    m.glowing().cube(v(px, 0.02, pz), v(9.4, 0.34, 4.6), 0x4FB8C4);
    for i in 0..9 {
        let c = v(px + (rand(i, 3) - 0.5) * 8.4, 0.195, pz + (rand(i, 4) - 0.5) * 3.8);
        m.quad(c + v(-0.5, 0.0, 0.05), c + v(0.0, 0.0, 0.14), c + v(0.5, 0.0, -0.05), c + v(0.0, 0.0, -0.1), 0xBFF0F0);
    }
    m.lit();
    for (x, z) in [(7.0, -2.0), (12.0, -2.6), (17.0, -2.2)] {
        let car = crate::bodywork::saloon(any(&[0x5C8FB8, 0xC98B5A, 0x8C5F86], rand(x as i32, 2)), x as u32 % 3, x as u32);
        m.add(&car, Transform::from_xyz(x, 0.0, z - 6.0).with_rotation(Quat::from_rotation_y(PI)));
    }
    for (x, tall) in [(-10.5, 9.0), (1.6, 11.5)] {
        let mut tree = Shape::new();
        palm(&mut tree, tall, x as i32);
        m.add(&tree, Transform::from_xyz(x, 0.0, -7.4));
    }
    // The sign: a boomerang of a thing with a ball bouncing along the top.
    let x = w / 2.0 + 0.6;
    m.rod(v(x - 1.3, 0.0, -0.9), v(x - 0.4, 13.0, -0.9), 0.22, 8, CREAM);
    m.rod(v(x + 1.9, 0.0, -0.9), v(x + 1.0, 14.0, -0.9), 0.22, 8, CREAM);
    for face in [0.0, PI] {
        let mut board = Shape::new();
        let q = [v(-4.4, -1.5, 0.25), v(3.6, -1.9, 0.25), v(4.6, 2.2, 0.25), v(-3.8, 1.6, 0.25)];
        board.quad(q[0], q[1], q[2], q[3], 0x6E4E88);
        let big = q.map(|p| p * v(1.05, 1.1, 0.4));
        board.quad(big[0], big[1], big[2], big[3], GOLD);
        neon(&mut board, Face::Script, "The Divot", v(0.1, 0.72, 0.29), 2.4, 6.6, CYAN);
        neon(&mut board, Face::Cinema, "MOTEL", v(0.1, -0.8, 0.29), 1.7, 5.4, AMBER);
        board.cube(v(0.0, -2.9, 0.1), v(6.0, 1.3, 0.2), DARK);
        neon(&mut board, Face::Tube, "VACANCY   COLOR TV", v(0.0, -2.62, 0.23), 0.62, 5.6, LIME);
        neon(&mut board, Face::Deco, "REPAIR YOUR ROOM ON LEAVING", v(0.0, -3.2, 0.23), 0.4, 5.6, WARM);
        m.add(&board, Transform::from_xyz(x, 10.2, -0.9).with_rotation(Quat::from_rotation_y(face)));
    }
    m.glowing();
    for i in 0..15 {
        let t = i as f32 / 14.0;
        let hop = ((t * 2.0).fract() * PI).sin() * 1.5 * (1.0 - t * 0.5);
        m.sphere(v(x - 4.2 + t * 8.2, 12.6 + hop + t * 0.5, -0.9), Vec3::splat(if i == 14 { 0.5 } else { 0.11 }), (6, 9), |_, _| if i == 14 { 0xFFF6E0 } else { AMBER });
    }
    m.lit();
}

/// Parked with its hatch open to the sidewalk.
fn taco_truck(m: &mut Shape) {
    m.cube(v(0.0, 1.75, -1.2), v(6.4, 2.5, 2.3), 0xE9A33C);
    m.cube(v(0.0, 0.75, -1.2), v(6.44, 0.5, 2.34), 0x3E6E70);
    m.cube(v(4.0, 1.25, -1.2), v(1.8, 1.5, 2.1), 0xE9A33C);
    m.surface(Surface::Glass).cube(v(4.3, 2.1, -1.2), v(1.1, 0.7, 1.95), GLASS).lit();
    m.cube(v(3.9, 2.52, -1.2), v(1.5, 0.12, 2.1), 0xE9A33C);
    for x in [-2.0, 3.6] {
        for z in [-0.15, -2.25] {
            let mut tire = Shape::new();
            tire.wheel(Vec3::ZERO, 0.44, 0.26, CHROME);
            m.add(&tire, Transform::from_xyz(x, 0.44, z).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
        }
    }
    // The hatch: light, a counter, and the cook.
    m.glowing().cube(v(-0.4, 2.0, -0.04), v(4.0, 1.2, 0.05), 0xFFE2A0);
    for i in 0..7 {
        m.cube(v(-2.1 + i as f32 * 0.55, 2.42, 0.0), v(0.3, 0.2, 0.03), any(&[0x4F7F62, 0xB0702E, 0x8C5F86], rand(i, 2)));
    }
    m.lit();
    m.cube(v(-0.4, 1.36, 0.25), v(4.2, 0.08, 0.6), CHROME);
    let q = [v(-2.4, 2.75, 1.2), v(1.6, 2.75, 1.2), v(1.6, 2.7, 0.0), v(-2.4, 2.7, 0.0)];
    m.quad(q[0], q[1], q[2], q[3], CREAM).quad(q[3], q[2], q[1], q[0], CREAM);
    awning(m, (-2.5, 1.7), 3.0, (0x3E6E70, CREAM));
    // On top, a taco the size of a mattress with a ball in it.
    let c = v(-0.4, 3.2, -1.2);
    for i in 0..10 {
        let (a, b) = (i as f32 / 10.0 * PI, (i + 1) as f32 / 10.0 * PI);
        let p = |a: f32, z: f32| c + v(a.cos() * 1.7, a.sin() * 1.15, z);
        for (z, face) in [(0.45, true), (-0.45, false)] {
            let (o, x, y) = (c + v(0.0, 0.0, z * 0.2), p(a, z), p(b, z));
            m.tri(o, x, y, if face { 0xF2C05A } else { 0xDDA544 }).tri(o, y, x, 0xDDA544);
        }
        m.blob(p((a + b) / 2.0, 0.0) * v(1.0, 0.99, 1.0), v(0.34, 0.24, 0.3), 0.3, i, if i % 2 == 0 { 0x6FAE4E } else { 0x8BC45C });
    }
    m.glowing().sphere(c + v(0.2, 1.35, 0.0), Vec3::splat(0.42), (7, 10), |_, _| 0xFFF6E0).lit();
    neon(m, Face::Fat, "Tacos Hoyo en Uno", v(-0.2, 1.05, 0.02), 0.72, 5.8, CREAM);
    m.cube(v(-0.4, 5.3, -1.2), v(4.6, 0.95, 0.16), DARK);
    m.rod(v(-2.3, 3.0, -1.2), v(-2.3, 5.0, -1.2), 0.05, 4, STEEL).rod(v(1.5, 3.0, -1.2), v(1.5, 5.0, -1.2), 0.05, 4, STEEL);
    signs::tube(m, v(-0.4, 5.3, -1.1), (4.6, 0.95), Corner::Round(0.2), 0.07, 0.04, AMBER);
    neon(m, Face::Fat, "Tacos", v(-1.35, 5.32, -1.08), 0.95, 2.0, LIME);
    neon(m, Face::Tube, "4 A PAR", v(0.8, 5.32, -1.08), 0.8, 1.9, WARM);
    // Stools, a trash barrel and a string of bulbs.
    for x in [-3.4, -4.4] {
        m.lathe(v(x, 0.0, 1.3), &[(0.22, 0.0), (0.04, 0.05), (0.04, 0.6), (0.2, 0.62), (0.2, 0.7), (0.0, 0.7)], 9, |_| TEAL);
    }
    m.glowing();
    for i in 0..14 {
        let t = i as f32 / 13.0;
        m.sphere(v(mix(-5.0, 3.0, t), 3.3 - (t * PI * 2.0).sin().abs() * 0.4, 1.7), Vec3::splat(0.08), (4, 6), |_, _| [WARM, LIME, CYAN, AMBER][i % 4]);
    }
    m.lit();
    m.rod(v(-5.0, 0.0, 1.7), v(-5.0, 3.35, 1.7), 0.04, 4, STEEL);
}

/// The landmark of the first straight: a ball the size of a house, with icing.
fn donuts(m: &mut Shape) {
    let (w, d, h) = (12.0, 9.0, 3.9);
    block(m, (w, d, h), CREAM, 0x8C5F86);
    for x in [(-5.2, -1.6), (1.6, 5.2)] {
        window(m, x, (0.9, 2.7), Some(LIT[1]), false);
        for i in 0..5 {
            m.ring(v(x.0 + 0.5 + i as f32 * 0.65, 1.3, 0.18), 0.17, 0.08, [0xC98B5A, 0x8C5F86, 0x6B4A3A][i % 3]);
        }
    }
    door(m, 0.0, 0x8C5F86, false);
    signs::board(m, v(0.0, 3.4, 0.22), (11.4, 1.25), Corner::Round(0.55), (0.2, 0.1), GOLD, 0x6A4A78);
    neon(m, Face::Fat, "Dimples Donuts", v(0.0, 3.42, 0.25), 1.35, 8.6, AMBER);
    m.glowing();
    for side in [-1.0, 1.0] {
        signs::icon(m, Icon::Tire, v(side * 5.0, 3.4, 0.25), 0.8, (0xFFB7A0, 0x6A4A78));
    }
    m.lit();
    let c = v(0.0, h + 5.0, -d / 2.0);
    for x in [-2.0, 2.0] {
        m.rod(v(x, h, -d / 2.0 - 1.5), c, 0.16, 6, STEEL).rod(v(x, h, -d / 2.0 + 1.5), c, 0.16, 6, STEEL);
    }
    // A ring of dough standing up, and a dimpled ball through the hole.
    let mut dough = Shape::new();
    let point = |i: usize, k: usize, thick: f32| {
        let (a, b) = (i as f32 / 36.0 * TAU, k as f32 / 14.0 * TAU);
        let out = 3.6 + b.cos() * thick;
        v(a.cos() * out, a.sin() * out, b.sin() * thick)
    };
    for i in 0..36 {
        for k in 0..14 {
            // The icing runs down the front in drips.
            let drip = 0.3 * (i as f32 * 1.7).sin();
            let front = (k as f32 + 0.5) / 14.0 * TAU;
            let iced = front.sin() > 0.12 + drip;
            let thick = if iced { 1.56 } else { 1.45 };
            let q = [point(i, k, thick), point(i + 1, k, thick), point(i + 1, k + 1, thick), point(i, k + 1, thick)];
            dough.quad(q[0], q[1], q[2], q[3], if iced { 0xB79AE0 } else { 0xD29A5C });
        }
    }
    for i in 0..60 {
        let (a, b) = (rand(i, 1) * TAU, 0.5 + rand(i, 2) * 2.1);
        let out = 3.6 + b.cos() * 1.58;
        let p = v(a.cos() * out, a.sin() * out, b.sin() * 1.58);
        let way = v(rand(i, 3) - 0.5, rand(i, 4) - 0.5, 0.1).normalize_or(Vec3::X) * 0.2;
        dough.rod(p - way, p + way, 0.07, 4, [AMBER, CYAN, LIME, CREAM][i as usize % 4]);
    }
    m.add(&dough, Transform::from_translation(c));
    m.glowing().sphere(c, Vec3::splat(2.0), (10, 16), |r, s| if (r + s) % 2 == 0 { 0xFFF6E0 } else { 0xEFE4CF }).lit();
}

/// The club's own garage: lights on, doors up, somebody always under a car.
fn customs(m: &mut Shape) {
    let (w, d, h) = (22.0, 13.0, 6.0);
    // Walls round an open front.
    m.cube(v(0.0, h / 2.0, -d + 0.2), v(w, h, 0.4), 0x5B7F78);
    for x in [-w / 2.0 + 0.2, 0.0, w / 2.0 - 0.2] {
        m.cube(v(x, h / 2.0, -d / 2.0), v(0.5, h, d), 0x7A9A90);
    }
    m.cube(v(0.0, h - 0.8, -0.2), v(w, 1.7, 0.6), 0x7A9A90);
    m.cube(v(0.0, h + 0.15, -d / 2.0), v(w + 0.5, 0.3, d + 0.5), CREAM);
    m.glowing().cube(v(0.0, 2.4, -d + 0.45), v(w - 1.0, 4.6, 0.06), 0xE8C98A);
    m.floor((-w / 2.0 + 0.4, w / 2.0 - 0.4), (-d + 0.5, 0.0), 0.02, 0xC9A978);
    for x in [-5.5, 5.5] {
        for z in [-3.5, -8.5] {
            m.cube(v(x, h - 1.0, z), v(6.0, 0.1, 0.3), 0xFFF6E0);
        }
    }
    // Shelves, tires and trophies, flat against the lit wall.
    for i in 0..22 {
        let x = mix(-w / 2.0 + 1.0, w / 2.0 - 1.0, i as f32 / 21.0);
        m.cube(v(x, 3.0 + rand(i, 3) * 0.2, -d + 0.52), v(0.4, 0.4 + rand(i, 1) * 0.6, 0.04), any(&[GOLD, 0x6B4A3A, 0x3E6E70, 0x5B4F75], rand(i, 2)));
    }
    m.cube(v(0.0, 2.65, -d + 0.55), v(w - 1.4, 0.1, 0.1), DARK).lit();
    for (x, n) in [(-w / 2.0 + 1.3, 5), (w / 2.0 - 1.3, 4), (1.2, 3)] {
        for i in 0..n {
            m.lathe(v(x, i as f32 * 0.26, -1.0), &[(0.25, 0.0), (0.42, 0.03), (0.42, 0.23), (0.25, 0.26), (0.2, 0.13)], 12, |_| 0x2E2743);
        }
    }
    m.cube(v(0.0, h - 0.85, 0.14), v(w * 0.94, 1.5, 0.14), DARK);
    neon(m, Face::Stencil, "BACK NINE CUSTOMS", v(0.0, h - 0.65, 0.23), 1.5, 18.0, LIME);
    neon(m, Face::Tube, "WE MAKE IT LOWER.  THEN IT GOES HIGHER.", v(0.0, h - 1.42, 0.23), 0.5, 17.0, WARM);
    for (x, paint, up) in [(-5.6, 0x8C5F86, 0.0), (5.6, 0xD9902E, 0.9)] {
        let mut car = super::crew::lowrider(paint, 2);
        if up == 0.0 {
            car.add(&crate::shade::shape(sim::Kind::Car, default()), Transform::IDENTITY);
        }
        m.add(&car, Transform::from_xyz(x, up, -5.8).with_rotation(Quat::from_rotation_y(PI)));
        if up > 0.0 {
            for z in [-7.2, -4.4] {
                m.cube(v(x, up / 2.0, z), v(1.9, up, 0.2), STEEL);
            }
        }
    }
}

/// Pumps under a canopy, and prices nobody can explain.
fn gas_station(m: &mut Shape) {
    m.cube(v(0.0, 5.2, -7.5), v(20.0, 0.9, 11.0), CREAM);
    m.cube(v(0.0, 5.2, -7.5), v(20.1, 0.4, 11.1), 0xD9902E);
    m.glowing();
    for x in [-6.0, 0.0, 6.0] {
        for z in [-10.0, -5.0] {
            m.cube(v(x, 4.73, z), v(2.4, 0.06, 1.0), 0xFFF6E0);
        }
    }
    m.lit();
    for x in [-7.0, 7.0] {
        for z in [-10.5, -4.5] {
            m.rod(v(x, 0.0, z), v(x, 4.8, z), 0.18, 8, CREAM);
        }
    }
    for x in [-4.0, 4.0] {
        m.cube(v(x, 0.1, -7.5), v(1.2, 0.24, 7.0), CONCRETE[2]);
        for z in [-9.4, -5.6] {
            m.cube(v(x, 1.15, z), v(0.7, 1.9, 0.9), 0xD9902E);
            m.glowing().cube(v(x, 1.65, z), v(0.72, 0.5, 0.6), CYAN).lit();
        }
    }
    let mut store = Shape::new();
    block(&mut store, (16.0, 8.0, 4.2), 0xC9A58E, 0xD9902E);
    for x in [(-7.0, -2.0), (2.0, 7.0)] {
        window(&mut store, x, (0.7, 2.7), Some(LIT[1]), true);
    }
    door(&mut store, 0.0, TEAL, false);
    neon(&mut store, Face::Deco, "MINI PART", v(0.0, 3.6, 0.1), 0.9, 8.0, LIME);
    m.add(&store, Transform::from_xyz(0.0, 0.0, -15.5));
    neon(m, Face::Block, "PAR 4 GAS", v(0.0, 5.2, -1.93), 1.1, 9.0, CYAN);
    let x = 11.6;
    m.rod(v(x, 0.0, -1.2), v(x, 7.8, -1.2), 0.2, 7, STEEL);
    for face in [0.0, PI] {
        let mut board = Shape::new();
        signs::board(&mut board, v(0.0, 0.0, 0.2), (3.5, 4.7), Corner::Round(0.35), (0.2, 0.14), 0xD9902E, DARK);
        for (i, line) in ["PAR 4", "REGULAR 4.99", "PREMIUM 5.99", "MULLIGAN 0.00"].iter().enumerate() {
            neon(&mut board, if i == 0 { Face::Block } else { Face::Tube }, line, v(0.0, 1.5 - i as f32 * 0.95, 0.23), if i == 0 { 1.1 } else { 0.62 }, 2.8, if i == 0 { CYAN } else { WARM });
        }
        m.add(&board, Transform::from_xyz(x, 7.4, -1.2).with_rotation(Quat::from_rotation_y(face)));
    }
}

/// An empty lot behind chain-link, with what empty lots grow.
fn lot(m: &mut Shape, w: f32, seed: i32) {
    chain_link(m, w, 2.6);
    m.floor((-w / 2.0, w / 2.0), (-17.0, -0.1), 0.0, 0x6A5B66);
    for i in 0..16 {
        let r = |k: i32| rand(seed * 7 + i, k);
        let c = v((r(1) - 0.5) * (w - 2.0), 0.0, -1.5 - r(2) * 14.0);
        match i % 4 {
            0 => {
                for k in 0..4 {
                    m.lathe(c + v(0.0, k as f32 * 0.25, 0.0), &[(0.22, 0.0), (0.4, 0.03), (0.4, 0.22), (0.22, 0.25), (0.18, 0.12)], 10, |_| 0x352D4E);
                }
            }
            1 => {
                m.surface(Surface::Leaves);
                m.blob(c + Vec3::Y * 0.2, v(0.6 + r(3) * 0.6, 0.5, 0.7), 0.6, seed + i, 0x7C7636);
                m.lit();
            }
            2 => {
                m.cube(c + Vec3::Y * 0.3, v(0.9, 0.6, 0.7), 0xA8845E);
            }
            _ => {
                m.rod(c, c + v(0.2, 1.4, 0.1), 0.03, 4, STEEL);
            }
        }
    }
    let which = seed.rem_euclid(3) as usize;
    let ad = [
        Ad { icon: Icon::Shovel, face: Face::Slab, big: "HURT IN A BUNKER?", mid: "WE GET YOU RELIEF", small: "CALL SHANK & HOOK, ATTORNEYS", colors: [0x34417A, 0x4A5A9A, PAINT, 0xE9B43A] },
        Ad { icon: Icon::Ball, face: Face::Comic, big: "LOST BALL?", mid: "It is ours.", small: "IT IS NOT LOST.   THE BACK NINE", colors: [0x2F6B55, 0x9ED9BE, PAINT, 0xE9B43A] },
        Ad { icon: Icon::Car, face: Face::Fat, big: "Putt drunk, walk home", mid: "YELLOW FLAG CABS", small: "THE TAXI IS A GOLF CART", colors: [0xB9782C, 0xD0934A, PAINT, 0xFFDC7A] },
    ][which];
    let mut board = Shape::new();
    signs::board(&mut board, v(0.0, 7.4, 0.18), (11.5, 5.0), Corner::Round(0.3), (0.3, 0.2), CREAM, ad.colors[0]);
    signs::poster(&mut board, v(0.0, 7.4, 0.2), (11.1, 4.6), &ad, which);
    for x in [-3.6, 3.6] {
        board.rod(v(x, 0.0, -0.4), v(x, 9.0, -0.4), 0.2, 7, RUST);
        board.glowing().cube(v(x, 4.7, 1.0), v(0.9, 0.14, 0.24), WARM).lit();
        board.rod(v(x, 4.8, 0.0), v(x, 4.7, 1.0), 0.04, 4, DARK);
    }
    m.add(&board, Transform::from_xyz(0.0, 0.0, -7.0));
}

/// Wire mesh between posts. Drawn as a wide weave, or it would only shimmer.
fn chain_link(m: &mut Shape, w: f32, h: f32) {
    let posts = (w / 3.0).ceil() as i32;
    for i in 0..=posts {
        let x = mix(-w / 2.0, w / 2.0, i as f32 / posts as f32);
        m.rod(v(x, 0.0, 0.0), v(x, h + 0.1, 0.0), 0.045, 5, 0xA9A9BC);
        m.rod(v(x, h, 0.0), v(x, h + 0.45, 0.3), 0.03, 4, 0xA9A9BC);
    }
    m.rod(v(-w / 2.0, h, 0.0), v(w / 2.0, h, 0.0), 0.035, 4, 0xA9A9BC);
    for y in [h + 0.2, h + 0.4] {
        m.rod(v(-w / 2.0, y, (y - h) * 0.66), v(w / 2.0, y, (y - h) * 0.66), 0.014, 3, 0xC9C9D6);
    }
    let step = 0.36;
    let count = ((w + h) / step) as i32;
    for i in 0..count {
        let x = -w / 2.0 - h + i as f32 * step;
        for way in [1.0, -1.0] {
            // Cut off where the fence ends.
            let p = |t: f32| if way > 0.0 { v(x + t, t, 0.0) } else { v(-x - t, t, 0.0) };
            let (from, to) = ((-w / 2.0 - x).max(0.0), (w / 2.0 - x).min(h));
            if to - from > 0.05 {
                let (a, b) = (p(from), p(to));
                let side = v(0.011, 0.0, 0.0);
                m.quad(a - side, a + side, b + side, b - side, 0x8F8CA6).quad(b - side, b + side, a + side, a - side, 0x8F8CA6);
            }
        }
    }
}

/// What stands where. Everything that has a place of its own: side, middle, width.
type Make = fn(&mut Shape);
const PLACES: [(f32, f32, f32, Make); 9] = [
    (1.0, 175.0, 20.0, liquor),
    (-1.0, 330.0, 16.0, donuts),
    (1.0, 700.0, 17.0, pawn),
    (-1.0, 1060.0, 50.0, motel),
    (1.0, 1058.0, 14.0, |m| taco_truck(m)),
    (1.0, 1480.0, 25.0, gas_station),
    (1.0, 2600.0, 26.0, customs),
    (-1.0, 2650.0, 20.0, liquor_too),
    (1.0, 1925.0, 16.0, |m| warehouse(m, 15.0, 1)),
];

/// The other branch, across from the garage.
fn liquor_too(m: &mut Shape) {
    let it = Front { way: 0, face: Face::Tube, name: "THE 10TH HOLE", under: "BAR   GRILL   ALIBIS", icon: Icon::Soda, color: CYAN };
    shop(m, &it, 18.0, 41);
}

pub(super) fn build(plot: &mut Plot) {
    for (side, s, _, make) in PLACES {
        let mut it = Shape::new();
        make(&mut it);
        plot.face(&it, side * FRONT, 0.05, s);
    }
    // What they throw on the wet street: signs, and light from under a roof.
    for (side, s, y, color) in [
        (1.0, 175.0, 4.6, LIME), (-1.0, 330.0, 8.0, VIOLET), (1.0, 700.0, 4.6, AMBER), (-1.0, 1060.0, 9.0, CYAN),
        (1.0, 1058.0, 5.3, LIME), (1.0, 1480.0, 5.0, CYAN), (1.0, 2600.0, 5.0, LIME), (-1.0, 2650.0, 4.6, CYAN),
    ] {
        plot.mirrored((side * (FRONT - 0.3), y, s), color);
    }
    for (x, s, reach) in [(17.6, 1058.0, 8.0), (20.5, 1480.0, 15.0), (18.6, 2594.5, 9.0), (18.6, 2605.5, 9.0)] {
        plot.lamp((x, 5.0, s), WARM, 0.4, reach);
    }
    let mut n = 0;
    for side in [-1.0_f32, 1.0] {
        let mut s = -300.0;
        let mut last = usize::MAX;
        while s < 3440.0 {
            n += 1;
            let r = |k: i32| rand(n + 100, k);
            let kind = [0, 0, 0, 1, 1, 2, 3, 4][(r(1) * 8.0) as usize];
            let w = [11.0 + r(2) * 5.0, 13.0 + r(2) * 5.0, 15.0, 18.0 + r(2) * 5.0, 17.0 + r(2) * 8.0][kind];
            // Along the inside of a bend there is less room than the distance says.
            let bend = (0..5).map(|i| ROAD.curvature(s + i as f32 * 8.0) * side).fold(0.0, |a: f32, b| if b.abs() > a.abs() { b } else { a });
            let deep = if bend > 0.0 { FRONT + 15.0 } else { FRONT };
            let long = w / (1.0 - bend * deep).max(0.35);
            let (from, to) = (s, s + long + 0.8);
            let clash = |a: f32, b: f32| from < b && to > a;
            let blocked = CROSSINGS.iter().map(|c| (c - CROSSING - 2.0, c + CROSSING + 2.0))
                .chain(ROAD.decks().iter().map(|d| (d.from - 13.0, d.to + 13.0)))
                .chain(PLACES.iter().filter(|p| p.0 == side).map(|p| {
                    let long = p.2 / (1.0 - ROAD.curvature(p.1) * side * deep).max(0.35);
                    (p.1 - long / 2.0, p.1 + long / 2.0)
                }))
                .chain([(3020.0, 3074.0)])
                .find(|b| clash(b.0, b.1));
            if let Some((_, end)) = blocked {
                s = end + 0.1;
                continue;
            }
            let mut it = Shape::new();
            match kind {
                0 => {
                    let mut which = (r(3) * SHOPS.len() as f32) as usize % SHOPS.len();
                    if which == last {
                        which = (which + 5) % SHOPS.len();
                    }
                    last = which;
                    shop(&mut it, &SHOPS[which], w, n);
                    plot.mirrored((side * (FRONT - 0.3), 4.8, s + long / 2.0), SHOPS[which].color);
                }
                1 => tenement(&mut it, w, n),
                2 => dingbat(&mut it, w, n),
                3 => warehouse(&mut it, w, n),
                _ => lot(&mut it, w, n),
            }
            plot.face(&it, side * FRONT, 0.05, s + long / 2.0);
            // Behind the front row, roofs and windows of the next street.
            if bend <= 0.0 && kind != 1 {
                let mut far = Shape::new();
                back_row(&mut far, w + 1.0, n);
                // Neighbors overlap a little, so they stand at different depths.
                plot.face(&far, side * (FRONT + 24.0 + (n % 3) as f32 * 0.5), 0.0, s + long / 2.0);
            }
            s = to;
        }
    }
}

/// Never seen up close, so only boxes with lights in them.
fn back_row(m: &mut Shape, w: f32, seed: i32) {
    let h = 7.0 + rand(seed, 1) * 13.0;
    m.cube(v(0.0, h / 2.0, -7.0), v(w, h, 14.0), any(&[0x6E5F80, 0x7A6A84, 0x5F5878], rand(seed, 2)));
    m.cube(v(0.0, h + 0.2, -7.0), v(w + 0.4, 0.4, 14.4), 0x4F4868);
    m.glowing();
    for row in 1..(h / 3.1) as i32 {
        for i in 0..(w / 2.6) as i32 {
            if rand(seed * 30 + row, i) > 0.6 {
                let c = v(-w / 2.0 + 1.5 + i as f32 * 2.6, row as f32 * 3.1, 0.03);
                m.quad(c + v(-0.55, -0.7, 0.0), c + v(0.55, -0.7, 0.0), c + v(0.55, 0.7, 0.0), c + v(-0.55, 0.7, 0.0), any(&LIT, rand(seed + row, i + 9)));
            }
        }
    }
    m.lit();
}

