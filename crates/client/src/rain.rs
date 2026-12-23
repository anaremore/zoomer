//! What rain looks like: a grey sky, dark asphalt, drops in the air and spray behind the
//! wheels. Nothing on the road is mirrored, as that takes the eye off the ball.
//!
//! The drops and the spray hang in the world, never on the camera. With effects reduced
//! there are fewer, and with effects off there is no falling rain and only a little spray.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::{NoFrustumCulling, RenderLayers},
    light::NotShadowCaster,
    mesh::{MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use sim::{Road, Weather};

use crate::{
    Game,
    art::{Ink, Palette, scatter},
    clips::Cast,
    net::Session,
    scene,
    settings::Settings,
    track::{at, facing},
};

const DROPS: usize = 2600;
/// Vehicles with spray behind them at the same time, and puffs in each plume.
const PLUMES: usize = 16;
const PUFFS: usize = 34;
/// Spray is not worth drawing further off than this.
const SIGHT: f32 = 170.0;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/rain.wesl");
    app.add_plugins(MaterialPlugin::<Air>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, fall.after(scene::Draw).in_set(Cast));
}

/// The colors of a course when it rains. They stay its own, with less light in them.
pub fn over(clear: Palette) -> Palette {
    let mut p = clear;
    let night = clear.light.w > 0.0;
    let gray = |c: Vec4, share: f32, by: f32| {
        let c3 = c.truncate();
        // Towards a blueish gray of the same brightness.
        let own = c3.dot(Vec3::new(0.21, 0.72, 0.07));
        (c3.lerp(own * Vec3::new(0.92, 0.99, 1.14), share) * by).extend(c.w)
    };
    let by = if night { 0.85 } else { 0.66 };
    for band in &mut p.bands {
        *band = gray(*band, 0.72, by);
    }
    for c in [&mut p.haze, &mut p.haze_sun, &mut p.cloud, &mut p.cloud_under, &mut p.foam] {
        *c = gray(*c, 0.72, by);
    }
    for c in p.hills.iter_mut() {
        *c = gray(*c, 0.45, by);
    }
    // The sun and the stars are behind the clouds, and so is all that shines because of them.
    for ring in &mut p.rings {
        *ring = gray(*ring, 0.6, 0.9);
        ring.w = 0.0;
    }
    p.disc.w = 0.0;
    p.cloud.w = 0.85;
    p.cloud_under.w = 0.10;
    p.glitter.w = 0.0;
    p.rim.w *= 0.2;
    p.leaf_glow.w *= 0.25;
    p.shine = gray(p.shine, 0.5, 0.75);
    p.gloss = gray(p.gloss, 0.5, 0.8);
    // Soft light from everywhere: less in the open, more in the shade.
    p.light = gray(p.light, 0.35, if night { 0.95 } else { 0.86 });
    p.shade = p.shade.lerp(Vec3::splat(if night { 0.42 } else { 0.60 }).extend(p.shade.w), 0.45);
    p.haze.w *= 0.72;
    p.rain = Vec4::X;
    p
}

/// The colors of a course on a very cold day, with ice on its ground.
pub fn freeze(clear: Palette) -> Palette {
    let mut p = clear;
    let cold = |c: Vec4, share: f32| {
        let c3 = c.truncate();
        let own = c3.dot(Vec3::new(0.21, 0.72, 0.07));
        c3.lerp(own * Vec3::new(0.80, 1.02, 1.26), share).extend(c.w)
    };
    for band in &mut p.bands {
        *band = cold(*band, 0.55);
    }
    for c in [&mut p.haze, &mut p.haze_sun, &mut p.cloud, &mut p.cloud_under, &mut p.foam] {
        *c = cold(*c, 0.55);
    }
    for c in p.hills.iter_mut() {
        *c = cold(*c, 0.45);
    }
    p.light = cold(p.light, 0.5);
    p.rain = Vec4::Z;
    p
}

/// Whether there is something over the road that keeps the rain off.
pub fn is_covered(road: Road, s: f32) -> bool {
    road.ceiling(s).is_some() || road.decks().iter().any(|d| (d.from..d.to).contains(&s))
}

/// How loud it is around the car: little of it gets in under a roof.
pub fn heard(w: &sim::World) -> f32 {
    if is_covered(w.road, w.car.s) { 0.15 } else { 1.0 }
}

/// See `rain.wesl`.
#[derive(Clone, Copy, Default, ShaderType)]
struct Now {
    fall: Vec4,
    much: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
struct Air {
    #[uniform(0)]
    now: Now,
    #[uniform(1)]
    look: Palette,
}

impl Material for Air {
    fn vertex_shader() -> ShaderRef {
        "embedded://zoomer/shaders/rain.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/rain.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Component)]
struct Drops;
#[derive(Component)]
struct Plume(usize);

#[derive(Resource)]
struct Sky(Handle<Air>);

/// `count` flat pieces. `piece` gives the seeds and the numbers that the shader reads as
/// position and normal: the second number of those is 1 for spray.
fn pieces(count: usize, piece: impl Fn(i32) -> (Vec3, Vec3)) -> Mesh {
    let corners = [(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)];
    let (mut seeds, mut numbers, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..count as i32 {
        let (seed, number) = piece(i);
        for (u, v) in corners {
            seeds.push(seed);
            numbers.push(number);
            uvs.push([u, v]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, seeds)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, numbers)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut airs: ResMut<Assets<Air>>) {
    let r = |i: i32, k: i32| scatter(i, 900 + k);
    let drops = pieces(DROPS, |i| {
        (Vec3::new(r(i, 1), r(i, 2), r(i, 3)), Vec3::new((i as f32 + 0.5) / DROPS as f32, 0.0, 0.0))
    });
    let plume = pieces(PUFFS, |i| {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let age = (i as f32 + r(i, 4)) / PUFFS as f32;
        (Vec3::new(side, r(i, 5), r(i, 6) * 2.0 - 1.0), Vec3::new(age, 1.0, 0.6 + 0.6 * r(i, 7)))
    });
    let (drops, plume) = (meshes.add(drops), meshes.add(plume));
    let air = airs.add(Air::default());
    let hidden = (NotShadowCaster, NoFrustumCulling, Visibility::Hidden);
    // Only the player's own camera is out in it.
    let layer = RenderLayers::layer(scene::SKY);
    commands.spawn((Drops, Mesh3d(drops), MeshMaterial3d(air.clone()), Transform::default(), layer, hidden.clone()));
    for i in 0..PLUMES {
        commands.spawn((Plume(i), Mesh3d(plume.clone()), MeshMaterial3d(air.clone()), Transform::default(), hidden.clone()));
    }
    commands.insert_resource(Sky(air));
}

/// Something with wet wheels: where, which way it goes, its size, and its speed.
struct Wet {
    x: f32,
    s: f32,
    way: f32,
    half: (f32, f32),
    high: f32,
    speed: f32,
    away: f32,
}

fn fall(
    (game, time, warming): (Res<Game>, Res<Time<Real>>, Res<crate::warm::Warming>),
    settings: Res<Settings>,
    session: Res<Session>,
    sky: Res<Sky>,
    eye: Single<&Transform, (With<scene::Eye>, Without<Plume>)>,
    mut airs: ResMut<Assets<Air>>,
    mut inks: ResMut<Assets<Ink>>,
    mut drops: Single<&mut Visibility, (With<Drops>, Without<Plume>)>,
    mut plumes: Query<(&Plume, &mut Transform, &mut Visibility)>,
    mut open: Local<f32>,
    mut before: Local<(Vec3, f32)>,
) {
    let w = &game.world;
    if w.weather != Weather::Rain && warming.is_on() {
        // There is nothing in it yet.
        drops.set_if_neq(Visibility::Inherited);
        plumes.iter_mut().take(1).for_each(|(.., mut v)| _ = v.set_if_neq(Visibility::Inherited));
        return;
    }
    if w.weather != Weather::Rain {
        drops.set_if_neq(Visibility::Hidden);
        plumes.iter_mut().for_each(|(.., mut v)| _ = v.set_if_neq(Visibility::Hidden));
        return;
    }
    let effects = settings.effects.strength();
    let view = settings.view;
    let outside = !view.on_board() || game.intro().is_some() || game.ending().is_some() || w.foot.is_some();
    // Where the camera is along the road, near enough.
    let covered = is_covered(w.road, w.car.s);
    *open += (f32::from(!covered) - *open) * (1.0 - (-9.0 * time.delta_secs()).exp());

    // Drops that land, though not on what the menus show. Only a change is sent to the
    // graphics card again.
    let splash = if covered { 0.0 } else { effects };
    let other: Vec<_> =
        inks.iter().filter(|(_, ink)| ink.look.rain.x > 0.0 && ink.look.rain.y != splash).map(|(id, _)| id).collect();
    for id in other {
        if let Some(mut ink) = inks.get_mut(id) {
            ink.look.rain.y = splash;
        }
    }

    // How fast the camera goes, by the time in the world. Jumps are cuts to another view.
    let now = (eye.translation, w.time);
    let passed = now.1 - before.1;
    let motion = if passed > 0.0 { (now.0 - before.0) / passed } else { Vec3::ZERO };
    let motion = if motion.length() < 130.0 { motion } else { Vec3::ZERO };
    *before = now;
    // Streaks lean into the drive, less than they really would, or they would hide the road.
    let past = Vec3::new(1.4, -12.0, 0.8) - motion * 0.30 * effects;
    if let Some(mut air) = airs.get_mut(&sky.0) {
        let near = if outside { 2.2 } else { 3.4 };
        air.now.fall = past.extend(w.time);
        air.now.much = Vec4::new(effects * *open, near, 0.35 + 0.65 * effects, 0.0);
        air.look = over(crate::courses::stage(w.road).look.palette);
    }
    drops.set_if_neq(if effects > 0.0 { Visibility::Inherited } else { Visibility::Hidden });

    // Everyone on the road who is near enough, the nearest first.
    let mut wet: Vec<Wet> = Vec::new();
    let mut add = |x: f32, s: f32, way: f32, half: (f32, f32), high: f32, speed: f32| {
        let away = (s - w.car.s).abs();
        if away < SIGHT && speed.abs() > 9.0 && !is_covered(w.road, s) {
            wet.push(Wet { x, s, way: if speed < 0.0 { way + std::f32::consts::PI } else { way }, half, high, speed: speed.abs(), away });
        }
    };
    if w.foot.is_none() && (w.car.fall.y >= 0.0 || w.road == sim::Road::PuttPalace) {
        let spec = w.car.kind.spec();
        // Short, so that the camera behind the car stays out of it.
        add(w.car.x, w.car.s, w.car.yaw, (spec.half_width, spec.half_length), 0.5, w.car.speed.clamp(-32.0, 32.0));
    }
    for i in 0..w.traffic.vehicles.len() {
        let Some(b) = w.vehicle(i).filter(|b| b.y >= 0.0 && b.y < 0.3) else { continue };
        // Tall ones have big wheels.
        let high = if w.traffic.vehicles[i].kind.size().1 > 3.0 { 1.25 } else { 0.62 };
        let (sin, cos) = b.yaw.sin_cos();
        add(b.x, b.s, b.yaw, (b.half_width, b.half_length), high, b.vx * sin + b.vs * cos);
    }
    for r in session.remotes.iter().filter(|r| r.foot.is_none()) {
        let spec = r.kind.spec();
        // They fade when they get close, and so does this.
        let near = ((r.car.s - w.car.s).abs() / 14.0).min(1.0);
        add(r.car.x, r.car.s, r.yaw, (spec.half_width, spec.half_length), 0.62, r.car_speed * near);
    }
    wet.sort_by(|a, b| a.away.total_cmp(&b.away));
    for (plume, mut place, mut visible) in &mut plumes {
        let Some(it) = wet.get(plume.0) else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        visible.set_if_neq(Visibility::Inherited);
        let turn = facing(w.road, it.s, it.way);
        *place = Transform {
            translation: at(w.road, it.x, 0.0, it.s) + turn * Vec3::Z * it.half.1 * 0.72,
            rotation: turn,
            scale: Vec3::new(it.half.0 * 0.86, it.high, (it.speed * 0.085).min(1.0 + it.high * 4.0)),
        };
    }
}
