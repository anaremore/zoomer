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
/// The step of a round at which the jet touches down. Most cars get to the runway in a race just before or after
/// that: see `examples/bots.rs`.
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

    #[test]
    fn the_runway_points_the_way_the_start_does() {
        let turn: f32 = (0..30_000).map(|i| ROAD.curvature(i as f32 * 0.1) * 0.1).sum();
        assert!(turn.abs() < 0.005, "{turn}");
    }

    /// Nobody drives in the middle, and nobody is put back there after a crash.
    #[test]
    fn the_middle_belongs_to_the_airport() {
        for (mode, spacing) in [(Mode::Golf, SPACINGS[0]), (Mode::Race, SPACINGS[2])] {
            let mut w = World::with_mode(5, spacing, mode).with_road(ROAD);
            assert!(w.traffic.vehicles.iter().any(|v| !matches!(v.kind, Kind::Own(_))));
            assert!(w.traffic.vehicles.iter().all(|v| matches!(v.kind, Kind::Own(_)) || v.x.abs() > MIDDLE));
            for s in [100.0, 650.0, 1560.0, 2500.0] {
                w.car.s = s;
                w.respawn();
                assert!(w.car.x.abs() > MIDDLE, "back at {} m", w.car.x);
            }
        }
    }

    /// Balls meet the front edge of a roof, its top or its underside, and are never pulled through any of them.
    #[test]
    fn balls_stay_out_of_the_roofs() {
        for deck in DECKS {
            let mut below = 0;
            let mut above = 0;
            for rise in 0..40 {
                for speed in [25.0, 45.0, 70.0, 95.0] {
                    let mut ball = Ball { teed: false, ..Ball::resting_at(0.0, deck.from - 60.0) };
                    ball.vel = Vec3 { x: 0.0, y: rise as f32, s: speed };
                    for _ in 0..20 * TICK_RATE {
                        let was = ball.pos;
                        ball.step(ROAD, DT);
                        let far = (ball.pos.y - was.y).abs().max((ball.pos.s - was.s).abs());
                        assert!(far < 1.0, "{rise} up at {speed} m/s: from {was:?} to {:?}", ball.pos);
                        if ball.pos.s > deck.from && ball.pos.s < deck.to {
                            let (low, high) = (ball.pos.y - BALL_RADIUS, ball.pos.y + BALL_RADIUS);
                            assert!(high < deck.under + 0.01 || low > deck.top - 0.01, "{rise} up at {speed} m/s: {:?} is in the roof", ball.pos);
                            if low > deck.top - 0.01 { above += 1 } else { below += 1 }
                        }
                    }
                }
            }
            assert!(below > 0 && above > 0, "{below} steps below, {above} above");
        }
    }

    /// The bags are there for those who are slow.
    #[test]
    fn a_fast_car_clears_the_luggage() {
        let bags = |speed: f32| {
            let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(ROAD);
            w.phase = Phase::Playing;
            w.keep_traffic(|_| false);
            w.car = Car { x: 0.0, s: 1660.0, speed, gear: 5, ..Car::new(CarKind::Coupe) };
            let mut steps = 0;
            while w.car.s < BAGS.1 + 30.0 {
                w.step(Input { throttle: 1.0, ..Input::default() }, &mut Vec::new());
                steps += u32::from(ground(w.car.x, w.car.s) == Ground::Gravel && w.car.fall.y < 0.05);
            }
            steps
        };
        assert!(bags(30.0) > 0);
        assert_eq!(bags(62.0), 0);
    }

    /// With nobody else on it, and the car standing somewhere at a step.
    fn empty_road(kind: CarKind, (x, s): (f32, f32), tick: u32) -> World {
        let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(ROAD).with_car(kind);
        w.keep_traffic(|_| false);
        w.show_intro();
        (w.phase, w.tick, w.invulnerable) = (Phase::Playing, tick, 0.0);
        w.car = Car { x, s, ..Car::new(kind) };
        w
    }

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

    /// Whoever is beside the middle never meets anything, and there is always room to be.
    #[test]
    fn nothing_leaves_the_middle() {
        let mut worst = f32::MAX;
        for tick in 0..ROUND {
            for t in things(tick) {
                assert!(t.x.abs() + t.half_width < MIDDLE, "{t:?} at step {tick}");
                let taken: Vec<Thing> = things(tick).filter(|o| (o.s - t.s).abs() < o.half_length + t.half_length).collect();
                let left = taken.iter().map(|o| o.x - o.half_width).fold(HALF_ROAD, f32::min) + HALF_ROAD;
                let right = HALF_ROAD - taken.iter().map(|o| o.x + o.half_width).fold(-HALF_ROAD, f32::max);
                worst = worst.min(left.max(right));
            }
            // The stairs are up to a wheel's height only after the jet has left the ground for good.
            for w in wheels(since_touch(tick)) {
                assert!(w.s < 2674.0 || w.y > 4.0, "{w:?} at step {tick}");
            }
        }
        assert!(worst > 5.0, "{worst} m");
        // Each one comes down once a round, and everything starts over.
        assert_eq!(things(7).collect::<Vec<_>>(), things(7 + 3 * ROUND).collect::<Vec<_>>());
        assert_eq!(since_touch(LANDS + ROUND), 0.0);
        assert!(wheels(since_touch(LANDS + ON_GROUND - 1))[0].y == 0.0 && wheels(since_touch(LANDS + ON_GROUND))[0].y > 0.0);
    }

    /// Whatever comes along pushes a car aside, and nothing worse.
    #[test]
    fn a_car_that_stands_in_the_middle_is_safe() {
        for kind in [CarKind::Coupe, CarKind::Bus, CarKind::GolfCart, CarKind::Scooter, CarKind::Rocket] {
            for s in [530.0, 660.0, 800.0, 1140.0, 2330.0, 2500.0, 2610.0] {
                for (x, yaw) in [(-3.0, 0.0), (-1.6, 0.0), (0.0, 0.0), (0.0, 1.5), (1.9, 0.0), (2.0, 3.1)] {
                    let mut w = empty_road(kind, (x, s), 5);
                    w.car.yaw = yaw;
                    let (mut inside, mut events, mut bumps) = (0, Vec::new(), 0);
                    for _ in 0..ROUND {
                        w.step(Input { handbrake: true, ..Input::default() }, &mut events);
                        let (wide, long) = w.car.extent(&kind.spec());
                        let at = (w.car.x, w.car.fall.y, w.car.s);
                        inside = if things(w.tick).any(|t| t.holds(at, (wide, kind.spec().height, long)).is_some()) { inside + 1 } else { 0 };
                        assert!(inside < 72, "{kind:?} from {x}, {s} turned {yaw}: in something for {inside} steps, at {at:?}");
                        assert!(w.foot.is_none() && !w.car.is_overturned(), "{kind:?} from {x}, {s} turned {yaw}");
                    }
                    bumps += events.iter().filter(|e| matches!(e, Event::Bump(_))).count();
                    assert_eq!(w.crashes, 0, "{kind:?} from {x}, {s} turned {yaw}: {events:?}");
                    assert!(bumps < 12, "{kind:?} from {x}, {s} turned {yaw}: {bumps} bumps");
                }
            }
        }
    }

    /// Wherever a ball is left lying, and whatever carries it off, a car can get at it in the end.
    #[test]
    fn no_ball_is_lost() {
        for x in [-10.0, -1.6, 0.0, 1.9, 9.0] {
            for i in 0..148 {
                let from = i as f32 * 20.0;
                let mut w = empty_road(CarKind::Coupe, (9.0, -200.0), 100 + i * 37);
                w.ball = Ball { teed: false, ..Ball::resting_at(x, from) };
                let (mut farthest, mut holed) = (from, false);
                for _ in 0..90 * TICK_RATE {
                    w.tick += 1;
                    let mut ball = w.ball;
                    let was = ball.pos;
                    holed |= w.roll(&mut ball, &[], 0).0 == BallEvent::Holed;
                    if holed {
                        break;
                    }
                    let far = (ball.pos.s - was.s).abs().max((ball.pos.x - was.x).abs());
                    assert!(far < 1.0, "from {x}, {from} it went {far} m in one step to {:?}", ball.pos);
                    // Off the back of the ramp it may roll a little either way, and past the hole back to it.
                    if ball.pos.s < COURSE_LENGTH - 20.0 {
                        farthest = farthest.max(ball.pos.s);
                        assert!(ball.pos.s > farthest - 25.0, "from {x}, {from} back to {}", ball.pos.s);
                    }
                    w.ball = ball;
                }
                let b = w.ball;
                // Against the side of a ramp is fine, too.
                let rests = b.vel.s.abs() < 0.1 && b.pos.y < BALL_RADIUS + 0.2 && b.pos.x.abs() < HALF_ROAD - 0.7 && !on_belt(b.pos.x, b.pos.s);
                assert!(holed || rests, "from {x}, {from} to {b:?}");
            }
        }
    }

    /// The belt carries a ball all the way, and one that a wheel hits flies on to the green.
    #[test]
    fn balls_ride_along() {
        let mut ball = Ball { teed: false, ..Ball::resting_at(0.0, BELT.0 + 5.0) };
        (0..26 * TICK_RATE).for_each(|_| _ = ball.step(ROAD, DT));
        assert!(ball.pos.s > BELT.1 && ball.pos.s < BELT.1 + 40.0, "{ball:?}");
        let mut w = empty_road(CarKind::Coupe, (9.0, 0.0), LANDS);
        w.ball = Ball { teed: false, ..Ball::resting_at(TRACK, TOUCHDOWN + 10.0) };
        for _ in 0..2 * TICK_RATE {
            w.tick += 1;
            let mut ball = w.ball;
            w.roll(&mut ball, &[], 0);
            w.ball = ball;
        }
        assert!(w.ball.vel.s > 60.0 && w.ball.pos.x > TRACK + 1.0, "{:?}", w.ball);
        let teed = Ball::resting_at(TRACK, TOUCHDOWN + 90.0);
        let mut ball = teed;
        (LANDS..LANDS + 3 * TICK_RATE).for_each(|t| _ = strike(&mut ball, teed.pos, t));
        assert_eq!(ball.pos, teed.pos);
    }

    #[test]
    fn a_wingman_is_paid_once() {
        let stunts = |x: f32, back: f32| {
            let lift = LANDS + ON_GROUND;
            let main = wheels(since_touch(lift))[0].s;
            let mut w = empty_road(CarKind::Coupe, (x, main + back - ROLLS), lift - TICK_RATE);
            (w.car.speed, w.car.gear) = (ROLLS, 5);
            let mut events = Vec::new();
            for _ in 0..2 * TICK_RATE {
                // On rails, as nobody steers here.
                (w.car.x, w.car.speed) = (x, ROLLS);
                w.step(Input { throttle: 1.0, ..Input::default() }, &mut events);
            }
            events.iter().filter(|e| matches!(e, Event::Stunt(Trick::Wingman, _))).count()
        };
        assert_eq!(stunts(0.0, 11.0), 1);
        assert_eq!(stunts(5.55, 11.0), 0);
        assert_eq!(stunts(0.0, -11.0), 0);
    }

    /// Close past a case pays, and running into one costs some speed and no more.
    #[test]
    fn cases_pay_and_cost() {
        let drive = |x: f32| {
            let tick = 2 * TICK_RATE;
            let c = case(0, tick);
            let mut w = empty_road(CarKind::Coupe, (x, c.s - 12.0), tick);
            (w.car.speed, w.car.gear) = (50.0, 4);
            let mut events = Vec::new();
            (0..TICK_RATE / 2).for_each(|_| w.step(Input { throttle: 1.0, ..Input::default() }, &mut events));
            (events.iter().filter(|e| matches!(e, Event::Stunt(Trick::CarryOn, _))).count(), w.car.speed, w.crashes)
        };
        let beside = -BESIDE + 0.8 + CarKind::Coupe.spec().half_width;
        let (close, far, hit) = (drive(beside + 0.3), drive(beside + 1.5), drive(-BESIDE));
        assert!(close.0 == 1 && far.0 == 0 && hit.0 == 0, "{close:?} {far:?} {hit:?}");
        assert!(close.1 > 50.0 && hit.1 > 35.0 && hit.1 < 45.0 && hit.2 == 0, "{close:?} {hit:?}");
    }

    /// Two meters to the right at most, and nothing for whoever stands.
    #[test]
    fn the_blast_moves_a_car_aside() {
        let drifts = |kind: CarKind, speed: f32| {
            let mut w = empty_road(kind, (0.0, BLAST.0 - 5.0), CALM - 4 * TICK_RATE);
            w.car.speed = speed;
            w.car.gear = 5;
            let time = if speed > 0.0 { 50.0 / speed } else { 2.0 };
            (0..(time * TICK_RATE as f32) as u32).for_each(|_| w.step(Input { throttle: 0.5, ..Input::default() }, &mut Vec::new()));
            w.car.x
        };
        let coupe = drifts(CarKind::Coupe, 72.0);
        assert!((0.8..2.0).contains(&coupe), "{coupe} m");
        assert!(drifts(CarKind::Bus, 40.0) < 2.5);
        assert!(wind(1140.0, BLOWS) == 0.0 && wind(1140.0, BLOWS + 60) == 1.0 && wind(BLAST.0, BLOWS + 60) == 0.0 && spool(BLOWS) == 1.0);
    }

    /// A wheel takes along whoever goes its way, slows down whoever is faster or comes towards it, and wrecks nobody.
    #[test]
    fn a_wheel_changes_the_speed() {
        // The speed down the road right after the first wheel, how often that was felt, and where the car is then.
        let after = |kind: CarKind, speed: f32, yaw: f32| {
            let main = wheels(since_touch(LANDS + TICK_RATE))[1].s;
            let gap = 8.0 * (ROLLS - speed * yaw.cosine()).sign();
            let mut w = empty_road(kind, (TRACK + 0.3, main + gap), LANDS + TICK_RATE);
            (w.car.speed, w.car.yaw, w.car.gear) = (speed, yaw, 4);
            let mut events = Vec::new();
            for _ in 0..TICK_RATE / 2 {
                w.step(Input { throttle: 0.6, ..Input::default() }, &mut events);
            }
            assert!(w.crashes == 0 && w.foot.is_none(), "{kind:?} at {speed}: {events:?}");
            assert!(w.car.x > TRACK + 1.0, "{kind:?} at {speed} is at {} m", w.car.x);
            (w.car.velocity_s(), events.iter().filter(|e| matches!(e, Event::Bump(_))).count())
        };
        let (slow, cart) = (after(CarKind::Coupe, 45.0, 0.0), after(CarKind::GolfCart, 40.0, 0.0));
        assert!(slow.0 > 62.0 && slow.0 < 71.0 && slow.1 == 1, "{slow:?}");
        assert!(cart.0 > 50.0 && cart.0 <= CarKind::GolfCart.spec().top_speed + 0.5 && cart.1 == 1, "{cart:?}");
        let (fast, oncoming) = (after(CarKind::Coupe, 90.0, 0.0), after(CarKind::Coupe, 40.0, std::f32::consts::PI));
        assert!(fast.0 > 65.0 && fast.0 < 80.0 && fast.1 == 1, "{fast:?}");
        assert!(oncoming.0 < -20.0 && oncoming.0 > -36.0 && oncoming.1 == 1, "{oncoming:?}");
    }

    /// Also whoever is slow or just turning is not wrecked, turned over or thrown off, and nobody is sent off so
    /// suddenly that the server would think they had died.
    #[test]
    fn a_wheel_wrecks_nobody() {
        let (tick, mut felt) = (LANDS + TICK_RATE, 0);
        for kind in CarKind::EVERY {
            for speed in [4.0, 7.9, 8.1, 10.0, 20.0, 45.0] {
                for yaw in [0.0, 0.15, -0.15, 0.19, -0.19, 0.3, -0.3] {
                    for (wheel, x) in [(1, TRACK + 0.3), (2, 0.2)] {
                        let mut w = empty_road(kind, (x, wheels(since_touch(tick))[wheel].s + 10.0), tick);
                        (w.car.speed, w.car.yaw, w.car.gear) = (speed, yaw, 3);
                        let (mut events, mut jump) = (Vec::new(), 0.0_f32);
                        for _ in 0..TICK_RATE {
                            let was = w.car.velocity_s();
                            w.step(Input { throttle: 0.6, ..Input::default() }, &mut events);
                            jump = jump.max(w.car.velocity_s() - was);
                        }
                        if !events.iter().any(|e| matches!(e, Event::Bump(_))) {
                            continue;
                        }
                        felt += 1;
                        let safe = w.crashes == 0 && w.foot.is_none() && !w.car.is_overturned();
                        assert!(safe && jump < 63.0, "{kind:?} at {speed} turned {yaw}, wheel {wheel}: {jump} m/s at once, {events:?}");
                    }
                }
            }
        }
        assert!(felt > 1000, "only {felt} were hit");
    }

    /// Neither a wreck nor somebody on foot stays under a wheel.
    #[test]
    fn wrecks_and_people_are_eased_aside() {
        for x in [-2.2, 0.0, 1.8] {
            let mut w = empty_road(CarKind::Coupe, (9.0, 2380.0), LANDS - TICK_RATE);
            let own = w.own(1);
            let body = Body { x, s: 2400.0, yaw: 0.0, vx: 0.0, vs: 0.0, spin: 0.0, ..w.car.body() };
            w.put(Loose { vehicle: own, body, rise: 0.0, roll: 0.0, roll_speed: 0.0, wrecked: Some(0.0), accel: 0.0, aim: x, empty: Some(Empty::default()) });
            let mut walker = Walker::at(x, 2420.0, 0.0);
            let mut inside = 0;
            for _ in 0..5 * TICK_RATE {
                w.step(Input::default(), &mut Vec::new());
                keep_aside(&mut walker, w.tick);
                let b = w.vehicle(own as usize).unwrap();
                let caught = low_wheels(w.tick).any(|t| {
                    t.holds((walker.x, 0.0, walker.s), (GIRTH, 1.8, GIRTH)).is_some() || t.holds((b.x, b.y, b.s), (b.half_width, 1.4, b.half_length)).is_some()
                });
                inside += u32::from(caught);
            }
            assert!(inside < 72, "from {x} m: {inside} steps");
            assert!((walker.s - 2420.0).abs() < 0.1 && walker.x.abs() < 4.0);
        }
    }
}
