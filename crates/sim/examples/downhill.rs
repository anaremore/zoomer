//! Has the bot take every car and bike down the hill, and prints how that went: seconds, speed, straw, crashes
//! and jumps. With a name of a twist, under that one, and with `golf`, with a ball.
//!
//!     cargo run --release -p sim --example downhill -- golf fore 6

use sim::{CarKind, Event, Mode, NO_TRAFFIC, Phase, Road, SPACINGS, Setup, TICK_RATE, Twist, Weather, World};

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let says = |what: &str| words.iter().any(|w| w == what);
    let twists = [("moon", Twist::Moon), ("soda", Twist::FullTank), ("nobrakes", Twist::NoBrakes), ("mirror", Twist::Mirror), ("fore", Twist::Fore)];
    let twist = twists.into_iter().find(|t| says(t.0)).map(|t| t.1);
    let mode = if says("golf") { Mode::Golf } else { Mode::Race };
    let seeds = words.iter().find_map(|w| w.parse().ok()).unwrap_or(4);
    let only = CarKind::GARAGE.into_iter().find(|k| says(&format!("{k:?}").to_lowercase()));
    let (mut all, mut lost) = (0.0, 0);
    for car in CarKind::GARAGE.into_iter().filter(|k| only.is_none_or(|o| o == *k)) {
        let (mut seconds, mut worst, mut top, mut strokes, mut bumps, mut crashes, mut air) = (0.0, 0.0_f32, 0.0_f32, 0, 0, 0, 0.0);
        for seed in 1..=seeds {
            let weather = if says("ice") { Weather::Ice } else { Weather::Clear };
            let setup = Setup { road: Road::Downhill, mode, density: NO_TRAFFIC, car, harm: sim::Harm::Off, weather, seed };
            let mut w = if says("oncoming") {
                World::with_mode(seed, SPACINGS[1], mode).with_road(Road::Downhill).with_car(car)
            } else {
                setup.world()
            }
            .with_slot(seed as usize % 4)
            .with_twist(twist);
            w.show_intro();
            let mut input = sim::Input::default();
            let mut events = Vec::new();
            while w.phase != Phase::Done && w.clock < 180.0 {
                if w.tick % 24 == 0 {
                    input = sim::bot::drive(&w);
                }
                w.step(input, &mut events);
                input.door = false;
                top = top.max(w.car.speed);
                for e in events.drain(..) {
                    match e {
                        Event::Bump(_) => bumps += 1,
                        Event::Crash => crashes += 1,
                        Event::Flew(t, ..) => air += t,
                        _ => {}
                    }
                    if only.is_some() && !matches!(e, Event::Scrape | Event::Rub(_)) {
                        println!("  {:5.1} s {:6.0} m {e:?}", w.clock, w.car.s);
                    }
                }
                if only.is_some() && w.tick % (2 * TICK_RATE) == 0 {
                    println!(
                        "  {:5.1} s {:6.0} m {:5.1} across {:5.1} m/s, up {:.1}, heading {:.2}, ball {:6.0} {:5.1} {:5.1} m/s",
                        w.clock, w.car.s, w.car.x, w.car.speed, w.car.fall.y, w.car.heading(), w.ball.pos.s, w.ball.pos.x, w.ball.vel.s
                    );
                }
            }
            lost += i32::from(w.phase != Phase::Done);
            seconds += w.clock;
            worst = worst.max(w.clock);
            strokes += w.strokes;
        }
        let n = seeds as f32;
        all += seconds / n;
        println!(
            "{:<16} {:5.1} s, worst {:5.1}, top {:4.1} m/s, {:4.1} strokes, {:4.1} bumps, {:3.1} crashes, {:4.1} s in the air",
            car.spec().name, seconds / n, worst, top, strokes as f32 / n, bumps as f32 / n, crashes as f32 / n, air / n
        );
    }
    println!("{all:.0} s in all, {lost} never got down");
}
