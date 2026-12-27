//! How long the bot needs for a round of golf on each bike, over many rounds.
//!
//!     cargo run --release -p sim --example bots -- [rounds of each kind] [race] [quarry | studio | airport | drive] [cars...]
//!     cargo run --release -p sim --example bots -- trace CAR ROAD SEED

use sim::{CarKind, DT, Event, Input, Mode, Phase, Road, TICK_RATE, World, airport};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Seconds after which a round counts as one that never ends.
const LONGEST: f32 = 900.0;
/// Around the place where the jet has its wheels on the runway.
const WATCHED: std::ops::Range<f32> = 2250.0..2650.0;

#[derive(Clone, Copy, Default)]
struct Round {
    seconds: f32,
    strokes: u32,
    /// Those left after style.
    net: u32,
    off: u32,
    died: u32,
    done: bool,
    /// Seconds on foot, going back, reversing, and hardly moving.
    on: [f32; 4],
    /// How they came off: walking, over a wheel, sliding, and hit while going there, turning or going back.
    falls: [u32; 6],
    /// Through doors, under feet, stars, past suitcases, between the wheels of the jet, through the rows of blocks, and bumps.
    tricks: [u32; 7],
    style: f32,
    /// Where the car is each time the jet touches down, and the steps at which it comes to and leaves the place where
    /// it can meet the wheels. Only at the airport.
    jets: [f32; 12],
    there: (u32, u32),
}

fn play(kind: CarKind, (road, mode): (Road, Mode), seed: u64, talks: bool) -> Round {
    let mut w = World::with_mode(seed, 80.0, mode).with_road(road).with_car(kind);
    if road == Road::FinalApproach && seed % 2 == 0 {
        // Half of them start like a match and half like a ranked round alone: the jet has to suit both.
        w.show_intro();
    }
    let (mut input, mut r) = (Input::default(), Round::default());
    let (mut strokes, mut next) = (0, 0.0);
    let mut before: Vec<String> = Vec::new();
    while w.phase != Phase::Done && w.clock < LONGEST {
        if w.tick % 8 == 0 {
            input = sim::bot::drive(&w);
        }
        let mut events = Vec::new();
        let (car, walks) = (w.car, w.foot.is_some());
        if talks && w.tick % 60 == 0 {
            let mut all: Vec<_> = (0..w.traffic.vehicles.len()).filter(|&i| i != w.ride as usize).filter_map(|i| Some((i, w.vehicle(i)?))).collect();
            all.sort_by(|a, b| (a.1.s - car.s).abs().total_cmp(&(b.1.s - car.s).abs()));
            let near: Vec<String> = all.iter().take(3).map(|(i, b)| format!("{:?} {:+.1} {:+.1} at {:.0}", w.traffic.vehicles[*i].kind, b.x - car.x, b.s - car.s, b.vs)).collect();
            before.push(format!("          {:.2} x {:.1} {:.1} m/s @ {:.0} steer {:.1} gas {:.1} brake {:.1}: {}", w.clock, car.x, car.speed, car.heading().to_degrees(), input.steer, input.throttle, input.brake, near.join(", ")));
            if before.len() > 8 {
                before.remove(0);
            }
        }
        w.step(input, &mut events);
        if road == Road::FinalApproach {
            let beat = w.beat(w.tick);
            if beat % airport::ROUND == airport::LANDS && let Some(at) = r.jets.get_mut((beat / airport::ROUND) as usize) {
                *at = w.car.s;
            }
            if WATCHED.contains(&w.car.s) {
                r.there = (if r.there.0 == 0 { beat } else { r.there.0 }, beat);
            }
        }
        for e in &events {
            match e {
                Event::Thrown(_) => {
                    r.off += 1;
                    let (b, turned) = (car.balance(), car.heading().cos());
                    let why = if walks { 0 } else if b.pitch.abs() > 0.9 { 1 } else if b.slide > 0.9 || car.drift.abs() > 1.1 { 2 } else if turned > 0.7 { 3 } else if turned > -0.7 { 4 } else { 5 };
                    r.falls[why] += 1;
                    if talks {
                        println!("{}", before.join("\n"));
                        println!("        cause {why}: {:.1} m/s, lean {:.2} pitch {:.2} slide {:.2} drift {:.2} hand {} brake {:.1}", car.speed, b.lean, b.pitch, b.slide, car.drift, input.handbrake, input.brake);
                    }
                }
                Event::Died => r.died += 1,
                Event::Stunt(trick, _) => r.tricks[*trick as usize] += 1,
                Event::Bump(_) => {
                    r.tricks[6] += 1;
                    continue;
                }
                _ => continue,
            }
            if talks {
                println!("{:6.1}  {e:?}", w.clock);
            }
        }
        let turned = w.car.heading().cos();
        let what = if w.foot.is_some() { 0 } else if w.car.speed < -0.5 { 2 } else if w.car.speed.abs() < 1.5 { 3 } else if turned < 0.0 { 1 } else { 4 };
        if let Some(on) = r.on.get_mut(what) {
            *on += DT;
        }
        if talks && (w.clock >= next || w.strokes as i32 != strokes) {
            (next, strokes) = (w.clock + 2.0, w.strokes as i32);
            println!(
                "{:6.1}  {} strokes, car {:6.1} {:5.1} at {:5.1} m/s turned {:4.0}, ball {:6.1} {:5.1} at {:5.1} m/s, steer {:4.1} gas {:.1} brake {:.1} hand {}{}",
                w.clock, w.strokes, w.car.s, w.car.x, w.car.speed, w.car.heading().to_degrees(), w.ball.pos.s, w.ball.pos.x, w.ball.vel.s,
                input.steer, input.throttle, input.brake, input.handbrake, if w.foot.is_some() { ", on foot" } else { "" }
            );
        }
    }
    if talks && let Some(foot) = w.foot {
        println!("{foot:?}\n{:?}\n{:?} at hand {:?} {:?}\n{:?}", w.vehicle(w.ride as usize), w.car.damage, w.at_hand(), w.work_at_hand(), sim::bot::drive(&w));
        for l in &w.loose {
            println!("{} {:?} {:?} {:.1}", l.vehicle, l.body, l.empty.map(|e| e.keeper), l.roll);
        }
    }
    Round { seconds: w.clock, strokes: w.strokes as u32, net: w.net_strokes(), done: w.phase == Phase::Done, style: w.style, ..r }
}

/// When the jet has to touch down, so that most of them see it with its wheels down from close by.
fn time_the_jet(all: &[Round]) {
    let down = ((airport::LIFTS_OFF - airport::TOUCHDOWN) / airport::ROLLS * TICK_RATE as f32) as u32;
    let sees = |r: &&Round, lands: u32| {
        let (from, to) = r.there;
        // The first one that is not gone yet when they get there.
        let first = (from + airport::ROUND - (lands + down) % airport::ROUND) / airport::ROUND * airport::ROUND + lands;
        to > 0 && (first.saturating_sub(airport::ROUND)..=first + airport::ROUND).step_by(airport::ROUND as usize).any(|t| t <= to && t + down >= from)
    };
    let share = |lands: u32| all.iter().filter(|r| sees(r, lands)).count() as f32 / all.len() as f32;
    let list: Vec<String> = (0..24).map(|s| format!("{s} s {:.0}%", 100.0 * share(s * TICK_RATE))).collect();
    println!("Close to the wheels if LANDS were: {}. As it is: {:.0}%", list.join(", "), 100.0 * share(airport::LANDS));
    let mut there: Vec<u32> = all.iter().filter(|r| r.there.1 > 0).map(|r| r.there.0 / TICK_RATE).collect();
    there.sort_unstable();
    println!("They get there at: {there:?} s");
    for r in all.iter().take(12) {
        println!("  at each touchdown: {}", r.jets.iter().filter(|s| **s != 0.0).map(|s| format!("{s:.0}")).collect::<Vec<_>>().join(", "));
    }
}

fn main() {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let mut says = |what: &str| words.iter().position(|w| w == what).map(|i| words.remove(i)).is_some();
    let mode = if says("race") { Mode::Race } else { Mode::Golf };
    let only = [("quarry", Road::QuarryDrop), ("studio", Road::MovieStudio), ("airport", Road::FinalApproach), ("drive", Road::HardDrive)].into_iter().find(|(name, _)| says(name)).map(|(_, road)| road);
    let everything = says("all");
    let car = |word: &str| CarKind::EVERY.into_iter().find(|k| format!("{k:?}").to_lowercase() == word);
    if words.first().is_some_and(|w| w == "trace") {
        let number = |i: usize| words.get(i).and_then(|w| w.parse::<u64>().ok()).unwrap_or(0);
        play(car(&words[1]).expect("no such car"), (only.unwrap_or_else(|| Road::ALL[number(2) as usize]), mode), number(3), true);
        return;
    }
    let rounds = words.first().and_then(|w| w.parse().ok()).unwrap_or(20);
    let mut kinds: Vec<CarKind> = words.iter().skip(1).filter_map(|w| car(w)).collect();
    if kinds.is_empty() {
        kinds = CarKind::EVERY.into_iter().filter(|k| everything || k.is_bike()).collect();
    }
    // One that is named needn't be in any menu yet.
    let roads = Road::ALL.into_iter().filter(move |r| only.is_none() && Road::LEGENDARY.contains(r)).chain(only);
    let boards: Vec<(CarKind, Road, u64)> =
        kinds.iter().flat_map(|k| roads.clone().flat_map(move |r| (1..=rounds).map(move |s| (*k, r, s)))).collect();
    let next = AtomicUsize::new(0);
    let mut all = vec![Round::default(); boards.len()];
    std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            while let Some(&(kind, road, seed)) = boards.get(next.load(Ordering::Relaxed)) {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let (kind, road, seed) = boards.get(i).copied().unwrap_or((kind, road, seed));
                if i < boards.len() {
                    mine.push((i, play(kind, (road, mode), seed, false)));
                }
            }
            mine
        };
        // Leaves something of the computer for others.
        let threads: Vec<_> = (0..8).map(|_| scope.spawn(work)).collect();
        for (i, r) in threads.into_iter().flat_map(|t| t.join().expect("a round failed")) {
            all[i] = r;
        }
    });
    let many = rounds as usize;
    let sum = |name: String, some: &[Round]| {
        let mut times: Vec<f32> = some.iter().map(|r| r.seconds).collect();
        times.sort_by(f32::total_cmp);
        let mean = |f: &dyn Fn(&Round) -> f32| some.iter().map(f).sum::<f32>() / some.len() as f32;
        let late = some.iter().filter(|r| r.seconds > 300.0).count();
        println!(
            "{name:<26} median {:4.0} s, 9 of 10 {:4.0}, worst {:4.0}, {late:3} over 300 s, {:3} never; {:4.1} strokes, off {:.1}, died {:.1}, on foot {:3.0} s, back {:3.0}, reverse {:3.0}, stands {:3.0}",
            times[times.len() / 2], times[times.len() * 9 / 10], times[times.len() - 1], some.iter().filter(|r| !r.done).count(),
            mean(&|r| r.strokes as f32), mean(&|r| r.off as f32), mean(&|r| r.died as f32),
            mean(&|r| r.on[0]), mean(&|r| r.on[1]), mean(&|r| r.on[2]), mean(&|r| r.on[3]),
        );
        let falls = ["walking", "over a wheel", "sliding", "hit going there", "turning", "going back"];
        let falls: Vec<String> = falls.iter().enumerate().map(|(i, name)| format!("{name} {:.1}", mean(&|r| r.falls[i] as f32))).collect();
        println!("{:<26} fell: {}", "", falls.join(", "));
        let tricks: Vec<String> = ["doors", "feet", "stars", "carry-ons", "wingmen", "pins", "bumps"].iter().enumerate().map(|(i, name)| format!("{name} {:.1}", mean(&|r| r.tricks[i] as f32))).collect();
        println!("{:<26} {}, style {:.0}", "", tricks.join(", "), mean(&|r| r.style));
    };
    let each = all.len() / kinds.len();
    for (kind, (mine, played)) in kinds.iter().zip(all.chunks(each).zip(boards.chunks(each))) {
        for (some, b) in mine.chunks(many).zip(played.chunks(many)) {
            sum(format!("{kind:?} {}", b[0].1.name()), some);
        }
        sum(format!("{kind:?}, all"), mine);
        let mut worst: Vec<_> = mine.iter().zip(played).collect();
        worst.sort_by(|a, b| b.0.seconds.total_cmp(&a.0.seconds));
        let worst: Vec<String> = worst.iter().take(6).map(|(r, b)| format!("{:?} {} {:.0} s", b.1, b.2, r.seconds)).collect();
        println!("  worst: {}", worst.join(", "));
    }
    if mode == Mode::Golf && let Some(road) = only {
        let (mut nets, mut times): (Vec<u32>, Vec<f32>) = all.iter().map(|r| (r.net, r.seconds)).unzip();
        nets.sort_unstable();
        times.sort_by(f32::total_cmp);
        let share = |par: u32| 100 * nets.iter().filter(|n| **n > par).count() / nets.len();
        println!("Median {} strokes after style and {:.0} s; par is {}, {:.0} s. More than par needs:", nets[nets.len() / 2], times[times.len() / 2], road.par(), road.par_time());
        println!("  {}", (road.par().saturating_sub(4)..=road.par() + 4).map(|par| format!("{par} {} %", share(par))).collect::<Vec<_>>().join(", "));
    }
    if only == Some(Road::FinalApproach) {
        time_the_jet(&all);
    }
}
