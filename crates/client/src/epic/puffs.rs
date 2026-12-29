//! Smoke, glints and sparks, drawn like in a comic: one mesh of flat pieces that is made anew
//! in every frame that has any, and isn't drawn at all in the others. See `puffs.wesl`.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, RenderLayers},
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

use crate::{
    film::Aside,
    Game,
    art::{Palette, Rgb, linear},
    clips::Cast,
    courses, preview,
    scene::Eye,
};

/// As many as there ever are at once, whoever makes them.
const MOST: usize = 420;

/// As large as a gleam ever looks, from its middle to the tip of a ray, for each meter that it is away.
const NARROW: f32 = 0.07;

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Paper>::default())
        .init_resource::<Puffs>()
        .add_systems(Startup, setup)
        .add_systems(Update, draw.in_set(Drawn).in_set(Cast));
}

/// Everything is in the air. Whoever makes puffs comes before this.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Drawn;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Smoke,
    Glint,
    Spark,
    /// Light on gold: a slim star with hard edges that jumps up and turns as it goes.
    Gleam,
}

#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub kind: Kind,
    pub at: Vec3,
    pub speed: Vec3,
    /// Up or down, in m/s².
    pub rise: f32,
    /// The share of its speed that it loses in a second.
    pub drag: f32,
    /// Seconds that it is there.
    pub span: f32,
    /// From the middle to the edge, at first and in the end.
    pub size: (f32, f32),
    pub color: Rgb,
    pub solid: f32,
    pub turn: f32,
    /// In the shop and not in the world.
    pub shop: bool,
}

impl Default for Puff {
    fn default() -> Self {
        Self {
            kind: Kind::Smoke,
            at: Vec3::ZERO,
            speed: Vec3::ZERO,
            rise: 0.0,
            drag: 0.0,
            span: 1.0,
            size: (0.3, 1.0),
            color: SMOKE,
            solid: 0.7,
            turn: 0.0,
            shop: false,
        }
    }
}

/// What comes off a tire if nobody paid for anything else.
pub const SMOKE: Rgb = 0xEBDDD3;

#[derive(Resource, Default)]
pub struct Puffs {
    list: Vec<(Puff, f32)>,
    noise: u32,
}

impl Puffs {
    /// More than `MOST` of them are left out.
    pub fn throw(&mut self, puff: Puff) {
        if self.list.len() < MOST {
            self.list.push((puff, 0.0));
        }
    }

    /// All of the world was moved by this much.
    pub fn carry(&mut self, by: Vec3) {
        self.list.iter_mut().for_each(|p| p.0.at += by);
    }

    /// -1..1
    pub fn chance(&mut self) -> f32 {
        self.noise = self.noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.noise >> 8) as f32 / (1 << 23) as f32 - 1.0
    }

    pub fn any_way(&mut self) -> Vec3 {
        Vec3::new(self.chance(), self.chance(), self.chance())
    }

    pub fn clear(&mut self) {
        self.list.retain(|p| p.0.shop);
    }

    pub fn clear_shop(&mut self) {
        self.list.retain(|p| !p.0.shop);
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
struct Paper {
    #[uniform(1)]
    look: Palette,
}

impl Material for Paper {
    fn vertex_shader() -> ShaderRef {
        "embedded://zoomer/shaders/puffs.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/puffs.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://zoomer/shaders/puffs_prepass.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/puffs_prepass.wesl".into()
    }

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
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// All pieces of the world (false) or of the shop (true).
#[derive(Component)]
struct Sheet(bool);

/// The camera of the shop.
#[derive(Component)]
pub struct ShopEye;

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut papers: ResMut<Assets<Paper>>) {
    for shop in [false, true] {
        commands.spawn((
            Sheet(shop),
            // With something in it, so that everything is ready before the first real ones.
            Mesh3d(meshes.add(sheet(&[(Puff { size: (0.0, 0.0), ..default() }, 0.0)], Vec3::ZERO))),
            MeshMaterial3d(papers.add(Paper::default())),
            Transform::default(),
            NotShadowCaster,
            NoFrustumCulling,
            RenderLayers::layer(if shop { preview::LAYER } else { 0 }),
        ));
    }
}

fn sheet(puffs: &[(Puff, f32)], eye: Vec3) -> Mesh {
    let count = puffs.len() * 4;
    let (mut places, mut numbers) = (Vec::with_capacity(count), Vec::with_capacity(count));
    let (mut uvs, mut colors) = (Vec::with_capacity(count), Vec::with_capacity(count));
    let mut indices = Vec::with_capacity(puffs.len() * 6);
    for (p, age) in puffs.iter() {
        let t = (age / p.span).clamp(0.0, 1.0);
        let size = match p.kind {
            // Quickly at first.
            Kind::Smoke => p.size.0 + (p.size.1 - p.size.0) * (1.0 - (1.0 - t).powi(3)),
            Kind::Glint => (t * std::f32::consts::PI).sin() * p.size.1,
            Kind::Spark => p.size.0 + (p.size.1 - p.size.0) * t,
            Kind::Gleam => {
                let open = if t < 0.2 { 1.0 - (1.0 - t / 0.2).powi(2) } else { ((1.0 - t) / 0.8).powf(1.4) };
                // Next to the eyes, as on a bike of gold, it would cover half of the road.
                open * if p.shop { p.size.1 } else { p.size.1.min((p.at.distance(eye) - 0.5).max(0.0) * NARROW) }
            }
        }
        .max(1e-4);
        // Nobody drives through a wall of paper: it thins out before it gets to the camera.
        let near = ((p.at.distance(eye) - 1.4) / 2.2).clamp(0.0, 1.0);
        let solid = p.solid * if p.kind == Kind::Smoke && !p.shop { near } else { 1.0 };
        let color = linear(p.color, solid);
        let first = places.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            places.push(p.at);
            numbers.push([p.kind as u8 as f32 * 2.0 + t.min(0.999), p.turn + if p.kind == Kind::Gleam { t * 0.6 } else { 0.0 }]);
            uvs.push([x * size, y * size]);
            colors.push(color);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, numbers)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

fn draw(
    time: Res<Time<Real>>,
    (game, warming): (Res<Game>, Res<crate::warm::Warming>),
    mut puffs: ResMut<Puffs>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut papers: ResMut<Assets<Paper>>,
    eye: Single<&Transform, With<Eye>>,
    shop_eye: Option<Single<&Transform, (With<ShopEye>, Without<Eye>)>>,
    mut sheets: Query<(&Sheet, &Mesh3d, &MeshMaterial3d<Paper>, &mut Visibility)>,
    (mut last, mut aside): (Local<f32>, Local<(Aside<Vec<(Puff, f32)>>, Aside<f32>)>),
    mut shown: Local<Option<courses::Hour>>,
) {
    let clip = game.film.clip();
    aside.0.turn(clip, &mut puffs.list);
    aside.1.turn(clip, &mut last);
    if game.world.time < *last {
        puffs.clear();
    }
    *last = game.world.time;
    let now = courses::hour(&game);
    let relit = shown.replace(now) != Some(now);
    let real = time.delta_secs().min(0.05);
    // Smoke stays with the car that made it, in slow motion too.
    let pace = game.pace();
    puffs.list.retain_mut(|(p, age)| {
        let dt = if p.shop { real } else { real * pace };
        *age += dt;
        p.speed.y += p.rise * dt;
        p.speed *= (1.0 - p.drag * dt).max(0.0);
        p.at += p.speed * dt;
        *age < p.span
    });
    for (sheet, mesh, paper, mut visible) in &mut sheets {
        if relit && !sheet.0 && let Some(mut paper) = papers.get_mut(&paper.0) {
            paper.look = courses::look(now).palette;
        }
        let from = match (&shop_eye, sheet.0) {
            (Some(eye), true) => eye.translation,
            (None, true) => Vec3::ZERO,
            _ => eye.translation,
        };
        let mine: Vec<_> = puffs.list.iter().filter(|p| p.0.shop == sheet.0).copied().collect();
        if mine.is_empty() && warming.is_on() {
            continue;
        }
        if mine.is_empty() {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        }
        visible.set_if_neq(Visibility::Inherited);
        let _ = meshes.insert(&mesh.0, self::sheet(&mine, from));
    }
}
