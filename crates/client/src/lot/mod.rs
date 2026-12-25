//! Car Meet: the parking lot of a mall at the end of the day, when the shops are closing and the cars come out.
//!
//! `sim::meet` says where everything solid is, and everything here stands exactly there. `shops` is the mall and
//! what is sold on the lot. It all stands around the start grid, whose cars look at the front of the mall. The road is
//! straight there, so a place on the lot is `(x, y, -s)` in the world. All names and signs are made up.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::{CarKind, Kind, Road, meet};

use crate::{
    Game,
    art::{Ink, Lamp, Palette, Rgb, Shape, Surface, scatter, tone},
    courses::{CourseLook, Piece},
    crowd::{Holds, Seat, Way},
    garage,
    lettering::letters_in,
    people::{Character, rig::{self, Person}},
    rough::palm,
    scene::Ground,
    signs::Face,
};

pub mod casino;
pub mod drive_in;
pub mod rooftop;
mod shops;

const CYAN: Rgb = 0x4FE3EA;
const AMBER: Rgb = 0xFFBE45;
const LIME: Rgb = 0xBDF25A;
const VIOLET: Rgb = 0xB48CFF;
const WARM: Rgb = 0xFFE7B0;
/// As the wet ground shows it.
const LAMPLIGHT_DIM: Rgb = 0xD9A878;
const CREAM: Rgb = 0xFBEBCF;
const STEEL: Rgb = 0x6E6A86;
const CONCRETE: Rgb = 0xA89EB4;

const ASPHALT: Rgb = 0x463E60;
const PATCH: Rgb = 0x3E3757;
const LINE: Rgb = 0xD9D0DE;
const WALK: Rgb = 0x9086A2;
const HEDGE: [Rgb; 2] = [0x3F6E58, 0x4C7F62];

/// The sidewalks around the lot: how wide, and how high.
const WIDE: f32 = 4.0;
const HIGH: f32 = 0.14;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn rand(a: i32, b: i32) -> f32 {
    scatter(a * 17 + 7, b * 3 + 41)
}

/// A place on the lot. What stands there has its front, +z, towards the street, and is turned `turn` to the left.
fn stand(x: f32, y: f32, s: f32, turn: f32) -> Transform {
    Transform::from_xyz(x, y, -s).with_rotation(Quat::from_rotation_y(turn))
}

/// The end of a long evening: the last orange behind the roofs, and everything else violet.
pub fn look() -> CourseLook {
    let night = CourseLook::night();
    let palette = Palette {
        haze: tone(0x54407F, 760.0),
        haze_sun: tone(0xD9806A, 0.3),
        light: tone(0xD6C4EE, 0.42),
        bounce: Vec4::new(1.0, 0.7, 1.25, 0.0),
        bands: [tone(0xF2A06A, 0.0), tone(0xD9736E, 0.06), tone(0x9A4F86, 0.15), tone(0x553A82, 0.30), tone(0x2C2761, 0.52)],
        cloud: tone(0xE08A7C, 0.85),
        cloud_under: tone(0x74427F, 0.0),
        hills: [tone(0x6B4480, 1.0), tone(0x46326F, 1.0), tone(0x2C2355, 1.0)],
        // Dry, as everywhere: nobody likes a street that is a mirror.
        wet: Vec4::ZERO,
        ..night.palette
    };
    CourseLook { palette, ..night }
}

/// How high the ground is drawn: a step up to the sidewalks.
pub fn floor(x: f32, s: f32) -> f32 {
    if x.abs() > meet::HALF || !(meet::FROM..meet::TO).contains(&s) { HIGH } else { 0.0 }
}

/// Everything that stands still. All of the lot is one piece, as one sees nearly all of it from anywhere.
pub fn build() -> Vec<Piece> {
    let mut lamps: Vec<Lamp> = meet::LAMPS.iter().map(|l| lamp((l.x, l.high, l.s), LAMPLIGHT_DIM, 0.45, 19.0)).collect();
    let pumps = (meet::PUMPS[0].x + meet::PUMPS[1].x) / 2.0;
    lamps.extend([-154.0, -146.0].map(|s| lamp((pumps, shops::CANOPY, s), 0xC9AE8C, 1.5, 12.0)));
    let mut ground = ground();
    let mut mall = Shape::new();
    shops::mall(&mut mall, &mut lamps);
    let mut stands = Shape::new();
    shops::stands(&mut stands, &mut lamps);
    lamps_and_trees(&mut stands);
    let around = around();
    parked(Road::CarMeet, &mut ground);
    vec![Piece { shape: ground, lamps, afar: &[] }, mall.into(), stands.into(), around.into()]
}

fn lamp((x, y, s): (f32, f32, f32), color: Rgb, wide: f32, reach: f32) -> Lamp {
    Lamp { place: v(x, y, -s), color, wide, reach }
}

/// Asphalt with everything painted on it, and the sidewalks around it.
fn ground() -> Shape {
    let mut m = Shape::new();
    let (half, from, to) = (meet::HALF, meet::FROM, meet::TO);
    let flat = |m: &mut Shape, x: (f32, f32), s: (f32, f32), y: f32, color: Rgb| {
        m.floor(x, (-s.1, -s.0), y, color);
    };
    m.surface(Surface::Wet);
    // The way out goes through the hedge to the street.
    flat(&mut m, (-half, half), (from, to), 0.0, ASPHALT);
    flat(&mut m, (-6.5, 6.5), (from - 7.0, from), 0.0, ASPHALT);
    // Where they have mended it.
    for i in 0..26 {
        let r = |k: i32| rand(i, k);
        let (x, s) = (mix(-46.0, 46.0, r(1)), mix(from + 5.0, to - 6.0, r(2)));
        let (w, l) = (1.0 + r(3) * 5.0, 1.0 + r(4) * 7.0);
        flat(&mut m, (x, x + w), (s, s + l), 0.004, PATCH);
    }
    for i in 0..9 {
        let s = from + 12.0 + i as f32 * 17.0 + rand(i, 9) * 6.0;
        flat(&mut m, (-half, half), (s, s + 0.09), 0.005, PATCH);
    }
    // Room for cars along both sides, except where the gas station is.
    let line = 0.012;
    let spaces = |side: f32| {
        let count = ((to - 14.0 - from - 4.0) / meet::SPACE) as i32;
        (0..=count).map(move |i| from + 6.0 + i as f32 * meet::SPACE).filter(move |s| side < 0.0 || !(-168.0..-130.0).contains(s))
    };
    for side in [-1.0f32, 1.0] {
        for s in spaces(side) {
            let (a, b) = (side * (half - 7.6), side * (half - 0.5));
            flat(&mut m, (a.min(b), a.max(b)), (s - 0.06, s + 0.06), line, LINE);
        }
    }
    // Two short rows out in the open that nobody keeps to.
    for s in [-214.0, -196.0] {
        for i in 0..7 {
            for side in [-1.0, 1.0] {
                let x = side * (17.0 + i as f32 * 3.0);
                flat(&mut m, (x - 0.06, x + 0.06), (s - 5.4, s), line, LINE);
            }
        }
    }
    // The ring, and the ball in the middle of it.
    let (x, s, wide) = meet::RING;
    let p = |a: f32, r: f32| v(x + a.cos() * r, line, -s + a.sin() * r);
    for i in 0..72 {
        let (a, b) = (i as f32 / 72.0 * TAU, (i as f32 + 1.0) / 72.0 * TAU);
        m.quad(p(b, wide), p(b, wide + 0.35), p(a, wide + 0.35), p(a, wide), AMBER);
        if i % 3 != 2 {
            m.quad(p(b, wide - 0.9), p(b, wide - 0.7), p(a, wide - 0.7), p(a, wide - 0.9), LINE);
        }
    }
    let mut painted = |text: &str, x: f32, s: f32, high: f32, color: Rgb| {
        let mut it = Shape::new();
        it.surface(Surface::Wet);
        letters_in(&mut it, Face::Road, text, high, color);
        m.add(&it, stand(x, line + 0.002, s, 0.0) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, 1.7, 1.0)));
    };
    painted("SLOW DOWN", x, s - 1.5, 2.2, LINE);
    painted("OR DON'T", x, s + 4.5, 1.5, AMBER);
    painted("EXIT", -3.2, from + 7.0, 1.5, LINE);
    // Sidewalks, with a curb the color of taxis in front of the doors.
    for side in [-1.0f32, 1.0] {
        let (a, b) = (side * half, side * (half + WIDE));
        flat(&mut m, (a.min(b), a.max(b)), (from, to), HIGH, WALK);
    }
    flat(&mut m, (-half - WIDE, half + WIDE), (to, to + WIDE), HIGH, WALK);
    m.lit();
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * (half + 0.1), HIGH / 2.0, -(from + to) / 2.0), v(0.22, HIGH + 0.02, to - from), CONCRETE);
    }
    for i in 0..56 {
        let x = -half + 1.0 + i as f32 * 2.0;
        m.cube(v(x, HIGH / 2.0, -to - 0.1), v(1.98, HIGH + 0.02, 0.22), if x.abs() < 12.0 && i % 2 == 0 { AMBER } else { CONCRETE });
    }
    // A block of concrete at the end of each space.
    for side in [-1.0, 1.0] {
        for s in spaces(side).take_while(|s| *s < to - 18.0) {
            m.cube(v(side * (half - 0.9), 0.07, -(s + meet::SPACE / 2.0)), v(0.22, 0.14, 1.9), CONCRETE);
        }
    }
    m
}

/// The tall lamps with their two arms, and the trees in tubs.
fn lamps_and_trees(m: &mut Shape) {
    for it in meet::LAMPS {
        let foot = v(it.x, 0.0, -it.s);
        m.lathe(foot, &[(0.5, 0.0), (0.5, 0.85), (0.42, 0.95), (0.0, 0.95)], 12, |i| if i == 0 { AMBER } else { CONCRETE });
        m.rod(foot + Vec3::Y * 0.9, foot + Vec3::Y * it.high, 0.11, 7, STEEL);
        for side in [-1.0, 1.0] {
            let head = foot + v(side * 1.5, it.high, 0.0);
            m.rod(foot + Vec3::Y * (it.high - 0.5), head, 0.06, 5, STEEL);
            m.cube(head + v(side * 0.2, 0.05, 0.0), v(1.2, 0.18, 0.5), STEEL);
            m.glowing().cube(head + v(side * 0.2, -0.07, 0.0), v(1.0, 0.08, 0.4), 0xFFF1CE).lit();
        }
    }
    for (i, it) in meet::TUBS.into_iter().enumerate() {
        let foot = v(it.x, 0.0, -it.s);
        m.cube(foot + Vec3::Y * 0.5, v(it.half_width * 1.8, 1.0, it.half_length * 1.8), CONCRETE);
        m.cube(foot + Vec3::Y * 1.02, v(it.half_width * 1.95, 0.14, it.half_length * 1.95), CREAM);
        m.cube(foot + Vec3::Y * 1.1, v(it.half_width * 1.6, 0.06, it.half_length * 1.6), 0x5A4148);
        m.rod(foot + Vec3::Y, foot + v(0.1, 3.1, 0.0), 0.13, 7, 0x6E4F52);
        m.surface(Surface::Leaves);
        for (k, (x, y, z, r)) in [(0.0, 4.2, 0.0, 1.35), (0.85, 3.6, 0.35, 0.95), (-0.8, 3.7, -0.3, 1.0)].into_iter().enumerate() {
            m.blob(foot + v(x, y, z), v(r, r * 0.85, r), 0.22, (i * 5 + k) as i32, [0x3F7A60, 0x4E8A66, 0x356A58][k]);
        }
        m.glowing();
        for k in 0..16 {
            let a = k as f32 * 2.4;
            let up = k as f32 / 15.0;
            let out = 1.55 * (up * PI).sin().max(0.35);
            m.sphere(foot + v(a.cos() * out, 3.1 + up * 2.1, a.sin() * out), Vec3::splat(0.06), (3, 5), |_, _| WARM);
        }
        m.lit();
    }
}

/// What lamps make of a room: `light` says how bright something is that looks that way. What glows stays as it is.
fn lamplight(m: &Shape, light: impl Fn(Vec3, Vec3) -> Vec3) -> Shape {
    let mut out = Shape::new();
    for mut face in m.faces() {
        if face.colors[0][3] != 0.0 {
            let way = face.way();
            for (color, p) in face.colors.iter_mut().zip(face.at) {
                let bright = light(p, way);
                for i in 0..3 {
                    color[i] = (color[i] * bright[i]).min(1.0);
                }
                color[3] = 0.0;
            }
        }
        out.put(&face);
    }
    out
}

/// How the cars of others are painted. Cars that are what they are by their paint keep it.
fn paint(kind: CarKind, i: usize) -> Rgb {
    const PAINTS: [Rgb; 11] =
        [0xE9DFF2, 0x8E44AD, 0x7FC7B8, 0xE8963A, 0x2F7FBF, 0x9AA85A, 0xD9A92E, 0x3E9E8C, 0xE0D2B0, 0x55B06A, 0x4A4C7A];
    match kind {
        CarKind::Taxi | CarKind::IceCream | CarKind::Albatross | CarKind::Bogetta | CarKind::ShotCaller => garage::paint(kind),
        _ => PAINTS[i * 7 % PAINTS.len()],
    }
}
/// The one that can't sit still.
fn hops(kind: CarKind) -> bool {
    kind == CarKind::ShotCaller
}

/// Every car of others, and where it stands. A car looks along -z.
fn all(road: Road) -> Vec<(CarKind, Transform)> {
    let (rows, open): (&[_], &[_]) = match road {
        Road::Casino => (&sim::casino::PARKED, &sim::casino::OPEN),
        Road::DriveIn => (&sim::drive_in::PARKED, &sim::drive_in::OPEN),
        Road::Rooftop => (&sim::rooftop::PARKED, &sim::rooftop::OPEN),
        _ => (&meet::PARKED, &meet::OPEN),
    };
    let rows = rows.iter().map(|&(kind, side, s)| {
        // Noses to the middle.
        (kind, stand(side * meet::ROW, 0.0, s, if side < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 }))
    });
    let open = open.iter().map(|&(kind, x, s, way)| (kind, stand(x, 0.0, s, if way > 0.0 { 0.0 } else { PI })));
    rows.chain(open).collect()
}

fn parked(road: Road, m: &mut Shape) {
    cars(road).for_each(|car| _ = m.add(&car, Transform::IDENTITY));
}

/// Each of them where it stands, with what lies under it.
fn cars(road: Road) -> impl Iterator<Item = Shape> {
    all(road).into_iter().enumerate().map(|(i, (kind, place))| {
        let mut m = Shape::new();
        m.add(&crate::shade::shape(Kind::Own(kind)), place);
        if !hops(kind) {
            m.add(&garage::with_front_wheels(kind, paint(kind, i)), place);
        }
        m
    })
}

/// What one sees over the edges: the hedge, the street behind it and the town.
fn around() -> Shape {
    let mut m = Shape::new();
    let (half, from, to) = (meet::HALF, meet::FROM, meet::TO);
    m.floor((-420.0, 420.0), (-to - 420.0, -from + 260.0), -0.06, 0x3B4A5E);
    // The street, with a line down the middle.
    let street = -from + 14.0;
    m.floor((-420.0, 420.0), (street - 6.0, street + 6.0), -0.02, 0x4A4166);
    m.floor((-420.0, 420.0), (street - 7.6, street - 6.0), 0.02, WALK);
    m.floor((-420.0, 420.0), (street + 6.0, street + 8.0), 0.02, WALK);
    for i in 0..70 {
        let x = -416.0 + i as f32 * 12.0;
        m.floor((x, x + 5.0), (street - 0.1, street + 0.1), 0.0, AMBER);
    }
    // Hedges towards the street and along the right, on a low wall.
    let mut hedge = |a: Vec3, b: Vec3, seed: i32| {
        let (long, way) = ((b - a).length(), (b - a).normalize());
        let turn = Quat::from_rotation_arc(Vec3::X, way);
        let mut it = Shape::new();
        it.cube(v(long / 2.0, 0.28, 0.0), v(long, 0.56, 1.1), CONCRETE);
        it.surface(Surface::Leaves);
        let count = (long / 1.5) as i32;
        for i in 0..count {
            let r = |k: i32| rand(seed + i, k);
            let x = (i as f32 + 0.5) * long / count as f32;
            it.blob(v(x, 0.98, 0.0), v(1.0, 0.52 + r(1) * 0.12, 0.58), 0.16, seed + i, HEDGE[(r(2) * 2.0) as usize % 2]);
        }
        it.lit();
        m.add(&it, Transform::from_translation(a).with_rotation(turn));
    };
    hedge(v(-half, 0.0, -from), v(-6.7, 0.0, -from), 0);
    hedge(v(6.7, 0.0, -from), v(half, 0.0, -from), 100);
    hedge(v(half + WIDE + 0.6, 0.0, -from), v(half + WIDE + 0.6, 0.0, 163.0), 200);
    hedge(v(half + WIDE + 0.6, 0.0, 137.0), v(half + WIDE + 0.6, 0.0, -to), 300);
    // The bar across the way out. The machine beside it takes every card but yours.
    m.cube(v(-7.1, 0.6, -from), v(0.5, 1.2, 0.5), AMBER);
    for i in 0..13 {
        m.cube(v(-6.4 + i as f32, 1.0, -from), v(1.0, 0.16, 0.1), if i % 2 == 0 { CREAM } else { AMBER });
    }
    m.glowing().cube(v(-7.1, 0.95, -from - 0.27), v(0.3, 0.2, 0.04), CYAN).lit();
    // Palms along the street and on the right, and low houses with their lights on behind them.
    for i in 0..26 {
        let r = |k: i32| rand(i + 40, k);
        let (x, z) = if i < 16 { (-150.0 + i as f32 * 20.0 + r(1) * 5.0, street - 6.9) } else { (half + 9.0 + r(1) * 5.0, 106.0 + (i - 16) as f32 * 16.0) };
        if z > street - 8.0 && x.abs() < 8.0 {
            continue;
        }
        let mut tree = Shape::new();
        palm(&mut tree, 8.0 + r(2) * 6.0, i + 500);
        m.add(&tree, Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(r(3) * TAU)));
    }
    for i in 0..34 {
        let r = |k: i32| rand(i + 90, k);
        let (w, h, d) = (12.0 + r(1) * 10.0, 4.0 + r(2) * r(5) * 13.0, 11.0);
        // The first ones across the street, the others to the right of the lot.
        let place = if i < 20 {
            Transform::from_xyz(-190.0 + i as f32 * 20.0, 0.0, street + 11.0 + r(3) * 3.0).with_rotation(Quat::from_rotation_y(PI))
        } else {
            Transform::from_xyz(half + 30.0 + r(3) * 5.0, 0.0, 90.0 + (i - 20) as f32 * 18.0).with_rotation(Quat::from_rotation_y(-FRAC_PI_2))
        };
        let mut house = Shape::new();
        let wall = [0x6E5A8E, 0x5B5590, 0x7E5F86, 0x51628E][i as usize % 4];
        house.cube(v(0.0, h / 2.0, -d / 2.0), v(w, h, d), wall);
        house.cube(v(0.0, h + 0.2, -d / 2.0), v(w + 0.4, 0.4, d + 0.4), 0x4A4170);
        let (across, up) = ((w / 2.6) as i32, ((h - 1.0) / 2.8) as i32);
        for a in 0..across {
            for u in 0..up.max(1) {
                let lit = rand(i * 40 + a, u) < 0.42;
                let c = v((a as f32 + 0.5) / across as f32 * w - w / 2.0, 1.9 + u as f32 * 2.8, 0.03);
                if lit {
                    house.glowing();
                }
                house.cube(c, v(1.3, 1.3, 0.06), if lit { [0xFFD890, 0xF5C070, 0xBFE8E0][(a + u) as usize % 3] } else { 0x37305E }).lit();
            }
        }
        m.add(&house, place);
    }
    m
}

// ------------------------------------------------------------------- People

/// They keep to the sidewalks, where no car can get at them.
pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 9] = [Way::Any, Way::Nod, Way::Film, Way::Fan, Way::Any, Way::Call, Way::Wave, Way::Dance, Way::Nod];
    let who = |i: i32| Character::random(i as u32 * 37 + 4021);
    let edge = meet::HALF + 1.0;
    let mut left = Vec::new();
    let mut right = Vec::new();
    for i in 0..30 {
        let r = |k: i32| rand(i + 700, k);
        let side = if i % 5 < 3 { -1.0 } else { 1.0 };
        let s = meet::FROM + 8.0 + (i as f32 + r(1) * 0.8) * 4.7;
        // The shop of the gas station has no sidewalk behind it.
        if side > 0.0 && (-166.0..-134.0).contains(&s) {
            continue;
        }
        let at = stand(side * (edge + r(2) * 1.8), HIGH, s, side * FRAC_PI_2 + (r(3) - 0.5) * 0.9);
        let holds = if r(4) < 0.3 { Holds::Cup } else { Holds::Nothing };
        let way = WAYS[i as usize % WAYS.len()];
        let seat = Seat::new(who(i), at, way);
        let seat = if way == Way::Film { seat } else { seat.with(holds) };
        if side < 0.0 { left.push(seat) } else { right.push(seat) }
    }
    // In front of the mall, looking at the ring. A car looks along -z, and so do they.
    let front = (0..22).map(|i| {
        let r = |k: i32| rand(i + 800, k);
        let x = -50.0 + i as f32 * 4.6 + r(1) * 1.6;
        let at = stand(x, HIGH, meet::TO + 1.0 + r(2) * 1.6, PI + (r(3) - 0.5) * 0.8 + x * 0.008);
        Seat::new(who(i + 100), at, WAYS[(i as usize * 4 + 1) % WAYS.len()])
    });
    vec![left, right, front.collect()]
}

// --------------------------------------------------------------- What moves

#[derive(Component)]
pub struct Moves(How);

enum How {
    /// The nose goes up about the back axle, which is this far behind the middle.
    Hop { home: Transform, axle: f32 },
    /// Drives by on the street: how far over, how fast, and where in line.
    Pass { over: f32, speed: f32, phase: f32 },
    /// Turns on the spot, this fast.
    Turn { home: Transform, speed: f32 },
    /// A little taller and a little less tall.
    Breathe { home: Transform },
    /// Hangs and swings, this far to each side.
    Sway { home: Transform, wide: f32, speed: f32 },
    /// The same, to the left and right.
    Turning { home: Transform, wide: f32, speed: f32 },
    /// Along a street far below, from one end to the other.
    Drive { from: Vec3, to: Vec3, phase: f32 },
    /// There for a second and gone for a second.
    Blink { odd: bool },
    /// Lamps that run: there for less than a second, each in its turn.
    Run { turn: usize, of: usize },
    /// Across the desert behind the street, with the wind.
    Roll,
    Dance { step: fn(f32) -> rig::Pose, phase: f32 },
}

/// The car that hops, and those who pass by on the street.
fn drive_by(road: Road, commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: &Ground) {
    let mut thing = |commands: &mut Commands, shape: Shape, place: Transform, how: How| {
        commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), place, Moves(how)));
    };
    for (i, (kind, home)) in all(road).into_iter().enumerate().filter(|(_, (kind, _))| hops(*kind)) {
        thing(commands, garage::with_front_wheels(kind, paint(kind, i)), home, How::Hop { home, axle: kind.spec().half_length * 0.6 });
    }
    for i in 0..8 {
        let way = if i % 2 == 0 { 1.0 } else { -1.0 };
        let (kind, paint) = [(CarKind::Coupe, 0x5C8FB8), (CarKind::Pickup, 0xC9C2D6), (CarKind::Muscle, 0x7C8A78), (CarKind::Bus, 0xE0B074)][i % 4];
        let how = How::Pass { over: way * 3.0, speed: way * (11.0 + (i % 3) as f32), phase: i as f32 * 0.137 };
        thing(commands, garage::with_front_wheels(kind, paint), Transform::default(), how);
    }
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    drive_by(Road::CarMeet, commands, meshes, ink, &tag);
    let booth = meet::BOOTH;
    let steps: [(f32, f32, f32, fn(f32) -> rig::Pose); 6] = [
        // The one behind the records, and the ones who have come for them.
        (booth.x, 0.42, booth.s + 0.75, rig::fist_pump),
        (booth.x - 5.4, HIGH, meet::TO + 1.2, rig::sprinkler), (booth.x + 5.6, HIGH, meet::TO + 1.4, rig::fist_pump),
        (booth.x + 7.4, HIGH, meet::TO + 2.2, rig::sprinkler), (-meet::HALF - 1.6, HIGH, -200.0, rig::slow_clap),
        (-meet::HALF - 1.4, HIGH, -202.4, rig::fist_pump),
    ];
    for (i, (x, y, s, step)) in steps.into_iter().enumerate() {
        let turn = if x < -50.0 { -FRAC_PI_2 } else { PI };
        let spot = commands.spawn((tag.clone(), stand(x, y, s, turn), Visibility::default())).id();
        let person = rig::spawn(commands, meshes, ink, &Character::random(i as u32 * 97 + 613), spot, 0, None, false);
        commands.entity(person).insert(Moves(How::Dance { step, phase: i as f32 * 0.9 }));
    }
}

pub fn animate(time: Res<Time>, game: Res<Game>, mut things: Query<(&Moves, &mut Transform, Option<&mut Person>)>) {
    if game.paused || !game.world.is_meet() {
        return;
    }
    let now = time.elapsed_secs();
    for (Moves(how), mut place, person) in &mut things {
        match *how {
            How::Hop { ref home, axle } => {
                // Not all of them at once.
                let now = now + home.translation.x;
                // Four hops, each higher than the last, and then a rest.
                let t = now % 9.0 * 1.7;
                let hop = t as i32;
                let up = if hop < 4 { (t.fract() * PI).sin() * (0.05 + 0.055 * hop as f32) } else { 0.0 };
                let pivot = Transform::from_xyz(0.0, 0.3, axle);
                *place = *home * pivot * Transform::from_rotation(Quat::from_rotation_x(up)) * Transform::from_translation(-pivot.translation);
            }
            How::Pass { over, speed, phase } => {
                const FAR: f32 = 230.0;
                let x = (now * speed / (FAR * 2.0) + phase).rem_euclid(1.0) * FAR * 2.0 - FAR;
                let from = match game.world.road {
                    Road::Casino => sim::casino::FROM,
                    Road::DriveIn => sim::drive_in::FROM,
                    _ => meet::FROM,
                };
                *place = stand(x, 0.0, from - 14.0 - over, if speed > 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 });
            }
            How::Turn { ref home, speed } => *place = *home * Transform::from_rotation(Quat::from_rotation_y(now * speed)),
            How::Breathe { ref home } => {
                let (a, b) = ((now * 5.0).sin() * 0.04, (now * 8.2).sin() * 0.02);
                *place = home.with_scale(Vec3::new(1.0 - a * 0.5, 1.0 + a + b, 1.0 - a * 0.5));
            }
            How::Sway { ref home, wide, speed } => *place = *home * Transform::from_rotation(Quat::from_rotation_x((now * speed).sin() * wide)),
            How::Turning { ref home, wide, speed } => {
                let (a, b) = ((now * speed).sin() * wide, (now * speed * 2.7).sin() * wide * 0.25);
                *place = *home * Transform::from_rotation(Quat::from_rotation_y(a) * Quat::from_rotation_z(b));
            }
            How::Drive { from, to, phase } => {
                let t = (now * 0.026 + phase).fract();
                *place = Transform::from_translation(from.lerp(to, t)).looking_to(to - from, Vec3::Y);
            }
            How::Blink { odd } => place.scale = Vec3::splat(if (now as i32 % 2 == 1) == odd { 1.0 } else { 0.0 }),
            How::Run { turn, of } => place.scale = Vec3::splat(if (now * 1.6) as usize % of == turn { 1.0 } else { 0.0 }),
            How::Roll => {
                const FAR: f32 = 120.0;
                let x = (now * 2.4).rem_euclid(FAR * 2.0) - FAR;
                let hop = (now * 2.1).sin().abs() * 0.45;
                *place = stand(x, 0.45 + hop, sim::casino::FROM - 23.0 + (x * 0.11).sin() * 1.5, 0.0) * Transform::from_rotation(Quat::from_rotation_z(-x * 1.7) * Quat::from_rotation_x((x * 0.3).sin() * 0.4));
            }
            How::Dance { step, phase } => {
                if let Some(mut person) = person {
                    person.pose = step(now + phase);
                }
            }
        }
    }
}
