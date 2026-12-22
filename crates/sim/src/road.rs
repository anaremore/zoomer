//! The shape of each course.
//!
//! Everything in the game is placed by distance along the road and across it, so
//! a bend is only a number here: how sharply the road turns at each point. Cars
//! have to steer to stay on it, and the ball flies straight on towards the
//! outside. Traffic follows its lane, so it needs no knowledge of bends.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Road {
    #[default]
    LongDrive,
    CoastBends,
    RoughSide,
}

/// Start, end (m) and radius (m, positive turns right).
type Bend = (f32, f32, f32);

const COAST: [Bend; 7] = [
    (250.0, 500.0, 300.0),
    (600.0, 800.0, -170.0),
    (860.0, 1040.0, 170.0),
    (1180.0, 1640.0, -400.0),
    (1740.0, 1890.0, 120.0),
    (1990.0, 2240.0, -260.0),
    (2340.0, 2520.0, 280.0),
];
/// City blocks: long straights, and corners that come in pairs.
const ROUGH: [Bend; 6] = [
    (380.0, 520.0, 110.0),
    (640.0, 780.0, -110.0),
    (1240.0, 1420.0, -130.0),
    (1760.0, 1890.0, 100.0),
    (1960.0, 2090.0, -100.0),
    (2300.0, 2480.0, 130.0),
];
/// Bends tighten and open out over this distance.
const EASE: f32 = 45.0;

impl Road {
    pub const ALL: [Road; 3] = [Road::LongDrive, Road::CoastBends, Road::RoughSide];

    /// Position in `ALL`, for saving and sending.
    pub fn index(self) -> u8 {
        self as u8
    }

    /// Unknown numbers become the default road.
    pub fn from_index(index: u8) -> Self {
        Self::ALL.get(index as usize).copied().unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Road::LongDrive => "Long Drive",
            Road::CoastBends => "Coast Bends",
            Road::RoughSide => "Rough Side",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Road::LongDrive => "Dead straight and flat out",
            Road::CoastBends => "Seven bends to drift through",
            Road::RoughSide => "City blocks by night. Bounce it off the plates",
        }
    }

    /// Target time in seconds, before strokes are added.
    pub fn par_time(self) -> f32 {
        match self {
            Road::LongDrive => 65.0,
            Road::CoastBends => 80.0,
            Road::RoughSide => 85.0,
        }
    }

    /// One over the radius at a distance along the road. Positive turns right.
    pub fn curvature(self, s: f32) -> f32 {
        let bends: &[Bend] = match self {
            Road::LongDrive => &[],
            Road::CoastBends => &COAST,
            Road::RoughSide => &ROUGH,
        };
        for &(start, end, radius) in bends {
            if s > start && s < end {
                let t = ((s - start).min(end - s) / EASE).min(1.0);
                return t * t * (3.0 - 2.0 * t) / radius;
            }
        }
        0.0
    }
}
