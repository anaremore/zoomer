//! Divot Downs: a dirt oval, driven three times round to the left. That is the Long Game, `Road::DivotDowns`. In the Short Game,
//! `Road::ShortGame`, every lap leaves the back straight and goes through the middle instead, over its jumps. Each is a road of
//! its own, so that a race is always on one of them.
//!
//! It is as long as every other course, only that its bends come round again: `s` goes on through all the laps, and the
//! same place a lap later is a different `s`. Whatever minds who is close by has to ask `Road::near`.
//!
//! Many wheels have packed a dark line into the clay. Beside it the dirt is loose. The line stays where it is, as
//! ground that changes would have to be the same for everybody.
//!
//! # The Short Game
//!
//! The way through the middle is a stretch of road with numbers of its own, far past the end of the oval: `SHORT` more
//! than what the oval would have there. So its bends, walls and jumps are found by `s` like those of any road. It
//! begins and ends right beside the oval and parallel to it, where the inner barrier is open. There a place has both
//! numbers, and one becomes the other by adding to `x` and `s`, with nothing else to change: see `Road::settle`.
//!
//! In there `s` says nothing about who is ahead. That is what `Road::progress` is for.

use crate::{Ground, HALF_ROAD, Road, World, exact::Exact, quarry};

/// Once round, along the middle.
pub const LAP: f32 = 1000.0;
/// How far the middle of a turn is from its own middle, at its tightest.
const RADIUS: f32 = 62.0;
/// Half a turn round, as long as it takes with the easing at both ends: see `EASE` in `road.rs`. Both ends of the lap meet
/// only if it is exactly that, and the two straights are of the same length.
const TURN: f32 = std::f32::consts::PI * RADIUS + 45.0;
/// From the line to the first turn.
const FIRST: f32 = 118.0;
pub const BENDS: [(f32, f32, f32); 2] = [(FIRST, FIRST + TURN, -RADIUS), (FIRST + LAP / 2.0, FIRST + LAP / 2.0 + TURN, -RADIUS)];
/// The front row, right before the line: the lamps hang from the arch over it.
pub const GRID: f32 = -22.0;

/// Where the packed line runs: its middle in a turn and on a straight, and half its width.
const LOW: f32 = -6.5;
const STRAIGHT: f32 = -1.0;
const WIDE: f32 = 4.5;
/// The same on the short way.
const NARROW: f32 = 3.2;
const HIGH: f32 = 2.2;
/// The turns of the oval rise to the outside, this much with every meter from the inner edge. That is level, so that both
/// ends of the short way fit. They begin to rise this far before the turn, and take that long.
const STEEP: f32 = 0.12;
const BEFORE: f32 = 25.0;
const LEANS: f32 = 60.0;

// ---------------------------------------------------------- The Short Game

/// Its numbers are this much higher than those of the oval beside its beginning.
pub const SHORT: f32 = 5000.0;
/// Everything from here on is on it. The oval ends at 3500, and one can come onto the short way backwards from the first lap.
const FROM: f32 = 4000.0;
/// Where it leaves the oval, and where it comes back to it a lap later. From here on places on it are counted in meters from
/// the first of these.
pub const FORK: f32 = 380.0;
pub const JOIN: f32 = 76.0;
/// Half as wide as it is, and how far its middle is from that of the oval at both ends.
pub const HALF: f32 = 4.5;
pub const ASIDE: f32 = HALF_ROAD + HALF + BETWEEN;
/// Room for the barrier between the two, where they run side by side.
pub const BETWEEN: f32 = 0.4;
/// How long it is, and where it crosses the finish line. Both are such that its end meets the oval to the centimeter.
pub const LONG: f32 = 492.6137;
pub const LINE: f32 = 415.9992;
/// One lap of the Short Game.
pub const AROUND: f32 = FORK - JOIN + LONG;
/// What takes `s` from its end to the oval.
const ON: f32 = LAP + JOIN - FORK - LONG - SHORT;
/// To the left and to the right, half a turn to the left, and to the right and to the left.
pub const TWISTS: [(f32, f32, f32); 5] =
    [(24.0, 58.0, -70.0), (58.0, 92.0, 70.0), (192.0, 320.852, -36.55857), (408.614, 438.614, 70.0), (438.614, 468.614, -70.0)];
const EASE: f32 = 14.0;

/// The barrier between the two begins this far after the fork, and ends this far before they join. Up to there both are
/// straight, and one may be on either side of where it will be.
pub const OPEN: f32 = 24.0;
/// How far everybody has to be to the side of where that barrier begins, so that nobody runs into its end.
const ROOM: f32 = 2.0;
/// The inner barrier of the oval goes back over this stretch before the fork, and comes forward again up to here.
const WIDENS: f32 = 336.0;
const CLOSED: f32 = 116.0;
/// The outer one comes over from here on, and takes everybody off the oval.
pub const NARROWS: f32 = 290.0;
/// Nobody gets to the oval between there and the grid. In the middle of that it is back to its own barriers.
const GONE: f32 = 670.0;
/// So far behind the line it is closed.
pub const BEHIND: f32 = 70.0;
/// Whoever is on foot and whatever nobody drives goes on this far in its old numbers, so that walking around a car that
/// stands right there changes nothing.
pub(crate) const STAYS: f32 = 15.0;
/// The oval is straight for this far on the far side of both ends.
const BESIDE: f32 = 22.0;

/// One place on the way up and down: where it is, how high, and how steep before and after it.
type Knot = (f32, f32, f32, f32);

const fn knot(t: f32, high: f32, before: f32, after: f32) -> Knot {
    (t, high, before, after)
}

/// The jumps, each as high at every place across. Between two of these the ground follows a smooth curve.
pub const KNOTS: [Knot; 13] = [
    // The table top.
    knot(144.0, 0.0, 0.0, 0.0),
    knot(161.8, 2.4, 0.2, 0.0),
    knot(175.8, 2.4, 0.0, -0.2),
    knot(187.8, 0.0, 0.0, 0.0),
    // The double.
    knot(325.0, 0.0, 0.0, 0.0),
    knot(333.0, 1.3, 0.22, -0.3),
    knot(338.0, 0.1, 0.0, 0.0),
    knot(343.0, 1.3, 0.2, -0.1),
    knot(352.0, 0.0, 0.0, 0.0),
    // The Big Divot.
    knot(356.0, 0.0, 0.0, 0.0),
    knot(374.0, 2.9, 0.2, 0.0),
    knot(391.0, 2.9, 0.0, -0.2),
    knot(405.0, 0.0, 0.0, 0.0),
];
/// Up from here a lip is as steep as that.
const KICKS: f32 = 0.1;
/// The whoops before that: where they are, how many, and how high.
pub const WHOOPS: (f32, f32) = (93.0, 140.0);
const MANY: f32 = 7.0;
const WHOOP: f32 = 0.75;
/// The bank on the outside of the half turn: how high, and where it begins across the way.
const BERM: f32 = 1.6;
const FOOT: f32 = -1.0;
/// Dirt gives way under whoever comes down faster than this, m/s, and takes this much speed for every m/s more. Springs
/// that are made for it swallow that. That is why the middle is for dirt bikes, and a car is quicker on the oval.
const SINKS: (f32, f32) = (2.5, 1.3);
/// Even those bottom out from here on, as when a jump is too short and ends against the face of the next one.
const BOTTOMS: (f32, f32) = (7.5, 1.5);
/// Of the speed, in one landing.
const MOST_LOST: f32 = 0.25;
/// It takes this long to get there.
const RISES: f32 = 16.0;

/// Which lap it is on the short way, and how far along that one is. None on the oval.
pub fn short(s: f32) -> Option<(f32, f32)> {
    if s < FROM {
        return None;
    }
    let on = s - SHORT - FORK;
    let lap = ((on + LAP / 4.0) / LAP).floor();
    Some((lap, on - lap * LAP))
}

/// Whether there is a short way there, on one of the laps. Whoever backs out of the first one is on the lap before that.
pub(crate) fn is_short(s: f32) -> bool {
    short(s).is_some_and(|(lap, t)| (-1.0..3.0).contains(&lap) && (-BESIDE..=LONG + BESIDE).contains(&t))
}

/// How sharply the short way turns: see `Road::curvature`.
pub(crate) fn curvature(t: f32) -> f32 {
    let on = TWISTS.iter().find(|b| t > b.0 && t < b.1);
    on.map_or(0.0, |&(start, end, radius)| {
        let t = ((t - start).min(end - t) / EASE).min(1.0);
        t * t * (3.0 - 2.0 * t) / radius
    })
}

/// How high the jumps are at a place on the short way, and how steep.
fn jumps(t: f32) -> (f32, f32) {
    if t > WHOOPS.0 && t < WHOOPS.1 {
        let each = std::f32::consts::TAU * MANY / (WHOOPS.1 - WHOOPS.0);
        let (sin, cos) = ((t - WHOOPS.0) * each).sine_cosine();
        return (WHOOP / 2.0 * (1.0 - cos), WHOOP / 2.0 * each * sin);
    }
    let Some(i) = KNOTS.iter().position(|k| t <= k.0).filter(|i| *i > 0) else { return (0.0, 0.0) };
    let ((from, low, _, up), (to, high, down, _)) = (KNOTS[i - 1], KNOTS[i]);
    let long = to - from;
    let u = (t - from) / long;
    let (up, down, rise) = (up * long, down * long, high - low);
    // The cubic curve with these heights and slopes at both ends.
    let (b, c) = (3.0 * rise - 2.0 * up - down, up + down - 2.0 * rise);
    (low + u * (up + u * (b + u * c)), (up + u * (2.0 * b + u * 3.0 * c)) / long)
}

/// How much there is of something that begins and ends there, 0..1, and how much more with every meter.
fn eased(at: f32, (start, end): (f32, f32), long: f32) -> (f32, f32) {
    let (from, left) = ((at - start) / long, (end - at) / long);
    let u = from.min(left).clamp(0.0, 1.0);
    (u * u * (3.0 - 2.0 * u), 6.0 * u * (1.0 - u) / long * if from < left { 1.0 } else { -1.0 })
}

/// How much of the bank there is on the short way.
fn banked(t: f32) -> (f32, f32) {
    eased(t, (TWISTS[2].0, TWISTS[2].1), RISES)
}

/// How high the oval is there, how steep across, and how steep along.
fn turn(x: f32, s: f32) -> (f32, f32, f32) {
    // Both turns are alike, half a lap apart.
    let (share, more) = eased(s.wrapped(LAP / 2.0), (FIRST - BEFORE, FIRST + TURN + BEFORE), LEANS);
    let out = (x + HALF_ROAD).clamp(0.0, 2.0 * HALF_ROAD);
    let on = out > 0.0 && out < 2.0 * HALF_ROAD;
    (STEEP * out * share, if on { STEEP * share } else { 0.0 }, STEEP * out * more)
}

/// How high the bank is there, how steep across, and how steep along.
fn berm(x: f32, t: f32) -> (f32, f32, f32) {
    let (share, turns) = banked(t);
    if x <= FOOT || share <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let wide = HALF - FOOT;
    let up = (x - FOOT) / wide;
    (BERM * up * up * share, 2.0 * BERM * up / wide * share, BERM * up * up * turns)
}

pub(crate) fn floor(x: f32, s: f32) -> f32 {
    short(s).map_or_else(|| turn(x, s).0, |(_, t)| jumps(t).0 + berm(x, t).0)
}

/// How steep that is, across and along.
pub(crate) fn slope(x: f32, s: f32) -> (f32, f32) {
    let Some((_, t)) = short(s) else {
        let (_, across, along) = turn(x, s);
        return (across, along);
    };
    let (_, across, along) = berm(x, t);
    (across, along + jumps(t).1)
}

/// How fast somebody goes on after a landing as hard as that.
pub(crate) fn sinks_in(speed: f32, met: f32, springy: f32) -> f32 {
    let lost = |(from, each): (f32, f32)| (met - from).max(0.0) * each;
    let lost = lost(SINKS) * (1.0 - springy) + lost(BOTTOMS) * springy;
    speed - lost.min(speed.max(0.0) * MOST_LOST)
}

/// Whether there is anything but level ground closer than this.
pub(crate) fn is_uneven(s: f32, reach: f32) -> bool {
    let (at, from, to) = match short(s) {
        Some((_, t)) => (t, WHOOPS.0, KNOTS[KNOTS.len() - 1].0),
        None => (s.wrapped(LAP / 2.0), FIRST - BEFORE, FIRST + TURN + BEFORE),
    };
    at > from - reach && at < to + reach
}

/// The lip that whatever went from one of these places to the other has just left.
pub(crate) fn over_lip(from: f32, to: f32) -> Option<f32> {
    let ((_, a), (_, b)) = (short(from)?, short(to)?);
    KNOTS.iter().find(|k| k.2 > KICKS && a <= k.0 && b > k.0).map(|k| from + (k.0 - a))
}

/// The barrier on one side in the Short Game: how far from the middle, and how much further with every meter. On the oval alone
/// both stand still.
pub(crate) fn wall(side: f32, s: f32) -> (f32, f32) {
    // Both barriers of the wedge between the two ways run together to nothing.
    let wedge = |left: f32, way: f32| if left < OPEN { (ROOM * (1.0 - left / OPEN), way * ROOM / OPEN) } else { (0.0, 0.0) };
    if let Some((_, t)) = short(s) {
        let (more, way) = match () {
            _ if side < 0.0 => (0.0, 0.0),
            _ if t < LONG / 2.0 => wedge(t.max(0.0), -1.0),
            _ => wedge((LONG - t).max(0.0), 1.0),
        };
        return (HALF + more, way);
    }
    let p = s.wrapped(LAP);
    if side > 0.0 {
        // It leads everybody over to the left, and goes on as that of the short way.
        let (long, over) = (FORK - NARROWS, HALF_ROAD + ASIDE - HALF - ROOM);
        return match p {
            p if p > NARROWS && p <= FORK => (HALF_ROAD - over * (p - NARROWS) / long, -over / long),
            p if p > FORK && p < GONE => {
                let (more, way) = wedge(p - FORK, -1.0);
                (HALF - ASIDE + more, way)
            }
            _ => (HALF_ROAD, 0.0),
        };
    }
    let wide = ASIDE + HALF - HALF_ROAD;
    let (more, way) = match p {
        p if p > WIDENS && p <= FORK => (wide * (p - WIDENS) / (FORK - WIDENS), wide / (FORK - WIDENS)),
        p if p > FORK && p < GONE => (wide, 0.0),
        p if p > JOIN - OPEN && p < JOIN => wedge(JOIN - p, 1.0),
        p if (JOIN..CLOSED).contains(&p) => (wide * (CLOSED - p) / (CLOSED - JOIN), -wide / (CLOSED - JOIN)),
        _ => (0.0, 0.0),
    };
    (HALF_ROAD + more, way)
}

/// Keeps `s` where there is a road in the Short Game: behind the grid the oval is closed, up to where everybody leaves it.
pub(crate) fn hold(s: f32) -> f32 {
    if short(s).is_some() {
        return s;
    }
    let p = s.wrapped(LAP);
    let s = match p {
        p if p > FORK + OPEN && p < GONE => s - (p - FORK - OPEN),
        p if (GONE..LAP - BEHIND).contains(&p) => s + (LAP - BEHIND - p),
        _ => s,
    };
    s.min(crate::COURSE_LENGTH + 500.0)
}

/// How far somebody has come over all laps, on whichever way: see `Road::progress`.
pub(crate) fn progress(s: f32) -> f32 {
    let Some((lap, t)) = short(s) else { return s };
    let done = lap * LAP;
    if t < 0.0 {
        done + FORK + t
    } else if t < LINE {
        // Not over the line by a rounding.
        (done + FORK + t * (LAP - FORK) / LINE).min((done + LAP).next_down())
    } else {
        done + LAP + (t - LINE) * JOIN / (LONG - LINE)
    }
}

/// The place on the way that somebody is on who has come this far.
pub(crate) fn back_to(progress: f32, s: f32) -> f32 {
    let Some((lap, _)) = short(s) else { return progress };
    let on = progress - lap * LAP;
    let t = if on < LAP { (on - FORK) * LINE / (LAP - FORK) } else { LINE + (on - LAP) * (LONG - LINE) / JOIN };
    s + (t - short(s).map_or(0.0, |s| s.1))
}

/// See `Road::settle`.
pub(crate) fn settle(x: f32, s: f32, late: f32) -> (f32, f32) {
    match short(s) {
        Some((_, t)) if t < -late => (x - ASIDE, s - SHORT),
        Some((_, t)) if t > LONG + late => (x - ASIDE, s + ON),
        None if x < -HALF_ROAD && x > -ASIDE - HALF - 1.0 => {
            let p = s.wrapped(LAP);
            if p > FORK + late && p < FORK + OPEN {
                (x + ASIDE, s + SHORT)
            } else if p < JOIN - late && p > JOIN - OPEN {
                (x + ASIDE, s - ON)
            } else {
                (x, s)
            }
        }
        _ => (x, s),
    }
}

/// See `Road::near`.
pub(crate) fn near(x: f32, s: f32, to: f32) -> (f32, f32) {
    let (x, s) = match (short(s), short(to)) {
        (Some((_, t)), None) if t < OPEN => (x - ASIDE, s - SHORT),
        (Some((_, t)), None) if t > LONG - OPEN => (x - ASIDE, s + ON),
        (None, Some(_)) => match s.wrapped(LAP) {
            p if p > FORK - BESIDE && p < FORK + OPEN => (x + ASIDE, s + SHORT),
            p if p > JOIN - OPEN && p < JOIN + BESIDE => (x + ASIDE, s - ON),
            _ => return (x, s),
        },
        (Some(_), None) => return (x, s),
        _ => (x, s),
    };
    (x, to + (s - to + LAP / 2.0).wrapped(LAP) - LAP / 2.0)
}

/// See `Road::between`.
pub(crate) fn between(a: f32, b: f32) -> f32 {
    let (way, oval) = match (short(a), short(b)) {
        (Some((_, t)), None) => ((a, t), b),
        (None, Some((_, t))) => ((b, t), a),
        _ => return (a - b).abs(),
    };
    let (s, t) = way;
    // How far each of them is past an end. Where there is no barrier yet, one gets across beside it.
    let through = |on: f32, off: f32| if on.min(off) < OPEN { (on - off).abs() } else { on + off };
    let fork = through(t, oval - (s - t - SHORT));
    let join = through(LONG - t, s - t + LONG + ON - oval);
    fork.min(join)
}

/// Where somebody gets to who goes on this far from here, in the Short Game or not.
pub fn onward(s: f32, far: f32, takes: bool) -> f32 {
    match short(s) {
        Some((_, t)) if t + far > LONG => s + far + ON,
        None if takes && (0.0..=far).contains(&(FORK - s.wrapped(LAP))) => s + far + SHORT,
        _ => s + far,
    }
}

/// The shortest way there can be from here to the end, or a little less: on the inside of every turn, and with the short
/// way on every lap.
pub fn least_way(s: f32) -> f32 {
    const TURNS: f32 = 0.86;
    const MIDDLE: f32 = 0.66;
    let way = |progress: f32| {
        let lap = (progress / LAP).floor();
        let p = progress - lap * LAP;
        let one = |p: f32| p.min(JOIN) + (p.min(FORK) - JOIN).max(0.0) * TURNS + (p - FORK).max(0.0) * MIDDLE;
        lap * one(LAP) + one(p)
    };
    (way(crate::COURSE_LENGTH) - way(progress(s))).max(0.0)
}

/// How fast somebody may be for the jumps ahead who would not fly past where the ground falls away again. `on` is
/// where they get to from here.
pub(crate) fn dares(on: impl Fn(f32) -> f32, spec: &crate::CarSpec) -> f32 {
    const SEES: f32 = 130.0;
    const BRAKES: f32 = 6.0;
    let mut most = f32::MAX;
    let from = on(0.0);
    let reach = KNOTS.windows(2).filter(|k| k[0].1 <= 0.0 && k[1].2 > KICKS).filter_map(|k| {
        let k = &k[1];
        // With springs for that nobody minds coming down on the face of the next one, only in a bend.
        let bend = TWISTS.iter().find(|b| b.0 > k.0)?.0;
        let end = KNOTS.iter().find(|e| e.0 > k.0 + 20.0 && e.1 <= 0.0)?.0;
        Some((k, if spec.springy() > 0.5 { bend } else { end }))
    });
    for (&(lip, high, kick, _), end) in reach {
        // On which place ahead that is, if any.
        let far = if let Some((_, t)) = short(from) { lip - t } else { lip + FORK - from.wrapped(LAP) };
        if !(0.0..SEES).contains(&far) || !short(on(far)).is_some_and(|(_, t)| (t - lip).abs() < 1.0) {
            continue;
        }
        let lands = |speed: f32| quarry::flight(high, kick * speed * quarry::hop(spec.springy(), 0.0), speed, crate::GRAVITY);
        let speed = (0..20).map(|i| 48.0 - 2.0 * i as f32).find(|v| lands(*v) < end - lip - 2.0).unwrap_or(10.0);
        most = most.min((speed * speed + 2.0 * BRAKES * far).sqrt());
    }
    most
}

/// How far to the right the middle of the packed line is, for a bend as sharp as that.
fn line(curvature: f32) -> f32 {
    STRAIGHT + (LOW - STRAIGHT) * (curvature.abs() * RADIUS).min(1.0)
}

/// Both edges of the packed line there, on one of the two roads.
pub fn packed(road: Road, s: f32) -> (f32, f32) {
    if let Some((_, t)) = short(s) {
        // Everybody goes through the middle of that, and up on the bank in the half turn.
        let middle = HIGH * banked(t).0;
        return (middle - NARROW, middle + NARROW);
    }
    let middle = line(Road::DivotDowns.curvature(s));
    let p = s.wrapped(LAP);
    if road == Road::ShortGame && p > NARROWS && p < GONE {
        let u = ((p - NARROWS) / (FORK - NARROWS)).min(1.0);
        let over = u * u * (3.0 - 2.0 * u);
        let (middle, wide) = (middle + (-ASIDE - middle) * over, WIDE + (NARROW - WIDE) * over);
        return (middle - wide, middle + wide);
    }
    (middle - WIDE, middle + WIDE)
}

pub(crate) fn ground(road: Road, x: f32, s: f32) -> Ground {
    let (from, to) = packed(road, s);
    if x > from && x < to { Ground::Packed } else { Ground::Loose }
}

/// Which time round this is, from 1, and how many there are.
pub fn lap(s: f32) -> (u32, u32) {
    const LAPS: u32 = (crate::COURSE_LENGTH / LAP) as u32;
    (((progress(s).max(0.0) / LAP) as u32 + 1).min(LAPS), LAPS)
}

impl World {
    /// Nobody else drives here.
    pub(crate) fn open_dirt(&mut self) {
        self.keep_traffic(|_| false);
        self.quarry = Some(quarry::Flight::default());
        (self.car.x, self.car.s) = self.road.grid(self.me.into());
        self.refresh_ahead();
    }

    /// Takes the car, and all that it knows about others, from the numbers of one way to those of the other.
    pub(crate) fn change_ways(&mut self) {
        if self.road != Road::ShortGame {
            return;
        }
        let (mut x, mut s) = self.road.settle(self.car.x, self.car.s, if self.foot.is_some() { STAYS } else { 0.0 });
        if self.foot.is_some() && let Some(b) = self.vehicle(self.ride as usize) {
            // Beside their car they are where that is, or they could not get back in.
            let there = near(self.car.x, self.car.s, b.s);
            if short(s).is_some() != short(b.s).is_some() && (there.1 - b.s).abs() < STAYS / 2.0 {
                (x, s) = there;
            }
        }
        if s == self.car.s {
            return;
        }
        (self.car.x, self.car.s) = (x, s);
        if let Some(w) = &mut self.foot {
            (w.x, w.s) = (x, s);
        }
        self.rivals.see_from(self.road, s);
        self.refresh_ahead();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CarKind, Event, Input, Mode, Phase, bot};

    /// Where the middle of the road is after going from one place to another, in the world.
    fn walk((mut x, mut y, mut way): (f64, f64, f64), from: f32, to: f32) -> (f64, f64, f64) {
        let steps = ((to - from) * 40.0) as usize;
        let step = f64::from(to - from) / steps as f64;
        for i in 0..steps {
            let turn = f64::from(Road::ShortGame.curvature((f64::from(from) + (i as f64 + 0.5) * step) as f32)) * step;
            (x, y) = (x + (way + turn / 2.0).sin() * step, y + (way + turn / 2.0).cos() * step);
            way += turn;
        }
        (x, y, way)
    }

    #[test]
    fn both_ways_lead_to_the_same_place_and_count_the_same() {
        let beside = |(x, y, way): (f64, f64, f64)| (x - f64::from(ASIDE) * way.cos(), y + f64::from(ASIDE) * way.sin(), way);
        let start = walk((0.0, 0.0, 0.0), 0.0, FORK);
        let line = walk(beside(start), SHORT + FORK, SHORT + FORK + LINE);
        let end = walk(line, SHORT + FORK + LINE, SHORT + FORK + LONG);
        let join = beside(walk(start, FORK, LAP + JOIN));
        assert!((end.0 - join.0).hypot(end.1 - join.1) < 0.01 && (end.2 - join.2).abs() < 1e-3, "{end:?} {join:?}");
        assert!(line.1.abs() < 0.01, "{line:?}");
        // On and on, with nothing to win at either end.
        for lap in -1..3 {
            let from = SHORT + lap as f32 * LAP + FORK;
            let mut last = progress(from) - 0.01;
            for i in 0..=(LONG * 100.0) as usize {
                let now = progress(from + i as f32 * 0.01);
                assert!(now >= last && now < last + 0.03, "{i} {last} {now}");
                last = now;
            }
            for (s, x) in [(from - 0.01, 0.0), (from + LONG + 0.01, 0.0), (from - SHORT + 0.01, -ASIDE), (from + LONG + ON - 0.01, -ASIDE)] {
                let there = settle(x, s, 0.0);
                assert!(there.1 != s && (progress(there.1) - progress(s)).abs() < 0.03 && settle(there.0, there.1, 0.0) == there, "{s} {there:?}");
                assert!(between(s, there.1) < 0.01 && near(x, s, there.1) == there, "{s} {there:?}");
            }
        }
    }

    /// On a jump, in a whoop, on the bank and next to both ends: whoever crashes there, dies there or has to repair the car
    /// comes on again in the same place, and gets on.
    #[test]
    fn nobody_is_lost_in_the_middle() {
        let places = [-3.0, 2.0, 30.0, 110.0, 166.0, 250.0, 335.0, 380.0, LONG - 12.0, LONG - 1.0];
        let all: Vec<_> = places.into_iter().flat_map(|t| (0..3).map(move |how| (t, how))).collect();
        bot::in_parallel(&all, |&(t, how)| {
            let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(Road::ShortGame).with_car(CarKind::Coupe);
            let mut events = Vec::new();
            if how == 1 {
                // Alone they would begin again, and in a match nobody gets back in without the server.
                w.guide(&[]);
            }
            w.phase = Phase::Playing;
            let (x, s) = settle(0.0, SHORT + LAP + FORK + t, 0.0);
            (w.car.x, w.car.s, w.car.fall.y, w.car.speed) = (x, s, floor(x, s), 15.0);
            match how {
                0 => w.crashed = 1.0,
                1 => w.be_dead(1, &mut events),
                _ => [crate::Part::Left, crate::Part::Engine].into_iter().for_each(|p| w.car.damage.set(p, crate::WORST)),
            }
            let (from, mut input, mut walked) = (progress(s), Input::default(), false);
            let mut last = from;
            for i in 0..240 * 60 {
                if i % 8 == 0 {
                    input = bot::drive(&w);
                }
                w.step(input, &mut events);
                input = input.spent();
                walked |= w.foot.is_some();
                let now = progress(w.foot.map_or(w.car.s, |f| f.s));
                assert!((now - last).abs() < 45.0, "{t} {how}: {last} {now}");
                last = now;
            }
            assert!(last > from + 150.0 && (walked || how == 0), "{t} {how}: {from} {last} {walked}");
        });
    }

    /// Every way round, with whatever one can drive: nobody is lost at the ends, and nobody gets stuck.
    #[test]
    fn everybody_gets_through_the_middle() {
        let cars = [CarKind::Coupe, CarKind::Truck, CarKind::GolfCart, CarKind::DirtBike, CarKind::Rocket];
        let ends = bot::in_parallel(&cars, |&car| {
            let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(Road::ShortGame).with_car(car);
            let (mut input, mut events, mut most, mut crashes) = (Input::default(), Vec::new(), 0.0_f32, 0);
            while w.phase != Phase::Done && w.clock < 240.0 {
                if w.tick % 8 == 0 {
                    input = bot::drive(&w);
                }
                let before = progress(w.car.s);
                w.step(input, &mut events);
                input = input.spent();
                // Whoever gets over to the short way late has come as far on it as others with the same meters.
                assert!((progress(w.car.s) - before).abs() < OPEN / 2.0, "{car:?} {before} {}", w.car.s);
                most = most.max(w.car.fall.y);
                crashes += events.drain(..).filter(|e| matches!(e, Event::Crash)).count();
            }
            (car, w.phase, w.clock, most, crashes)
        });
        for (car, phase, clock, most, crashes) in ends {
            println!("{car:?}: {clock:.1} s, up to {most:.1} m, {crashes} crashes");
            assert!(phase == Phase::Done && most > 2.0 && crashes < 3, "{car:?} {clock} {most} {crashes}");
        }
    }
}
