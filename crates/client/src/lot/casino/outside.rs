//! The house from outside: its front, the roof one drives under, and what stands on the lot. `paving` is the ground of
//! it, `beyond` what is around it, and `dusk` the light on the front.

use sim::casino::{ARCH, BEDS, FOUNTAIN, OPEN, POLES, PORTS, STAGE};

use super::{dusk::{self, ROSE_TUBE, TEE, UP}, kit::*, *};
use crate::signs::disk;

/// The wall of the wings: cool, as everything that shines on it is warm.
const WING: Rgb = 0x5FA79C;

/// What one sees of the house from the lot.
pub fn front(house: &mut Shape) {
    let mut face = Shape::new();
    let m = &mut face;
    let z = -FRONT;
    let deep = BACK - FRONT;
    for side in [-1.0f32, 1.0] {
        let (c, w) = (side * (ROOM + 60.0) / 2.0, 60.0 - ROOM);
        house.cube(v(c, LOW / 2.0, z - deep / 2.0 - 0.03), v(w, LOW, deep - 0.06), STUCCO);
        m.quad(v(c - w / 2.0, 0.0, z), v(c + w / 2.0, 0.0, z), v(c + w / 2.0, LOW, z), v(c - w / 2.0, LOW, z), WING);
        for (y, high, out, color) in [(0.45, 0.9, 0.2, CLAY), (6.2, 0.22, 0.12, BRASS)] {
            m.cube(v(c, y, z + 0.06), v(w, high, out), color);
        }
        house.cube(v(c, LOW + 0.2, z - deep / 2.0 + 0.6), v(w + 0.6, 0.45, deep + 1.8), PALM);
        house.cube(v(c, LOW - 0.12, z + 1.3), v(w + 0.4, 0.16, 0.14), BRASS);
        house.glowing().rod(v(c - w / 2.0, LOW + 0.2, z + 1.56), v(c + w / 2.0, LOW + 0.2, z + 1.56), 0.075, 5, AQUA).lit();
        for i in 0..3 {
            let x = side * (30.5 + i as f32 * 10.2) - 3.6;
            breeze(m, v(x, 1.4, z + 0.04), (7.2, 4.3));
            // Somebody left the light on behind it.
            let (l, h) = (x + 0.02, v(0.0, 4.3, 0.0));
            for (from, to, color) in [(0.0, 1.0, 0xD9692F), (1.0, 6.2, 0xF7A544), (6.2, 7.16, 0xD9692F)] {
                let (a, b) = (v(l + from, 1.4, z + 0.05), v(l + to, 1.4, z + 0.05));
                m.glowing().quad(a, b, b + h, a + h, color).lit();
            }
        }
        for i in 0..4 {
            // Fins like tees, each with a light at its foot.
            let x = side * (25.3 + [0.0, 10.3, 20.5, 30.9][i]);
            let p = |half: f32, y: f32, out: f32| v(x + half, y, z + out);
            for (y, to, a, b) in [(0.9, 4.6, 0.10, 0.16), (4.6, LOW - 0.02, 0.16, 0.62)] {
                m.quad(p(-a, y, 0.3), p(a, y, 0.3), p(b, to, 0.3), p(-b, to, 0.3), CLAY);
                m.quad(p(a, y, 0.3), p(a, y, 0.0), p(b, to, 0.0), p(b, to, 0.3), 0x9A4F36);
                m.quad(p(-a, y, 0.0), p(-a, y, 0.3), p(-b, to, 0.3), p(-b, to, 0.0), 0x9A4F36);
            }
        }
        // Beside the way in, stone in two colors with a bill on it.
        let (c, w) = (side * (ROOM + DOOR) / 2.0, ROOM - DOOR);
        m.cube(v(c, TOP / 2.0, z - 0.4), v(w, TOP, 0.8), CLAY);
        for row in 0..13 {
            for i in 0..8 {
                let r = |k: i32| rand(row * 40 + i + if side > 0.0 { 900 } else { 0 }, k);
                let x = c - w / 2.0 + 0.2 + (i as f32 + if row % 2 == 0 { 0.0 } else { 0.45 }) * 2.2;
                let long = (1.5 + r(1) * 0.55).min(c + w / 2.0 - 0.1 - x);
                if long > 0.4 {
                    m.cube(v(x + long / 2.0, 0.38 + row as f32 * 0.72, z + 0.03 + r(2) * 0.05), v(long, 0.62, 0.12), [0xB9613F, 0xD98A63, 0xC67850, 0xA9563C][(r(3) * 4.0) as usize % 4]);
                }
            }
        }
        for (i, x) in [10.2f32, 17.2].into_iter().enumerate() {
            let k = i + if side > 0.0 { 2 } else { 0 };
            let ad = signs::Ad {
                icon: [Icon::Coin, Icon::Cactus, Icon::Star, Icon::Bed][k], face: [Face::Slab, Face::Deco, Face::Fat, Face::Cinema][k],
                big: ["21", "DRY WIT", "Tee Totalers", "ROOMS"][k], mid: ["CARDS ALL DAY", "TWO SHOWS NIGHTLY", "THE HOUSE BAND", "BY THE NAP"][k],
                small: ["STYLE POINTS ONLY", "ONE IS FUNNY", "LOUD AND ON TIME", "POOL IS MOSTLY WATER"][k],
                colors: [[0x1F5E58, 0x2E7D78, CREAM, GOLD], [0xB9613F, 0xD98A63, CREAM, GOLD], [0x2A5570, 0x3E8E9E, CREAM, GOLD], [0x7A4B4B, 0x9A6458, CREAM, AQUA]][k],
            };
            m.cube(v(side * x, 2.9, z + 0.16), v(3.5, 4.5, 0.14), BRASS);
            signs::bill(m, v(side * x, 2.9, z + 0.25), (3.2, 4.2), &ad);
            signs::tube(m, v(side * x, 2.9, z + 0.24), (3.5, 4.5), Corner::Cut(0.02), 0.05, 0.05, if i == 0 { GOLD } else { AQUA });
        }
        // The jambs of the way in.
        m.cube(v(side * (DOOR + 0.1), DOOR_HIGH / 2.0, z - 0.3), v(0.5, DOOR_HIGH, 1.3), BRASS);
        door(m, v(side * 7.36, 0.0, z + 0.20), side);
        for i in 0..11 {
            m.glowing().sphere(v(side * (DOOR + 0.1), 0.5 + i as f32 * 0.42, z + 0.37), Vec3::splat(0.075), (3, 6), |_, _| LIGHT).lit();
        }
    }
    m.cube(v(0.0, (DOOR_HIGH + TOP) / 2.0, z - 0.4), v(DOOR * 2.0 - 0.02, TOP - DOOR_HIGH, 0.79), 0x2C4A55);
    signs::rays(m, v(0.0, DOOR_HIGH + 1.9, z + 0.012), (DOOR * 2.0 - 0.3, 2.9), Vec2::new(0.0, -1.4), 18, 0x3C646C);
    m.cube(v(0.0, DOOR_HIGH + 0.2, z - 0.3), v(DOOR * 2.0 + 0.7, 0.42, 1.36), BRASS);
    for i in 0..23 {
        m.glowing().sphere(v((i as f32 - 11.0) * 0.52, DOOR_HIGH + 0.2, z + 0.40), Vec3::splat(0.075), (3, 6), |_, _| LIGHT).lit();
    }
    // The roof over the room, and its back, or the evening sun would shine on the cards.
    house.cube(v(0.0, TOP - 0.45, z - deep / 2.0 - 0.4), v(ROOM * 2.0 - 0.02, 0.88, deep - 0.82), 0xCDB99A);
    house.cube(v(0.0, TOP / 2.0 - 0.45, -BACK - 0.6), v(ROOM * 2.0 - 0.02, TOP - 0.9, 0.6), STUCCO);
    house.cube(v(0.0, TOP + 0.2, z - deep / 2.0 + 0.6), v(ROOM * 2.0 + 0.8, 0.46, deep + 2.0), PALM);
    house.cube(v(0.0, TOP - 0.12, z + 1.4), v(ROOM * 2.0 + 0.6, 0.16, 0.14), BRASS);
    for y in [0.08, 0.32] {
        let at = |side: f32| v(side * (ROOM + 0.4), TOP + y, z + 1.68);
        house.glowing().rod(at(-1.0), at(1.0), 0.07, 5, ROSE_TUBE).lit();
    }
    neon(m, Face::Tube, "WALK IN   CRAWL OUT", v(0.0, DOOR_HIGH + 1.4, z + 0.05), 0.8, 10.0, GOLD);
    write(m, Face::Deco, "STYLE POINTS ONLY   NO REAL MONEY", v(0.0, DOOR_HIGH + 0.72, z + 0.05), 0.42, 9.0, CREAM);
    // The posts.
    for i in 0..9 {
        let at = v((i as f32 - 4.0) * 1.6, 0.0, -casino::POSTS);
        m.lathe(at, &[(0.2, 0.0), (0.2, 0.06), (0.15, 0.08), (0.15, 0.66), (0.11, 0.68), (0.11, 0.76), (0.16, 0.78), (0.16, 0.9), (0.0, 0.97)], 12, |i| if i == 4 { NIGHT } else { BRASS });
    }
    // The lights in the ground. One can walk over them.
    for (x, _) in UP {
        let c = v(x, 0.03, z + dusk::OFF + 0.15);
        m.lit().lathe(c.with_y(0.022), &[(0.26, 0.0), (0.22, 0.012), (0.0, 0.012)], 12, |_| BRASS);
        m.glowing().lathe(c.with_y(0.038), &[(0.17, 0.0), (0.0, 0.001)], 12, |_| LIGHT).lit();
    }
    tee(m);
    house.add(&dusk::painted(m), Transform::IDENTITY);
}

/// The same bricks as in `screen`, but with only the faces that one sees from the lot: there are three hundred of them.
fn breeze(m: &mut Shape, at: Vec3, (w, h): (f32, f32)) {
    let (across, up) = (10, 5);
    for i in 0..across * up {
        let c = at + v(((i % across) as f32 + 0.5) * w / across as f32, ((i / across) as f32 + 0.5) * h / up as f32, 0.02);
        let p = |k: usize, r: f32, z: f32| {
            let a = k as f32 / 14.0 * TAU;
            c + v(a.cos() * r, a.sin() * r, z)
        };
        for k in 0..14 {
            let (r, s) = (0.21, 0.315);
            m.quad(p(k, r, 0.1), p(k, s, 0.1), p(k + 1, s, 0.1), p(k + 1, r, 0.1), 0x96503A);
            m.quad(p(k, s, 0.1), p(k, s, 0.0), p(k + 1, s, 0.0), p(k + 1, s, 0.1), 0x7E4030);
            m.quad(p(k + 1, r, 0.1), p(k + 1, r, 0.0), p(k, r, 0.0), p(k, r, 0.1), 0x7E4030);
        }
    }
    let c = at + v(w / 2.0, h / 2.0, 0.1);
    for (off, size) in [(v(0.0, h / 2.0, 0.0), v(w + 0.3, 0.2, 0.34)), (v(0.0, -h / 2.0, 0.0), v(w + 0.3, 0.2, 0.34)), (v(w / 2.0, 0.0, 0.0), v(0.2, h, 0.32)), (v(-w / 2.0, 0.0, 0.0), v(0.2, h, 0.32))] {
        m.cube(c + off, size, STUCCO);
    }
}

/// One of the two doors. They stand open all day and all night, flat against the wall.
fn door(m: &mut Shape, at: Vec3, side: f32) {
    m.cube(at + Vec3::Y * 2.2, v(1.96, 4.3, 0.12), BRASS);
    m.cube(at + v(0.0, 2.2, 0.05), v(1.66, 3.98, 0.08), PALM);
    m.cube(at + v(0.0, 0.62, 0.08), v(1.5, 0.7, 0.06), BRASS);
    let c = at + v(0.0, 3.0, 0.10);
    disk(m, c, 0.66, BRASS);
    m.glowing();
    disk(m, c + Vec3::Z * 0.012, 0.55, 0xFFC76A);
    signs::icon(m, Icon::Flag, c + Vec3::Z * 0.024, 0.86, (0x8E3A30, 0xFFC76A));
    m.lit();
    // A club to pull at.
    let x = at.x - side * 0.62;
    m.rod(v(x, 1.15, at.z + 0.13), v(x, 2.1, at.z + 0.13), 0.035, 6, CREAM);
    m.sphere(v(x, 1.1, at.z + 0.13), Vec3::splat(0.075), (5, 8), |_, _| CREAM);
}

/// A ball on a tee, as high as a house, on the roof of the left wing.
fn tee(m: &mut Shape) {
    m.lathe(TEE, &[(1.5, 0.0), (1.4, 0.5), (0.62, 0.7), (0.62, 2.6), (0.62, 4.5), (0.66, 6.2), (0.95, 7.3), (1.9, 8.2), (2.1, 8.4), (2.1, 8.6), (1.7, 8.6)], 16, |i| [CLAY, CLAY, CREAM, CLAY, CREAM, CLAY, CREAM, CREAM, BRASS][i.min(8)]);
    let c = TEE + Vec3::Y * 10.5;
    m.sphere(c, Vec3::splat(2.45), (14, 22), |_, _| 0xFFF6E2);
    for i in 0..110 {
        let y = 1.0 - (i as f32 + 0.5) / 55.0;
        let a = i as f32 * 2.399_963;
        let out = v((1.0 - y * y).sqrt() * a.cos(), y, (1.0 - y * y).sqrt() * a.sin());
        if out.z > -0.35 && y > -0.75 {
            let (right, up) = (out.cross(Vec3::Y).normalize_or(Vec3::X) * -0.17, out.cross(out.cross(Vec3::Y).normalize_or(Vec3::X)) * -0.17);
            let p = |k: i32| {
                let a = k as f32 / 6.0 * TAU;
                c + out * 2.455 + right * a.cos() + up * a.sin()
            };
            for k in [1, 3, 5] {
                // Three of them make a dimple with six corners, and one goes in the middle.
                m.tri(p(k - 1), p(k), p(k + 1), 0xD9BFA8);
            }
            m.tri(p(0), p(2), p(4), 0xD9BFA8);
        }
    }
    for (r, y) in [(1.32, 7.5), (1.82, 7.95)] {
        let p = |i: i32| TEE + v((i as f32 / 20.0 * TAU).cos() * r, y, (i as f32 / 20.0 * TAU).sin() * r);
        for i in 0..20 {
            m.glowing().rod(p(i), p(i + 1), 0.065, 4, ROSE_TUBE).lit();
        }
    }
}

/// A roof folded like paper, on pillars that lean, with the name on top of it.
pub fn canopy(house: &mut Shape) {
    let mut roof = Shape::new();
    let m = &mut roof;
    let (half, from, to, y) = CANOPY;
    let (near, far) = (-from + 0.6, -to - 0.6);
    let (folds, up, thick) = (7, 1.25, 0.34);
    let wide = half * 2.0 / folds as f32;
    for i in 0..folds * 2 {
        let x = |i: i32| -half + i as f32 * wide / 2.0;
        let h = |i: i32| y + if i % 2 == 1 { up } else { 0.0 };
        let (a, b) = ((x(i), h(i)), (x(i + 1), h(i + 1)));
        let p = |(x, y): (f32, f32), z: f32, more: f32| v(x, y + more, z);
        m.quad(p(a, near, thick), p(b, near, thick), p(b, far, thick), p(a, far, thick), [STUCCO, 0xE5D0AE][i as usize % 2]);
        m.quad(p(a, far, 0.0), p(b, far, 0.0), p(b, near, 0.0), p(a, near, 0.0), [0xE9C48E, 0xDDB47A][i as usize % 2]);
        for (z, front) in [(near, true), (far, false)] {
            let (l, r) = if front { (a, b) } else { (b, a) };
            m.quad(p(l, z, 0.0), p(r, z, 0.0), p(r, z, thick), p(l, z, thick), CLAY);
        }
        // A line of light along the edge.
        m.glowing().rod(p(a, near + 0.04, -0.03), p(b, near + 0.04, -0.03), 0.05, 5, GOLD).lit();
    }
    for i in [0, folds * 2] {
        let x = -half + i as f32 * wide / 2.0;
        let side = if i == 0 { -1.0 } else { 1.0 };
        m.cube(v(x + side * 0.08, y + thick / 2.0, (near + far) / 2.0), v(0.18, thick + 0.1, near - far), CLAY);
    }
    for it in casino::PILLARS {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.62, 0.0), (0.62, 0.3), (0.5, 0.36), (0.0, 0.36)], 12, |_| STONE);
        for lean in [-1.0, 1.0] {
            m.rod(foot + v(lean * 0.12, 0.3, 0.0), foot + v(lean * 1.0, y + 0.45, 0.0), 0.19, 9, BRASS);
        }
    }
    for x in dusk::BULBS.0 {
        for z in dusk::BULBS.1 {
            m.rod(v(x, y + 0.42, z), v(x, y + 1.24, z), 0.05, 5, BRASS);
            m.glowing().sphere(v(x, y + 0.3, z), Vec3::splat(0.2), (5, 8), |_, _| LIGHT).lit();
        }
    }
    // The name, on two legs above the edge towards the street.
    let place = marquee();
    house.add(&dusk::painted(m), Transform::IDENTITY);
    let (mut sign, at) = (Shape::new(), Vec3::ZERO);
    let m = &mut sign;
    for x in [-6.0, 6.0] {
        // They end in the roof, or one would see them from below.
        m.rod(v(x, -2.82, -0.2), v(x, -1.0, -0.2), 0.14, 8, BRASS);
    }
    let size = MARQUEE;
    signs::board(m, at, size, Corner::Notch(1.1), (0.4, 0.2), BRASS, NIGHT);
    signs::bulbs(m, at + Vec3::Z * 0.03, (size.0 - 0.55, size.1 - 0.55), 0.62, 0.09, &[0xFFF3CF, GOLD]);
    signs::tube(m, at + Vec3::Z * 0.02, size, Corner::Notch(1.1), 0.52, 0.045, AQUA);
    // Rays behind the name, as faint as the last sun on glass.
    signs::rays(m, at + Vec3::Z * 0.015, (size.0 - 2.9, size.1 - 1.5), Vec2::new(0.0, -1.2), 22, 0x27434E);
    neon(m, Face::Script, "The Lucky Lie", at + v(0.0, 0.55, 0.05), 3.3, 13.6, GOLD);
    neon(m, Face::Deco, "OPEN UNTIL YOU BREAK EVEN", at + v(0.0, -1.35, 0.05), 0.72, 13.0, AQUA);
    m.glowing();
    for side in [-1.0, 1.0] {
        signs::icon(m, if side < 0.0 { Icon::Flag } else { Icon::Coin }, at + v(side * 7.7, 0.3, 0.05), 1.1, (GOLD, NIGHT));
    }
    house.add(&sign, place);
}

/// How big the name over the roof is, and where: larger than life.
pub const MARQUEE: (f32, f32) = (18.0, 4.8);

pub fn marquee() -> Transform {
    Transform::from_xyz(0.0, casino::CANOPY.3 + 5.3, -casino::CANOPY.1 - 1.0).with_scale(Vec3::splat(1.4))
}

/// The fountain, the big sign, palms, and the desk where one could leave the keys.
pub fn stands_about(m: &mut Shape) {
    let it = casino::FOUNTAIN;
    let foot = v(it.x, 0.0, -it.s);
    let r = it.half_width + 0.25;
    m.lathe(foot, &[(r, 0.0), (r, 0.55), (r + 0.12, 0.6), (r + 0.12, 0.78), (r - 0.4, 0.78), (r - 0.4, 0.5)], 24, |i| if i == 1 { BRASS } else { STONE });
    // Lit from below, and tiles around it.
    m.glowing().lathe(foot + Vec3::Y * 0.6, &[(r - 0.4, 0.0), (r - 1.0, 0.004)], 24, |_| 0x2FA9AE);
    m.lathe(foot + Vec3::Y * 0.6, &[(r - 1.0, 0.004), (1.5, 0.008), (0.0, 0.010)], 24, |i| [0x55D3CB, 0xA9F0DC][i]).lit();
    for i in 0..32 {
        let p = |i: i32, y: f32| foot + v((i as f32 / 32.0 * TAU).cos() * (r + 0.02), y, (i as f32 / 32.0 * TAU).sin() * (r + 0.02));
        m.quad(p(i + 1, 0.12), p(i, 0.12), p(i, 0.44), p(i + 1, 0.44), [PALM, 0xE9D6B4, 0x3E8E9E, 0xE9D6B4][i as usize % 4]);
    }
    m.lathe(foot + Vec3::Y * 0.6, &[(0.6, 0.0), (0.35, 0.5), (0.3, 1.1), (1.5, 1.5), (1.55, 1.62), (0.0, 1.62)], 18, |i| if i == 3 { BRASS } else { STONE });
    m.lathe(foot + Vec3::Y * 2.2, &[(0.30, 0.0), (0.44, 0.16), (0.0, 0.16)], 14, |_| BRASS);
    // The sign for those who come by on the highway. Both sides say the same.
    let it = casino::PYLON;
    let foot = v(it.x, 0.0, -it.s);
    for x in [-1.7f32, 1.7] {
        m.rod(foot + v(x, 0.0, 0.0), foot + v(x * 0.55, 12.6, 0.0), 0.24, 9, STUCCO);
    }
    m.cube(foot + v(0.0, 0.35, 0.0), v(5.0, 0.7, 1.4), CLAY);
    m.rod(foot + v(0.0, 12.0, 0.0), foot + v(0.0, 14.0, 0.0), 0.12, 7, BRASS);
    for i in 0..14 {
        // A star like those that every sign had when rockets were new.
        let a = i as f32 / 14.0 * TAU;
        let long = if i % 2 == 0 { 1.7 } else { 1.0 };
        let c = foot + v(0.0, 14.2, 0.0);
        m.glowing().rod(c, c + v(a.cos() * long, a.sin() * long, (i % 3) as f32 * 0.3 - 0.3), 0.06, 4, if i % 2 == 0 { GOLD } else { LIGHT }).lit();
    }
    for turn in [0.0, PI] {
        let mut face = Shape::new();
        let board = |m: &mut Shape, x: f32, y: f32, size: (f32, f32), edge: Rgb, color: Rgb| {
            signs::board(m, v(x, y, 0.42), size, Corner::Round(0.35), (0.4, 0.14), edge, color);
        };
        board(&mut face, 0.5, 11.0, (6.4, 2.1), GOLD, NIGHT);
        neon(&mut face, Face::Script, "Lucky Lie", v(0.5, 11.05, 0.47), 1.7, 5.6, GOLD);
        board(&mut face, -0.5, 9.1, (5.2, 1.3), PALM, STUCCO);
        write(&mut face, Face::Slab, "CARDS  POOL  NAPS", v(-0.5, 9.1, 0.47), 0.62, 4.7, NIGHT);
        board(&mut face, 0.3, 7.5, (4.4, 1.3), CLAY, NIGHT);
        neon(&mut face, Face::Tube, "VACANCY", v(0.3, 7.5, 0.47), 0.8, 3.8, AQUA);
        for (x, y, size, corner, color) in [(0.5, 11.0, (6.4, 2.1), Corner::Round(0.35), ROSE_TUBE), (0.3, 7.5, (4.4, 1.3), Corner::Round(0.35), GOLD)] {
            signs::tube(&mut face, v(x, y, 0.425), size, corner, 0.2, 0.05, color);
        }
        m.add(&face, stand(it.x, 0.0, it.s, turn));
    }
    // Over the top and down to the way in, for those who can't read at that speed.
    for way in [-1.0f32, 1.0] {
        let p = |i: usize, side: f32| {
            let ((ax, ay), (bx, by)) = (dusk::ARROW[i.saturating_sub(1)], dusk::ARROW[(i + 1).min(14)]);
            let across = Vec2::new(ay - by, bx - ax).normalize() * side * (0.16 + i as f32 * 0.018);
            foot + v(dusk::ARROW[i].0 + across.x, dusk::ARROW[i].1 + across.y, 0.0)
        };
        let out = Vec3::Z * 0.52 * way;
        for i in 0..14 {
            let [a, b, c, d] = [p(i, -1.0), p(i + 1, -1.0), p(i + 1, 1.0), p(i, 1.0)];
            if way < 0.0 { m.quad(a + out, b + out, c + out, d + out, CLAY) } else { m.quad(d + out, c + out, b + out, a + out, CLAY) };
            m.quad(a - out, b - out, b + out, a + out, 0x9A4F36).quad(b - out, a - out, a + out, b + out, 0x9A4F36);
            m.quad(d - out, c - out, c + out, d + out, 0x9A4F36).quad(c - out, d - out, d + out, c + out, 0x9A4F36);
        }
        // Its other end.
        let (a, d) = (p(0, -1.0), p(0, 1.0));
        m.quad(a - out, a + out, d + out, d - out, BRASS);
        let [a, b, c] = [v(-3.0, 6.75, 0.0), v(-4.9, 5.7, 0.0), v(-3.0, 4.65, 0.0)].map(|p| foot + p + out);
        if way > 0.0 { m.tri(a, b, c, GOLD) } else { m.tri(a, c, b, GOLD) };
        for (a, b) in [(a, b), (b, c), (c, a)] {
            m.quad(a, b, b - out, a - out, BRASS).quad(b, a, a - out, b - out, BRASS);
        }
    }
    for (i, it) in casino::PALMS.into_iter().enumerate() {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.8, 0.0), (1.15, 0.8), (1.2, 0.95), (1.0, 0.95), (0.95, 0.85), (0.0, 0.85)], 16, |i| if i == 1 { BRASS } else { CLAY });
        let mut tree = Shape::new();
        palm(&mut tree, 6.0 + rand(i as i32, 77) * 2.5, i as i32 + 900);
        m.add(&tree, Transform::from_translation(foot + Vec3::Y * 0.7).with_rotation(Quat::from_rotation_y(i as f32 * 1.3)));
    }
    let it = casino::VALET;
    let mut desk = Shape::new();
    desk.block((0.0, 1.15), (0.5, -0.32, 0.32), (0.56, -0.38, 0.36), PALM);
    desk.block((1.15, 1.22), (0.62, -0.44, 0.42), (0.62, -0.44, 0.42), BRASS);
    signs::board(&mut desk, v(0.0, 0.72, 0.40), (0.98, 0.5), Corner::Round(0.08), (0.04, 0.03), BRASS, NIGHT);
    write(&mut desk, Face::Deco, "VALET", v(0.0, 0.79, 0.415), 0.24, 0.8, GOLD);
    write(&mut desk, Face::Road, "KEYS NOT GUARANTEED BACK", v(0.0, 0.6, 0.415), 0.1, 0.84, CREAM);
    // Its umbrella is closed at this hour, and nothing is in front of the bills.
    let foot = v(0.42, 1.2, -0.2);
    desk.rod(foot, foot + Vec3::Y * 1.40, 0.03, 6, CHROME);
    for i in 0..10 {
        let p = |i: i32, r: f32, y: f32| foot + v((i as f32 / 10.0 * TAU).cos() * r, y, (i as f32 / 10.0 * TAU).sin() * r);
        let color = if i % 2 == 0 { CLAY } else { CREAM };
        desk.quad(p(i + 1, 0.13, 0.42), p(i, 0.13, 0.42), p(i, 0.05, 1.32), p(i + 1, 0.05, 1.32), color);
        desk.quad(p(i + 1, 0.07, 0.24), p(i, 0.07, 0.24), p(i, 0.13, 0.42), p(i + 1, 0.13, 0.42), color);
    }
    m.add(&desk, stand(it.x, 0.0, it.s, 0.0));
}

pub fn lot(m: &mut Shape) {
    strings(m);
    for (n, it) in BEDS.into_iter().enumerate() {
        let (c, w, l) = (v(it.x, 0.0, -it.s), it.half_width, it.half_length);
        m.cube(c + Vec3::Y * 0.12, v(w * 2.0, 0.24, l * 2.0), STONE);
        m.cube(c + Vec3::Y * 0.20, v(w * 2.0 - 0.5, 0.2, l * 2.0 - 0.5), SAND);
        for k in 0..4 {
            let z = c.z - l + 5.0 + k as f32 * 9.6;
            let mut tree = Shape::new();
            palm(&mut tree, 6.5 + rand(k + n as i32 * 9, 81) * 2.6, k + 940 + n as i32 * 11);
            m.add(&tree, Transform::from_xyz(c.x + (rand(k, 82) - 0.5) * 0.8, 0.24, z).with_rotation(Quat::from_rotation_y(k as f32 * 1.7)));
            // Between them stones, agaves and a cactus.
            let at = v(c.x, 0.28, z + 4.6);
            if k < 3 {
                agave(m, at + v(-0.6, 0.0, -1.3), 1.0, k * 3 + 1);
                agave(m, at + v(0.5, 0.0, 1.5), 0.8, k * 5 + 2);
                m.blob(at + v(0.55, 0.12, -0.3), v(0.62, 0.4, 0.5), 0.3, k + 70, 0xC98A6B);
                m.blob(at + v(-0.55, 0.05, 0.5), v(0.4, 0.28, 0.42), 0.3, k + 90, 0xB87257);
                let (green, foot) = (0x5E8A5C, at + v(-0.2, -0.1, 2.6));
                m.rod(foot, foot + Vec3::Y * 1.7, 0.2, 8, green).sphere(foot + Vec3::Y * 1.7, Vec3::splat(0.2), (4, 8), |_, _| green);
                m.rod(foot + Vec3::Y * 0.8, foot + v(0.5, 0.8, 0.0), 0.13, 7, green).rod(foot + v(0.5, 0.8, 0.0), foot + v(0.5, 1.4, 0.0), 0.13, 7, green);
            }
        }
    }
    for it in POLES {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.36, 0.0), (0.36, 0.5), (0.26, 0.6), (0.0, 0.6)], 10, |_| STONE);
        m.rod(foot, foot + Vec3::Y * 5.6, 0.12, 8, PALM);
        for side in [-1.0f32, 1.0] {
            let end = foot + v(side * 1.5, 6.9, 0.0);
            m.rod(foot + Vec3::Y * 5.4, end, 0.07, 6, BRASS);
            m.lathe(end + Vec3::Y * 0.02, &[(0.62, 0.0), (0.2, 0.22), (0.0, 0.26)], 14, |_| CLAY);
            m.glowing().lathe(end, &[(0.0, -0.14), (0.34, -0.06), (0.5, 0.0)], 14, |_| LIGHT).lit();
        }
    }
    arch(m);
    // The one on the other side stands on a stage of its own.
    let show = OPEN[0];
    let c = v(show.1, 0.0, -show.2);
    m.lathe(c, &[(4.7, 0.0), (4.7, 0.016), (4.45, 0.018), (0.0, 0.018)], 36, |i| if i < 2 { BRASS } else { 0xE5D8C2 });
    let mut plate = Shape::new();
    plate.rod(v(0.0, 0.0, 0.0), v(0.0, 0.9, 0.0), 0.05, 6, BRASS);
    signs::board(&mut plate, v(0.0, 1.2, 0.05), (1.7, 0.8), Corner::Round(0.12), (0.08, 0.05), BRASS, NIGHT);
    write(&mut plate, Face::Deco, "THE BOSS PARKS HERE", v(0.0, 1.32, 0.07), 0.17, 1.45, GOLD);
    write(&mut plate, Face::Road, "THE BOSS IS INSIDE", v(0.0, 1.05, 0.07), 0.13, 1.45, CREAM);
    m.add(&plate, stand(show.1 - 3.4, 0.0, show.2 - 3.6, 0.3));
    ports(m);
    // Where one gets out, if one has somebody for that.
    for x in [6.3f32, 11.9] {
        for (i, z) in [112.9f32, 116.4, 119.9].into_iter().enumerate() {
            let foot = v(x, 0.0, z);
            m.lathe(foot, &[(0.2, 0.0), (0.2, 0.04), (0.03, 0.07), (0.03, 0.95), (0.07, 1.0), (0.0, 1.07)], 10, |_| BRASS);
            if i > 0 {
                // The rope hangs through.
                let p = |t: f32| foot + v(0.0, 0.88 - (t * PI).sin() * 0.24, -3.5 * t);
                for k in 0..8 {
                    m.rod(p(k as f32 / 8.0), p((k + 1) as f32 / 8.0), 0.035, 5, 0x9C4B35);
                }
            }
        }
    }
}

/// Bulbs on a wire from lamp to lamp, along both sides of the lot and high above every car.
fn strings(m: &mut Shape) {
    for side in [-1.0f32, 1.0] {
        let mut poles: Vec<Vec3> = POLES.iter().filter(|p| p.x * side > 0.0).map(|p| v(p.x, 6.75, -p.s)).collect();
        poles.push(v(side * (ROOM + 0.6), LOW + 0.5, -FRONT + 1.4));
        for pair in poles.windows(2) {
            let long = pair[0].distance(pair[1]);
            let p = |t: f32| pair[0].lerp(pair[1], t) - Vec3::Y * (t * PI).sin() * (long * 0.045).min(1.4);
            let count = (long / 1.9) as i32;
            for i in 0..count {
                let (a, b) = (p(i as f32 / count as f32), p((i + 1) as f32 / count as f32));
                m.rod(a, b, 0.025, 3, NIGHT);
                if i > 0 {
                    m.glowing().sphere(a - Vec3::Y * 0.16, v(0.12, 0.16, 0.12), (3, 5), |_, _| [0xFFD98A, 0xFF9A5C, LIGHT][i as usize % 3]).lit();
                }
            }
        }
    }
}

/// Behind the stage, so that whoever is on it has something to be photographed in front of.
fn arch(m: &mut Shape) {
    let (x, s) = (STAGE.0, ARCH[0].s);
    let mut it = Shape::new();
    let half = (ARCH[1].x - ARCH[0].x) / 2.0;
    // A boomerang: thin at the feet, thick where it turns.
    let p = |t: f32, out: f32| {
        let a = PI * (1.0 - t);
        let (cx, cy) = (a.cos(), a.sin());
        let shape = |c: f32| c.signum() * c.abs().powf(0.62);
        v(shape(cx) * (half + out), shape(cy) * (4.7 + out * 1.25), 0.0)
    };
    let steps = 26;
    for i in 0..steps {
        let (t, u) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
        let thick = |t: f32| 0.22 + (t * PI).sin() * 0.62;
        let (a, b, c, d) = (p(t, 0.0), p(u, 0.0), p(u, thick(u)), p(t, thick(t)));
        let z = Vec3::Z * 0.32;
        it.quad(b + z, a + z, d + z, c + z, STUCCO).quad(a - z, b - z, c - z, d - z, STUCCO);
        it.quad(d + z, d - z, c - z, c + z, CLAY).quad(a - z, a + z, b + z, b - z, BRASS);
        if i % 2 == 0 {
            it.glowing().sphere((a + d) / 2.0 + z * 1.15, Vec3::splat(0.07), (4, 7), |_, _| LIGHT).lit();
        }
    }
    signs::board(&mut it, v(0.0, 4.35, 0.42), (7.4, 1.25), Corner::Notch(0.28), (0.3, 0.1), BRASS, NIGHT);
    neon(&mut it, Face::Deco, "LOW HANDICAP SHOWCASE", v(0.0, 0.14 + 4.35, 0.46), 0.52, 6.7, GOLD);
    write(&mut it, Face::Road, "ONE AT A TIME. NOBODY IS LOOKING, EVERYBODY IS", v(0.0, -0.34 + 4.35, 0.46), 0.19, 6.5, CREAM);
    m.add(&it, stand(x, 0.0, s, 0.0));
    for i in 0..5 {
        // Lights around the back of it.
        let a = PI * (0.18 + i as f32 * 0.16);
        let foot = v(x + a.cos() * 7.6, 0.0, -STAGE.1 - a.sin() * 7.0);
        m.lathe(foot, &[(0.13, 0.0), (0.13, 0.42), (0.0, 0.42)], 8, |_| BRASS);
        m.glowing().sphere(foot + Vec3::Y * 0.46, Vec3::splat(0.12), (5, 8), |_, _| LIGHT).lit();
    }
}

/// Roofs like folded paper over the best places along both sides.
fn ports(m: &mut Shape) {
    for side in [-1.0f32, 1.0] {
        let posts = || PORTS.into_iter().filter(|p| p.x * side > 0.0);
        for it in posts() {
            let foot = v(it.x, 0.0, -it.s);
            m.rod(foot, foot + Vec3::Y * 4.1, 0.13, 8, PALM);
            m.rod(foot + Vec3::Y * 2.7, v(side * 51.0, 4.1, foot.z), 0.08, 6, PALM);
        }
        let (from, to) = (127.0f32, 147.0f32);
        let folds = 5;
        let deep = (to - from) / folds as f32;
        for i in 0..folds * 2 {
            let z = |i: i32| from + i as f32 * deep / 2.0;
            let y = |i: i32| 4.0 + if i % 2 == 1 { 0.7 } else { 0.0 };
            let (outer, inner) = (side * 55.8, side * 46.6);
            let p = |x: f32, i: i32, up: f32| v(x, y(i) + up, z(i));
            let mut face = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Rgb| {
                let [a, b, c, d] = if side > 0.0 { [a, b, c, d] } else { [d, c, b, a] };
                m.quad(a, b, c, d, color);
            };
            face(p(inner, i + 1, 0.2), p(outer, i + 1, 0.2), p(outer, i, 0.2), p(inner, i, 0.2), [STUCCO, 0xE5D0AE][i as usize % 2]);
            face(p(inner, i, 0.0), p(outer, i, 0.0), p(outer, i + 1, 0.0), p(inner, i + 1, 0.0), [0xE9C48E, 0xDDB47A][i as usize % 2]);
            face(p(inner, i + 1, 0.0), p(inner, i + 1, 0.2), p(inner, i, 0.2), p(inner, i, 0.0), CLAY);
        }
        for z in [from, to] {
            m.cube(v(side * 51.2, 4.1, z), v(9.3, 0.3, 0.16), CLAY);
        }
        m.glowing().rod(v(side * 51.0, 3.93, from + 0.4), v(side * 51.0, 3.93, to - 0.4), 0.06, 5, 0xFFE0A0).lit();
        let mut sign = Shape::new();
        signs::board(&mut sign, Vec3::ZERO, (6.0, 0.8), Corner::Round(0.2), (0.12, 0.08), BRASS, NIGHT);
        signs::tube(&mut sign, Vec3::Z * 0.005, (6.0, 0.8), Corner::Round(0.2), 0.06, 0.03, if side < 0.0 { AQUA } else { ROSE_TUBE });
        write(&mut sign, Face::Deco, if side < 0.0 { "SHADE FOR WINNERS" } else { "RESERVED FOR HIGH ROLLERS" }, v(0.0, 0.0, 0.03), 0.34, 5.4, GOLD);
        m.add(&sign, stand(side * 46.4, 4.25, -137.0, -side * FRAC_PI_2));
    }
}

pub fn odds(m: &mut Shape) {
    let walk = -(meet::HALF + 3.1);
    // Air for tires, water for whoever asks, and a telephone.
    let foot = v(walk, HIGH_KERB, 142.0);
    m.cube(foot + Vec3::Y * 0.62, v(0.5, 1.24, 0.42), PALM).cube(foot + Vec3::Y * 1.28, v(0.58, 0.10, 0.50), BRASS);
    m.lathe(foot + Vec3::Y * 1.33, &[(0.10, 0.0), (0.06, 0.10), (0.0, 0.10)], 10, |_| BRASS);
    m.glowing().sphere(foot + Vec3::Y * 1.68, Vec3::splat(0.26), (8, 12), |_, _| 0xFFF0CF).lit();
    let mut face = Shape::new();
    disk(&mut face, v(0.0, 0.98, 0.0), 0.17, CREAM);
    write(&mut face, Face::Slab, "AIR", v(0.0, 0.98, 0.012), 0.15, 0.26, CLAY);
    write(&mut face, Face::Road, "FREE, LIKE YOU WERE", v(0.0, 0.66, 0.0), 0.07, 0.42, CREAM);
    for r in [0.13, 0.17] {
        face.ring(v(0.0, 0.36, 0.03), r, 0.02, 0x2A2A38);
    }
    m.add(&face, Transform::from_translation(foot + Vec3::X * 0.26).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
    let foot = v(walk, HIGH_KERB, 176.0);
    for (x, z) in [(-0.45, -0.45), (0.45, -0.45), (-0.45, 0.45), (0.45, 0.45)] {
        m.rod(foot + v(x, 0.0, z), foot + v(x, 2.3, z), 0.045, 5, BRASS);
    }
    m.cube(foot + Vec3::Y * 2.38, v(1.10, 0.28, 1.10), CLAY).cube(foot + Vec3::Y * 0.05, v(1.0, 0.10, 1.0), STONE);
    m.glowing().cube(foot + Vec3::Y * 2.22, v(0.6, 0.05, 0.6), 0xFFF2CC).lit();
    m.cube(foot + v(-0.42, 1.0, 0.0), v(0.05, 1.9, 0.86), 0x4F8288);
    m.cube(foot + v(-0.32, 1.35, 0.0), v(0.18, 0.55, 0.36), NIGHT).rod(foot + v(-0.20, 1.52, -0.12), foot + v(-0.20, 1.28, -0.12), 0.035, 6, 0x2A2A38);
    let mut words = Shape::new();
    write(&mut words, Face::Deco, "PHONE", v(0.0, 2.41, 0.0), 0.16, 0.9, GOLD);
    m.add(&words, Transform::from_translation(foot + Vec3::X * 0.56).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
    for z in [126.0, 158.0, 190.0, 218.0] {
        let c = v(walk, HIGH_KERB, z);
        for k in 0..4 {
            m.cube(c + v(-0.18 + k as f32 * 0.13, 0.46, 0.0), v(0.10, 0.05, 1.8), 0x9A5A3C);
        }
        for k in 0..3 {
            m.cube(c + v(-0.28 - k as f32 * 0.03, 0.62 + k as f32 * 0.14, 0.0), v(0.04, 0.10, 1.8), 0x9A5A3C);
        }
        for side in [-0.7, 0.7] {
            m.cube(c + v(0.02, 0.22, side), v(0.42, 0.44, 0.07), PALM);
        }
    }
    let post = |m: &mut Shape, it: &Shape, place: Transform, legs: &[f32]| {
        m.add(it, place);
        for x in legs {
            let at = place.transform_point(v(*x, 0.0, -0.06));
            m.rod(v(at.x, 0.0, at.z), at, 0.05, 6, BRASS);
        }
    };
    post(m, &sign((2.3, 0.9), Corner::Round(0.14), &[(Face::Deco, "DEEP END", 0.17, 0.30, AQUA), (Face::Road, "ALSO THE 18TH HOLE", -0.19, 0.17, CREAM)]), stand(meet::HALF + WIDE + 0.6, 1.75, -165.0, -FRAC_PI_2), &[-0.9, 0.9]);
    post(m, &sign((2.0, 1.3), Corner::Cut(0.18), &[(Face::Deco, "SPEED LIMIT", 0.36, 0.22, CREAM), (Face::Slab, "PAR 3", -0.10, 0.52, GOLD)]), stand(-15.0, 2.0, FROM + 0.6, PI), &[-0.7, 0.7]);
    let r = FOUNTAIN.half_width + 0.39;
    for turn in [0.0, PI] {
        m.add(&sign((2.1, 0.5), Corner::Round(0.08), &[(Face::Road, "PLEASE DO NOT CHIP", 0.09, 0.15, CREAM), (Face::Road, "INTO THE WATER", -0.09, 0.15, CREAM)]), stand(FOUNTAIN.x, 0.62, FOUNTAIN.s, turn) * Transform::from_xyz(0.0, 0.0, r + 0.05));
    }
}

const HIGH_KERB: f32 = super::super::HIGH;

/// Falls from the bowl of the fountain, and never quite the same.
pub fn water() -> Shape {
    let mut m = Shape::new();
    for i in 0..14 {
        let a = i as f32 / 14.0 * TAU;
        let out = |r: f32, y: f32| v(a.cos() * r, y, a.sin() * r);
        for (p, q) in [((1.5, 1.6), (1.9, 1.35)), ((1.9, 1.35), (2.15, 0.8)), ((2.15, 0.8), (2.25, 0.0))] {
            m.rod(out(p.0, p.1), out(q.0, q.1), 0.05, 4, 0xB9ECE6);
        }
    }
    m
}
