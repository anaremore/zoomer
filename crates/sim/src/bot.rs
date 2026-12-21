//! A simple player, used to check that courses can be finished and to demo them.

use crate::*;

pub fn drive(w: &World) -> Input {
    let car = &w.car;
    let half_width = car.kind.spec().half_width;
    // In a race there is no ball, so pretend it is out of reach straight ahead.
    let ball = match w.mode {
        Mode::Golf => w.ball,
        Mode::Race => Ball::resting_at(car.x, car.s + 1000.0),
    };
    let to_ball = ball.pos.s - car.s;
    let to_hole = COURSE_LENGTH - ball.pos.s;

    // Steer for the ball when close, otherwise for the emptiest nearby line.
    let mut best = (f32::MAX, car.x);
    for i in -14..=14 {
        let x = i as f32 * 0.55;
        let mut cost = (x - car.x).abs() * 0.5;
        cost += (x - ball.pos.x).abs() * if to_ball < 160.0 { 5.0 } else { 0.4 };
        for (i, v) in w.traffic.vehicles.iter().enumerate() {
            if w.is_knocked(i) {
                continue;
            }
            let ds = w.traffic.position(i, w.time) - car.s;
            let (hw, _, hl) = v.kind.size();
            if ds < -hl - 4.0 || ds > 170.0 {
                continue;
            }
            let closing = (car.speed - v.speed).max(1.0);
            let seconds = ((ds - hl - 3.0) / closing).max(0.0);
            // Skip anything behind the ball's meeting point once it is close.
            if seconds < 3.5 && (v.x - x).abs() < hw + half_width + 0.35 {
                let fear = if car.kind.spec().can_ram(v.kind) { 8.0 } else { 60.0 };
                cost += fear / (seconds + 0.4);
            }
        }
        if cost < best.0 {
            best = (cost, x);
        }
    }
    let want_yaw = ((best.1 - car.x) * 0.045).clamp(-0.16, 0.16);
    let steer = ((want_yaw - car.yaw) * 14.0).clamp(-1.0, 1.0);

    // Near the end, arrive at the speed that rolls the ball just past the hole.
    let mut want_speed = f32::MAX;
    if w.mode == Mode::Golf && to_hole < 1100.0 && to_ball < 260.0 {
        let mut speed = 8.0;
        while speed < 95.0 {
            let c = Car { speed, yaw: 0.0, slip: 0.0, x: ball.pos.x, ..*car };
            let (path, end) = predict(ball.pos, shot(&c, ball.pos.x, false), 25.0);
            if end == BallEvent::Holed || path.last().is_some_and(|p| p.s > COURSE_LENGTH) {
                break;
            }
            speed += 1.5;
        }
        // Leave room to brake in the last part of the approach.
        want_speed = (speed * speed + 2.0 * 14.0 * (to_ball - 25.0).max(0.0)).sqrt();
        want_speed = want_speed.max(ball.vel.s + 3.0);
    }
    let too_fast = car.speed > want_speed;
    Input {
        steer,
        throttle: if too_fast { 0.0 } else { 1.0 },
        brake: if car.speed > want_speed + 1.0 { 1.0 } else { 0.0 },
        boost: w.boost > 0.3
            && !too_fast
            && to_ball > 60.0
            && (w.mode == Mode::Race || to_hole > 1200.0),
        lob: false,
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
    fn bot_finishes_every_seed_and_density() {
        let runs: Vec<_> = [50.0_f32, 80.0, 130.0]
            .into_iter()
            .flat_map(|d| (0..24).map(move |s| (s, d)))
            .collect();
        let results: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = runs
                .chunks(9)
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
    fn garage_is_balanced_in_golf() {
        check_balance(Mode::Golf);
    }

    #[test]
    fn garage_is_balanced_in_races() {
        check_balance(Mode::Race);
    }

    fn check_balance(mode: Mode) {
        const SEEDS: u64 = 32;
        let scores: Vec<f32> = std::thread::scope(|scope| {
            let handles: Vec<_> = CarKind::ALL
                .into_iter()
                .map(|kind| {
                    scope.spawn(move || {
                        let runs: Vec<_> = (0..SEEDS)
                            .map(|s| finish(World::with_mode(s, 80.0, mode).with_car(kind)))
                            .collect();
                        assert!(runs.iter().all(|w| w.phase == Phase::Done), "{kind:?} got stuck");
                        let mean = |f: fn(&World) -> f32| {
                            runs.iter().map(f).sum::<f32>() / SEEDS as f32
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

    fn play(seed: u64, density: f32) -> World {
        finish(World::new(seed, density))
    }

    fn finish(mut w: World) -> World {
        let mut input = Input::default();
        for i in 0..(180.0 / DT) as usize {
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
