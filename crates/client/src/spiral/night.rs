//! What waits in every bend of the mountain road: one lit place each, with dark forest between them. A stair of
//! lanterns, a driving range, a red bridge, a hall of maples, a pagoda, a bath house, then nothing for a while, and at
//! last fireworks over the valley. Behind it all stands the mountain, so that the city is only where the city is.

use super::*;

const VERMILION: Rgb = 0xD9583B;
const CREAM: Rgb = 0xFFF0C8;
const MINT: Rgb = 0x5CF0A8;
const STONE: [Rgb; 3] = [0x9A94BE, 0x857FAE, 0xB0A9CC];
const ROOF: Rgb = 0x3C4674;
const EDGE: Rgb = 0xC98040;
const WATER: [Rgb; 2] = [0x7FE3D2, 0xB8F5E6];
/// The lawn of the range: far from the lamps, mown one way and the other, under them, and where it is cut the shortest.
const LAWN: [Rgb; 5] = [0x24594E, 0x2F7655, 0x35805A, 0x4A9C68, 0x86D793];
const LEAF: [Rgb; 3] = [0x8E3440, 0xB5482F, 0xCF7434];

/// Where the road is a bridge: its middle, and how far that reaches along it.
const BRIDGE: (f32, f32) = (2006.0, 28.0);
/// The middle of the stairs, of the range and of the bath house.
const STAIRS: f32 = 1644.0;
const RANGE: f32 = 1862.0;
const BATH: f32 = 2502.0;
/// The first and the last pair of trees of the hall.
const HALL: (f32, f32) = (2082.0, 2196.0);
const PAIRS: i32 = 8;
/// Behind the crowns of a pair of them nobody sees a ball: see `scene::Over`.
const fn crowns(i: i32) -> scene::Over {
    (HALL.0 + (HALL.1 - HALL.0) * i as f32 / (PAIRS - 1) as f32, 8.0, -8.0, |x| if x > -24.0 && x < 24.0 { Some((11.5, 22.0)) } else { None })
}
pub const CROWNS: [scene::Over; PAIRS as usize] = [crowns(0), crowns(1), crowns(2), crowns(3), crowns(4), crowns(5), crowns(6), crowns(7)];

/// Where each bend has its light, and which side is the outside: that is where it runs along the wall.
const BENDS: [(f32, f32, f32); 6] = [
    (1590.0, 1735.0, -1.0),
    (1780.0, 1980.0, 1.0),
    (2040.0, 2222.0, -1.0),
    (2275.0, 2398.0, 1.0),
    (2425.0, 2592.0, -1.0),
    (2638.0, 2782.0, 1.0),
];

/// The light on the wall there, if that side has one. It says which way the road goes: warm to the right, cool to the left.
pub fn light(side: f32, s: f32) -> Option<Rgb> {
    BENDS.iter().any(|b| b.2 == side && (b.0..b.1).contains(&s)).then_some(if side < 0.0 { 0xE0A04A } else { 0x8FA6E0 })
}

/// Whether maples stand among the other trees: not near the hall, which has the orange to itself.
pub fn red_leaves(s: f32) -> bool {
    (1500.0..1770.0).contains(&s)
}

/// Whether the ground is full of leaves.
pub fn littered(s: f32) -> bool {
    (HALL.0 - 10.0..HALL.1 + 10.0).contains(&s)
}

/// Whether lamps of the ordinary kind would stand in the way.
pub fn has_own_lamps(s: f32) -> bool {
    (BRIDGE.0 - 34.0..BRIDGE.0 + 34.0).contains(&s) || littered(s)
}

/// Whether a tree there would stand in one of these places, or before it.
pub fn taken(x: f32, s: f32) -> bool {
    let far = x.abs();
    x < 0.0 && far < 84.0 && (1585.0..1668.0).contains(&s)
        || x > 0.0 && far < 86.0 && (1792.0..1912.0).contains(&s)
        || x < 0.0 && far < 52.0 && (1945.0..1985.0).contains(&s)
        || far < 80.0 && (s - BRIDGE.0).abs() < 32.0
        || far < 32.0 && littered(s)
        || x < 0.0 && far < 72.0 && (2438.0..2540.0).contains(&s)
        || x > 0.0 && ((x - 74.0).hypot(s - 2338.0) < 27.0 || far < 62.0 && (2282.0..2340.0).contains(&s))
}

/// How much lower the land is where the bridge goes over it, by the place in the world.
pub fn gorge(p: Vec2) -> f32 {
    static LINE: LazyLock<(Vec2, Vec2)> = LazyLock::new(|| (at(ROAD, 0.0, 0.0, BRIDGE.0).xz(), (facing(ROAD, BRIDGE.0, 0.0) * Vec3::X).xz()));
    let (middle, across) = *LINE;
    let away = p - middle;
    let (x, along) = (away.dot(across).abs(), away.perp_dot(across).abs());
    if x > 84.0 || along > 30.0 {
        return 0.0;
    }
    (1.0 - smooth(15.0, 29.0, along)) * (1.0 - smooth(58.0, 84.0, x))
}

pub(super) fn build(plot: &mut Plot) {
    stairs(plot);
    range(plot);
    bridge(plot);
    lanterns(plot);
    quiet(plot);
    bath(plot);
    mist(plot);
    windows_in_the_trees(plot);
}

// ------------------------------------------------------------------------------ Tools

/// Everything that is only lit as if lamps shone on it: how much, by place and direction. It keeps its ink that way.
fn shone(mut m: Shape, much: impl Fn(Vec3, Vec3) -> f32) -> Shape {
    let mut all = Shape::new();
    for mut f in m.take(|_| true) {
        if f.colors[0][3] > 0.9 {
            let way = f.way();
            for (at, color) in f.at.iter().zip(&mut f.colors) {
                color[3] = Surface::Lamplit.number() + much(*at, way).clamp(0.0, 0.95);
            }
        }
        all.put(&f);
    }
    all
}

/// A face that looks away from this place.
fn away(m: &mut Shape, q: [Vec3; 4], from: Vec3, color: Rgb) {
    let way = (q[2] - q[0]).cross(q[3] - q[1]);
    let [a, b, c, d] = if way.dot((q[0] + q[1] + q[2] + q[3]) / 4.0 - from) >= 0.0 { q } else { [q[3], q[2], q[1], q[0]] };
    m.quad(a, b, c, d, color);
}

/// A beam with four sides through these places. `side` points across it, and it is so wide and high.
fn beam(m: &mut Shape, line: &[Vec3], side: Vec3, (wide, high): (f32, f32), color: Rgb) {
    let ring = |i: usize| {
        let way = line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)];
        let up = side.cross(way).normalize_or(Vec3::Y) * high / 2.0;
        let out = side * wide / 2.0;
        [line[i] - out - up, line[i] + out - up, line[i] + out + up, line[i] - out + up]
    };
    for i in 1..line.len() {
        let (a, b, middle) = (ring(i - 1), ring(i), (line[i - 1] + line[i]) / 2.0);
        for k in 0..4 {
            let n = (k + 1) % 4;
            away(m, [a[k], a[n], b[n], b[k]], middle, color);
        }
    }
}

/// Stands beside the road and looks at whoever is there at `from`.
fn stand_to(x: f32, y: f32, s: f32, from: f32) -> Transform {
    let place = at(ROAD, x, y, s);
    let way = at(ROAD, 0.0, 0.0, from) - place;
    Transform::from_translation(place).with_rotation(Quat::from_rotation_y(way.x.atan2(way.z)))
}

/// A lantern of stone on a post, with a light that one sees from far away.
fn stone_lantern(m: &mut Shape, p: Vec3) {
    m.lit().column(p - Vec3::Y * 1.5, 3.0, (0.42, 0.3), 5, STONE[1]);
    m.column(p + Vec3::Y * 1.4, 0.3, (0.6, 0.75), 6, STONE[0]);
    m.glowing().column(p + Vec3::Y * 1.7, 0.95, (0.5, 0.5), 6, WARM).lit();
    m.column(p + Vec3::Y * 2.6, 0.75, (1.0, 0.1), 6, ROOF);
}

/// A dark board with one thing on it that is read in a second, facing +z.
fn plate(m: &mut Shape, c: Vec3, (w, h): (f32, f32), text: &str, size: f32, color: Rgb) {
    signs::board(m, c, (w, h), Corner::Round(0.35), (0.3, 0.16), DARK, 0x201C44);
    m.glowing();
    signs::rim(m, c + Vec3::Z * 0.03, (w, h), Corner::Round(0.35), 0.16, 0.13, color);
    signs::write(m, Face::Road, text, c + Vec3::Z * 0.07, size, w - 1.2, CREAM);
    m.lit();
}

fn ball(m: &mut Shape, p: Vec3, size: f32, color: Rgb) {
    m.glowing().sphere(p, Vec3::splat(size), (5, 8), |_, _| color).lit();
}

// ------------------------------------------------------------------ The stairs of lanterns

const STEPS: i32 = 12;
/// How high the terrace is on which the pagoda stands.
const TERRACE: f32 = 17.0;

fn stairs(plot: &mut Plot) {
    // Broad slabs: single steps would be too fine to draw. The front is +z, the road is at z = 0.
    let mut m = Shape::new();
    let step = |i: i32| (-20.0 - i as f32 * 2.7, 1.6 + i as f32 * (TERRACE - 1.6) / (STEPS - 1) as f32);
    for i in 0..STEPS {
        let (z, y) = step(i);
        m.cube(v(0.0, y / 2.0 - 3.0, z - 1.4), v(8.4, y + 6.0, 2.9), STONE[i as usize % 2]);
        m.cube(v(0.0, y + 0.02, z - 0.05), v(8.8, 0.34, 0.5), STONE[2]);
        for x in [-5.0, 5.0] {
            m.cube(v(x, y / 2.0 - 2.5, z - 1.4), v(1.5, y + 6.6, 2.9), STONE[1]);
            if i % 2 == 1 || i == 0 {
                stone_lantern(&mut m, v(x, y + 0.8, z - 1.4));
            }
        }
    }
    let back = step(STEPS - 1).0 - 2.8;
    m.block_at(0.0, (-12.0, TERRACE - 0.6), (15.5, back - 26.0, back), (13.5, back - 24.5, back - 0.8), STONE[1]);
    m.block_at(0.0, (TERRACE - 0.6, TERRACE + 0.2), (14.0, back - 25.0, back - 0.3), (14.0, back - 25.0, back - 0.3), STONE[2]);
    for x in [-12.0, 12.0] {
        stone_lantern(&mut m, v(x, TERRACE + 0.9, back - 1.8));
    }
    // Brightest where the lanterns are.
    let mut m = shone(m, |p, way| 0.35 + 0.35 * way.z + 0.3 * f32::from(way.y > 0.5) - if p.y < TERRACE - 7.0 && p.z < back - 1.0 { 0.4 } else { 0.0 } - (p.x.abs() - 6.0).max(0.0) * 0.02);
    let mut gate = Shape::new();
    pass::torii(&mut gate);
    m.add(&shone(gate, |p, way| 0.72 + 0.2 * way.z - p.y * 0.02), Transform::from_xyz(0.0, 1.6, -18.0).with_scale(Vec3::splat(1.35)));
    plot.put(&m, 0.0, 0.0, STAIRS, PI / 2.0);
    let mut tower = Shape::new();
    pagoda(&mut tower);
    let tower = shone(tower, |p, way| 0.5 + 0.22 * way.z - p.y * 0.006);
    plot.put_scaled(&tower, back - 13.0, TERRACE, STAIRS, PI / 2.0, 1.5);
    for s in [STAIRS - 7.0, STAIRS + 7.0] {
        plot.lamp(-13.0, 3.0, s, AMBER, 0.6, 9.0);
    }
}

// --------------------------------------------------------------------- The night range

/// How far up the lawn goes, from its front to the house: along z, and in height.
const RISE: (f32, f32, f32) = (43.0, 5.4, 23.5);
const HALF_LAWN: f32 = 37.0;
const HOUSE: f32 = 9.6;

fn lawn(t: f32) -> Vec3 {
    v(0.0, mix(RISE.1, RISE.2, t), -RISE.0 * t)
}

/// The same with its bumps. Its edges are straight, as other things stand on them.
fn turf(x: f32, t: f32) -> Vec3 {
    let inside = (1.0 - (x / HALF_LAWN).powi(2)).max(0.0) * (4.0 * t * (1.0 - t)).max(0.0);
    lawn(t) + v(x, inside * (1.1 * (x * 0.17 + 1.0).sin() + 0.9 * (t * 9.0 + x * 0.06).sin()), 0.0)
}

/// The lawn as it is drawn, in this many pieces across and along: flat between their corners.
const PIECES: (i32, i32) = (20, 12);

fn drawn(x: f32, t: f32) -> Vec3 {
    let (i, k) = ((x / HALF_LAWN + 1.0) / 2.0 * PIECES.0 as f32, t * PIECES.1 as f32);
    let p = |i: f32, k: f32| turf((i / PIECES.0 as f32 * 2.0 - 1.0) * HALF_LAWN, k / PIECES.1 as f32);
    let (a, b) = (i.floor(), k.floor());
    p(a, b).lerp(p(a + 1.0, b), i - a).lerp(p(a, b + 1.0).lerp(p(a + 1.0, b + 1.0), i - a), k - b)
}

/// Something flat that lies on the lawn: how far it goes from its middle each way, in meters, and how wavy its edge is.
fn lies(m: &mut Shape, (x, t): (f32, f32), (wide, long): (f32, f32), wavy: f32, lift: f32, color: Rgb) {
    const ROUND: usize = 30;
    const RINGS: usize = 4;
    let p = |ring: usize, i: usize| {
        let a = (i % ROUND) as f32 / ROUND as f32 * TAU;
        let far = ring as f32 / RINGS as f32 * (1.0 + wavy * (a * 2.0 + x).sin() + wavy * 0.6 * (a * 3.0 + t * 20.0).sin());
        drawn(x + a.cos() * wide * far, t + a.sin() * long * far / RISE.0) + Vec3::Y * lift
    };
    for i in 0..ROUND {
        m.tri(p(0, 0), p(1, i), p(1, i + 1), color);
        for ring in 1..RINGS {
            m.quad(p(ring, i), p(ring + 1, i), p(ring + 1, i + 1), p(ring, i + 1), color);
        }
    }
}

fn range_place() -> Transform {
    Transform::from_translation(at(ROAD, 19.5, 0.0, RANGE)).with_rotation(facing(ROAD, RANGE, 0.0) * Quat::from_rotation_y(inward(1.0)))
}

/// A driving range on its own hill, behind the net. Its lawn is the only green light on the mountain.
fn night_range(m: &mut Shape) {
    m.glowing();
    for i in 0..PIECES.0 {
        for k in 0..PIECES.1 {
            let p = |i: i32, k: i32| turf((i as f32 / PIECES.0 as f32 * 2.0 - 1.0) * HALF_LAWN, k as f32 / PIECES.1 as f32);
            let color = if i == 0 || i == PIECES.0 - 1 { LAWN[0] } else { LAWN[1 + (i / 2 % 2) as usize] };
            m.quad(p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1), color);
        }
    }
    // Greens to aim for, each under a lamp of its own, with sand beside it. The nearest one to the house is easy.
    let greens = [(-21.0, 0.36, 6.6, VERMILION, 1.0), (14.0, 0.27, 5.8, AMBER, -1.0), (1.0, 0.66, 5.4, CREAM, 1.0), (26.0, 0.70, 4.6, CYAN, -1.0)];
    for (x, t, size, color, side) in greens {
        lies(m, (x, t), (size * 1.65, size * 1.35), 0.03, 0.14, LAWN[3]);
        lies(m, (x + side * size * 1.12, t - 0.03), (size * 0.40, size * 0.62), 0.16, 0.22, 0xE9D6A4);
        lies(m, (x, t), (size, size * 0.78), 0.08, 0.30, LAWN[4]);
        let place = turf(x - side * size * 0.25, t + 0.02) + Vec3::Y * 0.2;
        m.rod(place, place + Vec3::Y * 6.4, 0.13, 5, CREAM);
        let q = [v(0.05, 6.4, 0.0), v(0.05, 4.4, 0.0), v(3.4, 5.4, 0.0)].map(|p| p + place);
        m.tri(q[0], q[1], q[2], color).tri(q[0], q[2], q[1], color);
    }
    // What nobody has collected yet. Most don't get far.
    for i in 0..70 {
        let r = |k: i32| rand(i, k + 910);
        let p = turf((r(1) * 2.0 - 1.0) * (HALF_LAWN - 4.0), 0.93 - 0.86 * r(2).powf(1.5));
        m.sphere(p + Vec3::Y * 0.26, Vec3::splat(0.24), (3, 6), |_, _| CREAM);
    }
    // Its bank of earth.
    m.lit();
    let (f, b, x) = (lawn(0.0), lawn(1.0) - Vec3::Z * 10.0, HALF_LAWN);
    let low = |p: Vec3, x: f32| v(x, -14.0, p.z);
    m.quad(low(f, -x), low(f, x), f + Vec3::X * x, f - Vec3::X * x, WALL);
    for side in [-1.0, 1.0] {
        away(m, [low(f, side * x), low(b, side * x), v(side * x, RISE.2, b.z), f + Vec3::X * side * x], Vec3::ZERO + Vec3::Z * -20.0, WALL);
    }
    m.cube(f + v(0.0, 0.1, 0.1), v(x * 2.0 + 0.4, 0.5, 0.5), CAP);
    // The one who collects the balls sits in a cage, for good reasons.
    let mut cart = Shape::new();
    cart.cube(v(0.0, 0.9, 0.0), v(3.0, 0.8, 1.7), 0xF5B82E);
    for (x, r) in [(-0.9, 0.7), (1.0, 0.5)] {
        for z in [-0.95, 0.95] {
            cart.rod(v(x, r - 0.2, z - 0.15), v(x, r - 0.2, z + 0.15), r, 9, DARK);
        }
    }
    for x in [-1.3, -0.4, 0.4] {
        for z in [-0.8, 0.8] {
            cart.rod(v(x, 1.2, z), v(x, 2.9, z), 0.07, 4, 0xF5B82E);
        }
    }
    cart.cube(v(-0.45, 2.95, 0.0), v(2.1, 0.16, 1.9), 0xF5B82E);
    ball(&mut cart, v(-0.45, 1.75, 0.0), 0.42, CREAM);
    ball(&mut cart, v(1.6, 1.0, 0.0), 0.3, 0xFFE9A0);
    m.add(&shone(cart, |_, way| 0.55 + 0.3 * way.y), Transform::from_translation(turf(-9.0, 0.5) + v(0.0, 0.1, 0.0)).with_scale(Vec3::splat(1.4)));
    // The house: two floors with ten open stalls each, and in every other one somebody who faces the road.
    let mut it = Shape::new();
    let (w, floor, stalls) = (64.0, HOUSE / 2.0, 10);
    it.cube(v(0.0, HOUSE / 2.0 - 3.0, -7.0), v(w, HOUSE + 6.0, 3.0), 0x4C4A80);
    for f in 0..2 {
        let y = f as f32 * floor;
        it.cube(v(0.0, y - 0.1, -2.8), v(w + 1.0, 0.5, 6.4), CONCRETE[2]);
        for i in 0..=stalls {
            let x = (i as f32 / stalls as f32 - 0.5) * w;
            it.cube(v(x, y + floor / 2.0, -2.8), v(0.4, floor, 5.4), 0x5C4258);
        }
        for i in 0..stalls {
            let x = ((i as f32 + 0.5) / stalls as f32 - 0.5) * w;
            let half = w / stalls as f32 / 2.0 - 0.25;
            it.glowing().quad(v(x - half, y + 0.2, -5.4), v(x + half, y + 0.2, -5.4), v(x + half, y + floor - 0.3, -5.4), v(x - half, y + floor - 0.3, -5.4), if (i + f) % 3 == 0 { 0xFFE3B0 } else { WARM });
            // Paneled up to the hip, a lamp from the ceiling, and a mat to hit from.
            it.cube(v(x, y + 0.75, -5.3), v(half * 2.0, 1.1, 0.12), 0xB5652F);
            it.cube(v(x, y + floor - 0.75, -2.4), v(half * 1.1, 0.16, 0.7), 0xFFF6DC);
            it.cube(v(x - 0.5, y + 0.2, -1.4), v(half * 1.3, 0.1, 2.2), LAWN[3]).lit();
            if (i + f) % 2 == 0 {
                let p = v(x - 0.5, y + 0.2, -1.6);
                it.column(p, 1.5, (0.34, 0.42), 6, DARK).column(p + Vec3::Y * 1.4, 1.1, (0.55, 0.36), 6, DARK);
                it.sphere(p + Vec3::Y * 2.85, Vec3::splat(0.36), (4, 7), |_, _| DARK);
                // Clubs held in every way but the right one.
                let end = [v(1.7, 3.9, 0.3), v(1.6, 0.2, 0.4), v(-1.3, 3.6, 0.2)][(i / 2 + f) % 3];
                it.rod(p + v(0.4, 1.9, 0.3), p + end, 0.09, 4, DARK);
            }
        }
    }
    it.block((HOUSE, HOUSE + 0.7), (w / 2.0 + 1.6, -9.0, 1.4), (w / 2.0 + 1.0, -8.6, 1.0), ROOF);
    it.glowing().cube(v(0.0, HOUSE + 0.1, 1.46), v(w + 2.6, 0.34, 0.12), MINT).lit();
    for x in [-8.0, 0.0, 14.0, 22.0] {
        it.cube(v(x, HOUSE + 1.4, -2.0), v(0.35, 2.4, 0.35), DARK);
    }
    let sign = v(7.0, HOUSE + 4.6, -1.6);
    signs::board(&mut it, sign, (39.0, 7.6), Corner::Round(0.8), (0.5, 0.2), DARK, 0x1E3C5C);
    it.glowing();
    signs::rim(&mut it, sign + Vec3::Z * 0.05, (39.0, 7.6), Corner::Round(0.8), 0.25, 0.22, MINT);
    signs::write(&mut it, Face::Road, "24H RANGE", sign + Vec3::Z * 0.1, 6.6, 35.5, CREAM);
    // The ball that everybody finds their way by, on a tee that stands on the roof.
    let tee = v(-22.0, HOUSE + 0.6, -2.4);
    it.lathe(tee, &[(0.55, 0.0), (0.6, 2.6), (1.0, 3.7), (2.1, 4.6), (2.1, 4.9)], 12, |_| VERMILION);
    big_ball(&mut it, tee + Vec3::Y * 8.6, 4.3);
    it.lit();
    m.add(&shone(it, |p, way| 0.42 + 0.3 * way.z - 0.02 * (p.z + 3.0).max(0.0)), Transform::from_translation(lawn(1.0)));
}

/// So large that its dimples show. It is lit from inside, and a little darker at the bottom.
fn big_ball(m: &mut Shape, c: Vec3, size: f32) {
    m.glowing().sphere(c, Vec3::splat(size), (12, 20), |ring, _| if ring < 3 { 0xD8CDC4 } else if ring < 6 { 0xF1E6CF } else { CREAM });
    const MANY: i32 = 90;
    for i in 0..MANY {
        let y = 1.0 - (i as f32 + 0.5) / MANY as f32 * 2.0;
        let (r, a) = ((1.0 - y * y).sqrt(), i as f32 * 2.399_963);
        let way = v(a.cos() * r, y, a.sin() * r);
        // Nobody sees it from behind.
        if way.z < -0.1 {
            continue;
        }
        let mut it = Shape::new();
        it.glowing().disc(Vec3::ZERO, size * 0.085, if y < -0.3 { 0xB9ADAF } else { 0xD9CDB6 });
        m.add(&it, Transform::from_translation(c + way * (size + 0.03)).with_rotation(Quat::from_rotation_arc(Vec3::Z, way)));
    }
}

fn range(plot: &mut Plot) {
    let mut m = Shape::new();
    night_range(&mut m);
    plot.at(RANGE).add(&m, range_place());
}

// --------------------------------------------------------------------- The red bridge

fn bridge(plot: &mut Plot) {
    let side = facing(ROAD, BRIDGE.0, 0.0) * Vec3::X;
    let spot = |x: f32, y: f32, t: f32| at(ROAD, x, y, BRIDGE.0 + t * BRIDGE.1) - Vec3::Y * (ROAD.elevation(BRIDGE.0 + t * BRIDGE.1) - ROAD.elevation(BRIDGE.0)) * (1.0 - t * t);
    let arch = |t: f32| 18.8 * (1.0 - t * t) - 1.4;
    let mut m = Shape::new();
    for x in [-14.9, 14.9] {
        let line: Vec<Vec3> = (0..=16).map(|i| i as f32 / 8.0 - 1.0).map(|t| spot(x, arch(t), t)).collect();
        beam(&mut m, &line, side, (1.3, 1.5), VERMILION);
        for i in 0..7 {
            let t = (i as f32 - 3.0) / 4.0;
            let (top, foot) = (spot(x, arch(t) - 0.5, t), spot(x, -0.6, t));
            m.rod(foot, top, 0.2, 4, VERMILION);
            let lamp = spot(x - x.signum() * 0.25, 3.7, t);
            m.cube(lamp + Vec3::Y * 0.62, v(0.5, 0.2, 0.5), DARK);
            ball(&mut m, lamp, 0.52, 0xFFE3B0);
        }
        // Feet of stone, down into the gorge.
        for t in [-1.0, 1.0] {
            let p = spot(x, 0.0, t);
            m.column(p - Vec3::Y * 9.0, 9.8, (2.3, 1.7), 4, STONE[1]);
        }
    }
    for t in [-0.38, 0.0, 0.38] {
        beam(&mut m, &[spot(-14.6, arch(t), t), spot(14.6, arch(t), t)], facing(ROAD, BRIDGE.0, 0.0) * Vec3::Z, (0.9, 1.0), VERMILION);
    }
    let base = ROAD.elevation(BRIDGE.0);
    let m = shone(m, |p, way| 0.92 - (p.y - base).max(0.0) * 0.022 - 0.22 * way.y.max(0.0) - 0.16 * way.dot(side).abs());
    plot.at(BRIDGE.0).add(&m, Transform::default());
    let mut it = Shape::new();
    plate(&mut it, Vec3::Z * 0.75, (13.0, 2.7), "GRAVITY HELPS", 2.0, AMBER);
    let t = -0.38;
    plot.put(&it, 0.0, arch(t) + 0.1, BRIDGE.0 + t * BRIDGE.1, 0.0);
    for t in [-0.75, 0.0, 0.75] {
        for x in [-12.4, 12.4] {
            plot.lamp(x, 3.7, BRIDGE.0 + t * BRIDGE.1, AMBER, 0.6, 9.0);
        }
    }
}

// --------------------------------------------------------------------- The maple hall

/// Every place where a tree of the hall stands: how far across, how high, and along the road.
fn trunks() -> impl Iterator<Item = (f32, f32, f32)> {
    (0..PAIRS * 2).map(|i| {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let s = mix(HALL.0, HALL.1, (i / 2) as f32 / (PAIRS - 1) as f32);
        let x = side * (17.2 + rand(i, 640) * 0.7);
        (x, ground_at(x, s).max(0.0), s)
    })
}

/// A maple whose crown reaches over the road, which is on the left. Lit from below, by lanterns, so only what is low
/// is bright. The crown starts from
/// the same height whatever the tree stands on, so that all of them make one ceiling.
fn hall_maple(m: &mut Shape, seed: i32) {
    let r = |i: i32| rand(seed, i + 660);
    let fork = v(-0.9, 8.6, 0.0);
    let mut it = Shape::new();
    scene::trunk(&mut it, &[(v(0.0, -6.5, 0.0), 0.75), (v(0.3, 4.0, r(1) - 0.5), 0.6), (fork, 0.5)], 7);
    let c = v(-5.4, 14.9, 0.0);
    // In two storeys, the lower one wider.
    let mut lobes: Vec<(Vec3, Vec3, usize)> = vec![(c + v(0.6, 3.6, 0.0), v(6.4, 2.8, 6.4), 1)];
    for i in 0..9 {
        let a = (i as f32 + r(2) * 0.5) / 9.0 * TAU;
        let wide = 3.7 + r(i + 10) * 0.9;
        lobes.push((c + v(a.cos() * 7.0, r(i + 20) * 1.3, a.sin() * 6.8), v(wide + 0.3, 2.5 + r(i + 30) * 0.6, wide + 0.4), if r(i + 40) < 0.4 { 0 } else { 1 }));
    }
    for i in 0..4 {
        let a = (i as f32 + r(3)) / 4.0 * TAU;
        lobes.push((c + v(a.cos() * 2.9, 0.4 - r(i + 50) * 0.7, a.sin() * 3.4), v(3.6, 2.1, 3.8), 1 + i as usize % 2));
    }
    for (at, size, color) in &lobes {
        it.sphere(*at, *size, (4, 9), |_, _| LEAF[*color]);
    }
    for i in [1, 3, 5, 7, 9] {
        it.rod(fork - Vec3::Y * 0.8, lobes[i].0 - Vec3::Y * 1.0, 0.26, 5, TRUNK);
    }
    m.add(&shone(it, |p, way| (0.36 - 0.24 * way.y - 0.10 * way.x + 0.05 * (13.5 - p.y).clamp(-6.0, 6.0)).min(0.62)), Transform::default());
}

/// What lights the trees from below. The trees themselves are drawn many times, see `liven`.
fn lanterns(plot: &mut Plot) {
    for (i, (x, y, s)) in trunks().enumerate() {
        let mut it = Shape::new();
        // Paper on a frame of wood, as high as a person.
        let side = x.signum();
        let place = v(-side * 1.5, 0.0, 0.0);
        it.column(place - Vec3::Y * 1.0, 1.5, (0.5, 0.5), 6, TIMBER);
        it.glowing().lathe(place + Vec3::Y * 0.5, &[(0.4, 0.0), (0.72, 0.3), (0.76, 0.9), (0.72, 1.5), (0.4, 1.8)], 8, |i| if i % 2 == 0 { 0xFFE3B0 } else { 0xFFC070 }).lit();
        it.column(place + Vec3::Y * 2.3, 0.2, (0.5, 0.5), 6, TIMBER);
        plot.put(&it, x, if y > 1.0 { y } else { ground_at(x - side * 1.5, s) }, s, 0.0);
        if i % 4 < 2 {
            plot.lamp(side * 12.6, 3.0, s, 0xFF8A3C, 0.6, 11.0);
        }
    }
}

// ----------------------------------------------------------------------- The quiet bend

/// One tower on a bare rock, in cool light, and nothing else that is lit.
fn quiet(plot: &mut Plot) {
    let (x, s, size) = (74.0, 2338.0, 1.9);
    let ground = ground_at(x, s);
    let mut rock = Shape::new();
    let rows: Vec<Vec<Vec3>> = [(24.0, -26.0), (21.0, -9.0), (17.5, -5.5), (16.0, 1.5), (0.1, 2.0)].iter().enumerate().map(|(k, &(r, y))| {
        (0..=11).map(|i| {
            let a = -(i % 11) as f32 / 11.0 * TAU;
            let out = r * (0.86 + 0.28 * rand(i % 11, k as i32 / 2 + 700));
            v(a.cos() * out, y + (rand(i % 11, 710) - 0.5) * if k < 3 { 3.0 } else { 0.2 }, a.sin() * out)
        }).collect()
    }).collect();
    for k in 0..rows.len() - 1 {
        for i in 0..11 {
            let q = [rows[k][i], rows[k][i + 1], rows[k + 1][i + 1], rows[k + 1][i]];
            away(&mut rock, q, Vec3::Y * -14.0, STONE[(rand(i as i32, k as i32 + 720) * 2.0) as usize]);
        }
    }
    let rock = shone(rock, |p, way| 0.3 + 0.35 * way.y - way.x * 0.3 + 0.012 * p.y);
    plot.put(&rock, x, ground, s, 0.0);
    let mut it = Shape::new();
    pagoda(&mut it);
    let it = shone(it, |_, way| 0.42 + 0.3 * way.z - 0.2 * way.x);
    plot.put_scaled(&it, x, ground + 1.4, s, 0.4, size);
}

// ---------------------------------------------------------------------- The bath house

const FLOORS: i32 = 5;
const STOREY: f32 = 5.6;

fn bath_place() -> Transform {
    stand_to(-39.0, 5.6, BATH, 2418.0).with_scale(Vec3::splat(1.25))
}

/// Five floors that go up the slope like steps, with the lights on, and three pools before it. Its front is +z.
fn bath_house(m: &mut Shape) {
    let mut it = Shape::new();
    for f in 0..FLOORS {
        let (half, z, y) = (22.0 - f as f32 * 3.5, -5.0 * f as f32, f as f32 * STOREY);
        let low = if f == 0 { -16.0 } else { y - 1.0 };
        it.cube(v(0.0, (low + y + STOREY) / 2.0, z - 14.0), v(half * 2.0, y + STOREY - low, 28.0), any(&[0x7A6480, 0x6C5A7C, 0x8A7488], rand(f, 730)));
        // Posts with windows between them, and two of three rooms are taken.
        let panes = (half * 2.0 / 2.9) as i32;
        let wide = half * 2.0 / panes as f32;
        for i in 0..=panes {
            it.cube(v(-half + i as f32 * wide, y + 2.3, z + 0.12), v(0.36, 4.6, 0.36), TIMBER);
        }
        it.cube(v(0.0, y + 0.45, z + 0.3), v(half * 2.0 + 0.8, 0.4, 1.0), EDGE);
        it.glowing();
        for i in 0..panes {
            let x = -half + (i as f32 + 0.5) * wide;
            let lit = rand(f * 30 + i, 731) < 0.7;
            // The middle of the second floor is behind the banner.
            if lit && !(f == 1 && x.abs() < 12.0) {
                let (a, b) = (x - wide / 2.0 + 0.3, x + wide / 2.0 - 0.3);
                it.quad(v(a, y + 0.9, z + 0.05), v(b, y + 0.9, z + 0.05), v(b, y + 3.9, z + 0.05), v(a, y + 3.9, z + 0.05), any(&[WARM, 0xFFE3B0, 0xFFC878], rand(f * 30 + i, 732)));
            }
        }
        it.lit();
        // A roof over each floor, with a bright edge that turns up at both ends.
        let (out, top) = (3.0, y + STOREY);
        let p = |x: f32, back: f32| v(x * (half + 2.4 - back * 1.6), top - 0.9 + back * 1.7 + 0.8 * x.abs().powi(5) * (1.0 - back), z + out * (1.0 - back) - 0.6 * back);
        for i in 0..8 {
            let (a, b) = (i as f32 / 4.0 - 1.0, (i + 1) as f32 / 4.0 - 1.0);
            it.quad(p(a, 0.0), p(b, 0.0), p(b, 1.0), p(a, 1.0), ROOF);
            it.quad(p(b, 0.0) - Vec3::Y * 0.45, p(a, 0.0) - Vec3::Y * 0.45, p(a, 1.0) - Vec3::Y * 0.6, p(b, 1.0) - Vec3::Y * 0.6, TIMBER);
            it.quad(p(a, 0.0) - Vec3::Y * 0.45, p(b, 0.0) - Vec3::Y * 0.45, p(b, 0.0), p(a, 0.0), EDGE);
        }
        for side in [-1.0, 1.0] {
            let q = [p(side, 0.0), p(side, 1.0), p(side, 1.0) - Vec3::Y * 0.6, p(side, 0.0) - Vec3::Y * 0.45];
            away(&mut it, q, v(0.0, q[0].y, q[0].z), EDGE);
            // Along the sides too.
            let (a, b) = (v(side * half, top + 0.5, z - 0.6), v(side * half, top + 0.5, z - 28.0));
            let (c, d) = (v(side * (half + 2.0), top - 0.7, z - 28.0), v(side * (half + 2.0), top - 0.7, z + 0.6));
            away(&mut it, [a, b, c, d], v(0.0, top - 20.0, z - 14.0), ROOF);
        }
        let hung = 9 - f;
        for i in 0..hung {
            let x = ((i as f32 + 0.5) / hung as f32 - 0.5) * half * 2.0;
            it.cube(v(x, top - 1.35, z + out - 0.7), v(0.5, 0.2, 0.5), DARK);
            it.glowing().sphere(v(x, top - 2.05, z + out - 0.7), v(0.62, 0.7, 0.62), (4, 7), |_, _| if f % 2 == 0 { 0xFF8A3C } else { 0xFFE3B0 }).lit();
        }
    }
    // The bell of the house is a round window under the highest roof.
    let (y, z) = (FLOORS as f32 * STOREY, -5.0 * (FLOORS - 1) as f32);
    let half = 8.0;
    it.cube(v(0.0, y + 2.4, z - 9.0), v(half * 1.7, 6.4, 13.0), 0x7A6480);
    it.glowing().disc(v(0.0, y + 2.9, z - 2.42), 2.5, 0xFFE3B0).lit();
    it.cube(v(0.0, y + 2.9, z - 2.36), v(0.24, 5.0, 0.2), TIMBER).cube(v(0.0, y + 2.9, z - 2.36), v(5.0, 0.24, 0.26), TIMBER);
    for side in [-1.0, 1.0] {
        // Two slopes that meet over it.
        let p = |x: f32, z: f32, low: f32| v(side * x, y + 9.6 - x * 0.52 + (x / 9.0).powi(4) * 1.1 - low, z);
        for i in 0..4 {
            let (a, b) = (i as f32 * 2.4, (i + 1) as f32 * 2.4);
            let (f, k) = (z - 0.6, z - 17.0);
            let inside = v(0.0, y - 20.0, z - 9.0);
            away(&mut it, [p(a, f, 0.0), p(b, f, 0.0), p(b, k, 0.0), p(a, k, 0.0)], inside, ROOF);
            away(&mut it, [p(a, f, 0.5), p(b, f, 0.5), p(b, k, 0.5), p(a, k, 0.5)], v(0.0, y + 60.0, z - 9.0), TIMBER);
            away(&mut it, [p(a, f, 0.0), p(b, f, 0.0), p(b, f, 0.5), p(a, f, 0.5)], inside, EDGE);
        }
        let q = [v(0.0, y + 9.0, z - 2.47), v(side * 6.8, y + 5.5, z - 2.47), v(side * 6.8, y + 5.4, z - 2.47), v(0.0, y + 5.4, z - 2.47)];
        away(&mut it, q, v(0.0, y, z - 9.0), 0x8A7488);
    }
    // The banner stands on the lowest roof, over the lanterns and the steam.
    let c = v(0.0, STOREY + 3.2, 0.4);
    signs::board(&mut it, c, (27.0, 4.6), Corner::Round(0.4), (0.4, 0.2), DARK, 0x201C44);
    it.glowing();
    signs::rim(&mut it, c + Vec3::Z * 0.03, (27.0, 4.6), Corner::Round(0.4), 0.22, 0.16, 0xFF8A3C);
    signs::write(&mut it, Face::Road, "HOT SPRINGS", c + v(1.9, 0.0, 0.07), 3.4, 20.5, CREAM);
    signs::icon(&mut it, Icon::Spring, c + v(-10.8, 0.0, 0.07), 3.2, (0xFF8A3C, 0x201C44));
    it.lit();
    // Warm under every roof, and dark above it.
    m.add(&shone(it, |p, way| {
        let up = (p.y / STOREY).rem_euclid(1.0);
        if way.y > 0.4 { 0.22 } else { 0.40 + 0.26 * way.z + 0.18 * up - 0.12 * way.x.abs() }
    }), Transform::default());
    // Pools that run over into each other, or one would not see them from a car.
    let mut it = Shape::new();
    for (i, (x, z, r, y)) in POOLS.into_iter().enumerate() {
        it.lit().column(v(x, -13.0, z), 13.0 + y - 0.5, (r + 0.4, r + 0.3), 14, STONE[1]);
        it.glowing().column(v(x, y - 0.6, z), 0.62, (r - 0.1, r - 0.1), 14, WATER[0]);
        for k in 0..13 {
            let a = (k as f32 + rand(k, i as i32 + 740) * 0.5) / 13.0 * TAU;
            // Where it runs over there are no stones.
            if (a - 4.71).abs() > 0.75 {
                let size = 0.75 + rand(k, i as i32 + 750) * 0.5;
                it.lit().blob(v(x + a.cos() * r, y - 0.05, z - a.sin() * r), v(size, size * 0.75, size), 0.3, k, STONE[k as usize % 3]);
            }
        }
        // The water that runs over the front edge.
        it.glowing();
        for k in 0..5 {
            let wide = r * 0.24;
            let a = x + (k as f32 - 2.5) * wide;
            let front = |x: f32| z + ((r + 0.52).powi(2) - (x).powi(2)).sqrt();
            let (p, q) = (a - x, a + wide - x);
            it.quad(v(a, y - 3.2, front(p)), v(a + wide, y - 3.2, front(q)), v(a + wide, y + 0.03, front(q)), v(a, y + 0.03, front(p)), WATER[k % 2]);
        }
    }
    // Somebody is in it already, with a towel on their head.
    let (x, z, _, y) = POOLS[1];
    let c = v(x + 0.6, y + 0.7, z - 0.6);
    it.glowing().sphere(c, Vec3::splat(1.9), (9, 14), |_, _| CREAM);
    it.lit().cube(c + v(0.0, 1.95, 0.0), v(2.3, 0.5, 1.7), 0xE2453C).cube(c + v(0.0, 2.35, 0.0), v(2.0, 0.4, 1.5), CREAM);
    it.lit();
    m.add(&shone(it, |p, way| 0.35 + 0.35 * way.z + 0.1 * way.y + 0.03 * p.y), Transform::default());
}

/// Across, towards the road, how wide, and how high the water is.
const POOLS: [(f32, f32, f32, f32); 3] = [(-13.0, 7.0, 4.6, -0.6), (0.0, 7.4, 5.2, -1.2), (12.5, 6.6, 4.2, -0.4)];

fn bath(plot: &mut Plot) {
    let mut m = Shape::new();
    bath_house(&mut m);
    plot.at(BATH).add(&m, bath_place());
    for s in [BATH - 24.0, BATH - 8.0, BATH + 8.0] {
        plot.lamp(-12.6, 4.0, s, WARM, 0.7, 10.0);
    }
}

// ------------------------------------------------------------------------------ Far away

/// Flat banks of mist in the hollows, always well below the road.
fn mist(plot: &mut Plot) {
    for (i, (x, s, long)) in [(-62.0, 1545.0, 60.0), (-88.0, 1752.0, 66.0), (-50.0, 2006.0, 34.0), (-92.0, 2112.0, 56.0), (62.0, 2462.0, 80.0), (56.0, 2532.0, 60.0)].into_iter().enumerate() {
        let i = i as i32;
        let y = ground_at(x, s) + 2.0;
        if y > -4.0 {
            continue;
        }
        let mut it = Shape::new();
        it.glowing();
        for k in 0..5 {
            let r = |n: i32| rand(i * 9 + k, n + 760);
            let p = v((r(1) - 0.5) * 14.0, r(2) * 1.6, (k as f32 / 4.0 - 0.5) * long * 0.7);
            it.sphere(p, v(9.0 + r(3) * 6.0, 1.5 + r(4) * 0.8, long * (0.16 + 0.08 * r(5))), (4, 9), |row, _| if row < 2 { 0x545FA2 } else { 0x6C78C0 });
        }
        plot.put(&it, x, y, s, 0.0);
    }
}

/// People live further up the valley too.
fn windows_in_the_trees(plot: &mut Plot) {
    for i in 0..16 {
        let r = |k: i32| rand(i, k + 780);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let (x, s) = (side * (64.0 + r(1) * 40.0), 2830.0 + (i as f32 + r(2)) * 17.0);
        let mut it = Shape::new();
        let w = 4.0 + r(3) * 2.0;
        it.cube(v(0.0, 0.5, -3.0), v(w * 2.0, 7.0, 6.0), 0x4A3F66);
        it.block((3.6, 6.6), (w + 1.2, -7.0, 1.2), (w * 0.7, -3.2, -2.8), 0x2E3560);
        it.glowing();
        for x in [-0.45, 0.45] {
            it.quad(v((x - 0.32) * w, 1.0, 0.05), v((x + 0.32) * w, 1.0, 0.05), v((x + 0.32) * w, 3.0, 0.05), v((x - 0.32) * w, 3.0, 0.05), any(&[WARM, 0xFFC878, 0xFFE3B0], r(4)));
        }
        plot.put(&it, x, ground_at(x, s) + 1.2, s, inward(side) * 0.75);
    }
}

/// The mountain and the ridges around it, in one piece of its own. They are flat, like what the sky is painted with, and
/// hide its skyline everywhere but where the city is.
fn mountains() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    // Seen from the road, which is always inside. Crest by crest: across the world, along it, and how high.
    let far = [(-460.0, -720.0, 40.0), (-250.0, -1010.0, 165.0), (40.0, -1210.0, 195.0), (330.0, -1350.0, 215.0), (640.0, -1400.0, 180.0), (930.0, -1340.0, 235.0), (1220.0, -1160.0, 205.0), (1450.0, -900.0, 240.0), (1620.0, -600.0, 230.0), (1720.0, -280.0, 220.0), (1770.0, 60.0, 250.0), (1700.0, 330.0, 312.0), (1560.0, 600.0, 312.0), (1330.0, 830.0, 285.0), (1040.0, 960.0, 312.0), (720.0, 1010.0, 300.0), (460.0, 1090.0, 270.0), (260.0, 1160.0, 285.0), (60.0, 1180.0, 225.0), (-140.0, 1150.0, -20.0)];
    let near = [(420.0, -1260.0, -60.0), (520.0, -1240.0, 60.0), (680.0, -1210.0, 76.0), (920.0, -1100.0, 104.0), (1140.0, -900.0, 78.0), (1310.0, -680.0, 100.0), (1440.0, -400.0, 62.0), (1540.0, -140.0, 84.0), (1580.0, 120.0, 46.0), (1500.0, 390.0, 70.0), (1310.0, 610.0, 52.0), (1060.0, 720.0, 80.0), (780.0, 770.0, 50.0), (560.0, 840.0, -40.0)];
    for (n, (line, colors)) in [(&far[..], [0x35448A, 0x2F3D7C]), (&near[..], [0x283868, 0x233162])].into_iter().enumerate() {
        // Every other point is a summit: few and broad ones, or they are a row of teeth.
        let mut crest: Vec<Vec3> = Vec::new();
        const PARTS: i32 = 3;
        for (i, two) in line.windows(2).enumerate() {
            let (a, b) = (two[0], two[1]);
            for k in 0..PARTS {
                let t = k as f32 / PARTS as f32;
                let r = rand(i as i32 * PARTS + k, 800 + n as i32);
                let up = if crest.len() % 2 == 0 { 10.0 + 20.0 * r } else { -24.0 * r };
                crest.push(v(mix(a.0, b.0, t), mix(a.2, b.2, smooth(0.0, 1.0, t)) + up, mix(a.1, b.1, t)));
            }
        }
        let middle = v(700.0, 0.0, -500.0);
        let foot = |p: Vec3, down: f32, out: f32| {
            let way = (middle - p).with_y(0.0).normalize();
            v(p.x, p.y - down, p.z) + way * out
        };
        for (i, w) in crest.windows(2).enumerate() {
            let (a, b) = (foot(w[0], 330.0, 50.0), foot(w[1], 330.0, 50.0));
            away(&mut m, [a, b, w[1], w[0]], w[0] + (w[0] - middle).with_y(0.0), colors[1]);
            // The moon falls on one side of every summit, in a wedge that gets lost further down.
            if i % 2 == 0 && i > 0 {
                let r = |k: i32| rand(i as i32, 830 + k + n as i32 * 5);
                let deep = 46.0 + 50.0 * r(0);
                let front = |p: Vec3, down: f32| foot(p, down, 6.0 + down * 0.16);
                let (top, left) = (front(w[0], 0.0), front(crest[i - 1], 5.0));
                let (low, knee) = (front(crest[i - 1].lerp(w[0], 0.5 + 0.3 * r(1)), deep), front(crest[i - 1].lerp(w[0], 0.86), deep * 0.45));
                away(&mut m, [top, left, low, knee], w[0] + (w[0] - middle).with_y(0.0), colors[0]);
            }
        }
    }
    // Uneven on purpose, with a cap of snow whose edge is jagged.
    let (place, high, wide) = (v(620.0, -90.0, -1560.0), 455.0, 520.0);
    const SIDES: usize = 14;
    let point = |i: usize, t: f32| {
        let k = (i % SIDES) as i32;
        let a = k as f32 / SIDES as f32 * TAU + 0.1;
        let out = (1.0 - t).powf(1.25) * wide * (0.82 + 0.36 * rand(k, 820)) + 14.0;
        place + v(a.sin() * out, high * t, a.cos() * out)
    };
    let edge = |i: usize| if i % 2 == 0 { 0.56 + 0.06 * rand((i % SIDES) as i32, 821) } else { 0.70 + 0.06 * rand((i % SIDES) as i32, 822) };
    for i in 0..SIDES {
        // The moon is on the left of it.
        let bright = point(i, 0.3).x + point(i + 1, 0.3).x < place.x * 2.0 + 60.0;
        let (rock, snow) = if bright { (0x4C5CA4, 0xDCE4FF) } else { (0x3B4888, 0x97A3DC) };
        let rows = |i: usize| [point(i, 0.0), point(i, 0.3), point(i, edge(i)), point(i, 0.86), point(i, 1.0)];
        let (a, b) = (rows(i), rows(i + 1));
        for k in 0..4 {
            away(&mut m, [a[k], b[k], b[k + 1], a[k + 1]], place - Vec3::Y * 200.0, if k < 2 { rock } else { snow });
        }
    }
    let (a, b, c) = (point(2, 1.0), point(7, 1.0), point(11, 1.0));
    m.tri(a, c, b, 0xDCE4FF).tri(a, b, c, 0xDCE4FF);
    m
}

// ------------------------------------------------------------------------ What moves

#[derive(Component)]
pub enum Life {
    /// A ball on its way into the net: from, to, and how far it had come at first.
    Ball(Vec3, Vec3, f32),
    /// A leaf that sails down from here to there.
    Leaf(Vec3, f32, f32),
    /// Steam that goes up from here.
    Steam(Vec3, f32),
    /// Of the fireworks: which rocket, and which spark of it. The first of them is the rocket itself.
    Spark(usize, usize),
}

/// How long a ball flies, how long until the same one is hit again, and how many there are.
const FLIGHT: (f32, f32, i32) = (3.0, 6.6, 6);
/// One rocket goes up after the other, this many seconds apart, so that there are one or two at a time.
const BLOOMS: f32 = 2.5;
/// How long each is on its way.
const RISES: f32 = 1.25;

/// What comes out of a rocket.
#[derive(Clone, Copy, PartialEq)]
enum Burst {
    /// A ball with another one of its own color inside.
    Round,
    /// Long arms that hang down like a willow, and stay the longest.
    Willow,
    /// A ring around a small ball.
    Ring,
}

struct Rocket {
    burst: Burst,
    /// Where it opens, across and up as seen from the last straight, and how far its sparks fly.
    place: (f32, f32),
    size: f32,
    /// Outside and inside.
    colors: (usize, usize),
    sparks: usize,
}

const ROCKETS: [Rocket; 4] = [
    Rocket { burst: Burst::Round, place: (-4.0, 104.0), size: 58.0, colors: (0, 1), sparks: 67 },
    Rocket { burst: Burst::Ring, place: (58.0, 88.0), size: 48.0, colors: (2, 0), sparks: 37 },
    Rocket { burst: Burst::Willow, place: (-46.0, 100.0), size: 52.0, colors: (3, 3), sparks: 49 },
    Rocket { burst: Burst::Round, place: (22.0, 92.0), size: 50.0, colors: (4, 0), sparks: 67 },
];
/// The head of a spark and its tail.
const SPARKS: [(Rgb, Rgb); 5] = [(CREAM, AMBER), (0xFFD36B, VERMILION), (0xBDF7F2, CYAN), (0xFFE2A0, 0xE08A35), (0xFFC4D6, 0xF0568C)];
/// They begin where the last bend opens, when whoever looks comes past here. Before that they would only be in the way
/// of everything else, and no news at the end.
const VALLEY: f32 = 2760.0;

/// A drop of light with its head at 0 and a tail of 1 m below it. It is stretched as far as it is fast.
fn drop_of_light((head, tail): (Rgb, Rgb)) -> Shape {
    let mut m = Shape::new();
    m.glowing().lathe(Vec3::ZERO, &[(0.0, -1.0), (0.45, -0.6), (0.8, -0.3), (1.0, -0.08), (0.9, 0.04), (0.0, 0.12)], 6, |i| if i < 2 { tail } else { head });
    m
}

/// Where a spark is so many seconds after its rocket went up, as seen from the middle of its burst: place, and length
/// and width. None before and after.
fn spark(rocket: &Rocket, k: usize, age: f32) -> Option<(Vec3, Vec3, f32)> {
    if k == 0 {
        // Slower and slower on its way up.
        let left = 1.0 - age / RISES;
        return (0.0..1.0).contains(&left).then(|| (v(left * 9.0, -150.0 * left * (0.45 + 0.55 * left), 0.0), v(left * 3.0, 12.0 + 26.0 * left, 0.0), 1.6));
    }
    let (n, t) = (rocket.sparks - 1, age - RISES);
    let k = k - 1;
    let r = |c: i32| rand(k as i32, c + 970 + rocket.sparks as i32);
    let lives = if rocket.burst == Burst::Willow { 3.4 } else { 2.3 } + 0.5 * r(1);
    if !(0.0..lives).contains(&t) {
        return None;
    }
    let ball = |i: usize, n: usize| {
        let y = 1.0 - (i as f32 + 0.5) / n as f32 * 2.0;
        let (r, a) = ((1.0 - y * y).sqrt(), i as f32 * 2.399_963);
        v(a.cos() * r, y, a.sin() * r)
    };
    let outer = is_outer(rocket, k);
    let (way, falls) = match rocket.burst {
        Burst::Round => (if outer { ball(k / 3 * 2 + k % 3, n * 2 / 3) } else { ball(k / 3, n / 3) * 0.52 }, 3.2),
        Burst::Ring if outer => {
            let a = k as f32 / (n * 2 / 3) as f32 * TAU;
            (Quat::from_rotation_x(1.05) * Quat::from_rotation_y(0.35) * v(a.cos(), 0.0, a.sin()), 2.6)
        }
        Burst::Ring => (ball(k - n * 2 / 3, n - n * 2 / 3) * 0.42, 2.6),
        Burst::Willow => (ball(k, n) * v(0.92, 0.75, 0.92) + Vec3::Y * 0.28, 7.0),
    };
    let way = way * rocket.size * (0.94 + 0.12 * r(2));
    // The air stops them soon, and then they only fall.
    let slows = if rocket.burst == Burst::Willow { 1.9 } else { 2.6 };
    let flown = (-slows * t).exp();
    let speed = way * slows * flown - Vec3::Y * 2.0 * falls * t;
    let left = 1.0 - (t / lives).powi(5);
    // At the end each goes out and comes back once or twice.
    let flicker = if t > lives * 0.6 { 0.72 + 0.28 * (t * 9.0 + r(3) * TAU).sin() } else { 1.0 };
    let tail = if rocket.burst == Burst::Willow { 0.62 } else { 0.24 };
    Some((way * (1.0 - flown) - Vec3::Y * falls * t * t, speed * tail, left * flicker * if outer { 2.2 } else { 1.7 }))
}

/// Which sparks of a burst have the color of its outside.
fn is_outer(rocket: &Rocket, k: usize) -> bool {
    match rocket.burst {
        Burst::Round => k % 3 != 2,
        Burst::Ring => k < (rocket.sparks - 1) * 2 / 3,
        Burst::Willow => true,
    }
}

/// The middle of a burst, and the way that is up and across for whoever comes down the last straight.
fn opens(rocket: &Rocket) -> Transform {
    let look = facing(ROAD, 2900.0, 0.0);
    Transform::from_translation(v(1175.0, -57.0, -200.0) + look * v(rocket.place.0, rocket.place.1, 0.0)).with_rotation(look)
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    use bevy::light::NotShadowCaster;
    // These would lay the whole road in the shade.
    commands.spawn((tag.clone(), Mesh3d(meshes.add(mountains().build())), MeshMaterial3d(ink.clone()), Transform::default(), NotShadowCaster));
    let trees = [0, 1, 2].map(|seed| {
        let mut m = Shape::new();
        hall_maple(&mut m, seed);
        meshes.add(m.build())
    });
    for (i, (x, y, s)) in trunks().enumerate() {
        let turn = if x > 0.0 { 0.0 } else { PI };
        let place = Transform::from_translation(at(ROAD, x, y.min(1.2), s)).with_rotation(facing(ROAD, s, 0.0) * Quat::from_rotation_y(turn + (rand(i as i32, 641) - 0.5) * 0.2));
        commands.spawn((tag.clone(), Mesh3d(trees[(i * 2 + i / 5) % 3].clone()), MeshMaterial3d(ink.clone()), place));
    }
    let mut spawn = |mesh: Handle<Mesh>, life: Life| {
        commands.spawn((tag.clone(), Mesh3d(mesh), MeshMaterial3d(ink.clone()), Transform::from_scale(Vec3::ZERO), life, NotShadowCaster));
    };
    let mut m = Shape::new();
    ball(&mut m, Vec3::ZERO, 0.42, CREAM);
    let one = meshes.add(m.build());
    for i in 0..FLIGHT.2 {
        let r = |k: i32| rand(i, k + 840);
        let x = (((i * 7 % 10) as f32 + 0.5) / 10.0 - 0.5) * 60.0;
        let from = range_place() * (lawn(1.0) + v(x, 2.0 + HOUSE / 2.0 * (i % 2) as f32, 0.0));
        let s = pass::NET.0 + 4.0 + (pass::NET.1 - pass::NET.0 - 8.0) * (i as f32 + r(1)) / FLIGHT.2 as f32;
        spawn(one.clone(), Life::Ball(from, at(ROAD, pass::NET_AT + 0.6, 5.0 + 10.0 * r(2), s), i as f32 * FLIGHT.1 / FLIGHT.2 as f32));
    }
    let leaves = LEAF.map(|color| {
        let mut m = Shape::new();
        m.glowing();
        let q = [v(-0.24, 0.0, 0.0), v(0.0, -0.16, 0.0), v(0.26, 0.0, 0.0), v(0.0, 0.16, 0.0)];
        m.quad(q[0], q[1], q[2], q[3], color).quad(q[3], q[2], q[1], q[0], color);
        meshes.add(m.build())
    });
    for i in 0..14 {
        let r = |k: i32| rand(i, k + 850);
        let s = mix(HALL.0, HALL.1, (i as f32 + r(1)) / 14.0);
        spawn(leaves[i as usize % 3].clone(), Life::Leaf(at(ROAD, (r(2) - 0.5) * 24.0, 12.5, s), 12.0, r(3)));
    }
    let mut m = Shape::new();
    m.glowing();
    for (x, y, size) in [(0.0, 0.0, 2.2), (-1.9, 0.5, 1.5), (1.8, 0.7, 1.7), (0.3, 1.7, 1.6)] {
        m.sphere(v(x, y, 0.0), v(size, size * 0.8, size * 0.6), (5, 9), |_, _| 0x7E88C4);
    }
    let puff = meshes.add(m.build());
    for (i, x) in [-15.5, 6.6, 15.0].into_iter().enumerate() {
        // Low over the pools, so that the name above them stays free.
        spawn(puff.clone(), Life::Steam(bath_place() * v(x, 0.4, 9.5), i as f32 / 3.0));
    }
    let drops = SPARKS.map(|colors| meshes.add(drop_of_light(colors).build()));
    for (i, rocket) in ROCKETS.iter().enumerate() {
        for k in 0..rocket.sparks {
            let color = if k == 0 { 3 } else if is_outer(rocket, k - 1) { rocket.colors.0 } else { rocket.colors.1 };
            spawn(drops[color].clone(), Life::Spark(i, k));
        }
    }
}

pub fn animate(time: Res<Time>, game: Res<Game>, eye: Single<&Transform, (With<scene::Eye>, Without<Life>)>, mut all: Query<(&Life, &mut Transform)>, mut began: Local<Option<f32>>) {
    if game.paused || game.world.road != ROAD {
        return;
    }
    let now = time.elapsed_secs();
    // By the camera, so that it is right in films and replays too. It is a little behind the car.
    let from = eye.translation.xz();
    let there = ROUTE.iter().min_by(|a, b| a.0.distance_squared(from).total_cmp(&b.0.distance_squared(from))).map_or(0.0, |r| r.3);
    if there < VALLEY - 60.0 {
        *began = None;
    } else if there > VALLEY - 8.0 {
        began.get_or_insert(now);
    }
    for (life, mut t) in &mut all {
        match *life {
            Life::Ball(from, to, first) => {
                let share = (now + first) % FLIGHT.1 / FLIGHT.0;
                t.translation = from.lerp(to, share.min(1.0)) + Vec3::Y * 22.0 * share * (1.0 - share).max(0.0);
                t.scale = Vec3::splat(f32::from(share < 1.0));
            }
            Life::Leaf(from, down, first) => {
                let share = (now / 9.0 + first).fract();
                let swing = (now * 1.1 + first * 20.0).sin();
                t.translation = from + v(swing * 1.1, -down * share, first * 3.0);
                t.rotation = Quat::from_rotation_y(first * 9.0 + now * 0.7) * Quat::from_rotation_z(swing * 0.9) * Quat::from_rotation_x(0.8);
                t.scale = Vec3::splat((share * 12.0).min((1.0 - share) * 12.0).min(1.0));
            }
            Life::Steam(from, first) => {
                let share = (now / 8.0 + first).fract();
                t.translation = from + v((share * 5.0 + first * 9.0).sin() * 0.8, share * 6.0, 0.0);
                // It comes and goes by size, as nothing here can be seen through.
                t.scale = Vec3::splat((share * 5.0).min(1.0) * (1.0 - share).powf(0.7) * 1.1).max(Vec3::ZERO);
                t.rotation = Quat::from_rotation_y(first * 6.0);
            }
            Life::Spark(i, k) => {
                let rocket = &ROCKETS[i];
                let age = began.map_or(-1.0, |began| now - began - i as f32 * BLOOMS);
                let there = if age < 0.0 { None } else { spark(rocket, k, age % (BLOOMS * ROCKETS.len() as f32)) };
                let Some((place, tail, wide)) = there else {
                    t.set_if_neq(Transform::from_scale(Vec3::ZERO));
                    continue;
                };
                let middle = opens(rocket);
                let long = tail.length();
                *t = Transform {
                    translation: middle * place,
                    rotation: middle.rotation * Quat::from_rotation_arc(Vec3::Y, tail.normalize_or(Vec3::Y)),
                    scale: v(wide, long.clamp(2.6 * wide, 38.0), wide),
                };
            }
        }
    }
}

/// One of each, for the test that looks for flickering.
#[cfg(test)]
pub fn samples() -> Vec<(&'static str, Shape)> {
    let made = |draw: &dyn Fn(&mut Shape)| {
        let mut m = Shape::new();
        draw(&mut m);
        m
    };
    vec![
        ("night range", made(&night_range)),
        ("bath house", made(&bath_house)),
        ("hall maple", made(&|m| hall_maple(m, 1))),
        ("stone lantern", made(&|m| stone_lantern(m, Vec3::ZERO))),
    ]
}
