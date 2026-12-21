//! Game rules for one straight golf course. No rendering, no clocks, no
//! randomness beyond the course seed, so a bot can play it in tests.
//!
//! Coordinates: `x` is across the road (right is positive), `y` is up and `s`
//! is distance along the road, all in meters. Speeds are in m/s.

pub mod bot;
mod garage;

pub use garage::{CarKind, CarSpec};

/// Fixed steps per second.
pub const TICK_RATE: u32 = 240;
pub const DT: f32 = 1.0 / TICK_RATE as f32;
/// Steps of countdown before play starts.
pub const COUNTDOWN_TICKS: u32 = 3 * TICK_RATE;

pub const LANES: usize = 4;
pub const LANE_WIDTH: f32 = 3.7;
/// Barriers stand this far from the middle of the road.
pub const HALF_ROAD: f32 = 9.0;

pub const COURSE_LENGTH: f32 = 3000.0;
pub const PAR: u32 = 5;
pub const PAR_TIME: f32 = 65.0;
pub const STROKE_SECONDS: f32 = 5.0;

/// Style points that take one stroke off, and how many can come off a course.
pub const STYLE_PER_STROKE: f32 = 2500.0;
pub const MAX_STYLE_STROKES: u32 = 3;
/// A combo ends after this long without another near miss.
pub const COMBO_SECONDS: f32 = 3.5;

/// Overlapping this far lengthwise means contact came from the side.
const SIDE_CONTACT_DEPTH: f32 = 1.0;
pub const CRASH_SECONDS: f32 = 0.9;
/// Passing closer than this counts as a near miss.
const NEAR_MISS_GAP: f32 = 1.3;
const RESPAWN_SPEED: f32 = 48.0;

pub const BALL_RADIUS: f32 = 0.8;
const GRAVITY: f32 = 14.0;
const ROLL_SLOWDOWN: f32 = 7.0;
const AIR_SLOWDOWN: f32 = 2.0;

pub const HOLE_HALF_SIZE: f32 = 3.5;
/// The ball skips over the hole above this speed.
pub const HOLE_MAX_SPEED: f32 = 34.0;
pub const FUNNEL_LENGTH: f32 = 70.0;
pub const BACKSTOP: f32 = COURSE_LENGTH + 30.0;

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
}

impl Kind {
    /// Half width, full height, half length.
    pub fn size(self) -> (f32, f32, f32) {
        match self {
            Kind::Car => (0.9, 1.45, 2.2),
            Kind::Van => (1.0, 2.3, 2.7),
            Kind::Truck => (1.25, 3.8, 7.5),
        }
    }

    /// Tonnes.
    pub fn mass(self) -> f32 {
        match self {
            Kind::Car => 1.4,
            Kind::Van => 2.4,
            Kind::Truck => 14.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    pub kind: Kind,
    pub x: f32,
    pub speed: f32,
    pub color: u32,
    /// Position at time zero, in `UNITS`.
    start: i64,
}

/// Traffic positions are whole numbers of 1/61440 m, and time is rounded to
/// 1/61440 s, so they are exact, never drift and match on every platform.
const UNITS: i64 = TICK_RATE as i64 * 256;

/// Traffic is a pure function of seed and time, which is what lets every
/// player see the same road without sending vehicles over the network.
#[derive(Clone, Debug)]
pub struct Traffic {
    pub vehicles: Vec<Vehicle>,
}

const LOOP_START: f32 = -900.0;
const LOOP_LENGTH: f32 = COURSE_LENGTH + 2400.0;
const LANE_SPEEDS: [f32; LANES] = [33.0, 29.0, 26.0, 23.0];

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
                let truck_chance = if lane >= 2 { 0.3 } else { 0.06 };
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
        Self { vehicles }
    }

    pub fn position(&self, index: usize, time: f32) -> f32 {
        let v = &self.vehicles[index];
        let time = (time as f64 * UNITS as f64).round();
        let moved = v.start + (v.speed as f64 * time).round() as i64;
        let along = moved.rem_euclid(LOOP_LENGTH as i64 * UNITS);
        LOOP_START + (along as f64 / UNITS as f64) as f32
    }
}

/// A vehicle sent flying. Its path depends only on these numbers, so sending one
/// to other players is enough for everybody to see the same thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knock {
    /// Index into the traffic list.
    pub vehicle: u32,
    /// World time of the hit.
    pub time: f32,
    pub push: Vec3,
}

impl Knock {
    /// How long the vehicle stays in view.
    pub const SECONDS: f32 = 2.5;

    /// Movement since the hit and the angle it has turned through, or `None` once gone.
    pub fn offset(&self, now: f32) -> Option<(Vec3, f32)> {
        let t = (now - self.time).max(0.0);
        (t < Self::SECONDS).then(|| {
            let airborne = t.min(2.0 * self.push.y / GRAVITY);
            let y = self.push.y * airborne - 0.5 * GRAVITY * airborne * airborne;
            let turn = -self.push.x * 0.45 * (airborne + (t - airborne) * 0.3);
            (Vec3 { x: self.push.x * t, y: y.max(0.0), s: self.push.s * t }, turn)
        })
    }
}

// ------------------------------------------------------------------- Ball

#[derive(Clone, Copy, Debug, Default)]
pub struct Ball {
    pub pos: Vec3,
    pub vel: Vec3,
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
        Self { pos: Vec3 { x, y: BALL_RADIUS, s }, vel: Vec3::default() }
    }

    pub fn on_ground(&self) -> bool {
        self.pos.y <= BALL_RADIUS + 0.02
    }

    fn step(&mut self, dt: f32) -> BallEvent {
        let mut event = BallEvent::None;
        let grounded = self.on_ground() && self.vel.y.abs() < 0.5;
        let slowdown = if grounded { ROLL_SLOWDOWN } else { AIR_SLOWDOWN } * dt;
        self.vel.s -= self.vel.s.clamp(-slowdown, slowdown);
        if grounded {
            self.vel.x *= (-0.9 * dt).exp();
            let to_hole = COURSE_LENGTH - self.pos.s;
            if (-10.0..FUNNEL_LENGTH).contains(&to_hole) {
                self.vel.x += (-self.pos.x * 3.0 - self.vel.x * 2.0) * dt;
            }
        } else {
            self.vel.y -= GRAVITY * dt;
        }
        self.pos.x += self.vel.x * dt;
        self.pos.y += self.vel.y * dt;
        self.pos.s += self.vel.s * dt;

        if self.pos.y < BALL_RADIUS {
            self.pos.y = BALL_RADIUS;
            self.vel.y = if self.vel.y < -3.0 { -self.vel.y * 0.45 } else { 0.0 };
        }
        let edge = HALF_ROAD - BALL_RADIUS;
        if self.pos.x.abs() > edge {
            self.pos.x = self.pos.x.clamp(-edge, edge);
            if self.vel.x * self.pos.x > 0.0 {
                self.vel.x *= -0.5;
                event = BallEvent::Barrier;
            }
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
            let j = -1.55 * along;
            self.vel.x += n.x * j;
            self.vel.y += n.y * j;
            self.vel.s += n.s * j;
        }
        -along.min(0.0)
    }
}

/// The ball's velocity after a hit. Depends only on the car, so the same
/// approach always gives the same shot.
pub fn shot(car: &Car, ball_x: f32, lob: bool) -> Vec3 {
    let spec = car.kind.spec();
    let reach = spec.half_width + BALL_RADIUS;
    let offset = ((ball_x - car.x) / reach).clamp(-1.0, 1.0);
    let (power, loft) = if lob { (0.95, 0.52) } else { (1.5, 0.13) };
    let speed = car.speed * power * spec.power;
    Vec3 {
        x: offset * 9.0 * (car.speed / 72.0).min(1.0) + car.velocity_x() * 0.6,
        y: speed * f32::sin(loft),
        s: speed * f32::cos(loft),
    }
}

/// Where a shot would go with no traffic in the way. Ends when it stops.
pub fn predict(from: Vec3, vel: Vec3, seconds: f32) -> (Vec<Vec3>, BallEvent) {
    let mut ball = Ball { pos: from, vel };
    let mut path = vec![from];
    let dt = 1.0 / 60.0;
    for i in 0..(seconds / dt) as usize {
        let event = ball.step(dt);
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

// -------------------------------------------------------------------- Car

#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub kind: CarKind,
    pub x: f32,
    pub s: f32,
    pub speed: f32,
    /// Heading in radians, 0 is straight down the road, positive is right.
    pub yaw: f32,
    /// Sideways slip, m/s.
    pub slip: f32,
    /// 0..1, how much of the tires' cornering grip is in use.
    pub grip_used: f32,
    pub boosting: bool,
}

impl Car {
    pub fn velocity_x(&self) -> f32 {
        self.speed * self.yaw.sin() + self.slip
    }

    /// Returns true when scraping along a barrier.
    fn step(&mut self, input: Input, boosting: bool, dt: f32) -> bool {
        self.boosting = boosting;
        let spec = self.kind.spec();
        let top = if boosting { spec.boost_top_speed } else { spec.top_speed };
        let push = spec.push + if boosting { 9.0 } else { 0.0 };
        let mut accel = input.throttle.clamp(0.0, 1.0) * push * (1.0 - self.speed / top).max(0.0);
        if self.speed > top {
            accel -= 6.0;
        }
        accel -= input.brake.clamp(0.0, 1.0) * 24.0 + 0.4 + self.speed * 0.01;
        self.speed = (self.speed + accel * dt).max(0.0);

        // Turning is limited by geometry when slow and by grip when fast.
        let steer = input.steer.clamp(-1.0, 1.0);
        let limit = (self.speed * 0.13).min(spec.grip / self.speed.max(1.0));
        let turn = steer * limit;
        self.yaw = (self.yaw + turn * dt).clamp(-0.6, 0.6);
        self.grip_used = (turn * self.speed / spec.grip).abs().min(1.0);
        self.slip += (-turn * self.speed * 0.12 - self.slip) * (6.0 * dt).min(1.0);

        self.x += self.velocity_x() * dt;
        self.s += self.speed * self.yaw.cos() * dt;
        let edge = HALF_ROAD - spec.half_width;
        if self.x.abs() > edge {
            self.x = self.x.clamp(-edge, edge);
            if self.yaw * self.x > 0.0 {
                self.speed *= 1.0 - (self.yaw.abs() * 0.5).min(0.3);
                self.yaw *= -0.15;
            }
            self.speed *= 1.0 - 0.25 * dt;
            return true;
        }
        false
    }
}

// ------------------------------------------------------------------ World

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Ball struck, with the car's speed.
    Hit(f32),
    /// The ball was passed and dropped back in, for a stroke.
    Passed,
    BallTraffic(f32),
    BallBarrier,
    TooFast,
    Holed,
    /// Crossed the line in a race.
    Finished,
    Crash,
    /// Survivable contact with traffic, with its strength in m/s.
    Bump(f32),
    /// Knocked a vehicle out of the way, with the closing speed in m/s.
    Rammed(f32),
    Scrape,
    /// Near miss: how close (m) and the style points earned.
    NearMiss(f32, f32),
    /// Style took a stroke off.
    StyleStroke,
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

pub struct World {
    pub mode: Mode,
    pub traffic: Traffic,
    /// Steps taken so far. In multiplayer this follows the server's clock.
    pub tick: u32,
    /// `tick` in seconds. Worked out from it rather than added up, so it can't drift.
    pub time: f32,
    /// Steps since the start of play, and the same in seconds.
    pub played: u32,
    pub clock: f32,
    pub phase: Phase,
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
    hit_cooldown: f32,
    skip_cooldown: f32,
    passed_for: f32,
    /// Vehicles knocked off the road, by anyone. They are out of play from then on.
    pub knocks: Vec<Knock>,
    /// Which vehicles were ahead of the car last step.
    ahead: Vec<bool>,
}

impl World {
    /// A round of golf.
    pub fn new(seed: u64, spacing: f32) -> Self {
        Self::with_mode(seed, spacing, Mode::Golf)
    }

    pub fn with_mode(seed: u64, spacing: f32, mode: Mode) -> Self {
        let traffic = Traffic::new(seed, spacing);
        let mut world = Self {
            mode,
            knocks: Vec::new(),
            ahead: vec![false; traffic.vehicles.len()],
            traffic,
            tick: 0,
            time: 0.0,
            played: 0,
            clock: 0.0,
            phase: Phase::Ready(COUNTDOWN_TICKS as f32 * DT),
            car: Car {
                kind: CarKind::default(),
                x: 0.0,
                s: -180.0,
                speed: 0.0,
                yaw: 0.0,
                slip: 0.0,
                grip_used: 0.0,
                boosting: false,
            },
            ball: Ball::resting_at(0.0, 0.0),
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
            hit_cooldown: 0.0,
            skip_cooldown: 0.0,
            passed_for: 0.0,
        };
        world.refresh_ahead();
        world
    }

    /// Picks the car, before play starts.
    pub fn with_car(mut self, kind: CarKind) -> Self {
        self.car.kind = kind;
        self
    }

    pub fn is_knocked(&self, vehicle: usize) -> bool {
        self.knocks.iter().any(|k| k.vehicle as usize == vehicle)
    }

    /// Takes a vehicle out of traffic. Only the first knock counts.
    pub fn knock(&mut self, knock: Knock) {
        let known = (knock.vehicle as usize) < self.traffic.vehicles.len();
        if known && !self.is_knocked(knock.vehicle as usize) {
            self.knocks.push(knock);
        }
    }

    /// Where to draw a vehicle, and its turn in radians. `None` if it is gone.
    pub fn vehicle_pose(&self, vehicle: usize) -> Option<(Vec3, f32)> {
        let x = self.traffic.vehicles[vehicle].x;
        let Some(k) = self.knocks.iter().find(|k| k.vehicle as usize == vehicle) else {
            return Some((Vec3 { x, y: 0.0, s: self.traffic.position(vehicle, self.time) }, 0.0));
        };
        let from = self.traffic.position(vehicle, k.time);
        k.offset(self.time).map(|(d, turn)| (Vec3 { x: x + d.x, y: d.y, s: from + d.s }, turn))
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
        let fast = (closing / 40.0).min(1.8);
        let streak = 1.0 + 0.25 * (self.combo - 1).min(8) as f32;
        let points = 100.0 * (0.5 + close) * fast * streak;
        let before = self.style_strokes();
        self.style += points;
        self.boost = (self.boost + (0.06 + 0.08 * close) * fast).min(1.0);
        events.push(Event::NearMiss(gap, points));
        if self.style_strokes() > before {
            events.push(Event::StyleStroke);
        }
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

    pub fn step(&mut self, input: Input, events: &mut Vec<Event>) {
        self.tick += 1;
        self.time = self.tick as f32 / TICK_RATE as f32;
        match self.phase {
            Phase::Ready(_) if self.tick < COUNTDOWN_TICKS => {
                self.phase = Phase::Ready((COUNTDOWN_TICKS - self.tick) as f32 * DT);
                self.refresh_ahead();
                return;
            }
            Phase::Ready(_) => self.phase = Phase::Playing,
            Phase::Playing => {}
            Phase::Done => return,
        }
        self.played += 1;
        self.clock = self.played as f32 / TICK_RATE as f32;
        for t in [
            &mut self.hit_cooldown,
            &mut self.skip_cooldown,
            &mut self.invulnerable,
            &mut self.combo_left,
            &mut self.touched,
        ] {
            *t = (*t - DT).max(0.0);
        }
        if self.combo_left <= 0.0 {
            self.combo = 0;
        }

        if self.crashed > 0.0 {
            self.crashed -= DT;
            if self.crashed <= 0.0 {
                self.respawn();
            }
        } else {
            let boosting = input.boost && self.boost > 0.0 && input.throttle > 0.1;
            if boosting {
                self.boost = (self.boost - 0.22 * DT).max(0.0);
            }
            if self.car.step(input, boosting, DT) {
                events.push(Event::Scrape);
            }
            self.car_against_traffic(events);
        }
        if self.mode == Mode::Race {
            if self.car.s >= COURSE_LENGTH {
                self.phase = Phase::Done;
                events.push(Event::Finished);
            }
            return;
        }
        if self.crashed <= 0.0 {
            self.strike(input.lob, events);
        }
        self.move_ball(events);
        self.check_passed(events);
    }

    fn car_against_traffic(&mut self, events: &mut Vec<Event>) {
        let spec = self.car.kind.spec();
        for i in 0..self.traffic.vehicles.len() {
            let v = self.traffic.vehicles[i];
            let s = self.traffic.position(i, self.time);
            let (hw, _, hl) = v.kind.size();
            let ds = s - self.car.s;
            let was_ahead = std::mem::replace(&mut self.ahead[i], ds > 0.0);
            if ds.abs() > 60.0 {
                continue;
            }
            let dx = v.x - self.car.x;
            let gap = dx.abs() - hw - spec.half_width;
            if was_ahead && ds <= 0.0 && !self.is_knocked(i) && (0.0..NEAR_MISS_GAP).contains(&gap) {
                let closing = self.car.speed - v.speed;
                if closing > 10.0 && self.touched <= 0.0 && self.invulnerable <= 0.0 {
                    self.near_miss(gap, closing, events);
                }
            }
            let depth = hl + spec.half_length - ds.abs();
            if self.invulnerable > 0.0 || gap >= 0.0 || depth <= 0.0 || self.is_knocked(i) {
                continue;
            }
            self.end_combo();
            self.touched = 0.6;
            let away = if dx == 0.0 { 1.0 } else { -dx.signum() };
            let closing = self.car.speed - v.speed;
            let sideways = -away * self.car.velocity_x();
            let from_ahead = ds > 0.0 && closing > 4.0;
            if spec.can_ram(v.kind) && (from_ahead || sideways > 3.0) {
                // Heavy enough to win: they fly off to the nearer side.
                let side = if dx.abs() > 0.5 { -away } else { v.x.signum() };
                let share = v.kind.mass() / (v.kind.mass() + spec.mass);
                let hit = closing.max(0.0);
                self.car.speed -= hit * share;
                self.knock(Knock {
                    vehicle: i as u32,
                    time: self.time,
                    push: Vec3 {
                        x: side * (9.0 + hit * 0.12),
                        y: 3.0 + hit * 0.09,
                        s: self.car.speed + hit * 0.15,
                    },
                });
                events.push(Event::Rammed(hit));
                continue;
            }
            if depth > SIDE_CONTACT_DEPTH {
                // Already alongside: rub against it and slide clear.
                self.car.x += away * (-gap).min(12.0 * DT);
                self.car.speed *= 1.0 - 0.3 * DT;
                if self.car.yaw * away < 0.0 {
                    self.car.yaw *= 1.0 - 20.0 * DT;
                }
                events.push(Event::Scrape);
            } else if ds < 0.0 {
                // Hit from behind: a shove forward.
                self.car.speed = self.car.speed.max(v.speed + 2.0);
                self.car.s += depth;
                events.push(Event::Bump(-closing));
            } else if closing < spec.crash_speed {
                // Nudged someone's bumper.
                self.car.speed = (v.speed - 2.0).max(0.0);
                self.car.s -= depth;
                events.push(Event::Bump(closing));
            } else if -gap < spec.crash_overlap {
                // Clipped a corner: glance off and keep going.
                self.car.speed *= 1.0 - 0.22 * (-gap / spec.crash_overlap);
                self.car.slip = away * (3.0 - gap * 6.0);
                self.car.yaw = away * 0.02;
                self.invulnerable = 0.4;
                events.push(Event::Bump(closing * 0.5));
            } else {
                self.crashed = CRASH_SECONDS;
                self.crashes += 1;
                self.boost *= 0.5;
                self.car.speed = 0.0;
                self.car.boosting = false;
                events.push(Event::Crash);
                return;
            }
        }
    }

    fn respawn(&mut self) {
        // Pick the lane with the most room ahead.
        let lane = (0..LANES)
            .max_by(|&a, &b| self.room_ahead(a).total_cmp(&self.room_ahead(b)))
            .unwrap_or(0);
        self.car = Car { x: lane_x(lane), yaw: 0.0, slip: 0.0, speed: RESPAWN_SPEED, ..self.car };
        self.invulnerable = 2.0;
        self.refresh_ahead();
    }

    fn room_ahead(&self, lane: usize) -> f32 {
        let mut room = f32::MAX;
        for (i, v) in self.traffic.vehicles.iter().enumerate() {
            let ds = self.traffic.position(i, self.time) - self.car.s;
            if (v.x - lane_x(lane)).abs() < 0.1 && ds > -12.0 && !self.is_knocked(i) {
                room = room.min(ds);
            }
        }
        room
    }

    fn strike(&mut self, lob: bool, events: &mut Vec<Event>) {
        let spec = self.car.kind.spec();
        let ds = self.ball.pos.s - self.car.s;
        let touching = (self.ball.pos.x - self.car.x).abs() < spec.half_width + BALL_RADIUS
            && (-1.0..spec.half_length + BALL_RADIUS).contains(&ds)
            && self.ball.pos.y - BALL_RADIUS < 1.6;
        if !touching || self.hit_cooldown > 0.0 || self.car.speed <= self.ball.vel.s + 0.5 {
            return;
        }
        self.ball.vel = shot(&self.car, self.ball.pos.x, lob);
        self.ball.pos.s = self.car.s + spec.half_length + BALL_RADIUS;
        self.hit_cooldown = 0.6;
        self.strokes += 1;
        events.push(Event::Hit(self.car.speed));
    }

    fn move_ball(&mut self, events: &mut Vec<Event>) {
        for i in 0..self.traffic.vehicles.len() {
            let v = self.traffic.vehicles[i];
            let s = self.traffic.position(i, self.time);
            if (s - self.ball.pos.s).abs() < 10.0 && !self.is_knocked(i) {
                let force = self.ball.collide(v.x, s, v.speed, v.kind);
                if force > 1.5 {
                    events.push(Event::BallTraffic(force));
                }
            }
        }
        match self.ball.step(DT) {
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

    /// Nobody turns round in traffic: passing the ball costs a stroke and
    /// drops it in ahead.
    fn check_passed(&mut self, events: &mut Vec<Event>) {
        if self.phase == Phase::Done || self.car.s <= self.ball.pos.s + 6.0 {
            self.passed_for = 0.0;
            return;
        }
        self.passed_for += DT;
        if self.passed_for < 0.5 {
            return;
        }
        self.passed_for = 0.0;
        self.strokes += 1;
        let drop = self.car.s + 160.0;
        if drop < COURSE_LENGTH - 60.0 {
            self.ball = Ball::resting_at(0.0, drop);
        } else {
            // No room left: take the car back for another approach.
            self.ball = Ball::resting_at(0.0, COURSE_LENGTH - 60.0);
            self.car.s = COURSE_LENGTH - 260.0;
            self.respawn();
        }
        events.push(Event::Passed);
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
        assert_eq!(hash, 0xbf0a_a2e0_1b15_15c5, "{hash:#x}");
    }

    #[test]
    fn time_does_not_drift_over_a_long_match() {
        let mut w = World::with_mode(3, 130.0, Mode::Race);
        w.traffic.vehicles.truncate(1);
        w.ahead.truncate(1);
        let start = w.traffic.vehicles[0].start as f64 / UNITS as f64;
        for _ in 0..TICK_RATE * 600 {
            w.step(Input::default(), &mut Vec::new());
        }
        assert_eq!((w.time, w.clock), (600.0, 600.0 - 3.0 + DT));
        let exact = LOOP_START as f64 + (start + 33.0 * 600.0).rem_euclid(LOOP_LENGTH as f64);
        assert!((w.traffic.position(0, w.time) as f64 - exact).abs() < 0.001);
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

    #[test]
    fn same_hit_gives_same_shot_and_power_grows_with_speed() {
        let car = |speed| Car { kind: CarKind::Coupe,
            x: 0.0, s: 0.0, speed, yaw: 0.0, slip: 0.0, grip_used: 0.0, boosting: false,
        };
        let rest = |speed| {
            let (path, _) =
                predict(Ball::resting_at(0.0, 0.0).pos, shot(&car(speed), 0.3, false), 30.0);
            path.last().unwrap().s
        };
        assert_eq!(rest(60.0), rest(60.0));
        let distances: Vec<f32> = (1..9).map(|i| rest(i as f32 * 10.0)).collect();
        assert!(distances.windows(2).all(|w| w[1] > w[0]), "{distances:?}");
        assert!((500.0..1100.0).contains(&rest(72.0)), "full drive {}", rest(72.0));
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
        w.ahead.truncate(1);
        w.traffic.vehicles[0].kind = Kind::Car;
        w.traffic.vehicles[0].x = 0.0;
        w.traffic.vehicles[0].speed = 25.0;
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
        assert!(!crashed(&e) && w.car.speed > 50.0, "corner clip keeps most speed");
        let (w, e) = contact(70.0, -1.2, 6.0);
        assert!(!crashed(&e) && w.car.x < -1.2, "clip slides away from the vehicle");
        let (w, e) = contact(40.0, 0.0, 6.0);
        assert!(!crashed(&e) && w.car.speed > 20.0, "gentle rear-end");
        let (w, e) = contact(60.0, 1.6, 1.0);
        assert!(!crashed(&e) && w.car.speed > 55.0, "side contact");
        let (w, e) = contact(5.0, 0.0, -6.0);
        assert!(!crashed(&e) && w.car.speed > 20.0, "hit from behind");
    }

    #[test]
    fn heavy_cars_knock_lighter_traffic_away() {
        let ram = |car: CarKind, kind: Kind| {
            let mut w = World::new(1, 500.0).with_car(car);
            w.phase = Phase::Playing;
            w.invulnerable = 0.0;
            w.traffic.vehicles.truncate(1);
            w.ahead.truncate(1);
            w.traffic.vehicles[0].kind = kind;
            w.car.x = w.traffic.vehicles[0].x;
            w.car.s = w.traffic.position(0, 0.0) - 20.0;
            w.car.speed = 70.0;
            w.ball = Ball::resting_at(0.0, 2000.0);
            let mut events = Vec::new();
            for _ in 0..240 {
                w.step(Input { throttle: 1.0, ..Input::default() }, &mut events);
            }
            (w, events)
        };
        for (car, kind) in
            [(CarKind::Bus, Kind::Car), (CarKind::Bus, Kind::Van), (CarKind::Pickup, Kind::Car)]
        {
            let (mut w, e) = ram(car, kind);
            assert!(!e.contains(&Event::Crash), "{car:?} crashed into a {kind:?}");
            assert_eq!(e.iter().filter(|e| matches!(e, Event::Rammed(_))).count(), 1);
            assert!(w.car.speed > 50.0, "{car:?} slowed to {}", w.car.speed);
            // Another player's copy of the world shows the same thing.
            let mut other = World::new(1, 500.0);
            other.time = w.time;
            other.knock(w.knocks[0]);
            assert_eq!(other.vehicle_pose(0), w.vehicle_pose(0));
            let (at, _) = w.vehicle_pose(0).unwrap();
            assert!((at.x - w.car.x).abs() > 3.0, "still in the way at {at:?}");
            w.time += Knock::SECONDS;
            assert_eq!(w.vehicle_pose(0), None);
        }
        for (car, kind) in [(CarKind::Bus, Kind::Truck), (CarKind::Coupe, Kind::Car)] {
            let (w, e) = ram(car, kind);
            assert!(e.contains(&Event::Crash) && w.knocks.is_empty(), "{car:?} into a {kind:?}");
        }
    }

    #[test]
    fn passing_the_ball_costs_one_stroke_and_puts_it_ahead() {
        let mut w = World::new(1, 100_000.0);
        w.phase = Phase::Playing;
        w.traffic.vehicles.clear();
        w.ahead.clear();
        w.car.s = 50.0;
        w.car.speed = 40.0;
        let mut events = Vec::new();
        for _ in 0..200 {
            w.step(Input::default(), &mut events);
        }
        assert_eq!(events.iter().filter(|e| **e == Event::Passed).count(), 1);
        assert_eq!(w.strokes, 1);
        assert!(w.ball.pos.s > w.car.s);
    }
}
