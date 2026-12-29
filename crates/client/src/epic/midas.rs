//! What the Midas car nearly touches is gold for a few seconds. Only a look: how much of a
//! vehicle has turned goes to `ink.wesl` as the tag of its mesh, 0 to 64.

use bevy::{mesh::MeshTag, prelude::*};
use std::collections::HashMap;

use super::{
    crowd::Crowd,
    puffs::{Kind, Puff, Puffs},
};
use crate::{
    film::Aside,
    Game,
    audio::{Play, shows as sounds},
    scene::{Look, TrafficBody},
    settings::{Screen, Settings},
};

/// Seconds that it stays.
const LASTS: f32 = 4.5;
const FULL: f32 = 64.0;

/// Somewhere on the outside of something this large, where it catches the light.
fn outside(puffs: &mut Puffs, wide: f32, high: f32, long: f32) -> Vec3 {
    let (way, top) = (puffs.any_way(), puffs.chance() > 0.0);
    let z = way.z * long * 0.94;
    if top {
        // The roof is in the middle, and the nose and the tail are lower. So is all of a bike: above it there is only its rider.
        Vec3::new(way.x * wide * 0.75, high * if way.z.abs() < 0.4 && wide > 0.6 { 1.02 } else { 0.70 }, z)
    } else {
        Vec3::new(wide.copysign(way.x) * 1.04, high * (0.46 + 0.20 * way.y), z)
    }
}

/// One gleam: most are small, and now and then there is a large one.
fn gleam(puffs: &mut Puffs, at: Vec3, speed: Vec3) {
    let (much, turn) = (puffs.chance().abs().powi(3), puffs.chance() * 0.35);
    puffs.throw(Puff {
        kind: Kind::Gleam,
        at,
        speed,
        span: 0.34 + 0.30 * much,
        size: (0.0, 0.20 + 0.40 * much),
        color: 0xE58A12,
        solid: 1.0,
        turn,
        ..default()
    });
}

#[derive(Default)]
pub struct Touched {
    since: f32,
    shown: u32,
}

pub fn touch(
    mut commands: Commands,
    (time, screen): (Res<Time<Real>>, Res<State<Screen>>),
    (game, settings, look, crowd): (Res<Game>, Res<Settings>, Res<Look>, Res<Crowd>),
    mut puffs: ResMut<Puffs>,
    mut play: MessageWriter<Play>,
    mut bodies: Query<(Entity, &TrafficBody, &Transform, &Visibility, Option<&mut MeshTag>)>,
    mut gold: Local<HashMap<u32, Touched>>,
    (mut last, mut aside): (Local<f32>, Local<(Aside<HashMap<u32, Touched>>, Aside<f32>)>),
) {
    let clip = game.film.clip();
    aside.1.turn(clip, &mut last);
    if aside.0.turn(clip, &mut gold) {
        // Nobody has touched them in the other world. Those who were have it again below.
        bodies.iter_mut().filter_map(|b| b.4).for_each(|mut tag| *tag = MeshTag::new(0));
    }
    let w = &game.world;
    if w.time < *last {
        gold.values_mut().for_each(|g| g.since = LASTS * 9.0);
    }
    *last = w.time;
    let calm = settings.effects.strength();
    let dt = time.delta_secs().min(0.05) * game.pace();
    let first = w.own(0);
    for one in &crowd.0 {
        // The car has it, whoever is in it.
        let Some(slot) = one.ride.checked_sub(first) else { continue };
        if !look.wears.get(slot as usize).is_some_and(|wear| wear.has("paint_midas")) || !one.seen {
            continue;
        }
        let spec = one.kind.spec();
        if puffs.chance() * 0.5 + 0.5 < dt * 6.0 * calm {
            let at = outside(&mut puffs, spec.half_width, spec.height, spec.half_length);
            gleam(&mut puffs, one.car * at, one.moving());
        }
        // Dust of gold comes off the tail while it moves, but never as far back as the camera.
        if one.speed > 6.0 && puffs.chance() * 0.5 + 0.5 < dt * 14.0 * calm {
            let (way, turn) = (puffs.any_way(), puffs.chance());
            let at = Vec3::new(way.x * spec.half_width, spec.height * (0.45 + 0.25 * way.y), spec.half_length);
            puffs.throw(Puff {
                kind: Kind::Spark,
                at: one.car * at,
                speed: one.moving() * (1.0 - 3.0 / one.speed.max(15.0)) + way * 0.7 + Vec3::Y * 0.5,
                rise: -1.6,
                drag: 0.0,
                span: 0.75,
                size: (0.030, 0.0),
                color: 0xF2A81D,
                solid: 1.0,
                turn,
                ..default()
            });
        }
        // The same as a near miss in the rules.
        if one.speed < 25.0 {
            continue;
        }
        for n in 0..first {
            let close = w.vehicle(n as usize).is_some_and(|b| {
                (b.s - one.s).abs() < 3.5 && (b.x - one.x).abs() < spec.half_width + b.half_width + 0.8
            });
            if !close {
                continue;
            }
            let it = gold.entry(n).or_insert(Touched { since: LASTS * 9.0, shown: 0 });
            if it.since > 0.6 && one.other.is_none() && *screen.get() == Screen::Playing {
                play.write(Play(sounds::midas()));
            }
            // What is gold already stays it for longer.
            it.since = if it.since < LASTS { it.since.min(0.3) } else { 0.0 };
        }
    }
    if gold.is_empty() {
        return;
    }
    for (entity, body, place, visible, tag) in &mut bodies {
        let Some(it) = gold.get_mut(&(body.0 as u32)) else { continue };
        it.since += dt;
        let share = super::smooth(0.0, 0.35, it.since) * super::smooth(LASTS, LASTS - 0.9, it.since);
        it.shown = (share * FULL) as u32;
        match tag {
            Some(mut tag) => _ = tag.set_if_neq(MeshTag::new(it.shown)),
            None => _ = commands.entity(entity).insert(MeshTag::new(it.shown)),
        }
        if it.shown > 20 && *visible != Visibility::Hidden && puffs.chance() * 0.5 + 0.5 < dt * 9.0 * calm {
            let high = w.traffic.vehicles[body.0].kind.size().1;
            let (wide, long, speed) = w.vehicle(body.0).map_or((1.0, 2.0, 0.0), |b| (b.half_width, b.half_length, b.vx.hypot(b.vs)));
            let at = outside(&mut puffs, wide, high, long);
            gleam(&mut puffs, *place * at, place.rotation * Vec3::NEG_Z * speed);
        }
    }
    gold.retain(|_, it| it.since < LASTS || it.shown > 0);
}
