//! How the bikes feel under hands that aren't perfect: how a lean settles, how a slide ends, how much of a slide the gas
//! is in charge of, and what a clumsy rider makes of whole races.
//!
//!     cargo run --release -p sim --example feel -- [lean|exit|hold|gas|races|wrecks|falls|wild|brake] [Scooter|Cruiser|Rocket|DirtBike] [Relaxed|Normal|Sim]

use sim::{Act, CarKind, DT, Event, Help, Input, Mode, Phase, Road, World};

fn says(word: &str) -> bool {
    std::env::args().any(|a| a == word)
}

fn bikes() -> Vec<CarKind> {
    let all: Vec<_> = CarKind::EVERY.into_iter().filter(|k| k.is_bike()).collect();
    let some: Vec<_> = all.iter().copied().filter(|k| says(&format!("{k:?}"))).collect();
    if some.is_empty() { all } else { some }
}

fn helps() -> Vec<Help> {
    let some: Vec<_> = Help::ALL.into_iter().filter(|h| says(&format!("{h:?}"))).collect();
    if some.is_empty() { vec![Help::Normal] } else { some }
}

/// On a field without end, of asphalt or of dirt.
struct Field {
    w: World,
    at: (f32, f32),
    fell: bool,
}

impl Field {
    fn new(kind: CarKind, dirt: bool, speed: f32) -> Self {
        let (road, at) = if dirt { (Road::DivotDowns, (0.0, 60.0)) } else { (Road::LongDrive, (0.0, 500.0)) };
        let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(road).with_car(kind);
        w.phase = Phase::Playing;
        (w.car.x, w.car.s, w.car.speed, w.boost) = (at.0, at.1, speed, 0.0);
        Self { w, at, fell: false }
    }

    fn step(&mut self, input: Input) {
        let mut events = Vec::new();
        self.w.step(input, &mut events);
        self.fell |= events.iter().any(|e| matches!(e, Event::Thrown(_)));
        (self.w.car.x, self.w.car.s) = self.at;
    }

    fn drift(&self) -> f32 {
        self.w.car.drift.to_degrees()
    }

    fn lean(&self) -> f32 {
        self.w.car.balance().lean.to_degrees()
    }
}

fn ticks(seconds: f32) -> usize {
    (seconds / DT) as usize
}

/// Over to one side, and up again: how long that takes and how far it swings past the middle.
fn lean(kind: CarKind, help: Help) {
    for speed in [10.0, 20.0, 35.0] {
        let mut f = Field::new(kind, false, speed);
        let hold = |f: &Field| if f.w.car.speed < speed { 0.6 } else { 0.0 };
        for _ in 0..ticks(2.0) {
            f.step(Input { steer: 1.0, throttle: hold(&f), help, ..Input::default() });
        }
        let full = f.lean();
        let (mut up, mut past) = (None, 0.0_f32);
        for i in 0..ticks(2.0) {
            f.step(Input { throttle: hold(&f), help, ..Input::default() });
            past = past.min(f.lean());
            if up.is_none() && f.lean() < 5.0 { up = Some(i as f32 * DT) }
        }
        println!("  lean at {speed:2.0} m/s: {full:.0} deg, up again in {:.2} s, {:.1} past the middle", up.unwrap_or(9.9), -past);
    }
}

/// A slide that is let go of in different ways: how soon it is straight, how far the back swings to the other side, and
/// how sharply it comes round.
fn exit(kind: CarKind, help: Help) {
    for dirt in [true, false] {
        for speed in [14.0, 22.0, 30.0] {
            for (name, steer, gas) in [("all off", 0.0, 0.0), ("gas, straight", 0.0, 1.0), ("gas, other way", -1.0, 1.0), ("off, other way", -1.0, 0.0)] {
                let mut f = Field::new(kind, dirt, speed);
                for i in 0..ticks(1.3) {
                    let t = i as f32 * DT;
                    f.step(Input { steer: 1.0, throttle: f32::from(t > 0.6), handbrake: (0.3..0.6).contains(&t), help, ..Input::default() });
                }
                let (from, entry) = (f.drift(), f.w.car.speed);
                let (mut done, mut back, mut jerk, mut was) = (None, 0.0_f32, 0.0_f32, (f.w.car.spin, 0.0));
                for i in 0..ticks(1.5) {
                    f.step(Input { steer: if i < ticks(0.5) { steer } else { 0.0 }, throttle: gas, help, ..Input::default() });
                    let turning = (f.w.car.spin - was.0) / DT;
                    jerk = jerk.max(turning.abs());
                    was = (f.w.car.spin, turning);
                    back = back.min(f.drift());
                    if f.drift().abs() > 5.0 { done = Some(i as f32 * DT) }
                }
                println!("  {:7} {speed:2.0} m/s, {from:3.0} deg at {entry:4.1}, {name:15} straight after {:.2} s, {:3.0} to the other side, {jerk:3.0} rad/s2{}",
                    if dirt { "dirt" } else { "asphalt" }, done.unwrap_or(0.0), -back, if f.fell { ", FELL" } else { "" });
            }
        }
    }
}

/// The back brake for longer and longer in a full lean.
fn hold(kind: CarKind, help: Help) {
    for dirt in [true, false] {
        for speed in [12.0, 18.0, 26.0, 36.0] {
            let all: Vec<_> = [0.15, 0.3, 0.5, 0.75, 1.0, 1.5].map(|long| {
                let mut f = Field::new(kind, dirt, speed);
                let mut most = 0.0_f32;
                for i in 0..ticks(3.0) {
                    let t = i as f32 * DT;
                    f.step(Input { steer: 1.0, handbrake: (0.4..0.4 + long).contains(&t), throttle: f32::from(t > 0.4 + long), help, ..Input::default() });
                    most = most.max(f.drift().abs());
                    if f.fell { break }
                }
                format!("{long:.2} s {most:3.0}{}", if f.fell { " FELL" } else { "" })
            }).into();
            println!("  {:7} {speed:2.0} m/s: {}", if dirt { "dirt" } else { "asphalt" }, all.join("   "));
        }
    }
}

/// How far the back hangs out in the end with so much gas, and so much steering.
fn gas(kind: CarKind, help: Help) {
    for dirt in [true, false] {
        for steer in [0.4, 0.7, 1.0] {
            let all: Vec<_> = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0].map(|much| {
                let mut f = Field::new(kind, dirt, 20.0);
                let mut sum = 0.0;
                for i in 0..ticks(3.0) {
                    let t = i as f32 * DT;
                    f.step(Input { steer, handbrake: !dirt && (0.3..0.5).contains(&t), throttle: if t > 0.5 { much } else { 0.0 }, help, ..Input::default() });
                    if t < 1.0 { f.w.car.speed = f.w.car.speed.max(18.0) }
                    if t > 2.0 { sum += f.drift() * DT }
                }
                format!("{much:.1}: {sum:3.0}{}", if f.fell { " FELL" } else { "" })
            }).into();
            println!("  {:7} steer {steer:.1}, gas {}", if dirt { "dirt" } else { "asphalt" }, all.join("   "));
        }
    }
}

/// Somebody who sees everything a little late, turns the bars too far, brakes late, and grabs the back brake in bends.
struct Clumsy {
    seen: Vec<Input>,
    rng: u64,
    wrong: f32,
    grabs: f32,
}

impl Clumsy {
    fn chance(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Asked thirty times a second.
    fn ride(&mut self, w: &World, help: Help) -> Input {
        self.seen.push(sim::bot::drive(w));
        let late = self.seen[self.seen.len().saturating_sub(5)];
        if w.foot.is_some() {
            return *self.seen.last().expect("just pushed");
        }
        self.wrong += (self.chance() - 0.5) * 0.25 - self.wrong * 0.08;
        self.grabs -= 1.0 / 30.0;
        if late.steer.abs() > 0.5 && self.grabs < -2.0 && self.chance() < 0.06 {
            self.grabs = 0.2 + self.chance() * 0.5;
        }
        let steer = (late.steer * 1.25 + self.wrong).clamp(-1.0, 1.0);
        Input { steer, throttle: if late.throttle > 0.3 { 1.0 } else { late.throttle }, handbrake: self.grabs > 0.0 || late.handbrake, help, ..late }
    }
}

fn races(kind: CarKind, help: Help) {
    for road in [Road::LongDrive, Road::CoastBends, Road::RoughSide, Road::MidnightSpiral, Road::BeachBoulevard, Road::QuarryDrop, Road::DivotDowns] {
        let (mut clock, mut off, mut lost, mut own, mut most, mut wide, mut done) = (0.0, 0, 0.0, [0; 4], 0.0_f32, 0.0, 0);
        const ROUNDS: u64 = 8;
        for seed in 1..=ROUNDS {
            let spacing = if road == Road::DivotDowns { 100_000.0 } else { 80.0 };
            let mut w = World::with_mode(seed, spacing, Mode::Race).with_road(road).with_car(kind);
            let mut hands = Clumsy { seen: Vec::new(), rng: seed * 7919 + 13, wrong: 0.0, grabs: 0.0 };
            let (mut input, mut slow) = (Input::default(), false);
            while w.phase != Phase::Done && w.tick < 240 * 400 {
                input = if w.tick % 8 == 0 { hands.ride(&w, help) } else { input.spent() };
                let (riding, b, drift) = (w.foot.is_none(), w.car.balance(), w.car.drift);
                let mut events = Vec::new();
                w.step(input, &mut events);
                if riding && events.iter().any(|e| matches!(e, Event::Thrown(_))) {
                    let why = if b.pitch.abs() > 0.8 { 0 } else if b.slide > 0.9 { 1 } else if drift.abs() > 0.7 { 2 } else { 3 };
                    (off, slow) = (off + 1, true);
                    own[why] += 1;
                }
                // Until it goes at some speed again.
                slow &= w.foot.is_some() || w.car.speed < 15.0;
                if slow { lost += DT }
                if w.foot.is_none() {
                    most = most.max(w.car.drift.abs());
                    if w.car.drift.abs() > 0.15 && w.car.speed > 6.0 { wide += DT }
                }
            }
            clock += w.clock;
            done += u64::from(w.phase == Phase::Done);
        }
        let n = ROUNDS as f32;
        println!("  {:<16} {:4.0} s, {done}/{ROUNDS} done, off {:.1} a race ({:.1} s each): {} wheel up, {} front gone, {} sideways, {} hit. Sliding {:.1} s, {:.0} deg at most",
            road.name(), clock / n, off as f32 / n, lost / (off as f32).max(1.0), own[0], own[1], own[2], own[3], wide / n, most.to_degrees());
    }
}

/// The front brake for as long as it takes, leaning so far: after how long it is gone, if ever.
fn brake(kind: CarKind, help: Help) {
    for dirt in [true, false] {
        for speed in [12.0, 20.0, 30.0] {
            let all: Vec<_> = [(0.0, 1.0), (0.5, 1.0), (1.0, 0.5), (1.0, 1.0)].map(|(steer, much)| {
                let mut f = Field::new(kind, dirt, speed);
                for i in 0..ticks(5.0) {
                    let t = i as f32 * DT;
                    f.step(Input { steer, throttle: if t < 1.0 { 0.3 } else { 0.0 }, brake: if t > 1.0 { much } else { 0.0 }, help, ..Input::default() });
                    if f.fell { return format!("steer {steer} brake {much}: {:.1} s", t - 1.0) }
                }
                format!("steer {steer} brake {much}: holds")
            }).into();
            println!("  {:7} {speed:.0} m/s: {}", if dirt { "dirt" } else { "asphalt" }, all.join("   "));
        }
    }
}

/// Wild hands on an empty field: how hard it ever jolts from one step to the next, and how often it throws them off.
fn wild(kind: CarKind, help: Help) {
    for dirt in [true, false] {
        let (mut jolts, mut fell, mut why) = ([(0.0_f32, String::new()), (0.0, String::new()), (0.0, String::new())], 0, [0; 3]);
        for seed in 1..=60_u64 {
            let mut c = Clumsy { seen: Vec::new(), rng: seed * 104_729 + 7, wrong: 0.0, grabs: 0.0 };
            let mut f = Field::new(kind, dirt, 10.0 + c.chance() * 30.0);
            let mut input = Input { help, ..Input::default() };
            for i in 0..ticks(20.0) {
                if c.chance() < 0.02 { input.steer = [-1.0, -0.5, 0.0, 0.5, 1.0][(c.chance() * 5.0) as usize] }
                if c.chance() < 0.02 { input.throttle = f32::from(c.chance() < 0.7) }
                if c.chance() < 0.02 { input.brake = f32::from(c.chance() < 0.15) }
                if c.chance() < 0.03 { input.handbrake = c.chance() < 0.2 }
                if c.chance() < 0.01 { input.walk = (c.chance() * 2.0 - 1.0, (c.chance() * 2.0 - 1.0) * sim::LEANS) }
                let (b, was) = (f.w.car.balance(), f.w.car);
                f.step(input);
                let now = f.w.car;
                if f.fell {
                    fell += 1;
                    why[if b.pitch.abs() > 0.5 { 0 } else if b.slide > 0.9 { 1 } else { 2 }] += 1;
                    break;
                }
                let say = || format!("{seed}/{:.1} s at {:.0} m/s, drift {:.0}", i as f32 * DT, was.speed, was.drift.to_degrees());
                for (k, v) in [now.spin - was.spin, now.balance().lean - b.lean, now.speed - was.speed].into_iter().enumerate() {
                    if (v / DT).abs() > jolts[k].0 { jolts[k] = ((v / DT).abs(), say()) }
                }
            }
        }
        println!("  {:7} fell {fell} times in 20 min ({} wheel up, {} front gone, {} sideways). Hardest: turning {:.0} rad/s2 ({}), leaning {:.1} rad/s ({}), speed {:.0} m/s2 ({})", if dirt { "dirt" } else { "asphalt" },
            why[0], why[1], why[2], jolts[0].0, jolts[0].1, jolts[1].0, jolts[1].1, jolts[2].0, jolts[2].1);
    }
}

/// One fall without anybody around, by braking in a full lean or into the back of a truck's worth of wall: how long the
/// rider lies there, and how far from the bike.
fn falls(kind: CarKind, _: Help) {
    for (name, wall) in [("brakes in a lean", false), ("into the barrier", true)] {
        for speed in [12.0, 20.0, 30.0, 45.0] {
            let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(Road::LongDrive).with_car(kind);
            w.phase = Phase::Playing;
            (w.car.x, w.car.s, w.car.speed, w.boost) = (if wall { 12.0 } else { 0.0 }, 500.0, speed, 0.0);
            if wall { w.car.yaw = 1.0 }
            let (mut fell, mut line) = (None, String::from("stays up"));
            for i in 0..ticks(15.0) {
                let t = i as f32 * DT;
                let brake = if !wall && t > 0.8 { 1.0 } else { 0.0 };
                w.step(Input { steer: f32::from(!wall), brake, help: Help::Sim, ..Input::default() }, &mut Vec::new());
                if let Some(me) = &w.foot {
                    let (from, s0) = *fell.get_or_insert((t, me.s));
                    if me.act == Act::Free {
                        let b = w.vehicle(w.ride as usize).expect("its bike");
                        line = format!("up after {:.1} s, {:.0} m on, and the bike {:.0} m on, {:.0} m apart", t - from, me.s - s0, b.s - s0, (b.x - me.x).hypot(b.s - me.s));
                        break;
                    }
                }
            }
            println!("  {name} at {speed:.0} m/s: {line}");
        }
    }
}

/// Where the time of a fall goes: lying about, walking back, mending, getting on, and up to some speed again.
fn wrecks(kind: CarKind, help: Help) {
    let (mut sums, mut n, mut far, mut all, mut again) = ([0.0_f32; 5], 0, Vec::new(), Vec::new(), 0);
    for road in [Road::LongDrive, Road::CoastBends, Road::RoughSide, Road::MidnightSpiral] {
        for seed in 1..=10 {
            let mut w = World::with_mode(seed, 80.0, Mode::Race).with_road(road).with_car(kind);
            let mut hands = Clumsy { seen: Vec::new(), rng: seed * 7919 + 13, wrong: 0.0, grabs: 0.0 };
            let (mut input, mut now): (Input, Option<[f32; 5]>) = (Input::default(), None);
            while w.phase != Phase::Done && w.tick < 240 * 300 {
                input = if w.tick % 8 == 0 { hands.ride(&w, help) } else { input.spent() };
                let (riding, mut events) = (w.foot.is_none(), Vec::new());
                w.step(input, &mut events);
                if riding && now.is_none() && events.iter().any(|e| matches!(e, Event::Thrown(_))) { now = Some([0.0; 5]) }
                let Some(t) = &mut now else { continue };
                if std::env::args().any(|a| a == "trace") && w.tick % 60 == 0 && let Some(me) = &w.foot {
                    let b = w.vehicle(w.ride as usize).expect("its bike");
                    println!("    {road:?} {seed} {:5.1} s  me x {:5.1} s {:6.1} at {:4.1}  {:?}   bike x {:5.1} s {:6.1} at {:4.1}", w.clock, me.x, me.s, me.pace(), me.act, b.x, b.s, b.vx.hypot(b.vs));
                }
                if let Some(me) = &w.foot {
                    let k = match me.act {
                        Act::Tumbling(_) | Act::Rising(_) => 0,
                        Act::Entering(..) => 3,
                        _ if me.fixing => 2,
                        _ => 1,
                    };
                    if t[1] + t[2] + t[3] == 0.0 && k != 0 {
                        let b = w.vehicle(w.ride as usize).expect("its bike");
                        far.push((b.x - me.x).hypot(b.s - me.s));
                    }
                    again += u32::from(k == 0 && t[1] > 0.0 && matches!(me.act, Act::Tumbling(x) if x < DT * 1.5));
                    t[k] += DT;
                } else if w.car.speed < 15.0 {
                    t[4] += DT;
                } else {
                    for k in 0..5 { sums[k] += t[k] }
                    all.push(t.iter().sum::<f32>());
                    (n, now) = (n + 1, None);
                }
            }
        }
    }
    all.sort_by(f32::total_cmp);
    far.sort_by(f32::total_cmp);
    let m = (n as f32).max(1.0);
    println!("  {kind:?} {n} falls: lying {:.1} s, {:.0} m (a tenth over {:.0} m) back in {:.1} s, mending {:.1} s, getting on {:.1} s, to 15 m/s {:.1} s. Half of them under {:.1} s, a tenth over {:.1} s. Knocked over again {again} times", sums[0] / m, far[far.len() / 2], far[far.len() * 9 / 10], sums[1] / m, sums[2] / m, sums[3] / m, sums[4] / m, all[all.len() / 2], all[all.len() * 9 / 10]);
}

fn main() {
    let parts: [(&str, fn(CarKind, Help)); 9] = [("brake", brake), ("wild", wild), ("falls", falls), ("wrecks", wrecks), ("lean", lean), ("exit", exit), ("hold", hold), ("gas", gas), ("races", races)];
    for kind in bikes() {
        for help in helps() {
            for (name, run) in parts {
                if says(name) {
                    println!("{kind:?} {help:?} {name}");
                    run(kind, help);
                }
            }
        }
    }
}
