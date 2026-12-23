//! Which balls go into the cup: rolls one at it at every speed, and past its middle by so much.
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
            let mut ball = Ball { pos, vel: Vec3 { x: 0.0, y: 0.0, s: speed }, teed: false, curl: 0.0 };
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
}
