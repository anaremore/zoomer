//! Hard Drive, measured: who leaves the ground on the hill and what they come down on, and where balls end up.
//!
//!     cargo run --release -p sim --example drive -- [rounds] [hill | falls | pins | balls] [car names...]

use sim::{Ball, BallEvent, CarKind, Event, Harm, Input, Mode, NO_TRAFFIC, Phase, Road, Setup, TICK_RATE, Vec3, Weather, World, harddrive};

const ROAD: Road = Road::HardDrive;
/// From the last straight before the top of the hill to where the disk has taken hold.
const HILL: std::ops::Range<f32> = 780.0..1450.0;

fn cars(words: &[String], bikes: bool) -> Vec<CarKind> {
    let all: Vec<CarKind> = CarKind::EVERY.into_iter().filter(|k| bikes || !k.is_bike()).collect();
    let some: Vec<CarKind> = all.iter().copied().filter(|k| words.iter().any(|w| format!("{k:?}").eq_ignore_ascii_case(w))).collect();
    if some.is_empty() { all } else { some }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let rounds: u64 = words.iter().find_map(|w| w.parse().ok()).unwrap_or(12);
    let says = |what: &str| words.iter().any(|w| w == what);
    let all = !["hill", "balls", "pins", "falls"].into_iter().any(says);
    if all || says("falls") {
        falls(&cars(&words, true), rounds);
    }
    if all || says("hill") {
        hill(&cars(&words, true), rounds, says("where"));
    }
    if all || says("pins") {
        pins(&cars(&words, true), rounds);
    }
    if all || says("balls") {
        balls();
    }
}

/// What the foot does besides what the bot says: nothing, a boost that never ends, or that and never off the gas.
#[derive(Clone, Copy, PartialEq)]
enum Foot {
    Bot,
    Boost,
    Flat,
}

/// Every car over the hill with the bot at the wheel, as it drives and with more than it would dare.
fn hill(cars: &[CarKind], rounds: u64, says_where: bool) {
    println!("Over the hill, {HILL:?}: fastest there (m/s), seconds with no weight on the wheels and how high off the road (m), and rounds that ended on a side or the roof, fell off or crashed");
    for &car in cars {
        print!("  {:12}", format!("{car:?}"));
        for (name, foot) in [("bot", Foot::Bot), ("boost", Foot::Boost), ("flat out", Foot::Flat)] {
            let (mut fastest, mut floats, mut over, mut off, mut crashes, mut highest) = (0.0_f32, 0, 0, 0, 0, 0.0_f32);
            for seed in 1..=rounds {
                let density = if seed % 3 == 0 { NO_TRAFFIC } else { (seed % 3) as u8 };
                let setup = Setup { road: ROAD, mode: Mode::Race, density, car, harm: Harm::Normal, weather: Weather::Clear, seed };
                let mut w: World = setup.world().with_slot(seed as usize % 4);
                let (mut input, mut events) = (Input::default(), Vec::new());
                let (mut lay, mut fell, mut crashed) = (false, false, false);
                while w.phase != Phase::Done && w.clock < 90.0 && w.car.s < HILL.end {
                    if w.tick % 8 == 0 {
                        input = sim::bot::drive(&w);
                    }
                    let there = HILL.contains(&w.car.s);
                    if there && foot != Foot::Bot {
                        w.boost = 1.0;
                        input.boost = input.throttle > 0.1 || foot == Foot::Flat;
                    }
                    if there && foot == Foot::Flat {
                        (input.throttle, input.brake) = (1.0, 0.0);
                    }
                    w.step(input, &mut events);
                    (input.door, input.jump) = (false, false);
                    if !HILL.contains(&w.car.s) {
                        events.clear();
                        continue;
                    }
                    fastest = fastest.max(w.car.speed);
                    floats += u32::from(w.foot.is_none() && w.car.grounded() <= 0.0);
                    if !lay && w.foot.is_none() && w.car.is_overturned() && says_where {
                        println!("\n    {car:?} {name} seed {seed}: over at {:.0}, {:.1} across, {:.0} m/s", w.car.s, w.car.x, w.car.speed);
                    }
                    highest = highest.max(w.car.fall.y - ROAD.floor(w.car.x, w.car.s));
                    lay |= w.foot.is_none() && w.car.is_overturned();
                    fell |= events.iter().any(|e| matches!(e, Event::Thrown(_) | Event::Died));
                    crashed |= events.iter().any(|e| matches!(e, Event::Crash));
                    events.clear();
                }
                (over, off, crashes) = (over + u32::from(lay), off + u32::from(fell), crashes + u32::from(crashed));
            }
            print!(" | {name} {fastest:3.0}, {:4.2} s {highest:3.1} m, {over} over {off} off {crashes} crashed", floats as f32 / TICK_RATE as f32 / rounds as f32);
        }
        println!();
    }
}

/// Where races of the bot go wrong: crashes and falls in every 100 m of the course, of all these cars together.
fn falls(cars: &[CarKind], rounds: u64) {
    let mut wrong = [0u32; 32];
    let mut slow: Vec<String> = Vec::new();
    for &car in cars {
        for seed in 1..=rounds {
            let setup = Setup { road: ROAD, mode: Mode::Race, density: (seed % 3) as u8, car, harm: Harm::Normal, weather: Weather::Clear, seed };
            let mut w: World = setup.world().with_slot(seed as usize % 4);
            let (mut input, mut events, mut first) = (Input::default(), Vec::new(), None);
            while w.phase != Phase::Done && w.clock < 200.0 {
                if w.tick % 8 == 0 {
                    input = sim::bot::drive(&w);
                }
                w.step(input, &mut events);
                (input.door, input.jump) = (false, false);
                let over = w.foot.is_none() && w.car.is_overturned() && w.car.speed.abs() > 3.0;
                if over || events.drain(..).any(|e| matches!(e, Event::Crash | Event::Thrown(_) | Event::Died)) {
                    wrong[(w.car.s / 100.0).clamp(0.0, 31.0) as usize] += u32::from(!over || w.tick % TICK_RATE == 0);
                    first = first.or(Some(w.car.s));
                }
            }
            if let Some(at) = first.filter(|_| w.clock > 75.0) {
                slow.push(format!("{car:?} {seed}: {:.0} s, first at {at:.0}", w.clock));
            }
        }
    }
    println!("Crashes, falls and seconds on a side in each 100 m, in {} races: {wrong:?}", cars.len() as u64 * rounds);
    println!("  slow ones: {}", slow.join("; "));
}

/// How the bot gets through the rows of blocks before the hill, and what that pays.
fn pins(cars: &[CarKind], rounds: u64) {
    println!("Through the rows of blocks at {:?}: bumps there, how fast at the last row (m/s), and rounds that were paid for it", harddrive::PINS);
    for &car in cars {
        let (mut bumps, mut pace, mut paid) = (0, 0.0, 0);
        for seed in 1..=rounds {
            let setup = Setup { road: ROAD, mode: Mode::Race, density: (seed % 3) as u8, car, harm: Harm::Normal, weather: Weather::Clear, seed };
            let mut w: World = setup.world().with_slot(seed as usize % 4);
            let (mut input, mut events) = (Input::default(), Vec::new());
            let last = harddrive::PINS[harddrive::PINS.len() - 1];
            while w.phase != Phase::Done && w.clock < 90.0 && w.car.s < last + 20.0 {
                if w.tick % 8 == 0 {
                    input = sim::bot::drive(&w);
                }
                let before = w.car.s;
                w.step(input, &mut events);
                if before < last && w.car.s >= last {
                    pace += w.car.speed;
                }
                if w.car.s > harddrive::PINS[0] - 10.0 {
                    bumps += events.iter().filter(|e| matches!(e, Event::Bump(_))).count();
                }
                paid += events.iter().filter(|e| matches!(e, Event::Stunt(..))).count();
                events.clear();
            }
        }
        println!("  {:12} {:4.1} bumps, {:3.0} m/s, {paid} of {rounds} paid", format!("{car:?}"), bumps as f32 / rounds as f32, pace / rounds as f32);
    }
}

/// Balls from all over the course, slow and fast, low and high: where they lie in the end.
fn balls() {
    let w = World::new(1, 500.0).with_road(ROAD);
    let (mut all, mut holed, mut longest) = (0, 0, 0.0_f32);
    let mut odd: Vec<String> = Vec::new();
    let mut ends: Vec<f32> = Vec::new();
    for s in (-100..3000).step_by(20) {
        for x in [-11.0, -6.0, -2.0, 0.0, 2.0, 3.4, 6.0, 11.0] {
            for (vx, vy, vs) in [(0.0, 0.0, 0.0), (0.0, 0.0, 9.0), (3.0, 0.0, 30.0), (-4.0, 3.0, 60.0), (0.0, 12.0, 90.0), (6.0, 30.0, 140.0), (0.0, 2.0, -25.0)] {
                let ball = Ball { teed: false, vel: Vec3 { x: vx, y: vy, s: vs }, ..Ball::resting_at(x, s as f32) };
                let (path, event) = w.foresee(ball, 0.0, 90.0);
                all += 1;
                if event == BallEvent::Holed {
                    holed += 1;
                    continue;
                }
                let end = *path.last().unwrap();
                longest = longest.max(path.len() as f32 / 20.0);
                ends.push(end.s);
                let on_disk = ROAD.carry(end.x, end.s).is_some();
                let high = end.y - ROAD.floor(end.x, end.s) > 1.0;
                if on_disk || high || path.len() as f32 / 20.0 > 85.0 {
                    odd.push(format!("from {x} {s} at {vx} {vy} {vs}: ends at {:.1} {:.1} {:.1} after {:.0} s", end.x, end.y, end.s, path.len() as f32 / 20.0));
                }
            }
        }
    }
    println!("{all} balls: {holed} in the hole, the longest on its way for {longest:.0} s, {} that ended on the disk, up on something or never", odd.len());
    for line in odd.iter().take(30) {
        println!("  {line}");
    }
    // Where they gather.
    let mut heap = [0; 31];
    for s in &ends {
        heap[((s + 100.0) / 100.0).clamp(0.0, 30.0) as usize] += 1;
    }
    println!("  resting in each 100 m from -100: {heap:?}");
}
