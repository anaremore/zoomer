//! Which balls go into the cup: rolls one at it at every speed, and past its middle by so much. And what the tide of hole 8 does.
//! `cargo run --release -p sim --example putt_cup`
use sim::{BALL_RADIUS, Ball, BallEvent, DT, Vec3, putt::holes};

fn main() {
    let hole = &holes()[0];
    print!("m/s   past the middle by");
    let asides = [0.0_f32, 0.4, 0.8, 1.2, 1.6, 1.9];
    asides.iter().for_each(|a| print!("{a:>12.1}"));
    println!("\n{:24}  (in: seconds from the edge until it counts and until it lies still)", "");
    for speed in [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 18.0] {
        print!("{speed:<24.0}");
        for aside in asides {
            let pos = Vec3 { x: hole.cup.0 + aside, y: BALL_RADIUS, s: hole.cup.1 - (2.0_f32 * 2.0 - aside * aside).sqrt() - 0.01 };
            let mut ball = Ball { pos, vel: Vec3 { x: 0.0, y: 0.0, s: speed }, teed: false, curl: 0.0, moon: false };
            let (mut edge, mut counts, mut skips, mut lies) = (None, None, false, 0);
            for tick in 0..6 * 240 {
                let event = hole.roll(&mut ball, None, DT);
                if (ball.pos.x - hole.cup.0).hypot(ball.pos.s - hole.cup.1) < sim::putt::CUP_RADIUS {
                    edge.get_or_insert(tick);
                }
                skips |= event == BallEvent::Skipped;
                if event == BallEvent::Holed {
                    counts.get_or_insert(tick);
                    if ball.vel.x.abs() + ball.vel.y.abs() + ball.vel.s.abs() > 0.15 {
                        lies = tick;
                    }
                } else {
                    assert!(counts.is_none(), "it got out again");
                }
            }
            let since = |t: i32| (t - edge.unwrap_or(0)) as f32 * DT;
            match counts {
                Some(t) => print!("{:>12}", format!("{}{:.2} {:.1}", if skips { "~" } else { "" }, since(t), since(lies))),
                None => print!("{:>12}", if skips { "lips out" } else { "over" }),
            }
        }
        println!();
    }
    tide();
}

fn tide() {
    let hole = &holes()[7];
    let period = hole.water.unwrap().period;
    println!("\nThe tide: how far a ball that lies there from low tide on is moved within one, and where it is after so many");
    for from in [2.2_f32, 3.0, 4.0, 6.0, 9.0, 12.0, 14.0] {
        let pos = Vec3 { x: hole.cup.0 + from, y: hole.floor(hole.cup.0 + from, hole.cup.1) + BALL_RADIUS, s: hole.cup.1 };
        let mut ball = Ball { pos, ..Ball::default() };
        let (mut far, mut after, mut holed) = (0.0_f32, Vec::new(), None);
        for tick in 0..6 * period {
            if hole.roll(&mut ball, Some(tick), DT) == BallEvent::Holed {
                holed = Some(tick as f32 / period as f32);
                break;
            }
            if tick < period {
                far = far.max((ball.pos.x - pos.x).hypot(ball.pos.s - pos.s));
            }
            if [1, 3, 6].contains(&(tick / period + 1)) && (tick + 1) % period == 0 {
                after.push(((ball.pos.x - hole.cup.0).hypot(ball.pos.s - hole.cup.1) * 10.0).round() / 10.0);
            }
        }
        println!("{from:5.1} m from the cup: moved {far:.1} m, then {after:?} m from it, in the cup: {holed:?} tides");
    }
    println!("Shots from the tee, every way and speed: share that goes in, by when they are hit after low tide");
    for part in 0..9 {
        let began = part * period / 9;
        let (mut all, mut goes_in) = (0, 0);
        for way in -30..=30 {
            for speed in 24..=52 {
                let ((sin, cos), speed) = ((way as f32 * 0.02).sin_cos(), speed as f32 * 0.5);
                let mut ball = Ball { teed: false, vel: Vec3 { x: sin * speed, y: 0.0, s: cos * speed }, ..hole.ball() };
                all += 1;
                goes_in += i32::from((0..20 * 240).any(|t| hole.roll(&mut ball, Some(began + t), DT) == BallEvent::Holed));
            }
        }
        print!("{:.0} s: {:.1} %   ", part as f32, 100.0 * goes_in as f32 / all as f32);
    }
    println!();
}
