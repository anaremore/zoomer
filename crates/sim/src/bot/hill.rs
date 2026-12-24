//! The bot on the hill, where there is no engine: it looks for the line that costs the least speed, and brakes
//! no more than the bends ask for.

use super::*;
use crate::downhill;

const STEPS: usize = 30;
/// Room between the car and the ball while it waits for a good swing.
const PATIENCE: f32 = 13.0;
/// Meeting the ball any slower only pushes it along, at a stroke a second.
const WORTH_IT: f32 = 9.0;

/// Something in the way: across, along, how fast both change, half as wide and long, and seconds it costs.
struct Thing {
    x: f32,
    s: f32,
    vx: f32,
    vs: f32,
    half_width: f32,
    half_length: f32,
    pain: f32,
}

pub(super) fn decide(w: &World) -> Input {
    let car = &w.car;
    let off = wrap(car.heading());
    if car.is_overturned() && car.speed.abs() < 2.0 {
        return Input { door: true, ..Input::default() };
    }
    if car.speed.abs() < 2.0 && w.clock > 6.0 && (off.abs() > 1.0 || w.touched > 0.0 || w.tick / TICK_RATE % 6 == 5) {
        // Against a wall, or the wrong way round. Somebody gives it a push.
        return Input { door: true, throttle: 1.0, ..Input::default() };
    }
    if off.abs() > 1.9 {
        // Rolling backwards. That leads nowhere good.
        return Input { brake: 1.0, handbrake: car.speed.abs() > 6.0, steer: -off.sign(), door: car.speed.abs() < 3.0, ..Input::default() };
    }
    let golf = w.mode == Mode::Golf;
    let past = car.s + car.kind.spec().half_length - w.ball.pos.s;
    // It has gone by, and comes along in a moment.
    let waits = golf && past > -1.0 && w.ball.pos.s < COURSE_LENGTH;
    let line = line(w, waits);
    let speed = car.speed.max(3.0);
    let rate = sideways(car.kind, speed, car.velocity_x(), car.x, line) / speed;
    let bend = w.road.curvature(car.s + car.speed * 0.1) * w.road.gain(car.x, car.s);
    let steer = car.steer_for(rate + bend * car.speed, w.weather);

    let mut most = fastest(w);
    if golf && !waits && !w.ball.teed {
        let (gap, faster) = (-past - BALL_RADIUS, car.speed - w.ball.vel.s);
        // It will be slower soon, and then a hit is worth its stroke.
        if faster > 0.0 && faster < WORTH_IT && gap < PATIENCE + faster * 1.5 && w.ball.vel.s > downhill::FLOW + 1.0 {
            most = most.min(w.ball.vel.s - 1.0);
        }
    }
    if waits || golf && car.s > COURSE_LENGTH - 110.0 {
        most = most.min(if car.s > COURSE_LENGTH - 60.0 { 6.0 } else { 13.0 });
    }
    let over = car.speed - most;
    Input {
        steer,
        throttle: f32::from(over < 0.0),
        brake: if over > 0.0 { (0.3 + over * 0.25).min(1.0) } else { 0.0 },
        boost: over < -4.0 && w.twist == Some(Twist::FullTank),
        ..Input::default()
    }
}

/// As fast as it may be here for the bends ahead.
fn fastest(w: &World) -> f32 {
    let spec = w.weather.on(w.car.kind.spec());
    let bike = w.car.kind.is_bike();
    let share = if bike { 0.66 } else { 0.86 };
    // The hill pulls against the brakes, and only the handbrake is left when they are gone.
    let stops = if w.twist == Some(Twist::NoBrakes) { 0.5 } else { (spec.grip * 0.9 - 3.0).min(if bike { 6.0 } else { 9.0 }) };
    let mut most = f32::MAX;
    for i in 0..18 {
        let ahead = i as f32 * 10.0;
        let bend = w.road.curvature(w.car.s + ahead).abs();
        if bend > 0.0 {
            most = most.min((share * spec.grip / bend + 2.0 * stops * (ahead - 6.0).max(0.0)).sqrt());
        }
    }
    most
}

/// The line across the road that should cost the least time.
fn line(w: &World, waits: bool) -> f32 {
    let car = &w.car;
    let spec = car.kind.spec();
    let seconds = STEPS as f32 * TICK;
    let near = |s: f32| s > car.s - 12.0 && s < car.s + car.speed.max(12.0) * seconds + 15.0;
    let mut things: Vec<Thing> = downhill::BALES
        .iter()
        .enumerate()
        .filter(|(i, b)| near(b.1) && !w.is_strewn(*i))
        .map(|(_, &(x, s))| Thing { x, s, vx: 0.0, vs: 0.0, half_width: downhill::BALE, half_length: 0.8, pain: 2.2 })
        .collect();
    let traffic = (0..w.traffic.vehicles.len()).filter_map(|i| w.vehicle(i)).filter(|b| (b.s - car.s).abs() < 330.0);
    let body = |b: Body, pain: f32| Thing { x: b.x, s: b.s, vx: b.vx, vs: b.vs, half_width: b.half_width, half_length: b.half_length, pain };
    things.extend(traffic.map(|b| body(b, 7.0)));
    things.extend(w.solid_rivals().filter(|b| (b.s - car.s).abs() < 40.0).map(|b| body(b, 0.7)));
    if car.kind.is_bike() {
        // They come down too hard from there.
        things.extend(downhill::RAMPS.iter().filter(|r| near(r.lip)).map(|r| Thing {
            x: 0.0, s: r.lip, vx: 0.0, vs: 0.0, half_width: studio::SIDES.1, half_length: 1.0, pain: 1.5,
        }));
    }
    let giants: Vec<Vec<downhill::Giant>> = if w.twist == Some(Twist::Fore) {
        let near = |g: &downhill::Giant| (g.s - car.s).abs() < 220.0;
        (0..STEPS).map(|i| downhill::giants(w.tick + ((i + 1) as f32 * TICK * TICK_RATE as f32) as u32).filter(near).collect()).collect()
    } else {
        Vec::new()
    };
    let golf = w.mode == Mode::Golf && !waits;
    let meets = golf.then(|| {
        let mut ball = w.ball;
        let gap = (ball.pos.s - car.s - spec.half_length).max(0.0);
        let left = (gap / (car.speed - ball.vel.s).max(5.0)).min(4.0);
        for _ in 0..(left * 30.0) as usize {
            ball.step(w.road, 1.0 / 30.0);
        }
        (ball.pos.x, left)
    });
    // Out of the way of a ball that comes from behind.
    let avoid = waits.then(|| if w.ball.pos.x > 0.0 { -7.5 } else { 7.5 });
    let edge = HALF_ROAD - spec.half_width - 0.3;
    let cost = |line: f32| {
        let (mut x, mut s, mut vx, v) = (car.x, car.s, car.velocity_x(), car.speed.max(4.0));
        let mut cost = (line - car.x).abs() * 0.012;
        let mut met = vec![false; things.len()];
        let (mut tipped, mut lands) = (0.0_f32, 0.0);
        for step in 0..STEPS {
            let now = (step + 1) as f32 * TICK;
            vx += sideways(car.kind, v, vx, x, line) * TICK;
            x += vx * TICK;
            let gain = w.road.gain(x, s);
            let from = s;
            s += v * gain * TICK;
            if !car.kind.is_bike() && now > lands {
                tipped = tipped.max(tips(w.road, x, s, spec.half_width));
                if let Some(lip) = w.road.over_lip(x, from, s) {
                    tipped = tipped.max(tips(w.road, x, lip, spec.half_width));
                    lands = now + 1.0;
                }
            }
            // The inside of a bend is shorter.
            cost -= (gain - 1.0) * TICK * 0.7;
            // The further off, the more chance to think of something better.
            let fades = 1.0 / (1.0 + now * 0.3);
            if x.abs() + spec.half_width > ROUGH {
                cost += 0.12 * fades;
            }
            for (o, met) in things.iter().zip(&mut met).filter(|(_, met)| !**met) {
                let (dx, ds) = (o.x + o.vx * now - x, o.s + o.vs * now - s);
                let step = (v - o.vs).abs() * TICK * 0.5;
                if ds.abs() < o.half_length + spec.half_length + step && dx.abs() < o.half_width + spec.half_width + 0.35 {
                    *met = true;
                    cost += o.pain * fades;
                }
            }
            if let Some(giants) = giants.get(step) {
                let hit = giants.iter().any(|g| {
                    (g.s - s).abs() < downhill::GIANT + spec.half_length + 0.8 && (g.x - x).abs() < downhill::GIANT + spec.half_width + 0.4
                });
                cost += if hit { 1.4 * fades } else { 0.0 };
            }
        }
        if let Some((at, left)) = meets {
            cost += (line - at).abs() * 0.5 / (1.0 + left);
        }
        cost + tipped + avoid.map_or(0.0, |at| (line - at).abs() * 0.1)
    };
    let mut best = (f32::MAX, 0.0);
    let mut consider = |line: f32| {
        let line = line.clamp(-edge, edge);
        let cost = cost(line);
        if cost < best.0 {
            best = (cost, line);
        }
    };
    (-12..=12).for_each(|i| consider(i as f32));
    consider(car.x);
    if let Some((at, _)) = meets {
        (-2..=2).for_each(|i| consider(at + i as f32 * 0.35));
    }
    best.1
}
