use super::*;
use sim::{CarKind, Event, Harm, Phase, Road, putt::{HOLES, MOST_STROKES, holes}};
use std::{sync::{Mutex, atomic::{AtomicUsize, Ordering}}, time::Instant};

/// Of one round: strokes, seconds and longest seconds without a hit for every hole, and what it cost.
struct Round {
    skill: usize,
    card: [u32; HOLES],
    time: [f32; HOLES],
    quiet: [f32; HOLES],
    sunk: [bool; HOLES],
    crashes: u32,
    /// Seconds of thinking for all steps together, and the longest steps.
    cost: f64,
    steps: u32,
    worst: Vec<(f64, &'static str)>,
}

fn play(skill: usize, seed: u64, kind: CarKind, slot: usize, only: Option<usize>) -> (Round, Vec<String>) {
    let mut w = World::with_mode(seed, 100.0, sim::Mode::Golf).with_road(Road::PuttPalace).with_harm(Harm::Normal).with_car(kind).with_slot(slot);
    let mut bot = Putter::new(Skill::ALL[skill], seed as u32 * 77 + slot as u32);
    let mut r = Round { skill, card: [0; HOLES], time: [0.0; HOLES], quiet: [0.0; HOLES], sunk: [false; HOLES], crashes: 0, cost: 0.0, steps: 0, worst: Vec::new() };
    let (mut events, mut last, mut log) = (Vec::new(), 0, Vec::new());
    while w.phase != Phase::Done {
        let round = w.putt.unwrap();
        if let Some(only) = only {
            if round.hole < only {
                w.go_to_hole(only, w.tick + 1);
            } else if round.hole > only {
                break;
            }
        }
        let doing = bot.doing();
        let began = Instant::now();
        let input = bot.press(&w, &[]);
        let took = began.elapsed().as_secs_f64();
        r.cost += took;
        r.steps += 1;
        r.worst.push((took, doing));
        for l in bot.log.drain(..) {
            log.push(format!("hole {} {l}", round.hole + 1));
        }
        let was = round.card[round.hole];
        w.step(input, &mut events);
        let now = w.putt.unwrap();
        if now.hole == round.hole && !round.done {
            if now.card[round.hole] != was || w.ball.vel.x.hypot(w.ball.vel.s) > 0.1 {
                last = w.tick;
            }
            let q = &mut r.quiet[round.hole];
            *q = q.max((w.tick - last.max(round.since)) as f32 * DT);
            r.time[round.hole] = round.ticks(w.tick) as f32 * DT;
        }
        for e in events.drain(..) {
            match e {
                Event::Sunk(hole, _) => r.sunk[hole as usize] = true,
                Event::Crash => r.crashes += 1,
                _ => {}
            }
            if matches!(e, Event::Sunk(..) | Event::GaveUp(_) | Event::BallLost | Event::Crash) {
                log.push(format!("hole {} {:6.1} s {e:?}", round.hole + 1, w.clock));
            }
        }
    }
    r.card = w.putt.unwrap().card;
    r.worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    r.worst.truncate(20);
    (r, log)
}

/// Plays all nine holes with every skill, and says how that went and what it cost:
/// `cargo test --release -p server --lib nine_holes -- --ignored --nocapture`,
/// with `SEEDS` for more rounds, `HOLE` for only one, `SKILL` 0 to 2 for one, `ANY=1` for all
/// sorts of cars and not only golf carts, and `LOG=1` to see what they do.
#[test]
#[ignore]
fn nine_holes() {
    let number = |name: &str| std::env::var(name).ok().and_then(|n| n.parse::<usize>().ok());
    let (seeds, only, log) = (number("SEEDS").unwrap_or(16), number("HOLE").map(|h| h - 1), number("LOG").is_some());
    let any = [CarKind::Coupe, CarKind::Muscle, CarKind::Pickup, CarKind::IceCream, CarKind::Police, CarKind::Bogetta, CarKind::Bus];
    let kinds = if number("ANY").is_some() { &any[..] } else { &[CarKind::GolfCart] };
    let skills = (0..3).filter(|s| number("SKILL").is_none_or(|n| n == *s));
    let runs: Vec<_> = skills.flat_map(|k| (0..seeds).map(move |s| (k, s))).collect();
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..number("THREADS").unwrap_or(10) {
            scope.spawn(|| {
                while let Some(&(skill, seed)) = runs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let kind = kinds[seed % kinds.len()];
                    let (round, lines) = play(skill, seed as u64 + 1, kind, seed % 4, only);
                    if log {
                        println!("--- {} {kind:?} seed {seed}\n{}", Skill::ALL[skill].name(), lines.join("\n"));
                    }
                    done.lock().unwrap().push(round);
                }
            });
        }
    });
    let done = done.into_inner().unwrap();
    for skill in 0..3 {
        let rounds: Vec<&Round> = done.iter().filter(|r| r.skill == skill).collect();
        if rounds.is_empty() {
            continue;
        }
        let n = rounds.len() as f32;
        println!("\n{}, {n} rounds\nhole  par strokes   ace  limit  90 s   time  longest quiet", Skill::ALL[skill].name());
        for h in (0..HOLES).filter(|h| only.is_none_or(|o| o == *h)) {
            let mean = |f: &dyn Fn(&Round) -> f32| rounds.iter().map(|r| f(r)).sum::<f32>() / n;
            println!(
                "{:4} {:4} {:7.2} {:4.0}% {:5.0}% {:4.0}% {:5.1} s {:5.1} s", h + 1, holes()[h].par, mean(&|r| r.card[h] as f32),
                100.0 * mean(&|r| f32::from(r.sunk[h] && r.card[h] == 1)),
                100.0 * mean(&|r| f32::from(!r.sunk[h] && r.time[h] < 89.9)),
                100.0 * mean(&|r| f32::from(!r.sunk[h] && r.time[h] >= 89.9)),
                mean(&|r| r.time[h]), rounds.iter().map(|r| r.quiet[h]).fold(0.0, f32::max),
            );
        }
        let mut totals: Vec<u32> = rounds.iter().map(|r| r.card.iter().sum()).collect();
        totals.sort();
        let worst = rounds.iter().map(|r| r.worst[0]).fold((0.0, ""), |a, b| if b.0 > a.0 { b } else { a });
        let tenth = rounds.iter().map(|r| r.worst[9]).fold((0.0, ""), |a, b| if b.0 > a.0 { b } else { a });
        let cost = rounds.iter().map(|r| r.cost).sum::<f64>() / rounds.iter().map(|r| r.steps as f64).sum::<f64>();
        println!(
            "all nine: {} to {}, middle {}; crashes {}; {:.1} us per step ({:.2}% of a core), worst {:.2} ms {}, tenth worst {:.2} ms {}",
            totals[0], totals[totals.len() - 1], totals[totals.len() / 2], rounds.iter().map(|r| r.crashes).sum::<u32>(),
            cost * 1e6, cost * 240.0 * 100.0, worst.0 * 1e3, worst.1, tenth.0 * 1e3, tenth.1
        );
        assert!(rounds.iter().all(|r| r.card.iter().all(|c| *c <= MOST_STROKES)));
    }
}

#[test]
#[ignore]
fn ways() {
    let cases = [
        (2, (2.5, 331.5, 0.0), Shot { ball: (-4.62, 264.0), heading: 0.065, speed: 7.4, offset: 0.0, boost: false, worth: 0.0 }),
        (2, (-4.9, 333.3, 0.0), Shot { ball: (1.716, 309.6), heading: 0.607, speed: 7.1, offset: 0.0, boost: false, worth: 0.0 }),
        (2, (-0.6, 263.6, 0.0), Shot { ball: (-3.22, 337.25), heading: 2.25, speed: 4.2, offset: 0.0, boost: false, worth: 0.0 }),
        (3, (-7.4, 517.0, 0.0), Shot { ball: (6.277, 466.2), heading: -0.139, speed: 9.0, offset: 0.0, boost: false, worth: 0.0 }),
        (0, (-7.4, 60.0, 0.5), Shot { ball: (0.0, 30.0), heading: 0.0, speed: 5.0, offset: 0.0, boost: false, worth: 0.0 }),
        (6, (0.0, 1014.0, 0.5), Shot { ball: (0.0, 926.0), heading: 0.0, speed: 5.0, offset: 0.0, boost: false, worth: 0.0 }),
    ];
    for (hole, (x, s, heading), shot) in cases {
        let mut car = sim::Car::new(CarKind::GolfCart);
        (car.x, car.s, car.yaw) = (x, s, heading);
        let shape = Shape::of(car.kind);
        let goal = shot.goal(lay(hole), &shape);
        let began = Instant::now();
        let mut search = Search::new(lay(hole), &car, goal, vec![shot.ball], Vec::new());
        let first = began.elapsed().as_secs_f64() * 1e3;
        let way = search.go_on(1_000_000).unwrap();
        println!("hole {} {goal:?}: way {:?}, {} nodes, {first:.2} + {:.2} ms, closest {:.1}", hole + 1, way.map(|w| w.len() / 2), search.nodes.len(), began.elapsed().as_secs_f64() * 1e3 - first,
            search.nodes.iter().map(|n| search.rest(n)).fold(f32::MAX, f32::min));
    }
}
