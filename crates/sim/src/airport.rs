//! Final Approach: from departures over the apron and through a cargo plane onto a runway that is in use.
//!
//! The middle of the road belongs to the airport, so traffic only has the outer two lanes on each side. What moves
//! in the middle depends on nothing but the steps since the start, see `World::beat`, and so it is the same for everybody.

use crate::{exact::Exact, foot::GIRTH, studio::{Block, Ramp, Trick}, *};

/// Half as wide as the middle of the road that is kept clear of traffic.
pub const MIDDLE: f32 = 3.7;

/// They add up to nothing, so the runway points the way the start does.
pub(crate) const BENDS: [(f32, f32, f32); 5] = [
    (120.0, 330.0, 220.0),
    (880.0, 1030.0, -130.0),
    (1230.0, 1400.0, 240.0),
    (1905.0, 2055.0, -120.0),
    (2070.0, 2200.0, 206.0),
];

/// Behind the cargo plane, and the boarding stairs on the runway.
pub const RAMPS: [Ramp; 2] =
    [Ramp { lip: 1700.0, long: 28.0, kick: 0.10, back: 9.0 }, Ramp { lip: 2700.0, long: 26.0, kick: 0.10, back: 9.0 }];
/// A bed of lost luggage behind the first ramp. Whoever takes that fast enough flies over it.
pub const BAGS: (f32, f32) = (1712.0, 1752.0);

/// The baggage hall, and the cargo plane that the whole road goes through. One can drive under both, and a ball can
/// also land on top.
pub const HALL: Deck = Deck { from: 460.0, to: 860.0, under: 9.5, top: 12.0 };
pub const HULL: Deck = Deck { from: 1490.0, to: 1630.0, under: 10.4, top: 17.0 };
pub(crate) const DECKS: [Deck; 2] = [HALL, HULL];

// -------------------------------------------------------------------- Clock

/// Everything that moves here starts over after so many steps. What `tick` means in this file is always `World::beat`.
pub const ROUND: u32 = 24 * TICK_RATE;
/// The baggage belt, and how fast it runs (m/s).
pub const BELT: (f32, f32) = (520.0, 808.0);
pub const SLATS: f32 = 12.0;
/// Where the engine on test blows across the road.
pub const BLAST: (f32, f32) = (1120.0, 1160.0);
/// The step of a round at which the jet touches down. The client shows it a little above the runway all along, lower than
/// any car is high. Most cars get to the runway in a race just before or after that: see `examples/bots.rs`.
pub const LANDS: u32 = 14 * TICK_RATE;
/// Where its main wheels do that, where they lift off again, and how fast it rolls (m/s).
pub const TOUCHDOWN: f32 = 2320.0;
pub const LIFTS_OFF: f32 = 2620.0;
pub const ROLLS: f32 = 70.0;

/// Something solid in the middle of the road. `s` and `x` are its middle and `y` is its underside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub x: f32,
    pub y: f32,
    pub s: f32,
    pub half_width: f32,
    pub half_length: f32,
    pub high: f32,
}

impl Thing {
    /// How far something is in it sideways, and which way it gets out. `size` is half as wide, how high, and half as long.
    fn holds(&self, (x, y, s): (f32, f32, f32), size: (f32, f32, f32)) -> Option<(f32, f32)> {
        let off = x - self.x;
        let depth = self.half_width + size.0 - off.abs();
        // Whoever was just let out touches it no more, whatever the rounding.
        let meets = depth > 0.001 && (s - self.s).abs() < self.half_length + size.2 && y < self.y + self.high && y + size.1 > self.y;
        meets.then(|| (depth, off.sign()))
    }
}

/// So many suitcases ride on the belt at any time, one after the other, left and right by turns.
pub const CASES: usize = 4;
/// So far from the middle of the road, so that whoever is pushed off one just fits beside a truck.
const BESIDE: f32 = 1.6;
/// They are let down from so high at the start of the belt, and lifted off it again at the end, in so many steps.
pub const HUNG: f32 = 4.2;
const LOWERS: u32 = TICK_RATE;
/// Lower than this one is in the way.
const CLEARS: f32 = 1.6;

/// Steps since a case came down onto the belt. As many as there are in a round, less one, before the next time.
fn rode(case: usize, tick: u32) -> u32 {
    (tick % ROUND + case as u32 * (ROUND / CASES as u32)) % ROUND
}

/// Where one of the `CASES` is.
pub fn case(case: usize, tick: u32) -> Thing {
    let steps = rode(case, tick);
    let down = (steps.min(ROUND - steps) as f32 / LOWERS as f32).min(1.0);
    Thing {
        x: if case % 2 == 0 { -BESIDE } else { BESIDE },
        y: HUNG * (1.0 - down * down * (3.0 - 2.0 * down)),
        s: BELT.0 + steps as f32 * (SLATS / TICK_RATE as f32),
        half_width: 0.8,
        half_length: 1.2,
        high: 2.6,
    }
}

/// Seconds since the main wheels of the jet touched down. It goes from -16 to 8, and then the next one comes.
pub fn since_touch(tick: u32) -> f32 {
    ((tick % ROUND + 16 * TICK_RATE + ROUND - LANDS % ROUND) % ROUND) as f32 / TICK_RATE as f32 - 16.0
}

/// The nose wheel is so far ahead of the main ones, and those stand so far from the middle.
pub const NOSE: f32 = 22.0;
pub const TRACK: f32 = 2.0;
/// Its belly is so high above the wheels.
pub const BELLY: f32 = 4.2;

/// How high a wheel of the jet is at `s`. The nose comes down a little later, so between them the two also say how far
/// the nose is up. Before the runway the jet is on the line of the runway, drawn straight back, and not over the road.
pub fn wheel_height(nose: bool, s: f32) -> f32 {
    let off = s - LIFTS_OFF;
    if off <= 0.0 {
        (0.06 * (TOUCHDOWN + if nose { 50.0 } else { 0.0 } - s)).max(0.0)
    } else if off < 94.0 {
        0.0016 * off * off
    } else {
        14.1 + 0.3 * (off - 94.0)
    }
}

/// The wheels of the jet so many seconds after it touched down: left, right and nose. Works for any time, so that one
/// can also draw the jet before and the next one. Each reaches up to the belly, as there is a leg on it.
pub fn wheels(t: f32) -> [Thing; 3] {
    let main = TOUCHDOWN + ROLLS * t;
    let wheel = |x: f32, s: f32, nose: bool| Thing {
        x,
        y: wheel_height(nose, s),
        s,
        half_width: if nose { 0.5 } else { 0.4 },
        half_length: if nose { 1.0 } else { 1.6 },
        high: BELLY,
    };
    [wheel(-TRACK, main, false), wheel(TRACK, main, false), wheel(0.0, main + NOSE, true)]
}

/// The blast comes twice a round. It is calm, then the engine spools up, blows, and fades, at these steps.
const SPOOLS: u32 = 5 * TICK_RATE;
const BLOWS: u32 = 7 * TICK_RATE;
const FADES: u32 = 11 * TICK_RATE;
const CALM: u32 = 12 * TICK_RATE;

/// How fast the engine on test turns, 0..1. The windsocks go by this, so they rise two seconds before there is any wind.
pub fn spool(tick: u32) -> f32 {
    let p = tick % CALM;
    if p < SPOOLS {
        0.0
    } else if p < BLOWS {
        (p - SPOOLS) as f32 / (BLOWS - SPOOLS) as f32
    } else {
        ((CALM - p) as f32 / (CALM - FADES) as f32).min(1.0)
    }
}

/// How hard it blows to the right at `s`, 0..1.
pub fn wind(s: f32, tick: u32) -> f32 {
    let p = tick % CALM;
    let inside = ((s - BLAST.0).min(BLAST.1 - s) / 8.0).clamp(0.0, 1.0);
    if p < BLOWS { 0.0 } else { spool(tick) * ((p - BLOWS) as f32 / (TICK_RATE / 4) as f32).min(1.0) * inside }
}

pub fn on_belt(x: f32, s: f32) -> bool {
    x.abs() < MIDDLE && s > BELT.0 && s < BELT.1
}

// --------------------------------------------------------------------- Road

pub(crate) fn ceiling(s: f32) -> Option<f32> {
    DECKS.iter().find(|d| s > d.from && s < d.to).map(|d| d.under)
}

pub(crate) fn ground(x: f32, s: f32) -> Ground {
    if x.abs() > ROUGH || x.abs() < MIDDLE && s > BAGS.0 && s < BAGS.1 { Ground::Gravel } else { Ground::Road }
}

// -------------------------------------------------------------------- World

/// Metal gives way this fast, in meters a step.
const LET_OUT: f32 = 0.1;
/// How much the belt adds to the speed of a car (m/s^2), and to that of a ball that is slower than the belt.
pub(crate) const HELPS: f32 = 5.0;
pub(crate) const CARRIES: f32 = 14.0;
/// A case takes this share of the speed of a car, and of a ball.
const HEAVY: (f32, f32) = (0.22, 0.35);
/// Passing a case closer than this (m) and so much faster (m/s) pays.
const CLOSE: (f32, f32) = (0.6, 20.0);
/// How fast the blast moves an ordinary car aside (m/s), and how hard it pushes a ball (m/s^2).
const GUST: (f32, f32) = (3.0, 12.0);
/// Steps from touching down to lifting off. Whoever is this fast between the wheels right then is a wingman.
const ON_GROUND: u32 = 1029;
const WINGMAN: f32 = 55.0;
/// A wheel sends a ball off this fast (m/s).
pub(crate) const KICKS: f32 = 75.0;

/// The cases that are in the way at this step.
fn cases(tick: u32) -> impl Iterator<Item = (usize, Thing)> {
    (0..CASES).map(move |i| (i, case(i, tick))).filter(|c| c.1.y < CLEARS)
}

/// The same for the wheels, on or just over the runway.
fn low_wheels(tick: u32) -> impl Iterator<Item = Thing> {
    wheels(since_touch(tick)).into_iter().filter(|w| w.y < 6.0)
}

fn things(tick: u32) -> impl Iterator<Item = Thing> {
    cases(tick).map(|c| c.1).chain(low_wheels(tick))
}

/// What the bot should keep clear of on its way from `s` at this speed, and how fast that moves down the road.
pub(crate) fn in_way(s: f32, speed: f32, way: f32, tick: u32) -> impl Iterator<Item = (Block, f32)> {
    let block = |t: Thing| (t.x, t.s, t.half_width, t.half_length);
    let near = move |t: &Thing| (-40.0..260.0).contains(&((t.s - s) * way));
    let rides = (0..CASES).filter_map(move |i| {
        let (c, left) = (case(i, tick), ROUND - rode(i, tick));
        // One that is about to be let down is there by the time somebody else is.
        let next = Thing { s: BELT.0 - left as f32 * (SLATS / TICK_RATE as f32), ..c };
        let c = if left < 2 * TICK_RATE && s < BELT.0 { next } else { c };
        (left > LOWERS || c.s < BELT.0).then_some(c)
    });
    let rolls = wheels(since_touch(tick)).into_iter().enumerate().filter(move |(i, w)| {
        // Only if it is down by the time it gets there, or they get to it.
        let when = ((s - w.s) / (ROLLS - speed * way)).clamp(0.0, 5.0);
        w.s + ROLLS * when > 2200.0 && wheel_height(*i == 2, w.s + ROLLS * when) < 4.0
    });
    rides.filter(near).map(move |c| (block(c), SLATS)).chain(rolls.map(|w| w.1).filter(near).map(move |w| (block(w), ROLLS)))
}

impl World {
    /// The clock of whatever moves here, at this step of the world. It goes by the green light, which comes seven seconds
    /// earlier without an introduction, so that a ranked round alone meets the same jet as a match.
    pub fn beat(&self, tick: u32) -> u32 {
        // The light never comes later than in a match.
        tick + GO_TICK.saturating_sub(self.go)
    }

    /// Takes the traffic out of the middle of the road.
    pub(crate) fn open_airport(&mut self) {
        self.keep_traffic(|v| v.x.abs() > MIDDLE);
        self.quarry = Some(quarry::Flight::default());
        self.hold_traffic(GRID + 30.0, GRID - ROW - 14.0);
        self.refresh_ahead();
    }

    /// The player's car among all that moves here, after a step that began at `before`.
    pub(crate) fn meet_airport(&mut self, before: f32, events: &mut Vec<Event>) {
        if self.road != Road::FinalApproach || self.car.fall.y < 0.0 {
            return;
        }
        let (spec, tick) = (self.car.kind.spec(), self.beat(self.tick));
        let (half_width, half_length) = self.car.extent(&spec);
        let size = (half_width, spec.height, half_length);
        let grounded = self.car.fall.y < self.road.floor(self.car.x, self.car.s) + 0.05;
        if grounded && on_belt(self.car.x, self.car.s) && self.car.speed > 1.0 && self.car.velocity_s() > 0.0 && self.car.speed < spec.boost_top_speed {
            self.car.speed = (self.car.speed + HELPS * DT).min(spec.boost_top_speed);
        }
        let wind = wind(self.car.s, tick);
        if wind > 0.0 {
            // It moves the car and not its tires, so nobody spins, and whoever stands stays where they are.
            let light = (1.4 / spec.mass).sqrt().clamp(0.6, 1.35);
            self.car.x += GUST.0 * light * wind * (self.car.speed.abs() / 30.0).min(1.0) * DT;
        }
        for (i, c) in cases(tick) {
            let (at, on) = ((self.car.x, self.car.fall.y, self.car.s), self.car.velocity_s());
            let gap = (at.0 - c.x).abs() - c.half_width - half_width;
            let passed = before < case(i, tick.saturating_sub(1)).s && at.2 >= c.s && at.1 < c.y + c.high;
            if passed && (0.0..CLOSE.0).contains(&gap) && on - SLATS > CLOSE.1 && self.touched <= 0.0 {
                self.perform(Trick::CarryOn, 100.0, events);
            }
            if let Some((depth, side)) = c.holds(at, size) {
                self.car.x += side * depth.min(LET_OUT);
                if self.touched <= 0.0 {
                    if on > SLATS {
                        self.slow_down(HEAVY.0);
                    }
                    events.push(Event::Bump(5.0));
                }
                self.miss_out();
            }
        }
        if tick % ROUND == (LANDS + ON_GROUND) % ROUND {
            let [_, main, nose] = wheels(since_touch(tick));
            let room = main.s + main.half_length + half_length..nose.s - nose.half_length - half_length;
            let between = self.car.x.abs() < TRACK - main.half_width && room.contains(&self.car.s);
            if between && self.car.velocity_s() > WINGMAN {
                self.perform(Trick::Wingman, 400.0, events);
            }
        }
        if self.invulnerable > 0.0 {
            return;
        }
        for w in low_wheels(tick) {
            let Some((depth, side)) = w.holds((self.car.x, self.car.fall.y, self.car.s), size) else { continue };
            self.car.x += side * depth.min(LET_OUT);
            if self.touched <= 0.0 {
                self.roll_along_with_jet(spec.top_speed);
                events.push(Event::Bump(6.0));
            }
            self.miss_out();
        }
    }

    /// What a wheel of the jet does to the speed of the car. It takes along whoever goes its way.
    fn roll_along_with_jet(&mut self, top: f32) {
        let on = self.car.velocity_s();
        if on > ROLLS {
            return self.slow_down((1.0 - ROLLS / on).min(0.15));
        }
        // Whoever hardly moves is left behind: the server takes a bigger jump in speed for a deadly crash. And whoever
        // points elsewhere would only slide, and turn over.
        if on < 8.0 || wrap(self.car.heading()).abs() > 0.2 || self.car.is_overturned() {
            return self.slow_down(0.3);
        }
        let mut body = self.car.body();
        body.vs = body.vs.max(ROLLS.min(top));
        self.car.take(&body);
    }

    /// Cars without a driver don't stay under a case or a wheel either.
    pub(crate) fn keep_loose_aside(&mut self) {
        if self.road != Road::FinalApproach {
            return;
        }
        let all: Vec<Thing> = things(self.beat(self.tick)).collect();
        for l in self.loose.iter_mut().filter(|l| !l.is_gone()) {
            let high = self.traffic.vehicles[l.vehicle as usize].kind.size().1;
            let b = &mut l.body;
            let (wide, long) = b.span();
            for t in &all {
                let Some((depth, side)) = t.holds((b.x, b.y, b.s), (wide, high, long)) else { continue };
                b.x += side * depth.min(LET_OUT);
                if b.vx * side < 0.0 {
                    b.vx = 0.0;
                }
            }
        }
    }
}

/// People step aside, too.
pub(crate) fn keep_aside(w: &mut Walker, tick: u32) {
    for t in things(tick) {
        if let Some((depth, side)) = t.holds((w.x, w.y, w.s), (GIRTH, 1.8, GIRTH)) {
            w.x += side * depth.min(LET_OUT);
            w.vx = 0.0;
        }
    }
}

/// One step of a ball among all that moves here, after it has moved from `before`. Tells how hard it hit any.
pub(crate) fn strike(ball: &mut Ball, before: Vec3, tick: u32) -> f32 {
    if ball.teed {
        return 0.0;
    }
    let mut force = 0.0_f32;
    let blows = wind(ball.pos.s, tick);
    if blows > 0.0 && (!ball.on_ground() || ball.vel.s.abs() > 8.0) {
        ball.vel.x += GUST.1 * blows * DT;
    }
    let aside = |ball: &mut Ball, t: &Thing| {
        let round = (BALL_RADIUS, 2.0 * BALL_RADIUS, BALL_RADIUS);
        let (depth, side) = t.holds((ball.pos.x, ball.pos.y - BALL_RADIUS, ball.pos.s), round)?;
        ball.pos.x += side * depth.min(0.15);
        ball.vel.x = side * (ball.vel.x * side).max(6.0);
        Some(())
    };
    for (i, c) in cases(tick) {
        if aside(ball, &c).is_none() {
            continue;
        }
        // Only the one that runs into its back loses speed, and only once.
        let behind = before.s + BALL_RADIUS <= case(i, tick.saturating_sub(1)).s - c.half_length;
        if behind && ball.vel.s > SLATS {
            force = force.max(ball.vel.s - SLATS);
            ball.vel.s = (ball.vel.s * (1.0 - HEAVY.1)).max(SLATS);
        }
        ball.vel.s = ball.vel.s.max(0.0);
    }
    for w in low_wheels(tick) {
        if aside(ball, &w).is_none() {
            continue;
        }
        // A ball that is already getting away from the wheel is let go.
        let meeting = (ball.vel.s - ROLLS) * (w.s - ball.pos.s).sign();
        if meeting > 0.0 {
            force = force.max(meeting);
            if ball.vel.s < ROLLS {
                (ball.vel.s, ball.vel.y) = (KICKS, 3.0);
            } else {
                ball.vel.s = 60.0;
            }
        }
    }
    force
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROAD: Road = Road::FinalApproach;

    /// A ranked round alone starts earlier than a match. What comes along after the green light is the same in both.
    #[test]
    fn alone_and_in_a_match_the_same_jet_comes() {
        let meets = |match_: bool| {
            let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(ROAD);
            w.keep_traffic(|_| false);
            if match_ {
                w.show_intro();
            }
            while w.phase != Phase::Playing {
                w.step(Input::default(), &mut Vec::new());
            }
            // In the way of a wheel, and later a ball in the way of the other, as it would roll off by itself.
            (w.car.x, w.car.s, w.invulnerable) = (TRACK, 2400.0, 0.0);
            let start = w.tick;
            let mut all = Vec::new();
            for i in 0..ROUND {
                if i == LANDS - GO_TICK - 10 {
                    w.ball = Ball { teed: false, ..Ball::resting_at(-TRACK, TOUCHDOWN + 5.0) };
                }
                let mut events = Vec::new();
                w.step(Input::default(), &mut events);
                let mut ball = w.ball;
                w.roll(&mut ball, &[], 0);
                w.ball = ball;
                all.extend(events.iter().filter(|e| matches!(e, Event::Bump(_))).map(|_| w.tick - start));
            }
            (start, all, w.car.x.to_bits(), w.ball.pos.x.to_bits(), w.ball.pos.s.to_bits())
        };
        let (alone, together) = (meets(false), meets(true));
        assert_eq!((alone.0, together.0), (COUNTDOWN_TICKS, GO_TICK));
        assert!(!alone.1.is_empty() && f32::from_bits(alone.4) > 2550.0, "nothing came: {alone:?}");
        assert_eq!((alone.1, alone.2, alone.3, alone.4), (together.1, together.2, together.3, together.4));
    }
}
