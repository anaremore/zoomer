//! Putt Palace: nine small closed holes of mini golf, for real cars.
//!
//! The course has no bends, so it is a flat plane: `x` across, `s` along and `y` up, all in
//! meters, the same numbers as everywhere else in the game. The holes lie one behind the other
//! along `s`, each between its own `from` and `to`, with a lawn in between that nobody gets to.
//! Everybody plays the same hole at the same time, each with a ball of their own.
//!
//! **Whoever draws a hole or drives on it** needs only what is in `Hole`:
//!
//! - `walls`: straight pieces, `WALL_HALF` thick to each side of the line and round at the ends.
//!   They stand on the floor and reach `height` above it. The first `outline` of them close the
//!   hole all round, in order, so they are also the edge of the felt. No ball flies over those. The rest stand inside it.
//! - `floor(x, s)`: how high the felt is there, and `slope(x, s)` how steep. Level is 0. `rises` are the
//!   pieces it is made of, which are added up. It may jump at the edge of a piece: that is a cliff.
//! - `cliffs`: the edge of a raised tier, seen from below: a wall up to `height` above level, and nothing for whoever is
//!   on top.
//! - `pits`: areas `PIT_DEPTH` below everything. `floor` knows about them. A ball that ends up in one goes
//!   back to where it was hit from, and a car to its place behind the tee.
//! - `roofs`: slabs overhead, as over a tunnel.
//! - `movers`: boxes that move. `Mover::pose(ticks)` says where one is, `ticks` steps after the hole
//!   began (`Round::ticks`), and that is all there is to know: nothing ever stops or shifts them.
//! - `water`: in the bowl of hole 8. `Hole::tide(ticks)` says how high it stands and which way it runs, as `Mover::pose` does for
//!   movers. It drags balls along a little, see `TIDE`.
//! - `tee`, `cup`: the middle of each. The cup is a round hole of `CUP_RADIUS` and `CUP_DEPTH`, whose edge is at the height
//!   of the floor. `floor` knows nothing of it. Ball and cars really fall in. `places` is where the four cars start, facing along the road.
//! - `route`: points a car can drive through from the tee to the cup, for the long way round. The straight
//!   line between two of them is clear of walls and pits, but not of movers.
//!
//! **In the cup.** The ball counts as in (`Event::Sunk`) as soon as its middle is below the rim, for from there it never gets
//! out again. It rattles on until it lies still. Cars that fit, by `Hole::takes`, fall in when their middle is over it, sit there
//! for two seconds and are put beside it. While one does, no ball goes in. The same car is spared for some seconds then.
//! `Hole::lie` says how a car leans there, on a slope and in a pit, for whoever draws it.
//!
//! How cars drive here, and hit the ball, is in `felt.rs`. `Hole::aim` says where to play to.
//!
//! **Out of the car.** Players can get out, walk and repair here as anywhere else. Nobody on foot ever moves a ball, and
//! nobody dies. In a match, whoever is done with a hole is on foot until the next one, `ASIDE` steps after the ball dropped:
//! `Round::watching` says so for the player, and `Guest::watching` for the others, which the online part sets with
//! `World::guest_done`. While that is so their car is nowhere, they get into none, and cars and balls pass through them, so
//! nothing should treat them as an obstacle. With `NextHole` everybody sits in their own car again.
//!
//! **Balls of others.** `World::set_hits(id, on)` says whether our car and our ball touch that player's ball: for the option of
//! a lobby, and for a connection that is too slow. On by default, on every course. Only here do balls hit each other too. The
//! player whose ball was faster settles that for both, or at about the same speed the one with the lower `Round::id`, which
//! the online part has to set once. It is reported like a hit with the car, by way of `World::struck`. None of it is a stroke
//! for anybody, a ball knocked into the cup counts for its owner, and nobody touches a ball on its tee.
//!
//! `World::putt` has the round: which hole is on, since when, and the card.

use std::sync::{Arc, OnceLock};

use crate::{exact::Exact, *};

pub const HOLES: usize = 9;
/// More strokes than this don't count, and nobody gets to make them.
pub const MOST_STROKES: u32 = 10;
/// In a match, whoever is done is out of the car this long after the ball dropped, or right away after giving up.
pub const ASIDE: u32 = TICK_RATE;
/// Seconds for which touching the ball again is still the same stroke.
pub(crate) const STROKE_EVERY: f32 = 0.4;
/// Alone, the next hole starts this long after the ball dropped: half of it to see that, and half for the card.
const PAUSE: u32 = 5 * TICK_RATE;

/// So much longer is the pause after a hole, counted from 0, alone and in a match. Behind the seventh cup a slot machine
/// shows what a putt has brought, and that takes a while.
pub fn encore(hole: usize) -> u32 {
    if hole == 6 { 4 * TICK_RATE } else { 0 }
}

/// Steps from the ball dropping to the next hole, alone.
pub(crate) fn pause(hole: usize) -> u32 {
    PAUSE + encore(hole)
}

/// Wide enough for a golf cart to fall in, see `felt.rs`.
pub const CUP_RADIUS: f32 = 2.0;
pub const CUP_DEPTH: f32 = 2.0;
/// What a ball keeps of its speed straight into the rim or the wall of the cup.
const BACK_CUP: f32 = 0.4;
/// A ball in a pit is put back this long after it fell in.
const LOST_FOR: u32 = 5 * TICK_RATE / 4;
/// Half the thickness of a wall.
pub const WALL_HALF: f32 = 0.3;
/// As high as walls are that have nothing else to be.
pub const WALL: f32 = 1.1;
pub const PIT_DEPTH: f32 = 3.0;

/// Lawn between one hole and the next.
const BETWEEN: f32 = 40.0;
/// How fast the felt slows a rolling ball, m/s^2. A ball rolls down by itself where the floor
/// is steeper than `FELT / GRAVITY`, about 18 %.
const FELT: f32 = 2.5;
/// What a ball keeps of its speed straight into a wall, and into a mover.
const BACK: f32 = 0.8;
const BACK_MOVER: f32 = 0.6;
/// The same down onto the felt, where slow drops don't bounce at all.
const BOUNCE: f32 = 0.35;
/// The ball rolls over an edge up to this high, and bounces off a higher one.
const EDGE: f32 = 0.25;
/// The felt curls up a little along walls and pits: a slow ball rolls away from them until it is this far off, so that
/// a car gets behind it. Under a roof, or on top of it, it rolls on to the nearer end.
const CURL: f32 = 4.5;
/// How fast it does that, m/s, and how quickly it gets to that.
const CREEP: f32 = 1.4;
const CURL_PULL: f32 = 2.0;

/// The tide pushes a ball that is under water this much (m/s^2), and this share of it round the middle. The felt only holds it
/// by what floating leaves of it, so it drifts while the water runs fast, and lies still in between. Going out it draws a little
/// harder: close to the cup that may be enough, but further away it doesn't pay to do nothing and wait.
const TIDE: f32 = 1.3;
const EBB: f32 = 1.45;
const SWIRL: f32 = 0.5;
const FLOATS: f32 = 0.5;
/// How much the water holds up a ball, for each m/s of its speed.
const WADE: f32 = 0.08;

/// Across and along the road.
pub type Spot = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub a: Spot,
    pub b: Spot,
    /// Above the floor it stands on.
    pub height: f32,
}

/// A rectangle: the least and the most of each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: (f32, f32),
    pub s: (f32, f32),
}

impl Area {
    pub fn has(&self, x: f32, s: f32) -> bool {
        (self.x.0..self.x.1).contains(&x) && (self.s.0..self.s.1).contains(&s)
    }
}

/// A piece of height, or of depth where it is negative.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rise {
    /// Straight between the heights of its corners: near left, near right, far left, far right, where near
    /// is the smaller `s`. That makes ramps, banks and, with four the same, a raised tier.
    Slab { area: Area, corners: [f32; 4] },
    /// `height` up to `inner` from the middle, and from there straight down to nothing at `outer`. A
    /// volcano, or with a height below zero a bowl.
    Cone { middle: Spot, inner: f32, outer: f32, height: f32 },
}

impl Rise {
    /// How high it is there, and how steep across and along.
    fn at(&self, x: f32, s: f32) -> (f32, Spot) {
        match *self {
            Rise::Slab { area, corners: [a, b, c, d] } => {
                if !area.has(x, s) {
                    return (0.0, (0.0, 0.0));
                }
                let (wide, long) = (area.x.1 - area.x.0, area.s.1 - area.s.0);
                let (u, v) = ((x - area.x.0) / wide, (s - area.s.0) / long);
                let (near, far) = (a + (b - a) * u, c + (d - c) * u);
                let across = (b - a) * (1.0 - v) + (d - c) * v;
                (near + (far - near) * v, (across / wide, (far - near) / long))
            }
            Rise::Cone { middle, inner, outer, height } => {
                let (dx, ds) = (x - middle.0, s - middle.1);
                let away = dx.long_side(ds);
                if away >= outer {
                    (0.0, (0.0, 0.0))
                } else if away <= inner {
                    (height, (0.0, 0.0))
                } else {
                    let steep = -height / (outer - inner);
                    (-steep * (outer - away), (steep * dx / away, steep * ds / away))
                }
            }
        }
    }
}

/// Something overhead, from `under` to `top` above level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roof {
    pub area: Area,
    pub under: f32,
    pub top: f32,
}

/// A box that moves for ever in the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    /// Half its size across, up and along, before it is turned.
    pub half: Vec3,
    pub motion: Motion,
    /// Steps until it is back where it was.
    pub period: u32,
    /// How far on it is when the hole begins, 0..1.
    pub phase: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// To and fro between two places for its middle, slower at the ends.
    Slide { from: Vec3, to: Vec3 },
    /// Straight up by `by` and down again. It rests at both ends for a third of the time each.
    Lift { at: Vec3, by: f32 },
    /// Upright like the blade of a windmill, seen from the tee clockwise. Its middle is `arm` from `hub`.
    Mill { hub: Vec3, arm: f32 },
    /// Flat over the ground like the hand of a clock, seen from above clockwise.
    Sweep { hub: Vec3, arm: f32 },
}

/// Water in a bowl that ebbs and flows for as long as the hole is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    pub middle: Spot,
    /// The surface at low tide and at high tide, above level.
    pub low: f32,
    pub high: f32,
    /// Steps from one low tide to the next.
    pub period: u32,
}

/// How the water stands at some moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tide {
    /// The surface above level. Whatever floor is lower is under water.
    pub level: f32,
    /// How fast it comes in, up to 1, or goes out, down to -1. A ball in it is pushed outwards or drawn in as much.
    pub flow: f32,
}

/// Where a mover is. A place in the box, across, up and along from its middle, is first rolled, then
/// turned, then moved to `at`: see `Pose::place`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Vec3,
    /// About the vertical, positive to the right, like the heading of a car.
    pub yaw: f32,
    /// About its own length, positive clockwise seen from behind.
    pub roll: f32,
}

impl Pose {
    /// Where a place in the box is on the course.
    pub fn place(&self, p: Vec3) -> Vec3 {
        let ((sr, cr), (sy, cy)) = (self.roll.sine_cosine(), self.yaw.sine_cosine());
        let (x, y) = (p.x * cr + p.y * sr, p.y * cr - p.x * sr);
        Vec3 { x: self.at.x + x * cy + p.s * sy, y: self.at.y + y, s: self.at.s + p.s * cy - x * sy }
    }

    /// The other way round.
    pub fn local(&self, p: Vec3) -> Vec3 {
        let ((sr, cr), (sy, cy)) = (self.roll.sine_cosine(), self.yaw.sine_cosine());
        let (dx, y, ds) = (p.x - self.at.x, p.y - self.at.y, p.s - self.at.s);
        let (x, s) = (dx * cy - ds * sy, dx * sy + ds * cy);
        Vec3 { x: x * cr - y * sr, y: x * sr + y * cr, s }
    }
}

impl Mover {
    /// Where it is this many steps after the hole began.
    pub fn pose(&self, ticks: u32) -> Pose {
        use std::f32::consts::TAU;
        let turn = ((ticks % self.period) as f32 / self.period as f32 + self.phase).wrapped(1.0);
        let still = |at: Vec3| Pose { at, yaw: 0.0, roll: 0.0 };
        match self.motion {
            Motion::Slide { from, to } => {
                let t = 0.5 - 0.5 * (turn * TAU).cosine();
                let between = |a: f32, b: f32| a + (b - a) * t;
                still(Vec3 { x: between(from.x, to.x), y: between(from.y, to.y), s: between(from.s, to.s) })
            }
            Motion::Lift { at, by } => {
                // Down for a third, up in a sixth, and the same again.
                let t = (((turn - 0.5).abs() - 1.0 / 6.0) * 6.0).clamp(0.0, 1.0);
                still(Vec3 { y: at.y + by * (1.0 - t * t * (3.0 - 2.0 * t)), ..at })
            }
            Motion::Mill { hub, arm } => {
                let roll = turn * TAU;
                let (sin, cos) = roll.sine_cosine();
                Pose { at: Vec3 { x: hub.x + sin * arm, y: hub.y + cos * arm, s: hub.s }, yaw: 0.0, roll }
            }
            Motion::Sweep { hub, arm } => {
                let yaw = turn * TAU;
                let (sin, cos) = yaw.sine_cosine();
                Pose { at: Vec3 { x: hub.x + sin * arm, y: hub.y, s: hub.s + cos * arm }, yaw, roll: 0.0 }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    pub name: &'static str,
    /// What there is to do, for whoever sees it for the first time.
    pub hint: &'static str,
    pub par: u32,
    /// The stretch of the road it takes up, and the least and the most of `x`.
    pub from: f32,
    pub to: f32,
    pub across: (f32, f32),
    pub tee: Spot,
    /// For the cars, side by side behind the tee, without a `Row`.
    pub places: [Spot; PLAYERS],
    pub cup: Spot,
    pub walls: Vec<Wall>,
    /// How many of `walls` go round the outside.
    pub outline: usize,
    pub rises: Vec<Rise>,
    pub pits: Vec<Area>,
    pub roofs: Vec<Roof>,
    pub cliffs: Vec<Wall>,
    pub movers: Vec<Mover>,
    pub route: Vec<Spot>,
    pub water: Option<Water>,
}

impl Hole {
    /// Steps there are for this hole: 90 s for par 2, and 30 more for each above that. Whoever isn't done by then is
    /// written down for `MOST_STROKES`.
    pub fn limit(&self) -> u32 {
        (90 + 30 * self.par.saturating_sub(2)) * TICK_RATE
    }

    /// How the water stands so many steps after the hole began, where there is any. It starts at low tide.
    pub fn tide(&self, ticks: u32) -> Option<Tide> {
        let water = self.water?;
        let (sin, cos) = (std::f32::consts::TAU * (ticks % water.period) as f32 / water.period as f32).sine_cosine();
        Some(Tide { level: water.low + (water.high - water.low) * (1.0 - cos) / 2.0, flow: sin })
    }

    /// How much of a ball or a wheel is under water there, from 0 to 1, and how it flows.
    pub(crate) fn wet(&self, x: f32, s: f32, ticks: Option<u32>) -> Option<(f32, f32)> {
        let tide = self.tide(ticks?)?;
        let deep = tide.level - self.floor(x, s);
        (deep > 0.0).then(|| ((deep / BALL_RADIUS).min(1.0), tide.flow))
    }

    /// How high the felt is above level.
    pub fn floor(&self, x: f32, s: f32) -> f32 {
        let pit = if self.pits.iter().any(|p| p.has(x, s)) { -PIT_DEPTH } else { 0.0 };
        self.rises.iter().fold(pit, |sum, r| sum + r.at(x, s).0)
    }

    /// How steep it is across and along: meters up for each meter to the right, and further on.
    pub fn slope(&self, x: f32, s: f32) -> Spot {
        self.rises.iter().map(|r| r.at(x, s).1).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1))
    }

    /// Whether a place is within the walls that go round.
    pub fn inside(&self, x: f32, s: f32) -> bool {
        let crossed = |w: &&Wall| {
            (w.a.1 > s) != (w.b.1 > s) && x < w.a.0 + (s - w.a.1) / (w.b.1 - w.a.1) * (w.b.0 - w.a.0)
        };
        self.walls[..self.outline].iter().filter(crossed).count() % 2 == 1
    }

    /// Where the ball of somebody alone lies on the tee.
    pub fn ball(&self) -> Ball {
        let mut ball = Ball::resting_at(self.tee.0, self.tee.1);
        ball.pos.y += self.floor(self.tee.0, self.tee.1);
        ball
    }

    /// The place on a wall nearest to this one.
    pub(crate) fn nearest(wall: &Wall, x: f32, s: f32) -> Spot {
        let (dx, ds) = (wall.b.0 - wall.a.0, wall.b.1 - wall.a.1);
        let along = (x - wall.a.0) * dx + (s - wall.a.1) * ds;
        let t = (along / (dx * dx + ds * ds)).clamp(0.0, 1.0);
        (wall.a.0 + dx * t, wall.a.1 + ds * t)
    }

    /// How high a wall reaches above level, where it is nearest to this place.
    pub(crate) fn top_of(&self, wall: &Wall, x: f32, s: f32) -> f32 {
        let at = Self::nearest(wall, x, s);
        self.floor(at.0, at.1) + wall.height
    }

    /// Which way a slow ball here rolls to where a car can get at it, if it isn't there already.
    fn curl(&self, at: Vec3) -> Option<Spot> {
        if let Some(roof) = self.roofs.iter().find(|r| r.area.has(at.x, at.s)) {
            let middle = (roof.area.s.0 + roof.area.s.1) / 2.0;
            return Some((0.0, (at.s - middle).sign()));
        }
        let (mut across, mut along) = (0.0, 0.0);
        let mut push = |p: Spot, thick: f32| {
            let (dx, ds) = (at.x - p.0, at.s - p.1);
            let away = dx.long_side(ds).max(1e-3);
            let much = (1.0 - (away - thick) / CURL).max(0.0);
            across += dx / away * much;
            along += ds / away * much;
        };
        for (i, wall) in self.walls.iter().enumerate() {
            if i < self.outline || at.y - BALL_RADIUS < self.top_of(wall, at.x, at.s) {
                push(Self::nearest(wall, at.x, at.s), WALL_HALF);
            }
        }
        for cliff in self.cliffs.iter().filter(|c| at.y < c.height) {
            push(Self::nearest(cliff, at.x, at.s), 0.0);
        }
        for pit in &self.pits {
            push((at.x.clamp(pit.x.0, pit.x.1), at.s.clamp(pit.s.0, pit.s.1)), 0.0);
        }
        // Between two walls it comes to rest halfway.
        let size = across.long_side(along);
        (size > 0.08).then(|| (across / size, along / size))
    }

    /// Moves a ball one step, with the movers where they are after `ticks`, or without them for a look ahead.
    pub fn roll(&self, ball: &mut Ball, ticks: Option<u32>, dt: f32) -> BallEvent {
        if ball.teed {
            return BallEvent::None;
        }
        let mut event = BallEvent::None;
        let was = ball.pos;
        let rim = self.floor(self.cup.0, self.cup.1);
        let from_cup = |p: Vec3| (p.x - self.cup.0).long_side(p.s - self.cup.1);
        let was_over = from_cup(was) < CUP_RADIUS;
        let on = if was_over { rim - CUP_DEPTH } else { self.floor(was.x, was.s) };
        if was.y <= on + BALL_RADIUS + 0.02 {
            let (across, along) = self.slope(was.x, was.s);
            ball.vel.x -= GRAVITY * across * dt;
            ball.vel.s -= GRAVITY * along * dt;
            let speed = ball.vel.x.long_side(ball.vel.s);
            let mut felt = FELT;
            if !was_over && let Some(((wet, flow), water)) = self.wet(was.x, was.s, ticks).zip(self.water) {
                // It lies lighter on the felt, and goes with the water: out or in, and round.
                felt *= 1.0 - FLOATS * wet;
                felt += WADE * wet * speed;
                let (dx, ds) = (was.x - water.middle.0, was.s - water.middle.1);
                let far = dx.long_side(ds).max(1.0);
                let pull = if flow < 0.0 { EBB } else { TIDE } * wet;
                let (out, round) = (pull * flow, pull * SWIRL * flow.abs());
                ball.vel.x += (dx * out + ds * round) / far * dt;
                ball.vel.s += (ds * out - dx * round) / far * dt;
            }
            let speed = ball.vel.x.long_side(ball.vel.s);
            let keep = 1.0 - (felt * dt / speed.max(felt * dt));
            ball.vel.x *= keep;
            ball.vel.s *= keep;
            if speed < CREEP && !was_over && let Some(way) = self.curl(was) {
                ball.vel.x += way.0 * (FELT + CURL_PULL) * dt;
                ball.vel.s += way.1 * (FELT + CURL_PULL) * dt;
            }
        }
        ball.curl = 0.0;
        ball.vel.y -= GRAVITY * dt;
        ball.pos.x += ball.vel.x * dt;
        ball.pos.y += ball.vel.y * dt;
        ball.pos.s += ball.vel.s * dt;

        // The face of a step, from below.
        let low = was.y - BALL_RADIUS + EDGE;
        let steep = (self.slope(ball.pos.x, ball.pos.s), ball.vel.x.long_side(ball.vel.s) * dt);
        let climbs = (steep.0.0.abs() + steep.0.1.abs()) * steep.1;
        if !was_over && self.floor(ball.pos.x, ball.pos.s) > low.max(ball.pos.y - BALL_RADIUS) + climbs {
            let (over, on) = (self.floor(ball.pos.x, was.s) > low, self.floor(was.x, ball.pos.s) > low);
            if over || !on {
                (ball.pos.x, ball.vel.x) = (was.x, -ball.vel.x * BACK);
            }
            if on || !over {
                (ball.pos.s, ball.vel.s) = (was.s, -ball.vel.s * BACK);
            }
            event = BallEvent::Barrier;
        }
        // Walls come last, so that nothing is pushed through them.
        for m in self.movers.iter().filter(|_| ticks.is_some()) {
            event = off_mover(ball, m, ticks.unwrap_or(0)).unwrap_or(event);
        }
        for (i, wall) in self.walls.iter().enumerate() {
            event = self.off_wall(ball, wall, i < self.outline).unwrap_or(event);
        }

        self.off_cup(ball, rim);
        let over = from_cup(ball.pos) < CUP_RADIUS;
        let floor = BALL_RADIUS + if over { rim - CUP_DEPTH } else { self.floor(ball.pos.x, ball.pos.s) };
        if ball.pos.y <= floor {
            ball.pos.y = floor;
            // Up a ramp it rises as fast as the ramp does, and leaves it like that at the end.
            let (across, along) = self.slope(ball.pos.x, ball.pos.s);
            let climb = across * ball.vel.x + along * ball.vel.s;
            let drop = ball.vel.y - climb;
            ball.vel.y = if drop < -3.0 { climb - drop * BOUNCE } else { climb };
        }
        for roof in self.roofs.iter().filter(|r| r.area.has(ball.pos.x, ball.pos.s)) {
            if was.y < (roof.under + roof.top) / 2.0 {
                if ball.pos.y > roof.under - BALL_RADIUS {
                    ball.pos.y = roof.under - BALL_RADIUS;
                    ball.vel.y = -ball.vel.y.abs() * BOUNCE;
                }
            } else if ball.pos.y < roof.top + BALL_RADIUS {
                ball.pos.y = roof.top + BALL_RADIUS;
                ball.vel.y = if ball.vel.y < -3.0 { -ball.vel.y * BOUNCE } else { 0.0 };
            }
        }

        if self.pits.iter().any(|p| p.has(ball.pos.x, ball.pos.s)) && ball.pos.y < BALL_RADIUS - PIT_DEPTH / 2.0 {
            return BallEvent::Lost;
        }
        let rises = ball.vel.y.max(0.0);
        if over && ball.pos.y + rises * rises / (2.0 * GRAVITY) < rim {
            // The wall only sends it back, and the floor not high enough: from here it never gets out.
            return BallEvent::Holed;
        }
        if was_over && !over && ball.pos.y < rim + BALL_RADIUS + 0.4 {
            return BallEvent::Skipped;
        }
        event
    }

    /// The ball against the rim of the cup while its middle is above that, and against the wall below it.
    fn off_cup(&self, ball: &mut Ball, rim: f32) {
        let (dx, ds) = (ball.pos.x - self.cup.0, ball.pos.s - self.cup.1);
        let away = dx.long_side(ds);
        if !(1e-3..CUP_RADIUS).contains(&away) {
            return;
        }
        let out = (dx / away, ds / away);
        // From the nearest place on the rim or the wall to the middle of the ball.
        let (inward, up) = (CUP_RADIUS - away, (ball.pos.y - rim).max(0.0));
        let gap = inward.long_side(up);
        if gap >= BALL_RADIUS {
            return;
        }
        let (n, m) = if gap > 1e-3 { (inward / gap, up / gap) } else { (1.0, 0.0) };
        let deep = BALL_RADIUS - gap;
        ball.pos.x -= out.0 * n * deep;
        ball.pos.s -= out.1 * n * deep;
        ball.pos.y += m * deep;
        let outward = ball.vel.x * out.0 + ball.vel.s * out.1;
        let meeting = outward * n - ball.vel.y * m;
        if meeting > 0.0 {
            // Slowly over the edge it doesn't bounce at all.
            let back = meeting * if meeting > 1.0 { 1.0 + BACK_CUP } else { 1.0 };
            ball.vel.x -= out.0 * n * back;
            ball.vel.s -= out.1 * n * back;
            ball.vel.y += m * back;
        }
    }

    /// `closed` for a wall that nothing gets over, however high it flies.
    fn off_wall(&self, ball: &mut Ball, wall: &Wall, closed: bool) -> Option<BallEvent> {
        let at = Self::nearest(wall, ball.pos.x, ball.pos.s);
        let (nx, ns) = (ball.pos.x - at.0, ball.pos.s - at.1);
        let (away, reach) = (nx.long_side(ns), BALL_RADIUS + WALL_HALF);
        if away >= reach || away < 1e-4 {
            return None;
        }
        if !closed && ball.pos.y - BALL_RADIUS > self.top_of(wall, ball.pos.x, ball.pos.s) - 0.02 {
            return None;
        }
        let n = (nx / away, ns / away);
        ball.pos.x += n.0 * (reach - away);
        ball.pos.s += n.1 * (reach - away);
        let meeting = -(ball.vel.x * n.0 + ball.vel.s * n.1);
        if meeting > 0.0 {
            ball.vel.x += n.0 * meeting * (1.0 + BACK);
            ball.vel.s += n.1 * meeting * (1.0 + BACK);
        }
        (meeting > 1.0).then_some(BallEvent::Barrier)
    }
}

/// Bounces a ball off a mover, which pushes it on as fast as it moves there itself.
fn off_mover(ball: &mut Ball, mover: &Mover, ticks: u32) -> Option<BallEvent> {
    let (pose, half) = (mover.pose(ticks), mover.half);
    let p = pose.local(ball.pos);
    let nearest = Vec3 { x: p.x.clamp(-half.x, half.x), y: p.y.clamp(-half.y, half.y), s: p.s.clamp(-half.s, half.s) };
    let at = pose.place(nearest);
    let d = Vec3 { x: ball.pos.x - at.x, y: ball.pos.y - at.y, s: ball.pos.s - at.s };
    let away = (d.x * d.x + d.y * d.y + d.s * d.s).sqrt();
    let flat = d.x.long_side(d.s);
    if away >= BALL_RADIUS {
        return None;
    }
    // Only ever aside, so that nothing presses it into the ground. What comes down on it or has it inside sends it
    // to the nearer end, along the course.
    let n = if flat > 1e-3 { (d.x / flat, d.s / flat) } else { (0.0, (ball.pos.s - pose.at.s).sign()) };
    let next = mover.pose(ticks + 1).place(nearest);
    let speed = ((next.x - at.x) / DT, (next.s - at.s) / DT);
    let out = (BALL_RADIUS - away).min(0.1);
    ball.pos.x += n.0 * out;
    ball.pos.s += n.1 * out;
    let meeting = (speed.0 - ball.vel.x) * n.0 + (speed.1 - ball.vel.s) * n.1;
    if meeting > 0.0 {
        ball.vel.x += n.0 * meeting * (1.0 + BACK_MOVER);
        ball.vel.s += n.1 * meeting * (1.0 + BACK_MOVER);
    }
    (meeting > 1.0).then_some(BallEvent::Barrier)
}

// ------------------------------------------------------------------ The holes

/// All nine, in the order they are played.
pub fn holes() -> &'static [Hole; HOLES] {
    static ALL: OnceLock<[Hole; HOLES]> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut from = 0.0;
        [
            tee_for_two, bank_shot, windmill, gap, tunnel, volcano, plank, drain, nineteenth,
        ]
        .map(|draw| {
            let hole = draw().moved(from);
            from = hole.to + BETWEEN;
            hole
        })
    })
}

/// The one at a distance along the road, or the next one from there.
pub fn hole_at(s: f32) -> &'static Hole {
    holes().iter().find(|h| s < h.to + BETWEEN / 2.0).unwrap_or(&holes()[HOLES - 1])
}

/// Every hole starts with the same tee box: this wide to each side, with the cars in a row on it.
const TEE_HALF: f32 = 9.0;
const TEE_S: f32 = 26.0;
const PLACES: [Spot; PLAYERS] = [(-2.2, 9.0), (2.2, 9.0), (-6.4, 9.0), (6.4, 9.0)];

/// Holes are drawn from 0, and moved to their place afterwards.
fn hole(name: &'static str, hint: &'static str, par: u32, outline: &[Spot], cup: Spot) -> Hole {
    let ends = |at: fn(&Spot) -> f32| {
        outline.iter().map(at).fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(v), high.max(v)))
    };
    let next = outline.iter().cycle().skip(1);
    let walls: Vec<_> = outline.iter().zip(next).map(|(&a, &b)| Wall { a, b, height: WALL }).collect();
    Hole {
        name,
        hint,
        par,
        from: ends(|p| p.1).0,
        to: ends(|p| p.1).1,
        across: ends(|p| p.0),
        tee: (0.0, TEE_S),
        places: PLACES,
        cup,
        outline: walls.len(),
        walls,
        rises: Vec::new(),
        pits: Vec::new(),
        roofs: Vec::new(),
        cliffs: Vec::new(),
        movers: Vec::new(),
        route: vec![(0.0, TEE_S), cup],
        water: None,
    }
}

fn area(x0: f32, x1: f32, s0: f32, s1: f32) -> Area {
    Area { x: (x0, x1), s: (s0, s1) }
}

/// Up or down along the way, as wide as it is.
fn ramp(area: Area, near: f32, far: f32) -> Rise {
    Rise::Slab { area, corners: [near, near, far, far] }
}

fn at(x: f32, y: f32, s: f32) -> Vec3 {
    Vec3 { x, y, s }
}

impl Hole {
    /// A line of walls inside the hole.
    fn wall(mut self, height: f32, points: &[Spot]) -> Self {
        self.walls.extend(points.windows(2).map(|p| Wall { a: p[0], b: p[1], height }));
        self
    }

    fn moved(mut self, by: f32) -> Self {
        let on = |p: &mut Spot| p.1 += by;
        let area = |a: &mut Area| (a.s.0, a.s.1) = (a.s.0 + by, a.s.1 + by);
        (self.from, self.to) = (self.from + by, self.to + by);
        on(&mut self.tee);
        on(&mut self.cup);
        self.places.iter_mut().for_each(on);
        self.route.iter_mut().for_each(on);
        for w in self.walls.iter_mut().chain(&mut self.cliffs) {
            on(&mut w.a);
            on(&mut w.b);
        }
        for r in &mut self.rises {
            match r {
                Rise::Slab { area: a, .. } => area(a),
                Rise::Cone { middle, .. } => on(middle),
            }
        }
        self.water.iter_mut().for_each(|w| on(&mut w.middle));
        self.pits.iter_mut().for_each(area);
        self.roofs.iter_mut().for_each(|r| area(&mut r.area));
        for m in &mut self.movers {
            match &mut m.motion {
                Motion::Slide { from, to } => (from.s, to.s) = (from.s + by, to.s + by),
                Motion::Lift { at, .. } => at.s += by,
                Motion::Mill { hub, .. } | Motion::Sweep { hub, .. } => hub.s += by,
            }
        }
        self
    }
}

/// 1. Straight on.
fn tee_for_two() -> Hole {
    let w = TEE_HALF;
    hole("Tee for Two", "Straight on. Gently!", 2, &[(-w, 0.0), (w, 0.0), (w, 72.0), (-w, 72.0)], (0.0, 60.0))
}

/// 2. Round the corner, by the slanted wall in it.
fn bank_shot() -> Hole {
    let w = TEE_HALF;
    let outline = [(-w, 0.0), (w, 0.0), (w, 64.0), (58.0, 64.0), (58.0, 82.0), (w, 82.0), (-w, 64.0)];
    Hole {
        route: vec![(0.0, TEE_S), (2.0, 66.0), (16.0, 73.0), (47.0, 73.0)],
        ..hole("Bank Account", "Bounce it off the corner", 3, &outline, (47.0, 73.0))
    }
}

/// 3. Through the door of a windmill, between two of its blades.
fn windmill() -> Hole {
    let (w, mill) = (TEE_HALF, 70.0);
    let blade = |i: u32| Mover {
        half: at(0.9, 4.0, 0.25),
        motion: Motion::Mill { hub: at(0.0, 9.0, mill - 1.2), arm: 4.6 },
        period: 12 * TICK_RATE,
        phase: i as f32 / 4.0,
    };
    Hole {
        movers: (0..4).map(blade).collect(),
        route: vec![(0.0, TEE_S), (0.0, mill - 8.0), (0.0, mill + 3.0), (0.0, 101.0)],
        ..hole("Gone with the Windmill", "Wait for the gap between two blades", 3,
            &[(-w, 0.0), (w, 0.0), (w, 114.0), (-w, 114.0)], (0.0, 101.0))
            .wall(12.0, &[(-w, mill), (-3.6, mill)])
            .wall(12.0, &[(3.6, mill), (w, mill)])
            // Leads those in that come beside the door.
            .wall(WALL, &[(-w, mill - 9.0), (-3.6, mill)])
            .wall(WALL, &[(3.6, mill), (w, mill - 9.0)])
    }
}

/// 4. Up a ramp and over a pit, or slowly over the bridge beside it.
fn gap() -> Hole {
    let w = TEE_HALF;
    Hole {
        rises: vec![ramp(area(-w, 1.5, 58.0, 72.0), 0.0, 2.2)],
        pits: vec![area(-w, 1.5, 72.0, 83.0)],
        route: vec![(0.0, TEE_S), (5.25, 50.0), (5.25, 90.0), (0.0, 118.0)],
        ..hole("Mind the Gap", "Over the ramp at 45 km/h, or round it on the right", 3,
            &[(-w, 0.0), (w, 0.0), (w, 130.0), (-w, 130.0)], (0.0, 118.0))
            // Keeps the ball on the ramp, and off the side of it.
            .wall(3.3, &[(1.5, 58.0), (1.5, 72.0)])
    }
}

/// 5. Through a tunnel that only the ball fits into, or with the car round the outside.
fn tunnel() -> Hole {
    let (w, right) = (TEE_HALF, 17.0);
    let (near, far, half) = (54.0, 82.0, 1.5);
    // How far in the roof begins. Before it cars get at a ball that stopped short.
    let under = near + 14.0;
    Hole {
        roofs: vec![Roof { area: area(-w, 5.0, under, far), under: 2.0, top: 5.0 }],
        route: vec![(0.0, TEE_S), (11.0, 48.0), (11.0, 88.0), (0.0, 105.0)],
        ..hole("Tunnel Vision", "The ball fits through. The car goes round", 4,
            &[(-w, 0.0), (w, 0.0), (w, 34.0), (right, 46.0), (right, 94.0), (w, 106.0), (w, 118.0), (-w, 118.0)], (0.0, 105.0))
            // Its mouth is wide and gets narrow slowly. Steeper walls would throw the ball back out.
            .wall(5.0, &[(-w, near), (-4.5, near), (-half, under), (-half, far), (-w, far)])
            .wall(5.0, &[(5.0, near), (4.5, near), (half, under), (half, far), (5.0, far), (5.0, near)])
            .wall(WALL, &[(-w, near - 8.0), (-4.5, near)])
    }
}

/// 6. Up a volcano in two steps. All the way at once, or first onto the terrace. Too slow and it rolls back down, too
/// fast and it is over.
fn volcano() -> Hole {
    let (w, middle) = (TEE_HALF, 78.0);
    let outline = [
        (-w, 0.0), (w, 0.0), (w, 46.0), (30.0, 64.0), (30.0, 92.0), (12.0, 110.0), (-12.0, 110.0), (-30.0, 92.0),
        (-30.0, 64.0), (-w, 46.0),
    ];
    let cone = |inner: f32, outer: f32, height: f32| Rise::Cone { middle: (0.0, middle), inner, outer, height };
    Hole {
        // The crater keeps what only just gets there.
        rises: vec![cone(17.0, 23.0, 1.7), cone(5.0, 11.0, 1.7), cone(CUP_RADIUS, 4.5, -0.35)],
        ..hole("Krakatee", "Just enough to reach the top", 4, &outline, (0.0, middle))
    }
}

/// 7. Straight over a plank between two pits, past a block that slides across, or the long way round.
fn plank() -> Hole {
    let (w, near, far) = (TEE_HALF, 54.0, 104.0);
    let bank = |s0: f32, s1: f32, near: f32, far: f32| Rise::Slab { area: area(28.0, 33.0, s0, s1), corners: [0.0, near, 0.0, far] };
    let outline = [(-w, 0.0), (w, 0.0), (w, 34.0), (33.0, 34.0), (33.0, 124.0), (-w, 124.0)];
    Hole {
        rises: vec![bank(48.0, 58.0, 0.0, 1.5), bank(58.0, 100.0, 1.5, 1.5), bank(100.0, 110.0, 1.5, 0.0)],
        pits: vec![area(-w, -3.4, near, far), area(3.4, w, near, far)],
        movers: vec![Mover {
            half: at(1.6, 1.2, 1.0),
            motion: Motion::Slide { from: at(-5.5, 1.2, 80.0), to: at(5.5, 1.2, 80.0) },
            period: 6 * TICK_RATE,
            phase: 0.0,
        }],
        route: vec![(0.0, TEE_S), (22.0, 44.0), (22.0, 114.0), (0.0, 114.0)],
        ..hole("Risky Business", "Over the plank, or safely round the right", 4, &outline, (0.0, 114.0))
            // The block between the two ways, too high for any ball.
            .wall(5.0, &[(w, near - 2.0), (16.0, near - 2.0), (16.0, far + 2.0), (w, far + 2.0), (w, near - 2.0)])
    }
}

/// 8. Along the wall of a bowl, and round and round down into the cup.
fn drain() -> Hole {
    let (w, middle, radius) = (TEE_HALF, (19.0, 88.0), 28.0);
    let mut outline = vec![(-w, 0.0), (w, 0.0)];
    // From where the right wall meets the circle, all the way round to where the left one does.
    let start = (-(radius * radius - 100.0_f32).sqrt()).angle_over(w - middle.0);
    let turn = std::f32::consts::PI - start;
    for i in 0..=24 {
        let (sin, cos) = (start + turn * i as f32 / 24.0).sine_cosine();
        outline.push((middle.0 + radius * cos, middle.1 + radius * sin));
    }
    Hole {
        // Down there it is level, so the ball has to come in on the right line.
        rises: vec![Rise::Cone { middle, inner: 13.0, outer: radius, height: -4.2 }],
        water: Some(Water { middle, low: -3.9, high: -1.6, period: 9 * TICK_RATE }),
        ..hole("Down the Drain", "Send it round the edge and let it come in", 2, &outline, middle)
    }
}

/// 9. A gate, a sweeping arm, a raised tier and a small bowl at the end.
fn nineteenth() -> Hole {
    // So wide that everything gets past the arm.
    let (w, wide) = (TEE_HALF, 16.0);
    let (gate, hub, up, edge) = (48.0, 78.0, 98.0, 132.0);
    // Just so flat that a ball too slow for it stays on it, and doesn't come back down.
    let top = up + 16.0;
    Hole {
        rises: vec![
            ramp(area(-wide, wide, up, top), 0.0, 2.6),
            ramp(area(-wide, 5.0, top, edge), 2.6, 2.6),
            // The way down for cars, and for those who play it safe.
            ramp(area(5.0, wide, top, edge), 2.6, 0.0),
            Rise::Cone { middle: (0.0, 158.0), inner: CUP_RADIUS, outer: 4.5, height: -1.2 },
        ],
        movers: vec![
            Mover {
                half: at(4.0, 2.0, 0.3),
                motion: Motion::Lift { at: at(0.0, 2.0, gate), by: 4.5 },
                period: 7 * TICK_RATE,
                phase: 0.0,
            },
            Mover {
                half: at(0.4, 0.6, 4.6),
                motion: Motion::Sweep { hub: at(0.0, 0.8, hub), arm: 4.6 },
                period: 7 * TICK_RATE,
                phase: 0.0,
            },
        ],
        cliffs: vec![Wall { a: (-wide, edge), b: (5.0, edge), height: 2.6 }],
        route: vec![(0.0, TEE_S), (0.0, gate - 8.0), (0.0, 56.0), (12.5, 72.0), (12.5, 94.0), (10.5, 114.0), (10.5, 138.0), (0.0, 158.0)],
        ..hole("The Nineteenth Hole", "Gate, arm, ramp, drop. Good luck", 4,
            &[(-w, 0.0), (w, 0.0), (w, 52.0), (wide, 62.0), (wide, 176.0), (-wide, 176.0), (-wide, 62.0), (-w, 52.0)], (0.0, 158.0))
            .wall(5.0, &[(-w, gate), (-4.2, gate)])
            .wall(5.0, &[(4.2, gate), (w, gate)])
            .wall(WALL, &[(-w, gate - 7.0), (-4.2, gate)])
            .wall(WALL, &[(4.2, gate), (w, gate - 7.0)])
            .wall(WALL, &[(5.0, top), (5.0, edge)])
    }
}

// ------------------------------------------------------------------ The tee

/// Who has which place on the tees of a match: the balls lie side by side, each with the car of its owner
/// straight behind it. Everybody's game finds the same ones, from the seed of the match. Whoever is alone has the
/// tee to themselves, and that is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    players: u8,
    /// From one ball to the next.
    apart: f32,
    /// For each hole, by place on the grid, counted from the left.
    places: [[u8; PLAYERS]; HOLES],
}

impl Row {
    /// Golf carts are closer together than cars of any size.
    pub fn new(seed: u64, players: usize, in_carts: bool) -> Self {
        let n = players.clamp(1, PLAYERS);
        let mut rng = Rng(seed ^ 0x7ee5);
        let mut shuffled = || {
            let mut all = [0, 1, 2, 3];
            (1..n).rev().for_each(|i| all.swap(i, (rng.next() * (i + 1) as f32) as usize));
            all
        };
        // In as many holes as there are players, everybody has every place once.
        let mut places = [[0; PLAYERS]; HOLES];
        for some in places.chunks_mut(n) {
            let (who, turns, across) = (shuffled(), shuffled(), shuffled());
            for (hole, turn) in some.iter_mut().zip(turns) {
                (0..n).for_each(|slot| hole[slot] = across[(who[slot] + turn) % n] as u8);
            }
        }
        Self { players: n as u8, apart: if in_carts { 2.4 } else { 3.2 }, places }
    }

    /// How far to the right of the middle.
    fn across(&self, hole: usize, slot: usize) -> f32 {
        let n = self.players.max(1);
        (f32::from(self.places[hole][slot % usize::from(n)]) - f32::from(n - 1) / 2.0) * self.apart
    }

    /// Where the ball of the player in this place on the grid lies on the tee of a hole.
    pub fn ball(&self, hole: usize, slot: usize) -> Ball {
        let map = &holes()[hole];
        if self.players < 2 {
            return map.ball();
        }
        let (x, s) = (map.tee.0 + self.across(hole, slot), map.tee.1);
        let mut ball = Ball::resting_at(x, s);
        ball.pos.y += map.floor(x, s);
        ball
    }

    /// Where their car stands.
    pub fn car(&self, hole: usize, slot: usize) -> Spot {
        let map = &holes()[hole];
        let place = map.places[slot % PLAYERS];
        if self.players < 2 { place } else { (map.tee.0 + self.across(hole, slot), place.1) }
    }
}

// ------------------------------------------------------------------ The round

/// How a round over the nine holes stands, for one player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    /// The one that is on, from 0.
    pub hole: usize,
    /// The step at which it began.
    pub since: u32,
    /// Strokes on each hole. The one that is on counts up, and those to come are 0.
    pub card: [u32; HOLES],
    /// Finished with this hole, and waiting for the next.
    pub done: bool,
    /// The ball is in the cup. Without it and `done`, the player ran out of strokes or time.
    pub sunk: bool,
    /// Done, and on foot until the next hole, with no car on the course. Only in a match. See the top of this file.
    pub watching: bool,
    /// When that begins.
    aside: Option<u32>,
    /// The hole that comes next, and the step at which it begins, once that is known.
    pub next: Option<(usize, u32)>,
    /// Steps spent on holes, without the waiting in between. Breaks a tie.
    pub spent: u32,
    /// Our number in a match, as the others have it in `Guest::id`. Only settles ties.
    pub id: u8,
    /// Everybody's places on the tees. See `World::line_up`.
    pub row: Row,
    /// Where the ball was hit from, and goes back to when it is lost.
    from: Vec3,
    /// When that will be, while it lies in a pit.
    lost: Option<u32>,
    /// The car sits in the cup, and whether it went in backwards.
    pub(crate) sits: Option<bool>,
    /// It doesn't fall in again before this step.
    pub(crate) spared: u32,
}

impl Round {
    fn new() -> Self {
        let from = holes()[0].ball().pos;
        Self {
            hole: 0, since: 0, card: [0; HOLES], done: false, sunk: false, watching: false, aside: None, next: None, spent: 0, id: 0,
            row: Row::default(), from, lost: None, sits: None, spared: 0,
        }
    }

    pub fn map(&self) -> &'static Hole {
        &holes()[self.hole]
    }

    /// Steps since this hole began, for `Mover::pose`.
    pub fn ticks(&self, tick: u32) -> u32 {
        tick.saturating_sub(self.since)
    }

    pub fn total(&self) -> u32 {
        self.card.iter().sum()
    }

    /// Whether the ball lies in a pit, from where it is put back in a moment.
    pub fn is_lost(&self) -> bool {
        self.lost.is_some()
    }

    /// Seconds left for this hole.
    pub fn left(&self, tick: u32) -> f32 {
        self.map().limit().saturating_sub(self.ticks(tick)) as f32 / TICK_RATE as f32
    }
}

/// The strokes all nine are worth.
pub fn par() -> u32 {
    holes().iter().map(|h| h.par).sum()
}

impl World {
    /// Turns an ordinary course into this one: nobody else on it, only golf, and the first hole.
    pub(crate) fn open_putt(&mut self) {
        self.mode = Mode::Golf;
        self.traffic.hole = false;
        // Everyone's own cars are the last ones, and stay.
        let gone = self.traffic.vehicles.len() - PLAYERS;
        Arc::make_mut(&mut self.traffic.vehicles).drain(..gone);
        self.loose.clear();
        self.ride -= gone as u32;
        let left = self.traffic.vehicles.len();
        self.slots = vec![0; left];
        self.taken.truncate(left);
        self.woken.truncate(left);
        self.stuck.truncate(left);
        self.ahead.truncate(left);
        self.in_way.truncate(left);
        self.putt = Some(Round::new());
        self.tee_up();
    }

    /// The ball on the tee and the car behind it, with its driver in it, wherever they were.
    pub(crate) fn tee_up(&mut self) {
        // Every car is back with its owner, and none is left standing about.
        let own = self.own(self.me as usize);
        if self.putt.is_some() && self.role != Role::Host {
            if self.ride != own {
                let left = self.loose_at(own as usize).and_then(|l| l.empty);
                self.car.damage = left.map_or(Damage::default(), |e| e.damage);
                self.car.kind = self.traffic.vehicles[own as usize].kind.car();
            }
            (self.ride, self.foot, self.life) = (own, None, Life::Alive);
            (self.fixing, self.mending) = (0.0, None);
        }
        let Some(round) = &mut self.putt else { return };
        self.loose.clear();
        self.slots.fill(0);
        self.taken.fill(false);
        self.near.clear();
        self.pairs.clear();
        self.paired.clear();
        self.ball = round.row.ball(round.hole, self.me.into());
        round.from = self.ball.pos;
        let (x, s) = round.row.car(round.hole, self.me.into());
        self.car = Car { x, s, damage: self.car.damage, ailing: self.car.ailing, ..Car::new(self.car.kind) };
        self.boost = 0.5;
        (self.crashed, self.stroke_cooldown) = (0.0, 0.0);
        self.tee_guests();
    }

    /// Gives everybody in a match a place of their own on the tees, before play starts. `others` are the players of
    /// `guide`, with their places on the grid.
    pub fn line_up(&mut self, row: Row, others: &[(u8, u8)]) {
        let Some(round) = &mut self.putt else { return };
        round.row = row;
        for guest in &mut self.guests {
            guest.slot = others.iter().find(|o| o.0 == guest.id).map_or(0, |o| o.1);
        }
        self.tee_up();
    }

    /// The balls of the others on the tee of this hole.
    pub(crate) fn tee_guests(&mut self) {
        let Some(round) = &self.putt else { return };
        for guest in &mut self.guests {
            *guest = guest.on_next_tee();
            guest.ball = round.row.ball(round.hole, guest.slot.into());
        }
    }

    /// Play goes on at this hole, counted from 0, at this step. In a match the server says so. The step may be in
    /// the past: everything that moves is then where it is for everybody else. Whatever wasn't
    /// finished before counts as `MOST_STROKES`. Being told twice does no harm.
    pub fn go_to_hole(&mut self, hole: usize, tick: u32) {
        if let Some(round) = &mut self.putt
            && hole < HOLES
            && hole > round.hole
        {
            round.next = Some((hole, tick));
        }
    }

    fn write_down(&mut self, hole: usize, strokes: u32) {
        if let Some(round) = &mut self.putt {
            round.card[hole] = strokes;
            self.strokes = round.total();
        }
    }

    /// Before everything else in a step of play: begins the next hole when it is time.
    pub(crate) fn keep_round(&mut self, events: &mut Vec<Event>) {
        let Some(round) = self.putt else { return };
        if let Some((hole, tick)) = round.next
            && self.tick >= tick
        {
            // The world of a server has no player, and no card.
            let played = if self.role == Role::Host { hole } else { round.hole };
            for missed in played..hole {
                if missed > round.hole || !round.done {
                    self.write_down(missed, MOST_STROKES);
                }
            }
            if let Some(r) = &mut self.putt {
                *r = Round {
                    hole, since: tick, done: false, sunk: false, watching: false, aside: None, next: None, lost: None, sits: None,
                    spared: 0, ..*r
                };
            }
            self.tee_up();
            events.push(Event::NextHole(hole as u8));
        } else if self.role == Role::Host {
        } else if round.done {
            if round.aside.is_some_and(|at| self.tick >= at) && !round.watching {
                self.step_aside();
            }
        } else {
            if let Some(r) = &mut self.putt {
                r.spent += 1;
            }
            if round.ticks(self.tick) >= round.map().limit() {
                self.write_down(round.hole, MOST_STROKES);
                self.leave_hole(false, events);
            }
        }
    }

    /// One more on the card, for a ball that was here.
    pub(crate) fn count_putt(&mut self, before: Ball) {
        let Some(round) = &mut self.putt else { return };
        // Not from the air, nor from anywhere it only came past.
        if before.vel.x.long_side(before.vel.s) < 3.0 && before.vel.y.abs() < 1.0 {
            round.from = before.pos;
        }
        let (hole, strokes) = (round.hole, round.card[round.hole] + 1);
        self.write_down(hole, strokes.min(MOST_STROKES));
    }

    /// After the ball has moved.
    pub(crate) fn putted(&mut self, event: BallEvent, events: &mut Vec<Event>) {
        let Some(round) = &mut self.putt else { return };
        match event {
            BallEvent::Holed if !round.done => self.leave_hole(true, events),
            BallEvent::Lost => match round.lost {
                // Everybody gets to see it down there first.
                None => {
                    round.lost = Some(self.tick + LOST_FOR);
                    events.push(Event::BallLost);
                }
                Some(at) if self.tick >= at => {
                    round.lost = None;
                    self.ball = Ball { pos: round.from, ..Ball::default() };
                }
                Some(_) => {}
            },
            // The last stroke gets to run out, for the look of it. It is worth the same.
            _ if !round.done && round.card[round.hole] >= MOST_STROKES => {
                let v = self.ball.vel;
                // Over the cup it is about to drop.
                if v.x.long_side(v.s) < 0.1 && !round.map().over_cup(self.ball.pos.x, self.ball.pos.s) {
                    self.leave_hole(false, events);
                }
            }
            _ => {}
        }
    }

    fn leave_hole(&mut self, sunk: bool, events: &mut Vec<Event>) {
        let Some(round) = &mut self.putt else { return };
        (round.done, round.sunk) = (true, sunk);
        let (hole, strokes) = (round.hole, round.card[round.hole]);
        events.push(if sunk { Event::Sunk(hole as u8, strokes) } else { Event::GaveUp(hole as u8) });
        if hole + 1 == HOLES {
            if self.role == Role::Guided {
                self.step_aside();
            }
            self.phase = Phase::Done;
            events.push(Event::RoundOver);
        } else if self.role == Role::Solo && round.next.is_none() {
            round.next = Some((hole + 1, self.tick + pause(hole)));
        } else if self.role == Role::Guided {
            round.aside = Some(self.tick + if sunk { ASIDE } else { 0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palace() -> World {
        let mut w = World::with_mode(3, 50.0, Mode::Race).with_road(Road::PuttPalace).with_slot(1);
        while w.phase != Phase::Playing {
            w.step(Input::default(), &mut Vec::new());
        }
        w
    }

    /// Drops the ball into the cup, after so many strokes, until it counts.
    fn sink(w: &mut World, strokes: u32) -> Vec<Event> {
        for _ in 0..strokes {
            w.count_putt(w.ball);
        }
        let hole = w.putt.unwrap().map();
        w.ball = Ball { pos: Vec3 { x: hole.cup.0, y: hole.floor(hole.cup.0, hole.cup.1) + BALL_RADIUS, s: hole.cup.1 }, ..Ball::default() };
        let mut events = Vec::new();
        for _ in 0..TICK_RATE / 2 {
            w.step(Input::default(), &mut events);
            if events.iter().any(|e| matches!(e, Event::Sunk(..))) {
                break;
            }
        }
        events
    }

    #[test]
    fn alone_the_card_fills_hole_by_hole_and_nothing_costs_more_than_ten() {
        let mut w = palace();
        assert_eq!((w.mode, w.traffic.vehicles.len()), (Mode::Golf, PLAYERS));
        let mut events = Vec::new();
        for hole in 0..HOLES {
            assert_eq!(w.putt.unwrap().hole, hole);
            if hole == 4 {
                // Never hits the ball, and runs out of time.
                while !w.putt.unwrap().done {
                    w.step(Input::default(), &mut events);
                }
                assert!(events.contains(&Event::GaveUp(4)));
            } else {
                let strokes = if hole == 2 { 14 } else { 2 };
                events = sink(&mut w, strokes);
                assert!(events.contains(&Event::Sunk(hole as u8, strokes.min(MOST_STROKES))), "{events:?}");
            }
            for _ in 0..pause(hole) {
                w.step(Input::default(), &mut events);
            }
        }
        assert!(events.contains(&Event::RoundOver) && w.phase == Phase::Done);
        assert_eq!((w.putt.unwrap().card, w.strokes), ([2, 2, 10, 2, 10, 2, 2, 2, 2], 34));
        // One stroke fewer is better, however long it took.
        let mut slower = w.clone();
        slower.putt.as_mut().unwrap().card[0] = 1;
        slower.putt.as_mut().unwrap().spent = holes().iter().map(Hole::limit).sum();
        assert!(slower.score() < w.score());
    }

    #[test]
    fn in_a_match_the_server_says_when_it_goes_on() {
        let mut w = palace();
        w.guide(&[7]);
        let row = Row::new(3, 2, true);
        w.line_up(row, &[(7, 0)]);
        assert_eq!((w.ball.pos, w.guests[0].ball.pos), (row.ball(0, 1).pos, row.ball(0, 0).pos));
        sink(&mut w, 3);
        for _ in 0..2 * PAUSE {
            w.step(Input::default(), &mut Vec::new());
        }
        assert_eq!(w.putt.unwrap().hole, 0);
        // Told late, and twice, by a server that has already left the second one behind.
        let begun = w.tick - 100;
        for _ in 0..2 {
            w.go_to_hole(2, begun);
            w.step(Input::default(), &mut Vec::new());
        }
        let round = w.putt.unwrap();
        assert_eq!((round.hole, round.since, round.done), (2, begun, false));
        assert_eq!((round.card[..3].to_vec(), w.strokes), (vec![3, 10, 0], 13));
        assert!(w.ball.teed && w.guests[0].ball.teed);
        assert_eq!(((w.car.x, w.car.s), w.ball.pos, w.guests[0].ball.pos), (row.car(2, 1), row.ball(2, 1).pos, row.ball(2, 0).pos));
    }

    #[test]
    fn a_ball_lost_from_the_tee_comes_back_to_its_own_place() {
        let mut w = palace();
        w.guide(&[7]);
        let row = Row::new(3, 2, true);
        w.line_up(row, &[(7, 0)]);
        w.go_to_hole(3, w.tick + 1);
        w.step(Input::default(), &mut Vec::new());
        let pit = w.putt.unwrap().map().pits[0];
        w.count_putt(w.ball);
        w.ball = Ball { teed: false, vel: Vec3::default(), ..Ball::resting_at(-4.0, (pit.s.0 + pit.s.1) / 2.0) };
        let mut events = Vec::new();
        for _ in 0..6 * TICK_RATE {
            w.step(Input::default(), &mut events);
        }
        assert!(events.iter().any(|e| matches!(e, Event::BallLost)));
        let tee = row.ball(3, 1).pos;
        assert!((w.ball.pos.x - tee.x).abs() < 0.01 && (w.ball.pos.s - tee.s).abs() < 0.01, "{:?}", w.ball.pos);
    }

    /// The row has to fit on every tee, with the longest car there is and with the widest, and to be fair.
    #[test]
    fn everybody_has_a_place_of_their_own_on_every_tee() {
        for (players, in_carts, seed) in (2..=PLAYERS).flat_map(|n| [(n, true), (n, false)]).flat_map(|(n, c)| (0..20).map(move |s| (n, c, s))) {
            let row = Row::new(seed, players, in_carts);
            let kinds = if in_carts { &[CarKind::GolfCart][..] } else { &CarKind::EVERY[..] };
            let mut outside = [0; PLAYERS];
            for (i, hole) in holes().iter().enumerate() {
                let place = |slot: usize| (row.ball(i, slot).pos, row.car(i, slot));
                for slot in 0..players {
                    let (ball, car) = place(slot);
                    assert!(ball.x == car.0 && hole.has_room(ball.x, ball.s), "hole {} {slot}", i + 1);
                    // As far as the car has to go for it, and the ball rolls to begin with.
                    assert!(hole.is_clear(car, (ball.x, ball.s + 8.0)), "hole {} {slot}", i + 1);
                    let nearest = (0..players).filter(|o| *o != slot).map(|o| (place(o).1.0 - car.0).abs()).fold(f32::MAX, f32::min);
                    for kind in kinds {
                        let body = Body { x: car.0, s: car.1, ..Car::new(*kind).body() };
                        assert!(nearest > 2.0 * body.half_width + 0.5, "{kind:?} at {nearest} m");
                        assert!(body.s - body.half_length > hole.from + 0.5 && body.s + body.half_length < ball.s - 2.0, "{kind:?}");
                    }
                    let middle: f32 = (0..players).map(|o| place(o).1.0).sum::<f32>() / players as f32;
                    assert!((middle - hole.tee.0).abs() < 0.01);
                    outside[slot] += (0..players).all(|o| (place(o).1.0 - hole.tee.0).abs() <= (car.0 - hole.tee.0).abs() + 0.01) as u32;
                }
            }
            let (least, most) = (outside[..players].iter().min().unwrap(), outside[..players].iter().max().unwrap());
            assert!(most - least <= 1, "{players} players: {outside:?}");
        }
        assert_ne!(Row::new(1, 4, true), Row::new(2, 4, true));
    }

    /// Whoever is done must not be in anybody's way, and must get their car back.
    #[test]
    fn in_a_match_whoever_is_done_is_on_foot_until_the_next_hole() {
        let mut w = palace();
        w.guide(&[7]);
        w.guests[0].ball = Ball { teed: false, ..Ball::resting_at(3.0, 50.0) };
        sink(&mut w, 2);
        for _ in 0..ASIDE + 10 {
            w.step(Input::default(), &mut Vec::new());
        }
        let own = w.own(1);
        assert!(w.foot.is_some() && w.putt.unwrap().watching && w.vehicle(own as usize).is_none());
        // Neither the way back in nor the ball of another is for them.
        for i in 0..600 {
            w.step(Input { throttle: 1.0, door: i % 50 == 0, ..Input::default() }, &mut Vec::new());
        }
        assert!(w.foot.is_some() && w.guests[0].ball.pos.s == 50.0 && w.struck.is_empty());
        w.guest_done(7, w.own(0));
        assert!(w.guests[0].watching);
        w.go_to_hole(1, w.tick + 1);
        w.step(Input::default(), &mut Vec::new());
        w.step(Input::default(), &mut Vec::new());
        let round = w.putt.unwrap();
        assert!(w.foot.is_none() && !round.watching && !w.guests[0].watching && w.ride == own);
        assert_eq!((w.car.x, w.car.s), round.map().places[1]);
    }
}
