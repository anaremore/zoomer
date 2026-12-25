//! What moves at the airport, and what is said and heard of it. Everything is where the rules say, at every step the
//! same for everybody.

use std::f32::consts::PI;

use bevy::{light::NotShadowCaster, prelude::*};
use sim::{
    Event, Phase, Road, TICK_RATE,
    airport::{BELT, BLAST, CASES, LIFTS_OFF, MIDDLE, ROUND, SLATS, TOUCHDOWN, TRACK, case, since_touch, spool, wheels, wind},
};

use super::{BLUE, CREAM, MINT, PAINT, YELLOW, jet, props, there, v};
use crate::{
    Game,
    art::{Ink, Shape},
    audio::{GameEvent, Play, shots},
    epic::puffs::{Puff, Puffs},
    scene::Ground,
    studio::shows::{bits, dust},
};

#[derive(Component, Clone, Copy)]
pub enum Show {
    Slat(usize),
    Case(usize),
    Jet(usize),
    /// A lamp in the middle of the runway.
    Lamp(usize),
    Fan,
    Glow,
    Sock(usize),
}

const SLOTS: usize = 24;
/// The lamps are on while the main wheels are no further behind them than this.
const AHEAD: f32 = 250.0;

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let mut spawn = |mesh: Handle<Mesh>, place: Transform, show: Show, shadow: bool| {
        let mut it = commands.spawn((tag.clone(), Mesh3d(mesh), MeshMaterial3d(ink.clone()), place, show));
        if !shadow {
            it.insert(NotShadowCaster);
        }
    };
    let mut add = |shape: Shape| meshes.add(shape.build());
    let slat = add(props::slat());
    for i in 0..SLOTS {
        spawn(slat.clone(), slat_at(i, 0.0), Show::Slat(i), false);
    }
    for i in 0..CASES {
        let place = case_at(i, 0, 0.0);
        spawn(add(props::suitcase(props::COLORS[i % props::COLORS.len()])), place, Show::Case(i), true);
    }
    let plane = add(jet::jet());
    for (i, t) in [0.0, -24.0].into_iter().enumerate() {
        spawn(plane.clone(), jet::place(t), Show::Jet(i), true);
    }
    let lamp = add(props::lamp());
    for i in 0..props::LAMPS {
        spawn(lamp.clone(), there(0.0, 0.0, props::lamp_at(i)).with_scale(Vec3::ZERO), Show::Lamp(i), false);
    }
    let (x, y, s) = props::MOUTH;
    spawn(add(props::fan()), there(x - 0.55, y, s), Show::Fan, false);
    spawn(add(props::glow()), there(x - 1.2, y, s).with_scale(Vec3::ZERO), Show::Glow, false);
    let sock = add(props::sock());
    for i in 0..props::SOCKS.len() {
        spawn(sock.clone(), sock_at(i, 0.0, 0.0), Show::Sock(i), true);
    }
}

/// `steps` is the time in steps of the rules, with what has passed since the last one.
fn slat_at(i: usize, steps: f32) -> Transform {
    let long = BELT.1 - BELT.0;
    let ran = (steps * SLATS / TICK_RATE as f32 + long * i as f32 / SLOTS as f32).rem_euclid(long);
    // Comes out of the floor at one end, and goes into it at the other.
    let size = (ran.min(long - ran) / 1.5).min(1.0);
    there(0.0, PAINT * 1.6, BELT.0 + ran).with_scale(v(size, 1.0, size))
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
    there(props::SOCK.0, props::SOCK.1, props::SOCKS[i]) * Transform::from_rotation(Quat::from_rotation_y(round) * Quat::from_rotation_z(-hangs))
}

pub fn animate(time: Res<Time>, game: Res<Game>, mut things: Query<(&Show, &mut Transform)>) {
    let w = &game.world;
    if w.road != Road::FinalApproach || game.paused {
        return;
    }
    let now = time.elapsed_secs();
    let (tick, part) = jet::clock(w);
    let (turns, jets) = (spool(tick), jet::times(w));
    let mains = jets.map(|t| wheels(t)[0].s);
    for (show, mut t) in &mut things {
        match *show {
            Show::Slat(i) => *t = slat_at(i, (tick % ROUND) as f32 + part),
            Show::Case(i) => *t = case_at(i, tick, part),
            Show::Jet(i) => *t = jet::place(jets[i]),
            Show::Lamp(i) => {
                let on = mains.iter().any(|main| (0.0..AHEAD).contains(&(props::lamp_at(i) - main)));
                t.scale = Vec3::splat(f32::from(on));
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
/// And every time a jet comes in, to those who are here, between so many seconds before it touches down.
const BEHIND: &str = "TRAFFIC BEHIND YOU\nIT HAS WINGS";
const CALLED: (f32, f32) = (2050.0, 2650.0);
const COMES: (f32, f32) = (-4.0, -3.0);

/// What was in the suitcases.
const CLOTHES: [u32; 5] = [CREAM, MINT, YELLOW, BLUE, 0xF0813A];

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
    time: Res<Time>,
    mut told: Local<Told>,
) {
    let w = &game.world;
    if w.road != Road::FinalApproach {
        events.clear();
        return;
    }
    let was = std::mem::replace(&mut told.was, w.tick);
    if w.tick < was {
        *told = Told { was: w.tick, ..default() };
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
            Event::Bump(_) if w.foot.is_none() => (hit(w.tick, w.car.x, w.car.s), w.car.speed, 0.0),
            // The rules say the same of a case as of a barrier, and those are far away from it.
            Event::BallBarrier => (hit(w.tick, w.ball.pos.x, w.ball.pos.s), w.ball.vel.s, w.ball.pos.s - here),
            _ => continue,
        };
        if let Some(place) = place.filter(|_| away.abs() < 300.0) {
            bits(&mut air, place.translation, 20, v(1.6, 1.5, 1.6), place.rotation * v(0.0, 6.0, -fast * 0.5), &CLOTHES, 0.42);
            play.write(Play(shots::clatter(true).placed(side(0.0, away), faint(away, 40.0))));
        }
    }
    let passed = w.tick.wrapping_sub(was);
    if passed == 0 || passed > TICK_RATE {
        return;
    }
    let old = w.tick - passed;

    // The engine on test. Its mouth is on the left, beside the road.
    let mouth = props::MOUTH;
    let away = mouth.2 - here;
    let (loud, from) = (faint(away, 70.0), side(mouth.0, away));
    if away.abs() < 420.0 {
        if spool(old) == 0.0 && spool(w.tick) > 0.0 {
            play.write(Play(shots::spool().placed(from, loud)));
        }
        if wind(mouth.2, old) == 0.0 && wind(mouth.2, w.tick) > 0.0 {
            play.write(Play(shots::hiss().placed(from, loud)));
        }
        told.gusts += time.delta_secs().min(0.05) * 30.0 * wind(mouth.2, w.tick);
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
    let (then, t) = (since_touch(old), since_touch(w.tick));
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

    let comes = (COMES.0..COMES.1).contains(&t);
    let playing = w.phase == Phase::Playing && !game.paused;
    let words = if !comes {
        told.jet = false;
        CALLS.iter().enumerate().find(|(i, (s, _))| told.calls & 1 << i == 0 && (*s..*s + 40.0).contains(&here)).map(|(i, call)| (Some(i), call.1))
    } else {
        (!told.jet && (CALLED.0..CALLED.1).contains(&here)).then_some((None, BEHIND))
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

    const ROAD: Road = Road::FinalApproach;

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
        let (low, high) = props::suitcase(CREAM).bounds();
        assert!(low.y > -0.01 && (high.y - c.high).abs() < 0.05 && c.x.abs() + c.half_width < MIDDLE);
        assert!((high.x - c.half_width).abs() < 0.05 && (high.z - c.half_length).abs() < 0.05);
    }

    /// A ball that runs into a suitcase is told of as `warn` expects it, and a barrier is not taken for one.
    #[test]
    fn a_ball_opens_a_suitcase() {
        let tick = 3 * TICK_RATE;
        let c = case(0, tick);
        let mut w = World::with_mode(1, 100_000.0, Mode::Golf).with_road(ROAD);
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
            place.rotation.inverse() * Vec3::ZERO + there(0.0, 0.0, props::SOCKS[0]).rotation.inverse() * (place * v(5.0, 0.0, 0.0) - place.translation)
        };
        assert!(tip(0.0).y < -4.5 && tip(1.0).x > 4.5 && tip(1.0).y > -1.0);
    }
}
