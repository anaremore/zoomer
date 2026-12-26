//! The shops along the left of the lot, and the one behind the pumps. Every one has had its sign made by somebody else, in
//! the shape of what it sells, and none has the same front as the next. Built with the front at z = 0, facing +z.

use super::{craft::*, fronts::*, *};
use crate::{
    rough::rooms::{self, Pane, goods, inside, someone},
    scene::{CHROME, DARK},
    signs::{self, Corner, Icon},
};

/// How wide each shop of the wing is.
pub const UNIT: f32 = 20.0;
const NIGHT: Rgb = 0x2A2148;
const TANGERINE: Rgb = 0xD9902E;
const LEATHER: Rgb = 0x8C5848;
/// The only warm front between dark blue ones.
const OXBLOOD: Rgb = 0x74424A;

/// From the front of the mall to the street, and what light falls out of each onto the walk.
pub const SHOPS: [(fn(&mut Shape), Rgb); 7] =
    [(slush_fund, 0xA8BCE8), (extra_life, VIOLET), (backspin, 0xF5CB90), (rim_reaper, 0xE4DCA8), (sole_mates, 0xF5CB90), (hole_19, 0xF8D8A0), (phone_home, 0xE4E4C0)];

/// The walls of a shop, its windows and its door, and the one room behind all of them.
struct Shop<'a> {
    which: usize,
    windows: &'a [Pane],
    door: Pane,
    color: Rgb,
    /// How deep the room is, what is on its walls and its floor, and the color of its light.
    deep: f32,
    room: (Rgb, Rgb),
    light: Rgb,
    lamps: bool,
}

const fn pane(a: f32, b: f32, low: f32, high: f32) -> Pane {
    Pane { x: (a, b), y: (low, high) }
}

const fn way_in(a: f32, b: f32) -> Pane {
    pane(a, b, STEP - 0.02, 3.0)
}

const fn high(which: usize) -> f32 {
    [6.2, 5.6, 6.6][which % 3]
}

impl Shop<'_> {
    fn build(&self, m: &mut Shape, more: &[Pane], fill: impl FnOnce(&mut Shape)) {
        let h = high(self.which);
        let mut holes: Vec<Pane> = self.windows.iter().chain(more).copied().chain([self.door]).collect();
        holes.sort_by(|a, b| a.x.0.total_cmp(&b.x.0));
        house(m, (UNIT - 0.3, 14.0, h), &holes, WALL[self.which % 3], ([TRIM, PLUM][self.which % 2], self.color));
        for it in self.windows {
            casing(m, *it, (it.wide() / 2.8).round().max(1.0) as usize, self.color);
        }
        entry(m, self.door, self.color);
        let top = holes.iter().map(|it| it.y.1).fold(3.0, f32::max) + 0.1;
        let mut room = Shape::new();
        inside(&mut room, pane(-9.3, 9.3, STEP, top), (STEP, self.deep), self.room, self.light, self.lamps, fill);
        m.add(&room, Transform::from_xyz(0.0, 0.0, -0.2));
    }
}

/// A pier between two shops, with a light on it.
pub fn pier(m: &mut Shape, x: f32, h: f32) {
    m.cube(v(x, h / 2.0, 0.1), v(0.9, h + 1.0, 0.7), TRIM);
    m.cube(v(x, 0.4, 0.12), v(1.12, 0.9, 0.9), TRIM);
    m.cube(v(x, h + 0.62, 0.1), v(1.16, 0.24, 0.96), 0xD9BFA8);
    m.cube(v(x, 3.1, 0.47), v(0.34, 0.72, 0.10), PLUM);
    m.glowing().cube(v(x, 3.1, 0.53), v(0.22, 0.56, 0.12), WARM).lit();
}

// ------------------------------------------------------------------- Slush Fund

/// Its sign has begun to melt.
pub fn slush_fund(m: &mut Shape) {
    let window = pane(-8.8, 3.0, 0.62, 3.0);
    let it = Shop { which: 0, windows: &[window], door: way_in(4.8, 7.4), color: 0x4A5E9A, deep: 3.0, room: (0x5C74B0, 0x8E9BB8), light: 0xEAF2FF, lamps: true };
    it.build(m, &[], |m| {
        const BLUES: [Rgb; 8] = [0xB4DCF4, 0x86C4EC, 0x5CA4E0, 0x7F8FE0, 0x4A78CC, 0x9CB4F4, 0x3A5CB4, 0x6CB4D8];
        m.cube(v(-2.9, STEP + 0.48, -1.25), v(11.0, 0.96, 0.62), 0x3E4C84);
        m.cube(v(-2.9, STEP + 1.0, -1.25), v(11.2, 0.08, 0.76), CREAM);
        for (i, blue) in BLUES.into_iter().enumerate() {
            // Each with a tap and something that stirs.
            let at = v(-7.8 + i as f32 * 1.4, STEP + 1.04, -1.25);
            slab(m, at, (0.86, 0.56), 0.30, Corner::Round(0.10), 0.0, (0xB9B4C4, CHROME));
            m.glowing();
            slab(m, at + Vec3::Y * 0.30, (0.78, 0.50), 0.78, Corner::Round(0.14), 0.0, (blue, blue));
            for k in 0..2 {
                let y = 0.46 + k as f32 * 0.28;
                m.quad(at + v(-0.24, y, 0.262), at + v(0.24, y + 0.10, 0.262), at + v(0.24, y + 0.20, 0.262), at + v(-0.24, y + 0.10, 0.262), signs::fade(blue, 0xFFFFFF, 0.35));
            }
            m.lit();
            slab(m, at + Vec3::Y * 1.08, (0.84, 0.56), 0.10, Corner::Round(0.12), 0.03, (CREAM, CREAM));
            m.cube(at + v(0.0, 0.20, 0.33), v(0.12, 0.18, 0.12), DARK);
        }
        m.glowing();
        for (i, text) in ["BLUE", "BLUER", "BLUEST"].into_iter().enumerate() {
            let c = v(-6.4 + i as f32 * 3.5, 2.62, -2.93);
            m.cube(c, v(2.6, 0.62, 0.08), 0xDCE8FA);
            painted(m, Face::Fat, text, c + Vec3::Z * 0.07, ([1.4, 1.7, 2.0][i], 0.30), [0x7FB0E4, 0x4A78CC, 0x2E4694][i]);
        }
        m.lit();
        staff::blue(m, v(-1.5, STEP, -1.95));
        staff::frozen(m, v(5.4, STEP, -2.1));
    });
    shade(m, (window.x.0 - 0.15, window.x.1 + 0.15), 3.74, 13, (0x5C74B0, CREAM));
    // Nine drops hang off its lower edge.
    const LONG: [f32; 9] = [0.42, 0.80, 0.50, 1.05, 0.44, 0.66, 0.92, 0.40, 0.60];
    let base = -0.42;
    let mut ring = vec![Vec2::new(-4.6, base + 0.12)];
    for (i, long) in LONG.into_iter().enumerate() {
        let x = -4.5 + i as f32;
        ring.extend(arc((x + 0.5, base - long + 0.29), 0.29, PI, TAU, 6));
        if i < 8 {
            ring.extend(arc((x + 1.0, base), 0.21, PI, 0.0, 4));
        }
    }
    ring.push(Vec2::new(4.6, base + 0.12));
    ring.extend(arc((4.1, 0.60), 0.5, 0.0, FRAC_PI_2, 5));
    ring.extend(arc((-4.1, 0.60), 0.5, FRAC_PI_2, PI, 5));
    let mut sign = Shape::new();
    cabinet(&mut sign, &[ring], (0.0, 0.34), (0x6C8FE0, 0x32447E));
    cut_out(&mut sign, Face::Fat, "Slush Fund", v(0.0, 0.33, 0.46), (7.2, 1.12), 0.08, (0xFFF6E4, 0x3E549A));
    m.add(&sign, Transform::from_xyz(-2.9, 5.0, 0.08));
}

// ------------------------------------------------------------------- Extra Life Arcade

/// Six rows of seven dots, as every heart was drawn then.
const HEART: [&[u8; 7]; 6] = [b".##.##.", b"#######", b"#######", b".#####.", b"..###..", b"...#..."];

fn heart(m: &mut Shape, at: Vec3, dot: f32, full: bool) {
    let set = |r: i32, c: i32| r >= 0 && c >= 0 && HEART.get(r as usize).and_then(|row| row.get(c as usize)) == Some(&b'#');
    let edge = |r: i32, c: i32| set(r, c) && [(0, 1), (1, 0), (0, -1), (-1, 0)].iter().any(|(a, b)| !set(r + a, c + b));
    m.glowing();
    for r in 0..6 {
        let on = |c: i32| if full { set(r, c) } else { edge(r, c) };
        let mut c = 0;
        while c < 7 {
            let from = c;
            while on(c) {
                c += 1;
            }
            if c > from {
                m.cube(at + v(((from + c) as f32 / 2.0 - 3.5) * dot, (2.5 - r as f32) * dot, 0.0), v((c - from) as f32 * dot, dot, 0.08), AMBER);
            }
            c += 1;
        }
    }
    m.lit();
}

pub fn extra_life(m: &mut Shape) {
    let window = pane(-9.0, 4.4, 0.45, 3.0);
    let it = Shop { which: 1, windows: &[window], door: way_in(5.9, 8.5), color: 0x3A2E60, deep: 3.4, room: (0x43346E, 0x33285A), light: 0xCDBBF4, lamps: false };
    it.build(m, &[], |m| {
        for i in 0..11 {
            let x = -8.4 + i as f32 * 1.5;
            let (body, screen) = ([0x5E4688, 0x3E6E8C, 0x8C5F86][i % 3], [0x8FC4E8, 0xF5C070, 0xA8D89A, 0xD9A8F0][i * 3 % 4]);
            m.cube(v(x, STEP + 0.50, -2.75), v(0.95, 1.0, 0.95), body);
            m.cube(v(x, STEP + 1.50, -2.95), v(0.95, 1.05, 0.60), body);
            m.cube(v(x, STEP + 1.02, -2.42), v(0.88, 0.10, 0.45), DARK);
            for k in 0..3 {
                m.cube(v(x - 0.1 + k as f32 * 0.16, STEP + 1.09, -2.36), v(0.08, 0.05, 0.08), [AMBER, CREAM, LIME][k]);
            }
            m.rod(v(x - 0.3, STEP + 1.06, -2.36), v(x - 0.3, STEP + 1.24, -2.36), 0.025, 5, CREAM);
            for side in [-0.5, 0.5] {
                m.cube(v(x + side, STEP + 1.5, -2.82), v(0.07, 1.1, 0.72), signs::fade(body, DARK, 0.4));
            }
            m.glowing();
            m.cube(v(x, STEP + 1.44, -2.64), v(0.76, 0.60, 0.04), screen);
            m.cube(v(x, STEP + 1.44 + 0.12, -2.61), v(0.34, 0.12, 0.03), DARK);
            m.cube(v(x + [0.15, -0.2, 0.0][i % 3], STEP + 1.25, -2.61), v(0.14, 0.10, 0.03), DARK);
            m.cube(v(x, STEP + 1.90, -2.60), v(0.90, 0.22, 0.10), signs::fade(screen, 0xFFFFFF, 0.3));
            m.lit();
        }
        // Those who play, from behind. One of them has just won.
        for (x, up, color) in [(-8.4, false, 0xD9902E), (-5.4, false, 0x4F9A8C), (-3.9, false, CREAM), (-0.9, true, 0xD9A92E), (2.1, false, 0x8FA4D8), (5.1, false, 0xC98B8A)] {
            player(m, v(x, STEP, -1.85), up, color);
        }
        // Specks on the carpet that only show in the dark.
        m.glowing();
        for i in 0..26 {
            let r = |k: i32| rand(i + 9, k);
            let (x, z) = (-9.0 + r(1) * 18.0, -0.3 - r(2) * 1.2);
            m.floor((x, x + 0.22), (z, z + 0.14), STEP + 0.012, [0x7A5CC0, 0x4F8AA8, 0x9A8A4E][i as usize % 3]);
        }
        m.lit();
    });
    // Its corners go in steps, as everything in there does.
    let mut sign = Shape::new();
    let ring = Corner::Step(0.62).outline((13.0, 1.75));
    plate(&mut sign, &[ring], (0.0, 0.28), (NIGHT, 0x1E1838), false);
    signs::rim(&mut sign, v(0.0, 0.0, 0.31), (13.0, 1.75), Corner::Step(0.62), 0.06, 0.07, 0x5E4688);
    cut_out(&mut sign, Face::Block, "EXTRA LIFE ARCADE", v(-1.35, 0.0, 0.42), (8.6, 0.80), 0.07, (VIOLET, 0x4A3A78));
    for i in 0..3 {
        heart(&mut sign, v(3.72 + i as f32 * 0.86, 0.0, 0.36), 0.105, i < 2);
    }
    m.add(&sign, Transform::from_xyz(0.0, 4.4, 0.08));
}

/// Somebody at a machine, seen from behind, with both hands on it or up in the air.
fn player(m: &mut Shape, at: Vec3, up: bool, color: Rgb) {
    m.block_at(at.x, (at.y, at.y + 0.8), (0.14, at.z - 0.08, at.z + 0.08), (0.17, at.z - 0.1, at.z + 0.1), 0x3E3560);
    m.block_at(at.x, (at.y + 0.8, at.y + 1.42), (0.18, at.z - 0.1, at.z + 0.1), (0.25, at.z - 0.11, at.z + 0.11), color);
    m.sphere(at + v(0.0, 1.62, 0.0), v(0.15, 0.18, 0.16), (6, 9), |_, _| 0x57406A);
    for side in [-1.0f32, 1.0] {
        let hand = if up { v(side * 0.42, 1.92, -0.05) } else { v(side * 0.20, 1.10, -0.42) };
        m.rod(at + v(side * 0.24, 1.36, 0.0), at + hand, 0.055, 6, color);
    }
}

// ------------------------------------------------------------------- Backspin Records

pub fn backspin(m: &mut Shape) {
    let windows = [pane(-9.0, -0.6, 0.85, 3.0), pane(4.6, 9.0, 0.85, 3.0)];
    let it = Shop { which: 2, windows: &windows, door: way_in(0.9, 3.2), color: OXBLOOD, deep: 3.2, room: (0x9A6A58, 0x6B4A3A), light: 0xFFDCA0, lamps: true };
    const SLEEVES: [Rgb; 7] = [0x4F8A86, CREAM, 0xD9902E, 0x5C6FB0, 0x8C5F86, 0xE0C070, 0x3E4C70];
    it.build(m, &[], |m| {
        // A wall of sleeves, and bins to dig through.
        for i in 0..17 {
            for row in 0..2 {
                let (x, y) = (-8.6 + i as f32 * 1.07, 1.72 + row as f32 * 0.82);
                m.cube(v(x, y, -3.12), v(0.70, 0.70, 0.06), SLEEVES[(i * 3 + row * 2) % 7]);
                if (i + row) % 3 == 0 {
                    m.disc(v(x, y, -3.07), 0.23, SLEEVES[(i * 3 + row * 2 + 3) % 7]);
                }
            }
        }
        for (i, x) in [-7.9, -5.7, -3.5, -1.3, 5.6, 7.8].into_iter().enumerate() {
            m.cube(v(x, STEP + 0.55, -1.5), v(1.9, 0.46, 0.9), 0xA8745A);
            for side in [-0.85, 0.85] {
                m.cube(v(x + side, STEP + 0.17, -1.5), v(0.08, 0.34, 0.8), 0x6B4A3A);
            }
            for k in 0..3 {
                for d in 0..3 {
                    m.cube(v(x - 0.6 + k as f32 * 0.6, STEP + 0.86 + d as f32 * 0.03, -1.25 - d as f32 * 0.22), v(0.50, 0.46, 0.04), SLEEVES[(i + k * 2 + d * 3) % 7]);
                }
            }
        }
        // What is playing right now.
        m.cube(v(1.6, STEP + 0.50, -2.4), v(2.2, 1.0, 0.7), 0x6B4A3A);
        m.lathe(v(1.6, STEP + 1.0, -2.4), &[(0.30, 0.0), (0.30, 0.05), (0.10, 0.055), (0.0, 0.055)], 14, |i| if i < 2 { DARK } else { AMBER });
        someone(m, v(2.4, STEP, -2.95), false, 0x5C8FB8);
        someone(m, v(-4.4, STEP, -2.3), false, 0xD9902E);
    });
    // All of the wall over the windows is one dark field with the name painted on it.
    m.cube(v(0.45, 4.95, 0.02), v(18.6, 2.7, 0.10), OXBLOOD);
    m.cube(v(0.45, 3.56, 0.04), v(18.7, 0.12, 0.18), TRIM);
    m.glowing();
    painted(m, Face::Script, "Backspin Records", v(-2.0, 4.95, 0.11), (10.6, 1.95), 0xEBD9C4);
    m.lit();
    // A record stands out over the walk: side A for those who come, side B for those who go.
    const R: f32 = 0.80;
    let c = v(6.6, 4.85, 0.98);
    for (dy, z) in [(1.02, 0.80), (-1.02, 0.80)] {
        m.rod(c.with_z(0.05) + Vec3::Y * dy, v(c.x, c.y + dy, z + 0.2), 0.04, 6, STEEL);
        m.rod(v(c.x, c.y + dy, 0.98), v(c.x, c.y + dy * 0.80, 0.98), 0.04, 6, STEEL);
    }
    for (side, letter) in [(-1.0f32, "A"), (1.0, "B")] {
        let mut face = Shape::new();
        turned(&mut face, Vec3::ZERO, &[(R + 0.07, 0.0), (R + 0.07, 0.10), (R, 0.10), (R, 0.09), (0.66, 0.09), (0.64, 0.075), (0.60, 0.075), (0.58, 0.09), (0.46, 0.09)], 28, |i| if i < 3 { 0xD9C4B4 } else if (4..7).contains(&i) { 0x57506E } else { 0x2A2440 });
        face.glowing();
        turned(&mut face, Vec3::ZERO, &[(0.46, 0.09), (0.46, 0.115), (0.0, 0.115)], 22, |_| AMBER);
        painted(&mut face, Face::Block, letter, v(0.0, -0.06, 0.15), (0.34, 0.40), DARK);
        painted(&mut face, Face::Deco, "SIDE", v(0.0, 0.27, 0.15), (0.34, 0.11), DARK);
        m.add(&face, Transform::from_translation(c).with_rotation(Quat::from_rotation_y(side * FRAC_PI_2)));
    }
}

// ------------------------------------------------------------------- The Rim Reaper

/// He takes the wheels first.
pub fn rim_reaper(m: &mut Shape) {
    let window = pane(0.4, 5.2, 0.85, 3.0);
    let gate = pane(-8.8, -1.0, STEP - 0.02, 3.4);
    let it = Shop { which: 3, windows: &[window], door: way_in(6.4, 8.8), color: 0x3E3A56, deep: 3.6, room: (0x8A8099, 0x6E6A86), light: 0xFFE7B8, lamps: true };
    it.build(m, &[gate], |m| {
        let mut racks = Shape::new();
        goods(&mut racks, &pane(0.2, 6.0, 0.0, 3.0), Icon::Tire, 66);
        m.add(&racks, Transform::from_xyz(0.0, STEP - rooms::FLOOR, rooms::DEEP - 3.6));
        // A car on the lift that has come with four and will leave with three.
        const TOP: f32 = 0.92;
        let at = v(-4.9, STEP, -2.0);
        for x in [-2.35, 2.35] {
            m.cube(at + v(x, 1.6, -0.6), v(0.30, 3.2, 0.34), TANGERINE);
            m.cube(at + v(x * 0.78, TOP - 0.10, 0.10), v(0.95, 0.12, 0.9), 0x57536E);
        }
        let body = [(-2.0, 0.30), (-1.95, 0.75), (-1.05, 0.86), (-0.55, 1.32), (0.75, 1.32), (1.25, 0.88), (2.0, 0.80), (2.05, 0.30)];
        let mut ring: Vec<Vec2> = body.iter().rev().map(|&(x, y)| Vec2::new(x + at.x, y + STEP + TOP - 0.2)).collect();
        let base = STEP + TOP - 0.2;
        for x in [-1.25f32, 1.30] {
            ring.extend(arc((at.x + x, base + 0.28), 0.40, PI, 0.0, 8));
        }
        plate(m, &[ring], (at.z - 0.8, at.z + 0.75), (0x4F8A86, 0x3A6A6C), false);
        let glass = [(-0.95, 0.88), (-0.50, 1.24), (0.70, 1.24), (1.08, 0.90)];
        plate(m, &[glass.iter().rev().map(|&(x, y)| Vec2::new(x + at.x, y + base)).collect()], (at.z + 0.7, at.z + 0.78), (0x2E2A4C, 0x2E2A4C), false);
        rooms::tire(m, v(at.x - 1.25, base + 0.28, at.z + 0.68), 0.36, CHROME);
        turned(m, v(at.x + 1.30, base + 0.28, at.z + 0.55), &[(0.17, 0.0), (0.17, 0.10), (0.05, 0.12), (0.05, 0.2), (0.0, 0.2)], 12, |_| 0xB9A9B4);
        rooms::tire(m, v(at.x + 3.0, STEP + 0.37, -0.9), 0.38, CHROME);
        someone(m, v(at.x + 2.15, STEP, -0.75), false, 0x3E3560);
        someone(m, v(7.3, STEP, -2.6), false, TANGERINE);
    });
    // The gate is rolled up half of the way, and stays like that.
    let (x, w) = (gate.middle(), gate.wide());
    for i in 0..4 {
        let y = 2.42 + i as f32 * 0.25;
        let q = |y: f32, z: f32| [v(gate.x.0, y, z), v(gate.x.1, y, z)];
        let (a, b, c) = (q(y, -0.10), q(y + 0.20, -0.03), q(y + 0.25, -0.10));
        m.quad(a[0], a[1], b[1], b[0], 0x9A95A8).quad(b[0], b[1], c[1], c[0], 0x6E6A86);
    }
    m.cube(v(x, 2.38, -0.06), v(w, 0.12, 0.12), 0x57536E);
    m.cube(v(x, 3.50, 0.06), v(w + 0.5, 0.30, 0.34), 0x57536E);
    for x in [gate.x.0 - 0.1, gate.x.1 + 0.1] {
        m.cube(v(x, 1.75, 0.03), v(0.24, 3.24, 0.20), 0x57536E);
        m.cube(v(x, 0.55, 0.14), v(0.26, 0.9, 0.10), AMBER);
    }
    // The name, and under it, as its line, what he works with.
    let mut sign = Shape::new();
    plate(&mut sign, &[Corner::Cut(0.22).outline((14.6, 2.5))], (0.0, 0.14), (0x343048, 0x242036), false);
    signs::bolts(&mut sign, v(0.0, 0.0, 0.15), (14.0, 2.0), 0.07, STEEL);
    cut_out(&mut sign, Face::Block, "THE RIM REAPER", v(-1.0, 0.27, 0.34), (10.6, 1.02), 0.10, (LIME, 0x5A7A3A));
    let shaft = [(-6.5, -0.93), (-3.4, -0.80), (0.0, -0.78), (3.4, -0.86), (5.05, -0.96)].map(|(x, y)| v(x, y, 0.24));
    // It shines like the letters, or nobody would see it at night.
    sign.glowing();
    pipe(&mut sign, &bow(&shaft, 1.2), 0.085, 7, 0xB98A5C);
    for x in [-3.9, -0.6] {
        sign.rod(v(x, -0.80, 0.24), v(x + 0.10, -0.52, 0.30), 0.055, 6, 0xB98A5C);
    }
    sign.lit();
    sign.cube(v(5.0, -0.94, 0.24), v(0.36, 0.24, 0.20), STEEL);
    let mut blade: Vec<Vec2> = arc((5.10, 0.22), 1.30, -FRAC_PI_2, 1.15, 14).map(|p| Vec2::new(5.10 + (p.x - 5.10) * 1.28, p.y)).collect();
    blade.extend(arc((5.02, 0.36), 1.10, 1.02, -FRAC_PI_2, 12).map(|p| Vec2::new(5.02 + (p.x - 5.02) * 1.16, p.y)));
    cabinet(&mut sign, &[blade], (0.20, 0.30), (0xE4E0EC, 0x8A8099));
    m.add(&sign, Transform::from_xyz(-0.2, 4.92, 0.05));
}

// ------------------------------------------------------------------- Sole Mates

/// A shoe from the side, its heel at x 0 and its toe at 4.6, and the sole under it.
fn shoe() -> (Vec<Vec2>, Vec<Vec2>) {
    const UPPER: [(f32, f32); 11] = [(4.50, 0.42), (4.52, 0.72), (4.20, 1.00), (3.55, 1.18), (2.90, 1.48), (2.30, 2.02), (1.95, 2.18), (1.55, 1.92), (0.95, 1.72), (0.40, 1.98), (0.10, 1.86)];
    let n = UPPER.len();
    let at = |i: usize| Vec2::from(UPPER[i.min(n - 1)]);
    let mut upper = dots(&[(0.16, 0.42)]);
    for i in 0..n - 1 {
        let (a, b, c, d) = (at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2));
        upper.extend([0.0, 0.33, 0.67].map(|t: f32| (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t + (b * 3.0 - a - c * 3.0 + d) * t * t * t) * 0.5));
    }
    upper.push(at(n - 1));
    let sole = [arc((0.20, 0.23), 0.23, FRAC_PI_2, PI * 1.5, 5).collect::<Vec<_>>(), arc((4.45, 0.26), 0.26, -FRAC_PI_2, FRAC_PI_2, 5).collect()].concat();
    (upper, sole)
}

/// One sign for the left foot and one for the right.
pub fn sole_mates(m: &mut Shape) {
    let windows = [pane(-8.9, -2.3, 0.62, 3.0), pane(2.3, 8.9, 0.62, 3.0)];
    let it = Shop { which: 4, windows: &windows, door: way_in(-1.3, 1.3), color: LEATHER, deep: 3.0, room: (0xE0BC92, 0xA8745A), light: 0xFFE7B8, lamps: true };
    it.build(m, &[], |m| {
        const PAIRS: [Rgb; 6] = [0x5C8FB8, 0xD9902E, CREAM, 0x8C5F86, 0x4F8A86, 0x5B4F75];
        for row in 0..3 {
            let y = 1.02 + row as f32 * 0.66;
            m.cube(v(0.0, y - 0.03, -2.72), v(18.2, 0.07, 0.5), 0x9A6A4A);
            for i in 0..12 {
                let x = -8.3 + i as f32 * 1.51;
                let color = PAIRS[(i * 5 + row * 2) % 6];
                for side in [-1.0f32, 1.0] {
                    let x = x + side * 0.17;
                    m.cube(v(x, y + 0.05, -2.62), v(0.24, 0.09, 0.42), CREAM);
                    m.block_at(x, (y + 0.095, y + 0.20), (0.105, -2.82, -2.44), (0.085, -2.80, -2.54), color);
                    m.block_at(x, (y + 0.20, y + 0.34), (0.095, -2.82, -2.62), (0.085, -2.81, -2.66), color);
                }
            }
        }
        for x in [-5.6, 5.6] {
            // A bench to sit on, and a mirror for feet.
            m.cube(v(x, STEP + 0.44, -1.2), v(2.6, 0.14, 0.6), 0x4F8A86);
            for side in [-1.1, 1.1] {
                m.cube(v(x + side, STEP + 0.19, -1.2), v(0.10, 0.38, 0.5), 0x6B4A3A);
            }
            m.cube(v(x + 2.0, STEP + 0.36, -1.35), v(0.62, 0.72, 0.10), 0x6B4A3A);
            m.glowing().cube(v(x + 2.0, STEP + 0.37, -1.31), v(0.48, 0.56, 0.06), 0xDCE8E4).lit();
        }
        staff::sitter(m, v(-6.1, STEP, -1.22), 0.51);
        staff::shoes(m, v(3.3, STEP, -1.7));
    });
    for it in windows {
        shade(m, (it.x.0 - 0.15, it.x.1 + 0.15), 3.52, 7, (LEATHER, CREAM));
    }
    let (upper, sole) = shoe();
    for (side, text, color, dark) in [(-1.0f32, "SOLE", 0xFFBE45, 0x9A6428), (1.0, "MATES", 0xFFF1D6, 0xA08A84)] {
        let to = |ring: &[Vec2]| -> Vec<Vec2> {
            let all = ring.iter().map(|p| Vec2::new(side * (p.x + 0.10), p.y));
            if side > 0.0 { all.collect() } else { all.rev().collect() }
        };
        let mut it = Shape::new();
        cabinet(&mut it, &[to(&upper)], (0.0, 0.30), (color, dark));
        cabinet(&mut it, &[to(&sole)], (0.0, 0.38), if side > 0.0 { (0xE0A93A, dark) } else { (0xFFF1D6, dark) });
        // Laces, and the cap of its toe.
        for k in 0..3 {
            let (x, y) = (2.24 + k as f32 * 0.36, 1.88 - k as f32 * 0.21);
            let q = [(x - 0.26, y - 0.27), (x - 0.18, y - 0.33), (x + 0.10, y - 0.02), (x + 0.02, y + 0.04)];
            plate(&mut it, &[to(&dots(&q))], (0.30, 0.36), (LEATHER, LEATHER), false);
        }
        it.glowing();
        painted(&mut it, Face::Comic, text, v(side * (2.12 + 0.10), 0.81, 0.34), ([2.2, 2.7][(side > 0.0) as usize], 0.54), 0x5A3A38);
        m.add(&it, Transform::from_xyz(side * 0.08, 3.62, 0.08).with_scale(v(1.08, 0.88, 1.0)));
    }
}

// ------------------------------------------------------------------- Hole 19

pub fn hole_19(m: &mut Shape) {
    let window = pane(-9.0, 3.8, 1.05, 3.05);
    let it = Shop { which: 5, windows: &[window], door: way_in(5.4, 8.0), color: 0x4F7E7C, deep: 3.4, room: (0x8FB8AC, 0xB9A9A4), light: 0xFFE2B0, lamps: false };
    it.build(m, &[], |m| {
        // The counter with its stools, and what is left of the pie.
        m.cube(v(-4.1, STEP + 0.52, -1.95), v(8.6, 1.04, 0.6), 0x4F7E7C);
        m.cube(v(-4.1, STEP + 1.08, -1.92), v(8.8, 0.10, 0.80), CREAM);
        for y in [0.35, 0.60, 0.85] {
            m.cube(v(-4.1, STEP + y, -1.64), v(8.6, 0.05, 0.03), CHROME);
        }
        for i in 0..6 {
            let at = v(-7.8 + i as f32 * 1.4, STEP, -1.15);
            m.lathe(at, &[(0.22, 0.0), (0.05, 0.05), (0.05, 0.72), (0.25, 0.74), (0.26, 0.86), (0.0, 0.88)], 12, |k| if k < 3 { CHROME } else { 0xC9573C });
        }
        for x in [-6.4, -2.2] {
            someone(m, v(x, STEP + 0.12, -1.15), false, if x < -5.0 { 0x5C8FB8 } else { 0xD9902E });
        }
        someone(m, v(-4.3, STEP, -2.7), false, CREAM);
        m.cube(v(-4.1, 1.60, -3.2), v(8.6, 0.08, 0.36), CHROME);
        for i in 0..9 {
            m.lathe(v(-8.0 + i as f32 * 0.34, 1.64, -3.2), &[(0.08, 0.0), (0.11, 0.16), (0.0, 0.16)], 8, |_| CREAM);
        }
        let case = v(-0.85, STEP + 1.13, -1.95);
        for k in 0..3 {
            m.cube(case + Vec3::Y * (0.03 + k as f32 * 0.42), v(1.5, 0.06, 0.6), CHROME);
        }
        for x in [-0.72, 0.72] {
            for z in [-0.27, 0.27] {
                m.cube(case + v(x, 0.44, z), v(0.05, 0.84, 0.05), CHROME);
            }
        }
        m.glowing().cube(case + v(0.0, 0.45, -0.27), v(1.40, 0.80, 0.03), 0xFFF1CE).lit();
        m.lathe(case + v(0.0, 0.06, 0.0), &[(0.24, 0.0), (0.27, 0.03), (0.0, 0.03)], 14, |_| CREAM);
        prism(m, &[Vec2::new(-0.18, 0.12), Vec2::new(0.18, 0.12), Vec2::new(0.0, -0.22)].map(|p| p + Vec2::new(case.x, case.z)), (case.y + 0.10, case.y + 0.25), (0xD9902E, 0xF0C080, 0xC98B3A));
        // Raised by a step, or the wall under the window would hide it.
        m.cube(v(2.25, STEP + 0.12, -1.55), v(2.75, 0.24, 1.6), 0x7E6A70);
        nook(m, v(2.25, STEP + 0.24, -1.55));
        // A lamp over every other stool, and one over the table.
        for (x, y) in [(-7.8, 2.45), (-5.0, 2.45), (-2.2, 2.45), (2.25, 2.25)] {
            let at = v(x, y, if x > 0.0 { -1.55 } else { -1.7 });
            m.rod(at, at.with_y(3.13), 0.02, 4, DARK);
            m.lathe(at, &[(0.30, 0.0), (0.12, 0.20), (0.0, 0.22)], 12, |_| 0xC9573C);
            m.glowing().lathe(at, &[(0.0, 0.02), (0.27, 0.02)], 12, |_| 0xFFF1CE);
            m.lit();
        }
    });
    // Steel in ribs under the window and around the name.
    for k in 0..3 {
        m.cube(v(-2.6, 0.64 + k as f32 * 0.15, 0.03), v(12.9, 0.09, 0.12), CHROME);
    }
    let mut sign = Shape::new();
    const HIGH: f32 = 1.95;
    for (k, color) in [0xC9BDC4, 0x8A8099, 0xC9BDC4, 0x8A8099].into_iter().enumerate() {
        let by = k as f32 * 0.09;
        let h = HIGH - by * 2.0;
        plate(&mut sign, &[Corner::Round(h * 0.49).outline((13.2 - by * 2.0, h))], (0.0, 0.20 + k as f32 * 0.05), (color, 0x6E6A86), false);
    }
    plate(&mut sign, &[Corner::Round(0.58).outline((12.48, 1.23))], (0.0, 0.42), (0x2E3A50, 0x22283C), false);
    const WORD: (f32, f32) = (10.4, 0.82);
    cut_out(&mut sign, Face::Tube, "HOLE 19 DINER", v(0.0, 0.0, 0.56), WORD, 0.05, (0xFFD890, 0x8C6A58));
    // Its first O is a hole, so there is a pin in it.
    let long = |text: &str| letters_wide(Face::Tube, text);
    let x = ((long("H") + long("O") / 2.0) / long("HOLE 19 DINER") - 0.5) * WORD.0;
    sign.glowing().rod(v(x, -0.10, 0.62), v(x, 1.72, 0.62), 0.035, 6, CREAM).lit();
    let flag = dots(&[(x + 0.03, 1.10), (x + 0.95, 1.40), (x + 0.03, 1.70)]);
    cabinet(&mut sign, &[flag], (0.60, 0.64), (AMBER, 0xB07A2E));
    m.add(&sign, Transform::from_xyz(-0.4, 4.75, 0.06));
}

/// Two benches that look at each other over a table, seen from their side. The middle of its floor is at `at`.
fn nook(m: &mut Shape, at: Vec3) {
    const RED: Rgb = 0xC9573C;
    for side in [-1.0f32, 1.0] {
        m.cube(at + v(side * 0.90, 0.17, 0.0), v(0.52, 0.34, 1.24), 0x8C4A48);
        slab(m, at + v(side * 0.89, 0.34, 0.0), (0.68, 1.32), 0.15, Corner::Round(0.06), 0.03, (RED, RED));
        m.cube(at + v(side * 1.20, 0.62, 0.0), v(0.15, 1.10, 1.36), RED);
        m.rod(at + v(side * 1.20, 1.18, -0.70), at + v(side * 1.20, 1.18, 0.70), 0.10, 8, CREAM);
    }
    m.lathe(at, &[(0.28, 0.0), (0.26, 0.04), (0.06, 0.07), (0.06, 0.70), (0.0, 0.70)], 12, |_| CHROME);
    under(m, at + Vec3::Y * 0.70, (0.98, 1.20), Corner::Round(0.12), 0x8A8099);
    slab(m, at + Vec3::Y * 0.70, (0.98, 1.20), 0.07, Corner::Round(0.12), 0.0, (CHROME, CREAM));
    // Two cups that somebody has left.
    for (x, z) in [(-0.22, 0.30), (0.24, 0.12)] {
        m.lathe(at + v(x, 0.77, z), &[(0.05, 0.0), (0.075, 0.12), (0.06, 0.12), (0.0, 0.09)], 9, |i| if i < 2 { 0x4F7E7C } else { 0x6B4A3A });
    }
}

/// How wide a line of text is by itself.
fn letters_wide(face: Face, text: &str) -> f32 {
    crate::lettering::outline(face, text).1
}

// ------------------------------------------------------------------- Phone Home

/// A phone that is lying on its side, and has been dropped.
pub fn phone_home(m: &mut Shape) {
    let windows = [pane(-9.0, -3.4, 0.62, 3.0), pane(-2.4, 4.6, 0.62, 3.0)];
    let it = Shop { which: 6, windows: &windows, door: way_in(5.9, 8.5), color: 0x4A5E5C, deep: rooms::DEEP, room: (0xD9B98E, 0xA8845E), light: 0xF4F0D0, lamps: true };
    it.build(m, &[], |m| {
        let mut all = Shape::new();
        for (i, it) in windows.into_iter().enumerate() {
            goods(&mut all, &it, Icon::Phone, 72 + i as i32);
        }
        m.add(&all, Transform::from_xyz(0.0, STEP - rooms::FLOOR, 0.0));
        staff::phones(m, v(7.0, STEP, -1.7));
        someone(m, v(2.6, STEP, -1.75), false, 0x4F8A86);
    });
    const SIZE: (f32, f32) = (9.4, 2.5);
    let mut sign = Shape::new();
    plate(&mut sign, &[Corner::Round(0.42).outline(SIZE)], (0.0, 0.34), (0x4A3F6E, 0x34305A), false);
    signs::rim(&mut sign, v(0.0, 0.0, 0.37), SIZE, Corner::Round(0.42), 0.05, 0.06, 0x7A6FA0);
    // Its buttons, its ear and its camera.
    for x in [-2.4, -1.5] {
        sign.cube(v(x, SIZE.1 / 2.0 + 0.03, 0.17), v(0.66, 0.08, 0.14), 0x7A6FA0);
    }
    sign.cube(v(-4.38, 0.0, 0.36), v(0.09, 0.62, 0.04), 0x201C44);
    sign.disc(v(4.36, 0.0, 0.37), 0.15, 0x7A6FA0);
    let screen = Corner::Round(0.10).outline((8.04, 2.06));
    cabinet(&mut sign, &[screen], (0.30, 0.39), (0xD4F0E0, 0x34305A));
    sign.glowing();
    painted(&mut sign, Face::Fat, "Phone Home", v(-0.10, -0.02, 0.43), (6.7, 1.22), 0x3A2F62);
    // From where it landed.
    let hit = v(4.02, 1.03, 0.42);
    for way in [&[(0.0, 0.0), (-0.55, -0.28), (-0.72, -0.70), (-1.20, -0.92)][..], &[(0.0, 0.0), (-0.20, -0.55), (-0.08, -0.98), (-0.34, -1.50)], &[(-0.55, -0.28), (-1.10, -0.18), (-1.62, -0.34)]] {
        for pair in way.windows(2) {
            let p = |(x, y): (f32, f32)| hit + v(x, y, 0.0);
            let (a, b) = (p(pair[0]), p(pair[1]));
            let side = (b - a).normalize().cross(Vec3::Z) * 0.028;
            sign.quad(a + side, b + side, b - side, a - side, 0x57507E);
        }
    }
    sign.lit();
    m.add(&sign, Transform::from_xyz(-1.0, 4.72, 0.08));
}

// ------------------------------------------------------------------- Snack Swing

/// Behind the pumps, with its front to them: hot dogs under a hot dog. There is no walk around it, so a car stops only at
/// the edge of `meet::SHOP`. Its walls stand `IN` behind that, and nothing on them comes out further.
pub fn snack_swing(m: &mut Shape) {
    const IN: f32 = 0.30;
    let shop = meet::SHOP;
    let (wide, deep) = (shop.half_length * 2.0 - IN * 2.0, shop.half_width * 2.0 - IN);
    let mut store = Shape::new();
    let windows = [pane(-10.0, -2.2, 0.72, 2.85), pane(4.3, 10.0, 0.72, 2.85)];
    let door = pane(-1.2, 1.4, STEP - 0.02, 2.95);
    house(&mut store, (wide, deep, shop.high), &[windows[0], door, windows[1]], BLUSH, (CREAM, TANGERINE));
    // The curb it stands on reaches just as far.
    store.cube(v(0.0, 0.02, IN / 2.0 - 0.005), v(wide, 0.18, IN - 0.01), CONCRETE);
    for (side, back) in [(1.0f32, true), (-1.0, false)] {
        let mut one = Shape::new();
        flank(&mut one, deep, side, back);
        store.add(&one, Transform::from_xyz(side * wide / 2.0, 0.0, -deep / 2.0).with_rotation(Quat::from_rotation_y(side * FRAC_PI_2)));
    }
    let mut room = Shape::new();
    inside(&mut room, pane(-10.4, 10.4, STEP, 3.05), (STEP, 3.2), (0xD9AE82, 0xB08A78), 0xFFE7B8, true, snacks);
    store.add(&room, Transform::from_xyz(0.0, 0.0, -0.2));
    for it in windows {
        casing(&mut store, it, 3, TANGERINE);
    }
    entry(&mut store, door, 0x5A4A5E);
    ice(&mut store, 2.85);
    // A thin roof over the front, higher than any car. All of the wall under it lies in its shade, so that the edge of the
    // shade of the big roof over the pumps doesn't run across windows and door.
    store.cube(v(0.0, 2.99, 0.38), v(wide, 0.10, 0.76), CREAM);
    store.cube(v(0.0, 2.95, 0.80), v(wide, 0.26, 0.08), TANGERINE);
    for x in [-10.45, -1.75, 1.95, 10.45] {
        let mut it = Shape::new();
        plate(&mut it, &[dots(&[(0.0, 2.52), (0.62, 2.90), (0.62, 2.94), (0.0, 2.94)])], (-0.05, 0.05), (TANGERINE, TANGERINE), true);
        store.add(&it, Transform::from_xyz(x, 0.0, 0.0).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)));
    }
    let mut sign = Shape::new();
    let round = |w: f32, h: f32| Corner::Round(h * 0.49).outline((w, h));
    // Two halves of a bun, round on their backs, and a sausage that is longer.
    let bun = |up: f32| -> Vec<Vec2> {
        let back = (0..=20).map(|i| i as f32 / 20.0 * PI).map(|a| Vec2::new(a.cos().abs().powf(0.55) * a.cos().signum() * 4.35, a.sin().powf(0.75) * 0.76));
        if up > 0.0 { back.collect() } else { back.map(|p| Vec2::new(-p.x, -p.y)).collect() }
    };
    cabinet(&mut sign, &[bun(1.0)], (0.0, 0.10), (0xE8A24A, 0x9A5F2A));
    cabinet(&mut sign, &[bun(-1.0)], (0.0, 0.16), (0xD18A38, 0x9A5F2A));
    cabinet(&mut sign, &[round(10.4, 0.80)], (0.02, 0.21), (0x9A4A30, 0x6B3428));
    // Where it has lain on the grill.
    for x in [-4.72, -4.38, 4.38, 4.72] {
        plate(&mut sign, &[dots(&[(x - 0.12, -0.24), (x, -0.24), (x + 0.14, 0.24), (x + 0.02, 0.24)])], (0.21, 0.24), (0x5A2C2A, 0x5A2C2A), false);
    }
    sign.glowing();
    painted(&mut sign, Face::Fat, "Snack Swing", v(0.0, 0.0, 0.25), (6.6, 0.60), 0xFFF1D6);
    sign.lit();
    store.add(&sign, Transform::from_xyz(0.1, 3.83, 0.02));
    m.add(&store, stand(shop.x - shop.half_width + IN, 0.0, shop.s, -FRAC_PI_2));
}

const BLUSH: Rgb = 0xB5938F;

/// A side of it: the plinth goes around the corner, and there are two quiet panels, or one and the door for the boxes.
/// Its front corner is on the side of `-corner`.
fn flank(m: &mut Shape, wide: f32, corner: f32, back: bool) {
    for (y, high, deep, less, color) in [(0.22, 0.6, 0.12, 0.04, TANGERINE), (0.56, 0.07, 0.10, 0.05, CREAM)] {
        m.cube(v(corner * (less / 2.0 + 0.01), y, -0.02), v(wide - less + 0.02, high, deep), color);
    }
    const COLORS: (Rgb, Rgb) = (0xA38288, 0xC9A9A0);
    panel(m, -corner * 2.35, 4.0, (1.05, 3.95), COLORS);
    if !back {
        panel(m, corner * 2.35, 4.0, (1.05, 3.95), COLORS);
        return;
    }
    let x = corner * 1.55;
    m.cube(v(x, 1.27, 0.0), v(1.34, 2.54, 0.14), CREAM);
    m.cube(v(x, 1.22, 0.05), v(1.10, 2.36, 0.10), STEEL);
    m.cube(v(x, 0.28, 0.10), v(0.98, 0.36, 0.03), CHROME);
    m.cube(v(x - 0.42, 1.18, 0.13), v(0.05, 0.30, 0.07), CHROME);
    // The lamp over it.
    m.cube(v(x, 2.92, 0.10), v(0.42, 0.10, 0.24), PLUM);
    m.glowing().cube(v(x, 2.84, 0.11), v(0.32, 0.08, 0.16), WARM).lit();
    let x = corner * 3.9;
    m.rod(v(x, 0.1, 0.12), v(x, 4.4, 0.12), 0.075, 8, COLORS.1);
    m.cube(v(x, 4.42, 0.12), v(0.32, 0.30, 0.24), COLORS.1);
    for y in [0.95, 2.6] {
        m.cube(v(x, y, 0.08), v(0.23, 0.08, 0.17), STEEL);
    }
}

/// Ice, by the door as everywhere: a chest that stands a little in the wall.
fn ice(m: &mut Shape, x: f32) {
    const WHITE: Rgb = 0xDCE4EC;
    const BLUE: Rgb = 0x4A6FA8;
    for side in [-0.6, 0.6] {
        m.cube(v(x + side, 0.18, 0.05), v(0.14, 0.18, 0.2), DARK);
    }
    m.cube(v(x, 0.87, -0.09), v(1.60, 1.22, 0.54), WHITE);
    // Its lid leans back, and says it.
    let ring = |x: f32| [v(x, 1.48, 0.23), v(x, 1.94, 0.10), v(x, 1.94, -0.35), v(x, 1.48, -0.35)];
    let (l, r) = (ring(x - 0.84), ring(x + 0.84));
    m.quad(l[0], r[0], r[1], l[1], BLUE).quad(l[1], r[1], r[2], l[2], WHITE).quad(l[3], r[3], r[0], l[0], BLUE);
    m.quad(l[3], l[0], l[1], l[2], BLUE).quad(r[0], r[3], r[2], r[1], BLUE);
    let mut word = Shape::new();
    painted(&mut word, Face::Block, "ICE", Vec3::Z * 0.015, (0.92, 0.27), CREAM);
    m.add(&word, Transform::from_xyz(x, 1.71, 0.165).with_rotation(Quat::from_rotation_x(-(0.13f32 / 0.46).atan())));
    for side in [-1.0f32, 1.0] {
        let c = x + side * 0.39;
        m.cube(v(c, 0.87, 0.19), v(0.72, 1.08, 0.05), 0xB4C8DE);
        m.cube(v(c - side * 0.27, 0.94, 0.25), v(0.06, 0.46, 0.05), DARK);
        for y in [0.48, 1.26] {
            m.cube(v(c + side * 0.33, y, 0.225), v(0.10, 0.09, 0.03), CHROME);
        }
    }
}

/// Hot dogs that have been going round since this morning on the left, and cold drinks on the right.
fn snacks(m: &mut Shape) {
    m.cube(v(-6.1, STEP + 0.50, -1.5), v(7.4, 1.0, 0.7), TANGERINE);
    m.cube(v(-6.1, STEP + 1.04, -1.5), v(7.6, 0.08, 0.86), CREAM);
    // The grill.
    let at = v(-7.2, STEP + 1.08, -1.45);
    for x in [-1.4, 1.4] {
        m.cube(at + v(x, 0.20, 0.0), v(0.10, 0.40, 0.64), 0x57536E);
    }
    m.cube(at + v(0.0, 0.07, 0.0), v(2.8, 0.14, 0.62), 0x8A8099);
    for k in 0..4 {
        let c = at + v(0.0, 0.17 + k as f32 * 0.05, 0.22 - k as f32 * 0.15);
        m.rod(c - Vec3::X * 1.35, c + Vec3::X * 1.35, 0.045, 7, CHROME);
        for i in 0..5 {
            let c = c + v(-1.05 + i as f32 * 0.52, 0.085, -0.05);
            pipe(m, &[c - v(0.19, 0.0, 0.0), c - v(0.16, 0.0, 0.0), c + v(0.16, 0.0, 0.0), c + v(0.19, 0.0, 0.0)], 0.055, 6, 0xB05A38);
        }
    }
    m.glowing().cube(at + v(0.0, 0.72, -0.15), v(2.8, 0.10, 0.4), 0xF5B060).lit();
    for x in [-1.40, 1.40] {
        m.cube(at + v(x, 0.55, -0.28), v(0.06, 0.4, 0.06), 0x57536E);
    }
    // Mustard, ketchup, and nobody knows.
    for (i, color) in [0xF0C040, 0xC9573C, 0x7FA85A].into_iter().enumerate() {
        m.lathe(v(-4.9 + i as f32 * 0.24, STEP + 1.08, -1.4), &[(0.075, 0.0), (0.075, 0.24), (0.02, 0.34), (0.0, 0.38)], 8, |_| color);
    }
    m.cube(v(-3.4, STEP + 1.24, -1.5), v(0.52, 0.32, 0.42), 0x5A4A5E);
    staff::cashier(m, v(-4.2, STEP, -2.15));
    m.glowing();
    for i in 0..2 {
        let c = v(-7.9 + i as f32 * 3.4, 2.60, -3.10);
        m.cube(c, v(3.0, 0.66, 0.08), 0xFFE2A0);
        painted(m, Face::Deco, ["HOT DOG", "OLDER DOG"][i], c + Vec3::Z * 0.07, ([1.9, 2.3][i], 0.26), LEATHER);
    }
    m.lit();
    // Four fridges.
    for i in 0..4 {
        let x = 5.0 + i as f32 * 1.42;
        m.cube(v(x, STEP + 1.15, -2.95), v(1.36, 2.3, 0.45), 0x5A4A5E);
        m.glowing().cube(v(x, STEP + 1.10, -2.71), v(1.18, 1.96, 0.04), 0xCFE6EC).lit();
        for row in 0..3 {
            let y = STEP + 0.22 + row as f32 * 0.62;
            m.cube(v(x, y, -2.62), v(1.18, 0.05, 0.16), 0x8A8099);
            for k in 0..4 {
                let color = [0x4F9A5C, 0xD9902E, 0x8C6FC4, 0x4A8CC8, 0xC9573C][(i * 2 + row * 3 + k / 2) % 5];
                m.lathe(v(x - 0.42 + k as f32 * 0.28, y + 0.025, -2.62), &[(0.085, 0.0), (0.085, 0.26), (0.035, 0.36), (0.035, 0.44), (0.0, 0.44)], 7, |_| color);
            }
        }
        m.cube(v(x + 0.55, STEP + 1.15, -2.55), v(0.05, 0.7, 0.06), CHROME);
    }
    m.cube(v(8.6, STEP + 0.45, -1.2), v(2.2, 0.9, 0.6), 0xA8745A);
    for i in 0..6 {
        m.cube(v(7.7 + i as f32 * 0.36, STEP + 1.06, -1.2), v(0.26, 0.34, 0.3), [0xD9902E, 0x4F8A86, CREAM][i % 3]);
    }
    staff::thirsty(m, v(5.4, STEP, -1.75));
}
