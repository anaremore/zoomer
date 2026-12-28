//! A car full of speakers. It plays the music that is on anyway, only much deeper, and every now and then a note hits
//! hard: the speakers jump, the light under it flares, and whoever is near hears it and feels it in their hands.
//!
//! Everybody hears their own music from it. So it is in time for each of them, and nothing goes over the network.

use bevy::{camera::visibility::RenderLayers, prelude::*};
use sim::{CarKind, Road, meet};

use crate::{
    Game,
    audio::Ears,
    clips::Cast,
    art::Shape,
    legends::{caller, drivers::Star},
    net::view::{Ghost, Remotes},
    scene::{Draw, Eye, Look, PlayerCar},
    settings::Settings,
    shade::{Glow, OnStage},
    shop::Wear,
    speakers::{self, Sound},
    track::at,
};

/// The speakers of a car: which car it is, and what was bought for it. The Shot Caller comes with better ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig(CarKind, Option<Sound>);

pub fn rig(car: CarKind, wear: Wear) -> Option<Rig> {
    let own = car == CarKind::ShotCaller;
    let bought = wear.sound().filter(|it| !own || *it == Sound::Horns);
    (own || bought.is_some()).then_some(Rig(car, bought))
}

impl Rig {
    /// Whether it plays music, and isn't there to talk through. The Shot Caller does both.
    pub fn plays(self) -> bool {
        self.0 == CarKind::ShotCaller || self.1 != Some(Sound::Horns)
    }

    pub fn is_caller(self) -> bool {
        self.0 == CarKind::ShotCaller
    }

    fn cones(self) -> Shape {
        if self.0 == CarKind::ShotCaller { caller::cones() } else { speakers::cones(self.0, self.1.expect("has a box")) }
    }

    fn boxes(self) -> Option<Shape> {
        self.1.map(|sound| speakers::boxes(self.0, sound))
    }
}

/// Notes lighter than this next to the heaviest ones are heard, but nothing moves.
const LIGHT: f32 = 0.50;
/// How fast a push is over.
const FADE: f32 = 6.5;
/// Seconds from one flare of the light to the next, at least: more than 1.5 in a second is too much for some people.
const REST: f32 = 0.7;
/// Up to here it is as loud as it gets, and from there nobody notices it, in meters.
const REACH: (f32, f32) = (6.0, 65.0);
/// The same around the stage of the DJ at the mall, whose loudspeakers are larger than any in a car. And how much louder.
const CROWD: (f32, f32) = (9.0, 60.0);
const STAGE: f32 = 1.35;
/// How far the speakers come out, in meters.
const PUSH: f32 = 0.045;

#[derive(Resource, Default)]
pub struct Bass {
    /// How hard the last note still is, 0..1.
    pub hit: f32,
    /// The same for the light under the car, which leaves out notes that come too soon. And seconds until it may flare again.
    pub flare: f32,
    rest: f32,
    /// How loud it is from here, and from where, as the mixer wants it.
    pub loud: (f32, f32),
    /// How close the stage of the DJ is, 0..1.
    stage: f32,
    /// For pictures, which have no sound.
    held: bool,
    /// The same for films: whether a note of theirs hits right now. None where they have none.
    pub noted: Option<bool>,
}

impl Bass {
    /// How much of it somebody here has in their hands, 0..1. The light ones are hardly there, or it would never stop.
    pub fn felt(&self) -> f32 {
        self.hit.powf(1.6) * self.loud.0
    }

    /// What it does to the car that it is in.
    pub fn shake(&self, now: f32) -> Transform {
        self.shakes(now, 1.0)
    }

    /// And to one without speakers, in front of the stage.
    pub fn shakes_near(&self, now: f32) -> Transform {
        self.shakes(now, self.stage)
    }

    /// How far the stage throws the view about, in meters: it is felt more than it is seen.
    pub fn thump(&self, now: f32) -> Vec3 {
        Vec3::new(0.3 * (now * 47.0).sin(), (now * 61.0).cos(), 0.0) * 0.016 * self.hit * self.hit * self.stage
    }

    fn shakes(&self, now: f32, share: f32) -> Transform {
        let much = self.hit * self.hit * share;
        Transform::from_xyz(0.0, 0.007 * much * (now * 82.0).sin(), 0.0).with_rotation(Quat::from_rotation_z(0.0025 * much * (now * 67.0).sin()))
    }
}

#[derive(Component)]
struct Cones;

/// The box that they are in, where that isn't a part of the car. And whose it is, to notice when somebody buys another.
#[derive(Component)]
struct Cabinet(Rig);

pub fn plugin(app: &mut App) {
    app.insert_resource(Bass { held: std::env::args().any(|a| a == "--bass"), ..default() })
        .add_systems(Update, (listen.before(Draw), (reach, fit, push, tremble).chain().after(Draw).after(Remotes)).in_set(Cast));
}

fn listen(time: Res<Time<Real>>, ears: Res<Ears>, settings: Res<Settings>, game: Res<Game>, mut bass: ResMut<Bass>) {
    // Asked for in any case, or they would all come at once later.
    let heard = ears.beat.thump().map_or(0.0, |t| ((t.hard - LIGHT) / (1.0 - LIGHT)).max(0.0));
    let fresh = bass.noted.map_or(heard, |now| if now { 1.0 } else { 0.0 });
    bass.rest = (bass.rest - time.delta_secs()).max(0.0);
    if bass.held {
        (bass.hit, bass.flare) = (0.9, 0.9);
    } else if bass.noted.is_none() && (!settings.big_bass || settings.music * settings.master <= 0.0 || game.paused) {
        (bass.hit, bass.flare) = (0.0, 0.0);
    } else {
        let left = (-FADE * time.delta_secs()).exp();
        bass.hit = (bass.hit * left).max(fresh);
        bass.flare *= left;
        if bass.rest <= 0.0 && fresh > bass.flare {
            (bass.flare, bass.rest) = (fresh, REST);
        }
    }
}

type Vehicle = (&'static Transform, &'static Visibility);

fn reach(settings: Res<Settings>, game: Res<Game>, mut bass: ResMut<Bass>, eye: Single<&Transform, With<Eye>>, glows: Query<(&Glow, &ChildOf), Without<OnStage>>, vehicles: Query<Vehicle>) {
    let ways = glows.iter().filter(|(glow, _)| glow.bass().is_some_and(Rig::plays)).filter_map(|(_, on)| vehicles.get(on.parent()).ok());
    let nearest = ways.filter(|(_, shown)| **shown != Visibility::Hidden).map(|(at, _)| at.translation - eye.translation).min_by(|a, b| a.length().total_cmp(&b.length()));
    bass.loud = nearest.filter(|_| settings.big_bass).map_or((0.0, 0.0), |way| {
        let far = ((way.length() - REACH.0) / (REACH.1 - REACH.0)).clamp(0.0, 1.0);
        // Deep notes seem to come from everywhere, so never from one side only.
        ((1.0 - far).powi(2), side(&eye, way))
    });
    bass.stage = 0.0;
    if settings.big_bass && game.world.road == Road::CarMeet {
        let way = at(Road::CarMeet, meet::BOOTH.x, 1.0, meet::BOOTH.s) - eye.translation;
        bass.stage = (1.0 - ((way.length() - CROWD.0) / (CROWD.1 - CROWD.0)).clamp(0.0, 1.0)).powi(2);
        if bass.stage * STAGE > bass.loud.0 {
            bass.loud = (bass.stage * STAGE, side(&eye, way));
        }
    }
}

fn side(eye: &Transform, way: Vec3) -> f32 {
    0.6 * way.normalize_or_zero().dot(*eye.right()) * (way.length() / 12.0).min(1.0)
}

/// Puts the boxes into the cars of those who have bought them.
fn fit(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    look: Res<Look>,
    glows: Query<(&Glow, &ChildOf, Option<&RenderLayers>), Changed<Glow>>,
    vehicles: Query<(Option<&Children>, Option<&MeshMaterial3d<Ghost>>)>,
    (cabinets, cones): (Query<&Cabinet>, Query<(), With<Cones>>),
) {
    for (glow, on, layers) in &glows {
        let Ok((parts, ghost)) = vehicles.get(on.parent()) else { continue };
        let parts = || parts.into_iter().flat_map(|all| all.iter());
        let old = parts().find_map(|c| cabinets.get(c).ok().map(|it| (c, it.0)));
        let new = glow.bass().filter(|rig| rig.1.is_some());
        if old.map(|(_, rig)| rig) == new {
            continue;
        }
        if let Some((old, _)) = old {
            commands.entity(old).despawn();
        }
        // They belong to the last ones.
        for c in parts().filter(|c| cones.contains(*c)) {
            commands.entity(c).despawn();
        }
        let Some((rig, shape)) = new.and_then(|rig| Some((rig, rig.boxes()?))) else { continue };
        let mut it = commands.spawn((Cabinet(rig), Mesh3d(meshes.add(shape.build())), Transform::default(), ChildOf(on.parent())));
        if let Some(layers) = layers {
            it.insert(layers.clone());
        }
        match ghost {
            Some(skin) => it.insert(skin.clone()),
            None => it.insert(MeshMaterial3d(look.ink.clone())),
        };
    }
}

/// Every other car with speakers in it trembles as well: those of the others, and those that stand around. The player's own
/// does so in `legends::tricks`, where its wheels stay on the road.
fn tremble(time: Res<Time<Real>>, bass: Res<Bass>, glows: Query<(&Glow, &ChildOf), Without<OnStage>>, mut vehicles: Query<(&mut Transform, &Visibility), Without<PlayerCar>>) {
    if bass.hit <= 0.02 {
        return;
    }
    let now = bass.shake(time.elapsed_secs());
    for (_, on) in glows.iter().filter(|(glow, _)| glow.bass().is_some_and(Rig::plays)) {
        // Whatever is hidden isn't put back in its place either, and would wander off.
        if let Ok((mut place, shown)) = vehicles.get_mut(on.parent()) && *shown != Visibility::Hidden {
            *place = *place * now;
        }
    }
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
        let moves = glow.bass().is_some_and(Rig::plays) && bass.hit > 0.02;
        let Some(old) = old else {
            if let Some(rig) = glow.bass().filter(|_| moves) {
                let mut it = commands.spawn((Cones, Mesh3d(meshes.add(rig.cones().build())), Transform::default(), Visibility::Hidden, ChildOf(on.parent())));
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
