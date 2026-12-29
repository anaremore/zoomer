//! Mirrors that work. One small camera at the back of the car looks behind it, only
//! while the driver can see a mirror, and each mirror shows its own part of the picture.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::RenderTarget,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    light::{Cascades, NotShadowCaster, SimulationLightSystems, cluster::ClusterConfig, ShadowFilteringMethod},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{AsBindGroup, TextureFormat},
    shader::ShaderRef,
};
use sim::CarKind;

use crate::{
    Game, garage,
    cabins::Cabin,
    clips::Cast,
    scene::{self, Bars, Draw, PlayerCar},
    settings::{Settings, View},
    tuning::Lows,
};

const SIZE: (u32, u32) = (1024, 320);
/// So many steps of the shadows are drawn for the mirrors, which ends them some 55 m behind the car. The others would draw the
/// world twice more, for shadows of a few pixels.
const STEPS: usize = 2;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct Reflection {
    #[texture(0)]
    #[sampler(1)]
    behind: Handle<Image>,
}

impl Material for Reflection {
    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/mirror.wesl".into()
    }
}

#[derive(Resource)]
struct Behind(#[expect(dead_code, reason = "keeps the picture alive")] Handle<Image>, Handle<Reflection>);

#[derive(Component)]
struct Backwards;

/// The glass of one mirror.
#[derive(Component)]
struct Glass;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/mirror.wesl");
    app.add_plugins(MaterialPlugin::<Reflection>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (hang, look).chain().after(Draw).in_set(Cast))
        .add_systems(PostUpdate, near_shadows.after(SimulationLightSystems::UpdateDirectionalLightCascades).before(SimulationLightSystems::UpdateLightFrusta));
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut glass: ResMut<Assets<Reflection>>,
) {
    let image = images.add(Image::new_target_texture(SIZE.0, SIZE.1, TextureFormat::Rgba8UnormSrgb, None));
    commands.spawn((
        Backwards,
        Camera3d::default(),
        Camera { order: -2, is_active: false, ..default() },
        RenderTarget::Image(image.clone().into()),
        Tonemapping::None,
        DebandDither::Disabled,
        ShadowFilteringMethod::Hardware2x2,
        ClusterConfig::Single,
        Projection::Perspective(PerspectiveProjection { fov: 0.34, far: 4000.0, ..default() }),
        Transform::default(),
    ));
    commands.insert_resource(Behind(image.clone(), glass.add(Reflection { behind: image })));
}

/// Everybody gets as many steps of shadows as the main picture, so what the mirrors don't need is taken away again.
fn near_shadows(mirror: Single<Entity, With<Backwards>>, mut suns: Query<&mut Cascades>) {
    for mut sun in &mut suns {
        if let Some(steps) = sun.cascades.get_mut(&*mirror) {
            steps.truncate(STEPS);
        }
    }
}

/// A flat pane facing back, showing the picture from `from` to `to` across, swapped left
/// for right like any mirror.
fn pane(edge: &[Vec2], from: f32, to: f32) -> Mesh {
    let low = edge.iter().copied().reduce(Vec2::min).unwrap_or_default();
    let size = edge.iter().copied().reduce(Vec2::max).unwrap_or(Vec2::ONE) - low;
    // As much of the height as keeps things in proportion.
    let tall = (size.y / size.x * (to - from) * SIZE.0 as f32 / SIZE.1 as f32).min(1.0) / 2.0;
    let (top, bottom) = (0.5 - tall, 0.5 + tall);
    // The camera looks back, so its left is the driver's right.
    let (left, right) = (1.0 - from, 1.0 - to);
    let share = |p: &Vec2| (*p - low) / size;
    let seen: Vec<_> = edge.iter().map(share).map(|p| [left + (right - left) * p.x, bottom + (top - bottom) * p.y]).collect();
    // A fan around the first corner will do, as it bulges everywhere.
    let faces = (2..edge.len() as u32).flat_map(|i| [0, i - 1, i]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, edge.iter().map(|p| [p.x, p.y, 0.0]).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; edge.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, seen)
        .with_inserted_indices(Indices::U32(faces))
}

/// Puts glass in the mirrors of a new car.
fn hang(
    mut commands: Commands,
    game: Res<Game>,
    behind: Res<Behind>,
    mut meshes: ResMut<Assets<Mesh>>,
    cars: Query<Entity, Added<PlayerCar>>,
    // Those of a bike turn with the handlebars.
    bars: Query<(Entity, &ChildOf), With<Bars>>,
) {
    let cabin = Cabin::mine(&game.world);
    for car in &cars {
        let on = bars.iter().find(|b| b.1.parent() == car).map_or(car, |b| b.0);
        for (at, edge, (from, to)) in garage::mirrors(cabin) {
            commands.spawn((
                Glass,
                ChildOf(on),
                Mesh3d(meshes.add(pane(&edge, from, to))),
                MeshMaterial3d(behind.1.clone()),
                cabin.frame() * Transform::from_translation(at),
                NotShadowCaster,
                Visibility::Hidden,
            ));
        }
    }
}

fn look(
    game: Res<Game>,
    settings: Res<Settings>,
    warming: Res<crate::warm::Warming>,
    mut camera: Single<(&mut Camera, &mut Transform), With<Backwards>>,
    mut panes: Query<&mut Visibility, With<Glass>>,
    mut odd: Local<bool>,
    lows: Res<Lows>,
) {
    let kind = game.world.car.kind;
    let on = matches!(scene::view(&game, &settings), View::Cockpit | View::Dash)
        && Cabin::mine(&game.world).kind != CarKind::GolfCart;
    let (camera, place) = &mut *camera;
    // It shows the whole world once more. Slow computers do that for every other picture.
    *odd = !*odd && settings.lighter;
    let now = on && !*odd || warming.is_on();
    if camera.is_active != now {
        camera.is_active = now;
    }
    for mut pane in &mut panes {
        pane.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    let spec = kind.spec();
    // Just behind the rear window, so the car itself is not in the way.
    let seat = Vec3::new(0.0, (spec.height * 0.85).max(1.1), spec.half_length + 0.1);
    let back = Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_x(-0.035);
    **place = scene::pose(&game.world) * lows.own * Transform::from_translation(seat).with_rotation(back);
}
