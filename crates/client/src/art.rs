//! Shared look: the three custom shaders and a tiny low-poly mesh builder.

use std::{
    cell::Cell,
    collections::{HashMap, HashSet, hash_map::Entry},
};

use bevy::{
    asset::{RenderAssetUsages, embedded_asset, io::embedded::EmbeddedAssetRegistry},
    core_pipeline::{
        Core3dSystems,
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
    },
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology},
    platform::hash::FixedHasher,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        RenderApp,
        extract_component::ExtractComponent,
        render_resource::{
            AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        },
        storage::ShaderBuffer,
    },
    shader::{ShaderRef, load_shader_library},
    tasks::{AsyncComputeTaskPool, ComputeTaskPool, TaskPool},
};

/// Where the engine keeps its motion blur, and what we use instead. It draws the same with less work.
const BLUR: (&str, &[u8]) = ("bevy_post_process/motion_blur/motion_blur.wesl", include_bytes!("shaders/motion_blur.wesl"));

/// After the plugins of the engine, whose shaders are only read once it draws.
pub fn plugin(app: &mut App) {
    app.world().resource::<EmbeddedAssetRegistry>().insert_asset(BLUR.0.into(), BLUR.0.as_ref(), BLUR.1);
    load_shader_library!(app, "shaders/look.wesl");
    load_shader_library!(app, "shaders/living.wesl");
    load_shader_library!(app, "shaders/ground.wesl");
    load_shader_library!(app, "shaders/leaves.wesl");
    embedded_asset!(app, "shaders/ink.wesl");
    load_shader_library!(app, "shaders/paper.wesl");
    embedded_asset!(app, "shaders/crowd.wesl");
    load_shader_library!(app, "shaders/crowd_joints.wesl");
    embedded_asset!(app, "shaders/crowd_ink.wesl");
    embedded_asset!(app, "shaders/crowd_prepass.wesl");
    embedded_asset!(app, "shaders/puffs.wesl");
    embedded_asset!(app, "shaders/puffs_prepass.wesl");
    embedded_asset!(app, "shaders/ghost_prepass.wesl");
    load_shader_library!(app, "shaders/fire.wesl");
    embedded_asset!(app, "shaders/flame.wesl");
    embedded_asset!(app, "shaders/flame_prepass.wesl");
    embedded_asset!(app, "shaders/sky.wesl");
    embedded_asset!(app, "shaders/print.wesl");
    embedded_asset!(app, "fonts/Kanit-BoldItalic.ttf");
    embedded_asset!(app, "fonts/Kanit-MediumItalic.ttf");
    embedded_asset!(app, "courses/long-drive.png");
    embedded_asset!(app, "courses/coast-bends.png");
    embedded_asset!(app, "courses/rough-side.png");
    embedded_asset!(app, "courses/midnight-spiral.png");
    embedded_asset!(app, "courses/beach-boulevard.png");
    embedded_asset!(app, "courses/putt-palace.png");
    embedded_asset!(app, "courses/cut-up.png");
    embedded_asset!(app, "courses/quarry-drop.png");
    embedded_asset!(app, "courses/movie-studio.png");
    embedded_asset!(app, "courses/final-approach.png");
    embedded_asset!(app, "courses/divot-downs.png");
    embedded_asset!(app, "courses/bunker-hill.png");
    embedded_asset!(app, "rules/bus-drivers.png");
    embedded_asset!(app, "rules/scooter-club.png");
    embedded_asset!(app, "rules/cart-party.png");
    embedded_asset!(app, "rules/black-ice.png");
    embedded_asset!(app, "rules/rush-hour.png");
    embedded_asset!(app, "rules/moon-ball.png");
    embedded_asset!(app, "rules/endless-boost.png");
    embedded_asset!(app, "rules/bumper-cars.png");
    embedded_asset!(app, "rules/no-brakes.png");
    embedded_asset!(app, "rules/mixed-up-leader.png");
    embedded_asset!(app, "rules/ice-cream-duty.png");
    embedded_asset!(app, "rules/fore.png");
    embedded_asset!(app, "rules/wrong-way-up.png");
    embedded_asset!(app, "rules/mixed-up-steering.png");
    embedded_asset!(app, "rules/pea-soup.png");
    embedded_asset!(app, "courses/downhill.png");
    embedded_asset!(app, "courses/car-meet.png");
    embedded_asset!(app, "courses/casino.png");
    app.add_plugins((
        MaterialPlugin::<Ink>::default(),
        MaterialPlugin::<Sky>::default(),
        FullscreenMaterialPlugin::<Print>::default(),
    ));
    app.init_resource::<Lamps>();
    let _ = app.world_mut().resource_mut::<Assets<ShaderBuffer>>().insert(&Handle::default(), lamplight(&[]));
}

/// How a course looks: its light, haze and sky. `CourseLook` holds one for each course.
/// Colors are linear, see `tone`. The same as in `look.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub struct Palette {
    /// Towards the painted sun or moon. `with_sun` keeps it in step with `disc`. Last: how much
    /// of its motion paint that moves has lost, 0..1. See `epic::settle_down`.
    pub sun: Vec4,
    /// What distance fades into away from the sun, and how far off that is, in meters.
    pub haze: Vec4,
    /// The same towards the sun, and how much of it covers things that glow.
    pub haze_sun: Vec4,
    /// Tints everything in the light. Last: how strong the headlights are.
    pub light: Vec4,
    /// What is in the shade: its color times `shade`, plus `deep`, plus a little `bounce`
    /// from the ground.
    pub shade: Vec4,
    pub deep: Vec4,
    pub bounce: Vec4,
    /// The same for leaves, and the light that shines through them, with its strength.
    pub leaf_shade: Vec4,
    pub leaf_deep: Vec4,
    pub leaf_glow: Vec4,
    /// The bright edge around things that stand before the sun, with its strength.
    pub rim: Vec4,
    /// The highlight on paint, and the upper sky seen in it.
    pub shine: Vec4,
    pub gloss: Vec4,
    /// Light strokes on the sea, and the road of light under the sun with its strength.
    pub foam: Vec4,
    pub glitter: Vec4,
    /// Bands of sky from the bottom up, each with the height in radians where it starts.
    pub bands: [Vec4; 5],
    /// The sun or moon: to the right of north and up in radians, its size (1 is the sun of
    /// the coast), and how full of stars the sky is, 0..0.3.
    pub disc: Vec4,
    /// Its two halos and itself, outside in, each with its strength.
    pub rings: [Vec4; 3],
    /// Clouds with how solid they are, and their undersides with how much more of the sky
    /// they cover: 0 for the few of the coast, 0.06 for a lot.
    pub cloud: Vec4,
    pub cloud_under: Vec4,
    /// Far, middle and near hills, each with its height (1 is that of the coast).
    pub hills: [Vec4; 3],
    /// Hills rise between these two directions, on the left if the first is the larger. Then: how much of the rest has islands,
    /// and how high the skyline of a city stands (0 for none, 1 is a big one).
    pub land: Vec4,
    /// Lit windows in the skyline, and the share of them that is lit.
    pub windows: Vec4,
    /// First: how much rain has darkened the ground, 0..1. Second: how clearly drops are seen
    /// to land on it. Third: how much ice is on it. See `rain.rs`.
    pub rain: Vec4,
}

/// A color of the palette for a shader, with a number to go with it.
pub fn tone(color: Rgb, number: f32) -> Vec4 {
    linear(color, number).into()
}

impl Palette {
    /// The coast in the evening.
    pub fn sunset() -> Self {
        let v = Vec4::new;
        Self {
            sun: v(-0.1969, 0.1346, -0.9711, 0.0),
            haze: v(0.86, 0.47, 0.36, 900.0),
            haze_sun: v(1.0, 0.63, 0.34, 0.35),
            light: v(1.0, 1.0, 1.0, 0.0),
            shade: v(0.40, 0.33, 0.60, 0.0),
            deep: v(0.012, 0.006, 0.035, 0.0),
            bounce: v(1.0, 0.55, 0.9, 0.0),
            leaf_shade: v(0.36, 0.42, 0.62, 0.0),
            leaf_deep: v(0.008, 0.010, 0.030, 0.0),
            leaf_glow: v(0.62, 0.42, 0.10, 0.8),
            rim: v(1.0, 0.78, 0.45, 1.0),
            shine: v(1.0, 0.93, 0.78, 0.0),
            gloss: v(0.62, 0.23, 0.32, 0.0),
            foam: v(0.72, 0.42, 0.36, 0.0),
            glitter: v(1.0, 0.80, 0.50, 0.8),
            bands: [
                v(1.0, 0.66, 0.36, 0.0),
                v(1.0, 0.53, 0.30, 0.085),
                v(0.93, 0.39, 0.29, 0.205),
                v(0.72, 0.27, 0.32, 0.355),
                v(0.42, 0.18, 0.33, 0.555),
            ],
            disc: v(-0.20, 0.135, 1.0, 0.0),
            rings: [v(1.0, 0.72, 0.42, 0.35), v(1.0, 0.80, 0.50, 0.5), v(1.0, 0.95, 0.76, 1.0)],
            cloud: v(1.0, 0.70, 0.50, 0.9),
            cloud_under: v(0.82, 0.33, 0.34, 0.0),
            hills: [v(0.78, 0.36, 0.36, 1.0), v(0.52, 0.22, 0.35, 1.0), v(0.30, 0.13, 0.30, 1.0)],
            land: v(-0.10, 0.55, 0.35, 0.0),
            windows: Vec4::ZERO,
            rain: Vec4::ZERO,
        }
    }

    /// The city on a clear night. Things in the light stay bright
    /// enough to read at speed.
    pub fn night() -> Self {
        Self {
            haze: tone(0x2C2A66, 800.0),
            haze_sun: tone(0x4A3A80, 0.25),
            light: tone(0xC3C8F2, 0.42),
            shade: Vec4::new(0.30, 0.30, 0.55, 0.0),
            deep: Vec4::new(0.006, 0.006, 0.028, 0.0),
            bounce: Vec4::new(0.8, 0.7, 1.3, 0.0),
            leaf_shade: Vec4::new(0.24, 0.32, 0.55, 0.0),
            leaf_deep: Vec4::new(0.004, 0.007, 0.024, 0.0),
            leaf_glow: tone(0x6E7FC8, 0.5),
            rim: tone(0xBFD0FF, 0.8),
            shine: tone(0xEAF0FF, 0.0),
            gloss: tone(0x3A2F7A, 0.0),
            foam: tone(0x6C78C0, 0.0),
            glitter: tone(0xDDE6FF, 0.8),
            bands: [
                tone(0x4B3E8C, 0.0),
                tone(0x382F7A, 0.07),
                tone(0x292566, 0.17),
                tone(0x1D1C52, 0.32),
                tone(0x141440, 0.54),
            ],
            rings: [tone(0x4A4694, 0.6), tone(0x6F6BB8, 0.7), tone(0xFFF4DA, 1.0)],
            cloud: tone(0x5A519C, 0.8),
            cloud_under: tone(0x352F72, 0.0),
            hills: [tone(0x2E2A66, 1.0), tone(0x231F54, 1.0), tone(0x191640, 1.0)],
            land: Vec4::new(-0.10, 0.55, 0.0, 1.0),
            windows: tone(0xFFCE7A, 0.34),
            // Dry: reflections on the road take the eye off the ball.
            ..Self::sunset()
        }
        .with_sun(-0.32, 0.30, 0.8, 0.16)
    }

    /// On the way to another one, 0..1.
    pub fn mix(self, to: Self, share: f32) -> Self {
        let mix = |a: Vec4, b: Vec4| a.lerp(b, share);
        let all = |a: [Vec4; 3], b: [Vec4; 3]| std::array::from_fn(|i| mix(a[i], b[i]));
        let disc = mix(self.disc, to.disc);
        Self {
            haze: mix(self.haze, to.haze),
            haze_sun: mix(self.haze_sun, to.haze_sun),
            light: mix(self.light, to.light),
            shade: mix(self.shade, to.shade),
            deep: mix(self.deep, to.deep),
            bounce: mix(self.bounce, to.bounce),
            leaf_shade: mix(self.leaf_shade, to.leaf_shade),
            leaf_deep: mix(self.leaf_deep, to.leaf_deep),
            leaf_glow: mix(self.leaf_glow, to.leaf_glow),
            rim: mix(self.rim, to.rim),
            shine: mix(self.shine, to.shine),
            gloss: mix(self.gloss, to.gloss),
            foam: mix(self.foam, to.foam),
            glitter: mix(self.glitter, to.glitter),
            bands: std::array::from_fn(|i| mix(self.bands[i], to.bands[i])),
            rings: all(self.rings, to.rings),
            cloud: mix(self.cloud, to.cloud),
            cloud_under: mix(self.cloud_under, to.cloud_under),
            hills: all(self.hills, to.hills),
            land: mix(self.land, to.land),
            windows: mix(self.windows, to.windows),
            rain: mix(self.rain, to.rain),
            ..self
        }
        .with_sun(disc.x, disc.y, disc.z, disc.w)
    }

    /// Puts the sun or moon somewhere else: see `disc` for the numbers.
    pub fn with_sun(mut self, right: f32, up: f32, size: f32, stars: f32) -> Self {
        self.disc = Vec4::new(right, up, size, stars);
        self.sun = Vec4::new(right.sin() * up.cos(), up.sin(), -right.cos() * up.cos(), 0.0);
        self
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::sunset()
    }
}

/// Something bright that shines on the ground around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub place: Vec3,
    pub color: Rgb,
    /// Half of how wide it is.
    pub wide: f32,
    /// How far around it the ground is lit.
    pub reach: f32,
}

/// As many lamps as a piece of ground can have.
pub const LAMPS: usize = 24;

/// The lamps of all the ground there is, a list for each piece. What stands there says which
/// one is its own with `lit_by`. An `Ink` for each piece would be simpler, but the engine
/// gets everything ready once more for every material there is.
#[derive(Resource, Default)]
pub struct Lamps(pub Vec<Vec<Lamp>>);

/// Says which of the lists in `Lamps` a piece of ground has. The low bits are taken, see `epic::midas`.
pub fn lit_by(list: usize) -> MeshTag {
    MeshTag::new((list as u32 + 1) << 8)
}

/// All lamps the way `ink.wesl` reads them: how many, then two for each. The first list stays
/// empty, for everything that isn't ground, and has the light of our boost flames behind that, see `flame`. Lamps past the first `LAMPS` are left out.
pub fn lamplight(lists: &[Vec<Lamp>]) -> ShaderBuffer {
    let mut all = vec![[0.0f32; 4]; (lists.len() + 1) * (1 + LAMPS * 2)];
    for (row, lamps) in all.chunks_exact_mut(1 + LAMPS * 2).skip(1).zip(lists) {
        row[0][0] = lamps.len().min(LAMPS) as f32;
        for (two, lamp) in row[1..].chunks_exact_mut(2).zip(lamps) {
            two[0] = lamp.place.extend(lamp.wide).to_array();
            two[1] = tone(lamp.color, lamp.reach).to_array();
        }
    }
    all.into()
}

/// One material for the whole world. Color lives in the mesh. The menus use the default
/// one, and a course has its own, see `courses.rs`.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Ink {
    #[uniform(1)]
    pub look: Palette,
    /// There is only one, under the default handle.
    #[storage(2, read_only)]
    lamps: Handle<ShaderBuffer>,
}

impl Ink {
    pub fn new(look: Palette) -> Self {
        Self { look, lamps: Handle::default() }
    }
}

impl Default for Ink {
    fn default() -> Self {
        Self::new(Palette::sunset())
    }
}

impl Material for Ink {
    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/ink.wesl".into()
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The depth pass draws both sides unless told otherwise, and then the inside
        // of the car's windows hides the whole world from the driver.
        descriptor.primitive.cull_mode = Some(Face::Back);
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct Sky {
    #[uniform(1)]
    pub look: Palette,
}

impl Material for Sky {
    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/sky.wesl".into()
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
        // Seen from the inside.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// See `print.wesl`.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct Print {
    /// Speed, time, flash, strength.
    pub settings: Vec4,
    /// Where the ball is on the screen, which keeps its color.
    pub ball: Vec4,
    /// How much of the other colors is gone, 0..1.
    pub gray: f32,
}

impl FullscreenMaterial for Print {
    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/print.wesl".into()
    }

    fn schedule_configs(
        system: ScheduleConfigs<BoxedSystem>,
    ) -> ScheduleConfigs<BoxedSystem> {
        // Speed lines and grain go on top of motion blur, not through it.
        system
            .in_set(Core3dSystems::PostProcess)
            .after(bevy::post_process::motion_blur::motion_blur)
            .before(bevy::core_pipeline::tonemapping::tonemapping)
    }
}

/// An sRGB color as printed on the palette, e.g. `0xE8503A`.
pub type Rgb = u32;

pub fn linear(color: Rgb, alpha: f32) -> [f32; 4] {
    let c = Color::srgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8).to_linear();
    [c.red, c.green, c.blue, alpha]
}

/// What a face is made of. See `ink.wesl`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    Lit,
    /// Shiny, with the sky in it.
    Paint,
    Glass,
    /// Lets light through.
    Leaves,
    /// Ground with pools of light under the lamps around it. See `courses.rs`.
    Wet,
    /// Paint that moves. These have no color: in its place is where on the car a corner is, so
    /// that the pattern stays there whatever happens to the car. See `Facet::live`.
    Galaxy,
    Lava,
    Chrome,
    Gold,
    /// A flat piece of mirror in this color, on a disco ball.
    Mirror,
    /// Mown, with lines that say which way it slopes. Lit by lamps like `Wet`.
    Felt,
    /// Your own ball: round like everything else, but bright in any light, so it is never lost.
    Ball,
    /// The sides of a dimple in it, too small for a highlight of their own: that would only flicker.
    Bowl,
    /// Painted as the lamps of a room show it, whatever the sun does. How much of their light a corner gets is added
    /// to the number, 0..0.95, and prints three tones with a hard edge. See `lot::casino::light`.
    Lamplit,
}

impl Surface {
    /// As it is written in the last number of a color.
    pub const fn number(self) -> f32 {
        match self {
            Surface::Lit => 1.0,
            Surface::Paint => 2.0,
            Surface::Glass => 3.0,
            Surface::Leaves => 4.0,
            Surface::Wet => 5.0,
            Surface::Galaxy => 6.0,
            Surface::Lava => 7.0,
            Surface::Chrome => 8.0,
            Surface::Gold => 9.0,
            Surface::Mirror => 10.0,
            Surface::Felt => 11.0,
            Surface::Ball => 12.0,
            Surface::Bowl => 13.0,
            Surface::Lamplit => 14.0,
        }
    }
}

/// Whether this is paint that moves.
pub fn is_living(surface: f32) -> bool {
    (5.5..9.5).contains(&surface)
}

/// Builds flat-shaded meshes. Forward is -z, up is y, right is x.
#[derive(Clone, Default)]
pub struct Shape {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
    alpha: Option<f32>,
}

/// One triangle on its own, to rework what has been drawn already. See `trim.rs`.
#[derive(Clone, Copy)]
pub struct Facet {
    pub at: [Vec3; 3],
    pub normals: [Vec3; 3],
    /// Linear, with the surface in the last number.
    pub colors: [[f32; 4]; 3],
}

impl Facet {
    /// Paints it with something that moves.
    pub fn live(&mut self, surface: Surface) {
        self.colors = self.at.map(|p| [p.x, p.y, p.z, surface.number()]);
    }

    /// Which way it looks, however it is shaded.
    pub fn way(&self) -> Vec3 {
        self.span().normalize_or_zero()
    }

    /// The same, and as long as twice its area.
    fn span(&self) -> Vec3 {
        let [a, b, c] = self.at;
        (b - a).cross(c - a)
    }

    /// How far it is above a point, if it is over or under it at all.
    pub fn over(&self, p: Vec3) -> Option<f32> {
        let [a, b, c] = self.at.map(|q| q.xz() - p.xz());
        let shares = [b.perp_dot(c), c.perp_dot(a), a.perp_dot(b)];
        let all: f32 = shares.iter().sum();
        let within = all.abs() > 1e-9 && shares.iter().all(|s| s * all >= 0.0);
        within.then(|| (0..3).map(|i| self.at[i].y * shares[i] / all).sum::<f32>() - p.y)
    }

    /// Its size across its longest edge.
    fn width(&self) -> f32 {
        let [a, b, c] = self.at;
        self.span().length() / a.distance(b).max(b.distance(c)).max(c.distance(a)).max(1e-6)
    }

    /// Cuts it along a plane, given by its normal and how far out it lies: what is in
    /// front of it, and what is behind.
    pub fn cut(&self, normal: Vec3, out: f32, front: &mut Vec<Facet>, back: &mut Vec<Facet>) {
        let away = self.at.map(|p| p.dot(normal) - out);
        for (sign, to) in [(1.0, front), (-1.0, back)] {
            if away.iter().all(|d| d * sign >= -1e-5) {
                // All of it, unless it lies in the plane. Then it counts as in front.
                if sign > 0.0 || away.iter().any(|d| *d < -1e-5) {
                    to.push(*self);
                }
                continue;
            }
            let mut kept: Vec<(Vec3, Vec3, [f32; 4])> = Vec::with_capacity(4);
            for i in 0..3 {
                let j = (i + 1) % 3;
                let (a, b) = (away[i] * sign, away[j] * sign);
                // Whatever lies in the plane belongs to both sides, or one of them would have a hole there.
                if a >= -1e-5 {
                    kept.push((self.at[i], self.normals[i], self.colors[i]));
                }
                if (a > 1e-5 && b < -1e-5) || (a < -1e-5 && b > 1e-5) {
                    let t = a / (a - b);
                    let (from, to) = (self.colors[i], self.colors[j]);
                    let color = std::array::from_fn(|k| from[k] + (to[k] - from[k]) * t);
                    kept.push((self.at[i].lerp(self.at[j], t), self.normals[i].lerp(self.normals[j], t), color));
                }
            }
            for k in 1..kept.len().saturating_sub(1) {
                let three = [kept[0], kept[k], kept[k + 1]];
                to.push(Facet { at: three.map(|c| c.0), normals: three.map(|c| c.1), colors: three.map(|c| c.2) });
            }
        }
    }
}

fn bits(p: Vec3) -> [u32; 3] {
    // The same for both kinds of zero.
    p.to_array().map(|v| (v + 0.0).to_bits())
}

/// Makes one corner of all those of the same color that are within the same `step`, counted
/// from `low`, and leaves out the faces that had their corners there.
fn joined(faces: &[Facet], low: Vec3, step: f32) -> Vec<Facet> {
    let mut stays: HashMap<([i32; 3], [u32; 4]), Vec3> = HashMap::new();
    let mut seen: HashSet<[[u32; 3]; 3]> = HashSet::new();
    let mut left = Vec::new();
    for old in faces {
        let color = old.colors[0].map(f32::to_bits);
        let at = old.at.map(|p| {
            let cell = ((p - low) / step).round().as_ivec3().to_array();
            *stays.entry((cell, color)).or_insert(p)
        });
        let new = Facet { at, ..*old };
        // The same face twice would flicker.
        let mut ends = at.map(bits);
        let first = (0..3).min_by_key(|&k| ends[k]).unwrap_or(0);
        ends.rotate_left(first);
        if new.span().dot(old.span()) > 0.0 && seen.insert(ends) {
            left.push(new);
        }
    }
    left
}

/// Paint without a shine: drawn as `Lit`, but still known as paint.
pub const MATTE: f32 = 1.25;

/// The other way round: shines like `Paint`, but it is chrome or the like, which no paint shop and no dent changes.
pub const POLISHED: f32 = 2.25;

/// Ground that stays where it is: drawn as `Lit`, with the marks of `ground.wesl` on it.
const GROUND: f32 = 1.04;

pub fn is_paint(color: [f32; 4]) -> bool {
    color[3] == 2.0 || color[3] == MATTE || is_living(color[3])
}

/// A rod that is shorter than this, for its radius, is a disc.
const COIN: f32 = 0.75;

impl Shape {
    /// Takes out every triangle that `pick` wants.
    pub fn take(&mut self, pick: impl Fn(&Facet) -> bool) -> Vec<Facet> {
        let old = std::mem::take(self);
        self.alpha = old.alpha;
        let mut taken = Vec::new();
        for it in old.faces() {
            if pick(&it) { taken.push(it) } else { self.put(&it) }
        }
        taken
    }

    pub fn faces(&self) -> impl Iterator<Item = Facet> {
        (0..self.positions.len()).step_by(3).map(|i| Facet {
            at: [0, 1, 2].map(|k| self.positions[i + k]),
            normals: [0, 1, 2].map(|k| self.normals[i + k]),
            colors: [0, 1, 2].map(|k| self.colors[i + k]),
        })
    }

    pub fn put(&mut self, it: &Facet) {
        self.positions.extend(it.at);
        self.normals.extend(it.normals);
        self.colors.extend(it.colors);
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// How many corners there are so far. See `bend`.
    pub fn count(&self) -> usize {
        self.positions.len()
    }

    /// Shades all faces after the first `from` corners as if they looked where `way` says.
    pub fn bend(&mut self, from: usize, way: impl Fn(Vec3) -> Vec3) {
        for (normal, at) in self.normals.iter_mut().zip(&self.positions).skip(from) {
            *normal = way(*at).normalize_or(*normal);
        }
    }

    /// Moves all corners after the first `from`, and leaves the way their faces look as it is.
    pub fn shift(&mut self, from: usize, to: impl Fn(Vec3) -> Vec3) {
        self.positions.iter_mut().skip(from).for_each(|p| *p = to(*p));
    }

    /// Presses all of it after the first `from` corners into another shape, and turns its faces along.
    pub fn mold(&mut self, from: usize, to: impl Fn(Vec3) -> Vec3) {
        const STEP: f32 = 0.0005;
        for (at, normal) in self.positions.iter_mut().zip(&mut self.normals).skip(from) {
            let a = normal.any_orthonormal_vector();
            let along = |way: Vec3| to(*at + way * STEP) - to(*at - way * STEP);
            *normal = along(a).cross(along(normal.cross(a))).normalize_or(*normal);
            *at = to(*at);
        }
    }

    /// Shades flat faces as one round thing wherever they meet at less than about 42 degrees. Real edges stay.
    pub fn soften(&mut self) {
        let spot = |p: Vec3| (p * 5000.0).round().as_ivec3();
        let flat: Vec<Option<Vec3>> = self.faces().map(|f| (f.normals[0] == f.normals[1] && f.normals[1] == f.normals[2]).then(|| (f.at[1] - f.at[0]).cross(f.at[2] - f.at[0]))).collect();
        let mut near: HashMap<IVec3, Vec<Vec3>, FixedHasher> = HashMap::default();
        for (i, p) in self.positions.iter().enumerate() {
            if let Some(way) = flat[i / 3] {
                near.entry(spot(*p)).or_default().push(way);
            }
        }
        for (i, (p, normal)) in self.positions.iter().zip(&mut self.normals).enumerate() {
            if flat[i / 3].is_some() {
                let own = *normal;
                let all: Vec3 = near[&spot(*p)].iter().filter(|way| way.normalize_or_zero().dot(own) > 0.74).sum();
                *normal = all.normalize_or(own);
            }
        }
    }

    /// Colors all corners after the first `from` by where they are, so that one color runs into the next.
    pub fn shaded(&mut self, from: usize, by: impl Fn(Vec3) -> Rgb) {
        for (color, at) in self.colors.iter_mut().zip(&self.positions).skip(from) {
            *color = linear(by(*at), color[3]);
        }
    }

    /// Has all faces after the first `from` corners that look down look straight down, however they were bent. The low sun
    /// would shine through the crowns above a road otherwise, right where they should be darkest.
    pub fn under(&mut self, from: usize) {
        for (normals, at) in self.normals.chunks_mut(3).zip(self.positions.chunks(3)).skip(from / 3) {
            if (at[1] - at[0]).cross(at[2] - at[0]).normalize_or_zero().y < -0.2 {
                normals.fill(Vec3::NEG_Y);
            }
        }
    }

    /// What following faces have in the last number of their color.
    pub fn number(&self) -> f32 {
        self.alpha.unwrap_or(1.0)
    }

    /// Following faces ignore light and shadow.
    pub fn glowing(&mut self) -> &mut Self {
        self.alpha = Some(0.0);
        self
    }

    /// All of it as if lamps shone on it at night: `much` of the way from the dark to its own colors.
    pub fn lamplit(&mut self, much: f32) -> &mut Self {
        let dark = linear(0x2A2350, 0.0);
        for color in &mut self.colors {
            *color = std::array::from_fn(|i| if i == 3 { 0.0 } else { dark[i] + (color[i] - dark[i]) * much });
        }
        self
    }

    /// Following faces are lit from the front whatever is above them, so the inside of
    /// a car is not a black hole.
    pub fn indoors(&mut self) -> &mut Self {
        self.alpha = Some(0.85);
        self
    }

    /// Has marks drawn on all wide faces that one could stand on. Only for what never moves, as they
    /// belong to a place in the world. Lines on the road are narrower.
    pub fn as_ground(&mut self) -> &mut Self {
        let wide: Vec<bool> = self.faces().map(|f| f.colors[0][3] == 1.0 && f.way().y > 0.8 && f.width() > 0.62).collect();
        self.colors.iter_mut().enumerate().filter(|(i, _)| wide[i / 3]).for_each(|(_, color)| color[3] = GROUND);
        self
    }

    pub fn sea(&mut self) -> &mut Self {
        self.alpha = Some(0.5);
        self
    }

    pub fn lit(&mut self) -> &mut Self {
        self.alpha = None;
        self
    }

    pub fn surface(&mut self, surface: Surface) -> &mut Self {
        self.numbered(surface.number())
    }

    /// Following faces have this in the last number of their color, as `number` of another shape says.
    pub fn numbered(&mut self, number: f32) -> &mut Self {
        self.alpha = Some(number);
        self
    }

    /// A smooth sheet through a grid of points. Seen from the front, rows go up and
    /// each row runs to the right. Faces whose color is `None` are left out. A sheet
    /// whose rows end where they began is smooth across the seam.
    pub fn skin(
        &mut self,
        rows: &[Vec<Vec3>],
        color: impl Fn(usize, usize) -> Option<Rgb>,
    ) -> &mut Self {
        self.skin_as(rows, rows, color)
    }

    /// The same, but it takes light as if its points were where those of `plain` are. So nobody sees where it goes into something.
    pub fn skin_as(
        &mut self,
        rows: &[Vec<Vec3>],
        plain: &[Vec<Vec3>],
        color: impl Fn(usize, usize) -> Option<Rgb>,
    ) -> &mut Self {
        let (n, k) = (rows.len(), rows[0].len());
        let mut normals = vec![vec![Vec3::ZERO; k]; n];
        for i in 0..n - 1 {
            for j in 0..k - 1 {
                let (a, b, c, d) = (plain[i][j], plain[i][j + 1], plain[i + 1][j + 1], plain[i + 1][j]);
                let face = (c - a).cross(d - b);
                for (p, q) in [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)] {
                    normals[p][q] += face;
                }
            }
        }
        for (row, normals) in plain.iter().zip(&mut normals) {
            if row[0].distance(row[k - 1]) < 1e-4 {
                let both = normals[0] + normals[k - 1];
                (normals[0], normals[k - 1]) = (both, both);
            }
        }
        for i in 0..n - 1 {
            for j in 0..k - 1 {
                let Some(color) = color(i, j) else { continue };
                let color = linear(color, self.alpha.unwrap_or(1.0));
                let corners = [(i, j), (i, j + 1), (i + 1, j + 1), (i, j), (i + 1, j + 1), (i + 1, j)];
                for face in corners.chunks(3) {
                    let p = [0, 1, 2].map(|q| rows[face[q].0][face[q].1]);
                    let flat = (p[1] - p[0]).cross(p[2] - p[0]);
                    if flat.length_squared() < 1e-12 {
                        continue;
                    }
                    self.positions.extend(p);
                    self.normals.extend(
                        [0, 1, 2].map(|q| normals[face[q].0][face[q].1].normalize_or(flat.normalize())),
                    );
                    self.colors.extend([color; 3]);
                }
            }
        }
        self
    }

    /// A round bar between two points. The ends of a long one are never seen, but a flat one is a disc or a coin, and has both.
    pub fn rod(&mut self, from: Vec3, to: Vec3, radius: f32, sides: usize, color: Rgb) -> &mut Self {
        let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y));
        let ring = |at: Vec3| -> Vec<Vec3> {
            (0..=sides)
                .map(|i| {
                    let a = (i % sides) as f32 / sides as f32 * std::f32::consts::TAU;
                    at + turn * Vec3::new(a.cos() * radius, 0.0, -a.sin() * radius)
                })
                .collect()
        };
        let (low, high) = (ring(from), ring(to));
        if from.distance(to) < radius * COIN {
            for i in 0..sides {
                self.tri(high[i], high[i + 1], to, color).tri(low[i + 1], low[i], from, color);
            }
        }
        self.skin(&[low, high], |_, _| Some(color))
    }

    /// The same with both of its ends closed, however long it is: for whatever ends in the open. Backs of faces are not
    /// drawn, so one would look right through an open one.
    pub fn bar(&mut self, from: Vec3, to: Vec3, radius: f32, sides: usize, color: Rgb) -> &mut Self {
        self.rod(from, to, radius, sides, color);
        if from.distance(to) >= radius * COIN {
            let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y));
            let on = |at: Vec3, i: usize| {
                let a = (i % sides) as f32 / sides as f32 * std::f32::consts::TAU;
                at + turn * Vec3::new(a.cos() * radius, 0.0, -a.sin() * radius)
            };
            for i in 1..sides - 1 {
                self.tri(on(to, 0), on(to, i), on(to, i + 1), color).tri(on(from, 0), on(from, i + 1), on(from, i), color);
            }
        }
        self
    }

    /// A smooth round shape from radius and height pairs, bottom to top.
    pub fn lathe(
        &mut self,
        base: Vec3,
        profile: &[(f32, f32)],
        sides: usize,
        color: impl Fn(usize) -> Rgb,
    ) -> &mut Self {
        let rows: Vec<Vec<Vec3>> = profile
            .iter()
            .map(|&(r, y)| {
                (0..=sides)
                    .map(|i| {
                        let a = (i % sides) as f32 / sides as f32 * std::f32::consts::TAU;
                        base + Vec3::new(a.cos() * r, y, -a.sin() * r)
                    })
                    .collect()
            })
            .collect();
        self.skin(&rows, |i, _| Some(color(i)))
    }

    /// A smooth lump, squashed by `radius` and knobbly by `rough`.
    pub fn blob(&mut self, center: Vec3, radius: Vec3, rough: f32, seed: i32, color: Rgb) -> &mut Self {
        let (rings, sides) = (7, 11);
        let rows: Vec<Vec<Vec3>> = (0..=rings)
            .map(|r| {
                let a = r as f32 / rings as f32 * std::f32::consts::PI;
                (0..=sides)
                    .map(|s| {
                        let b = (s % sides) as f32 / sides as f32 * std::f32::consts::TAU;
                        let pole = r == 0 || r == rings;
                        let n = if pole { 0.5 } else { scatter(seed, r * 31 + (s % sides) as i32) };
                        let way = Vec3::new(a.sin() * b.cos(), -a.cos(), -a.sin() * b.sin());
                        center + radius * way * (1.0 + (n - 0.5) * rough)
                    })
                    .collect()
            })
            .collect();
        self.skin(&rows, |_, _| Some(color))
    }

    /// Adds the same shape on the other side of x = 0.
    pub fn mirrored(&mut self) -> &mut Self {
        let flip = |p: &Vec3| Vec3::new(-p.x, p.y, p.z);
        for i in (0..self.positions.len()).step_by(3) {
            for k in [i, i + 2, i + 1] {
                self.positions.push(flip(&self.positions[k]));
                self.normals.push(flip(&self.normals[k]));
                self.colors.push(self.colors[k]);
            }
        }
        self
    }

    /// Squeezes whatever is higher than `from` down to this share of its height above it.
    pub fn lower(&mut self, from: f32, share: f32) -> &mut Self {
        for p in self.positions.iter_mut().filter(|p| p.y > from) {
            p.y = from + (p.y - from) * share;
        }
        self
    }

    /// Only what is below that height, cut off straight.
    pub fn cut_off(&self, high: f32) -> Shape {
        let (mut below, mut above) = (Vec::new(), Vec::new());
        self.faces().for_each(|f| f.cut(Vec3::Y, high, &mut above, &mut below));
        let mut m = Shape::new();
        below.iter().for_each(|f| m.put(f));
        m
    }

    /// Its lowest and highest corner.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (low, high) = (Vec3::MAX, Vec3::MIN);
        self.positions.iter().fold((low, high), |(low, high), p| (low.min(*p), high.max(*p)))
    }

    pub fn points(&self) -> impl Iterator<Item = &Vec3> {
        self.positions.iter()
    }

    /// Only its outline is left: everything in one color.
    pub fn silhouette(&mut self, color: Rgb) -> &mut Self {
        self.colors.fill(linear(color, 0.0));
        self
    }

    /// Whether every corner of it is somewhere.
    #[cfg(test)]
    pub fn is_sound(&self) -> bool {
        self.positions.iter().chain(&self.normals).all(|p| p.is_finite())
    }

    pub fn triangles(&self) -> usize {
        self.positions.len() / 3
    }

    /// Counter-clockwise when seen from the front.
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Rgb) -> &mut Self {
        let n = (b - a).cross(c - a).normalize_or_zero();
        self.positions.extend([a, b, c]);
        self.normals.extend([n; 3]);
        self.colors.extend([linear(color, self.alpha.unwrap_or(1.0)); 3]);
        self
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Rgb) -> &mut Self {
        self.tri(a, b, c, color).tri(a, c, d, color)
    }

    /// Horizontal rectangle facing up.
    pub fn floor(&mut self, x: (f32, f32), z: (f32, f32), y: f32, color: Rgb) -> &mut Self {
        self.quad(
            Vec3::new(x.0, y, z.1),
            Vec3::new(x.1, y, z.1),
            Vec3::new(x.1, y, z.0),
            Vec3::new(x.0, y, z.0),
            color,
        )
    }

    /// A block whose top may be narrower or shifted: `(half width, front z, back z)`.
    pub fn block(
        &mut self,
        y: (f32, f32),
        bottom: (f32, f32, f32),
        top: (f32, f32, f32),
        color: Rgb,
    ) -> &mut Self {
        self.block_at(0.0, y, bottom, top, color)
    }

    pub fn block_at(
        &mut self,
        x: f32,
        y: (f32, f32),
        bottom: (f32, f32, f32),
        top: (f32, f32, f32),
        color: Rgb,
    ) -> &mut Self {
        let t = Self::corners(x, y.1, top);
        self.tub(x, y, bottom, top, color).quad(t[0], t[1], t[2], t[3], color)
    }

    fn corners(x: f32, y: f32, (w, front, back): (f32, f32, f32)) -> [Vec3; 4] {
        [(-w, back), (w, back), (w, front), (-w, front)].map(|(dx, z)| Vec3::new(x + dx, y, z))
    }

    /// The same as `block_at` without the top, for things one can look into.
    pub fn tub(
        &mut self,
        x: f32,
        y: (f32, f32),
        bottom: (f32, f32, f32),
        top: (f32, f32, f32),
        color: Rgb,
    ) -> &mut Self {
        let (b, t) = (Self::corners(x, y.0, bottom), Self::corners(x, y.1, top));
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad(b[i], b[j], t[j], t[i], color);
        }
        self.quad(b[3], b[2], b[1], b[0], color)
    }

    /// Plain box from center and full size.
    pub fn cube(&mut self, center: Vec3, size: Vec3, color: Rgb) -> &mut Self {
        let h = size / 2.0;
        let slab = (h.x, center.z - h.z, center.z + h.z);
        self.block_at(center.x, (center.y - h.y, center.y + h.y), slab, slab, color)
    }

    /// Upright tapered column. A zero top radius makes a cone.
    pub fn column(
        &mut self,
        base: Vec3,
        height: f32,
        radius: (f32, f32),
        sides: usize,
        color: Rgb,
    ) -> &mut Self {
        let point = |i: usize, r: f32, y: f32| {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            base + Vec3::new(a.cos() * r, y, -a.sin() * r)
        };
        for i in 0..sides {
            let (a, b) = (point(i, radius.0, 0.0), point(i + 1, radius.0, 0.0));
            let (c, d) = (point(i + 1, radius.1, height), point(i, radius.1, height));
            self.quad(a, b, c, d, color);
            self.tri(d, c, base + Vec3::Y * height, color);
            self.tri(b, a, base, color);
        }
        self
    }

    /// Wheel with a pale hubcap, axle along x.
    pub fn wheel(&mut self, center: Vec3, radius: f32, width: f32, hub: Rgb) -> &mut Self {
        const SIDES: usize = 10;
        let point = |i: usize, r: f32, x: f32| {
            let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
            center + Vec3::new(x, a.sin() * r, a.cos() * r)
        };
        let h = width / 2.0;
        for i in 0..SIDES {
            self.quad(
                point(i, radius, h),
                point(i + 1, radius, h),
                point(i + 1, radius, -h),
                point(i, radius, -h),
                0x1D1830,
            );
            for (x, r, color) in [(h, radius, 0x1D1830), (h + 0.01, radius * 0.58, hub)] {
                self.tri(center + Vec3::X * x, point(i + 1, r, x), point(i, r, x), color);
                self.tri(center - Vec3::X * x, point(i, r, -x), point(i + 1, r, -x), color);
            }
        }
        self
    }

    /// Flat disc facing +z.
    pub fn disc(&mut self, center: Vec3, radius: f32, color: Rgb) -> &mut Self {
        const SIDES: usize = 18;
        let point = |i: usize| {
            let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
            center + Vec3::new(a.cos(), a.sin(), 0.0) * radius
        };
        for i in 0..SIDES {
            self.tri(center, point(i), point(i + 1), color);
        }
        self
    }

    /// The rim of a steering wheel: a ring around the z axis.
    pub fn ring(&mut self, center: Vec3, radius: f32, thick: f32, color: Rgb) -> &mut Self {
        const AROUND: usize = 28;
        const SIDES: usize = 6;
        let point = |i: usize, k: usize| {
            let turn = std::f32::consts::TAU;
            let (a, b) = (i as f32 / AROUND as f32 * turn, k as f32 / SIDES as f32 * turn);
            let out = radius + b.cos() * thick;
            center + Vec3::new(a.cos() * out, a.sin() * out, b.sin() * thick)
        };
        for i in 0..AROUND {
            for k in 0..SIDES {
                self.quad(point(i, k), point(i + 1, k), point(i + 1, k + 1), point(i, k + 1), color);
            }
        }
        self
    }

    /// Faceted ball, colored by latitude (0 bottom to 1 top) and side.
    pub fn sphere(
        &mut self,
        center: Vec3,
        radius: Vec3,
        (rings, sides): (usize, usize),
        color: impl Fn(usize, usize) -> Rgb,
    ) -> &mut Self {
        let point = |r: usize, s: usize| {
            let a = r as f32 / rings as f32 * std::f32::consts::PI;
            let b = s as f32 / sides as f32 * std::f32::consts::TAU;
            center + radius * Vec3::new(a.sin() * b.cos(), -a.cos(), -a.sin() * b.sin())
        };
        for r in 0..rings {
            for s in 0..sides {
                let c = color(r, s);
                if r > 0 {
                    self.tri(point(r, s), point(r, s + 1), point(r + 1, s + 1), c);
                }
                if r + 1 < rings {
                    self.tri(point(r, s), point(r + 1, s + 1), point(r + 1, s), c);
                }
            }
        }
        self
    }

    /// Everything in another shape, moved, turned or scaled.
    pub fn add(&mut self, other: &Shape, place: Transform) -> &mut Self {
        self.positions.extend(other.positions.iter().map(|&p| place.transform_point(p)));
        self.normals.extend(other.normals.iter().map(|&n| place.rotation * n));
        self.colors.extend(&other.colors);
        self
    }

    /// Whether all of it is in the light of a room, apart from what glows.
    pub fn is_lamplit(&self) -> bool {
        let lamps = Surface::Lamplit.number();
        self.colors.iter().any(|c| c[3] >= lamps) && self.colors.iter().all(|c| c[3] == 0.0 || c[3] >= lamps)
    }

    /// What is left of it from far away: only faces of at least this many square meters, and words that are large
    /// enough. Those are made of slivers, but all of them together can be read from there.
    pub fn from_afar(&self, least: f32) -> Shape {
        // A piece of a street has hundreds of thousands, so nothing is copied before it is known to stay.
        let at = |i: usize| [0, 1, 2].map(|k| self.positions[i * 3 + k]);
        let span = |i: usize| {
            let [a, b, c] = at(i);
            (b - a).cross(c - a)
        };
        let faces: Vec<usize> = (0..self.triangles()).filter(|&i| span(i).length() > 1e-6).collect();
        let mut runs: Vec<(&[usize], Option<Vec3>)> = Vec::new();
        let mut from = 0;
        while from < faces.len() {
            // A line of words is added in one go, in one color and one plane.
            let mut widest = (faces[from], span(faces[from]).length_squared());
            let mut to = from + 1;
            while let Some(&f) = faces.get(to) {
                let w = widest.0;
                // Slivers are too thin to tell from their corners which way they look.
                let way = self.normals[w * 3];
                let off = (self.positions[f * 3] - self.positions[w * 3]).dot(way).abs();
                if self.colors[f * 3] != self.colors[w * 3] || off > 0.05 || self.normals[f * 3].dot(way) < 0.98 {
                    break;
                }
                let size = span(f).length_squared();
                if size > widest.1 {
                    widest = (f, size);
                }
                to += 1;
            }
            let run = &faces[from..to];
            let words = {
                let corners = || run.iter().flat_map(|&f| at(f));
                let (low, high) = corners().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
                let mut size = (high - low).to_array();
                size.sort_by(f32::total_cmp);
                (run.len() > 6 && size[1] >= least.sqrt() * 2.0).then_some(high - low)
            };
            runs.push((run, words));
            from = to;
        }
        let mut less = Shape::new();
        for (i, &(run, words)) in runs.iter().enumerate() {
            // The shadow that words throw on their sign comes right before them, and is too narrow to be seen.
            let shadow = words.zip(runs.get(i + 1)).is_some_and(|(size, next)| next.0.len() == run.len() && next.1.is_some_and(|n| n.distance(size) < 0.01));
            for &f in run.iter().filter(|&&f| words.is_some() && !shadow || span(f).length() / 2.0 >= least) {
                let corners = f * 3..f * 3 + 3;
                less.positions.extend_from_slice(&self.positions[corners.clone()]);
                less.normals.extend_from_slice(&self.normals[corners.clone()]);
                less.colors.extend_from_slice(&self.colors[corners]);
            }
        }
        less
    }

    /// The same to the eye from far away, with far fewer faces: nothing ends up further than
    /// about `apart` from where it was, and what is smaller than that altogether goes.
    pub fn merged(&self, apart: f32) -> Shape {
        let mut less = Shape::new();
        for thing in self.things() {
            let corners = || thing.iter().flat_map(|f| f.at);
            let (low, high) = corners().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
            let size = high - low;
            let color = thing[0].colors[0];
            if size.max_element() < apart {
                continue;
            }
            if thing.iter().all(|f| f.way().dot(thing[0].way()) > 0.99) {
                // Letters and the like have nothing to give.
                thing.iter().for_each(|f| less.put(f));
            } else if thing.len() <= 12 {
                // A box only loses its edges, if it is as thin as a shutter.
                let thin = apart * 0.35;
                let slab = thing.iter().any(|f| f.width() > thin);
                thing.iter().filter(|f| !slab || f.width() > thin).for_each(|f| less.put(f));
            } else if size.max_element() < apart * 2.0 && size.min_element() > size.max_element() * 0.5 {
                // Small and round, such as a flower.
                less.gem((low + high) / 2.0, size / 2.0, color);
            } else {
                // Corners may slide along something round, like a bush, without its shape
                // changing much, so there they may be joined over longer steps.
                let plain = size.max_element() < apart * 40.0 && thing.iter().all(|f| f.colors[0] == color);
                let round = if plain { (size.max_element() * apart * 2.0).sqrt() } else { 0.0 };
                let steps = [1.0, 0.85, 0.72, 0.6, 0.5, 0.42].map(|share| round * share);
                let steps = steps.into_iter().filter(|step| *step > apart).chain([apart]);
                let joined = steps.map(|step| joined(&thing, low, step)).find(|new| {
                    // It has to be as large as before. Wires and posts would be gone.
                    let area = |faces: &[Facet]| faces.iter().map(|f| f.span().length()).sum::<f32>();
                    let ends = new.iter().flat_map(|f| f.at).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
                    area(new) > area(&thing) * 0.8 && (ends.0 - low).max(high - ends.1).max_element() < apart
                });
                joined.as_ref().unwrap_or(&thing).iter().for_each(|f| less.put(f));
            }
        }
        less
    }

    /// Only what can be seen from somewhere around it, with dots of this size (m). What is behind or inside something else goes.
    /// Not for anything one can get close to.
    pub fn seen(&self, dot: f32) -> Shape {
        let faces: Vec<_> = self.faces().collect();
        let corners = || faces.iter().flat_map(|f| f.at);
        let (low, high) = corners().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
        let (middle, half) = ((low + high) / 2.0, (high - low).length() / 2.0 + dot);
        let wide = (half * 2.0 / dot) as usize + 1;
        let mut hit = vec![false; faces.len()];
        let mut nearest = vec![(f32::MIN, usize::MAX); wide * wide];
        // Around it from a little below, as on a hill, up to nearly straight down.
        let ways = [(-0.06f32, 8), (0.1, 12), (0.4, 8), (0.9, 4), (1.5, 1)];
        for (rise, around) in ways.into_iter().flat_map(|(rise, n)| (0..n).map(move |i| (rise, (i as f32 + rise.fract()) / n as f32 * std::f32::consts::TAU))) {
            let toward = Vec3::new(around.sin() * rise.cos(), rise.sin(), around.cos() * rise.cos());
            let right = Vec3::Y.cross(toward).normalize();
            let up = toward.cross(right);
            nearest.fill((f32::MIN, usize::MAX));
            for (i, f) in faces.iter().enumerate().filter(|(_, f)| f.way().dot(toward) > 0.0) {
                // In dots, with how near it is as the third.
                let [a, b, c] = f.at.map(|p| p - middle).map(|p| Vec3::new((p.dot(right) + half) / dot, (p.dot(up) + half) / dot, p.dot(toward)));
                let area = (b - a).truncate().perp_dot((c - a).truncate());
                if area <= 0.0 {
                    continue;
                }
                // How much nearer it gets with each dot to the right and up.
                let (ab, ac) = (b - a, c - a);
                let (right, up) = ((ab.z * ac.y - ac.z * ab.y) / area, (ac.z * ab.x - ab.z * ac.x) / area);
                for y in (a.y.min(b.y).min(c.y) - 0.5).ceil() as usize..=(a.y.max(b.y).max(c.y) - 0.5).max(0.0) as usize {
                    let at = y as f32 + 0.5;
                    // From where to where this row is in it.
                    let ends = [(a, b), (b, c), (c, a)].into_iter().filter(|(a, b)| (a.y > at) != (b.y > at)).map(|(a, b)| a.x + (b.x - a.x) * (at - a.y) / (b.y - a.y));
                    let (from, to) = ends.fold((f32::MAX, f32::MIN), |(low, high), x| (low.min(x), high.max(x)));
                    if from > to {
                        continue;
                    }
                    let row = y * wide;
                    let (first, last) = ((from - 0.5).ceil().max(0.0) as usize, (to + 0.5).floor() as usize);
                    for (x, spot) in nearest[row + first..row + last.max(first)].iter_mut().enumerate() {
                        let near = a.z + right * ((first + x) as f32 + 0.5 - a.x) + up * (at - a.y);
                        if near > spot.0 {
                            *spot = (near, i);
                        }
                    }
                }
            }
            nearest.iter().filter(|spot| spot.1 != usize::MAX).for_each(|spot| hit[spot.1] = true);
        }
        let mut less = Shape::new();
        faces.iter().zip(&hit).filter(|(_, hit)| **hit).for_each(|(f, _)| less.put(f));
        less
    }

    /// Its faces, sorted into those that hang together.
    fn things(&self) -> Vec<Vec<Facet>> {
        fn top(group: &mut [usize], mut i: usize) -> usize {
            while group[i] != i {
                group[i] = group[group[i]];
                i = group[i];
            }
            i
        }
        let mut places: HashMap<[u32; 3], usize> = HashMap::with_capacity(self.positions.len() / 3);
        let mut group: Vec<usize> = Vec::new();
        let corners: Vec<usize> = self
            .positions
            .iter()
            .map(|&p| match places.entry(bits(p)) {
                Entry::Occupied(known) => *known.get(),
                Entry::Vacant(new) => {
                    group.push(group.len());
                    *new.insert(group.len() - 1)
                }
            })
            .collect();
        for face in corners.chunks(3) {
            let first = top(&mut group, face[0]);
            for &corner in &face[1..] {
                let other = top(&mut group, corner);
                group[other] = first;
            }
        }
        let mut things: Vec<Vec<Facet>> = Vec::new();
        let mut known: HashMap<usize, usize> = HashMap::new();
        for (it, face) in self.faces().zip(corners.chunks(3)) {
            let i = *known.entry(top(&mut group, face[0])).or_insert_with(|| {
                things.push(Vec::new());
                things.len() - 1
            });
            things[i].push(it);
        }
        things
    }

    /// The roundest thing that eight faces can make.
    fn gem(&mut self, middle: Vec3, half: Vec3, color: [f32; 4]) {
        for k in 0..8 {
            let side = |bit: i32| if k >> bit & 1 == 0 { 1.0 } else { -1.0 };
            let (x, y, z) = (Vec3::X * side(0), Vec3::Y * side(1), Vec3::Z * side(2));
            let ends = if side(0) * side(1) * side(2) < 0.0 { [x, z, y] } else { [x, y, z] };
            let out = (x + y + z).normalize();
            self.put(&Facet { at: ends.map(|end| middle + end * half), normals: [out; 3], colors: [color; 3] });
        }
    }

    /// Everything but wet ground and felt, and those two. Only the second part needs to know
    /// the lamps around it, and the card is much quicker with things that share an `Ink`.
    pub fn parted(&self) -> [Shape; 2] {
        [false, true].map(|wet| self.only(|_, surface| (surface == 5.0 || surface == 11.0) == wet))
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// As much of it as the sun needs for its shadow, in the light from there: the faces that look at it, and of their corners
    /// only where they are. So many more of them are the same.
    pub fn shade(&self, light_from: Vec3) -> Option<Mesh> {
        let light = light_from.normalize();
        let mut known: HashMap<[u32; 3], u32> = HashMap::new();
        let mut corners: Vec<Vec3> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        for face in self.positions.chunks(3).filter(|face| face.iter().all(|p| p.is_finite())) {
            let span = (face[1] - face[0]).cross(face[2] - face[0]);
            // The graphics card leaves out the others too. About those on edge it decides by itself.
            if span.dot(light) < -1e-3 * span.length() {
                continue;
            }
            indices.extend(face.iter().map(|&p| {
                *known.entry(bits(p)).or_insert_with(|| {
                    corners.push(p);
                    corners.len() as u32 - 1
                })
            }));
        }
        let mesh = || {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
                .with_inserted_indices(Indices::U32(indices))
        };
        (!known.is_empty()).then(mesh)
    }

    /// The faces that pass, by their corners and their surface as `surface` writes it.
    fn only(&self, keep: impl Fn(&[Vec3], f32) -> bool) -> Shape {
        let mut left = Shape::new();
        for (i, p) in self.positions.chunks(3).enumerate() {
            let corners = i * 3..i * 3 + 3;
            if keep(p, self.colors[i * 3][3]) {
                left.positions.extend_from_slice(p);
                left.normals.extend_from_slice(&self.normals[corners.clone()]);
                left.colors.extend_from_slice(&self.colors[corners]);
            }
        }
        left
    }

    /// The faces that have their first corner where `near` says, and the others.
    pub fn split(&self, near: impl Fn(Vec3) -> bool) -> (Shape, Shape) {
        let mut both = (Shape::new(), Shape::new());
        for (i, p) in self.positions.chunks(3).enumerate() {
            let to = if near(p[0]) { &mut both.0 } else { &mut both.1 };
            let corners = i * 3..i * 3 + 3;
            to.positions.extend_from_slice(p);
            to.normals.extend_from_slice(&self.normals[corners.clone()]);
            to.colors.extend_from_slice(&self.colors[corners]);
        }
        both
    }

    /// A car with dark windows, made to be looked into: without the glass, and with a lining
    /// inside the posts and the roof, which are all the paint above `belt`.
    pub fn opened(&self, belt: f32, lining: Rgb) -> Shape {
        let mut open = Shape::new();
        let mut inside = Shape::new();
        inside.indoors();
        for (i, p) in self.positions.chunks(3).enumerate() {
            let corners = i * 3..i * 3 + 3;
            // As `surface` writes them.
            let surface = self.colors[i * 3][3];
            let above = p.iter().all(|p| p.y > belt - 0.06);
            if above && surface == 3.0 {
                continue;
            }
            open.positions.extend_from_slice(p);
            open.normals.extend_from_slice(&self.normals[corners.clone()]);
            open.colors.extend_from_slice(&self.colors[corners]);
            if above && (surface == 2.0 || is_living(surface)) {
                inside.tri(p[0], p[2], p[1], lining);
            }
        }
        open.add(&inside, Transform::IDENTITY);
        open
    }

    /// Moves faces that are already there indoors. See `indoors`.
    pub fn brighten(&mut self) -> &mut Self {
        self.colors.iter_mut().filter(|c| c[3] == 1.0).for_each(|c| c[3] = 0.85);
        self
    }

    /// The same shape with every point moved, and its faces lit to match.
    pub fn warped(&self, f: impl Fn(Vec3) -> Vec3) -> Mesh {
        self.moved(f).build()
    }

    pub fn moved(&self, f: impl Fn(Vec3) -> Vec3) -> Shape {
        let positions: Vec<Vec3> = self.positions.iter().map(|&p| f(p)).collect();
        let face = |p: &[Vec3]| (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        let normals = positions
            .chunks(3)
            .zip(self.positions.chunks(3).zip(self.normals.chunks(3)))
            .flat_map(|(new, (old, n))| {
                // Round things stay smooth: their normals turn along with the face.
                let turn = Quat::from_rotation_arc(face(old), face(new));
                [0, 1, 2].map(|i| (turn * n[i]).normalize_or(Vec3::Y))
            })
            .collect();
        Self { positions, normals, colors: self.colors.clone(), alpha: None }
    }

    /// The same shape with every edge longer than `most` cut in half until none is left,
    /// so that `moved` has something to bend. Faces that shared an edge still do.
    pub fn refined(&self, most: f32) -> Shape {
        type Corner = (Vec3, Vec3, [f32; 4]);
        let corner = |j: usize| (self.positions[j], self.normals[j], self.colors[j]);
        let mut todo: Vec<[Corner; 3]> =
            (0..self.positions.len()).step_by(3).map(|i| [corner(i), corner(i + 1), corner(i + 2)]).collect();
        let mut fine = Shape::new();
        while let Some(face) = todo.pop() {
            let long = |i: usize| face[i].0.distance_squared(face[(i + 1) % 3].0);
            let i = (0..3).max_by(|&a, &b| long(a).total_cmp(&long(b))).unwrap_or(0);
            if long(i) <= most * most {
                for (p, n, c) in face {
                    fine.positions.push(p);
                    fine.normals.push(n);
                    fine.colors.push(c);
                }
                continue;
            }
            let (a, b, c) = (face[i], face[(i + 1) % 3], face[(i + 2) % 3]);
            let middle = ((a.0 + b.0) / 2.0, ((a.1 + b.1) / 2.0).normalize_or(a.1), a.2);
            todo.extend([[a, middle, c], [middle, b, c]]);
        }
        fine
    }

    /// The color that covers most of the shiny part of it where `f` says to look.
    pub fn paint_at(&self, f: impl Fn(Vec3) -> bool) -> [f32; 4] {
        let mut found: Vec<([f32; 4], f32)> = Vec::new();
        for (p, colors) in self.positions.chunks(3).zip(self.colors.chunks(3)) {
            if !is_paint(colors[0]) || !f((p[0] + p[1] + p[2]) / 3.0) {
                continue;
            }
            // It has another one at every corner.
            if is_living(colors[0][3]) {
                return colors[0];
            }
            let area = (p[1] - p[0]).cross(p[2] - p[0]).length();
            match found.iter_mut().find(|c| c.0 == colors[0]) {
                Some(c) => c.1 += area,
                None => found.push((colors[0], area)),
            }
        }
        found.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or([0.5, 0.5, 0.5, 2.0], |c| c.0)
    }

    /// Gives all of it one color, from `paint_at`.
    pub fn recolor(&mut self, color: [f32; 4]) {
        self.colors.fill(color);
        if is_living(color[3]) {
            self.colors.iter_mut().zip(&self.positions).for_each(|(c, p)| *c = [p.x, p.y, p.z, color[3]]);
        }
    }

    /// Paints over shiny faces, wherever `f` of their middle has a color.
    pub fn repaint(&mut self, f: impl Fn(Vec3) -> Option<Rgb>) -> &mut Self {
        for (p, colors) in self.positions.chunks(3).zip(self.colors.chunks_mut(3)) {
            if is_paint(colors[0]) && let Some(color) = f((p[0] + p[1] + p[2]) / 3.0) {
                colors.fill(linear(color, 1.0));
            }
        }
        self
    }

    /// The same for a shape that is already out in the world: `place` is the middle of
    /// the square and which way it is turned.
    pub fn punch_at(&mut self, place: Transform, half: f32) -> &mut Self {
        let mut level = Shape::new();
        level.add(self, Transform::from_matrix(place.to_matrix().inverse()));
        level.punch(Vec3::ZERO, half);
        self.positions.clear();
        self.normals.clear();
        self.colors.clear();
        self.add(&level, place)
    }

    /// Cuts a square out of everything flat near the ground, around a point on it.
    pub fn punch(&mut self, middle: Vec3, half: f32) -> &mut Self {
        type Corner = (Vec3, Vec3, [f32; 4]);
        // The part of a face on one side of a line across x (0) or z (2).
        fn side(face: &[Corner], axis: usize, at: f32, sign: f32) -> Vec<Corner> {
            let mut kept = Vec::new();
            for (i, &a) in face.iter().enumerate() {
                let b = face[(i + 1) % face.len()];
                let (da, db) = ((a.0[axis] - at) * sign, (b.0[axis] - at) * sign);
                if da >= 0.0 {
                    kept.push(a);
                }
                if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
                    let t = da / (da - db);
                    kept.push((a.0.lerp(b.0, t), a.1.lerp(b.1, t), a.2));
                }
            }
            kept
        }
        let old = std::mem::take(self);
        self.alpha = old.alpha;
        for i in (0..old.positions.len()).step_by(3) {
            let corner = |j: usize| (old.positions[j], old.normals[j], old.colors[j]);
            let mut rest = vec![corner(i), corner(i + 1), corner(i + 2)];
            let mut pieces = Vec::new();
            if rest.iter().all(|c| (c.0.y - middle.y).abs() < 0.1) {
                for (axis, sign) in [(0, 1.0), (0, -1.0), (2, 1.0), (2, -1.0)] {
                    let edge = middle[axis] + sign * half;
                    pieces.push(side(&rest, axis, edge, sign));
                    rest = side(&rest, axis, edge, -sign);
                }
                // Nothing of it was over the hole, so it can stay whole.
                if rest.len() < 3 {
                    pieces = vec![vec![corner(i), corner(i + 1), corner(i + 2)]];
                }
            } else {
                pieces.push(rest);
            }
            for piece in pieces.iter().filter(|p| p.len() >= 3) {
                for j in 1..piece.len() - 1 {
                    for (p, n, c) in [piece[0], piece[j], piece[j + 1]] {
                        self.positions.push(p);
                        self.normals.push(n);
                        self.colors.push(c);
                    }
                }
            }
        }
        self
    }

    /// Corners that are the same in every way are stored, sent and worked out only once.
    pub fn build(&self) -> Mesh {
        let count = self.positions.len();
        let corner = |i: usize| {
            let (p, n, c) = (self.positions[i], self.normals[i], self.colors[i]);
            [p.x, p.y, p.z, n.x, n.y, n.z, c[0], c[1], c[2], c[3]].map(f32::to_bits)
        };
        // Twins are nearly always close together, so remembering the latest corner in each
        // of a few slots finds them, much faster than remembering them all.
        const SLOTS: u32 = 13;
        let mut seen = vec![u32::MAX; 1 << SLOTS];
        let mut kept: Vec<usize> = Vec::with_capacity(count);
        // A single corner that is not a number can keep the whole mesh from being drawn on a Mac.
        let sound = |i: &usize| self.positions[i / 3 * 3..].iter().take(3).all(|p| p.is_finite());
        debug_assert!((0..count).all(|i| sound(&i)), "a corner of this shape is not a number");
        let indices: Vec<u32> = (0..count)
            .filter(sound)
            .map(|i| {
                let it = corner(i);
                let mixed = it.iter().fold(0_u64, |h, &v| {
                    (h.rotate_left(5) ^ u64::from(v)).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                });
                let slot = &mut seen[(mixed >> (64 - SLOTS)) as usize];
                if kept.get(*slot as usize).is_none_or(|&k| corner(k) != it) {
                    *slot = kept.len() as u32;
                    kept.push(i);
                }
                *slot
            })
            .collect();
        let positions: Vec<Vec3> = kept.iter().map(|&i| self.positions[i]).collect();
        let normals: Vec<Vec3> = kept.iter().map(|&i| self.normals[i]).collect();
        let colors: Vec<[f32; 4]> = kept.iter().map(|&i| self.colors[i]).collect();
        // Once the graphics card has it, nobody here reads it again.
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32(indices))
    }
}

thread_local!(static CALM: Cell<bool> = const { Cell::new(false) });

/// Does something large while the game goes on: it leaves most cores alone.
pub fn calmly<T>(work: impl FnOnce() -> T) -> T {
    // Nobody sees a walk through the menus stutter.
    let before = CALM.replace(!crate::exact::walks());
    let done = work();
    CALM.set(before);
    done
}

/// Makes meshes on all cores at once, and returns them in order.
pub fn build_all<T: Send + 'static>(jobs: impl IntoIterator<Item = impl FnOnce() -> T + Send>) -> Vec<T> {
    // Those threads also draw the game, so nothing may keep them busy behind its back.
    let pool = match CALM.get() {
        true => &**AsyncComputeTaskPool::get_or_init(TaskPool::default),
        false => &**ComputeTaskPool::get_or_init(TaskPool::default),
    };
    pool.scope(|scope| {
        for job in jobs {
            scope.spawn(async move { job() });
        }
    })
}

/// Repeatable 0..1 value for placing scenery.
pub fn scatter(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1 << 24) as f32
}
