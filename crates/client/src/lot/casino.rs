//! The Lucky Lie: a casino in the desert at dusk. A motel along the left, a pool on the right, and in the
//! middle a room one can walk into, which is in `room`. `sim::casino` says where everything solid is.

use bevy::light::NotShadowCaster;
use sim::casino::{self, BACK, CANOPY, DOOR, DOOR_HIGH, FROM, FRONT, ROOM};

use bevy::camera::visibility::RenderLayers;

use super::*;
use crate::{
    scene::{CHROME, SHADE},
    signs::{self, Corner, Icon, neon, write},
};

mod bar;
mod beyond;
mod carpet;
mod characters;
mod dollah;
mod dusk;
mod glass;
mod holdem;
mod kit;
pub mod light;
pub(super) mod logos;
mod lounge;
mod outside;
mod paving;
mod people;
mod reels;
mod room;
mod shell;
mod slots;
mod symbols;
pub mod table;
mod tables;

pub use holdem::sample as poker_sample;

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

/// The sun goes down behind the house. All of the front is in its shade, where the lamps have their moment, and the last
/// gold is on the motel and the far end of the lot.
pub fn look() -> CourseLook {
    let day = CourseLook::sunset();
    let palette = Palette {
        haze: tone(0xD79A80, 900.0),
        haze_sun: tone(0xFFC07C, 0.3),
        light: tone(0xFFE6C8, 0.10),
        shade: Vec4::new(0.44, 0.38, 0.60, 0.0),
        deep: Vec4::new(0.010, 0.007, 0.026, 0.0),
        bounce: Vec4::new(1.3, 0.85, 0.85, 0.0),
        bands: [tone(0xFFC583, 0.0), tone(0xF49A6C, 0.075), tone(0xC98A83, 0.17), tone(0x3F8590, 0.30), tone(0x1F5676, 0.52)],
        rings: [tone(0xFFB46E, 0.45), tone(0xFFCF8A, 0.6), tone(0xFFF1C8, 1.0)],
        cloud: tone(0xFFB183, 0.9),
        cloud_under: tone(0x9E5F7A, 0.0),
        hills: [tone(0xC07A66, 1.0), tone(0x95525A, 1.0), tone(0x633B54, 1.0)],
        ..day.palette
    }
    .with_sun(0.52, 0.085, 1.15, 0.05);
    CourseLook { palette, light_from: v(5.4, 3.5, -7.6), sea: false, ..day }
}

/// The sidewalks in front of the motel and the pool.
pub fn floor(x: f32, s: f32) -> f32 {
    if x.abs() > meet::HALF && s < FRONT { HIGH } else { 0.0 }
}

pub fn build() -> Vec<Piece> {
    let mut house = Shape::new();
    outside::front(&mut house);
    outside::canopy(&mut house);
    let mut stands = Shape::new();
    outside::stands_about(&mut stands);
    outside::lot(&mut stands);
    outside::odds(&mut stands);
    paving::pieces().into_iter().chain([house, stands, beyond::around(), room::build()].map(Piece::from)).collect()
}

// ------------------------------------------------------------------- People

pub fn crowd() -> Vec<Vec<Seat>> {
    const WAYS: [Way; 7] = [Way::Any, Way::Film, Way::Nod, Way::Any, Way::Call, Way::Wave, Way::Fan];
    let who = |i: i32| Character::bystander(i as u32 * 41 + 7013);
    let edge = meet::HALF + 1.0;
    let mut outside = Vec::new();
    for i in (0..26).filter(|i| i % 4 != 2) {
        let r = |k: i32| rand(i + 2100, k);
        let side = if i % 5 < 3 { -1.0 } else { 1.0 };
        let s = FROM + 9.0 + (i as f32 + r(1) * 0.8) * 5.0;
        let at = stand(side * (edge + r(2) * 1.6), HIGH, s, side * FRAC_PI_2 + (r(3) - 0.5) * 0.9);
        let seat = Seat::new(who(i), at, WAYS[i as usize % WAYS.len()]);
        outside.push(if r(4) < 0.35 && seat.way != Way::Film { seat.with(Holds::Cup) } else { seat });
    }
    // On the balcony of the motel, where one sees who comes.
    outside.extend([-226.0f32, -209.5, -196.0, -181.0, -168.4, -149.0].into_iter().enumerate().map(|(i, s)| {
        let seat = Seat::new(who(i as i32 + 90), stand(-edge - 3.55, 3.32, s, -FRAC_PI_2 + (rand(i as i32, 8) - 0.5) * 0.7), [Way::Any, Way::Wave, Way::Nod, Way::Call][i % 4]);
        if i % 2 == 0 { seat.with(Holds::Cup) } else { seat }
    }));
    // Along the front, and whoever takes the keys.
    let mut near: Vec<Seat> = Vec::new();
    near.extend([-29.0f32, -26.5, -19.0, 17.5, 25.0, 28.0].into_iter().enumerate().map(|(i, x)| {
        Seat::new(who(i as i32 + 60), stand(x, 0.0, -109.4 - rand(i as i32, 5) * 1.2, PI + (rand(i as i32, 6) - 0.5) * 0.9), WAYS[(i * 3 + 1) % WAYS.len()])
    }));
    // Whoever has just come, or can't make up their mind to go in: at the ropes, beside the carpet, and at the posts.
    for (i, (x, s, turn, way)) in [
        (6.95f32, -112.2f32, -0.5f32, Way::Any), (12.5, -112.7, 0.6, Way::Nod), (-5.3, -111.2, -FRAC_PI_2, Way::Any), (-6.3, -111.1, FRAC_PI_2, Way::Wave),
        (-7.2, -109.3, PI, Way::Film), (6.9, -109.5, PI - 0.4, Way::Film),
    ].into_iter().enumerate() {
        let seat = Seat::new(who(i as i32 + 110), stand(x, 0.0, s, turn), way);
        near.push(if i == 1 || i == 2 { seat.with(Holds::Cup) } else { seat });
    }
    // Beside the bill, not in front of it.
    near.push(Seat::new(who(75), stand(casino::VALET.x + 1.3, 0.0, casino::VALET.s + 0.9, PI), Way::Wave));
    // One walks and drives close by all of them, so that they only lose what their shape doesn't need.
    vec![outside.into_iter().map(|it| it.simpler(0.015)).chain(near.into_iter().map(|it| it.simpler(0.008))).collect(), people::guests()]
}

/// What the sun sees of the room: its roof, its back and its sides, from both sides. It throws the shadow of everything in it.
fn shell() -> Shape {
    let (w, back, front) = (ROOM + 0.08, -BACK - 0.08, -FRONT - 0.6);
    let p = |x: f32, y: f32, z: f32| v(x, y * casino::ATRIUM.3, z);
    let mut m = Shape::new();
    for [a, b, c, d] in [
        [p(-w, 1.0, back), p(w, 1.0, back), p(w, 1.0, front), p(-w, 1.0, front)], [p(-w, 0.0, back), p(w, 0.0, back), p(w, 1.0, back), p(-w, 1.0, back)],
        [p(-w, 0.0, back), p(-w, 1.0, back), p(-w, 1.0, front), p(-w, 0.0, front)], [p(w, 0.0, back), p(w, 1.0, back), p(w, 1.0, front), p(w, 0.0, front)],
    ] {
        m.quad(a, b, c, d, PAINT).quad(d, c, b, a, PAINT);
    }
    m
}

/// A machine with nobody at it, or with what turns before it, for the test that looks for flickering.
#[cfg(test)]
pub fn machine(i: usize, played: bool) -> Shape {
    let mut m = Shape::new();
    if i == 0 {
        m.add(&dollah::all(played), Transform::from_xyz(3.0, 0.0, 0.0));
    }
    slots::machine(&mut m, i as i32);
    for from in 0..if played { 1 } else { 3 } {
        m.add(&glass::third(from), reels::glass());
    }
    if i == 3 && !played {
        // What hangs over all of them, far enough away to be looked at by itself.
        m.add(&logos::bunker(), Transform::from_xyz(0.0, 4.5, 0.0));
    }
    if i == 2 && !played {
        m.add(&logos::lucky_lie(), Transform::from_xyz(0.0, 7.0, 0.0));
    }
    m.add(&logos::shown(characters::kind(i), played), Transform::IDENTITY);
    if played {
        m.add(&reels::played(characters::kind(i)), Transform::IDENTITY);
    }
    m
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    drive_by(Road::Casino, commands, meshes, ink, &tag);
    commands.spawn((tag.clone(), Mesh3d(meshes.add(shell().build())), MeshMaterial3d(ink.clone()), Transform::default(), RenderLayers::layer(SHADE)));
    // Low enough for the name of the house to be read over it from the drive.
    let mut ball = Shape::new();
    ball.surface(Surface::Gold).sphere(Vec3::ZERO, Vec3::splat(0.70), (14, 24), |_, _| GOLD);
    for i in 0..90 {
        // Dimples, evenly spread.
        let y = 1.0 - (i as f32 + 0.5) / 45.0;
        let a = i as f32 * 2.399_963;
        let way = v((1.0 - y * y).sqrt() * a.cos(), y, (1.0 - y * y).sqrt() * a.sin());
        ball.lit().sphere(way * 0.696, Vec3::splat(0.037), (3, 6), |_, _| 0xB87A1E);
    }
    people::staff(commands, meshes, ink, &tag);
    // Nothing in the room is drawn into the sun's shadows, as they can't be seen in there.
    for (shape, home, how) in room::moving() {
        let is_fan = matches!(how, How::Turn { .. });
        let mut it = commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), home, Moves(how)));
        // Everything else that moves is outside, or glows.
        if is_fan {
            it.insert(NotShadowCaster);
        }
    }
    // The lamps around the reels of all machines run, and all of them together are three things that move.
    // Light has no shadow, and they are many.
    for turn in 0..3 {
        let light = meshes.add(glass::chase(turn).build());
        commands.spawn((tag.clone(), Mesh3d(light), MeshMaterial3d(ink.clone()), Transform::default(), Moves(How::Run { turn: turn as usize, of: 3 }), NotShadowCaster));
    }
    dollah::liven(commands, meshes, ink, &tag);
    let (cart, home) = slots::prize();
    commands.spawn((tag.clone(), Mesh3d(meshes.add(cart.build())), MeshMaterial3d(ink.clone()), home, Moves(How::Turn { home, speed: 0.3 }), NotShadowCaster));
    for lever in [false, true] {
        let mut shapes = [0, 1, 2, 3].map(|kind| meshes.add(slots::moving(kind, lever).build())).to_vec();
        shapes.push(meshes.add(dollah::moving(true).build()));
        // Only the cup has somebody on top who is a `Part`. Dollah moves by himself.
        for machine in (0..casino::MACHINES).filter(|i| lever || characters::kind(*i) == 0) {
            let part = reels::Part { machine, lever };
            commands.spawn((tag.clone(), Mesh3d(shapes[characters::kind(machine)].clone()), MeshMaterial3d(ink.clone()), reels::part_at(machine, lever), part, NotShadowCaster));
        }
    }
    logos::spawn(commands, meshes, ink, &tag);
    // Pushed in where nobody sits, so that nobody walks through them: see `reels::Pulled`.
    let stools = [slots::pushed_in(0), slots::pushed_in(17), dollah::moving(false)].map(|shape| meshes.add(shape.build()));
    for machine in (0..casino::MACHINES).filter(|i| !casino::TAKEN.contains(i)) {
        let mesh = stools[if machine == casino::DOLLAH { 2 } else { usize::from(machine >= 17) }].clone();
        commands.spawn((tag.clone(), Mesh3d(mesh), MeshMaterial3d(ink.clone()), reels::stool_at(machine, 0.0), reels::Pulled { machine, out: 0.0 }, NotShadowCaster));
    }
    let lamps = [None, Some(0), Some(1), Some(2)].map(|turn| (dusk::marquee_lamps(turn), turn));
    for (shape, turn) in lamps {
        let entity = commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), Transform::default())).id();
        if let Some(turn) = turn {
            commands.entity(entity).insert(Moves(How::Run { turn, of: dusk::TURNS }));
        }
    }
    let it = casino::FOUNTAIN;
    let home = Transform::from_xyz(it.x, 2.95, -it.s);
    commands.spawn((tag, Mesh3d(meshes.add(ball.build())), MeshMaterial3d(ink.clone()), home, Moves(How::Turn { home, speed: 0.35 })));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_room_throws_no_shadow() {
        let lamplit: Vec<bool> = build().iter().map(|it| it.shape.is_lamplit()).collect();
        assert!(room::build().is_lamplit());
        assert_eq!(lamplit.iter().filter(|it| **it).count(), 1);
    }

    /// `Shape::build` stops at a corner that is not a number. The whole room was missing on Macs because of one.
    #[test]
    fn every_corner_is_a_number() {
        for piece in build() {
            piece.shape.build();
        }
        for (shape, ..) in room::moving() {
            shape.build();
        }
    }

    #[test]
    #[ignore = "by hand, to see what the meet costs"]
    fn how_much_is_drawn() {
        for (i, piece) in build().iter().enumerate() {
            println!("piece {i}: {} triangles", piece.shape.triangles());
        }
        println!("lamps that run: {}", dusk::marquee_lamps(None).triangles());
        println!("the name: {}", logos::lucky_lie().triangles());
    }
}
