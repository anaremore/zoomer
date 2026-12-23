//! Drives every car down the quarry with the bot, and says how each of its jumps went.
//!
//!     cargo run --release -p sim --example quarry -- [rounds] [car name]

use sim::{CarKind, DT, Event, Harm, Input, Mode, Phase, Road, World, bot, quarry};

fn main() {
    let mut words = std::env::args().skip(1);
    let rounds: u64 = words.next().and_then(|w| w.parse().ok()).unwrap_or(3);
    let only = words.next().unwrap_or_default().to_lowercase();
    let cars = CarKind::GARAGE.into_iter().filter(|c| c.spec().name.to_lowercase().contains(&only));
    // Speed at the lip, meters and seconds in the air, how hard it came down, and whether that paid.
    println!("jump: km/h, m, m/s down, + clean ! hard . short of the far side, h by the haul road");
    std::thread::scope(|scope| {
        let runs: Vec<_> = cars
            .flat_map(|c| (0..rounds).map(move |n| (c, if n % 3 == 0 { Mode::Race } else { Mode::Golf }, n + 1)))
            .map(|(car, mode, seed)| scope.spawn(move || round(car, mode, seed)))
            .collect();
        for run in runs {
            println!("{}", run.join().expect("a round failed"));
        }
    });
}

fn round(car: CarKind, mode: Mode, seed: u64) -> String {
    let density = [100_000.0, 130.0, 80.0, 50.0][seed as usize % 4];
    let mut w = World::with_mode(seed, density, mode).with_road(Road::QuarryDrop).with_car(car).with_harm(Harm::Normal);
    let (mut input, mut events) = (Input::default(), Vec::new());
    let mut out = format!("{:<12.12}{:<5}", car.spec().name, format!("{mode:?}"));
    let (mut left, mut clean, mut hard, mut next) = (None, 0, 0.0_f32, 0);
    let mut hits = 0;
    for i in 0..(400.0 / DT) as usize {
        if i % 8 == 0 {
            input = bot::drive(&w);
        }
        let was = w.car;
        w.step(input, &mut events);
        for e in events.drain(..) {
            match e {
                Event::Flew(..) => clean += 1,
                Event::Bump(lost) => hard = hard.max(lost),
                Event::Hit(_) => hits += 1,
                _ => {}
            }
        }
        if let Some(j) = quarry::JUMPS.get(next).filter(|j| was.s <= j.lip && w.car.s > j.lip) {
            if w.car.x < quarry::SIDE {
                left = Some((w.car.s, w.clock, w.car.speed, clean, j.land));
                hard = 0.0;
            } else {
                out += "      h     ";
                next += 1;
            }
        }
        let flies = w.car.fall.y > quarry::floor(w.car.x, w.car.s) + 0.06;
        if let Some((s, t, v, before, land)) = left.filter(|_| !flies && w.clock > 0.0) {
            if w.clock - t > 0.05 {
                let mark = if w.car.s < land { "." } else if clean > before { "+" } else if hard > 0.0 { "!" } else { " " };
                let met = was.fall.rise.min(0.0).abs() + quarry::slope(w.car.x, w.car.s).1 * w.car.speed;
                out += &format!(" {:3.0} {:3.0} {met:2.0}{mark}", v * 3.6, w.car.s - s);
                left = None;
                next += 1;
            }
        }
        if std::env::var("LATE").is_ok_and(|v| v.parse::<f32>().is_ok_and(|v| w.clock > v)) && i % 60 == 0 {
            let (c, b) = (&w.car, &w.ball);
            println!(
                "{:.2} car x {:.1} y {:.1} s {:.1} v {:.1} head {:.2} gear {} | ball x {:.1} y {:.1} s {:.1} v {:.1} {:.1} | steer {:.1} gas {:.1} brake {:.1} hand {} foot {:?} broken {}",
                w.clock, c.x, c.fall.y, c.s, c.speed, c.heading(), c.gear, b.pos.x, b.pos.y, b.pos.s, b.vel.x, b.vel.s,
                input.steer, input.throttle, input.brake, input.handbrake, w.foot.map(|f| f.act), w.disabled(),
            );
        }
        if w.phase == Phase::Done {
            break;
        }
    }
    let flight = w.quarry.unwrap_or_default();
    out + &format!(
        " | {} {:.0} s, {} strokes, {} net, {hits} hits, {} crashes, {} deaths, {} clean, style {:.0}, at {:.0}",
        if w.phase == Phase::Done { "done" } else { "STUCK" }, w.clock, w.strokes, w.net_strokes(), w.crashes, w.deaths, flight.clean, w.style, w.car.s,
    )
}
