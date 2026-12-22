//! A simple player, used to check that courses can be finished and to demo them.

use crate::*;

pub fn drive(w: &World) -> Input {
    if let Some(walker) = &w.foot {
        return walk(w, walker);
    }
    if w.disabled() && w.crashed <= 0.0 {
        let stopped = w.car.speed.abs() < 1.0;
        return Input { door: stopped, brake: f32::from(w.car.speed > 1.0), handbrake: true, ..Input::default() };
    }
    let car = &w.car;
    let spec = car.kind.spec();
    let golf = w.mode == Mode::Golf;
    let ball = &w.ball;

    // The ball has to be hit from behind, so go back past it first if need be.
    let facing_back = car.yaw.cos() < 0.0;
    let run_up = if facing_back { 100.0 } else { 6.0 };
    let going_back = golf && car.s > (ball.pos.s - run_up).max(ROAD_START + 25.0);
    let way = if going_back { -1.0 } else { 1.0 };
    let base = if going_back { std::f32::consts::PI } else { 0.0 };
    // Distance in front, measured the way the car wants to go.
    let to_ball = (ball.pos.s - car.s) * way;
    let playing = golf && !going_back;

    // Where across the road to meet the ball so it goes furthest.
    let mut aim = ball.pos.x;
    if playing && to_ball < 170.0 {
        let mut best = f32::MIN;
        for i in -4..=4 {
            let offset = i as f32 * 0.3;
            let mut c = *car;
            (c.yaw, c.drift, c.spin) = (0.0, 0.0, 0.0);
            c.speed = c.speed.max(ball.vel.s + 10.0);
            c.x = ball.pos.x + offset;
            c.s = ball.pos.s - spec.half_length - BALL_RADIUS + 0.02;
            let Some((after, _)) = touch(&c, ball, false) else { continue };
            let (path, end) = predict(after, w.road, 3.5);
            let there = path.last().map_or(0.0, |p| p.s.min(COURSE_LENGTH) - p.x.abs() * 0.5);
            let score = there - offset.abs() * 4.0 + if end == BallEvent::Holed { 500.0 } else { 0.0 };
            if score > best {
                (best, aim) = (score, c.x);
            }
        }
    }

    // Steer for the ball when close, otherwise for the emptiest nearby line.
    let edge = HALF_ROAD - 1.4;
    let others: Vec<(Body, bool)> = (0..w.traffic.vehicles.len())
        .filter(|&i| w.loose_at(i).is_some() || (w.traffic.position(i, w.time) - car.s).abs() < 260.0)
        .filter_map(|i| Some((w.vehicle(i)?, spec.can_ram(w.traffic.vehicles[i].kind))))
        .collect();
    let mut line = (f32::MAX, car.x);
    for i in -21..=21 {
        let x = i as f32 * 0.55;
        let mut cost = (x - car.x).abs() * 0.5;
        // Keep to the side that goes this way.
        cost += if x * way < 0.0 { 2.0 } else { 0.0 };
        // The shoulder is slow, so it is only for getting at the ball or out of trouble.
        cost += if x.abs() + spec.half_width * 0.5 > ROUGH - 0.3 { 20.0 } else { 0.0 };
        if playing {
            cost += (x - aim).abs() * if to_ball < 70.0 { 12.0 } else if to_ball < 160.0 { 5.0 } else { 0.4 };
        } else if golf && (0.0..60.0).contains(&to_ball) && (x - ball.pos.x).abs() < 3.0 {
            // Going back for it: don't knock it the wrong way.
            cost += 40.0;
        }
        for &(v, soft) in &others {
            let ahead = (v.s - car.s) * way;
            let (hw, hl) = (v.half_width, v.half_length);
            if ahead < -hl - 4.0 || ahead > 230.0 {
                continue;
            }
            let closing = (car.speed - v.vs * way).max(1.0);
            let seconds = ((ahead - hl - 3.0) / closing).max(0.0);
            // Skip anything behind the ball's meeting point once it is close.
            if seconds < 3.5 && (v.x - x).abs() < hw + spec.half_width + 0.35 {
                let fear = if soft { 8.0 } else { 60.0 };
                cost += fear / (seconds + 0.4);
            }
        }
        if cost < line.0 {
            line = (cost, x);
        }
    }
    let target = line.1.clamp(-edge, edge);
    // Cross the road at up to 8 m/s sideways.
    let most = (8.0 / car.speed.max(1.0)).clamp(0.16, 0.5);
    let want_yaw = ((target - car.x) * 0.3 * most).clamp(-most, most) * way;
    let off = wrap(base + want_yaw - car.yaw);

    // Nose to nose with something: back off before trying again.
    let (sin, cos) = car.heading().sin_cos();
    let clear = if car.speed < 0.0 { 9.0 } else { 1.5 };
    let blocked = car.speed < 3.0 && others.iter().any(|(b, _)| {
        let (dx, ds) = (b.x - car.x, b.s - car.s);
        let ahead = dx * sin + ds * cos;
        (0.0..spec.half_length + b.half_length + clear).contains(&ahead)
            && (dx * cos - ds * sin).abs() < spec.half_width + b.half_width
    });
    if blocked {
        return Input { steer: -off.signum(), brake: 1.0, ..Input::default() };
    }
    if off.abs() > 1.0 {
        return turn_round(car, off);
    }

    // Turn with the road, plus whatever it takes to reach the chosen line.
    let bend = w.road.curvature(car.s + way * car.speed * 0.1) * way;
    let steer = car.steer_for(off * 3.0 + bend * car.speed);

    // Near the end, arrive at the speed that rolls the ball just past the hole.
    let mut want_speed = f32::MAX;
    let to_hole = COURSE_LENGTH - ball.pos.s;
    if playing && to_hole < 1100.0 && to_ball < 260.0 {
        let mut speed = 8.0;
        while speed < 95.0 {
            let mut c = Car { speed, yaw: 0.0, drift: 0.0, spin: 0.0, x: ball.pos.x, ..*car };
            c.s = ball.pos.s - spec.half_length - BALL_RADIUS + 0.02;
            let Some((after, _)) = touch(&c, ball, false) else { break };
            let (path, end) = predict(after, w.road, 25.0);
            if end == BallEvent::Holed || path.last().is_some_and(|p| p.s > COURSE_LENGTH) {
                break;
            }
            speed += 1.5;
        }
        // Leave room to brake in the last part of the approach.
        want_speed = (speed * speed + 2.0 * 14.0 * (to_ball - 25.0).max(0.0)).sqrt();
        want_speed = want_speed.max(ball.vel.s + 3.0);
    }
    // Slow down enough to get across to it in time.
    let across = (ball.pos.x - car.x).abs();
    if playing && across > 1.5 && to_ball < 200.0 {
        want_speed = want_speed.min((to_ball * 6.0 / across).max(9.0).max(ball.vel.s + 3.0));
    }
    if going_back {
        want_speed = 14.0 + (car.s - ball.pos.s + 70.0).max(0.0) * 0.35;
    }
    // Slow down in time for the bends ahead.
    for i in 0..16 {
        let ahead = i as f32 * 12.0;
        let bend = w.road.curvature(car.s + ahead * way).abs();
        if bend > 0.0 {
            want_speed = want_speed.min((0.8 * spec.grip / bend + 2.0 * 16.0 * ahead).sqrt());
        }
    }
    let too_fast = car.speed > want_speed;
    Input {
        steer,
        throttle: if too_fast { 0.0 } else { 1.0 },
        brake: if car.speed > want_speed + 1.0 { 1.0 } else { 0.0 },
        boost: w.boost > 0.3
            && !too_fast
            && !going_back
            && (!golf || (to_ball > 60.0 && to_hole > 1200.0)),
        lob: false,
        ..Input::default()
    }
}

/// Repairs the car and gets back in.
fn walk(w: &World, me: &Walker) -> Input {
    let Some(car) = w.vehicle(w.ride as usize) else { return Input::default() };
    if w.damage > 0.0 && w.can_fix() {
        return Input { fix: true, ..Input::default() };
    }
    if w.damage <= 0.0 && w.at_hand() == Some(w.ride) {
        return Input { door: true, ..Input::default() };
    }
    let (x, s) = (car.x - me.x, car.s - me.s);
    let long = x.hypot(s).max(1.0);
    Input { walk: (x / long, s / long), run: long > 6.0, ..Input::default() }
}

/// A handbrake turn towards the open side of the road, or backing off a wall.
fn turn_round(car: &Car, off: f32) -> Input {
    let room = if car.speed < 0.0 { 8.0 } else { 5.0 };
    let nose_at_wall = car.x.abs() > HALF_ROAD - room && car.yaw.sin() * car.x > 0.0;
    // Turn by way of the middle of the road when either way would do.
    let side = if car.x.abs() > 9.5 && off.abs() > 1.5 {
        // Away from the wall.
        -car.x.signum() * car.yaw.cos().signum()
    } else if off.abs() < 2.2 {
        off.signum()
    } else if car.spin.abs() > 0.3 {
        // Already turning: keep at it.
        car.spin.signum()
    } else {
        -car.x.signum() * car.yaw.cos().signum()
    };
    if nose_at_wall && car.speed < 4.0 {
        Input { steer: -side, brake: 1.0, ..Input::default() }
    } else if car.speed > 21.0 {
        Input { brake: 1.0, ..Input::default() }
    } else {
        Input { steer: side, throttle: 0.7, handbrake: car.speed > 7.0, ..Input::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bot_finishes_races_and_never_touches_a_ball() {
        for seed in 0..12 {
            let mut w = World::with_mode(seed, 80.0, Mode::Race);
            let mut events = Vec::new();
            let mut input = Input::default();
            for i in 0..(150.0 / DT) as usize {
                if i % 8 == 0 {
                    input = drive(&w);
                }
                w.step(input, &mut events);
                if w.phase == Phase::Done {
                    break;
                }
            }
            assert_eq!(w.phase, Phase::Done, "seed {seed} got to {:.0} m", w.car.s);
            assert_eq!((w.strokes, w.score()), (0, w.clock));
            assert_eq!(events.iter().filter(|e| **e == Event::Finished).count(), 1);
        }
    }

    #[test]
    #[ignore = "the bot has not learned the tire model yet: it loses the ball too often"]
    fn bot_finishes_every_seed_and_density() {
        let runs: Vec<_> = [50.0_f32, 80.0, 130.0]
            .into_iter()
            .flat_map(|d| (0..seeds(24)).map(move |s| (s, d)))
            .collect();
        let results: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = runs
                .chunks(6)
                .map(|chunk| {
                    scope.spawn(move || {
                        chunk.iter().map(|&(seed, d)| (seed, d, play(seed, d))).collect::<Vec<_>>()
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        for density in [50.0, 80.0, 130.0] {
            let set: Vec<_> = results.iter().filter(|r| r.1 == density).map(|r| &r.2).collect();
            let mean = |f: fn(&World) -> f32| set.iter().map(|w| f(w)).sum::<f32>() / set.len() as f32;
            println!(
                "spacing {density}: time {:.1}s strokes {:.1} crashes {:.1} near misses {:.1} style {:.0} finished {}/{}",
                mean(|w| w.clock), mean(|w| w.strokes as f32), mean(|w| w.crashes as f32),
                mean(|w| w.near_misses as f32),
                mean(|w| w.style),
                set.iter().filter(|w| w.phase == Phase::Done).count(), set.len(),
            );
        }
        for (seed, density, w) in &results {
            assert!(
                w.phase == Phase::Done,
                "seed {seed} spacing {density}: car {:.0} ball {:?} strokes {}",
                w.car.s, w.ball, w.strokes
            );
        }
    }

    /// No car may be a clear winner or a trap, in either mode.
    #[test]
    #[ignore = "the bot has not learned the tire model yet: it loses the ball too often"]
    fn garage_is_balanced_in_golf() {
        check_balance(Mode::Golf);
    }

    #[test]
    #[ignore = "race times are up to 12% apart since the tire model; the cars need tuning"]
    fn garage_is_balanced_in_races() {
        check_balance(Mode::Race);
    }

    fn check_balance(mode: Mode) {
        let count = seeds(32);
        let scores: Vec<f32> = std::thread::scope(|scope| {
            let handles: Vec<_> = CarKind::ALL
                .into_iter()
                .map(|kind| {
                    scope.spawn(move || {
                        let runs: Vec<_> = (0..count)
                            .map(|s| finish(World::with_mode(s, 80.0, mode).with_car(kind)))
                            .collect();
                        assert!(runs.iter().all(|w| w.phase == Phase::Done), "{kind:?} got stuck");
                        let mean = |f: fn(&World) -> f32| {
                            runs.iter().map(f).sum::<f32>() / count as f32
                        };
                        println!(
                            "{mode:?} {kind:?}: score {:.1} time {:.1} strokes {:.1} crashes {:.1}",
                            mean(|w| w.score()), mean(|w| w.clock),
                            mean(|w| w.strokes as f32), mean(|w| w.crashes as f32),
                        );
                        mean(|w| w.score())
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let average = scores.iter().sum::<f32>() / scores.len() as f32;
        for (kind, score) in CarKind::ALL.into_iter().zip(scores) {
            let off = score / average - 1.0;
            assert!(off.abs() < 0.08, "{mode:?} {kind:?} is {:.0}% off", off * 100.0);
        }
    }

    #[test]
    #[ignore = "prints one round, for working on the bot"]
    fn watch() {
        let seed = std::env::var("SEED").map_or(3, |s| s.parse().unwrap());
        let mode = if std::env::var_os("RACE").is_some() { Mode::Race } else { Mode::Golf };
        let mut w = World::with_mode(seed, 80.0, mode);
        let mut input = Input::default();
        for i in 0..(400.0 / DT) as usize {
            if i % 8 == 0 {
                input = drive(&w);
            }
            w.step(input, &mut Vec::new());
            if w.phase == Phase::Done {
                break;
            }
            if i % 240 == 0 {
                println!(
                    "{:4.0}s car s{:5.0} x{:5.1} v{:4.0} yaw{:5.2} | ball s{:5.0} x{:5.1} v{:4.0} | steer{:5.2} gas{:.0} brake{:.0} strokes {} crash {:.1} gear {} drift {:.2} spin {:.2} pull {:.0}",
                    w.clock, w.car.s, w.car.x, w.car.speed, w.car.yaw, w.ball.pos.s, w.ball.pos.x,
                    w.ball.vel.s, input.steer, input.throttle, input.brake, w.strokes, w.crashed, w.car.gear, w.car.drift, w.car.spin, w.car.pull.0
                );
            }
        }
    }

    /// How many rounds to play. `SEEDS=4` gives a quick answer while tuning.
    fn seeds(all: u64) -> u64 {
        std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(all)
    }

    fn play(seed: u64, density: f32) -> World {
        finish(World::new(seed, density))
    }

    fn finish(mut w: World) -> World {
        let mut input = Input::default();
        for i in 0..(400.0 / DT) as usize {
            if i % 8 == 0 {
                input = drive(&w);
            }
            w.step(input, &mut Vec::new());
            if w.phase == Phase::Done {
                break;
            }
        }
        w
    }
}
