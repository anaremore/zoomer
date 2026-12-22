//! The shape of each course.
//!
//! Everything in the game is placed by distance along the road and across it, so
//! a bend is only a number here: how sharply the road turns at each point. Cars
//! have to steer to stay on it, and the ball flies straight on towards the
//! outside. Traffic follows its lane, so it needs no knowledge of bends.
//!
//! The barriers stand `HALF_ROAD` from the middle, except where a course opens up:
//! see `wall`. What lies between the edge line and the barrier is up to `ground`.

use std::sync::OnceLock;

use crate::{HALF_ROAD, Kind, ROUGH as SHOULDER, exact::Exact};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Road {
    #[default]
    LongDrive,
    CoastBends,
    RoughSide,
    BeachBoulevard,
}

/// What is under the wheels, from the best to the worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ground {
    Road,
    /// The boardwalk.
    Planks,
    /// Gravel beside the road.
    Gravel,
    Sand,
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
/// Along the sea front, round the cove and back to it. The turns add up to nothing, so the
/// sea stays on the right.
const BEACH: [Bend; 8] = [
    (320.0, 560.0, 420.0),
    (640.0, 1020.0, -460.0),
    (COVE, COVE + 150.0, -200.0),
    (COVE + 150.0, COVE + 405.0, 200.0),
    (COVE + 405.0, COVE_END, -200.0),
    (1760.0, 1960.0, 250.0),
    (2020.0, 2230.0, -260.0),
    (2300.0, 2480.0, 484.0),
];
/// Here the road swings inland around a cove, with nothing but sand in between. A
/// boardwalk runs dead straight across.
pub const COVE: f32 = 1110.0;
pub const COVE_END: f32 = COVE + 555.0;
/// Where the boardwalk leaves the road and joins it again, across the road.
const FORK: f64 = 10.0;
/// Meters of planks on the land side of its line, and on the side of the sea, where
/// there is a railing.
pub const PLANKS: (f32, f32) = (1.8, 3.0);
/// Bends tighten and open out over this distance.
const EASE: f32 = 45.0;

impl Road {
    pub const ALL: [Road; 4] = [Road::LongDrive, Road::CoastBends, Road::RoughSide, Road::BeachBoulevard];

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
            Road::BeachBoulevard => "Beach Boulevard",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Road::LongDrive => "Dead straight and flat out",
            Road::CoastBends => "Seven bends to drift through",
            Road::RoughSide => "City blocks by night. Bounce it off the plates",
            Road::BeachBoulevard => "Round the cove, or straight over the boardwalk",
        }
    }

    /// Target time in seconds, before strokes are added.
    pub fn par_time(self) -> f32 {
        match self {
            Road::LongDrive => 65.0,
            Road::CoastBends => 80.0,
            Road::RoughSide => 85.0,
            Road::BeachBoulevard => 75.0,
        }
    }

    /// One over the radius at a distance along the road. Positive turns right.
    pub fn curvature(self, s: f32) -> f32 {
        let bends: &[Bend] = match self {
            Road::LongDrive => &[],
            Road::CoastBends => &COAST,
            Road::RoughSide => &ROUGH,
            Road::BeachBoulevard => &BEACH,
        };
        for &(start, end, radius) in bends {
            if s > start && s < end {
                let t = ((s - start).min(end - s) / EASE).min(1.0);
                return t * t * (3.0 - 2.0 * t) / radius;
            }
        }
        0.0
    }

    /// The car everybody is looking for on this course.
    pub fn legend(self) -> Kind {
        match self {
            Road::LongDrive | Road::CoastBends | Road::RoughSide => Kind::Taxi,
            Road::BeachBoulevard => Kind::Woodie,
        }
    }

    /// The boardwalk at a distance along the road: how far to the right it is, and which
    /// way it runs as seen from the road, in radians.
    pub fn boardwalk(self, s: f32) -> Option<(f32, f32)> {
        if self != Road::BeachBoulevard || !(COVE..COVE_END).contains(&s) {
            return None;
        }
        static LINE: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
        let line = LINE.get_or_init(|| {
            // Follows a straight line while the road turns away underneath it.
            const PARTS: usize = 16;
            let step = 1.0 / PARTS as f64;
            let (mut x, mut way) = (FORK, 0.0_f64);
            let mut line = Vec::new();
            for i in 0..=(COVE_END - COVE) as usize * PARTS {
                if i % PARTS == 0 {
                    line.push((x as f32, way as f32));
                }
                let bend = self.curvature(COVE + (i as f64 * step) as f32) as f64;
                x += f64::from((way as f32).tangent()) * (1.0 - bend * x) * step;
                way -= bend * step;
            }
            line
        });
        let at = s - COVE;
        let i = (at as usize).min(line.len() - 2);
        let (a, b, t) = (line[i], line[i + 1], at - i as f32);
        Some((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
    }

    /// The barrier on one side (-1 or 1): how far from the middle it is, and which way it
    /// runs as seen from the road, in radians.
    pub fn wall(self, side: f32, s: f32) -> (f32, f32) {
        if side > 0.0 {
            if let Some((x, way)) = self.boardwalk(s) {
                let edge = x + PLANKS.1 / way.cosine();
                if edge > HALF_ROAD {
                    return (edge, way);
                }
            }
        }
        (HALF_ROAD, 0.0)
    }

    /// Keeps a place this far away from the barriers.
    pub fn keep_in(self, x: f32, s: f32, room: f32) -> f32 {
        x.clamp(room - HALF_ROAD, self.wall(1.0, s).0 - room)
    }

    /// Whether the sides of the road are sand.
    pub fn is_sandy(self) -> bool {
        self == Road::BeachBoulevard
    }

    pub fn ground(self, x: f32, s: f32) -> Ground {
        if x.abs() <= SHOULDER {
            return Ground::Road;
        }
        if x > 0.0 {
            if let Some((line, way)) = self.boardwalk(s) {
                if (x - line) * way.cosine() > -PLANKS.0 {
                    return Ground::Planks;
                }
            }
        }
        if self.is_sandy() { Ground::Sand } else { Ground::Gravel }
    }

    /// The worst of what is under a car's wheels.
    pub fn under(self, x: f32, s: f32, half_width: f32) -> Ground {
        let half = half_width * 0.5;
        self.ground(x - half, s).max(self.ground(x + half, s))
    }

    /// How much faster something there gets along the road than it moves: on the inside of
    /// a bend there is less way to go.
    pub fn gain(self, x: f32, s: f32) -> f32 {
        1.0 / (1.0 - self.curvature(s) * x).max(0.2)
    }
}

impl Ground {
    /// Share of the grip of dry asphalt.
    pub fn grip(self) -> f32 {
        match self {
            Ground::Road => 1.0,
            Ground::Planks => 0.92,
            Ground::Gravel => 0.8,
            Ground::Sand => 0.66,
        }
    }

    /// How hard it slows down a car at this speed, m/s^2.
    pub fn drag(self, speed: f32) -> f32 {
        match self {
            Ground::Road => 0.0,
            // They rattle and give.
            Ground::Planks => (speed - 45.0).max(0.0) * 0.12,
            Ground::Gravel => (speed - 18.0).max(0.0) * 1.2,
            Ground::Sand => (speed - 13.0).max(0.0) * 1.7,
        }
    }
}
