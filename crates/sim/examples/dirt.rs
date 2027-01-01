//! How long the bot takes round Divot Downs with each car, and how it gets on:
//! `cargo run --release -p sim --example dirt -- [CAR ...] [oval] [short] [trace] [rain]`, with one of the two ways on every lap,
//! or both of them one after the other. With `hill` it is the dirt bike round Bunker Hill.

use sim::{dirt::{FORK, JOIN, LAP}, *};

struct Run {
    laps: Vec<f32>,
    /// From the fork to where both ways are one again.
    parts: Vec<f32>,
    flights: u32,
    longest: f32,
    high: f32,
    seconds: f32,
    walls: u32,
    crashes: u32,
    slowest: f32,
    fastest: f32,
    drift: f32,
    loose: f32,
}

fn go(road: Road, car: CarKind, tires: Tires, short: bool, weather: Weather, trace: bool) -> Run {
    let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(road).with_weather(weather).with_car(car).with_tires(tires);
    let mut r = Run { laps: vec![], parts: vec![], flights: 0, longest: 0.0, high: 0.0, seconds: 0.0, walls: 0, crashes: 0, slowest: f32::MAX, fastest: 0.0, drift: 0.0, loose: 0.0 };
    let (mut input, mut events, mut last, mut forked) = (Input::default(), Vec::new(), 0.0, 0.0);
    let (oval, long) = (road == Road::DivotDowns, road.round().expect("a dirt track"));
    while w.phase != Phase::Done && w.clock < 400.0 {
        if w.tick % 8 == 0 {
            input = bot::drive_by(&w, short);
        }
        let before = w.road.progress(w.car.s);
        w.step(input, &mut events);
        input = input.spent();
        let now = w.road.progress(w.car.s);
        let lap = LAP * r.parts.len() as f32;
        if oval && before < lap + FORK && now >= lap + FORK {
            forked = w.clock;
        } else if oval && before < lap + LAP + JOIN && now >= lap + LAP + JOIN {
            r.parts.push(w.clock - forked);
        }
        r.high = r.high.max(w.car.fall.y - w.road.floor(w.car.x, w.car.s));
        if trace && w.tick % 24 == 0 {
            let t = dirt::short(w.car.s).map_or(w.car.s.rem_euclid(long), |(_, t)| t);
            let (y, floor) = (w.car.fall.y, w.road.floor(w.car.x, w.car.s));
            println!("{t:6.1} m  x {:5.1}  {:4.1} m/s  up {y:4.1} over {:4.1}  gas {:.1} brake {:.1} steer {:4.1}  yaw {:4.0} pitch {:4.0}",
                w.car.x, w.car.speed, y - floor, input.throttle, input.brake, input.steer, w.car.heading().to_degrees(),
                w.car.tumble.map_or(w.car.balance().pitch, |t| t.tilt.pitch).to_degrees());
        }
        if now >= long * (r.laps.len() + 1) as f32 {
            r.laps.push(w.clock - last);
            last = w.clock;
        }
        if now > 200.0 {
            r.slowest = r.slowest.min(w.car.speed);
            r.fastest = r.fastest.max(w.car.speed);
            r.drift = r.drift.max(w.car.drift.abs());
            r.loose += f32::from(w.road.under(w.car.x, w.car.s, 0.8) == Ground::Loose) / 240.0;
        }
        for e in events.drain(..) {
            match e {
                Event::Scrape | Event::Bump(_) => r.walls += 1,
                Event::Crash => r.crashes += 1,
                Event::Flew(seconds, ..) => (r.flights, r.longest) = (r.flights + 1, r.longest.max(seconds)),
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
    let has = |word: &str| words.iter().any(|w| w == word);
    let (road, hill) = if has("hill") { (Road::BunkerHill, true) } else { (Road::DivotDowns, false) };
    let ways: Vec<bool> = [false, true].into_iter().filter(|s| if hill { !*s } else { true }).filter(|s| !has("oval") && !has("short") || has(if *s { "short" } else { "oval" })).collect();
    // One kind of tires, by the first letter with a dash: -o.
    let kind = words.iter().find_map(|w| w.strip_prefix('-'));
    let only: Vec<&String> = words.iter().filter(|w| !w.starts_with('-') && !["rain", "oval", "short", "trace", "hill"].contains(&w.as_str())).collect();
    let cars = CarKind::EVERY.into_iter().filter(|c| road.only().is_none_or(|o| o == *c)).filter(|c| only.is_empty() || only.iter().any(|o| format!("{c:?}").to_lowercase() == **o));
    let on = |car: CarKind| Tires::ALL.into_iter().filter(move |t| !car.is_bike() || *t == Tires::Street);
    let weather = if rain { Weather::Rain } else { Weather::Clear };
    let all: Vec<_> = cars.flat_map(|c| on(c).map(move |t| (c, t))).filter(|(_, t)| kind.is_none_or(|k| t.name().to_lowercase().starts_with(k))).flat_map(|(c, t)| ways.iter().map(move |s| (c, t, *s))).collect();
    // Leaves something of the computer for others.
    let runs: Vec<Run> = std::thread::scope(|scope| {
        let trace = has("trace");
        let threads: Vec<_> = (0..8).map(|n| {
            let all = &all;
            scope.spawn(move || (n..all.len()).step_by(8).map(|i| (i, go(road, all[i].0, all[i].1, all[i].2, weather, trace))).collect::<Vec<_>>())
        }).collect();
        let mut runs: Vec<_> = threads.into_iter().flat_map(|t| t.join().expect("a round failed")).collect();
        runs.sort_by_key(|r| r.0);
        runs.into_iter().map(|r| r.1).collect()
    });
    for ((car, tires, short), r) in all.into_iter().zip(runs) {
        let list = |all: &[f32]| all.iter().map(|l| format!("{l:.1}")).collect::<Vec<_>>().join(" ");
        println!(
            "{:<11} {:<8} {} {weather:?} {:6.1} s  laps {:<15} parts {:<10} {:3.0}-{:3.0} m/s  drift {:3.0}  loose {:3.0} s  walls {} crashes {} flew {} ({:.1} s, {:.1} m)",
            format!("{car:?}"), tires.name(), if short { "short" } else { "oval " }, r.seconds, list(&r.laps), list(&r.parts), r.slowest, r.fastest, r.drift.to_degrees(), r.loose, r.walls, r.crashes, r.flights, r.longest, r.high
        );
    }
}
