//! What moves in the quarry: excavators, stones on the belts, and blasts.

use bevy::prelude::*;
use sim::{
    Road, TICK_RATE,
    quarry::{BLASTS, BLAST_EVERY, BLAST_WARNING, Below, JUMPS, floor, since_blast},
};

use super::{CREAM, ORANGE, RED, ROAD, machines, rand, there, v};
use crate::{
    Game,
    art::{Ink, Shape},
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
}

/// Meters a second.
const BELT: f32 = 5.0;
const DUST: i32 = 16;

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let mut spawn = |mesh: Handle<Mesh>, place: Transform, show: Option<Show>| {
        let mut it = commands.spawn((tag.clone(), Mesh3d(mesh), MeshMaterial3d(ink.clone()), place));
        if let Some(show) = show {
            it.insert(show);
        }
    };
    let (tracks, digger) = (meshes.add(machines::tracks().build()), meshes.add(machines::excavator().build()));
    // On the terraces: across, how high, and along.
    for (i, (x, y, s, turn)) in [(-24.0, 0.0, 30.0, -1.4), (-19.0, 0.0, 205.0, -1.2), (-20.0, 12.0, 640.0, -1.7), (-22.0, 0.0, -150.0, -1.2)].into_iter().enumerate() {
        let place = there(x, y, s) * Transform::from_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(1.35));
        spawn(tracks.clone(), place, None);
        spawn(digger.clone(), place, Some(Show::Digger(place, i as f32 * 1.9)));
    }
    let mut one = Shape::new();
    one.blob(Vec3::ZERO, v(0.6, 0.45, 0.6), 0.6, 3, 0xEED7A8);
    let one = meshes.add(one.build());
    for j in JUMPS.iter().filter(|j| j.below == Below::Belt) {
        for x in [-8.0, 0.0, 8.0] {
            let count = 7;
            for i in 0..count {
                let ends = (at(ROAD, x, 0.8, j.lip + 1.0), at(ROAD, x, 0.8, j.land - 1.6));
                spawn(one.clone(), Transform::from_translation(ends.0), Some(Show::Stone(ends.0, ends.1, i as f32 / count as f32 + x * 0.013)));
            }
        }
    }
    let lamp = meshes.add(puff(RED, true));
    let dust = [CREAM, 0xE8CC97, 0xD8B06C, ORANGE].map(|c| meshes.add(puff(c, false)));
    for (i, &(x, s)) in BLASTS.iter().enumerate() {
        for side in [-1.0, 1.0] {
            let place = there(-13.35, floor(-12.9, s) + 1.25, s + side * 6.0);
            spawn(lamp.clone(), place.with_scale(Vec3::ZERO), Some(Show::Lamp(i)));
        }
        let place = at(ROAD, x, floor(x, s), s);
        for k in 0..DUST {
            let mesh = dust[if k % 8 == 7 { 3 } else { k as usize % 3 }].clone();
            spawn(mesh, Transform::from_translation(place).with_scale(Vec3::ZERO), Some(Show::Dust(i, k)));
        }
    }
}

pub fn animate(time: Res<Time>, game: Res<Game>, mut things: Query<(&Show, &mut Transform)>) {
    if game.world.road != Road::QuarryDrop || game.paused {
        return;
    }
    let now = time.elapsed_secs();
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
                let on = left < BLAST_WARNING as f32 / TICK_RATE as f32 && (left * if left < 1.5 { 6.0 } else { 3.0 }).fract() > 0.45;
                t.scale = Vec3::splat(if on { 0.75 } else { 0.0 });
            }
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
