//! The soft dark patch where a vehicle meets the road, and the light that some have there. They lie on the
//! ground and not on the vehicle: whatever leaves the ground leaves them behind, and over an edge there is none.

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};
use sim::{CarKind, Kind, Road, World, studio::PROP};
use std::{collections::HashMap, f32::consts::PI, slice::from_ref};

use crate::{
    Game,
    art::{Rgb, Shape},
    bass::{self, Bass, Rig},
    bikes,
    bodywork::grounded,
    clips::Cast,
    emotes::cars::{Shows, Trick},
    epic::entrance,
    foot, garage, legends,
    net::{Session, view},
    palace, quarry, rides,
    scene::{Draw, Eye, Look, PlayerCar, TrafficBody},
    shop::Wear,
    spiral::dogleg,
    track::{at, facing, lying, on_road},
    trim,
};

/// This high over the ground it is as dark as ever, which is as far as lowriders hop, and up here it is gone.
const HIGH: (f32, f32) = (0.25, 0.7);
/// Nobody sees it from further away.
const FAR: f32 = 300.0;

pub fn plugin(app: &mut App) {
    // Once nothing moves the vehicles any more.
    let done = (put, lay).chain().after(Draw).after(view::Remotes).after(foot::Figures).after(entrance::arrive);
    app.init_resource::<Shades>().add_systems(Update, done.in_set(Cast)).add_systems(PostUpdate, glow.after(TransformSystems::Propagate));
}

/// Vehicles with the same have the same of it on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Model {
    car: CarKind,
    /// The golf carts of the film studio are a size up.
    large: bool,
    /// The wheel of a bike that is off the ground: -1 the front one, 1 the back one.
    up: i8,
}

impl Model {
    /// Nothing for dump trucks, which one can look right under.
    fn of(kind: Kind, color: u32) -> Option<Self> {
        let large = kind == Kind::Car && color >= PROP && rides::style(kind, color) == PROP + 4;
        let car = match kind {
            Kind::Dumper => return None,
            _ if large => CarKind::GolfCart,
            // The same car with a sign on it.
            Kind::Taxi | Kind::Own(CarKind::Taxi) | Kind::Legend(CarKind::Taxi) => CarKind::Sedan,
            _ => kind.car(),
        };
        Some(Self { car, large, up: 0 })
    }

    fn scale(self) -> f32 {
        if self.large { rides::LARGER } else { 1.0 }
    }

    fn half_length(self) -> f32 {
        size(self.car).1 * self.scale()
    }
}

/// Half width and half length of the patch.
fn size(car: CarKind) -> (f32, f32) {
    match car {
        CarKind::Coupe => (0.9, 2.1),
        CarKind::Muscle | CarKind::Police => (0.95, 2.3),
        CarKind::Pickup => (1.0, 2.6),
        CarKind::GolfCart => (0.60, 1.25),
        CarKind::IceCream => (1.0, 2.5),
        CarKind::Bus => (1.18, 4.85),
        CarKind::Dogleg => (0.93, 2.2),
        CarKind::Albatross => (0.90, 4.4),
        CarKind::Bogetta => (0.60, 1.5),
        CarKind::ShotCaller => (0.92, 2.62),
        CarKind::ChipShot => (0.98, 2.3),
        CarKind::Taxi | CarKind::Sedan => (0.86, 2.15),
        CarKind::Van => (0.96, 2.62),
        CarKind::Truck => (1.2, 7.35),
        CarKind::Woodie => (0.9, 2.42),
        CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike => (0.05, car.spec().half_length),
    }
}

/// What lies under one that stands on the ground, for those that never move.
pub fn shape(kind: Kind) -> Shape {
    Model::of(kind, 0).map_or_else(Shape::new, make)
}

fn make(it: Model) -> Shape {
    let mut m = Shape::new();
    if it.car.is_bike() {
        m = bikes::shade(it.car, it.up);
    } else {
        let (w, l) = size(it.car);
        grounded(&mut m, w, l);
    }
    let mut sized = Shape::new();
    sized.add(&m, Transform::from_scale(Vec3::splat(it.scale())));
    sized
}

/// The shapes that were needed so far.
#[derive(Resource, Default)]
struct Shades(HashMap<Model, Handle<Mesh>>);

/// What lies under the vehicle that this belongs to.
#[derive(Component, Default)]
struct Shade(Option<Model>);

/// What the player's car is, as it was built.
#[derive(Component)]
pub struct Of(pub Kind, pub u32, pub Wear);

/// The light under a car: its colors, half the size of the car, and whose speakers it goes with. It lies where
/// the patch does.
#[derive(Component, Clone, Copy, Default, PartialEq)]
pub struct Glow(Option<(&'static [Rgb], (f32, f32))>, Option<Rig>);

impl Glow {
    /// The speakers in it.
    pub fn bass(&self) -> Option<Rig> {
        self.1
    }

    pub fn is_lit(&self) -> bool {
        self.0.is_some()
    }

    /// What was bought goes before what a car comes with, which goes with its paint. `usual` is the one without a bought one.
    pub fn of(car: CarKind, usual: Rgb, wear: Wear) -> Self {
        let own = match car {
            CarKind::Dogleg => Some((from_ref(&legends::accent(trim::paint(wear, usual), &dogleg::OWN)[1]), dogleg::LIGHT.half)),
            CarKind::ShotCaller => Some((&legends::caller::LIGHT.colors[..1], legends::caller::LIGHT.half)),
            _ => None,
        };
        let spec = car.spec();
        let bought = trim::underglow(wear).map(|colors| (colors, (spec.half_width, spec.half_length)));
        Self(bought.or(own), bass::rig(car, wear))
    }
}

/// The lamp of a glow.
#[derive(Component)]
struct Under;

/// Nobody sees it from further away, and the engine sorts lamps for every part of the picture.
const GLOWS: f32 = 160.0;

/// What it goes through in a light show: a flash of each, in this order. Never more than 1.5 in a second, as
/// some people can't stand that.
const FLASHES: f32 = 1.5;
const SHOW: [Rgb; 6] = [0xFFC23C, 0xFF5A3C, 0xFF3CA0, 0x9A5CFF, 0x2FB8FF, 0x3CFF9A];

/// How far every lamp reaches as far as the engine knows. It forgets one that the camera is out of reach of, now that
/// the picture is a single tile to sort them into. How far they really shine is up to `from_balls` in `living.wesl`.
pub const REACH: f32 = 2000.0;

/// Lights what is under and beside a car. Its shape is made by `from_below` in `living.wesl`: the engine tells the
/// shader only how large a lamp is, so that says which way the car looks and how large the car is.
fn glow(
    mut commands: Commands,
    (time, bass, shows): (Res<Time<Virtual>>, Res<Bass>, Res<Shows>),
    glows: Query<(Entity, &ChildOf, &Glow, &GlobalTransform, &InheritedVisibility, Option<&Children>, Option<&RenderLayers>)>,
    mut lamps: Query<(&mut PointLight, &mut Visibility), With<Under>>,
    eyes: Query<&GlobalTransform, With<Eye>>,
) {
    for (patch, car, it, place, shown, children, layers) in &glows {
        let old = children.and_then(|all| all.iter().find(|c| lamps.contains(*c)));
        // On a stage there is no such eye, and it is close.
        let far = if layers.is_some() { 0.0 } else { eyes.iter().map(|eye| eye.translation().distance(place.translation())).fold(f32::MAX, f32::min) };
        let on = it.0.filter(|_| far < GLOWS && shown.get());
        let Some(((colors, (w, l)), lamp)) = on.zip(old) else {
            match old {
                Some(old) if on.is_none() => _ = lamps.get_mut(old).map(|mut l| l.1.set_if_neq(Visibility::Hidden)),
                None if on.is_some() => {
                    let mut lamp = commands.spawn((Under, PointLight { intensity: 0.0, shadow_maps_enabled: false, ..default() }, ChildOf(patch)));
                    if let Some(layers) = layers {
                        lamp.insert(layers.clone());
                    }
                }
                _ => {}
            }
            continue;
        };
        let Ok((mut light, mut visible)) = lamps.get_mut(lamp) else { continue };
        visible.set_if_neq(Visibility::Inherited);
        // Those with more than one take turns.
        let show = shows.of(car.parent(), Trick::Glow);
        let color = match show {
            Some(t) => SHOW[(t * FLASHES) as usize % SHOW.len()],
            None => colors[(time.elapsed_secs() * FLASHES) as usize % colors.len()],
        };
        let ahead = place.forward();
        let yaw = (ahead.x.atan2(ahead.z) / PI).rem_euclid(1.0);
        let step = |v: f32, from: f32, by: f32, most: f32| ((v - from) / by).round().clamp(0.0, most);
        let code = (yaw * 4096.0).floor().min(4095.0) * 256.0 + step(l, 0.90, 0.16, 31.0) * 8.0 + step(w, 0.50, 0.10, 7.0);
        let share = place.scale().x.clamp(0.0, 1.0);
        light.color = Color::srgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8);
        // Roads are violet, and gold on that is brown unless there is more of it.
        let warm = 1.0 + 0.7 * (1.0 - (color & 0xFF) as f32 / 255.0);
        // With the music only if nothing else changes, or both together are too many flashes.
        let beats = show.is_none() && colors.len() == 1 && it.1.is_some_and(Rig::plays);
        light.intensity = 4.0 * PI * share * warm * if beats { 1.0 + 0.9 * bass.flare } else { 1.0 }
            // Bright when it changes, and then a little less.
            * show.map_or(1.0, |t| 2.4 - 1.2 * (t * FLASHES).fract());
        // How far it reaches also says how steep the car stands, and the shader leaves out what is high above that.
        // The code can't tell the front from the back, so this goes by the way that the code means.
        let (x, z) = (yaw * PI).sin_cos();
        let along = ahead.x * x + ahead.z * z;
        light.range = REACH + (ahead.y / along.abs().max(0.2) * along.signum()).clamp(-1.0, 1.0);
        light.radius = 3.0 + code / 1_048_576.0;
    }
}

/// Gives one to every new vehicle.
fn put(
    mut commands: Commands,
    look: Res<Look>,
    fresh: Query<(Entity, Option<&MeshMaterial3d<view::Ghost>>), Or<(Added<TrafficBody>, Added<PlayerCar>, Added<view::Car>)>>,
) {
    for (vehicle, ghost) in &fresh {
        let mut it = commands.spawn((Shade::default(), Glow::default(), Mesh3d::default(), Transform::default(), Visibility::Hidden, NotShadowCaster, ChildOf(vehicle)));
        match ghost {
            // Thins out with the car.
            Some(skin) => it.insert(skin.clone()),
            None => it.insert(MeshMaterial3d(look.ink.clone())),
        };
    }
}

type Vehicle = (&'static Transform, &'static Visibility, Option<&'static TrafficBody>, Option<&'static view::Car>, Option<&'static Of>);

fn lay(
    (game, session, look): (Res<Game>, Res<Session>, Res<Look>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: ResMut<Shades>,
    eye: Single<&Transform, (With<Eye>, Without<Shade>)>,
    vehicles: Query<Vehicle, Without<Shade>>,
    mut shades: Query<(&ChildOf, &mut Shade, &mut Mesh3d, &mut Transform, &mut Visibility, &mut Glow)>,
) {
    let w = &game.world;
    let wear = |vehicle: usize| vehicle.checked_sub(w.own(0) as usize).and_then(|slot| look.wears.get(slot)).map_or(Wear::default(), |on| on.of_car());
    for (on, mut shade, mut mesh, mut place, mut visible, mut glow) in &mut shades {
        let mut spot = || {
            let (vehicle, shown, traffic, remote, of) = vehicles.get(on.parent()).ok()?;
            if *shown == Visibility::Hidden || vehicle.scale.x < 0.02 || vehicle.translation.distance_squared(eye.translation) > FAR * FAR {
                return None;
            }
            // What somebody's own car is painted if they have bought none.
            let painted = |i: usize| w.traffic.vehicles.get(i).and_then(|v| if let Kind::Own(car) = v.kind { Some(rides::own_paint(car, v.color)) } else { None });
            // What it is, and about how far along the road.
            let (what, wear, usual, s) = if let Some(&TrafficBody(i)) = traffic {
                let v = w.traffic.vehicles.get(i)?;
                ((v.kind, v.color), wear(i), painted(i), w.shown(i)?.s)
            } else if let Some(car) = remote {
                let r = session.remotes.get(car.0)?;
                let taken = w.traffic.vehicles.get(r.ride as usize).filter(|_| rides::from_the_road(r.kind));
                (taken.map_or((Kind::Own(r.kind), 0), |v| (v.kind, v.color)), wear(r.ride as usize), painted(r.ride as usize), r.car.s)
            } else {
                let of = of?;
                ((of.0, of.1), of.2, painted(w.ride as usize), w.car.s)
            };
            let mut what = Model::of(what.0, what.1)?;
            if what.car.is_bike() {
                what.up = wheel_up(w, vehicle, s);
            }
            if shade.0 != Some(what) {
                shade.0 = Some(what);
                mesh.0 = made.0.entry(what).or_insert_with(|| meshes.add(make(what).build())).clone();
            }
            glow.set_if_neq(Glow::of(what.car, usual.unwrap_or(garage::paint(what.car)), wear));
            Some(stay(vehicle, spot(w, what, vehicle, s)?))
        };
        let spot = spot();
        visible.set_if_neq(if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(spot) = spot {
            *place = spot;
        }
    }
}

/// A place in the world as one on a vehicle, with the size that it has there.
fn stay(vehicle: &Transform, spot: Transform) -> Transform {
    let back = vehicle.rotation.inverse();
    Transform {
        translation: back * (spot.translation - vehicle.translation) / vehicle.scale.x,
        rotation: back * spot.rotation,
        scale: spot.scale,
    }
}

/// How much of it is left this high over the ground.
fn share(gap: f32) -> f32 {
    let t = ((gap.abs() - HIGH.0) / (HIGH.1 - HIGH.0)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Which wheel of a bike is off the ground, as in `Model`.
fn wheel_up(w: &World, bike: &Transform, s: f32) -> i8 {
    let gap = |ahead: f32| {
        let p = bike.translation + bike.rotation * Vec3::NEG_Z * ahead;
        let (x, s) = on_road(w.road, p, s);
        p.y - w.road.elevation(s) - w.road.floor(x, s)
    };
    // Enough to see the road under the tire.
    let rises = gap(0.7) - gap(-0.7);
    if w.road == Road::PuttPalace || rises.abs() < 0.08 { 0 } else if rises > 0.0 { -1 } else { 1 }
}

/// Wrecks that roll over have none. Bikes lean a lot before that.
fn upright(vehicle: &Transform) -> f32 {
    ((vehicle.up().y - 0.25) / 0.25).clamp(0.0, 1.0)
}

/// The same under a car on a stage.
#[derive(Component)]
pub struct OnStage;

/// Where that is on the car, which may be on its way down.
pub fn on_stage(car: &Transform) -> Transform {
    let left = share(car.translation.y) * upright(car);
    let ahead = car.forward();
    let yaw = (-ahead.x).atan2(-ahead.z);
    let spot = Transform::from_translation(car.translation.with_y(0.0)).with_rotation(Quat::from_rotation_y(yaw));
    stay(car, spot.with_scale(Vec3::new(left, 1.0, left).max(Vec3::splat(1e-3))))
}

/// Where it lies in the world, if anywhere. `s` is about where the vehicle is along the road.
fn spot(w: &World, what: Model, vehicle: &Transform, s: f32) -> Option<Transform> {
    let (road, half) = (w.road, what.half_length());
    let (x, s) = on_road(road, vehicle.translation, s);
    let forward = vehicle.rotation * Vec3::NEG_Z;
    let ahead = facing(road, s, 0.0).inverse() * forward;
    let yaw = ahead.x.atan2(-ahead.z);
    let up = vehicle.translation.y - road.elevation(s);
    let lies = |x: f32, y: f32, s: f32, tilt: Quat, left: f32, long: f32| {
        let left = left * upright(vehicle);
        (left > 0.01).then(|| Transform {
            translation: at(road, x, y, s),
            rotation: lying(road, s, yaw) * tilt,
            scale: Vec3::new(left, 1.0, left * long),
        })
    };
    if road == Road::PuttPalace {
        let (y, tilt) = palace::standing(what.car, x, s, yaw);
        return lies(x, y, s, tilt, share(up - y), 1.0);
    }
    let by_the_hole = w.traffic.hole && (s - sim::COURSE_LENGTH).abs() < sim::HOLE_HALF_SIZE + half;
    if !road.hilly() && !by_the_hole {
        return lies(x, 0.0, s, Quat::IDENTITY, share(up), 1.0);
    }
    // How high it is over what is under it, this far ahead of its middle.
    let (sin, cos) = yaw.sin_cos();
    let flat = forward.xz().length();
    let gap = |ahead: f32| {
        let (x, s) = (x + sin * ahead * flat, s + cos * ahead * flat);
        let hole = w.traffic.hole && sim::over_hole(x, s);
        (!hole).then(|| vehicle.translation.y + forward.y * ahead - road.elevation(s) - road.floor(x, s)).filter(|gap| *gap < HIGH.1)
    };
    let (from, to, least) = reach(half, gap)?;
    let middle = (from + to) / 2.0;
    let (x, s) = (x + sin * middle * flat, s + cos * middle * flat);
    let y = road.floor(x, s);
    let tilt = if road.hilly() { quarry::tilt(road, sim::Vec3 { x, y, s }, yaw, 0.0) } else { Quat::IDENTITY };
    lies(x, y, s, tilt, share(least), (to - from) / (2.0 * half))
}

/// The part of a vehicle that has ground under it, from tail to nose, and how high the lowest of it is.
fn reach(half: f32, gap: impl Fn(f32) -> Option<f32>) -> Option<(f32, f32, f32)> {
    const PIECES: usize = 8;
    let least = |a: f32, b: Option<f32>| b.map_or(a, |b| a.min(b.abs()));
    let ends = [-half, 0.0, half].map(&gap);
    if ends.iter().all(Option::is_some) {
        return Some((-half, half, ends.into_iter().fold(f32::MAX, least)));
    }
    let z = |i: usize| (i as f32 / PIECES as f32 * 2.0 - 1.0) * half;
    let gaps: [Option<f32>; PIECES + 1] = std::array::from_fn(|i| gap(z(i)));
    let close = |i: usize| gaps[i].map_or(f32::MAX, f32::abs);
    let best = (0..=PIECES).min_by(|a, b| close(*a).total_cmp(&close(*b))).filter(|i| gaps[*i].is_some())?;
    // Exactly to the edge, or it would jump from one piece to the next.
    let edge = |mut on: f32, mut off: f32| {
        for _ in 0..6 {
            let middle = (on + off) / 2.0;
            if gap(middle).is_some() { on = middle } else { off = middle }
        }
        on
    };
    let first = (0..best).rev().take_while(|i| gaps[*i].is_some()).last().unwrap_or(best);
    let last = (best + 1..=PIECES).take_while(|i| gaps[*i].is_some()).last().unwrap_or(best);
    let from = if first == 0 { -half } else { edge(z(first), z(first - 1)) };
    let to = if last == PIECES { half } else { edge(z(last), z(last + 1)) };
    Some((from, to, close(best)))
}
