//! One-shot sounds. Each is a handful of layers described as plain data, built
//! on the game's side and played by a fixed pool of voices.

use std::f32::consts::{PI, TAU};

use super::dsp::{BLOCK, Noise, Svf, lerp, pan};

const LAYERS: usize = 8;
const VOICES: usize = 64;
/// Unimportant sounds leave this many voices free for the big ones.
const RESERVED: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Wave {
    Sine,
    /// A sine with some gentle grit on top.
    Warm,
    Noise,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Layer {
    wave: Wave,
    amp: f32,
    /// Slides from the first frequency to the second in about `slide` seconds.
    from: f32,
    to: f32,
    slide: f32,
    delay: f32,
    attack: f32,
    decay: f32,
    /// Filter sharpness, for noise.
    q: f32,
}

pub(super) fn tone(amp: f32, freq: f32, decay: f32) -> Layer {
    Layer {
        wave: Wave::Sine,
        amp,
        from: freq,
        to: freq,
        slide: 0.05,
        delay: 0.0,
        attack: 0.002,
        decay,
        q: 1.0,
    }
}

pub(super) fn warm(amp: f32, freq: f32, decay: f32) -> Layer {
    Layer { wave: Wave::Warm, ..tone(amp, freq, decay) }
}

pub(super) fn noise(amp: f32, freq: f32, q: f32, decay: f32) -> Layer {
    Layer { wave: Wave::Noise, attack: 0.0008, q, ..tone(amp, freq, decay) }
}

impl Layer {
    pub(super) fn slide(self, to: f32, seconds: f32) -> Self {
        Self { to, slide: seconds, ..self }
    }

    pub(super) fn at(self, delay: f32) -> Self {
        Self { delay, ..self }
    }

    pub(super) fn attack(self, attack: f32) -> Self {
        Self { attack, ..self }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    layers: [Option<Layer>; LAYERS],
    gain: f32,
    pitch: f32,
    pan: f32,
    /// How far to turn everything else down for a moment, 0..1.
    pub duck: f32,
    important: bool,
    /// Interface sounds play even while the game is paused.
    pub ui: bool,
}

impl Shot {
    pub(super) fn new<const N: usize>(layers: [Layer; N]) -> Self {
        const { assert!(N <= LAYERS) };
        Self {
            layers: std::array::from_fn(|i| layers.get(i).copied()),
            gain: 1.0,
            pitch: 1.0,
            pan: 0.0,
            duck: 0.0,
            important: false,
            ui: false,
        }
    }

    /// Lower and longer for a heavy car, tighter for a light one.
    fn weighted(mut self, heft: f32) -> Self {
        self.pitch *= lerp(1.14, 0.74, heft);
        for layer in self.layers.iter_mut().flatten() {
            layer.decay *= lerp(0.88, 1.32, heft);
        }
        self
    }

    pub(super) fn important(self, duck: f32) -> Self {
        Self { important: true, duck, ..self }
    }

    fn ui(self) -> Self {
        Self { ui: true, important: true, ..self }
    }

    /// A little different every time.
    pub fn vary(self, rng: &mut Noise, pitch: f32) -> Self {
        Self {
            pitch: self.pitch * (1.0 + rng.tick() * pitch),
            gain: self.gain * (1.0 + rng.tick() * 0.07),
            ..self
        }
    }

    pub fn placed(self, pan: f32, gain: f32) -> Self {
        Self { pan, gain: self.gain * gain, ..self }
    }

    /// It happens to somebody else, so nothing makes room for it.
    pub fn aside(self) -> Self {
        Self { duck: 0.0, ..self }
    }

    /// All of it so many seconds later.
    pub fn later(mut self, seconds: f32) -> Self {
        for layer in self.layers.iter_mut().flatten() {
            layer.delay += seconds;
        }
        self
    }
}

// ---------------------------------------------------------------- Sounds

/// Notes of a major pentatonic scale, which never clash with each other.
pub(super) fn scale(root: f32, step: u32) -> f32 {
    const STEPS: [f32; 5] = [0.0, 2.0, 4.0, 7.0, 9.0];
    let semitones = STEPS[step as usize % 5] + 12.0 * (step / 5) as f32;
    root * 2f32.powf(semitones / 12.0)
}

/// A key of the giant piano: a note of the tune, a low one and two of the chord, in semitones. The music makes
/// room for it, as the two are hardly ever in the same key.
pub fn keys(tune: Option<i32>, low: Option<i32>, chord: Option<[i32; 2]>, last: bool, wait: f32) -> Shot {
    let long = if last { 3.0 } else { 1.0 };
    let note = |amp: f32, step: i32, decay: f32| warm(amp, 523.25 * 2f32.powf(step as f32 / 12.0), decay * long).attack(0.003);
    // A layer that isn't needed says nothing.
    let or = |layer: Option<Layer>| layer.unwrap_or(tone(0.0, 440.0, 0.01));
    let [a, b] = chord.map_or([None; 2], |c| c.map(Some));
    let shot = Shot::new([
        or(tune.map(|n| note(0.26, n, 0.26))),
        or(tune.map(|n| tone(0.10, 1046.5 * 2f32.powf(n as f32 / 12.0), 0.12 * long).attack(0.002))),
        // The hammer.
        or(tune.map(|_| noise(0.05, 2600.0, 0.9, 0.006))),
        or(low.map(|n| note(0.22, n, 0.24))),
        or(a.map(|n| note(0.075, n, 0.10))),
        or(b.map(|n| note(0.075, n, 0.10))),
    ]);
    shot.important(0.6).later(wait)
}

/// `speed` is the car's, in m/s. Faster is louder, deeper and longer, and so is
/// a heavier car. `heft` goes from 0 to 1.
pub fn ball_hit(speed: f32, heft: f32) -> Shot {
    let p = (speed / 80.0).clamp(0.0, 1.15);
    let deep = p.powf(0.7);
    let shot = Shot::new([
        // The part felt more than heard.
        tone(lerp(0.10, 1.0, p), lerp(170.0, 105.0, deep), lerp(0.05, 0.24, p))
            .slide(lerp(92.0, 40.0, deep), lerp(0.02, 0.05, p)),
        // The skin of a big, tight rubber ball.
        warm(lerp(0.12, 0.62, p), lerp(420.0, 265.0, deep), lerp(0.04, 0.085, p))
            .slide(lerp(190.0, 88.0, deep), 0.028),
        tone(lerp(0.07, 0.20, p), lerp(700.0, 440.0, deep), 0.035)
            .slide(lerp(380.0, 205.0, deep), 0.03),
        // Slap and click.
        noise(lerp(0.16, 0.85, p), lerp(1300.0, 780.0, deep), 0.7, lerp(0.014, 0.032, p)),
        noise(lerp(0.05, 0.30, p), 3200.0, 0.8, 0.0045).attack(0.0005),
        // Bodywork shudder, then air as the ball leaves.
        tone(0.16 * p * p, 58.0, 0.42).at(0.02).attack(0.02),
        noise(0.24 * p * p, 1000.0, 0.9, 0.24).slide(240.0, 0.3).at(0.03).attack(0.05),
    ]);
    // Leaves the limiter alone, so a big hit keeps its punch.
    shot.weighted(heft).important(lerp(0.1, 0.6, p)).placed(0.0, lerp(0.5, 0.72, p))
}

/// `force` is the contact speed in m/s.
pub fn ball_traffic(force: f32) -> Shot {
    let p = (force / 60.0).clamp(0.05, 1.0);
    Shot::new([
        warm(lerp(0.12, 0.5, p), 230.0, 0.06).slide(105.0, 0.03),
        // Sheet metal: overtones that do not line up.
        tone(0.13 * p, 417.0, 0.16),
        tone(0.10 * p, 683.0, 0.11),
        tone(0.06 * p, 1129.0, 0.07),
        noise(lerp(0.15, 0.6, p), 1500.0, 0.8, 0.028),
    ])
}

pub fn ball_barrier() -> Shot {
    Shot::new([
        warm(0.30, 260.0, 0.05).slide(120.0, 0.03),
        noise(0.22, 800.0, 0.8, 0.03),
        tone(0.05, 351.0, 0.14),
    ])
}

pub fn bump(strength: f32, heft: f32) -> Shot {
    let p = (strength / 25.0).clamp(0.1, 1.0);
    Shot::new([
        tone(lerp(0.2, 0.62, p), 120.0, 0.11).slide(52.0, 0.04),
        noise(lerp(0.2, 0.6, p), 520.0, 0.7, 0.05),
        noise(0.24 * p, 1900.0, 1.2, 0.045).at(0.012),
        tone(0.07 * p, 527.0, 0.09),
    ])
    .weighted(heft)
}

/// A heavy car knocks another clean off the road, closing at `speed` m/s.
/// Longer and more metallic than a bump, without the glass of a crash.
pub fn rammed(speed: f32, heft: f32) -> Shot {
    let p = (speed / 45.0).clamp(0.12, 1.0);
    Shot::new([
        tone(lerp(0.45, 1.0, p), lerp(125.0, 98.0, p), lerp(0.14, 0.32, p)).slide(36.0, 0.06),
        noise(lerp(0.4, 0.9, p), 430.0, 0.6, lerp(0.05, 0.12, p)),
        noise(lerp(0.15, 0.5, p), 1500.0, 0.9, 0.05).at(0.012),
        // The panel rings like a struck girder, then buckles.
        warm(lerp(0.10, 0.24, p), 216.0, 0.26).slide(203.0, 0.2),
        tone(lerp(0.06, 0.15, p), 487.0, 0.30),
        tone(lerp(0.03, 0.09, p), 861.0, 0.20),
        noise(lerp(0.12, 0.40, p), 620.0, 2.2, 0.16).slide(260.0, 0.2).at(0.06).attack(0.03),
        tone(lerp(0.0, 0.30, p), 47.0, 0.40).at(0.03).attack(0.02),
    ])
    .weighted(heft)
    .important(lerp(0.3, 0.6, p))
    .placed(0.0, lerp(0.55, 0.68, p))
}

/// The vehicle that was knocked away: tires let go, then it lands after
/// `airborne` seconds and rolls.
pub fn tumble(airborne: f32, size: f32) -> Shot {
    let low = lerp(1.0, 0.7, size);
    let thud = |amp, at| warm(amp, 118.0 * low, 0.10).slide(56.0 * low, 0.04).at(airborne + at);
    let crunch = |amp, at| noise(amp, 900.0 * low, 0.7, 0.07).at(airborne + at);
    Shot::new([
        noise(0.20, 1250.0 * low, 4.0, 0.16).slide(860.0 * low, 0.2).attack(0.03),
        thud(0.50, 0.0),
        crunch(0.42, 0.0),
        thud(0.32, 0.31),
        crunch(0.28, 0.32),
        crunch(0.16, 0.53),
        tone(0.06, 611.0 * low, 0.18).at(airborne + 0.01),
        noise(0.20, 480.0, 0.8, 0.34).at(airborne + 0.05).attack(0.08),
    ])
}

pub fn crash() -> Shot {
    Shot::new([
        tone(0.95, 96.0, 0.34).slide(33.0, 0.09),
        noise(0.95, 420.0, 0.5, 0.17),
        noise(0.60, 1700.0, 0.7, 0.12).at(0.018),
        // Panels folding, then glass falling.
        warm(0.22, 311.0, 0.13).slide(205.0, 0.2),
        tone(0.10, 743.0, 0.22).at(0.03),
        noise(0.24, 4600.0, 1.6, 0.20).at(0.07).attack(0.02),
        noise(0.16, 6100.0, 2.5, 0.28).at(0.22).attack(0.03),
        noise(0.42, 240.0, 0.6, 0.38).at(0.04).attack(0.03),
    ])
    .important(0.75)
}

/// `combo` counts from 1. Each step in a run is a note higher.
pub fn near_miss(combo: u32, gap: f32) -> Shot {
    let note = scale(523.25, combo.clamp(1, 13) - 1);
    let close = (1.0 - gap / 1.3).clamp(0.0, 1.0);
    let level = lerp(0.12, 0.20, close);
    Shot::new([
        tone(level, note, 0.11).attack(0.004),
        tone(level * 0.45, note * 2.0, 0.07).attack(0.003),
        tone(level * 0.55, note * 1.5, 0.15).at(0.045).attack(0.005),
        noise(lerp(0.10, 0.22, close), 700.0, 0.8, 0.09).slide(2300.0, 0.08).attack(0.03),
    ])
}

pub fn style_stroke() -> Shot {
    let note = |i, at| tone(0.17, scale(659.26, i), 0.20).at(at).attack(0.004);
    Shot::new([
        note(0, 0.0),
        note(2, 0.08),
        note(3, 0.16),
        note(5, 0.24),
        tone(0.07, scale(1318.5, 5), 0.45).at(0.24).attack(0.01),
        noise(0.09, 3000.0, 1.0, 0.3).slide(6500.0, 0.25).at(0.1).attack(0.12),
    ])
    .important(0.15)
}

/// One of the last seconds on a clock that runs out. The last three are higher.
pub fn hurry(left: u32) -> Shot {
    let f = if left <= 3 { 1174.7 } else if left % 2 == 0 { 880.0 } else { 740.0 };
    Shot::new([warm(if left <= 3 { 0.20 } else { 0.14 }, f, 0.028).attack(0.001), tone(0.05, f * 2.7, 0.012), noise(0.09, 2400.0, 1.2, 0.006)]).important(0.0)
}

/// The ball rattles across the hole and out again.
pub fn too_fast() -> Shot {
    let rattle = |amp, at| warm(amp, 330.0, 0.035).slide(210.0, 0.02).at(at);
    Shot::new([
        rattle(0.30, 0.0),
        rattle(0.24, 0.07),
        rattle(0.18, 0.13),
        noise(0.25, 1100.0, 0.8, 0.05),
        warm(0.20, 220.0, 0.22).slide(185.0, 0.12).at(0.22).attack(0.008),
    ])
    .important(0.2)
}

/// The ball drops in, then a short rising chord.
pub fn holed() -> [Shot; 2] {
    [
        Shot::new([
            tone(0.6, 140.0, 0.16).slide(58.0, 0.05),
            warm(0.30, 420.0, 0.06).slide(240.0, 0.03),
            noise(0.35, 900.0, 0.8, 0.03),
            tone(0.30, 96.0, 0.12).slide(64.0, 0.04).at(0.13),
            tone(0.17, 82.4, 0.6).at(0.48).attack(0.02),
        ])
        .important(0.55),
        fanfare(),
    ]
}

/// Over the line in a race: a rush of air and the same chord.
pub fn finished() -> [Shot; 2] {
    [
        Shot::new([
            noise(0.45, 500.0, 0.7, 0.28).slide(2600.0, 0.22).attack(0.12),
            tone(0.42, 98.0, 0.22).slide(61.7, 0.06),
            tone(0.17, 82.4, 0.6).at(0.48).attack(0.02),
        ])
        .important(0.45),
        fanfare(),
    ]
}

fn fanfare() -> Shot {
    let note = |freq, at, decay| warm(0.20, freq, decay).at(at).attack(0.006);
    Shot::new([
        note(329.63, 0.16, 0.16),
        note(415.30, 0.27, 0.16),
        note(493.88, 0.38, 0.18),
        note(659.26, 0.49, 0.75),
        note(830.61, 0.50, 0.70),
        tone(0.10, 987.77, 0.8).at(0.52).attack(0.01),
        tone(0.06, 1975.5, 0.5).at(0.60).attack(0.02),
        noise(0.10, 3500.0, 0.8, 0.5).slide(7000.0, 0.4).at(0.45).attack(0.1),
    ])
    .important(0.3)
}

/// The ice cream van's jingle, written for this game. Bells, then the brighter
/// ring that makes them sound like metal.
pub fn chime() -> [Shot; 2] {
    // Notes and when they start, in steps of an eighth of a second.
    const TUNE: [(f32, f32); 8] = [
        (1174.66, 0.0),
        (880.0, 1.0),
        (987.77, 1.5),
        (1479.98, 2.5),
        (1318.51, 4.0),
        (783.99, 5.0),
        (1108.73, 5.5),
        (1174.66, 7.0),
    ];
    let bells = |amp, up, decay| {
        Shot::new(TUNE.map(|(f, at)| tone(amp, f * up, decay).at(at * 0.125).attack(0.003)))
    };
    [bells(0.085, 1.0, 0.26), bells(0.028, 2.76, 0.07)]
}

/// Another driver's horn, for a moment. `size` goes from 0 for a car to 1 for a truck.
pub fn honk(size: f32, long: bool) -> Shot {
    let (low, high) = if size > 0.7 { (146.8, 185.0) } else { (lerp(392.0, 311.1, size), lerp(493.9, 370.0, size)) };
    let decay = if long { 0.34 } else { 0.13 };
    Shot::new([
        warm(0.20, low, decay).attack(0.012),
        warm(0.18, high, decay).attack(0.012),
        tone(0.06, low * 3.0, decay * 0.8).attack(0.012),
        tone(0.05, high * 2.0, decay * 0.8).attack(0.012),
        noise(0.03, high * 4.0, 2.0, decay * 0.6).attack(0.01),
    ])
}

/// Rock is about to be blown up.
pub fn siren() -> Shot {
    let up = |at| warm(0.15, 420.0, 0.34).slide(700.0, 0.30).at(at).attack(0.08);
    Shot::new([up(0.0), up(0.62), up(1.24), noise(0.03, 1600.0, 2.0, 0.5).attack(0.1)])
}

/// And there it goes, with stones that come down.
pub fn blast() -> Shot {
    Shot::new([
        tone(0.95, 74.0, 0.42).slide(27.0, 0.14),
        noise(0.85, 300.0, 0.5, 0.26),
        noise(0.40, 1100.0, 0.6, 0.10).at(0.015),
        noise(0.34, 190.0, 0.6, 0.70).at(0.08).attack(0.05),
        noise(0.12, 2200.0, 1.2, 0.05).at(0.95),
        noise(0.09, 1700.0, 1.2, 0.05).at(1.12),
        noise(0.07, 2500.0, 1.2, 0.05).at(1.33),
    ])
    .important(0.4)
}

/// Four wheels meet the ground after so many seconds.
pub fn landing(seconds: f32, heft: f32) -> Shot {
    let p = (seconds / 2.4).clamp(0.1, 1.0);
    Shot::new([
        tone(lerp(0.2, 0.75, p), 104.0, 0.13).slide(46.0, 0.05),
        noise(lerp(0.15, 0.55, p), 520.0, 0.6, 0.08),
        warm(lerp(0.05, 0.18, p), 236.0, 0.07).slide(150.0, 0.06).at(0.02),
        noise(lerp(0.05, 0.22, p), 1500.0, 1.8, 0.16).at(0.03).attack(0.02),
    ])
    .weighted(heft)
}

/// The catch of a car door, and the thump when it falls shut.
pub fn door(shut: bool) -> Shot {
    let at = if shut { 0.0 } else { 0.10 };
    Shot::new([
        noise(0.16, 2100.0, 1.6, 0.012),
        tone(0.05, 1240.0, 0.02),
        tone(if shut { 0.42 } else { 0.10 }, 128.0, 0.10).slide(70.0, 0.04).at(at),
        noise(if shut { 0.26 } else { 0.08 }, 480.0, 0.8, 0.05).at(at),
        noise(0.07, 1500.0, 1.0, 0.03).at(at + 0.012),
    ])
}

/// A car door with a handle, a hinge that wants oil, and a thump that is as deep as the car is heavy. The
/// thump comes at once, for the moment at which it falls shut.
pub fn car_door(shut: bool, tonnes: f32) -> Shot {
    let big = ((tonnes - 1.0) / 6.0).clamp(0.0, 1.0);
    if shut {
        return Shot::new([
            tone(lerp(0.46, 0.60, big), lerp(132.0, 92.0, big), lerp(0.10, 0.16, big)).slide(lerp(70.0, 48.0, big), 0.04),
            noise(0.28, lerp(520.0, 340.0, big), 0.8, 0.05),
            noise(0.13, 2300.0, 1.8, 0.010).at(0.012),
            tone(0.05, 1240.0, 0.02).at(0.012),
        ]);
    }
    Shot::new([
        noise(0.16, 2100.0, 1.6, 0.012),
        tone(0.05, 1240.0, 0.02),
        noise(0.09, 1300.0, 1.4, 0.016).at(0.035),
        // The hinge.
        warm(0.030, lerp(410.0, 260.0, big), 0.10).slide(lerp(640.0, 390.0, big), 0.12).at(0.05).attack(0.03),
        noise(0.05, 700.0, 0.9, 0.07).at(0.06).attack(0.03),
    ])
}

/// One on rails: it rolls, and ends with a clack.
pub fn sliding_door(shut: bool) -> Shot {
    let ends = if shut { 0.0 } else { 0.17 };
    Shot::new([
        noise(if shut { 0.05 } else { 0.16 }, 2100.0, 1.6, 0.012),
        noise(if shut { 0.0 } else { 0.13 }, 420.0, 1.1, 0.09).at(0.03).attack(0.04),
        noise(if shut { 0.0 } else { 0.06 }, 1500.0, 1.4, 0.08).at(0.04).attack(0.04),
        tone(if shut { 0.50 } else { 0.16 }, 118.0, 0.11).slide(66.0, 0.04).at(ends),
        noise(if shut { 0.26 } else { 0.10 }, 620.0, 0.8, 0.05).at(ends),
    ])
}

/// Somebody meets a car: a slapstick thud, a rising whistle, and a landing.
pub fn thrown(speed: f32) -> Shot {
    let p = (speed / 25.0).clamp(0.2, 1.0);
    let lands = 0.55 + 0.35 * p;
    Shot::new([
        tone(lerp(0.4, 0.75, p), 150.0, 0.13).slide(58.0, 0.05),
        noise(lerp(0.25, 0.5, p), 620.0, 0.7, 0.05),
        warm(0.20, 180.0, 0.10).slide(330.0, 0.08).at(0.01),
        tone(0.09, 420.0, 0.42).slide(980.0, 0.35).at(0.05).attack(0.06),
        tone(0.34, 120.0, 0.09).slide(62.0, 0.04).at(lands),
        noise(0.22, 700.0, 0.7, 0.05).at(lands),
        noise(0.12, 900.0, 0.8, 0.16).at(lands + 0.08).attack(0.04),
    ])
    .important(0.3)
}

/// They land, or something stops them on the way.
pub fn thud(speed: f32) -> Shot {
    let p = (speed / 20.0).clamp(0.1, 1.0);
    Shot::new([
        tone(lerp(0.14, 0.36, p), 125.0, 0.09).slide(60.0, 0.04),
        noise(lerp(0.08, 0.22, p), 640.0, 0.7, 0.05),
        noise(0.08 * p, 900.0, 0.8, 0.14).at(0.06).attack(0.04),
    ])
}

/// A fist that meets nothing but air.
pub fn swing() -> Shot {
    Shot::new([noise(0.12, 500.0, 0.9, 0.07).slide(1500.0, 0.05).attack(0.02)])
}

pub fn step(running: bool) -> Shot {
    let level = if running { 0.11 } else { 0.06 };
    Shot::new([
        noise(level, 900.0, 0.9, 0.018),
        tone(level * 0.9, 130.0, 0.03).slide(85.0, 0.02),
        noise(level * 0.4, 3000.0, 1.2, 0.02).at(0.012),
    ])
}

pub fn hop() -> Shot {
    Shot::new([
        noise(0.10, 700.0, 0.8, 0.05).slide(1600.0, 0.05).attack(0.01),
        warm(0.07, 210.0, 0.07).slide(320.0, 0.06),
    ])
}

/// The engine gives up: a clank, a wheeze and steam.
pub fn broken() -> Shot {
    Shot::new([
        tone(0.4, 140.0, 0.12).slide(60.0, 0.05),
        noise(0.35, 1100.0, 1.0, 0.05),
        tone(0.11, 523.0, 0.2),
        warm(0.24, 170.0, 0.45).slide(58.0, 0.5).at(0.10).attack(0.02),
        warm(0.14, 120.0, 0.22).slide(50.0, 0.3).at(0.62).attack(0.02),
        noise(0.17, 4200.0, 0.9, 0.8).at(0.25).attack(0.2),
    ])
    .important(0.3)
}

/// A tire bursts, and lets go of its air.
pub fn puncture() -> Shot {
    Shot::new([
        noise(0.85, 700.0, 0.5, 0.045),
        tone(0.5, 150.0, 0.10).slide(52.0, 0.04),
        noise(0.30, 5200.0, 0.8, 0.55).slide(2600.0, 0.6).at(0.03).attack(0.01),
        noise(0.16, 380.0, 1.4, 0.10).at(0.28),
        noise(0.12, 360.0, 1.4, 0.10).at(0.44),
    ])
    .important(0.35)
}

/// Something under the car gives.
pub fn snap(broken: bool) -> Shot {
    let p = if broken { 1.0 } else { 0.55 };
    Shot::new([
        tone(0.34 * p, 196.0, 0.09).slide(92.0, 0.04),
        noise(0.36 * p, 1350.0, 1.3, 0.035),
        tone(0.13 * p, 611.0, 0.26),
        tone(0.07 * p, 1187.0, 0.17).at(0.01),
        noise(0.18 * p, 820.0, 2.4, 0.13).at(0.07).attack(0.02),
    ])
}

/// A panel works loose, or comes off and skips down the road.
pub fn clatter(off: bool) -> Shot {
    let p = if off { 1.0 } else { 0.5 };
    let hit = |amp: f32, freq, at| tone(amp * p, freq, 0.12).at(at);
    Shot::new([
        noise(0.4 * p, 1500.0, 0.9, 0.05),
        hit(0.16, 431.0, 0.0),
        noise(0.28 * p, 2100.0, 1.1, 0.04).at(0.16),
        hit(0.12, 523.0, 0.16),
        noise(if off { 0.2 } else { 0.0 }, 1900.0, 1.1, 0.04).at(0.33),
        hit(if off { 0.09 } else { 0.0 }, 466.0, 0.33),
        noise(if off { 0.1 } else { 0.0 }, 2600.0, 1.4, 0.3).at(0.42).attack(0.05),
    ])
}

/// One slap of a flat tire on the road.
pub fn flap() -> Shot {
    Shot::new([noise(0.15, 340.0, 1.1, 0.035), tone(0.13, 92.0, 0.05).slide(60.0, 0.03)])
}

/// The engine misses a beat and bangs in the exhaust.
pub fn backfire() -> Shot {
    Shot::new([
        noise(0.34, 560.0, 0.7, 0.04),
        tone(0.24, 128.0, 0.07).slide(58.0, 0.03),
        noise(0.12, 2300.0, 1.0, 0.02),
    ])
}

/// Gears that don't catch.
pub fn grind() -> Shot {
    Shot::new([
        noise(0.13, 1700.0, 3.5, 0.11).attack(0.01),
        noise(0.10, 860.0, 3.0, 0.12).at(0.02).attack(0.01),
        warm(0.06, 233.0, 0.12).attack(0.01),
    ])
}

/// One part is in place again.
pub fn fitted() -> Shot {
    Shot::new([
        noise(0.14, 2100.0, 1.6, 0.012),
        tone(0.24, 150.0, 0.08).slide(82.0, 0.04),
        tone(0.12, scale(523.25, 2), 0.18).at(0.06).attack(0.004),
    ])
}

/// One turn of a spanner.
pub fn spanner() -> Shot {
    Shot::new([
        tone(0.12, 1660.0, 0.05),
        tone(0.07, 2790.0, 0.035),
        noise(0.12, 2400.0, 1.4, 0.012),
        warm(0.06, 340.0, 0.04).at(0.004),
    ])
}

/// Something heavy on bodywork.
pub fn hammer() -> Shot {
    Shot::new([
        noise(0.26, 1900.0, 1.2, 0.014),
        tone(0.20, 410.0, 0.07).slide(330.0, 0.05),
        tone(0.10, 1130.0, 0.12),
        tone(0.05, 2210.0, 0.09),
        tone(0.16, 120.0, 0.05).slide(80.0, 0.03),
    ])
}

/// A suction cup lets go, and the dent with it.
pub fn pop() -> Shot {
    Shot::new([
        tone(0.34, 190.0, 0.07).slide(760.0, 0.045),
        noise(0.16, 1300.0, 1.2, 0.02),
        warm(0.12, 95.0, 0.10).at(0.02),
        tone(0.06, 660.0, 0.16).at(0.05),
    ])
}

/// One stroke of a jack.
pub fn pump() -> Shot {
    Shot::new([
        warm(0.09, 210.0, 0.09).slide(330.0, 0.09).attack(0.015),
        noise(0.09, 1500.0, 2.0, 0.05).attack(0.01),
        noise(0.12, 2500.0, 1.4, 0.010).at(0.10),
    ])
}

/// A tire on the road, or a car on its tires.
pub fn bounce(heavy: bool) -> Shot {
    let p = if heavy { 1.0 } else { 0.5 };
    Shot::new([
        tone(0.42 * p, 150.0, 0.09).slide(66.0, 0.04),
        noise(0.20 * p, 480.0, 0.9, 0.04),
        warm(0.08 * p, 260.0, 0.10).slide(180.0, 0.08).at(0.03),
    ])
}

/// A fin of the Chip Shot comes up on its post: a short push, each one a little higher than the last.
pub fn fin_up(which: usize) -> Shot {
    let p = 1.0 + which as f32 * 0.06;
    Shot::new([
        warm(0.07, 150.0 * p, 0.13).slide(235.0 * p, 0.16).attack(0.02),
        noise(0.05, 1300.0, 2.2, 0.10).attack(0.02),
        noise(0.10, 1900.0, 1.5, 0.008).at(0.30),
    ])
}

/// And lands on the chip again: steel on something hard, with nothing that rings for long.
pub fn fin_down() -> Shot {
    Shot::new([
        noise(0.30, 1500.0, 1.1, 0.016),
        noise(0.14, 2300.0, 1.6, 0.010),
        tone(0.26, 170.0, 0.06).slide(96.0, 0.035),
        tone(0.07, 640.0, 0.05),
    ])
}

/// Steam that has waited for somebody to open.
pub fn hiss() -> Shot {
    Shot::new([noise(0.20, 4200.0, 0.8, 0.45).slide(2600.0, 0.4).attack(0.02), noise(0.10, 900.0, 0.8, 0.2).attack(0.02)])
}

/// A loudspeaker comes on, and hears itself for a moment.
pub fn squeal() -> Shot {
    Shot::new([
        noise(0.16, 1900.0, 1.4, 0.014),
        tone(0.10, 980.0, 0.22).slide(1240.0, 0.12).at(0.09).attack(0.06),
        tone(0.04, 1960.0, 0.16).slide(2480.0, 0.12).at(0.12).attack(0.06),
    ])
}

/// A jet comes in low from behind, passes and climbs away. It is loudest when it touches down, four seconds in.
pub fn jet() -> Shot {
    Shot::new([
        noise(0.62, 80.0, 0.6, 1.0).slide(170.0, 2.6).attack(3.8),
        noise(0.40, 260.0, 0.6, 0.8).slide(640.0, 2.6).attack(3.9),
        noise(0.12, 1500.0, 0.8, 0.5).slide(2700.0, 2.0).attack(4.0),
        tone(0.24, 44.0, 0.9).slide(60.0, 3.0).attack(3.6),
        // Its whine falls as it passes.
        warm(0.030, 1240.0, 0.55).slide(760.0, 0.9).at(2.6).attack(1.3),
    ])
    .important(0.2)
}

/// Eight tires that stood still a moment ago, all at once.
pub fn touchdown() -> Shot {
    let chirp = |amp, freq: f32, at| warm(amp, freq, 0.09).slide(freq * 0.72, 0.10).at(at).attack(0.012);
    Shot::new([
        chirp(0.13, 1180.0, 0.0),
        chirp(0.10, 1420.0, 0.07),
        noise(0.34, 2300.0, 2.6, 0.13).slide(1500.0, 0.12).attack(0.01),
        noise(0.26, 420.0, 0.7, 0.22).at(0.03).attack(0.02),
        tone(0.30, 78.0, 0.16).slide(42.0, 0.08).at(0.05),
    ])
}

/// An engine runs up for two seconds, and then blows for four.
pub fn spool() -> Shot {
    Shot::new([
        warm(0.10, 170.0, 1.3).slide(1500.0, 1.3).attack(1.9),
        tone(0.06, 340.0, 1.3).slide(3000.0, 1.3).attack(1.9),
        noise(0.16, 300.0, 0.7, 0.8).slide(900.0, 1.2).attack(1.9),
        noise(0.50, 260.0, 0.5, 1.7).slide(480.0, 0.8).at(1.8).attack(0.4),
        noise(0.22, 1300.0, 0.6, 1.5).at(1.9).attack(0.4),
    ])
}

/// Two notes, and then somebody says something.
pub fn ding() -> Shot {
    let note = |amp, freq, at| tone(amp, freq, 0.34).at(at).attack(0.006);
    Shot::new([note(0.17, 783.99, 0.0), note(0.05, 1567.98, 0.0), note(0.17, 622.25, 0.24), note(0.05, 1244.5, 0.24)])
}

/// Small wheels.
pub fn trundle() -> Shot {
    Shot::new([noise(0.12, 360.0, 1.4, 0.16).attack(0.04), noise(0.05, 1500.0, 1.6, 0.14).attack(0.04)])
}

/// The end of the disk lets go, and all the speed it lent is one's own: a rush that swells for as long as that takes.
pub fn rush() -> Shot {
    Shot::new([
        noise(0.15, 240.0, 0.6, 0.22).slide(1100.0, 0.9).attack(0.75),
        noise(0.035, 700.0, 0.8, 0.18).slide(1700.0, 0.9).attack(0.80),
        warm(0.07, 55.0, 0.20).slide(110.0, 0.8).attack(0.70),
    ])
}

/// A block of data goes to bits: a soft knock, and what it was made of rattles away.
pub fn bits() -> Shot {
    let bit = |amp, freq, at| noise(amp, freq, 2.2, 0.016).at(at);
    Shot::new([
        tone(0.17, 150.0, 0.07).slide(84.0, 0.04),
        noise(0.12, 700.0, 0.8, 0.035),
        bit(0.10, 1500.0, 0.03), bit(0.09, 2100.0, 0.07), bit(0.08, 1250.0, 0.12), bit(0.07, 1800.0, 0.18), bit(0.05, 1400.0, 0.26),
    ])
}

/// The bug has seen somebody come up its ramp. It is big, and its voice is not.
pub fn chirp() -> Shot {
    Shot::new([
        warm(0.085, 780.0, 0.05).slide(1240.0, 0.05).attack(0.008),
        warm(0.075, 980.0, 0.07).slide(1560.0, 0.05).at(0.10).attack(0.008),
    ])
}

/// A flat hand on a roof.
pub fn pat() -> Shot {
    Shot::new([noise(0.15, 760.0, 0.9, 0.022), tone(0.16, 170.0, 0.05).slide(120.0, 0.03)])
}

pub fn repaired() -> Shot {
    let note = |i, at, long| tone(0.16, scale(523.25, i), long).at(at).attack(0.004);
    Shot::new([
        noise(0.16, 2100.0, 1.6, 0.012),
        tone(0.30, 128.0, 0.10).slide(70.0, 0.04),
        note(0, 0.10, 0.12),
        note(2, 0.19, 0.12),
        note(5, 0.28, 0.35),
        warm(0.12, 98.0, 0.4).slide(130.0, 0.2).at(0.25).attack(0.05),
    ])
    .important(0.15)
}

pub fn countdown(go: bool) -> Shot {
    let (note, decay) = if go { (987.77, 0.34) } else { (493.88, 0.09) };
    Shot::new([
        warm(0.22, note, decay).attack(0.004),
        tone(0.08, note * 2.0, decay * 0.7).attack(0.004),
        tone(if go { 0.12 } else { 0.0 }, note * 1.5, decay).attack(0.006),
    ])
    .important(0.0)
}

pub fn ui_move() -> Shot {
    Shot::new([tone(0.10, 880.0, 0.022), noise(0.05, 2600.0, 1.0, 0.008)]).ui()
}

pub fn ui_confirm() -> Shot {
    Shot::new([
        warm(0.13, 659.26, 0.05),
        warm(0.14, 987.77, 0.12).at(0.055),
        noise(0.06, 2200.0, 1.0, 0.01),
    ])
    .ui()
}

pub fn ui_back() -> Shot {
    Shot::new([
        warm(0.12, 587.33, 0.05),
        warm(0.12, 392.0, 0.10).at(0.05),
        noise(0.05, 1500.0, 1.0, 0.01),
    ])
    .ui()
}

// ---------------------------------------------------------------- Voices

struct Voice {
    layer: Layer,
    gain: [f32; 2],
    ui: bool,
    /// Frames since the start, negative while waiting for its delay.
    age: i32,
    attack: i32,
    fade: f32,
    fade_step: f32,
    /// 1 at the start of the slide, falling to 0.
    slide: f32,
    slide_step: f32,
    phase: f32,
    filter: Svf,
}

pub struct Shots {
    rate: f32,
    voices: [Option<Voice>; VOICES],
    noise: Noise,
}

impl Shots {
    pub fn new(rate: f32) -> Self {
        Self { rate, voices: std::array::from_fn(|_| None), noise: Noise::new(77) }
    }

    pub fn playing(&self) -> usize {
        self.voices.iter().flatten().count()
    }

    pub fn play(&mut self, shot: &Shot) {
        let limit = if shot.important { VOICES } else { VOICES - RESERVED };
        let sides = pan(shot.pan).map(|g| g * shot.gain * std::f32::consts::SQRT_2);
        let mut playing = self.playing();
        for layer in shot.layers.iter().flatten().filter(|l| l.amp > 0.0005) {
            // Dropping a sound is silent. Cutting one off would click.
            let Some(slot) = self.voices.iter_mut().find(|v| v.is_none()) else { return };
            if playing >= limit {
                return;
            }
            playing += 1;
            let mut layer = *layer;
            layer.from *= shot.pitch;
            layer.to *= shot.pitch;
            *slot = Some(Voice {
                gain: sides.map(|g| g * layer.amp),
                ui: shot.ui,
                age: -((layer.delay * self.rate) as i32),
                attack: ((layer.attack * self.rate) as i32).max(1),
                fade: 1.0,
                fade_step: (-1.0 / (layer.decay * self.rate)).exp(),
                slide: 1.0,
                slide_step: (-1.0 / (layer.slide * self.rate)).exp(),
                phase: 0.0,
                filter: Svf::new(layer.from, layer.q, self.rate),
                layer,
            });
        }
    }

    /// Returns the game's sounds, then the interface's.
    pub fn tick(&mut self) -> [[f32; 2]; 2] {
        let mut out = [[0.0; 2]; 2];
        let white = self.noise.tick();
        for slot in &mut self.voices {
            let Some(v) = slot else { continue };
            v.age += 1;
            if v.age <= 0 {
                continue;
            }
            let freq = v.layer.to + (v.layer.from - v.layer.to) * v.slide;
            v.slide *= v.slide_step;
            let raw = match v.layer.wave {
                Wave::Noise => {
                    if v.age % BLOCK as i32 == 1 {
                        v.filter.set(freq, v.layer.q, self.rate);
                    }
                    // Filtered noise is much quieter than a sine of equal size.
                    v.filter.tick(white).band * 1.8
                }
                wave => {
                    let s = (v.phase * TAU).sin();
                    v.phase += freq / self.rate;
                    v.phase -= v.phase.floor();
                    if wave == Wave::Warm {
                        s * (1.35 - 0.35 * s * s) + 0.12 * s * s.abs()
                    } else {
                        s
                    }
                }
            };
            let env = if v.age < v.attack {
                0.5 - 0.5 * (PI * v.age as f32 / v.attack as f32).cos()
            } else {
                v.fade *= v.fade_step;
                v.fade
            };
            let bus = &mut out[v.ui as usize];
            bus[0] += raw * env * v.gain[0];
            bus[1] += raw * env * v.gain[1];
            if v.fade < 0.0001 {
                *slot = None;
            }
        }
        out
    }
}
