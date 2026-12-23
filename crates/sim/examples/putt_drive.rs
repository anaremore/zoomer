//! Plays the putting course with every key a player has and the real rules, to see what each car makes of it: strokes,
//! time, and how long it takes from a ball at rest to the next good hit.
//!
//!     cargo run --release -p sim --example putt_drive               # cart, coupe, bus and truck on all holes
//!     cargo run --release -p sim --example putt_drive -- GolfCart 5 # one of them, on one hole
//!     cargo run --release -p sim --example putt_drive -- hits       # how hard each car hits
//!
//! For each stroke it picks a shot that forgives small mistakes, aims a little beside it as people do, and then
//! looks for keys, held a quarter of a second each, that bring the car behind the ball, and then holds the line. So it drives
//! better than people, but it can't do anything that the car can't.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    sync::atomic::{AtomicUsize, Ordering},
};

use sim::{Ball, BallEvent, CarKind, DT, Input, Mode, Phase, Road, Vec3, World, putt, putt::Spot, wrap};

const CARS: [CarKind; 4] = [CarKind::GolfCart, CarKind::Coupe, CarKind::Bus, CarKind::Truck];
const ROUNDS: u64 = 2;
/// Steps for which it holds the same keys.
const HOLD: u32 = 60;
const CELL: f32 = 1.5;
/// Gives up looking for a way to the ball after this many tries.
const MOST_TRIES: usize = 2500;

struct Dice(u64);

impl Dice {
    /// About normal, mostly within -1..1.
    fn roll(&mut self) -> f32 {
        let mut one = || {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 40) as f32 / (1 << 24) as f32
        };
        (one() + one() + one() + one() - 2.0) * 1.7
    }
}

/// Meters to go to one place from everywhere else, round everything that is in the way.
struct Field {
    left: f32,
    from: f32,
    wide: usize,
    far: Vec<f32>,
}

impl Field {
    fn new(hole: &putt::Hole, to: Spot, room: f32) -> Self {
        let (left, from) = (hole.across.0, hole.from);
        let wide = ((hole.across.1 - left) / CELL) as usize + 1;
        let long = ((hole.to - from) / CELL) as usize + 1;
        let place = |i: usize| (left + (i % wide) as f32 * CELL, from + (i / wide) as f32 * CELL);
        let free: Vec<bool> = (0..wide * long)
            .map(|i| {
                let (x, s) = place(i);
                let off = |w: &putt::Wall| {
                    let (dx, ds) = (w.b.0 - w.a.0, w.b.1 - w.a.1);
                    let t = (((x - w.a.0) * dx + (s - w.a.1) * ds) / (dx * dx + ds * ds)).clamp(0.0, 1.0);
                    (x - w.a.0 - dx * t).hypot(s - w.a.1 - ds * t)
                };
                hole.inside(x, s)
                    && hole.walls.iter().all(|w| off(w) > room)
                    && !hole.pits.iter().any(|p| (x - x.clamp(p.x.0, p.x.1)).hypot(s - s.clamp(p.s.0, p.s.1)) < room * 0.8)
                    && (room < 0.7 || !hole.roofs.iter().any(|r| r.area.has(x, s)))
            })
            .collect();
        let mut far = vec![f32::MAX; wide * long];
        let mut open = BinaryHeap::new();
        for i in 0..far.len() {
            let away = (place(i).0 - to.0).hypot(place(i).1 - to.1);
            if away < 1.5 * CELL {
                far[i] = away;
                open.push(Reverse(((away * 100.0) as u32, i)));
            }
        }
        while let Some(Reverse((d, i))) = open.pop() {
            if d > (far[i] * 100.0) as u32 {
                continue;
            }
            for (dx, ds) in [(0, 1), (1, 0), (0, -1), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1_i32)] {
                let (x, s) = ((i % wide) as i32 + dx, (i / wide) as i32 + ds);
                if x < 0 || s < 0 || x >= wide as i32 || s >= long as i32 {
                    continue;
                }
                let j = s as usize * wide + x as usize;
                let to = far[i] + CELL * ((dx * dx + ds * ds) as f32).sqrt();
                if free[j] && to < far[j] {
                    far[j] = to;
                    open.push(Reverse(((to * 100.0) as u32, j)));
                }
            }
        }
        Self { left, from, wide, far }
    }

    fn at(&self, x: f32, s: f32) -> f32 {
        let (i, j) = (((x - self.left) / CELL) as i32, ((s - self.from) / CELL) as i32);
        let near = |(di, dj)| {
            let (i, j) = (i + di, j + dj);
            let fine = i >= 0 && j >= 0 && (i as usize) < self.wide;
            fine.then(|| self.far.get(j as usize * self.wide + i as usize).copied()).flatten().unwrap_or(f32::MAX)
        };
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(near).into_iter().fold(f32::MAX, f32::min).min(400.0)
    }
}

fn pace(v: Vec3) -> f32 {
    v.x.hypot(v.s)
}

/// How a shot from here goes that starts like this: strokes it leaves to do, about.
fn worth(hole: &putt::Hole, home: &Field, from: Vec3, way: f32, speed: f32, ticks: u32) -> f32 {
    let mut ball = Ball { pos: from, vel: Vec3 { x: way.sin() * speed, y: 0.0, s: way.cos() * speed }, ..Ball::default() };
    // In bigger steps, as nobody can tell that well anyway.
    for n in (0..240 * 10).step_by(2) {
        match hole.roll(&mut ball, Some(ticks + n), 2.0 * DT) {
            BallEvent::Holed => return 0.0,
            BallEvent::Lost => return 1.3 + home.at(from.x, from.s) / 30.0,
            _ if pace(ball.vel) < 0.05 && n > 60 => break,
            _ => {}
        }
    }
    1.0 + home.at(ball.pos.x, ball.pos.s) / 30.0
}

/// The way and the speed to send the ball, so that a little beside it does as well.
fn pick(w: &World, home: &Field, length: f32, failed: &[(Vec3, f32)]) -> (f32, f32) {
    let round = w.putt.unwrap();
    let (hole, ball) = (round.map(), w.ball.pos);
    const WAYS: usize = 120;
    const SPEEDS: [f32; 11] = [4.5, 5.5, 6.5, 8.0, 9.5, 11.0, 12.5, 14.0, 15.5, 17.0, 18.5];
    let way = |i: usize| i as f32 * std::f32::consts::TAU / WAYS as f32;
    let moments = if hole.movers.is_empty() { 1 } else { 2 };
    // How fast it can be hit, by the room there is behind it for the car and its run-up.
    let most = |i: usize| {
        // Not what there was no way to from about here.
        let again = |f: &(Vec3, f32)| (f.0.x - ball.x).hypot(f.0.s - ball.s) < 4.0 && wrap(f.1 - way(i)).abs() < 0.4;
        if failed.iter().any(again) {
            return None;
        }
        let spot = |back: f32| (ball.x - way(i).sin() * back, ball.s - way(i).cos() * back);
        let fits = |back: f32| {
            let (x, s) = spot(back);
            hole.inside(x, s) && hole.is_clear((x, s), (ball.x, ball.s)) && !hole.roofs.iter().any(|r| r.area.has(x, s))
        };
        let whole = 1.1 + 2.0 * length + 0.5;
        let room = (0..30).map(|n| n as f32 * 0.5).take_while(|n| fits(whole + n)).last()?;
        // On the way up it takes longer to get going.
        let far = spot(whole);
        let up = (hole.floor(ball.x, ball.s) - hole.floor(far.0, far.1)) / whole;
        let came = (2.0 * (3.6 - 8.0 * up).max(0.3) * (room + 0.8)).sqrt();
        Some(2.5 * came / (1.0 + came / 30.0))
    };
    let all: Vec<Option<[f32; SPEEDS.len()]>> = (0..WAYS)
        .map(|i| {
            most(i).map(|most| {
                SPEEDS.map(|speed| {
                    if speed > most {
                        return 1.3;
                    }
                    let at = |m: u32| worth(hole, home, ball, way(i), speed, round.ticks(w.tick) + 700 + m * 577);
                    (0..moments).map(at).sum::<f32>() / moments as f32
                })
            })
        })
        .collect();
    let mut best = (f32::MAX, 0.0, 8.0);
    for i in 0..WAYS {
        let Some(own) = all[i] else { continue };
        for j in 0..SPEEDS.len() {
            let side = |k: usize| all[k % WAYS].map_or(1.3, |a| a[j]);
            let fast = |by: i32| own.get((j as i32 + by) as usize).copied().unwrap_or(1.3);
            let speeds = fast(-1) + fast(1) + (fast(-2) + fast(2)) * 0.3;
            let sum = own[j] * 2.0 + side(i + 1) * 0.7 + side(i + WAYS - 1) * 0.7 + speeds * 0.6;
            // All else equal, one that takes no turning round.
            let turn = wrap(way(i) - (ball.x - w.car.x).atan2(ball.s - w.car.s)).abs() * 0.12;
            if sum / 4.96 + turn < best.0 {
                best = (sum / 4.96 + turn, way(i), SPEEDS[j]);
            }
        }
    }
    (best.1, best.2)
}

fn keys() -> Vec<Input> {
    let mut all = Vec::new();
    for steer in [-1.0_f32, -0.4, 0.0, 0.4, 1.0] {
        for (throttle, brake) in [(1.0, 0.0), (0.0, 0.0), (0.0, 1.0)] {
            if steer.abs() != 0.4 || throttle == 1.0 {
                all.push(Input { steer, throttle, brake, ..Input::default() });
            }
        }
        if steer.abs() == 1.0 {
            all.push(Input { steer, handbrake: true, ..Input::default() });
        }
    }
    all
}

struct Try {
    w: World,
    before: usize,
    key: usize,
    cost: u32,
}

/// Whether the ball went about that way and that fast. The error allowed is 3.5 degrees and an eighth of the speed.
fn is_good(w: &World, way: f32, speed: f32) -> bool {
    let v = w.ball.vel;
    w.putt.unwrap().sunk || wrap(v.x.atan2(v.s) - way).abs() < 0.06 && ((pace(v) + 0.1) / speed - 1.0).abs() < 0.125
}

/// From somewhere behind the ball straight at it, holding the line. Gives the keys if the hit is good.
fn finish(w: &World, way: f32, speed: f32, came: f32, behind: f32) -> Option<Vec<Input>> {
    let ((sin, cos), ball) = (way.sin_cos(), w.ball.pos);
    let place = |w: &World| {
        let (dx, ds) = (ball.x - w.car.x, ball.s - w.car.s);
        (dx * sin + ds * cos, dx * cos - ds * sin)
    };
    let (along, beside) = place(w);
    if along < behind + 0.5 || beside.abs() > along * 0.6 || wrap(way - w.car.heading()).abs() > 0.8 {
        return None;
    }
    let (mut w, strokes, mut list, mut events) = (w.clone(), w.strokes, Vec::new(), Vec::new());
    for _ in 0..240 * 6 {
        let (along, beside) = place(&w);
        if along < behind - 1.0 {
            return None;
        }
        // Towards a point on the line some way ahead.
        let ahead = (w.car.speed * 0.5).clamp(2.5, 6.0);
        let off = wrap(way + (beside / ahead).atan() - w.car.heading());
        let fast = w.car.speed - came;
        // Uphill it takes more gas.
        let slope = w.putt.unwrap().map().slope(w.car.x, w.car.s);
        let up = (slope.0 * sin + slope.1 * cos).max(0.0);
        let key = Input {
            steer: (off * 3.0).clamp(-1.0, 1.0),
            throttle: if fast < 0.0 { (0.3 + 2.0 * up - fast).min(1.0) } else { (0.1 + 2.0 * up).min(1.0) },
            brake: if fast > 1.0 { 0.5 } else { 0.0 },
            ..Input::default()
        };
        list.push(key);
        w.step(key, &mut events);
        if w.strokes > strokes {
            for _ in 0..10 {
                w.step(key, &mut events);
            }
            return is_good(&w, way, speed).then_some(list);
        }
    }
    None
}

/// The keys that hit the ball about that way and that fast, step by step, and from which on it drives straight at it.
fn drive(w: &World, way: f32, speed: f32) -> Option<(Vec<Input>, usize)> {
    let (hole, ball, spec) = (w.putt.unwrap().map(), w.ball.pos, w.car.kind.spec());
    let (sin, cos) = way.sin_cos();
    let strokes = w.strokes;
    // How fast the car has to come, from the rule in `felt.rs`.
    let gain = speed / spec.power / 2.5;
    let came = gain / (1.0 - (gain / 30.0).min(0.6));
    let behind = 1.1 + spec.half_length;
    let run = behind + 1.0 + came * came / 12.0;
    let back = (0..20).map(|i| run - i as f32 * 0.5).filter(|r| *r > behind);
    let spot = back.map(|r| (ball.x - sin * r, ball.s - cos * r)).find(|p| hole.inside(p.0, p.1) && hole.is_clear(*p, (ball.x, ball.s)));
    let spot = spot.unwrap_or((ball.x - sin * behind, ball.s - cos * behind));
    let field = Field::new(hole, spot, spec.half_width + 0.5);
    let left = |w: &World| {
        let (dx, ds) = (ball.x - w.car.x, ball.s - w.car.s);
        let (along, beside) = (dx * sin + ds * cos, dx * cos - ds * sin);
        let turn = wrap(w.car.heading() - way).abs();
        // Lined up it is only the way to the ball.
        let straight = if along > behind { along - behind } else { 1e6 };
        let off = beside.abs() * 2.0 + turn * (2.0 + spec.half_length * 1.5) + (w.car.speed - came).max(0.0);
        let round = field.at(w.car.x, w.car.s) + run + turn * (1.0 + spec.half_length);
        ((straight + off).min(round) / 7.0 * 240.0) as u32
    };
    let keys = keys();
    let mut tries = vec![Try { w: w.clone(), before: 0, key: 0, cost: 0 }];
    let mut open = BinaryHeap::from([Reverse((left(w), 0))]);
    let mut seen: HashMap<(i32, i32, i32, i32), u32> = HashMap::new();
    let mut events = Vec::new();
    while let Some(Reverse((_, i))) = open.pop() {
        if let Some(last) = finish(&tries[i].w, way, speed, came, behind) {
            let (mut list, mut at) = (Vec::new(), i);
            while at != 0 {
                list.push(tries[at].key);
                at = tries[at].before;
            }
            let turned = list.len() * HOLD as usize;
            return Some((list.iter().rev().flat_map(|&k| [keys[k]; HOLD as usize]).chain(last).collect(), turned));
        }
        if tries.len() > MOST_TRIES {
            return None;
        }
        for (k, key) in keys.iter().enumerate() {
            let mut next = tries[i].w.clone();
            for _ in 0..HOLD {
                next.step(*key, &mut events);
            }
            events.clear();
            if next.strokes > strokes || next.crashed > 0.0 || next.putt.unwrap().done {
                continue;
            }
            let (c, cost) = (&next.car, tries[i].cost + HOLD);
            let turn = (wrap(c.heading()) * 12.0 / std::f32::consts::PI).round() as i32;
            let place = (c.x.round() as i32, c.s.round() as i32, turn, (c.speed / 2.5).round() as i32);
            if seen.get(&place).is_some_and(|&was| was <= cost) {
                continue;
            }
            seen.insert(place, cost);
            let guess = cost + left(&next) * 3 / 2;
            tries.push(Try { w: next, before: i, key: k, cost });
            open.push(Reverse((guess, tries.len() - 1)));
        }
    }
    None
}

#[derive(Default, Clone)]
struct Played {
    strokes: u32,
    seconds: f32,
    sunk: bool,
    /// Seconds from rest to hit: by driving round, and with the button that puts the car behind the ball.
    waits: Vec<(Option<f32>, Option<f32>)>,
}

fn play(kind: CarKind, number: usize, seed: u64) -> Played {
    let mut dice = Dice(seed * 1000 + number as u64);
    let mut w = World::with_mode(3, 50.0, Mode::Golf).with_road(Road::PuttPalace);
    w.car.kind = kind;
    let mut events = Vec::new();
    while w.phase != Phase::Playing {
        w.step(Input::default(), &mut events);
    }
    w.go_to_hole(number, w.tick + 1);
    w.step(Input::default(), &mut events);
    w.step(Input::default(), &mut events);
    let hole = w.putt.unwrap().map();
    let home = Field::new(hole, hole.cup, 0.6);
    let (mut waits, mut failed) = (Vec::new(), Vec::new());
    let since = w.tick;
    let brake = Input { handbrake: true, ..Input::default() };
    loop {
        // Drives after the ball while it rolls, to where it is going to stop. People do too, more or less.
        let mut end = w.clone();
        while pace(end.ball.vel) > 0.1 && !end.putt.unwrap().done {
            end.step(brake, &mut events);
        }
        if w.strokes > 0 && !end.putt.unwrap().done && w.ball.vel != Vec3::default() {
            let (way, speed) = pick(&end, &home, kind.spec().half_length, &failed);
            let mut there = w.clone();
            there.ball = Ball { vel: Vec3::default(), ..end.ball };
            if let Some((list, turned)) = drive(&there, way, speed) {
                let strokes = w.strokes;
                for key in &list[..turned] {
                    if pace(w.ball.vel) < 0.1 || w.strokes > strokes {
                        break;
                    }
                    w.step(*key, &mut events);
                }
            }
        }
        // Until the ball lies still.
        let mut still = 0;
        while still < 6 && !w.putt.unwrap().done {
            w.step(brake, &mut events);
            still = if pace(w.ball.vel) < 0.1 && w.ball.vel.y.abs() < 0.1 && w.crashed <= 0.0 { still + 1 } else { 0 };
        }
        let round = w.putt.unwrap();
        // Too many places from which nothing works are as good as giving up.
        if round.done || failed.len() > 6 {
            let seconds = (w.tick - since) as f32 * DT;
            return Played { strokes: round.card[number], seconds, sunk: round.sunk, waits };
        }
        let (way, speed) = pick(&w, &home, kind.spec().half_length, &failed);
        let (way, speed) = (way + dice.roll() * 0.03, (speed * (1.0 + dice.roll() * 0.09)).clamp(4.0, 19.5));
        let driven = drive(&w, way, speed).map(|d| d.0);
        let mut helped = w.clone();
        for _ in 0..200 {
            helped.step(Input { fix: true, ..Input::default() }, &mut events);
        }
        let quick = drive(&helped, way, speed).map(|d| d.0);
        let time = |d: &Option<Vec<Input>>, more: usize| d.as_ref().map(|d| (d.len() + more) as f32 * DT);
        waits.push((time(&driven, 0), time(&quick, 200)));
        if std::env::args().nth(2).is_some() {
            println!("   {kind:?} {number}: ball at {:.0}, {:.0}, way {:.0} at {speed:.0} m/s: {:?}", w.ball.pos.x, w.ball.pos.s - hole.from, way.to_degrees(), waits.last().unwrap());
        }
        // Driving round is what they do, unless it takes for ever.
        let (from, list) = match (driven, quick) {
            (Some(d), q) if d.len() < 2400 || q.is_none() => (w.clone(), d),
            (_, Some(q)) => (helped, q),
            _ => {
                // Another way then, and that took a moment.
                failed.push((w.ball.pos, way));
                for _ in 0..240 {
                    w.step(brake, &mut events);
                }
                continue;
            }
        };
        w = from;
        let strokes = w.strokes;
        for key in list {
            w.step(key, &mut events);
            if w.strokes > strokes {
                break;
            }
        }
        events.clear();
    }
}

/// Straight from the grid into the ball: how fast each car comes, and how far the ball goes on a level course.
fn hits() {
    println!("straight from the grid: car at, ball at, how far it rolls; and how tight it turns at a crawl");
    for kind in CarKind::EVERY {
        print!("  {kind:<12?}");
        for (name, throttle, boost, most) in [("tap", 0.4, false, 2.8), ("half", 0.5, false, 99.0), ("30 km/h", 1.0, false, 8.3), ("full", 1.0, false, 99.0), ("boost", 1.0, true, 99.0)] {
            let mut w = World::with_mode(3, 50.0, Mode::Golf).with_road(Road::PuttPalace);
            w.car.kind = kind;
            let mut events = Vec::new();
            while w.phase != Phase::Playing {
                w.step(Input::default(), &mut events);
            }
            w.car.x = 0.0;
            let mut came = 0.0;
            while w.strokes == 0 && w.time < 60.0 {
                came = w.car.speed;
                w.step(Input { throttle: if came < most { throttle } else { 0.05 }, boost, ..Input::default() }, &mut events);
            }
            for _ in 0..10 {
                w.step(Input::default(), &mut events);
            }
            let v = pace(w.ball.vel);
            print!("  {name} {came:4.1} {v:4.1} {:4.0} m", v * v / 5.0);
        }
        let mut w = World::with_mode(3, 50.0, Mode::Golf).with_road(Road::PuttPalace);
        w.car.kind = kind;
        while w.phase != Phase::Playing {
            w.step(Input::default(), &mut Vec::new());
        }
        // In the wide bowl of the eighth, where there is room.
        w.go_to_hole(7, w.tick + 1);
        w.step(Input::default(), &mut Vec::new());
        w.step(Input::default(), &mut Vec::new());
        (w.car.x, w.car.s, w.car.yaw) = (19.0, w.putt.unwrap().map().cup.1, 0.0);
        w.ball.pos.s -= 5.0;
        let (mut low, mut high, from) = (f32::MAX, f32::MIN, w.tick);
        while w.car.heading() > -0.1 && w.tick - from < 9600 {
            w.step(Input { steer: 1.0, throttle: if w.car.speed < 3.0 { 0.4 } else { 0.0 }, ..Input::default() }, &mut Vec::new());
            (low, high) = (low.min(w.car.x), high.max(w.car.x));
        }
        println!("  turns in {:.1} m", high - low);
    }
}

fn main() {
    if std::env::args().nth(1).is_some_and(|a| a == "hits") {
        return hits();
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cars: Vec<CarKind> = match args.first() {
        Some(name) => CarKind::EVERY.into_iter().filter(|c| format!("{c:?}") == *name).collect(),
        None => CARS.to_vec(),
    };
    let only: Option<usize> = args.get(1).and_then(|n| n.parse().ok());
    let mut jobs = Vec::new();
    for &car in &cars {
        for hole in (0..putt::HOLES).filter(|h| only.is_none_or(|n| n == h + 1)) {
            jobs.extend((0..ROUNDS).map(|seed| (car, hole, seed)));
        }
    }
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, Played)> = std::thread::scope(|scope| {
        let work = || {
            let mut own = Vec::new();
            while let Some(&(car, hole, seed)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                let i = jobs.iter().position(|j| *j == (car, hole, seed)).unwrap();
                own.push((i, play(car, hole, seed)));
            }
            own
        };
        let runs: Vec<_> = (0..6).map(|_| scope.spawn(work)).collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    done.sort_by_key(|d| d.0);
    for &car in &cars {
        println!("\n{car:?}");
        let (mut all, mut waits) = ((0.0, 0.0), Vec::new());
        for hole in 0..putt::HOLES {
            let here: Vec<&Played> = done.iter().filter(|d| jobs[d.0].0 == car && jobs[d.0].1 == hole).map(|d| &d.1).collect();
            if here.is_empty() {
                continue;
            }
            let mean = |f: &dyn Fn(&Played) -> f32| here.iter().map(|p| f(p)).sum::<f32>() / here.len() as f32;
            let (strokes, seconds) = (mean(&|p| p.strokes as f32), mean(&|p| p.seconds));
            all = (all.0 + strokes, all.1 + seconds);
            // The first is from the grid, where nobody has to turn round.
            let own: Vec<_> = here.iter().flat_map(|p| p.waits.iter().skip(1)).copied().collect();
            waits.extend(own.iter().copied());
            println!(
                "  {}. par {}: {strokes:4.1} strokes, {seconds:3.0} s, sunk {} of {}, no way by driving {} of {}, with the button {}",
                hole + 1, putt::holes()[hole].par, here.iter().filter(|p| p.sunk).count(), here.len(),
                own.iter().filter(|w| w.0.is_none()).count(), own.len(), own.iter().filter(|w| w.1.is_none()).count(),
            );
        }
        let middle = |mut v: Vec<f32>| {
            v.sort_by(f32::total_cmp);
            if v.is_empty() { (0.0, 0.0) } else { (v[v.len() / 2], v[v.len() * 9 / 10]) }
        };
        let (round, quick) = (middle(waits.iter().filter_map(|w| w.0).collect()), middle(waits.iter().filter_map(|w| w.1).collect()));
        println!("  all: {:.0} strokes, {:.0} s. From rest to the next hit, half and 90 % within: {:.1} and {:.1} s by driving, {:.1} and {:.1} s with the button",
            all.0, all.1, round.0, round.1, quick.0, quick.1);
    }
}
