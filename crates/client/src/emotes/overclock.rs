//! The Chip Shot's own move, for everybody to see: its fins come up out of the chip and drop back. What they do and when
//! is in `chip_shot::overclock`. Here they are taken out of the car as it is, with its paint and its dents, for as long
//! as the show lasts, the way `cars::boots` does it with a lid.

use std::collections::{HashMap, HashSet};

use bevy::{
    camera::visibility::RenderLayers,
    light::NotShadowCaster,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};

use super::cars::{Shows, Trick};
use crate::{
    Game,
    art::Shape,
    audio::{Play, hidden, shots},
    clips::Cast,
    doors::swing::Stand,
    epic::puffs::{Puff, Puffs},
    legends::chip_shot::overclock::{self as moves, PUFF},
    net::{Session, view},
    rides,
    scene::{Draw, Look, PlayerCar},
    settings::Settings,
    trim, wear,
};

/// What a car with its fins loose is made from.
#[derive(Clone, Copy, PartialEq)]
struct Order {
    stand: Stand,
    damage: sim::Damage,
    remote: bool,
}

struct Pieces<T> {
    rest: T,
    fins: [T; 5],
}

enum Work {
    Busy(Task<Pieces<Mesh>>),
    Done(Pieces<Handle<Mesh>>),
}

struct Loose {
    order: Order,
    rest: Entity,
    fins: [Entity; 5],
    heat: Entity,
}

#[derive(Resource, Default)]
pub struct Fins {
    works: Vec<(Order, Work)>,
    loose: HashMap<Entity, Loose>,
    /// How far each show was at the last look.
    before: HashMap<Entity, f32>,
    /// Whose show a crash has ended.
    over: HashSet<Entity>,
    heat: Option<Handle<Mesh>>,
}

impl Order {
    fn make(self) -> Pieces<Mesh> {
        let Stand { kind, color, wear, .. } = self.stand;
        let (car, paint) = (kind.car(), rides::own_paint(kind.car(), color));
        let whole = if self.remote { trim::loaded(car, paint, wear) } else { trim::body(car, paint, wear) };
        // The player's own has the frame of its windscreen apart already: see `rides::front_posts`.
        let whole = rides::front_posts(car, &whole).filter(|_| !self.remote).map_or(whole, |(_, rest)| rest);
        let (rest, fins) = moves::apart(&whole, trim::paint(wear, paint));
        let bend = |it: &Shape| if self.damage.is_whole() { it.clone() } else { wear::bent_like(&whole, it, kind.size(), &self.damage) };
        let mut body = bend(&rest);
        if !self.damage.is_whole() {
            wear::hang_all(&mut body, &whole, kind.size(), &self.damage);
        }
        Pieces { rest: body.build(), fins: fins.map(|fin| bend(&fin).build()) }
    }
}

type Host = (Entity, Option<&'static view::Car>, Option<&'static MeshMaterial3d<view::Ghost>>);

pub fn show(
    mut commands: Commands,
    (game, session, settings, look, shows): (Res<Game>, Res<Session>, Res<Settings>, Res<Look>, Res<Shows>),
    mut fins: ResMut<Fins>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut puffs: ResMut<Puffs>,
    mut play: MessageWriter<Play>,
    hosts: Query<Host, Or<(With<PlayerCar>, With<view::Car>)>>,
    mut places: Query<&mut Transform>,
) {
    let fins = &mut *fins;
    if fins.loose.is_empty() && fins.before.is_empty() && !hosts.iter().any(|h| shows.of(h.0, Trick::Overclock).is_some()) {
        return;
    }
    let w = &game.world;
    for (_, work) in &mut fins.works {
        if let Work::Busy(task) = work && let Some(it) = block_on(poll_once(task)) {
            *work = Work::Done(Pieces { rest: meshes.add(it.rest), fins: it.fins.map(|fin| meshes.add(fin)) });
        }
    }
    for (host, other, ghost) in &hosts {
        let remote = other.and_then(|car| session.remotes.get(car.0));
        let (ride, damage) = remote.map_or((w.ride, w.car.damage), |r| (r.ride, r.damage));
        let shown = shows.of(host, Trick::Overclock);
        // A crash ends it, and it doesn't begin again in the middle.
        if shown.is_some() && remote.map_or(w.crashed > 0.0 || w.life != sim::Life::Alive, |r| r.crashed) {
            fins.over.insert(host);
        } else if shown.is_none() {
            fins.over.remove(&host);
        }
        let want = shown.filter(|_| !fins.over.contains(&host)).and_then(|t| {
            let stand = Stand::of(w, &look, ride).filter(|s| s.club.is_none() && s.kind.car() == sim::CarKind::ChipShot)?;
            Some((t, Order { stand, damage, remote: other.is_some() }))
        });
        let Some((t, order)) = want else {
            if let Some(it) = fins.loose.remove(&host) {
                put_back(&mut commands, host, it);
            }
            fins.before.remove(&host);
            continue;
        };
        let since = fins.before.insert(host, t).unwrap_or(0.0);
        let now = |at: f32| (since..t).contains(&at);
        let away = remote.map_or(0.0, |r| (r.car.s - w.car.s).abs());
        let side = remote.map_or(0.0, |r| (r.car.x - w.car.x) / (3.0 + away * 0.3));
        if !remote.is_some_and(|r| hidden(&game) == Some(r.id)) {
            let mut say = |shot: shots::Shot| _ = play.write(Play(shot.placed(side, 1.0 / (1.0 + away / 30.0))));
            for fin in 0..5 {
                if now(moves::starts(fin)) {
                    say(shots::fin_up(fin));
                }
                if now(moves::lands(fin)) {
                    say(shots::fin_down());
                }
            }
            if now(PUFF) {
                say(shots::hiss());
            }
        }
        if now(PUFF) && let Ok(car) = places.get(host) {
            let many = (settings.effects.strength() * 2.0).ceil() as usize;
            // It leaves upwards, and the wind takes it: at first it is as fast as the car.
            let fast = remote.map_or(w.car.speed, |r| r.car_speed);
            for vent in moves::vents().into_iter().cycle().take(4 * many) {
                let (way, turn) = (puffs.any_way(), puffs.chance() * std::f32::consts::PI);
                puffs.throw(Puff {
                    at: car.transform_point(vent) + way * 0.12,
                    speed: car.rotation * Vec3::new(0.0, 2.2, -fast * 0.9) + way * 0.5,
                    rise: 1.0,
                    drag: 2.4,
                    span: 0.8,
                    size: (0.13, 0.5),
                    color: 0xFFF2CC,
                    solid: 0.6,
                    turn,
                    ..default()
                });
            }
        }
        if fins.loose.get(&host).is_none_or(|it| it.order != order) {
            match fins.works.iter().find(|(of, _)| *of == order) {
                None => {
                    // There is one such car in a round, or a few.
                    if fins.works.len() >= 6 {
                        fins.works.remove(0);
                    }
                    let task = AsyncComputeTaskPool::get().spawn(async move { order.make() });
                    fins.works.push((order, Work::Busy(task)));
                }
                Some((_, Work::Busy(_))) => {}
                Some((_, Work::Done(it))) => {
                    let mut spawn = |mesh: &Handle<Mesh>| {
                        let mut part = commands.spawn((Mesh3d(mesh.clone()), Transform::default(), ChildOf(host)));
                        match ghost {
                            Some(skin) => part.insert(skin.clone()),
                            None => part.insert(MeshMaterial3d(look.ink.clone())),
                        };
                        part.id()
                    };
                    let heat = fins.heat.get_or_insert_with(|| meshes.add(moves::heat().build())).clone();
                    let loose = Loose { order, rest: spawn(&it.rest), fins: std::array::from_fn(|i| spawn(&it.fins[i])), heat: spawn(&heat) };
                    commands.entity(loose.heat).insert((NotShadowCaster, Transform::from_scale(Vec3::ZERO)));
                    if let Some(old) = fins.loose.insert(host, loose) {
                        put_back(&mut commands, host, old);
                    }
                    // Not drawn itself, but what is on it still is.
                    commands.entity(host).insert(RenderLayers::none());
                }
            }
        }
        if let Some(loose) = fins.loose.get(&host) {
            for (i, fin) in loose.fins.iter().enumerate() {
                if let Ok(mut place) = places.get_mut(*fin) {
                    place.translation.y = moves::lift(i, t);
                }
            }
            if let Ok(mut place) = places.get_mut(loose.heat) {
                *place = moves::warm(moves::warmth(t));
            }
        }
    }
}

fn put_back(commands: &mut Commands, host: Entity, it: Loose) {
    for part in it.fins.into_iter().chain([it.rest, it.heat]) {
        commands.entity(part).try_despawn();
    }
    if let Ok(mut host) = commands.get_entity(host) {
        host.try_remove::<RenderLayers>();
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Fins>().add_systems(Update, show.after(Draw).before(crate::epic::puffs::Drawn).in_set(Cast));
}
