//! What moves on the hill: straw that gives way, giant golf balls, the lift and two balloons.

use std::f32::consts::PI;

use bevy::{light::NotShadowCaster, prelude::*};
use sim::{
    Event, Road, TICK_RATE, Twist,
    downhill::{BALE, BALE_HIGH, BALES, GIANT, giants},
};

use super::{AMBER, BLUE, CREAM, ORANGE, ROAD, STRAW, TWINE, props, straw::{self, Straw}, there, v};
use crate::{
    film::Aside,
    Game,
    art::{Ink, Rgb},
    audio::{GameEvent, Play, shots},
    epic::puffs::{self, Puff, Puffs},
    net::Session,
    scene::{Ground, pose},
    track::{at, lying},
};

/// More giants are never on the way at once.
const ROLLING: usize = 32;
const CABINS: usize = 12;
#[derive(Component, Clone, Copy)]
pub enum Show {
    Bale(usize, usize),
    Giant(usize),
    Cabin(f32, f32),
    Balloon(Vec3, f32),
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let mut spawn = |mesh: Handle<Mesh>, place: Transform, show: Show, shadow: bool| {
        let mut it = commands.spawn((tag.clone(), Mesh3d(mesh), MeshMaterial3d(ink.clone()), place, show));
        if !shadow {
            it.insert(NotShadowCaster);
        }
    };
    let bales = [false, true].map(|top| meshes.add(straw::one(top).build()));
    for i in 0..BALES.len() {
        for k in 0..straw::PIECES {
            spawn(bales[(k == straw::TOP) as usize].clone(), straw::Bit::standing(i, k).place(), Show::Bale(i, k), true);
        }
    }
    let balls = [(CREAM, 0xC9C1B2), (AMBER, 0xC98F2E), (0x9FD3EE, 0x5B9BC4)].map(|(color, dimple)| meshes.add(props::golf_ball(GIANT, color, dimple).build()));
    for i in 0..ROLLING {
        spawn(balls[i % 3].clone(), Transform::from_scale(Vec3::ZERO), Show::Giant(i), true);
    }
    let cabins = [ORANGE, BLUE, AMBER].map(|color| meshes.add(props::cabin(color).build()));
    for i in 0..CABINS {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        spawn(cabins[i % 3].clone(), Transform::default(), Show::Cabin(i as f32 / CABINS as f32, side), true);
    }
    for (i, (x, y, s, color)) in [(-90.0, 45.0, 420.0, ORANGE), (120.0, 60.0, 1240.0, BLUE), (-70.0, 50.0, 2420.0, AMBER)].into_iter().enumerate() {
        let place = at(ROAD, x, y, s);
        spawn(meshes.add(props::balloon(color).build()), Transform::from_translation(place), Show::Balloon(place, i as f32 * 2.3), false);
    }
}

pub fn animate(time: Res<Time>, game: Res<Game>, straw: Res<Straw>, mut things: Query<(&Show, &mut Transform)>) {
    let w = &game.world;
    if w.road != Road::Downhill || game.paused {
        return;
    }
    let now = time.elapsed_secs();
    let mut rolls = [None; ROLLING];
    if w.twist == Some(Twist::Fore) {
        giants(w.tick).for_each(|g| rolls[g.number.rem_euclid(ROLLING as i32) as usize] = Some(g));
    }
    for (show, mut t) in &mut things {
        match *show {
            Show::Bale(i, k) => {
                t.set_if_neq(straw.0[i][k].place());
            }
            Show::Giant(i) => match rolls[i] {
                Some(g) => {
                    let roll = Quat::from_rotation_x(-g.s / GIANT) * Quat::from_rotation_y(i as f32 * 1.9);
                    t.translation = at(ROAD, g.x, GIANT + ROAD.floor(g.x, g.s), g.s);
                    t.rotation = there(0.0, 0.0, g.s).rotation * roll;
                    t.scale = Vec3::ONE;
                }
                None => t.scale = Vec3::ZERO,
            },
            Show::Cabin(from, side) => {
                // Up on one side and down on the other.
                let on = (now * 0.006 * side + from).rem_euclid(1.0);
                let mut place = props::on_cable(on, side);
                place.rotation *= Quat::from_rotation_z((now * 0.9 + from * 40.0).sin() * 0.05);
                *t = place;
            }
            Show::Balloon(home, phase) => {
                let a = now * 0.13 + phase;
                t.translation = home + v(a.sin() * 14.0, (a * 1.7).sin() * 3.0, a.cos() * 10.0);
                t.rotation = Quat::from_rotation_y(a * 0.4);
            }
        }
    }
}

fn wisps(air: &mut Puffs, from: Vec3, count: usize, push: Vec3, colors: &[Rgb]) {
    for k in 0..count {
        let (way, turn, more) = (air.any_way(), air.chance() * PI, air.chance());
        air.throw(Puff {
            kind: puffs::Kind::Glint,
            at: from + way * v(1.3, 0.5, 0.5),
            speed: way * v(4.5, 3.0, 4.0) + push,
            rise: -7.0,
            drag: 0.8,
            span: 1.2 + 0.4 * more,
            size: (0.30, 0.14),
            color: colors[k % colors.len()],
            solid: 1.0,
            turn,
            ..default()
        });
    }
}

/// Everything here that is heard or thrown up.
pub fn warn(
    game: Res<Game>,
    session: Res<Session>,
    mut events: MessageReader<GameEvent>,
    mut play: MessageWriter<Play>,
    mut air: ResMut<Puffs>,
    mut straw: ResMut<Straw>,
    time: Res<Time>,
    // Steps of the round so far, where everybody was, whether a giant was beside us, and what is due of the foam.
    mut last: Local<(u32, [f32; sim::PLAYERS + 1], bool, f32)>,
    // When the next loose part rattles, and whether the bottle was open.
    mut loose: Local<(f32, bool)>,
    // Which stacks somebody has gone through.
    mut heaps: Local<[bool; BALES.len()]>,
    mut aside: Local<(Aside<Straw>, Aside<(u32, [f32; sim::PLAYERS + 1], bool, f32)>, Aside<[bool; BALES.len()]>)>,
) {
    let take = game.film.take();
    aside.0.turn(take, &mut straw);
    aside.1.turn(take, &mut last);
    aside.2.turn(take, &mut heaps);
    let w = &game.world;
    if w.road != Road::Downhill {
        events.clear();
        return;
    }
    let (was, before, beside, foam) = &mut *last;
    let passed = w.tick.wrapping_sub(*was);
    if w.tick < *was {
        *straw = Straw::default();
        *heaps = default();
    }
    *was = w.tick;
    if passed <= TICK_RATE {
        straw.step(w, &session.remotes, &mut air, passed as f32 / TICK_RATE as f32);
    }
    let burst = |w: &sim::World, i: usize, speed: f32, air: &mut Puffs| {
        let (x, s) = BALES[i];
        wisps(air, at(w.road, x, 0.8, s), 30, there(0.0, 0.0, s).rotation * v(0.0, 4.0, -speed * 0.55), &[STRAW, 0xE4B853, STRAW, TWINE]);
    };
    let others = session.remotes.iter().map(|r| (r.car.x, 0.0, r.car.s, r.kind.spec()));
    let all = std::iter::once((w.car.x, w.car.fall.y - w.road.floor(w.car.x, w.car.s), w.car.s, w.car.kind.spec())).chain(others);
    for ((x, y, s, spec), before) in all.zip(before.iter_mut()) {
        let nose = s + spec.half_length;
        let from = std::mem::replace(before, nose);
        if passed == 0 || passed > TICK_RATE || nose <= from || nose - from > 25.0 || y > BALE_HIGH {
            continue;
        }
        for (i, b) in BALES.iter().enumerate() {
            if from < b.1 && nose >= b.1 && (x - b.0).abs() < BALE + spec.half_width {
                if !std::mem::replace(&mut heaps[i], true) {
                    burst(w, i, (nose - from) * TICK_RATE as f32 / passed as f32, &mut air);
                    let faint = 1.0 / (1.0 + (s - w.car.s).abs() / 30.0);
                    play.write(Play(shots::flap().placed(0.0, faint)));
                }
            }
        }
    }
    // Nobody hears about the rest of it twice.
    for GameEvent(event) in events.read() {
        if let Event::Bump(_) = event && w.twist == Some(Twist::Fore) && giants(w.tick).any(|g| (g.s - w.car.s).abs() < 8.0) {
            play.write(Play(shots::bounce(true)));
        }
    }
    if passed == 0 || game.paused || game.film.is_rolling() {
        return;
    }
    if w.twist == Some(Twist::Fore) {
        let near = giants(w.tick).any(|g| (g.s - w.car.s + 14.0).abs() < 14.0);
        if near && !*beside {
            // It is heard before it is seen, which is the least one can ask.
            play.write(Play(shots::trundle()));
        }
        *beside = near;
    }
    // Without an engine one hears everything that isn't screwed on.
    if w.car.speed > 14.0 && w.car.fall.y - w.road.floor(w.car.x, w.car.s) < 0.1 && w.crashed <= 0.0 && w.phase == sim::Phase::Playing {
        loose.0 -= time.delta_secs() * w.car.speed / 40.0;
        if loose.0 <= 0.0 {
            loose.0 = 0.5 + 1.6 * air.chance();
            play.write(Play(shots::clatter(false).placed(air.chance() - 0.5, 0.10 + 0.10 * air.chance())));
        }
    }
    let open = w.car.boosting && w.twist == Some(Twist::FullTank);
    if open && !std::mem::replace(&mut loose.1, open) {
        play.write(Play(shots::pop()));
        play.write(Play(shots::hiss()));
    }
    loose.1 = open;
    // What comes out of the bottles, as far away as one can see it.
    if w.twist != Some(Twist::FullTank) {
        return;
    }
    let own = w.car.boosting.then(|| (pose(w), w.car.kind, w.car.speed));
    let theirs = session.remotes.iter().filter(|r| r.boosting && r.foot.is_none() && (r.car.s - w.car.s).abs() < 150.0).map(|r| {
        let on = Transform::from_translation(at(w.road, r.car.x, w.road.floor(r.car.x, r.car.s), r.car.s));
        (on.with_rotation(lying(w.road, r.car.s, r.yaw + r.drift)), r.kind, r.car_speed)
    });
    *foam += time.delta_secs().min(0.05) * 70.0;
    let due = foam.trunc();
    *foam -= due;
    for (on, kind, speed) in own.into_iter().chain(theirs) {
        for _ in 0..due as u32 {
            let (way, turn) = (air.any_way(), air.chance() * PI);
            air.throw(Puff {
                at: on * (v(0.0, 0.75, kind.spec().half_length) + way * 0.25),
                speed: on.rotation * v(way.x * 2.5, 1.0 + way.y * 1.5, 4.0 - speed * 0.75),
                rise: -3.0,
                drag: 1.2,
                span: 0.75,
                size: (0.22, 0.95),
                color: if way.z > 0.3 { 0xE9B58C } else { 0xFFF6E8 },
                solid: 0.9,
                turn,
                ..default()
            });
        }
    }
}
