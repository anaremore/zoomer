//! The fire out of the exhausts of whoever boosts: our own car, and those of the others.
//!
//! It is cut out of paper: sheets of one color each, one in the other, and pink only where they end. The mesh never
//! changes. `shaders/fire.wesl` bends it, and what each flame does now goes there with its place, as a `MeshTag`.

use std::f32::consts::{PI, TAU};

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, VisibilitySystems},
    light::NotShadowCaster,
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{AsBindGroup, BlendState, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError},
        renderer::RenderQueue,
        storage::GpuShaderBuffer,
    },
    shader::ShaderRef,
};
use sim::{CarKind, Twist};

use crate::{
    Game,
    art::{Ink, Palette, Rgb, linear},
    cabins::Cabin,
    clips::Cast,
    emotes::cars::{self, Shows, Trick},
    net::{Session, view::Ghost},
    scene::{Draw, Look},
    settings::Settings,
};

/// How long it is with a boost that never runs out, next to the usual.
const ENDLESS: f32 = 1.9;
/// Seconds that it takes to go out. It leaves the pipe first, and ends behind the car.
const FADES: f32 = 0.28;
/// The same as in `fire.wesl`: seconds until its movements begin again.
const LOOP: f32 = 4.0;

pub fn plugin(app: &mut App) {
    app.add_plugins((MaterialPlugin::<Blaze>::default(), ExtractResourcePlugin::<Glow>::default()))
        .init_resource::<Fire>()
        .init_resource::<Glow>()
        .add_systems(Update, (burn.after(Draw).in_set(Cast), relight))
        .add_systems(PostUpdate, shine.after(TransformSystems::Propagate).after(VisibilitySystems::VisibilityPropagate));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(Render, send.in_set(RenderSystems::PrepareResources));
    }
}

/// What flames are made of.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(Sheer)]
pub struct Blaze {
    #[uniform(1)]
    look: Palette,
    /// The rim of light around it is, the flame isn't.
    sheer: bool,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sheer(bool);

impl From<&Blaze> for Sheer {
    fn from(it: &Blaze) -> Self {
        Self(it.sheer)
    }
}

impl Material for Blaze {
    fn vertex_shader() -> ShaderRef {
        "embedded://zoomer/shaders/flame.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/flame.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://zoomer/shaders/flame_prepass.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/flame_prepass.wesl".into()
    }

    /// Not even the rim says that one can see through it: the engine draws all such things in a pass of their own, and on
    /// a Mac that costs more than the whole flame, however small they are. `specialize` mixes the rim in instead.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.5)
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Its sheets are inside out, see `Sheets::tube`.
        descriptor.primitive.cull_mode = Some(Face::Back);
        if key.bind_group_data.0 {
            for target in descriptor.fragment.iter_mut().flat_map(|f| &mut f.targets).flatten() {
                target.blend = Some(BlendState::ALPHA_BLENDING);
            }
            // What is behind it still counts, and so does its other sheet.
            if let Some(depth) = &mut descriptor.depth_stencil {
                depth.depth_write_enabled = Some(false);
            }
        }
        Ok(())
    }
}

/// The flame and the rim of light around it, and what each is made of.
#[derive(Resource)]
pub struct Fire([(Handle<Mesh>, Handle<Blaze>); 2]);

impl FromWorld for Fire {
    fn from_world(world: &mut World) -> Self {
        let mut parts = |sheets: Sheets, sheer: bool| {
            let mesh = world.resource_mut::<Assets<Mesh>>().add(sheets.mesh());
            (mesh, world.resource_mut::<Assets<Blaze>>().add(Blaze { look: Palette::sunset(), sheer }))
        };
        Self([parts(jet(), false), parts(rim(), true)])
    }
}

impl Fire {
    /// Both parts, for whoever gets the graphics card ready.
    pub fn parts(&self) -> impl Iterator<Item = impl Bundle + use<>> {
        self.0.clone().into_iter().map(|(mesh, skin)| (Mesh3d(mesh), MeshMaterial3d(skin)))
    }
}

/// One exhaust.
#[derive(Component)]
pub struct Flame {
    /// Nobody for our own car, or an index into `Session::remotes`.
    whose: Option<usize>,
    /// Left (-1) or right (1).
    side: f32,
    /// Seconds that it has burned, and how much of it is there.
    burned: f32,
    lit: f32,
    /// Which way the vehicle looked last, and how fast that changes.
    way: f32,
    turns: f32,
}

/// The rim of light around it, a child of the flame.
#[derive(Component)]
struct Rim;

/// The light of our own fire on the back of the car, and how strong it is. It is no lamp of the engine: every pixel of the
/// picture looks at each of those, and that cost more than the flames. The street has none of it, see `from_fire` in `ink.wesl`.
#[derive(Component)]
struct Warmth(f32);

/// How far it shines, in meters.
const REACH: f32 = 0.8;

/// For each of the two its place and how far it shines, and its color, as `from_fire` reads them.
#[derive(Resource, ExtractResource, Clone, Copy, Default, PartialEq)]
#[extract_app(RenderApp)]
struct Glow([Vec4; 4]);

/// Both of a vehicle.
pub fn light_up(car: &mut ChildSpawnerCommands, whose: Option<usize>, fire: &Fire) {
    for side in [-1.0, 1.0] {
        let [flame, rim] = fire.0.clone().map(|(mesh, skin)| (Mesh3d(mesh), MeshMaterial3d(skin), MeshTag::new(0), NotShadowCaster, NoFrustumCulling));
        let it = Flame { whose, side, burned: 0.0, lit: 0.0, way: 0.0, turns: 0.0 };
        car.spawn((it, flame, Transform::default(), Visibility::Hidden)).with_children(|flame| {
            flame.spawn((Rim, rim, Transform::default()));
            if whose.is_none() {
                flame.spawn((Warmth(0.0), Transform::from_xyz(0.0, 0.02, 0.22), Visibility::Inherited));
            }
        });
    }
}

/// Once everything is where it belongs.
fn shine(fires: Query<(&Warmth, &GlobalTransform, &InheritedVisibility)>, mut glow: ResMut<Glow>) {
    let mut now = Glow::default();
    let burning = fires.iter().filter(|(.., seen)| seen.get());
    for (two, (fire, place, _)) in now.0.chunks_exact_mut(2).zip(burning) {
        two[0] = place.translation().extend(REACH);
        two[1] = Vec4::from_array(linear(0xFF8A3A, 1.0)) * 0.42 * fire.0;
    }
    glow.set_if_neq(now);
}

/// Into the first list of `art::lamplight`, behind its count. The lists may be new in any picture, so as long as there is a
/// fire it goes there again.
fn send(glow: Res<Glow>, lists: Res<RenderAssets<GpuShaderBuffer>>, queue: Res<RenderQueue>, mut sent: Local<Glow>) {
    if *glow == Glow::default() && *sent == *glow {
        return;
    }
    if let Some(lists) = lists.get(AssetId::default()) {
        let bytes: Vec<u8> = glow.0.iter().flat_map(|four| four.to_array()).flat_map(f32::to_ne_bytes).collect();
        queue.write_buffer(&lists.buffer, 16, &bytes);
        *sent = *glow;
    }
}

/// Corners of a flame, as `burning` in `fire.wesl` wants them.
#[derive(Default)]
struct Sheets {
    corners: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

impl Sheets {
    /// A tube so long, with these radii at even steps and a point at its end, and a color for each step, or the last for all
    /// that follow. `which` is 0, or the number of a lick. Turned `inside` out only its far side is drawn, so that
    /// whatever is in it stands before it, from wherever one looks, and the color shows as a rim. What is in it has to be
    /// thinner everywhere, or it comes through.
    fn tube(&mut self, which: usize, long: f32, radii: &[f32], sides: u32, inside: bool, colors: &[[f32; 4]]) {
        let last = radii.len() - 1;
        let start = self.corners.len() as u32;
        let mut ring = |i: usize, color: [f32; 4]| {
            let (first, along) = (self.corners.len() as u32, i as f32 / last as f32);
            for j in 0..sides {
                // Four stand on a corner, as diamonds do.
                let a = (j as f32 + if sides == 4 { 0.0 } else { 0.5 }) / sides as f32 * TAU;
                self.corners.push(Vec3::new(a.cos() * radii[i], a.sin() * radii[i], along * long));
                self.uvs.push([which as f32, along]);
                self.colors.push(color);
            }
            first
        };
        // Each step has corners of its own, for a hard edge between two colors.
        let bands: Vec<(u32, u32)> = (0..last)
            .map(|i| {
                let color = colors[i.min(colors.len() - 1)];
                (ring(i, color), ring(i + 1, color))
            })
            .collect();
        let mut face = |a: u32, b: u32, c: u32| self.faces.extend(if inside { [a, c, b] } else { [a, b, c] });
        for (n, (low, high)) in bands.into_iter().enumerate() {
            for j in 0..sides {
                let next = (j + 1) % sides;
                if n + 1 < last {
                    face(low + j, low + next, high + next);
                }
                face(low + j, if n + 1 < last { high + next } else { low + next }, high + j);
            }
        }
        // The end at the pipe is closed.
        for j in 1..sides - 1 {
            face(start, start + j + 1, start + j);
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![Vec3::Y; self.corners.len()])
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.corners)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.faces))
    }
}

const PINK: Rgb = 0xFF1F8F;
const ORANGE: Rgb = 0xF47A2A;
const YELLOW: Rgb = 0xFFC93C;
const CREAM: Rgb = 0xFFF3CF;
/// How long the outermost sheet is in meters, and how thick at each step.
const LONG: f32 = 1.42;
const THICK: [f32; 7] = [0.065, 0.185, 0.200, 0.180, 0.135, 0.075, 0.0];

/// Yellow and orange, and pink only where it ends, in a few licks.
fn jet() -> Sheets {
    let [pink, orange, yellow, cream] = [PINK, ORANGE, YELLOW, CREAM].map(|c| linear(c, 1.0));
    let mut it = Sheets::default();
    it.tube(0, LONG, &THICK, 7, true, &[orange, orange, orange, pink]);
    it.tube(0, LONG * 0.80, &[0.060, 0.168, 0.160, 0.095, 0.0], 7, true, &[orange]);
    it.tube(0, LONG * 0.60, &[0.055, 0.142, 0.110, 0.0], 6, true, &[yellow]);
    it.tube(0, LONG * 0.33, &[0.050, 0.088, 0.057, 0.0], 6, false, &[cream]);
    for lick in 1..=3 {
        it.tube(lick, 0.0, &[0.0, 0.070, 0.043, 0.0], 4, false, &[orange, pink]);
    }
    it
}

/// A tiny glow, cut out of paper too: two thin sheets around the flame that one can nearly see through.
fn rim() -> Sheets {
    let mut it = Sheets::default();
    for (out, much) in [(0.022, 0.16), (0.046, 0.09)] {
        let mut thick = THICK.map(|r| r + out);
        thick[6] = 0.0;
        it.tube(0, LONG + out * 1.5, &thick, 9, true, &[linear(0xFFA04A, much)]);
    }
    it
}

/// Whether there is only one exhaust, on the right.
fn has_one(kind: CarKind) -> bool {
    kind.is_bike() || matches!(kind, CarKind::Dogleg | CarKind::Pickup | CarKind::Bus)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// What a flame looks like in one picture, besides how long it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    time: f32,
    /// How far its end hangs to the right, from -1 to 1.
    bend: f32,
    /// How much of it is over, how solid its car is, and how much it may move.
    gone: f32,
    solid: f32,
    calm: f32,
}

impl Pose {
    /// All of it in 32 bits, which `pose_of` in `fire.wesl` takes apart.
    fn tag(self) -> u32 {
        let share = |x: f32, most: f32| (x.clamp(0.0, 1.0) * most).round() as u32;
        let time = (self.time.rem_euclid(LOOP) / LOOP * 4096.0) as u32 & 4095;
        // 63 is straight.
        let bend = ((self.bend.clamp(-1.0, 1.0) + 1.0) * 63.0).round() as u32;
        time | bend << 12 | share(self.gone, 63.0) << 19 | share(self.solid, 31.0) << 25 | share(self.calm, 3.0) << 30
    }
}

impl Flame {
    /// A flame lies where its car has been, so it needs to know how that turns.
    fn turn(&mut self, way: f32, dt: f32) {
        let turned = (way - self.way + PI).rem_euclid(TAU) - PI;
        self.way = way;
        // Put somewhere else, it hasn't turned.
        if dt > 0.0 && turned.abs() < 0.3 {
            self.turns += (turned / dt - self.turns) * (1.0 - (-dt / 0.09).exp());
        }
    }

    /// Whether there is something of it to see.
    fn goes_on(&mut self, boosting: bool, dt: f32) -> bool {
        if boosting {
            self.burned = if self.lit < 0.35 { 0.0 } else { self.burned + dt };
            self.lit = 1.0;
        } else {
            self.lit = (self.lit - dt / FADES).max(0.0);
        }
        self.lit > 0.0
    }

    /// How far it reaches: it shoots out, falls back a little too far and settles.
    fn long(&self) -> f32 {
        let kick = 1.0 + 0.75 * (-self.burned / 0.11).exp() * (self.burned * 13.0).cos();
        // Not there at once, or it would be a hard cut.
        kick * (0.35 + 0.65 * smooth(self.burned / 0.05))
    }
}

/// A flame as `burn` needs it, and what hangs on it.
type Burning<'a> = (&'a mut Flame, &'a mut Transform, &'a mut Visibility, &'a mut MeshTag, &'a ChildOf, &'a Children);

fn burn(
    (game, session, settings, time, shows): (Res<Game>, Res<Session>, Res<Settings>, Res<Time>, Res<Shows>),
    ghosts: Res<Assets<Ghost>>,
    mut flames: Query<Burning, Without<Rim>>,
    cars: Query<(&Transform, Option<&MeshMaterial3d<Ghost>>), Without<Flame>>,
    mut rims: Query<&mut MeshTag, With<Rim>>,
    mut lights: Query<&mut Warmth>,
) {
    let (w, dt) = (&game.world, time.delta_secs());
    for (mut flame, mut t, mut seen, mut tag, on, parts) in &mut flames {
        let remote = flame.whose.map(|i| session.remotes.get(i));
        let (kind, boosting, speed, drift, left) = match remote {
            None => (w.car.kind, w.car.boosting, w.car.speed, w.car.drift, w.boost),
            // Nobody is told how much the others have left.
            Some(Some(r)) => (r.kind, r.boosting, r.car_speed, r.drift, 1.0),
            Some(None) => (CarKind::Coupe, false, 0.0, 0.0, 1.0),
        };
        let boosting = boosting || shows.of(on.parent(), Trick::Flames).is_some_and(cars::spits);
        let Ok((car, skin)) = cars.get(on.parent()) else { continue };
        let ahead = car.rotation * Vec3::NEG_Z;
        flame.turn(ahead.x.atan2(-ahead.z), dt);
        // Out of sight and not small, or motion blur would make a smear of the first picture.
        let burns = flame.goes_on(boosting, dt) && !(has_one(kind) && flame.side < 0.0);
        seen.set_if_neq(if burns { Visibility::Inherited } else { Visibility::Hidden });
        if !burns {
            continue;
        }
        // It gets short before there is none left.
        let much = if w.twist == Some(Twist::FullTank) { ENDLESS } else { 0.62 + 0.38 * smooth(left / 0.22) };
        let long = much * flame.long() * (0.86 + 0.28 * (speed / kind.spec().boost_top_speed).clamp(0.0, 1.0));
        let size = if kind.is_bike() { 0.62 } else { 1.0 };
        let cabin = remote.flatten().map_or_else(|| Cabin::mine(w), |r| Cabin::at(w, r.ride, r.kind));
        *t = Transform::from_translation(cabin.exhaust() * Vec3::new(flame.side, 1.0, 1.0)).with_scale(Vec3::new(1.0, 1.0, long) * size);
        let pose = Pose {
            // The two of a car don't move as one, nor do two cars.
            time: w.time + flame.side * 0.37 + flame.whose.map_or(0.0, |i| i as f32 + 1.0) * 0.61,
            // More than that, and in a long bend it would lie across the road.
            bend: (flame.turns * 1.5 + drift * 0.9).clamp(-0.38, 0.38),
            gone: 1.0 - flame.lit,
            // Seen through, as their car is.
            solid: skin.and_then(|skin| ghosts.get(&skin.0)).map_or(1.0, Ghost::solid),
            calm: settings.effects.strength(),
        };
        let new = pose.tag();
        *tag = MeshTag::new(new);
        for part in parts.iter() {
            if let Ok(mut rim) = rims.get_mut(part) {
                *rim = MeshTag::new(new);
            } else if let Ok(mut light) = lights.get_mut(part) {
                light.0 = flame.lit * smooth(flame.burned / 0.08 + 0.3);
            }
        }
    }
}

/// Flames are in the same haze as everything else.
fn relight(look: Res<Look>, inks: Res<Assets<Ink>>, fire: Res<Fire>, mut blazes: ResMut<Assets<Blaze>>) {
    let Some(now) = inks.get(&look.ink).map(|ink| ink.look) else { return };
    for (_, skin) in &fire.0 {
        if blazes.get(skin).is_some_and(|b| b.look != now) && let Some(mut blaze) = blazes.get_mut(skin) {
            blaze.look = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_holds_all_of_a_pose() {
        let pose = Pose { time: 9.0, bend: 0.0, gone: 0.0, solid: 1.0, calm: 1.0 };
        let tag = pose.tag();
        assert_eq!([tag & 4095, tag >> 12 & 127, tag >> 19 & 63, tag >> 25 & 31, tag >> 30], [1024, 63, 0, 31, 3]);
        // What is too much stays in its own bits.
        let far = Pose { time: -1.0, bend: 7.0, gone: 3.0, solid: -2.0, calm: 0.4 };
        let tag = far.tag();
        assert_eq!([tag & 4095, tag >> 12 & 127, tag >> 19 & 63, tag >> 25 & 31, tag >> 30], [3072, 126, 63, 0, 1]);
    }

    /// The inner one would come through otherwise, in specks.
    #[test]
    fn sheets_lie_in_each_other() {
        let it = jet();
        let sheets = it.corners.iter().zip(&it.uvs).filter(|(_, uv)| uv[0] == 0.0);
        for (at, _) in sheets {
            let along = (at.z / LONG * 6.0).min(5.999);
            let (low, part) = (THICK[along as usize], along.fract());
            let most = low + (THICK[along as usize + 1] - low) * part;
            assert!(at.truncate().length() <= most + 1e-4, "{at} is outside of {most}");
        }
    }

    #[test]
    fn it_goes_out_and_not_at_once() {
        let mut flame = Flame { whose: None, side: 1.0, burned: 0.0, lit: 0.0, way: 0.0, turns: 0.0 };
        assert!(!flame.goes_on(false, 0.016));
        assert!(flame.goes_on(true, 0.016));
        assert!(flame.goes_on(false, 0.1) && !flame.goes_on(false, FADES));
        // Paused, nothing changes.
        assert!(flame.goes_on(true, 0.0) && flame.goes_on(false, 0.0));
    }
}
