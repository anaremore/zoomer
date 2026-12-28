//! Horns and the police siren. Every car has a horn of its own, and the shop has more.

use std::{f32::consts::TAU, sync::LazyLock};

use bevy::prelude::default;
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
    /// A mouth that says this. It says all of it, and again while it is held.
    Mouth(&'static [Say]),
    /// A rubber bulb: `HONK` as it is squeezed, and `REFILL` as it is let go.
    Bulb,
    /// Notes in a row, each as a share of the horn's own pitch (0 is a rest) and its
    /// seconds. It plays to the end, and over again while it is held.
    Tune(&'static [(f32, f32)]),
    /// One of `TAPES`. It plays to the end, and over again while it is held.
    Taped(usize),
}

/// A moment in what a mouth says. In between it goes smoothly from one to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Say {
    at: f32,
    /// A share of the horn's own pitch.
    pitch: f32,
    loud: f32,
    /// What the mouth rings at, in place of the notes of its `Body`.
    mouth: [f32; 3],
}

const fn say(at: f32, pitch: f32, loud: f32, mouth: [f32; 3]) -> Say {
    Say { at, pitch, loud, mouth }
}

/// What the sound comes out of rings at three notes of its own: how high, how sharply
/// and how loudly.
type Body = [(f32, f32, f32); 3];

/// A steel disk in a tin cup, behind the grille.
const DISK: Body = [(950.0, 1.3, 0.8), (2350.0, 3.5, 1.2), (3400.0, 5.0, 0.7)];
/// A long trumpet, and a coiled one.
const TRUMPET: Body = [(620.0, 1.4, 0.9), (1350.0, 2.0, 1.0), (2700.0, 2.5, 0.8)];
const COIL: Body = [(520.0, 1.6, 0.9), (1080.0, 2.2, 0.9), (2050.0, 3.0, 0.7)];
/// A trumpet as long as a leg, full of pressed air.
const PIPE: Body = [(290.0, 1.2, 0.8), (780.0, 1.8, 1.1), (1750.0, 2.0, 0.8)];

#[derive(Clone, Copy, Debug)]
struct Horn {
    manner: Manner,
    notes: [f32; NOTES],
    /// How hard the disk is struck in every swing. More is brasher: it reaches about
    /// 1.5 * sqrt(bite) overtones.
    bite: f32,
    bright: f32,
    body: Body,
    /// Seconds to speak and to die away.
    attack: f32,
    release: f32,
    /// How far below its note it starts and ends, as a fraction.
    sag: f32,
    /// Seconds from one trumpet to the next. They never start as one.
    apart: f32,
    /// How unsteady its notes are, as a fraction.
    rough: f32,
    /// How much weaker every other swing is, which growls an octave below.
    growl: f32,
    /// Breath in the note, and what is let out of the valve afterwards.
    air: f32,
    hiss: f32,
    level: f32,
}

/// Two electric horns a third apart, as most cars have.
const PLAIN: Horn = Horn {
    manner: Manner::Held,
    notes: [415.0, 523.0, 0.0],
    bite: 60.0,
    bright: 1500.0,
    body: DISK,
    attack: 0.010,
    release: 0.026,
    sag: 0.05,
    apart: 0.007,
    rough: 0.0025,
    growl: 0.0,
    air: 0.0,
    hiss: 0.0,
    level: 1.45,
};
/// Pressed air, for whoever is bigger than you.
const AIR: Horn = Horn {
    notes: [116.5, 146.8, 185.0],
    bite: 150.0,
    bright: 900.0,
    body: PIPE,
    attack: 0.045,
    release: 0.11,
    sag: 0.08,
    apart: 0.028,
    rough: 0.004,
    air: 0.025,
    hiss: 0.025,
    level: 1.30,
    ..PLAIN
};

fn horn(kind: CarKind) -> Horn {
    match kind {
        CarKind::Coupe => PLAIN,
        CarKind::Sedan => Horn { notes: [392.0, 494.0, 0.0], bite: 45.0, bright: 1300.0, level: 1.50, ..PLAIN },
        // Tired of you already.
        CarKind::Taxi => Horn { notes: [349.2, 440.0, 0.0], bite: 85.0, rough: 0.005, apart: 0.012, level: 1.43, ..PLAIN },
        // Two high notes that do not get on.
        CarKind::Dogleg => Horn { notes: [554.0, 740.0, 0.0], bite: 45.0, bright: 1900.0, level: 1.24, ..PLAIN },
        // Two cheerful notes that have been in the sun for sixty years.
        CarKind::Woodie => Horn {
            notes: [349.0, 440.0, 523.0], bite: 34.0, bright: 1000.0, body: COIL, attack: 0.022, release: 0.06, sag: 0.09, apart: 0.022, rough: 0.006, level: 1.12, ..PLAIN
        },
        // Meant for ships.
        CarKind::Albatross => Horn {
            notes: [73.4, 110.0, 146.8], bite: 190.0, bright: 520.0, body: [(180.0, 1.2, 1.1), (430.0, 1.6, 1.1), (980.0, 1.6, 0.6)],
            attack: 0.13, release: 0.28, sag: 0.05, apart: 0.07, rough: 0.003, air: 0.015, hiss: 0.012, level: 1.55, ..AIR
        },
        // Even smaller than it looks.
        CarKind::Scooter => Horn {
            notes: [440.0, 0.0, 0.0], bite: 38.0, bright: 500.0, body: [(1500.0, 3.0, 0.9), (2900.0, 6.0, 1.7), (4100.0, 5.0, 0.6)], rough: 0.012, sag: 0.10, level: 2.26, ..PLAIN
        },
        // Two from an old locomotive.
        CarKind::Cruiser => Horn { notes: [233.1, 293.7, 0.0], bite: 90.0, body: TRUMPET, bright: 1100.0, attack: 0.03, apart: 0.035, air: 0.02, hiss: 0.015, level: 1.41, ..AIR },
        // One, in a great hurry.
        CarKind::Rocket => Horn { notes: [622.3, 784.0, 0.0], bite: 40.0, bright: 1700.0, body: [(1900.0, 2.0, 0.6), (3300.0, 5.0, 1.5), (4700.0, 5.0, 0.6)], release: 0.018, level: 1.57, ..PLAIN },
        // For cows.
        CarKind::DirtBike => Horn {
            notes: [370.0, 0.0, 0.0], bite: 60.0, bright: 600.0, body: [(900.0, 2.5, 1.0), (1900.0, 4.0, 1.2), (3000.0, 4.0, 0.6)], rough: 0.014, sag: 0.16, level: 2.51, ..PLAIN
        },
        // It means well.
        CarKind::Bogetta => Horn {
            manner: Manner::Beeps(0.085, 0.15), notes: [784.0, 988.0, 0.0], bite: 18.0, bright: 2200.0, release: 0.02, apart: 0.0, level: 1.05, ..PLAIN
        },
        // A chord from a much nicer evening.
        CarKind::ShotCaller => Horn {
            notes: [220.0, 277.2, 415.3], bite: 60.0, bright: 1300.0, body: TRUMPET, attack: 0.035, release: 0.20, sag: 0.03, apart: 0.045, rough: 0.0015, air: 0.02, level: 1.02, ..PLAIN
        },
        CarKind::Van => Horn { notes: [330.0, 392.0, 0.0], bite: 60.0, bright: 1100.0, body: COIL, level: 1.46, ..PLAIN },
        // One long air horn, lower than the bus.
        CarKind::Truck => Horn { notes: [87.3, 110.0, 146.8], bite: 260.0, attack: 0.06, release: 0.16, sag: 0.10, apart: 0.035, air: 0.03, hiss: 0.045, level: 1.38, ..AIR },
        // Three big trumpets that do not quite agree.
        CarKind::Muscle => Horn {
            notes: [277.0, 349.0, 418.0], bite: 120.0, bright: 1500.0, body: TRUMPET, attack: 0.018, release: 0.05, sag: 0.07, apart: 0.018, rough: 0.005, level: 1.01, ..PLAIN
        },
        CarKind::Pickup => Horn { notes: [220.0, 277.2, 0.0], bite: 100.0, bright: 1000.0, body: COIL, attack: 0.03, release: 0.09, sag: 0.08, apart: 0.02, rough: 0.005, level: 1.45, ..PLAIN },
        // The polite kind that golf carts have.
        CarKind::GolfCart => Horn {
            manner: Manner::Beeps(0.11, 0.34), notes: [1046.5, 0.0, 0.0], bite: 2.0, bright: 2600.0, body: [(1046.0, 3.0, 0.5), (2093.0, 5.0, 0.7), (3140.0, 5.0, 0.4)],
            attack: 0.004, release: 0.03, sag: 0.0, rough: 0.0, level: 1.29, ..PLAIN
        },
        CarKind::IceCream => Horn {
            manner: Manner::Bulb, notes: [262.0, 0.0, 0.0], bite: 120.0, bright: 380.0, body: [(760.0, 6.0, 1.6), (1450.0, 7.0, 1.3), (2750.0, 7.0, 0.7)],
            attack: 0.006, release: 0.012, sag: 0.0, rough: 0.006, growl: 0.10, level: 2.80, ..PLAIN
        },
        CarKind::Bus => AIR,
        // The buzzing blast from a siren box.
        CarKind::Police => Horn {
            manner: Manner::Blast(0.55), notes: [155.6, 159.0, 233.1], bite: 330.0, bright: 1100.0, body: [(780.0, 2.0, 1.2), (1500.0, 2.5, 1.4), (2600.0, 3.0, 0.9)],
            attack: 0.005, release: 0.02, sag: 0.0, apart: 0.0, rough: 0.002, level: 1.10, ..PLAIN
        },
    }
}

const HONK: &[Say] = &[
    say(0.0, 0.84, 0.3, [600.0, 1200.0, 2500.0]),
    say(0.03, 1.0, 1.0, [760.0, 1450.0, 2750.0]),
    say(0.15, 1.0, 1.0, [760.0, 1450.0, 2750.0]),
    say(0.25, 0.93, 0.5, [620.0, 1250.0, 2500.0]),
    say(0.32, 0.86, 0.0, [560.0, 1150.0, 2400.0]),
];
const REFILL: &[Say] = &[
    say(0.0, 0.70, 0.0, [500.0, 1050.0, 2300.0]),
    say(0.02, 0.75, 0.55, [520.0, 1100.0, 2300.0]),
    say(0.07, 0.83, 0.45, [560.0, 1200.0, 2400.0]),
    say(0.12, 0.80, 0.0, [500.0, 1050.0, 2300.0]),
];
/// The first line of the old Spanish song.
const CUCARACHA: &[(f32, f32)] = &[
    (0.749, 0.12), (0.749, 0.12), (0.749, 0.12), (1.0, 0.30), (1.26, 0.20),
    (0.749, 0.12), (0.749, 0.12), (0.749, 0.12), (1.0, 0.30), (1.26, 0.42), (0.0, 0.25),
];
const FANFARE: &[(f32, f32)] = &[
    (1.0, 0.13), (1.0, 0.09), (1.0, 0.09), (1.26, 0.22), (1.0, 0.13), (1.26, 0.13), (1.498, 0.55), (0.0, 0.25),
];
/// Three short ones and a long one, as every DJ has it.
const HYPE: &[(f32, f32)] = &[(1.0, 0.11), (0.0, 0.03), (1.0, 0.11), (0.0, 0.03), (1.0, 0.11), (0.0, 0.03), (1.0, 0.85), (0.0, 0.35)];
/// Four notes down, each one opened by hand, and the last of them trembles.
const TROMBONE: &[Say] = &[
    say(0.0, 1.0, 0.0, [380.0, 800.0, 1900.0]), say(0.05, 1.0, 0.9, [420.0, 900.0, 2000.0]), say(0.16, 1.0, 1.0, [720.0, 1500.0, 2500.0]), say(0.30, 0.995, 0.6, [420.0, 900.0, 2000.0]),
    say(0.36, 0.944, 0.1, [380.0, 800.0, 1900.0]), say(0.41, 0.944, 0.9, [420.0, 900.0, 2000.0]), say(0.52, 0.944, 1.0, [720.0, 1500.0, 2500.0]), say(0.66, 0.94, 0.6, [420.0, 900.0, 2000.0]),
    say(0.72, 0.891, 0.1, [380.0, 800.0, 1900.0]), say(0.77, 0.891, 0.9, [420.0, 900.0, 2000.0]), say(0.88, 0.891, 1.0, [720.0, 1500.0, 2500.0]), say(1.02, 0.888, 0.6, [420.0, 900.0, 2000.0]),
    say(1.08, 0.841, 0.1, [380.0, 800.0, 1900.0]), say(1.13, 0.841, 1.0, [420.0, 900.0, 2000.0]), say(1.28, 0.841, 1.0, [740.0, 1500.0, 2500.0]),
    say(1.40, 0.820, 0.9, [500.0, 1050.0, 2100.0]), say(1.52, 0.850, 1.0, [740.0, 1500.0, 2500.0]), say(1.64, 0.815, 0.85, [500.0, 1050.0, 2100.0]), say(1.76, 0.840, 0.9, [700.0, 1450.0, 2400.0]),
    say(1.88, 0.800, 0.7, [480.0, 1000.0, 2100.0]), say(2.05, 0.770, 0.0, [380.0, 800.0, 1900.0]), say(2.40, 1.0, 0.0, [380.0, 800.0, 1900.0]),
];
/// A motor winds it up, and it winds down again.
const AHOOGA: &[Say] = &[
    say(0.0, 0.50, 0.0, [700.0, 1500.0, 2700.0]), say(0.05, 0.72, 0.8, [700.0, 1500.0, 2700.0]), say(0.20, 0.80, 0.9, [750.0, 1600.0, 2800.0]), say(0.27, 0.95, 0.5, [600.0, 1300.0, 2600.0]),
    say(0.42, 1.55, 1.0, [850.0, 1700.0, 2900.0]), say(0.85, 1.62, 1.0, [850.0, 1700.0, 2900.0]), say(1.05, 1.0, 0.8, [700.0, 1500.0, 2700.0]), say(1.22, 0.62, 0.4, [600.0, 1300.0, 2500.0]),
    say(1.32, 0.45, 0.0, [600.0, 1300.0, 2500.0]), say(1.75, 0.50, 0.0, [700.0, 1500.0, 2700.0]),
];
const MOO: &[Say] = &[
    say(0.0, 0.80, 0.0, [220.0, 700.0, 2100.0]), say(0.18, 0.85, 0.35, [230.0, 720.0, 2100.0]), say(0.42, 1.0, 0.9, [430.0, 880.0, 2250.0]), say(0.85, 1.10, 1.0, [520.0, 980.0, 2350.0]),
    say(1.30, 1.02, 0.9, [430.0, 850.0, 2250.0]), say(1.65, 0.82, 0.4, [320.0, 760.0, 2150.0]), say(1.85, 0.72, 0.0, [280.0, 700.0, 2100.0]), say(2.40, 0.80, 0.0, [220.0, 700.0, 2100.0]),
];
const BUZZ: &[(f32, f32)] = &[(1.0, 0.75), (0.0, 0.30)];
const DING: &[(f32, f32)] = &[(1.0, 0.012), (0.0, 0.13), (1.0, 0.012), (0.0, 0.90)];
/// Those that no disk and no trumpet can make. `horns/make.py` makes them.
static TAPES: LazyLock<[Vec<f32>; 7]> = LazyLock::new(|| {
    [
        &include_bytes!("horns/slide.ogg")[..],
        include_bytes!("horns/level_up.ogg"),
        include_bytes!("horns/doorbell.ogg"),
        include_bytes!("horns/chimes.ogg"),
        include_bytes!("horns/steel_drum.ogg"),
        include_bytes!("horns/foghorn.ogg"),
        include_bytes!("horns/ufo.ogg"),
    ]
    .map(super::music::whole)
});
const TAPE_RATE: f32 = 48_000.0;

/// What the shop sells. Only add new ones at the end.
const BOUGHT: [Horn; 16] = [
    Horn { manner: Manner::Taped(0), level: 0.20, ..PLAIN },
    // Five notes would be right. Three have to do.
    Horn {
        notes: [155.6, 233.1, 311.1], bite: 130.0, bright: 1000.0, body: TRUMPET, attack: 0.08, release: 0.26, sag: 0.05, apart: 0.05, rough: 0.003, air: 0.04, hiss: 0.03, level: 1.33, ..AIR
    },
    Horn { manner: Manner::Tune(CUCARACHA), notes: [466.2, 587.3, 0.0], bite: 45.0, body: TRUMPET, attack: 0.008, apart: 0.0, level: 1.20, ..PLAIN },
    Horn { manner: Manner::Tune(FANFARE), notes: [293.7, 294.9, 587.3], bite: 70.0, body: TRUMPET, attack: 0.018, apart: 0.004, sag: 0.03, level: 0.94, ..PLAIN },
    Horn { manner: Manner::Taped(1), level: 0.30, ..PLAIN },
    Horn {
        manner: Manner::Tune(HYPE), notes: [466.2, 470.5, 554.4], bite: 170.0, bright: 1300.0, body: TRUMPET, attack: 0.008, release: 0.022, sag: 0.10, apart: 0.0, rough: 0.004, level: 1.25, ..PLAIN
    },
    Horn {
        manner: Manner::Mouth(TROMBONE), notes: [293.7, 0.0, 0.0], bite: 150.0, bright: 700.0, body: [(700.0, 3.0, 1.2), (1450.0, 4.0, 1.2), (2450.0, 4.0, 0.9)],
        attack: 0.012, release: 0.03, sag: 0.02, rough: 0.002, level: 2.2, ..PLAIN
    },
    Horn {
        manner: Manner::Mouth(AHOOGA), notes: [250.0, 0.0, 0.0], bite: 170.0, bright: 420.0, body: [(800.0, 4.0, 1.4), (1600.0, 5.0, 1.4), (2800.0, 5.0, 0.8)],
        attack: 0.010, release: 0.02, sag: 0.0, rough: 0.010, growl: 0.25, level: 3.0, ..PLAIN
    },
    Horn { manner: Manner::Tune(BUZZ), notes: [116.5, 118.0, 0.0], bite: 420.0, bright: 700.0, body: COIL, attack: 0.003, release: 0.012, sag: 0.0, apart: 0.0, rough: 0.001, level: 1.7, ..PLAIN },
    Horn {
        manner: Manner::Tune(DING), notes: [2349.0, 3730.0, 5610.0], bite: 0.3, bright: 6000.0, body: [(2349.0, 8.0, 1.0), (3730.0, 8.0, 0.6), (5610.0, 8.0, 0.35)],
        attack: 0.003, release: 0.16, sag: 0.0, apart: 0.0, rough: 0.0, level: 1.0, ..PLAIN
    },
    Horn {
        manner: Manner::Mouth(MOO), notes: [138.0, 0.0, 0.0], bite: 120.0, bright: 260.0, body: [(480.0, 6.0, 1.6), (920.0, 7.0, 1.5), (2300.0, 7.0, 1.0)],
        attack: 0.02, release: 0.04, sag: 0.0, rough: 0.010, growl: 0.12, level: 3.6, ..PLAIN
    },
    Horn { manner: Manner::Taped(2), level: 0.45, ..PLAIN },
    Horn { manner: Manner::Taped(3), level: 0.38, ..PLAIN },
    Horn { manner: Manner::Taped(4), level: 0.38, ..PLAIN },
    Horn { manner: Manner::Taped(5), level: 0.31, ..PLAIN },
    Horn { manner: Manner::Taped(6), level: 0.28, ..PLAIN },
];

/// `bought` is 0 for the car's own horn, or a place in `BOUGHT` plus one.
fn pick(kind: CarKind, bought: u8) -> Horn {
    let extra = (bought as usize).checked_sub(1).and_then(|i| BOUGHT.get(i));
    extra.copied().unwrap_or_else(|| horn(kind))
}

/// A quick tap still sounds for this long.
const SHORTEST: f32 = 0.09;

/// What is said at that moment.
fn speak(all: &[Say], t: f32) -> Say {
    let next = all.iter().position(|k| k.at > t).unwrap_or(all.len() - 1).max(1);
    let (a, b) = (all[next - 1], all[next]);
    let u = smoothstep(a.at, b.at, t);
    Say {
        at: t,
        pitch: lerp(a.pitch, b.pitch, u),
        loud: lerp(a.loud, b.loud, u),
        mouth: std::array::from_fn(|i| lerp(a.mouth[i], b.mouth[i], u)),
    }
}

/// One trumpet, or one disk.
#[derive(Clone, Default)]
struct Reed {
    phase: f32,
    /// This swing is one of the weaker ones.
    weak: bool,
    /// Its own strength, 0..1, and its wander from the note.
    level: f32,
    strength: Ramp,
    pitch: Ramp,
    wander: f32,
}

pub struct Horns {
    rate: f32,
    kind: (CarKind, u8),
    horn: Horn,
    held: bool,
    /// Where in its tune it is.
    note: f32,
    /// Seconds since it was pressed, and since it was let go.
    since: f32,
    released: f32,
    level: f32,
    level_ramp: Ramp,
    /// The valve, after the note.
    valve: f32,
    valve_ramp: Ramp,
    reeds: [Reed; NOTES],
    noise: Noise,
    tone: Svf,
    body: [Svf; 3],
    breath: Svf,
    dc: DcBlock,
    /// The tape that plays, and the one before it, which fades: where each is, and how loud.
    tapes: [(f32, f32); 2],
    /// Samples of the tape to every one of ours.
    winds: Ramp,
}

impl Horns {
    pub fn new(rate: f32) -> Self {
        let mut all = Self {
            rate,
            kind: default(),
            horn: horn(CarKind::default()),
            held: false,
            note: 1.0,
            since: 100.0,
            released: 100.0,
            level: 0.0,
            level_ramp: Ramp::default(),
            valve: 0.0,
            valve_ramp: Ramp::default(),
            reeds: default(),
            noise: Noise::new(91),
            tone: default(),
            body: default(),
            breath: Svf::new(2600.0, 0.6, rate),
            dc: DcBlock::new(60.0, rate),
            tapes: [(0.0, 0.0); 2],
            winds: Ramp::default(),
        };
        // Not in the middle of the sound.
        LazyLock::force(&TAPES);
        all.tune();
        all
    }

    fn tune(&mut self) {
        self.tone.set(self.horn.bright, 0.7, self.rate);
        for (ring, (note, q, _)) in self.body.iter_mut().zip(self.horn.body) {
            ring.set(note, q, self.rate);
        }
    }

    /// Once per block. `kind` is the car, and the bought horn (see `pick`). `bend` is
    /// the doppler shift.
    pub fn control(&mut self, kind: (CarKind, u8), held: bool, bend: f32) {
        let dt = BLOCK as f32 / self.rate;
        if kind != self.kind && self.level + self.valve < 0.0005 {
            // Only a silent horn can turn into another one.
            self.kind = kind;
            self.horn = pick(kind.0, kind.1);
            self.tune();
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

        if let Manner::Taped(which) = self.horn.manner {
            return self.wind(which, held, kind == self.kind, bend);
        }
        let h = &self.horn;
        let sounding = held || self.since < SHORTEST;
        let mut said = None;
        let (on, note) = match h.manner {
            Manner::Held => (f32::from(sounding), 1.0),
            Manner::Blast(length) => (f32::from(sounding && self.since < length), 1.0),
            Manner::Beeps(length, every) => {
                (f32::from(sounding && self.since % every < length), 1.0)
            }
            Manner::Tune(notes) => {
                let all: f32 = notes.iter().map(|n| n.1).sum();
                let until = ((self.since - self.released).max(0.0) / all).ceil().max(1.0) * all;
                let mut left = if held || self.since < until { self.since % all } else { all };
                let mut now = (0.0, self.note);
                for &(note, seconds) in notes {
                    if left < seconds {
                        // A short breath between one note and the next, if it is a long one.
                        let breath = if seconds > 0.08 { 0.03 } else { 0.0 };
                        let on = note > 0.0 && left < seconds - breath;
                        now = (f32::from(on), if note > 0.0 { note } else { self.note });
                        break;
                    }
                    left -= seconds;
                }
                now
            }
            Manner::Mouth(all) => {
                let long = all[all.len() - 1].at;
                let until = ((self.since - self.released).max(0.0) / long).ceil().max(1.0) * long;
                said = Some(if held || self.since < until { speak(all, self.since % long) } else { all[all.len() - 1] });
                (said.unwrap().loud, said.unwrap().pitch)
            }
            Manner::Bulb => {
                // Even the shortest squeeze is a whole one.
                let let_go = (self.since - self.released).max(0.20);
                said = Some(if held || self.since < let_go { speak(HONK, self.since) } else { speak(REFILL, self.since - let_go) });
                (said.unwrap().loud, said.unwrap().pitch)
            }
            Manner::Taped(_) => return,
        };
        self.note = note;
        if let Some(Say { mouth, .. }) = said {
            for (ring, (note, (_, q, _))) in self.body.iter_mut().zip(mouth.into_iter().zip(h.body)) {
                ring.set(note, q, self.rate);
            }
        }
        let mut most = 0.0f32;
        for (i, (reed, &own)) in self.reeds.iter_mut().zip(&h.notes).enumerate() {
            if own == 0.0 {
                continue;
            }
            // The next trumpet hears of it a little later.
            let on = if self.since < i as f32 * h.apart { 0.0 } else { on };
            let seconds = if on > reed.level { h.attack } else { h.release };
            reed.level += (on - reed.level) * (1.0 - (-dt / seconds).exp());
            if reed.level < 1e-5 {
                reed.level = 0.0;
            }
            most = most.max(reed.level);
            reed.wander += (self.noise.tick() * h.rough * 7.0 - reed.wander) * (dt * 90.0);
            reed.strength.aim(reed.level);
            // Pressure builds the note up to pitch, and lets it fall again.
            let pressed = 1.0 - h.sag * (1.0 - reed.level).powi(2);
            reed.pitch.aim(own * note * bend * pressed * (1.0 + reed.wander));
        }
        // The valve lets out what is left in the pipe.
        let open = if on > 0.0 { h.hiss * most } else { 0.0 };
        self.valve = if open > self.valve { open } else { self.valve * (-dt / 0.09).exp() };
        if self.valve < 1e-5 {
            self.valve = 0.0;
        }
        self.valve_ramp.aim(if on > 0.0 { 0.0 } else { self.valve });
        self.level = most;
        self.level_ramp.aim(most);
    }

    fn wind(&mut self, which: usize, held: bool, wanted: bool, bend: f32) {
        let over = self.tapes[0].0 >= TAPES[which].len() as f32 || self.tapes[0].1 == 0.0;
        if self.since == 0.0 || held && over {
            self.tapes = [(0.0, 1.0), self.tapes[0]];
        } else if over || !wanted && self.tapes[0].1 < 0.001 {
            self.tapes[0].1 = 0.0;
        }
        let fade = (-(BLOCK as f32) / self.rate / 0.03).exp();
        self.tapes[1].1 *= fade;
        if !wanted {
            // Another horn is waiting for this one to end.
            self.tapes[0].1 *= fade;
        }
        self.winds.aim(TAPE_RATE / self.rate * bend);
        self.level = self.tapes[0].1;
    }

    fn play(&mut self, which: usize) -> f32 {
        let (tape, step) = (&TAPES[which], self.winds.tick());
        let mut out = 0.0;
        for (at, loud) in self.tapes.iter_mut().filter(|t| t.1 > 0.0) {
            let i = *at as usize;
            let sample = |i: usize| tape.get(i).copied().unwrap_or(0.0);
            out += lerp(sample(i), sample(i + 1), at.fract()) * *loud;
            *at += step;
        }
        out * self.horn.level
    }

    pub fn tick(&mut self) -> f32 {
        if let Manner::Taped(which) = self.horn.manner {
            return self.play(which);
        }
        let level = self.level_ramp.tick().max(0.0);
        let valve = self.valve_ramp.tick().max(0.0);
        if level + valve < 1e-6 && self.level + self.valve == 0.0 {
            return 0.0;
        }
        let h = &self.horn;
        let mut sum = 0.0;
        for (reed, &note) in self.reeds.iter_mut().zip(&h.notes) {
            if note == 0.0 {
                continue;
            }
            let strength = reed.strength.tick().clamp(0.0, 1.0);
            reed.phase += reed.pitch.tick() / self.rate;
            // Between two knocks, where nobody hears it change.
            if reed.phase >= 0.5 && reed.phase - reed.pitch.now() / self.rate < 0.5 {
                reed.weak = !reed.weak;
            }
            reed.phase -= reed.phase.floor();
            // One smooth knock in every swing, narrower when it is hit harder. It has no
            // overtones beyond the ones that are wanted, so nothing folds back as a whistle.
            let bite = 1.0 + h.bite * strength * strength;
            sum += (bite * ((reed.phase * TAU).cos() - 1.0)).exp() * bite.sqrt().sqrt() * strength * if reed.weak { 1.0 - h.growl } else { 1.0 };
        }
        let raw = self.dc.tick(sum);
        let noise = self.noise.tick();
        let mut out = self.tone.tick(raw).low;
        for (i, (ring, (_, _, loud))) in self.body.iter_mut().zip(h.body).enumerate() {
            // In a mouth, two neighbors would silence what is between them.
            let turned = if i == 1 && matches!(h.manner, Manner::Mouth(_) | Manner::Bulb) { -1.0 } else { 1.0 };
            out += ring.tick(raw).band * loud * turned;
        }
        let air = self.breath.tick(noise).band * (h.air * level.sqrt() + valve);
        // It is always a little too loud for the tin around it.
        ((out * 0.24).tanh() * 0.40 + air * 0.42) * h.level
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
