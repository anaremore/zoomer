//! What each car sounds like, as plain numbers for the engine synth.

use sim::CarKind;

pub const MAX_CYLINDERS: usize = 8;
/// Longest exhaust echo, in seconds.
pub const LONGEST_PIPE: f32 = 0.012;

#[derive(Clone, Copy, Debug)]
pub struct Tune {
    /// Hums instead of firing.
    pub electric: bool,
    /// An electric one with a big motor at each axle: low and clean, it pulls hard and one hears it charge
    /// under the brakes. See `Engine::drive`.
    pub deep: bool,
    pub idle: f32,
    pub redline: f32,
    /// Speed of each gear at the redline, in m/s.
    pub gears: &'static [f32],
    /// Seconds the drive is cut for an upshift.
    pub shift: f32,
    /// Which exhaust each cylinder feeds, in firing order. An uneven pattern
    /// gives the burble of a big V8.
    pub banks: &'static [usize],
    /// How unlike each other the cylinders are.
    pub uneven: f32,
    /// How sharp each firing pulse is.
    pub bite: f32,
    /// Exhaust lengths as echo times, in seconds.
    pub pipes: [f32; 2],
    /// Moves the tone brighter or darker.
    pub bright: f32,
    /// Center and level of the two body resonances.
    pub chest: (f32, f32),
    pub throat: (f32, f32),
    pub breath: f32,
    /// Hard knocking on every firing, for a diesel.
    pub knock: f32,
    /// Pops when lifting off.
    pub crackle: f32,
    pub gear_whine: f32,
    /// Turbo whistle while pulling, without any boost.
    pub turbo: f32,
    /// Air let out on every shift.
    pub air_brakes: f32,
    pub level: f32,
    /// 0 to 1. Heavier cars thump lower when they hit things.
    pub heft: f32,
}

pub fn tune(kind: CarKind) -> Tune {
    // A free-revving flat six.
    let coupe = Tune {
        electric: false,
        deep: false,
        idle: 950.0,
        redline: 7800.0,
        // Flat out without boost is about 67 m/s, which leaves top gear relaxed
        // until the boost pulls it up.
        gears: &[17.0, 28.0, 40.0, 53.0, 66.0, 98.0],
        shift: 0.11,
        banks: &[0, 1, 0, 1, 0, 1],
        uneven: 1.0,
        bite: 1.0,
        pipes: [0.0031, 0.0042],
        bright: 1.0,
        chest: (115.0, 0.9),
        throat: (420.0, 0.35),
        breath: 1.0,
        knock: 0.0,
        crackle: 1.0,
        gear_whine: 1.0,
        turbo: 0.0,
        air_brakes: 0.0,
        level: 1.0,
        heft: 0.35,
    };
    match kind {
        CarKind::Coupe => coupe,
        // An air-cooled flat four at the back, all chuffing and no hurry.
        CarKind::Woodie => Tune {
            idle: 820.0,
            redline: 5400.0,
            gears: &[14.0, 26.0, 41.0, 61.0, 96.0],
            shift: 0.13,
            banks: &[0, 1, 0, 1],
            uneven: 1.5,
            pipes: [0.0043, 0.0047],
            bright: 0.62,
            knock: 0.2,
            crackle: 0.8,
            level: 0.95,
            ..coupe
        },
        // A tired diesel four that has done half a million.
        CarKind::Taxi => Tune {
            idle: 760.0,
            redline: 5000.0,
            gears: &[15.0, 27.0, 42.0, 61.0, 97.0],
            shift: 0.14,
            banks: &[0, 0, 0, 0],
            uneven: 1.3,
            pipes: [0.0036, 0.0039],
            bright: 0.7,
            knock: 0.45,
            crackle: 0.2,
            turbo: 0.35,
            level: 0.95,
            ..coupe
        },
        // A straight six that screams, with a whistle and a bang on every lift.
        CarKind::Dogleg => Tune {
            idle: 1050.0,
            redline: 8600.0,
            gears: &[17.0, 29.0, 43.0, 61.0, 96.0],
            shift: 0.06,
            banks: &[0, 0, 0, 0, 0, 0],
            uneven: 0.5,
            bite: 1.25,
            pipes: [0.0029, 0.0031],
            bright: 1.35,
            chest: (150.0, 0.6),
            throat: (640.0, 0.9),
            crackle: 1.8,
            turbo: 0.9,
            level: 0.95,
            ..coupe
        },
        // A dozen cylinders from an old airplane, all pulling and hardly any gears.
        CarKind::Albatross => Tune {
            idle: 560.0,
            redline: 4300.0,
            gears: &[29.0, 55.0, 99.0],
            shift: 0.22,
            banks: &[0, 1, 0, 1, 0, 1, 0, 1],
            uneven: 1.15,
            bite: 1.35,
            pipes: [0.0061, 0.0066],
            bright: 0.85,
            chest: (70.0, 1.4),
            throat: (240.0, 0.9),
            breath: 1.6,
            crackle: 1.4,
            gear_whine: 2.4,
            turbo: 0.6,
            heft: 0.6,
            ..coupe
        },
        // Four thimbles that go round eleven thousand times a minute.
        CarKind::Bogetta => Tune {
            idle: 1500.0,
            redline: 11_000.0,
            gears: &[13.0, 23.0, 35.0, 49.0, 66.0, 92.0],
            shift: 0.09,
            banks: &[0, 1, 1, 0],
            uneven: 0.9,
            bite: 1.2,
            pipes: [0.0017, 0.0019],
            bright: 1.6,
            chest: (210.0, 0.3),
            throat: (930.0, 0.9),
            breath: 1.7,
            crackle: 1.2,
            gear_whine: 1.6,
            level: 0.88,
            heft: 0.05,
            ..coupe
        },
        // A big V8 that never hurries, through two long pipes.
        CarKind::ShotCaller => Tune {
            idle: 540.0,
            redline: 4700.0,
            gears: &[25.0, 48.0, 97.0],
            shift: 0.24,
            banks: &[0, 0, 1, 1, 0, 1, 0, 1],
            uneven: 1.7,
            bite: 0.85,
            pipes: [0.0074, 0.0092],
            bright: 0.6,
            chest: (66.0, 1.6),
            throat: (210.0, 0.4),
            breath: 0.7,
            crackle: 0.6,
            heft: 0.6,
            ..coupe
        },
        // No engine at all: two motors that hum an octave and more below the golf cart's, from 46 Hz at a stop to
        // 200 Hz flat out. It has no gears, so the note never stops rising while it pulls.
        CarKind::ChipShot => Tune {
            electric: true,
            deep: true,
            idle: 60.0,
            redline: 4500.0,
            gears: &[95.0],
            crackle: 0.0,
            gear_whine: 0.0,
            level: 1.0,
            heft: 0.45,
            ..coupe
        },
        // A sensible four, revved harder than it ever was before.
        CarKind::Sedan => Tune {
            idle: 850.0,
            redline: 6400.0,
            gears: &[15.0, 27.0, 41.0, 58.0, 89.0],
            shift: 0.16,
            banks: &[0, 0, 0, 0],
            uneven: 1.1,
            pipes: [0.0033, 0.0035],
            bright: 0.8,
            chest: (140.0, 0.6),
            crackle: 0.15,
            level: 0.9,
            ..coupe
        },
        CarKind::Van => Tune {
            idle: 780.0,
            redline: 4800.0,
            gears: &[13.0, 24.0, 38.0, 56.0, 85.0],
            shift: 0.2,
            banks: &[0, 0, 0, 0],
            uneven: 1.4,
            pipes: [0.0044, 0.0048],
            bright: 0.65,
            chest: (100.0, 1.0),
            knock: 0.5,
            crackle: 0.1,
            turbo: 0.3,
            level: 0.95,
            heft: 0.6,
            ..coupe
        },
        // Eighteen wheels, and as many gears as fit.
        CarKind::Truck => Tune {
            idle: 480.0,
            redline: 2100.0,
            gears: &[8.0, 14.0, 21.0, 30.0, 42.0, 71.0],
            shift: 0.32,
            uneven: 1.3,
            bite: 1.4,
            pipes: [0.0098, 0.0127],
            bright: 0.55,
            chest: (54.0, 1.7),
            throat: (165.0, 0.8),
            breath: 0.9,
            knock: 1.0,
            crackle: 0.0,
            gear_whine: 1.6,
            turbo: 0.8,
            air_brakes: 1.0,
            level: 0.9,
            heft: 1.0,
            ..coupe
        },
        // A big, lazy V8.
        CarKind::Muscle => Tune {
            idle: 720.0,
            redline: 6000.0,
            gears: &[22.0, 40.0, 63.0, 104.0],
            shift: 0.15,
            banks: &[0, 1, 1, 0, 1, 0, 0, 1],
            uneven: 1.5,
            pipes: [0.0052, 0.0069],
            bright: 0.8,
            chest: (82.0, 1.3),
            throat: (270.0, 0.55),
            level: 1.05,
            heft: 0.5,
            ..coupe
        },
        // A long-stroke straight six with a hoarse intake.
        CarKind::Pickup => Tune {
            idle: 800.0,
            redline: 5200.0,
            gears: &[15.0, 27.0, 42.0, 61.0, 98.0],
            shift: 0.18,
            uneven: 1.3,
            pipes: [0.0047, 0.0050],
            bright: 0.72,
            chest: (95.0, 1.1),
            throat: (330.0, 0.6),
            breath: 1.9,
            crackle: 0.5,
            heft: 0.65,
            ..coupe
        },
        // One small cylinder and a belt, which lets it rev as it pulls away and stay there.
        CarKind::Scooter => Tune {
            idle: 1350.0,
            redline: 9200.0,
            gears: &[62.0],
            shift: 0.1,
            banks: &[0],
            uneven: 0.35,
            bite: 1.35,
            pipes: [0.0021, 0.0024],
            bright: 1.3,
            chest: (230.0, 0.55),
            throat: (760.0, 1.0),
            breath: 1.5,
            crackle: 0.8,
            gear_whine: 0.7,
            level: 0.85,
            heft: 0.0,
            ..coupe
        },
        // Two enormous cylinders that take turns, but not evenly.
        CarKind::Cruiser => Tune {
            idle: 780.0,
            redline: 4700.0,
            gears: &[18.0, 32.0, 48.0, 66.0, 90.0],
            shift: 0.20,
            banks: &[0, 1],
            uneven: 1.9,
            bite: 1.5,
            pipes: [0.0066, 0.0088],
            bright: 0.62,
            chest: (74.0, 1.7),
            throat: (240.0, 0.8),
            breath: 0.9,
            knock: 0.12,
            crackle: 1.6,
            gear_whine: 0.3,
            level: 1.12,
            heft: 0.2,
            ..coupe
        },
        // One, on its own, with hardly a silencer.
        CarKind::DirtBike => Tune {
            idle: 1450.0,
            redline: 10_200.0,
            gears: &[17.0, 27.0, 38.0, 50.0, 80.0],
            shift: 0.07,
            banks: &[0],
            uneven: 0.7,
            bite: 1.6,
            pipes: [0.0031, 0.0036],
            bright: 1.15,
            chest: (150.0, 0.9),
            throat: (560.0, 1.2),
            breath: 1.1,
            crackle: 1.9,
            gear_whine: 0.45,
            level: 1.0,
            heft: 0.05,
            ..coupe
        },
        // Four tiny ones, as fast as they can.
        CarKind::Rocket => Tune {
            idle: 1500.0,
            redline: 14_000.0,
            gears: &[33.0, 48.0, 62.0, 76.0, 90.0, 112.0],
            shift: 0.045,
            banks: &[0, 0, 0, 0],
            uneven: 0.4,
            bite: 1.35,
            pipes: [0.0024, 0.0027],
            bright: 1.55,
            chest: (180.0, 0.45),
            throat: (900.0, 1.1),
            breath: 1.4,
            crackle: 1.7,
            gear_whine: 0.9,
            level: 0.95,
            heft: 0.0,
            ..coupe
        },
        CarKind::GolfCart => Tune {
            electric: true,
            idle: 150.0,
            redline: 9000.0,
            gears: &[84.0],
            crackle: 0.0,
            gear_whine: 0.0,
            level: 0.8,
            heft: 0.0,
            ..coupe
        },
        // A tiny four that is always working too hard.
        CarKind::IceCream => Tune {
            idle: 1050.0,
            redline: 8200.0,
            gears: &[14.0, 25.0, 40.0, 60.0, 82.0],
            shift: 0.16,
            banks: &[0, 0, 1, 1],
            uneven: 1.7,
            bite: 1.15,
            pipes: [0.0019, 0.0023],
            bright: 1.7,
            chest: (190.0, 0.25),
            throat: (820.0, 1.2),
            breath: 1.2,
            crackle: 0.7,
            gear_whine: 2.2,
            level: 0.9,
            heft: 0.55,
            ..coupe
        },
        // A tuned V8 with even firing and a turbo: smoother and keener than the
        // muscle car, with a hard edge.
        CarKind::Police => Tune {
            idle: 800.0,
            redline: 6900.0,
            gears: &[16.0, 28.0, 43.0, 60.0, 96.0],
            shift: 0.08,
            banks: &[0, 1, 0, 1, 0, 1, 0, 1],
            uneven: 0.7,
            bite: 1.2,
            pipes: [0.0036, 0.0039],
            bright: 1.25,
            chest: (100.0, 0.8),
            throat: (560.0, 0.8),
            crackle: 0.4,
            gear_whine: 1.6,
            turbo: 0.4,
            level: 0.95,
            heft: 0.45,
            ..coupe
        },
        // A slow, heavy diesel with a turbo.
        CarKind::Bus => Tune {
            idle: 520.0,
            redline: 2500.0,
            gears: &[11.0, 19.0, 30.0, 44.0, 64.0, 100.0],
            shift: 0.26,
            uneven: 1.2,
            bite: 1.3,
            pipes: [0.0085, 0.0112],
            bright: 0.62,
            chest: (62.0, 1.5),
            throat: (190.0, 0.7),
            breath: 0.8,
            knock: 1.0,
            crackle: 0.0,
            gear_whine: 2.0,
            turbo: 0.55,
            air_brakes: 0.7,
            level: 0.85,
            heft: 1.0,
            ..coupe
        },
    }
}
