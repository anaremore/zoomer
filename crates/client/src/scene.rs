//! The 3D world: a coastal highway at sunset, drawn like a printed poster.

use std::collections::{HashMap, VecDeque};

use bevy::{
    camera::visibility::NoFrustumCulling,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    light::{CascadeShadowConfigBuilder, NotShadowCaster, ShadowFilteringMethod},
    post_process::motion_blur::MotionBlur,
    prelude::*,
};
use sim::{
    BACKSTOP, BALL_RADIUS, BallEvent, COURSE_LENGTH, CarKind, HALF_ROAD, HOLE_HALF_SIZE, Kind, LANE_WIDTH,
    LANES, Mode, Phase,
};

use crate::{
    Burst, Game,
    art::{Ink, Print, Rgb, Shape, Sky, scatter},
    garage,
    input::Controls,
    settings::Settings,
    signals::Signals,
};

// The whole palette. Red is only for tail lights and hot pink only for the ball.
const ASPHALT: Rgb = 0x4A4160;
const ASPHALT_WORN: Rgb = 0x433A59;
pub const PAINT: Rgb = 0xFBEBCF;
const CONCRETE: Rgb = 0xE3C8B0;
const GRASS: Rgb = 0x9A8A3C;
const GRASS_DARK: Rgb = 0x7C7636;
const SAND: Rgb = 0xEDB878;
const SEA: Rgb = 0x1F6A78;
const PINE: Rgb = 0x2F5B4C;
const PINE_LIGHT: Rgb = 0x41735A;
const TRUNK: Rgb = 0x6B3F45;
const ROCK: Rgb = 0xB97A62;
const WALL: Rgb = 0xF7E3C6;
const ROOF: Rgb = 0xC65A3A;
pub const DARK: Rgb = 0x241D3A;
pub const GLASS: Rgb = 0x2E2A4C;
pub const CHROME: Rgb = 0xDCCDBE;
pub const TAIL: Rgb = 0xF0202A;
pub const LAMP: Rgb = 0xFFF3CF;
pub const TEAL: Rgb = 0x17A398;
pub const ACCENT: Rgb = 0xF5B82E;
pub const PINK: Rgb = 0xFF1E8C;

const CAR_PAINTS: [Rgb; 7] =
    [0xE0733C, 0xF3E3C8, 0x5C8FB8, 0x4F7F62, 0xEDB23F, 0x8C5F86, 0xA9C7C0];
const TRAILERS: [(Rgb, Rgb); 4] =
    [(0xF3E3C8, 0xE0733C), (0x5C8FB8, 0xF3E3C8), (0xEDB23F, 0x4F7F62), (0xC9D6C8, 0x8C5F86)];

const CHUNK: f32 = 100.0;
const TRAIL: usize = 16;
const SHARDS: usize = 90;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Draw;

#[derive(Component)]
pub struct PlayerCar;
#[derive(Component)]
struct FrontWheel;
#[derive(Component)]
struct Flame;
/// A lit police lamp, on the left (-1) or right (1).
#[derive(Component)]
struct Strobe(f32);
#[derive(Component)]
pub struct BallMesh;
#[derive(Component)]
pub struct BallMarker;
#[derive(Component)]
pub struct TrailDot(usize);
#[derive(Component)]
struct SkyDome;
/// Index into the traffic list.
#[derive(Component)]
struct TrafficBody(usize);

#[derive(Component, Default)]
struct Shard {
    velocity: Vec3,
    life: f32,
    span: f32,
    size: f32,
    gravity: f32,
}

#[derive(Resource)]
pub struct Look {
    ink: Handle<Ink>,
    bodies: HashMap<(Kind, u32), Handle<Mesh>>,
    pink: Handle<Mesh>,
    cream: Handle<Mesh>,
    smoke: Handle<Mesh>,
    gold: Handle<Mesh>,
    /// The color of your own ball, and your car if it isn't its usual one.
    pub ball: Rgb,
    pub paint: Option<Rgb>,
    /// Which traffic is currently spawned.
    shown: Option<(u64, usize)>,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(Color::srgb(1.0, 0.8, 0.6)))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (spawn_traffic, spawn_player, place, strobe, trail, burst, camera, aim_line).chain().in_set(Draw),
        );
}

/// Course coordinates to Bevy's, where forward is -z.
pub fn at(x: f32, y: f32, s: f32) -> Vec3 {
    Vec3::new(x, y, -s)
}

// ----------------------------------------------------------------- Models

/// Body, cabin and trim shared by every car. `cabin` is (front, back) at the
/// bottom and top of the windows.
pub fn car_mesh(size: (f32, f32, f32), paint: Rgb, low: (f32, f32), high: (f32, f32)) -> Shape {
    let (w, h, l) = size;
    let belt = h * 0.60;
    let mut m = Shape::new();
    m.block((0.28, belt * 0.62), (w, -l, l), (w, -l + 0.02, l - 0.02), paint);
    m.block((belt * 0.62, belt), (w, -l + 0.02, l - 0.02), (w * 0.93, -l + 0.16, l - 0.1), paint);
    m.block((belt, h - 0.07), (w * 0.88, low.0, low.1), (w * 0.72, high.0, high.1), GLASS);
    m.block(
        (h - 0.07, h),
        (w * 0.76, high.0 - 0.06, high.1 + 0.06),
        (w * 0.68, high.0 + 0.05, high.1 - 0.05),
        paint,
    );
    // Middle pillars.
    for side in [-1.0, 1.0] {
        let z = (low.0 + low.1) / 2.0;
        m.block_at(side * w * 0.81, (belt, h - 0.05), (0.09, z - 0.07, z + 0.07), (0.05, z - 0.06, z + 0.06), paint);
        // Dark arches make the wheels read from far away.
        for end in [-1.0, 1.0] {
            m.cube(Vec3::new(side * (w - 0.08), 0.42, end * l * 0.62), Vec3::new(0.18, 0.5, 0.86), DARK);
        }
        m.cube(Vec3::new(side * (w + 0.07), belt + 0.08, low.0 + 0.25), Vec3::new(0.16, 0.12, 0.1), paint);
    }
    m.cube(Vec3::new(0.0, 0.42, l), Vec3::new(w * 1.98, 0.15, 0.14), CHROME);
    m.cube(Vec3::new(0.0, 0.42, -l), Vec3::new(w * 1.98, 0.15, 0.14), CHROME);
    m.cube(Vec3::new(0.0, 0.62, l), Vec3::new(0.46, 0.14, 0.05), PAINT);
    m.cube(Vec3::new(0.0, 0.64, -l + 0.01), Vec3::new(w * 1.1, 0.16, 0.05), DARK);
    m.glowing();
    for side in [-1.0, 1.0] {
        m.cube(Vec3::new(side * w * 0.74, 0.68, l), Vec3::new(w * 0.42, 0.17, 0.05), TAIL);
        m.cube(Vec3::new(side * w * 0.76, 0.66, -l), Vec3::new(w * 0.3, 0.18, 0.06), LAMP);
    }
    m.lit();
    m
}

pub fn add_wheels(m: &mut Shape, x: f32, zs: &[f32], radius: f32) {
    for &z in zs {
        for side in [-1.0, 1.0] {
            m.wheel(Vec3::new(side * (x - 0.09), radius, z), radius, 0.24, CHROME);
        }
    }
}

/// `style` is any number; it picks the paint and body shape.
fn traffic_mesh(kind: Kind, style: u32) -> Mesh {
    let (w, h, l) = kind.size();
    let paint = CAR_PAINTS[style as usize % CAR_PAINTS.len()];
    match kind {
        Kind::Car => {
            let (low, high) = match style % 3 {
                // Sedan, hatchback, wagon.
                0 => ((-0.75, 1.35), (-0.2, 0.85)),
                1 => ((-0.75, 2.0), (-0.2, 1.35)),
                _ => ((-0.75, 2.05), (-0.2, 1.9)),
            };
            let mut m = car_mesh((w, h, l), paint, low, high);
            if style % 3 == 2 {
                for x in [-0.45, 0.45] {
                    m.cube(Vec3::new(x, h + 0.05, 0.85), Vec3::new(0.06, 0.06, 1.8), DARK);
                }
            }
            add_wheels(&mut m, w, &[-l * 0.62, l * 0.62], 0.33);
            m.build()
        }
        Kind::Van => {
            let mut m = Shape::new();
            m.block((0.3, 1.15), (w, -l, l), (w, -l + 0.1, l), paint);
            m.block((1.15, 1.8), (w * 0.98, -l + 0.1, l - 0.02), (w * 0.93, -l + 0.55, l - 0.05), GLASS);
            m.block((1.8, h), (w * 0.95, -l + 0.5, l), (w * 0.86, -l + 0.75, l - 0.12), PAINT);
            for side in [-1.0, 1.0] {
                for z in [-0.9, 0.5, 1.8] {
                    m.block_at(side * w * 0.94, (1.15, 1.82), (0.07, z - 0.08, z + 0.08), (0.05, z - 0.07, z + 0.07), PAINT);
                }
                for z in [-l * 0.6, l * 0.6] {
                    m.cube(Vec3::new(side * (w - 0.08), 0.45, z), Vec3::new(0.19, 0.56, 0.92), DARK);
                }
            }
            m.cube(Vec3::new(0.0, 0.42, l), Vec3::new(w * 1.95, 0.18, 0.14), CHROME);
            m.cube(Vec3::new(0.0, 0.42, -l), Vec3::new(w * 1.95, 0.18, 0.14), CHROME);
            m.cube(Vec3::new(0.0, 0.72, l), Vec3::new(0.46, 0.14, 0.05), PAINT);
            m.glowing();
            for side in [-1.0, 1.0] {
                m.cube(Vec3::new(side * w * 0.84, 0.86, l), Vec3::new(0.2, 0.42, 0.05), TAIL);
                m.cube(Vec3::new(side * w * 0.7, 0.8, -l), Vec3::new(0.28, 0.28, 0.06), LAMP);
            }
            m.lit();
            add_wheels(&mut m, w, &[-l * 0.6, l * 0.6], 0.36);
            m.build()
        }
        Kind::Truck => {
            let (body, stripe) = TRAILERS[style as usize % TRAILERS.len()];
            let mut m = Shape::new();
            // Cab.
            let cab = -l + 2.3;
            m.block((0.55, 1.75), (w * 0.96, -l, cab), (w * 0.96, -l + 0.08, cab), paint);
            m.block((1.75, 2.6), (w * 0.94, -l + 0.1, cab - 0.5), (w * 0.88, -l + 0.45, cab - 0.5), GLASS);
            m.block((2.6, 3.0), (w * 0.94, -l + 0.4, cab), (w * 0.85, -l + 0.9, cab), paint);
            m.cube(Vec3::new(0.0, 0.6, -l), Vec3::new(w * 1.96, 0.4, 0.2), CHROME);
            // Trailer, with a stripe along each side and across the doors.
            m.cube(Vec3::new(0.0, 0.85, 0.9), Vec3::new(w * 1.1, 0.35, l * 1.62), DARK);
            let (front, back) = (cab + 0.45, l);
            m.block((1.05, h), (w, front, back), (w, front, back), body);
            for side in [-1.0, 1.0] {
                m.cube(Vec3::new(side * w, 1.75, (front + back) / 2.0), Vec3::new(0.04, 0.55, back - front - 0.3), stripe);
                m.cube(Vec3::new(side * w * 0.5, h / 2.0 + 0.5, l + 0.01), Vec3::new(w * 0.92, h - 1.4, 0.04), body);
            }
            m.cube(Vec3::new(0.0, 1.75, l + 0.03), Vec3::new(w * 1.96, 0.55, 0.04), stripe);
            m.cube(Vec3::new(0.0, 0.62, l - 0.05), Vec3::new(w * 1.9, 0.16, 0.14), CHROME);
            m.glowing();
            for side in [-1.0, 1.0] {
                m.cube(Vec3::new(side * w * 0.8, 0.85, l + 0.03), Vec3::new(0.42, 0.2, 0.06), TAIL);
                m.cube(Vec3::new(side * w * 0.72, 0.95, -l), Vec3::new(0.32, 0.26, 0.06), LAMP);
            }
            m.lit();
            add_wheels(&mut m, w, &[-l + 1.2, -l + 3.4, l - 3.3, l - 2.2, l - 1.1], 0.5);
            m.build()
        }
    }
}

// ---------------------------------------------------------------- Scenery

/// 100 m of road with verges, sea and railings, centered on x = 0 and running
/// from z = 0 to z = -100. The same mesh is reused along the whole course.
fn road_chunk() -> Mesh {
    let mut m = Shape::new();
    let z = (-CHUNK, 0.0);
    m.floor((-HALF_ROAD - 0.4, HALF_ROAD + 0.4), z, 0.0, ASPHALT);
    for lane in 0..LANES {
        for side in [-0.85, 0.85] {
            let x = sim::lane_x(lane) + side;
            m.floor((x - 0.35, x + 0.35), z, 0.006, ASPHALT_WORN);
        }
    }
    let edge = LANES as f32 * LANE_WIDTH / 2.0 + 0.15;
    for side in [-1.0, 1.0] {
        m.floor((side * edge - 0.11, side * edge + 0.11), z, 0.014, PAINT);
    }
    for dash in 0..5 {
        for line in 1..LANES {
            let x = (line as f32 - LANES as f32 / 2.0) * LANE_WIDTH;
            let start = -(dash as f32 * 20.0 + 4.0);
            m.floor((x - 0.09, x + 0.09), (start - 7.0, start), 0.014, PAINT);
        }
    }
    // Low concrete walls with a rail on the sea side.
    for side in [-1.0, 1.0] {
        let x = side * (HALF_ROAD + 0.25);
        m.block_at(x, (0.0, 0.75), (0.28, -CHUNK, 0.0), (0.14, -CHUNK, 0.0), CONCRETE);
        for i in 0..5 {
            let z = -(i as f32 * 20.0 + 10.0);
            m.cube(Vec3::new(x, 0.95, z), Vec3::new(0.1, 0.4, 0.1), DARK);
            m.glowing();
            m.cube(Vec3::new(x - side * 0.02, 0.98, z + 0.06), Vec3::new(0.12, 0.14, 0.03), ACCENT);
            m.lit();
        }
    }
    let rail = -(HALF_ROAD + 0.25);
    m.cube(Vec3::new(rail, 1.12, -CHUNK / 2.0), Vec3::new(0.09, 0.09, CHUNK), CHROME);

    // Sea side: verge, beach, water.
    m.floor((-19.0, -HALF_ROAD - 0.4), z, -0.05, GRASS);
    m.quad(
        Vec3::new(-34.0, -3.2, 0.0),
        Vec3::new(-19.0, -0.05, 0.0),
        Vec3::new(-19.0, -0.05, -CHUNK),
        Vec3::new(-34.0, -3.2, -CHUNK),
        SAND,
    );
    m.floor((-37.0, -34.0), z, -3.18, PAINT);
    m.sea().floor((-1800.0, -36.0), z, -3.2, SEA).lit();
    // Land side: verge, then rolling fields in stripes.
    m.floor((HALF_ROAD + 0.4, 24.0), z, -0.05, GRASS);
    let mut from = (24.0, -0.05);
    for (i, to) in [(44.0, 1.5), (74.0, 3.0), (120.0, 9.0), (190.0, 15.0), (420.0, 24.0)]
        .into_iter()
        .enumerate()
    {
        m.quad(
            Vec3::new(from.0, from.1, 0.0),
            Vec3::new(to.0, to.1, 0.0),
            Vec3::new(to.0, to.1, -CHUNK),
            Vec3::new(from.0, from.1, -CHUNK),
            if i % 2 == 0 { GRASS_DARK } else { GRASS },
        );
        from = to;
    }
    m.build()
}

/// Height of the fields made by `road_chunk`.
fn ground(x: f32) -> f32 {
    let steps = [(24.0, -0.05), (44.0, 1.5), (74.0, 3.0), (120.0, 9.0), (190.0, 15.0), (420.0, 24.0)];
    for w in steps.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x < x1 {
            return y0 + (y1 - y0) * ((x - x0) / (x1 - x0)).max(0.0);
        }
    }
    24.0
}

/// Umbrella pine, cypress, or bush.
fn tree(m: &mut Shape, base: Vec3, size: f32, kind: usize) {
    match kind {
        0 => {
            let h = 5.5 * size;
            m.column(base - Vec3::Y, h + 1.0, (0.3 * size, 0.2 * size), 5, TRUNK);
            let c = base + Vec3::Y * h;
            m.sphere(c, Vec3::new(3.4, 1.25, 3.0) * size, (4, 7), |r, _| {
                if r < 2 { PINE } else { PINE_LIGHT }
            });
            m.sphere(
                c + Vec3::new(0.9, 0.9, 0.4) * size,
                Vec3::new(2.1, 0.95, 2.0) * size,
                (4, 6),
                |_, _| PINE_LIGHT,
            );
        }
        1 => {
            m.column(base - Vec3::Y * 0.5, 1.6 * size, (0.2, 0.2), 5, TRUNK);
            m.column(base + Vec3::Y * 0.6 * size, 2.6 * size, (0.65 * size, 0.95 * size), 6, PINE);
            m.column(base + Vec3::Y * 3.2 * size, 6.0 * size, (0.95 * size, 0.0), 6, PINE);
        }
        _ => {
            m.sphere(base, Vec3::new(1.5, 1.0, 1.4) * size, (4, 6), |r, _| {
                if r < 3 { PINE_LIGHT } else { GRASS }
            });
        }
    }
}

/// Trees, rocks and houses beside one stretch of road, all in one mesh.
fn scenery_chunk(seed: i32) -> Mesh {
    let mut m = Shape::new();
    let r = |n: i32| scatter(seed, n);
    // Regular pines near the road give a strong sense of speed.
    for i in 0..3 {
        let z = -(i as f32 * 33.0 + r(i) * 12.0);
        let x = 14.5 + r(i + 10) * 6.0;
        tree(&mut m, Vec3::new(x, -0.05, z), 1.0 + r(i + 20) * 0.5, (r(i + 30) * 1.7) as usize);
        if r(i + 40) > 0.45 {
            let x = -(13.0 + r(i + 50) * 4.0);
            tree(&mut m, Vec3::new(x, -0.05, z - 14.0), 0.8 + r(i + 60) * 0.5, 2);
        }
    }
    for i in 0..9 {
        let x = 28.0 + r(i + 100).powi(2) * 150.0;
        let z = -r(i + 120) * CHUNK;
        let kind = if r(i + 140) < 0.5 { 0 } else { 1 };
        tree(&mut m, Vec3::new(x, ground(x), z), 1.0 + r(i + 160) * 0.9, kind);
    }
    if r(200) > 0.72 {
        // Pine on the beach side, framing the sun.
        tree(&mut m, Vec3::new(-15.5, -0.05, -r(201) * 80.0), 1.35, 0);
    }
    for i in 0..3 {
        let c = Vec3::new(-36.0 - r(i + 210) * 40.0, -3.4, -r(i + 220) * CHUNK);
        let s = 0.8 + r(i + 230) * 2.4;
        m.sphere(c, Vec3::new(1.5, 1.0, 1.2) * s, (4, 6), |_, _| ROCK);
    }
    if r(300) > 0.45 {
        for i in 0..1 + (r(301) * 3.0) as i32 {
            let x = 48.0 + r(i + 310) * 60.0;
            let p = Vec3::new(x, ground(x) - 0.4, -(15.0 + r(i + 320) * 70.0));
            let (w, h, d) = (3.2 + r(i + 330) * 2.0, 4.0 + r(i + 340) * 3.0, 4.0);
            m.block_at(p.x, (p.y, p.y + h), (w, p.z - d, p.z + d), (w, p.z - d, p.z + d), WALL);
            let (lo, hi) = (p.y + h, p.y + h + 1.7);
            m.block_at(p.x, (lo, hi), (w + 0.4, p.z - d - 0.4, p.z + d + 0.4), (0.15, p.z - d - 0.4, p.z + d + 0.4), ROOF);
            for k in [-0.5, 0.5] {
                m.cube(Vec3::new(p.x - w, p.y + h * 0.6, p.z + d * k), Vec3::new(0.08, 1.2, 0.8), GLASS);
                m.cube(Vec3::new(p.x + w * k, p.y + h * 0.6, p.z + d), Vec3::new(0.8, 1.2, 0.08), GLASS);
            }
        }
    }
    m.build()
}

/// Road gantry with a plain sign showing chevrons.
fn gantry() -> Mesh {
    let mut m = Shape::new();
    let x = HALF_ROAD + 0.9;
    for side in [-1.0, 1.0] {
        m.cube(Vec3::new(side * x, 3.6, 0.0), Vec3::new(0.35, 7.2, 0.35), DARK);
    }
    m.cube(Vec3::new(0.0, 7.0, 0.0), Vec3::new(x * 2.0, 0.3, 0.3), DARK);
    m.cube(Vec3::new(0.0, 7.0, 0.3), Vec3::new(8.6, 2.2, 0.15), PINE);
    m.cube(Vec3::new(0.0, 7.0, 0.27), Vec3::new(8.9, 2.5, 0.12), PAINT);
    for i in -1..=1 {
        let c = Vec3::new(i as f32 * 2.4, 7.0, 0.39);
        let p = |dx: f32, dy: f32| c + Vec3::new(dx, dy, 0.0);
        m.quad(p(-0.7, -0.6), p(0.0, 0.1), p(0.0, 0.6), p(-0.7, -0.1), PAINT);
        m.quad(p(0.0, 0.1), p(0.7, -0.6), p(0.7, -0.1), p(0.0, 0.6), PAINT);
    }
    m.build()
}

/// Everything around the hole: the green, the cup, a flag and the backstop.
fn finish() -> Mesh {
    let mut m = Shape::new();
    let len = sim::FUNNEL_LENGTH;
    for i in 0..7 {
        let z = len * (1.0 - i as f32 / 7.0);
        let color = if i % 2 == 0 { 0x3E8F6B } else { 0x358062 };
        m.floor((-HALF_ROAD, HALF_ROAD), (z - len / 7.0, z), 0.02, color);
    }
    m.floor((-HALF_ROAD, HALF_ROAD), (-30.0, 0.0), 0.02, 0x3E8F6B);
    let h = HOLE_HALF_SIZE;
    m.floor((-h - 0.5, h + 0.5), (-h - 0.5, h + 0.5), 0.03, PAINT);
    m.glowing().floor((-h, h), (-h, h), 0.045, 0x120C22).lit();
    // Arrows leading in.
    for i in 1..5 {
        let z = i as f32 * 14.0;
        let y = 0.03;
        for side in [-1.0f32, 1.0] {
            let (a, b) = (Vec3::new(side * 3.0, y, z + 2.2), Vec3::new(0.0, y, z));
            let (c, d) = (b + Vec3::Z * 1.3, a + Vec3::Z * 1.3);
            if side < 0.0 {
                m.quad(d, c, b, a, PAINT);
            } else {
                m.quad(a, b, c, d, PAINT);
            }
        }
    }
    let back = -(BACKSTOP - COURSE_LENGTH) - 0.6;
    m.cube(Vec3::new(0.0, 7.6, back), Vec3::new(HALF_ROAD * 2.0 + 2.0, 4.2, 0.8), PAINT);
    for i in 0..6 {
        let x = (i as f32 - 2.5) * 3.2;
        m.cube(Vec3::new(x, 7.6, back + 0.42), Vec3::new(1.6, 4.2, 0.06), ACCENT);
    }
    for side in [-1.0, 1.0] {
        m.cube(Vec3::new(side * (HALF_ROAD + 0.8), 4.8, back), Vec3::new(0.7, 9.8, 0.9), DARK);
    }
    // A flag big enough to see from the tee.
    let x = HALF_ROAD + 2.4;
    m.column(Vec3::new(x, 0.0, 0.0), 46.0, (0.45, 0.25), 6, PAINT);
    m.glowing();
    let y = |v: f32| 45.5 - v;
    m.tri(Vec3::new(x, y(9.0), 0.1), Vec3::new(x + 15.0, y(4.5), 0.1), Vec3::new(x, y(0.0), 0.1), ACCENT);
    m.build()
}

/// Bright panels with a cream band, so you can see it spin. Only your own ball glows.
pub fn ball_mesh(color: Rgb, glowing: bool) -> Mesh {
    let mut m = Shape::new();
    if glowing {
        m.glowing();
    }
    let darker = |shift: u32| ((color >> shift & 0xFF) * 7 / 8) << shift;
    m.sphere(Vec3::ZERO, Vec3::splat(BALL_RADIUS), (10, 16), |r, s| match (r, s % 4) {
        (4 | 5, _) => PAINT,
        (_, 0) => darker(16) | darker(8) | darker(0),
        _ => color,
    });
    m.build()
}

pub fn arrow_mesh(color: Rgb) -> Mesh {
    let mut m = Shape::new();
    m.glowing().block((0.0, 1.0), (0.02, -0.02, 0.02), (0.6, -0.6, 0.6), color);
    m.build()
}

pub fn puff(color: Rgb, glowing: bool) -> Mesh {
    let mut m = Shape::new();
    if glowing {
        m.glowing();
    }
    m.sphere(Vec3::ZERO, Vec3::ONE, (4, 6), |_, _| color);
    m.build()
}

// ------------------------------------------------------------------ Setup

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut inks: ResMut<Assets<Ink>>,
    mut skies: ResMut<Assets<Sky>>,
    mut gizmos: ResMut<GizmoConfigStore>,
) {
    gizmos.config_mut::<DefaultGizmoConfigGroup>().0.line.width = 7.0;
    let ink = inks.add(Ink {});
    let mut spawn = |mesh: Handle<Mesh>, at: Vec3| {
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(ink.clone()), Transform::from_translation(at))).id()
    };

    let road = meshes.add(road_chunk());
    let sign = meshes.add(gantry());
    // A handful of scenery variations, shuffled along the road.
    let scenery: Vec<_> = (0..12).map(|i| meshes.add(scenery_chunk(i))).collect();
    let (first, last) = (-10, (COURSE_LENGTH / CHUNK) as i32 + 16);
    for i in first..last {
        let start = at(0.0, 0.0, i as f32 * CHUNK);
        spawn(road.clone(), start);
        spawn(scenery[(scatter(i, 77) * 12.0) as usize % 12].clone(), start);
        if i.rem_euclid(6) == 3 && (i as f32 * CHUNK - COURSE_LENGTH).abs() > 150.0 {
            spawn(sign.clone(), start);
        }
    }
    spawn(meshes.add(finish()), at(0.0, 0.0, COURSE_LENGTH));

    let pink = meshes.add(puff(PINK, true));
    let cream = meshes.add(puff(PAINT, true));
    let smoke = meshes.add(puff(0xD9B7A6, false));
    let gold = meshes.add(puff(ACCENT, true));

    commands.spawn((
        Mesh3d(meshes.add(ball_mesh(PINK, true))),
        MeshMaterial3d(ink.clone()),
        Transform::default(),
        BallMesh,
    ));
    // Hovers over the ball so it can be found behind traffic.
    commands.spawn((
        Mesh3d(meshes.add(arrow_mesh(PINK))),
        MeshMaterial3d(ink.clone()),
        Transform::default(),
        NotShadowCaster,
        BallMarker,
    ));
    for i in 0..TRAIL {
        commands.spawn((
            Mesh3d(pink.clone()),
            MeshMaterial3d(ink.clone()),
            Transform::from_scale(Vec3::ZERO),
            NotShadowCaster,
            TrailDot(i),
        ));
    }
    for _ in 0..SHARDS {
        commands.spawn((
            Mesh3d(cream.clone()),
            MeshMaterial3d(ink.clone()),
            Transform::from_scale(Vec3::ZERO),
            NotShadowCaster,
            Shard::default(),
        ));
    }

    commands.spawn((
        DirectionalLight { shadow_maps_enabled: true, ..default() },
        CascadeShadowConfigBuilder {
            first_cascade_far_bound: 25.0,
            maximum_distance: 260.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-7.0, 5.5, 2.2).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(2800.0).mesh().uv(48, 24))),
        MeshMaterial3d(skies.add(Sky {})),
        Transform::default(),
        NotShadowCaster,
        NoFrustumCulling,
        SkyDome,
    ));
    commands.spawn((
        Camera3d::default(),
        // The palette is already final, so nothing should remap it.
        Tonemapping::None,
        DebandDither::Disabled,
        ShadowFilteringMethod::Hardware2x2,
        MotionBlur { shutter_angle: 0.7, samples: 6 },
        Print::default(),
        Projection::Perspective(PerspectiveProjection { far: 4000.0, ..default() }),
        Transform::default(),
    ));

    let mut bodies = HashMap::new();
    for kind in [Kind::Car, Kind::Van, Kind::Truck] {
        for style in 0..STYLES {
            bodies.insert((kind, style), meshes.add(traffic_mesh(kind, style)));
        }
    }
    commands.insert_resource(Look { ink, bodies, pink, cream, smoke, gold, ball: PINK, paint: None, shown: None });
}

/// Every mix of 7 paints and 3 body shapes.
const STYLES: u32 = 21;

fn spawn_traffic(
    mut commands: Commands,
    game: Res<Game>,
    mut look: ResMut<Look>,
    old: Query<Entity, With<TrafficBody>>,
) {
    let key = (game.seed, game.density);
    if look.shown == Some(key) {
        return;
    }
    look.shown = Some(key);
    for e in &old {
        commands.entity(e).despawn();
    }
    for (i, v) in game.world.traffic.vehicles.iter().enumerate() {
        commands.spawn((
            TrafficBody(i),
            Mesh3d(look.bodies[&(v.kind, v.color % STYLES)].clone()),
            MeshMaterial3d(look.ink.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

/// Rebuilds the player's car when they switch to another one.
fn spawn_player(
    mut commands: Commands,
    game: Res<Game>,
    look: Res<Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<PlayerCar>>,
    mut shown: Local<Option<(CarKind, Option<Rgb>)>>,
) {
    let kind = game.world.car.kind;
    if *shown == Some((kind, look.paint)) {
        return;
    }
    *shown = Some((kind, look.paint));
    for e in &old {
        commands.entity(e).despawn();
    }
    let fit = garage::fit(kind);
    let (x, z, radius) = fit.front;
    let mut wheel = Shape::new();
    wheel.wheel(Vec3::ZERO, radius, 0.26, CHROME);
    let wheel = meshes.add(wheel.build());
    let mut flame = Shape::new();
    flame.glowing().block((-0.12, 0.12), (0.12, 0.0, 0.5), (0.12, 0.0, 0.5), LAMP);
    flame.block((-0.07, 0.07), (0.07, 0.4, 1.3), (0.07, 0.4, 1.3), ACCENT);
    let flame = meshes.add(flame.build());
    commands
        .spawn((
            PlayerCar,
            Mesh3d(meshes.add(garage::body(kind, look.paint.unwrap_or(garage::paint(kind))).build())),
            MeshMaterial3d(look.ink.clone()),
            Transform::default(),
        ))
        .with_children(|car| {
            for side in [-1.0, 1.0] {
                if kind == CarKind::Police {
                    let color = if side > 0.0 { 0x4C8DFF } else { 0xFF3B46 };
                    let mut lamp = Shape::new();
                    lamp.glowing().cube(Vec3::ZERO, Vec3::new(0.6, 0.2, 0.3), color);
                    let (middle, apart) = garage::SIREN;
                    car.spawn((
                        Mesh3d(meshes.add(lamp.build())),
                        MeshMaterial3d(look.ink.clone()),
                        Transform::from_translation(middle + Vec3::X * side * apart)
                            .with_scale(Vec3::ZERO),
                        NotShadowCaster,
                        Strobe(side),
                    ));
                }
                car.spawn((
                    Mesh3d(wheel.clone()),
                    MeshMaterial3d(look.ink.clone()),
                    Transform::from_xyz(side * x, radius, z),
                    FrontWheel,
                ));
                car.spawn((
                    Mesh3d(flame.clone()),
                    MeshMaterial3d(look.ink.clone()),
                    Transform::from_translation(fit.exhaust * Vec3::new(side, 1.0, 1.0)),
                    NotShadowCaster,
                    Flame,
                ));
            }
        });
}

// ---------------------------------------------------------------- Movement

type Only<T> = (With<T>, Without<TrafficBody>);

fn place(
    game: Res<Game>,
    controls: Res<Controls>,
    mut car: Single<
        (&mut Transform, &mut Visibility),
        (Only<PlayerCar>, Without<BallMesh>, Without<BallMarker>, Without<FrontWheel>, Without<Flame>),
    >,
    mut ball: Single<&mut Transform, (Only<BallMesh>, Without<BallMarker>)>,
    mut marker: Single<&mut Transform, (Only<BallMarker>, Without<BallMesh>)>,
    mut wheels: Query<
        &mut Transform,
        (Only<FrontWheel>, Without<BallMesh>, Without<BallMarker>, Without<Flame>),
    >,
    mut flames: Query<&mut Transform, (Only<Flame>, Without<BallMesh>, Without<BallMarker>)>,
    mut traffic: Query<(&TrafficBody, &mut Transform, &mut Visibility)>,
) {
    let w = &game.world;
    let (transform, visible) = &mut *car;
    transform.translation = at(w.car.x, 0.0, w.car.s);
    transform.rotation = if w.crashed > 0.0 {
        // Skids partly sideways and stops, instead of spinning round.
        let t = 1.0 - w.crashed / sim::CRASH_SECONDS;
        Quat::from_rotation_y(1.1 * (1.0 - (1.0 - t).powi(3)))
    } else {
        Quat::from_rotation_y(-w.car.yaw * 1.5) * Quat::from_rotation_z(w.car.slip * 0.03)
    };
    let blink = w.phase == Phase::Playing && w.invulnerable > 0.3 && w.clock > 5.0;
    **visible = if blink && (w.time * 12.0) as i32 % 2 == 0 {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    let steer = if game.bot { w.car.yaw * 3.0 } else { controls.drive.steer * 0.4 };
    for mut wheel in &mut wheels {
        wheel.rotation = Quat::from_rotation_y(-steer);
    }
    for mut flame in &mut flames {
        let flicker = 0.8 + 0.5 * (w.time * 90.0).sin().abs();
        flame.scale = if w.car.boosting { Vec3::new(1.0, 1.0, flicker) } else { Vec3::ZERO };
    }

    let spin = Quat::from_rotation_x(-w.ball.vel.s * 0.012);
    ball.translation = at(w.ball.pos.x, w.ball.pos.y, w.ball.pos.s);
    ball.rotation = (spin * ball.rotation).normalize();
    // The marker grows with distance so it stays readable, and hides up close.
    let gap = w.ball.pos.s - w.car.s;
    let size = if gap < 25.0 { 0.0 } else { 0.5 + gap * 0.014 };
    let bob = (w.time * 5.0).sin() * 0.15 * size;
    marker.translation = ball.translation + Vec3::Y * (1.4 + size * 0.5 + bob);
    marker.scale = Vec3::splat(size);
    // Races have no ball.
    ball.scale = Vec3::splat(if w.mode == Mode::Golf { 1.0 } else { 0.0 });
    if w.mode == Mode::Race {
        marker.scale = Vec3::ZERO;
    }
    marker.rotation = Quat::from_rotation_y(w.time * 2.0);

    for (body, mut t, mut v) in &mut traffic {
        let pose = w.vehicle_pose(body.0);
        let near = pose.is_some_and(|(p, _)| (-80.0..1500.0).contains(&(p.s - w.car.s)));
        v.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
        if let (true, Some((p, turn))) = (near, pose) {
            t.translation = at(p.x, p.y, p.s);
            // Knocked vehicles spin and tip over as they go.
            t.rotation = Quat::from_rotation_y(turn) * Quat::from_rotation_z(turn * 0.6);
        }
    }
}

/// Two quick flashes on one side, then the other. Gentler with effects turned down.
fn strobe(
    game: Res<Game>,
    settings: Res<Settings>,
    signals: Res<Signals>,
    mut lamps: Query<(&Strobe, &mut Transform)>,
) {
    let rate = if settings.effects.strength() < 1.0 { 0.6 } else { 1.4 };
    let beat = (game.world.time * rate).fract() * 2.0;
    for (lamp, mut t) in &mut lamps {
        let mine = (beat < 1.0) == (lamp.0 < 0.0);
        let on = mine && !(0.4..0.55).contains(&beat.fract());
        t.scale = Vec3::splat(f32::from(signals.siren && on));
    }
}

fn trail(
    game: Res<Game>,
    mut history: Local<VecDeque<Vec3>>,
    mut last: Local<f32>,
    mut dots: Query<(&TrailDot, &mut Transform)>,
) {
    let w = &game.world;
    let here = at(w.ball.pos.x, w.ball.pos.y, w.ball.pos.s);
    // A restart or a dropped ball breaks the trail.
    if w.time < *last || history.front().is_some_and(|p| p.distance(here) > 60.0) {
        history.clear();
        *last = 0.0;
    }
    if w.time - *last > 0.022 {
        *last = w.time;
        history.push_front(here);
        history.truncate(TRAIL + 2);
    }
    let speed = (w.ball.vel.s / 60.0).clamp(0.0, 1.0);
    for (dot, mut t) in &mut dots {
        let fade = 1.0 - dot.0 as f32 / TRAIL as f32;
        match history.get(dot.0 + 2) {
            Some(&p) if speed > 0.25 => {
                t.translation = p;
                t.scale = Vec3::splat(BALL_RADIUS * 0.62 * fade * speed);
            }
            _ => t.scale = Vec3::ZERO,
        }
    }
}

fn burst(
    time: Res<Time<Real>>,
    look: Res<Look>,
    mut game: ResMut<Game>,
    mut shards: Query<(&mut Shard, &mut Transform, &mut Mesh3d)>,
    mut count: Local<i32>,
) {
    let dt = time.delta_secs().min(0.05);
    let w = &game.world;
    let ball = at(w.ball.pos.x, w.ball.pos.y, w.ball.pos.s);
    let car = at(w.car.x, 0.7, w.car.s);
    let mut jobs = Vec::new();
    for b in &game.bursts {
        // Where, how many, mesh, size, spread, drift, seconds, gravity.
        let ahead = Vec3::new(0.0, 6.0, -w.car.speed * 1.05);
        jobs.push(match b {
            Burst::BallHit(v) => (ball, 10 + (v / 5.0) as usize, &look.cream, 0.22, 13.0, ahead, 0.45, 18.0),
            Burst::BallTraffic => (ball, 12, &look.pink, 0.2, 10.0, Vec3::new(0.0, 5.0, -30.0), 0.5, 18.0),
            Burst::Crash => (car, 24, &look.smoke, 0.9, 8.0, Vec3::new(0.0, 5.0, -8.0), 0.9, 2.0),
            Burst::Bump => (car, 8, &look.gold, 0.12, 9.0, ahead, 0.35, 20.0),
            Burst::Holed => (at(0.0, 1.0, COURSE_LENGTH), 60, &look.gold, 0.35, 14.0, Vec3::Y * 22.0, 2.2, 16.0),
        });
    }
    let mut free = shards.iter_mut().filter(|(s, ..)| s.life <= 0.0);
    for (origin, n, mesh, size, spread, drift, span, gravity) in jobs {
        for _ in 0..n {
            let Some((mut shard, mut t, mut m)) = free.next() else { break };
            *count = count.wrapping_add(1);
            let r = |k: i32| scatter(*count, k) * 2.0 - 1.0;
            shard.velocity = drift + Vec3::new(r(1), r(2), r(3)) * spread;
            shard.span = span * (0.7 + 0.3 * r(4).abs());
            shard.life = shard.span;
            shard.size = size * (0.6 + 0.6 * r(5).abs());
            shard.gravity = gravity;
            t.translation = origin;
            m.0 = mesh.clone();
        }
    }
    drop(free);
    game.bursts.clear();
    for (mut shard, mut t, _) in &mut shards {
        if shard.life <= 0.0 {
            continue;
        }
        shard.life -= dt;
        let gravity = shard.gravity;
        shard.velocity.y -= gravity * dt;
        t.translation += shard.velocity * dt;
        let left = (shard.life / shard.span).clamp(0.0, 1.0);
        t.scale = Vec3::splat(shard.size * left.sqrt());
        if t.translation.y < 0.05 {
            t.translation.y = 0.05;
            shard.velocity.y = shard.velocity.y.abs() * 0.4;
        }
    }
}

fn camera(
    game: Res<Game>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    mut camera: Single<
        (&mut Transform, &mut Projection, &mut MotionBlur, &mut Print),
        (With<Camera3d>, Without<SkyDome>),
    >,
    mut sky: Single<&mut Transform, With<SkyDome>>,
    mut smooth: Local<(f32, f32)>,
) {
    let car = &game.world.car;
    let dt = time.delta_secs().min(0.05);
    let (x, fov) = &mut *smooth;
    // Follow smoothly, but jump when a respawn changes lanes.
    let step = if (car.x - *x).abs() > 3.0 { 1.0 } else { (dt * 9.0).min(1.0) };
    *x += (car.x - *x) * step;
    let effects = settings.effects.strength();
    let want = 54.0
        + settings.fov_offset
        + (car.speed * 0.30 + if car.boosting { 9.0 } else { 0.0 }) * effects.max(0.4);
    if *fov == 0.0 {
        *fov = want;
    }
    *fov += (want - *fov) * (dt * 4.0).min(1.0);

    let t = time.elapsed_secs();
    let shake = (game.shake * 0.18 + (car.speed / 95.0).powi(3) * 0.02) * effects;
    let jitter = Vec3::new((t * 71.0).sin(), (t * 93.0).cos(), 0.0) * shake;
    let (transform, projection, blur, print) = &mut *camera;
    // Bigger cars need a higher, longer view to see the ball past the roof.
    let (height, back) = garage::fit(car.kind).camera;
    let target = 1.45 + (height - 2.25) * 0.35;
    **transform = Transform::from_translation(at(*x * 0.92, height, car.s - back) + jitter)
        .looking_at(at(*x * 0.96, target, car.s + 14.0) + jitter * 0.5, Vec3::Y)
        * Transform::from_rotation(Quat::from_rotation_z(-car.yaw * 0.25 * effects));
    sky.translation = transform.translation;
    if let Projection::Perspective(p) = &mut **projection {
        p.fov = fov.to_radians().min(1.6);
    }
    blur.shutter_angle = 0.7 * effects;
    let rush = ((car.speed - 42.0) / 45.0).clamp(0.0, 1.0) + if car.boosting { 0.4 } else { 0.0 };
    let flash = ((game.shake - 0.6) * 1.5).clamp(0.0, 1.0) * effects;
    print.settings = Vec4::new(rush, t % 100.0, flash, effects);
}

/// Shows where the ball will go if you hit it as you are driving now.
fn aim_line(game: Res<Game>, look: Res<Look>, controls: Res<Controls>, mut gizmos: Gizmos) {
    let w = &game.world;
    let to_ball = w.ball.pos.s - w.car.s;
    if w.mode == Mode::Race
        || w.phase == Phase::Done
        || w.crashed > 0.0
        || !(0.0..240.0).contains(&to_ball) {
        return;
    }
    // Aim from where the car will be when it gets there.
    let mut car = w.car;
    let closing = (car.speed - w.ball.vel.s).max(1.0);
    let seconds = (to_ball / closing).min(1.5);
    car.x += car.velocity_x() * seconds;
    let reach = car.kind.spec().half_width + BALL_RADIUS;
    let will_hit = (w.ball.pos.x - car.x).abs() < reach && car.speed > w.ball.vel.s;
    if !will_hit {
        let color = Color::srgb(0.98, 0.92, 0.81);
        gizmos.line(
            at(w.ball.pos.x, 0.15, w.ball.pos.s - 25.0),
            at(w.ball.pos.x, 0.15, w.ball.pos.s),
            color,
        );
        return;
    }
    let lob = controls.drive.lob && !game.bot;
    let (path, end) = sim::predict(w.ball.pos, sim::shot(&car, w.ball.pos.x, lob), 20.0);
    let color = if end == BallEvent::Holed { Color::srgb(0.1, 1.0, 0.4) } else { Srgba::rgb_u8((look.ball >> 16) as u8, (look.ball >> 8) as u8, look.ball as u8).into() };
    for pair in path.chunks_exact(2) {
        gizmos.line(at(pair[0].x, pair[0].y, pair[0].s), at(pair[1].x, pair[1].y, pair[1].s), color);
    }
    if let Some(p) = path.last() {
        gizmos.line(at(p.x, 0.0, p.s), at(p.x, 14.0, p.s), color);
    }
}
