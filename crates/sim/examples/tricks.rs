//! What each bike can show, and what it pays.
//!
//!     cargo run --release -p sim --example tricks
//!     cargo run --release -p sim --example tricks -- trace CAR HELP wheelie|endo|full

use sim::{CarKind, DT, Event, Help, Input, Mode, Move, Phase, Road, World};
use std::collections::VecDeque;

const MPH: f32 = 0.447_04;
/// People see what the bike does this much later than it does it, in steps.
const LATE: usize = 48;

fn field(kind: CarKind, speed: f32) -> World {
    let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_car(kind);
    w.phase = Phase::Playing;
    (w.car.x, w.car.s, w.car.speed, w.boost) = (0.0, 500.0, speed, 0.0);
    w
}

/// Somebody who holds a wheel up with pedals, or with keys that are only on or off.
struct Rider {
    seen: VecDeque<(f32, f32)>,
    gas: f32,
    keys: bool,
}

impl Rider {
    fn new(keys: bool) -> Self {
        Self { seen: VecDeque::new(), gas: 0.0, keys }
    }

    /// How hard to push for a wheel that high, 0..1.
    fn push(&mut self, up: f32, rate: f32, to: f32, holds: f32) -> f32 {
        self.seen.push_back((up, rate));
        let (up, rate) = if self.seen.len() > LATE { self.seen.pop_front().unwrap_or_default() } else { (0.0, 0.0) };
        // They know by now how much holds it up there, and floor it until it is on its way.
        let want = if up < 0.4 * to && rate < 1.0 { 1.0 } else { (holds + (to - up) * 1.2 - rate * 0.6).clamp(-1.0, 1.0) };
        let want = if self.keys { if want > 0.35 { 1.0 } else if want < -0.4 { -1.0 } else { 0.0 } } else { want };
        // A foot, or what the game makes of a key.
        self.gas += (want - self.gas).clamp(-6.0 * DT, 5.0 * DT);
        self.gas
    }
}

fn thrown(events: &[Event]) -> bool {
    events.iter().any(|e| matches!(e, Event::Thrown(_) | Event::Crash))
}

/// Holds one for as long as it goes, up to 12 s, and puts it down: seconds, points, the highest, and whether they fell.
fn hold(kind: CarKind, help: Help, keys: bool, back: bool, talks: bool) -> (f32, f32, f32, bool) {
    let mut w = field(kind, if back { 14.0 } else { 34.0 });
    let mut rider = Rider::new(keys);
    let stunt = kind.spec().cycle.unwrap().stunt;
    let to = if back { stunt.tips.0 } else { stunt.tips.1 } * 0.75;
    let holds = stunt.falls * 0.25 / if back { stunt.lifts } else { stunt.digs };
    let (mut most, mut paid) = (0.0_f32, (0.0, 0.0));
    for i in 0..(16.0 / DT) as usize {
        let now = i as f32 * DT;
        let b = w.car.balance();
        let up = if back { b.pitch } else { -b.pitch };
        most = most.max(up);
        let push = rider.push(up, if back { b.pitching } else { -b.pitching }, to, holds);
        let down = now > 12.0 || !back && w.car.speed < 6.0;
        let push = if down { if up < 0.35 && keys { 0.0 } else { push.min(0.2) } } else { push };
        let (gas, brake) = (push.max(0.0), (-push).max(0.0));
        let input = Input { trick: !down, help, throttle: if back { gas } else { brake }, brake: if back { brake } else { gas }, ..Input::default() };
        let mut events = Vec::new();
        w.step(input, &mut events);
        if talks && i % 24 == 0 {
            println!("{now:5.2} {:5.1} m/s up {:5.2} rate {:5.2} push {push:5.2}", w.car.speed, b.pitch, b.pitching);
        }
        if thrown(&events) {
            return (now, paid.1, most, true);
        }
        for e in &events {
            if let Event::Trick(_, seconds, points) = e {
                paid = (paid.0 + seconds, paid.1 + points);
            }
        }
        (w.car.x, w.car.s, w.car.yaw) = (0.0, 500.0, 0.0);
        if !back && w.car.speed < 1.0 {
            break;
        }
    }
    (paid.0, paid.1, most, false)
}

/// Full gas, or full brakes, and nothing else: when the wheel comes up, and when it is too far.
fn full(kind: CarKind, help: Help, trick: bool, back: bool, speed: f32) -> (Option<f32>, Option<f32>, f32) {
    let mut w = field(kind, speed);
    let (mut up, mut over, mut most) = (None, None, 0.0_f32);
    for i in 0..(5.0 / DT) as usize {
        let mut events = Vec::new();
        w.step(Input { trick, help, throttle: f32::from(back), brake: f32::from(!back), ..Input::default() }, &mut events);
        if thrown(&events) {
            over = Some(i as f32 * DT);
            break;
        }
        (w.car.x, w.car.s) = (0.0, 500.0);
        let pitch = w.car.balance().pitch.abs();
        most = most.max(pitch);
        if pitch > 0.35 && up.is_none() {
            up = Some(i as f32 * DT);
        }
    }
    (up, over, most)
}

/// Over a jump with the button held for so many seconds after the lip. How it ends: times round, points, how crooked,
/// and whether they stay on.
fn jump(kind: CarKind, help: Help, (road, from, lip): (Road, f32, f32), speed: f32, back: bool, holds: f32) -> (f32, f32, f32, bool) {
    let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(road).with_car(kind);
    w.phase = Phase::Playing;
    (w.car.x, w.car.s, w.car.speed) = (0.0, from, speed);
    w.car.fall.y = road.floor(0.0, from);
    let (mut aloft, mut flown, mut times, mut paid, mut off) = (0.0, false, 0.0, 0.0, 0.0);
    for _ in 0..(9.0 / DT) as usize {
        let b = w.car.balance();
        if w.car.s < lip {
            w.car.speed = speed;
        }
        let trick = w.car.s >= lip && aloft < holds;
        if b.flying && w.car.s >= lip {
            (aloft, flown) = (aloft + DT, true);
            off = b.pitch;
        }
        if std::env::var_os("SHOW").is_some() && (w.car.s * 0.5) as i32 != ((w.car.s - w.car.speed * DT) * 0.5) as i32 {
            println!("s {:.1} y {:.2} rise {:.2} pitch {:.2} rate {:.2} turned {:.2} flying {} stunt {} speed {:.1}", w.car.s, w.car.fall.y - road.floor(w.car.x, w.car.s), w.car.fall.rise, b.pitch, b.pitching, b.turned, b.flying, b.stunt, w.car.speed);
        }
        let (throttle, brake) = if trick { (f32::from(back), f32::from(!back)) } else { (0.0, 0.0) };
        let mut events = Vec::new();
        w.step(Input { trick, help, throttle, brake, ..Input::default() }, &mut events);
        if std::env::var_os("SHOW").is_some() && !events.is_empty() {
            println!("{events:?}");
        }
        for e in &events {
            if let Event::Trick(Move::Backflip | Move::Frontflip, n, points) = e {
                (times, paid) = (*n, *points);
            }
        }
        if thrown(&events) {
            return (times, paid, off, false);
        }
        if flown && !b.flying && b.pitch == 0.0 {
            break;
        }
    }
    (times, paid, off, true)
}

/// Seconds in the air over that jump, without any of it.
fn airtime(kind: CarKind, help: Help, (road, from, lip): (Road, f32, f32), speed: f32) -> f32 {
    let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(road).with_car(kind);
    w.phase = Phase::Playing;
    (w.car.x, w.car.s, w.car.speed) = (0.0, from, speed);
    w.car.fall.y = road.floor(0.0, from);
    let mut steps = 0;
    for _ in 0..(6.0 / DT) as usize {
        if w.car.s < lip {
            w.car.speed = speed;
        }
        w.step(Input { help, ..Input::default() }, &mut Vec::new());
        steps += usize::from(w.car.balance().flying);
    }
    steps as f32 * DT
}

/// A minute of nothing but this on an open road, by somebody good: points.
fn minute(kind: CarKind, on: f32, rests: f32) -> f32 {
    let mut w = field(kind, 25.0);
    let mut rider = Rider::new(false);
    let stunt = kind.spec().cycle.unwrap().stunt;
    let mut points = 0.0;
    for i in 0..(180.0 / DT) as usize {
        let now = i as f32 * DT % (on + rests);
        let b = w.car.balance();
        let push = rider.push(b.pitch, b.pitching, stunt.tips.0 * 0.75, stunt.falls * 0.25 / stunt.lifts);
        let trick = now < on;
        let push = if trick { push } else if b.pitch > 0.0 { push.min(0.3) } else { 0.6 };
        
        let mut events = Vec::new();
        w.step(Input { trick, throttle: push.max(0.0), brake: (-push).max(0.0), ..Input::default() }, &mut events);
        points += events.iter().map(|e| if let Event::Trick(.., p) = e { *p } else { 0.0 }).sum::<f32>();
        (w.car.x, w.car.s, w.car.yaw, w.car.speed) = (0.0, 500.0, 0.0, 32.0);
        if std::env::var_os("SHOW").is_some() && !events.is_empty() {
            println!("{now:.2} {events:?} combo {}", w.combo);
        }
        if thrown(&events) {
            return f32::NAN;
        }
    }
    points / 3.0
}

fn main() {
    if std::env::var_os("SHOW").is_some() {
        println!("{}", minute(CarKind::DirtBike, 4.0, 2.0));
        return;
    }
    let words: Vec<String> = std::env::args().skip(1).collect();
    if let [trace, car, help, what] = &words[..] && trace == "trace" {
        let named = |all: &dyn std::fmt::Debug, word: &str| format!("{all:?}").to_lowercase() == word;
        let kind = CarKind::EVERY.into_iter().find(|k| named(k, car)).expect("no such car");
        let help = Help::ALL.into_iter().find(|h| named(h, help)).expect("no such help");
        println!("{:?}", hold(kind, help, false, what == "wheelie", true));
        return;
    }
    let said = |t: Option<f32>| t.map_or("never".into(), |t| format!("{t:.1} s"));
    for kind in CarKind::EVERY.into_iter().filter(|k| k.is_bike()) {
        println!("{}", kind.spec().name);
        for help in Help::ALL {
            println!("  {help:?}");
            let (up, over, most) = full(kind, help, false, true, 0.0);
            println!("    full gas from a standstill without the button: up in {}, over in {}, {:.0} deg", said(up), said(over), most.to_degrees());
            for speed in [10.0, 30.0, 45.0] {
                let (up, over, most) = full(kind, help, true, true, speed);
                println!("    full gas and the button at {:3.0} mph: up in {}, over in {}, {:.0} deg", speed / MPH, said(up), said(over), most.to_degrees());
            }
            let (up, over, most) = full(kind, help, true, false, 25.0);
            println!("    full brakes and the button at 56 mph: up in {}, over in {}, {:.0} deg", said(up), said(over), most.to_degrees());
            for (name, back) in [("wheelie", true), ("endo", false)] {
                for (with, keys) in [("pedals", false), ("keys", true)] {
                    let (seconds, points, most, fell) = hold(kind, help, keys, back, false);
                    println!("    {name} with {with}: {seconds:.1} s, {points:.0} points, {:.0} deg{}", most.to_degrees(), if fell { ", falls" } else { "" });
                }
            }
            for (name, place, speed) in [
                ("quarry 1", (Road::QuarryDrop, 60.0, 75.0), 40.0), ("quarry 3", (Road::QuarryDrop, 1050.0, 1075.0), 48.0),
                ("moon", (Road::MovieStudio, 780.0, 800.0), 35.0), ("ship", (Road::MovieStudio, 2205.0, 2225.0), 42.0),
                ("downhill", (Road::Downhill, 830.0, 860.0), 35.0),
            ] {
                for back in [true, false] {
                    let all: Vec<_> = (0..=30).map(|i| i as f32 * 0.1).map(|t| (t, jump(kind, help, place, speed, back, t))).collect();
                    // For how long one may hold it, for once round and for twice.
                    let window = |n: f32| {
                        let fits: Vec<f32> = all.iter().filter(|a| a.1.3 && a.1.0 == n).map(|a| a.0).collect();
                        fits.first().map_or("no".into(), |f| format!("{f:.1}-{:.1} s", fits[fits.len() - 1]))
                    };
                    let fell = all.iter().filter(|a| !a.1.3).count();
                    let best = all.iter().map(|a| a.1.1).fold(0.0, f32::max);
                    let quiet = airtime(kind, help, place, speed);
                    println!("    {name} {quiet:.1} s, {}: once {}, twice {}, {fell} of 31 fall, best {best:.0}", if back { "back" } else { "forward" }, window(1.0), window(2.0));
                }
            }
        }
        let all = [(2.0, 1.0), (4.0, 2.0), (6.0, 6.0), (8.0, 15.0), (10.0, 30.0), (20.0, 1.0)];
        let each: Vec<String> = all.iter().map(|(on, rests)| format!("{on:.0} s on {rests:.0} off {:.0}", minute(kind, *on, *rests))).collect();
        println!("  points a minute by wheelies alone: {}", each.join(", "));
    }
}
