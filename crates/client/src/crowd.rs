//! People who stand about and watch. Those of one place are one mesh, and the graphics card moves them: `crowd.wesl` works out
//! once for each picture where every limb of everybody is, and every corner says which one it is part of. The processor only says what has happened, and where the
//! car and the ball are when they aren't where they were expected.
//!
//! Every course lists its people in `courses::Stage::crowd`, one list for each place. Somebody has a `Way` of standing there
//! and may have something with them. Whoever can be run over or has a job to do is a real person with a skeleton instead.

use std::{borrow::Cow, collections::HashMap, f32::consts::PI};

use bevy::{
    asset::{RenderAssetUsages, uuid_handle},
    camera::{primitives::Aabb, visibility::{NoAutoAabb, VisibilityRange}},
    core_pipeline::schedule::camera_driver,
    light::NotShadowCaster,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::{
        Extract, ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems,
        globals::{GlobalsBuffer, GlobalsUniform},
        render_asset::RenderAssets,
        render_resource::{
            AsBindGroup, BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedComputePipelineId,
            ComputePassDescriptor, ComputePipelineDescriptor, PipelineCache, ShaderStages, ShaderType, UniformBuffer,
            binding_types::{storage_buffer_sized, uniform_buffer},
        },
        renderer::{RenderContext, RenderDevice, RenderGraph, RenderQueue},
        storage::{GpuShaderBuffer, ShaderBuffer},
    },
    shader::ShaderRef,
};
use sim::{COUNTDOWN, COURSE_LENGTH, Event, HALF_ROAD, Life, Phase, Road, World, putt::CUP_RADIUS};

use crate::{
    film::Aside,
    Game,
    art::{Facet, Ink, Shape, build_all, scatter},
    audio::{GameEvent, gladness},
    clips::Cast,
    epic::Groove,
    palace,
    people::{Character, Slot, folk::clad, rig::{self, Joint}},
    scene::{Ground, Look},
    track::{at, facing},
};

/// The same as in `crowd.wesl`.
const MOST: usize = 240;
/// So many people with phones take turns with the light, see `photo` in `crowd.wesl`.
const SHOTS: usize = 23;
/// What hangs from a person besides the limbs, as in `crowd.wesl`: the light of a phone, the phone, and somebody's ball and club.
const EXTRAS: usize = 4;
/// How many joints that makes, and those of everybody.
const JOINTS: usize = rig::JOINTS + EXTRAS;
const ALL: Handle<ShaderBuffer> = uuid_handle!("6c1f0a52-7d0e-4c86-9a7b-2f1be3d94c10");
/// So many people are worked out together, as in `crowd.wesl`.
const GROUP: u32 = 8;

pub type Lively = ExtendedMaterial<Ink, Crowd>;

/// Whoever is nearer than this has all that players have, if one can go up to them: see `Seat::met`.
const CLOSE: f32 = 14.0;
/// How far somebody may walk, so that they are near when one stands beside them at either end: that goes by the middle of it.
const WALK: f32 = 16.0;
/// Nobody is seen from further away.
const FAR: f32 = 200.0;
/// How far the skin of those may be from where it was, see `eased`.
const FINE: f32 = 0.0015;
/// The same for those by a road, whom nobody comes closer to than a few meters.
const ROADSIDE: f32 = 0.006;

/// One of them, as in `crowd.wesl`.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct Guest {
    place: Vec4,
    build: Vec4,
    limbs: Vec4,
    who: Vec4,
    goes: Vec4,
    talks: Vec4,
}

/// The same as in `crowd.wesl`, where every field is explained.
#[derive(Resource, Clone, Copy, ShaderType)]
struct Moods {
    clock: Vec4,
    mood: Vec4,
    here: Vec4,
    spot: Vec4,
    ball: Vec4,
    drift: Vec4,
    eyes: Vec4,
    car: Vec4,
    pace: Vec4,
    near: Vec4,
    music: Vec4,
    guests: [Guest; MOST],
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Crowd {
    /// There is only one, for whatever is drawn of anybody.
    #[storage(100, read_only)]
    joints: Handle<ShaderBuffer>,
}

impl Default for Crowd {
    fn default() -> Self {
        Self { joints: ALL }
    }
}

impl MaterialExtension for Crowd {
    fn vertex_shader() -> ShaderRef {
        "embedded://zoomer/shaders/crowd_ink.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://zoomer/shaders/crowd_prepass.wesl".into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Calm,
    Cheer,
    Ooh,
    Clap,
    /// The lamps over the start are on, and `much` of them.
    Ready,
}

/// What everybody who saw it feels.
#[derive(Resource, Clone, Copy)]
pub struct Mood {
    pub kind: Kind,
    /// Seconds since it began.
    pub age: f32,
    /// How glad they are, 0..1.
    pub much: f32,
}

impl Default for Mood {
    fn default() -> Self {
        Self { kind: Kind::Calm, age: 0.0, much: 0.0 }
    }
}

impl Mood {
    /// As long as somebody shows it. The same as in `crowd.wesl`, on average.
    pub fn lasts(&self) -> bool {
        self.age < match self.kind {
            Kind::Calm => 0.0,
            Kind::Cheer => 2.0 + 4.0 * self.much,
            Kind::Ooh => 1.9,
            Kind::Clap => 3.2,
            Kind::Ready => 4.0,
        }
    }
}

#[derive(Resource)]
struct Audience(Handle<Lively>);

/// How somebody spends the time. The numbers are in `crowd.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Stands there and watches, as people do.
    Any,
    /// Waves at everybody who comes by.
    Wave,
    Dance,
    /// Lies on the back, feet first, and sits up when there is something to see.
    Lie,
    /// Against a wall behind them, one foot up.
    Lean,
    /// Arms folded, hard to impress, and in time with the music.
    Nod,
    /// Takes pictures, one at a time and with a look at each, and films whoever comes by. They always have a phone, those
    /// with a call to finish too, and lookouts have binoculars: see `kit`.
    Film,
    /// Looks down the road through binoculars.
    Spy,
    /// Has a call to finish.
    Call,
    /// Lives for a car that comes by sideways.
    Fan,
    /// On something as high as they are placed.
    Sit,
    /// The same in front of a machine, with a hand on its buttons, and moods.
    Play,
    /// Polishes what is in the left hand, and holds it up to the light.
    Polish,
    /// A tray on the right hand, beside the shoulder.
    Serve,
    /// Putts a ball that never goes in, and looks at it all the way. The club fits somebody round.
    Putt,
    /// Lies back in a deck chair, with the hips as high as they are placed and the heels on its front bar.
    Lounge,
}

/// What is in the hand, as in `crowd.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    Nothing,
    Cup,
    Fan,
    Phone,
    Umbrella,
    /// Something of their own in the right hand, or in both: see `Seat::wearing`.
    Tool,
    Tools,
}

/// Somebody who watches.
pub struct Seat {
    pub who: Character,
    /// Where they stand, looking along -z.
    pub at: Transform,
    pub way: Way,
    pub holds: Holds,
    /// Anything else they have, each hanging from a joint.
    pub wears: Vec<(Joint, Shape)>,
    /// In a full house nobody needs every crease: how far their skin may be from where it was, see `eased`.
    rough: f32,
    /// See `indoors`.
    inside: bool,
    /// See `met`.
    met: bool,
    /// See `strolls` and `talks`, and `Guest` in `crowd.wesl`.
    goes: Vec4,
    talks: Vec4,
}

impl Seat {
    pub fn new(who: Character, at: Transform, way: Way) -> Self {
        let holds = if way == Way::Film { Holds::Phone } else { Holds::Nothing };
        Self { who, at, way, holds, wears: Vec::new(), rough: 0.0, inside: false, met: false, goes: Vec4::ZERO, talks: Vec4::ZERO }
    }

    pub fn with(self, holds: Holds) -> Self {
        Self { holds, ..self }
    }

    pub fn simpler(self, rough: f32) -> Self {
        Self { rough, ..self }
    }

    /// Where one stands right beside them: from close by they are as well made as the players are. Goes for a whole place.
    pub fn met(self) -> Self {
        Self { met: true, ..self }
    }

    /// In a room that the sun doesn't get into, where nobody could see their shadow. Goes for a whole place.
    pub fn indoors(self) -> Self {
        Self { inside: true, ..self }
    }

    /// Walks over there, stays for so many seconds and looks where that place looks, and comes back. `seed` says when, and is
    /// between 0 and 1. The way has to be free, and no longer than `WALK`.
    pub fn strolls(self, to: Transform, stays: f32, seed: f32) -> Self {
        let way = to.translation - self.at.translation;
        debug_assert!(way.xz().length() < WALK && way.y.abs() < 0.01 && stays > 0.0);
        let ahead = to.rotation * Vec3::NEG_Z;
        Self { goes: Vec4::new(way.x, way.z, stays, (-ahead.x).atan2(-ahead.z)), talks: Vec4::new(0.0, 0.0, 0.0, seed), ..self }
    }

    /// Two who walk together, side by side on both sides of that way, and talk.
    pub fn both(self, friend: Self) -> [Self; 2] {
        let friend = Self { at: self.at, goes: self.goes, ..friend };
        let seed = self.talks.w;
        let side = |it: Self, i: f32| Self { talks: Vec4::new(i * 2.0 - 1.0, 0.0, 8.0 + i, seed), ..it };
        [side(self, 0.0), side(friend, 1.0)]
    }

    /// Those who stand in a ring and talk, two or three of them, around that place.
    pub fn ring(who: Vec<Self>, middle: Transform, seed: f32) -> Vec<Self> {
        let count = who.len();
        assert!(count == 2 || count == 3, "{count} can't talk to each other");
        who.into_iter().enumerate().map(|(i, it)| {
            let place = middle * Transform::from_rotation(Quat::from_rotation_y(i as f32 / count as f32 * 2.0 * PI)) * Transform::from_xyz(0.0, 0.0, if count == 2 { 0.46 } else { 0.56 });
            let to = middle.translation - place.translation;
            Self { at: place, talks: Vec4::new(to.x, to.z, (count * 4 + i) as f32, seed), ..it }
        }).collect()
    }

    /// Where whoever walks turns around.
    pub fn end(&self) -> Option<Vec3> {
        (self.goes.z > 0.0).then(|| self.at.translation + Vec3::new(self.goes.x, 0.0, self.goes.y))
    }

    #[cfg(test)]
    pub fn is_with_somebody(&self) -> bool {
        self.talks.z > 0.0
    }

    pub fn wearing(mut self, joint: Joint, what: Shape) -> Self {
        // A hand with something in it doesn't go into a pocket or up to the head.
        self.holds = match joint {
            Joint::HandL => Holds::Tools,
            Joint::HandR if self.holds != Holds::Tools => Holds::Tool,
            _ => self.holds,
        };
        self.wears.push((joint, what));
        self
    }
}

pub fn plugin(app: &mut App) {
    let bytes = (MOST * JOINTS * size_of::<[Vec4; 3]>()) as u64;
    let _ = app.world_mut().resource_mut::<Assets<ShaderBuffer>>().insert(&ALL, ShaderBuffer::with_size(bytes, RenderAssetUsages::default()));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .init_gpu_resource::<Told>()
            .add_systems(RenderStartup, prepare)
            .add_systems(ExtractSchedule, tell)
            .add_systems(Render, bind.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(RenderGraph, work_out.before(camera_driver));
    }
    app.add_plugins(MaterialPlugin::<Lively>::default())
        .init_resource::<Mood>()
        .init_resource::<Moods>()
        .add_systems(Startup, gather)
        .add_systems(Update, (dress, feel).chain().after(crate::scene::Draw).in_set(Cast));
}

/// Somewhere beside the road, looking at it and turned that much towards whoever is coming.
pub fn beside(road: Road, x: f32, y: f32, s: f32, turn: f32) -> Transform {
    let turn = x.signum() * (PI / 2.0 + turn);
    Transform::from_translation(at(road, x, y, s)).with_rotation(facing(road, s, 0.0) * Quat::from_rotation_y(turn))
}

/// Two loose rows of people beside the road.
#[derive(Clone, Copy)]
pub struct Rows {
    pub road: Road,
    /// Where the front one is, and how high.
    pub x: f32,
    pub y: f32,
    /// How far behind it the other one is.
    pub deep: f32,
    /// Room for each of them along the road, in one row.
    pub apart: f32,
    pub ways: &'static [Way],
    /// What one wears there, see `people::folk`.
    pub clothes: &'static [&'static str],
}

impl Rows {
    /// So many of them on one side, from `s` on.
    pub fn fill(&self, side: f32, s: f32, count: u32, seed: u32) -> Vec<Seat> {
        self.over(|_, _| self.y, side, s, count, seed)
    }

    /// The same where the ground isn't level: it says how high it is, that far right of the road and along it.
    pub fn over(&self, ground: impl Fn(f32, f32) -> f32, side: f32, s: f32, count: u32, seed: u32) -> Vec<Seat> {
        (0..count)
            .map(|i| {
                let r = |k: i32| rand((seed * 100 + i) as i32, k);
                let row = (i % 3 == 1) as u8 as f32;
                let x = side * (self.x + row * self.deep + r(1) * 0.2);
                let s = s + (i as f32 * 0.8 + r(2) * 0.3) * self.apart;
                let who = clad((seed * 7 + i) as usize, self.clothes);
                let holds = if r(3) < 0.15 { Holds::Cup } else { Holds::Nothing };
                Seat::new(who, beside(self.road, x, ground(x, s), s, 0.25 + 0.4 * (r(4) - 0.5)), self.ways[(i as usize + seed as usize) % self.ways.len()]).with(holds).simpler(0.008)
            })
            .collect()
    }
}

/// The people of one place, still without their material, and the number of the first.
#[derive(Component)]
pub struct Stand(usize, Vec<Guest>);

fn rand(a: i32, b: i32) -> f32 {
    scatter(a * 13 + 7, b * 5 + 43)
}

/// Nobody in particular, standing still.
impl Default for Moods {
    fn default() -> Self {
        let guests = [Guest::default(); MOST];
        let [mood, here, spot, ball, drift, eyes, car, pace, near] = [Vec4::ZERO; 9];
        Self { clock: Vec4::NEG_Y, mood, here, spot, ball, drift, eyes, car, pace, near, music: Vec4::new(2.0, 0.0, 0.0, 0.0), guests }
    }
}

fn gather(mut commands: Commands, mut all: ResMut<Assets<Lively>>) {
    commands.insert_resource(Audience(all.add(Lively::default())));
}

/// What the graphics card knows of everybody, and whether anybody is in the picture or throws a shadow into it.
#[derive(Resource, Default)]
struct Told {
    all: UniformBuffer<Moods>,
    new: bool,
    seen: bool,
    bound: Option<BindGroup>,
}

/// The program that works out where all joints are.
#[derive(Resource)]
struct Works {
    layout: BindGroupLayoutDescriptor,
    pipeline: CachedComputePipelineId,
}

fn prepare(mut commands: Commands, assets: Res<AssetServer>, pipelines: Res<PipelineCache>) {
    let entries = (uniform_buffer::<Moods>(false), uniform_buffer::<GlobalsUniform>(false), storage_buffer_sized(false, None));
    let layout = BindGroupLayoutDescriptor::new("crowd", &BindGroupLayoutEntries::sequential(ShaderStages::COMPUTE, entries));
    let pipeline = pipelines.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("crowd".into()),
        layout: vec![layout.clone()],
        shader: assets.load("embedded://zoomer/shaders/crowd.wesl"),
        entry_point: Some(Cow::from("work_out")),
        ..default()
    });
    commands.insert_resource(Works { layout, pipeline });
}

fn tell(moods: Extract<Res<Moods>>, stands: Extract<Query<&ViewVisibility, With<Stand>>>, mut told: ResMut<Told>) {
    told.seen = stands.iter().any(|seen| seen.get());
    if moods.is_changed() || told.bound.is_none() {
        told.all.set(**moods);
        told.new = true;
    }
}

fn bind(
    mut told: ResMut<Told>,
    works: Res<Works>,
    (globals, buffers): (Res<GlobalsBuffer>, Res<RenderAssets<GpuShaderBuffer>>),
    (device, queue, pipelines): (Res<RenderDevice>, Res<RenderQueue>, Res<PipelineCache>),
) {
    if std::mem::take(&mut told.new) {
        told.all.write_buffer(&device, &queue);
    }
    if told.bound.is_none() && let (Some(all), Some(globals), Some(joints)) = (told.all.binding(), globals.buffer.binding(), buffers.get(&ALL)) {
        let entries = BindGroupEntries::sequential((all, globals, joints.buffer.as_entire_binding()));
        told.bound = Some(device.create_bind_group("crowd", &pipelines.get_bind_group_layout(&works.layout), &entries));
    }
}

/// Before anything is drawn.
fn work_out(mut context: RenderContext, told: Res<Told>, works: Res<Works>, pipelines: Res<PipelineCache>) {
    if !told.seen {
        return;
    }
    let (Some(bound), Some(pipeline)) = (&told.bound, pipelines.get_compute_pipeline(works.pipeline)) else { return };
    let mut pass = context.command_encoder().begin_compute_pass(&ComputePassDescriptor { label: Some("crowd"), ..default() });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bound, &[]);
    pass.dispatch_workgroups((MOST as u32).div_ceil(GROUP), 1, 1);
}

/// The hand hangs down from the wrist, and what is in it stands upright once the elbow is bent.
fn gear(kind: Holds, k: usize) -> Shape {
    let mut m = Shape::new();
    let color = [0xEF5B5B, 0x2FB5C4, 0xFFC94A, 0xF27AA5][k % 4];
    match kind {
        Holds::Cup => {
            m.rod(Vec3::new(0.0, -0.09, 0.05), Vec3::new(0.0, -0.09, -0.09), 0.042, 8, color);
            m.rod(Vec3::new(0.0, -0.09, -0.09), Vec3::new(0.0, -0.09, -0.10), 0.046, 8, 0xFFFFFF);
            // With a bend towards whoever drinks. It ends where `STRAW` is in `crowd.wesl`.
            m.rod(Vec3::new(0.0, -0.09, -0.10), Vec3::new(0.0, -0.08, -0.15), 0.007, 5, 0xEF5B5B);
            m.rod(Vec3::new(0.0, -0.083, -0.147), Vec3::new(0.0, -0.04, -0.185), 0.007, 5, 0xEF5B5B);
        }
        Holds::Fan => {
            m.rod(Vec3::new(0.0, -0.06, 0.0), Vec3::new(0.0, -0.18, 0.0), 0.012, 5, 0xC99A62);
            m.rod(Vec3::new(0.0, -0.27, -0.006), Vec3::new(0.0, -0.27, 0.006), 0.12, 12, color);
        }
        _ => {}
    }
    m
}

/// A phone with its back to -z, so big around its middle.
fn phone(middle: Vec3, (wide, high): (f32, f32), k: usize) -> Shape {
    let mut m = Shape::new();
    let case = [0x2B2440, 0xFBEBCF, 0x17A398][k % 3];
    m.cube(middle, Vec3::new(wide, high, 0.016), case);
    let lens = middle + Vec3::new(wide * 0.5 - 0.034, high * 0.5 - 0.034, -0.010);
    m.cube(lens, Vec3::new(0.036, 0.036, 0.010), if case == 0x2B2440 { 0xBFE9FF } else { 0x2B2440 });
    m.glowing().cube(middle + Vec3::Z * 0.009, Vec3::new(wide - 0.016, high - 0.016, 0.004), 0xBFE9FF).lit();
    m
}

/// The light of a phone, seen by whoever is in the picture. It is only there for a moment.
fn flash() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    for i in 0..4 {
        let turn = Quat::from_rotation_z(i as f32 * PI / 4.0);
        let long = if i % 2 == 0 { 0.40 } else { 0.21 };
        let p = |x: f32, y: f32| Vec3::new(-0.04, 0.09, -0.03) + turn * Vec3::new(x, y, 0.0);
        m.quad(p(-long, 0.0), p(0.0, 0.035), p(long, 0.0), p(0.0, -0.035), 0xFFFFFF);
    }
    m
}

/// A putter as it hangs from the shoulders of somebody round who bends over it, down to the floor.
fn putter() -> Shape {
    let mut m = Shape::new();
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    m.rod(p(-0.003, 0.205, -0.262), p(0.021, 0.002, -0.422), 0.018, 6, 0x3F3935);
    m.rod(p(0.021, 0.002, -0.422), p(0.072, -0.433, -0.763), 0.010, 5, 0xC9D2D6);
    // Flat on the ground once they lean forward that far.
    let mut head = Shape::new();
    head.cube(Vec3::ZERO, p(0.05, 0.05, 0.16), 0xC9D2D6);
    m.add(&head, Transform::from_xyz(0.072, -0.433, -0.763).with_rotation(Quat::from_rotation_x(0.42)));
    m
}

/// What somebody has with them, for each joint it hangs from: what they do comes first. Nobody films with a cup.
fn kit(way: Way, holds: Holds, k: usize, upright: bool) -> (Holds, Vec<(usize, Shape)>) {
    let hand = Joint::HandR as usize;
    // An umbrella is in the other hand.
    let holds = match way {
        Way::Film | Way::Call | Way::Spy | Way::Putt if holds == Holds::Umbrella => holds,
        Way::Film => Holds::Phone,
        Way::Call | Way::Spy | Way::Putt => Holds::Nothing,
        _ => holds,
    };
    let mut all = vec![(hand, gear(holds, k))];
    if holds == Holds::Umbrella {
        all.push((Joint::Torso as usize, umbrella(k)));
    }
    match way {
        Way::Call => all.push((Joint::Head as usize, {
            let mut m = Shape::new();
            m.add(&phone(Vec3::ZERO, (0.08, 0.17), k), Transform::from_xyz(0.165, 0.19, -0.04).with_rotation(Quat::from_rotation_y(-PI / 2.0)));
            m
        })),
        Way::Spy => all.push((Joint::Head as usize, binoculars())),
        Way::Putt => {
            let mut ball = Shape::new();
            ball.sphere(Vec3::ZERO, Vec3::splat(0.042), (6, 9), |_, _| 0xFBF4E4);
            all.extend([(rig::JOINTS + 2, ball), (rig::JOINTS + 3, putter())]);
        }
        _ if way == Way::Film || holds == Holds::Phone => {
            // From the palm of the right hand, which has one end of it.
            let phone = if upright { phone(Vec3::new(-0.06, 0.06, 0.0), (0.10, 0.19), k) } else { phone(Vec3::new(-0.10, 0.05, 0.0), (0.19, 0.10), k) };
            all.extend([(rig::JOINTS, flash()), (rig::JOINTS + 1, phone)]);
        }
        _ => {}
    }
    (holds, all)
}

fn binoculars() -> Shape {
    let mut m = Shape::new();
    let p = |x: f32, z: f32| Vec3::new(x, 0.22, z);
    for side in [-1.0, 1.0] {
        m.rod(p(side * 0.05, -0.18), p(side * 0.06, -0.39), 0.045, 8, 0x241D3A);
        m.rod(p(side * 0.06, -0.39), p(side * 0.06, -0.395), 0.036, 8, 0xBFE9FF);
    }
    m
}

/// Over the head, from the left hand.
fn umbrella(k: usize) -> Shape {
    let color = [0x4E8CFF, 0xFFF6E6, 0xFFB638, 0x2F9E78, 0x9A6BFF][k % 5];
    let mut m = Shape::new();
    let p = |y: f32| Vec3::new(-0.17, y, -0.27);
    m.rod(p(0.30), p(1.36), 0.016, 4, 0xC9C2D6);
    m.lathe(p(1.10), &[(0.66, 0.0), (0.53, 0.15), (0.29, 0.25), (0.0, 0.30)], 8, |_| color);
    m.lathe(p(1.10), &[(0.0, 0.27), (0.65, -0.01)], 8, |_| 0x2B2440);
    m
}

/// The same limb with fewer faces, for those one stands beside: a corner moves onto the next one where that changes the
/// skin by less than `apart`. The rims of sleeves and where two colors meet stay as they are, so nothing tears.
pub fn eased(limb: &Shape, apart: f32) -> Shape {
    let faces: Vec<Facet> = limb.faces().collect();
    let mut known: HashMap<[i32; 3], usize> = HashMap::new();
    let mut spots: Vec<Vec3> = Vec::new();
    let mut ends: Vec<Option<[usize; 3]>> = faces.iter().map(|f| {
        Some(f.at.map(|p| *known.entry((p * 20_000.0).round().as_ivec3().to_array()).or_insert_with(|| {
            spots.push(p);
            spots.len() - 1
        })))
    }).collect();
    let mut around: Vec<Vec<usize>> = vec![Vec::new(); spots.len()];
    let mut edges: HashMap<(usize, usize), i32> = HashMap::new();
    for (i, e) in ends.iter_mut().enumerate() {
        let Some([a, b, c]) = *e else { continue };
        if a == b || b == c || c == a {
            *e = None;
            continue;
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            around[p].push(i);
            *edges.entry((p.min(q), p.max(q))).or_default() += 1;
        }
    }
    let mut stays = vec![false; spots.len()];
    // Which way the skin looks at each corner, for what moves there.
    let mut bent = vec![Vec3::ZERO; spots.len()];
    for (face, e) in faces.iter().zip(&ends) {
        for (i, k) in e.iter().flatten().enumerate() {
            bent[*k] += face.normals[i];
        }
    }
    for ((a, b), count) in edges {
        if count != 2 {
            (stays[a], stays[b]) = (true, true);
        }
    }
    for (v, near) in around.iter().enumerate() {
        stays[v] |= near.iter().any(|f| faces[*f].colors[0] != faces[near[0]].colors[0]);
    }
    let way = |[a, b, c]: [usize; 3]| (spots[b] - spots[a]).cross(spots[c] - spots[a]);
    // How far off each corner may already be, from those that moved onto it.
    let mut off = vec![0.0f32; spots.len()];
    for v in (0..spots.len()).chain(0..spots.len()) {
        if stays[v] || around[v].is_empty() {
            continue;
        }
        let mut next: Vec<usize> = around[v].iter().filter_map(|f| ends[*f]).flatten().filter(|u| *u != v).collect();
        next.sort_by(|a, b| spots[*a].distance_squared(spots[v]).total_cmp(&spots[*b].distance_squared(spots[v])).then(a.cmp(b)));
        next.dedup();
        let to = next.iter().copied().find(|&u| {
            let mut gone = 0;
            let fits = around[v].iter().filter_map(|f| ends[*f]).all(|e| {
                if e.contains(&u) {
                    gone += 1;
                    return true;
                }
                let new = way(e.map(|k| if k == v { u } else { k })).normalize_or_zero();
                new.dot(way(e).normalize_or_zero()) > 0.88 && (spots[v] - spots[u]).dot(new).abs() + off[v] < apart
            });
            // More than two would be shared where a limb is as thin as paper.
            fits && gone == 2 && next.iter().filter(|w| **w != u && around[**w].iter().any(|f| ends[*f].is_some_and(|e| e.contains(&u)))).count() == 2
        });
        let Some(u) = to else { continue };
        off[u] = off[u].max(off[v] + apart * 0.25);
        for f in std::mem::take(&mut around[v]) {
            let Some(e) = &mut ends[f] else { continue };
            if e.contains(&u) {
                ends[f] = None;
            } else {
                *e = e.map(|k| if k == v { u } else { k });
                around[u].push(f);
            }
        }
        for w in next {
            around[w].retain(|f| ends[*f].is_some());
        }
    }
    let mut less = Shape::new();
    for (face, e) in faces.iter().zip(&ends) {
        let Some(e) = *e else { continue };
        let at = e.map(|k| spots[k]);
        let flat = face.normals[0] == face.normals[1] && face.normals[1] == face.normals[2];
        let normals = if flat { [way(e).normalize_or(face.normals[0]); 3] } else {
            [0, 1, 2].map(|i| if at[i] == face.at[i] { face.normals[i] } else { bent[e[i]].normalize_or(face.normals[i]) })
        };
        less.put(&Facet { at, normals, colors: face.colors });
    }
    less
}

/// Whether they take pictures.
fn snaps(it: &Seat) -> bool {
    it.way == Way::Film || it.holds == Holds::Phone
}

/// One of them, limb by limb, each still hanging from the origin. `k` is their number among all of them, and `nth` the one
/// among those who take pictures.
fn one(k: usize, nth: usize, it: &Seat, near: bool) -> (Mesh, Guest) {
    // Whoever is next to somebody has the light long before or after them.
    let slot = nth * 9 % SHOTS;
    let (holds, kit) = kit(it.way, it.holds, k, slot % 3 == 0);
    let mut who = it.who;
    if (holds != Holds::Nothing || kit.len() > 1) && ["rubber", "boxing"].contains(&who.part(Slot::Gloves).key) {
        // Nothing can be held in those.
        who.picks[Slot::Gloves as usize].part = 0;
    }
    // Those by a road are one mesh for all distances. The ones at a meet have a simpler one for whoever is further away.
    let (frame, mut limbs) = if near || !it.met { rig::limbs_near(&who, holds != Holds::Nothing) } else { rig::limbs(&who) };
    let rough = if near { FINE } else if it.met { it.rough } else { it.rough.max(ROADSIDE) };
    if rough > 0.0 {
        limbs = limbs.map(|limb| eased(&limb, rough));
    }
    let ahead = it.at.rotation * Vec3::NEG_Z;
    // Whoever sits has the hips where the seat is.
    let low = match it.way {
        Way::Sit | Way::Play => frame.shin + rig::ANKLE - frame.waist.1 * 0.6,
        Way::Lounge => rig::ANKLE + 0.05,
        _ => 0.0,
    };
    // A big back needs more of a deck chair.
    let big = if it.way == Way::Lounge { frame.waist.1 - 0.125 } else { 0.0 };
    let guest = Guest {
        place: (it.at.translation - Vec3::Y * (low - big * 0.6) + ahead * big).extend((-ahead.x).atan2(-ahead.z)),
        build: Vec4::new(frame.thigh + frame.shin + rig::ANKLE, frame.torso, frame.shoulders, frame.waist.0 * 0.5),
        limbs: Vec4::new(frame.arm, frame.forearm, frame.thigh, frame.shin),
        who: Vec4::new(if snaps(it) { (slot as f32 + 0.5) / SHOTS as f32 } else { rand(k as i32, 71) }, f32::from(holds as u8), frame.head, f32::from(it.way as u8)),
        goes: it.goes,
        talks: it.talks,
    };
    let mut extras: [Shape; EXTRAS] = std::array::from_fn(|_| Shape::new());
    for (joint, shape) in it.wears.iter().map(|(joint, shape)| (*joint as usize, shape)).chain(kit.iter().map(|(joint, shape)| (*joint, shape))) {
        limbs.iter_mut().chain(&mut extras).nth(joint).expect("no such joint").add(shape, Transform::IDENTITY);
    }
    let parts = limbs.iter().chain(&extras).enumerate().filter(|(_, limb)| !limb.is_empty()).map(|(joint, limb)| {
        let mut part = limb.build();
        part.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[k as f32, joint as f32]; part.count_vertices()]);
        part
    });
    (merged(parts), guest)
}

fn merged(parts: impl IntoIterator<Item = Mesh>) -> Mesh {
    let mut parts = parts.into_iter();
    let mut all = parts.next().expect("nobody came");
    parts.for_each(|part| all.merge(&part).expect("all made the same way"));
    all
}

/// The people of one place, ready to be put there.
pub struct Made {
    mesh: Mesh,
    stand: Stand,
    room: Aabb,
    inside: bool,
    /// From how far away one sees it.
    seen: (f32, f32),
}

/// Makes everybody. That takes long enough to be seen, so it is done together with the rest of the course.
pub fn make(seats: &[Vec<Seat>]) -> Vec<Made> {
    let count: usize = seats.iter().map(Vec::len).sum();
    assert!(count <= MOST, "{count} people, and room for {MOST}");
    // One at a time, as nearly all of them can be in the same place.
    let mut phones = 0;
    let mut people = build_all(seats.iter().flatten().enumerate().map(|(k, it)| {
        let nth = phones;
        phones += usize::from(snaps(it));
        move || (one(k, nth, it, false), it.met.then(|| one(k, nth, it, true).0))
    })).into_iter();
    let mut first = 0;
    // With room for arms in the air. The mesh itself knows nothing of where they stand.
    let room = |stand: &[Seat]| {
        let (low, high) = stand.iter().flat_map(|it| [it.at.translation, it.end().unwrap_or(it.at.translation)]).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
        Aabb::from_min_max(low - Vec3::new(1.2, 0.2, 1.2), high + Vec3::new(1.2, 3.4, 1.2))
    };
    let mut places = Vec::new();
    for stand in seats {
        let inside = stand.iter().all(|it| it.inside);
        let made: Vec<_> = people.by_ref().take(stand.len()).collect();
        let mut far = Vec::new();
        let mut guests = Vec::new();
        for (i, ((mesh, guest), near)) in made.into_iter().enumerate() {
            guests.push(guest);
            let Some(near) = near else {
                far.push(mesh);
                continue;
            };
            // One by one, as they are near or far one by one.
            for (mesh, seen) in [(near, (0.0, CLOSE)), (mesh, (CLOSE, FAR))] {
                places.push(Made { mesh, stand: Stand(first + i, vec![guest]), room: room(&stand[i..=i]), inside, seen });
            }
        }
        if !far.is_empty() {
            assert!(far.len() == stand.len(), "all of a place can be met, or nobody");
            places.push(Made { mesh: merged(far), stand: Stand(first, guests), room: room(stand), inside, seen: (0.0, FAR) });
        }
        first += stand.len();
    }
    places
}

/// Puts everybody in their places.
pub fn fill(commands: &mut Commands, meshes: &mut Assets<Mesh>, tag: &Ground, made: Vec<Made>) {
    for it in made {
        let near = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(it.seen.0, it.seen.1) };
        let mut place = commands.spawn((tag.clone(), it.stand, Mesh3d(meshes.add(it.mesh)), Transform::default(), Visibility::default(), it.room, NoAutoAabb, near));
        if it.inside {
            place.insert(NotShadowCaster);
        }
    }
}

fn dress(mut commands: Commands, audience: Res<Audience>, mut moods: ResMut<Moods>, new: Query<(Entity, &Stand), Added<Stand>>) {
    for (e, stand) in &new {
        moods.guests[stand.0..][..stand.1.len()].copy_from_slice(&stand.1);
        commands.entity(e).insert(MeshMaterial3d(audience.0.clone()));
    }
}

/// Everybody, wherever they are.
const EVERYWHERE: Vec4 = Vec4::new(-1e9, 1e9, 0.0, 0.0);

/// What the crowd remembers.
#[derive(Default)]
struct Memory {
    /// Time that has passed for them, and how much more has for everybody else.
    clock: f32,
    behind: f32,
    /// Which course it is, and which of its holes.
    here: Option<(Road, usize)>,
    /// A car was down, others' balls that were in, and how long ours has been on the rim.
    down: bool,
    holed: u32,
    rim: u32,
    /// The ball rolls, and for how long it hasn't.
    looks: bool,
    rest: f32,
    /// The car moves.
    rolls: bool,
    /// How many lamps are on over the start, and 4 once it has begun.
    lamps: u32,
    /// Where the car was, and how long ago it frightened somebody.
    car: Vec3,
    calm: f32,
    /// What the graphics card was told last.
    told: Option<Moods>,
}

/// Something that people have seen: what they feel, how much of it, and how far from where. 0 is everywhere.
struct Felt {
    kind: Kind,
    much: f32,
    at: Vec4,
}

impl Felt {
    fn new(kind: Kind, much: f32) -> Self {
        Self { kind, much, at: Vec4::ZERO }
    }

    fn around(self, at: Vec3, reach: f32) -> Self {
        Self { at: at.extend(reach), ..self }
    }
}

/// Notices what has happened, and tells the graphics card when there is something to tell.
fn feel(
    time: Res<Time>,
    game: Res<Game>,
    (look, groove): (Res<Look>, Res<Groove>),
    (audience, mut moods): (Res<Audience>, ResMut<Moods>),
    inks: Res<Assets<Ink>>,
    mut events: MessageReader<GameEvent>,
    mut all: ResMut<Assets<Lively>>,
    mut mood: ResMut<Mood>,
    mut it: Local<Memory>,
    mut aside: Local<(Aside<Memory>, Aside<Mood>)>,
) {
    let clip = game.film.clip();
    aside.1.turn(clip, &mut mood);
    let turned = aside.0.turn(clip, &mut it);
    let w = &game.world;
    let Some(old) = all.get(&audience.0) else { return };
    let mut now = *moods;
    let mut told = false;
    if turned && let Some(was) = it.told {
        (now, told) = (Moods { guests: now.guests, ..was }, true);
    }
    let clock = time.elapsed_secs_wrapped();
    if game.paused {
        it.behind = clock - it.clock;
        if now.clock.y < 0.0 {
            now.clock.y = clock;
            told = true;
        }
    } else {
        let dt = time.delta_secs();
        // The game's clock starts again once an hour. That of the crowd goes on, or everything they saw would be yet to come.
        if clock - it.behind + 60.0 < it.clock {
            it.behind -= time.wrap_period().as_secs_f32();
        }
        it.clock = clock - it.behind;
        if now.clock.y >= 0.0 || now.clock.x != it.behind {
            now.clock = Vec4::new(it.behind, -1.0, 0.0, 0.0);
            told = true;
        }
        mood.age += dt;
        let here = (w.road, w.putt.as_ref().map_or(0, |round| round.hole));
        if it.here != Some(here) {
            *it = Memory { clock: it.clock, behind: it.behind, here: Some(here), told: it.told, ..default() };
            // On the putting course those of the last hole and of the next one have better things to do.
            now.here = w.putt.as_ref().map(|round| round.map()).map_or(EVERYWHERE, |hole| Vec4::new(-hole.to - 12.0, -hole.from + 2.0, 0.0, 0.0));
            (now.eyes, now.car, now.pace) = (Vec4::ZERO, Vec4::ZERO, Vec4::ZERO);
            now.near = Vec4::ZERO;
            told = true;
            mood.kind = Kind::Calm;
        }
        let events = events.read().map(|e| e.0);
        let felt = if w.putt.is_some() { on_the_green(w, events, &mut it) } else { on_the_road(w, events, &mut it, &now, dt) };
        // A cheer is only cut short by something at least as big.
        let busy = mood.kind == Kind::Cheer && mood.lasts();
        if let Some(felt) = felt.filter(|f| !busy || f.kind != Kind::Clap && f.much >= mood.much) {
            *mood = Mood { kind: felt.kind, age: 0.0, much: felt.much };
            // Arms that are up for the lamps stay there until the cheer.
            let up = it.lamps == 4 && now.mood.x == Kind::Ready as u8 as f32;
            now.mood = Vec4::new(felt.kind as u8 as f32, it.clock, felt.much, f32::from(u8::from(up)));
            now.spot = felt.at;
            told = true;
        }
        let (v, p) = (w.ball.vel, w.ball.pos);
        it.rest = if v.x.hypot(v.s).hypot(v.y) > 0.4 { 0.0 } else { it.rest + dt };
        let looks = it.rest < 1.6 && !w.ball.teed && w.mode == sim::Mode::Golf;
        if looks != it.looks {
            it.looks = looks;
            (now.eyes.x, now.eyes.y) = (f32::from(u8::from(looks)), it.clock);
            told = true;
        }
        if looks {
            let here = at(w.road, p.x, p.y, p.s);
            if here.distance(expected(now.ball, now.drift, it.clock, 1.5)) > 0.7 {
                let along = facing(w.road, p.s, 0.0) * Vec3::new(v.x, 0.0, -v.s);
                // The lawn is small enough to see all of it.
                now.ball = here.extend(if w.putt.is_some() { 1e4 } else { 70.0 });
                now.drift = along.extend(it.clock);
                told = true;
            }
        }
        if w.putt.is_none() {
            told |= watch_car(w, &mut now, &mut it, dt);
        }
        told |= hear(&groove, &mut now.music, it.clock, dt);
    }
    let light = inks.get(&look.ink).map(|ink| ink.look).filter(|look| *look != old.base.look);
    if let Some(light) = light && let Some(mut it) = all.get_mut(&audience.0) {
        it.base.look = light;
    }
    if told {
        *moods = now;
        it.told = Some(now);
    }
}

/// Tells them the beat of the music once it isn't where they take it to be, and which song it is. They count on from
/// where they are and slip towards it, so that nobody jumps.
fn hear(groove: &Groove, music: &mut Vec4, clock: f32, dt: f32) -> bool {
    let (speed, song) = (1.0 / groove.period, (groove.song % 3) as f32);
    let count = clock * music.x + music.y;
    // Left and right take two beats.
    let off = (groove.beat - count + 1.0).rem_euclid(2.0) - 1.0;
    if off.abs() < 0.04 && (speed - music.x).abs() < 0.004 && song == music.z {
        return false;
    }
    let count = count + off * (dt * 4.0).min(1.0);
    *music = Vec4::new(speed, count - clock * speed, song, 0.0);
    true
}

/// Where the crowd takes something to be that was somewhere and moved on: the same sum as in `crowd.wesl`.
fn expected(was: Vec4, moves: Vec4, clock: f32, longest: f32) -> Vec3 {
    was.truncate() + moves.truncate() * (clock - moves.w).clamp(0.0, longest)
}

/// From how far away people look at a car.
const SIGHT: f32 = 60.0;

/// Tells them where the car is once it isn't where they take it to be.
fn watch_car(w: &World, now: &mut Moods, it: &mut Memory, dt: f32) -> bool {
    let car = &w.car;
    let here = at(w.road, car.x, 0.0, car.s);
    let speed = (here - std::mem::replace(&mut it.car, here)) / dt.max(0.001);
    // Nobody stares at somebody on foot, or at a car that only stands there.
    // Where everybody has a car, one that only looks for a place to park is nothing to stare at either.
    let (from, to) = if w.road.is_meet() { (9.0, 6.0) } else { (4.5, 2.0) };
    let rolls = w.foot.is_none() && w.car.speed.abs() > if it.rolls { to } else { from };
    let turned = rolls != std::mem::replace(&mut it.rolls, rolls);
    if turned {
        (now.eyes.z, now.eyes.w) = (f32::from(u8::from(rolls)), it.clock);
    }
    if here.distance(expected(now.car, now.pace, it.clock, 1.0)) < 0.35 && now.car.w > 0.0 {
        return turned;
    }
    // Not when it was put somewhere else.
    let speed = if speed.length() < 150.0 { speed } else { Vec3::ZERO };
    now.car = here.extend(SIGHT);
    now.pace = speed.extend(it.clock);
    // Sideways it takes more room.
    let wide = if w.phase == Phase::Playing { 3.7 + 6.0 * car.drift.abs().min(0.8) } else { 0.0 };
    now.near = Vec4::new(wide, car.drift.abs(), 0.0, 0.0);
    true
}

/// What there is to see on a road.
fn on_the_road(w: &World, events: impl Iterator<Item = Event>, it: &mut Memory, now: &Moods, dt: f32) -> Option<Felt> {
    let car = at(w.road, w.car.x, 0.0, w.car.s);
    let mut felt = None;
    let start = at(w.road, 0.0, 0.0, w.road.front_row());
    let lamps = match w.phase {
        Phase::Ready(left) if left <= COUNTDOWN => (COUNTDOWN - left) as u32 + 1,
        Phase::Playing if w.clock < 1.0 => 4,
        _ => 0,
    };
    let before = std::mem::replace(&mut it.lamps, lamps);
    if lamps != before {
        felt = match lamps {
            0 => None,
            4 if before == 0 => None,
            // They count on by themselves.
            2 | 3 if before == lamps - 1 => None,
            4 => Some(Felt::new(Kind::Cheer, 0.9).around(start, 130.0)),
            _ => Some(Felt::new(Kind::Ready, lamps as f32).around(start, 130.0)),
        };
    }
    for event in events {
        let new = match event {
            Event::Holed | Event::Finished => Felt::new(Kind::Cheer, 1.0).around(at(w.road, 0.0, 0.0, COURSE_LENGTH), 220.0),
            Event::Crash | Event::Thrown(_) => Felt::new(Kind::Ooh, 1.0).around(car, 110.0),
            Event::Drift(_, points) if points > 150.0 => Felt::new(Kind::Cheer, (points / 900.0).clamp(0.3, 0.9)).around(car, 90.0),
            Event::Flew(seconds, ..) => Felt::new(Kind::Cheer, (seconds / 2.5).clamp(0.3, 0.9)).around(car, 90.0),
            Event::Stunt(_, points) if points > 100.0 => Felt::new(Kind::Cheer, (points / 700.0).clamp(0.3, 0.8)).around(car, 90.0),
            Event::Trick(.., points) if points > 80.0 => Felt::new(Kind::Cheer, (points / 500.0).clamp(0.35, 0.9)).around(car, 90.0),
            Event::WallPass(_, points) if points > 60.0 => Felt::new(Kind::Cheer, (points / 500.0).clamp(0.35, 0.8)).around(car, 90.0),
            Event::CutUp(_, tight, points) if tight || points > 120.0 => Felt::new(Kind::Cheer, 0.35).around(car, 80.0),
            _ => continue,
        };
        felt = Some(new);
    }
    let holed = holed(w);
    if holed & !std::mem::replace(&mut it.holed, holed) != 0 {
        felt = felt.or(Some(Felt::new(Kind::Cheer, 0.5).around(at(w.road, 0.0, 0.0, COURSE_LENGTH), 220.0)));
    }
    // That was close: past them at speed, nearly over the edge.
    it.calm += dt;
    let (spec, turn) = (w.car.kind.spec(), w.car.yaw + w.car.drift);
    let edge = HALF_ROAD - w.car.x.abs() - spec.half_width * turn.cos().abs() - spec.half_length * turn.sin().abs();
    if felt.is_none() && edge < 0.5 && w.car.speed > 22.0 && it.calm > 2.5 && w.life == Life::Alive {
        let near = now.guests.iter().any(|g| g.place.truncate().distance_squared(car) < 6.5 * 6.5);
        if near {
            it.calm = 0.0;
            // Once it is past, and whoever wasn't there didn't notice.
            felt = Some(Felt::new(Kind::Ooh, 0.5).around(car, 13.0));
        }
    }
    felt
}

/// Which of the others have their ball in.
fn holed(w: &World) -> u32 {
    w.guests.iter().filter(|g| g.holed).map(|g| 1 << (g.id % 32)).fold(0, |a, b| a | b)
}

/// What there is to see around a hole of the putting course.
fn on_the_green(w: &World, events: impl Iterator<Item = Event>, it: &mut Memory) -> Option<Felt> {
    let hole = w.putt.as_ref()?.map();
    let mut felt = None;
    for event in events {
        match event {
            Event::Sunk(hole, strokes) => felt = Some(Felt::new(Kind::Cheer, gladness(hole, strokes))),
            Event::TooFast | Event::BallLost => felt = Some(Felt::new(Kind::Ooh, 1.0)),
            _ => {}
        }
    }
    // Over the rim and out again, as `audio::caddie` hears it.
    let p = w.ball.pos;
    let (away, edge) = ((p.x - hole.cup.0).hypot(p.s - hole.cup.1), hole.floor(hole.cup.0 + CUP_RADIUS + 0.3, hole.cup.1));
    if away < CUP_RADIUS + 0.1 && p.y < edge + sim::BALL_RADIUS - 0.04 {
        it.rim = if p.y < edge { 0 } else { it.rim + 1 };
    } else if std::mem::take(&mut it.rim) > 3 {
        felt = Some(Felt::new(Kind::Ooh, 1.0));
    }
    let down = palace::is_down(w);
    if down && !std::mem::replace(&mut it.down, down) {
        felt = Some(Felt::new(Kind::Clap, 1.0));
    }
    it.down = down;
    let holed = holed(w);
    if holed & !std::mem::replace(&mut it.holed, holed) != 0 {
        felt = Some(Felt::new(Kind::Cheer, 0.16));
    }
    felt
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What somebody does decides what they have, whoever put them there: nobody films or looks out with a cup, or calls
    /// without a phone.
    #[test]
    fn the_right_thing_is_in_the_hand() {
        let all = [Holds::Nothing, Holds::Cup, Holds::Fan, Holds::Phone, Holds::Umbrella];
        for (way, joint) in [(Way::Film, rig::JOINTS + 1), (Way::Call, Joint::Head as usize), (Way::Spy, Joint::Head as usize)] {
            for holds in all {
                let (told, kit) = kit(way, Seat::new(Character::plain(), Transform::IDENTITY, way).with(holds).holds, 0, false);
                let has = |at: usize| kit.iter().any(|(joint, shape)| *joint == at && !shape.is_empty());
                assert!(has(joint), "{way:?} has nothing for it, with {holds:?}");
                assert!(!has(Joint::HandR as usize) && ![Holds::Cup, Holds::Fan].contains(&told), "{way:?} has {holds:?} in the same hand");
            }
        }
    }
}
