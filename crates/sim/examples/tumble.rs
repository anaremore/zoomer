//! Has the bot take every car over the ramps, and prints how it came down from them. Then drives off the banked sides,
//! from gently to far too fast, and prints what that ended on.
//!
//!     cargo run --release -p sim --example tumble -- [rounds] [road] [car name] [exits]
//!     cargo run --release -p sim --example tumble -- trace [road] [car name] [x] [degrees] [speed]

use sim::{Car, CarKind, Event, Fall, Harm, Input, Mode, NO_TRAFFIC, Phase, Road, Setup, TICK_RATE, Weather, World};

const ROADS: [Road; 3] = [Road::Downhill, Road::MovieStudio, Road::QuarryDrop];

fn cars(words: &[String]) -> Vec<CarKind> {
    let all: Vec<CarKind> = CarKind::GARAGE.into_iter().filter(|k| !k.is_bike()).collect();
    let some: Vec<CarKind> = all.iter().copied().filter(|k| words.iter().any(|w| format!("{k:?}").eq_ignore_ascii_case(w))).collect();
    if some.is_empty() { all } else { some }
}

/// What a car rests on: its wheels, a side or its roof.
fn side(car: &Car) -> usize {
    let up = car.tumble.map_or(1.0, |t| t.tilt.up());
    if up > 0.5 { 0 } else if up > -0.5 { 1 } else { 2 }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words.iter().any(|w| w == "trace") {
        let n: Vec<f32> = words.iter().filter_map(|w| w.parse().ok()).collect();
        let road = ROADS.into_iter().find(|r| words.contains(&format!("{r:?}"))).unwrap_or(ROADS[0]);
        let (lip, from) = lip(road);
        let yaw = n[1].to_radians();
        println!("{}", ["wheels", "side", "roof", "never still"][exit(road, cars(&words)[0], n[0] - yaw.tan() * from * 0.5, lip - from, yaw, n[2], true)]);
        return;
    }
    let rounds: u64 = words.iter().find_map(|w| w.parse().ok()).unwrap_or(16);
    let roads = ROADS.into_iter().filter(|r| {
        let name = format!("{r:?}");
        words.iter().any(|w| *w == name) || !ROADS.iter().any(|r| words.contains(&format!("{r:?}")))
    });
    for road in roads {
        if words.iter().any(|w| w == "exits") {
            exits(road, &cars(&words));
        } else {
            races(road, &cars(&words), rounds);
        }
    }
}

fn races(road: Road, cars: &[CarKind], rounds: u64) {
    println!("{road:?}: the bot's races, and what it came down on");
    for &car in cars {
        let (mut spent, mut worst, mut crashes, mut flown, mut late) = (0.0_f32, 0.0_f32, 0, 0, 0);
        let (mut downs, mut lies) = ([0; 3], 0);
        for seed in 1..=rounds {
            let harm = if road == Road::Downhill { Harm::Off } else { Harm::Normal };
            let density = if road == Road::Downhill { NO_TRAFFIC } else { 1 };
            let setup = Setup { road, mode: Mode::Race, density, car, harm, weather: Weather::Clear, tires: Default::default(), seed };
            let mut w = setup.world().with_slot(seed as usize % 4);
            let (mut input, mut events) = (Input::default(), Vec::new());
            let mut up = 0;
            while w.phase != Phase::Done && w.clock < 240.0 {
                if w.tick % 24 == 0 {
                    input = sim::bot::drive(&w);
                }
                w.step(input, &mut events);
                (input.door, input.jump) = (false, false);
                flown += events.drain(..).filter(|e| matches!(e, Event::Flew(..))).count();
                if w.foot.is_some() {
                    lies += 1;
                    continue;
                }
                if w.car.tumble.is_some_and(|t| t.load <= 0.0 && !t.scrapes) {
                    up += 1;
                } else if up > 0 && w.car.tumble.is_none_or(|t| t.load > 0.9 || t.scrapes && w.car.speed.abs() < 1.0) {
                    if up > TICK_RATE / 4 {
                        downs[side(&w.car)] += 1;
                    }
                    up = 0;
                }
            }
            if w.phase != Phase::Done {
                late += 1;
                println!("    seed {seed} is stuck at {:.0}, {:.1} across", w.car.s, w.car.x);
                if let Some(walker) = &w.foot {
                    println!("      {walker:?}\n      {:?} {:?}", w.loose_at(w.ride as usize), w.car.damage);
                }
            }
            spent += w.clock;
            worst = worst.max(w.clock);
            crashes += w.crashes;
        }
        let n = rounds as f32;
        println!(
            "  {:16} {:6.1} s, worst {:5.1}, {:4.1} crashes, {:4.1} good flights, landed {:3} wheels {:2} side {:2} roof, {:4.1} s on foot, {late} never finished",
            car.spec().name, spent / n, worst, crashes as f32 / n, flown as f32 / n, downs[0], downs[1], downs[2], lies as f32 / TICK_RATE as f32 / n,
        );
    }
}

/// Where one drives off, and how far before that to start.
fn lip(road: Road) -> (f32, f32) {
    if road == Road::QuarryDrop { (1075.0, 40.0) } else { (road.ramps()[0].lip, 26.0) }
}

/// Every car over a lip from different places, at different angles and speeds.
fn exits(road: Road, cars: &[CarKind]) {
    let (lip, from) = lip(road);
    let starts = if road == Road::QuarryDrop { [-3.5, -7.0, 5.0] } else { [3.35, 1.5, 0.0] };
    println!("{road:?}: over the lip at {lip}, straight and across. W is wheels, S side, R roof");
    for &car in cars {
        print!("  {:16}", car.spec().name);
        for x in starts {
            for degrees in [0.0_f32, 4.0, 10.0, 18.0] {
                print!(" ");
                for speed in [12.0, 20.0, 28.0, 36.0, 46.0] {
                    let yaw = degrees.to_radians();
                    print!("{}", ["W", "S", "R", "?"][exit(road, car, x - yaw.tan() * from * 0.5, lip - from, yaw, speed, false)]);
                }
            }
            print!("  |");
        }
        println!();
    }
}

fn exit(road: Road, kind: CarKind, x: f32, s: f32, yaw: f32, speed: f32, says: bool) -> usize {
    let setup = Setup { road, mode: Mode::Race, density: NO_TRAFFIC, car: kind, harm: Harm::Off, weather: Weather::Clear, tires: Default::default(), seed: 1 };
    let mut w: World = setup.world();
    let mut events = Vec::new();
    while w.phase != Phase::Playing {
        w.step(Input::default(), &mut events);
    }
    w.car = Car::new(kind);
    (w.car.x, w.car.s, w.car.yaw, w.car.speed, w.car.gear) = (x, s, yaw, speed, 3);
    w.car.fall = Fall { y: road.floor(x, s), rise: 0.0 };
    let mut still = 0;
    for _ in 0..16 * TICK_RATE {
        // Down again, the driver brakes and turns back along the road.
        let lands = w.car.s > lip(road).0 + 5.0 && w.car.grounded() > 0.5;
        let steer = if lands { (-2.0 * w.car.heading()).clamp(-1.0, 1.0) } else { 0.0 };
        w.step(Input { steer, brake: if lands { 0.4 } else { 0.0 }, ..Input::default() }, &mut events);
        events.retain(|e| !matches!(e, Event::Scrape));
        let (car, t) = (&w.car, w.car.tumble.unwrap_or_default());
        if says && (w.tick % 12 == 0 || !events.is_empty()) && car.s > lip(road).0 - 12.0 {
            println!(
                "{:6.2} s {:7.1} {:5.1} across {:5.1} m/s yaw {:5.2} spin {:5.2} | up {:5.2} {:5.1} | roll {:5.2} {:5.2} pitch {:5.2} {:5.2} | load {:.2} {} {events:?}",
                w.clock, car.s, car.x, car.speed, car.heading(), car.spin, car.fall.y - road.floor(car.x, car.s), car.fall.rise, t.tilt.roll, t.tilt.rolling, t.tilt.pitch, t.tilt.pitching, t.load, if t.scrapes { "scrapes" } else { "" },
            );
        }
        events.clear();
        still = if w.car.speed.abs() < 0.3 { still + 1 } else { 0 };
        if still > TICK_RATE && w.car.tumble.is_none_or(|t| t.tilt.rolling.abs() + t.tilt.pitching.abs() < 0.05) {
            break;
        }
    }
    let settled = w.car.tumble.is_none_or(|t| t.load > 0.9 || t.scrapes && t.tilt.rolling.abs() + t.tilt.pitching.abs() < 0.2);
    if settled { side(&w.car) } else { 3 }
}
