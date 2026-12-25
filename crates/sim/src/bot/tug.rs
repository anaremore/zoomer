//! How it pushes the giant ball: straight at it, and around it if it is on the wrong side. Without any tactics so far.

use super::*;
use super::pursuit::{Aim, facing, go};
use crate::tug::{MIDDLE, RADIUS, Tug, way};

/// Seconds that it takes to turn round in front of a ball that rolls this way.
const ROUND: f32 = 4.0;
/// How far behind the middle they wait for the next ball.
const WAITS: f32 = 15.0;

pub(super) fn decide(w: &World, tug: &Tug) -> Input {
    if w.crashed > 0.0 || w.foot.is_some() {
        return Input::default();
    }
    let (car, ball, mine) = (&w.car, tug.shown(), way(w.me.into()));
    let spec = car.kind.spec();
    let nose = spec.half_length;
    if tug.game.over.is_some() {
        return Input { brake: f32::from(car.speed > 0.5), ..Input::default() };
    }
    if tug.game.is_up(w.tick) && let Some(waits) = wait(w, mine) {
        return waits;
    }
    // How far the ball is ahead, the way we push, and how fast it comes.
    let (ahead, comes) = ((ball.s - car.s) * mine, -ball.vs * mine);
    let right_way = facing(car) == mine;
    // Enough room for the nose to swing round to it. Whoever backs up already does it for long enough.
    let aside = (car.x - ball.x).abs();
    let backs = car.split().0 < -0.5;
    let room = if aside < 1.5 { 0.5 } else if backs { 2.0 + 1.3 * aside } else { 0.7 * (aside - 1.0) };
    if right_way && ahead > nose + room {
        return push(w, tug, mine);
    }
    let clear = aside > RADIUS + spec.half_width + 0.2;
    if right_way && ahead > -9.0 && comes < 7.0 && car.speed < 12.0 && (clear || ahead > 0.0) {
        // It has slipped past. Backing up is much quicker than a loop, and the tail stays away from the ball.
        let off = wrap(car.heading() - if mine < 0.0 { PI } else { 0.0 });
        let away = if ahead < nose + 0.5 && !clear { (car.x - ball.x).sign() * mine * 0.25 } else { 0.0 };
        return Input { brake: 1.0, steer: ((off + away) * 1.5).clamp(-1.0, 1.0), ..Input::default() };
    }
    // Past it with room to spare, and far enough to turn round before it is there.
    let side = if car.x > ball.x && ball.x < 3.0 || ball.x < -3.0 { 1.0 } else { -1.0 };
    let room = ball.x + side * (RADIUS + 2.6);
    // Whoever is halfway round goes on with it.
    let turns = car.heading().cosine().abs() < 0.9;
    let lead = nose + if turns { 4.0 } else { 14.0 + comes.max(0.0) * ROUND };
    let back = ahead < if right_way { nose + 0.5 } else { lead };
    // And in line with it by then.
    let line = if ahead.abs() < nose + 14.0 { Some((room, 0.3)) } else { Some((ball.x, 0.1)).filter(|_| ahead > 0.0) };
    // Slow enough at the end of it to swing round there and not much later.
    let most = if back { (2.0 * 9.0 * (lead - ahead).max(0.0) + (14.0 + comes.max(0.0)).squared()).sqrt() } else { 14.0 };
    go(w, &Aim { way: if back { -mine } else { mine }, line, most })
}

/// On one's own half, facing the middle, until the ball is down. None for whoever has to turn round first.
fn wait(w: &World, mine: f32) -> Option<Input> {
    let left = (MIDDLE - w.car.s) * mine - WAITS;
    if left < 0.0 || facing(&w.car) != mine {
        return None;
    }
    if left < 2.0 {
        return Some(Input { brake: f32::from(w.car.speed > 0.5), ..Input::default() });
    }
    // Side by side, not in line.
    let line = Some((if w.me / 2 == 0 { 1.85 } else { -1.85 } * mine, 0.2));
    Some(go(w, &Aim { way: mine, line, most: (2.0 * 7.0 * left).sqrt() }))
}

/// At a point on the ball a little off its middle, so that it rolls back to the middle of the road.
fn push(w: &World, tug: &Tug, mine: f32) -> Input {
    let (car, ball) = (&w.car, tug.shown());
    // With somebody else on our side, everybody takes one half.
    let others = |b: &Body| (b.s - ball.s) * mine < 0.0 && (b.s - ball.s).abs() < 14.0;
    let mate = w.seen_rivals().filter(others).any(|b| b.yaw.cosine() * mine > 0.5 && b.x != car.x);
    let half = if mate { (car.x - ball.x).sign() * 1.0 } else { 0.0 };
    let to = ball.x + (ball.x * 0.25 + ball.vx * 0.3).clamp(-0.9, 0.9) + half;
    let (dx, ds) = (to - car.x, (ball.s - car.s) * mine);
    // The angle to it, seen by somebody who drives that way.
    let angle = wrap(dx.angle_over(ds.max(2.0)) - wrap(car.heading() - if mine < 0.0 { PI } else { 0.0 }) * mine);
    let steer = car.steer_for(angle * mine * 3.0, w.weather);
    // Whoever rams it bounces off, and then nobody pushes.
    let gap = (ds - RADIUS - car.kind.spec().half_length).max(0.0);
    // But one that comes at us is stopped best that way.
    let along = ball.vs * mine;
    let most = if along < -3.0 { f32::MAX } else { along.max(0.0) + 6.0 + gap * 0.6 };
    let brake = ((car.speed - most) * 0.2).clamp(0.0, 1.0);
    let boost = gap < 1.0 && w.boost > 0.2;
    Input { steer, throttle: f32::from(brake <= 0.0), brake, boost, ..Input::default() }
}
