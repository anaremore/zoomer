//! The light in the casino. The sun doesn't get in, so everything in here is painted as its lamps show it, and the game
//! has nothing to work out while playing. There are two kinds of light:
//!
//! - `LAMPS` are warm and make pools with a hard edge: a corner only says how much of their light it gets, and the
//!   shader prints three tones from it, see `Surface::Lamplit`.
//! - `glows` are signs, screens and shelves. They color what is close to them.
//!
//! Whatever is added to the room only has to go through `lamplight`. For people, who are lit like everywhere else, the
//! light of the whole meet changes a little while whoever looks walks in: see `seen_from`.
//!
//! The snack bar of the drive-in is lit in the same way by lamps of its own: see `Lit`.

use std::sync::{LazyLock, atomic::{AtomicUsize, Ordering}};

use sim::{casino::{ATRIUM, BAR, BENCHES, CAGE, COFFEE, COLUMNS, CUPS, ENDS, HIGH, PIERS, POKER, PRIZE, SCREEN, SLOTS, SOFAS, TABLE, TUBS, rails}, meet::Solid};

use super::{kit::EMBER, *};
use crate::art::{Facet, build_all, linear};

const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Lamps: where, how far they reach, and how strong. They hang over what people come for, and between them it is dark.
pub const LAMPS: [(Vec3, f32, f32); 12] = [
    // Cards, poker, and the way in.
    (v3(0.0, 4.4, 89.4), 9.2, 1.75), (v3(-14.5, 3.7, 90.0), 7.6, 1.55), (v3(0.0, 6.0, 103.2), 9.0, 1.7),
    // The bar and the cage.
    (v3(-18.4, 4.4, 77.4), 6.6, 1.35), (v3(-10.4, 4.4, 77.4), 6.6, 1.35), (v3(7.0, 4.6, 76.0), 7.0, 1.4),
    // The sofas, the cart, and the sand between the machines.
    (v3(-16.4, 4.6, 102.4), 7.6, 1.8), (v3(12.2, 5.4, 91.0), 7.4, 1.6),
    (v3(20.0, 4.4, 99.0), 7.0, 1.5), (v3(20.0, 4.4, 91.0), 7.0, 1.5), (v3(20.0, 4.4, 83.0), 7.0, 1.5),
    // The sun at the end of the aisle. It needs no lamp, it is one.
    (v3(SUN.x, 4.4, SUN.z + 2.4), 6.5, 1.5),
];

/// The big sun on the slats at the back.
pub const SUN: Vec3 = v3(17.9, 3.9, -BACK + 0.26);

/// Pillars along the walls, each with a light on it: where it stands, and which way it looks.
pub const PILLARS: [(f32, f32, f32); 14] = [
    (-ROOM + 0.03, -106.4, FRAC_PI_2), (-ROOM + 0.03, -97.2, FRAC_PI_2), (-ROOM + 0.03, -94.5, FRAC_PI_2), (-ROOM + 0.03, -84.9, FRAC_PI_2), (-ROOM + 0.03, -75.4, FRAC_PI_2),
    (ROOM - 0.03, -106.4, -FRAC_PI_2), (ROOM - 0.03, -96.0, -FRAC_PI_2), (ROOM - 0.03, -86.0, -FRAC_PI_2), (ROOM - 0.03, -76.0, -FRAC_PI_2),
    (-23.2, BACK - 0.03, 0.0), (-5.3, BACK - 0.03, 0.0), (1.5, BACK - 0.03, 0.0), (12.6, BACK - 0.03, 0.0), (23.2, BACK - 0.03, 0.0),
];
/// How high those lights are.
pub const SCONCE: f32 = 3.1;

/// Something that glows in a color of its own: where, how far that is seen on other things, and how much.
struct Glow {
    at: Vec3,
    reach: f32,
    color: Vec3,
}

/// What the screens of the machines throw on the carpet, one after the other.
pub const SCREENS: [Rgb; 4] = [EMBER, AQUA, GOLD, EMBER];

static GLOWS: LazyLock<Vec<Glow>> = LazyLock::new(|| {
    let mut all = Vec::new();
    let mut glow = |x: f32, y: f32, z: f32, reach: f32, color: Rgb, much: f32| {
        let [r, g, b, _] = linear(color, 0.0);
        all.push(Glow { at: v3(x, y, z), reach, color: v3(r, g, b) * much });
    };
    // The shelves of the bar with the sign over them, and the windows of the cage.
    for x in [-20.0, -16.0, -12.0, -8.0] {
        glow(x, 2.3, 73.0, 4.0, 0xFFB24A, 1.5);
        glow(x, 4.5, 73.2, 3.6, AQUA, 1.1);
    }
    glow(5.0, 2.2, 73.2, 3.6, 0xFFB24A, 1.4);
    glow(9.0, 2.2, 73.2, 3.6, 0xFFB24A, 1.4);
    // Three machines each.
    let row = |x: f32, from: f32, to: f32, count: usize| (0..count).map(move |i| (x, mix(from, to, (i as f32 + 0.5) / count as f32), i));
    for (k, (x, z, i)) in row(22.2, 79.0, 103.0, 10).chain(row(15.0, 83.2, 98.8, 6)).chain(row(18.2, 83.2, 98.8, 6)).enumerate() {
        glow(x, 1.25, z, 2.7, SCREENS[(i + k / 10) % 4], 1.9);
    }
    // The big signs, and the lights around the cart.
    for x in [18.8, 21.8] {
        glow(x, 3.7, 89.8, 4.4, GOLD, 1.0);
    }
    glow(-23.0, 4.7, 90.0, 5.0, AQUA, 1.1);
    for x in [-8.0, 8.0] {
        glow(x, 7.0, 89.5, 6.0, GOLD, 0.9);
    }
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU;
        glow(PRIZE.x + a.cos() * 2.6, 0.4, -PRIZE.s + a.sin() * 2.6, 2.2, GOLD, 1.0);
    }
    glow(SUN.x, SUN.y, SUN.z + 0.5, 4.2, GOLD, 1.2);
    // The bricks between the sofas and the poker, on both sides.
    for x in [-1.1, 1.1] {
        for z in [-0.55, 0.55] {
            glow(SCREEN.x + x, 0.9, -SCREEN.s + z, 2.6, 0xFFB24A, 1.0);
        }
    }
    // The arches over the way in.
    for z in ARCHES {
        for x in [-6.6, 0.0, 6.6] {
            glow(x, if x == 0.0 { 5.7 } else { 4.6 }, z, 3.0, 0xFF7A48, 0.8);
        }
    }
    all
});

/// Where the arches of light over the way in are.
pub const ARCHES: [f32; 3] = [105.3, 103.0, 100.7];

/// What stands on the floor and keeps the light from it.
static STANDS: LazyLock<Vec<Solid>> = LazyLock::new(|| {
    [TABLE, POKER, BAR, CAGE, PRIZE, SCREEN, CUPS].into_iter().chain(BENCHES).chain(SLOTS).chain(ENDS).chain(PIERS).chain(COLUMNS).chain(TUBS).chain(rails()).collect()
});

/// How much lamplight falls on something at a place that faces some way, 0..1, and what glows near it.
pub type Lit = fn(Vec3, Vec3) -> (f32, Vec3);

/// How much of a lamp there gets to something at `p` that faces `way`.
pub fn falls(at: Vec3, reach: f32, p: Vec3, way: Vec3) -> f32 {
    let to = at - p;
    let far = to.length();
    if far >= reach { 0.0 } else { (0.30 + 0.70 * (to / far.max(0.01)).dot(way).max(0.0)) * (1.0 - (far / reach).powi(2)).powi(2) }
}

/// How far it is along the floor to the nearest of these.
pub fn near(all: &[Solid], p: Vec3) -> f32 {
    all.iter().map(|it| {
        let (x, z) = (((p.x - it.x).abs() - it.half_width).max(0.0), ((p.z + it.s).abs() - it.half_length).max(0.0));
        x.hypot(z)
    }).fold(f32::MAX, f32::min)
}

/// What the lamps of the casino do.
fn lit(p: Vec3, way: Vec3) -> (f32, Vec3) {
    let mut much = 0.18;
    let on = |at: Vec3, reach: f32| falls(at, reach, p, way);
    for (at, reach, strong) in LAMPS {
        // They have shades: little of it goes up.
        much += on(at, reach) * strong * if p.y > at.y + 0.4 { 0.35 } else { 1.0 };
    }
    for (x, s, turn) in PILLARS {
        much += on(v3(x + turn.sin() * 0.45, SCONCE, -s + turn.cos() * 0.45), 2.9) * 1.15;
    }
    let (wide, from, to, high) = ATRIUM;
    // Behind the edge of the high ceiling there is a line of light all around.
    if p.y > HIGH - 0.01 && p.x.abs() <= wide + 0.01 && (from - 0.01..=to + 0.01).contains(&-p.z) {
        let edge = (wide - p.x.abs()).min(-from - p.z).min(p.z + to).max(0.0);
        much += 0.95 * (1.0 - edge / 4.2).max(0.0) * if p.y > high - 0.1 { 1.0 } else { 0.8 };
    }
    // The columns are lit from a ring around their necks.
    if COLUMNS.iter().any(|c| v3(c.x, 0.0, -c.s).distance(p.with_y(0.0)) < 1.2) && p.y > NECK {
        much += 0.85 - (p.y - NECK) * 0.28;
    }
    if p.y < 0.06 {
        // On the pale rug between the sofas less of it does, or it would eat the light there.
        much -= (0.42 * (1.0 - near(&STANDS, p) / 0.75)).max(0.20 * (1.0 - near(&[SOFAS[0], SOFAS[1], COFFEE], p) / 0.45)).max(0.0);
    }
    let glow = GLOWS.iter().fold(Vec3::ZERO, |sum, it| sum + it.color * on(it.at, it.reach));
    (much + glow.max_element() * 0.15, glow)
}

/// Where the ring of light around a column is.
pub const NECK: f32 = 4.7;

/// The same shape with its edges cut where the light changes along them, as only corners know how much they get. What is
/// lit evenly stays as it is, so that a pool on the floor doesn't cost triangles everywhere else.
pub fn fine(m: &Shape) -> Shape {
    fine_in(m, lit)
}

pub fn fine_in(m: &Shape, lit: Lit) -> Shape {
    shared(m, |faces| cut_up(faces, lit))
}

/// So many faces are one piece of work. Fewer aren't worth handing to anybody else.
const SHARE: usize = 2000;

/// The same work for every face, shared out as `build_all` does it, so that it leaves the game alone while that goes on.
fn shared(m: &Shape, work: impl Fn(&[Facet]) -> Shape + Copy + Send) -> Shape {
    let faces: Vec<_> = m.faces().collect();
    if faces.len() <= SHARE {
        return work(&faces);
    }
    let mut out = Shape::new();
    for part in build_all(faces.chunks(SHARE).map(|some| move || work(some))) {
        out.add(&part, Transform::IDENTITY);
    }
    out
}

/// How far light on an edge may be from what its ends say. Finer costs triangles, and no one sees it.
const CUT_FROM: f32 = 0.2;

fn cut_up(faces: &[Facet], lit: Lit) -> Shape {
    let mut out = Shape::new();
    for &face in faces {
        let way = face.way();
        let light = |p: Vec3| {
            let (much, glow) = lit(p, way);
            v3(much.clamp(0.0, 0.95) * 1.6, glow.max_element(), glow.min_element())
        };
        // Only ever asks about the edge, so that faces that share one agree on where it is cut.
        let cut = |a: Vec3, b: Vec3| {
            let long = a.distance(b);
            long > 4.0 || long > 0.8 && {
                let (la, lb) = (light(a), light(b));
                [0.25, 0.5, 0.75].into_iter().any(|t| (light(a.lerp(b, t)) - la.lerp(lb, t)).abs().max_element() > CUT_FROM)
            }
        };
        let mut todo = vec![(face.at, face.normals)];
        while let Some((at, normals)) = todo.pop() {
            let long = |i: usize| at[i].distance_squared(at[(i + 1) % 3]);
            let longest = |of: &mut dyn Iterator<Item = usize>| of.max_by(|&a, &b| long(a).total_cmp(&long(b)));
            // A much longer one goes first, or this would end in ever thinner slivers beside it.
            let next = longest(&mut (0..3).filter(|&i| cut(at[i], at[(i + 1) % 3])))
                .and_then(|i| longest(&mut (0..3)).map(|most| if long(most) > long(i) * 2.0 { most } else { i }));
            match next {
                Some(i) => {
                    let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                    let (middle, bent) = ((at[i] + at[j]) / 2.0, (normals[i] + normals[j]).normalize_or(normals[i]));
                    todo.push(([at[i], middle, at[k]], [normals[i], bent, normals[k]]));
                    todo.push(([middle, at[j], at[k]], [bent, normals[j], normals[k]]));
                }
                None => {
                    out.put(&Facet { at, normals, ..face });
                }
            }
        }
    }
    out
}

/// What the lamps in here make of it. What glows stays as it is.
pub fn lamplight(m: &Shape) -> Shape {
    lamplight_in(m, lit)
}

pub fn lamplight_in(m: &Shape, lit: Lit) -> Shape {
    shared(m, |faces| light_up(faces, lit))
}

fn light_up(faces: &[Facet], lit: Lit) -> Shape {
    let mut out = Shape::new();
    for &(mut face) in faces {
        if face.colors[0][3] != 0.0 {
            let way = face.way();
            // So that the sides of a box can be told apart within one tone.
            let side = 0.95 + 0.09 * way.y + 0.05 * way.z.abs();
            for (color, p) in face.colors.iter_mut().zip(face.at) {
                let (much, glow) = lit(p, way);
                for i in 0..3 {
                    color[i] = (color[i] * (1.0 + glow[i]) * side + glow[i] * 0.07).min(1.0);
                }
                color[3] = Surface::Lamplit.number() + much.clamp(0.0, 0.95);
            }
        }
        out.put(&face);
    }
    out
}

/// The way from the light of the lot to that of the room has this many steps.
const STEPS: usize = 12;

/// How far in the camera is, in steps.
static EYE: AtomicUsize = AtomicUsize::new(0);

/// Whoever moves the camera says where to.
pub fn seen_from(eye: Vec3) {
    let inside = eye.x.abs() < ROOM && eye.y < super::TOP && -eye.z < BACK;
    let share = if inside { (-eye.z - FRONT + 1.5) / 5.0 } else { 0.0 };
    EYE.store((share.clamp(0.0, 1.0) * STEPS as f32) as usize, Ordering::Relaxed);
}

pub fn hour() -> usize {
    EYE.load(Ordering::Relaxed)
}

/// People are only lit by what the sun leaves over, so that is warm in here. Whatever is still seen of the lot is in the
/// last light of the day.
pub fn look(hour: usize) -> CourseLook {
    let lot = super::look();
    let day = lot.palette;
    let room = Palette {
        light: Vec4::new(1.10, 0.86, 0.66, day.light.w),
        shade: Vec4::new(0.72, 0.55, 0.50, 0.0),
        deep: Vec4::new(0.016, 0.006, 0.018, 0.0),
        bounce: Vec4::new(4.2, 3.0, 1.9, 0.0),
        ..day
    };
    CourseLook { palette: day.mix(room, hour.min(STEPS) as f32 / STEPS as f32), ..lot }
}
