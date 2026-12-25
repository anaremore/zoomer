//! The Lucky Lie: a casino in the desert, late in the afternoon. A motel along the left, a pool on the right, and in the
//! middle a room one can walk into, which is in `room`. `sim::casino` says where everything solid is.

use sim::casino::{self, BACK, CANOPY, DOOR, DOOR_HIGH, FROM, FRONT, ROOM};

use super::*;
use crate::{
    scene::CHROME,
    signs::{self, Corner, Icon, neon, write},
};

mod bar;
mod carpet;
mod characters;
mod holdem;
mod kit;
pub mod light;
mod lounge;
mod outside;
mod reels;
mod room;
mod shell;
mod slots;
pub mod table;
mod tables;

const TARMAC: Rgb = 0x8C7D70;
const MENDED: Rgb = 0x7C6E64;
const PAINT: Rgb = 0xF2E6CC;
const STUCCO: Rgb = 0xF0DFC4;
const CLAY: Rgb = 0xC96E4B;
const PALM: Rgb = 0x2E7D78;
const BRASS: Rgb = 0xD99B2B;
const STONE: Rgb = 0xDDD0BA;
const SAND: Rgb = 0xE0B983;
const GOLD: Rgb = 0xFFB838;
const AQUA: Rgb = 0x42D9C8;
const LIGHT: Rgb = 0xFFF2CC;
const NIGHT: Rgb = 0x1E3440;
/// How high the wings are, and the middle.
const LOW: f32 = 7.0;
const TOP: f32 = 9.6;

pub fn look() -> CourseLook {
    let day = CourseLook::sunset();
    let palette = Palette {
        haze: tone(0xE8C89E, 900.0),
        haze_sun: tone(0xFFE0A0, 0.3),
        light: tone(0xFFF3DC, 0.0),
        shade: Vec4::new(0.50, 0.46, 0.62, 0.0),
        bounce: Vec4::new(1.1, 0.85, 0.7, 0.0),
        bands: [tone(0xF7D399, 0.0), tone(0xF0BE88, 0.07), tone(0xA9CDBE, 0.18), tone(0x5FAEB4, 0.34), tone(0x35809A, 0.58)],
        cloud: tone(0xFFF1D8, 0.9),
        cloud_under: tone(0xE0A583, 0.0),
        hills: [tone(0xD39B78, 1.0), tone(0xB97560, 1.0), tone(0x8A5650, 1.0)],
        ..day.palette
    };
    CourseLook { palette, light_from: v(7.0, 5.0, 4.0), sea: false, ..day }
}

/// The sidewalks in front of the motel and the pool.
pub fn floor(x: f32, s: f32) -> f32 {
    if x.abs() > meet::HALF && s < FRONT { HIGH } else { 0.0 }
}

pub fn build() -> Vec<Piece> {
    let mut ground = outside::ground();
    parked(Road::Casino, &mut ground);
    let mut house = Shape::new();
    outside::front(&mut house);
    outside::canopy(&mut house);
    let mut stands = Shape::new();
    outside::stands_about(&mut stands);
    outside::lot(&mut stands);
    outside::odds(&mut stands);
    vec![ground.into(), house.into(), stands.into(), outside::around().into(), room::build().into()]
}

// ------------------------------------------------------------------- People

pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 7] = [Way::Any, Way::Film, Way::Nod, Way::Any, Way::Call, Way::Wave, Way::Fan];
    let who = |i: i32| Character::random(i as u32 * 41 + 7013);
    let edge = meet::HALF + 1.0;
    let mut outside = Vec::new();
    for i in 0..26 {
        let r = |k: i32| rand(i + 2100, k);
        let side = if i % 5 < 3 { -1.0 } else { 1.0 };
        let s = FROM + 9.0 + (i as f32 + r(1) * 0.8) * 5.0;
        let at = stand(side * (edge + r(2) * 1.6), HIGH, s, side * FRAC_PI_2 + (r(3) - 0.5) * 0.9);
        let seat = Seat::new(who(i), at, WAYS[i as usize % WAYS.len()]);
        outside.push(if r(4) < 0.35 && seat.way != Way::Film { seat.with(Holds::Cup) } else { seat });
    }
    // Along the front, and whoever takes the keys.
    outside.extend([-29.0f32, -26.5, -19.0, 17.5, 25.0, 28.0].into_iter().enumerate().map(|(i, x)| {
        Seat::new(who(i as i32 + 60), stand(x, 0.0, -109.4 - rand(i as i32, 5) * 1.2, PI + (rand(i as i32, 6) - 0.5) * 0.9), WAYS[(i * 3 + 1) % WAYS.len()])
    }));
    outside.push(Seat::new(who(75), stand(casino::VALET.x, 0.0, casino::VALET.s + 0.95, PI), Way::Wave));
    vec![outside, room::crowd()]
}

/// The golden ball turns.
/// Both hands over the table, and an eye on everybody.
fn deals(t: f32) -> rig::Pose {
    let mut pose = rig::Pose::default();
    for side in [-1.0f32, 1.0] {
        pose.arm(side, 0.62 + (t * 1.1 + side).sin() * 0.04, 0.10, 0.75);
    }
    pose.turn(rig::Joint::Torso, Quat::from_rotation_x(-0.10 + (t * 1.6).sin() * 0.01));
    pose.turn(rig::Joint::Head, Quat::from_rotation_y((t * 0.45).sin() * 0.45) * Quat::from_rotation_x(-0.10));
    pose
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    drive_by(Road::Casino, commands, meshes, ink, &tag);
    let mut ball = Shape::new();
    ball.surface(Surface::Gold).sphere(Vec3::ZERO, Vec3::splat(0.95), (14, 24), |_, _| GOLD);
    for i in 0..90 {
        // Dimples, evenly spread.
        let y = 1.0 - (i as f32 + 0.5) / 45.0;
        let a = i as f32 * 2.399_963;
        let way = v((1.0 - y * y).sqrt() * a.cos(), y, (1.0 - y * y).sqrt() * a.sin());
        ball.lit().sphere(way * 0.945, Vec3::splat(0.05), (3, 6), |_, _| 0xB87A1E);
    }
    let who = Character::from_text(
        "body=tall; skin=plain:umber; hair=horseshoe:silver; face=moustache:silver; hat=visor:teal/amber; top=tuxedo:ink/teal; bottoms=chinos:ink/ink; shoes=boots:black/amber; gloves=driving:cream",
    );
    let spot = commands.spawn((tag.clone(), tables::dealer(), Visibility::default())).id();
    let person = rig::spawn(commands, meshes, ink, &who, spot, 0, None, false);
    commands.entity(person).insert(Moves(How::Dance { step: deals, phase: 0.0 }));
    for (shape, home, how) in room::moving() {
        commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), home, Moves(how)));
    }
    let (cart, home) = slots::prize();
    commands.spawn((tag.clone(), Mesh3d(meshes.add(cart.build())), MeshMaterial3d(ink.clone()), home, Moves(How::Turn { home, speed: 0.3 })));
    for lever in [false, true] {
        let shapes = [0, 1, 2, 3].map(|kind| meshes.add(slots::moving(kind, lever).build()));
        for machine in 0..casino::MACHINES {
            let part = reels::Part { machine, lever };
            commands.spawn((tag.clone(), Mesh3d(shapes[machine % 4].clone()), MeshMaterial3d(ink.clone()), reels::part_at(machine, lever), part));
        }
    }
    let it = casino::FOUNTAIN;
    let home = Transform::from_xyz(it.x, 4.0, -it.s);
    commands.spawn((tag, Mesh3d(meshes.add(ball.build())), MeshMaterial3d(ink.clone()), home, Moves(How::Turn { home, speed: 0.35 })));
}
