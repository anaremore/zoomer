//! What moves in the quarry: excavators, stones on the belts, the giants, and blasts.

use bevy::{camera::visibility::VisibilityRange, prelude::*};
use sim::{
    Mode, Phase, Road, TICK_RATE,
    quarry::{BLASTS, BLAST_EVERY, BLAST_WARNING, Below, JUMPS, floor, since_blast},
};

use super::{CREAM, ORANGE, RED, ROAD, benches, digger, giants::{self, Moves}, ground, rand, there, v};
use crate::{
    Game,
    art::{Ink, Shape},
    audio::{Play, shots},
    scene::{Ground, puff},
    track::at,
};

#[derive(Component)]
pub enum Show {
    /// Turns back and forth around its place.
    Digger(Transform, f32),
    /// A stone on a belt, from one place to another, and how far it has come at first.
    Stone(Vec3, Vec3, f32),
    /// The lamp that flashes before a blast, with its number.
    Lamp(usize),
    /// Dust and stones of a blast: which one, and which bit.
    Dust(usize, i32),
    /// Turns around its own z axis, by so many radians a second.
    Turn(Transform, f32),
    /// The big flag, which moves as a whole, and its pole. Not in golf: there the only flag is that of the hole.
    Sway(Transform),
    Pole(Transform),
}

/// Meters a second.
const BELT: f32 = 5.0;
const DUST: i32 = 16;
/// From how far away an excavator is drawn with fewer faces, in meters.
const DIGGER_AFAR: f32 = 110.0;

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    // Each in full, and simpler for those that are far away, as most of them are.
    let mut both = |shape: Shape| [meshes.add(shape.build()), meshes.add(shape.merged(0.14).build())];
    let (tracks, house) = (both(digger::tracks()), both(digger::house()));
    // On the rim, by how far from the edge and where along the road, and two down by the pond.
    let rim = [(8.0, 30.0, -1.4), (4.0, 1120.0, -1.3), (8.0, -150.0, -1.2)].map(|(out, s, turn)| {
        let deep = -ROAD.elevation(s);
        there(-19.6 - deep * 0.55 - out, deep, s) * Transform::from_rotation(Quat::from_rotation_y(turn))
    });
    let shore = [(400.0, -120.0, 2.2), (168.0, 60.0, -0.9)]
        .map(|(x, z, turn)| Transform::from_xyz(x, super::BOTTOM - 0.3, z).with_rotation(Quat::from_rotation_y(turn)));
    for (i, place) in rim.into_iter().chain(shore).chain(benches::dug()).enumerate() {
        let place = place.with_scale(Vec3::splat(digger::SIZE));
        for (k, range) in [0.0..DIGGER_AFAR, DIGGER_AFAR..f32::MAX].into_iter().enumerate() {
            let range = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(range.start, range.end) };
            commands.spawn((tag.clone(), Mesh3d(tracks[k].clone()), MeshMaterial3d(ink.clone()), place, range.clone()));
            let turns = Show::Digger(place, i as f32 * 1.9);
            commands.spawn((tag.clone(), Mesh3d(house[k].clone()), MeshMaterial3d(ink.clone()), place, range, turns));
        }
    }
    let mut spawn = |mesh: Handle<Mesh>, place: Transform, show: Show| {
        commands.spawn((tag.clone(), Mesh3d(mesh), MeshMaterial3d(ink.clone()), place, show));
    };
    let mut one = Shape::new();
    one.blob(Vec3::ZERO, v(0.6, 0.45, 0.6), 0.6, 3, 0xEED7A8);
    let one = meshes.add(one.build());
    for j in JUMPS.iter().filter(|j| j.below == Below::Belt) {
        for x in [-8.0, 0.0, 8.0] {
            let count = 7;
            for i in 0..count {
                let ends = (at(ROAD, x, 0.8, j.lip + 1.0), at(ROAD, x, 0.8, j.land - 1.6));
                spawn(one.clone(), Transform::from_translation(ends.0), Show::Stone(ends.0, ends.1, i as f32 / count as f32 + x * 0.013));
            }
        }
    }
    for (shape, place, moves) in giants::alive() {
        spawn(meshes.add(shape.build()), place, match moves {
            Moves::Turn(speed) => Show::Turn(place, speed),
            Moves::Sway => Show::Sway(place),
            Moves::Pole => Show::Pole(place),
        });
    }
    // White water on its way down, thin and long.
    let mut streak = Shape::new();
    streak.lathe(Vec3::ZERO, &[(0.0, -2.3), (0.44, -1.0), (0.3, 0.8), (0.0, 2.3)], 5, |_| 0xFFFFFF);
    let streak = meshes.add(streak.build());
    let along = there(0.0, 0.0, ground::GUSH).rotation;
    for (k, (from, to)) in giants::drops().into_iter().enumerate() {
        for i in 0..7 {
            let off = along * v(0.0, 0.0, (i as f32 / 6.0 - 0.5) * (20.0 - k as f32 * 1.1) + rand(i, k as i32) - 0.5);
            let place = Transform::from_translation(from + off).with_rotation(along * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
            spawn(streak.clone(), place, Show::Stone(from + off, to + off, rand(i, k as i32 + 50)));
        }
    }
    let lamp = meshes.add(puff(RED, true));
    let dust = [CREAM, 0xE8CC97, 0xD8B06C, ORANGE].map(|c| meshes.add(puff(c, false)));
    for (i, &(x, s)) in BLASTS.iter().enumerate() {
        for side in [-1.0, 1.0] {
            let place = there(-13.35, floor(-12.9, s) + 1.25, s + side * 6.0);
            spawn(lamp.clone(), place.with_scale(Vec3::ZERO), Show::Lamp(i));
        }
        let place = at(ROAD, x, floor(x, s), s);
        for k in 0..DUST {
            let mesh = dust[if k % 8 == 7 { 3 } else { k as usize % 3 }].clone();
            spawn(mesh, Transform::from_translation(place).with_scale(Vec3::ZERO), Show::Dust(i, k));
        }
    }
}

/// What of it is heard, and seen in time by whoever is on their way there.
pub fn warn(
    mut game: ResMut<Game>,
    mut play: MessageWriter<Play>,
    // Steps of the round so far, and how long the car had been in the air.
    mut last: Local<(u32, u32)>,
) {
    let w = &game.world;
    let Some(flight) = w.quarry.filter(|_| !game.film.is_rolling()) else { return };
    let (was, flew) = std::mem::replace(&mut *last, (w.tick, flight.ticks));
    let passed = w.tick.wrapping_sub(was);
    if passed == 0 || passed > TICK_RATE {
        return;
    }
    if flew > TICK_RATE / 5 && flight.ticks == 0 {
        let heft = crate::audio::garage::tune(w.car.kind).heft;
        play.write(Play(shots::landing(flew as f32 / TICK_RATE as f32, heft)));
    }
    // One can land in the film studio too, but nothing is blasted there.
    if w.road != Road::QuarryDrop {
        return;
    }
    let (mut near, mut shake) = (false, 0.0_f32);
    for (i, &(x, s)) in BLASTS.iter().enumerate() {
        let (away, since) = (s - w.car.s, since_blast(i, w.tick));
        let just = |at: u32| (since + BLAST_EVERY - at) % BLAST_EVERY < passed;
        let faint = 1.0 / (1.0 + away.abs() / 50.0);
        let side = (x - w.car.x) / (3.0 + away.abs() * 0.3);
        if just(0) && away.abs() < 400.0 {
            play.write(Play(shots::blast().placed(side, faint)));
            shake = shake.max(0.6 * (1.0 - away.abs() / 90.0));
        }
        // Two calls before each.
        if (just(BLAST_EVERY - BLAST_WARNING) || just(BLAST_EVERY - BLAST_WARNING / 2)) && (-30.0..300.0).contains(&away) {
            play.write(Play(shots::siren().placed(side, faint.max(0.4))));
            near |= just(BLAST_EVERY - BLAST_WARNING) && (10.0..230.0).contains(&away);
        }
    }
    let near = near && w.phase == Phase::Playing;
    if shake > 0.0 {
        game.jolt(shake);
    }
    if near {
        game.say("BLASTING AHEAD: KEEP RIGHT", 1.6);
    }
}

pub fn animate(time: Res<Time>, game: Res<Game>, mut things: Query<(&Show, &mut Transform)>) {
    if game.world.road != Road::QuarryDrop || game.paused {
        return;
    }
    let now = time.elapsed_secs();
    let race = f32::from(game.world.mode == Mode::Race);
    let blast = |i: usize| since_blast(i, game.world.tick) as f32 / TICK_RATE as f32;
    for (show, mut t) in &mut things {
        match *show {
            Show::Digger(place, phase) => {
                let a = (now * 0.35 + phase).sin();
                *t = place * Transform::from_rotation(Quat::from_rotation_y((a * 1.6).clamp(-1.0, 1.0) * 0.9));
            }
            Show::Stone(from, to, phase) => {
                let share = (now * BELT / from.distance(to) + phase).rem_euclid(1.0);
                // Falls off at the end.
                let size = ((1.0 - share) * 12.0).min(share * 12.0).clamp(0.01, 1.0);
                t.translation = from.lerp(to, share);
                t.scale = Vec3::splat(size);
            }
            Show::Lamp(i) => {
                let left = (BLAST_EVERY as f32 / TICK_RATE as f32) - blast(i);
                // 1.5 flashes a second, as some people can't stand more. The last one stays on until the blast.
                let beat = left * 1.5;
                let on = left < BLAST_WARNING as f32 / TICK_RATE as f32 && (beat < 1.0 || beat.fract() > 0.45);
                t.scale = Vec3::splat(if on { 0.75 } else { 0.0 });
            }
            Show::Turn(place, speed) => t.rotation = place.rotation * Quat::from_rotation_z((now * speed) % std::f32::consts::TAU),
            Show::Sway(place) => {
                t.rotation = place.rotation * Quat::from_rotation_y((now * std::f32::consts::TAU / 5.0).sin() * 0.1 - 0.12);
                t.scale = place.scale * race;
            }
            Show::Pole(place) => t.scale = place.scale * race,
            Show::Dust(i, k) => {
                let age = blast(i);
                let r = |n: i32| rand(k + i as i32 * 40, n);
                let (x, s) = BLASTS[i];
                let heavy = k % 8 == 7;
                let life = if heavy { 1.6 } else { 1.3 + r(1) * 1.2 };
                if age > life {
                    t.scale = Vec3::ZERO;
                    continue;
                }
                let round = r(2) * std::f32::consts::TAU;
                let out = Vec3::new(round.cos(), 0.0, round.sin()) * (1.5 + r(3) * 4.5);
                let place = at(ROAD, x, floor(x, s), s);
                if heavy {
                    let up = 15.0 + r(4) * 6.0;
                    t.translation = place + out * age * 1.6 + Vec3::Y * (up * age - 10.0 * age * age).max(0.0);
                    t.scale = Vec3::splat(0.5);
                } else {
                    let rush = 1.0 - (-age * 3.2).exp();
                    let grows = (age * 6.0).min(1.0) * (1.0 - (age / life).powi(3));
                    t.translation = place + out * rush + Vec3::Y * (1.0 + rush * (3.0 + r(4) * 9.0));
                    t.scale = Vec3::splat((1.4 + r(5) * 2.2) * grows);
                }
            }
        }
    }
}
