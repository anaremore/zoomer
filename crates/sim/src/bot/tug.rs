//! How it pushes the giant ball: straight at it, and around it if it is on the wrong side. Without any tactics so far.

use super::*;
use super::pursuit::{Aim, facing, go};
use crate::tug::{RADIUS, Tug, way};

pub(super) fn decide(w: &World, tug: &Tug) -> Input {
    if w.crashed > 0.0 || w.foot.is_some() {
        return Input::default();
    }
    let (car, ball, mine) = (&w.car, tug.shown(), way(w.me.into()));
    let nose = car.kind.spec().half_length;
    // How far the ball is ahead, the way we push.
    let ahead = (ball.s - car.s) * mine;
    let right_way = facing(car) == mine;
    if ahead > nose + 0.5 && right_way {
        return push(w, tug, mine);
    }
    // Past it with room to spare, and far enough to turn round behind it.
    let side = if car.x > ball.x && ball.x < 3.0 || ball.x < -3.0 { 1.0 } else { -1.0 };
    let room = ball.x + side * (RADIUS + 2.6);
    let back = ahead < if right_way { nose + 0.5 } else { nose + 16.0 };
    let line = (ahead.abs() < nose + 14.0).then_some((room, 0.3));
    go(w, &Aim { way: if back { -mine } else { mine }, line, most: if back { 24.0 } else { 14.0 } })
}

/// Full gas, at a point on the ball a little off its middle: so that it rolls back to the middle of the road.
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
    Input { steer, throttle: 1.0, ..Input::default() }
}
