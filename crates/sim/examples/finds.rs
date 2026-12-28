//! Finds the seconds of many drives of the bot that are worth filming: the same drives that a list for `--postcards`
//! shows with this `road`, `seed`, `car` and `traffic`, and without `at`.
//!
//!     cargo run --release -p sim --example finds -- ROAD CAR SPACING [seeds] [seconds] [length]

use sim::{CarKind, Event, Input, Mode, Phase, Road, TICK_RATE, World};

struct Found {
    worth: f32,
    seed: u64,
    from: f32,
    speed: f32,
    what: Vec<String>,
}

fn drives(road: Road, kind: CarKind, spacing: f32, seed: u64, seconds: f32, length: f32) -> Option<Found> {
    let mut w = World::with_mode(seed, spacing, Mode::Race).with_road(road).with_harm(sim::Harm::Normal).with_car(kind);
    let (mut input, mut thinks) = (Input::default(), 0);
    let (mut all, mut speeds) = (Vec::<(f32, f32, String)>::new(), Vec::new());
    let mut events = Vec::new();
    for tick in 0..(seconds * TICK_RATE as f32) as u32 {
        if w.phase == Phase::Done {
            break;
        }
        if thinks == 0 {
            (input, thinks) = (sim::bot::drive(&w), 8);
        }
        thinks -= 1;
        w.step(input, &mut events);
        input = input.spent();
        let t = tick as f32 / TICK_RATE as f32;
        speeds.push(w.car.speed);
        for e in events.drain(..) {
            let worth = match e {
                Event::Threaded(_) => 6.0,
                Event::CutUp(left, tight, _) => 2.0 + 3.0 * f32::from(tight) + 3.0 * (0.8 - left).max(0.0),
                Event::NearMiss(gap, _) => 1.0 + 4.0 * (0.6 - gap).max(0.0),
                Event::Overtook(_) => 0.3,
                Event::Drift(s, _) => 1.5 * s,
                Event::WallPass(..) => 2.0,
                Event::Flew(s, ..) => 3.0 * s,
                Event::Bump(_) | Event::Crash | Event::Touched(_) | Event::Scrape | Event::Died | Event::Rammed(_) | Event::Thrown(_) => -20.0,
                _ => continue,
            };
            all.push((t, worth, format!("{t:.1} {e:?}")));
        }
    }
    let end = speeds.len() as f32 / TICK_RATE as f32 - length;
    if std::env::var("TRACE").is_ok() {
        all.iter().for_each(|a| print!("{}; ", a.2));
    }
    all.iter().map(|a| a.0 - 0.6).filter(|from| (0.5..end).contains(from)).map(|from| {
        let inside = || all.iter().filter(|a| (from..from + length).contains(&a.0));
        let part = &speeds[(from * TICK_RATE as f32) as usize..][..(length * TICK_RATE as f32) as usize];
        let speed = part.iter().sum::<f32>() / part.len() as f32;
        Found { worth: inside().map(|a| a.1).sum::<f32>() * (speed.max(0.0) / 60.0), seed, from, speed, what: inside().map(|a| a.2.clone()).collect() }
    }).max_by(|a, b| a.worth.total_cmp(&b.worth))
}

fn main() {
    let args: Vec<f32> = std::env::args().skip(1).map(|a| a.parse().expect("only numbers")).collect();
    let number = |i: usize, or: f32| args.get(i).copied().unwrap_or(or);
    let (road, kind) = (Road::from_index(number(0, 6.0) as u8), CarKind::from_index(number(1, 1.0) as u8));
    let (spacing, seeds, seconds, length) = (number(2, 80.0), number(3, 200.0) as u64, number(4, 90.0), number(5, 12.0));
    let mut best: Vec<Found> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..8).map(|t| scope.spawn(move || (std::env::var("FROM").ok().and_then(|f| f.parse().ok()).unwrap_or(1)..=seeds).filter(|s| s % 8 == t).filter_map(|seed| drives(road, kind, spacing, seed, seconds, length)).collect::<Vec<_>>())).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    best.sort_by(|a, b| b.worth.total_cmp(&a.worth));
    for f in best.iter().take(5) {
        println!("{:.0}: {road:?} {kind:?} seed={} after={:.1}, {:.0} m/s\n    {}", f.worth, f.seed, f.from, f.speed, f.what.join("; "));
    }
}
