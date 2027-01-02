//! The 3D world: a coastal highway at sunset, drawn like a printed poster.

use std::collections::{HashMap, VecDeque};

use bevy::{
    camera::{ShadowLodOrigin, visibility::{NoFrustumCulling, RenderLayers, VisibilityRange}},
    core_pipeline::{prepass::{DepthPrepass, MotionVectorPrepass}, tonemapping::{DebandDither, Tonemapping}},
    light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, cluster::ClusterConfig, NotShadowCaster, ShadowFilteringMethod},
    post_process::motion_blur::MotionBlur,
    prelude::*,
    render::storage::ShaderBuffer,
    tasks::{Task, block_on},
};
use sim::{
    wrap,
    BACKSTOP, BALL_RADIUS, BallEvent, COURSE_LENGTH, CarKind, HALF_ROAD, HOLE_HALF_SIZE, Kind, LANE_WIDTH,
    LANES, Mode, Part, Phase, Road,
};

use crate::{
    exact::aside,
    film::Aside,
    lot::casino::table,
    Burst, Game,
    flame::{self, Fire},
    bass::Bass,
    bikes::{self, Stance},
    cabins::Cabin,
    art::{Ink, LAMPS, Lamp, Lamps, Print, Rgb, Shape, Sky, Surface, build_all, calmly, lamplight, lit_by, scatter},
    courses::{self, Less, Stage},
    airport, cliffs, cup, palace, quarry, ragdoll::Falls, rides, studio,
    epic::{entrance::Arrivals, puffs::{self, Puff, Puffs}},
    fairway,
    foot::Key,
    garage,
    input::Controls,
    legends::{self, tricks},
    lift,
    panels,
    people::{Character, fine::Shows, rear, rig::{ARMS, JOINTS, Joint}, seat},
    plate::Plate,
    preview,
    audio::Venue,
    rough::crew,
    shade,
    settings::{Settings, View},
    shop::{Shelf, Wear},
    trim,
    signals::Signals,
    siren,
    spun,
    steel::{footing, hazard, lattice},
    springs::{Felt, Springs, Unsprung},
    track::{at, facing, heading, lying, on_road},
    wear,
    tuning::{self, Lows, Sits},
};

// The whole palette. Red is only for tail lights and hot pink only for the ball.
const ASPHALT: Rgb = 0x4A4160;
const ASPHALT_WORN: Rgb = 0x433A59;
pub const PAINT: Rgb = 0xFBEBCF;
const GRAVEL: Rgb = 0x8C7065;
const GRAVEL_DARK: Rgb = 0x7A5F5C;
const CONCRETE: Rgb = 0xE3C8B0;
const GRASS: Rgb = 0x9A8A3C;
const GRASS_DARK: Rgb = 0x7C7636;
const SAND: Rgb = 0xEDB878;
pub const SEA: Rgb = 0x1F6A78;
const PINE: Rgb = 0x2F5B4C;
const PINE_LIGHT: Rgb = 0x41735A;
const TRUNK: Rgb = 0x6B3F45;
pub const DARK: Rgb = 0x241D3A;
pub const GLASS: Rgb = 0x2E2A4C;
pub const CHROME: Rgb = 0xDCCDBE;
pub const TAIL: Rgb = 0xF0202A;
pub const LAMP: Rgb = 0xFFF3CF;
pub const TEAL: Rgb = 0x17A398;
pub const ACCENT: Rgb = 0xF5B82E;
pub const PINK: Rgb = 0xFF1E8C;

pub const CAR_PAINTS: [Rgb; 7] =
    [0xE0733C, 0xF3E3C8, 0x5C8FB8, 0x4F7F62, 0xEDB23F, 0x8C5F86, 0xA9C7C0];
pub const TRAILERS: [(Rgb, Rgb); 4] =
    [(0xF3E3C8, 0xE0733C), (0x5C8FB8, 0xF3E3C8), (0xEDB23F, 0x4F7F62), (0xC9D6C8, 0x8C5F86)];

const CHUNK: f32 = 100.0;
const TRAIL: usize = 16;
const SHARDS: usize = 160;
const BLUR_SAMPLES: u32 = 5;

/// Where the camera is held for a picture: its place, what it looks at (across, up and
/// along the road) and how wide it sees.
#[derive(Resource)]
pub struct Still(pub Option<[f32; 7]>);

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Draw;

/// The camera of the game itself. The menus have 3D cameras of their own, and a
/// `Single` that matches more than one skips its system without a word.
#[derive(Component)]
pub struct Eye;
#[derive(Component)]
pub struct PlayerCar;
#[derive(Component)]
pub struct RoadWheel {
    /// Which one, in the order of `sim::Part::TIRES`.
    pub which: usize,
    /// Where it goes when the car stands level.
    home: Vec3,
    steers: bool,
    /// As it is, and turning fast.
    looks: spun::Looks,
}
/// The handlebars of a bike, in the bike's own space.
#[derive(Component)]
pub struct Bars;
/// Of the dial on them.
#[derive(Component)]
struct Needle;
/// The parts of the player's car that depend on where the camera is.
#[derive(Component, Clone, Copy, PartialEq)]
enum Inside {
    Cabin,
    Steering,
    /// What the driver sees of themselves: what doesn't move, their arms and legs, and what a hand looks like, on the left
    /// (-1) or the right (1), for all that it does.
    Lap,
    Limb(Joint),
    Hand(f32, Shows),
    /// The gas (0) or the brake (1).
    Pedal(usize),
    Revs,
    Speed,
    /// The dial of a bike, from close up.
    Clock,
    /// See `rides::front_posts`. Only there from outside, like the driver.
    Posts,
    /// Sits where the camera goes, so it is only there from outside.
    Driver,
}
/// Lies or flies about in the world, and has to come along where the endless road starts over.
#[derive(Component)]
pub struct OnRoad;
/// A lamp over the start: which one, and whether it is the green one.
#[derive(Component)]
struct StartLamp(usize, bool);

/// What the start lights hang on.
#[derive(Component)]
struct StartGate;
/// A lit police lamp, on the left (-1) or right (1).
#[derive(Component)]
struct Strobe(f32);
#[derive(Component)]
pub struct BallMesh;
#[derive(Component)]
pub struct BallMarker;
#[derive(Component)]
pub struct TrailDot(pub usize);
#[derive(Component)]
struct SkyDome;
/// Index into the traffic list.
#[derive(Component)]
pub struct TrafficBody(pub usize);
/// Anything that belongs to the course and goes when it changes.
#[derive(Component, Clone)]
pub struct Ground;
#[derive(Component)]
struct Sea;

#[derive(Component, Default)]
struct Shard {
    velocity: Vec3,
    life: f32,
    span: f32,
    size: f32,
    gravity: f32,
    /// Height of the ground where it was thrown.
    floor: f32,
}

#[derive(Resource)]
pub struct Look {
    sky: (Handle<Mesh>, Handle<Sky>),
    pub ink: Handle<Ink>,
    /// By kind and `rides::style`. Players' own cars are added as they turn up.
    pub bodies: HashMap<(Kind, u32), Handle<Mesh>>,
    /// What rolls in the traffic whole and as in `rides::AFAR`, by each of them.
    afar: HashMap<AssetId<Mesh>, [Handle<Mesh>; 3]>,
    /// Those whose simpler ones are still to be made, and the one it is about just now.
    whole: Vec<(Kind, u32)>,
    simpler: Option<((Kind, u32), Task<[Mesh; 2]>)>,
    pink: Handle<Mesh>,
    cream: Handle<Mesh>,
    scrap: Handle<Mesh>,
    gold: Handle<Mesh>,
    /// The color of your own ball, and your car if it isn't its usual one.
    pub ball: Rgb,
    pub paint: Option<Rgb>,
    /// What everyone's own car has on from the shop.
    pub wears: [Wear; sim::PLAYERS],
    /// And what is written on its plate.
    pub plates: [Plate; sim::PLAYERS],
    /// Pieces of straight road with what is beside them, shared along the course. Those of Long Drive, which are
    /// there from the start: see `Shared` for others.
    road: Handle<Mesh>,
    scenery: Vec<Handle<Mesh>>,
    sign: Handle<Mesh>,
    finish: Handle<Mesh>,
    race_finish: Handle<Mesh>,
    start: Handle<Mesh>,
    lamps: [Handle<Mesh>; 2],
    /// Which traffic is currently spawned, and what everyone's own cars look like.
    shown: Option<(Road, u64, usize)>,
    /// The cars of players, by their number among all vehicles.
    own: Vec<Option<(Kind, u32, Wear)>>,
}

impl Look {
    /// The plate of a vehicle, whoever drives it.
    pub fn plate(&self, w: &sim::World, vehicle: u32) -> Plate {
        let slot = vehicle.checked_sub(w.own(0)).and_then(|slot| self.plates.get(slot as usize));
        slot.copied().unwrap_or_else(|| crate::foot::plate_of(w, vehicle))
    }

    /// A sky for another camera to carry around.
    pub fn sky(&self) -> impl Bundle {
        (
            Mesh3d(self.sky.0.clone()),
            MeshMaterial3d(self.sky.1.clone()),
            Transform::default(),
            NotShadowCaster,
            NoFrustumCulling,
        )
    }
}

/// The layer of the sky around the player's own camera.
pub const SKY: usize = 6;
/// Only the light sees this one: what throws a shadow without being in the picture.
pub const SHADE: usize = 8;

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(Color::srgb(1.0, 0.8, 0.6)))
        .init_resource::<crew::Club>()
        .init_resource::<Lows>()
        .init_resource::<Springs>()
        .init_resource::<crew::Temper>()
        .init_resource::<wear::Yard>()
        .init_resource::<Ahead>()
        .init_resource::<studio::shows::Torn>()
        .init_resource::<studio::shows::Lit>()
        .init_resource::<crate::hill::straw::Straw>()
        .add_systems(Startup, setup)
        .add_systems(Update, shadows)
        .add_systems(PostUpdate, aim.after(TransformSystems::Propagate))
        .add_systems(
            Update,
            (spawn_world, spawn_traffic, (legends::drivers::seat_them, legends::drivers::act).chain(), spawn_player, (wear::own, wear::parked, plates), place, inside, crate::cluster::shows, start_lamps, strobe, crate::place::drift, ((crew::animate, crate::rough::strips::swing).chain(), crew::take_offence, (crate::spiral::animate, crate::spiral::animate_night).chain(), crate::beach::animate, quarry::shows::animate, quarry::shows::warn, (studio::shows::warn, studio::shows::animate, studio::credits::bill, studio::credits::run, crate::hill::shows::warn, crate::hill::shows::animate, airport::shows::warn, airport::shows::animate, crate::lot::animate).chain(), courses::rumor).chain(), trail, burst, blurs, (camera, stand_aside, in_front, from_afar).chain(), aim_line).chain().in_set(Draw),
        )
        // The credits of Movie Studio are written in `Draw`, and name the players.
        .add_systems(Update, crate::dirt::say.after(Draw))
        .add_systems(Update, crate::film::hide_names.after(Draw).in_set(crate::clips::Cast))
        // Where the light changes along the way, it goes by where the camera is by now.
        .add_systems(Update, (relight.after(crate::flyover::fly), lamps_on).after(Draw));
}

// ---------------------------------------------------------------- Scenery

/// How far past the front row the start lights hang, so the front row can see them.
const START_GATE: f32 = 22.0;

/// Long pieces are cut this often, so they can follow a bend.
const SLICES: usize = 20;

/// The colors of whatever is beside the asphalt of an ordinary road.
#[derive(Clone, Copy, PartialEq)]
pub struct Tints {
    /// By turns from the verge to the horizon.
    pub fields: [Rgb; 2],
    pub wall: Rgb,
    pub rail: Rgb,
}

impl Tints {
    pub const USUAL: Self = Self { fields: [GRASS, GRASS_DARK], wall: CONCRETE, rail: CHROME };

    pub fn of(road: Road) -> Self {
        match road {
            // The wall a little darker than white, so that the lines on the road are the lightest thing there.
            Road::CoastBends => Self { fields: [0xA9A65A, 0x8E9450], wall: 0xE0D3BC, rail: 0x2F5E9E },
            _ => Self::USUAL,
        }
    }
}

/// 100 m of road with verges and railings, centered on x = 0 and running from
/// z = 0 to z = -100. The same mesh is reused along the straights.
pub fn road_chunk() -> Shape {
    road_chunk_in(Tints::USUAL)
}

fn road_chunk_in(tints: Tints) -> Shape {
    let mut m = Shape::new();
    for i in 0..SLICES {
        let size = CHUNK / SLICES as f32;
        road_slice(&mut m, (-(i as f32 + 1.0) * size, -(i as f32) * size), tints);
    }
    road_details(&mut m);
    m.as_ground();
    m
}

fn road_slice(m: &mut Shape, z: (f32, f32), Tints { fields, wall, rail: metal }: Tints) {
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
        // Loose gravel, which slows a car down.
        let (a, b) = (side * (edge + 0.2), side * HALF_ROAD);
        let half = (z.0 + z.1) / 2.0;
        m.floor((a.min(b), a.max(b)), (z.0, half), 0.01, GRAVEL);
        m.floor((a.min(b), a.max(b)), (half, z.1), 0.01, GRAVEL_DARK);
    }
    // Two solid lines keep the two directions apart.
    for x in [-0.22, 0.22] {
        m.floor((x - 0.08, x + 0.08), z, 0.014, ACCENT);
    }
    // Low concrete walls with a rail on the sea side.
    for side in [-1.0, 1.0] {
        let x = side * (HALF_ROAD + 0.25);
        m.block_at(x, (0.0, 0.75), (0.28, z.0, z.1), (0.14, z.0, z.1), wall);
    }
    let rail = -(HALF_ROAD + 0.25);
    m.cube(Vec3::new(rail, 1.12, (z.0 + z.1) / 2.0), Vec3::new(0.09, 0.09, z.1 - z.0), metal);

    // Sea side: verge, beach, water.
    m.floor((-19.0, -HALF_ROAD - 0.4), z, -0.05, fields[0]);
    m.quad(
        Vec3::new(-34.0, -3.2, z.1),
        Vec3::new(-19.0, -0.05, z.1),
        Vec3::new(-19.0, -0.05, z.0),
        Vec3::new(-34.0, -3.2, z.0),
        SAND,
    );
    m.floor((-37.0, -34.0), z, -3.18, PAINT);
    // Runs on under the water, which is one sheet for the whole course.
    m.floor((-48.0, -37.0), z, -3.6, SAND);
    // Land side: verge, then rolling fields in stripes.
    m.floor((HALF_ROAD + 0.4, 24.0), z, -0.05, fields[0]);
    let mut from = (24.0, -0.05);
    for (i, to) in [(44.0, 1.5), (74.0, 3.0), (120.0, 9.0), (190.0, 15.0), (420.0, 24.0)]
        .into_iter()
        .enumerate()
    {
        m.quad(
            Vec3::new(from.0, from.1, z.1),
            Vec3::new(to.0, to.1, z.1),
            Vec3::new(to.0, to.1, z.0),
            Vec3::new(from.0, from.1, z.0),
            fields[(i + 1) % 2],
        );
        from = to;
    }
}

/// Lane dashes and the posts on the walls.
fn road_details(m: &mut Shape) {
    for dash in 0..5 {
        for line in 1..LANES {
            if line == LANES / 2 {
                continue;
            }
            let x = (line as f32 - LANES as f32 / 2.0) * LANE_WIDTH;
            let start = -(dash as f32 * 20.0 + 4.0);
            m.floor((x - 0.09, x + 0.09), (start - 7.0, start), 0.014, PAINT);
        }
    }
    for side in [-1.0, 1.0] {
        let x = side * (HALF_ROAD + 0.25);
        for i in 0..5 {
            let z = -(i as f32 * 20.0 + 10.0);
            m.cube(Vec3::new(x, 0.95, z), Vec3::new(0.1, 0.4, 0.1), DARK);
            m.glowing();
            m.cube(Vec3::new(x - side * 0.02, 0.98, z + 0.06), Vec3::new(0.12, 0.14, 0.03), ACCENT);
            m.lit();
        }
    }
}

/// Bends a piece that was built along a straight road onto the real one.
/// `start` is where along the road its z = 0 belongs.
fn bent(shape: &Shape, road: Road, start: f32) -> Mesh {
    shape.warped(|p| {
        let s = start - p.z;
        let bend = road.curvature(s);
        // The inside of a bend runs out of room before its middle.
        let x = if bend * p.x > 0.0 { p.x.abs().min(0.8 / bend.abs()) * p.x.signum() } else { p.x };
        let y = if x != p.x && x > 24.0 { ground(x) } else { p.y };
        at(road, x, y, s)
    })
}

/// Everything that stands along the ordinary parts of a road, for a look at all of it.
#[cfg(test)]
pub fn ordinary(road: Road) -> Vec<Mesh> {
    let own = courses::stage(road).own;
    let pieces = (-3..34).map(|i| i as f32 * CHUNK).filter(|s| !own.contains(&(s + 1.0)));
    let mut all: Vec<Mesh> = pieces
        .flat_map(|s| {
            let mut whole = road_chunk_in(Tints::of(road));
            whole.add(&verge(road, beside(road, (s / CHUNK) as i32)), Transform::IDENTITY);
            [bent(&whole, road, s)]
        })
        .collect();
    let there = |s: f32| Transform::from_translation(at(road, 0.0, 0.0, s)).with_rotation(facing(road, s, 0.0));
    let finish = courses::stage(road).finish.map_or_else(finish, |finish| finish(Mode::Golf).build());
    all.push(finish.transformed_by(there(COURSE_LENGTH)));
    all.push(start_gate().build().transformed_by(there(sim::GRID + START_GATE)));
    all
}

/// Height of the fields made by `road_chunk`.
pub fn ground(x: f32) -> f32 {
    let steps = [(24.0, -0.05), (44.0, 1.5), (74.0, 3.0), (120.0, 9.0), (190.0, 15.0), (420.0, 24.0)];
    for w in steps.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x < x1 {
            return y0 + (y1 - y0) * ((x - x0) / (x1 - x0)).max(0.0);
        }
    }
    24.0
}

/// Height of whatever is underfoot, from the beach across the road to the fields.
pub fn floor_at(x: f32) -> f32 {
    if x > 24.0 {
        ground(x)
    } else if x > -19.0 {
        if x.abs() < HALF_ROAD + 0.4 { 0.0 } else { -0.05 }
    } else {
        // Down the beach and into the sea.
        (-0.05 + (x + 19.0) * 0.21).max(-5.0)
    }
}

/// Umbrella pine, cypress, or bush.
pub fn tree(m: &mut Shape, base: Vec3, size: f32, kind: usize) {
    match kind {
        0 => {
            let h = 5.5 * size;
            m.column(base - Vec3::Y, h + 1.0, (0.3 * size, 0.2 * size), 5, TRUNK);
            let c = base + Vec3::Y * h;
            let from = m.count();
            m.surface(Surface::Leaves).sphere(c, Vec3::new(3.4, 1.25, 3.0) * size, (4, 7), |r, _| {
                if r < 2 { PINE } else { PINE_LIGHT }
            });
            m.sphere(
                c + Vec3::new(0.9, 0.9, 0.4) * size,
                Vec3::new(2.1, 0.95, 2.0) * size,
                (4, 6),
                |_, _| PINE_LIGHT,
            );
            m.bend(from, |p| (p - c) * Vec3::new(1.0, 3.0, 1.0));
            m.lit();
        }
        1 => {
            m.column(base - Vec3::Y * 0.5, 1.6 * size, (0.2, 0.2), 5, TRUNK);
            // Full at the bottom and round up to a slim tip.
            let rings = [(0.12, 0.5), (0.72, 1.0), (0.98, 2.6), (0.90, 4.6), (0.58, 7.0), (0.0, 9.4)];
            m.surface(Surface::Leaves).lathe(base, &rings.map(|(r, y)| (r * size, y * size)), 8, |_| PINE).lit();
        }
        _ => {
            let from = m.count();
            m.surface(Surface::Leaves).sphere(base, Vec3::new(1.5, 1.0, 1.4) * size, (4, 7), |r, _| {
                if r < 3 { PINE_LIGHT } else { GRASS }
            });
            m.bend(from, |p| p - base);
            m.lit();
        }
    }
}

/// A trunk through these places, as thick as it says at each of them and without a step anywhere.
pub fn trunk(m: &mut Shape, line: &[(Vec3, f32)], sides: usize) {
    let ring = |&(c, r): &(Vec3, f32)| (0..=sides).map(|i| c + Quat::from_rotation_y((i % sides) as f32 / sides as f32 * std::f32::consts::TAU) * Vec3::X * r).collect();
    m.skin(&line.iter().map(ring).collect::<Vec<_>>(), |_, _| Some(TRUNK));
}

/// An umbrella pine for the first row, where one sees what holds it up. About as many faces as three plain ones.
pub fn near_pine(m: &mut Shape, base: Vec3, size: f32, seed: i32) {
    let r = |i: i32| scatter(seed, i + 400);
    let lean = Vec3::new(r(0) - 0.5, 0.0, r(1) - 0.5) * size;
    let fork = base + Vec3::Y * 4.0 * size + lean * 0.6;
    let top = base + Vec3::Y * 5.6 * size + lean;
    trunk(m, &[(base - Vec3::Y, 0.31 * size), (base + Vec3::Y * 1.8 * size, 0.27 * size), (fork, 0.21 * size)], 6);
    for i in 0..5 {
        let way = Quat::from_rotation_y(i as f32 * 1.257 + r(2) * 3.0) * Vec3::X;
        let out = (1.7 + r(i + 10) * 0.7) * size;
        let c = top + way * out + Vec3::Y * (0.1 + r(i + 20) * 0.45) * size;
        m.rod(fork - Vec3::Y * 0.2 * size, c, 0.09 * size, 4, TRUNK);
        let from = m.count();
        let wide = (1.75 + r(i + 30) * 0.45) * size;
        m.surface(Surface::Leaves).sphere(c, Vec3::new(wide, (0.72 + r(i + 40) * 0.2) * size, wide), (4, 8), |row, _| if row < 2 { PINE } else { PINE_LIGHT });
        // Rounder light on it than its faces have, as on the trees of the other courses.
        m.bend(from, |p| (p - c) * Vec3::new(1.0, 3.0, 1.0));
        m.lit();
    }
    let c = top + Vec3::Y * 0.75 * size;
    let from = m.count();
    m.surface(Surface::Leaves).sphere(c, Vec3::new(1.9, 0.85, 1.8) * size, (4, 8), |_, _| PINE_LIGHT);
    m.bend(from, |p| (p - c) * Vec3::new(1.0, 3.0, 1.0));
    m.lit();
}

/// Road gantry with a plain sign showing chevrons.
pub fn gantry() -> Shape {
    let mut m = Shape::new();
    let x = HALF_ROAD + 0.9;
    for side in [-1.0, 1.0] {
        m.cube(Vec3::new(side * x, 3.9, 0.0), Vec3::new(0.35, 7.8, 0.35), DARK);
        m.cube(Vec3::new(side * x, 7.85, 0.0), Vec3::new(0.55, 0.16, 0.55), ACCENT);
        footing(&mut m, Vec3::new(side * x, 0.0, 0.0), 0.34, 0.8, CONCRETE);
        // Braces in the corners.
        m.rod(Vec3::new(side * x, 5.2, 0.0), Vec3::new(side * (x - 1.3), 6.6, 0.0), 0.08, 4, DARK);
    }
    lattice(&mut m, (-x, x), Vec2::new(7.0, -0.1), (0.9, 0.5), DARK);
    // Lamps that shine on the sign.
    for i in [-3.0, -1.0, 1.0, 3.0] {
        m.rod(Vec3::new(i, 8.2, 0.2), Vec3::new(i, 8.62, 0.95), 0.05, 4, DARK);
        m.cube(Vec3::new(i, 8.64, 1.0), Vec3::new(0.7, 0.14, 0.26), DARK);
        m.glowing().cube(Vec3::new(i, 8.55, 1.0), Vec3::new(0.6, 0.06, 0.18), LAMP).lit();
    }
    m.cube(Vec3::new(0.0, 7.0, 0.3), Vec3::new(8.6, 2.2, 0.15), PINE);
    m.cube(Vec3::new(0.0, 7.0, 0.27), Vec3::new(8.9, 2.5, 0.12), PAINT);
    for i in -1..=1 {
        let c = Vec3::new(i as f32 * 2.4, 7.0, 0.39);
        let p = |dx: f32, dy: f32| c + Vec3::new(dx, dy, 0.0);
        m.quad(p(-0.7, -0.6), p(0.0, 0.1), p(0.0, 0.6), p(-0.7, -0.1), PAINT);
        m.quad(p(0.0, 0.1), p(0.7, -0.6), p(0.7, -0.1), p(0.0, 0.6), PAINT);
    }
    m
}

/// Everything around the hole: the green, the cup, a flag and the backstop.
fn finish() -> Mesh {
    let mut m = green(HALF_ROAD + 2.4);
    let back = -(BACKSTOP - COURSE_LENGTH) - 0.6;
    m.cube(Vec3::new(0.0, 7.6, back), Vec3::new(HALF_ROAD * 2.0 + 2.0, 4.2, 0.8), PAINT);
    for i in 0..6 {
        let x = (i as f32 - 2.5) * 3.2;
        m.cube(Vec3::new(x, 7.6, back + 0.42), Vec3::new(1.6, 4.2, 0.06), ACCENT);
    }
    for side in [-1.0, 1.0] {
        m.cube(Vec3::new(side * (HALF_ROAD + 0.8), 4.85, back), Vec3::new(0.7, 9.9, 0.9), DARK);
    }
    m.build()
}

/// The hole, the grass around it and the flag. The hole is at z = 0.
pub fn green(flag: f32) -> Shape {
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
    m.punch(Vec3::ZERO, h);
    cup::inside(&mut m);
    // A flag big enough to see from the tee.
    let x = flag;
    m.column(Vec3::new(x, 0.0, 0.0), 46.0, (0.45, 0.25), 6, PAINT);
    m.glowing();
    let y = |v: f32| 45.5 - v;
    m.tri(Vec3::new(x, y(9.0), 0.1), Vec3::new(x + 15.0, y(4.5), 0.1), Vec3::new(x, y(0.0), 0.1), ACCENT);
    m.lit();
    m
}

/// Where the lamps over the start hang.
pub fn lamp_at(i: usize) -> Vec3 {
    Vec3::new(LANE_WIDTH + (i as f32 - 1.0) * 1.7, 5.6, 0.12)
}

/// What the three lamps of the start hang in, from a beam at 6.75 m.
pub fn lamp_box(m: &mut Shape) {
    // A box with a pale edge, each under a hood of its own.
    for x in [-2.0, 2.0] {
        m.rod(Vec3::new(LANE_WIDTH + x, 6.4, 0.0), Vec3::new(LANE_WIDTH + x, 6.75, 0.0), 0.08, 5, CHROME);
    }
    m.cube(Vec3::new(LANE_WIDTH, 5.6, -0.03), Vec3::new(5.76, 1.86, 0.2), PAINT);
    m.cube(Vec3::new(LANE_WIDTH, 5.6, 0.0), Vec3::new(5.6, 1.7, 0.2), DARK);
    for side in [-1.0, 1.0] {
        hazard(m, Vec3::new(LANE_WIDTH + side * 2.62, 5.6, 0.10), 0.0, (0.26, 1.6));
    }
    for i in 0..3 {
        m.disc(lamp_at(i), 0.62, 0x3B3156);
        let steps = 10;
        let p = |k: i32, r: f32, z: f32| {
            let a = (k as f32 / steps as f32 * 1.24 - 0.12) * std::f32::consts::PI;
            lamp_at(i as usize) + Vec3::new(a.cos() * r, a.sin() * r, z)
        };
        for k in 0..steps {
            m.quad(p(k, 0.76, -0.02), p(k, 0.76, 0.42), p(k + 1, 0.76, 0.42), p(k + 1, 0.76, -0.02), 0x4B3F70);
            m.quad(p(k, 0.67, 0.42), p(k, 0.67, -0.02), p(k + 1, 0.67, -0.02), p(k + 1, 0.67, 0.42), 0x3B3156);
            m.quad(p(k, 0.67, 0.42), p(k + 1, 0.67, 0.42), p(k + 1, 0.76, 0.42), p(k, 0.76, 0.42), 0x6B5C92);
        }
    }
}

/// The start: a beam with lamps over your side of the road, a line to wait behind and
/// a box for each car.
pub fn start_gate() -> Shape {
    let mut m = Shape::new();
    let (left, right) = (0.0, HALF_ROAD + 0.8);
    m.cube(Vec3::new(right, 3.6, 0.0), Vec3::new(0.4, 7.2, 0.4), DARK);
    m.cube(Vec3::new(left, 3.6, 0.0), Vec3::new(0.22, 7.2, 0.22), DARK);
    lattice(&mut m, (left, right), Vec2::new(6.95, 0.0), (0.5, 0.3), DARK);
    footing(&mut m, Vec3::new(right, 0.0, 0.0), 0.36, 0.7, PAINT);
    // Nobody makes more room for the one in the middle of the road.
    m.cube(Vec3::new(left, 0.25, 0.0), Vec3::new(0.28, 0.5, 0.28), PAINT);
    for (x, wide) in [(right, 0.46), (left, 0.27)] {
        for y in [1.3, 2.0, 2.7] {
            m.cube(Vec3::new(x, y, 0.0), Vec3::new(wide, 0.35, wide), ACCENT);
        }
        m.cube(Vec3::new(x, 7.28, 0.0), Vec3::new(wide + 0.2, 0.14, wide + 0.2), ACCENT);
        // A flag on each, which says where the start is from the very back.
        m.rod(Vec3::new(x, 7.3, 0.0), Vec3::new(x, 9.0, 0.0), 0.05, 5, CHROME);
        for row in 0..3 {
            for i in 0..4 {
                let (a, b) = (x + 0.05 + i as f32 * 0.36, 8.95 - row as f32 * 0.32);
                let color = if (i + row) % 2 == 0 { PAINT } else { DARK };
                // It hangs in soft folds.
                let z = |i: i32| [0.0, 0.10, 0.03, -0.08, 0.02][i as usize];
                let p = |k: i32, y: f32| Vec3::new(a + k as f32 * 0.36, y, z(i + k));
                m.quad(p(0, b - 0.32), p(1, b - 0.32), p(1, b), p(0, b), color);
                m.quad(p(1, b - 0.32), p(0, b - 0.32), p(0, b), p(1, b), color);
            }
        }
    }
    lamp_box(&mut m);
    // Whoever is late hears about it from here.
    for (y, turn) in [(5.9, 0.35), (5.2, 0.1)] {
        let mut horn = Shape::new();
        horn.lathe(Vec3::ZERO, &[(0.08, -0.35), (0.10, 0.0), (0.34, 0.42), (0.28, 0.40), (0.0, 0.1)], 10, |i| if i < 2 { PAINT } else { DARK });
        let way = Quat::from_rotation_y(-turn) * Quat::from_rotation_x(1.75);
        m.add(&horn, Transform::from_xyz(right - 0.35, y, 0.32).with_rotation(way));
    }
    // A checkered strip across the lanes that go your way.
    let size = 0.6;
    for i in 0..18 {
        for row in 0..2 {
            let (x, z) = (0.35 + i as f32 * size, START_GATE - 4.2 + row as f32 * size);
            let color = if (i + row) % 2 == 0 { PAINT } else { DARK };
            m.floor((x, x + size), (z, z + size), 0.018, color);
        }
    }
    for slot in 0..sim::PLAYERS {
        let (x, s) = sim::grid(slot);
        let front = START_GATE + sim::GRID - s - 3.0;
        m.floor((x - 1.35, x + 1.35), (front, front + 0.16), 0.018, PAINT);
        for side in [-1.35, 1.25] {
            m.floor((x + side, x + side + 0.1), (front, front + 1.6), 0.018, PAINT);
        }
    }
    m
}

/// The end of a race: a checkered line under a checkered banner.
pub fn race_finish() -> Shape {
    let mut m = race_arch();
    m.add(&race_words("FINISH"), Transform::IDENTITY);
    m
}

/// What the banner says, to both sides.
pub fn race_words(says: &str) -> Shape {
    let mut words = Shape::new();
    crate::lettering::letters_in(&mut words, crate::signs::Face::Slab, says, 1.6, PAINT);
    let (mut m, size) = (Shape::new(), HALF_ROAD / 10.0);
    for (z, turn) in [(0.30, 0.0), (-0.30, std::f32::consts::PI)] {
        let turn = Quat::from_rotation_y(turn);
        m.add(&words, Transform::from_translation(Vec3::new(0.0, 7.2 + size, z) + turn * Vec3::Z * 0.08).with_rotation(turn));
    }
    m
}

/// The same with an empty banner, for a track whose laps all go through it.
pub fn race_arch() -> Shape {
    let mut m = Shape::new();
    let size = HALF_ROAD / 10.0;
    // The bottom and the top of the banner.
    let (low, high) = (7.2 - size / 2.0, 7.2 + size * 2.5);
    for i in 0..20 {
        let x = -HALF_ROAD + i as f32 * size;
        for row in 0..3 {
            let color = if (i + row) % 2 == 0 { PAINT } else { DARK };
            let z = row as f32 * size;
            m.floor((x, x + size), (z, z + size), 0.02, color);
            let at = Vec3::new(x + size / 2.0, 7.2 + z, 0.0);
            m.cube(at, Vec3::new(size, size, 0.3), color);
        }
    }
    for side in [-1.0, 1.0] {
        let x = side * (HALF_ROAD + 0.8);
        m.cube(Vec3::new(x, 5.6, 0.0), Vec3::new(0.7, 11.2, 0.7), DARK);
        m.cube(Vec3::new(x, 11.4, 0.0), Vec3::new(1.0, 0.5, 1.0), ACCENT);
        footing(&mut m, Vec3::new(x, 0.0, 0.0), 0.52, 0.9, PAINT);
        for y in [1.7, 2.7, 3.7] {
            m.cube(Vec3::new(x, y, 0.0), Vec3::new(0.76, 0.5, 0.76), ACCENT);
        }
        m.rod(Vec3::new(x, 4.9, 0.0), Vec3::new(x - side * 1.5, low - 0.1, 0.0), 0.10, 5, DARK);
        // A pennant on top of each.
        m.rod(Vec3::new(x, 11.6, 0.0), Vec3::new(x, 14.0, 0.0), 0.07, 5, CHROME);
        let q = [Vec3::new(x, 12.7, 0.0), Vec3::new(x + 2.0, 13.3, 0.12), Vec3::new(x, 13.9, 0.0)];
        m.tri(q[0], q[1], q[2], ACCENT).tri(q[1], q[0], q[2], ACCENT);
    }
    // The banner hangs in a frame with bulbs along it.
    for y in [low - 0.1, high + 0.1] {
        m.cube(Vec3::new(0.0, y, 0.0), Vec3::new(HALF_ROAD * 2.0 + 1.0, 0.2, 0.5), DARK);
        m.glowing();
        for i in 0..21 {
            let x = (i as f32 - 10.0) * HALF_ROAD / 10.3;
            m.sphere(Vec3::new(x, y, 0.30), Vec3::splat(0.13), (4, 6), |_, _| LAMP);
        }
        m.lit();
    }
    for (z, turn) in [(0.30, 0.0), (-0.30, std::f32::consts::PI)] {
        let mut sign = Shape::new();
        sign.cube(Vec3::Z * -0.09, Vec3::new(7.2, 2.2, 0.18), ACCENT);
        sign.cube(Vec3::Z * -0.04, Vec3::new(6.8, 1.8, 0.18), DARK);
        m.add(&sign, Transform::from_xyz(0.0, (low + high) / 2.0, z).with_rotation(Quat::from_rotation_y(turn)));
    }
    m
}

/// Bright panels with a cream band, so you can see it spin. Only your `own` ball is bright in the dark.
pub fn ball_mesh(color: Rgb, own: bool) -> Mesh {
    let mut m = Shape::new();
    if own {
        m.surface(Surface::Ball);
    }
    let darker = |shift: u32| ((color >> shift & 0xFF) * 7 / 8) << shift;
    m.sphere(Vec3::ZERO, Vec3::splat(BALL_RADIUS), (10, 16), |r, s| match (r, s % 4) {
        (4 | 5, _) => PAINT,
        (_, 0) => darker(16) | darker(8) | darker(0),
        _ => color,
    });
    m.bend(0, |at| at);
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

/// The light that throws the shadows.
#[derive(Component)]
struct Sun;

/// How far shadows reach. Everything in them is drawn once more for each step.
fn cascades(lighter: bool) -> CascadeShadowConfig {
    let (num_cascades, maximum_distance) = if lighter { (2, 110.0) } else { (4, 260.0) };
    CascadeShadowConfigBuilder { num_cascades, first_cascade_far_bound: 25.0, maximum_distance, ..default() }.build()
}

fn shadows(
    settings: Res<Settings>,
    mut sun: Single<&mut CascadeShadowConfig, With<Sun>>,
    mut map: ResMut<DirectionalLightShadowMap>,
    mut lighter: Local<bool>,
) {
    if *lighter != settings.lighter {
        *lighter = settings.lighter;
        **sun = cascades(*lighter);
        map.size = if *lighter { 1024 } else { 2048 };
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut inks: ResMut<Assets<Ink>>,
    mut skies: ResMut<Assets<Sky>>,
    mut gizmos: ResMut<GizmoConfigStore>,
    settings: Res<Settings>,
) {
    gizmos.config_mut::<DefaultGizmoConfigGroup>().0.line.width = 7.0;
    let ink = inks.add(Ink::default());
    let pink = meshes.add(puff(PINK, true));
    let cream = meshes.add(puff(PAINT, true));
    let mut scrap = Shape::new();
    scrap.cube(Vec3::ZERO, Vec3::new(1.6, 0.12, 0.9), CHROME);
    let scrap = meshes.add(scrap.build());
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
    let streak = meshes.add(trim::piece(0, PINK, default()));
    for i in 0..TRAIL {
        commands.spawn((
            Mesh3d(streak.clone()),
            MeshMaterial3d(ink.clone()),
            Transform::from_scale(Vec3::ZERO),
            Visibility::Hidden,
            NotShadowCaster,
            TrailDot(i),
        ));
    }
    for _ in 0..SHARDS {
        commands.spawn((
            Mesh3d(cream.clone()),
            MeshMaterial3d(ink.clone()),
            Transform::from_scale(Vec3::ZERO),
            Visibility::Hidden,
            NotShadowCaster,
            Shard::default(),
            OnRoad,
        ));
    }

    // The sea is one flat sheet that follows the camera.
    commands.spawn((
        Mesh3d(meshes.add(sea(SEA))),
        MeshMaterial3d(ink.clone()),
        Transform::default(),
        NotShadowCaster,
        NoFrustumCulling,
        Sea,
    ));

    commands.spawn((
        // Also lights the car in the menus.
        RenderLayers::from_layers(&[0, preview::LAYER, SHADE]),
        DirectionalLight { shadow_maps_enabled: true, ..default() },
        cascades(settings.lighter),
        Sun,
        Transform::from_xyz(-7.0, 5.5, 2.2).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let sky = (meshes.add(Sphere::new(2800.0).mesh().uv(48, 24)), skies.add(Sky::default()));
    commands.spawn((
        Mesh3d(sky.0.clone()),
        MeshMaterial3d(sky.1.clone()),
        Transform::default(),
        NotShadowCaster,
        NoFrustumCulling,
        SkyDome,
        RenderLayers::layer(SKY),
    ));
    commands.spawn((
        Eye,
        // Which version of a piece throws a shadow goes by how far it is from this camera. If
        // not told, the engine takes any, such as that of the mirrors.
        ShadowLodOrigin,
        Camera3d::default(),
        RenderLayers::from_layers(&[0, SKY]),
        // The palette is already final, so nothing should remap it.
        Tonemapping::None,
        DebandDither::Disabled,
        ShadowFilteringMethod::Hardware2x2,
        MotionBlur { shutter_angle: 0.58, samples: BLUR_SAMPLES },
        // The ink lines are found in it. Motion blur does not ask for it any more, and without it there are none.
        DepthPrepass,
        // Sorts lamps into parts of the picture, and there are hardly any but the sun.
        ClusterConfig::Single,
        Print::default(),
        Projection::Perspective(PerspectiveProjection { far: 4000.0, ..default() }),
        Transform::default(),
    ));

    let all = [Kind::Car, Kind::Van, Kind::Truck]
        .into_iter()
        .flat_map(|kind| (0..rides::STYLES).map(move |style| (kind, style)))
        .chain(Road::LEGENDARY.into_iter().map(Road::legend).map(|car| (Kind::Legend(car), 0)))
        .chain([Kind::Car, Kind::Van, Kind::Truck].into_iter().flat_map(|kind| (0..rides::PROPS).map(move |n| (kind, sim::studio::PROP + n))))
        .chain([(Kind::Taxi, 0), (Kind::Dumper, 0)]);
    let built = build_all(all.clone().map(|(kind, style)| move || rides::shape(kind, style).build()));
    let bodies = all.clone().zip(built.into_iter().map(|mesh| meshes.add(mesh))).collect();
    // The body of a legend is a thing of its own, and there is only one.
    let whole = all.filter(|(kind, _)| !matches!(kind, Kind::Legend(_))).collect();
    commands.insert_resource(Look {
        sky,
        road: meshes.add(road_chunk().build()),
        scenery: build_all((0..VERGES).map(|i| move || verge(Road::LongDrive, i).build())).into_iter().map(|mesh| meshes.add(mesh)).collect(),
        sign: meshes.add(gantry().build()),
        finish: meshes.add(finish()),
        race_finish: meshes.add(race_finish().build()),
        start: meshes.add(start_gate().build()),
        lamps: [ACCENT, 0x4FE08A].map(|color| {
            let mut lamp = Shape::new();
            lamp.glowing().disc(Vec3::ZERO, 0.52, color);
            meshes.add(lamp.build())
        }),
        ink,
        bodies,
        afar: default(),
        whole,
        simpler: None,
        pink,
        cream,
        scrap,
        gold,
        ball: PINK,
        paint: None,
        wears: default(),
        plates: default(),
        shown: None,
        own: Vec::new(),
    });
}

const SEA_HALF: f32 = 3000.0;

fn sea(color: Rgb) -> Mesh {
    let mut sea = Shape::new();
    sea.sea().floor((-SEA_HALF, SEA_HALF), (-SEA_HALF, SEA_HALF), -3.2, color);
    sea.build()
}

/// Turns the light, the haze and the sky into those of the course.
fn relight(
    game: Res<Game>,
    look: Res<Look>,
    mut inks: ResMut<Assets<Ink>>,
    mut skies: ResMut<Assets<Sky>>,
    mut light: Single<&mut Transform, With<DirectionalLight>>,
    mut water: Single<(&mut Visibility, &mut Mesh3d), With<Sea>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut venue: ResMut<Venue>,
    mut clear: ResMut<ClearColor>,
    mut shown: Local<Option<courses::Hour>>,
) {
    let now = courses::hour(&game);
    if shown.replace(now) == Some(now) {
        return;
    }
    let course = courses::look(now);
    *venue = courses::music(now);
    // The sky in the mirrors, which show no more of it than this.
    let haze = course.palette.haze;
    clear.0 = Color::linear_rgb(haze.x, haze.y, haze.z);
    let _ = inks.insert(&look.ink, Ink::new(course.palette));
    let _ = skies.insert(&look.sky.1, Sky { look: course.palette });
    **light = Transform::from_translation(course.light_from).looking_at(Vec3::ZERO, Vec3::Y);
    *water.0 = if course.sea { Visibility::Inherited } else { Visibility::Hidden };
    water.1.0 = meshes.add(sea(course.water));
}

/// Tells the graphics card about the lamps. Where evening falls during a round they are off until then.
fn lamps_on(game: Res<Game>, lamps: Res<Lamps>, mut buffers: ResMut<Assets<ShaderBuffer>>, mut were: Local<Option<bool>>) {
    // The second as in `lamplight` of the shader.
    let on = game.world.road != Road::PuttPalace || courses::look(courses::hour(&game)).palette.light.w > 0.02;
    if were.replace(on) != Some(on) || lamps.is_changed() {
        let _ = buffers.insert(&Handle::default(), lamplight(if on { &lamps.0 } else { &[] }));
    }
}

/// What takes long about laying out a course: all shapes that are made for it alone.
struct Built {
    /// The road by its pieces, and what is beside it if that bends too. The rest is shared.
    road: Vec<(i32, Mesh, Option<Mesh>)>,
    shared: Option<Shared>,
    pieces: Vec<BuiltPiece>,
    finish: Option<Mesh>,
    /// What an endless road begins with.
    highway: Vec<(i64, crate::highway::Built)>,
    people: Vec<crate::crowd::Made>,
}

/// Lower than this many meters it is flat ground, which has nothing under it to throw a shadow on.
const FLAT: f32 = 1.0;

struct BuiltPiece {
    lamps: Vec<Lamp>,
    /// The box around it.
    bounds: (Vec3, Vec3),
    afar: &'static [(f32, Less)],
    /// The whole of it, and simpler ones for further away. Each in one part or two, the second
    /// for ground with lamps, with their heights.
    versions: Vec<Vec<Option<(Mesh, f32)>>>,
    /// What throws the shadows of all of it, if nothing that is seen does.
    shade: Vec<Mesh>,
    /// Painted as the lamps of a room show it. No sun gets in, so it neither looks at the sun's shadows nor throws any:
    /// the house around it does.
    lamplit: bool,
}

fn along(road: Road, s: f32) -> Transform {
    Transform::from_translation(at(road, 0.0, 0.0, s)).with_rotation(facing(road, s, 0.0))
}

/// The pieces of ordinary road, all along a course.
fn chunks(own: std::ops::Range<f32>) -> impl Iterator<Item = (i32, f32)> {
    let (first, last) = (-10, (COURSE_LENGTH / CHUNK) as i32 + 16);
    (first..last).map(|i| (i, i as f32 * CHUNK)).filter(move |(_, start)| !own.contains(&(start + 1.0)))
}

/// How many different pieces of scenery a road has.
const VERGES: usize = 12;

/// Which of them stands beside this hundred of the road.
fn beside(road: Road, hundred: i32) -> usize {
    match road {
        Road::LongDrive => fairway::along(hundred),
        Road::CoastBends => cliffs::along(hundred),
        _ => (scatter(hundred, 77) * VERGES as f32) as usize % VERGES,
    }
}

/// One of the pieces of scenery of a road.
fn verge(road: Road, which: usize) -> Shape {
    match road {
        Road::CoastBends => cliffs::verge(which),
        _ => fairway::verge(which),
    }
}

/// Whether signs hang over the road there.
fn has_gantry(road: Road, hundred: i32, start: f32) -> bool {
    let hides_something = match road {
        // The restaurant.
        Road::LongDrive => hundred == 15,
        Road::CoastBends => true,
        _ => false,
    };
    hundred.rem_euclid(6) == 3 && (start - COURSE_LENGTH).abs() > 150.0 && !hides_something
}

/// What the straights of a road share, if they look different from those of Long Drive.
struct Shared {
    road: Mesh,
    scenery: Vec<Mesh>,
}

fn build_course(road: Road, mode: Mode, begins: u8) -> Built {
    let Stage { own, build, crowd, finish, .. } = courses::stage(road);
    let bends = chunks(own.clone()).filter_map(|(i, start)| {
        // The road around the hole.
        let to_hole = COURSE_LENGTH - start;
        if mode == Mode::Golf && (to_hole == 0.0 || to_hole == CHUNK) {
            let mut around = road_chunk_in(Tints::of(road));
            around.punch(Vec3::Z * -to_hole, HOLE_HALF_SIZE);
            return Some((i, bent(&around, road, start), None));
        }
        // Straights share a dozen meshes between them.
        let straight = (0..=10).all(|k| road.curvature(start + k as f32 * 10.0) == 0.0);
        let bend = || (i, bent(&road_chunk_in(Tints::of(road)), road, start), Some(bent(&verge(road, beside(road, i)), road, start)));
        (!straight).then(bend)
    });
    let bends = bends.collect();
    let shared = (road == Road::CoastBends).then(|| Shared {
        road: road_chunk_in(Tints::of(road)).build(),
        scenery: build_all((0..VERGES).map(|i| move || verge(road, i).build())),
    });
    let mut pieces = build();
    build_all(pieces.iter_mut().map(|piece| || _ = piece.shape.as_ground()));
    if mode == Mode::Golf && road != Road::PuttPalace && own.contains(&COURSE_LENGTH) {
        let hole = along(road, COURSE_LENGTH);
        for piece in &mut pieces {
            let (low, high) = piece.shape.bounds();
            let near = hole.translation.clamp(low, high).distance(hole.translation) < HOLE_HALF_SIZE * 1.5;
            if near {
                piece.shape.punch_at(hole, HOLE_HALF_SIZE);
            }
        }
    }
    // The city is full of what is too small for its shadow to be seen, even up close. So the first of its simpler versions
    // throws them all, with no more than that takes: further away than that one is drawn there are no shadows. Its night never ends.
    // Nor does that of the mall, where parked cars and full shops throw theirs with no more than it takes, either.
    let light = shades(road).then(|| courses::stage(road).look.light_from);
    // The whole of each up close, then simpler ones for further away.
    let versions = pieces.iter().flat_map(|piece| [None].into_iter().chain(piece.afar.iter().map(|a| Some(a.1))).enumerate().map(move |(i, less)| (piece, i, less)));
    let mut built = build_all(versions.map(|(piece, i, less)| {
        move || {
            let far = less.map(|less| match less {
                Less::Faces(least) => piece.shape.from_afar(least),
                Less::Merged(apart) => piece.shape.merged(apart),
            });
            let shape = far.as_ref().unwrap_or(&piece.shape);
            // Without lamps it stays in one part.
            let parts = if piece.lamps.is_empty() { vec![] } else { shape.parted().to_vec() };
            let whole = if parts.is_empty() { std::slice::from_ref(shape) } else { &parts[..] };
            let mesh = |part: &Shape| {
                let (low, high) = part.bounds();
                (part.build(), high.y - low.y)
            };
            let meshes = whole.iter().map(|part| (!part.is_empty()).then(|| mesh(part))).collect::<Vec<_>>();
            let tall = whole.iter().zip(&meshes).filter(|(_, mesh)| mesh.as_ref().is_some_and(|m| m.1 >= FLAT));
            let shade = light.filter(|_| i == piece.afar.len().min(1)).map(|from| tall.filter_map(|(part, _)| part.shade(from)).collect::<Vec<_>>());
            (meshes, shade)
        }
    }))
    .into_iter();
    let pieces = pieces.into_iter().map(|piece| {
        let (versions, shade): (Vec<_>, Vec<_>) = built.by_ref().take(piece.afar.len() + 1).unzip();
        BuiltPiece {
            versions,
            shade: shade.into_iter().flatten().flatten().collect(),
            lamplit: piece.shape.is_lamplit(),
            bounds: piece.shape.bounds(),
            lamps: piece.lamps,
            afar: piece.afar,
        }
    });
    let pieces = pieces.collect();
    let finish = finish.map(|finish| finish(mode)).filter(|f| !f.is_empty()).map(|f| f.build());
    let highway = if road == Road::CutUp { crate::highway::prepare(begins) } else { vec![] };
    Built { road: bends, shared, pieces, finish, highway, people: crate::crowd::make(&crowd()) }
}

/// Whether everything that stands still there has one thing to throw its shadow and another to be seen: only where the light
/// never moves.
fn shades(road: Road) -> bool {
    matches!(road, Road::MidnightSpiral | Road::CarMeet)
}

/// The next course, made behind the menus while the last one is still there.
#[derive(Resource, Default)]
pub struct Ahead(Option<(Laid, Task<Built>)>);

/// What makes one course another: the road, what is played on it, and where the endless highway begins.
type Laid = (Road, Mode, u8);

/// That of a world. `begins` is only heard where it makes a difference.
pub fn laid(w: &sim::World, begins: u8) -> Laid {
    (w.road, w.mode, if w.road == Road::CutUp { begins } else { 0 })
}

impl Ahead {
    /// Whether it can be laid out without anybody waiting. Begins to make it if nobody has.
    pub fn is_ready(&mut self, road: Road, mode: Mode) -> bool {
        self.is_ready_from(road, mode, 0)
    }

    /// The same for the endless highway, which begins in one of its sceneries.
    pub fn is_ready_from(&mut self, road: Road, mode: Mode, begins: u8) -> bool {
        let it = (road, mode, if road == Road::CutUp { begins } else { 0 });
        if self.0.as_ref().is_none_or(|(laid, _)| *laid != it) {
            let work = async move { calmly(|| build_course(it.0, it.1, it.2)) };
            self.0 = Some((it, crate::exact::aside(work)));
        }
        self.0.as_ref().is_some_and(|(_, task)| task.is_finished())
    }

    fn take(&mut self, it: Laid) -> Built {
        match self.0.take() {
            Some((laid, task)) if laid == it => block_on(task),
            _ => build_course(it.0, it.1, it.2),
        }
    }
}

/// Lays out the road and everything beside it when the course changes.
pub fn spawn_world(
    mut commands: Commands,
    game: Res<Game>,
    look: Res<Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Ground>>,
    mut ahead: ResMut<Ahead>,
    mut shown: Local<Option<Laid>>,
    mut lit: ResMut<Lamps>,
    mut highway: ResMut<crate::highway::Scenery>,
) {
    let now @ (road, mode, begins) = laid(&game.world, game.begins);
    if shown.replace(now) == Some(now) {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    // The endless road brings its own as it is laid, which may have begun already.
    if road != Road::CutUp {
        lit.0.clear();
    }
    let Stage { own, liven, finish, gate, .. } = courses::stage(road);
    let built = ahead.take(now);
    highway.begin_with(begins, built.highway);
    let mut spawn = |mesh: Handle<Mesh>, place: Transform| {
        commands.spawn((Ground, Mesh3d(mesh), MeshMaterial3d(look.ink.clone()), place));
    };
    let mut bends = built.road.into_iter().peekable();
    let (straight, scenery) = match built.shared {
        Some(it) => (meshes.add(it.road), it.scenery.into_iter().map(|mesh| meshes.add(mesh)).collect()),
        None => (look.road.clone(), look.scenery.clone()),
    };
    for (i, start) in chunks(own) {
        let shared = (scenery[beside(road, i)].clone(), along(road, start));
        match bends.next_if(|b| b.0 == i) {
            Some((_, bend, trees)) => {
                spawn(meshes.add(bend), Transform::default());
                let (mesh, place) = trees.map_or(shared, |mesh| (meshes.add(mesh), Transform::default()));
                spawn(mesh, place);
            }
            None => {
                spawn(straight.clone(), shared.1);
                spawn(shared.0, shared.1);
            }
        }
        if has_gantry(road, i, start) {
            spawn(look.sign.clone(), along(road, start));
        }
    }
    let mut pieces = built.pieces;
    for i in 0..pieces.len() {
        let mut list = None;
        if !pieces[i].lamps.is_empty() {
            // Its own lamps first, then those of its neighbors.
            let around = [i, i + 1, i.wrapping_sub(1)].into_iter().filter_map(|i| pieces.get(i));
            let mut lamps: Vec<Lamp> = Vec::new();
            for lamp in around.flat_map(|p| &p.lamps) {
                if lamps.len() < LAMPS && !lamps.contains(lamp) {
                    lamps.push(*lamp);
                }
            }
            // Every dot of the ground looks at all of them, so those whose light doesn't get here go.
            let (low, high) = pieces[i].bounds;
            lamps.retain(|it| it.place.xz().distance(it.place.xz().clamp(low.xz(), high.xz())) < it.reach);
            list = Some(lit.0.len());
            lit.0.push(lamps);
        }
        let versions = std::mem::take(&mut pieces[i].versions);
        for shade in std::mem::take(&mut pieces[i].shade) {
            commands.spawn((Ground, Mesh3d(meshes.add(shade)), MeshMaterial3d(look.ink.clone()), Transform::default(), RenderLayers::layer(SHADE)));
        }
        let piece = &pieces[i];
        // See `build_course`.
        let shaded = shades(road);
        let versions: Vec<Vec<_>> = versions
            .into_iter()
            .map(|parts| parts.into_iter().map(|part| part.map(|(mesh, height)| (meshes.add(mesh), height))).collect())
            .collect();
        for (i, version) in versions.iter().enumerate() {
            let from = if i == 0 { 0.0 } else { piece.afar[i - 1].0 };
            let to = piece.afar.get(i).map_or(f32::MAX, |next| next.0);
            let range = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(from, to) };
            let blunt = i > 0 && matches!(piece.afar[i - 1].1, Less::Merged(_));
            for k in 0..2 {
                let Some(Some((mesh, height))) = version.get(k) else { continue };
                let mut it = commands.spawn((Ground, Mesh3d(mesh.clone()), MeshMaterial3d(look.ink.clone()), Transform::default()));
                if let (1, Some(list)) = (k, list) {
                    it.insert(lit_by(list));
                }
                if !piece.afar.is_empty() {
                    it.insert(range.clone());
                }
                let next = versions.get(i + 1).and_then(|v| v.get(k)?.as_ref());
                if blunt || *height < FLAT || piece.lamplit || shaded {
                    it.insert(NotShadowCaster);
                }
                if blunt && let Some((mesh, FLAT..)) = next {
                    commands.spawn((Ground, Mesh3d(mesh.clone()), MeshMaterial3d(look.ink.clone()), Transform::default(), range.clone(), RenderLayers::layer(SHADE)));
                }
            }
        }
    }
    liven(&mut commands, &mut meshes, &look.ink, Ground);
    crate::crowd::fill(&mut commands, &mut meshes, &Ground, built.people);
    let mut spawn = |mesh: Handle<Mesh>, place: Transform| {
        commands.spawn((Ground, Mesh3d(mesh), MeshMaterial3d(look.ink.clone()), place)).id()
    };
    let finish = match finish {
        Some(_) => built.finish.map(|finish| meshes.add(finish)),
        None if mode == Mode::Race => Some(look.race_finish.clone()),
        None => Some(look.finish.clone()),
    };
    if let Some(finish) = finish {
        let gate = spawn(finish, along(road, COURSE_LENGTH));
        if mode == Mode::Race {
            commands.entity(gate).insert(crate::getaway::FinishGate);
        }
    }
    let start = match road {
        // From the arch, as a gate of its own would be driven through on every lap.
        _ if road.is_dirt() => along(road, 0.0),
        _ if gate => along(road, road.front_row() + START_GATE),
        _ => palace::start(),
    };
    if gate {
        commands.spawn((Ground, StartGate, Mesh3d(look.start.clone()), MeshMaterial3d(look.ink.clone()), start));
    }
    // Nobody waits for them on the endless road, nor where there is nothing to win.
    for i in 0..if road == Road::CutUp || road.is_meet() { 0 } else { 3 } {
        for (green, mesh) in look.lamps.iter().enumerate() {
            commands.spawn((
                Ground,
                StartLamp(i, green == 1),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(look.ink.clone()),
                start * Transform::from_translation(lamp_at(i) + Vec3::Z * 0.02),
                NotShadowCaster,
                Visibility::Hidden,
            ));
        }
    }
}

/// What is behind the windows of a player's own car while nobody is in it.
#[derive(Component)]
struct Seats;

fn spawn_traffic(
    mut commands: Commands,
    game: Res<Game>,
    mut look: ResMut<Look>,
    mut club: ResMut<crew::Club>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<TrafficBody>>,
    mut bodies: Query<(Entity, &TrafficBody, &mut Mesh3d)>,
    seats: Query<(Entity, &ChildOf), With<Seats>>,
) {
    // Players' own cars, which only show once they are out of them, and those that are lent to anybody at a meet.
    let first = game.world.own(0) as usize;
    look.own.resize(first + sim::PLAYERS, None);
    for (i, v) in game.world.traffic.vehicles.iter().enumerate().filter(|(_, v)| matches!(v.kind, Kind::Own(_))) {
        let (want, wear) = ((v.kind, v.color), i.checked_sub(first).map_or_else(Wear::default, |slot| look.wears[slot].of_car()));
        if look.own[i] == Some((v.kind, v.color, wear)) {
            continue;
        }
        let mesh = match (v.kind, look.bodies.get(&want)) {
            // Not kept for later, because hardly anybody else has the same.
            (Kind::Own(car), _) if wear != Wear::default() => {
                meshes.add(trim::parked(car, rides::own_paint(car, v.color), wear).build())
            }
            (_, Some(mesh)) => mesh.clone(),
            _ => {
                let mesh = meshes.add(rides::shape(v.kind, v.color).build());
                look.bodies.insert(want, mesh.clone());
                mesh
            }
        };
        look.own[i] = Some((v.kind, v.color, wear));
        for (entity, _, mut body) in bodies.iter_mut().filter(|(_, b, _)| b.0 == i) {
            body.0 = mesh.clone();
            seats.iter().filter(|(_, of)| of.parent() == entity).for_each(|(old, _)| commands.entity(old).despawn());
            let Kind::Own(car) = v.kind else { continue };
            // As `doors::swing` has it, so nothing changes when a door opens.
            let (paint, wear) = if rides::from_the_road(car) { (garage::paint(car), Wear::default()) } else { (rides::own_paint(car, v.color), wear) };
            let (close, cards) = seat::vacant_by_doors(car, paint, wear);
            for (card, side) in cards.into_iter().zip([-1.0, 1.0]).filter(|(card, _)| !card.is_empty()) {
                commands.spawn((Seats, seat::Card(side), Mesh3d(meshes.add(card.build())), MeshMaterial3d(look.ink.clone()), seat::ranges()[0].clone(), ChildOf(entity)));
            }
            for (inside, range) in [close, seat::vacant(car, paint, wear)].into_iter().zip(seat::ranges()) {
                if !inside.is_empty() {
                    commands.spawn((Seats, Mesh3d(meshes.add(inside.build())), MeshMaterial3d(look.ink.clone()), range, ChildOf(entity)));
                }
            }
        }
    }
    // On the endless road others take their places all the time: see `highway::repaint`.
    let seed = if game.world.is_cut_up() { 0 } else { game.seed };
    // A silly rule can change how many there are.
    let key = (game.world.road, seed, game.world.traffic.vehicles.len());
    if look.shown == Some(key) {
        return;
    }
    look.shown = Some(key);
    look.own.clear();
    for e in &old {
        commands.entity(e).despawn();
    }
    club.gather(&game.world);
    let fleet = (!club.is_empty()).then(|| crew::Fleet::new(&mut meshes));
    if club.whole.is_empty() && fleet.is_some() {
        club.whole = crew::whole(&mut meshes);
    }
    for (i, v) in game.world.traffic.vehicles.iter().enumerate() {
        let body = commands.spawn((
            TrafficBody(i),
            Mesh3d(look.bodies.get(&(v.kind, rides::style(v.kind, v.color))).cloned().unwrap_or_default()),
            MeshMaterial3d(look.ink.clone()),
            Transform::default(),
            Visibility::Hidden,
        )).id();
        if let Some(fleet) = fleet.as_ref().filter(|_| club.has(i)) {
            fleet.dress(&mut commands, &look.ink, body, v.color, i as f32 * 0.31);
        }
    }
}

/// Puts plates on the vehicles that somebody left. Legends always have theirs on.
fn plates(
    mut commands: Commands,
    game: Res<Game>,
    look: Res<Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    bodies: Query<(Entity, &TrafficBody)>,
    mut on: Local<HashMap<u32, (Entity, Entity, (Kind, Plate, Wear))>>,
) {
    let w = &game.world;
    // Whoever gets in brings a plate of their own, and what is on the road anew has none.
    on.retain(|&vehicle, (host, plate, _)| {
        let left = w.loose_at(vehicle as usize).is_some_and(|l| l.empty.is_some());
        let there = bodies.get(*host).is_ok_and(|(_, body)| body.0 as u32 == vehicle);
        if !left && there {
            commands.entity(*plate).despawn();
        }
        left && there
    });
    for vehicle in w.loose.iter().filter(|l| l.empty.is_some()).map(|l| l.vehicle) {
        let kind = w.traffic.vehicles[vehicle as usize].kind;
        if matches!(kind, Kind::Legend(_) | Kind::Dumper) {
            continue;
        }
        let slot = vehicle.checked_sub(w.own(0)).and_then(|slot| look.wears.get(slot as usize));
        let want = (kind, look.plate(w, vehicle), slot.map_or(default(), |wear| wear.of_car()));
        if on.get(&vehicle).is_some_and(|had| had.2 == want) {
            continue;
        }
        let Some((host, _)) = bodies.iter().find(|(_, body)| body.0 as u32 == vehicle) else { continue };
        if let Some((_, old, _)) = on.remove(&vehicle) {
            commands.entity(old).despawn();
        }
        let low = if crew::style(w, vehicle).is_some() { crew::LOWER } else { 0.0 };
        let plate = commands
            .spawn((
                Mesh3d(meshes.add(want.1.shape(kind.car(), want.2).build())),
                MeshMaterial3d(look.ink.clone()),
                Transform::from_xyz(0.0, -low, 0.0),
                ChildOf(host),
            ))
            .id();
        on.insert(vehicle, (host, plate, want));
    }
}

/// Rebuilds the player's car when they switch to another one, or change clothes.
fn spawn_player(
    mut commands: Commands,
    game: Res<Game>,
    look: Res<Look>,
    fire: Res<Fire>,
    mut meshes: ResMut<Assets<Mesh>>,
    settings: Res<Settings>,
    old: Query<Entity, With<PlayerCar>>,
    mut shown: Local<Option<(Cabin, Character, Plate, Option<Rgb>, Option<(u32, u32)>, Wear)>>,
) {
    let w = &game.world;
    let (kind, mine) = (w.car.kind, settings.worn(w.own_kind()));
    let who = crate::getaway::dressed(w, w.me, mine.driver);
    // Taken from somebody else: it keeps its own paint and plate.
    let v = w.traffic.vehicles[w.ride as usize];
    let taken = w.ride != w.own(w.me as usize) && v.kind.car() == kind;
    // Whatever somebody has written on theirs, a clip is for anybody to see.
    let own = || if game.film.is_clip() { crate::plate::Plate::new("ZOOMER") } else { settings.plate };
    let plate = if taken { look.plate(w, w.ride) } else { own() };
    let which = taken.then_some((w.ride, v.color));
    // Another player's car keeps what they put on it, and traffic has nothing on.
    let wear = if taken {
        let slot = w.ride.checked_sub(w.own(0)).unwrap_or(u32::MAX) as usize;
        look.wears.get(slot).copied().unwrap_or_default()
    } else {
        mine.wear
    };
    let wear = wear.of_car();
    // What it really is, which also says where seats and dashboard are.
    let cabin = if taken { Cabin::at(w, w.ride, kind) } else { kind.into() };
    if *shown == Some((cabin, who, plate, look.paint, which, wear)) {
        return;
    }
    *shown = Some((cabin, who, plate, look.paint, which, wear));
    let paint = match v.kind {
        Kind::Own(car) if taken => rides::own_paint(car, v.color),
        _ => look.paint.unwrap_or(garage::paint(kind)),
    };
    let lowrider = if taken { crew::ride(w, w.ride) } else { None };
    // Neither somebody's own nor a legend.
    let from_traffic = taken && rides::from_the_road(kind) && !matches!(v.kind, Kind::Own(_) | Kind::Legend(_));
    let (body, wheels) = if let Some(lowrider) = lowrider {
        (lowrider, crew::wheels())
    } else if from_traffic {
        (rides::driven(v.kind, v.color), rides::wheels(v.kind, v.color))
    } else {
        (trim::body(kind, paint, wear), trim::turning(kind, wear))
    };
    let (posts, body) = match rides::front_posts(cabin, &body) {
        Some((posts, rest)) => (Some(posts), rest),
        None => (None, body),
    };
    let bike = kind.is_bike();
    for e in &old {
        commands.entity(e).despawn();
    }
    let lifted = lift::Lifted(tuning::raise(kind, wear).map(|_| kind));
    let under = shade::Of(if from_traffic { v.kind } else { Kind::Own(kind) }, v.color, wear);
    let fit = garage::fit(cabin.kind);
    let car = commands
        .spawn((
            PlayerCar,
            (under, lifted),
            Mesh3d(meshes.add(body.build())),
            wear::Whole(body),
            MeshMaterial3d(look.ink.clone()),
            Transform::default(),
        ))
        .with_children(|car| {
            car.spawn(headlights(kind));
            for side in [-1.0, 1.0] {
                if kind == CarKind::Police {
                    let (middle, apart) = garage::SIREN;
                    car.spawn((
                        Mesh3d(meshes.add(siren::lens(side).build())),
                        MeshMaterial3d(look.ink.clone()),
                        Transform::from_translation(middle + Vec3::X * side * apart)
                            .with_scale(Vec3::ZERO),
                        NotShadowCaster,
                        Strobe(side),
                        siren::Lens(side),
                    ));
                }
            }
            flame::light_up(car, None, &fire);
            for (i, (home, wheel)) in wheels.into_iter().enumerate() {
                let looks = spun::looks(&mut meshes, &wheel, home.x);
                car.spawn((
                    Mesh3d(looks[0].clone()),
                    MeshMaterial3d(look.ink.clone()),
                    Transform::from_translation(home),
                    // A bike's back wheel comes second, and counts as the left one.
                    RoadWheel { which: if bike { i * 2 } else { i }, home, steers: i < if bike { 1 } else { 2 }, looks },
                ));
            }
            if let Some(bars) = trim::bars(kind, paint, wear) {
                let whole = car.target_entity();
                car.spawn((Mesh3d(meshes.add(bars.build())), MeshMaterial3d(look.ink.clone()), Transform::default(), Bars))
                    .with_children(|bars| {
                        for (legs, shape) in [true, false].into_iter().zip(bikes::unsprung(kind).into_iter().flatten()) {
                            let part = (Mesh3d(meshes.add(shape.build())), MeshMaterial3d(look.ink.clone()), Transform::default(), Unsprung(legs));
                            if legs {
                                bars.spawn(part);
                            } else {
                                bars.commands().spawn((part, ChildOf(whole)));
                            }
                        }
                        let mut needle = Shape::new();
                        needle.glowing().cube(Vec3::Y * 0.02, Vec3::new(0.006, 0.05, 0.002), ACCENT);
                        bars.spawn((
                            Mesh3d(meshes.add(needle.build())),
                            MeshMaterial3d(look.ink.clone()),
                            bikes::needle(kind, 0.0, 0.0),
                            NotShadowCaster,
                            Needle,
                        ));
                    });
            }
            if let Some(posts) = posts {
                car.spawn((Mesh3d(meshes.add(posts.build())), MeshMaterial3d(look.ink.clone()), Transform::default(), Visibility::Hidden, Inside::Posts));
            }
            car.spawn((cabin.frame(), Visibility::default())).with_children(|car| {
            let mut part = |shape: Shape, place: Vec3, part: Inside| {
                car.spawn((
                    Mesh3d(meshes.add(shape.build())),
                    MeshMaterial3d(look.ink.clone()),
                    Transform::from_translation(place),
                    Visibility::Hidden,
                    part,
                ));
            };
            let eye = fit.eye;
            let (own, lap, limbs) = seat::lap(cabin, &who);
            if bike {
                part(bikes::switches(kind), Vec3::ZERO, Inside::Steering);
                part(bikes::clock(kind), Vec3::ZERO, Inside::Clock);
            } else {
                part(garage::cabin(cabin, trim::paint(wear, cabin.paint), &own.weight()), eye, Inside::Cabin);
                part(panels::wheels::bare(cabin), eye + garage::steering(cabin.kind), Inside::Steering);
            }
            part(lap, Vec3::ZERO, Inside::Lap);
            for (joint, limb) in limbs {
                part(limb, Vec3::ZERO, Inside::Limb(joint));
            }
            for (shows, hands) in Shows::ALL.into_iter().zip(own.hands(&who).into_iter().flatten()) {
                for (side, mut hand) in [-1.0, 1.0].into_iter().zip(hands) {
                    hand.brighten();
                    part(hand, Vec3::ZERO, Inside::Hand(side, shows));
                }
            }
            for i in (0..2).filter(|_| !bike) {
                part(rear::pedal(cabin, i), rear::pressed(cabin, i, 0.0).translation, Inside::Pedal(i));
            }
            for (gauge, which) in panels::gauges(cabin).into_iter().zip([Inside::Revs, Inside::Speed]).filter(|_| !bike) {
                part(panels::needle(&gauge), eye + gauge.shows(0.0).translation, which);
            }
            if panels::digital::has(kind) {
                crate::cluster::spawn(car, &mut meshes, &look.ink, eye);
            }
            car.spawn(own);
            });
        })
        .id();
    let colors = (cabin, paint);
    let driver = seat::spawn_driver(&mut commands, &mut meshes, &look.ink, colors, &who, (plate, wear), car, 0);
    commands.entity(driver).insert((Inside::Driver, seat::Me));
}

// ---------------------------------------------------------------- Movement

type Only<T> = (With<T>, Without<TrafficBody>);

/// Where the player's car is. It leans out of the turn, dives under the brakes
/// and squats when it pulls away. One that is low sits a little different: see `tuning::Lows`.
pub fn pose(w: &sim::World) -> Transform {
    let car = &w.car;
    if let Some(t) = car.tumble.as_ref().filter(|_| w.road.tumbles()) {
        return crate::tumbling::place(w.road, car.kind, (car.x, car.fall.y, car.s), car.heading(), &t.tilt) * Transform::from_rotation(lean(car, 1.0));
    }
    if car.balance().flying {
        return bikes::flying(w.road, car) * Transform::from_rotation(lean(car, 1.0));
    }
    let (y, tilt) = if w.road == Road::PuttPalace {
        palace::riding(car.kind, sim::Vec3 { x: car.x, y: car.fall.y, s: car.s }, car.heading())
    } else if w.road.hilly() && car.fall.y >= 0.0 {
        quarry::riding(w.road, car)
    } else {
        (car.fall.y, dive(car.fall.y))
    };
    Transform::from_translation(at(w.road, car.x, y, car.s))
        .with_rotation(lying(w.road, car.s, car.heading()) * tilt)
        * Stance::of(car).place(car.kind)
        * car.tumble.map_or(Transform::IDENTITY, |t| crate::tumbling::leans(car.kind, &t.tilt))
        * Transform::from_rotation(lean(car, 1.0))
}


/// Nose first over the edge of the hole, and flat again at the bottom.
pub fn dive(y: f32) -> Quat {
    let down = (-y / sim::HOLE_DEPTH).clamp(0.0, 1.0);
    Quat::from_rotation_x(-1.6 * down * (1.0 - down))
}

/// How the body sits on its springs, which are shorter with `short` below 1.
fn lean(car: &sim::Car, short: f32) -> Quat {
    if car.kind.is_bike() {
        // See `springs`.
        return Quat::IDENTITY;
    }
    // The same springs that move the weight about on the tires: soft ones give more.
    let soft = (10.0 / car.kind.spec().springs).clamp(0.7, 1.7) * short;
    Quat::from_rotation_z((car.pull.1 * 0.0045 * soft).clamp(-0.10, 0.10))
        * Quat::from_rotation_x((car.pull.0 * 0.003 * soft).clamp(-0.06, 0.06) + car.launch * 0.03)
        * wear::sag(&car.damage)
}

/// Three amber lamps light up one by one, then all turn green. Not behind the menus, where they would hang behind the logo.
fn start_lamps(game: Res<Game>, mut lamps: Query<(&StartLamp, &mut Visibility)>, mut gates: Query<&mut Visibility, (With<StartGate>, Without<StartLamp>)>) {
    let w = &game.world;
    let lit = match w.phase {
        Phase::Ready(left) if left <= sim::COUNTDOWN => (sim::COUNTDOWN - left) as usize + 1,
        _ => 0,
    };
    let go = matches!(w.phase, Phase::Playing) && w.clock < 4.0 && !game.backdrop;
    let lit = if game.backdrop { 0 } else { lit };
    for mut v in &mut gates {
        v.set_if_neq(if game.backdrop { Visibility::Hidden } else { Visibility::Inherited });
    }
    for (lamp, mut v) in &mut lamps {
        let on = if lamp.1 { go } else { !go && lamp.0 < lit };
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// The camera on the way round the cars on the grid: where it is, what it looks at and
/// how wide it sees. `rolling` if they drive already. Ends exactly where `last` is, right behind the car.
fn intro_shot(road: Road, rolling: bool, car: &sim::Car, left: f32, last: (Vec3, Vec3), arrivals: bool) -> (Vec3, Vec3, f32) {
    let done = 1.0 - (left / sim::INTRO).clamp(0.0, 1.0);
    let part = |from: f32, to: f32| ((done - from) / (to - from)).clamp(0.0, 1.0);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (front, middle) = if rolling { (car.s, 0.0) } else { (road.front_row(), sim::TEE_X + LANE_WIDTH / 2.0) };
    let spot = |x: f32, y: f32, ahead: f32| at(road, x, y, front + ahead);
    // The driver's face, and a point this far from it: right, up and ahead.
    let (spec, seat) = (car.kind.spec(), garage::fit(car.kind).eye);
    let face = |x: f32, y: f32, ahead: f32| {
        at(road, car.x + seat.x + x, seat.y + y, car.s - seat.z + ahead)
    };
    if arrivals && done < 0.50 {
        // Somebody makes an entrance: all of the grid from the front, until everybody stands.
        let t = part(0.0, 0.50);
        let (eye, aim) = (spot(middle + 4.4 - 1.4 * t, 1.5 + 0.7 * t, 12.5 - 1.5 * t), spot((middle + car.x) / 2.0, 3.2 - 1.9 * ease(t), -5.0));
        return (eye, aim, 54.0 - 8.0 * ease(t));
    }
    if done < 0.36 {
        // Past the front bumpers and in on the driver, looking down over the steering wheel.
        let t = part(0.0, 0.36);
        let nose = spec.half_length + seat.z;
        let eye = spot(middle + 4.6, seat.y + 0.5, 8.0).lerp(face(0.5, 0.45, nose + 2.6), ease(t));
        (eye, spot(middle, seat.y - 0.3, 0.0).lerp(face(0.1, -0.2, 0.0), ease(t)), 40.0 - 6.0 * t)
    } else if done < 0.68 {
        // Up the side of the cars to the driver's window. The outer column is seen from
        // the outside, because there is a car on its other side. No further out than the
        // center line, or oncoming traffic would drive through the camera.
        let t = part(if arrivals { 0.50 } else { 0.36 }, 0.68);
        let side = if car.x < middle { -1.0 } else { 1.0 };
        let out = side * (spec.half_width + 0.95) - seat.x;
        let eye = face(out, 0.25, -13.0).lerp(face(out, 0.15, 2.6), 1.0 - (1.0 - t).powi(2));
        (eye, face(0.0, -0.25, 1.5 * (1.0 - t)), 44.0)
    } else {
        // Down over the waiting traffic to behind the car.
        let t = ease(part(0.68, 1.0));
        let (eye, aim) = (spot(middle + 3.0, 17.0, -58.0), spot(middle, 2.0, 12.0));
        (eye.lerp(last.0, t), aim.lerp(last.1, t), 50.0)
    }
}

/// During the introduction everyone looks at the cars from outside.
pub fn view(game: &Game, settings: &Settings) -> View {
    let chase = game.wreck.is_some() || game.intro().is_some() || game.ending().is_some() || game.guest.is_some() || game.onlooker || game.film.is_rolling() || game.world.foot.is_some();
    if chase { View::Chase } else { settings.view }
}

/// What the driver's own hands have to say. The last of it stays until they are back at the wheel.
struct Says {
    act: seat::Act,
    t: f32,
    /// How far they have gone from there, 0..1.
    gone: f32,
    /// Which of them hold on nevertheless.
    busy: [bool; 2],
}

impl Default for Says {
    fn default() -> Self {
        Self { act: seat::Act::Drive, t: 0.0, gone: 0.0, busy: [false; 2] }
    }
}

/// Shows what the driver sees, and moves the steering wheel, arms and needles.
fn inside(
    game: Res<Game>,
    (time, emotes): (Res<Time<Real>>, Res<crate::emotes::Emotes>),
    mut says: Local<Says>,
    controls: Res<Controls>,
    settings: Res<Settings>,
    (mut own, mut limbs, me): (Query<&mut seat::Own>, ResMut<seat::Limbs>, Query<&seat::Driver, With<seat::Me>>),
    mut parts: Query<(&Inside, &mut Transform, &mut Visibility)>,
) {
    let w = &game.world;
    let (car, view) = (&w.car, view(&game, &settings));
    let kind = Cabin::mine(w).kind;
    let eye = garage::fit(kind).eye;
    let turned = Quat::from_rotation_x(-garage::TILT) * Quat::from_rotation_z(-controls.turned);
    let shares = seat::dials(car.kind, car.revs, car.speed);
    let bike = car.kind.is_bike();
    let bars = bikes::steer(car.kind, car.steered);
    // Tricks of the car take both hands.
    let shown = emotes.me.as_ref().filter(|s| s.trick().is_none() && w.foot.is_none());
    if let Some(shown) = shown {
        (says.act, says.t) = shown.act();
    }
    let dt = time.delta_secs();
    says.gone = (says.gone + if shown.is_some() { dt * 5.0 } else { dt * -5.0 }).clamp(0.0, 1.0);
    let gone = says.gone * says.gone * (3.0 - 2.0 * says.gone);
    let within = matches!(view, View::Cockpit | View::Dash);
    // From in here it is the hand next to the passenger that says something, and from outside the one at the window.
    says.busy = if within && gone > 0.0 {
        says.act.busy(true, seat::inner(kind))
    } else {
        me.iter().next().map_or([false; 2], |driver| driver.act.busy(false, 1.0))
    };
    limbs.grip.step(controls.turned, says.busy, dt);
    limbs.feet.step(game.pressed.0, game.pressed.1, dt);
    let mut places = [Transform::IDENTITY; JOINTS];
    let mut hands = [Shows::Shut; 2];
    if within && let Some(mut own) = own.iter_mut().next() {
        own.follow(limbs.grip, limbs.feet, car.steered);
        if !bike {
            places = own.legs();
        }
        for (i, (arm, forearm, hand, side)) in ARMS.into_iter().enumerate() {
            let (mut wrist, mut way) = own.holds(side);
            let away = seat::own(says.act, says.t, side, seat::inner(kind), wrist - eye, car.kind == CarKind::Bogetta).filter(|_| gone > 0.0);
            if let Some((to, turned)) = away {
                (wrist, way) = (wrist.lerp(eye + to, gone), way.slerp(turned, gone));
                hands[i] = if gone > 0.3 { seat::hand_of(says.act) } else { Shows::Open };
            } else if limbs.grip.hand(side).1 > 0.35 && !bike {
                hands[i] = Shows::Open;
            }
            for (joint, place) in [arm, forearm, hand].into_iter().zip(own.arm(side, wrist, way)) {
                places[joint as usize] = place;
            }
        }
    }
    for (part, mut t, mut visible) in &mut parts {
        let on = match part {
            Inside::Hand(side, shows) => within && *shows == hands[usize::from(*side > 0.0)],
            Inside::Driver | Inside::Posts => !view.on_board(),
            _ => within,
        };
        visible.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        match *part {
            Inside::Steering if bike => *t = bars,
            Inside::Clock => *t = bikes::ahead(car.kind, car.steered),
            Inside::Steering => t.rotation = turned,
            Inside::Limb(joint) if on => *t = places[joint as usize],
            Inside::Hand(side, _) if on => *t = places[ARMS[usize::from(side > 0.0)].2 as usize],
            Inside::Pedal(i) if on => t.rotation = rear::pressed(Cabin::mine(w), i, limbs.feet.down[i]).rotation,
            Inside::Revs => t.rotation = Quat::from_rotation_z(garage::gauge_angle(shares[0])),
            Inside::Speed => {
                t.rotation = Quat::from_rotation_z(garage::gauge_angle(shares[1]));
            }
            _ => {}
        }
    }
}

/// Nobody can touch a car that is back after a crash, and it blinks to say so. The same goes for a moment when
/// somebody gets in, but there it would look like a fault.
#[derive(Default)]
struct Shield {
    quiet: bool,
    before: (bool, f32),
}

impl Shield {
    fn shows(&mut self, on_foot: bool, left: f32) -> bool {
        let (walked, was) = std::mem::replace(&mut self.before, (on_foot, left));
        if on_foot {
            self.quiet = true;
        } else if left <= 0.0 || left > was && !walked {
            self.quiet = false;
        }
        !self.quiet && left > 0.0
    }
}

/// How high the marks of tires lie over a road.
pub const MARK: f32 = 0.022;

fn place(
    game: Res<Game>,
    doors: Res<crate::doors::swing::Doors>,
    settings: Res<Settings>,
    mut car: Single<
        (&mut Transform, &mut Visibility, &shade::Of),
        (Only<PlayerCar>, Without<BallMesh>, Without<BallMarker>, Without<RoadWheel>),
    >,
    mut ball: Single<&mut Transform, (Only<BallMesh>, Without<BallMarker>)>,
    mut marker: Single<&mut Transform, (Only<BallMarker>, Without<BallMesh>)>,
    mut wheels: Query<
        (&mut Transform, &mut Mesh3d, &RoadWheel),
        (Only<RoadWheel>, Without<Bars>, Without<Needle>, Without<BallMesh>, Without<BallMarker>),
    >,
    mut traffic: Query<(&TrafficBody, &mut Transform, &mut Visibility)>,
    mut bars: Query<&mut Transform, (Only<Bars>, Without<Needle>, Without<BallMesh>, Without<BallMarker>, Without<PlayerCar>)>,
    mut needles: Query<&mut Transform, (Only<Needle>, Without<BallMesh>, Without<BallMarker>, Without<PlayerCar>)>,
    (hop, look, mut lows, mut springs): (Res<tricks::Hop>, Res<Look>, ResMut<Lows>, ResMut<Springs>),
    mut unsprung: Query<(&mut Transform, &Unsprung), (Without<Bars>, Without<Needle>, Without<BallMesh>, Without<BallMarker>, Without<PlayerCar>, Without<RoadWheel>, Without<TrafficBody>)>,
    // The front and back wheels, and when that was.
    mut rolled: Local<([spun::Roll; 2], f32)>,
    mut shield: Local<Shield>,
) {
    let w = &game.world;
    let (transform, visible, shade::Of(_, _, wear)) = &mut *car;
    // The wheels stay on the road while the body moves on its springs.
    let sits = Sits::of(w.car.kind, *wear);
    let (long, short) = (lean(&w.car, 1.0), lean(&w.car, sits.soft()));
    let level = short.inverse();
    let presses = wheels.iter().map(|(_, _, wheel)| (level * wheel.home - wheel.home).y).fold(0.0, f32::max);
    // A lifted one leans around its axles instead of the road, or they would slide about under it.
    let axles = Transform::from_xyz(0.0, sits.pivot(), 0.0);
    let less = Transform::from_rotation(long.inverse()) * axles * Transform::from_rotation(short) * tuning::down(sits.pivot());
    let upright = axles * Transform::from_rotation(level) * tuning::down(sits.pivot());
    let low = sits.settle(w.road, w.car.kind, &(pose(w) * less), w.car.s, presses);
    let passed = (w.time - rolled.1).clamp(0.0, 0.1);
    rolled.1 = w.time;
    springs.own.step(w.car.kind, *wear, Felt::of(w.road, &w.car), passed);
    // All of a car goes down alike, and its wheels up by as much. A bike has a fork and an arm for that.
    let sinks = if w.car.kind.is_bike() { 0.0 } else { springs.own.low() };
    let less = less * springs.own.body(w.car.kind);
    lows.set(w, w.ride, low, sinks);
    lows.own = less * tuning::down(low + sinks);
    springs.own.follow(w.road, &(pose(w) * less), w.car.s);
    let gives = springs.own.reach;
    **transform = pose(w) * less * hop.now * tuning::down(low + sinks);
    let shielded = shield.shows(w.foot.is_some(), w.invulnerable);
    let blink = w.phase == Phase::Playing && shielded && w.invulnerable > 0.3 && (w.clock > 5.0 || w.cut.is_some_and(|run| run.number > 0))
        && !view(&game, &settings).on_board();
    // Whoever watches others in Cut Up goes along with them.
    let away = w.is_cut_up() && game.spectates.is_some();
    **visible = if w.foot.is_some() || away || game.onlooker || blink && (w.time * 3.0) as i32 % 2 == 0 {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    // Locked wheels don't roll, and spinning ones roll faster than the road goes by.
    let down = Transform::from_isometry(hop.now.to_isometry().inverse());
    let forward = w.car.speed * w.car.drift.cos();
    for (roll, speed) in rolled.0.iter_mut().zip([forward, forward + w.car.spun]) {
        roll.on(speed / 0.35, passed);
    }
    let kind = w.car.kind;
    let handlebars = bikes::steer(kind, w.car.steered);
    bars.iter_mut().for_each(|mut t| *t = handlebars);
    let (slides, hubs) = (bikes::slides(kind, gives), bikes::hubs(kind, gives));
    for (mut t, Unsprung(legs)) in &mut unsprung {
        *t = slides[usize::from(!legs)];
    }
    let share = w.car.speed.abs() / kind.spec().boost_top_speed;
    needles.iter_mut().for_each(|mut t| *t = bikes::needle(kind, w.car.steered, share));
    for (mut t, mut mesh, wheel) in &mut wheels {
        let roll = rolled.0[usize::from(!wheel.steers)];
        let want = &wheel.looks[roll.look];
        if mesh.0 != *want {
            mesh.0 = want.clone();
        }
        let steered = if wheel.steers { -w.car.steered } else { 0.0 };
        let home = if kind.is_bike() { hubs[usize::from(!wheel.steers)] } else { wheel.home };
        let stands = sits.wheel(home, !wheel.steers, 0.0);
        t.translation = upright * stands.translation;
        let turn = if kind.is_bike() && wheel.steers { handlebars.rotation } else { Quat::from_rotation_y(steered) };
        t.rotation = level
            * turn
            * stands.rotation
            * Quat::from_rotation_x(-roll.angle);
        t.scale = Vec3::ONE;
        if let Some((down, size)) = wear::flat(&w.car.damage, wheel.which) {
            t.translation -= level * Vec3::Y * wheel.home.y * down;
            t.scale = size;
        }
        *t = tuning::down(-sits.rides(low) - sinks) * down * *t;
    }

    // Rolls the way it moves.
    let way = facing(w.road, w.ball.pos.s, w.ball.vel.x.atan2(w.ball.vel.s));
    let speed = w.ball.vel.x.hypot(w.ball.vel.s);
    let spin = Quat::from_axis_angle(way * Vec3::NEG_X, speed * 0.012);
    let shown = w.ball_shown();
    ball.translation = at(w.road, shown.x, shown.y, shown.s);
    ball.rotation = (spin * ball.rotation).normalize();
    let size = marker_size(w);
    let bob = (w.time * 5.0).sin() * 0.15 * size;
    marker.translation = ball.translation + Vec3::Y * (1.4 + size * 0.5 + bob);
    if w.road == Road::PuttPalace {
        // Over the roof that the ball is under.
        let roofs = sim::putt::hole_at(shown.s).roofs.iter().filter(|r| r.area.has(shown.x, shown.s) && shown.y < r.top);
        marker.translation.y = roofs.fold(marker.translation.y, |y, r| y.max(r.top + 0.3 + bob));
    }
    marker.scale = Vec3::splat(size);
    let hole = sim::putt::hole_at(shown.s);
    let pit = hole.pits.iter().any(|p| p.has(shown.x, shown.s));
    if w.road == Road::PuttPalace && shown.y < if pit { 0.0 } else { hole.floor(shown.x, shown.s) } - 0.2 {
        // It is in the cup or in a pit.
        marker.scale = Vec3::ZERO;
    }
    // Races have no ball.
    ball.scale = Vec3::splat(if w.mode == Mode::Golf && !game.onlooker { 1.0 } else { 0.0 });
    if w.mode == Mode::Race || game.onlooker || game.film.is_rolling() {
        marker.scale = Vec3::ZERO;
    }
    marker.rotation = Quat::from_rotation_y(w.time * 2.0);

    for (body, mut t, mut v) in &mut traffic {
        let near = w.shown(body.0).filter(|b| (-80.0..1500.0).contains(&(b.s - w.car.s)))
            .filter(|b| !crate::highway::in_the_way(&game, b, w.loose_at(body.0).is_some()));
        v.set_if_neq(if near.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some(b) = near else { continue };
        let (y, tilt) = if w.road == Road::PuttPalace {
            palace::riding(w.traffic.vehicles[body.0].kind.car(), sim::Vec3 { x: b.x, y: b.y, s: b.s }, b.yaw)
        } else if w.road.hilly() && b.y >= 0.0 {
            (b.y, quarry::tilt(w.road, sim::Vec3 { x: b.x, y: b.y, s: b.s }, b.yaw, 0.0))
        } else {
            (b.y, dive(b.y))
        };
        t.translation = at(w.road, b.x, y, b.s);
        t.rotation = lying(w.road, b.s, b.yaw) * tilt;
        t.scale = Vec3::ONE;
        if let Some(l) = w.loose_at(body.0) {
            // Rolls over its side, not through the road.
            let bike = w.is_bike(body.0 as u32);
            let roll = if bike { l.roll * (1.0 - doors.picked_up(body.0 as u32)) } else { l.roll };
            let (sin, cos) = roll.sin_cos();
            let height = w.traffic.vehicles[body.0].kind.size().1;
            t.translation.y += if bike {
                bikes::lifted(w.traffic.vehicles[body.0].kind.car(), roll)
            } else {
                sin.abs() * b.half_width + (-cos).max(0.0) * height
            };
            t.rotation *= Quat::from_rotation_z(-roll);
            if !bike && w.road.tumbles() && b.y >= 0.0 {
                *t = crate::tumbling::empty(w.road, &b, l.roll, w.traffic.vehicles[body.0].kind.car());
            }
            // Shrinks away when the wreck is cleared.
            let left = l.wrecked.map_or(1.0, |s| (sim::Loose::CLEARED - s) / 0.3);
            t.scale = Vec3::splat(left.clamp(0.0, 1.0));
        }
        let Some(wear) = body.0.checked_sub(w.own(0) as usize).and_then(|slot| look.wears.get(slot)) else { continue };
        let kind = w.traffic.vehicles[body.0].kind.car();
        let low = Sits::of(kind, *wear).settle(w.road, kind, &t, b.s, 0.0);
        lows.set(w, body.0 as u32, low, 0.0);
        *t = *t * tuning::down(low);
    }
}

/// The headlights of the player's car. Only dark courses show them: `headlights` in `living.wesl`
/// makes two beams of this one lamp.
#[derive(Component)]
struct Headlights;

fn headlights(kind: CarKind) -> impl Bundle {
    let spec = kind.spec();
    // A radius of 10 and more says that it is headlights, and the rest how far off the middle they are.
    // The range isn't how far they shine.
    let light = PointLight { range: 3.0, radius: 10.0 + spec.half_width * 0.68, shadow_maps_enabled: false, ..default() };
    (Headlights, light, Transform::from_xyz(0.0, 0.7, -spec.half_length))
}

/// The engine tells the shader no direction for such a lamp, so its color says where it points. From behind the car
/// one looks along the beams, and from inside they would be a narrow strip of the road. The green says that it is so.
fn aim(game: Res<Game>, settings: Res<Settings>, mut lamps: Query<(&mut PointLight, &GlobalTransform), With<Headlights>>) {
    let inside = f32::from(matches!(view(&game, &settings), View::Cockpit | View::Dash | View::Hood));
    for (mut light, place) in &mut lamps {
        let ahead = place.forward();
        light.color = Color::linear_rgb(ahead.x, inside, ahead.z);
    }
}

/// Whether the lamp on this side of any police car shines: first the left one, then the right one. Both together flash
/// 1.5 times a second, which is as fast as anything here may.
pub fn flashes(time: f32, side: f32) -> bool {
    ((time * 0.75).fract() < 0.5) == (side < 0.0)
}

fn strobe(game: Res<Game>, signals: Res<Signals>, mut lamps: Query<(&Strobe, &mut Transform)>) {
    for (lamp, mut t) in &mut lamps {
        t.scale = Vec3::splat(f32::from(signals.siren && flashes(game.world.time, lamp.0)));
    }
}

fn trail(
    game: Res<Game>,
    settings: Res<Settings>,
    mut history: Local<VecDeque<Vec3>>,
    mut last: Local<f32>,
    mut aside: Local<(Aside<VecDeque<Vec3>>, Aside<f32>)>,
    eye: Single<&Transform, (With<Eye>, Without<TrailDot>)>,
    mut dots: Query<(&TrailDot, &mut Transform, &mut Visibility)>,
) {
    let clip = game.film.clip();
    aside.0.turn(clip, &mut history);
    aside.1.turn(clip, &mut last);
    if game.film.is_replay() {
        return;
    }
    let w = &game.world;
    let shown = w.ball_shown();
    let here = at(w.road, shown.x, shown.y, shown.s);
    // A restart or a dropped ball breaks the trail.
    if w.time < *last || history.front().is_some_and(|p| p.distance(here) > if w.road == Road::PuttPalace { 8.0 } else { 60.0 }) {
        history.clear();
        *last = 0.0;
    }
    if w.time - *last > 0.022 {
        *last = w.time;
        history.push_front(here);
        history.truncate(TRAIL + 2);
    }
    let speed = (w.ball.vel.s.hypot(w.ball.vel.x) / 60.0).clamp(0.0, 1.0);
    let size = BALL_RADIUS * 0.62;
    let wear = settings.worn(w.own_kind()).wear;
    let bought = wear.on(Shelf::Trail).is_some();
    // A comet has a tail of its own.
    let bare = !bought && wear.has("ball_comet");
    for (dot, mut t, mut v) in &mut dots {
        let fade = 1.0 - dot.0 as f32 / TRAIL as f32;
        match history.get(dot.0 + 2) {
            Some(&p) if speed > 0.25 && !bare => {
                *t = trim::trail_place(p, history[dot.0 + 1], size * fade * speed, eye.translation, bought);
                v.set_if_neq(Visibility::Inherited);
            }
            _ => _ = v.set_if_neq(Visibility::Hidden),
        }
    }
}

fn burst(
    time: Res<Time<Real>>,
    look: Res<Look>,
    mut game: ResMut<Game>,
    (session, repairs, lows): (Res<crate::net::Session>, Res<crate::mend::Repairs>, Res<Lows>),
    mut air: ResMut<Puffs>,
    mut shards: Query<(&mut Shard, &mut Transform, &mut Mesh3d, &mut Visibility)>,
    mut count: Local<i32>,
    mut due: Local<f32>,
) {
    let dt = time.delta_secs().min(0.05);
    let pace = game.pace();
    // Fewer puffs in slow motion, and none in a still picture.
    *due = (*due + pace).min(1.0);
    let now = *due >= 1.0;
    if now {
        *due = 0.0;
    }
    let w = &game.world;
    let ball = at(w.road, w.ball.pos.x, w.ball.pos.y, w.ball.pos.s);
    let car = pose(w).translation + Vec3::Y * 0.7;
    let way = facing(w.road, w.car.s, w.car.yaw);
    let mut jobs = Vec::new();
    // Where, how many, color, size, spread, drift, seconds, and how it rises.
    let mut clouds = Vec::new();
    let body = pose(w) * lows.own;
    for b in &game.bursts {
        // Where, how many, mesh, size, spread, drift, seconds, gravity.
        let ahead = way * Vec3::new(0.0, 6.0, -w.car.speed * 1.05);
        jobs.push(match b {
            Burst::BallHit(v) => (ball, 10 + (v / 5.0) as usize, &look.cream, 0.22, 13.0, ahead, 0.45, 18.0),
            Burst::BallTraffic => (ball, 12, &look.pink, 0.2, 10.0, way * Vec3::new(0.0, 5.0, -30.0), 0.5, 18.0),
            Burst::Crash => {
                clouds.push((car, 20, puffs::SMOKE, 0.95, 8.0, way * Vec3::new(0.0, 5.0, -8.0), 0.9, -2.0));
                continue;
            }
            Burst::Thrown => {
                clouds.push((car, 12, puffs::SMOKE, 0.6, 5.0, Vec3::Y * 2.0, 0.7, -3.0));
                continue;
            }
            &Burst::Struck(right, forward, v) => {
                let spec = w.car.kind.spec();
                let at = Vec3::new(right * spec.half_width, 0.6, -forward * spec.half_length);
                (body * at, 6 + (v / 2.0) as usize, &look.gold, 0.13, 8.0, ahead, 0.4, 20.0)
            }
            &Burst::LostPanel(part) => {
                (body * wear::spot(w.car.kind, part), 5, &look.scrap, 0.62, 6.0, way * Vec3::new(0.0, 6.0, -w.car.speed * 0.8), 1.8, 16.0)
            }
            Burst::Bump => (car, 8, &look.gold, 0.12, 9.0, ahead, 0.35, 20.0),
            &Burst::Pileup(x, s, v) => {
                (at(w.road, x, 0.8, s), 6 + (v / 3.0) as usize, &look.gold, 0.13, 8.0, Vec3::Y * 5.0, 0.4, 20.0)
            }
        });
    }
    // Smoke, steam and sparks from every broken car: ours, the others' and those left behind.
    if now {
        let mine = (!w.car.damage.is_whole() && w.foot.is_none())
            .then_some((w.car.damage, w.car.kind, body, w.car.speed, w.car.misfiring, 1.0));
        let left = w.loose.iter().filter_map(|l| {
            let damage = l.empty?.damage;
            let kind = w.traffic.vehicles[l.vehicle as usize].kind.car();
            let place = Transform::from_translation(at(w.road, l.body.x, l.body.y, l.body.s));
            (!damage.is_whole()).then(|| (damage, kind, place.with_rotation(facing(w.road, l.body.s, l.body.yaw)), 0.0, false, repairs.smoke(l.vehicle)))
        });
        let others = session.remotes.iter().filter(|r| r.foot.is_none() && !r.damage.is_whole()).map(|r| {
            let place = Transform::from_translation(at(w.road, r.car.x, r.car.y, r.car.s));
            (r.damage, r.kind, place.with_rotation(facing(w.road, r.car.s, r.yaw + r.drift)), r.car_speed, false, 1.0)
        });
        let beat = (w.time * 60.0) as i32;
        let near = |place: &Transform| place.translation.distance(car) < 150.0;
        for (damage, kind, place, speed, misfires, hot) in mine.into_iter().chain(left).chain(others).filter(|b| near(&b.2)) {
            let on = place.rotation * Vec3::NEG_Z * speed;
            // A whiff, then a trail, then a column of steam.
            let (every, puff, size) = match damage.step(Part::Engine) {
                _ if damage.level(Part::Engine) >= sim::WORST => (5, puffs::SMOKE, 0.75),
                0 => (0, puffs::SMOKE, 0.0),
                1 => (14, puffs::SMOKE, 0.4),
                _ => (5, 0x5B4F6B, 0.6),
            };
            // Less and less of it while somebody sees to that.
            let every = (every as f32 / hot.max(0.05)) as i32;
            if every > 0 && beat % every == 0 {
                clouds.push((place * wear::spot(kind, Part::Engine), 1, puff, size, 0.8, Vec3::Y * 2.6 + on * 0.35, 1.2, 1.2));
            }
            if misfires && beat % 3 == 0 {
                let exhaust = Cabin::mine(w).exhaust();
                jobs.push((place * exhaust, 2, &look.gold, 0.2, 2.0, on * 0.8, 0.14, 0.0));
            }
            if speed.abs() < 8.0 || beat % 3 != 0 {
                continue;
            }
            // Rims and loose bumpers on the road.
            let dragging = |p: &Part| damage.step(*p) == 2 && wear::drags(kind, *p) && (p.is_tire() || matches!(p, Part::Nose | Part::Tail));
            for part in Part::ALL.into_iter().filter(dragging) {
                let at = wear::spot(kind, part).with_y(0.1);
                jobs.push((place * at, 1, &look.gold, 0.09, 2.5, on * 0.55 + Vec3::Y * 2.0, 0.28, 12.0));
            }
        }
    }
    let mut free = shards.iter_mut().filter(|(s, ..)| s.life <= 0.0);
    for (origin, n, mesh, size, spread, drift, span, gravity) in jobs {
        for _ in 0..n {
            let Some((mut shard, mut t, mut m, mut v)) = free.next() else { break };
            v.set_if_neq(Visibility::Inherited);
            *count = count.wrapping_add(1);
            let r = |k: i32| scatter(*count, k) * 2.0 - 1.0;
            shard.velocity = drift + Vec3::new(r(1), r(2), r(3)) * spread;
            shard.span = span * (0.7 + 0.3 * r(4).abs());
            shard.life = shard.span;
            shard.size = size * (0.6 + 0.6 * r(5).abs());
            shard.gravity = gravity;
            let (x, s) = on_road(w.road, origin, w.car.s);
            shard.floor = w.road.elevation(s) + w.road.floor(x, s);
            t.translation = origin;
            m.0 = mesh.clone();
        }
    }
    drop(free);
    for (at, n, color, size, spread, drift, span, rise) in clouds {
        for _ in 0..n {
            let (way, turn, grown) = (air.any_way(), air.chance() * std::f32::consts::PI, 0.9 + 0.3 * air.chance());
            air.throw(Puff {
                at,
                speed: drift + way * spread,
                rise,
                drag: 0.8,
                span: span * grown,
                size: (size * 0.35, size * 1.25 * grown),
                color,
                solid: 0.72,
                turn,
                ..default()
            });
        }
    }
    game.bursts.clear();
    for (mut shard, mut t, _, mut v) in &mut shards {
        if shard.life <= 0.0 {
            v.set_if_neq(Visibility::Hidden);
            continue;
        }
        shard.life -= dt;
        let gravity = shard.gravity;
        shard.velocity.y -= gravity * dt;
        t.translation += shard.velocity * dt;
        let left = (shard.life / shard.span).clamp(0.0, 1.0);
        t.scale = Vec3::splat(shard.size * left.sqrt());
        let floor = shard.floor + 0.05;
        let floor = if game.world.road == Road::PuttPalace {
            // Wherever it is by now, for that may be over the cup. What is far below the felt is gone.
            let here = palace::bottom(t.translation.x, -t.translation.z) + 0.05;
            if t.translation.y < here - 0.6 {
                shard.life = 0.0;
            }
            here
        } else {
            floor
        };
        if t.translation.y < floor {
            t.translation.y = floor;
            shard.velocity.y = shard.velocity.y.abs() * 0.4;
        }
    }
}

/// Which way the camera behind the car looks: a little towards where the car is going
/// in a slide, and round with the nose in a spin. A bike swings its back out in every other bend, and it is
/// only that which does, and not the picture.
fn follow(car: &sim::Car) -> f32 {
    let going = if car.speed < 0.0 { car.yaw + std::f32::consts::PI } else { car.yaw };
    let off = wrap(going - car.heading());
    let share = if car.kind.is_bike() { 1.0 } else { 0.55 } * ((2.0 - off.abs()) / 1.2).clamp(0.0, 1.0);
    car.heading() + off * share
}

/// Where the ball and the marker over it are in the picture: across, from and to down it, and
/// how wide.
fn ball_on_screen(w: &sim::World, eye: &Transform, projection: &Projection) -> Vec4 {
    let Projection::Perspective(p) = projection else { return Vec4::ZERO };
    let shown = w.ball_shown();
    let size = marker_size(w);
    let ball = eye.compute_affine().inverse().transform_point3(at(w.road, shown.x, shown.y, shown.s));
    if ball.z > -0.5 || w.mode == Mode::Race {
        return Vec4::ZERO;
    }
    let share = 0.5 / (-ball.z * (p.fov / 2.0).tan());
    let across = 0.5 + ball.x * share / p.aspect_ratio;
    let down = |y: f32| 0.5 - y * share;
    Vec4::new(across, down(ball.y + 1.4 + size * 1.5), down(ball.y), (BALL_RADIUS + 0.3 + size) * share)
}

/// Where a building or a rock over the road is that the ball flies behind: along the road, from, to, and between which
/// heights that far right of the middle.
pub type Over = (f32, f32, f32, fn(f32) -> Option<(f32, f32)>);

fn over(road: Road) -> &'static [Over] {
    match road {
        Road::LongDrive => &[fairway::HOUSE],
        Road::CoastBends => &[cliffs::EYE],
        Road::MidnightSpiral => &crate::spiral::night::CROWNS,
        Road::QuarryDrop => &quarry::giants::OVER,
        _ => &[],
    }
}

/// Behind those the marker comes to the near side, just as large and in the same place of the picture, or whoever has hit
/// a high ball would lose it there.
fn in_front(game: Res<Game>, eye: Single<&Transform, (With<Eye>, Without<BallMarker>)>, mut marker: Single<&mut Transform, With<BallMarker>>) {
    let (sight, high) = (marker.translation, marker.scale.x);
    if high == 0.0 {
        return;
    }
    // How much of the way to it is before the first thing that hides it.
    let hides = |&(s, front, back, solid): &Over| {
        let home = along(game.world.road, s).compute_affine().inverse();
        let (from, to) = (home.transform_point3(eye.translation), home.transform_point3(sight));
        // The sight of it goes in at one side and has to come out at the other.
        if from.z < front + 2.0 || to.z > front {
            return None;
        }
        let at = |z: f32| from.lerp(to, (from.z - z) / (from.z - to.z));
        let (a, b) = (at(front), at(back.max(to.z)));
        // As much of the arrow as is over its tip.
        let hidden = (0..=8).map(|i| a.lerp(b, i as f32 / 8.0)).any(|p| solid(p.x).is_some_and(|(low, top)| p.y + high > low && p.y < top));
        hidden.then(|| (from.z - front - 1.5) / (from.z - to.z))
    };
    if let Some(share) = over(game.world.road).iter().filter_map(hides).min_by(f32::total_cmp) {
        marker.translation = eye.translation.lerp(sight, share);
        marker.scale *= share;
    }
}

/// Traffic that the camera behind the car ends up in, such as a truck close behind, is not drawn until it is out again.
/// `place` shows it again with every frame.
fn stand_aside(
    game: Res<Game>,
    settings: Res<Settings>,
    still: Res<Still>,
    eye: Single<&Transform, With<Eye>>,
    mut traffic: Query<(&TrafficBody, &Transform, &mut Visibility), Without<Eye>>,
    mut last: Local<Option<usize>>,
) {
    let was = last.take();
    if settings.view.on_board() || still.0.is_some() {
        return;
    }
    for (body, place, mut shown) in &mut traffic {
        if *shown == Visibility::Hidden || place.translation.distance_squared(eye.translation) > 100.0 || place.scale.x < 0.1 {
            continue;
        }
        let Some(it) = game.world.traffic.vehicles.get(body.0) else { continue };
        let (wide, tall, long) = it.kind.size();
        // It doesn't come and go while the camera is just at its edge.
        let room = if was == Some(body.0) { 0.9 } else { 0.4 };
        let there = place.rotation.inverse() * (eye.translation - place.translation);
        if there.x.abs() < wide + room && there.z.abs() < long + room && there.y < tall + room {
            *shown = Visibility::Hidden;
            *last = Some(body.0);
        }
    }
}

/// Takes simpler shapes for the traffic that is far away. Whatever others gave it, such as dents or an open door, stays.
fn from_afar(
    mut look: ResMut<Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut hurry: Local<Option<bool>>,
    eye: Single<(&Transform, &Projection), With<Eye>>,
    mut bodies: Query<(&Transform, &Visibility, &mut Mesh3d), (With<TrafficBody>, Without<Eye>)>,
) {
    // Otherwise all that waits for new looks would find some with every frame.
    let look = look.bypass_change_detection();
    let mut keep = |look: &mut Look, which, [near, far]: [Mesh; 2]| {
        let versions = [look.bodies[&which].clone(), meshes.add(near), meshes.add(far)];
        look.afar.extend(versions.each_ref().map(|it| (it.id(), versions.clone())));
    };
    let simple = |(kind, style)| rides::afar(&rides::shape(kind, style)).map(|it| it.build());
    if *hurry.get_or_insert_with(|| std::env::args().any(|a| a == "--offscreen")) {
        // Pictures that are compared have to come out the same each time.
        let all = std::mem::take(&mut look.whole);
        let made = build_all(all.iter().map(|&which| move || simple(which)));
        all.into_iter().zip(made).for_each(|(which, it)| keep(look, which, it));
    } else if let Some((which, task)) = look.simpler.take_if(|(_, task)| task.is_finished()) {
        keep(look, which, block_on(task));
    } else if look.simpler.is_none() && let Some(which) = look.whole.pop() {
        // One after the other, as courses are laid by the same threads. It takes half a minute, and until then they are drawn whole.
        look.simpler = Some((which, aside(async move { simple(which) })));
    }
    let (eye, lens) = *eye;
    // Through a long lens everything is closer.
    let zoom = if let Projection::Perspective(lens) = lens { (lens.fov / 2.0).tan() / 30f32.to_radians().tan() } else { 1.0 };
    for (place, shown, mut mesh) in &mut bodies {
        let Some(versions) = look.afar.get(&mesh.id()).filter(|_| *shown != Visibility::Hidden) else { continue };
        let now = versions.iter().position(|it| *it == mesh.0).unwrap_or(0);
        let far = place.translation.distance(eye.translation) * zoom.min(1.0);
        // Not back and forth for one that stays that far ahead.
        let want = rides::AFAR.iter().enumerate().filter(|&(i, &(from, _))| far > if now > i { from * 0.93 } else { from }).count();
        if want != now {
            mesh.0 = versions[want].clone();
        }
    }
}

/// The marker grows with distance so it stays readable, and hides up close.
fn marker_size(w: &sim::World) -> f32 {
    let along = (w.ball.pos.s - w.car.s).abs();
    // The holes there are small and turn corners.
    let putts = w.road == Road::PuttPalace;
    let gap = if putts { along.hypot(w.ball.pos.x - w.car.x) } else { along };
    if gap < if putts { 14.0 } else { 25.0 } { 0.0 } else { 0.5 + gap * 0.014 }
}

/// With effects off nothing is blurred. How far everything moved, which only the blur asks for, isn't drawn then either.
fn blurs(mut commands: Commands, settings: Res<Settings>, eye: Single<(Entity, Has<MotionBlur>), With<Eye>>) {
    let (eye, blurred) = *eye;
    match (settings.effects.strength() > 0.0, blurred) {
        (true, false) => _ = commands.entity(eye).insert(MotionBlur { shutter_angle: 0.0, samples: 0 }),
        (false, true) => _ = commands.entity(eye).remove::<(MotionBlur, MotionVectorPrepass)>(),
        _ => {}
    }
}

fn camera(
    game: Res<Game>,
    settings: Res<Settings>,
    controls: Res<Controls>,
    time: Res<Time<Real>>,
    lows: Res<Lows>,
    (bass, still, arrivals, doors, playing, falls, session, emotes): (Res<Bass>, Res<Still>, Res<Arrivals>, Res<crate::doors::swing::Doors>, Res<table::Playing>, Res<Falls>, Res<crate::net::Session>, Res<crate::emotes::Emotes>),
    mut camera: Single<
        (&mut Transform, &mut Projection, Option<&mut MotionBlur>, &mut Print),
        (With<Eye>, Without<SkyDome>),
    >,
    mut sky: Single<&mut Transform, (With<SkyDome>, Without<Sea>)>,
    mut sea: Single<&mut Transform, (With<Sea>, Without<Eye>)>,
    mut smooth: Local<(f32, f32, f32, f32)>,
    (mut foot, mut caddie, mut climber, mut last): (Local<crate::foot::View>, Local<palace::View>, Local<quarry::View>, Local<Vec3>),
) {
    let car = &game.world.car;
    let view = view(&game, &settings);
    let dt = time.delta_secs().min(0.05);
    let (x, fov, look, glance) = &mut *smooth;
    let road = game.world.road;
    if game.film.cut {
        (*foot, *caddie, *fov) = default();
    }
    if road == Road::DivotDowns && (car.x - *x).abs() > sim::dirt::ASIDE - 3.0 {
        // Nobody went anywhere: from one way to the other the same place gets another number.
        *x += sim::dirt::ASIDE.copysign(car.x - *x);
    }
    // Follow smoothly, but jump when a respawn changes lanes. At a meet nobody is put anywhere, and they go fast this way too.
    let far = if game.world.is_meet() { 12.0 } else { 3.0 };
    let step = if game.film.cut || (car.x - *x).abs() > far { 1.0 } else { (dt * 9.0).min(1.0) };
    *x += (car.x - *x) * step;
    let effects = settings.effects.strength();
    // From the driver's seat things rush past by themselves.
    let (wide, rush) = if view.on_board() { (62.0, 0.12) } else { (54.0, 0.30) };
    let want = wide
        + settings.fov_offset
        + (car.speed.abs() * rush + if car.boosting { 30.0 * rush } else { 0.0 }) * effects.max(0.4);
    if *fov == 0.0 {
        *fov = want;
    }
    *fov += (want - *fov) * (dt * 4.0).min(1.0);

    let t = time.elapsed_secs();
    let shake = (game.shake * 0.18 + (car.speed / 95.0).powi(3) * 0.02) * effects;
    let jitter = Vec3::new((t * 71.0).sin(), (t * 93.0).cos(), 0.0) * shake + bass.thump(t) * effects;
    let (transform, projection, blur, print) = &mut *camera;
    // Bigger cars need a higher, longer view to see the ball past the roof.
    let fit = garage::fit(car.kind);
    let (height, back) = match view {
        View::Far => (fit.camera.0 * 1.35 + 1.2, fit.camera.1 * 1.5 + 2.5),
        _ => fit.camera,
    };
    // By the mouse wheel: along the line from the car to the camera, and closer than usual not into it.
    let zoom = controls.zoom.max(0.6);
    let (height, back) = (0.9 + (height - 0.9) * zoom, back * zoom);
    let target = 1.45 + (fit.camera.0 - 2.25) * 0.35;
    // Look where the car is going, a little into a slide, and into the next bend.
    let into_bend = wrap(heading(road, car.s + 14.0 * car.yaw.cos()) - heading(road, car.s));
    // That hides a slide, so not as much on a bike in one, and never on dirt.
    let slides = if !car.kind.is_bike() { 0.0 } else if road.is_dirt() { 1.0 } else { (car.drift.abs() / 0.25).min(1.0) };
    let want = follow(car) + into_bend * car.yaw.cos().abs() * (1.0 - 0.8 * slides);
    let quick = 6.0 + car.spin.abs() * 1.5;
    *look = wrap(*look + wrap(want - *look) * if game.film.cut { 1.0 } else { (dt * quick).min(1.0) });
    let hills = road.hilly() && !car.fall.caught();
    let (rise, way) = if hills { climber.follow(&game.world, *look, dt) } else { (0.0, lying(road, car.s, *look)) };
    // The car pulls away from the camera, and comes closer under the brakes, as its weight moves.
    let back = back + (car.pull.0 * 0.014).clamp(-0.25, 0.25) * effects;
    // The felt has hills, and the camera goes up and down them a little later than the car.
    let up = caddie.level(&game.world, dt) + rise;
    let mut eye = at(road, *x, up + height, car.s) + way * Vec3::Z * back;
    let mut aim = at(road, *x, up + target, car.s) + way * Vec3::NEG_Z * 14.0;
    if road != Road::PuttPalace && car.fall.caught() {
        // From up on the edge.
        eye += Vec3::Y * 2.5;
        aim = at(road, car.x, car.fall.y, car.s);
    }
    // Behind the menus nobody drives at a meet, so the camera looks around a little by itself.
    let sways = game.backdrop && game.world.is_meet();
    let glance_at = if sways { Vec2::new(0.55 * (t * 0.12).sin(), 0.0) } else { controls.glance };
    if glance_at != Vec2::ZERO {
        // Swings round the car, and looks at it instead of down the road.
        let middle = at(road, *x, up + 0.9, car.s);
        let rise = ((height - 0.9) / back).atan() + glance_at.y;
        let turned = way * Quat::from_rotation_y(-glance_at.x);
        let reach = back.hypot(height - 0.9);
        eye = middle + turned * Vec3::new(0.0, rise.sin(), rise.cos()) * reach;
        aim = aim.lerp(middle, (glance_at.length() / 0.6).min(1.0));
    }
    eye = foot.out(&game.world, at(road, *x, up + 0.9, car.s), eye, zoom, dt);
    // Over the ground, and under whatever hangs over the road.
    if road == Road::PuttPalace {
        (eye, aim) = caddie.behind(&game.world, (eye, aim), dt);
    } else if hills {
        eye = climber.behind(&game.world, up, eye, dt);
    } else {
        let (_, s) = on_road(road, eye, car.s);
        eye.y = eye.y.max(road.elevation(s) + 0.35);
    }
    if road != Road::PuttPalace {
        let (_, s) = on_road(road, eye, car.s);
        if let Some(top) = road.ceiling(s) {
            eye.y = eye.y.min(road.elevation(s) + top - 0.7);
        }
    }
    if road == Road::FinalApproach {
        let (x, s) = on_road(road, eye, car.s);
        eye.y = eye.y.min(airport::jet::headroom(&game.world, eye)).min(road.elevation(s) + airport::hall::headroom(x, s));
    }
    **transform = Transform::from_translation(eye + jitter)
        .looking_at(aim + jitter * 0.5, Vec3::Y)
        * Transform::from_rotation(Quat::from_rotation_z((-car.pull.1 * 0.0018 - car.balance().lean * 0.07) * effects));
    // The driver looks where the car is going: into the corner, or down the slide.
    let want = (car.steered * 0.35 - car.drift * 0.45 + into_bend * 0.5).clamp(-0.6, 0.6);
    *glance += (want - *glance) * (dt * 6.0).min(1.0);
    let cabin = Cabin::mine(&game.world);
    let within = garage::fit(cabin.kind);
    let seat = match view {
        View::Chase | View::Far => None,
        View::Cockpit => Some((within.eye, -0.06)),
        // Not as close on a bike, and as far down as it takes to have the hands in the picture.
        View::Dash if car.kind.is_bike() => {
            let eye = fit.eye - Vec3::Z * 0.07;
            let hand = eye - bikes::grip(car.kind, 1.0);
            Some((eye, -(hand.y.atan2(hand.z) - 0.57).clamp(0.10, 0.26)))
        }
        // Just over the steering wheel.
        View::Dash => Some((within.eye + Vec3::new(0.0, 0.0, -0.24), -0.05)),
        View::Hood => Some((within.hood, -0.05)),
    };
    if let Some((seat, down)) = seat {
        let (side, up) = ((*glance + glance_at.x).clamp(-2.7, 2.7), down - glance_at.y * 0.8);
        let look = Quat::from_rotation_y(-side) * Quat::from_rotation_x(up);
        let pose = pose(&game.world) * lows.own;
        **transform = pose
            * Transform::from_translation(cabin.frame().transform_point(seat) + jitter * 0.25).with_rotation(look);
        if car.kind.is_bike() {
            // The rider leans with the bike, but keeps the horizon nearly level.
            let stance = Stance::of(car);
            let level = Transform::from_isometry(stance.place(car.kind).to_isometry().inverse());
            // Their neck takes most of what the springs do.
            let level = Transform::from_rotation(Quat::IDENTITY.slerp(lows.own.rotation.inverse(), 0.6)) * level;
            // A flip goes round with those who like that, and past the others, who keep the road in sight.
            let flips = if stance.flying { ((stance.pitch.abs() - 0.5) / 0.9).clamp(0.0, 1.0) } else { 0.0 };
            let share = (0.2 + 0.3 * effects) * (1.0 - flips) + if effects > 0.6 { flips } else { 0.0 };
            let tilt = Quat::from_rotation_z(-stance.lean * 0.30 * effects) * Quat::from_rotation_x(stance.pitch * share - 0.13);
            transform.rotation = (pose * level).rotation * tilt * look;
        }
    }
    if let Some(walker) = &game.world.foot {
        let walker = falls.lies(Key::Me, walker, game.world.life).unwrap_or(*walker);
        let orbit = foot.over(&game.world, &session, &emotes, controls.orbit, dt);
        let beside = crate::foot::beside(&game.world, &session, &lows, orbit).filter(|_| settings.view.on_board());
        foot.sits = beside.is_some();
        **transform = beside.unwrap_or_else(|| foot.behind(&game.world, &walker, controls.orbit, controls.zoom, dt));
        transform.translation += jitter * if foot.sits { 0.1 } else { 0.4 };
    } else {
        foot.sits = false;
    }
    let eyes = doors.eyes().filter(|_| settings.view.on_board());
    **transform = foot.settle(&game.world, **transform, eyes, settings.view.on_board(), dt);
    if let Some(there) = table::eyes(&playing, **transform, controls.glance) {
        **transform = there;
    }
    // From a seat it brings closer what one looks at.
    let mut fov = *fov * if view.on_board() && (game.world.foot.is_none() || foot.sits) { controls.zoom.min(1.0) } else { 1.0 };
    if let Some(left) = game.intro() {
        let (eye, aim, wide) = if road == Road::PuttPalace {
            palace::intro(left / sim::INTRO, (eye, aim))
        } else {
            intro_shot(road, game.world.is_cut_up(), car, left, (eye, aim), arrivals.0)
        };
        **transform = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
        fov = wide;
    }
    if let Some(finale) = game.ending() {
        let (eye, aim, wide) = finale.shot(&game.world, lows.of(&game.world, game.world.ride));
        **transform = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
        fov = wide;
    }
    if let Some(wreck) = game.wreck {
        let (eye, aim, wide) = crate::highway::shot(&game, wreck.age, (eye, aim, fov));
        **transform = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
        fov = wide;
    }
    if let Some(t) = game.guest {
        let (eye, aim, wide) = crate::finale::from_afar(&game.world, t);
        **transform = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
        fov = wide;
    }
    if let Some((_, eye, aim)) = game.spectated {
        **transform = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
        fov = 54.0;
    }
    if let Some((eye, aim, wide)) = game.film.shot() {
        **transform = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
        fov = wide;
    }
    if let Some([x, y, s, to_x, to_y, to_s, wide]) = still.0 {
        **transform = Transform::from_translation(at(road, x, y, s))
            .looking_at(at(road, to_x, to_y, to_s), Vec3::Y);
        fov = wide;
    }
    // At the putting course it ends under the beach: some of the felt lies lower than the sea.
    let x = if road == Road::PuttPalace { -palace::SHORE - SEA_HALF } else { transform.translation.x };
    sea.translation = Vec3::new(x, 0.0, transform.translation.z);
    sky.translation = transform.translation;
    if road == Road::MovieStudio {
        studio::seen_from(transform.translation);
    }
    if road == Road::FinalApproach {
        airport::seen_from(transform.translation);
    }
    if road == Road::Casino {
        crate::lot::casino::light::seen_from(transform.translation);
    }
    if let Projection::Perspective(p) = &mut **projection {
        p.near = if view.on_board() { 0.04 } else { 0.1 };
        p.fov = fov.to_radians().min(1.6);
    }
    // Nothing is looked up when the camera is suddenly somewhere else, which would smear all of the picture.
    let jumped = last.distance(transform.translation) > 12.0;
    *last = transform.translation;
    if let Some(blur) = blur {
        blur.shutter_angle = 0.7 * effects;
        blur.samples = if jumped { 0 } else { BLUR_SAMPLES };
    }
    // Only at real speed, and more of it with the boost.
    let fast = car.speed - 42.0;
    let rush = (fast / 45.0).clamp(0.0, 1.0) + if car.boosting { 0.4 * (fast / 10.0).clamp(0.0, 1.0) } else { 0.0 };
    // No speed lines over the slow motion.
    let rush = if game.ending().is_some() || game.film.shot().is_some() || game.world.foot.is_some() { 0.0 } else { rush };
    let flash = ((game.shake - 0.6) * 1.5).clamp(0.0, 1.0) * effects;
    print.settings = Vec4::new(rush, t % 100.0, flash, effects);
    print.gray = game.gray;
    print.ball = if game.gray > 0.0 { ball_on_screen(&game.world, transform, projection) } else { Vec4::ZERO };
}

/// Shows where the ball will go if you hit it as you are driving now, for whoever wants that,
/// unless the lobby plays without it.
fn aim_line(game: Res<Game>, look: Res<Look>, controls: Res<Controls>, settings: Res<Settings>, session: Res<crate::net::Session>, mut gizmos: Gizmos) {
    let w = &game.world;
    let allowed = game.aim_line || session.room.is_none();
    if !allowed || !settings.aim_line || w.mode == Mode::Race || w.phase == Phase::Done || w.crashed > 0.0 || game.film.is_rolling() {
        return;
    }
    let place = |p: sim::Vec3| at(w.road, p.x, p.y, p.s);
    let lob = controls.drive.lob && !game.bot;
    // Only the start of the flight: a hint, not an answer.
    let Some((path, end)) = w.aim(lob, 1.8, 1.6) else { return };
    let color = if end == BallEvent::Holed { Color::srgb(0.1, 1.0, 0.4) } else { Srgba::rgb_u8((look.ball >> 16) as u8, (look.ball >> 8) as u8, look.ball as u8).into() };
    for pair in path.chunks_exact(2) {
        gizmos.line(place(pair[0]), place(pair[1]), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_car_blinks_after_a_crash_and_not_because_somebody_gets_in() {
        let mut it = Shield::default();
        let mut see = |frames: &[(bool, f32)]| frames.iter().map(|f| it.shows(f.0, f.1)).collect::<Vec<_>>();
        assert_eq!(see(&[(false, 0.0), (false, 2.0), (false, 1.0), (false, 0.0)]), [false, true, true, false]);
        // In they get, and then they crash.
        assert_eq!(see(&[(true, 0.0), (false, 0.5), (false, 0.4), (false, 2.0)]), [false, false, false, true]);
        // Out and in again soon after that.
        assert_eq!(see(&[(true, 1.5), (false, 1.5), (false, 1.4), (false, 0.0)]), [false; 4]);
    }

    /// `Shape::build` stops at a corner that is not a number: a Mac draws nothing of a mesh that has one.
    #[test]
    fn every_corner_of_every_course_is_a_number() {
        // People are made on another thread.
        bevy::tasks::AsyncComputeTaskPool::get_or_init(Default::default);
        for road in Road::EVERY.into_iter().chain([Road::CutUp, Road::Downhill, Road::CarMeet]) {
            println!("{road:?}");
            build_course(road, Mode::Golf, 0);
            let mut world = World::new();
            world.init_resource::<Assets<StandardMaterial>>();
            world.init_resource::<Assets<Mesh>>();
            let mut queue = bevy::ecs::world::CommandQueue::default();
            (courses::stage(road).liven)(&mut Commands::new(&mut queue, &world), &mut Assets::default(), &Handle::default(), Ground);
            queue.apply(&mut world);
        }
    }
}
