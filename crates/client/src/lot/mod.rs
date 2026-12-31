//! Car Meet: the parking lot of a mall at the end of the day, when the shops are closing and the cars come out.
//!
//! `sim::meet` says where everything solid is, and everything here stands exactly there. `shops` is the mall, and `yard`
//! what stands on the lot before it. It is all around the start grid, whose cars look at the front of the mall. The road is
//! straight there, so a place on the lot is `(x, y, -s)` in the world. All names and signs are made up.

use std::{f32::consts::{FRAC_PI_2, PI, TAU}, ops::Not};

use bevy::prelude::*;
use sim::{CarKind, Kind, Road, meet};

use crate::{
    Game,
    audio::Ears,
    bass::Bass,
    art::{Ink, Lamp, Palette, Rgb, Shape, Surface, scatter, tone},
    courses::{CourseLook, Piece},
    crowd::{Holds, Seat, Way},
    epic::Groove,
    garage,
    lettering::letters_in,
    net::Session,
    people::{Character, folk, gestures, moves as made, rig::{self, Joint, Person}},
    rough::palm,
    scene::Ground,
    signs::Face,
};

pub mod casino;
mod craft;
mod fronts;
pub mod dj;
mod gas;
pub mod jobs;
pub mod shops;
mod staff;
mod stage;
mod truck;
mod wares;
#[cfg(test)]
pub use staff::LOOKS as STAFF;
mod wing;
pub mod yard;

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

/// Parts of the ground, along the lot, and how long each is.
const TILES: usize = 4;
const TILE: f32 = (meet::TO - meet::FROM) / TILES as f32;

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
        ..night.palette
    };
    CourseLook { palette, ..night }
}

/// How high the ground is drawn: a step up to the sidewalks.
pub fn floor(x: f32, s: f32) -> f32 {
    if x.abs() > meet::HALF || !(meet::FROM..meet::TO).contains(&s) { HIGH } else { 0.0 }
}

/// Everything that stands still. The cars are pieces of their own: all in one with the ground, every part of the shadows
/// would draw all of them again.
pub fn build() -> Vec<Piece> {
    let mut lamps: Vec<Lamp> = meet::LAMPS.iter().map(|l| lamp((l.x, l.high, l.s), LAMPLIGHT_DIM, 0.45, 19.0)).collect();
    let pumps = (meet::PUMPS[0].x + meet::PUMPS[1].x) / 2.0;
    lamps.extend([-154.0, -146.0].map(|s| lamp((pumps, gas::CANOPY, s), 0xC9AE8C, 1.5, 12.0)));
    let mut mall = Shape::new();
    shops::mall(&mut mall, &mut lamps);
    let mut stands = Shape::new();
    yard::stands(&mut stands, &mut lamps);
    yard::lamps_and_trees(&mut stands);
    let around = around();
    // Each part of the ground only asks the lamps that reach it.
    let mut rest = ground();
    let ground = (0..TILES).map(|i| {
        let (from, to) = (meet::FROM + i as f32 * TILE, meet::FROM + (i + 1) as f32 * TILE);
        let mut shape = Shape::new();
        rest.take(|f| i + 1 == TILES || -(f.at[0].z + f.at[1].z + f.at[2].z) / 3.0 < to).iter().for_each(|f| shape.put(f));
        let near = |l: &&Lamp| (from - l.reach - 4.0..to + l.reach + 4.0).contains(&-l.place.z);
        Piece { shape, lamps: lamps.iter().filter(near).cloned().collect(), afar: &[] }
    });
    ground.chain(parted(mall).map(Piece::from)).chain([stands.into(), around.into()]).chain(cars(Road::CarMeet).map(Piece::from)).collect()
}

/// The mall in parts, each shop and each third of the front: nobody sees all of it at once, and each part of the shadows
/// only draws what is near.
fn parted(mut mall: Shape) -> impl Iterator<Item = Shape> {
    let which = |f: &crate::art::Facet| {
        let c = (f.at[0] + f.at[1] + f.at[2]) / 3.0;
        if -c.z > meet::TO - 2.0 { ((c.x + 20.0) / 40.0).floor().clamp(-1.0, 1.0) as i32 - 2 } else { ((meet::TO - 2.0 + c.z) / wing::UNIT) as i32 }
    };
    std::iter::from_fn(move || {
        let part = which(&mall.faces().next()?);
        let mut shape = Shape::new();
        mall.take(|f| which(f) == part).iter().for_each(|f| shape.put(f));
        Some(shape)
    })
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
    let tiles = (0..TILES).map(|i| (from + i as f32 * TILE, from + (i + 1) as f32 * TILE));
    tiles.clone().for_each(|s| flat(&mut m, (-half, half), s, 0.0, ASPHALT));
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
        tiles.clone().for_each(|s| flat(&mut m, (a.min(b), a.max(b)), s, HIGH, WALK));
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
        _ => (&meet::PARKED, &meet::OPEN),
    };
    let rows = rows.iter().map(|&(kind, side, s)| {
        // Noses to the middle.
        (kind, stand(side * meet::ROW, 0.0, s, if side < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 }))
    });
    let open = open.iter().map(|&(kind, x, s, way)| (kind, stand(x, 0.0, s, if way > 0.0 { 0.0 } else { PI })));
    rows.chain(open).collect()
}

/// Each of them where it stands, with what lies under it.
fn cars(road: Road) -> impl Iterator<Item = Shape> {
    all(road).into_iter().enumerate().map(|(i, (kind, place))| {
        let mut m = Shape::new();
        m.add(&crate::shade::shape(Kind::Own(kind)), place);
        if !hops(kind) {
            m.add(&garage::empty(kind, paint(kind, i)), place);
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
    yard::edges(&mut m);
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

/// How much of a sidewalk belongs together: some who stand at the curb, and one or two who walk behind them.
const BAY: f32 = 20.0;

/// The people on a sidewalk beside the lot, from one place along it to another. Those at the curb look at the cars or talk
/// to each other. Whoever walks behind them, if there is room, stops at the other end for the cars or a window and comes back.
fn along(side: f32, (from, to): (f32, f32), room: bool, first: i32, who: impl Fn(i32) -> Character, ways: &[Way]) -> Vec<Seat> {
    let curb = meet::HALF + 1.0;
    let mut all = Vec::new();
    for n in 0..((to - from) / BAY) as i32 {
        let r = |k: i32| rand(first * 31 + n + 700, k);
        let who = |k: i32| who(first + n * 7 + k);
        let s = from + n as f32 * BAY;
        // Each on their own, as most of them come.
        let alone = |k: i32, s: f32| {
            let way = ways[(first + n * 2 + k) as usize % ways.len()];
            let seat = Seat::new(who(k), stand(side * (curb + r(k + 10) * 0.55), HIGH, s, side * FRAC_PI_2 + (r(k + 20) - 0.5) * 0.9), way);
            if way != Way::Film && r(k + 30) < 0.3 { seat.with(Holds::Cup) } else { seat }
        };
        all.push(alone(0, s + 3.0 + r(1) * 1.5));
        if n % 2 == 0 {
            let ring = (0..if r(2) < 0.6 { 3 } else { 2 }).map(|k| {
                let seat = Seat::new(who(k + 1), Transform::IDENTITY, Way::Any);
                if k == 1 { seat.with(Holds::Cup) } else { seat }
            });
            all.extend(Seat::ring(ring.collect(), stand(side * (curb + 0.25), HIGH, s + 11.0 + r(3) * 2.0, r(4) * TAU), r(5)));
        } else {
            all.push(alone(1, s + 10.0 + r(3) * 2.0));
        }
        if !room {
            continue;
        }
        let (a, b) = (s + 1.5 + r(6), s + 13.5 + r(7) * 3.0);
        // At the near end they look at the cars, and at the other one at what is behind them, if there is anything.
        let (cars, shops) = (side * FRAC_PI_2, if side < 0.0 { FRAC_PI_2 } else { FRAC_PI_2 * 0.8 });
        let lane = side * (meet::HALF + 2.62);
        let walks = |k: i32, way: Way| Seat::new(who(k), stand(lane, HIGH, a, cars), way).strolls(stand(lane, HIGH, b, shops), 6.0 + r(8) * 7.0, r(9));
        if n % 2 == 0 {
            all.push(walks(5, [Way::Film, Way::Any, Way::Call][(n / 2) as usize % 3]));
        } else {
            let friend = Seat::new(who(6), Transform::IDENTITY, Way::Any).with(Holds::Cup);
            all.extend(walks(5, Way::Any).both(friend));
        }
    }
    all
}

/// They keep to the sidewalks, where no car can get at them.
pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 9] = [Way::Any, Way::Nod, Way::Film, Way::Fan, Way::Any, Way::Call, Way::Wave, Way::Dance, Way::Nod];
    let who = |i: i32| folk::folk(i as usize);
    let left = along(-1.0, (meet::FROM + 6.0, meet::TO - 6.0), true, 0, who, &WAYS);
    // The shop of the gas station has no sidewalk behind it.
    let mut right = along(1.0, (meet::FROM + 6.0, -168.0), true, 60, who, &WAYS);
    right.extend(along(1.0, (-131.0, -103.0), true, 95, who, &WAYS));
    // In front of the mall, looking at the ring. A car looks along -z, and so do they.
    let front = (0..22).map(|i| {
        let r = |k: i32| rand(i + 800, k);
        let x = -50.0 + i as f32 * 4.6 + r(1) * 1.6;
        let at = stand(x, HIGH, meet::TO + 0.9 + r(2) * 0.6, PI + (r(3) - 0.5) * 0.8 + x * 0.008);
        // Around the stage hardly anybody can stand still.
        let near = (x - meet::BOOTH.x).abs() < 16.0;
        let seat = Seat::new(who(i + 30), at, if near { [Way::Dance, Way::Nod, Way::Dance][i as usize % 3] } else { WAYS[(i as usize * 4 + 1) % WAYS.len()] });
        // Phil and his desk need some room.
        (jobs::PHIL.0 - 3.4..jobs::PHIL.0 + 2.2).contains(&x).not().then_some(seat)
    });
    // Behind them, past the windows and the posters.
    let lane = meet::TO + 2.5;
    let strolls = [(-47.0f32, -33.0f32, true), (-29.0, -16.0, false), (34.0, 48.0, true)].into_iter().enumerate().flat_map(|(n, (a, b, two))| {
        let r = |k: i32| rand(n as i32 + 860, k);
        let walks = Seat::new(who(n as i32 + 120), stand(a, HIGH, lane, PI), Way::Any).strolls(stand(b, HIGH, lane, 0.0), 6.0 + r(1) * 6.0, r(2));
        if two { walks.both(Seat::new(who(n as i32 + 130), Transform::IDENTITY, Way::Any)).into_iter().collect() } else { vec![walks.with(Holds::Cup)] }
    });
    let front = front.flatten().chain(strolls).collect();
    vec![left, right, front].into_iter().map(|all: Vec<Seat>| all.into_iter().map(|it| it.simpler(0.008).met()).collect()).collect()
}

// --------------------------------------------------------------- What moves

/// Seconds that the DJ takes to thank somebody for a tip.
const THANKS: f32 = 2.4;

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
    /// There for a second and gone for a second.
    Blink { odd: bool },
    /// Lamps that run: there for less than a second, each in its turn.
    Run { turn: usize, of: usize },
    /// Across the desert behind the street, with the wind.
    Roll,
    /// A loudspeaker, with the bass. `grows` is by how much the middle of it swells.
    Thump { home: Transform, grows: f32 },
    /// In time with the music. Which moves depends on the song, and those with the same number have the same ones.
    /// 0 is the one behind the records.
    Dance { with: u32 },
}

/// The car that hops, and those who pass by on the street.
fn drive_by(road: Road, commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: &Ground) {
    let mut thing = |commands: &mut Commands, shape: Shape, place: Transform, how: How| {
        commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), place, Moves(how)));
    };
    for (i, (kind, home)) in all(road).into_iter().enumerate().filter(|(_, (kind, _))| hops(*kind)) {
        thing(commands, garage::empty(kind, paint(kind, i)), home, How::Hop { home, axle: kind.spec().half_length * 0.6 });
    }
    for i in 0..8 {
        let way = if i % 2 == 0 { 1.0 } else { -1.0 };
        let (kind, paint) = [(CarKind::Coupe, 0x5C8FB8), (CarKind::Pickup, 0xC9C2D6), (CarKind::Muscle, 0x7C8A78), (CarKind::Bus, 0xE0B074)][i % 4];
        let how = How::Pass { over: way * 3.0, speed: way * (11.0 + (i % 3) as f32), phase: i as f32 * 0.137 };
        thing(commands, garage::empty(kind, paint), Transform::default(), how);
    }
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    drive_by(Road::CarMeet, commands, meshes, ink, &tag);
    let booth = meet::BOOTH;
    let dancers = [
        // The one behind the records, and the ones who have come for them.
        (booth.x, stage::STAND, booth.s + 0.75, 0),
        (booth.x - 5.4, HIGH, meet::TO + 1.2, 1), (booth.x + 5.6, HIGH, meet::TO + 1.4, 2), (booth.x + 7.4, HIGH, meet::TO + 2.2, 2),
        (-meet::HALF - 1.6, HIGH, -200.0, 3), (-meet::HALF - 1.4, HIGH, -202.4, 3),
    ];
    for (i, (x, y, s, with)) in dancers.into_iter().enumerate() {
        let turn = if x < -50.0 { -FRAC_PI_2 } else { PI };
        let spot = commands.spawn((tag.clone(), stand(x, y, s, turn), Visibility::default())).id();
        // Everybody knows the DJ, who stays as they are.
        let who = if with == 0 { Character::random(613) } else { folk::folk(i + 55) };
        let person = rig::spawn(commands, ink, &who, spot, 0, None, None, true);
        commands.entity(person).insert(Moves(How::Dance { with }));
    }
    for (place, r) in stage::cones() {
        let home = stand(booth.x, 0.0, booth.s, 0.0) * place;
        for (shape, grows) in [(stage::cone(r), 0.0), (stage::cap(r), 0.45)] {
            commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), home, Moves(How::Thump { home, grows })));
        }
    }
}

/// The moves for a song, each for sixteen beats. Seconds are what they are made for, two beats in each.
fn moves(song: u32, with: u32, beat: f32) -> rig::Pose {
    type Step = fn(f32) -> rig::Pose;
    const PUMP: Step = |t| rig::fist_pump(t * 2.0 / 1.6);
    const SPRINKLER: Step = |t| rig::sprinkler(t * 2.0 * 0.8 / 5.0 / 0.45);
    const SETS: [[Step; 4]; 6] = [
        [PUMP, made::switch_up, SPRINKLER, made::quick_feet],
        [made::too_smooth, made::barbecue, made::too_smooth, made::wave_machine],
        [rig::robot, made::wave_machine, rig::robot, made::switch_up],
        [made::quick_feet, PUMP, made::quick_feet, made::too_smooth],
        [made::barbecue, SPRINKLER, made::wave_machine, PUMP],
        [made::switch_up, made::too_smooth, made::switch_up, rig::robot],
    ];
    let beat = beat.max(0.0);
    let round = |k: u32| -> rig::Pose {
        // Every other time there is work to do behind the records.
        if with == 0 && k.is_multiple_of(2) {
            return records(beat);
        }
        let k = if with == 0 { k / 2 } else { k + with };
        SETS[song as usize % SETS.len()][k as usize % 4](beat * 0.5)
    };
    let (k, into) = ((beat / 16.0) as u32, beat % 16.0);
    let now = round(k);
    if into > 15.0 { now.blend(&round(k + 1), (into - 15.0) * (into - 15.0)) } else { now }
}

/// A hand on each record, the head goes along, and one hand goes up for the last four of eight beats.
fn records(beat: f32) -> rig::Pose {
    let down = 0.5 + 0.5 * (beat * TAU).cos();
    let up = { let b = beat % 8.0; ((b - 4.0).min(8.0 - b) * 2.0).clamp(0.0, 1.0) };
    let up = up * up * (3.0 - 2.0 * up);
    let mut pose = rig::Pose::default();
    pose.crouch(0.08 + 0.16 * down);
    let scratch = 0.10 * (beat * PI).sin();
    pose.arm(-1.0, 0.55 + scratch, 0.16, 0.55);
    pose.arm(1.0, 0.55 + (2.45 + 0.25 * (1.0 - down)) * up, 0.16 + 0.1 * up, 0.55 - 0.15 * up);
    pose.turn(Joint::Torso, Quat::from_rotation_y(0.10 * (beat * PI * 0.5).sin()) * Quat::from_rotation_x(-0.10 - 0.05 * down + 0.08 * up));
    pose.turn(Joint::Head, Quat::from_rotation_x(-0.12 * down + 0.12 * up));
    pose
}

pub fn animate(
    (time, game, session): (Res<Time>, Res<Game>, Res<Session>),
    (groove, bass, ears, dj): (Res<Groove>, Res<Bass>, Res<Ears>, Res<dj::Dj>),
    mut things: Query<(&Moves, &mut Transform, Option<&mut Person>)>,
    mut rest: Local<f32>,
) {
    if game.paused || !game.world.is_meet() {
        return;
    }
    let now = time.elapsed_secs();
    // Nobody dances to a beat that nobody hears.
    let (quiet, tipped) = dj::mood(&game, &session, &dj);
    *rest = (*rest + time.delta_secs() * if quiet && !ears.beat.is_own() { 2.5 } else { -2.5 }).clamp(0.0, 1.0);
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
                    _ => meet::FROM,
                };
                *place = stand(x, 0.0, from - 14.0 - over, if speed > 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 });
            }
            How::Turn { ref home, speed } => *place = *home * Transform::from_rotation(Quat::from_rotation_y(now * speed)),
            How::Breathe { ref home } => {
                let (a, b) = ((now * 5.0).sin() * 0.04, (now * 8.2).sin() * 0.02);
                *place = home.with_scale(Vec3::new(1.0 - a * 0.5, 1.0 + a + b, 1.0 - a * 0.5));
            }
            How::Blink { odd } => place.scale = Vec3::splat(if (now as i32 % 2 == 1) == odd { 1.0 } else { 0.0 }),
            How::Run { turn, of } => place.scale = Vec3::splat(if (now * 1.6) as usize % of == turn { 1.0 } else { 0.0 }),
            How::Roll => {
                const FAR: f32 = 120.0;
                let x = (now * 2.4).rem_euclid(FAR * 2.0) - FAR;
                let hop = (now * 2.1).sin().abs() * 0.45;
                *place = stand(x, 0.45 + hop, sim::casino::FROM - 23.0 + (x * 0.11).sin() * 1.5, 0.0) * Transform::from_rotation(Quat::from_rotation_z(-x * 1.7) * Quat::from_rotation_x((x * 0.3).sin() * 0.4));
            }
            How::Thump { ref home, grows } => *place = *home * Transform::from_xyz(0.0, 0.0, 0.05 * bass.hit).with_scale(Vec3::splat(1.0 + grows * bass.hit)),
            How::Dance { with } => {
                if let Some(mut person) = person {
                    let mut pose = moves(groove.song, with, groove.beat);
                    if *rest > 0.0 {
                        pose = pose.blend(&rig::idle(now + place.translation.x), *rest);
                    }
                    if let Some((gesture, age)) = tipped.filter(|t| with == 0 && t.1 < THANKS) {
                        let share = (age * 4.0).min((THANKS - age) * 4.0).clamp(0.0, 1.0);
                        pose = pose.blend(&gestures::stand(gesture, &person.frame, age), share);
                    }
                    person.pose = pose;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nobody walks through a post, a car or somebody who stands there.
    #[test]
    fn whoever_walks_has_room() {
        let mut bad = Vec::new();
        for (road, pieces, crowd) in [(Road::CarMeet, build(), crowd()), (Road::Casino, casino::build(), casino::crowd())] {
            let all: Vec<_> = crowd.iter().flatten().collect();
            let things: Vec<Vec3> = pieces.iter().flat_map(|p| p.shape.faces()).flat_map(|f| {
                let [a, b, c] = f.at;
                [a, b, c, (a + b + c) / 3.0]
            }).filter(|p| p.y > HIGH + 0.05 && p.y < HIGH + 1.8 && p.x.abs().max(-p.z - meet::TO + meet::HALF) > meet::HALF).collect();
            for it in &all {
                let (Some(b), a) = (it.end(), it.at.translation) else { continue };
                let along = (b - a).normalize();
                // How far from the middle of their way, which goes on a little at both ends.
                let away = |p: Vec3| {
                    let t = (p - a).dot(along);
                    (t > -0.7 && t < (b - a).length() + 0.7).then(|| ((p - a) - along * t).with_y(0.0).length())
                };
                let wide = if it.is_with_somebody() { 0.68 } else { 0.32 };
                for p in things.iter().filter(|p| away(**p).is_some_and(|d| d < wide)) {
                    bad.push(format!("{road:?}: {:.1} {:.1} is on the way of {a:.1}", p.x, -p.z));
                }
                for other in all.iter().filter(|o| o.end().is_none()) {
                    if away(other.at.translation).is_some_and(|d| d < wide + 0.28) && (other.at.translation.y - a.y).abs() < 1.0 {
                        bad.push(format!("{road:?}: somebody at {:.1} is on the way of {a:.1}", other.at.translation));
                    }
                }
            }
        }
        bad.dedup();
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Cut at the height of a bumper and of a hood, whatever stands on the lots has to be solid.
    #[test]
    fn nothing_on_a_lot_can_be_driven_through() {
        let mut bad = std::collections::BTreeSet::new();
        for (road, pieces, front) in [(Road::CarMeet, build(), meet::TO), (Road::Casino, casino::build(), sim::casino::FRONT)] {
            let solids: Vec<_> = meet::solids(road).chain(meet::gates(road).iter().copied()).collect();
            for high in [0.35f32, 0.75, 1.1] {
                for f in pieces.iter().flat_map(|p| p.shape.faces()) {
                    let sides = [(0, 1), (1, 2), (2, 0)].map(|(i, k)| (f.at[i], f.at[k]));
                    for (a, b) in sides.into_iter().filter(|(a, b)| (a.y < high) != (b.y < high)) {
                        let p = a.lerp(b, (high - a.y) / (b.y - a.y));
                        let (x, s) = (p.x, -p.z);
                        let on = x.abs() < meet::HALF - 0.4 && s > meet::FROM + 1.0 && s < front - 1.0;
                        if on && !solids.iter().any(|b| (b.x - x).abs() < b.half_width + 0.15 && (b.s - s).abs() < b.half_length + 0.15) {
                            bad.insert(format!("{road:?} {:.0} {:.0}", x, s));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
