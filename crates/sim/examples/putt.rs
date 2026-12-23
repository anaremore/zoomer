//! Draws the nine holes of the putting course as text, and looks for ways to play them.
//!
//!     cargo run --release -p sim --example putt            # all of them
//!     cargo run --release -p sim --example putt -- 3       # one
//!
//! In the maps every letter is 2 m wide and 4 m long, and the tee is at the bottom: `#` wall, `T` tee, `C` cup,
//! `1` to `4` cars, `:` pit, `=` under a roof, `+` higher ground, `-` lower ground, `*` something that moves,
//! `o` the way round for a car. Below them is how many of many straight hits go in at once, and the slowest that does.

use sim::{Ball, BallEvent, Vec3, putt};

const WIDE: f32 = 2.0;
const LONG: f32 = 4.0;

fn letter(hole: &putt::Hole, x: f32, s: f32) -> char {
    let here = |p: putt::Spot| (p.0 - x).abs() <= WIDE / 2.0 && (p.1 - s).abs() <= LONG / 2.0;
    let on_line = |a: putt::Spot, b: putt::Spot| {
        (0..=200).any(|i| here((a.0 + (b.0 - a.0) * i as f32 / 200.0, a.1 + (b.1 - a.1) * i as f32 / 200.0)))
    };
    let floor = hole.floor(x, s);
    if here(hole.tee) {
        'T'
    } else if here(hole.cup) {
        'C'
    } else if let Some(i) = hole.places.iter().position(|p| here(*p)) {
        (b'1' + i as u8) as char
    } else if hole.walls.iter().any(|w| on_line(w.a, w.b)) {
        '#'
    } else if hole.movers.iter().any(|m| (0..m.period).step_by(24).any(|t| here((m.pose(t).at.x, m.pose(t).at.s)))) {
        '*'
    } else if !hole.inside(x, s) {
        ' '
    } else if hole.pits.iter().any(|p| p.has(x, s)) {
        ':'
    } else if hole.route.windows(2).any(|r| on_line(r[0], r[1])) {
        'o'
    } else if hole.roofs.iter().any(|r| r.area.has(x, s)) {
        '='
    } else if floor > 0.05 {
        '+'
    } else if floor < -0.05 {
        '-'
    } else {
        '.'
    }
}

/// From the tee, at every angle up to 40 degrees and every speed, at a few moments if anything moves: how
/// many there are, how many go in, and the slowest of those.
fn shots(hole: &putt::Hole) -> (u32, u32, f32) {
    let (mut tried, mut holed, mut slowest) = (0, 0, f32::MAX);
    for angle in -40..=40 {
        for speed in 6..=45 {
            for wait in 0..if hole.movers.is_empty() { 1 } else { 3 } {
                let (sin, cos) = (angle as f32).to_radians().sin_cos();
                let speed = speed as f32;
                let start = 720 + wait * 577;
                let mut ball = Ball::resting_at(hole.tee.0, hole.tee.1);
                (ball.teed, ball.vel) = (false, Vec3 { x: sin * speed, y: 0.0, s: cos * speed });
                tried += 1;
                for tick in 0..240 * 30 {
                    match hole.roll(&mut ball, Some(start + tick), sim::DT) {
                        BallEvent::Holed => {
                            holed += 1;
                            slowest = slowest.min(speed);
                            break;
                        }
                        BallEvent::Lost => break,
                        _ if ball.vel.x.hypot(ball.vel.s) < 0.01 => break,
                        _ => {}
                    }
                    assert!(hole.inside(ball.pos.x, ball.pos.s), "out of {} at {:?}", hole.name, ball);
                }
            }
        }
    }
    (tried, holed, slowest)
}

fn main() {
    let only: Option<usize> = std::env::args().nth(1).and_then(|n| n.parse().ok());
    let picked: Vec<_> = putt::holes().iter().enumerate().filter(|(i, _)| only.is_none_or(|n| n == i + 1)).collect();
    // A few at a time, as others may need the computer too.
    for some in picked.chunks(5) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = some.iter().map(|&(i, hole)| (i, hole, scope.spawn(|| shots(hole)))).collect();
            for (i, hole, run) in runs {
                println!("\n{}. {}, par {}: {}", i + 1, hole.name, hole.par, hole.hint);
                println!("   along {:.0} to {:.0}, across {:.0} to {:.0}", hole.from, hole.to, hole.across.0, hole.across.1);
                let steps = |from: f32, to: f32, by: f32| (0..=((to - from) / by) as usize).map(move |n| from + n as f32 * by);
                for s in steps(hole.from, hole.to, LONG).collect::<Vec<_>>().into_iter().rev() {
                    println!("   {}", steps(hole.across.0, hole.across.1, WIDE).map(|x| letter(hole, x, s)).collect::<String>());
                }
                match run.join() {
                    Ok((tried, holed, slowest)) => println!("   {holed} of {tried} go in at once, from {slowest} m/s"),
                    Err(_) => println!("   A BALL GOT OUT, see above"),
                }
            }
        });
    }
}
