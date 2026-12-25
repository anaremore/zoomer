//! What moves at the airport, and what is said and heard of it. Everything is where the rules say, at every step the
//! same for everybody.

use std::f32::consts::PI;

use bevy::{camera::visibility::VisibilityRange, light::NotShadowCaster, prelude::*};
use sim::{
    Event, Phase, Road, TICK_RATE,
    airport::{BAGS, BELT, BLAST, CASES, LIFTS_OFF, MIDDLE, ROLLS, ROUND, SLATS, TOUCHDOWN, TRACK, case, since_touch, spool, wheels, wind},
};

use super::{BLUE, CREAM, MINT, PAINT, ROAD, YELLOW, apron, hall, hull, jet, props, runway, there, v};
use crate::{
    Game,
    art::{Ink, Shape},
    audio::{GameEvent, Play, shots},
    epic::puffs::{Puff, Puffs},
    scene::Ground,
    studio::shows::dust,
};

#[derive(Component, Clone, Copy)]
pub enum Show {
    Slat(usize),
    Case(usize),
    Jet(usize),
    /// Two lamps beside the hatching on the runway.
    Lamp(usize),
    Fan,
    Glow,
    Sock(usize),
}

const SLOTS: usize = 24;
/// The hall hides them from any further away than this.
const SLATS_FAR: f32 = 420.0;
/// The lamps are on while the main wheels are no further behind them than this.
const AHEAD: f32 = 250.0;

/// The time, for whatever moves: whole steps of the rules, what has passed since the last one, and seconds that never stop.
pub struct Beat {
    pub tick: u32,
    pub part: f32,
    pub now: f32,
}

/// Something of one of the places that is always where this says. It gets its number, so that a row of things can share it,
/// and how far away it is still drawn (m).
#[derive(Component, Clone, Copy)]
pub struct Own(fn(usize, &Beat) -> Transform, usize, f32);

/// Puts on the stage what moves. Every place has a `liven` that gets one.
pub struct Stagehand<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    pub meshes: &'a mut Assets<Mesh>,
    ink: &'a Handle<Ink>,
    tag: Ground,
}

impl Stagehand<'_, '_, '_> {
    /// So many of the same shape, each where `place` says for its number. `shadow` is for large things only.
    pub fn add(&mut self, shape: &Shape, count: usize, shadow: bool, place: fn(usize, &Beat) -> Transform) {
        self.put(shape, count, shadow, f32::MAX, place);
    }

    /// The same for small things, which are neither drawn nor moved any further away than this, and throw no shadow.
    pub fn near(&mut self, shape: &Shape, count: usize, far: f32, place: fn(usize, &Beat) -> Transform) {
        self.put(shape, count, false, far, place);
    }

    fn put(&mut self, shape: &Shape, count: usize, shadow: bool, far: f32, place: fn(usize, &Beat) -> Transform) {
        let mesh = self.meshes.add(shape.build());
        for i in 0..count {
            let first = place(i, &Beat { tick: 0, part: 0.0, now: 0.0 });
            let mut it = self.commands.spawn((self.tag.clone(), Mesh3d(mesh.clone()), MeshMaterial3d(self.ink.clone()), first, Own(place, i, far)));
            if far < f32::MAX {
                it.insert(VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, far) });
            }
            if !shadow {
                it.insert(NotShadowCaster);
            }
        }
    }
}

/// A shirt, a sock or shorts out of somebody's suitcase. There are only so many of them, so that a pile-up costs nothing.
#[derive(Component, Clone, Copy, Default)]
pub struct Wash {
    at: Vec3,
    speed: Vec3,
    turn: Quat,
    spin: Vec3,
    /// How long it is still there (s).
    left: f32,
}

const PIECES: usize = 24;
/// Seconds from flying off to being gone, the last of which it takes to shrink.
const STAYS: f32 = 2.6;

/// Large enough to be seen from a car, and with both sides, as they turn over.
fn wash(i: usize) -> Shape {
    let mut m = Shape::new();
    // `prism` has to see each piece whole from its first corner.
    let pieces: &[&[(f32, f32)]] = match i % 3 {
        0 => &[&[(-0.3, -0.5), (0.3, -0.5), (0.3, 0.45), (-0.3, 0.45)], &[(0.3, 0.12), (0.52, -0.04), (0.7, 0.18), (0.3, 0.45)], &[(-0.3, 0.45), (-0.7, 0.18), (-0.52, -0.04), (-0.3, 0.12)]],
        1 => &[&[(0.0, 0.35), (-0.34, 0.35), (-0.38, -0.45), (-0.06, -0.45), (0.0, 0.0), (0.06, -0.45), (0.38, -0.45), (0.34, 0.35)]],
        _ => &[&[(0.1, 0.02), (0.1, 0.42), (-0.12, 0.42), (-0.12, -0.2), (0.36, -0.26), (0.36, -0.05)]],
    };
    for outline in pieces {
        props::prism(&mut m, outline, (-0.035, 0.035), CLOTHES[i % CLOTHES.len()]);
    }
    m
}

/// So many pieces fly off from around `at`.
fn fling(all: &mut Query<&mut Wash>, air: &mut Puffs, count: usize, at: Vec3, push: Vec3) {
    for mut it in all.iter_mut().filter(|it| it.left <= 0.0).take(count) {
        let (way, spin) = (air.any_way(), air.any_way());
        *it = Wash { at: at + way * 0.5, speed: push + way * v(3.2, 2.0, 3.2), turn: Quat::from_scaled_axis(spin * 3.0), spin: spin.normalize_or(Vec3::X) * 7.0, left: STAYS };
    }
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let mut hand = Stagehand { commands, meshes, ink, tag: tag.clone() };
    for place in [hall::liven, apron::liven, hull::liven, runway::liven] {
        place(&mut hand);
    }
    // The jet, simpler the further away it is.
    let planes = jet::versions();
    for (k, (from, plane)) in planes.iter().enumerate() {
        let plane = meshes.add(plane.build());
        let to = planes.get(k + 1).map_or(f32::MAX, |next| next.0);
        for (i, t) in [0.0, -24.0].into_iter().enumerate() {
            let range = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(*from, to) };
            commands.spawn((tag.clone(), Mesh3d(plane.clone()), MeshMaterial3d(ink.clone()), jet::place(t), Show::Jet(i), range));
        }
    }
    let worn: Vec<_> = (0..15).map(|i| meshes.add(wash(i).build())).collect();
    for i in 0..PIECES {
        commands.spawn((tag.clone(), Mesh3d(worn[i % 15].clone()), MeshMaterial3d(ink.clone()), Transform::from_scale(Vec3::ZERO), Wash::default(), NotShadowCaster));
    }
    let mut spawn = |mesh: Handle<Mesh>, place: Transform, show: Show, shadow: bool| {
        let mut it = commands.spawn((tag.clone(), Mesh3d(mesh), MeshMaterial3d(ink.clone()), place, show));
        if !shadow {
            it.insert(NotShadowCaster);
        }
    };
    let mut add = |shape: Shape| meshes.add(shape.build());
    let slat = add(hall::slat());
    for i in 0..SLOTS {
        spawn(slat.clone(), slat_at(i, 0.0), Show::Slat(i), false);
    }
    for i in 0..CASES {
        let place = case_at(i, 0, 0.0);
        spawn(add(hall::suitcase(hall::COLORS[i % hall::COLORS.len()])), place, Show::Case(i), true);
    }
    let lamp = add(runway::lamp());
    for i in 0..runway::LAMPS {
        spawn(lamp.clone(), there(0.0, 0.0, runway::lamp_at(i)).with_scale(Vec3::ZERO), Show::Lamp(i), false);
    }
    let (x, y, s) = apron::MOUTH;
    spawn(add(apron::fan()), there(x - 0.55, y, s), Show::Fan, false);
    spawn(add(apron::glow()), there(x - 1.2, y, s).with_scale(Vec3::ZERO), Show::Glow, false);
    let sock = add(props::sock());
    for i in 0..apron::SOCKS.len() {
        spawn(sock.clone(), sock_at(i, 0.0, 0.0), Show::Sock(i), true);
    }
}

/// `steps` is the time in steps of the rules, with what has passed since the last one.
fn slat_at(i: usize, steps: f32) -> Transform {
    let long = BELT.1 - BELT.0;
    let ran = (steps * SLATS / TICK_RATE as f32 + long * i as f32 / SLOTS as f32).rem_euclid(long);
    // Comes out of the floor at one end, and goes into it at the other. The joints before and behind it stay on the belt.
    let left = ran.min(long - ran);
    there(0.0, PAINT * 1.6, BELT.0 + ran).with_scale(v((left / 1.5).min(1.0), 1.0, (left / 6.2).min(1.0)))
}

fn case_at(i: usize, tick: u32, part: f32) -> Transform {
    let (a, b) = (case(i, tick), case(i, tick + 1));
    // At the end of the belt it is lifted out of sight, and the next moment it is at the start again.
    let part = if b.s > a.s { part } else { 0.0 };
    there(a.x, a.y + (b.y - a.y) * part, a.s + (b.s - a.s) * part)
}

/// Hangs down in a calm, and points away from the engine before there is any wind from it.
fn sock_at(i: usize, turns: f32, now: f32) -> Transform {
    let flaps = (now * 9.0 + i as f32 * 2.0).sin() * 0.06 * turns + (now * 1.3 + i as f32).sin() * 0.04;
    let hangs = 1.42 - 1.36 * turns + flaps;
    let round = (now * 2.1 + i as f32 * 1.7).sin() * 0.10;
    there(apron::SOCK.0, apron::SOCK.1, apron::SOCKS[i]) * Transform::from_rotation(Quat::from_rotation_y(round) * Quat::from_rotation_z(-hangs))
}

pub fn animate(time: Res<Time>, game: Res<Game>, mut things: Query<(&Show, &mut Transform), Without<Own>>, mut own: Query<(&Own, &mut Transform)>, mut worn: Query<(&mut Wash, &mut Transform), (Without<Own>, Without<Show>)>) {
    let w = &game.world;
    if w.road != Road::FinalApproach || game.paused {
        return;
    }
    let now = time.elapsed_secs();
    let (tick, part) = jet::clock(w);
    let (turns, jets) = (spool(tick), jet::times(w));
    let beat = Beat { tick, part, now };
    // What is too far away to be drawn stays where it was, or all of it would go to the graphics card again every time. If
    // the camera comes near the place where it was left, it moves on as well.
    let eye = there(0.0, 0.0, super::eye()).translation;
    let seen = |a: &Transform, b: &Transform, far: f32| a.translation.distance(eye).min(b.translation.distance(eye)) < far + 60.0;
    for (it, mut t) in &mut own {
        let place = (it.0)(it.1, &beat);
        if it.2 == f32::MAX || seen(&place, &t, it.2) {
            t.set_if_neq(place);
        }
    }
    let dt = time.delta_secs().min(0.05);
    for (mut it, mut t) in worn.iter_mut().filter(|it| it.0.left > 0.0) {
        it.left -= dt;
        // Cloth falls slowly, and stays where it comes down.
        if it.at.y > 0.12 {
            it.speed = (it.speed - Vec3::Y * 9.0 * dt) * (1.0 - 0.9 * dt);
            it.turn = (Quat::from_scaled_axis(it.spin * dt) * it.turn).normalize();
            let by = it.speed * dt;
            it.at += by;
        }
        *t = Transform { translation: it.at, rotation: it.turn, scale: Vec3::splat(0.8 * (it.left / 0.5).clamp(0.0, 1.0)) };
    }
    let mains = jets.map(|t| wheels(t)[0].s);
    for (show, mut t) in &mut things {
        match *show {
            Show::Slat(i) => {
                let place = slat_at(i, (tick % ROUND) as f32 + part);
                if seen(&place, &t, SLATS_FAR) {
                    *t = place;
                }
            }
            Show::Case(i) => *t = case_at(i, tick, part),
            Show::Jet(i) => *t = jet::place(jets[i]),
            Show::Lamp(i) => {
                let on = mains.iter().any(|main| (0.0..AHEAD).contains(&(runway::lamp_at(i) - main)));
                let place = t.with_scale(Vec3::splat(f32::from(on)));
                t.set_if_neq(place);
            }
            // It never quite stops, or nobody would see that it is an engine. Faster, its nine blades would flicker in
            // front of the glow: this is less than one and a half of them a second.
            Show::Fan => t.rotate_local_x(time.delta_secs() * (0.8 + 0.2 * turns)),
            Show::Glow => t.scale = Vec3::splat(turns),
            Show::Sock(i) => *t = sock_at(i, turns, now),
        }
    }
}

// ------------------------------------------------------ What is heard and flies

/// What the loudspeakers say, once in a round.
const CALLS: [(f32, &str); 4] =
    [(390.0, "LUGGAGE ON THE BELT"), (890.0, "JET BLAST FROM THE LEFT"), (1580.0, "RAMP BEHIND THE PLANE"), (2090.0, "RUNWAY 18. FINAL APPROACH")];
/// Which of them is about the runway.
const RUNWAY: usize = 3;
/// And every time a jet comes in, to those who are here, between so many seconds before it touches down.
const BEHIND: &str = "TRAFFIC BEHIND YOU\nIT HAS WINGS";
const CALLED: (f32, f32) = (2050.0, 2650.0);
const COMES: (f32, f32) = (-4.0, -3.0);
/// Right before and while that is read, the runway is not announced as well.
const SPOKEN: (f32, f32) = (-6.5, -1.3);

/// Whether the jet can still catch somebody here who goes on like this, so many seconds after it touches down. It is about
/// as high as a car when it is a hundred meters past where it lifts off.
fn catches(t: f32, (here, fast): (f32, f32)) -> bool {
    let left = (LIFTS_OFF - TOUCHDOWN) / ROLLS - t;
    here + fast.max(0.0) * left < LIFTS_OFF + 100.0
}

/// What was in the suitcases.
const CLOTHES: [u32; 5] = [CREAM, MINT, YELLOW, BLUE, 0xF0813A];

/// The front wheels are on the next slat after so many meters, and another shirt has come up after so many.
const RATTLES: f32 = 12.0;
const SHIRTS: f32 = 5.0;

/// What `warn` keeps in mind.
#[derive(Default)]
pub struct Told {
    /// Steps of the round so far.
    was: u32,
    /// Which calls were made, and whether the one about this jet was.
    calls: u8,
    jet: bool,
    /// Bits of the blast that are due.
    gusts: f32,
    /// Meters over the belt, by how fast it runs, and over the lost bags.
    rolled: f32,
    bags: f32,
}

/// Whatever hits a suitcase bumps into it at that moment. Where its clothes come out, if there is one.
fn hit(tick: u32, x: f32, s: f32) -> Option<Transform> {
    let c = (0..CASES).map(|i| case(i, tick)).find(|c| (c.x - x).abs() < c.half_width + 1.6 && (c.s - s).abs() < c.half_length + 6.5)?;
    Some(there(c.x, c.y + 0.7 * c.high, c.s))
}

/// Everything about the airport that is said, heard or thrown up.
pub fn warn(
    mut game: ResMut<Game>,
    mut events: MessageReader<GameEvent>,
    mut play: MessageWriter<Play>,
    mut air: ResMut<Puffs>,
    mut worn: Query<&mut Wash>,
    time: Res<Time>,
    mut told: Local<Told>,
) {
    let w = &game.world;
    if w.road != Road::FinalApproach {
        events.clear();
        return;
    }
    let beat = w.beat(w.tick);
    let was = std::mem::replace(&mut told.was, beat);
    if beat < was {
        *told = Told { was: beat, ..default() };
    }
    if game.film.is_rolling() {
        events.clear();
        return;
    }
    let (x, here) = w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s));
    // How loud something is that far away along the road, and from which side it comes.
    let faint = |away: f32, near: f32| 1.0 / (1.0 + away.abs() / near);
    let side = |from: f32, away: f32| (from - x) / (3.0 + away.abs() * 0.3);
    for GameEvent(event) in events.read() {
        let (place, fast, away) = match event {
            Event::Bump(_) if w.foot.is_none() => (hit(beat, w.car.x, w.car.s), w.car.speed, 0.0),
            // The rules say the same of a case as of a barrier, and those are far away from it.
            Event::BallBarrier => (hit(beat, w.ball.pos.x, w.ball.pos.s), w.ball.vel.s, w.ball.pos.s - here),
            _ => continue,
        };
        if let Some(place) = place.filter(|_| away.abs() < 300.0) {
            fling(&mut worn, &mut air, 9, place.translation, place.rotation * v(0.0, 6.0, -fast * 0.6));
            dust(&mut air, place, Vec2::new(0.6, 1.0), 6, CREAM);
            play.write(Play(shots::clatter(true).placed(side(0.0, away), faint(away, 40.0))));
        }
    }
    let passed = beat.wrapping_sub(was);
    if passed == 0 || passed > TICK_RATE {
        return;
    }
    let old = beat - passed;

    // What the tires go over: slats, which rattle, and suitcases that somebody still looks for.
    let car = &w.car;
    let rolls = w.phase == Phase::Playing && w.foot.is_none() && car.x.abs() < MIDDLE && (0.0..0.05).contains(&(car.fall.y - ROAD.floor(car.x, car.s)));
    let far = |fast: f32| fast.abs() * passed as f32 / TICK_RATE as f32;
    if rolls && (BELT.0..BELT.1).contains(&car.s) {
        told.rolled += far(car.speed - SLATS);
        if told.rolled > RATTLES {
            // Never more than one at a time, however long the picture took.
            told.rolled %= RATTLES;
            play.write(Play(shots::trundle().placed(0.0, 0.55)));
        }
    }
    if rolls && (BAGS.0..BAGS.1).contains(&car.s) {
        told.bags += far(car.speed);
        if told.bags > SHIRTS {
            told.bags %= SHIRTS;
            // To the sides, or they would fly in front of the camera.
            let side = air.any_way().x.signum() * 0.8;
            let back = there(car.x + side, 0.3, car.s - 1.6);
            fling(&mut worn, &mut air, 2, back.translation, back.rotation * v(side * 5.0, 3.2, -car.speed * 0.5));
            play.write(Play(shots::flap().placed(side * 0.4, 0.8)));
        }
    }

    // The engine on test. Its mouth is on the left, beside the road.
    let mouth = apron::MOUTH;
    let away = mouth.2 - here;
    let (loud, from) = (faint(away, 70.0), side(mouth.0, away));
    if away.abs() < 420.0 {
        if spool(old) == 0.0 && spool(beat) > 0.0 {
            play.write(Play(shots::spool().placed(from, loud)));
        }
        if wind(mouth.2, old) == 0.0 && wind(mouth.2, beat) > 0.0 {
            play.write(Play(shots::hiss().placed(from, loud)));
        }
        told.gusts += time.delta_secs().min(0.05) * 30.0 * wind(mouth.2, beat);
        while told.gusts >= 1.0 {
            told.gusts -= 1.0;
            let (way, turn) = (air.any_way(), air.chance() * PI);
            // Spreads over all of the road where the rules say it blows.
            let half = (BLAST.1 - BLAST.0) / 2.0;
            let place = there(mouth.0 + 0.5, mouth.1 + way.y * 0.9, mouth.2 + way.z);
            air.throw(Puff {
                at: place.translation,
                speed: place.rotation * v(34.0 + 5.0 * way.x, -1.2 + way.y, way.x * half * 0.9),
                drag: 0.3,
                span: 1.0,
                size: (0.3, 1.5),
                color: CREAM,
                solid: 0.32,
                turn,
                ..default()
            });
        }
    }

    // The jet: heard before it is seen, and it leaves smoke where it touches down.
    let (then, t) = (since_touch(old), since_touch(beat));
    let crosses = |at: f32| then < at && t >= at;
    let away = here - here.clamp(TOUCHDOWN - 120.0, LIFTS_OFF + 180.0);
    if crosses(COMES.0) && away.abs() < 700.0 {
        play.write(Play(shots::jet().placed(side(0.0, 0.0), faint(away, 130.0))));
    }
    if crosses(0.0) && (TOUCHDOWN - here).abs() < 400.0 {
        let away = TOUCHDOWN - here;
        play.write(Play(shots::touchdown().placed(side(0.0, away), faint(away, 80.0))));
        for x in [-TRACK, TRACK] {
            dust(&mut air, there(x, 0.0, TOUCHDOWN), Vec2::new(0.7, 1.8), 14, 0xDADCE4);
        }
    }

    let fast = if w.foot.is_none() { w.car.velocity_s() } else { 0.0 };
    let near = (CALLED.0..CALLED.1).contains(&here) && catches(t, (here, fast));
    if !(COMES.0..COMES.1).contains(&t) {
        told.jet = false;
    }
    let playing = w.phase == Phase::Playing && !game.paused;
    let words = if near && (COMES.0..COMES.1).contains(&t) {
        (!told.jet).then_some((None, BEHIND))
    } else {
        let quiet = |i: usize| i == RUNWAY && near && (SPOKEN.0..SPOKEN.1).contains(&t);
        CALLS.iter().enumerate().find(|(i, (s, _))| told.calls & 1 << i == 0 && (*s..*s + 40.0).contains(&here) && !quiet(*i)).map(|(i, call)| (Some(i), call.1))
    };
    if playing && let Some((which, words)) = words {
        match which {
            Some(i) => told.calls |= 1 << i,
            None => told.jet = true,
        }
        play.write(Play(shots::ding()));
        game.say(words, 1.7);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::on_road;
    use sim::{Ball, Input, Mode, World};

    /// Suitcases stand still on the belt that carries them, and slats never leave it.
    #[test]
    fn slats_carry_the_cases() {
        for tick in (0..ROUND).step_by(7) {
            for i in 0..SLOTS {
                let (a, b) = (slat_at(i, tick as f32), slat_at(i, tick as f32 + 1.0));
                let s = on_road(ROAD, a.translation, 660.0).1;
                assert!(s > BELT.0 - 0.01 && s < BELT.1 + 0.01);
                assert!(a.translation.distance(b.translation) < 0.06 || a.scale.x < 0.05);
            }
            for i in 0..CASES {
                let s = on_road(ROAD, case_at(i, tick, 0.0).translation, 660.0).1;
                let near = |tick: u32| (0..SLOTS).map(|k| (on_road(ROAD, slat_at(k, tick as f32).translation, 660.0).1 - s).abs()).fold(f32::MAX, f32::min);
                assert!(near(tick) < 0.02, "case {i} at step {tick}: {} m from a slat", near(tick));
            }
        }
    }

    /// Everything that can be hit fits into what the rules know of it.
    #[test]
    fn a_case_is_as_big_as_the_rules_say() {
        let c = case(0, TICK_RATE * 3);
        let (low, high) = hall::suitcase(CREAM).bounds();
        assert!(low.y > -0.01 && (high.y - c.high).abs() < 0.05 && c.x.abs() + c.half_width < MIDDLE);
        assert!((high.x - c.half_width).abs() < 0.05 && (high.z - c.half_length).abs() < 0.05);
    }

    /// A ball that runs into a suitcase is told of as `warn` expects it, and a barrier is not taken for one.
    #[test]
    fn a_ball_opens_a_suitcase() {
        let tick = 3 * TICK_RATE;
        let c = case(0, tick);
        let mut w = World::with_mode(1, 100_000.0, Mode::Golf).with_road(ROAD);
        w.show_intro();
        (w.phase, w.tick, w.car.s) = (Phase::Playing, tick, c.s - 60.0);
        w.ball = Ball { teed: false, ..Ball::resting_at(c.x, c.s - 6.0) };
        w.ball.vel.s = 40.0;
        let opened = (0..TICK_RATE).any(|_| {
            let mut events = Vec::new();
            w.step(Input::default(), &mut events);
            events.iter().any(|e| matches!(e, Event::BallBarrier)) && hit(w.tick, w.ball.pos.x, w.ball.pos.s).is_some()
        });
        assert!(opened, "{:?}", w.ball);
        assert!(hit(tick, sim::HALF_ROAD, c.s).is_none());
    }

    /// Socks hang in a calm, and point away from the engine in the wind.
    #[test]
    fn socks_show_the_wind() {
        let tip = |turns: f32| {
            let place = sock_at(0, turns, 0.0);
            place.rotation.inverse() * Vec3::ZERO + there(0.0, 0.0, apron::SOCKS[0]).rotation.inverse() * (place * v(5.0, 0.0, 0.0) - place.translation)
        };
        assert!(tip(0.0).y < -4.5 && tip(1.0).x > 4.5 && tip(1.0).y > -1.0);
    }
}
