//! Measures every car with the bot, on every course: seconds with strokes included,
//! and how far that is from the average of all cars there.
//!
//!     cargo run --release -p sim --example balance -- [rounds] [car names, with commas] [drive]
//!
//! `drive` is Hard Drive alone, as long as it is not among the others.

use sim::{CarKind, DT, Input, Mode, Phase, Road, World, bot};
use std::sync::atomic::{AtomicUsize, Ordering};

fn round(car: CarKind, road: Road, mode: Mode, seed: u64) -> f32 {
    let mut w = World::with_mode(seed, 80.0, mode).with_road(road).with_car(car);
    let mut input = Input::default();
    for i in 0..(400.0 / DT) as usize {
        if i % 8 == 0 {
            input = bot::drive(&w);
        }
        w.step(input, &mut Vec::new());
        if w.phase == Phase::Done {
            break;
        }
    }
    w.score()
}

fn main() {
    let mut words = std::env::args().skip(1);
    let rounds: u64 = words.next().and_then(|w| w.parse().ok()).unwrap_or(24);
    let only = words.next().unwrap_or_default().to_lowercase();
    let roads = if words.next().is_some_and(|w| w == "drive") { vec![Road::HardDrive] } else { Road::ALL.to_vec() };
    let boards: Vec<(Road, Mode)> = roads.into_iter().flat_map(|r| [(r, Mode::Golf), (r, Mode::Race)]).collect();
    let cars: Vec<CarKind> =
        CarKind::GARAGE.into_iter().filter(|c| only.split(',').any(|o| c.spec().name.to_lowercase().contains(o))).collect();
    let runs: Vec<_> = cars
        .iter()
        .flat_map(|&c| boards.iter().flat_map(move |&(r, m)| (0..rounds).map(move |s| (c, r, m, s + 1))))
        .collect();
    let next = AtomicUsize::new(0);
    // Leaves something of the computer for others.
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).max(1));
    let mut scores = vec![0.0; runs.len()];
    std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            while let Some(&(c, r, m, s)) = runs.get(next.fetch_add(1, Ordering::Relaxed)).as_ref() {
                mine.push(((c, r, m, s), round(*c, *r, *m, *s)));
            }
            mine
        };
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        for thread in threads {
            for (run, score) in thread.join().expect("a round failed") {
                let at = runs.iter().position(|r| (r.0, r.1, r.2, r.3) == (*run.0, *run.1, *run.2, *run.3));
                scores[at.expect("it came from there")] = score;
            }
        }
    });
    // Per car and board, without the best and worst rounds, which say more about luck.
    let middle = |car: usize, board: usize| {
        let from = (car * boards.len() + board) * rounds as usize;
        let mut all = scores[from..from + rounds as usize].to_vec();
        all.sort_by(f32::total_cmp);
        let cut = all.len() / 8;
        let kept = &all[cut..all.len() - cut];
        kept.iter().sum::<f32>() / kept.len() as f32
    };
    let table: Vec<Vec<f32>> = (0..cars.len()).map(|c| (0..boards.len()).map(|b| middle(c, b)).collect()).collect();
    let average: Vec<f32> =
        (0..boards.len()).map(|b| table.iter().map(|row| row[b]).sum::<f32>() / table.len() as f32).collect();
    print!("{:<17}", "");
    boards.iter().for_each(|(r, m)| print!("{:>12}", format!("{} {}", &r.name()[..5], &format!("{m:?}")[..1])));
    println!("{:>9}{:>9}", "golf", "race");
    for (car, row) in cars.iter().zip(&table) {
        print!("{:<17}", car.spec().name);
        let off: Vec<f32> = row.iter().zip(&average).map(|(t, a)| (t / a - 1.0) * 100.0).collect();
        row.iter().zip(&off).for_each(|(t, o)| print!("{:>12}", format!("{t:.0}s {o:+.1}")));
        for way in 0..2 {
            let these: Vec<f32> = off.iter().skip(way).step_by(2).copied().collect();
            print!("{:>+8.1}%", these.iter().sum::<f32>() / these.len() as f32);
        }
        println!();
    }
}
