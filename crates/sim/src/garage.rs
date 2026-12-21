//! The cars players can pick. Every car trades something away, so none of them
//! is simply the best; the `garage_is_balanced` tests check that with the bot.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CarKind {
    #[default]
    Coupe,
    Muscle,
    Pickup,
    GolfCart,
    IceCream,
    Bus,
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
    /// Multiplies the ball's speed off the bumper.
    pub power: f32,
    /// A crash takes at least this closing speed and this much overlap.
    pub crash_speed: f32,
    pub crash_overlap: f32,
}

impl CarKind {
    pub const ALL: [CarKind; 6] = [
        CarKind::Coupe,
        CarKind::Muscle,
        CarKind::Pickup,
        CarKind::GolfCart,
        CarKind::IceCream,
        CarKind::Bus,
    ];

    /// Position in `ALL`, for saving and sending.
    pub fn index(self) -> u8 {
        self as u8
    }

    /// Unknown numbers become the default car.
    pub fn from_index(index: u8) -> Self {
        Self::ALL.get(index as usize).copied().unwrap_or_default()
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
            power: 1.0,
            crash_speed: 20.0,
            crash_overlap: 1.0,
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
                grip: 12.0,
                ..coupe
            },
            CarKind::Pickup => CarSpec {
                name: "Pickup",
                blurb: "Shrugs off knocks, hits hard",
                half_width: 1.05,
                height: 1.85,
                half_length: 2.7,
                top_speed: 70.0,
                boost_top_speed: 91.0,
                push: 16.0,
                grip: 14.0,
                power: 1.06,
                crash_speed: 24.0,
                crash_overlap: 1.25,
            },
            CarKind::GolfCart => CarSpec {
                name: "Golf cart",
                blurb: "Tiny and nimble, but not fast",
                half_width: 0.65,
                height: 1.85,
                half_length: 1.3,
                top_speed: 58.0,
                boost_top_speed: 80.0,
                push: 20.0,
                grip: 19.0,
                power: 1.08,
                crash_speed: 18.0,
                crash_overlap: 0.75,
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
                power: 1.04,
                crash_speed: 22.0,
                crash_overlap: 1.15,
            },
            CarKind::Bus => CarSpec {
                name: "Bus",
                blurb: "Slow to start, huge hits, barges through",
                half_width: 1.25,
                height: 3.0,
                half_length: 5.0,
                top_speed: 82.0,
                boost_top_speed: 98.0,
                push: 16.0,
                grip: 11.0,
                power: 1.1,
                crash_speed: 30.0,
                crash_overlap: 1.6,
            },
        }
    }
}
