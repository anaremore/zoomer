//! Two players whose balls meet on the putting course, over a connection with a delay: how far apart the two see the
//! balls come to rest, how often one meeting is reported twice, and how far a ball jumps that was hit.
//!
//!     cargo run --release -p sim --example putt_balls

use sim::{Ball, Input, Mode, Phase, Road, Vec3, World, putt};

/// Steps between two reports of a ball that rolls by itself, as in the game.
const EVERY: u32 = 24;

struct Player {
    w: World,
    /// Until this mark of ours is answered, news of their ball is old.
    asked: u32,
    /// The last mark of theirs that we have heard of.
    heard: u32,
    news: bool,
}

/// What one tells the other: at which step, their own ball, the last mark they heard, and our ball if they hit it.
#[derive(Clone, Copy)]
struct Letter {
    tick: u32,
    ball: Ball,
    heard: u32,
    hit: Option<(u32, Ball)>,
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, from: f32, to: f32) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        from + (to - from) * ((self.0 >> 40) as f32 / (1 << 24) as f32)
    }
}

/// One meeting: how far apart the two worlds end up, how many were reported, and the biggest jump.
fn meeting(d: &mut Dice, delay: u32) -> (f32, u32, f32) {
    let start = |slot: usize| {
        let mut w = World::with_mode(3, 50.0, Mode::Golf).with_road(Road::PuttPalace).with_slot(slot);
        while w.phase != Phase::Playing {
            w.step(Input::default(), &mut Vec::new());
        }
        w.guide(&[1 - slot as u8]);
        if let Some(round) = &mut w.putt {
            round.id = slot as u8;
        }
        Player { w, asked: 0, heard: 0, news: false }
    };
    let mut p = [start(0), start(1)];
    let hole = &putt::holes()[0];
    let lies = |x: f32, s: f32| Ball { teed: false, ..Ball::resting_at(x, s) };
    let target = (d.roll(-5.0, 5.0), hole.from + d.roll(38.0, 50.0));
    let from = (d.roll(-6.0, 6.0), hole.from + 30.0);
    let (way, speed) = ((target.0 + d.roll(-1.0, 1.0) - from.0).atan2(target.1 - from.1), d.roll(5.0, 25.0));
    let mut first = lies(from.0, from.1);
    first.vel = Vec3 { x: way.sin() * speed, y: 0.0, s: way.cos() * speed };
    let mut second = lies(target.0, target.1);
    // Half the time the other one rolls too.
    if d.roll(0.0, 1.0) > 0.5 {
        second.vel = Vec3 { x: d.roll(-5.0, 5.0), y: 0.0, s: d.roll(-5.0, 5.0) };
    }
    let mut post: [Vec<Letter>; 2] = [Vec::new(), Vec::new()];
    let (mut reports, mut jump) = (0, 0.0_f32);
    for (i, p) in p.iter_mut().enumerate() {
        (p.w.ball, p.w.guests[0].ball) = if i == 0 { (first, second) } else { (second, first) };
        // Out of the way, on the tee.
        p.w.car.s = hole.from + 5.0;
    }
    for n in 0..240 * 14 {
        for me in 0..2 {
            let tick = p[me].w.tick;
            while post[1 - me].first().is_some_and(|l| tick >= l.tick + delay) {
                let l = post[1 - me].remove(0);
                let q = &mut p[me];
                if let Some((mark, ball)) = l.hit {
                    q.heard = mark;
                    q.news = true;
                    let before = q.w.ball.pos;
                    q.w.settle_ball(ball, tick - l.tick);
                    jump = jump.max((before.x - q.w.ball.pos.x).hypot(before.s - q.w.ball.pos.s));
                }
                if l.heard >= q.asked {
                    q.w.settle_guest(1 - me as u8, l.ball, tick - l.tick);
                }
            }
            let mut events = Vec::new();
            let q = &mut p[me];
            q.w.step(Input::default(), &mut events);
            let hit = q.w.struck.pop().map(|_| {
                reports += 1;
                q.asked += 1;
                (q.asked, q.w.guests[0].ball)
            });
            if hit.is_some() || q.news || n % EVERY == 0 {
                q.news = false;
                post[me].push(Letter { tick: q.w.tick, ball: q.w.ball, heard: q.heard, hit });
            }
        }
    }
    let off = |a: &World, b: &World| (a.ball.pos.x - b.guests[0].ball.pos.x).hypot(a.ball.pos.s - b.guests[0].ball.pos.s);
    (off(&p[0].w, &p[1].w).max(off(&p[1].w, &p[0].w)), reports, jump)
}

fn main() {
    let runs: Vec<_> = [0, 12, 24, 36, 48, 72]
        .map(|delay| {
            std::thread::spawn(move || {
                let mut dice = Dice(delay as u64 * 7 + 1);
                let all: Vec<_> = (0..400).map(|_| meeting(&mut dice, delay)).collect();
                (delay, all)
            })
        })
        .into_iter()
        .collect();
    println!("one way   met   once  twice  more   rest apart: worst, over 0.5 m   jump: middle, worst");
    for run in runs {
        let (delay, all) = run.join().unwrap();
        let met: Vec<_> = all.iter().filter(|r| r.1 > 0).collect();
        let times = |n: u32| met.iter().filter(|r| r.1 == n).count();
        let mut jumps: Vec<f32> = met.iter().map(|r| r.2).collect();
        jumps.sort_by(f32::total_cmp);
        println!(
            "{:4} ms  {:4}   {:4}  {:5}  {:4}   {:18.2} m, {:3}   {:16.2} m, {:.2} m",
            delay * 1000 / 240, met.len(), times(1), times(2), met.len() - times(1) - times(2),
            all.iter().map(|r| r.0).fold(0.0, f32::max), all.iter().filter(|r| r.0 > 0.5).count(),
            jumps[jumps.len() / 2], jumps[jumps.len() - 1],
        );
    }
}
