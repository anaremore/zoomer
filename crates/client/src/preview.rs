//! The car and its driver on a turntable that the menus show next to its name.

use std::f32::consts::PI;

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, save_to_disk},
    },
};
use sim::{CarKind, HOLE_HALF_SIZE};

use crate::{
    art::{Ink, Shape},
    epic::{self, blasts::Stage, doll::{self, Cast, Puppet}, shows},
    feats, garage,
    people::{Character, seat},
    scene::{DARK, PINK},
    settings::{Screen, Settings},
    shop::{ITEMS, Shelf, Wear},
    trim,
};

pub const LAYER: usize = 1;
/// Size in the menus. The picture is twice as fine.
pub const SIZE: (f32, f32) = (560.0, 190.0);

/// The same in the shop, where there is room for a larger one.
pub const SHOP_SIZE: (f32, f32) = (570.0, 380.0);

/// What the menus put on screen: the car, and what is tried on in the shop.
#[derive(Resource)]
pub struct Preview(pub Handle<Image>, pub Handle<Image>);

#[derive(Component)]
struct Turntable;

/// The camera for the shop, or the one for every other page.
#[derive(Component)]
struct Booth {
    shop: bool,
}

/// A doll that goes through everything a drive can do to it.
#[derive(Component)]
struct Rehearsing;

/// The ball on the turntable.
#[derive(Component)]
struct Rolling;

pub fn plugin(app: &mut App) {
    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    let [car, shop] = [SIZE, SHOP_SIZE].map(|(w, h)| {
        images.add(Image::new_target_texture(w as u32 * 2, h as u32 * 2, TextureFormat::Rgba8UnormSrgb, None))
    });
    app.insert_resource(Preview(car, shop)).add_systems(Startup, setup).add_systems(Update, show);
}

fn setup(mut commands: Commands, preview: Res<Preview>) {
    for (image, shop) in [(&preview.0, false), (&preview.1, true)] {
        commands.spawn((
            Booth { shop },
            Camera3d::default(),
            Camera {
                order: if shop { -3 } else { -1 },
                is_active: false,
                clear_color: ClearColorConfig::Custom(Color::srgb(0.95, 0.66, 0.40)),
                ..default()
            },
            RenderTarget::Image(image.clone().into()),
            Tonemapping::None,
            DebandDither::Disabled,
            RenderLayers::layer(LAYER),
            Projection::Perspective(PerspectiveProjection { fov: 0.36, ..default() }),
            Transform::default(),
        ));
    }
}

/// What is on the turntable.
#[derive(Clone, Copy, PartialEq)]
struct Shown {
    car: CarKind,
    locked: bool,
    who: Character,
    plate: crate::plate::Plate,
    wear: Wear,
    /// `None` outside the shop.
    shelf: Option<Shelf>,
    /// For a figure of somebody.
    cast: Cast,
}

/// The circle that a ball with a trail rolls around.
const RING: f32 = 3.0;

fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    menu: Res<crate::menu::Menu>,
    screen: Res<State<Screen>>,
    (mut meshes, mut shapes): (ResMut<Assets<Mesh>>, ResMut<shows::Shapes>),
    mut inks: ResMut<Assets<Ink>>,
    groove: Res<epic::Groove>,
    mut dolls: Query<&mut Puppet, With<Rehearsing>>,
    mut booths: Query<(&mut Camera, &mut Transform, &Booth)>,
    mut table: Query<(Entity, &mut Transform), (With<Turntable>, Without<Booth>)>,
    mut balls: Query<&mut Transform, (With<Rolling>, Without<Booth>, Without<Turntable>)>,
    mut shown: Local<Option<Shown>>,
) {
    let shelf = match screen.get() {
        Screen::Setup | Screen::Lobby => None,
        // The driver has a stage of their own.
        Screen::Shop if !menu.shelf().on_driver() => Some(menu.shelf()),
        _ => {
            for (mut camera, ..) in booths.iter_mut().filter(|(c, ..)| c.is_active) {
                camera.is_active = false;
            }
            return;
        }
    };
    let Some((mut camera, mut eye, _)) = booths.iter_mut().find(|(.., b)| b.shop == shelf.is_some()) else { return };
    if !camera.is_active {
        camera.is_active = true;
    }
    let (car, locked) = menu.car(&settings);
    let mut outfit = menu.dressed(&settings);
    // These shelves are never seen empty.
    if let Some(shelf @ (Shelf::Blast | Shelf::Buddy | Shelf::Bobble)) = shelf
        && outfit.wear.on(shelf).is_none()
        && let Some(first) = ITEMS.iter().find(|i| i.shelf() == shelf)
    {
        outfit.put_on(first);
    }
    // A horn changes nothing to look at.
    let shelf = shelf.map(|s| if s == Shelf::Horn { Shelf::Paint } else { s });
    let now = Shown { car, locked, who: outfit.driver, plate: settings.plate, wear: outfit.wear.silent(), shelf, cast: default() };
    let now = match shelf {
        Some(_) if outfit.wear.bobble().is_some() => Shown { cast: Cast { me: outfit.driver, rival: settings.rival, cuts: feats::cuts(&settings) }, ..now },
        _ => now,
    };
    let ball = matches!(shelf, Some(Shelf::Ball | Shelf::Trail));
    if *shown != Some(now) {
        // The next thing on a shelf is seen from where the last one was.
        let same_place = shown.is_some_and(|s| s.shelf == shelf);
        let turned = table.iter().next().filter(|_| same_place).map(|(_, t)| t.rotation);
        *shown = Some(now);
        for (old, _) in &table {
            commands.entity(old).despawn();
        }
        let ink = inks.add(Ink::default());
        let layer = RenderLayers::layer(LAYER);
        let start = Quat::from_rotation_y(if ball { 0.0 } else { 2.5 });
        let mut root = commands.spawn((
            Turntable,
            Transform::from_rotation(turned.unwrap_or(start)),
            Visibility::default(),
            layer.clone(),
        ));
        if ball {
            let alone = shelf == Some(Shelf::Ball);
            root.with_children(|root| {
                let size = if alone { 1.0 } else { 0.62 };
                root.spawn((
                    Rolling,
                    Mesh3d(meshes.add(trim::ball(PINK, true, now.wear))),
                    MeshMaterial3d(ink.clone()),
                    Transform::from_xyz(if alone { 0.0 } else { RING }, 0.0, 0.0).with_scale(Vec3::splat(size)),
                    layer.clone(),
                ));
                for i in (0..14).filter(|_| !alone) {
                    let angle = -0.34 - i as f32 * 0.27;
                    let fade = 1.0 - i as f32 / 16.0;
                    let scale = sim::BALL_RADIUS * 0.6 * fade;
                    root.spawn((
                        Mesh3d(meshes.add(trim::piece(i, PINK, now.wear))),
                        MeshMaterial3d(ink.clone()),
                        Transform::from_translation(Quat::from_rotation_y(angle) * Vec3::X * RING)
                            .with_rotation(Quat::from_rotation_y(angle))
                            .with_scale(Vec3::splat(scale)),
                        layer.clone(),
                    ));
                }
            });
            let away = if alone { sim::BALL_RADIUS * 8.5 } else { 19.0 };
            *eye = Transform::from_xyz(0.0, away * if alone { 0.12 } else { 0.42 }, away).looking_at(Vec3::ZERO, Vec3::Y);
            return;
        }
        let root = root.id();
        if let Some(blast) = now.wear.blast().filter(|_| shelf == Some(Shelf::Blast)) {
            let mut green = Shape::new();
            let (r, edge) = (HOLE_HALF_SIZE, 15.0);
            green.lathe(Vec3::ZERO, &[(edge - 0.6, -1.2), (edge, 0.0), (r + 0.5, 0.0), (r, -0.12), (r, -4.0), (0.0, -4.0)], 48, |i| {
                [0x5B4F75, 0x86CC83, 0xF6EBD9, 0x4A3B5C, 0x2A2238][i.min(4)]
            });
            commands.entity(root).insert((Mesh3d(meshes.add(green.build())), MeshMaterial3d(ink.clone()), Transform::default()));
            let what = (blast, Stage::Hole, shows::Owner::Shop);
            let show = shows::spawn(&mut commands, &mut meshes, &mut shapes, &ink, what, PINK, Transform::default(), LAYER);
            commands.entity(show).insert(Turntable);
            *eye = Transform::from_xyz(0.0, 9.5, 57.0).looking_at(Vec3::Y * 7.0, Vec3::Y);
            return;
        }
        if let Some(bobble) = now.wear.bobble().filter(|_| shelf == Some(Shelf::Bobble)) {
            let mut dash = Shape::new();
            dash.lathe(Vec3::ZERO, &[(0.0, -0.05), (0.150, -0.05), (0.165, -0.035), (0.165, -0.012), (0.150, 0.0), (0.0, 0.0)], 40, |i| {
                [0x3A3048, 0x3A3048, 0x5B4F75, 0x5B4F75, 0x6A5D86][i.min(4)]
            });
            commands.entity(root).insert((Mesh3d(meshes.add(dash.build())), MeshMaterial3d(ink.clone())));
            let doll = doll::spawn(&mut commands, &mut meshes, &ink, bobble, &now.cast, false, LAYER);
            commands.entity(doll).insert((Rehearsing, ChildOf(root)));
            *eye = Transform::from_xyz(0.0, 0.17, 0.92).looking_at(Vec3::Y * 0.088, Vec3::Y);
            return;
        }
        let spec = car.spec();
        let mut floor = Shape::new();
        let r = spec.half_length + 0.9;
        floor.column(Vec3::Y * -0.12, 0.12, (r + 0.1, r), 40, 0x5B4F75);
        commands.entity(root).insert((Mesh3d(meshes.add(floor.build())), MeshMaterial3d(ink.clone())));
        let colors = (car, garage::paint(car));
        let ink_too = ink.clone();
        let body = if locked {
            let mut dark = garage::with_front_wheels(car, garage::paint(car));
            dark.silhouette(DARK);
            let place = (Transform::default(), layer);
            commands.spawn((Mesh3d(meshes.add(dark.build())), MeshMaterial3d(ink), place)).id()
        } else {
            let (body, driver) = seat::spawn_car(
                &mut commands,
                &mut meshes,
                &ink,
                colors,
                &now.who,
                (settings.plate, now.wear),
                LAYER,
            );
            commands.entity(driver).insert(seat::ShowOff);
            body
        };
        commands.entity(root).add_child(body);
        // Everything that is on shows at once.
        if let Some(bobble) = now.wear.bobble().filter(|_| shelf.is_some() && !locked) {
            let doll = doll::spawn(&mut commands, &mut meshes, &ink_too, bobble, &now.cast, false, LAYER);
            commands.entity(doll).insert((Rehearsing, epic::dash(car, false), ChildOf(root)));
        }
        let at = epic::stand(car);
        if let Some(buddy) = now.wear.buddy().filter(|_| shelf.is_some() && !locked) {
            let doll = doll::spawn(&mut commands, &mut meshes, &ink_too, buddy, &Cast::default(), false, LAYER);
            commands.entity(doll).insert((Rehearsing, Transform::from_translation(at), ChildOf(root)));
        }
        if shelf == Some(Shelf::Buddy) {
            let middle = Vec3::Y * (at.y + 0.12);
            *eye = Transform::from_translation(middle + Vec3::new(0.0, 1.5, 7.4)).looking_at(middle, Vec3::Y);
            return;
        }
        if shelf == Some(Shelf::Plate) {
            // Right behind it.
            let at = crate::plate::place(car);
            *eye = Transform::from_translation(at + Vec3::new(0.0, 0.55, 3.6)).looking_at(at + Vec3::Y * 0.05, Vec3::Y);
            return;
        }
        // Far enough back to fit it whichever way it is turned.
        let wide = if shelf.is_some() { 3.6 } else { 2.75 };
        let away = f32::max(r * wide, spec.height * if shelf.is_some() { 4.2 } else { 6.0 });
        let middle = Vec3::Y * spec.height * 0.45;
        *eye = Transform::from_translation(middle + Vec3::new(0.0, away * 0.28, away)).looking_at(middle, Vec3::Y);
    }
    let sway = (time.elapsed_secs() * 0.7).sin();
    for (_, mut t) in &mut table {
        match shelf {
            // These are only on one side of the car, or best seen from there.
            Some(Shelf::Plate) => t.rotation = Quat::from_rotation_y(sway * 0.12),
            Some(Shelf::Blast) => {}
            Some(Shelf::Buddy) => t.rotation = Quat::from_rotation_y(PI + 0.25 + sway * 0.7),
            Some(Shelf::Bobble) => t.rotation = Quat::from_rotation_y(PI + sway * 0.55),
            Some(Shelf::Wheels) => t.rotation = Quat::from_rotation_y(1.57 + sway * 0.6),
            // So that a face on it is never turned away for long.
            Some(Shelf::Ball) => t.rotation = Quat::from_rotation_y(sway * 0.9) * Quat::from_rotation_x(sway * 0.25),
            _ => t.rotate_y(time.delta_secs() * 0.6),
        }
    }
    for mut doll in &mut dolls {
        doll.feel = epic::rehearsal(time.elapsed_secs(), groove.beat, shelf == Some(Shelf::Bobble));
    }
    for mut t in &mut balls {
        if shelf == Some(Shelf::Trail) {
            t.rotation = (Quat::from_rotation_x(-time.delta_secs() * 0.9) * t.rotation).normalize();
        }
    }
}

/// `--showroom FILE [--car N] [--wear "KEY KEY"]`: a picture of every car, or of one, from the front, the
/// side and the back. Then the game closes.
/// With `--hurt engine=90,front-left=80` they are broken like that.
pub struct Showroom(pub String, pub Option<CarKind>, pub Wear, pub sim::Damage);

const SHOW_LAYER: usize = 5;

impl Plugin for Showroom {
    fn build(&self, app: &mut App) {
        let (file, only, wear, hurt) = (self.0.clone(), self.1, self.2, self.3);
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
                        seat::spawn_car(&mut commands, &mut meshes, &ink, colors, &who, (default(), wear), SHOW_LAYER);
                    let cast = Cast { me: who, cuts: [0, 7, 42, 1200, 15600][row.min(4)], rival: None };
                    let dolls = [
                        wear.buddy().map(|d| (d, Transform::from_translation(epic::stand(kind)))),
                        wear.bobble().map(|d| (d, epic::dash(kind, false))),
                    ];
                    for (doll, place) in dolls.into_iter().flatten() {
                        let doll = doll::spawn(&mut commands, &mut meshes, &ink, doll, &cast, false, SHOW_LAYER);
                        commands.entity(doll).insert((place, ChildOf(body)));
                    }
                    if !hurt.is_whole() {
                        let whole = trim::whole(kind, garage::paint(kind), wear);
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
