//! Tug of War on the screen. So far only grey: a ball, two goals and a line of text, to find out what it plays like. The
//! rules are in `sim::tug`.

use bevy::prelude::*;
use sim::{HALF_ROAD, Phase, tug::{END, ENOUGH, Ending, GOAL, MIDDLE, NEXT, RADIUS, team, way}};

use crate::{
    Game,
    art::{Rgb, Shape},
    clips::Cast,
    getaway::barrier,
    scene::{Draw, Look},
    track::{at, facing},
};

const GREY: [Rgb; 2] = [0x9A98A6, 0x807E8E];
/// The goal that we push it through, and our own.
const GOALS: [Rgb; 2] = [0xE8E6F0, 0x4A4858];
/// Seconds in which a goal is all that matters.
const CHEERS: f32 = 3.0;

#[derive(Component)]
struct Giant;
/// A goal or an end of the road.
#[derive(Component)]
struct Prop;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (roll, build).after(Draw).in_set(Cast));
}

/// Two posts and a board over the whole road, higher than the ball.
fn goal(color: Rgb) -> Shape {
    let mut m = Shape::new();
    for x in [-HALF_ROAD - 0.6, HALF_ROAD + 0.6] {
        m.cube(Vec3::new(x, 4.5, 0.0), Vec3::new(0.6, 9.0, 0.6), color);
    }
    m.cube(Vec3::new(0.0, 8.2, 0.0), Vec3::new(2.0 * HALF_ROAD + 1.8, 1.6, 0.5), color);
    m.cube(Vec3::new(0.0, 0.02, 0.0), Vec3::new(2.0 * HALF_ROAD, 0.04, 0.8), color);
    m
}

fn build(mut commands: Commands, (game, look): (Res<Game>, Res<Look>), mut meshes: ResMut<Assets<Mesh>>, props: Query<Entity, With<Prop>>, mut built: Local<Option<(sim::Road, u8)>>) {
    let w = &game.world;
    let wants = w.tug.as_ref().map(|_| (w.road, w.me % 2));
    if *built == wants {
        return;
    }
    *built = wants;
    props.iter().for_each(|p| commands.entity(p).despawn());
    let Some((road, _)) = wants else { return };
    for side in [-1.0, 1.0] {
        let color = GOALS[usize::from(way(w.me.into()) != side)];
        let turned = Quat::from_rotation_y(if side < 0.0 { std::f32::consts::PI } else { 0.0 });
        for (shape, s) in [(goal(color), MIDDLE + side * GOAL), (barrier(), MIDDLE + side * END)] {
            let place = Transform::from_translation(at(road, 0.0, 0.0, s)).with_rotation(facing(road, s, 0.0) * turned);
            commands.spawn((Prop, Mesh3d(meshes.add(shape.build())), MeshMaterial3d(look.ink.clone()), place));
        }
    }
}

/// The two texts in the middle of the screen, as in `getaway::announce`.
pub fn announce(game: &Game) -> Option<[Option<String>; 2]> {
    let w = &game.world;
    let tug = w.tug.as_ref().filter(|_| !game.paused)?;
    let (me, rules) = (team(w.me.into()), &tug.game);
    let (ours, theirs) = (rules.goals[me], rules.goals[1 - me]);
    let score = format!("{ours} : {theirs}");
    if let Some(over) = rules.over {
        let title = match over {
            Ending::Won(by) if usize::from(by) == me => "YOU WIN",
            Ending::Won(_) => "THEY WIN",
            Ending::Draw => "ALL SQUARE",
        };
        let yard = if ours == theirs && over != Ending::Draw { "   by a yard" } else { "" };
        return Some([Some(title.into()), Some(format!("{score}{yard}"))]);
    }
    if game.intro().is_some() {
        return Some([Some("PUSH IT THAT WAY".into()), Some(format!("Get the ball through the light goal ahead of you.\nYour own is behind you. First to {ENOUGH}."))]);
    }
    if w.phase != Phase::Playing {
        return Some([None, Some("Push!".into())]);
    }
    let falls = (rules.drops as f32 - w.tick as f32) / sim::TICK_RATE as f32;
    let left = tug.left(w.tick, sim::GO_TICK);
    let clock = if left > 0.0 { format!("{}:{:02}", left as u32 / 60, left as u32 % 60) } else { "last ball".into() };
    if falls > 0.0 {
        let title = (falls > NEXT as f32 / sim::TICK_RATE as f32 - CHEERS).then(|| if tug.lately == Some(me as u8) { "GOAL!" } else { "THEY SCORED" }.into());
        return Some([title, Some(format!("{score}   {clock}   back to the middle, next ball in {:.0}", falls.ceil()))]);
    }
    let far = (tug.shown().s - MIDDLE) * way(w.me.into());
    let whose = if far > 0.0 { "their" } else { "your" };
    Some([None, Some(format!("{score}   {clock}   {:.0} m into {whose} half", far.abs()))])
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
    let place = Transform::from_translation(at(w.road, ball.x, RADIUS + tug.height(w.tick as f32), ball.s)).with_rotation(facing(w.road, ball.s, 0.0) * turned);
    match giants.iter_mut().next() {
        Some((_, mut t)) => *t = place,
        None => drop(commands.spawn((Giant, Mesh3d(meshes.add(sphere().build())), MeshMaterial3d(look.ink.clone()), place))),
    }
}
