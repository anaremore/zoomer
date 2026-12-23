use super::*;
use sim::{BALL_RADIUS, CarKind, Event, Harm, Phase, Road, putt::{CUP_RADIUS, MOST_STROKES, holes}};
use std::{sync::{Mutex, atomic::{AtomicUsize, Ordering}}, time::Instant};

/// What became of a stroke that didn't end in the cup.
const LOSSES: [&str; 5] = ["pit", "mover", "wall", "cup", "short"];
const WHAT: [&str; 4] = ["ball", "drive", "aim", "wait"];

/// One hole, played by one bot.
#[derive(Default)]
struct Try {
    skill: usize,
    hole: usize,
    strokes: u32,
    time: f32,
    /// The longest time without a hit while the ball lies still.
    quiet: f32,
    sunk: bool,
    crashes: u32,
    /// How far to the right of the middle the ball lay on the tee.
    from: f32,
    /// Times the car fell into the cup.
    falls: u32,
    /// How often it ran into the person on foot, faster than at a walk.
    hurt: u32,
    losses: [u32; LOSSES.len()],
    /// Seconds: watching the ball and thinking, driving about, lining up, and waiting behind the ball.
    spent: [f32; WHAT.len()],
    /// Seconds of thinking for all steps together, and the longest steps.
    cost: f64,
    steps: u32,
    worst: Vec<(f64, &'static str)>,
}

fn play(skill: usize, seed: usize, kind: CarKind, hole: usize, busy: bool) -> (Try, Vec<String>) {
    let mut w = World::with_mode(seed as u64, 100.0, sim::Mode::Golf).with_road(Road::PuttPalace).with_harm(Harm::Normal).with_car(kind).with_slot(seed % 4);
    // From everywhere on the tee, in a match of so many.
    if let Some(players) = std::env::var("PLAYERS").ok().and_then(|n| n.parse().ok()) {
        w = w.with_slot(seed % players);
        let row = sim::putt::Row::new(seed as u64, players, kind == CarKind::GolfCart);
        w.line_up(row, 0, &[]);
    }
    let mut bot = Putter::new(Skill::ALL[skill], kind, (seed * 77 + hole * 1009) as u32);
    let mut r = Try { skill, hole, ..Try::default() };
    let (mut events, mut log, mut last) = (Vec::new(), Vec::new(), 0);
    // Of the stroke that is on: the worst that happened to the ball, as in `LOSSES`.
    let mut loss = LOSSES.len() - 1;
    let map = &holes()[hole];
    while w.phase != Phase::Playing {
        w.step(Input::default(), &mut events);
    }
    if hole > 0 {
        w.go_to_hole(hole, w.tick + 1);
        w.step(Input::default(), &mut events);
    }
    events.clear();
    if busy {
        // Somebody left their car on the way.
        let (x, s) = map.route[map.route.len() / 2];
        let left = Body { x: x + 1.5, s, y: map.floor(x, s), yaw: 0.7, ..sim::Car::new(CarKind::GolfCart).body() };
        w.abandon(w.own((seed + 1) % 4), left, sim::Damage::default());
    }
    r.from = w.ball.pos.x - map.tee.0;
    let mut touches = false;
    loop {
        let round = w.putt.unwrap();
        if round.done || round.hole != hole {
            break;
        }
        let doing = bot.doing();
        let began = Instant::now();
        // And walks up and down in front of the cup.
        let walk = (w.clock * 0.5).sin() * 3.0;
        let walker = Body { vx: (w.clock * 0.5).cos() * 1.5, ..sim::Walker::at(map.cup.0 + walk, map.cup.1 - 6.0, 0.0).body() };
        let people = if busy { &[walker][..] } else { &[] };
        let input = bot.press(&w, people, 24);
        let took = began.elapsed().as_secs_f64();
        r.cost += took;
        r.steps += 1;
        r.worst.push((took, doing));
        let what = match bot.doing {
            Doing::Think | Doing::Ask { .. } | Doing::Shake { .. } => 0,
            Doing::Drive { .. } => 1,
            Doing::Line { plan: Some(_), .. } => 3,
            _ => 2,
        };
        r.spent[what] += DT;
        log.append(&mut bot.log);
        w.step(input, &mut events);
        let hit = busy && Shape::of(kind).from_car(w.car.x, w.car.s, w.car.heading(), &walker) < -0.12;
        r.hurt += u32::from(hit && !touches && w.car.speed.abs() > 1.5);
        touches = hit;
        let now = w.putt.unwrap();
        r.time = round.ticks(w.tick) as f32 * DT;
        let (ball, struck) = (w.ball, now.card[hole] != r.strokes);
        if struck {
            if r.strokes > 0 {
                r.losses[loss] += 1;
            }
            (r.strokes, loss) = (now.card[hole], LOSSES.len() - 1);
        }
        if struck || ball.vel.x.hypot(ball.vel.s) > 0.1 {
            last = w.tick;
        }
        r.quiet = r.quiet.max((w.tick - last.max(round.since)) as f32 * DT);
        if (ball.pos.x - map.cup.0).hypot(ball.pos.s - map.cup.1) < CUP_RADIUS + BALL_RADIUS {
            loss = loss.min(3);
        }
        for e in events.drain(..) {
            match e {
                Event::Sunk(..) => r.sunk = true,
                Event::Crash => r.crashes += 1,
                Event::FellIn if map.holds(&w.car.body()) => r.falls += 1,
                Event::BallLost => loss = 0,
                Event::BallBarrier => {
                    let hits = |m: &sim::putt::Mover| {
                        let p = m.pose(round.ticks(w.tick)).local(ball.pos);
                        let gap = ((p.x.abs() - m.half.x).max(0.0), (p.y.abs() - m.half.y).max(0.0), (p.s.abs() - m.half.s).max(0.0));
                        gap.0.hypot(gap.1).hypot(gap.2) < BALL_RADIUS + 0.2
                    };
                    loss = loss.min(if map.movers.iter().any(hits) { 1 } else { 2 });
                }
                _ => {}
            }
            if matches!(e, Event::Sunk(..) | Event::GaveUp(_) | Event::BallLost | Event::Crash) {
                log.push(format!("{:6.1} s {e:?}", w.clock));
            }
        }
    }
    if !r.sunk {
        r.losses[loss] += 1;
        r.strokes = MOST_STROKES;
    }
    r.worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    r.worst.truncate(20);
    (r, log)
}

/// How hard the holes are: plays them with every skill, and says what that took, what it was that cost strokes
/// and time, and what the bots cost the server:
/// `cargo test --release -p server --lib nine_holes -- --ignored --nocapture`,
/// with `SEEDS` for more rounds than 24, `HOLE` for only one, `SKILL` 0 to 2 for one, `ANY=1` for all
/// sorts of cars and not only golf carts, `KIND` for one of `CarKind::EVERY`, `BUSY=1` with an empty car and somebody on foot in the way, and
/// `PLAYERS` for the places on the tee in a match of so many, `LOG=1` to see what they do.
///
/// Every stroke that didn't end in the cup counts for the first of these that happened to it: into a pit,
/// against something that moves, against a wall (which may have been the idea), past the cup, or none of them.
#[test]
#[ignore]
fn nine_holes() {
    let number = |name: &str| std::env::var(name).ok().and_then(|n| n.parse::<usize>().ok());
    let (seeds, only, log) = (number("SEEDS").unwrap_or(24), number("HOLE").map(|h| h - 1), number("LOG").is_some());
    let any = [CarKind::Coupe, CarKind::Muscle, CarKind::Pickup, CarKind::IceCream, CarKind::Police, CarKind::Bogetta, CarKind::Bus];
    let one = [number("KIND").map_or(CarKind::GolfCart, |k| CarKind::EVERY[k])];
    let kinds = if number("ANY").is_some() { &any[..] } else { &one[..] };
    let skills: Vec<usize> = (0..3).filter(|s| number("SKILL").is_none_or(|n| n == *s)).collect();
    let all_holes: Vec<usize> = (0..HOLES).filter(|h| only.is_none_or(|o| o == *h)).collect();
    let mut runs = Vec::new();
    for seed in 0..seeds {
        all_holes.iter().for_each(|&h| runs.extend(skills.iter().map(|&k| (k, seed, h))));
    }
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..number("THREADS").unwrap_or(10) {
            scope.spawn(|| {
                while let Some(&(skill, seed, hole)) = runs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let kind = kinds[seed % kinds.len()];
                    let (this, lines) = play(skill, seed + 1, kind, hole, number("BUSY").is_some());
                    if log {
                        println!("--- {} {kind:?} seed {seed} hole {}\n{}", Skill::ALL[skill].name(), hole + 1, lines.join("\n"));
                    }
                    done.lock().unwrap().push((seed, this));
                }
            });
        }
    });
    let done = done.into_inner().unwrap();
    for &skill in &skills {
        println!("\n{}, {seeds} rounds{:36}strokes lost to{:21}seconds spent on", Skill::ALL[skill].name(), "", "");
        print!("hole                     par strokes spread  ace  10th  late |");
        LOSSES.iter().for_each(|l| print!("{l:>6}"));
        print!(" |");
        WHAT.iter().for_each(|l| print!("{l:>6}"));
        println!("   all | longest quiet");
        for &h in &all_holes {
            let tries: Vec<&Try> = done.iter().map(|d| &d.1).filter(|t| t.skill == skill && t.hole == h).collect();
            let mean = |f: &dyn Fn(&Try) -> f32| tries.iter().map(|t| f(t)).sum::<f32>() / tries.len() as f32;
            let strokes = mean(&|t| t.strokes as f32);
            let spread = mean(&|t| (t.strokes as f32 - strokes).powi(2)).sqrt();
            let late = holes()[h].limit() as f32 * DT - 0.1;
            let share = |f: &dyn Fn(&Try) -> bool| 100.0 * mean(&|t| f32::from(f(t)));
            print!(
                "{} {:22} {:3} {strokes:7.2} {spread:6.2} {:3.0}% {:4.0}% {:4.0}% |", h + 1, holes()[h].name, holes()[h].par,
                share(&|t| t.sunk && t.strokes == 1), share(&|t| !t.sunk && t.time < late), share(&|t| !t.sunk && t.time >= late),
            );
            (0..LOSSES.len()).for_each(|i| print!("{:6.2}", mean(&|t| t.losses[i] as f32)));
            print!(" |");
            (0..WHAT.len()).for_each(|i| print!("{:6.1}", mean(&|t| t.spent[i])));
            println!("{:6.1} | {:6.1}", mean(&|t| t.time), tries.iter().map(|t| t.quiet).fold(0.0, f32::max));
        }
        // With `PLAYERS`, from each place on the tee.
        for &h in all_holes.iter().filter(|_| number("PLAYERS").is_some()) {
            let tries: Vec<&Try> = done.iter().map(|d| &d.1).filter(|t| t.skill == skill && t.hole == h).collect();
            let mut places: Vec<f32> = tries.iter().map(|t| t.from).collect();
            places.sort_by(f32::total_cmp);
            places.dedup_by(|a, b| (*a - *b).abs() < 0.01);
            print!("{}:", h + 1);
            for from in places {
                let some: Vec<u32> = tries.iter().filter(|t| (t.from - from).abs() < 0.01).map(|t| t.strokes).collect();
                print!("  {:5.2} from {from:4.1} ({})", some.iter().sum::<u32>() as f32 / some.len() as f32, some.len());
            }
            println!();
        }
        let tries = || done.iter().filter(|d| d.1.skill == skill);
        let mut totals: Vec<u32> = (0..seeds).map(|s| tries().filter(|d| d.0 == s).map(|d| d.1.strokes).sum()).collect();
        totals.sort();
        let longest = |i: usize| tries().filter_map(|d| d.1.worst.get(i)).fold((0.0, ""), |a, b| if b.0 > a.0 { *b } else { a });
        let (worst, tenth) = (longest(0), longest(9));
        let cost = tries().map(|d| d.1.cost).sum::<f64>() / tries().map(|d| d.1.steps as f64).sum::<f64>();
        println!(
            "all: {:.1} strokes, {} to {}, half of them {} to {}; {} crashes, {} falls into the cup, {} people hit",
            totals.iter().sum::<u32>() as f32 / seeds as f32, totals[0], totals[seeds - 1], totals[seeds / 4], totals[seeds * 3 / 4],
            tries().map(|d| d.1.crashes).sum::<u32>(), tries().map(|d| d.1.falls).sum::<u32>(), tries().map(|d| d.1.hurt).sum::<u32>()
        );
        println!(
            "{:.1} us per step ({:.2}% of a core), longest {:.2} ms {}, tenth longest of a hole {:.2} ms {}",
            cost * 1e6, cost * 240.0 * 100.0, worst.0 * 1e3, worst.1, tenth.0 * 1e3, tenth.1
        );
    }
}
