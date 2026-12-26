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
        if puffs.chance() * 0.5 + 0.5 < dt * 5.0 * calm {
            let at = puffs.any_way() * Vec3::new(spec.half_width, spec.height * 0.4, spec.half_length);
            puffs.throw(Puff {
                kind: Kind::Glint,
                at: one.car * (at + Vec3::Y * spec.height * 0.6),
                speed: one.moving(),
                span: 0.45,
                size: (0.0, 0.34),
                color: 0xFFD658,
                solid: 1.0,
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
            let (half, high) = (w.vehicle(body.0).map_or(1.0, |b| b.half_width), w.traffic.vehicles[body.0].kind.size().1);
            let at = puffs.any_way() * Vec3::new(half, high * 0.4, 2.0);
            puffs.throw(Puff {
                kind: Kind::Glint,
                at: *place * (at + Vec3::Y * high * 0.6),
                span: 0.5,
                size: (0.0, 0.5),
                color: 0xFFD658,
                solid: 1.0,
                ..default()
            });
        }
    }
    gold.retain(|_, it| it.since < LASTS || it.shown > 0);
}
