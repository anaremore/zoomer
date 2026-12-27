//! The cars players can pick. Every car trades something away, so none of them
//! is simply the best. Measure that with the bot after changing one:
//! `cargo run --release -p sim --example balance`.

use crate::{bike::Cycle, tricks::Stunt};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CarKind {
    #[default]
    Coupe,
    Muscle,
    Pickup,
    GolfCart,
    IceCream,
    Bus,
    Police,
    /// Only for those who stole one and finished in it. See `CarSpec::special`.
    Taxi,
    /// What ordinary traffic drives like once somebody has taken it.
    Sedan,
    Van,
    Truck,
    /// The legendary car of Midnight Spiral.
    Dogleg,
    /// The one from the beach.
    Woodie,
    /// The one from the Long Drive.
    Albatross,
    /// The one from the Coast Bends.
    Bogetta,
    /// The one from the Rough Side.
    ShotCaller,
    /// The first on two wheels.
    Scooter,
    /// Long, low, heavy and lazy.
    Cruiser,
    /// The fastest thing there is, for as long as it lasts.
    Rocket,
    /// Tall and soft, and at home where the road isn't.
    DirtBike,
    /// The one from Hard Drive, and the only one without an engine.
    ChipShot,
}

/// How a car drives and hits. Speeds are m/s, sizes are meters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarSpec {
    pub name: &'static str,
    /// One line for the car picker.
    pub blurb: &'static str,
    pub half_width: f32,
    pub height: f32,
    pub half_length: f32,
    pub top_speed: f32,
    pub boost_top_speed: f32,
    pub push: f32,
    /// Most sideways acceleration, m/s^2.
    pub grip: f32,
    /// Share of the weight on the front wheels. More pushes the nose wide, less makes the
    /// back swing round when the driver lifts off.
    pub front: f32,
    /// Grip of the back tires, compared to the front ones. Above 1.12 the nose gives up first,
    /// and the car is calm at speed. Below 1.05 full steering on the highway sends it round.
    pub balance: f32,
    /// Share of their grip that the back tires keep in a slide. More makes a drift easier to
    /// hold, less makes it bite when it goes.
    pub hold: f32,
    /// The hardest pull of the engine in the low gears, as a share of what the back tires
    /// hold. Above 1 the gas alone can spin them, from about 1.4 it takes a careful foot.
    pub punch: f32,
    /// How far the back wheels are locked together, 0..1. Without it the inner one spins
    /// and the car stays put, with it the gas brings the back round.
    pub diff: f32,
    /// How quickly the body settles on its springs, rad/s. Low is a boat, high is a kart.
    pub springs: f32,
    /// Multiplies the ball's speed off the bumper.
    pub power: f32,
    /// Tonnes. Enough of it sends traffic flying.
    pub mass: f32,
    /// Losing more speed than this in one hit is a crash.
    pub crash_speed: f32,
    /// Has to be unlocked: take one from the road and finish a round in it, or pay for it.
    pub special: bool,
    /// What a bike has on top of that. What cars have for sliding on four wheels means
    /// nothing to it: see `bike.rs`.
    pub cycle: Option<Cycle>,
}

impl CarKind {
    pub const ALL: [CarKind; 8] = [
        CarKind::Coupe,
        CarKind::Muscle,
        CarKind::Pickup,
        CarKind::GolfCart,
        CarKind::IceCream,
        CarKind::Bus,
        CarKind::Police,
        CarKind::Scooter,
    ];

    /// Those that can stand in the garage: the ones above, and then the special ones.
    pub const GARAGE: [CarKind; 18] = [
        CarKind::Coupe,
        CarKind::Muscle,
        CarKind::Pickup,
        CarKind::GolfCart,
        CarKind::IceCream,
        CarKind::Bus,
        CarKind::Police,
        CarKind::Scooter,
        CarKind::Cruiser,
        CarKind::DirtBike,
        CarKind::Rocket,
        CarKind::Taxi,
        CarKind::Dogleg,
        CarKind::Woodie,
        CarKind::Albatross,
        CarKind::Bogetta,
        CarKind::ShotCaller,
        CarKind::ChipShot,
    ];

    /// Everything that can be driven, in the order of `index`. Only grows at the end.
    pub const EVERY: [CarKind; 21] = [
        CarKind::Coupe,
        CarKind::Muscle,
        CarKind::Pickup,
        CarKind::GolfCart,
        CarKind::IceCream,
        CarKind::Bus,
        CarKind::Police,
        CarKind::Taxi,
        CarKind::Sedan,
        CarKind::Van,
        CarKind::Truck,
        CarKind::Dogleg,
        CarKind::Woodie,
        CarKind::Albatross,
        CarKind::Bogetta,
        CarKind::ShotCaller,
        CarKind::Scooter,
        CarKind::Cruiser,
        CarKind::Rocket,
        CarKind::DirtBike,
        CarKind::ChipShot,
    ];

    pub fn is_bike(self) -> bool {
        matches!(self, CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike)
    }

    /// Position in `GARAGE`, for those that can stand in it.
    pub fn spot(self) -> Option<usize> {
        Self::GARAGE.iter().position(|c| *c == self)
    }

    /// Whether it is out yet. The car of a course that is in no menu waits for it: it is built and can be driven, but
    /// nobody is shown it or dealt it.
    pub fn is_out(self) -> bool {
        crate::Road::WITH_LEGEND.into_iter().filter(|r| r.legend() == self).all(|r| crate::Road::ALL.contains(&r))
    }

    /// Position in `EVERY`, for saving and sending.
    pub fn index(self) -> u8 {
        self as u8
    }

    /// Unknown numbers become the default car.
    pub fn from_index(index: u8) -> Self {
        Self::EVERY.get(index as usize).copied().unwrap_or_default()
    }

    pub fn spec(self) -> CarSpec {
        let coupe = CarSpec {
            name: "Coupe",
            blurb: "Good at everything",
            half_width: 0.95,
            height: 1.28,
            half_length: 2.2,
            top_speed: 72.0,
            boost_top_speed: 95.0,
            push: 17.0,
            grip: 15.0,
            front: 0.5,
            balance: 1.14,
            hold: 0.71,
            punch: 1.30,
            diff: 0.70,
            springs: 11.0,
            power: 1.0,
            mass: 1.4,
            crash_speed: 20.0,
            special: false,
            cycle: None,
        };
        match self {
            CarKind::Coupe => coupe,
            CarKind::Muscle => CarSpec {
                name: "Muscle car",
                blurb: "Fastest in a line, lazy in the turns",
                half_width: 1.0,
                height: 1.35,
                half_length: 2.4,
                top_speed: 75.0,
                boost_top_speed: 99.0,
                push: 18.0,
                grip: 14.6,
                front: 0.54,
                balance: 1.11,
                hold: 0.73,
                punch: 1.55,
                diff: 0.75,
                springs: 9.0,
                power: 1.08,
                ..coupe
            },
            CarKind::Pickup => CarSpec {
                name: "Pickup",
                blurb: "Tough enough to shunt cars aside",
                half_width: 1.05,
                height: 1.85,
                half_length: 2.7,
                top_speed: 70.0,
                boost_top_speed: 91.0,
                push: 16.0,
                grip: 14.0,
                front: 0.56,
                balance: 1.14,
                hold: 0.71,
                punch: 1.35,
                diff: 0.60,
                springs: 8.0,
                power: 1.06,
                mass: 2.6,
                crash_speed: 24.0,
                ..coupe
            },
            CarKind::GolfCart => CarSpec {
                name: "Golf cart",
                blurb: "Tiny and nimble, but not fast",
                half_width: 0.65,
                height: 1.85,
                half_length: 1.3,
                top_speed: 60.0,
                boost_top_speed: 82.0,
                push: 20.0,
                grip: 19.0,
                front: 0.49,
                balance: 1.19,
                hold: 0.72,
                punch: 1.05,
                diff: 0.40,
                springs: 13.0,
                power: 1.08,
                mass: 0.5,
                crash_speed: 18.0,
                ..coupe
            },
            CarKind::IceCream => CarSpec {
                name: "Ice cream van",
                blurb: "Tall, tippy and surprisingly quick",
                half_width: 1.05,
                height: 2.6,
                half_length: 2.6,
                top_speed: 69.0,
                boost_top_speed: 98.0,
                push: 16.0,
                grip: 13.0,
                front: 0.52,
                balance: 1.17,
                hold: 0.71,
                punch: 1.20,
                diff: 0.50,
                springs: 6.0,
                power: 1.04,
                mass: 2.2,
                crash_speed: 22.0,
                ..coupe
            },
            CarKind::Police => CarSpec {
                name: "Police car",
                blurb: "Quick off the line, and it has a siren",
                half_width: 1.0,
                height: 1.45,
                half_length: 2.4,
                top_speed: 71.0,
                boost_top_speed: 93.0,
                push: 19.0,
                grip: 14.5,
                front: 0.53,
                balance: 1.14,
                hold: 0.72,
                punch: 1.40,
                diff: 0.70,
                springs: 10.0,
                crash_speed: 22.0,
                ..coupe
            },
            CarKind::Scooter => CarSpec {
                name: "Putter",
                blurb: "Two wheels and no doors. Fits where cars don't",
                half_width: 0.36,
                height: 1.6,
                half_length: 0.95,
                top_speed: 62.0,
                boost_top_speed: 84.0,
                push: 20.0,
                grip: 14.5,
                front: 0.45,
                balance: 1.10,
                hold: 0.72,
                punch: 1.35,
                diff: 1.0,
                springs: 12.0,
                power: 0.94,
                mass: 0.22,
                crash_speed: 16.0,
                cycle: Some(Cycle { base: 1.32, nimble: 8.5, steady: 55.0, pulls: 1.6, stoppie: 11.0, wheelie: 10.5, clings: 7.0, knobs: 0.0, springy: 0.0, stunt: Stunt { lifts: 11.5, digs: 11.0, falls: 7.5, tips: (0.52, 0.45), turns: (11.0, 4.6), saves: (0.70, 0.45), show: 0.7 } }),
                ..coupe
            },
            CarKind::Cruiser => CarSpec {
                name: "Mulligan",
                blurb: "Long, low and lazy. Hits that throw others off hardly wake it",
                half_width: 0.46,
                height: 1.53,
                half_length: 1.28,
                top_speed: 64.0,
                boost_top_speed: 84.0,
                push: 19.5,
                grip: 13.4,
                front: 0.45,
                balance: 1.10,
                hold: 0.72,
                punch: 1.20,
                diff: 1.0,
                springs: 7.0,
                power: 1.06,
                mass: 0.42,
                crash_speed: 21.0,
                special: true,
                cycle: Some(Cycle { base: 1.75, nimble: 5.6, steady: 48.0, pulls: 1.5, stoppie: 16.0, wheelie: 13.0, clings: 11.0, knobs: 0.0, springy: 0.0, stunt: Stunt { lifts: 6.2, digs: 7.6, falls: 5.2, tips: (0.80, 0.55), turns: (7.0, 3.6), saves: (0.80, 0.55), show: 1.3 } }),
                ..coupe
            },
            CarKind::Rocket => CarSpec {
                name: "The Shank",
                blurb: "Faster than anything, and rarely goes where you meant",
                half_width: 0.34,
                height: 1.5,
                half_length: 1.02,
                top_speed: 90.0,
                boost_top_speed: 108.0,
                push: 26.0,
                grip: 15.8,
                front: 0.45,
                balance: 1.10,
                hold: 0.72,
                punch: 2.0,
                diff: 1.0,
                springs: 14.0,
                power: 0.90,
                mass: 0.26,
                crash_speed: 14.0,
                special: true,
                cycle: Some(Cycle { base: 1.40, nimble: 9.6, steady: 80.0, pulls: 1.25, stoppie: 10.0, wheelie: 12.5, clings: 6.0, knobs: 0.0, springy: 0.0, stunt: Stunt { lifts: 9.5, digs: 11.0, falls: 5.0, tips: (0.72, 0.68), turns: (10.0, 5.0), saves: (0.65, 0.45), show: 1.0 } }),
                ..coupe
            },
            CarKind::DirtBike => CarSpec {
                name: "The Divot",
                blurb: "Sand, gravel and ramps are just more road",
                half_width: 0.37,
                height: 1.72,
                half_length: 1.12,
                top_speed: 57.0,
                boost_top_speed: 78.0,
                push: 23.5,
                grip: 14.0,
                front: 0.45,
                balance: 1.10,
                hold: 0.72,
                punch: 1.65,
                diff: 1.0,
                springs: 5.5,
                power: 0.96,
                mass: 0.22,
                crash_speed: 18.0,
                special: true,
                cycle: Some(Cycle { base: 1.46, nimble: 9.2, steady: 44.0, pulls: 1.4, stoppie: 12.0, wheelie: 9.5, clings: 9.0, knobs: 0.8, springy: 1.0, stunt: Stunt { lifts: 9.0, digs: 9.0, falls: 4.2, tips: (0.90, 0.62), turns: (16.0, 6.4), saves: (0.95, 0.70), show: 1.0 } }),
                ..coupe
            },
            // The sizes of these are those of the traffic they come from: see `Kind`.
            CarKind::Taxi => CarSpec {
                name: "Taxi",
                blurb: "Knows every shortcut, and the meter is running",
                half_width: 0.9,
                height: 1.45,
                top_speed: 71.0,
                boost_top_speed: 96.0,
                grip: 15.5,
                front: 0.53,
                balance: 1.14,
                hold: 0.71,
                punch: 1.35,
                diff: 0.65,
                springs: 8.5,
                special: true,
                ..coupe
            },
            CarKind::Dogleg => CarSpec {
                name: "The Dogleg",
                blurb: "Goes round every corner sideways, straights too",
                height: 1.27,
                half_length: 2.3,
                top_speed: 71.0,
                boost_top_speed: 95.0,
                grip: 14.5,
                front: 0.52,
                balance: 1.12,
                hold: 0.75,
                punch: 1.50,
                diff: 1.00,
                springs: 12.0,
                special: true,
                ..coupe
            },
            CarKind::Woodie => CarSpec {
                name: "Sandpiper",
                blurb: "A surf wagon. Corners like it is still catching waves",
                half_width: 0.95,
                height: 1.75,
                half_length: 2.5,
                top_speed: 70.0,
                boost_top_speed: 95.0,
                push: 16.5,
                grip: 13.8,
                front: 0.52,
                balance: 1.13,
                hold: 0.73,
                punch: 1.35,
                diff: 0.65,
                springs: 7.0,
                power: 1.06,
                mass: 1.7,
                crash_speed: 21.0,
                special: true,
                ..coupe
            },
            CarKind::Albatross => CarSpec {
                name: "The Albatross",
                blurb: "Built for one straight line. Everything else is a surprise",
                half_width: 0.95,
                height: 1.55,
                half_length: 4.6,
                top_speed: 74.0,
                boost_top_speed: 98.0,
                push: 16.0,
                grip: 13.5,
                front: 0.46,
                balance: 1.19,
                hold: 0.70,
                punch: 1.30,
                diff: 0.75,
                springs: 10.0,
                power: 1.06,
                mass: 2.2,
                crash_speed: 21.0,
                special: true,
                ..coupe
            },
            CarKind::Bogetta => CarSpec {
                name: "La Bogetta",
                blurb: "A tiny racer with a big lunch",
                half_width: 0.72,
                height: 1.12,
                half_length: 1.65,
                top_speed: 69.0,
                boost_top_speed: 91.0,
                push: 18.5,
                grip: 17.0,
                front: 0.49,
                balance: 1.14,
                hold: 0.73,
                punch: 1.30,
                diff: 0.60,
                springs: 14.0,
                power: 0.98,
                mass: 0.7,
                crash_speed: 18.0,
                special: true,
                ..coupe
            },
            CarKind::ShotCaller => CarSpec {
                name: "The Shot Caller",
                blurb: "Low, slow to turn, and it hops at the lights",
                half_width: 1.0,
                height: 1.3,
                half_length: 2.75,
                top_speed: 71.0,
                boost_top_speed: 95.0,
                push: 17.0,
                grip: 13.6,
                front: 0.53,
                balance: 1.14,
                hold: 0.72,
                punch: 1.35,
                diff: 0.65,
                springs: 7.0,
                power: 1.08,
                mass: 1.9,
                crash_speed: 22.0,
                special: true,
                ..coupe
            },
            // All of its pull is there at once, and then it runs out: nothing is quicker over the first 200 m,
            // and nearly everything is faster after a kilometer. The weight of the battery is at the back.
            CarKind::ChipShot => CarSpec {
                name: "The Chip Shot",
                blurb: "Wins every race, if the race is 200 meters long",
                half_width: 1.02,
                height: 1.45,
                half_length: 2.38,
                top_speed: 64.0,
                boost_top_speed: 87.0,
                push: 22.0,
                grip: 15.0,
                front: 0.44,
                balance: 1.17,
                hold: 0.72,
                punch: 1.5,
                diff: 0.90,
                springs: 9.5,
                power: 1.0,
                mass: 1.8,
                crash_speed: 20.0,
                special: true,
                ..coupe
            },
            CarKind::Sedan => CarSpec {
                name: "Family car",
                blurb: "It was somebody's this morning",
                half_width: 0.9,
                height: 1.45,
                top_speed: 66.0,
                boost_top_speed: 88.0,
                push: 14.0,
                grip: 13.0,
                front: 0.57,
                balance: 1.17,
                hold: 0.70,
                punch: 1.20,
                diff: 0.35,
                springs: 9.0,
                ..coupe
            },
            CarKind::Van => CarSpec {
                name: "Delivery van",
                blurb: "The parcels will be late",
                half_width: 1.0,
                height: 2.3,
                half_length: 2.7,
                top_speed: 64.0,
                boost_top_speed: 84.0,
                push: 13.0,
                grip: 12.0,
                front: 0.55,
                balance: 1.17,
                hold: 0.70,
                punch: 1.15,
                diff: 0.35,
                springs: 7.0,
                power: 1.04,
                mass: 2.4,
                crash_speed: 22.0,
                ..coupe
            },
            CarKind::Truck => CarSpec {
                name: "Truck",
                blurb: "Eighteen wheels and no hurry",
                half_width: 1.25,
                height: 3.8,
                half_length: 7.5,
                top_speed: 56.0,
                boost_top_speed: 70.0,
                push: 9.0,
                grip: 9.5,
                front: 0.5,
                balance: 1.19,
                hold: 0.70,
                punch: 1.05,
                diff: 0.50,
                springs: 5.0,
                power: 1.12,
                mass: 14.0,
                crash_speed: 27.0,
                ..coupe
            },
            CarKind::Bus => CarSpec {
                name: "Bus",
                blurb: "Slow, but knocks cars out of the way",
                half_width: 1.25,
                height: 3.0,
                half_length: 5.0,
                top_speed: 62.0,
                boost_top_speed: 78.0,
                push: 12.0,
                grip: 11.0,
                front: 0.46,
                balance: 1.19,
                hold: 0.70,
                punch: 1.10,
                diff: 0.50,
                springs: 5.0,
                power: 1.1,
                mass: 12.0,
                crash_speed: 25.0,
                ..coupe
            },
        }
    }
}
