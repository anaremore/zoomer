//! Game rules for one straight golf course. No rendering, no clocks, no
//! randomness beyond the course seed, so a bot can play it in tests.
//!
//! Coordinates: `x` is across the road (right is positive), `y` is up and `s`
//! is distance along the road, all in meters. Speeds are in m/s. Heights and speeds
//! upwards are measured from the road's surface, also where it climbs.

pub mod airport;
mod bike;
mod bodies;
pub mod bot;
mod car;
pub mod chase;
mod check;
mod contact;
pub mod cutup;
mod damage;
pub mod downhill;
pub mod exact;
mod felt;
mod fists;
mod foot;
mod garage;
mod ghost;
pub mod harddrive;
mod hops;
mod input;
pub mod meet;
pub mod casino;
mod pit;
#[cfg(test)]
mod proof;
pub mod putt;
pub mod quarry;
mod record;
mod road;
mod shared;
pub mod studio;
mod squeeze;
mod together;
mod tricks;
mod tumble;
mod weather;

use std::sync::Arc;

use bike::Solid;
use exact::Exact;
pub use bike::{Balance, Cycle, LYING, reach};
pub use bodies::{Body, Empty, Loose};
pub use car::{Car, Help, LOCK, TOP_GEAR};
pub use check::possible;
pub use contact::{HARDEST_SHOVE, Knock, Rival, Rivals, SAME_SHOVE, SHELTER, SHOVE_REST};
pub use damage::{Blow, Damage, Harm, LONGEST_FIX, PARTS, Part, QUICKEST_FIX, WORST};
pub use fists::{Foe, Mood, PUNCH_EVERY, PUNCH_REACH, PUNCH_SECONDS};
pub use hops::{Deck, Plate};
pub use foot::{Act, ENTER_SECONDS, JOG, REACH, RUN, SLOW_ENOUGH, Walker, door};
pub use garage::{CarKind, CarSpec};
pub use ghost::{AFTERMATH, DEADLY, Driven, HAUNT, HOP, LIVES, Life, SHORT_OF_FINISH, SKIP_AFTER};
pub use pit::{Fall, LIP, over_hole};
pub use record::{Inputs, MOST_BYTES, MOST_TICKS, NO_TRAFFIC, Outcome, Playback, RULES, Recorder, Recording, Refused, SPACINGS, Setup};
pub use road::{COVE, COVE_END, Ground, PLANKS, Road};
pub use shared::{Guest, Role};
pub use tricks::{Move, ONE_WHEEL, Tricks, turns_around};
pub use tumble::{Tilt, Tumble, middle, rests};
pub use weather::{Forecast, Weather};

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
/// How much of the boost comes back every second at a meet.
const REFILL: f32 = 0.25;
/// Between two lanes a bike has 0.6 m to spare on either side, and could stay there for good.
/// So the middle pays it nothing, and it has to go as near to somebody as a car would.
const NEAR_ON_A_BIKE: f32 = 0.55;
/// Whoever changes lanes this many seconds before running into somebody cuts up traffic.
const CUT_SECONDS: f32 = 1.0;
/// With somebody else this close (m) in the new lane, it was a gap between two.
const CUT_ROOM: f32 = 24.0;
/// Sliding closer to a wall than this is a wall pass, on courses that pay for it.
const WALL_GAP: f32 = 2.2;
const NO_WALL: (f32, f32, f32) = (0.0, 0.0, WALL_GAP);
const RESPAWN_SPEED: f32 = 12.0;

/// Past the edge line. No traffic here, but it slows cars, and slow balls end up in it.
pub const ROUGH: f32 = 11.3;
/// Where slow balls come to rest: beside the trucks in the right lane, on the line.
const GUTTER: f32 = 11.4;

pub const BALL_RADIUS: f32 = 0.8;
pub const GRAVITY: f32 = 14.0;
const ROLL_SLOWDOWN: f32 = 7.0;
const AIR_SLOWDOWN: f32 = 2.0;
/// The same in sand, where it hardly bounces either.
const SAND_SLOWDOWN: f32 = 17.0;

pub const HOLE_HALF_SIZE: f32 = 3.5;
pub const HOLE_DEPTH: f32 = 2.8;
/// The ball skips over the hole above this speed.
pub const HOLE_MAX_SPEED: f32 = 34.0;
pub const FUNNEL_LENGTH: f32 = 70.0;
pub const BACKSTOP: f32 = COURSE_LENGTH + 30.0;
/// The first one on the grid starts here, in the fast lane going your way. Everybody's ball is ahead of them.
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

/// Where each player starts: one in each lane going their way, and the next three behind them.
pub fn grid(slot: usize) -> (f32, f32) {
    const WIDE: usize = LANES / 2;
    (TEE_X + (slot % WIDE) as f32 * LANE_WIDTH, GRID - (slot / WIDE) as f32 * ROW)
}

/// The most players in one match, each with a car of their own. This is the one place for it: a lobby may have fewer seats.
pub const PLAYERS: usize = 6;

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
    /// There is a steering wheel, which the front wheels follow exactly. Thumbs and keys turn
    /// them as far as the tires can use instead.
    pub raw_steering: bool,
    pub help: Help,
    /// True for the one step in which the player wants to get out or in.
    pub door: bool,
    /// On foot: which way to go, across and along the road, at most 1 long. On a bike the second one is how far the
    /// rider leans ahead, or back below zero, which does what `trick` does.
    pub walk: (f32, f32),
    pub run: bool,
    pub jump: bool,
    /// Held to repair the car.
    pub fix: bool,
    /// Held on a bike to lift a wheel, and in the air to turn it over: see `tricks.rs`.
    pub trick: bool,
    /// True for the one step in which a punch was asked for. Only on foot.
    pub punch: bool,
}

impl Input {
    /// What is left of it after a step: everything that is asked for once is done.
    pub fn spent(self) -> Self {
        Self { shift_up: false, shift_down: false, door: false, jump: false, punch: false, ..self }
    }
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
    /// Hauls rock in the quarry, and stops for nobody's bumper. Nobody gets into it either.
    Dumper,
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
            Kind::Dumper => (2.2, 5.2, 4.8),
            Kind::Own(car) | Kind::Legend(car) => {
                let spec = car.spec();
                (spec.half_width, spec.height, spec.half_length)
            }
        }
    }

    /// Whether whoever finishes in it may keep it.
    pub fn is_legend(self) -> bool {
        matches!(self, Kind::Taxi | Kind::Legend(_))
    }

    /// Tonnes.
    pub fn mass(self) -> f32 {
        match self {
            Kind::Car | Kind::Taxi => 1.4,
            Kind::Van => 2.4,
            Kind::Truck => 14.0,
            Kind::Dumper => 60.0,
            Kind::Own(car) | Kind::Legend(car) => car.spec().mass,
        }
    }

    /// As fast as its driver will go, on the lane's `usual` speed. Those of legendary
    /// cars know what they have.
    pub(crate) fn fastest(self, usual: f32) -> f32 {
        match self {
            // On a mountain nobody would stay with it any faster.
            Kind::Legend(CarKind::Dogleg) => bodies::FLIGHT * 0.65,
            Kind::Legend(_) => bodies::FLIGHT,
            _ => usual.abs(),
        }
    }

    /// What it drives like with a player in it.
    pub fn car(self) -> CarKind {
        match self {
            Kind::Car => CarKind::Sedan,
            Kind::Van => CarKind::Van,
            Kind::Truck | Kind::Dumper => CarKind::Truck,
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
pub const UNITS: i64 = TICK_RATE as i64 * 256;

/// Traffic is a pure function of seed and time, which is what lets every
/// player see the same road without sending vehicles over the network.
#[derive(Clone, Debug)]
pub struct Traffic {
    /// They hardly ever change, so copies of a world share them until one of them does.
    pub vehicles: Arc<Vec<Vehicle>>,
    /// Whether there is a hole in the road to go round.
    pub hole: bool,
    /// Traffic that never comes round again, on the endless road.
    pub stream: Option<cutup::Stream>,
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
        Self { vehicles: Arc::new(vehicles), hole: false, stream: None }
    }

    /// Turns round whoever would come towards us, and those are in more of a hurry than the others.
    pub(crate) fn all_one_way(&mut self) {
        for v in Arc::make_mut(&mut self.vehicles).iter_mut().filter(|v| v.speed < 0.0) {
            v.speed = 62.0 + v.speed;
            if v.kind == Kind::Truck {
                v.kind = Kind::Van;
            }
        }
    }

    fn change(&mut self, index: usize) -> &mut Vehicle {
        &mut Arc::make_mut(&mut self.vehicles)[index]
    }

    /// As random as the seed. The cars of the players are among them and have no start. There were four when the rounds
    /// were written down, and more must not change those.
    fn mixed(&self) -> u64 {
        let ordinary = self.vehicles.iter().filter(|v| !matches!(v.kind, Kind::Own(_)));
        ordinary.fold(7_u64, |h, v| h.rotate_left(5) ^ v.start as u64).rotate_left(5 * 4)
    }

    /// Lets the legendary car of a road take the place of an ordinary one, in about two
    /// rounds out of three and somewhere else each time.
    pub fn invite(&mut self, road: Road) {
        if self.vehicles.iter().any(|v| matches!(v.kind, Kind::Legend(_))) {
            return;
        }
        // The starts are as random as the seed, and the same for everyone. It drives on
        // during the countdown. With a longer lead, those who mind the traffic would only
        // catch up with it at the end.
        let mut rng = Rng(self.mixed());
        // Nobody is fast on the way up the mountain, so there it is in the slow lane.
        let slow = road == Road::MidnightSpiral;
        let (from, room) = if slow { (-200.0, 250.0) } else { (-150.0, 400.0) };
        let (comes, place) = (rng.next() < 0.67, from + rng.next() * room - LOOP_START);
        let near = |v: &Vehicle| (v.start - (place * UNITS as f32) as i64).abs();
        let ordinary = Arc::make_mut(&mut self.vehicles).iter_mut().filter(|v| v.kind == Kind::Car && v.speed > 0.0 && (!slow || v.speed < 25.0));
        if let Some(v) = ordinary.min_by_key(|v| near(v)).filter(|_| comes) {
            (v.kind, v.color) = (Kind::Legend(road.legend()), 0);
        }
    }

    pub fn position(&self, index: usize, time: f32) -> f32 {
        let v = &self.vehicles[index];
        if let Some(stream) = &self.stream {
            return stream.position(v, time);
        }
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
    /// Falls as slowly as on the moon. See `Twist::Moon`.
    pub moon: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BallEvent {
    None,
    Holed,
    /// Reached the hole too fast.
    Skipped,
    Barrier,
    /// Down where it can't be played from. Only on the putting course.
    Lost,
}

impl Ball {
    pub fn resting_at(x: f32, s: f32) -> Self {
        Self { pos: Vec3 { x, y: BALL_RADIUS, s }, vel: Vec3::default(), curl: 0.0, teed: true, moon: false }
    }

    pub fn on_ground(&self) -> bool {
        self.pos.y <= BALL_RADIUS + 0.02
    }

    /// What pulls it down while it is in the air.
    pub(crate) fn gravity(&self, road: Road) -> f32 {
        let usual = road.gravity(self.pos.s);
        if self.moon { usual * MOON } else { usual }
    }

    fn step(&mut self, road: Road, dt: f32) -> BallEvent {
        if road == Road::PuttPalace {
            // A look ahead, without what moves. In play `World::roll` knows the hole and the time.
            return putt::hole_at(self.pos.s).roll(self, None, dt);
        }
        if road == Road::QuarryDrop {
            return quarry::roll(self, dt);
        }
        if studio::is_by_ramp(road, self.pos.s) {
            return studio::roll(road, self, dt);
        }
        let mut event = BallEvent::None;
        if self.teed {
            return event;
        }
        let grounded = self.on_ground() && self.vel.y.abs() < 0.5;
        let ground = road.ground(self.pos.x, self.pos.s);
        let slowdown = match ground {
            _ if !grounded => AIR_SLOWDOWN,
            Ground::Sand => SAND_SLOWDOWN,
            _ => ROLL_SLOWDOWN * road.drag(self.pos.s),
        } * dt;
        if grounded && self.pos.x > HALF_ROAD {
            // Out on the beach it goes any way it likes, until it is slow. Then it rolls
            // down the sand and back to the road.
            let speed = self.vel.x.long_side(self.vel.s);
            if speed < 3.0 || self.vel.x < 0.0 && self.vel.s.abs() < 3.0 {
                let home = 4.0 + ((self.pos.x - HALF_ROAD) * 0.3).min(10.0);
                self.vel.x -= (home + self.vel.x) * 2.0 * dt;
                self.vel.s *= 1.0 - 2.0 * dt;
            } else {
                let keep = 1.0 - slowdown / speed.max(slowdown);
                self.vel.x *= keep;
                self.vel.s *= keep;
            }
        } else {
            self.vel.s -= self.vel.s.clamp(-slowdown, slowdown);
        }
        if grounded && self.pos.x <= HALF_ROAD {
            self.vel.s -= GRAVITY * road.climb(self.pos.s) * dt;
            if let Some(flow) = road.flow(self.pos.s)
                && self.vel.s < flow
            {
                self.vel.s = (self.vel.s + ROLL_SLOWDOWN * 1.5 * dt).min(flow);
            }
            let on_belt = road == Road::FinalApproach && airport::on_belt(self.pos.x, self.pos.s);
            if on_belt && self.vel.s < airport::SLATS {
                self.vel.s = (self.vel.s + airport::CARRIES * dt).min(airport::SLATS);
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
            } else if self.vel.s.abs() < harddrive::SLOW && road.carry(self.pos.x, self.pos.s).is_some() {
                // It stays on the disk and rides to its end.
                self.vel.x += ((-self.pos.x * 3.0).clamp(-pull, pull) - self.vel.x * 0.8) * dt;
            } else if self.vel.s.abs() < slow && !on_belt {
                // The road slopes, so slow balls roll out of traffic to your side, and
                // settle where a car can still get a good run at them.
                let off = GUTTER - self.pos.x;
                self.vel.x += ((off * 3.0).clamp(-pull, pull) - self.vel.x * 0.8) * dt;
            }
        }
        if !grounded {
            self.vel.y -= self.gravity(road) * dt;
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
        if road == Road::HardDrive {
            if let Some(c) = road.carry(self.pos.x, self.pos.s) {
                self.pos.s += c * dt;
            }
            if let Some(more) = harddrive::sling(self.pos.x, (before.1, self.pos.s), self.vel.s, f32::MAX) {
                self.vel.s += more;
            }
        }

        if self.pos.y < BALL_RADIUS {
            self.pos.y = BALL_RADIUS;
            let spring = if ground == Ground::Sand { 0.12 } else { 0.45 };
            self.vel.y = if self.vel.y < -3.0 { -self.vel.y * spring } else { 0.0 };
        }
        hops::step(road, self, before);
        // A deck stops it at its front edge as well, and lets it land on top.
        if road.decks().is_empty()
            && let Some(top) = road.ceiling(self.pos.s)
            && self.pos.y > top - BALL_RADIUS
        {
            self.pos.y = top - BALL_RADIUS;
            self.vel.y = -self.vel.y.abs() * 0.4;
        }
        let side = self.pos.x.sign();
        let (edge, way) = road.wall(side, self.pos.s);
        let (sin, cos) = way.sine_cosine();
        let edge = edge - BALL_RADIUS / cos;
        if self.pos.x.abs() > edge {
            self.pos.x = edge * side;
            self.curl = 0.0;
            let n = (side * cos, -side * sin);
            let meeting = self.vel.x * n.0 + self.vel.s * n.1;
            if meeting > 0.0 {
                if meeting > 2.0 {
                    event = BallEvent::Barrier;
                }
                if road.guides() && self.vel.s.abs() > self.vel.x.abs() * 0.5 {
                    let speed = self.vel.x.long_side(self.vel.s);
                    self.vel.x *= -0.35;
                    let along = ((speed * 0.97).squared() - self.vel.x.squared()).max(0.0).sqrt();
                    self.vel.s = along.max(self.vel.s.abs()).signed_like(self.vel.s);
                } else {
                    self.vel.x -= n.0 * meeting * 1.6;
                    self.vel.s -= n.1 * meeting * 1.6;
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
            if before.abs() > SKIP_SPEED && !matches!(kind, Kind::Truck | Kind::Dumper) && n.s.abs() > 0.8 {
                // A fast ball skips over the roof. Trucks are too tall: lob those.
                self.pos.y = h + BALL_RADIUS;
                self.vel = Vec3 { x: self.vel.x * 0.5, y: 5.0, s: before * 0.85 };
                return -along;
            }
            // Bumpers knock the ball aside, towards the shoulder where traffic
            // leaves it alone, rather than batting it back or carrying it off.
            if n.s.abs() > 0.8 {
                // Beside a dump truck there is only room on the left, and it would push the ball along for ever.
                let side = if self.pos.x < x || kind == Kind::Dumper { -1.0 } else { 1.0 };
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
    Some((Ball { pos, vel: Vec3 { x: vx, y: v[1], s: vs }, curl, teed: false, moon: ball.moon }, meeting.max(0.0)))
}

/// The same with what the ground makes of it.
fn hit(car: &Car, ball: &Ball, road: Road, lob: bool) -> Option<(Ball, f32)> {
    if road == Road::PuttPalace {
        return felt::hit(car, ball, lob);
    }
    if road == Road::HardDrive {
        // One of them may be on the disk and the other beside it.
        let past = road.carry(ball.pos.x, ball.pos.s).unwrap_or(0.0) - road.carry(car.x, car.s).unwrap_or(0.0);
        let seen = Ball { vel: Vec3 { s: ball.vel.s + past, ..ball.vel }, ..*ball };
        let (mut after, meeting) = quarry::hit(car, &seen, lob)?;
        after.vel.s -= past;
        return Some((after, meeting));
    }
    if road.hilly() {
        return quarry::hit(car, ball, lob);
    }
    if car.fall.caught() { None } else { touch(car, ball, lob) }
}

/// The hit that will happen if the car keeps going as it is, within `seconds`.
pub fn upcoming_hit(car: &Car, ball: &Ball, road: Road, lob: bool, seconds: f32) -> Option<Ball> {
    hit_within(car, ball, road, lob, seconds).map(|(after, _)| after)
}

/// The same, and how many seconds from now that is.
pub(crate) fn hit_within(car: &Car, ball: &Ball, road: Road, lob: bool, seconds: f32) -> Option<(Ball, f32)> {
    let (mut car, mut ball) = (*car, *ball);
    let dt = 1.0 / 120.0;
    for step in 0..(seconds / dt) as usize {
        if let Some((after, meeting)) = hit(&car, &ball, road, lob) {
            return (meeting > 1.0).then_some((after, step as f32 * dt));
        }
        car.x += car.velocity_x() * dt;
        car.s += car.velocity_s() * dt / (1.0 - road.curvature(car.s) * car.x);
        if let Some(c) = road.carry(car.x, car.s) {
            car.s += c * dt;
        }
        ball.step(road, dt);
    }
    None
}

/// Where a shot would go with no traffic in the way. Ends when it stops.
pub fn predict(ball: Ball, road: Road, seconds: f32) -> (Vec<Vec3>, BallEvent) {
    follow(ball, road, seconds, |_, _| {})
}

/// The same with something that the ball `meets` after each of its steps, which is told how many seconds have passed.
pub(crate) fn follow(mut ball: Ball, road: Road, seconds: f32, mut meets: impl FnMut(&mut Ball, f32)) -> (Vec<Vec3>, BallEvent) {
    let mut path = vec![ball.pos];
    let dt = 1.0 / 60.0;
    for i in 0..(seconds / dt) as usize {
        let event = ball.step(road, dt);
        meets(&mut ball, (i + 1) as f32 * dt);
        if i % 3 == 0 {
            path.push(ball.pos);
        }
        if event == BallEvent::Holed {
            path.push(ball.pos);
            return (path, event);
        }
        let still = match road {
            Road::PuttPalace => ball.vel.x.long_side(ball.vel.s) < 0.1 && ball.vel.y.abs() < 0.1,
            _ if road.hilly() => ball.pos.y <= road.floor(ball.pos.x, ball.pos.s) + BALL_RADIUS + 0.03 && ball.vel.s.abs() < 0.1,
            _ => ball.on_ground() && ball.vel.s.abs() < 0.1,
        };
        // On a disk that turns it rides on.
        if still && road.carry(ball.pos.x, ball.pos.s).is_none() {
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
    /// On the putting course: the ball is in the cup of this hole, counted from 0, after so many strokes.
    Sunk(u8, u32),
    /// Out of strokes or time on this hole.
    GaveUp(u8),
    /// Play goes on at this hole. The ball lies on its tee and the car stands behind it.
    NextHole(u8),
    /// The ball fell into a pit, and lies where it was hit from again.
    BallLost,
    /// Done with the last of the nine holes. Takes the place of `Holed` there.
    RoundOver,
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
    /// That was a touch in Cut Up, and so many are left until the points start over. With none left they just did.
    Touched(u8),
    /// Another player's car hit ours, and how much speed that changed in m/s. Hurts nobody.
    Shoved(f32),
    /// It leans on ours, and they slide along each other this fast in m/s.
    Rub(f32),
    /// Near miss: how close (m) and the style points earned.
    NearMiss(f32, f32),
    /// Cut up traffic: changed lanes this many seconds before running into somebody, whether
    /// into a gap between two, and the style points earned.
    CutUp(f32, bool, f32),
    /// Between two others, close to both, and the points earned. Only on the endless road, like the next.
    Threaded(f32),
    /// Went by somebody in the next lane a lot faster than them, and the points earned.
    Overtook(f32),
    /// A friend went through the same gap just before or after, and the points earned.
    Together(f32),
    /// Finished a drift cleanly: seconds and style points.
    Drift(f32, f32),
    /// Slid along a wall without touching it: how close (m) and style points.
    WallPass(f32, f32),
    /// Seconds in the air before a landing that broke nothing, the points earned, and whether it was clean. Only in the
    /// quarry and the film studio.
    Flew(f32, f32, bool),
    /// Something on a bike that ended on both wheels: for how many seconds or how many times round, and the points
    /// earned. See `Move`.
    Trick(Move, f32, f32),
    /// Something daring on a film set, and the points earned.
    Stunt(studio::Trick, f32),
    /// Style took a stroke off.
    StyleStroke,
    /// The player got out, and whether that was at speed.
    GotOut(bool),
    /// The player sits in a car again.
    GotIn,
    /// The driver was thrown out for good, or someone on foot was hit too hard.
    Died,
    /// In their own car again after that.
    CameBack,
    /// A ghost got on something, or off it.
    Hopped(bool),
    /// Somebody else was quicker, or it drove off.
    Refused,
    /// The driver of this vehicle was thrown out of it.
    Evicted(u32),
    /// A punch, and whether it landed.
    Punched(bool),
    /// Somebody knocked the player down with one.
    Floored,
    /// The player on foot was hit, with how fast that was.
    Thrown(f32),
    Jumped,
    /// The driver of this vehicle is held up and says so.
    Honk(u32),
    /// A hit that damaged the car: where it landed and how hard.
    Struck(Blow),
    /// This part of the car just got a step worse. See `Damage::step`.
    Broke(Part),
    /// The car has taken too much and won't go any further.
    Disabled,
    /// This part is as good as new, and with `Repaired` so is the rest.
    Mended(Part),
    Repaired,
    /// This empty car just came down on its wheels again, or on another side, that somebody pushed over.
    Heaved(u32, bool),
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

/// How a round can be sillier than usual. For everybody in it, except the mirror. Rounds with one
/// are for no leaderboard, and a recording knows nothing of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Twist {
    /// Balls fly as they would on the moon.
    Moon,
    /// The boost never runs out. Where there are no engines it does: that would be one.
    FullTank,
    /// Only the handbrake works.
    NoBrakes,
    /// Left is right.
    Mirror,
    /// Giant golf balls roll down the hill. Only where there are no engines.
    Fore,
    /// Nobody sees far. It changes nothing but that.
    Fog,
}

/// Share of the usual gravity for a ball on the moon.
const MOON: f32 = 0.4;

#[derive(Clone, Debug)]
pub struct World {
    pub mode: Mode,
    /// Who decides what traffic does.
    pub role: Role,
    pub road: Road,
    /// How easily cars break.
    pub harm: Harm,
    pub weather: Weather,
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
    /// Stacks of straw that somebody has knocked out of the way, one bit each. On Hard Drive, the blocks that
    /// somebody has burst.
    pub(crate) strewn: Option<u64>,
    /// How many rows of blocks before the hill of Hard Drive the car has come through one after the other, as it
    /// should. Nothing else has any.
    pub(crate) clean: Option<u8>,
    /// Seconds until a crashed car is back on the road.
    pub crashed: f32,
    pub invulnerable: f32,
    pub near_misses: u32,
    pub cuts: u32,
    pub crashes: u32,
    pub style: f32,
    /// Near misses, cuts and drifts in a row, and seconds left to keep the run going.
    pub combo: u32,
    pub combo_left: f32,
    /// Time since touching traffic, so a clipped car can't pay out as a near miss.
    touched: f32,
    /// Points this drift will pay if it ends cleanly, and how long it has lasted.
    pub drift_points: f32,
    drift_seconds: f32,
    /// What the player is showing on a bike. Nothing on four wheels has any.
    pub tricks: Option<Tricks>,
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
    /// Seconds for which the driver of the legendary car still dares to flee. Below
    /// zero they have pulled over, and that is how long they need to calm down.
    nerve: f32,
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
    /// The last time each of them was right in the way: how many seconds away it was, and when.
    in_way: Vec<(f32, f32)>,
    /// The player, while out of the car. `car` then only says where they are.
    pub foot: Option<Walker>,
    pub life: Life,
    /// How many times the player has died this round.
    pub deaths: u8,
    /// The other players' cars, as far as they can be touched.
    pub rivals: Rivals,
    /// What the other players drive, for ghosts to ride on.
    pub driven: Vec<Driven>,
    /// The vehicle the player drives, or drove last. Everyone's own car has a number
    /// too, after all the traffic.
    pub ride: u32,
    /// The player's place on the grid, by which vehicles are kept for them.
    pub me: u8,
    /// How far the repair is, 0..1, of which part, and the step of the last one.
    pub fixing: f32,
    pub mending: Option<Part>,
    mended: u32,
    /// Vehicles that some player drives, so they are nowhere among the traffic.
    pub(crate) taken: Vec<bool>,
    /// Vehicles whose drivers were just thrown out.
    pub(crate) evicted: Vec<u32>,
    /// The drivers that the player threw out.
    pub foes: Vec<Foe>,
    /// The other players who are on foot.
    pub people: Vec<(u8, Walker)>,
    /// The round over nine holes, on the putting course. Nothing else has one.
    pub putt: Option<putt::Round>,
    /// The run on the endless road. Nothing else has one.
    pub cut: Option<cutup::Run>,
    /// What there is to know about the chase, in a round of Getaway.
    pub chase: Option<chase::Chase>,
    /// The jumps in the quarry or the film studio. Nothing else has one.
    pub quarry: Option<quarry::Flight>,
    /// Everybody else who pushes at a car right now, to turn it back onto its wheels. Only on the hilly roads.
    pub heavers: Vec<Walker>,
    /// What is different about this round. Nearly always nothing.
    pub twist: Option<Twist>,
    /// The help that counts for the rider of a bike: see `settled`. Nothing on four wheels has any.
    riding: Option<Help>,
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
        Arc::make_mut(&mut traffic.vehicles).extend([Vehicle {
            kind: Kind::Own(CarKind::default()),
            x: 1000.0,
            speed: 0.0,
            color: 0,
            start: 0,
        }; PLAYERS]);
        let mut world = Self {
            foot: None,
            life: Life::Alive,
            deaths: 0,
            rivals: Rivals::default(),
            driven: Vec::new(),
            ride,
            me: 0,
            fixing: 0.0,
            mending: None,
            mended: 0,
            taken: vec![false; traffic.vehicles.len()],
            evicted: Vec::new(),
            foes: Vec::new(),
            people: Vec::new(),
            putt: None,
            cut: None,
            chase: None,
            quarry: None,
            heavers: Vec::new(),
            twist: None,
            mode,
            road: Road::default(),
            harm: Harm::default(),
            weather: Weather::default(),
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
            nerve: bodies::NERVE,
            ahead: vec![false; traffic.vehicles.len()],
            in_way: vec![(f32::MAX, f32::MIN); traffic.vehicles.len()],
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
            strewn: None,
            clean: None,
            crashed: 0.0,
            invulnerable: 4.0,
            near_misses: 0,
            cuts: 0,
            crashes: 0,
            style: 0.0,
            combo: 0,
            combo_left: 0.0,
            touched: 0.0,
            drift_points: 0.0,
            drift_seconds: 0.0,
            tricks: None,
            riding: None,
            wall: NO_WALL,
            hit_cooldown: 0.0,
            stroke_cooldown: 0.0,
            skip_cooldown: 0.0,
        };
        world.hold_traffic(GRID + 30.0, GRID - ROW - 14.0);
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
        (self.car.x, self.car.s) = if self.chase.is_some() { chase::grid(slot) } else if self.is_meet() { meet::grid(slot) } else { grid(slot) };
        if self.mode == Mode::Golf {
            self.ball.pos.x = self.car.x;
        }
        self.ride = self.own(slot);
        self.me = slot as u8;
        self.set_player(slot, self.car.kind, 0);
        self.tee_up();
    }

    /// Time to show off the cars before the countdown.
    pub fn show_intro(&mut self) {
        if self.is_meet() {
            // Nobody is waiting for a start there.
            return;
        }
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
        if road == Road::PuttPalace {
            self.open_putt();
        } else if road == Road::CutUp {
            self.open_cut();
        } else if road == Road::QuarryDrop {
            self.open_quarry();
        } else if road == Road::MovieStudio {
            self.open_studio();
        } else if road == Road::FinalApproach {
            self.open_airport();
        } else if road == Road::HardDrive {
            self.open_harddrive();
        } else if road.is_meet() {
            self.open_meet();
        } else if road.coasts() {
            self.open_hill();
        } else {
            self.traffic.invite(road);
        }
        self
    }

    pub fn with_harm(mut self, harm: Harm) -> Self {
        // Nothing breaks on the endless road, whatever was asked for: there is no time to mend it. Nor without an engine.
        // A meet has no setting for it.
        self.harm = if self.is_cut_up() || self.is_downhill() { Harm::Off } else if self.is_meet() { Harm::Normal } else { harm };
        self
    }

    pub fn with_weather(mut self, weather: Weather) -> Self {
        self.weather = weather;
        self
    }

    /// Bends the rules of the round, before play starts.
    pub fn with_twist(mut self, twist: Option<Twist>) -> Self {
        self.set_twist(twist);
        self
    }

    /// The same for a world that is there already, once everybody is in their place.
    pub fn set_twist(&mut self, twist: Option<Twist>) {
        self.twist = twist;
        self.ball.moon = twist == Some(Twist::Moon);
        for guest in &mut self.guests {
            guest.ball.moon = self.ball.moon;
        }
    }

    /// What a twist makes of the player's hands and feet.
    fn twisted(&self, input: Input) -> Input {
        match self.twist {
            Some(Twist::Mirror) => Input { steer: -input.steer, ..input },
            // At walking pace the pedal is for reversing, or nobody would ever get away from a wall.
            Some(Twist::NoBrakes) if self.car.speed * self.car.drift.cosine() > 2.5 => Input { brake: 0.0, ..input },
            _ => input,
        }
    }

    /// How much help there is now, with this choice. That of a bike's rider is settled before they ride off: another
    /// one counts once it stands. Nobody changes their mind between a jump and the landing.
    pub fn help(&self, choice: Help) -> Help {
        let b = self.car.balance();
        // Some rounds begin rolling.
        let stands = self.played < TICK_RATE || self.car.speed.abs() < 1.0 && !b.flying && b.pitch == 0.0;
        match self.riding {
            // Whoever walks says nothing about it.
            Some(help) if self.car.kind.is_bike() && (self.foot.is_some() || !stands) => help,
            _ => choice,
        }
    }

    /// The same for all that a player does.
    fn settled(&mut self, input: Input) -> Input {
        if !self.car.kind.is_bike() {
            self.riding = None;
            return input;
        }
        let help = self.help(input.help);
        if self.foot.is_none() {
            self.riding = Some(help);
        }
        // These two never go together: see `Pressed::is_sound`.
        Input { help, raw_steering: input.raw_steering && help != Help::Relaxed, ..input }
    }

    /// Picks the car, before play starts.
    pub fn with_car(mut self, kind: CarKind) -> Self {
        (self.car.kind, self.car.bike) = (kind, None);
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
        let other = self.traffic.vehicles[own].kind != Kind::Own(kind);
        *self.traffic.change(own) = Vehicle { kind: Kind::Own(kind), color: paint, ..self.traffic.vehicles[own] };
        // At a meet it may stand somewhere already, as something else.
        if let Some(l) = self.loose.iter_mut().find(|l| l.vehicle as usize == own) {
            let spec = kind.spec();
            (l.body.half_width, l.body.half_length, l.body.mass) = (spec.half_width, spec.half_length, spec.mass);
            if other {
                // A bike may lie there, and a car on its side or its roof. The new one stands on its wheels.
                (l.roll, l.roll_speed) = (0.0, 0.0);
            }
        }
    }

    /// Lowest wins in every mode. In a race it is simply the time.
    pub fn score(&self) -> f32 {
        if let Some(round) = &self.putt {
            // Strokes are all that counts, and time only breaks a tie.
            return round.total() as f32 * 1000.0 + round.spent as f32 / TICK_RATE as f32;
        }
        if self.is_cut_up() {
            // The most points win.
            return -(self.points() as f32);
        }
        self.clock + self.net_strokes() as f32 * STROKE_SECONDS
    }

    pub fn style_strokes(&self) -> u32 {
        if self.mode == Mode::Race || self.putt.is_some() {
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
        let close = 1.0 - gap / if self.car.kind.is_bike() { NEAR_ON_A_BIKE } else { NEAR_MISS_GAP };
        // Squeezing past oncoming traffic pays the most.
        let fast = (closing / 40.0).min(2.6);
        let streak = self.streak();
        // Sliding past sideways is worth a good deal more.
        let sideways = 1.0 + self.car.drift.abs();
        let points = 100.0 * (0.5 + close) * fast * streak * sideways * self.showing();
        self.boost = (self.boost + (0.06 + 0.08 * close) * fast).min(1.0);
        events.push(Event::NearMiss(gap, points));
        self.earn(points, events);
    }

    /// Late, fast and into a tight spot is worth the most. `late` is 0..1.
    fn cut_up(&mut self, late: f32, tight: bool, closing: f32, events: &mut Vec<Event>) {
        self.cuts += 1;
        self.combo += 1;
        self.combo_left = COMBO_SECONDS;
        let fast = (closing / 40.0).min(2.0);
        let streak = self.streak();
        let points = 80.0 * (0.4 + late) * fast * streak * self.showing() * if tight { 1.5 } else { 1.0 };
        self.boost = (self.boost + (0.03 + 0.05 * late) * fast).min(1.0);
        events.push(Event::CutUp((1.0 - late) * CUT_SECONDS, tight, points));
        self.earn(points, events);
    }

    /// Whether somebody other than `passed` is just ahead or behind in the lane the car is in now.
    fn is_between(&self, passed: usize, half_width: f32) -> bool {
        self.near.iter().any(|&i| {
            i as usize != passed
                && self.vehicle(i as usize).is_some_and(|b| {
                    (b.s - self.car.s).abs() < CUT_ROOM && (b.x - self.car.x).abs() < b.half_width + half_width
                })
        })
    }

    fn earn(&mut self, points: f32, events: &mut Vec<Event>) {
        let before = self.style_strokes();
        // A long run would lose fractions in the rounding.
        self.style += if self.is_cut_up() { points.round() } else { points };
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
        let input = self.twisted(input.rounded());
        let input = self.coast(input);
        if self.role != Role::Guided {
            self.tick += 1;
            self.time = self.tick as f32 / TICK_RATE as f32;
            self.flow();
            self.move_the_rest(events);
        }
        if self.foot.is_none() {
            if self.putt.is_some() {
                self.feel(input, false, events);
            } else if self.crashed > 0.0 {
                // The end of a run is a crash, and that goes on until everything has come to rest.
                let locked = Input { handbrake: true, ..Input::default() };
                self.car.step(locked, false, self.road, self.harm, self.weather, DT);
                self.car_against_traffic(events);
            } else {
                let before = self.car.fall;
                self.car.step(input, false, self.road, self.harm, self.weather, DT);
                self.mind_flight(before, events);
                self.fall_in(events);
            }
        }
        if self.mode == Mode::Golf && self.putt.is_none() {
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
        let input = self.twisted(input.rounded());
        let input = self.settled(input);
        let input = self.coast(input);
        self.tick += 1;
        self.time = self.tick as f32 / TICK_RATE as f32;
        match self.phase {
            Phase::Ready(_) if self.tick < self.go => {
                self.phase = Phase::Ready((self.go - self.tick) as f32 / TICK_RATE as f32);
                if self.is_cut_up() {
                    self.roll_up();
                    return;
                }
                self.car.launch_control(input, DT);
                self.car.point(&input);
                self.refresh_ahead();
                return;
            }
            Phase::Ready(_) => {
                self.phase = Phase::Playing;
                if let Some(round) = &mut self.putt {
                    round.since = self.tick;
                }
            }
            Phase::Playing => {}
            Phase::Done => {
                if self.role == Role::Guided {
                    // The match goes on for the others.
                    self.flow();
                    self.move_the_rest(events);
                }
                if self.putt.is_some() {
                    // The last ball is still dropping.
                    self.move_ball(&mut Vec::new());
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
        if self.is_cut_up() {
            self.keep_going();
            self.flow();
        } else if self.combo_left <= 0.0 {
            self.combo = 0;
        }

        if self.twist == Some(Twist::FullTank) {
            self.boost = 1.0;
        } else if self.is_meet() && !input.boost && !input.run {
            // There is nobody to win it from: whoever lets go has it back in a few seconds.
            self.boost = (self.boost + REFILL * DT).min(1.0);
        }
        self.keep_round(events);
        if self.phase == Phase::Done {
            return;
        }
        self.move_the_rest(events);
        let from = self.car.s;
        // Whoever is done with a hole in a match stays out of every car.
        let stays = self.putt.is_some_and(|round| round.watching);
        let input = Input { door: input.door && !stays, fix: input.fix && !stays, ..input };
        // Nobody gets out in the middle of a motorway.
        let input = if self.is_cut_up() { Input { door: false, fix: false, ..input } } else { input };
        if self.foot.is_some() {
            match self.life {
                Life::Alive => self.on_foot(input, events),
                Life::Dying(since) => self.lie(since, input, events),
                Life::Ghost { since, on } => self.haunt(since, on, input, events),
            }
        } else if self.putt.is_some() {
            self.drive_on_felt(input, events);
        } else if self.crashed > 0.0 {
            // Slides to a stop along with everything it hit.
            self.crashed -= DT;
            let locked = Input { handbrake: true, ..Input::default() };
            let before = self.car.fall;
            self.car.step(locked, false, self.road, self.harm, self.weather, DT);
            self.mind_flight(before, events);
            self.off_boards();
            self.car_against_traffic(events);
            self.fall_in(events);
            if self.crashed <= 0.0 {
                self.crashed = 0.0;
                // Whoever may get out turns the car over by hand. Anybody else is set right, broken down or not.
                let stays = if self.car.is_overturned() { !self.is_set_right() } else { self.disabled() };
                if stays && !self.car.fall.caught() {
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
            let (before, high) = (self.car.body(), self.car.fall);
            let engine = self.car.damage;
            let blow = self.car.step(input, boosting, self.road, self.harm, self.weather, DT);
            if self.car.damage.step(Part::Engine) > engine.step(Part::Engine) {
                // From too many revs: what a hit breaks comes below.
                events.push(Event::Broke(Part::Engine));
                if self.disabled() && !engine.is_stuck() {
                    events.push(Event::Disabled);
                }
            }
            for blow in [blow, self.off_boards()].into_iter().flatten() {
                if self.foot.is_some() || self.crashed > 0.0 {
                    break;
                }
                let lost = blow.lost;
                self.drop_drift();
                self.wear(blow, events);
                if self.throws_out((before.vx, before.vs), lost) {
                    self.fly_out(blow, events);
                } else if self.throws_off(lost) {
                    self.throw_off(blow, events);
                } else if self.wrecks(lost) {
                    self.crash(events);
                } else {
                    if self.is_cut_up() {
                        self.end_combo();
                        if self.touched <= 0.0 && self.invulnerable <= 0.0 {
                            self.touch(events);
                        }
                        self.touched = 0.6;
                    }
                    events.push(if lost > 1.5 { Event::Bump(lost) } else { Event::Scrape });
                }
            }
            if self.foot.is_none() && self.car.balance().lost {
                self.lose_it(events);
            }
            if self.foot.is_none() {
                self.play_part(before.s, events);
                self.run_down(before.s, events);
                self.meet_airport(before.s, events);
                self.mind_flight(high, events);
                self.mind_tumble(events);
            }
            if self.foot.is_none() {
                self.off_loads(events);
                self.car_against_traffic(events);
            }
            if self.foot.is_none() {
                self.fall_in(events);
                self.score_drift(events);
                self.score_tricks(events);
            }
        }
        self.mind_blocks(from, events);
        if let Some((x, s)) = self.rivals.punched.take() {
            self.take_punch(x, s, events);
        }
        self.mind_foes(events);
        self.mind_friends(events);
        if self.role == Role::Guided {
            self.against_rivals(events);
        }
        if self.is_cut_up() || self.is_meet() {
            return;
        }
        if self.chase.is_some() {
            // It is over when the referee says so.
            return self.mind_chase(from, events);
        }
        if self.mode == Mode::Race {
            if self.car.s >= COURSE_LENGTH && self.life == Life::Alive {
                self.phase = Phase::Done;
                events.push(Event::Finished);
            }
            return;
        }
        self.mind_guests();
        if self.crashed <= 0.0 && self.foot.is_none() {
            self.strike(input.lob, events);
            self.strike_guests(input.lob, events);
        }
        self.move_ball(events);
        self.bump_balls(events);
    }

    fn car_against_traffic(&mut self, events: &mut Vec<Event>) {
        self.watch_port();
        let spec = self.car.kind.spec();
        for k in 0..self.near.len() {
            let i = self.near[k] as usize;
            let Some(theirs) = self.vehicle(i) else { continue };
            let ds = theirs.s - self.car.s;
            let was_ahead = std::mem::replace(&mut self.ahead[i], ds > 0.0);
            let (half_width, half_length) = self.car.extent(&spec);
            let gap = (theirs.x - self.car.x).abs() - theirs.half_width - half_width;
            let nearing = self.car.velocity_s() - theirs.vs;
            // The ground may move under one of them, or under both.
            let ride = match (self.road.carry(self.car.x, self.car.s), self.carried(i, &theirs)) {
                (None, None) => None,
                (mine, theirs) => Some(mine.unwrap_or(0.0) - theirs.unwrap_or(0.0)),
            };
            let nearing = ride.map_or(nearing, |r| nearing + r);
            if gap < 0.0 && ds > 0.0 && nearing > 10.0 {
                self.in_way[i] = ((ds - theirs.half_length - half_length).max(0.0) / nearing, self.time);
            }
            if ds.abs() > 20.0 {
                continue;
            }
            if was_ahead != (ds > 0.0) && gap >= 0.0 {
                let closing = nearing.abs();
                let clean = self.touched <= 0.0 && self.invulnerable <= 0.0 && self.crashed <= 0.0;
                if self.car.speed > 20.0 && closing > 10.0 && clean {
                    let (left, when) = std::mem::replace(&mut self.in_way[i], (f32::MAX, f32::MIN));
                    // Only right after it: whoever stays beside somebody for a while just overtakes.
                    if was_ahead && self.car.speed > 30.0 && left < CUT_SECONDS && self.time - when < CUT_SECONDS * 1.5 {
                        let tight = self.is_between(i, half_width);
                        self.cut_up(1.0 - left / CUT_SECONDS, tight, closing, events);
                        self.squeezed_by(i);
                    }
                    if gap < if self.car.kind.is_bike() { NEAR_ON_A_BIKE } else { NEAR_MISS_GAP } {
                        self.near_miss(gap, closing, events);
                        self.squeezed_by(i);
                    }
                    if was_ahead {
                        self.passed(theirs.x > self.car.x, gap, closing, events);
                    }
                }
            }
            if self.invulnerable > 0.0 {
                continue;
            }
            let mut mine = self.car.body();
            if let Some(r) = ride {
                mine.vs += r;
            }
            let before = (mine.vx, mine.vs);
            if self.traffic.vehicles[i].kind == Kind::Dumper && (0.0..Kind::Dumper.size().1 - 1.2).contains(&mine.y) {
                // They are as tall as a house.
                mine.y = theirs.y;
            }
            let solid = Solid::of(self.car.kind, &mine, self.car.balance().lean, true);
            let Some(contact) = solid.meets(&self.solid(i, &theirs)) else { continue };
            let mut theirs = theirs;
            let push = mine.collide(&mut theirs, contact);
            let push = if self.car.kind.is_bike() { self.brush(&mut mine, &theirs, contact, before, push) } else { push };
            if self.car.kind.is_bike() {
                self.pull_clear(i, &mut mine, &theirs);
            }
            let slot = self.wake(i);
            self.loose[slot].body = theirs;
            let drove = self.loose[slot].wrecked.is_none() && self.loose[slot].empty.is_none();
            self.loose[slot].hurt(push / theirs.mass);
            if drove && let Some(c) = self.carried(i, &theirs) {
                // From here on it slides over the disk, and no longer drives across it.
                self.loose[slot].body.vs -= c;
            }
            if let Some(r) = ride {
                self.car.take(&Body { vs: mine.vs - r, ..mine });
            } else {
                self.car.take(&mine);
            }
            let high = self.traffic.vehicles[i].kind.size().1;
            self.car.jolt_on_road((mine.vx - before.0, mine.vs - before.1), high);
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
            let blow = Blow::on(&mine, lost, contact.at, contact.normal);
            self.wear(blow, events);
            if self.throws_out(before, lost) {
                self.fly_out(blow, events);
                return;
            }
            if self.throws_off(lost) {
                self.throw_off(blow, events);
                return;
            }
            // How hard it was for two of the same weight, or a heavy car could plow through all of a run.
            let felt = if self.is_cut_up() { lost.max((lost + gained) / 2.0) } else { lost };
            let wrecked = self.wrecks(felt) && self.putt.is_none();
            if fresh && !wrecked && self.invulnerable <= 0.0 {
                self.touch(events);
            }
            if wrecked {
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

    pub(crate) fn crash(&mut self, events: &mut Vec<Event>) {
        self.crashed = CRASH_SECONDS;
        self.crashes += 1;
        self.boost *= 0.5;
        self.car.boosting = false;
        events.push(Event::Crash);
        self.break_down(events);
        let way = if self.car.velocity_s() < 0.0 { -1.0 } else { 1.0 };
        if let Some(chase) = &mut self.chase {
            chase.way = way;
        }
        if self.cut.is_some_and(|run| !run.practice) {
            self.phase = Phase::Done;
        }
    }

    /// Back on the road, facing the ball, in a clear lane that goes that way.
    fn respawn(&mut self) {
        // They may choose their help again, as it may be rolling already.
        self.riding = None;
        if let Some(flight) = &mut self.quarry {
            // The one that ended in a wreck pays nothing.
            flight.ticks = 0;
        }
        if let Some(round) = &self.putt {
            let (x, s) = round.row.car(round.hole, self.me.into());
            self.car = Car { x, s, damage: self.car.damage, ailing: self.car.ailing, ..Car::new(self.car.kind) };
            self.invulnerable = 2.0;
            return;
        }
        if self.is_meet() {
            // Right where it is, on its wheels again.
            self.car = Car { x: self.car.x, s: self.car.s, yaw: self.car.yaw, damage: self.car.damage, ailing: self.car.ailing, ..Car::new(self.car.kind) };
            self.invulnerable = 1.0;
            return;
        }
        let back = match &self.chase {
            Some(chase) => chase.way < 0.0,
            // Without an engine there is only one way.
            None => self.mode == Mode::Golf && !self.is_downhill() && self.ball.pos.s < self.car.s - 10.0,
        };
        let lanes = if back { 0..LANES / 2 } else { LANES / 2..LANES };
        // The middle may belong to the films or to an airport.
        let lanes = lanes.filter(|&i| !self.road.keeps_middle() || lane_x(i).abs() > studio::FILM_LANE);
        let lane = lanes
            .max_by(|&a, &b| self.room_ahead(a, back).order(&self.room_ahead(b, back)))
            .unwrap_or(0);
        let speed = if self.chase.is_some() { chase::AFTER_CRASH } else { RESPAWN_SPEED };
        let speed = if self.disabled() { 0.0 } else if self.is_downhill() { downhill::AGAIN } else { speed };
        if self.traffic.hole && (self.car.s - COURSE_LENGTH).abs() < 45.0 {
            // With room to go round the hole this time.
            self.car.s = COURSE_LENGTH + if back { 45.0 } else { -45.0 };
        }
        self.car = Car {
            x: lane_x(lane),
            s: self.car.s,
            yaw: if back { std::f32::consts::PI } else { 0.0 },
            speed,
            // Nobody can repair it on a motorway, so practice goes on in a new one.
            damage: if self.is_cut_up() { Damage::default() } else { self.car.damage },
            ailing: self.car.ailing,
            ..Car::new(self.car.kind)
        };
        self.car.fall.y = self.road.floor(self.car.x, self.car.s);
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
        self.ball = Ball { moon: self.ball.moon, ..Ball::resting_at(self.car.x, s) };
        self.phase = Phase::Playing;
        self.crashed = 0.0;
    }

    fn strike(&mut self, lob: bool, events: &mut Vec<Event>) {
        if self.putt.is_some_and(|round| round.done || round.is_lost()) {
            return;
        }
        let Some((after, meeting)) = hit(&self.car, &self.ball, self.road, lob) else { return };
        let before = std::mem::replace(&mut self.ball, after);
        // On felt it says how fast the car came. A ball that rolls against one that stands costs nothing.
        let on_felt = self.putt.is_some();
        if self.stroke_cooldown <= 0.0 && !(on_felt && meeting <= 0.0) {
            self.strokes += 1;
            self.count_putt(before);
            self.stroke_cooldown = if on_felt { putt::STROKE_EVERY } else { STROKE_EVERY };
        }
        if meeting > if on_felt { 0.0 } else { 2.5 } && self.hit_cooldown <= 0.0 {
            self.hit_cooldown = 0.15;
            events.push(Event::Hit(meeting));
        }
    }

    fn move_ball(&mut self, events: &mut Vec<Event>) {
        let mut ball = self.ball;
        let (event, force) = self.roll(&mut ball, &self.near, 0);
        if self.putt.is_some_and(|round| round.sunk) {
            self.ball = ball;
            return;
        }
        if event == BallEvent::Holed && self.role == Role::Guided && self.life != Life::Alive {
            // It lies ready to drop until its owner is back to finish.
            return;
        }
        self.ball = ball;
        if force > 1.5 {
            events.push(Event::BallTraffic(force));
        }
        if self.putt.is_some() {
            self.putted(event, events);
        }
        match event {
            BallEvent::Holed if self.putt.is_some() => {}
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

    /// Puts whatever traffic is left on the move, instead of waiting at the start.
    fn let_go(w: &mut World) {
        w.loose.clear();
        w.slots = vec![0; w.traffic.vehicles.len()];
    }

    /// An empty road with the car at `speed` in the middle.
    fn open_road(kind: CarKind, speed: f32) -> World {
        let mut w = World::with_mode(1, 500.0, Mode::Race).with_car(kind);
        w.phase = Phase::Playing;
        w.traffic.vehicles = Arc::default();
        let_go(&mut w);
        w.ahead.clear();
        (w.car.x, w.car.s, w.car.speed) = (0.0, 0.0, speed);
        w
    }

    /// The server takes cars for cheats that go much faster than their top speed, so
    /// going downhill must not do that to anybody.
    #[test]
    fn nobody_is_too_fast_for_the_server_downhill() {
        for kind in CarKind::GARAGE {
            let mut w = open_road(kind, 60.0).with_road(Road::MidnightSpiral);
            w.car.s = 690.0;
            while w.car.s < COURSE_LENGTH {
                // On rails, and with boost that never ends.
                w.boost = 1.0;
                (w.car.x, w.car.yaw, w.car.drift, w.car.spin) = (0.0, 0.0, 0.0, 0.0);
                w.step(Input { throttle: 1.0, boost: true, ..Input::default() }, &mut Vec::new());
                // `SPARE_SPEED` in the server is 4 m/s.
                let over = w.car.speed - kind.spec().boost_top_speed;
                assert!(over < 3.95, "{kind:?} goes {over} m/s over");
            }
        }
    }

}
