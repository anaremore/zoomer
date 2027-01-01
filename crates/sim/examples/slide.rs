//! What a bike does in one turn to the right on dirt, or on a road, ridden in different ways:
//! `cargo run --release -p sim --example slide -- [trace|oval] [Scooter|Cruiser|Rocket|DirtBike] [road] [in|out|ahead|back]`

use sim::{CarKind, DT, Event, Help, Input, Mode, Phase, Road, World};

fn says(word: &str) -> bool {
    std::env::args().any(|a| a == word)
}

fn kind() -> CarKind {
    CarKind::EVERY.into_iter().find(|k| k.is_bike() && says(&format!("{k:?}"))).unwrap_or(CarKind::DirtBike)
}

fn road() -> Road {
    if says("road") { Road::LongDrive } else { Road::DivotDowns }
}

/// Where the rider has their weight.
fn weight() -> (f32, f32) {
    let one = |plus: &str, minus: &str| f32::from(says(plus)) - f32::from(says(minus));
    (one("in", "out"), one("ahead", "back") * sim::LEANS)
}

/// Round the oval with the back hanging out, on this line in the turns and at most this fast before them. Says how
/// long the laps were, how far it slid at most and on average in the turns, and how often it hit something.
fn oval(help: Help, line: f32, enter: f32, much: f32, backs: bool, trace: bool) {
    let road = road();
    let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(road).with_car(kind());
    let (mut events, mut laps, mut last, mut hits, mut most, mut slid, mut turns) = (Vec::new(), Vec::new(), 0.0, 0, 0.0_f32, 0.0, 0.0_f32);
    while w.phase != Phase::Done && w.clock < 150.0 {
        let c = &w.car;
        let v = c.speed.max(5.0);
        let (here, soon) = (road.curvature(c.s) , road.curvature(c.s + v * 0.35));
        let on = if soon != 0.0 { line } else { -1.0 };
        let vx = v * c.yaw.sin();
        // What the line asks for, and what it gets.
        let asks = soon * road.gain(c.x, c.s) * v * v + ((on - c.x) * 1.2 - vx * 1.9).clamp(-7.0, 7.0);
        let bank = -9.81 * road.slope(c.x, c.s).0;
        let steer = ((asks - bank) / 11.5 - (c.drift * asks.signum() - 0.3).max(0.0) * asks.signum() * 1.2).clamp(-1.0, 1.0);
        let turning = here != 0.0;
        // As fast as the turn can be held, by the gas alone.
        let holds = ((much + bank.abs()) / (here.abs() * road.gain(c.x, c.s)).max(1e-4)).sqrt();
        let gas = if turning { (0.8 + (holds - v) * 0.3).clamp(0.0, 1.0) } else { 1.0 };
        let ahead = road.curvature(c.s + 25.0) != 0.0 && !turning;
        // Or the back brake does it, in the turn.
        let locks = backs && turning && v > holds + 1.5 && c.balance().lean.abs() > 0.3;
        let input = Input { steer, handbrake: locks, throttle: if ahead && v > enter { 0.0 } else { gas }, brake: if ahead && v > enter + 2.0 { 0.8 } else { 0.0 }, help, ..Input::default() };
        if trace && w.tick % 48 == 0 {
            println!("   s {:5.0}  x {:5.1}  {v:4.1} m/s  steer {steer:4.1}  lean {:4.0}  drift {:4.0}", c.s, c.x, c.balance().lean.to_degrees(), c.drift.to_degrees());
        }
        if turning {
            (most, slid, turns) = (most.max(c.drift.abs()), slid + c.drift.abs(), turns + 1.0);
        }
        w.step(input, &mut events);
        hits += events.drain(..).filter(|e| matches!(e, Event::Scrape | Event::Bump(_) | Event::Thrown(_))).count();
        if road.progress(w.car.s) >= sim::dirt::LAP * (laps.len() + 1) as f32 {
            laps.push(w.clock - last);
            last = w.clock;
        }
    }
    println!("{help:?} line {line:4.1} enters at {enter}, holds {much}, back brake {backs}: laps {laps:.1?}  slid {:.0}, {:.0} on average  hits {hits}", most.to_degrees(), (slid / turns.max(1.0)).to_degrees());
}

fn main() {
    if std::env::args().any(|a| a == "oval") {
        for line in [-6.5, -2.0, 3.0] {
            for (enter, backs) in [(25.0, false), (27.0, false), (29.0, false), (29.0, true), (31.0, true), (33.0, true)] {
                for much in [11.0, 13.0] {
                    oval(Help::Normal, line, enter, much, backs, false);
                }
            }
        }
        return oval(Help::Normal, -2.0, 31.0, 13.0, true, true);
    }
    let trace = std::env::args().any(|a| a == "trace");
    // When the back brake is held, when there is gas, and how far round the nose is when the rider straightens up.
    type Way = (&'static str, (f32, f32), (f32, f32), f32);
    let ways: [Way; 7] = [
        ("lean", (0.0, 0.0), (9.0, 0.0), 9.0),
        ("lean, half gas", (0.0, 0.0), (0.0, 0.5), 9.0),
        ("lean, full gas", (0.0, 0.0), (0.0, 1.0), 9.0),
        ("tap, gas", (0.25, 0.50), (0.50, 1.0), 9.0),
        ("long, gas", (0.25, 1.00), (1.00, 1.0), 9.0),
        ("tap, gas, up", (0.25, 0.50), (0.50, 1.0), 1.2),
        ("tap, no gas", (0.25, 0.50), (9.0, 0.0), 9.0),
    ];
    for help in [Help::Relaxed, Help::Normal, Help::Sim] {
        for from in [12.0, 18.0, 26.0] {
            println!("{help:?} at {from} m/s");
            for (name, brakes, (gas, much), up) in ways {
                let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(road()).with_car(kind());
                w.phase = Phase::Playing;
                (w.car.x, w.car.s, w.car.speed, w.boost) = (0.0, 60.0, from, 0.0);
                let (mut x, mut z, mut turned, mut nose, mut most, mut events) = (0.0_f32, 0.0_f32, 0.0_f32, None, 0.0_f32, Vec::new());
                let (mut end, mut fell) = (None, None);
                for i in 0..(4.0 / DT) as usize {
                    let t = i as f32 * DT;
                    let steer = if w.car.heading() > up || nose.is_some() && up < 9.0 { 0.0 } else { 1.0 };
                    let input = Input { steer, throttle: if t >= gas { much } else { 0.0 }, handbrake: (brakes.0..brakes.1).contains(&t), help, walk: weight(), ..Input::default() };
                    let yaw = w.car.yaw;
                    w.step(input, &mut events);
                    let step = w.car.yaw - yaw;
                    turned += step - (step / std::f32::consts::TAU).round() * std::f32::consts::TAU;
                    (x, z) = (x + w.car.speed * turned.sin() * DT, z + w.car.speed * turned.cos() * DT);
                    (w.car.x, w.car.s) = (0.0, 60.0);
                    most = if w.car.drift.abs() > most.abs() { w.car.drift } else { most };
                    if events.drain(..).any(|e| matches!(e, Event::Thrown(_))) {
                        fell = Some(t);
                        break;
                    }
                    if turned + w.car.drift > 1.571 && nose.is_none() {
                        nose = Some(t);
                    }
                    if trace && i % 24 == 0 {
                        println!("      {t:4.1} s  {:4.1} m/s  turned {:4.0}  drift {:4.0}  lean {:4.0}", w.car.speed, turned.to_degrees(), w.car.drift.to_degrees(), w.car.balance().lean.to_degrees());
                    }
                    if turned > 1.571 {
                        end = Some((t, w.car.speed));
                        break;
                    }
                }
                let say = match (end, fell) {
                    (_, Some(t)) => format!("FELL at {t:.1} s"),
                    (Some((t, v)), _) => format!("round in {t:.2} s, {v:4.1} m/s out, {z:4.1} m ahead, {x:4.1} aside"),
                    _ => format!("turned {:.0} in 4 s, {:.1} m/s", turned.to_degrees(), w.car.speed),
                };
                println!("  {name:16} nose {:5}  slid {:4.0}  {say}", nose.map_or("-".into(), |t| format!("{t:.2}")), most.to_degrees());
            }
        }
    }
}
