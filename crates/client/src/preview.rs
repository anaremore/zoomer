//! The car and its driver on a turntable that the menus show next to its name.

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, save_to_disk},
    },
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
        let ink = inks.add(Ink::default());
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

/// `--showroom FILE [--car N]`: a picture of every car, or of one, from the front, the
/// side and the back. Then the game closes.
/// With `--hurt engine=90,front-left=80` they are broken like that.
pub struct Showroom(pub String, pub Option<CarKind>, pub sim::Damage);

const SHOW_LAYER: usize = 5;

impl Plugin for Showroom {
    fn build(&self, app: &mut App) {
        let (file, only, hurt) = (self.0.clone(), self.1, self.2);
        let image = Image::new_target_texture(2100, if only.is_some() { 700 } else { 2450 }, TextureFormat::Rgba8UnormSrgb, None);
        let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        let target = image.clone();
        let park = move |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut inks: ResMut<Assets<Ink>>| {
            let ink = inks.add(Ink::default());
            let cars: Vec<CarKind> = only.map_or(CarKind::ALL.to_vec(), |c| vec![c]);
            let (w, h) = (2100 / 3, if only.is_some() { 700 } else { 2450 / cars.len() as u32 });
            for (row, &kind) in cars.iter().enumerate() {
                for (column, turn) in [2.5f32, 1.57, -0.6].into_iter().enumerate() {
                    let place = Vec3::new(column as f32 * 100.0, 0.0, row as f32 * 100.0);
                    let spec = kind.spec();
                    let mut floor = Shape::new();
                    floor.column(Vec3::Y * -0.12, 0.12, (49.0, 49.0), 40, 0x5B4F75);
                    commands.spawn((
                        Mesh3d(meshes.add(floor.build())),
                        MeshMaterial3d(ink.clone()),
                        RenderLayers::layer(SHOW_LAYER),
                        Transform::from_translation(place),
                    ));
                    let who = crate::people::cast::look(row);
                    let colors = (kind, garage::paint(kind));
                    let (body, _) =
                        seat::spawn_car(&mut commands, &mut meshes, &ink, colors, &who, default(), SHOW_LAYER);
                    if !hurt.is_whole() {
                        let whole = garage::with_front_wheels(kind, garage::paint(kind));
                        let size = (spec.half_width, spec.height, spec.half_length);
                        let broken = crate::wear::batter(&whole, size, &hurt, true);
                        commands.entity(body).insert(Mesh3d(meshes.add(broken.build())));
                    }
                    commands
                        .entity(body)
                        .insert(Transform::from_translation(place).with_rotation(Quat::from_rotation_y(turn)));
                    let away = if only.is_some() {
                        (spec.half_length * 7.4).max(spec.height * 8.0)
                    } else {
                        (spec.half_length * 3.9).max(spec.height * 6.4)
                    };
                    let middle = place + Vec3::Y * spec.height * 0.52;
                    commands.spawn((
                        Camera3d::default(),
                        Camera {
                            order: -10 + (row * 3 + column) as isize - 21,
                            viewport: Some(bevy::camera::Viewport {
                                physical_position: UVec2::new(column as u32 * w, row as u32 * h),
                                physical_size: UVec2::new(w, h),
                                ..default()
                            }),
                            clear_color: if row + column == 0 {
                                ClearColorConfig::Custom(Color::srgb(0.29, 0.22, 0.43))
                            } else {
                                ClearColorConfig::None
                            },
                            ..default()
                        },
                        RenderTarget::Image(target.clone().into()),
                        Tonemapping::None,
                        DebandDither::Disabled,
                        Msaa::Sample4,
                        RenderLayers::layer(SHOW_LAYER),
                        Projection::Perspective(PerspectiveProjection { fov: 0.22, far: 200.0, ..default() }),
                        Transform::from_translation(middle + Vec3::new(0.0, away * 0.25, away * 1.35))
                            .looking_at(middle, Vec3::Y),
                    ));
                }
            }
        };
        let shoot = move |mut frames: Local<u32>, mut commands: Commands, mut exit: MessageWriter<AppExit>| {
            *frames += 1;
            if *frames == 60 {
                commands.spawn(Screenshot::image(image.clone())).observe(save_to_disk(file.clone()));
            } else if *frames == 110 {
                exit.write(AppExit::Success);
            }
        };
        app.add_systems(Startup, park).add_systems(Update, shoot);
    }
}
