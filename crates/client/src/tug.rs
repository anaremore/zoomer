//! Tug of War on the screen. So far only a grey ball, to find out what pushing it feels like. The rules are in `sim::tug`.

use bevy::prelude::*;
use sim::tug::RADIUS;

use crate::{
    Game,
    art::{Rgb, Shape},
    clips::Cast,
    scene::{Draw, Look},
    track::{at, facing},
};

const GREY: [Rgb; 2] = [0x9A98A6, 0x807E8E];

#[derive(Component)]
struct Giant;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, roll.after(Draw).in_set(Cast));
}

/// Two greys, so that one can see it turn.
fn sphere() -> Shape {
    let mut m = Shape::new();
    m.sphere(Vec3::ZERO, Vec3::splat(RADIUS), (12, 18), |i, k| GREY[(i / 2 + k / 3) % 2]);
    m
}

fn roll(
    mut commands: Commands,
    (game, look): (Res<Game>, Res<Look>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut giants: Query<(Entity, &mut Transform), With<Giant>>,
) {
    let w = &game.world;
    let Some(tug) = &w.tug else {
        giants.iter().for_each(|g| commands.entity(g.0).despawn());
        return;
    };
    let ball = tug.shown();
    let turned = Quat::from_rotation_z(-ball.x / RADIUS) * Quat::from_rotation_x(-ball.s / RADIUS);
    let place = Transform::from_translation(at(w.road, ball.x, RADIUS, ball.s)).with_rotation(facing(w.road, ball.s, 0.0) * turned);
    match giants.iter_mut().next() {
        Some((_, mut t)) => *t = place,
        None => drop(commands.spawn((Giant, Mesh3d(meshes.add(sphere().build())), MeshMaterial3d(look.ink.clone()), place))),
    }
}
