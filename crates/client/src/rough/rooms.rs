//! What is behind the windows of the shops: a room each, as deep as one can see from the road, with what they
//! sell in it. Everybody's own things are large and few, as one has half a second to look.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::*;
use crate::{people::{Character, rig}, scene::{CHROME, DARK, PAINT, TEAL}};

/// From the glass to the back wall, and how high the floor is.
pub const DEEP: f32 = 2.6;
pub const FLOOR: f32 = 0.35;
const WOOD: Rgb = 0x9A6A4A;
const TIRE: Rgb = 0x352D4E;

/// The hole in the wall that one looks through: from left to right, and from bottom to top.
#[derive(Clone, Copy)]
pub struct Pane {
    pub x: (f32, f32),
    pub y: (f32, f32),
}

impl Pane {
    pub fn wide(&self) -> f32 {
        self.x.1 - self.x.0
    }

    pub fn middle(&self) -> f32 {
        (self.x.0 + self.x.1) / 2.0
    }

    /// So many places next to each other, about `every` apart.
    pub fn row(&self, every: f32) -> impl Iterator<Item = (i32, f32)> + use<> {
        let count = (self.wide() / every).floor().max(1.0) as i32;
        let (from, step) = (self.x.0, self.wide() / count as f32);
        (0..count).map(move |i| (i, from + (i as f32 + 0.5) * step))
    }
}

/// A room with its lamps on, in the color of the light and that of the walls.
pub fn room(m: &mut Shape, pane: Pane, which: Icon, light: Rgb, seed: i32) {
    let (paper, tile) = match which {
        Icon::Star => (0x4A3A78, 0x3A2E60),
        Icon::Eye => (0x5E4688, 0x8C5F86),
        Icon::Tomato => (0x6E5AA0, 0x5B4F75),
        Icon::Leg | Icon::Pizza => (0xC98B5A, 0x8C5848),
        Icon::Drop | Icon::Fish => (0x8FC7C0, 0x5C9AA0),
        Icon::Drum => (0x7FA890, 0xB9AFB4),
        Icon::Soda => (0x7A4C50, 0x5C3F40),
        _ => (0xD9B98E, 0xA8845E),
    };
    inside(m, pane, (FLOOR, DEEP), (paper, tile), light, !matches!(which, Icon::Star | Icon::Eye), |it| goods(it, &pane, which, seed));
}

/// The same with a floor that is as high and a back wall that is as far away as one likes, and with what `fill` puts in it.
/// It may have lamps along its ceiling.
pub fn inside(m: &mut Shape, pane: Pane, (low, deep): (f32, f32), (paper, tile): (Rgb, Rgb), light: Rgb, lamps: bool, fill: impl FnOnce(&mut Shape)) {
    let mut it = Shape::new();
    let (x, high) = ((pane.x.0 + 0.02, pane.x.1 - 0.02), pane.y.1 - 0.02);
    let q = |x: f32, y: f32, z: f32| v(x, y, z);
    // In a wide room the light has to be told where the middle is.
    let parts = if pane.wide() > 10.0 { 6 } else { 1 };
    for i in 0..parts {
        let (a, b) = (mix(x.0, x.1, i as f32 / parts as f32), mix(x.0, x.1, (i + 1) as f32 / parts as f32));
        it.quad(q(a, low, -deep), q(b, low, -deep), q(b, high, -deep), q(a, high, -deep), paper);
        it.quad(q(a, high, -deep), q(b, high, -deep), q(b, high, 0.0), q(a, high, 0.0), paper);
        it.floor((a, b), (-deep, 0.0), low, tile);
    }
    it.quad(q(x.0, low, 0.0), q(x.0, low, -deep), q(x.0, high, -deep), q(x.0, high, 0.0), paper);
    it.quad(q(x.1, low, -deep), q(x.1, low, 0.0), q(x.1, high, 0.0), q(x.1, high, -deep), paper);
    it.cube(v(pane.middle(), low + 0.1, -deep + 0.03), v(pane.wide() - 0.05, 0.2, 0.05), tile);
    fill(&mut it);
    lamplight(&mut it, &pane, low, light);
    if lamps {
        it.glowing();
        for (_, x) in pane.row(3.2) {
            it.cube(v(x, high - 0.05, -1.2), v(1.5, 0.06, 0.22), 0xFFF6E0);
        }
    }
    m.add(&it, Transform::IDENTITY);
}

/// Everything in the room as its own lamps show it, whatever the night outside does.
fn lamplight(m: &mut Shape, pane: &Pane, low: f32, light: Rgb) {
    let tint = crate::art::linear(light, 0.0);
    let mut out = Shape::new();
    for mut face in m.faces() {
        if face.colors[0][3] != 0.0 {
            let way = face.way();
            let turned = 0.80 + way.y * 0.16 + way.z.max(0.0) * 0.12 - way.x.abs() * 0.10;
            for (color, p) in face.colors.iter_mut().zip(face.at) {
                // Less of it reaches the corners.
                let edge = ((p.x - pane.middle()).abs() / pane.wide() * 2.0).powi(2);
                let bright = turned * (1.0 - 0.28 * edge) * (0.80 + 0.20 * ((p.y - low) / 2.0).clamp(0.0, 1.0));
                for i in 0..3 {
                    color[i] *= bright * (0.45 + 0.55 * tint[i]);
                }
                color[3] = 0.0;
            }
        }
        out.put(&face);
    }
    *m = out;
}

/// Somebody in there: a person like all the others, only without a life of their own.
pub fn person(m: &mut Shape, at: Vec3, turn: f32, pose: &rig::Pose) {
    let seed = (at.x * 131.0 + at.z * 57.0 + at.y * 17.0).abs() * 10.0;
    let figure = crate::crowd::eased(&rig::figure(&Character::random(seed as u32 * 7 + 3), pose), 0.014);
    m.add(&figure, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)));
}

/// Someone standing in there, seen from outside. Some lean on what is before them, and some explain something.
pub fn someone(m: &mut Shape, at: Vec3) {
    let r = |k: i32| rand((at.x * 10.0) as i32 + 900, k);
    let mut pose = rig::Pose::default();
    match (r(1) * 3.0) as i32 {
        0 => _ = pose.arm(-1.0, 0.75, 0.35, 0.75).arm(1.0, 0.95, 0.3, 0.55),
        1 => _ = pose.arm(1.0, 0.9, 0.25, 1.1),
        _ => {}
    }
    person(m, at, PI + (r(2) - 0.5) * 1.1, &pose);
}

fn counter(m: &mut Shape, pane: &Pane, z: f32, color: Rgb) {
    m.cube(v(pane.middle(), FLOOR + 0.48, z), v(pane.wide() * 0.8, 0.96, 0.55), color);
    m.cube(v(pane.middle(), FLOOR + 0.99, z), v(pane.wide() * 0.8 + 0.12, 0.07, 0.68), CREAM);
}

/// Boards along the back wall, and how high things stand on them.
fn shelves(m: &mut Shape, pane: &Pane, heights: &[f32]) {
    for y in heights {
        m.cube(v(pane.middle(), y - 0.03, -DEEP + 0.24), v(pane.wide() - 0.3, 0.06, 0.42), WOOD);
    }
}

/// A tire that leans or hangs with its face to the road.
pub fn tire(m: &mut Shape, at: Vec3, r: f32, rim: Rgb) {
    let mut it = Shape::new();
    it.lathe(Vec3::ZERO, &[(r * 0.6, -0.1), (r, -0.08), (r, 0.08), (r * 0.6, 0.1), (r * 0.52, 0.03), (0.0, 0.05)], 16, |i| if i < 3 { TIRE } else { rim });
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
}

/// Tires lying on each other.
pub fn pile(m: &mut Shape, at: Vec3, count: i32) {
    for i in 0..count {
        let askew = v((rand(i, 5) - 0.5) * 0.08, i as f32 * 0.24, (rand(i, 6) - 0.5) * 0.08);
        m.lathe(at + askew, &[(0.24, 0.0), (0.38, 0.03), (0.38, 0.21), (0.24, 0.24), (0.2, 0.12)], 12, |_| TIRE);
    }
}

fn bottle(m: &mut Shape, at: Vec3, high: f32, color: Rgb) {
    let r = high * 0.2;
    m.lathe(at, &[(r, 0.0), (r, high * 0.58), (r * 0.36, high * 0.76), (r * 0.36, high), (0.0, high)], 7, |_| color);
}

const GLASSWARE: [Rgb; 5] = [0x4F9A5C, 0xD9902E, 0x8C6FC4, 0x4FB8C4, 0xE9D9A8];

/// What they sell, on a floor as high as `FLOOR` and before a wall as far away as `DEEP`.
pub fn goods(m: &mut Shape, pane: &Pane, which: Icon, seed: i32) {
    let back = -DEEP + 0.05;
    let mid = pane.middle();
    let r = |a: i32, b: i32| rand(seed * 7 + a, b + 300);
    match which {
        Icon::Drop => {
            // Two rows of machines, all of them busy.
            for (i, x) in pane.row(0.98) {
                for row in 0..2 {
                    let y = FLOOR + 0.52 + row as f32 * 1.06;
                    let z = back + 0.45;
                    m.cube(v(x, y, z), v(0.9, 1.0, 0.8), CREAM);
                    m.cube(v(x, y + 0.40, z + 0.41), v(0.86, 0.15, 0.03), if row == 0 { TEAL } else { GOLD });
                    m.ring(v(x, y - 0.06, z + 0.41), 0.28, 0.05, CHROME);
                    m.disc(v(x, y - 0.06, z + 0.415), 0.27, 0x3E5C80);
                    let turn = r(i, row) * TAU;
                    for (k, color) in [MINT, 0xE0A050, 0xB48CFF].into_iter().enumerate() {
                        let a = turn + k as f32 * 2.1;
                        m.disc(v(x + a.cos() * 0.12, y - 0.10 + a.sin() * 0.10, z + 0.425 + k as f32 * 0.006), 0.115, color);
                    }
                }
            }
            someone(m, v(mid + 1.2, FLOOR, -1.0));
        }
        Icon::Drum => {
            for (i, x) in pane.row(2.2) {
                m.cube(v(x, 1.95, back + 0.03), v(1.35, 1.25, 0.06), WOOD);
                m.cube(v(x, 1.95, back + 0.07), v(1.15, 1.05, 0.04), 0xD6F0EA);
                m.cube(v(x, 1.2, back + 0.2), v(1.5, 0.08, 0.36), CREAM);
                for k in 0..4 {
                    bottle(m, v(x - 0.5 + k as f32 * 0.2, 1.24, back + 0.2), 0.26, any(&GLASSWARE, r(i, k)));
                }
                // The chair, turned a little towards the street.
                let mut chair = Shape::new();
                chair.lathe(Vec3::ZERO, &[(0.34, 0.0), (0.32, 0.06), (0.08, 0.1), (0.08, 0.5)], 10, |_| CHROME);
                chair.cube(v(0.0, 0.58, 0.0), v(0.66, 0.2, 0.62), 0x3E6E70);
                chair.cube(v(0.0, 1.0, -0.28), v(0.62, 0.78, 0.16), 0x3E6E70);
                chair.cube(v(0.0, 1.5, -0.3), v(0.32, 0.2, 0.13), 0x3E6E70);
                for side in [-1.0, 1.0] {
                    chair.cube(v(side * 0.36, 0.82, 0.02), v(0.1, 0.09, 0.5), CREAM);
                }
                m.add(&chair, Transform::from_xyz(x, FLOOR, -1.15).with_rotation(Quat::from_rotation_y(0.5 - r(i, 9))));
            }
            someone(m, v(mid + 0.8, FLOOR, -1.7));
        }
        Icon::Tire => {
            for (i, x) in pane.row(0.92) {
                for row in 0..2 {
                    tire(m, v(x, 1.28 + row as f32 * 0.92, back + 0.16), 0.40, any(&[CHROME, GOLD, CREAM], r(i, row)));
                }
            }
            for (i, x) in pane.row(1.7) {
                pile(m, v(x, FLOOR, -0.9 - r(i, 4) * 0.5), 2 + (r(i, 5) * 3.0) as i32);
            }
        }
        Icon::Bell => {
            // Everyone who is late.
            for (i, x) in pane.row(0.72) {
                for row in 0..2 {
                    let y = 1.55 + row as f32 * 0.78 + (r(i, row) - 0.5) * 0.08;
                    m.cube(v(x, y, back + 0.02), v(0.52, 0.66, 0.02), CREAM);
                    m.disc(v(x, y + 0.08, back + 0.035), 0.13, 0x5B4F75);
                    m.cube(v(x, y - 0.12, back + 0.04), v(0.34, 0.14, 0.01), 0x5B4F75);
                    m.cube(v(x, y - 0.26, back + 0.04), v(0.4, 0.06, 0.01), 0xC98B3A);
                }
            }
            counter(m, pane, -1.3, 0x5B4F75);
            let bell = [(0.42, 0.0), (0.36, 0.08), (0.28, 0.3), (0.2, 0.52), (0.0, 0.6)];
            m.lathe(v(mid - 1.4, FLOOR + 1.02, -1.25), &bell, 14, |_| GOLD);
            someone(m, v(mid + 0.9, FLOOR, -1.8));
        }
        Icon::Coin => {
            // The safe is large. What is in it, less so.
            let x = mid - pane.wide() * 0.24;
            m.cube(v(x, FLOOR + 1.0, back + 0.55), v(1.7, 2.0, 1.0), 0x6E7A98);
            m.ring(v(x, FLOOR + 1.05, back + 1.07), 0.62, 0.06, CHROME);
            m.disc(v(x, FLOOR + 1.05, back + 1.07), 0.6, 0x8E9BB8);
            for i in 0..3 {
                let a = i as f32 * TAU / 6.0 + 0.3;
                let way = v(a.cos(), a.sin(), 0.0) * 0.36;
                m.rod(v(x, FLOOR + 1.05, back + 1.14) - way, v(x, FLOOR + 1.05, back + 1.14) + way, 0.04, 6, GOLD);
            }
            for (i, x) in (Pane { x: (mid + 0.2, pane.x.1 - 0.3), ..*pane }).row(0.3) {
                let at = v(x, FLOOR, -0.9 - (i % 2) as f32 * 0.55 - r(i, 2) * 0.08);
                let high = 0.3 + r(i, 3) * 0.9;
                m.lathe(at, &[(0.2, 0.0), (0.2, high), (0.0, high)], 11, |_| any(&[GOLD, 0xF0C860], r(i, 4)));
            }
            m.glowing();
            signs::icon(m, which, v(mid + pane.wide() * 0.25, 2.1, back + 0.02), 1.0, (0xD8A038, 0x6B4A3A));
            m.surface(Surface::Lit);
        }
        Icon::Star => {
            m.glowing();
            for (i, x) in pane.row(0.8) {
                for k in 0..3 {
                    let z = -0.45 - k as f32 * 0.72;
                    m.floor((x - 0.34, x + 0.34), (z - 0.3, z + 0.3), FLOOR + 0.01, any(&[CYAN, VIOLET, LIME, 0x4A3A78], r(i, k)));
                }
            }
            m.sphere(v(mid, 2.45, -1.2), Vec3::splat(0.34), (8, 14), |a, b| [0xFFFFFF, 0xBFB2F0, 0x8C7FD0][(a * 5 + b * 3) % 3]);
            m.surface(Surface::Lit);
            m.rod(v(mid, 2.75, -1.2), v(mid, 3.2, -1.2), 0.02, 4, DARK);
            for (i, x) in pane.row(1.25) {
                someone(m, v(x + (r(i, 7) - 0.5) * 0.5, FLOOR, -0.8 - r(i, 8) * 0.9), r(i, 9) > 0.35, any(&[AMBER, CYAN, MINT, CREAM], r(i, 10)));
            }
            for side in [-1.0, 1.0] {
                let x = mid + side * (pane.wide() / 2.0 - 0.5);
                m.cube(v(x, FLOOR + 0.9, back + 0.4), v(0.7, 1.8, 0.6), DARK);
                m.ring(v(x, FLOOR + 0.55, back + 0.71), 0.24, 0.04, CHROME);
                m.ring(v(x, FLOOR + 1.25, back + 0.71), 0.16, 0.035, CHROME);
            }
        }
        Icon::Bed => {
            let cloth = [0x8FC7C0, CREAM, 0xB48CC8, 0xE0B074];
            for i in 0..6 {
                let x = mid - pane.wide() * 0.27 + (r(i, 1) - 0.5) * 0.12;
                m.cube(v(x, FLOOR + 0.13 + i as f32 * 0.27, -1.4), v(2.0, 0.22, 1.4), cloth[i as usize % 4]);
                m.cube(v(x, FLOOR + 0.13 + i as f32 * 0.27, -0.69), v(2.02, 0.05, 0.03), 0x5B4F75);
            }
            let x = mid + pane.wide() * 0.22;
            m.cube(v(x, FLOOR + 0.4, -1.3), v(2.5, 0.3, 1.5), CREAM);
            m.cube(v(x + 0.02, FLOOR + 0.6, -1.3), v(2.5, 0.12, 1.55), 0x5C8FB8);
            m.cube(v(x - 1.3, FLOOR + 0.75, -1.3), v(0.12, 1.5, 1.6), WOOD);
            m.blob(v(x - 0.9, FLOOR + 0.78, -1.3), v(0.28, 0.14, 0.6), 0.2, seed, PAINT);
            // The seller, trying it out.
            m.blob(v(x + 0.35, FLOOR + 0.78, -1.3), v(0.85, 0.2, 0.32), 0.15, seed + 1, 0xD9902E);
            m.sphere(v(x - 0.72, FLOOR + 0.92, -1.2), Vec3::splat(0.15), (6, 9), |_, _| 0xB9775A);
        }
        Icon::Phone => {
            for (i, x) in pane.row(0.52) {
                for row in 0..3 {
                    let y = 1.25 + row as f32 * 0.56;
                    m.cube(v(x, y, back + 0.05), v(0.26, 0.44, 0.06), DARK);
                    m.glowing().cube(v(x, y, back + 0.09), v(0.21, 0.36, 0.02), any(&[CYAN, LIME, AMBER, VIOLET, 0x3E3560], r(i, row))).surface(Surface::Lit);
                }
            }
            // The largest one has the largest crack.
            let at = v(mid - pane.wide() * 0.2, FLOOR + 1.1, -0.9);
            m.cube(at, v(1.15, 2.1, 0.16), DARK);
            m.glowing().cube(at + Vec3::Z * 0.09, v(0.98, 1.75, 0.03), CYAN);
            let crack = [(0.42, 0.80), (0.12, 0.35), (0.22, 0.05), (-0.18, -0.25), (-0.06, -0.5), (-0.45, -0.8)];
            for pair in crack.windows(2) {
                let p = |(x, y): (f32, f32)| at + v(x, y, 0.115);
                m.rod(p(pair[0]), p(pair[1]), 0.022, 4, DARK);
            }
            m.surface(Surface::Lit);
            counter(m, &Pane { x: (mid + 0.4, pane.x.1), ..*pane }, -1.3, 0x3E6E70);
        }
        Icon::Fish => {
            for (i, x) in pane.row(1.5) {
                for row in 0..2 {
                    let at = v(x, FLOOR + 0.75 + row as f32 * 0.98, back + 0.45);
                    m.cube(at - Vec3::Y * 0.42, v(1.42, 0.14, 0.8), 0x3E5C80);
                    m.cube(at + Vec3::Y * 0.36, v(1.42, 0.08, 0.8), 0x3E5C80);
                    m.glowing().cube(at, v(1.34, 0.70, 0.7), if (i + row) % 2 == 0 { 0x4FC8D8 } else { 0x3FA8D0 });
                    for k in 0..2 {
                        let fish = at + v((r(i, k + row * 3) - 0.5) * 0.7, k as f32 * 0.28 - 0.12, 0.36 + k as f32 * 0.005);
                        signs::icon(m, Icon::Fish, fish, 0.42, (any(&[AMBER, CREAM, LIME], r(i, k + 5)), DARK));
                    }
                    for k in 0..3 {
                        let foot = at + v(-0.5 + k as f32 * 0.16, -0.34, 0.36);
                        m.rod(foot, foot + v(0.05, 0.25 + r(i, k) * 0.25, 0.0), 0.022, 4, 0x2F8F6A);
                    }
                    m.surface(Surface::Lit);
                }
            }
        }
        Icon::Ticket => {
            let heights = [1.15, 1.72, 2.29];
            shelves(m, pane, &heights);
            for (n, y) in heights.into_iter().enumerate() {
                for (i, x) in pane.row(0.36) {
                    let (w, h) = (0.2 + r(i, n as i32) * 0.14, 0.2 + r(i, n as i32 + 4) * 0.26);
                    m.cube(v(x, y + h / 2.0, back + 0.22), v(w, h, 0.28), any(&[TEAL, GOLD, 0x8C5F86, 0x5C8FB8, 0xE0733C, CREAM, 0x4F9A5C], r(i, n as i32 + 8)));
                }
            }
            for (i, x) in pane.row(2.6) {
                // A bin of golf balls that were somebody's this morning.
                m.block_at(x, (FLOOR, FLOOR + 0.75), (0.45, -1.3, -0.6), (0.58, -1.4, -0.5), GOLD);
                for k in 0..9 {
                    m.sphere(v(x - 0.4 + (k % 5) as f32 * 0.2, FLOOR + 0.8 + (k / 5) as f32 * 0.08, -0.75 - (k / 5) as f32 * 0.3), Vec3::splat(0.12), (5, 7), |_, _| PAINT);
                }
                write(m, Face::Fat, ["1.99", "2 FOR 3"][i as usize % 2], v(x, FLOOR + 0.42, -0.5), 0.4, 0.9, DARK);
            }
        }
        Icon::Leg => {
            // They go round and round.
            let x = mid - pane.wide() * 0.14;
            let w = pane.wide() * 0.62;
            m.cube(v(x, 1.75, back + 0.2), v(w + 0.3, 1.9, 0.4), CHROME);
            m.glowing().cube(v(x, 1.75, back + 0.42), v(w, 1.62, 0.04), 0xF0A040).surface(Surface::Lit);
            for row in 0..3 {
                let y = 1.22 + row as f32 * 0.54;
                m.rod(v(x - w / 2.0, y, back + 0.66), v(x + w / 2.0, y, back + 0.66), 0.03, 5, DARK);
                let count = (w / 0.62) as i32;
                for i in 0..count {
                    let at = v(x - w / 2.0 + (i as f32 + 0.5) * w / count as f32, y, back + 0.68);
                    m.blob(at, v(0.23, 0.19, 0.2), 0.12, i, 0xB9682E);
                    for side in [-1.0, 1.0] {
                        m.rod(at + v(side * 0.12, 0.05, 0.1), at + v(side * 0.2, 0.2, 0.16), 0.045, 5, 0xD98A40);
                    }
                }
            }
            counter(m, pane, -0.95, 0x8C5848);
            someone(m, v(pane.x.1 - 0.9, FLOOR, -1.6));
        }
        Icon::Polish => {
            let heights = [1.35, 1.85, 2.35];
            shelves(m, pane, &heights);
            for (n, y) in heights.into_iter().enumerate() {
                for (i, x) in pane.row(0.3) {
                    let color = any(&[VIOLET, CYAN, AMBER, LIME, 0xE0733C, CREAM, 0x5C8FB8], (i as f32 * 0.09 + n as f32 * 0.3).fract());
                    m.cube(v(x, y + 0.1, back + 0.2), v(0.17, 0.2, 0.15), color);
                    m.cube(v(x, y + 0.27, back + 0.2), v(0.07, 0.15, 0.07), DARK);
                }
            }
            for (i, x) in pane.row(2.3) {
                m.cube(v(x, FLOOR + 0.72, -1.0), v(1.3, 0.08, 0.6), PAINT);
                m.cube(v(x, FLOOR + 0.35, -1.0), v(0.16, 0.7, 0.4), 0x8C5F86);
                m.rod(v(x - 0.5, FLOOR + 0.75, -1.1), v(x - 0.45, FLOOR + 1.2, -1.1), 0.025, 5, CHROME);
                m.rod(v(x - 0.45, FLOOR + 1.2, -1.1), v(x, FLOOR + 1.25, -1.0), 0.025, 5, CHROME);
                m.glowing().cube(v(x, FLOOR + 1.21, -1.0), v(0.36, 0.05, 0.16), 0xFFF6E0).surface(Surface::Lit);
                if i % 2 == 0 {
                    someone(m, v(x + 0.2, FLOOR - 0.35, -1.55));
                }
            }
        }
        Icon::Eye => {
            // Curtains, a table, and a ball that has seen better putts.
            for side in [-1.0, 1.0] {
                let folds = 9;
                let rows: Vec<Vec<Vec3>> = [(FLOOR, 1.0), (1.5, 0.72), (pane.y.1 - 0.05, 1.15)].into_iter().map(|(y, wide)| {
                    (0..=folds * 2).map(|i| {
                        let t = i as f32 / (folds * 2) as f32;
                        let out = if side < 0.0 { t } else { 1.0 - t };
                        let x = if side < 0.0 { pane.x.0 } else { pane.x.1 } - side * out * pane.wide() * 0.27 * wide;
                        v(x, y, -0.35 + if i % 2 == 0 { 0.09 } else { -0.05 })
                    }).collect()
                }).collect();
                m.skin(&rows, |_, i| Some(if i % 2 == 0 { 0x9A6FD0 } else { 0x7A54B0 }));
            }
            m.lathe(v(mid, FLOOR, -1.1), &[(0.85, 0.0), (0.68, 0.6), (0.62, 0.78), (0.0, 0.80)], 14, |i| if i < 1 { 0x3E6E70 } else { 0x4F8A8C });
            m.lathe(v(mid, FLOOR + 0.8, -1.1), &[(0.24, 0.0), (0.14, 0.12), (0.2, 0.18)], 10, |_| GOLD);
            m.glowing().sphere(v(mid, FLOOR + 1.26, -1.1), Vec3::splat(0.34), (10, 16), |a, b| if (a + b) % 2 == 0 { 0xE8FFF8 } else { 0xBFF0E8 });
            for (i, x) in pane.row(0.9) {
                signs::icon(m, if i % 3 == 0 { Icon::Moon } else { Icon::Star }, v(x, 1.7 + r(i, 1) * 0.9, back + 0.02), 0.34, (AMBER, 0x5E4688));
            }
            m.surface(Surface::Lit);
            someone(m, v(mid, FLOOR, -1.95), true, 0xE9B43A);
        }
        Icon::Paw => {
            for (i, x) in pane.row(1.3) {
                for row in 0..2 {
                    let at = v(x, FLOOR + 0.52 + row as f32 * 1.02, back + 0.45);
                    m.cube(at - Vec3::Y * 0.47, v(1.24, 0.08, 0.9), CREAM);
                    m.cube(at + Vec3::Y * 0.47, v(1.24, 0.08, 0.9), CREAM);
                    for side in [-0.6, 0.6] {
                        m.cube(at + v(side, 0.0, 0.0), v(0.06, 1.0, 0.9), CREAM);
                    }
                    let coat = any(&[0x8C5F48, 0xE0B074, 0x4B4468, PAINT, 0xB9775A], r(i, row));
                    // Good dogs, one and all.
                    m.blob(at + v(-0.1, -0.18, 0.1), v(0.3, 0.2, 0.17), 0.1, i, coat);
                    m.sphere(at + v(0.22, 0.10, 0.2), Vec3::splat(0.17), (6, 9), |_, _| coat);
                    m.sphere(at + v(0.24, 0.05, 0.37), v(0.07, 0.06, 0.07), (4, 6), |_, _| DARK);
                    for side in [-1.0, 1.0] {
                        m.blob(at + v(0.22 + side * 0.16, 0.18, 0.2), v(0.05, 0.13, 0.05), 0.0, 1, 0x5B4F75);
                    }
                    if r(i, row + 3) > 0.6 {
                        m.lathe(at + v(0.22, -0.02, 0.2), &[(0.16, 0.0), (0.34, 0.30)], 12, |_| 0xBFF0E8);
                    }
                    for k in 0..6 {
                        m.rod(at + v(-0.5 + k as f32 * 0.2, -0.44, 0.44), at + v(-0.5 + k as f32 * 0.2, 0.44, 0.44), 0.014, 4, CHROME);
                    }
                }
            }
        }
        Icon::Tomato => {
            for (i, x) in pane.row(0.95) {
                for row in 0..2 {
                    let at = v(x, FLOOR + 0.25 + row as f32 * 1.12, -1.7 + (1 - row) as f32 * 0.5);
                    m.block_at(at.x, (at.y, at.y + 0.26), (0.18, at.z - 0.18, at.z + 0.18), (0.25, at.z - 0.25, at.z + 0.25), 0xC98B5A);
                    m.blob(at + Vec3::Y * 0.55, v(0.4, 0.38, 0.34), 0.7, i * 3 + row, any(&[0x4F9A5C, 0x6FAE4E, 0x3F8A5C], r(i, row)));
                    for k in 0..3 {
                        let a = k as f32 * 2.1 + r(i, row);
                        m.sphere(at + v(a.cos() * 0.26, 0.5 + a.sin() * 0.2, 0.31), Vec3::splat(0.085), (5, 7), |_, _| 0xF08A3C);
                    }
                }
            }
            m.glowing();
            for (_, x) in pane.row(1.9) {
                m.cube(v(x, 2.62, -1.1), v(1.5, 0.08, 0.3), 0xD0B0FF);
            }
            m.surface(Surface::Lit);
        }
        Icon::Pizza => {
            let x = mid - pane.wide() * 0.2;
            m.cube(v(x, FLOOR + 0.95, back + 0.6), v(2.1, 1.9, 1.1), 0x9A655A);
            m.lathe(v(x, FLOOR + 1.88, back + 0.62), &[(0.95, 0.0), (0.7, 0.35), (0.0, 0.5)], 14, |_| 0x8C5850);
            m.cube(v(x, FLOOR + 1.0, back + 1.16), v(1.5, 0.1, 0.12), CREAM);
            m.glowing().cube(v(x, FLOOR + 1.3, back + 1.15), v(1.2, 0.5, 0.04), 0xFFB040);
            for i in 0..5 {
                let at = v(x - 0.44 + i as f32 * 0.22, FLOOR + 1.07, back + 1.18);
                m.tri(at - Vec3::X * 0.1, at + Vec3::X * 0.1, at + Vec3::Y * (0.2 + r(i, 2) * 0.2), 0xFFF0B0);
            }
            m.surface(Surface::Lit);
            counter(m, pane, -0.95, 0x3E6E70);
            for (i, x) in pane.row(1.15) {
                if i % 3 == 2 {
                    for k in 0..5 {
                        m.cube(v(x + (r(i, k) - 0.5) * 0.06, FLOOR + 1.07 + k as f32 * 0.085, -0.95), v(0.6, 0.075, 0.6), if k % 2 == 0 { CREAM } else { 0xD9B98E });
                    }
                } else {
                    // On a stand, tipped to the street.
                    let mut pie = Shape::new();
                    pie.lathe(Vec3::ZERO, &[(0.36, 0.0), (0.38, 0.05), (0.32, 0.06), (0.0, 0.05)], 14, |i| if i < 2 { 0xC98B4A } else { 0xF5C050 });
                    for k in 0..6 {
                        let a = k as f32 * 2.4;
                        pie.lathe(v(a.cos() * 0.19, 0.05, a.sin() * 0.19), &[(0.06, 0.0), (0.06, 0.02), (0.0, 0.02)], 7, |_| 0xB0502E);
                    }
                    m.add(&pie, Transform::from_xyz(x, FLOOR + 1.28, -0.95).with_rotation(Quat::from_rotation_x(0.95)));
                }
            }
            someone(m, v(mid + pane.wide() * 0.22, FLOOR, -1.7));
        }
        Icon::Soda => {
            let heights = [1.55, 2.15];
            shelves(m, pane, &heights);
            for (n, y) in heights.into_iter().enumerate() {
                for (i, x) in pane.row(0.27) {
                    bottle(m, v(x, y, back + 0.2), 0.36 + r(i, n as i32) * 0.14, any(&GLASSWARE, r(i, n as i32 + 3)));
                }
            }
            counter(m, pane, -1.25, WOOD);
            for (i, x) in pane.row(0.95) {
                m.lathe(v(x, FLOOR, -0.55), &[(0.2, 0.0), (0.04, 0.05), (0.04, 0.62), (0.2, 0.66), (0.2, 0.74), (0.0, 0.76)], 9, |i| if i < 2 { CHROME } else { TEAL });
                if r(i, 6) > 0.6 {
                    someone(m, v(x, FLOOR + 0.12, -0.6));
                }
            }
        }
        _ => {}
    }
}

/// Pledged and never collected.
pub fn pawned(m: &mut Shape, pane: Pane, seed: i32) {
    stocked(m, pane, seed, |m, pane, back| {
        let r = |a: i32, b: i32| rand(seed + a, b);
        shelves(m, pane, &[1.3]);
        for (i, x) in pane.row(0.95) {
            match i % 4 {
                0 => {
                    // A guitar.
                    let at = v(x, 1.55, back + 0.12);
                    let mut it = Shape::new();
                    it.blob(Vec3::ZERO, v(0.24, 0.24, 0.07), 0.0, 1, 0xC98B3A);
                    it.blob(v(0.0, 0.27, 0.0), v(0.18, 0.18, 0.06), 0.0, 1, 0xC98B3A);
                    it.disc(v(0.0, 0.1, 0.075), 0.08, DARK);
                    it.cube(v(0.0, 0.68, 0.03), v(0.07, 0.72, 0.05), 0x5C3F40);
                    it.cube(v(0.0, 1.08, 0.03), v(0.13, 0.17, 0.05), 0x5C3F40);
                    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_z(0.12 - r(i, 1) * 0.24)));
                }
                1 => {
                    // Somebody's best round.
                    let cup = [(0.17, 0.0), (0.17, 0.08), (0.04, 0.14), (0.04, 0.26), (0.2, 0.42), (0.23, 0.66), (0.0, 0.62)];
                    m.lathe(v(x, 1.3, back + 0.25), &cup, 12, |i| if i < 1 { WOOD } else { GOLD });
                    for side in [-1.0, 1.0] {
                        m.rod(v(x + side * 0.2, 1.75, back + 0.25), v(x + side * 0.33, 1.9, back + 0.25), 0.025, 5, GOLD);
                    }
                }
                2 => {
                    m.cube(v(x, 1.62, back + 0.25), v(0.74, 0.62, 0.4), WOOD);
                    m.glowing().cube(v(x - 0.08, 1.64, back + 0.46), v(0.5, 0.44, 0.02), 0x9FE0E8).surface(Surface::Lit);
                    m.cube(v(x + 0.28, 1.64, back + 0.46), v(0.06, 0.3, 0.03), GOLD);
                }
                _ => {
                    m.ring(v(x, 1.9, back + 0.08), 0.3, 0.05, GOLD);
                    m.disc(v(x, 1.9, back + 0.08), 0.29, PAINT);
                    m.rod(v(x, 1.9, back + 0.1), v(x, 2.1, back + 0.1), 0.02, 4, DARK).rod(v(x, 1.9, back + 0.1), v(x + 0.14, 1.85, back + 0.1), 0.02, 4, DARK);
                }
            }
        }
        // Bags of clubs. There are always more clubs.
        for (i, x) in pane.row(1.05) {
            let at = v(x, FLOOR, -0.8 - r(i, 2) * 0.4);
            m.rod(at, at + v(0.0, 0.85, -0.12), 0.17, 9, any(&[MINT, 0x5C8FB8, 0xD9902E, 0x8C5F86], r(i, 3)));
            for k in 0..4 {
                let x = -0.12 + k as f32 * 0.08;
                m.rod(at + v(x, 0.8, -0.1), at + v(x * 1.7, 1.28 + (k % 2) as f32 * 0.1, -0.2), 0.016, 4, CHROME);
                m.cube(at + v(x * 1.7 + 0.03, 1.30 + (k % 2) as f32 * 0.1, -0.2), v(0.13, 0.06, 0.05), 0x5B4F75);
            }
        }
    });
}

/// Bottles from wall to wall.
pub fn cellar(m: &mut Shape, pane: Pane, seed: i32) {
    stocked(m, pane, seed, |m, pane, back| {
        let heights = [0.95, 1.6, 2.25];
        shelves(m, pane, &heights);
        for (n, y) in heights.into_iter().enumerate() {
            for (i, x) in pane.row(0.25) {
                let kind = any(&GLASSWARE, rand(seed + i / 4, n as i32));
                bottle(m, v(x, y, back + 0.24), 0.42 + rand(seed + i / 4, n as i32 + 5) * 0.12, kind);
            }
        }
        for (i, x) in pane.row(1.5) {
            // Crates of what sells by itself.
            for k in 0..2 + i % 2 {
                m.cube(v(x, FLOOR + 0.16 + k as f32 * 0.31, -0.8), v(0.62, 0.28, 0.45), [GOLD, TEAL, 0xE0733C][(i + k) as usize % 3]);
            }
        }
    });
}

fn stocked(m: &mut Shape, pane: Pane, seed: i32, fill: impl Fn(&mut Shape, &Pane, f32)) {
    // Room for a shop without a picture of its own, with this in it.
    room(m, pane, Icon::Ball, 0xFFE7B8, seed);
    let mut it = Shape::new();
    fill(&mut it, &pane, -DEEP + 0.05);
    lamplight(&mut it, &pane, FLOOR, 0xFFE7B8);
    m.add(&it, Transform::IDENTITY);
}

/// What stands in front of the door, at z = 0: something of theirs, or a board with a word on it.
pub fn outside(m: &mut Shape, which: Icon) {
    match which {
        Icon::Tire => return pile(m, v(0.0, 0.0, 0.0), 5),
        Icon::Drum => {
            // The pole, with its stripes going up around it.
            m.lathe(Vec3::ZERO, &[(0.26, 0.0), (0.22, 0.4), (0.15, 0.46)], 12, |_| CHROME);
            m.lathe(v(0.0, 1.76, 0.0), &[(0.15, 0.0), (0.2, 0.06), (0.17, 0.18), (0.0, 0.3)], 12, |_| CHROME);
            m.glowing();
            let ring = |y: f32| -> Vec<Vec3> {
                (0..=16).map(|i| {
                    let a = (i % 16) as f32 / 16.0 * TAU + y * 2.4;
                    v(a.cos() * 0.14, y, -a.sin() * 0.14)
                }).collect()
            };
            let rows: Vec<Vec<Vec3>> = (0..=8).map(|i| ring(0.46 + i as f32 * 0.1625)).collect();
            m.skin(&rows, |_, i| Some([PAINT, PAINT, LIME, 0x3E8A8C][i % 4])).lit();
            return;
        }
        Icon::Bed => {
            // Last year's, free if you ask.
            let mut it = Shape::new();
            it.cube(v(0.0, 0.95, 0.0), v(1.3, 1.9, 0.22), 0xB9B0C8);
            for x in [-0.33, 0.0, 0.33] {
                it.cube(v(x, 0.95, 0.115), v(0.07, 1.86, 0.01), 0x8FA8C0);
            }
            m.add(&it, Transform::from_xyz(0.0, 0.02, -0.75).with_rotation(Quat::from_rotation_x(-0.16)));
            return;
        }
        _ => {}
    }
    let (first, second) = match which {
        Icon::Drop => ("LOST SOCKS", "1"),
        Icon::Bell => ("BAIL", "2 FOR 1"),
        Icon::Coin => ("0% *", "* NO"),
        Icon::Star => ("TONIGHT", "DJ BOGEY"),
        Icon::Phone => ("SCREENS", "19.99"),
        Icon::Fish => ("FISH", "STILL WET"),
        Icon::Ticket => ("ALL MUST", "GO HOME"),
        Icon::Leg => ("WINGS", "ONE LEFT"),
        Icon::Polish => ("NAILS", "ALL TEN"),
        Icon::Eye => ("I KNEW", "YOU'D STOP"),
        Icon::Paw => ("WHO IS", "GOOD?"),
        Icon::Tomato => ("JUST", "TOMATOES"),
        Icon::Pizza => ("SLICE", "HOOK +1"),
        _ => ("HAPPY", "HOUR 19"),
    };
    let mut board = Shape::new();
    board.cube(v(0.0, 0.55, 0.0), v(0.82, 1.1, 0.05), WOOD);
    board.cube(v(0.0, 0.6, 0.03), v(0.7, 0.88, 0.02), 0x2F3A4C);
    board.glowing();
    write(&mut board, Face::Hand, first, v(0.0, 0.78, 0.05), 0.26, 0.6, CREAM);
    write(&mut board, Face::Hand, second, v(0.0, 0.44, 0.05), 0.30, 0.6, LIME);
    board.lit();
    for (z, turn) in [(0.2, 0.0), (-0.2, std::f32::consts::PI)] {
        m.add(&board, Transform::from_xyz(0.0, 0.0, z).with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(-0.17)));
    }
}
