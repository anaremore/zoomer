//! Finds how to slide round the lot of the mall, for films: see `crates/client/src/drifter.rs`.
//!
//!     cargo run --release -p sim --example drifter -- [lamps | ring] RADIUS CAR [tries]

#[path = "../../client/src/drifter.rs"]
#[allow(dead_code)]
mod drifter;

use drifter::{Hands, Line, drive};
use sim::{Car, CarKind, Event, Mode, Road, World};

const SECONDS: usize = 24;

/// How bad it looks, and what came of it: the angle, the speed, the furthest off, and hits.
fn drives(line: &Line, hands: &Hands, kind: CarKind) -> (f32, [f32; 4]) {
    let mut w = World::with_mode(7, 100.0, Mode::Race).with_road(Road::CarMeet).with_car(kind);
    let [x, s, yaw] = line.start(0);
    w.car = Car::new(kind);
    (w.car.x, w.car.s, w.car.yaw, w.car.speed) = (x, s, yaw, hands.speed);
    w.car.tires = sim::Tires::Drift;
    let (mut i, mut cost, mut sums) = (0, 0.0, [0.0f32; 4]);
    let mut events = Vec::new();
    let mut before = 0.0;
    for frame in 0..SECONDS * 60 {
        let (input, at) = drive(line, hands, &w.car, i, drifter::restless(frame as f32 / 60.0));
        i = at;
        (0..4).for_each(|_| w.step(input, &mut events));
        let off = line.find(&w.car, i).1.abs();
        if frame > 180 {
            let angle = w.car.drift.abs();
            sums = [sums[0] + angle, sums[1] + w.car.speed, sums[2].max(off), sums[3]];
            // Sideways, near the line, and no twitching.
            cost += (off / 2.0).powi(2) + 7.0 * (0.82 - angle).max(0.0) + 4.0 * (angle - 1.1).max(0.0) + 0.5 * (w.car.spin - before).abs() + (11.0 - w.car.speed).max(0.0);
        }
        before = w.car.spin;
    }
    sums[3] = events.iter().filter(|e| matches!(e, Event::Scrape | Event::Bump(_) | Event::Crash | Event::Rammed(_))).count() as f32;
    let n = (SECONDS * 60 - 181) as f32;
    (cost / n + sums[3], [sums[0] / n, sums[1] / n, sums[2], sums[3]])
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, or: f32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let r = number(1, 13.0);
    let line = if args.first().is_some_and(|a| a == "ring") { Line::ring(r) } else { Line::lamps(r) };
    let kind = CarKind::from_index(number(2, 11.0) as u8);
    let tries = number(3, 3000.0) as usize;
    let best = std::thread::scope(|scope| {
        let all: Vec<_> = (0..8u64).map(|t| {
            let line = &line;
            scope.spawn(move || {
                let mut seed = t * 7919 + 1;
                let mut random = move || {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    (seed % 100_000) as f32 / 100_000.0
                };
                let ranges = [(0.7, 1.15), (10.0, 19.0), (0.1, 2.5), (0.0, 0.5), (0.0, 1.0), (0.0, 4.0), (0.1, 0.9), (0.0, 0.4), (-1.0, 2.5), (0.05, 0.9)];
                let hands = |v: [f32; 10]| Hands { angle: v[0], speed: v[1], hold: v[2], calm: v[3], back: v[4], along: v[5], gas: v[6], push: v[7], kick: v[8], ahead: v[9] };
                let mut best = (f32::MAX, [0.0; 4], [0.0; 10]);
                for n in 0..tries {
                    let wide = 0.4 * (1.0 - n as f32 / tries as f32).powi(2) + 0.01;
                    let v: [f32; 10] = std::array::from_fn(|k| {
                        let (lo, hi) = ranges[k];
                        if n < tries / 4 { lo + (hi - lo) * random() } else { (best.2[k] + (random() + random() - 1.0) * wide * (hi - lo)).clamp(lo, hi) }
                    });
                    let (cost, what) = drives(line, &hands(v), kind);
                    if cost < best.0 {
                        best = (cost, what, v);
                    }
                }
                (best.0, best.1, hands(best.2))
            })
        }).collect();
        let mut all: Vec<_> = all.into_iter().map(|t| t.join().unwrap()).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    });
    for (cost, [angle, speed, off, hits], hands) in best.iter().take(3) {
        println!("{cost:.3}: {:.0} degrees, {speed:.1} m/s, at most {off:.1} m off, {hits} hits\n    {hands:?}", angle.to_degrees());
    }
}
