//! What one sees from the roof: the street twelve floors down, the roofs of the neighbors with what golfers aim at, and
//! the rest of the city in rings that get plainer the further out they are.

use std::sync::LazyLock;

use super::*;

/// How far down the street is.
pub const STREET: f32 = -42.0;

/// A building, seen from above. `z` is the world's.
#[derive(Clone, Copy)]
pub struct Block {
    pub x: f32,
    pub z: f32,
    pub half: (f32, f32),
    pub roof: f32,
}

const fn block(x: f32, z: f32, half: (f32, f32), roof: f32) -> Block {
    Block { x, z, half, roof }
}

/// The five that golfers aim at come first: the bank, the lofts, the press, the insurance, and the hotel.
const NEAR: [Block; 16] = [
    block(-22.0, 35.0, (17.0, 14.0), -14.0), block(26.0, -10.0, (15.0, 13.0), -6.0), block(-4.0, -37.0, (17.0, 13.0), 4.0), block(48.0, -58.0, (15.0, 13.0), 12.0), block(-46.0, -105.0, (19.0, 15.0), -10.0),
    block(27.0, 34.0, (15.0, 13.0), -25.0), block(-23.0, -2.0, (16.0, 15.0), -23.0), block(4.0, -96.0, (17.0, 18.0), -20.0), block(-62.0, -52.0, (18.0, 20.0), -24.0),
    block(-112.0, 165.0, (20.0, 30.0), -8.0), block(-110.0, 88.0, (18.0, 22.0), -20.0), block(114.0, 170.0, (22.0, 28.0), -13.0), block(112.0, 96.0, (20.0, 20.0), 9.0), block(108.0, 236.0, (17.0, 19.0), -24.0),
    block(-34.0, 320.0, (24.0, 20.0), -11.0), block(28.0, 318.0, (19.0, 19.0), 6.0),
];

/// Those, and the rest of downtown behind them: as many as there are, where no ball has to go through.
/// The tall ones that one finds one's way by.
const HIGH: [Block; 3] = [block(106.0, -220.0, (17.0, 17.0), 50.0), block(-136.0, -160.0, (15.0, 14.0), 78.0), block(-196.0, 20.0, (14.0, 12.0), 66.0)];

pub static NEIGHBORS: LazyLock<Vec<Block>> = LazyLock::new(|| {
    let mut all = [&NEAR[..], &HIGH[..]].concat();
    for (ring, (far, count)) in [(235.0f32, 22), (330.0, 28), (440.0, 34)].into_iter().enumerate() {
        for i in 0..count {
            let r = |k: i32| rand(i + 3100 + ring as i32 * 60, k);
            let a = (i as f32 + 0.25 + r(1) * 0.5) / count as f32 * TAU;
            let out = far + r(2) * 44.0;
            // From the middle of the deck, and in line with the streets.
            let (x, z) = (((a.sin() * out) / 8.0).round() * 8.0, 175.0 - ((a.cos() * out) / 8.0).round() * 8.0);
            let half = (11.0 + r(3) * 9.0, 11.0 + r(4) * 9.0);
            // Tall to the left and right of where the balls go, and low ahead, with something to look at in between.
            let ahead = a.cos() > 0.90;
            let tall = (0.5 + 0.5 * (a * 3.0 + 1.0).sin()).powi(2);
            let roof = if ahead { mix(-24.0, 12.0, r(5)) + ring as f32 * 9.0 } else { mix(-16.0, 26.0, r(5)) + tall * (24.0 + 40.0 * r(6)) } + ring as f32 * 8.0;
            if all.iter().all(|b| (b.x - x).abs() > b.half.0 + half.0 + 4.0 || (b.z - z).abs() > b.half.1 + half.1 + 4.0) {
                all.push(Block { x, z, half, roof });
            }
        }
    }
    all
});

pub struct Target {
    pub x: f32,
    y: f32,
    pub z: f32,
    pub wide: f32,
    /// How far to each side it goes.
    moves: f32,
    /// How far above and below its middle it counts.
    pub high: f32,
    pub points: u32,
    pub says: &'static str,
}

/// The one that moves.
pub const GONDOLA: usize = 2;

pub const TARGETS: [Target; 5] = [
    Target { x: -22.0, y: -13.8, z: 35.0, wide: 7.5, moves: 0.0, high: 1.0, points: 100, says: "CLEARED TO LAND" },
    Target { x: 26.0, y: 3.6, z: -10.0, wide: 5.6, moves: 0.0, high: 4.6, points: 200, says: "BONG" },
    Target { x: -4.0, y: -1.0, z: -22.0, wide: 4.6, moves: 11.0, high: 3.2, points: 400, says: "MISSED A SPOT" },
    Target { x: 48.0, y: 19.4, z: -46.0, wide: 6.4, moves: 0.0, high: 6.0, points: 300, says: "FULLY INSURED" },
    Target { x: -46.0, y: -9.6, z: -105.0, wide: 9.0, moves: 0.0, high: 1.4, points: 500, says: "POOL'S OPEN" },
];

impl Target {
    pub fn middle(&self, clock: f32) -> Vec3 {
        v(self.x + self.moves * (clock * 0.22).sin(), self.y, self.z)
    }
}

/// What a building is made of: walls, windows, the edge of the roof, and the roof.
const KINDS: [[Rgb; 4]; 6] = [
    [0xD5D9DC, 0x5F7F98, 0xEDEFEF, 0xA9B0B6], [0xB86B52, 0x3E5A70, 0xE2C9AE, 0x8E7A70], [0xDDD4C2, 0x587C96, 0xF2ECDD, 0xB4AB9A],
    [0x7399B5, 0x9CC0D6, 0xDFE8EC, 0x8C9CA8], [0xF0E3C8, 0x4E8A92, 0xFFF6E2, 0xBDB29C], [0x8FA3A0, 0x47697E, 0xDCE4E0, 0x8A9694],
];

/// Walls with a band of windows for every floor, or for every other one from far away.
fn house(m: &mut Shape, b: &Block, [wall, glass, trim, roof]: [Rgb; 4], floor: f32, piers: bool) {
    let (w, d) = (b.half.0 * 2.0, b.half.1 * 2.0);
    let mut box_ = |y: (f32, f32), more: f32, color: Rgb| {
        m.cube(v(b.x, (y.0 + y.1) / 2.0, b.z), v(w + more * 2.0, y.1 - y.0, d + more * 2.0), color);
    };
    box_((STREET, b.roof - 0.4), 0.0, glass);
    let floors = ((b.roof - 1.0 - STREET) / floor) as i32;
    for i in 0..floors {
        let y = b.roof - 1.4 - (i + 1) as f32 * floor;
        box_((y, y + floor * 0.46), 0.22, wall);
    }
    box_((b.roof - 1.9, b.roof - 0.5), 0.3, wall);
    box_((b.roof - 0.5, b.roof - 0.01), 0.55, trim);
    // The roof lies a little lower than its edge.
    m.floor((b.x - b.half.0, b.x + b.half.0), (b.z - b.half.1, b.z + b.half.1), b.roof, roof);
    for side in [-1.0f32, 1.0] {
        m.cube(v(b.x + side * (b.half.0 + 0.1), b.roof + 0.35, b.z), v(0.7, 0.8, d + 0.9), trim);
        m.cube(v(b.x, b.roof + 0.35, b.z + side * (b.half.1 + 0.1)), v(w + 0.9, 0.8, 0.7), trim);
    }
    if piers {
        for i in 0..=((w / 5.0) as i32) {
            let x = b.x - b.half.0 + i as f32 * w / (w / 5.0).floor();
            for side in [-1.0f32, 1.0] {
                m.cube(v(x, (STREET + b.roof - 1.0) / 2.0, b.z + side * (b.half.1 + 0.16)), v(0.8, b.roof - 1.0 - STREET, 0.7), wall);
            }
        }
        for i in 1..((d / 5.0) as i32) {
            let z = b.z - b.half.1 + i as f32 * d / (d / 5.0).floor();
            for side in [-1.0f32, 1.0] {
                m.cube(v(b.x + side * (b.half.0 + 0.16), (STREET + b.roof - 1.0) / 2.0, z), v(0.7, b.roof - 1.0 - STREET, 0.8), wall);
            }
        }
    }
}

/// Boxes with grilles, a skylight, and the little house where the stairs end.
fn clutter(m: &mut Shape, b: &Block, seed: i32, keep: impl Fn(f32, f32) -> bool) {
    for i in 0..7 {
        let r = |k: i32| rand(seed * 11 + i + 3400, k);
        let (x, z) = (b.x + (r(1) - 0.5) * (b.half.0 * 2.0 - 6.0), b.z + (r(2) - 0.5) * (b.half.1 * 2.0 - 6.0));
        if !keep(x, z) {
            continue;
        }
        match i % 4 {
            0 => {
                m.cube(v(x, b.roof + 0.9, z), v(3.2, 1.8, 2.2), 0xC3CBCF).cube(v(x, b.roof + 1.9, z), v(3.4, 0.2, 2.4), 0x8D989F);
                for k in 0..4 {
                    m.cube(v(x, b.roof + 0.45 + k as f32 * 0.32, z + 1.12), v(2.7, 0.14, 0.06), 0x66747E);
                }
            }
            1 => {
                m.cube(v(x, b.roof + 1.5, z), v(3.6, 3.0, 3.0), 0xB9A790).cube(v(x, b.roof + 3.1, z), v(4.0, 0.25, 3.4), 0xE8DFC8).cube(v(x, b.roof + 1.1, z + 1.52), v(1.1, 2.1, 0.06), 0x3E6A66);
            }
            2 => {
                m.cube(v(x, b.roof + 0.25, z), v(3.6, 0.5, 2.6), 0xE8EDEF);
                m.quad(v(x - 1.6, b.roof + 0.5, z + 1.1), v(x + 1.6, b.roof + 0.5, z + 1.1), v(x + 1.6, b.roof + 1.3, z), v(x - 1.6, b.roof + 1.3, z), 0x9CC8DA);
                m.quad(v(x + 1.6, b.roof + 0.5, z - 1.1), v(x - 1.6, b.roof + 0.5, z - 1.1), v(x - 1.6, b.roof + 1.3, z), v(x + 1.6, b.roof + 1.3, z), 0x7FB0C6);
            }
            _ => {
                m.lathe(v(x, b.roof, z), &[(0.9, 0.0), (0.9, 1.2), (1.1, 1.3), (0.0, 1.8)], 10, |_| 0xAEB9BF);
            }
        }
    }
}

/// A tank on legs, as every old house here has one.
fn tank(m: &mut Shape, foot: Vec3, big: f32, wood: Rgb, lid: Rgb) {
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.rod(foot + v(x * 0.75, 0.0, z * 0.75) * big, foot + v(x * 0.62, 1.4, z * 0.62) * big, 0.09 * big, 6, 0x4A5660);
    }
    m.cube(foot + Vec3::Y * 1.4 * big, v(1.9, 0.14, 1.9) * big, 0x5E5148);
    m.lathe(foot + Vec3::Y * 1.45 * big, &[(1.0 * big, 0.0), (1.04 * big, 1.7 * big), (1.16 * big, 1.7 * big), (0.0, 2.5 * big)], 16, |i| if i == 0 { wood } else { lid });
    for y in [0.3f32, 0.85, 1.4] {
        m.lathe(foot + Vec3::Y * (1.45 + y) * big, &[(1.03 * big, 0.0), (1.07 * big, 0.0), (1.07 * big, 0.06 * big), (1.03 * big, 0.06 * big)], 16, |_| 0x5A4A42);
    }
}

pub fn build() -> Vec<Shape> {
    let mut near = Shape::new();
    streets(&mut near);
    for (i, b) in NEIGHBORS.iter().take(NEAR.len()).enumerate() {
        let kind = [0, 1, 2, 3, 4, 5, 2, 0, 1, 4, 1, 0, 3, 5, 1, 2][i];
        house(&mut near, b, KINDS[kind], 3.6, true);
        let keep = |x: f32, z: f32| match i {
            0 => (x - b.x).hypot(z - b.z) > 10.5,
            1 => (x - b.x).hypot(z - b.z) > 8.0,
            2 => z < b.z,
            3 => z < b.z,
            4 => (x - b.x).abs() > 12.0 || (z - b.z).abs() > 10.0,
            // The rest of it is lawn, and words along the edge.
            9 => z < b.z - 12.0 && x < b.x + 5.0,
            _ => true,
        };
        clutter(&mut near, b, i as i32, keep);
        if matches!(i, 6 | 8 | 10 | 14) {
            tank(&mut near, v(b.x + 7.0, b.roof, b.z - 5.0), 2.0, 0x9A6B4C, 0x6E5A50);
        }
    }
    targets(&mut near);
    annex(&mut near, &NEAR[9]);
    let mut far = Shape::new();
    landmarks(&mut far);
    for (i, b) in NEIGHBORS.iter().enumerate().skip(NEAR.len() + HIGH.len()) {
        let r = |k: i32| rand(i as i32 + 3700, k);
        let away = (b.x.hypot(b.z - 175.0) - 220.0) / 260.0;
        // The air between here and there.
        let kind = KINDS[(r(1) * 6.0) as usize % 6].map(|c| signs::fade(c, 0xB4CCDD, 0.12 + away.clamp(0.0, 1.0) * 0.3));
        // Some go up in one line instead of floor by floor, or the whole city would be striped.
        let fins = r(7) < 0.36;
        house(&mut far, b, kind, if fins { 200.0 } else if away < 0.35 { 4.8 } else { 6.4 }, fins || i % 3 == 0);
        if b.roof > 14.0 && r(8) < 0.34 {
            slant(&mut far, b, kind, r(9) < 0.5);
        } else if b.roof < 2.0 && r(8) < 0.55 {
            saw(&mut far, b, kind);
        } else if b.roof > 30.0 && !fins {
            let up = Block { half: (b.half.0 * 0.66, b.half.1 * 0.66), roof: b.roof + 12.0 + r(2) * 8.0, ..*b };
            m_top(&mut far, b, &up, kind);
        } else if r(3) < 0.12 {
            tank(&mut far, v(b.x + b.half.0 * 0.4, b.roof, b.z), 2.4, signs::fade(0x9A6B4C, 0xB4CCDD, 0.25), signs::fade(0x6E5A50, 0xB4CCDD, 0.25));
        } else {
            far.cube(v(b.x - 2.0, b.roof + 1.8, b.z), v(b.half.0 * 0.9, 3.6, b.half.1 * 0.7), kind[0]).cube(v(b.x - 2.0, b.roof + 3.7, b.z), v(b.half.0, 0.4, b.half.1 * 0.8), kind[2]);
        }
    }
    // And then only that there is more of it.
    for i in 0..110 {
        let r = |k: i32| rand(i + 4300, k);
        let a = (i as f32 + r(1)) / 110.0 * TAU;
        let out = 560.0 + r(2) * 170.0;
        let (x, z) = (a.sin() * out, 175.0 - a.cos() * out);
        // Not in the harbor.
        if x > 170.0 && z < -330.0 {
            continue;
        }
        let high = 30.0 + r(3) * r(4) * 74.0;
        let color = signs::fade([0x93AFC4, 0xA3BBCC, 0xB3C6D2][i as usize % 3], 0xCBE0EE, r(5) * 0.3);
        far.cube(v(x, STREET + high / 2.0, z), v(22.0 + r(6) * 26.0, high, 22.0 + r(7) * 20.0), color);
    }
    bridge(&mut far);
    vec![near, far]
}

/// A top cut off at a slant, with windows in the slope.
fn slant(m: &mut Shape, b: &Block, [wall, glass, trim, _]: [Rgb; 4], left: bool) {
    let (x, z, high) = (b.half.0 * 0.86, b.half.1 * 0.86, b.half.0 * 1.15);
    let side = if left { -1.0 } else { 1.0 };
    let p = |x: f32, y: f32, z: f32| v(b.x + x * side, b.roof + y, b.z + z);
    // Both ways round, as it may be mirrored.
    let mut face = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Rgb| {
        if left { m.quad(d, c, b, a, color) } else { m.quad(a, b, c, d, color) };
    };
    face(p(x, 0.0, z), p(x, 0.0, -z), p(x, high, -z), p(x, high, z), wall);
    face(p(-x, 1.0, z), p(x, high, z), p(x, high, -z), p(-x, 1.0, -z), glass);
    face(p(-x, 0.0, z), p(x, 0.0, z), p(x, high, z), p(-x, 1.0, z), wall);
    face(p(x, 0.0, -z), p(-x, 0.0, -z), p(-x, 1.0, -z), p(x, high, -z), wall);
    face(p(-x, 0.0, -z), p(-x, 0.0, z), p(-x, 1.0, z), p(-x, 1.0, -z), wall);
    m.cube(p(x, high, 0.0), v(1.2, 1.2, z * 2.0 + 1.0), trim);
}

/// A workshop: a roof like a saw, with windows on the steep sides.
fn saw(m: &mut Shape, b: &Block, [wall, glass, trim, _]: [Rgb; 4]) {
    let (long, z, high) = (b.half.0 * 1.8 / 3.0, b.half.1 * 0.9, 5.0);
    for i in 0..3 {
        let x = b.x - b.half.0 * 0.9 + i as f32 * long;
        let p = |along: f32, y: f32, z: f32| v(x + along, b.roof + y, b.z + z);
        m.quad(p(long, 0.0, z), p(long, 0.0, -z), p(long, high, -z), p(long, high, z), glass);
        m.quad(p(0.0, 0.0, z), p(long, high, z), p(long, high, -z), p(0.0, 0.0, -z), trim);
        m.tri(p(0.0, 0.0, z), p(long, 0.0, z), p(long, high, z), wall).tri(p(long, 0.0, -z), p(0.0, 0.0, -z), p(long, high, -z), wall);
    }
}

/// Three towers that are not like the others, and the first of them higher than all.
fn landmarks(m: &mut Shape) {
    const LIME: Rgb = 0xE4DAC6;
    const BRONZE: Rgb = 0xCF9A3E;
    let b = &HIGH[0];
    let mut from = STREET;
    for (k, (half, top)) in [(17.0f32, 50.0f32), (12.5, 80.0), (8.5, 104.0)].into_iter().enumerate() {
        m.cube(v(b.x, (from + top) / 2.0, b.z), v(half * 2.0, top - from, half * 2.0), 0x5A7C94);
        // Stone and bronze from the ground to the top, so that it looks even taller.
        let count = [9, 7, 5][k];
        for i in 0..count {
            let off = mix(-half + 0.9, half - 0.9, i as f32 / (count - 1) as f32);
            let color = if i % 2 == 0 { LIME } else { BRONZE };
            let (wide, y, high) = (if i % 2 == 0 { half * 0.17 } else { 0.7 }, (from + top) / 2.0 + 0.8, top - from + 1.6);
            for side in [-1.0f32, 1.0] {
                m.cube(v(b.x + off, y, b.z + side * (half + 0.2)), v(wide, high, 0.9), color).cube(v(b.x + side * (half + 0.2), y, b.z + off), v(0.9, high, wide), color);
            }
        }
        m.cube(v(b.x, top - 1.6, b.z), v(half * 2.0 + 1.6, 2.4, half * 2.0 + 1.6), LIME).cube(v(b.x, top + 0.2, b.z), v(half * 2.0 + 0.8, 0.8, half * 2.0 + 0.8), BRONZE);
        from = top;
    }
    m.lathe(v(b.x, 104.0, b.z), &[(7.4, 0.0), (6.4, 4.0), (4.6, 5.0), (3.6, 9.0), (1.6, 10.0), (0.5, 24.0), (0.0, 27.0)], 8, |i| if i % 2 == 0 { LIME } else { BRONZE });
    let b = &HIGH[1];
    house(m, b, [0x4F7B8E, 0x86B2C2, 0xDCE8EC, 0x7E939C], 200.0, false);
    for i in 0..9 {
        for side in [-1.0f32, 1.0] {
            let y = (STREET + b.roof) / 2.0 + 2.0;
            m.cube(v(mix(b.x - 14.4, b.x + 14.4, i as f32 / 8.0), y, b.z + side * 14.4), v(1.5, b.roof - STREET + 4.0, 1.0), 0x4F7B8E);
            m.cube(v(b.x + side * 15.4, y, mix(b.z - 13.4, b.z + 13.4, i as f32 / 8.0)), v(1.0, b.roof - STREET + 4.0, 1.5), 0x4F7B8E);
        }
    }
    m.rod(v(b.x, b.roof, b.z), v(b.x, b.roof + 20.0, b.z), 0.5, 6, 0xDCE8EC);
    let b = &HIGH[2];
    house(m, b, [0xB86B52, 0x4B6A7E, 0xF0DDC0, 0x8E7A70], 5.2, true);
    m_top(m, b, &Block { half: (9.0, 7.5), roof: b.roof + 12.0, ..*b }, [0xB86B52, 0x4B6A7E, 0xF0DDC0, 0x8E7A70]);
}

/// Lamps on top of the tallest, for whoever flies. They come and go slowly.
pub fn beacons() -> Vec<Vec3> {
    vec![v(HIGH[0].x, 132.0, HIGH[0].z), v(HIGH[1].x, HIGH[1].roof + 20.6, HIGH[1].z)]
}

/// The upper part of a tower, with a point on it.
fn m_top(m: &mut Shape, b: &Block, up: &Block, [wall, glass, trim, _]: [Rgb; 4]) {
    let (w, d) = (up.half.0 * 2.0, up.half.1 * 2.0);
    m.cube(v(up.x, (b.roof + up.roof) / 2.0, up.z), v(w, up.roof - b.roof, d), glass);
    let floors = ((up.roof - b.roof) / 4.8) as i32;
    for i in 0..=floors {
        m.cube(v(up.x, b.roof + 1.2 + i as f32 * 4.8, up.z), v(w + 0.5, 2.2, d + 0.5), wall);
    }
    m.cube(v(up.x, up.roof + 0.4, up.z), v(w + 1.2, 0.9, d + 1.2), trim);
    m.cube(v(up.x, up.roof + 2.6, up.z), v(w * 0.55, 4.0, d * 0.55), wall).cube(v(up.x, up.roof + 4.8, up.z), v(w * 0.62, 0.5, d * 0.62), trim);
    m.rod(v(up.x, up.roof + 5.0, up.z), v(up.x, up.roof + 17.0, up.z), 0.4, 6, wall);
}

/// Everything down there: streets in line with the houses, and the blocks between them.
fn streets(m: &mut Shape) {
    const ROAD: Rgb = 0x5C6672;
    const WALK: Rgb = 0xA3AAB0;
    m.floor((-1300.0, 1300.0), (-1200.0, 1500.0), STREET - 0.1, 0x8FA3AC);
    m.floor((-560.0, 560.0), (-420.0, 760.0), STREET, WALK);
    for (at, wide) in [(-164.0f32, 13.0f32), (-78.0, 14.0), (78.0, 14.0), (156.0, 13.0)] {
        m.floor((at - wide, at + wide), (-420.0, 760.0), STREET + 0.05, ROAD);
        for i in 0..90 {
            let z = -410.0 + i as f32 * 13.0;
            m.floor((at - 0.25, at + 0.25), (z, z + 6.0), STREET + 0.10, 0xE6CC84);
        }
    }
    for (at, wide) in [(-150.0f32, 12.0f32), (73.0, 14.0), (277.0, 14.0), (380.0, 12.0)] {
        m.floor((-560.0, 560.0), (at - wide, at + wide), STREET + 0.07, ROAD);
        for i in 0..86 {
            let x = -555.0 + i as f32 * 13.0;
            m.floor((x, x + 6.0), (at - 0.25, at + 0.25), STREET + 0.12, 0xE6CC84);
        }
    }
    // Where streets meet there are stripes, and they can be read from up here.
    for x in [-78.0f32, 78.0] {
        for z in [73.0f32, 277.0] {
            for side in [-1.0f32, 1.0] {
                for k in 0..9 {
                    let off = (k as f32 - 4.0) * 2.8;
                    m.floor((x + off - 0.8, x + off + 0.8), (z + side * 17.0 - 2.0, z + side * 17.0 + 2.0), STREET + 0.13, 0xEDF0EE);
                    m.floor((x + side * 17.0 - 2.0, x + side * 17.0 + 2.0), (z + off - 0.8, z + off + 0.8), STREET + 0.13, 0xEDF0EE);
                }
            }
        }
    }
    // Trees along them, as round as they look from above.
    m.surface(Surface::Leaves);
    for i in 0..64 {
        let r = |k: i32| rand(i + 3900, k);
        let along = (i / 4) as f32 * 14.0 + r(1) * 3.0;
        let (x, z) = match i % 4 {
            0 => (-61.0, 90.0 + along * 0.8),
            1 => (61.0, 90.0 + along * 0.8),
            2 => (-104.0 + along, 56.0),
            _ => (-104.0 + along, 294.0),
        };
        m.blob(v(x, STREET + 5.0, z), v(2.6, 2.4, 2.6) * (0.8 + r(2) * 0.4), 0.2, i, [0x4E8A5E, 0x5E9A66, 0x6FA45C][i as usize % 3]);
    }
    m.lit();
}

/// What golfers aim at, except for what moves.
fn targets(m: &mut Shape) {
    // A pad for helicopters.
    let c = v(TARGETS[0].x, NEAR[0].roof, TARGETS[0].z);
    m.lathe(c, &[(8.6, 0.0), (8.6, 0.18), (0.0, 0.18)], 32, |i| if i == 0 { 0xE8E4D6 } else { 0x4D6070 });
    let ring = |m: &mut Shape, (a, b): (f32, f32), y: f32, color: Rgb| {
        for i in 0..36 {
            let p = |i: i32, r: f32| c + v((i as f32 / 36.0 * TAU).cos() * r, y, (i as f32 / 36.0 * TAU).sin() * r);
            m.quad(p(i + 1, a), p(i + 1, b), p(i, b), p(i, a), color);
        }
    };
    ring(m, (6.4, 7.5), 0.24, AMBER);
    for (x, z, w, d) in [(-1.9f32, 0.0f32, 1.2f32, 7.0f32), (1.9, 0.0, 1.2, 7.0), (0.0, 0.0, 3.0, 1.2)] {
        m.floor((c.x + x - w / 2.0, c.x + x + w / 2.0), (c.z + z - d / 2.0, c.z + z + d / 2.0), c.y + 0.25, CHALK);
    }
    // The wall that a golfer looks at says whose it is.
    let mut say = |b: &Block, up: f32, high: f32, face: Face, text: &str, color: Rgb, back: Rgb| {
        let mut it = Shape::new();
        signs::board(&mut it, Vec3::ZERO, (b.half.0 * 1.84, high * 1.5), Corner::Step(high * 0.2), (0.5, 0.2), color, back);
        write(&mut it, face, text, Vec3::Z * 0.05, high, b.half.0 * 1.64, color);
        m.add(&it, Transform::from_xyz(b.x, b.roof - up, b.z + b.half.1 + 0.9));
    };
    say(&NEAR[0], 4.0, 2.4, Face::Deco, "FIRST NATIONAL BUNKER BANK", 0xF5D27A, 0x2E4658);
    say(&NEAR[2], -2.6, 2.6, Face::Deco, "PARAGON PRESS", 0x7A3E28, 0xF2E8D0);
    say(&NEAR[4], -2.4, 3.0, Face::Script, "Skyline Arms", 0xFFF1C8, 0x2B7A78);
    // The insurance has the largest sign, and is most surprised by what hits it.
    let (b, t) = (&NEAR[3], &TARGETS[3]);
    for x in [-8.0f32, 0.0, 8.0] {
        // The board is turned a little, and they stand behind it all the way.
        let z = t.z - 1.0 + x * 0.24;
        m.rod(v(t.x + x, b.roof, z), v(t.x + x, t.y, z), 0.3, 6, IRON).rod(v(t.x + x, b.roof, z - 5.2), v(t.x + x, t.y + 1.0, z - 0.1), 0.2, 6, IRON);
    }
    let mut face = Shape::new();
    signs::board(&mut face, Vec3::ZERO, (25.0, 12.6), Corner::Round(1.0), (0.6, 0.45), 0xF2F4F0, 0x2F6F9A);
    for (r, color) in [(5.2f32, 0xF2F4F0), (4.1, 0xE89B2D), (3.0, 0xF2F4F0), (1.7, 0x2B4C66)] {
        signs::disk(&mut face, v(0.0, 0.3, 0.05 + (5.2 - r) * 0.02), r, color);
    }
    for (x, text) in [(-8.7f32, ["PAR-", "FECT"]), (8.7, ["COV-", "ER"])] {
        for (text, y) in text.into_iter().zip([2.0f32, -1.4]) {
            write(&mut face, Face::Fat, text, v(x, y, 0.06), 3.4, 5.8, 0xFFF1C8);
        }
    }
    m.add(&face, Transform::from_translation(v(t.x, t.y, t.z)).with_rotation(Quat::from_rotation_y(-0.24)));
    // Umbrellas and beds around the pool, which is as deep as it is painted.
    let (b, t) = (&NEAR[4], &TARGETS[4]);
    let y = b.roof + 0.05;
    m.floor((b.x - 16.0, b.x + 16.0), (b.z - 12.6, b.z + 12.6), y, 0xF0E2C2);
    m.floor((t.x - 9.4, t.x + 9.4), (t.z - 6.9, t.z + 6.9), y + 0.06, 0xFFF8E6);
    m.floor((t.x - 8.6, t.x + 8.6), (t.z - 6.1, t.z + 6.1), y + 0.12, 0x2FBFC4);
    for i in 0..5 {
        let z = t.z - 4.8 + i as f32 * 2.4;
        m.floor((t.x - 7.6 + (i % 2) as f32, t.x + 6.4 + (i % 2) as f32), (z - 0.14, z + 0.14), y + 0.16, 0x8FE6E0);
    }
    for (i, (x, z)) in [(-13.4f32, -8.6f32), (-13.4, 1.0), (-13.0, 8.8), (13.2, -8.8), (13.2, 0.0), (13.2, 8.6), (0.0, 10.4), (6.0, 10.4), (-6.0, 10.4)].into_iter().enumerate() {
        let c = v(t.x + x, y, t.z + z);
        m.rod(c, c + Vec3::Y * 2.6, 0.08, 5, CHALK);
        for k in 0..8 {
            let p = |k: i32| c + v((k as f32 / 8.0 * TAU).cos() * 1.9, 2.2, (k as f32 / 8.0 * TAU).sin() * 1.9);
            m.tri(c + Vec3::Y * 3.0, p(k + 1), p(k), if (k + i as i32) % 2 == 0 { [AMBER, 0x2FA39A, 0xC8583A][i % 3] } else { CHALK });
        }
    }
}

/// The neighbor on the left has a lawn with one hole up there, and a golf cart. Nobody knows how it got there.
fn annex(m: &mut Shape, b: &Block) {
    let (c, y) = (v(b.x + 4.0, b.roof, b.z + 2.0), b.roof);
    for i in 0..10 {
        let x = c.x - 12.0 + i as f32 * 2.4;
        m.floor((x, x + 2.4), (c.z - 11.0, c.z + 11.0), y + 0.05, TURF[i % 2]);
    }
    for i in 0..24 {
        let p = |i: i32| c + v((i as f32 / 24.0 * TAU).cos() * 6.4, 0.10, (i as f32 / 24.0 * TAU).sin() * 7.6);
        m.tri(c + Vec3::Y * 0.10, p(i + 1), p(i), 0x7CC07A);
    }
    m.lathe(c + v(-9.4, 0.06, 6.6), &[(2.6, 0.0), (2.4, 0.12), (0.0, 0.06)], 12, |_| 0xF0E4C8);
    let mut words = Shape::new();
    write(&mut words, Face::Road, "MEMBERS ONLY", Vec3::ZERO, 2.6, 24.0, SLATE);
    write(&mut words, Face::Road, "(BY HELICOPTER)", v(0.0, -2.6, 0.0), 1.8, 24.0, 0x7A4A36);
    // To be read from our wall.
    m.add(&words, Transform::from_xyz(b.x + 11.6, y + 0.06, b.z - 18.0).with_rotation(Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(-FRAC_PI_2)));
    m.rod(c, c + Vec3::Y * 5.6, 0.1, 6, CHALK);
    m.tri(c + v(0.0, 5.5, 0.0), c + v(0.0, 3.9, 0.0), c + v(0.0, 4.7, 2.6), 0xC8583A).tri(c + v(0.0, 5.5, 0.0), c + v(0.0, 4.7, 2.6), c + v(0.0, 3.9, 0.0), 0xC8583A);
    m.add(&garage::with_front_wheels(CarKind::GolfCart, garage::paint(CarKind::GolfCart)), Transform::from_translation(c + v(8.0, 0.06, -5.0)).with_rotation(Quat::from_rotation_y(0.7)));
}

/// The harbor with its bridge, far off on the right.
fn bridge(m: &mut Shape) {
    const FAR: Rgb = 0xDFD4C0;
    const STEEL: Rgb = 0x2F6A70;
    let z = -520.0;
    m.floor((180.0, 1300.0), (-1150.0, -380.0), STREET + 0.4, 0xB4D6E6);
    m.cube(v(560.0, -14.0, z), v(900.0, 4.0, 9.0), FAR).cube(v(560.0, -13.0, z + 4.7), v(900.0, 1.8, 0.6), AMBER);
    let towers = [360.0f32, 700.0];
    for x in towers {
        for side in [-1.0f32, 1.0] {
            m.cube(v(x, 10.0, z + side * 7.0), v(7.0, 104.0, 4.0), STEEL);
        }
        for y in [8.0f32, 34.0, 60.0] {
            m.cube(v(x, y, z), v(6.0, 4.0, 14.0), STEEL);
        }
    }
    let hang = |x: f32| {
        let (a, b) = (towers[0], towers[1]);
        let t = ((x - a) / (b - a)).rem_euclid(1.0);
        62.0 - t * (1.0 - t) * 4.0 * 70.0
    };
    for i in 0..56 {
        let (a, b) = (190.0 + i as f32 * 12.0, 202.0 + i as f32 * 12.0);
        m.rod(v(a, hang(a), z + 7.0), v(b, hang(b), z + 7.0), 1.5, 5, STEEL);
        if i % 2 == 0 {
            m.rod(v(a, hang(a), z + 7.0), v(a, -14.0, z + 7.0), 0.4, 4, FAR);
        }
    }
}

/// The parts that move or shake when something hits them: which target, and where they turn about.
pub fn goals() -> Vec<(usize, Shape, Transform)> {
    // The tank of the lofts, turned about its feet.
    let mut tower = Shape::new();
    tank(&mut tower, Vec3::ZERO, 4.6, 0xB9C4C8, 0xC8583A);
    let foot = v(TARGETS[1].x, NEAR[1].roof, TARGETS[1].z);
    let mut name = Shape::new();
    write(&mut name, Face::Fat, "OLD MILL", v(0.0, 11.6, 4.95), 2.0, 7.0, 0x2E4658);
    tower.add(&name.moved(|p| wrap(p, 4.95)), Transform::IDENTITY);
    // Two people and a bucket, on ropes.
    let mut lift = Shape::new();
    lift.cube(v(0.0, -1.5, 0.0), v(8.4, 0.3, 1.8), IRON).cube(v(0.0, -0.9, 0.86), v(8.4, 0.9, 0.12), AMBER).cube(v(0.0, -0.3, 0.86), v(8.4, 0.14, 0.16), CHALK);
    for side in [-1.0f32, 1.0] {
        lift.cube(v(side * 4.1, -0.6, 0.0), v(0.2, 1.9, 1.8), IRON).rod(v(side * 4.0, 0.3, 0.0), v(side * 4.0, 5.8, -0.4), 0.06, 4, IRON);
    }
    for i in 0..7 {
        lift.quad(v(-3.8 + i as f32 * 1.15, -1.3, 0.94), v(-3.3 + i as f32 * 1.15, -1.3, 0.94), v(-2.9 + i as f32 * 1.15, -0.5, 0.94), v(-3.4 + i as f32 * 1.15, -0.5, 0.94), 0x2B3A46);
    }
    for (x, shirt, hat) in [(-1.9f32, 0x2FA39A, 0xF5D27A), (1.7, 0xF2F4F0, 0xC8583A)] {
        lift.lathe(v(x, -1.35, 0.1), &[(0.34, 0.0), (0.42, 0.9), (0.34, 1.5), (0.0, 1.6)], 8, |i| if i == 0 { 0x3B4854 } else { shirt });
        lift.sphere(v(x, 0.5, 0.1), Vec3::splat(0.32), (5, 8), |i, _| if i < 2 { hat } else { 0xC98F68 });
        lift.rod(v(x + 0.3, -0.1, 0.0), v(x + 0.9, 0.8, -0.7), 0.1, 5, shirt);
    }
    lift.lathe(v(0.0, -1.35, 0.2), &[(0.26, 0.0), (0.36, 0.6), (0.0, 0.6)], 8, |i| if i == 0 { 0xF5C451 } else { 0xE6F4F8 });
    vec![(1, tower, Transform::from_translation(foot)), (GONDOLA, lift, Transform::IDENTITY)]
}

/// Puts something flat around a tank.
fn wrap(p: Vec3, r: f32) -> Vec3 {
    let (a, r) = (p.x / r, r + (p.z - r));
    v(a.sin() * r, p.y, a.cos() * r)
}

/// What comes up when a target is hit, and the numbers that are always there are in `numbers`.
pub fn cheers() -> Vec<(usize, Shape, Transform)> {
    let mut all = Vec::new();
    // A ring of light around the pad.
    let mut ring = Shape::new();
    ring.glowing();
    for i in 0..36 {
        let p = |i: i32, r: f32, y: f32| v((i as f32 / 36.0 * TAU).cos() * r, y, (i as f32 / 36.0 * TAU).sin() * r);
        ring.quad(p(i + 1, 8.0, 0.0), p(i, 8.0, 0.0), p(i, 8.8, 2.4), p(i + 1, 8.8, 2.4), 0xFFD870).quad(p(i, 8.0, 0.0), p(i + 1, 8.0, 0.0), p(i + 1, 8.8, 2.4), p(i, 8.8, 2.4), 0xFFD870);
        ring.quad(p(i + 1, 6.2, 0.2), p(i + 1, 7.7, 0.2), p(i, 7.7, 0.2), p(i, 6.2, 0.2), 0xFFF1B0);
    }
    all.push((0, ring, Transform::from_xyz(TARGETS[0].x, NEAR[0].roof + 0.2, TARGETS[0].z)));
    // A burst of paper behind what was hit, with what it was worth.
    let burst = |points: u32, size: f32, color: Rgb| {
        let mut m = Shape::new();
        m.glowing();
        for i in 0..14 {
            let p = |k: i32, r: f32| v((k as f32 / 28.0 * TAU).cos() * r, (k as f32 / 28.0 * TAU).sin() * r, 0.0);
            let (a, b, c) = (p(i * 2 - 1, 0.62), p(i * 2, 1.0), p(i * 2 + 1, 0.62));
            m.tri(Vec3::ZERO, a, b, color).tri(Vec3::ZERO, b, c, color);
        }
        signs::disk(&mut m, Vec3::Z * 0.03, 0.56, 0xFFF8E0);
        write(&mut m, Face::Fat, &points.to_string(), Vec3::Z * 0.06, 0.5, 0.94, 0x2B3A46);
        m.moved(|p| p * size)
    };
    all.push((1, burst(TARGETS[1].points, 5.4, AMBER), Transform::from_xyz(TARGETS[1].x, 15.0, TARGETS[1].z)));
    all.push((2, burst(TARGETS[2].points, 5.0, 0x5FD6C4), Transform::from_xyz(0.0, 8.0, 1.5)));
    all.push((3, burst(TARGETS[3].points, 6.0, 0xF5C451), Transform::from_xyz(TARGETS[3].x, TARGETS[3].y + 9.4, TARGETS[3].z)));
    all.push((0, burst(TARGETS[0].points, 4.6, 0xF5C451), Transform::from_xyz(TARGETS[0].x, NEAR[0].roof + 7.6, TARGETS[0].z - 6.0)));
    // Water, cut out of paper in two layers.
    let mut splash = Shape::new();
    splash.glowing();
    for (z, high, wide, color) in [(-0.4f32, 11.0f32, 8.4f32, 0x9FE4E8), (0.4, 7.6, 6.4, 0xF6FDFF)] {
        for i in 0..7 {
            let x = (i as f32 - 3.0) / 3.0;
            let (top, foot) = (high * (1.0 - x * x * 0.6) * (0.8 + 0.2 * (i % 2) as f32), x * wide * 0.55);
            let (a, b, tip) = (v(foot - 1.3, 0.0, z), v(foot + 1.3, 0.0, z), v(x * wide, top, z));
            splash.tri(a, b, tip, color);
            signs::disk(&mut splash, tip + v(x * 0.8, 1.2, 0.0), 0.62, color);
        }
    }
    all.push((4, splash, Transform::from_xyz(TARGETS[4].x, NEAR[4].roof + 0.2, TARGETS[4].z)));
    all.push((4, burst(TARGETS[4].points, 6.4, AMBER), Transform::from_xyz(TARGETS[4].x, NEAR[4].roof + 18.5, TARGETS[4].z - 2.0)));
    all
}

/// Which target is which: a disk with its number, and the points under it.
pub fn numbers() -> Shape {
    let mut m = Shape::new();
    for (i, (at, size)) in [(v(-22.0, -5.0, 21.5), 2.3f32), (v(35.4, 4.0, -8.0), 2.6), (v(16.6, 9.0, -24.6), 2.8), (v(63.6, 21.0, -46.0), 3.2), (v(-28.0, -1.6, -96.0), 3.6)].into_iter().enumerate() {
        let b = &NEAR[i];
        m.rod(v(at.x, b.roof.min(at.y), at.z - 0.3), at - Vec3::Z * 0.3, size * 0.06, 6, IRON);
        let mut it = Shape::new();
        for (r, color) in [(1.0f32, 0x2B3A46), (0.92, 0xFFF8E0), (0.80, 0xC8583A)] {
            signs::disk(&mut it, v(0.0, 0.0, (1.0 - r) * 0.3), r, color);
        }
        for k in 0..20 {
            let p = |k: i32, z: f32| v((k as f32 / 20.0 * TAU).cos(), (k as f32 / 20.0 * TAU).sin(), z);
            it.quad(p(k, -0.2), p(k + 1, -0.2), p(k + 1, 0.0), p(k, 0.0), 0x2B3A46);
        }
        write(&mut it, Face::Fat, &(i + 1).to_string(), v(0.0, 0.18, 0.1), 1.2, 1.2, 0xFFF8E0);
        write(&mut it, Face::Slab, &TARGETS[i].points.to_string(), v(0.0, -0.48, 0.1), 0.42, 1.05, 0xFFE9A8);
        m.add(&it, Transform::from_translation(at).with_scale(Vec3::splat(size)));
    }
    m
}

/// Cars on the streets below, which are the size of a fingernail.
pub fn traffic() -> Vec<(Shape, Vec3, Vec3, f32)> {
    (0..14).map(|i| {
        let r = |k: i32| rand(i + 4100, k);
        let mut car = Shape::new();
        let color = [0xF5C451, 0xF2F4F0, 0xC8583A, 0x2FA39A, 0x3B5A78, 0xE8DFC8][i as usize % 6];
        car.cube(v(0.0, 0.75, 0.0), v(2.1, 1.0, 4.9), color).cube(v(0.0, 1.5, 0.3), v(1.8, 0.8, 2.6), signs::fade(color, 0x2B3A46, 0.45));
        // Keeps to the right.
        let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
        let (from, to) = match i % 4 {
            0 | 1 => (v(-240.0 * way, STREET + 0.1, 73.0 + way * 5.0), v(240.0 * way, STREET + 0.1, 73.0 + way * 5.0)),
            _ => { let x = if i % 8 < 4 { -78.0 } else { 78.0 }; (v(x - way * 5.0, STREET + 0.1, 175.0 - 240.0 * way), v(x - way * 5.0, STREET + 0.1, 175.0 + 240.0 * way)) }
        };
        (car, from, to, r(1))
    }).collect()
}
