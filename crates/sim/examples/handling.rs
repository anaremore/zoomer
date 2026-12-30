//! Measures how every car drives: how it turns in, how it lets go, how it brakes, and
//! whether a person could hold a drift in it.
//!
//!     cargo run --release -p sim --example handling -- [part of a car's name] [drift]
//!
//! What each kind of tires is worth, with a table for all of them:
//!
//!     cargo run --release -p sim --example handling -- tires
//!     cargo run --release -p sim --example handling -- slides
//!     TIRES=2 cargo run --release -p sim --example handling -- coupe
//!
//! The person is a small model of one: sees everything a fifth of a second late, has
//! hands and feet that take time and tremble, and uses a wheel, a gamepad or a keyboard.
//! It gets to practice, which is to try a few dozen styles and keep the best.

use sim::{Car, CarKind, DT, Event, Input, Mode, Phase, Road, Tires, Weather, World, wrap};
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

const G: f32 = 9.81;
const MPH: f32 = 0.447_04;

// ------------------------------------------------- What the devices do to the steering

fn direct() -> Input {
    Input { raw_steering: true, ..Input::default() }
}

/// The steering input that points the front wheels at an angle.
fn hand_for(car: &Car, input: &Input, angle: f32) -> f32 {
    car.steer_to(angle, input, if WET.load(Ordering::Relaxed) == 1 { Weather::Rain } else { Weather::Clear })
}

/// What the game asks the rules for, for somebody who never changed the settings.
fn device(d: Device) -> Input {
    Input { raw_steering: d == Device::Wheel, ..Input::default() }
}

/// Degrees from the middle to full lock on a wheel, as it comes.
const TURN: f32 = 180.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Device {
    Wheel,
    Pad,
    Keys,
}
const DEVICES: [Device; 3] = [Device::Wheel, Device::Pad, Device::Keys];

// ------------------------------------------------------------------ An endless flat field

/// What everything here is measured on.
static ON: AtomicU8 = AtomicU8::new(0);
static WET: AtomicU8 = AtomicU8::new(0);
static LOOSE: AtomicU8 = AtomicU8::new(0);

/// Beside the road, where there is nothing but gravel.
fn aside() -> f32 {
    f32::from(LOOSE.load(Ordering::Relaxed)) * 11.0
}

fn field(car: CarKind, speed: f32) -> World {
    let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_car(car).with_tires(Tires::from_index(ON.load(Ordering::Relaxed)));
    if WET.load(Ordering::Relaxed) == 1 {
        w = w.with_weather(Weather::Rain);
    }
    w.phase = Phase::Playing;
    (w.car.x, w.car.s, w.car.speed, w.boost) = (aside(), 500.0, speed, 0.0);
    w
}

/// Sideways acceleration, by how its path bends.
struct Field {
    w: World,
    ay: f32,
    rate: f32,
    x: f32,
    s: f32,
}

impl Field {
    fn new(car: CarKind, speed: f32) -> Self {
        let mut f = Self { w: field(car, speed), ay: 0.0, rate: 0.0, x: 0.0, s: 0.0 };
        f.run(0.7, speed, |_| direct());
        f
    }

    fn step(&mut self, input: Input) {
        let before = self.w.car;
        self.w.step(input, &mut Vec::new());
        let c = &mut self.w.car;
        self.x += c.x - before.x;
        self.s += c.s - before.s;
        (c.x, c.s) = (aside(), 500.0);
        self.rate = wrap(c.yaw - before.yaw) / DT;
        self.ay += (self.rate * c.speed - self.ay) * 0.05;
        if aside() > 0.0 {
            // There is a barrier next to it.
            c.yaw = 0.0;
        }
    }

    /// Holds a speed with the pedals.
    fn run(&mut self, seconds: f32, speed: f32, mut f: impl FnMut(&Self) -> Input) {
        for _ in 0..(seconds / DT) as usize {
            let mut i = f(self);
            let off = speed - self.w.car.speed;
            i.throttle = (0.25 + off * 0.5).clamp(0.0, 1.0);
            i.brake = (-off * 0.3 - 0.2).clamp(0.0, 1.0);
            self.step(i);
        }
    }

    fn angled(&self, angle: f32) -> Input {
        let i = direct();
        Input { steer: hand_for(&self.w.car, &i, angle), ..i }
    }

    fn slid(&self) -> f32 {
        self.w.car.drift.abs().to_degrees()
    }
}

/// Turns in slower and slower circles. Gives degrees of steering for each g between 0.2 and
/// 0.6 g beyond what the circle takes, the most g, and the slide there.
fn circle(car: CarKind, speed: f32) -> (f32, f32, f32) {
    let mut f = Field::new(car, speed);
    let base = car.spec().half_length * 1.24;
    let (mut low, mut high, mut most, mut slide) = (None, None, 0.0_f32, 0.0);
    let mut angle = 0.0;
    while angle < 0.5 && f.slid() < 20.0 && f.w.car.speed > speed * 0.8 {
        angle += (0.004 + 0.05 * (12.0 / speed).powi(2)) * DT;
        f.run(DT * 1.01, speed, |f| f.angled(angle));
        let g = f.ay / G;
        let extra = (angle - base * f.rate / f.w.car.speed).to_degrees();
        if g > 0.2 && low.is_none() {
            low = Some(extra);
        }
        if g > 0.6 && high.is_none() {
            high = Some(extra);
        }
        if g > most {
            (most, slide) = (g, f.slid());
        }
    }
    ((high.unwrap_or(f32::NAN) - low.unwrap_or(f32::NAN)) / 0.4, most, slide)
}

/// The wheel angle that gives this many g in the long run.
fn angle_for(car: CarKind, speed: f32, g: f32) -> f32 {
    let (mut low, mut high) = (0.0, 0.3);
    for _ in 0..14 {
        let mid = (low + high) / 2.0;
        let mut f = Field::new(car, speed);
        f.run(1.6, speed, |f| f.angled(mid));
        if f.ay / G > g || f.slid() > 25.0 { high = mid } else { low = mid }
    }
    (low + high) / 2.0
}

/// Seconds to 90% of the final turning rate after a jerk of the wheel, and percent beyond it.
fn jerk(car: CarKind, speed: f32) -> (f32, f32) {
    let angle = angle_for(car, speed, 0.6);
    let mut f = Field::new(car, speed);
    let mut spins = Vec::new();
    f.run(2.5, speed, |f| {
        spins.push(f.w.car.spin);
        f.angled(angle)
    });
    let end = spins[spins.len() - 40..].iter().sum::<f32>() / 40.0;
    let at = spins.iter().position(|s| *s > end * 0.9).unwrap_or(0) as f32 * DT;
    (at, (spins.iter().copied().fold(0.0, f32::max) / end - 1.0) * 100.0)
}

/// A person follows a line that `x` metres to the side after `s` metres, on a wheel. Gives
/// the seconds until they are on it for good, and how far off they were at most.
fn follow(car: CarKind, speed: f32, seconds: f32, line: impl Fn(f32) -> f32) -> (f32, f32, bool) {
    let mut f = Field::new(car, speed);
    (f.x, f.s) = (0.0, 0.0);
    let mut hands = Hands::new(Device::Wheel, 5);
    let mut seen: Vec<(f32, f32, f32, f32)> = Vec::new();
    let (mut last_off, mut worst, mut lost) = (0.0, 0.0_f32, false);
    let base = car.spec().half_length * 1.24;
    let mut t = 0.0;
    f.run(seconds, speed, |f| {
        t += DT;
        let v = f.w.car.speed;
        seen.push((f.x, f.s, f.w.car.heading(), f.w.car.spin));
        // People see late, but know what their car will do in the meantime.
        let (x, s, heading, spin) = seen[seen.len().saturating_sub(36)];
        let (x, s) = (x + v * 0.15 * heading.sin(), s + v * 0.15);
        let ahead = v * 0.55;
        let goal = line(s + ahead);
        let rate = 2.0 * (goal - x - ahead * heading) / (ahead * ahead) * v;
        let angle = (base * rate / v + (rate - spin) * 0.04).clamp(-0.2, 0.2);
        let off = f.x - line(f.s);
        if off.abs() > 0.4 {
            last_off = t;
        }
        worst = worst.max(off.abs());
        lost |= f.w.car.drift.abs() > 0.5;
        hands.turn(&f.w.car, device(Device::Wheel), angle)
    });
    (last_off, worst, lost)
}

/// Metres to a halt, and degrees of slide on the way.
fn stop(car: CarKind, speed: f32, angle: f32) -> (f32, f32) {
    let mut f = Field::new(car, speed);
    f.run(1.2, speed, |f| f.angled(angle));
    let (mut path, mut slide) = (0.0, 0.0_f32);
    while f.w.car.speed > 1.0 && path < 900.0 {
        path += f.w.car.speed * DT;
        if f.w.car.speed > 6.0 {
            slide = slide.max(f.slid());
        }
        f.step(Input { brake: 1.0, ..f.angled(angle) });
    }
    (path, slide)
}

/// Changes the pedals in a turn and keeps the wheel where it is: how much tighter the path
/// gets within a second in percent, and the largest slide in two.
fn change(car: CarKind, speed: f32, g: f32, throttle: f32, brake: f32) -> (f32, f32) {
    let angle = angle_for(car, speed, g);
    let mut f = Field::new(car, speed);
    f.run(1.6, speed, |f| f.angled(angle));
    let before = f.w.car.spin / f.w.car.speed;
    let (mut tighter, mut slide) = (0.0, 0.0_f32);
    for i in 0..480 {
        f.step(Input { throttle, brake, ..f.angled(angle) });
        slide = slide.max(f.slid());
        if i == 180 {
            tighter = (f.rate / f.w.car.speed / before - 1.0) * 100.0;
        }
    }
    (tighter, slide)
}

// ------------------------------------------------------------------------------ A person

struct Dice(u64);

impl Dice {
    fn spread(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1 << 23) as f32 - 1.0
    }
}

/// Hands and feet.
struct Hands {
    device: Device,
    dice: Dice,
    steer: f32,
    gas: f32,
    /// What the keys do now, and for how many more steps at least.
    key: f32,
    key_left: u32,
    gas_key: bool,
    gas_left: u32,
    wander: f32,
}

impl Hands {
    fn new(device: Device, seed: u64) -> Self {
        Self { device, dice: Dice(seed * 77 + 5), steer: 0.0, gas: 0.0, key: 0.0, key_left: 0, gas_key: false, gas_left: 0, wander: 0.0 }
    }

    /// As near as they get to this angle of the front wheels.
    fn turn(&mut self, car: &Car, input: Input, angle: f32) -> Input {
        self.wander += (self.dice.spread() * 6.0 - self.wander) * 4.0 * DT;
        let want = hand_for(car, &input, angle);
        let toward = |at: &mut f32, to: f32, rate: f32| *at += (to - *at).clamp(-rate * DT, rate * DT);
        match self.device {
            Device::Wheel => {
                // 650 degrees a second, and off by a degree or two.
                let error = self.wander * 1.5 / TURN;
                let gap = want + error - self.steer;
                toward(&mut self.steer, want + error, (gap.abs() * 14.0).min(650.0 / TURN));
            }
            Device::Pad => {
                let gap = want + self.wander * 0.05 - self.steer;
                toward(&mut self.steer, want + self.wander * 0.05, (gap.abs() * 18.0).min(7.0));
            }
            Device::Keys => {
                // A tap takes at least 70 ms.
                if self.key_left == 0 {
                    let off = want - self.steer;
                    let key = if off > 0.18 { 1.0 } else if off < -0.18 { -1.0 } else if want.abs() > 0.3 { self.key } else { 0.0 };
                    if key != self.key {
                        (self.key, self.key_left) = (key, 17);
                    }
                }
                self.key_left = self.key_left.saturating_sub(1);
                let rate = if self.key == 0.0 { 9.0 } else { 5.0 };
                toward(&mut self.steer, self.key, rate);
            }
        }
        Input { steer: self.steer, ..input }
    }

    fn press(&mut self, want: f32) -> f32 {
        if self.device == Device::Keys {
            if self.gas_left == 0 {
                // Taps, to get something in between.
                let off = want - self.gas;
                let on = if want > 0.9 { true } else if off.abs() > 0.15 { off > 0.0 } else { self.gas_key };
                if on != self.gas_key {
                    (self.gas_key, self.gas_left) = (on, 20);
                }
            }
            self.gas_left = self.gas_left.saturating_sub(1);
            self.gas = key_gas(self.gas, self.gas_key);
        } else {
            self.gas += ((want + self.wander * 0.04 - self.gas) * 9.0 * DT).clamp(-6.0 * DT, 6.0 * DT);
        }
        self.gas.clamp(0.0, 1.0)
    }
}

/// Keys press the gas as quickly as a foot would: see `input.rs` in the game.
fn key_gas(at: f32, on: bool) -> f32 {
    let (to, rate) = if on { (1.0, 4.0) } else { (0.0, 7.0) };
    at + (to - at).clamp(-rate * DT, rate * DT)
}

/// How a person goes about a drift. Practice finds these.
#[derive(Clone, Copy, Debug)]
struct Style {
    /// Slide they want, in radians.
    angle: f32,
    /// Speed, as a share of what the grip allows in the bend.
    pace: f32,
    /// Gas that they start from.
    gas: f32,
    /// How hard they correct the angle: with the wheel, against its rate, and with the gas.
    steer: f32,
    calm: f32,
    feed: f32,
    /// Gas for every m/s that they are too slow in a slide.
    haste: f32,
    /// How far they countersteer, as a share of where the car goes, and how much less than
    /// that, which keeps it turning.
    follow: f32,
    lead: f32,
    /// Seconds on the handbrake to get it sideways, and metres into the bend at which to pull.
    pull: f32,
    start: f32,
    /// How hard they turn in for it, in radians beyond where the car goes.
    turn: f32,
    /// Metres before the end of a bend at which they swing over for the next one.
    leave: f32,
    /// Seconds by which they think ahead, and how much the place on the road matters to them.
    sense: f32,
    place: f32,
}

impl Style {
    /// Every number in here, with how far it can go.
    fn parts(&mut self) -> [(&mut f32, f32, f32); 15] {
        [
            (&mut self.angle, 0.28, 0.70),
            (&mut self.pace, 0.65, 1.05),
            (&mut self.gas, 0.2, 1.0),
            (&mut self.steer, 0.0, 2.5),
            (&mut self.calm, 0.0, 0.7),
            (&mut self.feed, -1.0, 2.0),
            (&mut self.haste, 0.0, 0.12),
            (&mut self.follow, 0.6, 1.1),
            (&mut self.lead, 0.0, 0.22),
            (&mut self.pull, 0.05, 0.6),
            (&mut self.start, -10.0, 60.0),
            (&mut self.turn, 0.05, 0.25),
            (&mut self.leave, 10.0, 110.0),
            (&mut self.sense, 0.05, 0.25),
            (&mut self.place, 0.2, 2.0),
        ]
    }
}

/// What people try first: half of them anything at all, and half what a friend told them,
/// which is a moderate slide on half the gas, with small corrections.
fn styles() -> Vec<Style> {
    let mut dice = Dice(99);
    let told = Style { angle: 0.38, pace: 0.88, gas: 0.55, steer: 0.6, calm: 0.3, feed: 0.0, haste: 0.05, follow: 0.9, lead: 0.12, pull: 0.25, start: 10.0, turn: 0.12, leave: 50.0, sense: 0.18, place: 0.8 };
    (0..400)
        .map(|i| {
            let mut style = told;
            for (v, low, high) in style.parts() {
                let any = (low + high) / 2.0 + (high - low) / 2.0 * dice.spread();
                *v = if i % 2 == 0 { any } else { (*v + (high - low) * 0.15 * dice.spread()).clamp(low, high) };
            }
            style
        })
        .collect()
}

#[derive(Clone, Copy, Default)]
struct Seen {
    drift: f32,
    speed: f32,
    x: f32,
    /// Direction of travel as seen from the road.
    yaw: f32,
    natural: f32,
}

struct Drifter {
    hands: Hands,
    style: Style,
    seen: Vec<Seen>,
    cars: Vec<Car>,
    /// Steps since the way of the bend changed.
    since: u32,
    way: f32,
    /// Steps on the handbrake for this bend.
    pulled: u32,
    /// Steps since it should have been sideways.
    straight: u32,
}

/// A fifth of a second.
const LATE: usize = 48;
/// A tenth.
const FEELS: usize = 24;

impl Drifter {
    fn new(device: Device, style: Style, seed: u64) -> Self {
        Self { hands: Hands::new(device, seed), style, seen: Vec::new(), cars: Vec::new(), since: 0, way: 0.0, pulled: 0, straight: 0 }
    }

    /// `bend` is the bend they drive for, and `x` where they want to be.
    fn drive(&mut self, w: &World, bend: f32) -> Input {
        let car = &w.car;
        self.seen.push(Seen { drift: car.drift, speed: car.speed, x: car.x, yaw: car.yaw, natural: w.car.natural() });
        self.cars.push(w.car);
        let old = self.seen[self.seen.len().saturating_sub(LATE)];
        let older = self.seen[self.seen.len().saturating_sub(LATE + 8)];
        // A steering wheel pulls to where the car is going, and hands answer to that sooner
        // than eyes do.
        let feels = if self.hands.device == Device::Wheel { FEELS } else { LATE };
        let natural = self.seen[self.seen.len().saturating_sub(feels)].natural;
        let style = self.style;
        let way = bend.signum();
        if way != self.way {
            (self.way, self.since, self.pulled) = (way, 0, 0);
        }
        self.since += 1;
        // Everything seen from the inside of the bend.
        let drift = old.drift * way;
        let rate = (old.drift - older.drift) * way / (8.0 * DT);
        // People know what comes next, more or less.
        let ahead = drift + rate * style.sense;
        let out = -old.x * way;
        let leaving = (out + -old.yaw * way * old.speed * 0.6) * style.place;
        let grip = car.spec_in(w.weather).grip;
        let fast = (grip / bend.abs().max(1.0 / 60.0)).sqrt() * style.pace;
        let goal = (style.angle + (leaving * 0.02).clamp(-0.15, 0.2)).max(0.2);
        let off = goal - ahead;
        let front = (style.lead + off * style.steer * 0.35 - rate * style.calm * 0.35).clamp(-0.30, 0.17);
        let angle = natural * style.follow + front * way;
        let fast = fast * (1.0 - (leaving * 0.025).clamp(-0.25, 0.25));
        // Sideways they feed it in, otherwise they go for the speed they want.
        let gas = style.gas + (fast - old.speed) * if ahead > 0.16 { style.haste } else { 0.12 } + off * style.feed;
        // Starting: brakes to the speed, then a pull of the handbrake while turning in.
        let sideways = ahead > 0.16;
        let into = self.since as f32 * DT * old.speed;
        // Still sideways from the bend before: that swings over by itself, off the gas.
        let swings = drift < -0.12;
        let flick = !sideways && (into > style.start || swings) && old.speed > 9.0;
        // It went straight again: once more from the start.
        self.straight = if sideways || !flick { 0 } else { self.straight + 1 };
        if self.straight > 200 {
            (self.straight, self.pulled) = (0, 0);
        }
        let pull = flick && !swings && (self.pulled as f32) < style.pull / DT;
        self.pulled += u32::from(pull);
        // Before that it goes round like anybody else.
        let line = 1.3 * (bend * old.speed.powi(2) / grip * 0.09 + car.kind.spec().half_length * 1.24 * bend) - (old.yaw + old.x * 0.01) * 0.6;
        // In a slide the hands go by how the car stood when they last knew.
        let then = self.cars[self.cars.len().saturating_sub(if sideways || flick { feels } else { 1 })];
        let input = self.hands.turn(&then, device(self.hands.device), if flick { natural + style.turn * way } else if sideways { angle } else { line });
        let slow = old.speed > fast * 1.15 && !sideways;
        Input {
                throttle: if slow || swings { self.hands.press(0.0) } else { self.hands.press(gas) },
            brake: if slow { 0.7 } else { 0.0 },
            handbrake: pull,
            ..input
        }
    }
}

struct Run {
    /// Share of the way spent sideways the right way.
    share: f32,
    /// Longest slide without a break, as a share of it, and how it ended.
    longest: f32,
    end: &'static str,
    speed: f32,
    angle: f32,
}

/// Drives a piece of Midnight Spiral, sideways wherever it bends.
fn spiral(car: CarKind, device: Device, style: Style, seed: u64, from: f32, to: f32, trace: bool) -> Run {
    let road = Road::MidnightSpiral;
    let mut w = field(car, 0.0).with_road(road);
    w.harm = sim::Harm::Off;
    let bend_at = |s: f32| (0..4).map(|i| road.curvature(s + i as f32 * 8.0)).max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap();
    let grip = w.car.spec_in(w.weather).grip;
    (w.car.s, w.car.x) = (from - 40.0, -4.0 * bend_at(from + 20.0).signum());
    w.car.speed = (grip / 0.0172).sqrt() * style.pace;
    let mut d = Drifter::new(device, style, seed);
    let (mut bends, mut slid, mut now, mut longest) = (0.0, 0.0, 0.0, 0.0_f32);
    let (mut straight, mut speeds, mut angles) = (0.0, 0.0, 0.0);
    let mut way = bend_at(from + 20.0).signum();
    let mut over = 0.0;
    let mut end = "through";
    let mut events = Vec::new();
    for i in 0..240 * 150 {
        let bend = bend_at(w.car.s);
        let left = (0..15).map(|i| i as f32 * 8.0).take_while(|ahead| road.curvature(w.car.s + ahead) * way > 0.004).count() as f32 * 8.0;
        if w.car.s < over {
            // Already swinging over, before the old bend has ended.
        } else if left > style.leave || bend * way < -0.004 {
            way = if bend.abs() > 0.004 { bend.signum() } else { way };
        } else if let Some(next) = (4..16).map(|i| road.curvature(w.car.s + i as f32 * 8.0)).find(|b| b * way < -0.004) {
            // Out of one, and into the next.
            way = next.signum();
            over = w.car.s + left + 30.0;
        }
        let bend = if bend * way > 0.004 { bend } else { 0.004 * way };
        let input = d.drive(&w, bend);
        let s = w.car.s;
        w.step(input, &mut events);
        let gone = w.car.s - s;
        if trace && i % 24 == 0 {
            println!(
                "{:5.1}s s {:6.1} x {:5.1} v {:4.1} drift {:6.1} spin {:5.2} spun {:5.1} steered {:5.1} steer {:5.2} gas {:4.2} hb {} gear {} spin {:4.2} front {:4.2}",
                i as f32 * DT, w.car.s, w.car.x, w.car.speed, w.car.drift.to_degrees(), w.car.spin, w.car.spun, w.car.steered.to_degrees(),
                input.steer, input.throttle, u8::from(input.handbrake), w.car.gear, w.car.wheelspin, w.car.grip_used
            );
        }
        if w.car.s > to {
            break;
        }
        if w.car.s > from && road.curvature(w.car.s).abs() > 0.004 {
            bends += gone;
            let sideways = w.car.drift * road.curvature(w.car.s).signum() > 0.17;
            if sideways {
                slid += gone;
                now += gone;
                straight = 0.0;
                speeds += w.car.speed * gone;
                angles += w.car.drift.abs() * gone;
            } else {
                straight += DT;
                if straight > 0.5 {
                    now = 0.0;
                }
            }
            longest = longest.max(now);
        }
        if w.car.drift.abs() > 1.6 || w.car.speed < 4.0 {
            end = "spun";
            break;
        }
        if events.iter().any(|e| matches!(e, Event::Bump(_) | Event::Scrape | Event::Crash)) {
            end = "wall";
            break;
        }
    }
    // What was never reached counts as not held.
    let mut left = 0.0;
    let mut s = w.car.s.max(from);
    while s < to {
        left += f32::from(road.curvature(s).abs() > 0.004);
        s += 1.0;
    }
    let all = (bends + left).max(1.0);
    Run { share: slid / all, longest: longest / all, end, speed: speeds / slid.max(1.0), angle: (angles / slid.max(1.0)).to_degrees() }
}

/// From a drift on the spiral, does one thing for up to four seconds. Says how it ends.
fn then(car: CarKind, style: Style, what: impl Fn(Input) -> Input) -> String {
    let road = Road::MidnightSpiral;
    let mut w = field(car, (car.spec().grip / 0.0172).sqrt() * style.pace).with_road(road);
    w.harm = sim::Harm::Off;
    (w.car.s, w.car.x) = (660.0, 4.0);
    let mut d = Drifter::new(Device::Wheel, style, 20);
    let mut kept: Option<(Input, f32)> = None;
    let mut events = Vec::new();
    while w.car.s < 1400.0 && w.car.speed > 3.0 {
        let bend = road.curvature(w.car.s + 12.0).min(-0.004);
        let mut input = d.drive(&w, bend);
        if w.car.drift < -0.25 && w.car.s > 800.0 && w.car.x.abs() < 6.0 && kept.is_none() {
            kept = Some((input, 0.0));
            events.clear();
        }
        if let Some((then, t)) = &mut kept {
            input = what(*then);
            *t += DT;
            if w.car.drift.abs() > 1.4 {
                return format!("spun {t:3.1}s");
            }
            if events.iter().any(|e| matches!(e, Event::Bump(_) | Event::Scrape | Event::Crash)) {
                return format!("wall {t:3.1}s");
            }
            if w.car.drift.abs() < 0.08 {
                return format!("grip {t:3.1}s");
            }
            if *t > 4.0 {
                return format!("{:3.0}° on", w.car.drift.abs().to_degrees());
            }
        }
        w.step(input, &mut events);
    }
    if kept.is_some() { "stops".into() } else { "-".into() }
}

/// Knocked round at speed: the hardest knock, in rad/s, that a person on this device catches.
fn catch(car: CarKind, device: Device) -> f32 {
    let mut most = 0.0;
    for knock in 1..=16 {
        let knock = knock as f32 * 0.25;
        let caught = (0..4).all(|seed| {
            let mut w = field(car, 40.0);
            let style = Style { angle: 0.0, steer: 0.9, calm: 0.2, ..styles()[0] };
            let mut hands = Hands::new(device, seed + 1);
            let mut seen: Vec<Seen> = Vec::new();
            let mut cars: Vec<Car> = Vec::new();
            for i in 0..720 {
                if i == 60 {
                    w.car.spin += knock;
                }
                let car = &w.car;
                cars.push(w.car);
                seen.push(Seen { drift: car.drift, ..Seen::default() });
                let old = seen[seen.len().saturating_sub(LATE)];
                let older = seen[seen.len().saturating_sub(LATE + 24)];
                let rate = (old.drift - older.drift) / 0.1;
                let front = (-(old.drift + rate * 0.12) * style.steer * 0.35 - rate * style.calm * 0.35).clamp(-0.25, 0.25);
                let then = cars[cars.len().saturating_sub(LATE)];
                let input = hands.turn(&then, self::device(device), then.natural() * 0.9 + front);
                let gas = hands.press(0.3);
                w.step(Input { throttle: gas, ..input }, &mut Vec::new());
                (w.car.x, w.car.s) = (0.0, 500.0);
            }
            w.car.drift.abs() < 0.12 && w.car.speed > 15.0 && w.car.velocity_s() > 0.0
        });
        if !caught {
            break;
        }
        most = knock;
    }
    most
}

/// Seconds, and metres across the road, to turn round from this speed.
fn turn_round(car: CarKind, speed: f32, handbrake: bool, help: bool) -> (f32, f32) {
    let mut w = field(car, speed);
    let (mut low, mut high) = (0.0_f32, 0.0_f32);
    let (mut x, mut t) = (0.0, 0.0);
    let i = if help { device(Device::Keys) } else { device(Device::Wheel) };
    while t < 14.0 {
        let round = wrap(w.car.heading()).abs();
        if round > 2.8 {
            break;
        }
        let input = if handbrake {
            Input { steer: 1.0, handbrake: true, ..i }
        } else {
            Input { steer: 1.0, throttle: if w.car.speed < 9.0 { 0.5 } else { 0.0 }, brake: f32::from(w.car.speed > 11.0) * 0.7, ..i }
        };
        w.step(input, &mut Vec::new());
        x += w.car.x;
        (w.car.x, w.car.s) = (0.0, 500.0);
        (low, high) = (low.min(x), high.max(x));
        t += DT;
    }
    (t, high - low)
}

/// Seconds from a standstill to a speed, floored, and how far off straight it got.
fn launch(car: CarKind, to: f32) -> f32 {
    let mut w = field(car, 0.0);
    let mut t = 0.0;
    while w.car.speed < to && t < 30.0 {
        w.step(Input { throttle: 1.0, ..device(Device::Keys) }, &mut Vec::new());
        (w.car.x, w.car.s) = (aside(), 500.0);
        t += DT;
    }
    t
}

fn practice(car: CarKind, device: Device, from: f32, to: f32) -> (Style, Vec<Run>) {
    let worth = |style: &Style, seeds: std::ops::Range<u64>| {
        let n = (seeds.end - seeds.start) as f32;
        let one = |s| {
            let r = spiral(car, device, *style, s, from, to, false);
            // On the spiral it is one long slide that counts, on the whole course all of them.
            if to > 1500.0 { r.share } else { r.longest + r.share * 0.3 }
        };
        seeds.map(one).sum::<f32>() / n
    };
    let by = |a: &(f32, Style), b: &(f32, Style)| b.0.total_cmp(&a.0);
    let mut good: Vec<(f32, Style)> = styles().iter().map(|s| (worth(s, 1..3), *s)).collect();
    good.sort_by(by);
    good.truncate(16);
    // Then small changes to what went best, for as long as an evening lasts.
    let mut dice = Dice(7);
    for round in 0..11 {
        let share = 0.35 / (1.0 + round as f32 * 0.4);
        let mut tried: Vec<(f32, Style)> = good.iter().map(|g| (worth(&g.1, 1..5), g.1)).collect();
        for (_, style) in &good {
            for _ in 0..5 {
                let mut new = *style;
                for (v, low, high) in new.parts() {
                    *v = (*v + (high - low) * share * dice.spread()).clamp(low, high);
                }
                tried.push((worth(&new, 1..5), new));
            }
        }
        tried.sort_by(by);
        tried.truncate(16);
        good = tried;
    }
    let best = good.iter().map(|(_, s)| (worth(s, 5..15), *s)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
    // And then it counts.
    (best, (20..32).map(|s| spiral(car, device, best, s, from, to, false)).collect())
}

fn basics(car: CarKind) -> String {
    let (under30, most30, slide30) = circle(car, 60.0 * MPH);
    let (under, most, _) = circle(car, 100.0 * MPH);
    let (under150, most150, _) = circle(car, 140.0 * MPH);
    let (quick, over) = jerk(car, 100.0 * MPH);
    let lane = |v: f32| {
        let (t, worst, lost) = follow(car, v * MPH, 5.0, |s| if s > 40.0 { 3.7 } else { 0.0 });
        let _ = worst;
        if lost { "lost".into() } else { format!("{:.1}", t - 40.0 / (v * MPH)) }
    };
    let slalom = (8..30)
        .map(|v| v as f32 * 5.0)
        .take_while(|v| {
            let (_, worst, lost) = follow(car, v * MPH, 8.0, |s| 2.5 * (s / 100.0 * std::f32::consts::TAU).sin() * (s / 100.0).min(1.0));
            !lost && worst < 1.3
        })
        .last()
        .unwrap_or(0.0);
    let (straight, _) = stop(car, 100.0 * MPH, 0.0);
    let (_, turning) = stop(car, 70.0 * MPH, angle_for(car, 70.0 * MPH, 0.7));
    let limit = most30.min(most) * 0.75;
    let (lift, lift_slide) = change(car, 70.0 * MPH, limit, 0.0, 0.0);
    let (trail, trail_slide) = change(car, 70.0 * MPH, limit, 0.0, 0.3);
    let (power, power_slide) = change(car, 35.0 * MPH, limit * 0.85, 1.0, 0.0);
    
    format!(
        "{:<15}|{under30:5.1}{under:5.1}{under150:5.1} |{most30:5.2}{most:5.2}{most150:5.2} {slide30:4.0} |{quick:5.2} {over:4.0} |{:>5}{:>5} {slalom:4.0} |{straight:4.0} {turning:4.0} |{lift:4.0} {lift_slide:3.0} |{trail:4.0} {trail_slide:3.0} |{power:4.0} {power_slide:4.0} |{:4.1}{:5.1}",
        car.spec().name, lane(100.0), lane(150.0), launch(car, 60.0 * MPH), launch(car, 120.0 * MPH)
    )
}

fn drifts(car: CarKind, only: Option<Device>) -> String {
    let mut text = format!("{:<15}", car.spec().name);
    let mut best = None;
    let done: Vec<_> = std::thread::scope(|scope| {
        let each = |d| scope.spawn(move || (d, practice(car, d, 700.0, 1440.0), practice(car, d, 1530.0, 2595.0).1));
        let threads: Vec<_> = DEVICES.into_iter().filter(|d| only.is_none_or(|o| o == *d)).map(each).collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for (d, (style, runs), course) in done {
        let mean = |f: fn(&Run) -> f32| runs.iter().map(f).sum::<f32>() / runs.len() as f32 * 100.0;
        let ends = |e: &str| runs.iter().filter(|r| r.end == e).count();
        text += &format!(
            "| {:3.0}% {:2.0}m/s {:2.0}° {:2}/{:<2}",
            mean(|r| r.longest), mean(|r| r.speed) / 100.0, mean(|r| r.angle) / 100.0, ends("through"), runs.len()
        );
        text += &format!(" link {:3.0}% ", course.iter().map(|r| r.share).sum::<f32>() / course.len() as f32 * 100.0);
        text += &format!("c{:4.2} ", catch(car, d));
        if d == Device::Wheel {
            best = Some(style);
        }
    }
    if let Some(style) = best {
        let floored = then(car, style, |i| Input { throttle: 1.0, ..i });
        let hands_off = then(car, style, |i| Input { throttle: 1.0, steer: 0.0, ..i });
        let away = then(car, style, |i| Input { throttle: 0.0, steer: 0.0, ..i });
        let lifted = then(car, style, |i| Input { throttle: 0.0, ..i });
        text += &format!("| floored {floored:9}, hands off {hands_off:9}, all let go {away:9}, lifted {lifted:9}");
    }
    let round = [(false, true, 12.0), (true, true, 20.0), (false, false, 12.0), (true, false, 20.0), (true, false, 32.0)];
    for (handbrake, help, speed) in round {
        let (t, wide) = turn_round(car, speed, handbrake, help);
        text += &format!(" |{t:4.1}s{wide:3.0}m");
    }
    text
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).map(|w| w.to_lowercase()).collect();
    let word = |w: &str| words.iter().any(|x| x == w);
    if word("tires") || word("slides") {
        return tires(&[CarKind::Coupe, CarKind::Muscle, CarKind::Pickup, CarKind::Bus], word("slides"));
    }
    ON.store(std::env::var("TIRES").ok().and_then(|t| t.parse().ok()).unwrap_or(0), Ordering::Relaxed);
    let only: String = words.iter().find(|w| !["drift", "basics", "trace", "link", "wheel", "pad", "keys"].contains(&w.as_str())).cloned().unwrap_or_default();
    let cars: Vec<CarKind> = CarKind::EVERY.into_iter().filter(|c| c.spec().name.to_lowercase().contains(&only)).collect();
    let device = [("wheel", Device::Wheel), ("pad", Device::Pad), ("keys", Device::Keys)].into_iter().find(|d| word(d.0)).map(|d| d.1);
    if word("trace") {
        let d = device.unwrap_or(Device::Wheel);
        let (from, to) = if word("link") { (1530.0, 2595.0) } else { (700.0, 1440.0) };
        let (style, runs) = practice(cars[0], d, from, to);
        println!("{style:?}");
        for (i, r) in runs.iter().enumerate() {
            println!("{i}: {:.0}% all {:.0}% {} {:.0} m/s {:.0}°", r.longest * 100.0, r.share * 100.0, r.end, r.speed, r.angle);
        }
        spiral(cars[0], d, style, 20, from, to, true);
        return;
    }
    let table = |f: &(dyn Fn(CarKind) -> String + Sync)| {
        let next = AtomicUsize::new(0);
        let mut lines: Vec<(usize, String)> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..if word("drift") { 4 } else { 10 })
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        while let Some(car) = cars.get(next.fetch_add(1, Ordering::Relaxed)) {
                            mine.push((*car as usize, f(*car)));
                        }
                        mine
                    })
                })
                .collect();
            threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        lines.sort();
        lines.iter().for_each(|l| println!("{}", l.1));
    };
    if !word("drift") {
        println!("               | understeer °/g | most g at mph       | jerk 100    | lane change s   | braking   | lift in  | brake in | power out | to mph");
        println!("               |   60  100  140 |  60  100  140 slide | s90  over%  |  100  150 slalm | m   turn° | %tighter°| %tighter°| %tighter° |  60  120");
        table(&basics);
    }
    if !word("basics") {
        println!("\nDrift. For wheel, gamepad, keyboard: longest slide on the spiral, speed, angle, got through;\nshare slid of the next five bends, left and right; hardest knock caught (rad/s). Then turning round: keys, keys+handbrake, wheel, wheel+handbrake, same from 70 mph");
        table(&|c| drifts(c, device));
    }
}

// ----------------------------------------------------------------------------- Tires

/// Most g in a circle, metres to a halt, seconds to a speed, and the most miles an hour with full gas. On gravel all of it
/// slower, as that brakes by itself from 40 mph on.
fn worth(car: CarKind) -> String {
    let [round, from, to] = if aside() > 0.0 { [30.0, 35.0, 35.0] } else { [60.0, 60.0, 60.0] };
    let mut w = field(car, 25.0);
    for _ in 0..240 * 40 {
        w.step(Input { throttle: 1.0, ..device(Device::Keys) }, &mut Vec::new());
        (w.car.x, w.car.s) = (aside(), 500.0);
        (w.car.yaw, w.car.drift) = (0.0, 0.0);
    }
    format!("{:5.2} g {:5.1} m {:5.1} s {:4.0} mph", circle(car, round * MPH).1, stop(car, from * MPH, 0.0).0, launch(car, to * MPH), w.car.speed / MPH)
}

/// Somebody who has not practiced goes sideways on an endless skidpad, in a bend of 60 m. Gives the longest slide in
/// eight seconds, how far sideways it was in degrees, and whether the car went round.
fn skid(car: CarKind, style: Style, seed: u64) -> (f32, f32, bool) {
    let mut w = field(car, 0.0);
    w.car.speed = (w.car.spec_in(w.weather).grip * 60.0).sqrt() * style.pace;
    let mut d = Drifter::new(Device::Pad, Style { place: 0.0, start: 0.0, ..style }, seed);
    let (mut now, mut turned, mut longest, mut angle) = (0.0, 0.0, 0.0, 0.0);
    for _ in 0..240 * 8 {
        let input = d.drive(&w, 1.0 / 60.0);
        w.step(input, &mut Vec::new());
        (w.car.x, w.car.s, w.car.yaw) = (0.0, 500.0, 0.0);
        if w.car.drift > 0.17 && w.car.speed > 8.0 {
            now += DT;
            turned += w.car.drift.to_degrees() * DT;
        } else {
            (now, turned) = (0.0, 0.0);
        }
        if now > longest {
            (longest, angle) = (now, turned / now);
        }
        if w.car.drift.abs() > 1.4 {
            return (longest, angle, true);
        }
    }
    (longest, angle, false)
}

/// Every kind of tires on dry, wet and loose ground, or how well a person with a gamepad holds a slide on them.
fn tires(cars: &[CarKind], slides: bool) {
    let only = std::env::var("TIRES").ok().and_then(|t| t.parse::<u8>().ok());
    for kind in Tires::ALL.into_iter().filter(|t| only.is_none_or(|o| o == t.index())) {
        ON.store(kind.index(), Ordering::Relaxed);
        for (what, wet, loose) in [("dry", 0, 0), ("wet", 1, 0), ("gravel", 0, 1)].into_iter().take(if slides { 2 } else { 3 }) {
            WET.store(wet, Ordering::Relaxed);
            LOOSE.store(loose, Ordering::Relaxed);
            let one = |car: CarKind| {
                if !slides {
                    return worth(car);
                }
                let tries: Vec<(f32, f32, bool)> = styles().iter().enumerate().map(|(i, s)| skid(car, *s, i as u64)).collect();
                let share = |f: &dyn Fn(&(f32, f32, bool)) -> bool| tries.iter().filter(|t| f(t)).count() as f32 / tries.len() as f32 * 100.0;
                let mut held: Vec<(f32, f32)> = tries.iter().map(|t| (t.0, t.1)).collect();
                held.sort_by(|a, b| b.0.total_cmp(&a.0));
                let best = &held[..held.len() / 4];
                format!(
                    "a slide lasts {:3.1} s, {:3.0}% of them 5 s or more, {:3.0}% end in a spin; the best quarter {:2.0} degrees; full gas out of a corner {:2.0} degrees",
                    held.iter().map(|h| h.0).sum::<f32>() / held.len() as f32,
                    share(&|t| t.0 >= 5.0),
                    share(&|t| t.2),
                    best.iter().map(|h| h.1).sum::<f32>() / best.len() as f32,
                    change(car, 35.0 * MPH, 0.55, 1.0, 0.0).1,
                )
            };
            let all: Vec<String> = std::thread::scope(|scope| {
                let threads: Vec<_> = cars.iter().map(|car| scope.spawn(|| one(*car))).collect();
                threads.into_iter().map(|t| t.join().unwrap()).collect()
            });
            for (car, text) in cars.iter().zip(all) {
                println!("{:<9}{what:<7}{:<15} {text}", kind.name(), car.spec().name);
            }
        }
    }
}
