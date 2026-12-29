//! The character on a small stage, for the page where the player picks one.

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::render_resource::TextureFormat,
};

use super::{
    Character,
    gestures,
    rig::{self, Person, Pose},
};
use crate::{
    art::{Ink, Shape},
    menu::Menu,
    preview::LAYER,
    settings::{Screen, Settings},
    shop::Shelf,
};

/// Size in the menus. The picture is twice as fine.
pub const SIZE: (f32, f32) = (400.0, 440.0);
/// High above the road, because the hills would cast their shadows on it.
pub const PLACE: Vec3 = Vec3::new(0.0, 200.0, 0.0);

/// What the menus put on screen.
#[derive(Resource)]
pub struct Portrait(pub Handle<Image>);

#[derive(Component)]
struct Booth;
#[derive(Component)]
struct Floor;

pub fn plugin(app: &mut App) {
    let size = (SIZE.0 as u32 * 2, SIZE.1 as u32 * 2);
    let image = Image::new_target_texture(size.0, size.1, TextureFormat::Rgba8UnormSrgb, None);
    let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Portrait(image)).add_systems(Startup, setup).add_systems(Update, show);
}

fn setup(
    mut commands: Commands,
    portrait: Res<Portrait>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut inks: ResMut<Assets<Ink>>,
) {
    commands.spawn((
        Booth,
        Camera3d::default(),
        Camera {
            order: -2,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::srgb(0.95, 0.66, 0.40)),
            ..default()
        },
        RenderTarget::Image(portrait.0.clone().into()),
        Tonemapping::None,
        DebandDither::Disabled,
        RenderLayers::layer(LAYER),
        Projection::Perspective(PerspectiveProjection { fov: 0.36, ..default() }),
        Transform::from_translation(PLACE + Vec3::new(0.0, 1.45, 7.0))
            .looking_at(PLACE + Vec3::Y * 1.02, Vec3::Y),
    ));
    let mut floor = Shape::new();
    floor.column(Vec3::Y * -0.12, 0.12, (0.85, 0.8), 40, 0x5B4F75);
    commands.spawn((
        Floor,
        Mesh3d(meshes.add(floor.build())),
        MeshMaterial3d(inks.add(Ink::default())),
        RenderLayers::layer(LAYER),
        Transform::from_translation(PLACE),
        Visibility::default(),
    ));
}

/// What somebody on the stage does, `t` seconds after getting changed.
fn show_off(who: &Character, t: f32) -> Pose {
    match t % 13.0 {
        t if t < 2.5 => rig::idle(t),
        t if t < 5.0 => rig::wave(t),
        t if t < 8.0 => rig::idle(t),
        t => rig::celebrate(who, t - 8.0),
    }
}

fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    screen: Res<State<Screen>>,
    menu: Res<Menu>,
    wardrobe: Res<rig::Wardrobe>,
    booth: Single<(&mut Camera, &mut Transform), (With<Booth>, Without<Floor>)>,
    mut floor: Single<(Entity, &mut Transform, &MeshMaterial3d<Ink>), With<Floor>>,
    mut people: Query<&mut Person>,
    (mut shown, mut leaving): (Local<Option<(Character, Entity)>>, Local<Option<Entity>>),
    mut since: Local<f32>,
    groove: Res<crate::epic::Groove>,
    mut dance: Local<Option<f32>>,
    mut emote: Local<Option<(protocol::Emote, f32)>>,
) {
    let shopping = menu.shops(*screen.get()) && menu.shelf().on_driver();
    let on = shopping || *screen.get() == Screen::Driver;
    let (mut booth, mut eye) = booth.into_inner();
    if booth.is_active != on {
        booth.is_active = on;
        *since = 0.0;
    }
    if !on {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    // Up close for what is worn on the nose, whoever's nose it is.
    let face = shopping && menu.shelf() == Shelf::Glasses;
    let tall = shown.and_then(|(_, who)| people.get(who).ok()).map_or(1.38, |p| p.frame.thigh + p.frame.shin + p.frame.torso + rig::ANKLE);
    let (from, to) = if face { (Vec3::new(0.0, tall + 0.32, 2.6), tall + 0.18) } else { (Vec3::new(0.0, 1.45, 7.0), 1.02) };
    let want = Transform::from_translation(PLACE + from).looking_at(PLACE + Vec3::Y * to, Vec3::Y);
    *eye = Transform {
        translation: eye.translation.lerp(want.translation, (dt * 9.0).min(1.0)),
        rotation: eye.rotation.slerp(want.rotation, (dt * 9.0).min(1.0)),
        ..want
    };
    *since += dt;
    let (floor, turned, ink) = &mut *floor;
    let who = menu.dressed(&settings).driver;
    if shown.is_none_or(|(old, _)| old != who) {
        *dance = None;
        // Carries on with what they were doing in the new clothes.
        let old = shown.and_then(|(_, old)| people.get(old).ok()).map(|p| p.pose);
        // Whoever was there stays until the next one is ready, so that nobody blinks.
        if let Some((_, old)) = *shown {
            let gone = if wardrobe.is_busy() && leaving.is_some() { Some(old) } else { leaving.replace(old) };
            if let Some(gone) = gone {
                commands.entity(gone).despawn();
            }
        }
        let person = rig::spawn(&mut commands, &ink.0, &who, *floor, LAYER, old, false, true);
        *shown = Some((who, person));
        return;
    }
    if let Some(old) = leaving.take_if(|_| !wardrobe.is_busy()) {
        commands.entity(old).despawn();
    }
    // Mostly from the front, where there is most to see.
    turned.rotation = Quat::from_rotation_y(3.14 + (time.elapsed_secs() * 0.45).sin() * 0.8);
    let Some((_, person)) = *shown else { return };
    let Ok(mut person) = people.get_mut(person) else { return };
    let now = menu.emote(&settings);
    if now != emote.map(|e| e.0) {
        *emote = now.map(|e| (e, *since));
        *dance = None;
    }
    let want = if let Some((it, began)) = *emote {
        match it {
            // Over and over, with a moment in between.
            protocol::Emote::Gesture(i) => {
                let it = gestures::Gesture::ALL[usize::from(i) % gestures::Gesture::ALL.len()];
                let t = (*since - began) % (it.length() + 0.7);
                if t < it.length() { gestures::stand(it, &person.frame, t) } else { rig::idle(t) }
            }
            protocol::Emote::Dance(i) => {
                let start = *dance.get_or_insert(groove.beat.round());
                rig::dance(i, ((groove.beat - start) * 0.5).max(0.0))
            }
            protocol::Emote::Car(_) => rig::idle(*since),
        }
    } else if menu.celebrating() {
        // In time with the music in the menus.
        let start = *dance.get_or_insert(groove.beat.round());
        rig::celebrate(&who, ((groove.beat - start) * 0.5).max(0.0))
    } else {
        *dance = None;
        show_off(&who, *since)
    };
    person.pose = person.pose.blend(&want, (dt * 20.0).min(1.0));
    // Something nearly happens now and then, for glasses that notice.
    person.thrill = (time.elapsed_secs() * 0.9).sin().max(0.0).powi(6);
}
