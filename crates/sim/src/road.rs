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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    const BEACH: Road = Road::BeachBoulevard;

    /// A car on its own on a road.
    fn alone(road: Road, kind: CarKind, x: f32, s: f32, speed: f32) -> World {
        let mut w = World::with_mode(1, 500.0, Mode::Race).with_car(kind).with_road(road);
        w.phase = Phase::Playing;
        w.traffic.vehicles.iter_mut().for_each(|v| (v.speed, v.start) = (0.0, 0));
        w.loose.clear();
        w.slots.fill(0);
        (w.car.x, w.car.s, w.car.speed) = (x, s, speed);
        w
    }

    #[test]
    fn every_course_ends_with_a_straight_and_keeps_its_direction() {
        for road in Road::ALL {
            assert!((COURSE_LENGTH as i32 - 170..COURSE_LENGTH as i32 + 100).all(|s| road.curvature(s as f32) == 0.0));
        }
        let turned: f32 = (0..3000).map(|s| BEACH.curvature(s as f32)).sum();
        assert!(turned.abs() < 0.03, "{turned}");
    }

    /// Straight as seen from above, with sand between it and the road.
    #[test]
    fn the_boardwalk_runs_straight_across_the_cove() {
        // The road from above: heading, right and ahead.
        let (mut heading, mut x, mut z) = (0.0_f64, 0.0_f64, 0.0_f64);
        let mut widest = 0.0_f32;
        for i in 0..(COVE_END - COVE) as usize * 20 {
            let s = COVE + i as f32 / 20.0;
            let (line, way) = BEACH.boardwalk(s).unwrap();
            let there = (x + f64::from((heading as f32).cosine()) * line as f64, heading + way as f64);
            assert!((there.0 - 10.0).abs() < 0.3 && there.1.abs() < 0.01, "at {s}: {there:?}");
            assert!(BEACH.gain(line + PLANKS.1, s) < 2.6, "at {s}");
            widest = widest.max(line);
            heading += BEACH.curvature(s) as f64 / 20.0;
            x += f64::from((heading as f32).sine()) / 20.0;
            z += f64::from((heading as f32).cosine()) / 20.0;
        }
        assert!(widest > 60.0 && z < 530.0, "{widest} {z}");
        assert!(BEACH.boardwalk(COVE - 1.0).is_none() && BEACH.boardwalk(COVE_END).is_none());
        let last = BEACH.boardwalk(COVE_END - 0.01).unwrap();
        assert!((last.0 - 10.0).abs() < 0.2 && last.1.abs() < 0.01, "{last:?}");
        // The barrier never jumps.
        let edges: Vec<f32> = (10_000..18_000).map(|s| BEACH.wall(1.0, s as f32 / 10.0).0).collect();
        assert!(edges.windows(2).all(|e| (e[0] - e[1]).abs() < 0.1));
        assert_eq!(BEACH.ground(40.0, COVE + 277.0), Ground::Sand);
    }

    #[test]
    fn sand_slows_cars_and_balls_more_than_gravel() {
        let after = |road: Road| {
            let mut w = alone(road, CarKind::Coupe, 12.0, 100.0, 60.0);
            let mut ball = Ball { vel: Vec3 { x: 0.0, y: 0.0, s: 40.0 }, teed: false, ..Ball::resting_at(12.0, 100.0) };
            for _ in 0..240 {
                w.step(Input { throttle: 1.0, ..Input::default() }, &mut Vec::new());
                ball.step(road, DT);
            }
            (w.car.speed, ball.vel.s)
        };
        let (gravel, sand) = (after(Road::LongDrive), after(BEACH));
        assert!(sand.0 < gravel.0 - 5.0 && sand.1 < gravel.1 - 7.0, "{gravel:?} {sand:?}");
        // Nobody gets stuck in it either.
        let mut w = alone(BEACH, CarKind::Bus, 45.0, COVE + 277.0, 0.0);
        for _ in 0..960 {
            w.step(Input { throttle: 1.0, steer: -0.2, ..Input::default() }, &mut Vec::new());
        }
        assert!(w.car.speed > 9.0, "{:?}", w.car);
    }

    /// Drives through the cove by one of the two ways, `off` meters beside the middle of
    /// the boards or of the road. Returns the seconds it took.
    fn cross(kind: CarKind, boards: bool, off: f32) -> f32 {
        let start = COVE - 60.0;
        let mut w = alone(BEACH, kind, if boards { 10.0 + off } else { off }, start, kind.spec().top_speed * 0.93);
        while w.car.s < COVE_END + 40.0 {
            let car = &w.car;
            let bend = BEACH.curvature(car.s);
            let (x, way, rate) = match BEACH.boardwalk(car.s) {
                Some((x, way)) => (x + off, way, 0.0),
                None => (10.0 + off, 0.0, bend * car.speed),
            };
            let to = way + ((x - car.x) * way.cosine() * 0.04).clamp(-0.3, 0.3);
            let steer = car.steer_for((to - car.yaw) * 4.0 + rate);
            let over = Input { steer, throttle: 1.0, ..Input::default() };
            let input = if boards { over } else { Input { boost: false, ..bot::drive(&w) } };
            w.step(input, &mut Vec::new());
            assert!(w.clock < 40.0, "{kind:?} {boards} {off}: {:?}", w.car);
        }
        w.clock
    }

    #[test]
    fn the_boardwalk_pays_only_for_those_who_stay_on_it() {
        for kind in CarKind::GARAGE {
            // The computer is not always tidy, so its best way round counts.
            let road = [-3.0, 0.0, 3.0, 6.0].map(|x| cross(kind, false, x)).into_iter().fold(f32::MAX, f32::min);
            let (clean, wide) = (cross(kind, true, 0.5), cross(kind, true, -4.0));
            println!("{kind:?}: road {road:.1} s, boardwalk {clean:.1} s, beside it {wide:.1} s");
            assert!((0.2..4.2).contains(&(road - clean)), "{kind:?}: {road} {clean}");
            assert!(wide > road + 1.0, "{kind:?}: {road} {wide}");
        }
    }

    /// Whatever ends up on the beach stays inside, and a ball there comes back to the road.
    #[test]
    fn nothing_leaves_the_beach() {
        for i in 0..400 {
            let r = |n: f32| ((i as f32 * 12.9898 + n * 78.233).sine() * 43758.547).fract().abs();
            let s = COVE - 100.0 + r(1.0) * 500.0;
            let vel = Vec3 { x: (r(2.0) - 0.3) * 60.0, y: r(3.0) * 12.0, s: (r(4.0) - 0.2) * 90.0 };
            let mut ball = Ball { vel, teed: false, ..Ball::resting_at(0.0, s) };
            for _ in 0..240 * 20 {
                ball.step(BEACH, DT);
                let edge = BEACH.wall(1.0, ball.pos.s).0;
                assert!(ball.pos.x > -HALF_ROAD && ball.pos.x < edge && ball.pos.s.is_finite(), "{ball:?}");
            }
            assert!(ball.pos.x < HALF_ROAD && ball.vel.x.long_side(ball.vel.s) < 5.0, "{ball:?}");
            let mut w = alone(BEACH, CarKind::Pickup, 5.0, s, 60.0);
            w.car.yaw = r(5.0) * 1.2;
            for _ in 0..1200 {
                w.step(Input { throttle: 1.0, steer: r(6.0) * 0.4, ..Input::default() }, &mut Vec::new());
                let edge = BEACH.wall(1.0, w.car.s).0;
                assert!(w.car.x.abs() < edge && w.car.speed.abs() < 110.0, "{:?}", w.car);
            }
        }
    }
}
