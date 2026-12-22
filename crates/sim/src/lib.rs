//! Game rules for one straight golf course. No rendering, no clocks, no
//! randomness beyond the course seed, so a bot can play it in tests.
//!
//! Coordinates: `x` is across the road (right is positive), `y` is up and `s`
//! is distance along the road, all in meters. Speeds are in m/s. Heights and speeds
//! upwards are measured from the road's surface, also where it climbs.

mod bodies;
pub mod bot;
mod car;
mod check;
pub mod exact;
mod foot;
mod garage;
mod hops;
mod input;
mod pit;
#[cfg(test)]
mod proof;
mod record;
mod road;
mod shared;
mod squeeze;

use exact::Exact;
pub use bodies::{Body, Empty, Loose};
pub use car::{Car, LOCK, TOP_GEAR};
pub use hops::{Deck, Plate};
pub use foot::{Act, ENTER_SECONDS, FIX_SECONDS, JOG, REACH, RUN, SLOW_ENOUGH, Walker, door};
pub use garage::{CarKind, CarSpec};
pub use pit::{Fall, LIP, over_hole};
pub use record::{MOST_BYTES, MOST_TICKS, Outcome, RULES, Recorder, Recording, Refused, SPACINGS, Setup};
pub use road::Road;
pub use shared::{Guest, Role};

/// Fixed steps per second.
pub const TICK_RATE: u32 = 240;
pub const DT: f32 = 1.0 / TICK_RATE as f32;
/// The same as `COUNTDOWN` and `INTRO`, in steps.
pub const COUNTDOWN_TICKS: u32 = 3 * TICK_RATE;
pub const INTRO_TICKS: u32 = 7 * TICK_RATE;
/// A match always has both, so this is the step at which it gets going.
pub const GO_TICK: u32 = INTRO_TICKS + COUNTDOWN_TICKS;

/// The left half of the lanes comes towards you, the right half goes your way.
pub const LANES: usize = 6;
pub const LANE_WIDTH: f32 = 3.7;
/// Barriers stand this far from the middle of the road.
pub const HALF_ROAD: f32 = 13.0;

pub const COURSE_LENGTH: f32 = 3000.0;
pub const PAR: u32 = 5;
pub const STROKE_SECONDS: f32 = 5.0;

/// Style points that take one stroke off, and how many can come off a course.
pub const STYLE_PER_STROKE: f32 = 2500.0;
pub const MAX_STYLE_STROKES: u32 = 3;
/// A combo ends after this long without another near miss.
pub const COMBO_SECONDS: f32 = 3.5;

pub const CRASH_SECONDS: f32 = 1.4;
/// Players are this much tougher to push around than their weight says.
const PLAYER_WEIGHT: f32 = 1.4;
/// Passing closer than this counts as a near miss.
const NEAR_MISS_GAP: f32 = 1.3;
/// Sliding closer to a wall than this is a wall pass, on courses that pay for it.
const WALL_GAP: f32 = 2.2;
const NO_WALL: (f32, f32, f32) = (0.0, 0.0, WALL_GAP);
const RESPAWN_SPEED: f32 = 48.0;

/// Past the edge line. No traffic here, but it slows cars, and slow balls end up in it.
pub const ROUGH: f32 = 11.3;
const ROUGH_SPEED: f32 = 18.0;
/// Where slow balls come to rest: beside the trucks in the right lane, on the line.
const GUTTER: f32 = 11.4;

pub const BALL_RADIUS: f32 = 0.8;
const GRAVITY: f32 = 14.0;
const ROLL_SLOWDOWN: f32 = 7.0;
const AIR_SLOWDOWN: f32 = 2.0;

pub const HOLE_HALF_SIZE: f32 = 3.5;
pub const HOLE_DEPTH: f32 = 2.8;
/// The ball skips over the hole above this speed.
pub const HOLE_MAX_SPEED: f32 = 34.0;
pub const FUNNEL_LENGTH: f32 = 70.0;
pub const BACKSTOP: f32 = COURSE_LENGTH + 30.0;
/// The ball starts here, in the fast lane going your way.
pub const TEE_X: f32 = LANE_WIDTH / 2.0;
/// The front row starts here. The next one is `ROW` further back.
pub const GRID: f32 = -180.0;
const ROW: f32 = 13.0;
/// Seconds from the first light to go, and of looking at the cars before that.
pub const COUNTDOWN: f32 = 3.0;
pub const INTRO: f32 = 7.0;
/// Nothing goes back past this point.
pub const ROAD_START: f32 = -260.0;
/// Nor the ball past this one, which leaves room to get behind it.
const BALL_START: f32 = ROAD_START + 70.0;
/// Balls faster than this skip over cars and vans.
const SKIP_SPEED: f32 = 24.0;
/// Traffic can't bat the ball back towards the tee faster than this, or than it
/// drives itself: some 60 m of rolling, a setback rather than a new round.
const KNOCK_BACK: f32 = 28.0;
/// Pushing the ball along counts as another stroke this often.
const STROKE_EVERY: f32 = 1.0;

/// Where each player starts: two by two, all with the same view of the road.
pub fn grid(slot: usize) -> (f32, f32) {
    (TEE_X + (slot % 2) as f32 * LANE_WIDTH, GRID - (slot / 2) as f32 * ROW)
}

/// Players in one match, each with a car of their own.
pub const PLAYERS: usize = 4;

pub fn lane_x(lane: usize) -> f32 {
    (lane as f32 - (LANES as f32 - 1.0) / 2.0) * LANE_WIDTH
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// -1 (left) to 1 (right).
    pub steer: f32,
    pub throttle: f32,
    pub brake: f32,
    pub boost: bool,
    pub lob: bool,
    /// Locks the back wheels.
    pub handbrake: bool,
    /// True for the one step in which a gear was asked for.
    pub shift_up: bool,
    pub shift_down: bool,
    /// The driver changes gear.
    pub manual: bool,
    /// The front wheels follow the steering exactly, with no help in slides.
    pub raw_steering: bool,
    /// True for the one step in which the player wants to get out or in.
    pub door: bool,
    /// On foot: which way to go, across and along the road, at most 1 long.
    pub walk: (f32, f32),
    pub run: bool,
    pub jump: bool,
    /// Held to repair the car.
    pub fix: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub s: f32,
}

// ---------------------------------------------------------------- Traffic

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Car,
    Van,
    Truck,
    /// One on every course. Whoever finishes in it may keep it.
    Taxi,
    /// The legendary car of a course: see `Road::legend`.
    Legend(CarKind),
    /// A player's own car, which is only on the road once they have got out of it.
    Own(CarKind),
}

impl Kind {
    /// Half width, full height, half length.
    pub fn size(self) -> (f32, f32, f32) {
        match self {
            Kind::Car | Kind::Taxi => (0.9, 1.45, 2.2),
            Kind::Van => (1.0, 2.3, 2.7),
            Kind::Truck => (1.25, 3.8, 7.5),
            Kind::Own(car) | Kind::Legend(car) => {
                let spec = car.spec();
                (spec.half_width, spec.height, spec.half_length)
            }
        }
    }

    /// Tonnes.
    pub fn mass(self) -> f32 {
        match self {
            Kind::Car | Kind::Taxi => 1.4,
            Kind::Van => 2.4,
            Kind::Truck => 14.0,
            Kind::Own(car) | Kind::Legend(car) => car.spec().mass,
        }
    }

    /// What it drives like with a player in it.
    pub fn car(self) -> CarKind {
        match self {
            Kind::Car => CarKind::Sedan,
            Kind::Van => CarKind::Van,
            Kind::Truck => CarKind::Truck,
            Kind::Taxi => CarKind::Taxi,
            Kind::Own(car) | Kind::Legend(car) => car,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    pub kind: Kind,
    pub x: f32,
    /// Negative for oncoming traffic.
    pub speed: f32,
    /// For a player's own car this is the number of its paint.
    pub color: u32,
    /// Position at time zero, in `UNITS` from the start of the loop.
    pub start: i64,
}

/// Traffic positions are whole numbers of 1/61440 m, and time is rounded to
/// 1/61440 s, so they are exact, never drift and match on every platform.
const UNITS: i64 = TICK_RATE as i64 * 256;

/// Traffic is a pure function of seed and time, which is what lets every
/// player see the same road without sending vehicles over the network.
#[derive(Clone, Debug)]
pub struct Traffic {
    pub vehicles: Vec<Vehicle>,
    /// Whether there is a hole in the road to go round.
    pub hole: bool,
}

const LOOP_START: f32 = -900.0;
const LOOP_LENGTH: f32 = COURSE_LENGTH + 2400.0;
const LANE_SPEEDS: [f32; LANES] = [-23.0, -27.0, -31.0, 31.0, 27.0, 23.0];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

impl Traffic {
    /// `spacing` is the average distance between vehicles in one lane.
    pub fn new(seed: u64, spacing: f32) -> Self {
        let mut rng = Rng(seed);
        let mut vehicles = Vec::new();
        for lane in 0..LANES {
            let count = (LOOP_LENGTH / spacing) as usize;
            let slot = LOOP_LENGTH / count as f32;
            for i in 0..count {
                let truck_chance = if LANE_SPEEDS[lane].abs() < 30.0 { 0.24 } else { 0.05 };
                let roll = rng.next();
                let kind = if roll < truck_chance {
                    Kind::Truck
                } else if roll < truck_chance + 0.2 {
                    Kind::Van
                } else {
                    Kind::Car
                };
                // Everyone in a lane shares a speed and stays in their own slot,
                // so vehicles can never overlap.
                let room = (slot - 2.0 * Kind::Truck.size().2 - 6.0).max(0.0);
                vehicles.push(Vehicle {
                    kind,
                    x: lane_x(lane),
                    speed: LANE_SPEEDS[lane],
                    color: (rng.next() * 1000.0) as u32,
                    start: ((i as f32 * slot + rng.next() * room) as f64 * UNITS as f64) as i64,
                });
            }
        }
        // The one everybody is looking for: going your way, a little down the road.
        let taxi = vehicles
            .iter()
            .enumerate()
            .filter(|(_, v)| v.kind == Kind::Car && v.speed > 0.0)
            .min_by_key(|(_, v)| (v.start - ((700.0 - LOOP_START) as i64 + (seed % 7) as i64 * 60) * UNITS).abs())
            .map(|(i, _)| i);
        if let Some(i) = taxi {
            vehicles[i].kind = Kind::Taxi;
        }
        Self { vehicles, hole: false }
    }

    /// Lets the legendary car of a road take the place of an ordinary one, in about two
    /// rounds out of three and somewhere else each time.
    pub fn invite(&mut self, road: Road) {
        let Some(car) = road.legend() else { return };
        if self.vehicles.iter().any(|v| matches!(v.kind, Kind::Legend(_))) {
            return;
        }
        // The starts are as random as the seed, and the same for everyone.
        let mut rng = Rng(self.vehicles.iter().fold(7, |h, v| h.rotate_left(5) ^ v.start as u64));
        let (comes, place) = (rng.next() < 0.67, 300.0 + rng.next() * 1500.0 - LOOP_START);
        let near = |v: &Vehicle| (v.start - (place * UNITS as f32) as i64).abs();
        let ordinary = self.vehicles.iter_mut().filter(|v| v.kind == Kind::Car && v.speed > 0.0);
        if let Some(v) = ordinary.min_by_key(|v| near(v)).filter(|_| comes) {
            (v.kind, v.color) = (Kind::Legend(car), 0);
        }
    }

    pub fn position(&self, index: usize, time: f32) -> f32 {
        let v = &self.vehicles[index];
        let time = (time as f64 * UNITS as f64).round();
        let moved = v.start + (v.speed as f64 * time).round() as i64;
        let along = moved.rem_euclid(LOOP_LENGTH as i64 * UNITS);
        LOOP_START + (along as f64 / UNITS as f64) as f32
    }
}

// ------------------------------------------------------------------- Ball

#[derive(Clone, Copy, Debug, Default)]
pub struct Ball {
    pub pos: Vec3,
    pub vel: Vec3,
    /// Sideways pull from spin, m/s^2. Fades as it flies.
    pub curl: f32,
    /// Waiting for its first hit: it stays put and traffic leaves it alone.
    pub teed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BallEvent {
    None,
    Holed,
    /// Reached the hole too fast.
    Skipped,
    Barrier,
}

impl Ball {
    pub fn resting_at(x: f32, s: f32) -> Self {
        Self { pos: Vec3 { x, y: BALL_RADIUS, s }, vel: Vec3::default(), curl: 0.0, teed: true }
    }

    pub fn on_ground(&self) -> bool {
        self.pos.y <= BALL_RADIUS + 0.02
    }

    fn step(&mut self, road: Road, dt: f32) -> BallEvent {
        let mut event = BallEvent::None;
        if self.teed {
            return event;
        }
        let grounded = self.on_ground() && self.vel.y.abs() < 0.5;
        let slowdown = if grounded { ROLL_SLOWDOWN * road.drag(self.pos.s) } else { AIR_SLOWDOWN } * dt;
        self.vel.s -= self.vel.s.clamp(-slowdown, slowdown);
        if grounded {
            self.vel.s -= GRAVITY * road.climb(self.pos.s) * dt;
            if let Some(flow) = road.flow(self.pos.s)
                && self.vel.s < flow
            {
                self.vel.s = (self.vel.s + ROLL_SLOWDOWN * 1.5 * dt).min(flow);
            }
            self.vel.x *= (-0.9 * dt).exponential();
            // A gutter that carries the ball along has to hold it through the bend.
            let (slow, pull) = if road.flow(self.pos.s).is_some() { (24.0, 8.0) } else { (10.0, 4.0) };
            let to_hole = COURSE_LENGTH - self.pos.s;
            if to_hole < FUNNEL_LENGTH {
                self.vel.x += (-self.pos.x * 3.0 - self.vel.x * 2.0) * dt;
                if to_hole < -HOLE_HALF_SIZE {
                    // The green slopes back down to the hole.
                    self.vel.s -= 10.0 * dt;
                }
            } else if self.vel.s.abs() < slow {
                // The road slopes, so slow balls roll out of traffic to your side, and
                // settle where a car can still get a good run at them.
                let off = GUTTER - self.pos.x;
                self.vel.x += ((off * 3.0).clamp(-pull, pull) - self.vel.x * 0.8) * dt;
            }
        } else {
            self.vel.y -= GRAVITY * dt;
        }
        self.vel.x += self.curl * dt;
        self.curl *= 1.0 - 0.9 * dt;
        // It moves in a straight line, so a bending road turns away underneath it.
        let bend = road.curvature(self.pos.s);
        let along = self.vel.s / (1.0 - bend * self.pos.x);
        let before = (self.pos.y, self.pos.s);
        let (x, s) = (self.vel.x, self.vel.s);
        self.vel.x -= bend * s * along * dt;
        self.vel.s += bend * x * along * dt;
        // The road falls away under it past a crest, and comes up to meet it in a dip.
        self.vel.y -= road.crest(self.pos.s) * along * along * dt;
        self.pos.x += self.vel.x * dt;
        self.pos.y += self.vel.y * dt;
        self.pos.s += along * dt;

        if self.pos.y < BALL_RADIUS {
            self.pos.y = BALL_RADIUS;
            self.vel.y = if self.vel.y < -3.0 { -self.vel.y * 0.45 } else { 0.0 };
        }
        hops::step(road, self, before);
        if let Some(top) = road.ceiling(self.pos.s)
            && self.pos.y > top - BALL_RADIUS
        {
            self.pos.y = top - BALL_RADIUS;
            self.vel.y = -self.vel.y.abs() * 0.4;
        }
        let edge = HALF_ROAD - BALL_RADIUS;
        if self.pos.x.abs() > edge {
            self.pos.x = self.pos.x.clamp(-edge, edge);
            self.curl = 0.0;
            if self.vel.x * self.pos.x > 0.0 {
                if self.vel.x.abs() > 2.0 {
                    event = BallEvent::Barrier;
                }
                if road.guides() && self.vel.s.abs() > self.vel.x.abs() * 0.5 {
                    let speed = self.vel.x.long_side(self.vel.s);
                    self.vel.x *= -0.35;
                    let along = ((speed * 0.97).squared() - self.vel.x.squared()).max(0.0).sqrt();
                    self.vel.s = along.max(self.vel.s.abs()).signed_like(self.vel.s);
                } else {
                    self.vel.x *= -0.6;
                }
            }
        }
        if self.pos.s < BALL_START {
            self.pos.s = BALL_START;
            // Back into play, so nobody has to get behind it here.
            self.vel.s = (self.vel.s.abs() * 0.5).max(14.0);
        }
        if self.pos.s > BACKSTOP - BALL_RADIUS {
            self.pos.s = BACKSTOP - BALL_RADIUS;
            self.vel.s = -self.vel.s.abs() * 0.3;
        }
        let over_hole = (self.pos.s - COURSE_LENGTH).abs() < HOLE_HALF_SIZE
            && self.pos.x.abs() < HOLE_HALF_SIZE
            && self.pos.y < BALL_RADIUS + 0.6;
        if over_hole {
            event = if self.vel.s.abs() < HOLE_MAX_SPEED {
                BallEvent::Holed
            } else {
                BallEvent::Skipped
            };
        }
        event
    }

    /// Bounces off a moving box. Returns the strength of the contact.
    fn collide(&mut self, x: f32, s: f32, speed: f32, kind: Kind) -> f32 {
        let (hw, h, hl) = kind.size();
        let nearest = Vec3 {
            x: self.pos.x.clamp(x - hw, x + hw),
            y: self.pos.y.clamp(0.0, h),
            s: self.pos.s.clamp(s - hl, s + hl),
        };
        let d = Vec3 {
            x: self.pos.x - nearest.x,
            y: self.pos.y - nearest.y,
            s: self.pos.s - nearest.s,
        };
        let dist2 = d.x * d.x + d.y * d.y + d.s * d.s;
        if dist2 >= BALL_RADIUS * BALL_RADIUS {
            return 0.0;
        }
        let (n, depth) = if dist2 > 1e-6 {
            let dist = dist2.sqrt();
            (Vec3 { x: d.x / dist, y: d.y / dist, s: d.s / dist }, BALL_RADIUS - dist)
        } else {
            // Center is inside the box: leave by the roof.
            (Vec3 { x: 0.0, y: 1.0, s: 0.0 }, h - self.pos.y + BALL_RADIUS)
        };
        self.pos.x += n.x * depth;
        self.pos.y += n.y * depth;
        self.pos.s += n.s * depth;
        let along = self.vel.x * n.x + self.vel.y * n.y + (self.vel.s - speed) * n.s;
        if along < 0.0 {
            let before = self.vel.s;
            let j = -1.55 * along;
            self.vel.x += n.x * j;
            self.vel.y += n.y * j;
            self.vel.s += n.s * j;
            if before.abs() > SKIP_SPEED && kind != Kind::Truck && n.s.abs() > 0.8 {
                // A fast ball skips over the roof. Trucks are too tall: lob those.
                self.pos.y = h + BALL_RADIUS;
                self.vel = Vec3 { x: self.vel.x * 0.5, y: 5.0, s: before * 0.85 };
                return -along;
            }
            // Bumpers knock the ball aside, towards the shoulder where traffic
            // leaves it alone, rather than batting it back or carrying it off.
            if n.s.abs() > 0.8 {
                let side = if self.pos.x < x { -1.0 } else { 1.0 };
                self.vel.x = side * (self.vel.x * side).max(7.0);
                self.vel.s = speed * 0.35 - (before - speed) * 0.15;
            }
            self.vel.s = self.vel.s.max(before.min(speed).min(-KNOCK_BACK));
        }
        -along.min(0.0)
    }
}

/// Ball against car, as two solid objects: where they touch decides where the
/// ball goes, and how fast they meet decides how hard. `None` if they don't touch,
/// otherwise the ball afterwards and the speed they met at.
pub fn touch(car: &Car, ball: &Ball, lob: bool) -> Option<(Ball, f32)> {
    if car.fall.caught() {
        return None;
    }
    let spec = car.kind.spec();
    // Work in the car's own frame: right, up, forward.
    let (sin, cos) = car.heading().sine_cosine();
    let local = |x: f32, s: f32| (x * cos - s * sin, x * sin + s * cos);
    let (right, forward) = local(ball.pos.x - car.x, ball.pos.s - car.s);
    let on_box = (
        right.clamp(-spec.half_width, spec.half_width),
        ball.pos.y.clamp(0.2, spec.height),
        forward.clamp(-spec.half_length, spec.half_length),
    );
    let gap = [right - on_box.0, ball.pos.y - on_box.1, forward - on_box.2];
    let length = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let distance = length(gap);
    if distance >= BALL_RADIUS {
        return None;
    }
    let normal = if distance > 1e-3 {
        gap.map(|v| v / distance)
    } else {
        // Its center is inside the car: leave through the roof.
        [0.0, 1.0, 0.0]
    };
    let depth = BALL_RADIUS - distance;

    // Speed of the bodywork where they touch, including the swing of a slide.
    let (car_right, car_forward) = local(car.velocity_x(), car.velocity_s());
    let car_right = car_right + car.spin * on_box.2;
    let car_forward = car_forward - car.spin * on_box.0;
    let (ball_right, ball_forward) = local(ball.vel.x, ball.vel.s);
    let mut v = [ball_right - car_right, ball.vel.y, ball_forward - car_forward];
    let meeting = -(v[0] * normal[0] + v[1] * normal[1] + v[2] * normal[2]);

    let mut curl = ball.curl;
    if meeting > 0.0 {
        let mut push = normal;
        if normal[1] < 0.75 {
            // Mostly along the line through both middles, so every bit of offset
            // on the bumper changes the angle. This is what makes aiming possible.
            let line = [right, ball.pos.y - 0.55, forward];
            let size = length(line).max(0.1);
            let lift = if lob { 0.55 } else { 0.05 };
            push = [0, 1, 2].map(|i| normal[i] * 0.35 + line[i] / size * 0.65);
            push[1] = push[1].max(0.0) + lift;
            let size = length(push);
            push = push.map(|v| v / size);
        }
        // Gentle touches push the ball; harder ones spring it away.
        let spring = 1.0 + 0.5 * (meeting / 12.0).min(1.0);
        let power = if lob { 0.72 } else { 1.0 };
        let j = meeting * spring * power * spec.power;
        // Whatever slides across the bumper goes into spin.
        let across = v[0] - normal[0] * -meeting;
        curl = (across * cos * 0.25).clamp(-9.0, 9.0);
        v = [0, 1, 2].map(|i| v[i] + push[i] * j);
    }
    let world = |right: f32, forward: f32| (right * cos + forward * sin, forward * cos - right * sin);
    let (vx, vs) = world(v[0] + car_right, v[2] + car_forward);
    let (dx, ds) = world(normal[0] * depth, normal[2] * depth);
    let pos = Vec3 {
        x: ball.pos.x + dx,
        y: ball.pos.y + normal[1] * depth,
        s: ball.pos.s + ds,
    };
    Some((Ball { pos, vel: Vec3 { x: vx, y: v[1], s: vs }, curl, teed: false }, meeting.max(0.0)))
}

/// The hit that will happen if the car keeps going as it is, within `seconds`.
pub fn upcoming_hit(car: &Car, ball: &Ball, road: Road, lob: bool, seconds: f32) -> Option<Ball> {
    let (mut car, mut ball) = (*car, *ball);
    let dt = 1.0 / 120.0;
    for _ in 0..(seconds / dt) as usize {
        if let Some((after, meeting)) = touch(&car, &ball, lob) {
            return (meeting > 1.0).then_some(after);
        }
        car.x += car.velocity_x() * dt;
        car.s += car.velocity_s() * dt / (1.0 - road.curvature(car.s) * car.x);
        ball.step(road, dt);
    }
    None
}

/// Where a shot would go with no traffic in the way. Ends when it stops.
pub fn predict(mut ball: Ball, road: Road, seconds: f32) -> (Vec<Vec3>, BallEvent) {
    let mut path = vec![ball.pos];
    let dt = 1.0 / 60.0;
    for i in 0..(seconds / dt) as usize {
        let event = ball.step(road, dt);
        if i % 3 == 0 {
            path.push(ball.pos);
        }
        if event == BallEvent::Holed {
            path.push(ball.pos);
            return (path, event);
        }
        if ball.on_ground() && ball.vel.s.abs() < 0.1 {
            break;
        }
    }
    path.push(ball.pos);
    (path, BallEvent::None)
}

/// Brings an angle into -pi..pi.
pub fn wrap(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).wrapped(TAU) - PI
}

// ------------------------------------------------------------------ World

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Ball struck, with the speed they met at.
    Hit(f32),
    /// The same for another player's ball. Costs nobody a stroke.
    HitOther(f32),
    BallTraffic(f32),
    BallBarrier,
    TooFast,
    Holed,
    /// Crossed the line in a race.
    Finished,
    Crash,
    /// Drove into the hole. Comes with a crash.
    FellIn,
    /// Survivable contact with traffic, with its strength in m/s.
    Bump(f32),
    /// Knocked a vehicle out of the way, with how much speed it gained in m/s.
    Rammed(f32),
    /// Two other vehicles ran into each other: one of them, and how hard.
    Pileup(u32, f32),
    Scrape,
    /// Near miss: how close (m) and the style points earned.
    NearMiss(f32, f32),
    /// Finished a drift cleanly: seconds and style points.
    Drift(f32, f32),
    /// Slid along a wall without touching it: how close (m) and style points.
    WallPass(f32, f32),
    /// Style took a stroke off.
    StyleStroke,
    /// The player got out, and whether that was at speed.
    GotOut(bool),
    /// The player sits in a car again.
    GotIn,
    /// Somebody else was quicker, or it drove off.
    Refused,
    /// The driver of this vehicle was thrown out of it.
    Evicted(u32),
    /// The player on foot was hit, with how fast that was.
    Thrown(f32),
    Jumped,
    /// The driver of this vehicle is held up and says so.
    Honk(u32),
    /// The car has taken too much and won't go any further.
    Disabled,
    Repaired,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Countdown, seconds left.
    Ready(f32),
    Playing,
    Done,
}

/// What players are trying to do on the course.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Get the ball in the hole. Time plus strokes, lowest wins.
    #[default]
    Golf,
    /// No ball: first car to the end of the course wins.
    Race,
}

#[derive(Debug)]
pub struct World {
    pub mode: Mode,
    /// Who decides what traffic does.
    pub role: Role,
    pub road: Road,
    pub traffic: Traffic,
    /// Steps taken so far. In multiplayer this follows the server's clock.
    pub tick: u32,
    /// `tick` in seconds. Worked out from it rather than added up, so it can't drift.
    pub time: f32,
    /// Steps since the start of play, and the same in seconds.
    pub played: u32,
    pub clock: f32,
    pub phase: Phase,
    /// The step at which play starts.
    go: u32,
    pub car: Car,
    pub ball: Ball,
    pub strokes: u32,
    pub boost: f32,
    /// Seconds until a crashed car is back on the road.
    pub crashed: f32,
    pub invulnerable: f32,
    pub near_misses: u32,
    pub crashes: u32,
    pub style: f32,
    /// Near misses in a row, and seconds left to keep the run going.
    pub combo: u32,
    pub combo_left: f32,
    /// Time since touching traffic, so a clipped car can't pay out as a near miss.
    touched: f32,
    /// Points this drift will pay if it ends cleanly, and how long it has lasted.
    pub drift_points: f32,
    drift_seconds: f32,
    /// The same for sliding close along a wall: points, seconds and the smallest gap.
    wall: (f32, f32, f32),
    hit_cooldown: f32,
    stroke_cooldown: f32,
    skip_cooldown: f32,
    /// Vehicles that have been hit, or whose drivers are reacting to something.
    pub loose: Vec<Loose>,
    /// For every vehicle, its place in `loose` plus one, or 0 while on the rails.
    slots: Vec<u32>,
    /// Vehicles worth checking for contact right now.
    near: Vec<u32>,
    /// Vehicles close enough to run into each other, at least one of them loose.
    pairs: Vec<(u32, u32)>,
    /// Everyone in `pairs`, once.
    paired: Vec<u32>,
    /// For every vehicle in `paired`: the space it takes up during this step.
    rooms: Vec<bodies::Room>,
    /// Cars that traffic watches out for, when this world has none of its own.
    pub cars: Vec<Body>,
    /// Balls of the other players.
    pub guests: Vec<Guest>,
    /// Vehicles and other players' balls that our own car touched. Whoever
    /// passes them on empties these. Only kept while `Role::Guided`.
    pub shoved: Vec<u32>,
    pub struck: Vec<u8>,
    /// Vehicles that went back on the rails at the last look.
    pub railed: Vec<u32>,
    /// While `Role::Guided`: whether the server has said that a vehicle is off the
    /// rails, and otherwise the step at which we thought so.
    confirmed: Vec<bool>,
    woken: Vec<u32>,
    /// For how many looks each driver has stood between two lanes.
    stuck: Vec<u32>,
    /// Steps to wait for the server to agree. Longer on a slow connection.
    pub patience: u32,
    /// What is left to blend away after corrections. Only for drawing.
    nudges: Vec<shared::Nudge>,
    ball_nudge: Vec3,
    guest_cooldown: f32,
    /// Which vehicles were ahead of the car last step.
    ahead: Vec<bool>,
    /// The player, while out of the car. `car` then only says where they are.
    pub foot: Option<Walker>,
    /// The vehicle the player drives, or drove last. Everyone's own car has a number
    /// too, after all the traffic.
    pub ride: u32,
    /// The player's place on the grid, by which vehicles are kept for them.
    pub me: u8,
    /// How badly damaged `ride` is. From 1 up it doesn't go any more.
    pub damage: f32,
    /// How far the repair is, 0..1.
    pub fixing: f32,
    /// Vehicles that some player drives, so they are nowhere among the traffic.
    pub(crate) taken: Vec<bool>,
    /// Vehicles whose drivers were just thrown out.
    pub(crate) evicted: Vec<u32>,
}

impl World {
    /// A round of golf.
    pub fn new(seed: u64, spacing: f32) -> Self {
        Self::with_mode(seed, spacing, Mode::Golf)
    }

    pub fn with_mode(seed: u64, spacing: f32, mode: Mode) -> Self {
        let mut traffic = Traffic::new(seed, spacing);
        traffic.hole = mode == Mode::Golf;
        let ride = traffic.vehicles.len() as u32;
        // Everyone's own cars. They are nowhere until somebody gets out of one.
        traffic.vehicles.extend([Vehicle {
            kind: Kind::Own(CarKind::default()),
            x: 1000.0,
            speed: 0.0,
            color: 0,
            start: 0,
        }; PLAYERS]);
        let mut world = Self {
            foot: None,
            ride,
            me: 0,
            damage: 0.0,
            fixing: 0.0,
            taken: vec![false; traffic.vehicles.len()],
            evicted: Vec::new(),
            mode,
            road: Road::default(),
            loose: Vec::new(),
            slots: vec![0; traffic.vehicles.len()],
            near: Vec::new(),
            pairs: Vec::new(),
            paired: Vec::new(),
            rooms: Vec::new(),
            role: Role::Solo,
            cars: Vec::new(),
            guests: Vec::new(),
            shoved: Vec::new(),
            struck: Vec::new(),
            railed: Vec::new(),
            nudges: Vec::new(),
            ball_nudge: Vec3::default(),
            guest_cooldown: 0.0,
            confirmed: Vec::new(),
            woken: vec![0; traffic.vehicles.len()],
            stuck: vec![0; traffic.vehicles.len()],
            patience: TICK_RATE,
            ahead: vec![false; traffic.vehicles.len()],
            traffic,
            tick: 0,
            time: 0.0,
            played: 0,
            clock: 0.0,
            phase: Phase::Ready(COUNTDOWN),
            go: COUNTDOWN_TICKS,
            car: Car::new(CarKind::default()),
            ball: Ball::resting_at(TEE_X, 0.0),
            strokes: 0,
            boost: 0.5,
            crashed: 0.0,
            invulnerable: 4.0,
            near_misses: 0,
            crashes: 0,
            style: 0.0,
            combo: 0,
            combo_left: 0.0,
            touched: 0.0,
            drift_points: 0.0,
            drift_seconds: 0.0,
            wall: NO_WALL,
            hit_cooldown: 0.0,
            stroke_cooldown: 0.0,
            skip_cooldown: 0.0,
        };
        world.hold_traffic();
        world.refresh_ahead();
        world
    }

    /// Picks the place on the grid, before play starts.
    pub fn with_slot(mut self, slot: usize) -> Self {
        self.take_place(slot);
        self
    }

    /// Our place on the grid, which also says which car is ours.
    pub fn take_place(&mut self, slot: usize) {
        (self.car.x, self.car.s) = grid(slot);
        self.ride = self.own(slot);
        self.me = slot as u8;
        self.set_player(slot, self.car.kind, 0);
    }

    /// Time to show off the cars before the countdown.
    pub fn show_intro(&mut self) {
        self.go = GO_TICK;
        self.phase = Phase::Ready(COUNTDOWN + INTRO);
    }

    /// Seconds of the introduction still to come.
    pub fn intro_left(&self) -> Option<f32> {
        match self.phase {
            Phase::Ready(left) if left > COUNTDOWN => Some(left - COUNTDOWN),
            _ => None,
        }
    }

    pub fn skip_intro(&mut self) {
        if self.intro_left().is_some() {
            self.go = self.tick + COUNTDOWN_TICKS;
            self.phase = Phase::Ready(COUNTDOWN);
        }
    }

    /// Picks the road, before play starts.
    pub fn with_road(mut self, road: Road) -> Self {
        self.road = road;
        self.traffic.invite(road);
        self
    }

    /// Picks the car, before play starts.
    pub fn with_car(mut self, kind: CarKind) -> Self {
        self.car.kind = kind;
        let slot = self.me as usize;
        self.with_player(slot, kind, 0)
    }

    /// The number of a player's own car.
    pub fn own(&self, slot: usize) -> u32 {
        (self.traffic.vehicles.len() - PLAYERS + slot) as u32
    }

    /// Says what a player's own car is, before play starts.
    pub fn with_player(mut self, slot: usize, kind: CarKind, paint: u32) -> Self {
        self.set_player(slot, kind, paint);
        self
    }

    pub fn set_player(&mut self, slot: usize, kind: CarKind, paint: u32) {
        let own = self.own(slot) as usize;
        self.traffic.vehicles[own] = Vehicle { kind: Kind::Own(kind), color: paint, ..self.traffic.vehicles[own] };
    }

    /// Lowest wins in every mode. In a race it is simply the time.
    pub fn score(&self) -> f32 {
        self.clock + self.net_strokes() as f32 * STROKE_SECONDS
    }

    pub fn style_strokes(&self) -> u32 {
        if self.mode == Mode::Race {
            return 0;
        }
        ((self.style / STYLE_PER_STROKE) as u32).min(MAX_STYLE_STROKES)
    }

    /// Strokes after style is taken off.
    pub fn net_strokes(&self) -> u32 {
        self.strokes.saturating_sub(self.style_strokes())
    }

    /// Faster, closer and longer runs of near misses are worth more.
    fn near_miss(&mut self, gap: f32, closing: f32, events: &mut Vec<Event>) {
        self.near_misses += 1;
        self.combo += 1;
        self.combo_left = COMBO_SECONDS;
        let close = 1.0 - gap / NEAR_MISS_GAP;
        // Squeezing past oncoming traffic pays the most.
        let fast = (closing / 40.0).min(2.6);
        let streak = 1.0 + 0.25 * (self.combo - 1).min(8) as f32;
        // Sliding past sideways is worth a good deal more.
        let sideways = 1.0 + self.car.drift.abs();
        let points = 100.0 * (0.5 + close) * fast * streak * sideways;
        self.boost = (self.boost + (0.06 + 0.08 * close) * fast).min(1.0);
        events.push(Event::NearMiss(gap, points));
        self.earn(points, events);
    }

    fn earn(&mut self, points: f32, events: &mut Vec<Event>) {
        let before = self.style_strokes();
        self.style += points;
        if self.style_strokes() > before {
            events.push(Event::StyleStroke);
        }
    }

    /// Builds points while sliding, and pays them if it ends without touching anything.
    fn score_drift(&mut self, events: &mut Vec<Event>) {
        if self.touched > 0.0 {
            // Being spun round by someone else is no drift.
            self.drop_drift();
        } else if self.car.is_drifting() {
            let streak = 1.0 + 0.25 * self.combo.min(8) as f32;
            let (worth, walls) = self.road.drift_style();
            let rate = 320.0 * self.car.drift.abs() * (self.car.speed / 45.0) * worth;
            self.drift_points += rate * streak * DT;
            let gap = HALF_ROAD - self.car.x.abs() - self.car.extent(&self.car.kind.spec()).0;
            if walls && gap < WALL_GAP {
                let (points, seconds, least) = &mut self.wall;
                *points += rate * 2.0 * (1.6 - gap.max(0.0) / WALL_GAP) * streak * DT;
                *seconds += DT;
                *least = least.min(gap.max(0.0));
            } else {
                self.pay_wall(events);
            }
            self.drift_seconds += DT;
            self.boost = (self.boost + 0.08 * DT).min(1.0);
            if self.combo > 0 {
                // A drift keeps the run of near misses alive.
                self.combo_left = COMBO_SECONDS;
            }
        } else if self.drift_seconds > 0.0 {
            self.pay_wall(events);
            let (points, seconds) = (self.drift_points, self.drift_seconds);
            self.drop_drift();
            if seconds > 0.7 {
                self.combo += 1;
                self.combo_left = COMBO_SECONDS;
                events.push(Event::Drift(seconds, points));
                self.earn(points, events);
            }
        }
    }

    fn pay_wall(&mut self, events: &mut Vec<Event>) {
        let (points, seconds, gap) = std::mem::replace(&mut self.wall, NO_WALL);
        if seconds > 0.3 {
            events.push(Event::WallPass(gap, points));
            self.earn(points, events);
        }
    }

    fn drop_drift(&mut self) {
        (self.drift_points, self.drift_seconds) = (0.0, 0.0);
        self.wall = NO_WALL;
    }

    fn end_combo(&mut self) {
        self.combo = 0;
        self.combo_left = 0.0;
    }

    fn refresh_ahead(&mut self) {
        for i in 0..self.ahead.len() {
            self.ahead[i] = self.traffic.position(i, self.time) > self.car.s;
        }
    }

    /// Lets everything move on after the end, for the finish in slow motion. Nothing
    /// that happens now counts. In a match the others are already moving by the clock.
    pub fn roll_on(&mut self, input: Input, events: &mut Vec<Event>) {
        if self.phase != Phase::Done {
            return;
        }
        let input = input.rounded();
        if self.role != Role::Guided {
            self.tick += 1;
            self.time = self.tick as f32 / TICK_RATE as f32;
            self.move_the_rest(events);
        }
        if self.foot.is_none() {
            self.car.step(input, false, self.road, DT);
            self.fall_in(events);
        }
        if self.mode == Mode::Golf {
            // Over the edge and down, off the walls of the cup.
            let (ball, wall) = (&mut self.ball, HOLE_HALF_SIZE - BALL_RADIUS);
            ball.vel.y -= 25.0 * DT;
            ball.pos.y += ball.vel.y * DT;
            let floor = BALL_RADIUS - HOLE_DEPTH;
            if ball.pos.y < floor {
                ball.pos.y = floor;
                ball.vel.y = if ball.vel.y < -2.0 { ball.vel.y * -0.45 } else { 0.0 };
            }
            let slide = |at: &mut f32, speed: &mut f32, middle: f32| {
                *speed *= 1.0 - 2.0 * DT;
                *at += *speed * DT;
                let off = *at - middle;
                if off.abs() > wall {
                    // Eased back, because it can touch the edge from further out.
                    *at -= (off - wall.signed_like(off)) * (14.0 * DT);
                    if off * *speed > 0.0 {
                        *speed *= -0.3;
                    }
                }
            };
            slide(&mut ball.pos.x, &mut ball.vel.x, 0.0);
            slide(&mut ball.pos.s, &mut ball.vel.s, COURSE_LENGTH);
        }
    }

    pub fn step(&mut self, input: Input, events: &mut Vec<Event>) {
        // What is saved of a round has to be what it was played with.
        let input = input.rounded();
        self.tick += 1;
        self.time = self.tick as f32 / TICK_RATE as f32;
        match self.phase {
            Phase::Ready(_) if self.tick < self.go => {
                self.phase = Phase::Ready((self.go - self.tick) as f32 / TICK_RATE as f32);
                self.car.launch_control(input, DT);
                self.car.steered = input.steer.clamp(-1.0, 1.0) * LOCK;
                self.refresh_ahead();
                return;
            }
            Phase::Ready(_) => self.phase = Phase::Playing,
            Phase::Playing => {}
            Phase::Done => {
                if self.role == Role::Guided {
                    // The match goes on for the others.
                    self.move_the_rest(events);
                }
                return;
            }
        }
        self.played += 1;
        self.clock = self.played as f32 / TICK_RATE as f32;
        for t in [
            &mut self.hit_cooldown,
            &mut self.stroke_cooldown,
            &mut self.skip_cooldown,
            &mut self.invulnerable,
            &mut self.combo_left,
            &mut self.touched,
            &mut self.guest_cooldown,
        ] {
            *t = (*t - DT).max(0.0);
        }
        if self.combo_left <= 0.0 {
            self.combo = 0;
        }

        self.move_the_rest(events);
        if self.foot.is_some() {
            self.on_foot(input, events);
        } else if self.crashed > 0.0 {
            // Slides to a stop along with everything it hit.
            self.crashed -= DT;
            let locked = Input { handbrake: true, ..Input::default() };
            self.car.step(locked, false, self.road, DT);
            self.car_against_traffic(events);
            self.fall_in(events);
            if self.crashed <= 0.0 {
                self.crashed = 0.0;
                if self.disabled() && !self.car.fall.caught() {
                    self.invulnerable = 2.0;
                } else {
                    self.respawn();
                }
            }
        } else if input.door {
            self.get_out(events);
        } else {
            let input = if self.disabled() {
                Input { throttle: 0.0, boost: false, ..input }
            } else {
                input
            };
            let boosting = input.boost && self.boost > 0.0 && input.throttle > 0.1;
            if boosting {
                self.boost = (self.boost - 0.22 * DT).max(0.0);
            }
            if let Some(lost) = self.car.step(input, boosting, self.road, DT) {
                self.drop_drift();
                self.wear(lost, events);
                if lost > self.car.kind.spec().crash_speed {
                    self.crash(events);
                } else {
                    events.push(if lost > 1.5 { Event::Bump(lost) } else { Event::Scrape });
                }
            }
            self.car_against_traffic(events);
            self.fall_in(events);
            self.score_drift(events);
        }
        if self.mode == Mode::Race {
            if self.car.s >= COURSE_LENGTH {
                self.phase = Phase::Done;
                events.push(Event::Finished);
            }
            return;
        }
        if self.crashed <= 0.0 && self.foot.is_none() {
            self.strike(input.lob, events);
            self.strike_guests(input.lob, events);
        }
        self.move_ball(events);
    }

    fn car_against_traffic(&mut self, events: &mut Vec<Event>) {
        let spec = self.car.kind.spec();
        for k in 0..self.near.len() {
            let i = self.near[k] as usize;
            let Some(theirs) = self.vehicle(i) else { continue };
            let ds = theirs.s - self.car.s;
            let was_ahead = std::mem::replace(&mut self.ahead[i], ds > 0.0);
            if ds.abs() > 20.0 {
                continue;
            }
            let gap = (theirs.x - self.car.x).abs() - theirs.half_width - self.car.extent(&spec).0;
            if was_ahead != (ds > 0.0) && (0.0..NEAR_MISS_GAP).contains(&gap) {
                let closing = (self.car.velocity_s() - theirs.vs).abs();
                let clean = self.touched <= 0.0 && self.invulnerable <= 0.0 && self.crashed <= 0.0;
                if self.car.speed > 20.0 && closing > 10.0 && clean {
                    self.near_miss(gap, closing, events);
                }
            }
            if self.invulnerable > 0.0 {
                continue;
            }
            let mut mine = self.car.body();
            let Some(contact) = mine.touches(&theirs) else { continue };
            let mut theirs = theirs;
            let push = mine.collide(&mut theirs, contact);
            let slot = self.wake(i);
            self.loose[slot].body = theirs;
            self.loose[slot].hurt(push / theirs.mass);
            self.car.take(&mine);
            if self.role == Role::Guided && !self.shoved.contains(&(i as u32)) {
                self.shoved.push(i as u32);
            }

            let fresh = self.touched <= 0.0;
            self.end_combo();
            self.drop_drift();
            self.touched = 0.6;
            let (lost, gained) = (push / mine.mass, push / theirs.mass);
            if self.crashed > 0.0 {
                continue;
            }
            self.wear(lost, events);
            if lost > spec.crash_speed {
                self.crash(events);
            } else if gained > 9.0 && gained > 1.5 * lost && fresh {
                events.push(Event::Rammed(gained));
            } else if lost > 1.0 {
                events.push(Event::Bump(lost));
            } else {
                events.push(Event::Scrape);
            }
        }
    }

    fn crash(&mut self, events: &mut Vec<Event>) {
        self.crashed = CRASH_SECONDS;
        self.crashes += 1;
        self.boost *= 0.5;
        self.car.boosting = false;
        events.push(Event::Crash);
    }

    /// Back on the road, facing the ball, in a clear lane that goes that way.
    fn respawn(&mut self) {
        let back = self.mode == Mode::Golf && self.ball.pos.s < self.car.s - 10.0;
        let lanes = if back { 0..LANES / 2 } else { LANES / 2..LANES };
        let lane = lanes
            .max_by(|&a, &b| self.room_ahead(a, back).order(&self.room_ahead(b, back)))
            .unwrap_or(0);
        // Leave room for a run-up when the ball is close.
        let away = (self.ball.pos.s - self.car.s).abs();
        let speed = if self.mode == Mode::Golf { RESPAWN_SPEED.min(12.0 + away * 0.5) } else { RESPAWN_SPEED };
        let speed = if self.disabled() { 0.0 } else { speed };
        if self.traffic.hole && (self.car.s - COURSE_LENGTH).abs() < 45.0 {
            // With room to go round the hole this time.
            self.car.s = COURSE_LENGTH + if back { 45.0 } else { -45.0 };
        }
        self.car = Car {
            x: lane_x(lane),
            s: self.car.s,
            yaw: if back { std::f32::consts::PI } else { 0.0 },
            speed,
            ..Car::new(self.car.kind)
        };
        self.invulnerable = 2.0;
        self.refresh_ahead();
    }

    fn room_ahead(&self, lane: usize, back: bool) -> f32 {
        let mut room = f32::MAX;
        for i in 0..self.traffic.vehicles.len() {
            let Some(v) = self.vehicle(i) else { continue };
            let ds = v.s - self.car.s;
            let ds = if back { -ds } else { ds };
            if (v.x - lane_x(lane)).abs() < 1.8 && ds > -12.0 {
                room = room.min(ds);
            }
        }
        room
    }

    /// Practice only: puts the ball back in front of the car, at rest.
    pub fn drop_ball(&mut self, ahead: f32) {
        let way = if self.car.yaw.cosine() < 0.0 { -1.0 } else { 1.0 };
        let s = (self.car.s + way * ahead).clamp(ROAD_START + 5.0, COURSE_LENGTH - 80.0);
        self.ball = Ball::resting_at(self.car.x, s);
        self.phase = Phase::Playing;
        self.crashed = 0.0;
    }

    fn strike(&mut self, lob: bool, events: &mut Vec<Event>) {
        let Some((after, meeting)) = touch(&self.car, &self.ball, lob) else { return };
        self.ball = after;
        if self.stroke_cooldown <= 0.0 {
            self.strokes += 1;
            self.stroke_cooldown = STROKE_EVERY;
        }
        if meeting > 2.5 && self.hit_cooldown <= 0.0 {
            self.hit_cooldown = 0.15;
            events.push(Event::Hit(meeting));
        }
    }

    fn move_ball(&mut self, events: &mut Vec<Event>) {
        let mut ball = self.ball;
        let (event, force) = self.roll(&mut ball, &self.near, 0);
        self.ball = ball;
        if force > 1.5 {
            events.push(Event::BallTraffic(force));
        }
        match event {
            BallEvent::Holed => {
                self.phase = Phase::Done;
                events.push(Event::Holed);
            }
            BallEvent::Skipped if self.skip_cooldown <= 0.0 => {
                self.skip_cooldown = 1.0;
                events.push(Event::TooFast);
            }
            BallEvent::Barrier => events.push(Event::BallBarrier),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The expected value must be the same on Windows, Linux and macOS.
    #[test]
    fn traffic_is_identical_on_every_platform() {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for seed in [0, 1, 7, 9999, u64::MAX] {
            for spacing in [50.0, 80.0, 130.0] {
                let t = Traffic::new(seed, spacing);
                for tick in [0u32, 1, 719, 14_401, 144_000, 1_000_003] {
                    for i in 0..t.vehicles.len() {
                        let s = t.position(i, tick as f32 / TICK_RATE as f32);
                        for part in [s.to_bits(), t.vehicles[i].x.to_bits(), t.vehicles[i].color] {
                            hash = (hash ^ part as u64).wrapping_mul(0x100_0000_01b3);
                        }
                    }
                }
            }
        }
        assert_eq!(hash, 0x381d_29c4_6d25_d9cf, "{hash:#x}");
    }

    #[test]
    fn time_does_not_drift_over_a_long_match() {
        let mut w = World::with_mode(3, 130.0, Mode::Race);
        w.traffic.vehicles.truncate(1);
        let_go(&mut w);
        w.ahead.truncate(1);
        let speed = w.traffic.vehicles[0].speed as f64;
        let start = w.traffic.vehicles[0].start as f64 / UNITS as f64;
        for _ in 0..TICK_RATE * 600 {
            w.step(Input::default(), &mut Vec::new());
        }
        assert_eq!((w.time, w.clock), (600.0, 600.0 - 3.0 + DT));
        let exact = LOOP_START as f64 + (start + speed * 600.0).rem_euclid(LOOP_LENGTH as f64);
        assert!((w.traffic.position(0, w.time) as f64 - exact).abs() < 0.001);
    }

    /// Puts whatever traffic is left on the move, instead of waiting at the start.
    fn let_go(w: &mut World) {
        w.loose.clear();
        w.slots = vec![0; w.traffic.vehicles.len()];
    }

    #[test]
    fn traffic_never_overlaps_and_is_repeatable() {
        for seed in 0..40 {
            for spacing in [45.0, 80.0, 140.0] {
                let t = Traffic::new(seed, spacing);
                let again = Traffic::new(seed, spacing);
                for time in [0.0, 7.3, 61.0, 180.0] {
                    for lane in 0..LANES {
                        let mut cars: Vec<_> = (0..t.vehicles.len())
                            .filter(|&i| t.vehicles[i].x == lane_x(lane))
                            .map(|i| (t.position(i, time), t.vehicles[i].kind.size().2))
                            .collect();
                        cars.sort_by(|a, b| a.0.total_cmp(&b.0));
                        for w in cars.windows(2) {
                            assert!(w[1].0 - w[1].1 > w[0].0 + w[0].1 + 3.0, "seed {seed}");
                        }
                    }
                    for i in 0..t.vehicles.len() {
                        assert_eq!(t.position(i, time), again.position(i, time));
                    }
                }
            }
        }
    }

    fn car(speed: f32) -> Car {
        let mut car = World::new(1, 80.0).car;
        (car.x, car.s, car.speed) = (0.0, 0.0, speed);
        car
    }

    /// Hits a resting ball `offset` to the right of the car's middle.
    fn hit(car: Car, offset: f32, lob: bool) -> Ball {
        let ball = Ball::resting_at(offset, 30.0);
        upcoming_hit(&car, &ball, Road::LongDrive, lob, 5.0).expect("a hit")
    }

    #[test]
    fn hits_are_repeatable_and_power_grows_with_speed() {
        let rest = |speed| predict(hit(car(speed), 0.0, false), Road::LongDrive, 30.0).0.last().unwrap().s;
        assert_eq!(rest(60.0), rest(60.0));
        let distances: Vec<f32> = (1..9).map(|i| rest(i as f32 * 10.0)).collect();
        assert!(distances.windows(2).all(|w| w[1] > w[0]), "{distances:?}");
        assert!((500.0..1100.0).contains(&rest(72.0)), "full drive {}", rest(72.0));
    }

    #[test]
    fn where_you_hit_the_ball_decides_where_it_goes() {
        let angle = |offset| {
            let v = hit(car(40.0), offset, false).vel;
            v.x.atan2(v.s).to_degrees()
        };
        let angles: Vec<f32> = (0..=8).map(|i| angle(i as f32 * 0.2)).collect();
        println!("degrees per 0.2 m of offset: {angles:.1?}");
        assert!(angles[0].abs() < 0.1, "dead center goes straight");
        assert!(angles.windows(2).all(|w| w[1] > w[0] + 0.8), "every bit counts: {angles:?}");
        assert!((angle(0.6) + angle(-0.6)).abs() < 0.1, "left mirrors right");
        assert!(hit(car(40.0), 0.0, true).vel.y > 2.0 * hit(car(40.0), 0.0, false).vel.y);
        // A ball already flying is met just as solidly, and faster if it is coming at you.
        let mut c = car(30.0);
        c.s = 0.0;
        let mut ball = Ball::resting_at(0.0, 2.9);
        ball.vel.s = -20.0;
        let (after, meeting) = touch(&c, &ball, false).unwrap();
        assert!((meeting - 50.0).abs() < 0.5 && after.vel.s > 40.0, "{after:?} {meeting}");
    }

    #[test]
    fn the_whole_car_is_solid() {
        // Reversing into the ball, and swinging the tail into it.
        let mut c = car(-10.0);
        let (after, _) = touch(&c, &Ball::resting_at(0.0, -2.9), false).unwrap();
        assert!(after.vel.s < -10.0, "{after:?}");
        c.speed = 0.0;
        c.spin = -3.0;
        let (after, _) = touch(&c, &Ball::resting_at(1.7, -1.8), false).unwrap();
        assert!(after.vel.x > 3.0, "{after:?}");
        assert!(touch(&c, &Ball::resting_at(3.0, 0.0), false).is_none());
    }

    /// An empty road with the car at `speed` in the middle.
    fn open_road(kind: CarKind, speed: f32) -> World {
        let mut w = World::with_mode(1, 500.0, Mode::Race).with_car(kind);
        w.phase = Phase::Playing;
        w.traffic.vehicles.clear();
        let_go(&mut w);
        w.ahead.clear();
        (w.car.x, w.car.s, w.car.speed) = (0.0, 0.0, speed);
        w
    }

    /// Drives until `done` or for `seconds`, and returns how long it took.
    fn go(w: &mut World, seconds: f32, input: impl Fn(&Car) -> Input, done: impl Fn(&Car) -> bool) -> f32 {
        for i in 0..(seconds / DT) as usize {
            if done(&w.car) {
                return i as f32 * DT;
            }
            let input = input(&w.car);
            w.step(input, &mut Vec::new());
            assert!(w.car.speed.is_finite() && w.car.yaw.is_finite(), "{:?}", w.car);
        }
        seconds
    }

    const MPH: f32 = 0.447;

    /// The sort of numbers a magazine would print.
    #[test]
    fn road_test() {
        let gas = Input { throttle: 1.0, ..Input::default() };
        let brake = Input { brake: 1.0, ..Input::default() };
        for kind in CarKind::ALL {
            let mut w = open_road(kind, 0.0);
            let sixty = go(&mut w, 30.0, |_| gas, |c| c.speed > 60.0 * MPH);
            go(&mut w, 40.0, |_| gas, |_| false);
            let top = w.car.speed;
            assert!(w.car.x.abs() < 0.5 && w.car.drift.abs() < 0.01, "runs straight: {:?}", w.car);

            let mut w = open_road(kind, 60.0 * MPH);
            go(&mut w, 10.0, |_| brake, |c| c.speed < 0.3);
            let stop = w.car.s;

            // Round and round at a steady 40 mph, on an imaginary wide car park.
            let mut w = open_road(kind, 40.0 * MPH);
            let hold = |c: &Car| Input { steer: 0.9, throttle: if c.speed < 40.0 * MPH { 0.5 } else { 0.1 }, ..Input::default() };
            let mut side = 0.0;
            for i in 0..720 {
                w.car.x = 0.0;
                w.car.yaw = 0.0;
                let input = hold(&w.car);
                w.step(input, &mut Vec::new());
                if i >= 480 {
                    side += w.car.spin * w.car.speed / 9.81 / 240.0;
                }
            }
            println!(
                "{kind:?}: 0-60 {sixty:.1} s, top {:.0} mph, 60-0 {:.0} ft, {side:.2} g",
                top / MPH, stop * 3.28
            );
            let spec = kind.spec();
            assert!((1.8..8.0).contains(&sixty) && (top / spec.top_speed - 1.0).abs() < 0.08, "{top} {spec:?}");
            assert!((60.0..180.0).contains(&(stop * 3.28)) && (0.6..1.95).contains(&side));
        }
    }

    #[test]
    fn stands_still_and_rolls_without_shaking() {
        let mut w = open_road(CarKind::Coupe, 0.0);
        go(&mut w, 3.0, |_| Input { steer: 1.0, ..Input::default() }, |_| false);
        assert!(w.car.s.abs() < 0.01 && w.car.yaw.abs() < 0.01, "{:?}", w.car);
        let mut w = open_road(CarKind::Coupe, 60.0);
        go(&mut w, 5.0, |_| Input { throttle: 0.5, ..Input::default() }, |_| false);
        assert!(w.car.x.abs() < 0.01 && w.car.spin.abs() < 1e-3, "{:?}", w.car);
        // Changing lanes at full speed and letting go settles down at once.
        go(&mut w, 0.4, |_| Input { throttle: 1.0, steer: 0.6, ..Input::default() }, |_| false);
        go(&mut w, 0.7, |_| Input { throttle: 1.0, ..Input::default() }, |_| false);
        assert!(w.car.spin.abs() < 0.05 && w.car.drift.abs() < 0.02, "{:?}", w.car);
    }

    #[test]
    fn slides_can_be_started_held_and_caught() {
        for kind in CarKind::ALL {
            // A tug of the handbrake into the corner, then hold it on the gas.
            let mut w = open_road(kind, 26.0);
            w.car.x = -9.0;
            let tug = Input { steer: 0.8, handbrake: true, ..Input::default() };
            let start = go(&mut w, 1.5, |_| tug, |c| c.drift > 0.35);
            assert!(start < 1.5, "{kind:?} never let go: {:?}", w.car);
            let mut held = 0.0;
            for _ in 0..360 {
                // An imaginary wide car park again.
                w.car.x = 0.0;
                w.car.yaw = 0.0;
                w.step(Input { steer: 0.35, throttle: 1.0, ..Input::default() }, &mut Vec::new());
                held += DT * f32::from(w.car.is_drifting());
            }
            let angle = w.car.drift.to_degrees();
            // Let go of everything and it straightens up.
            for _ in 0..360 {
                w.car.x = 0.0;
                w.car.yaw = 0.0;
                w.step(Input { throttle: 0.3, ..Input::default() }, &mut Vec::new());
            }
            println!("{kind:?}: slides after {start:.2} s, holds {held:.2} s to {angle:.0} deg, then {:.1} deg", w.car.drift.to_degrees());
            assert!(w.car.drift.abs() < 0.06 && w.car.spin.abs() < 0.2, "{kind:?} not caught: {:?}", w.car);
            if kind != CarKind::Bus {
                assert!(held > 0.5 && angle < 75.0, "{kind:?} held {held} s, {angle} deg");
            }
        }
    }

    #[test]
    fn pulls_away_on_full_lock() {
        for kind in CarKind::ALL {
            let mut w = open_road(kind, 0.0);
            for _ in 0..720 {
                w.car.x = 0.0;
                w.step(Input { throttle: 1.0, steer: 1.0, ..Input::default() }, &mut Vec::new());
            }
            assert!(w.car.speed > 7.0, "{:?}", w.car);
        }
    }

    #[test]
    fn power_alone_slides_the_muscle_car() {
        let mut w = open_road(CarKind::Muscle, 12.0);
        let most = std::cell::Cell::new(0.0_f32);
        go(&mut w, 1.2, |c| {
            most.set(most.get().max(c.drift.abs()));
            Input { steer: 0.8, throttle: 1.0, boost: true, ..Input::default() }
        }, |_| false);
        assert!(most.get() > 0.2 && w.car.wheelspin > 0.0, "{} {:?}", most.get(), w.car);
    }

    #[test]
    fn gears_shift_by_themselves_or_by_hand() {
        let gas = Input { throttle: 1.0, ..Input::default() };
        let mut w = open_road(CarKind::Coupe, 0.0);
        go(&mut w, 25.0, |_| gas, |_| false);
        assert_eq!(w.car.gear, TOP_GEAR);
        // By hand it stays in first, on the limiter, until told otherwise.
        let manual = Input { manual: true, ..gas };
        let mut w = open_road(CarKind::Coupe, 0.0);
        go(&mut w, 6.0, |_| manual, |_| false);
        assert!(w.car.gear == 1 && w.car.speed < 18.0, "{:?}", w.car);
        w.step(Input { shift_up: true, ..manual }, &mut Vec::new());
        go(&mut w, 3.0, |_| manual, |_| false);
        assert!(w.car.gear == 2 && w.car.speed > 20.0, "{:?}", w.car);
        // Neither gearbox lets you break it.
        w.car.speed = 60.0;
        w.car.gear = 5;
        for _ in 0..8 {
            w.step(Input { shift_down: true, ..manual }, &mut Vec::new());
        }
        assert!(w.car.gear >= 4, "{:?}", w.car);
        // Down from standing still is reverse, for both, and then the gas backs up.
        for manual in [false, true] {
            let mut w = open_road(CarKind::Coupe, 0.0);
            for _ in 0..2 {
                w.step(Input { shift_down: true, manual, ..Input::default() }, &mut Vec::new());
            }
            assert_eq!(w.car.gear, -1);
            go(&mut w, 2.0, |_| Input { manual, ..gas }, |_| false);
            assert!(w.car.speed < -8.0, "{:?}", w.car);
        }
    }

    #[test]
    fn every_car_can_turn_round_and_reverse() {
        for kind in CarKind::ALL {
            // With the handbrake, from town speed, inside the road.
            let mut w = open_road(kind, 18.0);
            w.car.x = 6.0;
            let pull = Input { steer: -1.0, handbrake: true, ..Input::default() };
            let seconds = go(&mut w, 6.0, |_| pull, |c| wrap(c.heading()).abs() > 2.5);
            println!("{kind:?} spun round in {seconds:.1} s, at x {:.1}, {:.0} m/s", w.car.x, w.car.speed);
            assert!(seconds < if kind == CarKind::Bus { 5.0 } else { 2.2 }, "{kind:?} {:?}", w.car);
        }
        let mut w = open_road(CarKind::Coupe, 0.0);
        go(&mut w, 2.0, |_| Input { brake: 1.0, ..Input::default() }, |_| false);
        assert!(w.car.speed < -8.0 && w.car.s < -5.0, "holding the brake backs up: {:?}", w.car);
        // Nose against the wall, both ways of backing out work.
        for shift in [false, true] {
            let mut w = open_road(CarKind::Coupe, 0.0);
            (w.car.x, w.car.yaw) = (10.6, 1.4);
            w.step(Input { shift_down: shift, ..Input::default() }, &mut Vec::new());
            let back = if shift { Input { throttle: 1.0, ..Input::default() } } else { Input { brake: 1.0, ..Input::default() } };
            go(&mut w, 2.0, |_| back, |_| false);
            assert!(w.car.x < 5.0, "stuck at the wall: {:?}", w.car);
        }
    }

    #[test]
    fn a_spin_keeps_going_until_the_driver_ends_it() {
        for kind in CarKind::ALL {
            let slow = if kind == CarKind::Bus { 1.9 } else { 1.0 };
            for speed in [9.0, 16.0, 25.0] {
                let whip = Input { steer: -1.0, handbrake: true, ..Input::default() };
                let gas = Input { throttle: 1.0, ..Input::default() };
                // Half way: let go when nearly round, and drive off the other way.
                let mut w = open_road(kind, speed);
                w.car.x = 4.0;
                let round = go(&mut w, 6.0, |_| whip, |c| c.heading().cos() < -0.8);
                let away = go(&mut w, 6.0, |_| gas, |c| c.velocity_s() < -6.0);
                let off = wrap(w.car.heading() - std::f32::consts::PI).abs();
                // All the way: keep holding.
                let mut w = open_road(kind, speed);
                w.car.x = 4.0;
                let half = go(&mut w, 6.0, |_| whip, |c| c.heading().cos() < -0.8);
                let full = half + go(&mut w, 6.0, |_| whip, |c| c.heading().cos() > 0.8);
                println!("{kind:?} at {speed}: round {round:.2} s, away {away:.2} s, off by {off:.2}, full {full:.2} s");
                assert!(round < 1.3 * slow, "{kind:?} at {speed} takes {round} s to come round");
                assert!(away < 2.6 * slow && off < 0.9, "{kind:?} at {speed}: {away} s to get away, {off} off");
                if speed > 12.0 {
                    assert!(full < 2.4 * slow, "{kind:?} at {speed} stops after {full} s");
                }
            }
        }
    }

    #[test]
    fn launch_control_pays_off() {
        let after = |hold: bool| {
            let mut w = open_road(CarKind::Coupe, 0.0);
            let gas = Input { throttle: 1.0, ..Input::default() };
            go(&mut w, 1.5, |_| if hold { Input { handbrake: true, ..gas } } else { Input::default() }, |_| false);
            assert!(w.car.speed.abs() < 0.5, "held on the line at {}", w.car.speed);
            go(&mut w, 2.0, |_| gas, |_| false);
            w.car.speed
        };
        assert!(after(true) > after(false) + 2.0, "{} against {}", after(true), after(false));
    }

    #[test]
    fn the_start_is_clear_until_everyone_has_gone() {
        for seed in 0..12 {
            for slot in 0..4 {
                let mut w = World::new(seed, 50.0).with_slot(slot);
                w.show_intro();
                w.invulnerable = 0.0;
                let mut events = Vec::new();
                // Someone who fell asleep on the line, with traffic let go behind them.
                for _ in 0..((INTRO + COUNTDOWN + 12.0) / DT) as usize {
                    w.step(Input { handbrake: true, ..Input::default() }, &mut events);
                    let me = w.car.body();
                    for i in 0..w.traffic.vehicles.len() {
                        let Some(b) = w.vehicle(i) else { continue };
                        assert!(me.touches(&b).is_none(), "seed {seed} slot {slot} at {:.1} s", w.time);
                    }
                }
                events.retain(|e| !matches!(e, Event::Honk(_)));
                assert!(events.is_empty(), "seed {seed} slot {slot}: {events:?}");
            }
        }
    }

    #[test]
    fn held_traffic_gets_going_again() {
        let mut w = World::new(3, 50.0);
        let held: Vec<u32> = w.loose.iter().map(|l| l.vehicle).collect();
        assert!(held.len() > 10);
        // Everyone on the grid has driven off.
        w.car.s = 600.0;
        for _ in 0..(45.0 / DT) as usize {
            w.car.speed = 0.0;
            w.car.x = -20.0;
            w.step(Input::default(), &mut Vec::new());
        }
        let slow = held.iter().filter(|&&i| w.vehicle(i as usize).is_none_or(|b| b.vs < 15.0)).count();
        assert!(slow * 5 < held.len(), "{slow} of {} still crawling", held.len());
    }

    #[test]
    fn the_shoulder_is_no_fast_lane() {
        let mut w = open_road(CarKind::Coupe, 60.0);
        w.car.x = 11.9;
        go(&mut w, 6.0, |_| Input { throttle: 1.0, ..Input::default() }, |_| false);
        assert!((18.0..33.0).contains(&w.car.speed), "{:?}", w.car);
    }

    #[test]
    fn a_missed_ball_stays_where_it_is() {
        let mut w = open_road(CarKind::Coupe, 50.0);
        w.mode = Mode::Golf;
        w.ball = Ball::resting_at(8.0, 60.0);
        for _ in 0..960 {
            w.step(Input::default(), &mut Vec::new());
        }
        assert!(w.car.s > 100.0);
        assert_eq!((w.strokes, w.ball.pos.s), (0, 60.0));
    }

    #[test]
    fn bends_throw_the_ball_and_the_car_outwards() {
        let mut w = open_road(CarKind::Coupe, 40.0).with_road(Road::CoastBends);
        w.car.s = 260.0;
        for _ in 0..240 {
            w.step(Input { throttle: 0.6, ..Input::default() }, &mut Vec::new());
        }
        assert!(w.car.x < -1.0, "without steering you run wide: {}", w.car.x);
        let mut ball = Ball { teed: false, ..Ball::resting_at(0.0, 260.0) };
        ball.vel.s = 40.0;
        let speed = |b: &Ball| (b.vel.x.powi(2) + b.vel.s.powi(2)).sqrt();
        for _ in 0..480 {
            ball.step(Road::CoastBends, DT);
        }
        assert!(ball.pos.x < -3.0 && (speed(&ball) - 26.0).abs() < 0.3, "{ball:?}");
    }

    #[test]
    fn slopes_are_felt_by_cars_and_the_ball() {
        let road = Road::MidnightSpiral;
        let coast = |s: f32| {
            let mut w = open_road(CarKind::Coupe, 20.0).with_road(road);
            w.car.s = s;
            go(&mut w, 1.0, |_| Input { throttle: 0.3, ..Input::default() }, |_| false);
            w.car.speed
        };
        let (flat, up, down) = (coast(20.0), coast(800.0), coast(2235.0));
        assert!(up < flat - 0.1 && down > flat + 0.3, "{up} {flat} {down}");
        let mut events = Vec::new();
        let roll = |s: f32, speed: f32| {
            let mut ball = Ball { teed: false, ..Ball::resting_at(6.0, s) };
            ball.vel.s = speed;
            for _ in 0..(40.0 / DT) as usize {
                ball.step(road, DT);
                assert!(ball.pos.y < 10.5 || road.ceiling(ball.pos.s).is_none());
            }
            ball
        };
        // Balls come to rest on a slope, and a good drive goes all the way round.
        let rest = roll(2235.0, 1.0);
        assert!(rest.vel.s.abs() < 0.1 && (rest.pos.s - 2235.0).abs() < 5.0, "{rest:?}");
        let round = roll(700.0, 75.0).pos.s - 700.0;
        println!("a full drive goes {round:.0} m up the spiral");
        assert!(round > 380.0, "{round}");
        // A lob under the upper deck stays under it.
        let mut lob = Ball { teed: false, vel: Vec3 { x: 0.0, y: 40.0, s: 30.0 }, ..Ball::resting_at(0.0, 760.0) };
        for _ in 0..480 {
            lob.step(road, DT);
            assert!(lob.pos.y < 10.0);
        }
        // Sliding close along the wall pays, touching it does not.
        let mut w = open_road(CarKind::Coupe, 40.0).with_road(road);
        for _ in 0..120 {
            (w.car.x, w.car.s, w.car.speed, w.car.yaw, w.car.drift) = (10.4, 100.0, 40.0, 0.0, 0.3);
            w.step(Input { throttle: 0.5, ..Input::default() }, &mut events);
        }
        w.car.x = 0.0;
        w.car.drift = 0.3;
        w.step(Input::default(), &mut events);
        assert!(events.iter().any(|e| matches!(e, Event::WallPass(gap, points) if *gap < 2.2 && *points > 20.0)), "{events:?}");
    }

    /// The server takes cars for cheats that go much faster than their top speed, so
    /// going downhill must not do that to anybody.
    #[test]
    fn nobody_is_too_fast_for_the_server_downhill() {
        for kind in CarKind::ALL {
            let [flat, hills] = [Road::LongDrive, Road::MidnightSpiral].map(|road| {
                let mut w = open_road(kind, 60.0).with_road(road);
                w.car.s = 690.0;
                let mut most = 0.0_f32;
                while w.car.s < COURSE_LENGTH {
                    // On rails, and with boost that never ends.
                    w.boost = 1.0;
                    (w.car.x, w.car.yaw, w.car.drift, w.car.spin) = (0.0, 0.0, 0.0, 0.0);
                    w.step(Input { throttle: 1.0, boost: true, ..Input::default() }, &mut Vec::new());
                    most = most.max(w.car.speed);
                }
                most - kind.spec().boost_top_speed
            });
            println!("{kind:?}: {flat:+.1} m/s on the flat, {hills:+.1} downhill");
            // `SPARE_SPEED` in the server is 4 m/s.
            assert!(hills < 3.95, "{kind:?} goes {hills} m/s over");
        }
    }

    #[test]
    fn traffic_never_sends_the_ball_far_back() {
        let mut rng = Rng(5);
        for kind in [Kind::Car, Kind::Van, Kind::Truck] {
            for _ in 0..20_000 {
                let mut random = |low: f32, high: f32| low + rng.next() * (high - low);
                let (hw, h, hl) = kind.size();
                let mut ball = Ball::resting_at(random(-hw - 1.0, hw + 1.0), random(-hl - 1.0, hl + 1.0));
                ball.pos.y = random(BALL_RADIUS, h + 1.0);
                ball.vel = Vec3 { x: random(-60.0, 60.0), y: random(-20.0, 20.0), s: random(-20.0, 140.0) };
                let speed = random(-40.0, 40.0);
                ball.collide(0.0, 0.0, speed, kind);
                let limit = speed.min(-KNOCK_BACK);
                assert!(ball.vel.s >= limit, "{kind:?} at {speed}: {ball:?}");
            }
        }
    }

    #[test]
    fn ball_stays_on_the_road_and_never_enters_vehicles() {
        for seed in 0..60 {
            let mut w = World::new(seed, 60.0);
            w.phase = Phase::Playing;
            w.car.s = -5000.0;
            let mut rng = Rng(seed);
            w.ball.vel = Vec3 {
                x: rng.next() * 30.0 - 15.0,
                y: rng.next() * 30.0,
                s: rng.next() * 140.0,
            };
            for _ in 0..240 * 25 {
                w.step(Input::default(), &mut Vec::new());
                w.car.s = -5000.0;
                let p = w.ball.pos;
                assert!(p.x.is_finite() && p.y.is_finite() && p.s.is_finite());
                assert!(p.x.abs() <= HALF_ROAD && p.y >= BALL_RADIUS - 0.01, "{p:?}");
                assert!(w.ball.vel.s.abs() < 220.0, "seed {seed} {:?}", w.ball.vel);
            }
        }
    }

    /// Drives at a lone vehicle and returns what happened in the next 0.3 s.
    fn contact(speed: f32, dx: f32, ds: f32) -> (World, Vec<Event>) {
        let mut w = World::new(1, 500.0);
        w.phase = Phase::Playing;
        w.invulnerable = 0.0;
        w.traffic.vehicles.truncate(1);
        let_go(&mut w);
        w.ahead.truncate(1);
        w.slots.truncate(1);
        w.traffic.vehicles[0].kind = Kind::Car;
        w.traffic.vehicles[0].x = 0.0;
        w.traffic.vehicles[0].speed = 25.0;
        w.traffic.vehicles[0].start = 1500 * UNITS;
        w.car.x = dx;
        w.car.s = w.traffic.position(0, 0.0) - ds;
        w.car.speed = speed;
        w.ball = Ball::resting_at(0.0, 2000.0);
        let mut events = Vec::new();
        for _ in 0..72 {
            w.step(Input { throttle: 1.0, ..Input::default() }, &mut events);
        }
        (w, events)
    }

    #[test]
    fn style_rewards_speed_closeness_and_streaks_then_removes_strokes() {
        let earn = |gap, closing, combo| {
            let mut w = World::new(1, 80.0);
            w.combo = combo;
            w.near_miss(gap, closing, &mut Vec::new());
            w.style
        };
        assert!(earn(0.2, 60.0, 0) > earn(0.2, 30.0, 0));
        assert!(earn(0.2, 40.0, 0) > earn(1.0, 40.0, 0));
        assert!(earn(0.2, 40.0, 4) > earn(0.2, 40.0, 0));

        let mut w = World::new(1, 80.0);
        w.strokes = 5;
        w.style = STYLE_PER_STROKE * 2.1;
        assert_eq!((w.net_strokes(), w.score()), (3, 3.0 * STROKE_SECONDS));
        w.style = STYLE_PER_STROKE * 50.0;
        assert_eq!(w.net_strokes(), 5 - MAX_STYLE_STROKES);
        w.strokes = 1;
        assert_eq!(w.net_strokes(), 0);
        // Any contact with traffic ends the streak.
        let (w, _) = contact(70.0, 1.2, 6.0);
        assert_eq!(w.combo, 0);
    }

    #[test]
    fn only_fast_square_hits_crash() {
        let crashed = |e: &[Event]| e.contains(&Event::Crash);
        assert!(crashed(&contact(70.0, 0.0, 6.0).1), "fast and square");
        assert!(crashed(&contact(70.0, 0.7, 6.0).1), "fast and mostly square");

        let (w, e) = contact(70.0, 1.2, 6.0);
        assert!(!crashed(&e) && w.car.speed > 50.0, "corner clip keeps most speed: {:?} {e:?}", w.car);
        let (w, e) = contact(70.0, -1.2, 6.0);
        assert!(!crashed(&e) && w.car.x < -1.2, "clip slides away from the vehicle");
        let (w, e) = contact(40.0, 0.0, 6.0);
        assert!(!crashed(&e) && w.car.speed > 20.0, "gentle rear-end");
        let (w, e) = contact(60.0, 1.6, 1.0);
        assert!(!crashed(&e) && w.car.speed > 55.0, "side contact");
        let (w, e) = contact(5.0, 0.0, -6.0);
        assert!(!crashed(&e) && w.car.speed > 12.0, "hit from behind: {}", w.car.speed);
    }

    /// Puts a car behind a lone vehicle and drives into it for `seconds`.
    fn ram(car: CarKind, kind: Kind, speed: f32, seconds: f32) -> (World, Vec<Event>) {
        let mut w = World::new(1, 500.0).with_car(car);
        w.phase = Phase::Playing;
        w.invulnerable = 0.0;
        let_go(&mut w);
        for i in 0..3 {
            w.traffic.vehicles[i] = Vehicle { kind, x: w.car.x, speed: 25.0, color: 0, start: (1500 + i as i64 * 400) * UNITS };
        }
        w.car.s = w.traffic.position(0, 0.0) - 20.0;
        w.car.speed = speed;
        w.ball = Ball::resting_at(0.0, 2000.0);
        let mut events = Vec::new();
        for _ in 0..(seconds / DT) as usize {
            w.step(Input { throttle: 1.0, ..Input::default() }, &mut events);
        }
        (w, events)
    }

    #[test]
    fn weight_decides_who_gets_knocked_away() {
        for (car, kind) in
            [(CarKind::Bus, Kind::Car), (CarKind::Bus, Kind::Van), (CarKind::Pickup, Kind::Car)]
        {
            let (w, e) = ram(car, kind, 55.0, 1.0);
            println!("{car:?} into {kind:?}: car {:.0}, other {:?}", w.car.speed, w.loose[0]);
            assert!(!e.contains(&Event::Crash), "{car:?} crashed into a {kind:?}");
            assert!(e.iter().any(|e| matches!(e, Event::Rammed(_))), "{e:?}");
            assert!(w.loose[0].wrecked.is_some());
        }
        for (car, kind) in [(CarKind::Bus, Kind::Truck), (CarKind::Coupe, Kind::Truck), (CarKind::Coupe, Kind::Car)] {
            let (_, e) = ram(car, kind, 78.0, 1.0);
            assert!(e.contains(&Event::Crash), "{car:?} into a {kind:?}: {e:?}");
        }
    }

    #[test]
    fn collisions_keep_momentum_and_spin_what_they_catch_off_center() {
        let body = |x: f32, s: f32, vs: f32| Body {
            x, y: 0.0, s, yaw: 0.0, vx: 0.0, vs, spin: 0.0, half_width: 0.9, half_length: 2.2, mass: 1.4,
        };
        let (mut a, mut b) = (body(0.0, 0.0, 30.0), body(0.9, 4.3, 0.0));
        let contact = a.touches(&b).expect("contact");
        a.collide(&mut b, contact);
        assert!((a.vs + b.vs - 30.0).abs() < 1e-3 && (a.vx + b.vx).abs() < 1e-3);
        assert!(b.vs > a.vs && a.spin.abs() > 0.3 && b.spin.abs() > 0.3, "{a:?} {b:?}");
        assert!(a.touches(&body(5.0, 0.0, 0.0)).is_none());
    }

    #[test]
    fn drivers_brake_for_a_stopped_car_and_jam_up_behind_it() {
        let mut w = World::with_mode(3, 50.0, Mode::Race);
        w.phase = Phase::Playing;
        (w.car.x, w.car.s, w.car.speed) = (lane_x(3), 1000.0, 0.0);
        // Clear the lane right behind, so nobody is too close to stop.
        w.traffic.vehicles.retain(|v| (v.x - lane_x(3)).abs() > 0.1 || !(1780 * UNITS..1960 * UNITS).contains(&v.start));
        let_go(&mut w);
        let mut events = Vec::new();
        for _ in 0..(14.0 / DT) as usize {
            w.invulnerable = 0.0;
            w.step(Input::default(), &mut events);
        }
        let queue: Vec<&Loose> = w.loose.iter().filter(|l| l.body.s < 1000.0 && l.body.vs < 8.0).collect();
        assert!(queue.len() >= 3, "only {} waiting", queue.len());
        assert!(!events.iter().any(|e| matches!(e, Event::Crash | Event::Bump(_) | Event::Pileup(..))), "{events:?}");
        // Once the car drives off, they get going again.
        w.car.x = lane_x(5);
        w.car.s = 1300.0;
        for _ in 0..(12.0 / DT) as usize {
            w.step(Input::default(), &mut events);
        }
        let lane = |l: &&Loose| w.traffic.vehicles[l.vehicle as usize].x == lane_x(3);
        for l in w.loose.iter().filter(lane) {
            assert!(l.body.vs > 8.0 && l.wrecked.is_none(), "{l:?}");
        }
    }

    #[test]
    fn a_wreck_in_fast_traffic_causes_more_and_is_then_cleared() {
        let mut w = World::with_mode(5, 50.0, Mode::Race);
        w.phase = Phase::Playing;
        w.car.s = 1000.0;
        w.invulnerable = 1e9;
        w.watch_the_road();
        // Something lands across two lanes right in front of people.
        let i = (0..w.traffic.vehicles.len())
            .find(|&i| w.traffic.vehicles[i].speed == 31.0 && (1000.0..1200.0).contains(&w.traffic.position(i, w.time)))
            .unwrap();
        let slot = w.wake(i);
        w.loose[slot].body.yaw = 1.2;
        w.loose[slot].body.vs = 0.0;
        w.loose[slot].hurt(20.0);
        let mut events = Vec::new();
        for _ in 0..(40.0 / DT) as usize {
            w.step(Input::default(), &mut events);
            for l in &w.loose {
                let b = l.body;
                assert!(b.x.abs() < HALF_ROAD && b.vx.abs() < 60.0 && b.vs.abs() < 90.0 && b.yaw.is_finite(), "{l:?}");
            }
            w.phase = Phase::Playing;
        }
        assert!(w.loose.len() < 120, "{} still loose", w.loose.len());
        assert!(w.loose.iter().filter(|l| l.wrecked.is_some_and(|t| t < 5.0)).count() < 4, "never settles");
    }
}
