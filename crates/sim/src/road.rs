//! The shape of each course.
//!
//! Everything in the game is placed by distance along the road and across it, so
//! a bend is only a number here: how sharply the road turns at each point. Cars
//! have to steer to stay on it, and the ball flies straight on towards the
//! outside. Traffic follows its lane, so it needs no knowledge of bends.
//!
//! Height is a number for each distance too. A road that passes over itself is no
//! special case: heights are measured from the road's own surface, and only a
//! `ceiling` tells the ball that there is another deck above it.

use crate::{COURSE_LENGTH, CarKind};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Road {
    #[default]
    LongDrive,
    CoastBends,
    RoughSide,
    MidnightSpiral,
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
/// Two street corners, twice round the spiral, and seven bends down the mountain.
const SPIRAL: [Bend; 9] = [
    (150.0, 312.8, 90.0),
    (422.8, 586.5, -85.0),
    (686.5, 1460.3, -58.0),
    (1530.3, 1737.7, 62.0),
    (1777.7, 1985.0, -60.0),
    (2025.0, 2227.1, 60.0),
    (2272.1, 2400.8, -80.0),
    (2420.8, 2595.7, 62.0),
    (2635.7, 2784.5, -85.0),
];
/// Start, end and how much higher the end is (m).
type Climb = (f32, f32, f32);
const SPIRAL_CLIMBS: [Climb; 2] = [(664.0, 1484.0, 29.0), (1545.0, 2830.0, -86.0)];
/// Where the ball runs on the smooth concrete of the spiral.
const SMOOTH: (f32, f32) = (690.0, 1460.0);
/// Where the upper deck of the spiral hangs over the lower one, and how high.
const UNDER: (f32, f32) = (636.0, 1128.0);
const HEADROOM: f32 = 10.4;
/// Bends tighten and open out over this distance.
const EASE: f32 = 45.0;

impl Road {
    pub const ALL: [Road; 4] = [Road::LongDrive, Road::CoastBends, Road::RoughSide, Road::MidnightSpiral];

    /// Position in `ALL`, for saving and sending.
    pub fn index(self) -> u8 {
        self as u8
    }

    /// Unknown numbers become the default road.
    pub fn from_index(index: u8) -> Self {
        Self::ALL.get(index as usize).copied().unwrap_or_default()
    }

    /// The legendary car that turns up in the traffic here on some nights, and nowhere else.
    pub fn legend(self) -> Option<CarKind> {
        match self {
            Road::MidnightSpiral => Some(CarKind::Dogleg),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Road::LongDrive => "Long Drive",
            Road::CoastBends => "Coast Bends",
            Road::RoughSide => "Rough Side",
            Road::MidnightSpiral => "Midnight Spiral",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Road::LongDrive => "Dead straight and flat out",
            Road::CoastBends => "Seven bends to drift through",
            Road::RoughSide => "City blocks by night. Bounce it off the plates",
            Road::MidnightSpiral => "Up the spiral, sideways down the mountain",
        }
    }

    /// Target time in seconds, before strokes are added.
    pub fn par_time(self) -> f32 {
        match self {
            Road::LongDrive => 65.0,
            Road::CoastBends => 80.0,
            Road::RoughSide => 85.0,
            Road::MidnightSpiral => 95.0,
        }
    }

    /// One over the radius at a distance along the road. Positive turns right.
    pub fn curvature(self, s: f32) -> f32 {
        let bends: &[Bend] = match self {
            Road::LongDrive => &[],
            Road::CoastBends => &COAST,
            Road::RoughSide => &ROUGH,
            Road::MidnightSpiral => &SPIRAL,
        };
        for &(start, end, radius) in bends {
            if s > start && s < end {
                let t = ((s - start).min(end - s) / EASE).min(1.0);
                return t * t * (3.0 - 2.0 * t) / radius;
            }
        }
        0.0
    }

    fn climbs(self) -> &'static [Climb] {
        match self {
            Road::LongDrive | Road::CoastBends | Road::RoughSide => &[],
            Road::MidnightSpiral => &SPIRAL_CLIMBS,
        }
    }

    /// Height of the road above the start, in meters.
    pub fn elevation(self, s: f32) -> f32 {
        // How far into an easing the climb has come, as a share of `EASE`.
        let eased = |t: f32| t * t * t - t * t * t * t / 2.0;
        let mut height = 0.0;
        for &(start, end, rise) in self.climbs() {
            let run = end - start - EASE;
            let into = ((s - start) / EASE).clamp(0.0, 1.0);
            let left = ((end - s) / EASE).clamp(0.0, 1.0);
            let steady = s.clamp(start + EASE, end - EASE) - start - EASE;
            let last = if s > end - EASE { 0.5 - eased(left) } else { 0.0 };
            height += rise / run * (EASE * eased(into) + steady + EASE * last);
        }
        height
    }

    /// Slope: meters up for each meter along.
    pub fn climb(self, s: f32) -> f32 {
        for &(start, end, rise) in self.climbs() {
            if s > start && s < end {
                let t = ((s - start).min(end - s) / EASE).min(1.0);
                return rise / (end - start - EASE) * t * t * (3.0 - 2.0 * t);
            }
        }
        0.0
    }

    /// How fast the slope changes: positive in a dip, negative over a crest.
    pub fn crest(self, s: f32) -> f32 {
        for &(start, end, rise) in self.climbs() {
            if s > start && s < end {
                let (from, to) = (s - start, end - s);
                let t = (from.min(to) / EASE).min(1.0);
                let way = if from < to { 1.0 } else { -1.0 };
                return way * rise / (end - start - EASE) * 6.0 * t * (1.0 - t) / EASE;
            }
        }
        0.0
    }

    /// Free height above the road where something hangs over it.
    pub fn ceiling(self, s: f32) -> Option<f32> {
        (self == Road::MidnightSpiral && s > UNDER.0 && s < UNDER.1).then_some(HEADROOM)
    }

    /// How much the ground slows a rolling ball, as a share of ordinary asphalt. The
    /// smooth deck of the spiral carries a well-hit ball all the way round.
    pub fn drag(self, s: f32) -> f32 {
        if self == Road::MidnightSpiral && s > SMOOTH.0 && s < SMOOTH.1 { 0.55 } else { 1.0 }
    }

    /// The rain gutter of a bend: slow balls roll on at this speed until the road is
    /// straight again, where there is room for a good swing at them.
    pub fn flow(self, s: f32) -> Option<f32> {
        (self == Road::MidnightSpiral && s < COURSE_LENGTH && self.curvature(s).abs() > 0.001).then_some(17.0)
    }

    /// Smooth walls that turn the ball along the road instead of stopping it.
    pub fn guides(self) -> bool {
        self == Road::MidnightSpiral
    }

    /// What a clean drift is worth here, and whether sliding along a wall pays too.
    pub fn drift_style(self) -> (f32, bool) {
        if self == Road::MidnightSpiral { (1.5, true) } else { (1.0, false) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slopes_add_up_to_heights() {
        for road in Road::ALL {
            let mut height = road.elevation(-300.0);
            for i in 0..36_000 {
                let s = -300.0 + i as f32 * 0.1;
                let (slope, next) = (road.climb(s + 0.05), road.elevation(s + 0.1));
                height += slope * 0.1;
                assert!((height - next).abs() < 0.05, "{road:?} at {s}: {height} or {next}");
                let change = (road.climb(s + 0.1) - road.climb(s)) / 0.1;
                assert!((change - road.crest(s + 0.05)).abs() < 2e-4, "{road:?} at {s}");
            }
        }
        assert_eq!(Road::CoastBends.elevation(1234.5), 0.0);
        assert!((Road::MidnightSpiral.elevation(3000.0) + 57.0).abs() < 0.01);
    }

    /// The road may cross itself on the map, but never come near itself in the world.
    #[test]
    fn the_spiral_passes_over_itself_with_room_to_spare() {
        for road in Road::ALL {
            let (mut x, mut y, mut heading) = (0.0_f32, 0.0_f32, 0.0_f32);
            let places: Vec<[f32; 4]> = (-450..3300)
                .map(|s| {
                    heading += road.curvature(s as f32 - 0.5);
                    (x, y) = (x + heading.sin(), y + heading.cos());
                    [x, y, road.elevation(s as f32), s as f32]
                })
                .collect();
            for (i, a) in places.iter().enumerate() {
                for b in places[..i.saturating_sub(90)].iter().step_by(2) {
                    let apart = (a[0] - b[0]).hypot(a[1] - b[1]);
                    let above = a[2] - b[2];
                    assert!(apart > 32.0 || above > HEADROOM + 1.3, "{road:?}: {} and {}", a[3], b[3]);
                    if apart < 20.0 {
                        assert!(road.ceiling(b[3]).is_some(), "{} is over {}", a[3], b[3]);
                    }
                }
            }
        }
    }
}
