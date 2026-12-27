//! What some cars can show off with, for everybody to see: a hop on the hydraulics, all colors under the
//! car, the boot thrown open, and fins that come up out of a chip. Whoever drives one finds it on the wheel of emotes.

use std::collections::HashMap;

use bevy::{
    camera::visibility::RenderLayers,
    light::NotShadowCaster,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use protocol::Emote;
use sim::CarKind;

use super::{Choice, Emotes, PLACES, USUAL};
use crate::{
    Game,
    art::{Rgb, Shape},
    audio::{Play, hidden, shots, shows::splash},
    clips::Cast,
    doors::{self, swing::Stand},
    epic::puffs::{Puff, Puffs},
    legends::{caller, chip_shot, tricks},
    net::{Session, view},
    rides,
    scene::{Draw, Look, PAINT, PlayerCar},
    settings::Settings,
    shop::Wear,
    speakers::{self, Sound},
    trim, wear,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Trick {
    Hop,
    Glow,
    Trunk,
    Flames,
    Chute,
    Picnic,
    Surf,
    /// The horns from the shop, to talk through.
    Speaker,
    /// The fins of the Chip Shot: see `overclock`.
    Overclock,
}

impl Trick {
    /// As they are numbered in `Emote::Car`.
    pub const ALL: [Trick; 9] =
        [Trick::Hop, Trick::Glow, Trick::Trunk, Trick::Flames, Trick::Chute, Trick::Picnic, Trick::Surf, Trick::Speaker, Trick::Overclock];

    pub fn of(emote: Emote) -> Option<Self> {
        if let Emote::Car(i) = emote { Self::ALL.get(usize::from(i)).copied() } else { None }
    }

    pub fn name(self) -> &'static str {
        match self {
            Trick::Hop => "Hydraulic hop",
            Trick::Glow => "Light show",
            Trick::Trunk => "Pop the trunk",
            Trick::Flames => "Spit fire",
            Trick::Chute => "Parachute",
            Trick::Picnic => "Picnic!",
            Trick::Surf => "Surf's up",
            Trick::Speaker => "Loudspeaker",
            Trick::Overclock => "Overclock",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Trick::Hop => "car:hop",
            Trick::Glow => "car:glow",
            Trick::Trunk => "car:trunk",
            Trick::Flames => "car:flames",
            Trick::Chute => "car:chute",
            Trick::Picnic => "car:picnic",
            Trick::Surf => "car:surf",
            Trick::Speaker => "car:speaker",
            Trick::Overclock => "car:overclock",
        }
    }

    /// In seconds.
    pub fn length(self) -> f32 {
        match self {
            Trick::Hop => 2.0 * tricks::ROUND,
            Trick::Glow => 7.0,
            Trick::Trunk => 5.2,
            Trick::Flames => 4.2,
            Trick::Chute => 4.0,
            Trick::Picnic => 4.6,
            Trick::Surf => 5.4,
            Trick::Speaker => protocol::LOUD_LASTS as f32,
            Trick::Overclock => chip_shot::overclock::LENGTH,
        }
    }

    /// Whether this car can do it. A light under it is needed for a show, wherever that came from.
    fn fits(self, kind: CarKind, wear: Wear) -> bool {
        match self {
            Trick::Hop => tricks::hops(kind),
            Trick::Glow => crate::shade::Glow::of(kind, crate::garage::paint(kind), wear).is_lit(),
            Trick::Trunk => doors::has_boot(kind),
            Trick::Flames => kind == CarKind::Dogleg,
            Trick::Chute => kind == CarKind::Albatross,
            Trick::Picnic => kind == CarKind::Bogetta,
            Trick::Surf => kind == CarKind::Woodie,
            Trick::Speaker => wear.sound() == Some(Sound::Horns),
            Trick::Overclock => kind == CarKind::ChipShot,
        }
    }
}

/// What is on the wheel right now: on foot always what the player put there, but what a car can do takes the last places.
pub fn places(settings: &Settings, game: &Game) -> [Choice; PLACES] {
    let mut all = settings.emotes;
    for (place, usual) in all.iter_mut().zip(USUAL) {
        if matches!(place, Choice::Car(_)) {
            *place = usual;
        }
    }
    let w = &game.world;
    if w.foot.is_none() && w.life == sim::Life::Alive {
        let wear = if w.ride == w.own(w.me as usize) { settings.outfit_in(w.car.kind).wear } else { Wear::default() };
        let can: Vec<Trick> = Trick::ALL.iter().copied().filter(|t| t.fits(w.car.kind, wear)).collect();
        for (place, trick) in all[PLACES - can.len()..].iter_mut().zip(can) {
            *place = Choice::Car(trick);
        }
    }
    all
}

/// Every vehicle that shows something at the moment, and for how long it has.
#[derive(Resource, Default)]
pub struct Shows(HashMap<Entity, (Trick, f32)>);

impl Shows {
    pub fn of(&self, car: Entity, trick: Trick) -> Option<f32> {
        self.0.get(&car).filter(|s| s.0 == trick).map(|s| s.1)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Shows>()
        .init_resource::<Boots>()
        .add_systems(Update, watch.after(super::run).before(Draw).in_set(Cast))
        .add_systems(Update, (hop.after(view::Remotes), boots, props).after(Draw).in_set(Cast));
}

pub fn watch(game: Res<Game>, session: Res<Session>, emotes: Res<Emotes>, cars: Query<(Entity, Option<&view::Car>), Or<(With<PlayerCar>, With<view::Car>)>>, mut shows: ResMut<Shows>) {
    if emotes.me.is_none() && emotes.others.is_empty() && shows.0.is_empty() {
        return;
    }
    shows.0.clear();
    for (entity, other) in &cars {
        let shown = match other {
            None => emotes.me.as_ref().filter(|_| game.world.foot.is_none()),
            Some(car) => session.remotes.get(car.0).filter(|r| r.foot.is_none()).and_then(|r| emotes.other(r.id)),
        };
        if let Some((trick, shown)) = shown.and_then(|s| Some((s.trick()?, s))) {
            shows.0.insert(entity, (trick, shown.time()));
        }
    }
}

// -------------------------------------------------------------------- Hopping

/// Those of the others. The player's own is in `legends::tricks`. Their wheels stay on the road.
fn hop(shows: Res<Shows>, mut cars: Query<(Entity, &mut Transform, &Children), With<view::Car>>, mut wheels: Query<&mut Transform, (With<view::Wheel>, Without<view::Car>)>) {
    if shows.0.is_empty() {
        return;
    }
    for (entity, mut place, parts) in &mut cars {
        let up = match shows.0.get(&entity) {
            Some((Trick::Hop, t)) => tricks::hop(*t, 1.0),
            Some((Trick::Surf, t)) => swell(*t),
            _ => continue,
        };
        *place = *place * up;
        let down = Transform::from_isometry(up.to_isometry().inverse());
        for part in parts {
            if let Ok(mut wheel) = wheels.get_mut(*part) {
                *wheel = down * *wheel;
            }
        }
    }
}

// ---------------------------------------------------------------------- Props

/// When the exhausts bang, and from when to when there is fire. It burns on between bangs that follow quickly, as some
/// people can't stand more than 1.5 flashes a second.
const BANGS: [f32; 7] = [0.20, 0.55, 0.90, 1.70, 2.05, 2.40, 3.10];
const FIRES: [(f32, f32); 3] = [(0.20, 1.00), (1.70, 2.50), (3.10, 3.80)];

pub fn spits(t: f32) -> bool {
    FIRES.iter().any(|(from, to)| (*from..*to).contains(&t))
}

/// Comes and goes over a time like this, 0..1.
fn swells(t: f32, long: f32, edge: f32) -> f32 {
    let x = (t.min(long - t) / edge).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A car that rides a wave, with its wheels where they are.
pub fn swell(t: f32) -> Transform {
    let much = swells(t, Trick::Surf.length(), 0.6);
    let turn = Quat::from_rotation_z(0.085 * (t * 3.0).sin() * much) * Quat::from_rotation_x(0.05 * (t * 3.0 + 1.3).sin() * much);
    Transform::from_xyz(0.0, (0.09 + 0.05 * (t * 3.0 + 0.6).sin()) * much, 0.0).with_rotation(turn)
}

/// When the cork leaves, and when what else is in the basket flies.
const CORK: f32 = 0.7;
const LUNCH: [f32; 3] = [1.15, 1.55, 1.95];
/// Where the basket is open, on the car.
const BASKET: Vec3 = Vec3::new(0.0, 1.06, 1.10);

fn shapes(trick: Trick) -> Vec<Shape> {
    let v = Vec3::new;
    match trick {
        Trick::Chute => vec![tricks::chute()],
        Trick::Picnic => {
            // The cloth streams back from the basket, in folds.
            const CHECKS: (usize, usize) = (10, 7);
            let at = |i: usize, j: usize| {
                let (z, x) = (i as f32 / CHECKS.0 as f32, j as f32 / CHECKS.1 as f32 - 0.5);
                v(x * (0.55 + 0.45 * z), (z * 9.0 + x * 1.5).sin() * 0.07 * z, z * 1.35)
            };
            let mut cloth = Shape::new();
            for i in 0..CHECKS.0 {
                for j in 0..CHECKS.1 {
                    let color = if (i + j) % 2 == 0 { 0xD8433A } else { PAINT };
                    let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
                    cloth.quad(a, d, c, b, color).quad(a, b, c, d, color);
                }
            }
            let mut cork = Shape::new();
            cork.column(Vec3::ZERO, 0.10, (0.032, 0.038), 7, 0xC98B4A);
            let mut bread = Shape::new();
            bread.blob(Vec3::ZERO, v(0.055, 0.05, 0.33), 0.0, 0, 0xD9974A);
            let mut cheese = Shape::new();
            cheese.column(Vec3::ZERO, 0.09, (0.13, 0.13), 12, 0xF5B82E);
            let mut melon = Shape::new();
            melon.blob(Vec3::ZERO, Vec3::splat(0.115), 0.0, 0, 0x4E9A4A);
            vec![cloth, cork, bread, cheese, melon]
        }
        Trick::Surf => {
            // A wave behind the car that is about to break over it: up its back, over the top, and down its hollow face.
            const PROFILE: [(f32, f32); 12] = [
                (1.40, 0.0), (1.12, 0.07), (0.74, 0.20), (0.42, 0.48), (0.14, 0.72), (-0.16, 0.82), (-0.40, 0.74), (-0.52, 0.54),
                (-0.26, 0.62), (0.0, 0.40), (-0.10, 0.12), (-0.60, 0.0),
            ];
            const COLORS: [Rgb; 11] = [PAINT, 0x1F7F96, 0x2797AB, 0x35B3BF, PAINT, PAINT, PAINT, 0x1F7F96, 0x2797AB, 0x35B3BF, PAINT];
            const LONG: usize = 18;
            let mut wave = Shape::new();
            let at = |k: usize, i: usize| {
                let x = i as f32 / LONG as f32 * 2.0 - 1.0;
                let high = 1.0 - x.abs().powi(3);
                // The foam hangs down in tongues, and the ends stay behind.
                let tongue = match k {
                    4 | 7 => [0.17, 0.0, 0.10, 0.02, 0.22, 0.03][i % 6],
                    1 => [0.0, -0.09, -0.02, -0.12][i % 4],
                    _ => 0.0,
                };
                let (z, y) = PROFILE[k];
                v(x * 2.3, (y - tongue).max(0.0) * 1.45 * high, z * (0.35 + 0.65 * high) + 0.7 * x * x)
            };
            for i in 0..LONG {
                for (k, color) in COLORS.into_iter().enumerate() {
                    let (a, b, c, d) = (at(k, i), at(k, i + 1), at(k + 1, i + 1), at(k + 1, i));
                    wave.quad(a, b, c, d, color).quad(a, d, c, b, color);
                }
            }
            vec![wave]
        }
        Trick::Speaker => vec![speakers::lamp()],
        _ => Vec::new(),
    }
}

/// Where one of them is on the car.
fn place(trick: Trick, which: usize, t: f32, car: CarKind) -> Transform {
    let hidden = Transform::from_scale(Vec3::ZERO);
    match (trick, which) {
        (Trick::Speaker, _) => {
            let (at, size) = speakers::on_top(car);
            Transform::from_translation(at).with_scale(Vec3::splat(size))
        }
        (Trick::Chute, _) => {
            let open = swells(t, Trick::Chute.length(), 0.35);
            if open > 0.0 { tricks::billow(open, t) } else { hidden }
        }
        (Trick::Picnic, 0) => {
            let out = swells(t, Trick::Picnic.length(), 0.35);
            let waves = Quat::from_rotation_x(-0.42 + 0.16 * (t * 7.0).sin()) * Quat::from_rotation_y(0.14 * (t * 5.3).sin());
            Transform::from_translation(BASKET).with_rotation(waves).with_scale(Vec3::new(0.4 + 0.6 * out, out, out).max(Vec3::splat(0.001)))
        }
        (Trick::Picnic, i) => {
            let (from, speed) = if i == 1 { (CORK, Vec3::new(0.8, 7.5, 1.6)) } else { (LUNCH[i - 2], Vec3::new([-0.25, 0.3, 0.05][i - 2], 5.6, 0.0)) };
            let t = t - from;
            let at = BASKET + speed * t - Vec3::Y * 4.9 * t * t;
            // Lunch lands where it came from. Nobody ever finds the cork.
            let there = t > 0.0 && if i == 1 { t < 1.4 } else { at.y > BASKET.y - 0.05 };
            if there { Transform::from_translation(at).with_rotation(Quat::from_rotation_x(t * 7.0) * Quat::from_rotation_z(t * 3.0)) } else { hidden }
        }
        (Trick::Surf, _) => {
            let high = swells(t, Trick::Surf.length(), 0.6).max(0.001);
            // It comes up from behind, and nearly has the car a few times.
            let near = 0.16 * (t * 3.0).sin() + 1.6 * (1.0 - high);
            Transform::from_xyz(0.0, 0.0, 3.05 + near).with_scale(Vec3::new(0.6 + 0.4 * high, high * (1.0 + 0.10 * (t * 3.0 + 0.6).sin()), 1.0))
        }
        _ => hidden,
    }
}

/// A piece that a trick puts on a car.
#[derive(Component)]
struct Prop;

/// Everything that flies about, and what it sounds like.
fn props(
    mut commands: Commands,
    (game, session, look, shows): (Res<Game>, Res<Session>, Res<Look>, Res<Shows>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut puffs: ResMut<Puffs>,
    mut play: MessageWriter<Play>,
    hosts: Query<(&Transform, Option<&view::Car>, Option<&MeshMaterial3d<view::Ghost>>), Without<Prop>>,
    mut parts: Query<&mut Transform, With<Prop>>,
    mut made: Local<HashMap<u8, Vec<Handle<Mesh>>>>,
    mut out: Local<HashMap<Entity, (Trick, f32, Vec<Entity>)>>,
) {
    out.retain(|host, (trick, _, all)| {
        let stays = shows.of(*host, *trick).is_some();
        if !stays {
            all.iter().for_each(|part| commands.entity(*part).try_despawn());
        }
        stays
    });
    for (&host, &(trick, t)) in &shows.0 {
        let Ok((car, other, ghost)) = hosts.get(host) else { continue };
        let (_, before, all) = out.entry(host).or_insert_with(|| {
            let shapes = made.entry(trick as u8).or_insert_with(|| shapes(trick).iter().map(|m| meshes.add(m.build())).collect());
            let all = shapes.iter().map(|mesh| {
                let mut part = commands.spawn((Prop, Mesh3d(mesh.clone()), Transform::from_scale(Vec3::ZERO), NotShadowCaster, ChildOf(host)));
                match ghost {
                    Some(skin) => part.insert(skin.clone()),
                    None => part.insert(MeshMaterial3d(look.ink.clone())),
                };
                part.id()
            });
            (trick, 0.0, all.collect())
        });
        let remote = other.and_then(|c| session.remotes.get(c.0));
        let secret = remote.is_some_and(|r| hidden(&game) == Some(r.id));
        let kind = remote.map_or(game.world.car.kind, |r| r.kind);
        for (i, part) in all.iter().enumerate() {
            if let Ok(mut at) = parts.get_mut(*part) {
                *at = place(trick, i, t, kind);
            }
        }
        let since = std::mem::replace(before, t);
        let now = |at: f32| (since..t).contains(&at);
        let (away, aside) = remote.map_or((0.0, 0.0), |r| ((r.car.s - game.world.car.s).abs(), r.car.x - game.world.car.x));
        let mut say = |shot: shots::Shot| if !secret { play.write(Play(shot.placed(aside / (3.0 + away * 0.3), 1.0 / (1.0 + away / 30.0)))); };
        let mut spray = |at: Vec3, speed: Vec3, size: f32, color: Rgb| {
            let (way, turn) = (puffs.any_way(), puffs.chance() * std::f32::consts::PI);
            puffs.throw(Puff {
                at: car.transform_point(at) + way * size * 0.5,
                speed: car.rotation * speed + way * 0.6,
                rise: -5.0,
                drag: 1.0,
                span: 0.7,
                size: (size * 0.5, size * 1.4),
                color,
                solid: 0.8,
                turn,
                ..default()
            });
        };
        match trick {
            Trick::Flames if BANGS.iter().any(|at| now(*at)) => say(shots::backfire()),
            Trick::Speaker if now(0.02) => say(shots::squeal()),
            Trick::Chute if now(0.02) => say(shots::flap()),
            Trick::Picnic if now(CORK) => {
                say(shots::pop());
                say(shots::hiss());
                for _ in 0..7 {
                    spray(BASKET + Vec3::Y * 0.1, Vec3::new(0.2, 4.2, 0.6), 0.12, PAINT);
                }
            }
            Trick::Surf => {
                let long = trick.length() / 2.0;
                if now(0.02) || now(long) {
                    say(splash());
                }
                let share = (t % long) / long;
                if (0.15..0.85).contains(&share) && (t * 24.0).floor() != (since * 24.0).floor() {
                    for side in [-1.0, 1.0] {
                        spray(Vec3::new(side * 1.2, 1.05, 2.7), Vec3::new(side * 0.8, 1.8, -1.0), 0.13, PAINT);
                    }
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------- Boots

/// What a car with its boot open is made from.
#[derive(Clone, Copy, PartialEq)]
struct Order {
    stand: Stand,
    damage: sim::Damage,
    remote: bool,
    /// What the sign in the lid says.
    words: usize,
}

struct Pieces<T> {
    rest: T,
    lid: T,
    inside: T,
    hinge: Vec3,
}

enum Work {
    Busy(Task<Pieces<Mesh>>),
    Done(Pieces<Handle<Mesh>>),
}

struct Open {
    order: Order,
    lid: Entity,
    others: [Entity; 2],
    hinge: Vec3,
}

#[derive(Resource, Default)]
struct Boots {
    works: Vec<(Order, Work)>,
    open: HashMap<Entity, Open>,
    /// How far each one was open in the last picture.
    before: HashMap<Entity, (f32, usize)>,
}

/// Thrown open, so it swings a little, and it falls shut by itself.
fn share(t: f32) -> f32 {
    let end = Trick::Trunk.length();
    let up = (t / 0.32).min(1.0);
    let swings = if t > 0.32 { (-(t - 0.32) * 5.0).exp() * ((t - 0.32) * 14.0).sin() * 0.12 } else { 0.0 };
    let shut = ((t - (end - 0.45)) / 0.40).clamp(0.0, 1.0);
    ((up * (2.0 - up) + swings) * (1.0 - shut * shut)).max(0.0)
}

impl Order {
    fn make(self) -> Option<Pieces<Mesh>> {
        let Stand { kind, color, wear, .. } = self.stand;
        let (car, paint) = (kind.car(), rides::own_paint(kind.car(), color));
        let whole = if self.remote { trim::loaded(car, paint, wear) } else { trim::body(car, paint, wear) };
        let mut bent = whole.clone();
        if !self.damage.is_whole() {
            bent = wear::bent(&whole, kind.size(), &self.damage, false);
            wear::hang_all(&mut bent, &whole, kind.size(), &self.damage);
        }
        let mut it = doors::boot(&bent, car)?;
        caller::sign(&mut it.lid, it.lip, self.words);
        Some(Pieces { rest: it.rest.build(), lid: it.lid.build(), inside: it.bay.build(), hinge: it.hinge })
    }
}

type Host = (Entity, Option<&'static view::Car>, Option<&'static MeshMaterial3d<view::Ghost>>);

fn boots(
    mut commands: Commands,
    (game, session, look, shows): (Res<Game>, Res<Session>, Res<Look>, Res<Shows>),
    mut boots: ResMut<Boots>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut play: MessageWriter<Play>,
    hosts: Query<Host, Or<(With<PlayerCar>, With<view::Car>)>>,
    mut places: Query<&mut Transform>,
) {
    let boots = &mut *boots;
    if shows.0.is_empty() && boots.open.is_empty() {
        return;
    }
    let w = &game.world;
    for (_, work) in &mut boots.works {
        if let Work::Busy(task) = work && let Some(it) = block_on(poll_once(task)) {
            let mut add = |mesh| meshes.add(mesh);
            *work = Work::Done(Pieces { rest: add(it.rest), lid: add(it.lid), inside: add(it.inside), hinge: it.hinge });
        }
    }
    for (host, other, ghost) in &hosts {
        let remote = other.and_then(|car| session.remotes.get(car.0));
        let (ride, damage) = remote.map_or((w.ride, w.car.damage), |r| (r.ride, r.damage));
        let want = shows.of(host, Trick::Trunk).and_then(|t| {
            let stand = Stand::of(w, &look, ride).filter(|s| s.club.is_none() && doors::has_boot(s.kind.car()))?;
            // Another one every now and then, and the same one for everybody.
            let words = boots.before.get(&host).map_or(w.road.index() as usize + w.tick as usize / (240 * 20), |b| b.1);
            Some((t, Order { stand, damage, remote: other.is_some(), words }))
        });
        let Some((t, order)) = want else {
            if let Some(it) = boots.open.remove(&host) {
                shut(&mut commands, host, it);
            }
            boots.before.remove(&host);
            continue;
        };
        let now = share(t);
        let before = boots.before.insert(host, (now, order.words)).map_or(0.0, |b| b.0);
        let away = remote.map_or(0.0, |r| (r.car.s - w.car.s).abs());
        let side = remote.map_or(0.0, |r| (r.car.x - w.car.x) / (3.0 + away * 0.3));
        let secret = remote.is_some_and(|r| hidden(&game) == Some(r.id));
        if !secret && (before <= 0.0 && now > 0.0 || before > 0.0 && now <= 0.0 && t > 1.0) {
            play.write(Play(shots::car_door(now <= 0.0, order.stand.kind.mass()).placed(side, 1.0 / (1.0 + away / 30.0))));
        }
        if boots.open.get(&host).is_none_or(|it| it.order != order) {
            let made = boots.works.iter().find(|(of, _)| *of == order);
            match made {
                None => {
                    // Only a few cars can do this, so a few are enough.
                    if boots.works.len() >= 6 {
                        boots.works.remove(0);
                    }
                    let task = AsyncComputeTaskPool::get().spawn(async move { order.make().expect("has one") });
                    boots.works.push((order, Work::Busy(task)));
                }
                Some((_, Work::Busy(_))) => {}
                Some((_, Work::Done(it))) => {
                    let mut spawn = |mesh: &Handle<Mesh>, place: Transform| {
                        let mut part = commands.spawn((Mesh3d(mesh.clone()), place, ChildOf(host)));
                        match ghost {
                            Some(skin) => part.insert(skin.clone()),
                            None => part.insert(MeshMaterial3d(look.ink.clone())),
                        };
                        part.id()
                    };
                    let place = Transform::from_translation(it.hinge);
                    let open = Open { order, lid: spawn(&it.lid, place), others: [spawn(&it.rest, default()), spawn(&it.inside, default())], hinge: it.hinge };
                    if let Some(old) = boots.open.insert(host, open) {
                        shut(&mut commands, host, old);
                    }
                    // Not drawn itself, but what is on it still is.
                    commands.entity(host).insert(RenderLayers::none());
                }
            }
        }
        if let Some(open) = boots.open.get(&host) && let Ok(mut lid) = places.get_mut(open.lid) {
            *lid = doors::boot_lid(open.hinge, now);
        }
    }
}

fn shut(commands: &mut Commands, host: Entity, it: Open) {
    for part in it.others.into_iter().chain([it.lid]) {
        commands.entity(part).try_despawn();
    }
    if let Ok(mut host) = commands.get_entity(host) {
        host.try_remove::<RenderLayers>();
    }
}
