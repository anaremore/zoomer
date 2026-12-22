//! Mirrors that work. One small camera at the back of the car looks behind it, only
//! while the driver can see a mirror, and each mirror shows its own part of the picture.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::RenderTarget,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    light::{NotShadowCaster, cluster::ClusterConfig, ShadowFilteringMethod},
    mesh::{Indices, PrimitiveTopology},
    diagnostic::FrameCount,
    prelude::*,
    render::render_resource::{AsBindGroup, TextureFormat},
    shader::ShaderRef,
};
use sim::CarKind;

use crate::{
    Game, garage,
    scene::{self, Draw, PlayerCar},
    settings::{Settings, View},
};

const SIZE: (u32, u32) = (1024, 320);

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
struct Behind(Handle<Image>, Handle<Reflection>);

#[derive(Component)]
struct Backwards;

/// The glass of one mirror.
#[derive(Component)]
struct Glass;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/mirror.wesl");
    app.add_plugins(MaterialPlugin::<Reflection>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (hang, look).chain().after(Draw));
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

/// A flat pane facing back, showing the picture from `from` to `to` across, swapped left
/// for right like any mirror.
fn pane(size: Vec2, from: f32, to: f32) -> Mesh {
    let h = size / 2.0;
    // As much of the height as keeps things in proportion.
    let tall = (size.y / size.x * (to - from) * SIZE.0 as f32 / SIZE.1 as f32).min(1.0) / 2.0;
    let (top, bottom) = (0.5 - tall, 0.5 + tall);
    // The camera looks back, so its left is the driver's right.
    let (left, right) = (1.0 - from, 1.0 - to);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[-h.x, -h.y, 0.0], [h.x, -h.y, 0.0], [h.x, h.y, 0.0], [-h.x, h.y, 0.0]],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_UV_0,
            vec![[left, bottom], [right, bottom], [right, top], [left, top]],
        )
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
}

/// Puts glass in the mirrors of a new car.
fn hang(
    mut commands: Commands,
    game: Res<Game>,
    behind: Res<Behind>,
    mut meshes: ResMut<Assets<Mesh>>,
    cars: Query<Entity, Added<PlayerCar>>,
) {
    for car in &cars {
        for (at, size, (from, to)) in garage::mirrors(game.world.car.kind) {
            commands.spawn((
                Glass,
                ChildOf(car),
                Mesh3d(meshes.add(pane(size, from, to))),
                MeshMaterial3d(behind.1.clone()),
                Transform::from_translation(at),
                NotShadowCaster,
                Visibility::Hidden,
            ));
        }
    }
}

fn look(
    game: Res<Game>,
    frame: Res<FrameCount>,
    settings: Res<Settings>,
    mut camera: Single<(&mut Camera, &mut Transform), With<Backwards>>,
    mut panes: Query<&mut Visibility, With<Glass>>,
) {
    let kind = game.world.car.kind;
    let on = matches!(settings.view, View::Cockpit | View::Dash)
        && game.intro().is_none()
        && kind != CarKind::GolfCart;
    let (camera, place) = &mut *camera;
    let draw = on || scene::warming_up(&frame);
    if camera.is_active != draw {
        camera.is_active = draw;
    }
    for mut pane in &mut panes {
        pane.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    let spec = kind.spec();
    // Just behind the rear window, so the car itself is not in the way.
    let seat = Vec3::new(0.0, (spec.height * 0.85).max(1.1), spec.half_length + 0.1);
    let back = Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_x(-0.035);
    **place = scene::pose(&game.world) * Transform::from_translation(seat).with_rotation(back);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrors_sit_where_the_driver_can_see_them() {
        for kind in CarKind::ALL {
            let eye = garage::fit(kind).eye;
            let mirrors = garage::mirrors(kind);
            assert_eq!(mirrors.is_empty(), kind == CarKind::GolfCart, "{kind:?}");
            for (at, size, (from, to)) in mirrors {
                assert!(at.z < eye.z - 0.2, "{kind:?}: a mirror at {at} is beside or behind {eye}");
                assert!(size.min_element() > 0.04 && from >= 0.0 && to <= 1.0 && from < to);
                // What is on the driver's left shows up on the left.
                assert!((at.x < eye.x - 0.2) == (to < 0.5), "{kind:?} {at}");
            }
        }
    }
}
