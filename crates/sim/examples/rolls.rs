//! Has the bot drive everywhere, and prints how long it took, how often it ended up on its side or roof in ten
//! minutes, and what a step costs.
//!
//!     cargo run --release -p sim --example rolls -- [rounds] [road names] [cars]

use sim::{CarKind, Harm, Help, Input, Mode, Phase, Road, Setup, Weather, bot};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// Nobody needs longer than this, seconds.
const LONGEST: f32 = 420.0;

#[derive(Clone, Copy, Default)]
struct Drove {
    score: f32,
    clock: f32,
    crashes: u32,
    rolls: u32,
    /// Steps on a side or the roof, and on foot.
    lies: u32,
    late: u32,
    nanos: f64,
    /// Furthest it leaned on its wheels, radians.
    leans: f32,
}

type Run = (Road, Mode, u8, Help, CarKind, u64);

fn drives((road, mode, density, help, car, seed): Run) -> Drove {
    let setup = Setup { road, mode, density, car, harm: Harm::Normal, weather: Weather::Clear, tires: Default::default(), seed };
    let mut w = setup.world().with_slot(seed as usize % 4);
    let (mut input, mut events, mut d) = (Input::default(), Vec::new(), Drove::default());
    let mut lay = false;
    while w.phase != Phase::Done && w.clock < LONGEST {
        if w.tick % 24 == 0 {
            input = bot::drive(&w);
            input.help = help;
        }
        let from = Instant::now();
        w.step(input, &mut events);
        d.nanos += from.elapsed().as_nanos() as f64;
        (input.door, input.jump) = (false, false);
        events.clear();
        let lies = w.car.is_overturned();
        d.rolls += u32::from(lies && !lay);
        lay = lies || lay && w.car.tumble.is_some_and(|t| t.tilt.up() < 0.8);
        d.lies += u32::from(lies || w.foot.is_some());
        if let Some(t) = w.car.tumble.filter(|_| !lay) {
            d.leans = d.leans.max(t.tilt.roll.abs());
        }
    }
    d.late = u32::from(w.phase != Phase::Done);
    if d.late > 0 {
        eprintln!("{road:?} {mode:?} {density} {help:?} {car:?} seed {seed} is stuck at {:.0}, {:.1} across, foot {}", w.car.s, w.car.x, w.foot.is_some());
    }
    d.nanos /= f64::from(w.tick.max(1));
    (d.score, d.clock, d.crashes) = (w.score(), w.clock, w.crashes);
    d
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: String| words.iter().any(|w| w.eq_ignore_ascii_case(&name));
    let rounds: u64 = words.iter().find_map(|w| w.parse().ok()).unwrap_or(4);
    let everywhere: Vec<Road> = Road::ALL.into_iter().chain([Road::CutUp]).collect();
    let roads: Vec<Road> = everywhere.iter().copied().filter(|r| has(format!("{r:?}")) || !everywhere.iter().any(|r| has(format!("{r:?}")))).collect();
    let garage: Vec<CarKind> = CarKind::GARAGE.into_iter().filter(|k| !k.is_bike()).collect();
    let cars: Vec<CarKind> = garage.iter().copied().filter(|k| has(format!("{k:?}")) || !garage.iter().any(|k| has(format!("{k:?}")))).collect();
    let mut runs: Vec<Run> = Vec::new();
    for &road in &roads {
        for mode in [Mode::Golf, Mode::Race] {
            if road == Road::CutUp && mode == Mode::Golf {
                continue;
            }
            for density in 0..4 {
                for help in [Help::Relaxed, Help::Sim] {
                    for &car in &cars {
                        runs.extend((1..=rounds).map(|seed| (road, mode, density, help, car, seed)));
                    }
                }
            }
        }
    }
    let next = AtomicUsize::new(0);
    let mut all: Vec<(Run, Drove)> = std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            while let Some(&run) = runs.get(next.fetch_add(1, Ordering::Relaxed)) {
                mine.push((run, drives(run)));
            }
            mine
        };
        let threads: Vec<_> = (0..4).map(|_| scope.spawn(work)).collect();
        threads.into_iter().flat_map(|t| t.join().expect("a round failed")).collect()
    });
    all.sort_by_key(|(r, _)| (r.0 as usize, r.1 as usize, r.2, r.3 as usize, r.4 as usize, r.5));
    println!("{:<36} {:>7} {:>7} {:>8} {:>9} {:>7} {:>5} {:>6} {:>8}", "", "score", "clock", "crashes", "rolls/10m", "lies s", "late", "lean", "ns/step");
    let line = |name: String, these: &[&(Run, Drove)]| {
        let n = these.len() as f32;
        let sum = |f: fn(&Drove) -> f32| these.iter().map(|(_, d)| f(d)).sum::<f32>();
        println!(
            "{name:<36} {:7.1} {:7.1} {:8.2} {:9.2} {:7.1} {:5} {:6.3} {:8.0}",
            sum(|d| d.score) / n, sum(|d| d.clock) / n, sum(|d| d.crashes as f32) / n, sum(|d| d.rolls as f32) / sum(|d| d.clock) * 600.0,
            sum(|d| d.lies as f32) / 240.0 / n, sum(|d| d.late as f32), sum(|d| d.leans) / n, sum(|d| d.nanos as f32) / n,
        );
    };
    for part in all.chunk_by(|(a, _), (b, _)| (a.0, a.1, a.2, a.3) == (b.0, b.1, b.2, b.3)) {
        let r = part[0].0;
        line(format!("{:?} {:?} {} {:?}", r.0, r.1, r.2, r.3), &part.iter().collect::<Vec<_>>());
    }
    for &car in &cars {
        line(format!("{car:?}"), &all.iter().filter(|(r, _)| r.4 == car).collect::<Vec<_>>());
    }
}
