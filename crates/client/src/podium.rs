//! The end of Party Night: everybody on a podium, the winner dancing and whoever came last less so,
//! with an audience that hops to the music. Whoever waves or dances meanwhile is seen by all.

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::render_resource::TextureFormat,
};
use protocol::Emote;

use crate::{
    art::{Ink, Shape, scatter},
    epic::Groove,
    net::{Request, Session, Status},
    people::{Character, gestures::{self, Gesture}, rig::{self, Person, Pose}, stage::PLACE},
    preview::LAYER,
    settings::Settings,
};

/// Size in the menus. The picture is twice as fine.
pub const SIZE: (f32, f32) = (880.0, 495.0);
/// Beside the stage where drivers get changed, on which the same camera must not see anybody.
const HERE: Vec3 = Vec3::new(60.0, PLACE.y, 0.0);
/// Where each place stands, from the left, and how high.
const STEPS: [(f32, f32); 6] = [(0.0, 1.05), (-1.75, 0.70), (1.75, 0.42), (3.4, 0.0), (-3.4, 0.0), (4.6, 0.0)];
/// Seconds that an emote is held up, if it has no end of its own.
const DANCES: f32 = 9.0;
/// How many watch, and pieces of confetti in the air.
const AUDIENCE: usize = 13;
const CONFETTI: i32 = 90;

/// What the menus put on screen.
#[derive(Resource)]
pub struct Picture(pub Handle<Image>);

/// Who has been waving or dancing here, and since when.
#[derive(Resource, Default)]
pub struct Shows(pub Vec<(u8, Emote, f32)>);

impl Shows {
    /// The player waves or dances, here and for the others.
    pub fn cheer(&mut self, emote: Emote, session: &Session, requests: &mut MessageWriter<Request>) {
        let Some(you) = session.card.as_ref().filter(|r| r.is_ceremony()).map(|r| r.you) else { return };
        self.0.retain(|s| s.0 != you);
        self.0.push((you, emote, f32::MAX));
        requests.write(Request::Emote(Some(emote)));
    }
}

#[derive(Component)]
struct Booth;
/// Everything that is put up for one evening.
#[derive(Component)]
struct Prop;
/// Somebody on the podium: their number, place and look.
#[derive(Component)]
struct Star(u8, usize, Character);
/// Hops in the audience, each a little differently.
#[derive(Component)]
struct Fan(Vec3, f32);
#[derive(Component)]
struct Scrap(i32);

pub fn plugin(app: &mut App) {
    let image = Image::new_target_texture(SIZE.0 as u32 * 2, SIZE.1 as u32 * 2, TextureFormat::Rgba8UnormSrgb, None);
    let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Picture(image)).init_resource::<Shows>().add_systems(Startup, setup).add_systems(Update, show.in_set(crate::clips::Told));
}

fn setup(mut commands: Commands, picture: Res<Picture>) {
    commands.spawn((
        Booth,
        Camera3d::default(),
        Camera { order: -3, is_active: false, clear_color: ClearColorConfig::Custom(Color::srgb(0.20, 0.13, 0.34)), ..default() },
        RenderTarget::Image(picture.0.clone().into()),
        Tonemapping::None,
        DebandDither::Disabled,
        RenderLayers::layer(LAYER),
        Projection::Perspective(PerspectiveProjection { fov: 0.44, ..default() }),
        Transform::from_translation(HERE + Vec3::new(0.0, 2.3, 11.5)).looking_at(HERE + Vec3::Y * 1.45, Vec3::Y),
    ));
}

/// The steps, a wall behind them with lights, and the floor.
fn scenery(ends: usize) -> Shape {
    let mut shape = Shape::new();
    shape.cube(Vec3::new(0.0, -0.1, -1.0), Vec3::new(22.0, 0.2, 9.0), 0x3B2C5C);
    shape.cube(Vec3::new(0.0, 3.0, -3.4), Vec3::new(22.0, 7.0, 0.3), 0x35265A);
    // Rays from behind the winner.
    for i in 0..9 {
        let x = (i as f32 - 4.0) * 2.3;
        shape.cube(Vec3::new(x, 3.0, -3.2), Vec3::new(1.05, 7.0, 0.1), 0x46327A);
    }
    for i in 0..15 {
        let x = (i as f32 - 7.0) * 0.9;
        shape.cube(Vec3::new(x, 4.05 - 0.018 * x * x, -3.05), Vec3::splat(0.16), if i % 2 == 0 { 0xFFC928 } else { 0xFF1E8C });
    }
    for (i, &(x, high)) in STEPS.iter().enumerate().take(ends) {
        if high > 0.0 {
            let color = [0xFFC928, 0xD8D3E6, 0xE08A4A][i.min(2)];
            shape.cube(Vec3::new(x, high / 2.0, 0.0), Vec3::new(1.66, high, 1.3), 0xFFF6E4);
            shape.cube(Vec3::new(x, high - 0.07, 0.0), Vec3::new(1.74, 0.14, 1.38), color);
        }
    }
    shape
}

fn show(
    mut commands: Commands,
    (time, groove, mut session): (Res<Time<Real>>, Res<Groove>, ResMut<Session>),
    (settings, mut shows): (Res<Settings>, ResMut<Shows>),
    mut booth: Single<&mut Camera, With<Booth>>,
    (mut meshes, mut inks): (ResMut<Assets<Mesh>>, ResMut<Assets<Ink>>),
    old: Query<Entity, With<Prop>>,
    (mut stars, children): (Query<(&Star, &Children)>, Query<Entity, With<Person>>),
    mut people: Query<&mut Person>,
    mut fans: Query<(&Fan, &mut Transform), Without<Scrap>>,
    mut scraps: Query<(&Scrap, &mut Transform), Without<Fan>>,
    mut up: Local<Option<(f32, f32)>>,
) {
    let room = session.card.as_ref().filter(|r| session.status == Status::Results && r.is_ceremony());
    let on = room.is_some();
    if booth.is_active != on {
        booth.is_active = on;
    }
    let Some(room) = room else {
        if up.take().is_some() {
            old.iter().for_each(|e| commands.entity(e).despawn());
            shows.0.clear();
        }
        return;
    };
    let now = time.elapsed_secs();
    let Some((since, beat)) = *up else {
        *up = Some((now, groove.beat.round()));
        let ink = inks.add(Ink::default());
        let layer = RenderLayers::layer(LAYER);
        let all = room.standings();
        let put = |commands: &mut Commands, meshes: &mut Assets<Mesh>, shape: Shape, at: Transform| {
            commands.spawn((Prop, Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), layer.clone(), at, Visibility::default())).id()
        };
        put(&mut commands, &mut meshes, scenery(all.len()), Transform::from_translation(HERE));
        for i in 0..AUDIENCE {
            let n = i as i32;
            // From behind, at the bottom of the picture, with their hands up.
            let mut pose = Pose::default();
            for side in [-1.0, 1.0] {
                pose.arm(side, 2.5 + 0.4 * scatter(n, 1), 0.25 + 0.3 * scatter(n, 2), 0.4);
            }
            let x = (i as f32 - (AUDIENCE as f32 - 1.0) / 2.0) * 0.62 + 0.2 * (scatter(n, 3) - 0.5);
            let at = HERE + Vec3::new(x, -1.05 - 0.25 * scatter(n, 4), 4.6 + 0.5 * (i % 2) as f32);
            let looks = Character::random((room.setup.seed as u32 ^ (n as u32 + 11)).wrapping_mul(0x9E37_79B1)).one_of_many();
            let fan = put(&mut commands, &mut meshes, rig::figure(&looks, &pose), Transform::from_translation(at));
            commands.entity(fan).insert(Fan(at, scatter(n, 5)));
        }
        for i in 0..if settings.effects.throws_paper() { CONFETTI } else { 0 } {
            let color = [0xFFC928, 0xFF1E8C, 0x22D3C5, 0xFFF6E4][i as usize % 4];
            let mut scrap = Shape::new();
            scrap.cube(Vec3::ZERO, Vec3::new(0.09, 0.012, 0.13), color);
            commands.spawn((Prop, Mesh3d(meshes.add(scrap.build())), MeshMaterial3d(ink.clone()), layer.clone(), Transform::from_translation(HERE), Visibility::default(), Scrap(i)));
        }
        for (i, (_, p)) in all.iter().enumerate().take(STEPS.len()) {
            let (x, high) = STEPS[i];
            // The rig looks the other way.
            let turn = Quat::from_rotation_y(std::f32::consts::PI + x * 0.05);
            let at = Transform::from_translation(HERE + Vec3::new(x, high, 0.05)).with_rotation(turn);
            let spot = commands.spawn((Prop, Star(p.id, i, p.driver), at, Visibility::default())).id();
            rig::spawn(&mut commands, &mut meshes, &ink, &p.driver, spot, LAYER, None, false, true);
        }
        return;
    };
    let t = now - since;
    let dt = time.delta_secs().min(0.05);
    for (id, emote) in session.emoted.drain(..) {
        shows.0.retain(|s| s.0 != id);
        shows.0.extend(emote.map(|e| (id, e, now)));
    }
    // Just asked for: it begins now.
    shows.0.iter_mut().filter(|s| s.2 == f32::MAX).for_each(|s| s.2 = now);
    shows.0.retain(|(_, emote, at)| {
        let long = if let Emote::Gesture(i) = emote { Gesture::ALL.get(usize::from(*i)).map_or(0.0, |g| g.length()) } else { DANCES };
        now - at < long
    });
    let last = stars.iter().count();
    // Half a second for each beat, as everywhere.
    let danced = ((groove.beat - beat) * 0.5).max(0.0);
    for (star, kids) in &mut stars {
        let Some(mut person) = kids.iter().find(|k| children.contains(*k)).and_then(|k| people.get_mut(k).ok()) else { continue };
        let frame = &person.frame;
        let stand = |it: Gesture, t: f32| {
            let t = t % (it.length() + 0.9);
            if t < it.length() { gestures::stand(it, frame, t) } else { rig::idle(t) }
        };
        let own = shows.0.iter().rfind(|s| s.0 == star.0).map(|s| (s.1, now - s.2));
        let want = match own {
            Some((Emote::Gesture(i), t)) => stand(Gesture::ALL[usize::from(i) % Gesture::ALL.len()], t),
            Some((Emote::Dance(i), _)) => rig::dance(i, danced),
            Some((Emote::Car(_), t)) => rig::idle(t),
            None if star.1 == 0 => rig::celebrate(&star.2, danced),
            None if star.1 + 1 == last && last > 2 => stand(Gesture::Facepalm, t + 0.7),
            None if star.1 == 1 => rig::slow_clap(t),
            None => stand(Gesture::ThumbsUp, t + 1.3),
        };
        person.pose = person.pose.blend(&want, (dt * 14.0).min(1.0));
    }
    for (Fan(home, own), mut at) in &mut fans {
        let hop = ((groove.beat * 0.5 + own * 0.35) * std::f32::consts::TAU).sin().max(0.0);
        at.translation = *home + Vec3::Y * hop * (0.10 + 0.14 * own);
    }
    for (Scrap(i), mut at) in &mut scraps {
        // Down from above the picture, again and again, less of it after a while.
        let pace = 0.9 + 0.7 * scatter(*i, 10 + 1);
        let fallen = t * pace + 6.0 * scatter(*i, 10 + 2) - 1.5;
        let round = (fallen / 6.0).floor();
        let on = fallen > 0.0 && (round < 1.0 || i % 3 == 0);
        let x = (scatter(*i, 10 + 3) - 0.5) * 11.0 + 0.3 * (t * 1.7 + *i as f32).sin();
        *at = Transform {
            translation: HERE + Vec3::new(x, 5.0 - fallen.rem_euclid(6.0), (scatter(*i, 10 + 4) - 0.5) * 5.0),
            rotation: Quat::from_euler(EulerRot::XYZ, t * (2.0 + 3.0 * scatter(*i, 10 + 5)), t * 1.3 + *i as f32, 0.0),
            scale: Vec3::splat(if on { 1.0 } else { 0.0 }),
        };
    }
}
