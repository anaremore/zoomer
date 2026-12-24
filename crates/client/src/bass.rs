//! A car full of speakers. It plays the music that is on anyway, only much deeper, and every now and then a note hits
//! hard: the speakers jump, the light under it flares, and whoever is near hears it and feels it in their hands.
//!
//! Everybody hears their own music from it. So it is in time for each of them, and nothing goes over the network.

use bevy::{camera::visibility::RenderLayers, prelude::*};
use sim::CarKind;

use crate::{
    Game,
    audio::Ears,
    clips::Cast,
    legends::{caller, drivers::Star},
    net::view::Ghost,
    scene::{Draw, Eye, Look},
    settings::Settings,
    shade::{Glow, OnStage},
};

pub fn has(car: CarKind) -> bool {
    car == CarKind::ShotCaller
}

/// Notes lighter than this next to the heaviest ones are heard, but nothing moves.
const LIGHT: f32 = 0.50;
/// How fast a push is over.
const FADE: f32 = 6.5;
/// Up to here it is as loud as it gets, and from there nobody notices it, in meters.
const REACH: (f32, f32) = (6.0, 65.0);
/// How far the speakers come out, in meters.
const PUSH: f32 = 0.045;

#[derive(Resource, Default)]
pub struct Bass {
    /// How hard the last note still is, 0..1.
    pub hit: f32,
    /// How loud it is from here, and from where, as the mixer wants it.
    pub loud: (f32, f32),
    /// For pictures, which have no sound.
    held: bool,
}

impl Bass {
    /// How much of it somebody here has in their hands, 0..1. The light ones are hardly there, or it would never stop.
    pub fn felt(&self) -> f32 {
        self.hit.powf(1.6) * self.loud.0
    }

    /// What it does to the car that it is in.
    pub fn shake(&self, now: f32) -> Transform {
        let much = self.hit * self.hit;
        Transform::from_xyz(0.0, 0.007 * much * (now * 82.0).sin(), 0.0).with_rotation(Quat::from_rotation_z(0.0025 * much * (now * 67.0).sin()))
    }
}

#[derive(Component)]
struct Cones;

pub fn plugin(app: &mut App) {
    app.insert_resource(Bass { held: std::env::args().any(|a| a == "--bass"), ..default() })
        .add_systems(Update, (listen.before(Draw), (reach, push).chain().after(Draw)).in_set(Cast));
}

fn listen(time: Res<Time<Real>>, ears: Res<Ears>, settings: Res<Settings>, game: Res<Game>, mut bass: ResMut<Bass>) {
    // Asked for in any case, or they would all come at once later.
    let fresh = ears.beat.thump().map_or(0.0, |t| ((t.hard - LIGHT) / (1.0 - LIGHT)).max(0.0));
    if bass.held {
        bass.hit = 0.9;
    } else if !settings.big_bass || settings.music * settings.master <= 0.0 || game.paused {
        bass.hit = 0.0;
    } else {
        bass.hit = (bass.hit * (-FADE * time.delta_secs()).exp()).max(fresh);
    }
}

type Vehicle = (&'static Transform, &'static Visibility);

fn reach(settings: Res<Settings>, mut bass: ResMut<Bass>, eye: Single<&Transform, With<Eye>>, glows: Query<(&Glow, &ChildOf), Without<OnStage>>, vehicles: Query<Vehicle>) {
    let ways = glows.iter().filter(|(glow, _)| glow.has_bass()).filter_map(|(_, on)| vehicles.get(on.parent()).ok());
    let nearest = ways.filter(|(_, shown)| **shown != Visibility::Hidden).map(|(at, _)| at.translation - eye.translation).min_by(|a, b| a.length().total_cmp(&b.length()));
    bass.loud = nearest.filter(|_| settings.big_bass).map_or((0.0, 0.0), |way| {
        let far = ((way.length() - REACH.0) / (REACH.1 - REACH.0)).clamp(0.0, 1.0);
        // Deep notes seem to come from everywhere, so never from one side only.
        ((1.0 - far).powi(2), 0.6 * way.normalize_or_zero().dot(*eye.right()) * (way.length() / 12.0).min(1.0))
    });
}

fn push(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    look: Res<Look>,
    bass: Res<Bass>,
    glows: Query<(&Glow, &ChildOf, Option<&RenderLayers>)>,
    vehicles: Query<(Option<&Children>, Option<&Star>, Option<&MeshMaterial3d<Ghost>>)>,
    bodies: Query<&Transform, Without<Cones>>,
    mut cones: Query<(&mut Transform, &mut Visibility), With<Cones>>,
) {
    for (glow, on, layers) in &glows {
        let Ok((parts, star, ghost)) = vehicles.get(on.parent()) else { continue };
        let old = parts.and_then(|all| all.iter().find(|c| cones.contains(*c)));
        let moves = glow.has_bass() && bass.hit > 0.02;
        let Some(old) = old else {
            if moves {
                let mut it = commands.spawn((Cones, Mesh3d(meshes.add(caller::cones().build())), Transform::default(), Visibility::Hidden, ChildOf(on.parent())));
                // The one in the menus is not in the world.
                if let Some(layers) = layers {
                    it.insert(layers.clone());
                }
                match ghost {
                    Some(skin) => it.insert(skin.clone()),
                    None => it.insert(MeshMaterial3d(look.ink.clone())),
                };
            }
            continue;
        };
        let Ok((mut place, mut shown)) = cones.get_mut(old) else { continue };
        shown.set_if_neq(if moves { Visibility::Inherited } else { Visibility::Hidden });
        // The one in traffic hops without its wheels.
        let body = star.and_then(Star::shell).and_then(|(body, _)| bodies.get(body).ok()).copied().unwrap_or_default();
        *place = body * Transform::from_xyz(0.0, 0.0, PUSH * bass.hit);
    }
}
