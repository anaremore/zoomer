//! Putt Palace: mini golf for people who won't get out of the car. Nine holes on a lawn, one behind
//! the other, with a palace at the end of it.
//!
//! `ground` makes the holes themselves out of `sim::putt`, `props` is everything that stands beside
//! them and on their walls, `park` is what lies around them, and `shows` is what moves. The numbers of a hole are never written
//! down here: whatever is placed goes by its walls, pits, roofs, movers, tee and cup.
//!
//! The round begins on a sunny day, and at the last hole it is night: see `look`.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::{
    BallEvent, Road, World,
    putt::{self, CUP_DEPTH, CUP_RADIUS, HOLES, Hole, PIT_DEPTH, WALL_HALF},
};

use crate::{
    art::{Lamp, Palette, Rgb, Shape, Surface, build_all, scatter, tone},
    courses::{CourseLook, Less, Piece},
    lettering::{blocks, letters},
    settings::Units,
};

mod bath;
mod crowd;
#[cfg(test)]
mod flat;
mod ground;
mod park;
mod props;
mod quirks;
mod shows;
mod slot;
mod tee;

pub use bath::level as tide;
pub use ground::SHORE;

pub use shows::{liven, plugin};

/// The scenery has noticed somebody, or does something worth hearing: see `audio::caddie`. Where is across and along.
#[derive(Message, Clone, Copy, Debug)]
pub struct Wonder {
    pub kind: Marvel,
    pub at: (f32, f32),
}

#[allow(dead_code)] // The slot machine is still being built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marvel {
    Coin,
    Mouse,
    Judges,
    Brows,
    Drums,
    Reels,
    Duck,
    Lances,
    Eruption,
    Rocket,
    /// The slot machine: somebody pulls its lever, the reels begin to turn, each of them stops (0 to 2), and what comes of
    /// it. It whirs from `Spin` to the last `Stop`.
    Lever,
    Spin,
    Stop(u8),
    NearMiss,
    Win,
}

impl Marvel {

    fn at(self, place: Vec3) -> Wonder {
        Wonder { kind: self, at: (place.x, -place.z) }
    }
}

/// All of the road belongs to it, and there is none.
pub const FROM: f32 = -1000.0;
pub const TO: f32 = 5000.0;

const WHITE: Rgb = 0xFFF9EA;
const CREAM: Rgb = 0xFBEBCF;
const LEMON: Rgb = 0xFFD24A;
const AQUA: Rgb = 0x2FC4BE;
const SKY_BLUE: Rgb = 0x4FA8DC;
const TANGERINE: Rgb = 0xF58B3C;
const LILAC: Rgb = 0xA48FD6;
const NAVY: Rgb = 0x2A3A66;
const TIMBER: Rgb = 0x9A6B47;
const BULB: Rgb = 0xFFE9B0;
const BRIGHT: [Rgb; 5] = [AQUA, LEMON, TANGERINE, SKY_BLUE, LILAC];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A place on the course. The road is straight and level here, so there is nothing to look up.
fn at(x: f32, y: f32, s: f32) -> Vec3 {
    Vec3::new(x, y, -s)
}

fn rand(a: i32, b: i32) -> f32 {
    scatter(a * 13 + 7, b * 7 + 31)
}

fn any<T: Copy>(from: &[T], r: f32) -> T {
    from[((r * from.len() as f32) as usize).min(from.len() - 1)]
}

/// A color between two others.
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [16, 8, 0].into_iter().map(|shift| {
        let part = |c: Rgb| (c >> shift & 0xFF) as f32;
        ((part(a) + (part(b) - part(a)) * t.clamp(0.0, 1.0)).round() as Rgb) << shift
    }).sum()
}

/// Words in the x-y plane facing +z, no wider than `most`.
fn words(m: &mut Shape, text: &str, place: Vec3, height: f32, most: f32, color: Rgb) {
    let mut it = Shape::new();
    let wide = letters(&mut it, text, height, color);
    m.add(&it, Transform::from_translation(place).with_scale(v((most / wide).min(1.0), 1.0, 1.0)));
}

/// The colors of a hole.
struct Style {
    felt: Rgb,
    /// Two for the boards of the walls, and one for their tops.
    trim: [Rgb; 2],
    cap: Rgb,
    /// Walls as high as a house.
    house: Rgb,
    /// Bricks of the step around it.
    step: [Rgb; 2],
}

/// What a hole is about. It belongs to the hole, wherever in the round that comes, and goes by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Theme {
    Plain,
    Bank,
    Mill,
    Gap,
    Tunnel,
    Volcano,
    Casino,
    Bath,
    Castle,
}

fn theme(hole: &Hole) -> Theme {
    match hole.name {
        "Bank Account" => Theme::Bank,
        "Gone with the Windmill" => Theme::Mill,
        "Mind the Gap" => Theme::Gap,
        "Tunnel Vision" => Theme::Tunnel,
        "Krakatee" => Theme::Volcano,
        "Risky Business" => Theme::Casino,
        "Down the Drain" => Theme::Bath,
        "The Nineteenth Hole" => Theme::Castle,
        _ => Theme::Plain,
    }
}

fn style(hole: &Hole) -> &'static Style {
    &STYLES[theme(hole) as usize]
}

/// In the order of `Theme`. Pink is for the ball and red for tail lights, and no felt comes near either.
const STYLES: [Style; 9] = [
    Style { felt: 0x3FA06A, trim: [TANGERINE, 0xE87A2E], cap: WHITE, house: CREAM, step: [0xF6E3C4, 0xEFD3AC] },
    Style { felt: 0x37A07A, trim: [LEMON, 0xF2BE35], cap: WHITE, house: CREAM, step: [0xC9A24A, 0xDDB95E] },
    Style { felt: 0x4C9F55, trim: [SKY_BLUE, 0x3F94C8], cap: WHITE, house: 0xF7EBD3, step: [0xC98A66, 0xBF7D5C] },
    Style { felt: 0x72B544, trim: [0xF2BE35, NAVY], cap: WHITE, house: 0x3D4F86, step: [0x5B6B9A, 0x6C7CAA] },
    Style { felt: 0x5A9E4A, trim: [LILAC, 0x927BC8], cap: WHITE, house: 0x6C5BA8, step: [0xB7A2E0, 0xA48FD6] },
    Style { felt: 0x3D8F63, trim: [0x8A5F45, 0x7A523C], cap: 0xE8C98F, house: TIMBER, step: [0x4C3B46, 0x5E4B5E] },
    Style { felt: 0x3E9A50, trim: [AQUA, 0x25ABA6], cap: WHITE, house: 0x3D4F86, step: [0x46568F, 0x394A80] },
    Style { felt: 0x5FBB95, trim: [WHITE, SKY_BLUE], cap: LEMON, house: CREAM, step: [0xDDF3EC, 0xBFE3E6] },
    Style { felt: 0x3E9C74, trim: [0x7C68BC, 0x6B57AC], cap: LEMON, house: 0xE9DDF2, step: [0xCBB6E8, 0xB9A2DC] },
];

// ---------------------------------------------------------------------- Light

/// From this hole on, counted from 0, it is evening, and the music goes with that.
pub const EVENING: usize = 5;

/// The light at each hole, counted from 0: noon, a warm afternoon, a golden evening, the blue hour, and night.
pub fn look(hole: usize) -> CourseLook {
    let hours = [(0.0, day()), (0.25, afternoon()), (0.375, evening()), (0.74, dusk()), (1.0, night())];
    let now = hole as f32 / (HOLES - 1) as f32;
    let i = hours.iter().rposition(|h| h.0 <= now).unwrap_or(0).min(hours.len() - 2);
    let ((from, a), (to, b)) = (hours[i], hours[i + 1]);
    let t = ((now - from) / (to - from)).clamp(0.0, 1.0);
    CourseLook {
        palette: between(&a.palette, &b.palette, t),
        light_from: a.light_from.lerp(b.light_from, t),
        ..a
    }
}

fn between(a: &Palette, b: &Palette, t: f32) -> Palette {
    let l = |f: fn(&Palette) -> Vec4| f(a).lerp(f(b), t);
    let all = |a: &[Vec4], b: &[Vec4], i: usize| a[i].lerp(b[i], t);
    let disc = l(|p| p.disc);
    Palette {
        haze: l(|p| p.haze),
        haze_sun: l(|p| p.haze_sun),
        light: l(|p| p.light),
        shade: l(|p| p.shade),
        deep: l(|p| p.deep),
        bounce: l(|p| p.bounce),
        leaf_shade: l(|p| p.leaf_shade),
        leaf_deep: l(|p| p.leaf_deep),
        leaf_glow: l(|p| p.leaf_glow),
        rim: l(|p| p.rim),
        shine: l(|p| p.shine),
        gloss: l(|p| p.gloss),
        foam: l(|p| p.foam),
        glitter: l(|p| p.glitter),
        bands: std::array::from_fn(|i| all(&a.bands, &b.bands, i)),
        rings: std::array::from_fn(|i| all(&a.rings, &b.rings, i)),
        cloud: l(|p| p.cloud),
        cloud_under: l(|p| p.cloud_under),
        hills: std::array::from_fn(|i| all(&a.hills, &b.hills, i)),
        land: l(|p| p.land),
        windows: l(|p| p.windows),
        wet: Vec4::ZERO,
        rain: Vec4::ZERO,
        ..Palette::sunset()
    }
    .with_sun(disc.x, disc.y, disc.z, disc.w)
}

/// The sea on the left with an island or two, and hills on the right.
const LAND: Vec4 = Vec4::new(-0.10, 0.55, 0.35, 0.0);

fn day() -> CourseLook {
    let palette = Palette {
        haze: tone(0xD6EFE6, 900.0),
        haze_sun: tone(0xF1F6DC, 0.5),
        light: Vec4::new(1.05, 1.03, 0.97, 0.0),
        shade: Vec4::new(0.44, 0.50, 0.72, 0.0),
        deep: Vec4::new(0.010, 0.018, 0.045, 0.0),
        bounce: Vec4::new(1.0, 1.2, 0.8, 0.0),
        leaf_shade: Vec4::new(0.36, 0.55, 0.58, 0.0),
        leaf_deep: Vec4::new(0.006, 0.020, 0.026, 0.0),
        leaf_glow: tone(0xB9DC57, 0.6),
        rim: tone(0xFFFFFF, 0.25),
        shine: tone(0xFFFFFF, 0.0),
        gloss: tone(0x3C97DC, 0.0),
        foam: tone(0xBFF6EC, 0.0),
        glitter: tone(0xFFFFFF, 0.3),
        bands: [tone(0xD9F2E4, 0.0), tone(0xAEE6E4, 0.06), tone(0x7BD0E2, 0.17), tone(0x52B2DC, 0.33), tone(0x3A93CE, 0.55)],
        rings: [tone(0x9ADCF0, 0.5), tone(0xDDF5EE, 0.7), tone(0xFFFDF0, 1.0)],
        cloud: tone(0xFFFFFF, 1.0),
        cloud_under: tone(0xB9D8EA, 0.035),
        hills: [tone(0xA3CFCB, 0.9), tone(0x7FB897, 0.8), tone(0x5E9F70, 0.8)],
        land: LAND,
        ..Palette::sunset()
    }
    .with_sun(0.5, 0.62, 0.9, 0.0);
    CourseLook { palette, light_from: v(5.0, 8.5, 3.4), sea: true, water: 0x2A9DB5 }
}

/// Still a blue sky, or the way to the evening would lead through gray.
fn afternoon() -> CourseLook {
    let day = day();
    let palette = Palette {
        haze: tone(0xF3EFCF, 900.0),
        haze_sun: tone(0xFFF0C0, 0.5),
        light: Vec4::new(1.10, 1.04, 0.90, 0.0),
        shade: Vec4::new(0.44, 0.47, 0.72, 0.0),
        bands: [tone(0xFFF1C9, 0.0), tone(0xCDEBDC, 0.05), tone(0x86D2E6, 0.14), tone(0x55B4E0, 0.30), tone(0x3C95D2, 0.52)],
        rings: [tone(0xA5E0EE, 0.5), tone(0xE6F6E4, 0.7), tone(0xFFF9DC, 1.0)],
        cloud_under: tone(0xF2D2B4, 0.035),
        hills: [tone(0xB4D3BE, 0.9), tone(0x8FBB8C, 0.8), tone(0x689F68, 0.8)],
        ..day.palette
    }
    .with_sun(0.46, 0.44, 1.0, 0.0);
    CourseLook { palette, light_from: v(5.8, 7.6, 3.2), ..day }
}

fn evening() -> CourseLook {
    let palette = Palette {
        haze: tone(0xF3C79A, 900.0),
        haze_sun: tone(0xFFDCA0, 0.4),
        light: Vec4::new(1.08, 0.98, 0.82, 0.0),
        shade: Vec4::new(0.46, 0.40, 0.66, 0.0),
        deep: Vec4::new(0.012, 0.008, 0.036, 0.0),
        bounce: Vec4::new(1.1, 0.8, 0.8, 0.0),
        leaf_shade: Vec4::new(0.38, 0.46, 0.60, 0.0),
        rim: tone(0xFFE2A8, 0.7),
        bands: [tone(0xFFDC9C, 0.0), tone(0xFBBE86, 0.08), tone(0xEE9B7E, 0.19), tone(0xBC7F94, 0.35), tone(0x76699F, 0.56)],
        hills: [tone(0xDDA48C, 0.9), tone(0xA9787F, 0.8), tone(0x6E5F6C, 0.8)],
        land: LAND,
        cloud_under: tone(0xD98C7A, 0.03),
        ..Palette::sunset()
    }
    .with_sun(0.42, 0.24, 1.2, 0.0);
    CourseLook { palette, light_from: v(6.5, 6.5, 2.6), sea: true, water: 0x2A9DB5 }
}

fn dusk() -> CourseLook {
    let palette = Palette {
        haze: tone(0x7F78B4, 850.0),
        haze_sun: tone(0xD8909C, 0.3),
        light: Vec4::new(0.78, 0.78, 0.95, 0.24),
        shade: Vec4::new(0.38, 0.36, 0.62, 0.0),
        deep: Vec4::new(0.010, 0.008, 0.036, 0.0),
        bounce: Vec4::new(0.9, 0.7, 1.1, 0.0),
        leaf_shade: Vec4::new(0.30, 0.38, 0.58, 0.0),
        leaf_glow: tone(0x9C84B4, 0.5),
        rim: tone(0xFFC7B4, 0.6),
        gloss: tone(0x5A4A94, 0.0),
        bands: [tone(0xF0A490, 0.0), tone(0xC9839F, 0.06), tone(0x8C6CAC, 0.15), tone(0x54549A, 0.29), tone(0x343B7C, 0.50)],
        rings: [tone(0xC9839F, 0.3), tone(0xE8A79C, 0.4), tone(0xFFE4C0, 1.0)],
        cloud: tone(0xE59AA0, 0.85),
        cloud_under: tone(0x6E5C9C, 0.02),
        hills: [tone(0x7D6CA6, 0.9), tone(0x5A5288, 0.8), tone(0x3F3E6C, 0.8)],
        land: LAND,
        ..Palette::sunset()
    }
    .with_sun(0.36, 0.16, 1.0, 0.05);
    CourseLook { palette, light_from: v(5.5, 7.0, 3.0), sea: true, water: 0x2A9DB5 }
}

fn night() -> CourseLook {
    let night = Palette::night();
    let palette = Palette {
        light: Vec4::new(0.62, 0.66, 0.92, 0.42),
        land: LAND,
        hills: [tone(0x37357A, 0.9), tone(0x2A2862, 0.8), tone(0x1E1D4A, 0.8)],
        ..night
    }
    .with_sun(0.30, 0.34, 0.9, 0.18);
    CourseLook { palette, light_from: v(4.5, 7.5, 3.4), sea: true, water: 0x2A9DB5 }
}

// ---------------------------------------------------------------------- Building

/// Where the lawn of a hole ends and that of the next begins.
fn border(i: usize) -> f32 {
    let holes = putt::holes();
    match i {
        0 => holes[0].from - 30.0,
        HOLES => holes[HOLES - 1].to + 30.0,
        _ => (holes[i - 1].to + holes[i].from) / 2.0,
    }
}

/// From afar small things are left out.
const AFAR: [(f32, Less); 2] = [(260.0, Less::Faces(0.05)), (620.0, Less::Faces(0.6))];

pub fn build() -> Vec<Piece> {
    let mut pieces: Vec<Piece> = build_all(putt::holes().iter().enumerate().map(|(i, hole)| move || {
        let mut m = Shape::new();
        let style = style(hole);
        ground::lawn(&mut m, border(i), border(i + 1), Some(hole));
        ground::felt(&mut m, hole, style, |x, s| props::felt_color(hole, x, s));
        ground::water(&mut m, hole);
        ground::walls(&mut m, hole, style);
        ground::rims(&mut m, hole, style, theme(hole));
        ground::cup(&mut m, hole);
        tee::paint(&mut m, hole, style);
        tee::along(&mut m, hole, style);
        let lamps = props::dress(&mut m, i, hole);
        // Next to each other, as pieces share their lamps with their neighbors.
        [Piece { shape: m, lamps, afar: &AFAR }, park::build(i, hole, (border(i), border(i + 1)))]
    }))
    .into_iter()
    .flatten()
    .collect();
    let mut ends = Shape::new();
    ground::lawn(&mut ends, FROM, border(0), None);
    ground::lawn(&mut ends, border(HOLES), border(HOLES) + 900.0, None);
    pieces.push(ends.into());
    let mut gate = Shape::new();
    props::entrance(&mut gate);
    pieces.push(gate.into());
    let mut palace = Shape::new();
    props::palace(&mut palace);
    pieces.push(palace.into());
    pieces
}

/// What the rules say about a hole, with speeds the way the player reads them.
pub fn hint(hole: &Hole, units: Units) -> String {
    let words: Vec<&str> = hole.hint.split(' ').collect();
    let mut said: Vec<String> = Vec::new();
    for (i, word) in words.iter().enumerate() {
        match words.get(i + 1).filter(|unit| unit.starts_with("km/h")).and_then(|_| word.parse::<f32>().ok()) {
            Some(speed) if units == Units::Standard => said.push(format!("{:.0}", speed * 0.621_37)),
            _ if units == Units::Standard => said.push(word.replace("km/h", "mph")),
            _ => said.push(word.to_string()),
        }
    }
    said.join(" ")
}

/// How high the ground is, for whatever falls off a car and whoever stands on it.
pub fn floor(x: f32, s: f32) -> f32 {
    let hole = putt::hole_at(s);
    if hole.inside(x, s) { hole.floor(x, s) } else { ground::field(x) }
}

/// How high it is where something comes to rest that is loose: that is also down in the cup and the pits.
pub fn bottom(x: f32, s: f32) -> f32 {
    let hole = putt::hole_at(s);
    if hole.pits.iter().any(|p| p.has(x, s)) {
        -PIT_DEPTH
    } else if in_cup(hole, x, s, 0.0) {
        hole.floor(hole.cup.0, hole.cup.1) - CUP_DEPTH
    } else {
        floor(x, s)
    }
}

fn in_cup(hole: &Hole, x: f32, s: f32, more: f32) -> bool {
    (x - hole.cup.0).hypot(s - hole.cup.1) < CUP_RADIUS + more
}

/// Whether tires leave marks here: only where there is dry felt to leave them on.
fn is_dry(w: &World, x: f32, s: f32) -> bool {
    let hole = putt::hole_at(s);
    let ground = floor(x, s);
    !in_cup(hole, x, s, 0.35) && !hole.pits.iter().any(|p| p.has(x, s)) && !(hole.water.is_some() && tide(w).is_some_and(|top| ground < top))
}

/// The part of the way between two places on the felt on which a tire leaves a mark, if any: up to the edge of the cup,
/// a pit or the water, and never across. With the way up there.
pub fn mark(w: &World, from: Vec3, to: Vec3) -> Option<(Vec3, Vec3, Vec3)> {
    const STEPS: usize = 12;
    let along = |k: usize| from.lerp(to, k as f32 / STEPS as f32);
    let on = |k: usize| is_dry(w, along(k).x, -along(k).z);
    // The longest piece without a gap.
    let (mut best, mut first) = ((0, 0), None);
    for k in 0..=STEPS {
        if !on(k) {
            first = None;
        } else {
            let a = *first.get_or_insert(k);
            if k - a > best.1 - best.0 {
                best = (a, k);
            }
        }
    }
    if best.0 == best.1 {
        return None;
    }
    let hole = putt::hole_at(-from.z);
    let ground = |p: Vec3| p.with_y(if hole.inside(p.x, -p.z) { ground::shown(hole, p.x, -p.z) } else { floor(p.x, -p.z) });
    let [a, b] = [along(best.0), along(best.1)].map(ground);
    let middle = (a + b) / 2.0;
    let [x, z] = [Vec3::X, Vec3::Z].map(|d| ground(middle + d * 0.15) - ground(middle - d * 0.15));
    Some((a, b, z.cross(x).normalize_or(Vec3::Y)))
}

/// Whether a car is down in the cup or in a pit.
pub fn is_down(w: &World) -> bool {
    let (x, s) = (w.car.x, w.car.s);
    let hole = putt::hole_at(s);
    let pit = hole.pits.iter().any(|p| p.has(x, s));
    w.road == Road::PuttPalace && (pit || in_cup(hole, x, s, 0.0)) && w.car.fall.y < if pit { 0.0 } else { hole.floor(x, s) } - 0.8
}

/// How a car stands on the felt: how high up, and how it is tilted before it is turned.
fn standing(kind: sim::CarKind, x: f32, s: f32, yaw: f32) -> (f32, Quat) {
    let hole = putt::hole_at(s);
    let spec = kind.spec();
    let (sin, cos) = yaw.sin_cos();
    // A car is on its way over the edge of a pit until the rules say that it fell, and stays level until then.
    let over = hole.pits.iter().any(|p| p.has(x, s));
    let edge = if over { 0.0 } else { hole.floor(x, s) };
    let y = |across: f32, ahead: f32| {
        let (x, s) = (x + across * cos + ahead * sin, s - across * sin + ahead * cos);
        if hole.pits.iter().any(|p| p.has(x, s)) { edge } else { hole.floor(x, s) }
    };
    let (w, l) = (spec.half_width * 0.85, spec.half_length * 0.62);
    let [a, b, c, d] = [y(-w, l), y(w, l), y(-w, -l), y(w, -l)];
    let pitch = ((a + b - c - d) / (4.0 * l)).atan();
    let roll = ((b + d - a - c) / (4.0 * w)).atan();
    ((a + b + c + d) / 4.0, Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll))
}

fn body(kind: sim::CarKind, car: sim::Vec3, yaw: f32) -> sim::Body {
    let mut it = sim::Car::new(kind);
    (it.x, it.s, it.yaw, it.fall.y) = (car.x, car.s, yaw, car.y);
    it.body()
}

/// The same for a car whose height the rules know: it is level in the air, and they say how it falls into a cup or a pit.
pub fn riding(kind: sim::CarKind, car: sim::Vec3, yaw: f32) -> (f32, Quat) {
    let hole = putt::hole_at(car.s);
    let it = body(kind, car, yaw);
    let by_cup = hole.takes(&it) && (car.x - hole.cup.0).hypot(car.s - hole.cup.1) < CUP_RADIUS + it.half_length;
    let sinks = car.y < -0.05 && hole.pits.iter().any(|p| p.has(car.x, car.s));
    if sinks || by_cup && car.y < hole.floor(car.x, car.s) + 0.1 {
        let (up, side) = hole.lie(&it);
        return (car.y, Quat::from_rotation_x(up) * Quat::from_rotation_z(side));
    }
    let (up, tilt) = standing(kind, car.x, car.s, yaw);
    let ground = putt::hole_at(car.s).floor(car.x, car.s);
    let on = 1.0 - ((car.y - ground).abs() / 0.7).min(1.0);
    (car.y + (up - ground) * on, Quat::IDENTITY.slerp(tilt, on))
}

/// Another player's car, `steps` later. Nobody sends how high it is, but the rules can tell.
pub fn theirs(fall: &mut sim::Fall, kind: sim::CarKind, place: sim::Vec3, yaw: f32, speed: f32, steps: u32) -> (f32, Quat) {
    let hole = putt::hole_at(place.s);
    for _ in 0..steps {
        let mut it = body(kind, sim::Vec3 { y: fall.y, ..place }, yaw);
        (it.vx, it.vs) = (yaw.sin() * speed, yaw.cos() * speed);
        hole.settle(fall, &it);
    }
    riding(kind, sim::Vec3 { y: fall.y, ..place }, yaw)
}

/// The cup of the hole that is on, if this is the putting course.
pub fn cup(world: &World) -> Option<Vec3> {
    let hole = world.putt.as_ref().filter(|_| world.road == Road::PuttPalace)?.map();
    let (x, s) = hole.cup;
    Some(at(x, hole.floor(x, s), s))
}

// ---------------------------------------------------------------------- Camera

/// Whether a camera can be there: not in a wall, a roof, a hill or anything big that `props` put
/// on the walls. Across, up and along.
pub fn is_free(p: sim::Vec3) -> bool {
    const ROOM: f32 = 0.35;
    let hole = putt::hole_at(p.s);
    if p.y < floor(p.x, p.s) + ROOM {
        return false;
    }
    let wall = |w: &putt::Wall| {
        let (dx, ds) = (w.b.0 - w.a.0, w.b.1 - w.a.1);
        let t = (((p.x - w.a.0) * dx + (p.s - w.a.1) * ds) / (dx * dx + ds * ds)).clamp(0.0, 1.0);
        let (x, s) = (w.a.0 + dx * t, w.a.1 + ds * t);
        (p.x - x).hypot(p.s - s) < WALL_HALF + ROOM && p.y < hole.floor(x, s) + w.height + ROOM
    };
    let inside = |r: &putt::Roof| {
        (r.area.x.0 - ROOM..r.area.x.1 + ROOM).contains(&p.x)
            && (r.area.s.0 - ROOM..r.area.s.1 + ROOM).contains(&p.s)
            && (r.under - ROOM..r.top + ROOM).contains(&p.y)
    };
    !hole.walls.iter().any(wall) && !hole.roofs.iter().any(inside) && !props::overhead(hole).iter().any(inside)
}

/// How far one gets from a place to another before something is in the way, 0..1.
pub fn reach(from: sim::Vec3, to: sim::Vec3) -> f32 {
    const STEPS: i32 = 36;
    let along = |t: f32| sim::Vec3 { x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t, s: from.s + (to.s - from.s) * t };
    let free = (1..=STEPS).map(|i| i as f32 / STEPS as f32).take_while(|&t| is_free(along(t)));
    free.last().unwrap_or(0.0)
}

/// Seconds at the beginning of a hole in which the camera comes down from above.
const GLANCE: f32 = 2.2;

/// What the camera behind the car remembers here.
#[derive(Default)]
pub struct View {
    /// How high the ground is for it.
    up: f32,
    /// How much of its distance from the car it has, 0..1.
    out: f32,
    /// How much of the look from above is over, and which hole that was.
    gone: f32,
    hole: usize,
    /// How much it looks into a cup or a pit that something falls into, 0..1, from which side, and at what.
    peek: f32,
    side: f32,
    /// For how long the ball has been in the cup.
    sunk: f32,
    drop: Vec3,
}

/// Where the slot machine stands that shows what a good putt has just brought.
pub fn wins(w: &World) -> Option<Transform> {
    let round = w.putt.as_ref().filter(|r| r.sunk && r.card[r.hole] < r.map().par)?;
    (theme(round.map()) == Theme::Casino).then(|| props::jackpot(round.map()))
}

/// What falls in, or will within a second: where the hole is that swallows it, at the height of its edge.
fn drops(w: &World) -> Option<Vec3> {
    let round = w.putt.as_ref()?;
    let hole = round.map();
    let (x, s) = hole.cup;
    let cup = at(x, hole.floor(x, s), s);
    if w.foot.is_none() {
        let car = w.car.body();
        if car.y < -0.3 && hole.pits.iter().any(|p| p.has(car.x, car.s)) {
            return Some(at(car.x, 0.0, car.s));
        }
        if hole.takes(&car) && (car.x - x).hypot(car.s - s) < CUP_RADIUS && car.y < cup.y - 0.15 {
            return Some(cup);
        }
    }
    if sinks(w) { Some(cup) } else { plops(w) }
}

/// Where the ball lies in a pit, or will in a moment.
fn plops(w: &World) -> Option<Vec3> {
    let round = w.putt.as_ref()?;
    let hole = round.map();
    let over = |x: f32, s: f32| hole.pits.iter().any(|p| p.has(x, s));
    let mut ball = w.ball;
    let (p, v) = (ball.pos, ball.vel);
    if p.y > -0.2 {
        if v.x.hypot(v.s) < 0.2 || !(0..=10).any(|k| over(p.x + v.x * k as f32 * 0.1, p.s + v.s * k as f32 * 0.1)) {
            return None;
        }
        let ticks = round.ticks(w.tick);
        (0..sim::TICK_RATE * 7 / 10).find(|k| hole.roll(&mut ball, Some(ticks + k), sim::DT) == BallEvent::Lost)?;
    }
    over(ball.pos.x, ball.pos.s).then(|| at(ball.pos.x, 0.0, ball.pos.s))
}

/// Whether the ball is in the cup, or will be within a second.
fn sinks(w: &World) -> bool {
    let Some(round) = w.putt.as_ref() else { return false };
    if round.sunk {
        return true;
    }
    let hole = round.map();
    let (x, s) = hole.cup;
    let mut ball = w.ball;
    if round.done || ball.vel.x.hypot(ball.vel.s) < 0.2 || (ball.pos.x - x).hypot(ball.pos.s - s) > 14.0 {
        return false;
    }
    let ticks = round.ticks(w.tick);
    (0..sim::TICK_RATE).any(|k| hole.roll(&mut ball, Some(ticks + k), sim::DT) == BallEvent::Holed)
}

impl View {
    /// The height of the ground under the car, without its bumps.
    pub fn level(&mut self, w: &World, dt: f32) -> f32 {
        if w.road != Road::PuttPalace {
            self.up = 0.0;
            return 0.0;
        }
        // Not down into a pit or the cup.
        let hole = putt::hole_at(w.car.s);
        let pit = hole.pits.iter().any(|p| p.has(w.car.x, w.car.s));
        let up = w.car.fall.y.max(if pit { 0.0 } else { hole.floor(w.car.x, w.car.s) });
        let share = if (up - self.up).abs() > 7.0 { 1.0 } else { (dt * 7.0).min(1.0) };
        self.up += (up - self.up) * share;
        self.up
    }

    /// Comes closer to the car rather than going through a wall or a roof, in at once and out at
    /// leisure. A new hole begins with a look at all of it, which is over sooner for whoever drives off.
    pub fn behind(&mut self, w: &World, (eye, aim): (Vec3, Vec3), dt: f32) -> (Vec3, Vec3) {
        let head = at(w.car.x, self.up + 1.6, w.car.s);
        let there = |p: Vec3| sim::Vec3 { x: p.x, y: p.y, s: -p.z };
        let want = reach(there(head), there(eye)).max(0.22);
        self.out = if want < self.out { want } else { self.out + (want - self.out) * (dt * 3.0).min(1.0) };
        let mut eye = head.lerp(eye, self.out);
        eye.y = eye.y.max(floor(eye.x, -eye.z) + 0.35);
        let Some(round) = &w.putt else { return (eye, aim) };
        if self.hole != round.hole {
            (self.hole, self.gone, self.peek) = (round.hole, 0.0, 0.0);
        }
        if w.phase != sim::Phase::Playing || round.hole == 0 {
            self.gone = 1.0;
        }
        let hurry = if w.car.speed.abs() > 1.5 { 4.0 } else { 1.0 };
        self.gone = (self.gone + dt * hurry / GLANCE).min(1.0);
        let t = (1.0 - self.gone) * (1.0 - self.gone) * (1.0 + 2.0 * self.gone);
        let (high, low) = over(round.map(), 0.0);
        self.look_in(w, (eye.lerp(high, t), aim.lerp(low, t)), dt)
    }

    /// Over the edge and down, while something falls in.
    fn look_in(&mut self, w: &World, (eye, aim): (Vec3, Vec3), dt: f32) -> (Vec3, Vec3) {
        let there = |p: Vec3| sim::Vec3 { x: p.x, y: p.y, s: -p.z };
        let over = |drop: Vec3, side: f32| drop + v(side.sin() * 5.6, 6.4, side.cos() * 5.6);
        let falls = drops(w);
        if let Some(drop) = falls {
            if self.peek < 0.01 {
                // From where the camera is already, or from wherever there is room.
                let way = eye - drop;
                let side = way.x.atan2(way.z);
                let room = |a: &f32| reach(there(drop + Vec3::Y * 1.2), there(over(drop, side + a)));
                let turns = [0.3, -0.3, 0.9, -0.9, 1.6, -1.6, 2.4, -2.4];
                let casino = theme(putt::hole_at(-drop.z)) == Theme::Casino;
                // Opposite the slot machine, where there is one.
                let turns = casino.then_some(-side).into_iter().chain(turns);
                self.side = side + { turns }.find(|a| room(a) > 0.99).unwrap_or(0.0);
                // It doesn't fly through walls, nor across half the hole.
                let to = over(drop, self.side);
                if eye.distance(to) > 20.0 || reach(there(eye), there(to)) < 0.99 {
                    self.peek = 1.0;
                }
            }
            self.drop = drop;
        }
        self.peek += (f32::from(falls.is_some()) - self.peek) * (dt * 5.0).min(1.0);
        if self.peek < 0.01 {
            self.peek = 0.0;
        }
        let t = self.peek * self.peek * (3.0 - 2.0 * self.peek);
        // Well done, so up to the slot machine to see what that gives.
        let machine = wins(w);
        self.sunk = machine.map_or(0.0, |_| self.sunk + dt);
        let up = ((self.sunk - 0.3) * 3.0).clamp(0.0, 1.0);
        let low = self.drop - Vec3::Y * 0.6;
        let low = machine.map_or(low, |m| low.lerp(m * v(0.0, 4.2, 2.0), up * up * (3.0 - 2.0 * up)));
        (eye.lerp(over(self.drop, self.side), t), aim.lerp(low, t))
    }
}

/// Where the lamps for the start hang: see `scene::lamp_at`, whose middle one is not in the middle.
pub fn start() -> Transform {
    let hole = &putt::holes()[0];
    let s = hole.tee.1 + 17.0;
    Transform::from_translation(at(props::edges(hole, s).1 + 3.4 - crate::scene::lamp_at(1).x, -1.5, s))
}

/// Above the tee of a hole and looking down it. Later, at `t` up to 1, further on.
pub fn over(hole: &Hole, t: f32) -> (Vec3, Vec3) {
    let (x, s) = hole.cup;
    let long = s - hole.tee.1;
    let eye = at(x * (0.15 + 0.25 * t), 15.0 + long * 0.12, hole.from - 13.0 + (long * 0.42) * t);
    let aim = at(x * (0.45 + 0.4 * t), 0.0, hole.tee.1 + long * (0.52 + 0.38 * t));
    (eye, aim)
}

/// The way round before the first hole: in from the gate over the whole park, along the first hole and down behind
/// the car. `left` goes from 1 to 0, and `last` is where the camera of the game is.
pub fn intro(left: f32, last: (Vec3, Vec3)) -> (Vec3, Vec3, f32) {
    let holes = putt::holes();
    let done = 1.0 - left.clamp(0.0, 1.0);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    if done < 0.55 {
        // Over the park, with the palace at the end of it.
        let t = done / 0.55;
        let from = holes[2].from + (holes[4].from - holes[2].from) * t;
        let eye = at(34.0 - 22.0 * t, 30.0 - 6.0 * t, from);
        return (eye, at(-4.0 + 4.0 * t, 0.0, from + 95.0), 52.0);
    }
    let t = ease((done - 0.55) / 0.45);
    let hole = &holes[0];
    let (x, s) = hole.cup;
    // From behind the flag back to the tee, never turning away from the cup and the car.
    let eye = at(x + 9.0, 11.0, s + 6.0).lerp(at(x + 5.0, 13.0, hole.from - 6.0), t.min(0.8) / 0.8);
    let aim = at(x, 1.0, s - 10.0);
    let k = ease(((t - 0.55) / 0.45).max(0.0));
    (eye.lerp(last.0, k), aim.lerp(last.1, k), 52.0)
}

/// Which hole is lit, and in what weather, to notice when that changes.
pub fn hour(world: &World) -> usize {
    world.putt.as_ref().map_or(0, |round| round.hole)
}
