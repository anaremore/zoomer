//! Horns and the police siren. Every car has a horn of its own.

use std::f32::consts::TAU;

use sim::CarKind;

use super::dsp::{BLOCK, DcBlock, Noise, Ramp, Smooth, Svf, lerp, smoothstep};

const NOTES: usize = 3;

/// How the sound behaves while the button is held.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Manner {
    /// Sounds for as long as it is held.
    Held,
    /// Stops by itself after this many seconds.
    Blast(f32),
    /// Short beeps: how long each one lasts, and the time from one to the next.
    Beeps(f32, f32),
    /// A rubber bulb. It honks while squeezed empty, and squeaks as it refills.
    Bulb,
}

#[derive(Clone, Copy, Debug)]
struct Horn {
    manner: Manner,
    notes: [f32; NOTES],
    /// How hard the reed or membrane is driven. More is brasher.
    bite: f32,
    bright: f32,
    /// Seconds to speak and to die away.
    attack: f32,
    release: f32,
    /// How far below its note it starts and ends, as a fraction.
    sag: f32,
    air: f32,
    level: f32,
}

fn horn(kind: CarKind) -> Horn {
    // Two electric horns a third apart.
    let coupe = Horn {
        manner: Manner::Held,
        notes: [415.0, 523.0, 0.0],
        bite: 2.2,
        bright: 3000.0,
        attack: 0.010,
        release: 0.030,
        sag: 0.03,
        air: 0.0,
        level: 1.0,
    };
    match kind {
        CarKind::Coupe | CarKind::Sedan => coupe,
        CarKind::Taxi => Horn { notes: [370.0, 466.0, 0.0], bite: 3.0, level: 1.05, ..coupe },
        // Two high notes that do not get on.
        CarKind::Dogleg => Horn { notes: [554.0, 740.0, 0.0], bite: 3.4, bright: 3800.0, ..coupe },
        // Two cheerful notes that have been in the sun for sixty years.
        CarKind::Woodie => Horn { notes: [349.0, 440.0, 523.0], bite: 1.7, bright: 2300.0, sag: 0.07, ..coupe },
        // Meant for ships.
        CarKind::Albatross => Horn {
            notes: [98.0, 147.0, 196.0],
            bite: 2.8,
            bright: 1700.0,
            attack: 0.09,
            release: 0.35,
            sag: 0.04,
            air: 0.12,
            level: 1.15,
            ..coupe
        },
        // It means well.
        CarKind::Bogetta => Horn {
            manner: Manner::Beeps(0.09, 0.15),
            notes: [784.0, 988.0, 0.0],
            bite: 2.0,
            bright: 4200.0,
            release: 0.02,
            sag: 0.05,
            level: 1.0,
            ..coupe
        },
        // A chord from a much nicer evening.
        CarKind::ShotCaller => Horn {
            notes: [220.0, 277.2, 415.3],
            bite: 2.4,
            bright: 2600.0,
            attack: 0.03,
            release: 0.22,
            sag: 0.02,
            air: 0.03,
            level: 1.05,
            ..coupe
        },
        CarKind::Van => Horn { notes: [330.0, 392.0, 0.0], bright: 2400.0, ..coupe },
        // One long air horn, lower than the bus.
        CarKind::Truck => Horn {
            notes: [87.3, 110.0, 130.8],
            bite: 4.2,
            bright: 2000.0,
            attack: 0.08,
            release: 0.25,
            sag: 0.1,
            air: 0.2,
            level: 1.25,
            ..coupe
        },
        // Three big trumpets that do not quite agree.
        CarKind::Muscle => Horn {
            notes: [277.0, 349.0, 418.0],
            bite: 4.0,
            bright: 3600.0,
            attack: 0.016,
            release: 0.05,
            sag: 0.05,
            level: 0.95,
            ..coupe
        },
        CarKind::Pickup => Horn {
            notes: [185.0, 233.0, 0.0],
            bite: 3.0,
            bright: 1900.0,
            attack: 0.045,
            release: 0.16,
            sag: 0.07,
            air: 0.05,
            level: 1.15,
            ..coupe
        },
        CarKind::GolfCart => Horn {
            manner: Manner::Beeps(0.11, 0.34),
            notes: [1046.5, 0.0, 0.0],
            bite: 0.5,
            bright: 3500.0,
            attack: 0.005,
            release: 0.022,
            sag: 0.0,
            level: 2.6,
            ..coupe
        },
        CarKind::IceCream => Horn {
            manner: Manner::Bulb,
            notes: [330.0, 0.0, 0.0],
            bite: 5.0,
            bright: 1900.0,
            attack: 0.014,
            release: 0.035,
            sag: 0.0,
            air: 0.10,
            level: 1.2,
        },
        // Air horns: a low chord with breath behind it.
        CarKind::Bus => Horn {
            notes: [116.5, 146.8, 185.0],
            bite: 3.6,
            bright: 2300.0,
            attack: 0.070,
            release: 0.20,
            sag: 0.09,
            air: 0.16,
            level: 1.2,
            ..coupe
        },
        // The buzzing blast from a siren box.
        CarKind::Police => Horn {
            manner: Manner::Blast(0.55),
            notes: [233.0, 239.0, 466.0],
            bite: 6.0,
            bright: 2600.0,
            attack: 0.006,
            release: 0.025,
            sag: 0.0,
            level: 0.95,
            ..coupe
        },
    }
}

/// A quick tap still sounds for this long.
const SHORTEST: f32 = 0.09;

pub struct Horns {
    rate: f32,
    kind: CarKind,
    horn: Horn,
    held: bool,
    /// Seconds since it was pressed, and since it was let go.
    since: f32,
    released: f32,
    level: f32,
    level_ramp: Ramp,
    pitch: Ramp,
    phases: [f32; NOTES],
    noise: Noise,
    tone: Svf,
    breath: Svf,
    dc: DcBlock,
}

impl Horns {
    pub fn new(rate: f32) -> Self {
        Self {
            rate,
            kind: CarKind::default(),
            horn: horn(CarKind::default()),
            held: false,
            since: 100.0,
            released: 100.0,
            level: 0.0,
            level_ramp: Ramp::default(),
            pitch: Ramp::default(),
            phases: [0.0, 0.33, 0.71],
            noise: Noise::new(91),
            tone: Svf::new(3000.0, 0.7, rate),
            breath: Svf::new(1800.0, 0.6, rate),
            dc: DcBlock::new(60.0, rate),
        }
    }

    /// Once per block. `bend` is the doppler shift.
    pub fn control(&mut self, kind: CarKind, held: bool, bend: f32) {
        let dt = BLOCK as f32 / self.rate;
        if kind != self.kind && self.level < 0.0005 {
            // Only a silent horn can turn into another one.
            self.kind = kind;
            self.horn = horn(kind);
            self.tone.set(self.horn.bright, 0.8, self.rate);
            (self.held, self.since, self.released) = (false, 100.0, 100.0);
        }
        let held = held && kind == self.kind;
        self.since += dt;
        self.released += dt;
        if held && !self.held {
            self.since = 0.0;
        } else if !held && self.held {
            self.released = 0.0;
        }
        self.held = held;

        let h = &self.horn;
        let sounding = held || self.since < SHORTEST;
        let (on, note) = match h.manner {
            Manner::Held => (f32::from(sounding), 1.0),
            Manner::Blast(length) => (f32::from(sounding && self.since < length), 1.0),
            Manner::Beeps(length, every) => {
                (f32::from(sounding && self.since % every < length), 1.0)
            }
            Manner::Bulb => {
                let t = self.since;
                if sounding && t < 0.5 {
                    // The note jumps up, then flops as the bulb runs out.
                    let flop = smoothstep(0.16, 0.45, t);
                    (1.0 - 0.75 * flop, lerp(0.72, 1.0, smoothstep(0.0, 0.07, t)) - 0.28 * flop)
                } else if !held && self.released < 0.13 {
                    (0.3, lerp(1.25, 1.62, self.released / 0.13))
                } else {
                    // Keep the last note while it dies away.
                    (0.0, if held { 0.72 } else { 1.62 })
                }
            }
        };
        let seconds = if on > self.level { h.attack } else { h.release };
        self.level += (on - self.level) * (1.0 - (-dt / seconds).exp());
        if self.level < 1e-5 {
            self.level = 0.0;
        }
        self.level_ramp.aim(self.level);
        // Pressure builds the note up to pitch, and lets it fall again.
        self.pitch.aim(note * bend * (1.0 - h.sag * (1.0 - self.level).powi(2)));
    }

    pub fn tick(&mut self) -> f32 {
        let level = self.level_ramp.tick().max(0.0);
        let pitch = self.pitch.tick();
        if level == 0.0 && self.level == 0.0 {
            return 0.0;
        }
        let h = &self.horn;
        let mut sum = 0.0;
        for (&note, phase) in h.notes.iter().zip(&mut self.phases) {
            if note == 0.0 {
                continue;
            }
            *phase += note * pitch / self.rate;
            *phase -= phase.floor();
            // Leaning the wave to one side gives both odd and even overtones.
            sum += (h.bite * ((*phase * TAU).sin() + 0.35)).tanh();
        }
        let raw = self.dc.tick(sum);
        let reed = self.tone.tick(raw).low;
        let air = self.breath.tick(self.noise.tick()).band * h.air;
        // A quieter horn is also a duller one, because the reed barely moves.
        (reed * 0.30 * level + air * level.sqrt()) * level.min(1.0) * h.level * 0.42
    }
}

/// The siren: a slow wail, and a fast yelp while the horn is held.
pub struct Siren {
    rate: f32,
    /// Where it is in its rise and fall, 0..1.
    sweep: f32,
    pace: Smooth,
    level: Smooth,
    level_ramp: Ramp,
    /// How used to it the ear is by now.
    familiar: Smooth,
    pitch: Ramp,
    phase: f32,
    tone: Svf,
    dc: DcBlock,
}

const WAIL_SECONDS: f32 = 5.2;
const YELP_SECONDS: f32 = 0.34;
const LOWEST: f32 = 480.0;
const HIGHEST: f32 = 1080.0;

impl Siren {
    pub fn new(rate: f32) -> Self {
        let ticks = rate / BLOCK as f32;
        Self {
            rate,
            sweep: 0.0,
            pace: Smooth::new(1.0 / WAIL_SECONDS, 0.04, ticks),
            level: Smooth::new(0.0, 0.09, ticks),
            level_ramp: Ramp::default(),
            familiar: Smooth::new(0.0, 5.0, ticks),
            pitch: Ramp::default(),
            phase: 0.0,
            tone: Svf::new(1500.0, 0.6, rate),
            dc: DcBlock::new(60.0, rate),
        }
    }

    pub fn control(&mut self, on: bool, yelp: bool, bend: f32) {
        let dt = BLOCK as f32 / self.rate;
        if on && self.level.value < 0.001 {
            // Winds up from the bottom each time.
            self.sweep = 0.0;
        }
        // Both patterns share one sweep, so going between them never jumps.
        self.sweep += self.pace.tick(1.0 / if yelp { YELP_SECONDS } else { WAIL_SECONDS }) * dt;
        self.sweep -= self.sweep.floor();
        // It rises faster than it falls.
        const TOP: f32 = 0.42;
        let height = if self.sweep < TOP {
            smoothstep(0.0, TOP, self.sweep)
        } else {
            1.0 - smoothstep(TOP, 1.0, self.sweep)
        };
        let level = self.level.tick(f32::from(on));
        // A siren that never stops settles into the background.
        let familiar = self.familiar.tick(f32::from(on && !yelp));
        self.level_ramp.aim(level * lerp(1.0, 0.55, familiar));
        self.pitch.aim(LOWEST * (HIGHEST / LOWEST).powf(height) * bend * lerp(0.8, 1.0, level));
    }

    pub fn tick(&mut self) -> f32 {
        let level = self.level_ramp.tick();
        let pitch = self.pitch.tick();
        if self.level.value < 1e-5 {
            return 0.0;
        }
        self.phase += pitch / self.rate;
        self.phase -= self.phase.floor();
        let raw = (1.3 * ((self.phase * TAU).sin() + 0.2)).tanh();
        let raw = self.dc.tick(raw);
        self.tone.tick(raw).low * level * 0.30
    }
}
