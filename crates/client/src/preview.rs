//! The car and its driver on a turntable that the menus show next to its name.

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::render_resource::TextureFormat,
};
use sim::CarKind;

use crate::{
    art::{Ink, Shape},
    garage,
    people::{Character, seat},
    scene::DARK,
    settings::{Screen, Settings},
};

pub const LAYER: usize = 1;
/// Size in the menus. The picture is twice as fine.
pub const SIZE: (f32, f32) = (560.0, 190.0);

/// What the menus put on screen.
#[derive(Resource)]
pub struct Preview(pub Handle<Image>);

#[derive(Component)]
struct Turntable;

#[derive(Component)]
struct Booth;

pub fn plugin(app: &mut App) {
    let size = (SIZE.0 as u32 * 2, SIZE.1 as u32 * 2);
    let image = Image::new_target_texture(size.0, size.1, TextureFormat::Rgba8UnormSrgb, None);
    let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Preview(image)).add_systems(Startup, setup).add_systems(Update, show);
}

fn setup(mut commands: Commands, preview: Res<Preview>) {
    commands.spawn((
        Booth,
        Camera3d::default(),
        Camera {
            order: -1,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::srgb(0.95, 0.66, 0.40)),
            ..default()
        },
        RenderTarget::Image(preview.0.clone().into()),
        Tonemapping::None,
        DebandDither::Disabled,
        RenderLayers::layer(LAYER),
        Projection::Perspective(PerspectiveProjection { fov: 0.36, ..default() }),
        Transform::default(),
    ));
}

fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    menu: Res<crate::menu::Menu>,
    screen: Res<State<Screen>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut inks: ResMut<Assets<Ink>>,
    mut booth: Single<(&mut Camera, &mut Transform), With<Booth>>,
    mut table: Query<(Entity, &mut Transform), (With<Turntable>, Without<Booth>)>,
    mut shown: Local<Option<(CarKind, Character, crate::plate::Plate, bool)>>,
) {
    let on = matches!(screen.get(), Screen::Setup | Screen::Lobby);
    let (camera, eye) = &mut *booth;
    if camera.is_active != on {
        camera.is_active = on;
    }
    if !on {
        return;
    }
    let (car, locked) = menu.car(&settings);
    if *shown != Some((car, settings.driver, settings.plate, locked)) {
        *shown = Some((car, settings.driver, settings.plate, locked));
        for (old, _) in &table {
            commands.entity(old).despawn();
        }
        let spec = car.spec();
        let mut floor = Shape::new();
        let r = spec.half_length + 0.9;
        floor.column(Vec3::Y * -0.12, 0.12, (r + 0.1, r), 40, 0x5B4F75);
        let ink = inks.add(Ink {});
        let colors = (car, garage::paint(car));
        let body = if locked {
            let mut dark = garage::with_front_wheels(car, garage::paint(car));
            dark.silhouette(DARK);
            let place = (Transform::default(), RenderLayers::layer(LAYER));
            commands.spawn((Mesh3d(meshes.add(dark.build())), MeshMaterial3d(ink.clone()), place)).id()
        } else {
            let (body, driver) =
                seat::spawn_car(&mut commands, &mut meshes, &ink, colors, &settings.driver, settings.plate, LAYER);
            commands.entity(driver).insert(seat::ShowOff);
            body
        };
        commands
            .spawn((
                Turntable,
                Mesh3d(meshes.add(floor.build())),
                MeshMaterial3d(ink),
                RenderLayers::layer(LAYER),
                Transform::from_rotation(Quat::from_rotation_y(2.5)),
            ))
            .add_child(body);
        // Far enough back to fit it whichever way it is turned.
        let away = f32::max(r * 2.75, spec.height * 6.0);
        let middle = Vec3::Y * spec.height * 0.45;
        **eye = Transform::from_translation(middle + Vec3::new(0.0, away * 0.28, away))
            .looking_at(middle, Vec3::Y);
    }
    for (_, mut t) in &mut table {
        t.rotate_y(time.delta_secs() * 0.6);
    }
}
