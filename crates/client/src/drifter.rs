//! A driver for films, who slides round the lot of the mall for as long as somebody looks: see `slides=` in `postcards.rs`.
//! They keep to a line, hold the car at an angle with the gas, and swing it over where the line bends the other way.
//! `cargo run --release -p sim --example drifter` finds the numbers in `Hands`.

use sim::{Car, Input, Weather};

/// Meters between two points of a line.
const STEP: f32 = 0.25;

/// A closed line: across, along and how much it bends there, to the right above zero.
pub struct Line(Vec<[f32; 3]>);

/// How somebody drives.
#[derive(Clone, Copy, Debug)]
pub struct Hands {
    /// How far the car is turned into the bend, and how fast it goes.
    pub angle: f32,
    pub speed: f32,
    /// How hard it is steered to that angle, to the turning it takes, and back to the line and its direction.
    pub hold: f32,
    pub calm: f32,
    pub back: f32,
    pub along: f32,
    /// Gas: how much of it always, for each m/s too slow, and for each radian too little angle.
    pub gas: f32,
    pub push: f32,
    pub kick: f32,
    /// How many seconds ahead they look.
    pub ahead: f32,
}

impl Hands {
    /// What `drifter` found for the Dogleg.
    pub const LAMPS: Self = Self { angle: 0.822, speed: 12.97, hold: 1.628, calm: 0.481, back: 0.02, along: 1.87, gas: 0.588, push: 0.085, kick: 0.229, ahead: 0.199 };
    pub const RING: Self = Self { angle: 0.735, speed: 12.32, hold: 1.23, calm: 0.453, back: 0.068, along: 2.829, gas: 0.215, push: 0.247, kick: 2.294, ahead: 0.107 };
}

impl Line {
    /// Round the two lamps in the middle of the lot, one to the right and one to the left.
    pub fn lamps(r: f32) -> Self {
        let turn = (r / 19.0).acos();
        let half = std::f32::consts::PI - turn;
        let mut line = Self(Vec::new());
        for side in [1.0f32, -1.0] {
            let sweep = std::f32::consts::TAU - 2.0 * (std::f32::consts::PI - half);
            let steps = (sweep * r / STEP) as usize;
            for i in 0..steps {
                let at = side * (-half + sweep * i as f32 / steps as f32);
                line.0.push([-19.0 * side - side * r * at.cos(), -176.0 + side * r * at.sin(), side / r]);
            }
            // And straight over to the other one.
            let (from, over) = (line.0[line.0.len() - 1], side * half);
            let long = 2.0 * (19.0f32.powi(2) - r * r).sqrt();
            let n = (long / STEP) as usize;
            line.0.extend((1..n).map(|i| [from[0] + over.sin() * i as f32 * STEP, from[1] + over.cos() * i as f32 * STEP, 0.0]));
        }
        line
    }

    /// Round and round on the painted ring in front of the stage.
    pub fn ring(r: f32) -> Self {
        let steps = (std::f32::consts::TAU * r / STEP) as usize;
        let at = |i: usize| i as f32 * std::f32::consts::TAU / steps as f32;
        Self((0..steps).map(|i| [-r * at(i).cos(), -141.0 + r * at(i).sin(), 1.0 / r]).collect())
    }

    fn at(&self, i: usize) -> [f32; 3] {
        self.0[i % self.0.len()]
    }

    /// Which way it goes there.
    pub fn way(&self, i: usize) -> f32 {
        let (a, b) = (self.at(i), self.at(i + 1));
        (b[0] - a[0]).atan2(b[1] - a[1])
    }

    /// Where it is, and which way it goes, to start from.
    pub fn start(&self, i: usize) -> [f32; 3] {
        let p = self.at(i);
        [p[0], p[1], self.way(i)]
    }

    /// The nearest point a little further on than the last one, and how far off to the right of it the car is.
    pub fn find(&self, car: &Car, last: usize) -> (usize, f32) {
        let far = |i: usize| (self.at(i)[0] - car.x).hypot(self.at(i)[1] - car.s);
        let i = (last..last + 24).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(last);
        let (p, way) = (self.at(i), self.way(i));
        (i % self.0.len(), (car.x - p[0]) * way.cos() - (car.s - p[1]) * way.sin())
    }

    /// How much it bends around there, over some meters.
    fn bends(&self, i: usize, meters: f32) -> f32 {
        let n = (meters / STEP) as usize + 1;
        (i..i + n).map(|i| self.at(i)[2]).sum::<f32>() / n as f32
    }
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// What they do now, and where on the line they are.
pub fn drive(line: &Line, hands: &Hands, car: &Car, last: usize) -> (Input, usize) {
    let (i, off) = line.find(car, last);
    let v = car.speed.max(4.0);
    let ahead = i + (v * hands.ahead / STEP) as usize;
    let bend = line.bends(ahead, 6.0);
    let side = (bend * 14.0).clamp(-1.0, 1.0);
    let want = hands.angle * side;
    let strays = wrap(car.yaw - line.way(i));
    let rate = v * line.bends(i, 3.0) - hands.back * off - hands.along * strays;
    let mut input = Input { raw_steering: true, help: sim::Help::Sim, ..Input::default() };
    let wheel = car.natural() + hands.hold * wrap(want - car.drift) + hands.calm * (rate - car.spin);
    input.steer = car.steer_to(wheel, &input, Weather::Clear);
    let lacks = want.abs() - car.drift * side.signum();
    input.throttle = (hands.gas + hands.push * (hands.speed - v) + hands.kick * lacks).clamp(0.0, 1.0);
    // A tug at the handbrake where it doesn't come round by itself.
    input.handbrake = lacks > 0.75 * hands.angle && side.abs() > 0.8 && v > 9.0;
    (input, i)
}
