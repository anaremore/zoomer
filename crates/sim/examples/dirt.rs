//! How long the bot takes round Divot Downs with each car, and how it gets on:
//! `cargo run --release -p sim --example dirt -- [CAR] [rain]`

use sim::{dirt::LAP, *};

struct Run {
    laps: Vec<f32>,
    seconds: f32,
    walls: u32,
    crashes: u32,
    slowest: f32,
    fastest: f32,
    drift: f32,
    loose: f32,
}

fn go(car: CarKind, tires: Tires, weather: Weather) -> Run {
    let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(Road::DivotDowns).with_weather(weather).with_car(car).with_tires(tires);
    let mut r = Run { laps: vec![], seconds: 0.0, walls: 0, crashes: 0, slowest: f32::MAX, fastest: 0.0, drift: 0.0, loose: 0.0 };
    let (mut input, mut events, mut last) = (Input::default(), Vec::new(), 0.0);
    while w.phase != Phase::Done && w.clock < 400.0 {
        if w.tick % 8 == 0 {
            input = bot::drive(&w);
        }
        w.step(input, &mut events);
        input = input.spent();
        if w.car.s >= LAP * (r.laps.len() + 1) as f32 {
            r.laps.push(w.clock - last);
            last = w.clock;
        }
        if w.car.s > 200.0 {
            r.slowest = r.slowest.min(w.car.speed);
            r.fastest = r.fastest.max(w.car.speed);
            r.drift = r.drift.max(w.car.drift.abs());
            r.loose += f32::from(w.road.under(w.car.x, w.car.s, 0.8) == Ground::Loose) / 240.0;
        }
        for e in events.drain(..) {
            match e {
                Event::Scrape | Event::Bump(_) => r.walls += 1,
                Event::Crash => r.crashes += 1,
                _ => {}
            }
        }
    }
    r.seconds = w.clock;
    r
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).map(|a| a.to_lowercase()).collect();
    let rain = words.iter().any(|w| w == "rain");
    let only = words.iter().find(|w| *w != "rain");
    let cars = CarKind::EVERY.into_iter().filter(|c| only.is_none_or(|o| format!("{c:?}").to_lowercase() == *o));
    let on = |car: CarKind| Tires::ALL.into_iter().filter(move |t| !car.is_bike() || *t == Tires::Street);
    let all: Vec<_> = cars.flat_map(|c| on(c).map(move |t| (c, t, if rain { Weather::Rain } else { Weather::Clear }))).collect();
    // Leaves something of the computer for others.
    let share = all.len().div_ceil(8);
    let runs: Vec<Run> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..8).map(|n| {
            let all = &all;
            scope.spawn(move || (n * share..all.len().min((n + 1) * share)).map(|i| go(all[i].0, all[i].1, all[i].2)).collect::<Vec<_>>())
        }).collect();
        threads.into_iter().flat_map(|t| t.join().expect("a round failed")).collect()
    });
    for ((car, tires, weather), r) in all.into_iter().zip(runs) {
        let laps: Vec<_> = r.laps.iter().map(|l| format!("{l:.1}")).collect();
        println!(
            "{:<11} {:<8} {weather:?} {:6.1} s  laps {:<17} {:3.0}-{:3.0} m/s  drift {:3.0}  loose {:3.0} s  walls {} crashes {}",
            format!("{car:?}"), tires.name(), r.seconds, laps.join(" "), r.slowest, r.fastest, r.drift.to_degrees(), r.loose, r.walls, r.crashes
        );
    }
}
