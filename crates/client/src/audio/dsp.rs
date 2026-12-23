//! Small building blocks for the synths. Nothing here allocates while running.

use std::f32::consts::{PI, TAU};

/// Synths update their slow controls once per block of this many frames.
pub const BLOCK: usize = 32;

/// Keeps idle filters away from denormal numbers, which are very slow.
const TINY: f32 = 1e-20;

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 0 below `a`, 1 above `b`, smooth in between.
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Replaces NaN and infinity, so bad game state can never poison a filter.
pub fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

/// Gains for a pan position from -1 (left) to 1 (right), at constant power.
pub fn pan(position: f32) -> [f32; 2] {
    let angle = (position.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    [angle.cos(), angle.sin()]
}

#[derive(Clone)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9) | 1)
    }

    /// White noise, -1..1.
    pub fn tick(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        lerp(a, b, self.tick() * 0.5 + 0.5)
    }
}

/// Glides to a target, so no control change is ever a step.
#[derive(Clone)]
pub struct Smooth {
    pub value: f32,
    rate: f32,
}

impl Smooth {
    /// `seconds` is the time constant, `ticks` how often it runs per second.
    pub fn new(value: f32, seconds: f32, ticks: f32) -> Self {
        Self { value, rate: 1.0 - (-1.0 / (seconds * ticks)).exp() }
    }

    pub fn tick(&mut self, target: f32) -> f32 {
        self.value += (target - self.value) * self.rate + TINY;
        self.value
    }
}

/// Moves in a straight line over one block, for controls computed per block.
#[derive(Clone, Default)]
pub struct Ramp {
    value: f32,
    step: f32,
}

impl Ramp {
    pub fn aim(&mut self, target: f32) {
        self.step = (target - self.value) / BLOCK as f32;
    }

    pub fn tick(&mut self) -> f32 {
        self.value += self.step;
        self.value
    }

    pub fn now(&self) -> f32 {
        self.value
    }
}

/// State-variable filter that stays stable while its frequency moves.
/// Topology from Andrew Simper's "Linear Trapezoidal Integrated SVF".
#[derive(Clone, Default)]
pub struct Svf {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    ic1: f32,
    ic2: f32,
}

pub struct Bands {
    pub low: f32,
    /// Peaks at 1 whatever the resonance.
    pub band: f32,
}

impl Svf {
    pub fn new(freq: f32, q: f32, rate: f32) -> Self {
        let mut filter = Self::default();
        filter.set(freq, q, rate);
        filter
    }

    pub fn set(&mut self, freq: f32, q: f32, rate: f32) {
        let g = (PI * freq.clamp(5.0, rate * 0.45) / rate).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    pub fn tick(&mut self, input: f32) -> Bands {
        let input = input + TINY;
        let v3 = input - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        Bands { low: v2, band: v1 * self.k }
    }
}

/// A sine whose frequency can change at any time without a jump.
#[derive(Clone, Default)]
pub struct Sine(f32);

impl Sine {
    pub fn tick(&mut self, freq: f32, rate: f32) -> f32 {
        let value = (self.0 * TAU).sin();
        self.0 += freq / rate;
        self.0 -= self.0.floor();
        value
    }
}

/// Echo with a softened reflection, for pipes and other hollow bodies.
#[derive(Clone)]
pub struct Comb {
    line: Vec<f32>,
    /// How much of the line is in use.
    length: usize,
    at: usize,
    feedback: f32,
    soft: Smooth,
}

impl Comb {
    /// `seconds` is the longest echo it will ever need.
    pub fn new(seconds: f32, feedback: f32, cutoff: f32, rate: f32) -> Self {
        let length = ((seconds * rate) as usize).max(1);
        Self {
            line: vec![0.0; length],
            length,
            at: 0,
            feedback,
            soft: Smooth::new(0.0, 1.0 / (TAU * cutoff), rate),
        }
    }

    /// Also empties the line, so only call this in silence.
    pub fn set_length(&mut self, seconds: f32, rate: f32) {
        self.length = ((seconds * rate) as usize).clamp(1, self.line.len());
        self.at = 0;
        self.line.fill(0.0);
    }

    pub fn tick(&mut self, input: f32) -> f32 {
        let echo = self.soft.tick(self.line[self.at]);
        let out = input + echo * self.feedback;
        self.line[self.at] = out;
        self.at = (self.at + 1) % self.length;
        out
    }
}

/// Removes everything below hearing, including any constant offset.
#[derive(Clone)]
pub struct DcBlock {
    r: f32,
    x: f32,
    y: f32,
}

impl DcBlock {
    pub fn new(cutoff: f32, rate: f32) -> Self {
        Self { r: (-TAU * cutoff / rate).exp(), x: 0.0, y: 0.0 }
    }

    pub fn tick(&mut self, x: f32) -> f32 {
        self.y = x - self.x + self.r * self.y + TINY;
        self.x = x;
        self.y
    }
}

/// Looks a couple of milliseconds ahead and turns loud moments down smoothly.
/// The output cannot pass `CEILING`, however much is stacked up.
pub struct Limiter {
    delay: Vec<[f32; 2]>,
    /// Gain each recent frame needs, and the lowest of them, kept as a queue.
    lows: Vec<(u64, f32)>,
    head: usize,
    count: usize,
    /// Moving average of the lowest gain, which rounds off every change.
    recent: Vec<f32>,
    sum: f64,
    frame: u64,
    held: f32,
    release: f32,
}

pub const CEILING: f32 = 0.96;
/// Quieter than this passes through untouched.
const KNEE: f32 = 0.6;

impl Limiter {
    pub fn new(rate: f32) -> Self {
        let n = (rate * 0.002) as usize;
        Self {
            delay: vec![[0.0; 2]; n],
            lows: vec![(0, 1.0); n + 2],
            head: 0,
            count: 0,
            recent: vec![1.0; n],
            sum: n as f64,
            frame: 0,
            held: 1.0,
            release: 1.0 - (-1.0 / (0.12 * rate)).exp(),
        }
    }

    pub fn tick(&mut self, input: [f32; 2]) -> [f32; 2] {
        let input = input.map(finite);
        let peak = input[0].abs().max(input[1].abs());
        let wanted = if peak > KNEE {
            let room = CEILING - KNEE;
            (KNEE + room * ((peak - KNEE) / room).tanh()) / peak
        } else {
            1.0
        };
        self.held = wanted.min(self.held + (1.0 - self.held) * self.release);

        let n = self.delay.len();
        let size = self.lows.len();
        while self.count > 0 {
            let last = (self.head + self.count - 1) % size;
            if self.lows[last].1 < self.held {
                break;
            }
            self.count -= 1;
        }
        self.lows[(self.head + self.count) % size] = (self.frame, self.held);
        self.count += 1;
        if self.lows[self.head].0 + (n as u64) < self.frame {
            self.head = (self.head + 1) % size;
            self.count -= 1;
        }
        let lowest = self.lows[self.head].1;

        let at = (self.frame % n as u64) as usize;
        self.sum += (lowest - self.recent[at]) as f64;
        self.recent[at] = lowest;
        let gain = (self.sum / n as f64) as f32;
        let out = std::mem::replace(&mut self.delay[at], input);
        self.frame += 1;
        out.map(|x| (x * gain).clamp(-CEILING, CEILING))
    }
}
