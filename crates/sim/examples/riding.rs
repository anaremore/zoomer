//! Measures how the bikes ride, and what it takes to fall off one.
//!
//!     cargo run --release -p sim --example riding -- [rounds, or the name of a car]

use sim::{CarKind, DT, Event, Help, Input, Mode, Phase, Road, Weather, World};
use std::sync::atomic::{AtomicUsize, Ordering};

const MPH: f32 = 0.447_04;

fn field(kind: CarKind, x: f32, speed: f32) -> World {
    let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_car(kind);
    w.phase = Phase::Playing;
    (w.car.x, w.car.s, w.car.speed, w.boost) = (x, 500.0, speed, 0.0);
    w
}

/// Rides for so long, on a road without end or sides unless it is off the asphalt. Says
/// when the rider came off, if so.
fn ride(w: &mut World, seconds: f32, mut hands: impl FnMut(&World, f32) -> Input) -> Option<f32> {
    let x = w.car.x;
    for i in 0..(seconds / DT) as usize {
        let now = i as f32 * DT;
        let mut events = Vec::new();
        let input = hands(w, now);
        w.step(input, &mut events);
        if events.iter().any(|e| matches!(e, Event::Thrown(_))) {
            return Some(now);
        }
        (w.car.x, w.car.s) = (x, 500.0);
    }
    None
}

/// How far it gets from the ramp of the fourth hole until it is as low as it began, how high, and how fast
/// it comes up again after that.
fn jump(kind: CarKind, speed: f32) -> [f32; 3] {
    let mut w = World::with_mode(1, 100_000.0, Mode::Golf).with_road(Road::PuttPalace).with_car(kind);
    w.go_to_hole(3, 0);
    w.phase = Phase::Playing;
    (w.car.x, w.car.yaw) = (-2.5, 0.0);
    let (mut lip, mut high, mut again) = (0.0, 0.0_f32, 0.0_f32);
    for _ in 0..(6.0 / DT) as usize {
        let before = w.car.fall;
        w.step(Input::default(), &mut Vec::new());
        // Holds the speed until nothing is under the wheels.
        if w.car.fall.rise >= before.rise - 5.0 * DT && lip == 0.0 {
            w.car.speed = speed;
        } else if lip == 0.0 {
            lip = w.car.s;
        }
        high = high.max(w.car.fall.y);
        if lip > 0.0 && w.car.fall.y <= 0.0 {
            let far = w.car.s - lip;
            for _ in 0..60 {
                w.step(Input::default(), &mut Vec::new());
                again = again.max(w.car.fall.rise);
            }
            return [far, high, again];
        }
    }
    [0.0; 3]
}

/// What became of the bot in a few rounds on every course: seconds, strokes, how often it was
/// hit off the bike and fell off by itself, and the seconds that each of those cost.
fn rounds(kind: CarKind) {
    const ROUNDS: u64 = 4;
    let boards: Vec<(Road, Mode, u64)> = Road::ALL.into_iter().filter(|r| *r != Road::PuttPalace)
        .flat_map(|r| [Mode::Golf, Mode::Race].into_iter().flat_map(move |m| (1..=ROUNDS).map(move |s| (r, m, s)))).collect();
    let next = AtomicUsize::new(0);
    // Leaves something of the computer for others.
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).max(1));
    let mut all = vec![[0.0; 7]; boards.len()];
    std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(&(road, mode, seed)) = boards.get(i) else { return mine };
                mine.push((i, round(kind, road, mode, seed)));
            }
        };
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        for (i, r) in threads.into_iter().flat_map(|t| t.join().expect("a round failed")) {
            all[i] = r;
        }
    });
    for (some, (road, mode, _)) in all.chunks(ROUNDS as usize).zip(boards.iter().step_by(ROUNDS as usize)) {
        let each = |k: usize| some.iter().map(|r| r[k]).sum::<f32>() / ROUNDS as f32;
        let off = (each(2) + each(3) + each(4)).max(0.01);
        println!("  {:<16}{mode:?}: {:4.0} s, {:4.1} strokes, {:.1} times hit off, {:.1} fell, {:.1} died, {:.1} s on foot each time, style {:.0}",
            road.name(), each(0), each(1), each(2), each(3), each(4), each(5) / off, each(6));
    }
}

fn round(kind: CarKind, road: Road, mode: Mode, seed: u64) -> [f32; 7] {
    let mut w = World::with_mode(seed, 80.0, mode).with_road(road).with_car(kind);
    let mut input = Input::default();
    let mut all = [0.0; 7];
    while w.phase != Phase::Done && w.tick < 240 * 600 {
        if w.tick % 8 == 0 {
            input = sim::bot::drive(&w);
        }
        let (riding, before) = (w.foot.is_none(), w.car);
        let mut events = Vec::new();
        w.step(input, &mut events);
        for e in &events {
            match e {
                Event::Thrown(_) if riding => {
                    let b = before.balance();
                    all[if b.slide > 0.9 || b.pitch.abs() > 0.8 || before.drift.abs() > 0.7 { 3 } else { 2 }] += 1.0;
                }
                Event::Died => all[4] += 1.0,
                _ => {}
            }
        }
        all[5] += if w.foot.is_some() { DT } else { 0.0 };
    }
    (all[0], all[1], all[6]) = (w.clock, w.strokes as f32, w.style);
    all
}

fn main() {
    let word = std::env::args().nth(1).unwrap_or_default();
    if !word.is_empty() {
        // Any other car, to compare.
        let these = |k: &CarKind| k.is_bike() && word == "rounds" || format!("{k:?}").to_lowercase() == word;
        return CarKind::EVERY.into_iter().filter(these).for_each(rounds);
    }
    for kind in CarKind::EVERY.into_iter().filter(|k| k.is_bike()) {
        println!("{}", kind.spec().name);
        let gas = Input { throttle: 1.0, ..Input::default() };
        let mut w = field(kind, 0.0, 0.0);
        let mut to_60 = 0.0;
        let mut up = 0.0_f32;
        ride(&mut w, 25.0, |w, now| {
            if w.car.speed < 60.0 * MPH { to_60 = now }
            up = up.max(w.car.balance().pitch);
            gas
        });
        println!("  0-60 mph {to_60:.1} s, top {:.0} mph, front wheel {:.0} deg up", w.car.speed / MPH, up.to_degrees());
        w.boost = 1.0;
        let mut fast = 0.0_f32;
        ride(&mut w, 8.0, |w, _| {
            fast = fast.max(w.car.speed);
            Input { boost: true, ..gas }
        });
        let mut w = field(kind, 0.0, 0.0);
        (w.boost, up) = (1.0, 0.0);
        ride(&mut w, 3.0, |w, _| {
            up = up.max(w.car.balance().pitch);
            Input { boost: true, ..gas }
        });
        println!("  boosting {:.0} mph, front wheel {:.0} deg up", fast / MPH, up.to_degrees());

        for (name, road) in [("gravel", Road::LongDrive), ("sand", Road::BeachBoulevard)] {
            let mut w = field(kind, 12.4, 30.0).with_road(road);
            (w.phase, w.car.x, w.car.speed) = (Phase::Playing, 12.4, 30.0);
            let fell = ride(&mut w, 12.0, |_, _| gas);
            println!("  keeps up {:.0} mph on the {name}{}", w.car.speed / MPH, fell.map_or("", |_| ", and falls"));
        }
        for speed in [16.0, 22.0] {
            let [far, high, again] = jump(kind, speed);
            println!("  off the ramp at {:.0} mph: {far:.1} m far, {high:.1} m high, comes up again at {again:.1} m/s", speed / MPH);
        }

        for help in Help::ALL {
            println!("  {help:?}");
            for speed in [5.0, 10.0, 20.0, 35.0, 60.0] {
                let mut w = field(kind, 0.0, speed);
                let (mut turned, mut there) = (0.0, 0.0);
                let fell = ride(&mut w, 3.0, |w, now| {
                    if w.car.balance().lean < 0.6 { there = now }
                    if now > 2.0 { turned += w.car.spin * DT }
                    Input { steer: 1.0, throttle: if w.car.speed < speed { 0.5 } else { 0.0 }, help, ..gas }
                });
                let b = w.car.balance();
                let circle = 2.0 * w.car.speed / turned.max(0.01);
                println!("    {:3.0} mph all the way over: lean {:.0} deg, {there:.2} s to 34 deg, circle {circle:.0} m, {}", speed / MPH,
                    b.lean.to_degrees(), fell.map_or("stays up".into(), |t| format!("falls after {t:.1} s")));
            }
            let over = |_: &World, now: f32| Input { steer: 1.0, throttle: 0.3, help, brake: if now > 1.5 { 1.0 } else { 0.0 }, ..Input::default() };
            let say = |name: &str, fell: Option<f32>, from: f32| {
                println!("    {name}: {}", fell.map_or("stays up".into(), |t| format!("falls after {:.1} s", t - from)));
            };
            say("full brake in full lean, 25 m/s", ride(&mut field(kind, 0.0, 25.0), 4.0, over), 1.5);
            let mut deep = 0.0_f32;
            let mut w = field(kind, 0.0, 30.0);
            let mut stopped = 0.0;
            let fell = ride(&mut w, 5.0, |w, now| {
                deep = deep.min(w.car.balance().pitch);
                if w.car.speed > 0.1 { stopped = now }
                Input { brake: 1.0, help, ..Input::default() }
            });
            say(&format!("full brake upright from 30 m/s: back wheel {:.0} deg up, {stopped:.1} s", -deep.to_degrees()), fell, 0.0);
            let slide = |_: &World, now: f32| Input { steer: 1.0, throttle: 0.4, help, handbrake: now > 1.0, ..Input::default() };
            let mut w = field(kind, 0.0, 28.0);
            let mut most = 0.0_f32;
            let fell = ride(&mut w, 2.5, |w, now| { most = most.max(w.car.drift.abs()); slide(w, now) });
            say(&format!("handbrake in full lean, 28 m/s: {:.0} deg sideways", most.to_degrees()), fell, 1.0);
            let mut w = field(kind, 0.0, 12.0);
            let mut heading = 0.0;
            let mut round = 0.0;
            ride(&mut w, 3.0, |w, now| {
                if heading < 3.0 { heading += w.car.spin * DT; round = now }
                Input { steer: 1.0, help, handbrake: true, ..Input::default() }
            });
            println!("    turns right round on the handbrake from 12 m/s: {round:.1} s");
            say("full lean at 20 m/s on the gravel", ride(&mut field(kind, 12.4, 20.0), 4.0, |w, _| Input { steer: 1.0, throttle: if w.car.speed < 20.0 { 1.0 } else { 0.0 }, help, ..Input::default() }), 0.0);
            let mut w = field(kind, 0.0, 22.0).with_weather(Weather::Rain);
            say("full gas in full lean in the rain, 22 m/s", ride(&mut w, 4.0, |_, _| Input { steer: 1.0, throttle: 1.0, help, ..Input::default() }), 0.0);
        }
        // Over by a lane and straight again, by a tap of the keys.
        for speed in [15.0, 30.0, 45.0, 62.0] {
            let mut best = (f32::MAX, 0.0);
            for tap in 2..40 {
                let tap = tap as f32 * 0.02;
                let mut w = field(kind, 0.0, speed);
                let mut events = Vec::new();
                let mut x = 0.0;
                for i in 0..(3.0 / DT) as usize {
                    let now = i as f32 * DT;
                    let steer = if now < tap { 1.0 } else if now < 2.0 * tap { -1.0 } else { 0.0 };
                    let throttle = if w.car.speed < speed { 1.0 } else { 0.0 };
                    w.step(Input { steer, throttle, ..Input::default() }, &mut events);
                    x = w.car.x;
                }
                if (x.abs() - 3.7).abs() < best.0 { best = ((x.abs() - 3.7).abs(), tap); }
            }
            println!("  a lane over at {:.0} mph: two taps of {:.2} s", speed / MPH, best.1);
        }
    }
}
