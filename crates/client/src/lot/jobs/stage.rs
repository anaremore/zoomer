//! Phil at his desk beside the doors of the mall, and what shows the way to the places a job is about.

use std::f32::consts::PI;

use bevy::{light::NotShadowCaster, prelude::*};
use sim::meet;

use super::{Jobs, Kind, Run, SPACES, is_there, work};
use crate::{
    Game,
    art::{Rgb, Shape, Surface},
    clips::Cast,
    lot::{HIGH, craft::{painted, plate, slab, dots}, stand, v},
    people::{Character, gestures::{self, Gesture}, parts, rig::{self, Joint, Person}},
    scene::{CHROME, Draw, Ground, Look, arrow_mesh},
    settings::Settings,
    signs::{Corner, Face},
};

/// Where he stands, across and along. Nobody can walk up onto the sidewalk, so nobody runs into him.
pub const PHIL: (f32, f32) = (-3.4, meet::TO + 1.0);
/// His desk, on his right.
const DESK: (f32, f32) = (PHIL.0 - 0.95, PHIL.1 - 0.15);

const NAVY: Rgb = 0x2E2A5C;
const TRIM: Rgb = 0xE8963A;
const CREAM: Rgb = 0xFBEBCF;
/// The same as for the van in Getaway: that way.
const GREEN: Rgb = 0x7BE0A0;

#[derive(Component)]
struct Phil;
#[derive(Component)]
struct Marker;
/// Up in the air over a place, this high.
#[derive(Component)]
struct Arrow(f32);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (work, hire, act, mark, bob).chain().after(Draw).in_set(Cast));
}

/// The desk of somebody who used to park cars: narrow, a little wider at the top, with his papers on the slope.
pub fn desk(m: &mut Shape) {
    let (low, high, w, top) = (0.10, 1.02, 0.31, 0.36);
    slab(m, v(0.0, 0.0, 0.0), (0.66, 0.50), low, Corner::Round(0.04), 0.0, (TRIM, TRIM));
    // Its front, and its sides behind it.
    plate(m, &[dots(&[(-w, low), (w, low), (top, high), (-top, high)])], (-0.20, 0.20), (NAVY, 0x3B3670), true);
    for side in [-1.0f32, 1.0] {
        let line = |x: f32, y: f32| (side * x, y);
        let mut edge = [line(w - 0.045, low), line(w, low), line(top, high), line(top - 0.045, high)];
        if side < 0.0 {
            edge.reverse();
        }
        plate(m, &[dots(&edge)], (0.20, 0.215), (TRIM, 0xB8743C), false);
    }
    painted(m, Face::Block, "ODD", v(0.0, 0.76, 0.206), (0.42, 0.17), CREAM);
    painted(m, Face::Block, "JOBS", v(0.0, 0.53, 0.206), (0.46, 0.17), CREAM);
    // The slope, higher in front, so that he reads and nobody else does.
    let mut lid = Shape::new();
    slab(&mut lid, Vec3::ZERO, (0.80, 0.52), 0.045, Corner::Round(0.03), 0.01, (TRIM, 0x4A447C));
    slab(&mut lid, v(-0.04, 0.045, 0.0), (0.27, 0.36), 0.012, Corner::Round(0.015), 0.0, (0xA8745A, 0xA8745A));
    slab(&mut lid, v(-0.04, 0.057, 0.01), (0.23, 0.31), 0.004, Corner::Cut(0.004), 0.0, (CREAM, CREAM));
    lid.cube(v(-0.04, 0.070, -0.165), v(0.11, 0.022, 0.035), CHROME);
    for i in 0..5 {
        lid.cube(v(-0.05, 0.0625, -0.10 + i as f32 * 0.05), v(0.16 - (i % 3) as f32 * 0.03, 0.003, 0.010), 0x8C829A);
    }
    // The pen, on a string once.
    lid.rod(v(0.17, 0.056, -0.10), v(0.22, 0.056, 0.06), 0.009, 6, TRIM);
    m.add(&lid, Transform::from_xyz(0.0, high + 0.02, 0.0).with_rotation(Quat::from_rotation_x(-0.20)));
}

/// He comes to work with the lot, and goes with it.
fn hire(mut commands: Commands, (game, look): (Res<Game>, Res<Look>), mut meshes: ResMut<Assets<Mesh>>, there: Query<(), With<Phil>>) {
    if game.world.road != sim::Road::CarMeet || !there.is_empty() {
        return;
    }
    let who = Character::from_text(LOOKS);
    let spot = commands.spawn((Ground, stand(PHIL.0, HIGH, PHIL.1, 0.0), Visibility::default())).id();
    let person = rig::spawn(&mut commands, &mut meshes, &look.ink, &who, spot, 0, None, false, false);
    commands.entity(person).insert((Phil, Transform::from_rotation(Quat::from_rotation_y(PI))));
    let mut m = Shape::new();
    desk(&mut m);
    commands.spawn((Ground, Mesh3d(meshes.add(m.build())), MeshMaterial3d(look.ink.clone()), stand(DESK.0, HIGH, DESK.1, 0.12)));
}

const LOOKS: &str = "body=round; skin=rosy:umber; hair=horseshoe:silver; face=handlebar:silver; top=hi_vis:orange/navy; bottoms=chinos:navy/ink; shoes=boots:tan/ink";

/// Looks at whoever comes near, and waves at them while he has a job for them.
fn act((game, jobs, settings, time): (Res<Game>, Res<Jobs>, Res<Settings>, Res<Time>), mut all: Query<(&mut Person, &mut Transform), With<Phil>>) {
    let Ok((mut person, mut place)) = all.single_mut() else { return };
    let w = &game.world;
    let (x, s) = w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s));
    let (dx, ds) = (x - PHIL.0, PHIL.1 - s);
    let far = dx.hypot(ds);
    // To the right of him is left from where they stand.
    let to = if far < 40.0 && is_there(&game) { dx.atan2(ds.max(0.5)).clamp(-1.3, 1.3) } else { 0.0 };
    let t = time.elapsed_secs();
    let frame = parts::frame(&Character::from_text(LOOKS));
    let offers = jobs.offers(&settings) && is_there(&game);
    let mut pose = if jobs.nods > 0.0 {
        gestures::stand(Gesture::Point, &frame, 1.6 - jobs.nods)
    } else if offers && (5.0..45.0).contains(&far) && t % 6.0 < 2.4 {
        gestures::stand(Gesture::Wave, &frame, t % 6.0)
    } else {
        let mut pose = rig::idle(t);
        // One hand on the desk.
        pose.arm(1.0, 0.62, 0.42, 0.72);
        pose
    };
    // The head goes first, and the rest of him comes after it if it has to.
    let body = (to.abs() - 0.5).max(0.0) * to.signum();
    if jobs.nods <= 0.0 {
        pose.turn(Joint::Head, Quat::from_rotation_y(to - body));
    }
    person.pose = person.pose.blend(&pose, (time.delta_secs() * 9.0).min(1.0));
    let turn = Quat::from_rotation_y(PI + body);
    place.rotation = place.rotation.slerp(turn, (time.delta_secs() * 4.0).min(1.0));
}

/// What to show for a job that is on: rings on the ground with an arrow over them, or the lines of a space.
#[derive(Clone, Copy, PartialEq)]
enum Shows {
    Nothing,
    /// That he has something to say.
    Him,
    Job(Kind, usize, usize, u8),
}

fn mark(
    mut commands: Commands,
    (game, jobs, settings, look): (Res<Game>, Res<Jobs>, Res<Settings>, Res<Look>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut shows: Local<Option<Shows>>,
    old: Query<Entity, With<Marker>>,
) {
    let want = match jobs.run {
        _ if !is_there(&game) => Shows::Nothing,
        Some(Run { job, stop, lamps, .. }) => Shows::Job(job.kind, job.way, stop, lamps),
        None if jobs.offers(&settings) => Shows::Him,
        None => Shows::Nothing,
    };
    // A course that is built anew takes nothing of this along.
    if *shows == Some(want) && (want == Shows::Nothing || matches!(want, Shows::Job(Kind::Drift, ..)) || !old.is_empty()) {
        return;
    }
    *shows = Some(want);
    old.iter().for_each(|e| commands.entity(e).despawn());
    let mut put = |shape: Shape, place: Transform| {
        commands.spawn((Marker, Mesh3d(meshes.add(shape.build())), MeshMaterial3d(look.ink.clone()), place, NotShadowCaster));
    };
    let mut arrows = Vec::new();
    match want {
        Shows::Nothing | Shows::Job(Kind::Drift, ..) => {}
        Shows::Him => arrows.push((PHIL.0, 2.75, PHIL.1)),
        Shows::Job(Kind::Pizza, ..) => {
            let Some((x, s)) = jobs.run.and_then(|r| r.job.stops().get(r.stop).copied()) else { return };
            put(ring(super::REACH), stand(x, 0.02, s, 0.0));
            arrows.push((x, 3.4, s));
        }
        Shows::Job(Kind::Park, way, ..) => {
            let (side, s, _) = SPACES[way];
            put(space(), stand(side * meet::ROW, 0.02, s, 0.0));
            arrows.push((side * meet::ROW, 3.4, s));
        }
        Shows::Job(Kind::Lamps, _, _, seen) => {
            for (_, it) in meet::LAMPS.iter().enumerate().filter(|(i, _)| seen & 1 << i == 0) {
                put(ring(super::LIGHT - 2.0), stand(it.x, 0.02, it.s, 0.0));
                arrows.push((it.x, it.high + 1.6, it.s));
            }
        }
    }
    for (x, y, s) in arrows {
        let place = stand(x, y, s, 0.0);
        commands.spawn((Marker, Arrow(y), Mesh3d(meshes.add(arrow_mesh(GREEN))), MeshMaterial3d(look.ink.clone()), place, NotShadowCaster));
    }
}

/// A line of light around a place, broken in eight.
fn ring(r: f32) -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Wet);
    m.glowing();
    let p = |i: usize, r: f32| { let a = i as f32 / 96.0 * PI * 2.0; v(a.cos() * r, 0.0, a.sin() * r) };
    for i in (0..96).filter(|i| i % 12 < 10) {
        m.quad(p(i + 1, r - 0.22), p(i + 1, r), p(i, r), p(i, r - 0.22), GREEN);
    }
    m
}

/// The lines of a space along the wall.
fn space() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let (long, wide, t) = (3.55, meet::SPACE / 2.0, 0.09);
    for z in [-wide, wide] {
        m.floor((-long - t, long + t), (z - t, z + t), 0.0, GREEN);
    }
    for x in [-long, long] {
        m.floor((x - t, x + t), (t - wide, wide - t), 0.0, GREEN);
    }
    m
}

fn bob((game, time): (Res<Game>, Res<Time>), mut arrows: Query<(&Arrow, &mut Transform)>) {
    let (t, w) = (time.elapsed_secs(), &game.world);
    let here = w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s));
    for (Arrow(high), mut place) in &mut arrows {
        let far = (place.translation.x - here.0).hypot(-place.translation.z - here.1);
        let size = 0.55 + (far / 90.0).min(1.2);
        place.translation.y = high + ((t * 4.0).sin() * 0.16 + 0.4) * size;
        place.rotation = Quat::from_rotation_y(t * 2.0);
        place.scale = Vec3::splat(size);
    }
}
