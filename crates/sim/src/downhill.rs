//! Downhill: a steep road and no engines. Only gravity, steering and brakes.
//!
//! The hill comes down in terraces, steep and less steep by turns, so whoever is quick leaves the ground where it
//! drops away. Nothing here remembers anything: straw stands where it stands, and where the giant golf balls of
//! `Twist::Fore` are depends on nothing but the tick, so it is the same for everybody.

use crate::{exact::Exact, studio::Ramp, *};

pub(crate) const BENDS: [(f32, f32, f32); 8] = [
    (255.0, 420.0, 150.0),
    (450.0, 640.0, -125.0),
    (960.0, 1110.0, 420.0),
    (1175.0, 1345.0, -105.0),
    (1385.0, 1570.0, 115.0),
    (1690.0, 1820.0, -420.0),
    (2165.0, 2335.0, 110.0),
    (2375.0, 2560.0, -120.0),
];
/// It starts behind the grid, and never goes up again.
pub(crate) const CLIMBS: [(f32, f32, f32); 7] = [
    (-230.0, 230.0, -112.0),
    (230.0, 665.0, -70.0),
    (665.0, 1150.0, -132.0),
    (1150.0, 1600.0, -72.0),
    (1600.0, 2140.0, -150.0),
    (2140.0, 2580.0, -72.0),
    (2580.0, 2965.0, -92.0),
];

/// Two wooden ramps in the middle of the steepest pieces, to take or to leave.
pub const RAMPS: [Ramp; 2] =
    [Ramp { lip: 860.0, long: 24.0, kick: 0.17, back: 5.0 }, Ramp { lip: 1925.0, long: 26.0, kick: 0.20, back: 5.0 }];

/// Stacks of straw in the road, across and along. Each is this much to either side.
pub const BALES: [(f32, f32); 24] = [
    (-6.5, 95.0), (6.5, 95.0),
    (0.0, 160.0),
    (-9.0, 690.0), (-5.6, 690.0), (5.6, 730.0), (9.0, 730.0),
    (-7.0, 985.0),
    (0.0, 1135.0), (3.4, 1135.0),
    (-4.5, 1625.0), (4.5, 1625.0),
    (-8.5, 1760.0), (8.5, 1800.0),
    (7.5, 2030.0), (4.1, 2030.0), (-5.0, 2095.0), (-8.4, 2095.0),
    (-7.0, 2620.0), (3.0, 2620.0),
    (-2.0, 2700.0), (8.0, 2700.0),
    (4.5, 2780.0), (-6.5, 2780.0),
];
pub const BALE: f32 = 1.55;
/// Whoever flies higher than this clears them.
pub const BALE_HIGH: f32 = 1.3;
/// What a stack weighs (t), and the largest share of its speed that anybody loses to one.
const STRAW: (f32, f32) = (0.32, 0.30);
/// How much one side of a car is held back by it, rad/s at 40 m/s for all of a share.
const CATCHES: f32 = 2.0;

/// What a rocket made of soda adds, m/s^2.
const SODA: f32 = 4.2;
/// For how many seconds in all it does. There is one bottle, and nothing fills it up again.
pub(crate) const BOTTLE: f32 = 5.0;
/// The wind against a car of 1.4 tonnes, for every (m/s)^2. Without an engine, heavy things roll faster.
const WIND: f32 = 0.00062;
/// What is left of the wind close behind somebody, how close that is, and how far to the side.
const LEE: f32 = 0.45;
const BEHIND: (f32, f32) = (28.0, 1.7);
/// Grass takes less than gravel does, or nobody would ever get going again.
pub(crate) const GRASS: f32 = 0.35;
/// Off again at this speed after a crash.
pub(crate) const AGAIN: f32 = 9.0;
/// Whoever is slower than this can go back to the start.
const STUCK: f32 = 6.0;
/// Nobody is any faster than this down here, not even with soda (m/s).
pub const FASTEST: f32 = 85.0;
/// This far past the ball on the tee it is missed.
const MISSED: f32 = 8.0;
/// A ball that rolls by itself goes at least this fast.
pub(crate) const FLOW: f32 = 23.0;
/// Where the green begins, on which it rolls like anywhere.
pub(crate) const GREEN: f32 = 2850.0;

/// What pushes a car or bike that has no engine, m/s^2.
pub(crate) fn push(soda: bool) -> f32 {
    if soda { SODA } else { 0.0 }
}

/// What the wind takes, m/s^2.
pub(crate) fn wind(mass: f32, forward: f32) -> f32 {
    let light = (1.4 / mass).sqrt().sqrt().sqrt().clamp(0.86, 1.12);
    WIND * light * forward * forward.abs()
}

// -------------------------------------------------------------------- Balls

/// One of the giant golf balls that come down the hill in `Twist::Fore`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Giant {
    /// Counts up, below zero for those that were on their way before the start.
    pub number: i32,
    pub x: f32,
    pub s: f32,
    /// How fast it goes across and along.
    pub vx: f32,
    pub vs: f32,
}

pub const GIANT: f32 = 1.7;
/// How fast they roll, and steps from one to the next.
const ROLLS: f32 = 33.0;
const EVERY: i32 = 3 * TICK_RATE as i32 + TICK_RATE as i32 / 2;
/// More than were ever on their way before the start, in seventeens.
const MANY: i32 = 17 * 100;
/// They come out from behind the start, and those before the green light from in front of the grid.
const FROM: f32 = -250.0;
const PEN: f32 = 60.0;
const UNTIL: f32 = COURSE_LENGTH + 60.0;

/// Everybody who is on the way at this step, those in front first.
pub fn giants(tick: u32) -> impl Iterator<Item = Giant> {
    let since = tick as i32 - GO_TICK as i32 - 2 * TICK_RATE as i32;
    let longest = ((UNTIL - FROM) / ROLLS) as i32 * TICK_RATE as i32;
    // Plain division goes the wrong way below zero.
    let which = |steps: i32| (steps + MANY * EVERY) / EVERY - MANY;
    let (first, last) = (which(since - longest), which(since));
    (first..=last).filter_map(move |number| {
        let s = FROM + ROLLS * (since - number * EVERY) as f32 / TICK_RATE as f32;
        let (wide, each) = (7.5, 0.016);
        let at = s * each + ((number + MANY) % 17) as f32 * 2.4;
        let from = if number < 0 { PEN } else { FROM };
        (s >= from && s < UNTIL).then(|| Giant { number, x: wide * at.sine(), s, vx: wide * at.cosine() * each * ROLLS, vs: ROLLS })
    })
}

// -------------------------------------------------------------------- World

impl World {
    /// Whether nothing but the hill drives anybody here.
    pub fn is_downhill(&self) -> bool {
        self.road.coasts()
    }

    /// Nobody is on this road but those who race, unless traffic comes up the hill. Then it keeps to its own lanes.
    pub(crate) fn open_hill(&mut self) {
        self.keep_traffic(|v| v.speed < 0.0);
        self.quarry = Some(quarry::Flight::default());
        self.refresh_ahead();
    }

    /// What is left of the controls without an engine: the wheel and the brakes. Nobody gets out, but whoever stands about or lies on the roof
    /// can begin again at the start. The clock goes on, and that is all it costs.
    pub(crate) fn coast(&mut self, input: Input) -> Input {
        if !self.is_downhill() {
            return input;
        }
        if input.door && self.phase == Phase::Playing && self.crashed <= 0.0 && self.car.speed.abs() < STUCK {
            let (x, s) = grid(self.me.into());
            self.car = Car { x, s, damage: self.car.damage, ailing: self.car.ailing, ..Car::new(self.car.kind) };
            self.car.fall.y = self.road.floor(x, s);
            self.riding = None;
            self.invulnerable = 2.0;
            self.refresh_ahead();
        }
        let soda = input.boost && self.twist == Some(Twist::FullTank);
        Input { throttle: 0.0, door: false, fix: false, manual: false, shift_up: false, shift_down: false, boost: soda, ..input }
    }

    /// Whether a stack of straw is no longer where it stood.
    pub fn is_strewn(&self, i: usize) -> bool {
        self.strewn.is_some_and(|all| all & 1 << i != 0)
    }

    /// Whether the player's car is close behind somebody, out of the wind.
    pub fn in_lee(&self) -> bool {
        let me = &self.car;
        self.is_downhill() && me.speed > 12.0 && self.crashed <= 0.0 && self.seen_rivals().any(|b| {
            let gap = b.s - b.half_length - me.s;
            gap > 0.0 && gap < BEHIND.0 && (b.x - me.x).abs() < BEHIND.1
        })
    }

    /// The player's car among what is on the hill, after a step that began at `before`.
    pub(crate) fn run_down(&mut self, before: f32, events: &mut Vec<Event>) {
        if !self.is_downhill() || self.car.fall.y < 0.0 {
            return;
        }
        // Nobody can drive back up to a ball they missed on the tee, so the hill plays that one.
        if self.mode == Mode::Golf && self.ball.teed && self.car.s > self.ball.pos.s + MISSED {
            self.strokes += 1;
            self.ball.teed = false;
            self.ball.vel.s = FLOW;
        }
        let spec = self.car.kind.spec();
        if self.in_lee() {
            self.car.speed += wind(spec.mass, self.car.speed) * (1.0 - LEE) * DT;
        }
        let (half_width, half_length) = self.car.extent(&spec);
        let nose = half_length * self.car.velocity_s().sign();
        let low = self.car.fall.y - self.road.floor(self.car.x, self.car.s) < BALE_HIGH;
        let met = |&&(x, s): &&(f32, f32)| {
            let (from, to) = (before + nose, self.car.s + nose);
            (from < s) != (to < s) && (self.car.x - x).abs() < BALE + half_width
        };
        let there = |i: &usize| !self.is_strewn(*i);
        if low && self.car.speed > 3.0 && let Some(i) = (0..BALES.len()).filter(there).find(|&i| met(&&BALES[i])) {
            // The heavier, the less it notices. Who only clips a stack doesn't have to move all of it.
            let off = BALES[i].0 - self.car.x;
            let squarely = ((BALE + half_width - off.abs()) / half_width.min(BALE)).clamp(0.25, 1.0);
            let share = (STRAW.0 / (STRAW.0 + spec.mass)).min(STRAW.1) * squarely;
            if !self.car.kind.is_bike() {
                self.car.spin += (off / BALE).clamp(-1.0, 1.0) * share * CATCHES * (self.car.speed / 40.0);
            }
            self.slow_down(share);
            self.miss_out();
            self.strewn = Some(self.strewn.unwrap_or(0) | 1 << i);
            events.push(Event::Bump(1.0 + 12.0 * share));
        }
        // Whoever comes behind somebody else finds the way clear.
        let through = |b: Body| {
            let floor = self.road.floor(b.x, b.s);
            let met = |&(x, s): &(f32, f32)| (b.s - s).abs() < b.half_length && (b.x - x).abs() < BALE + b.half_width && b.y - floor < BALE_HIGH;
            BALES.iter().position(met).map_or(0, |i| 1 << i)
        };
        let theirs = self.seen_rivals().map(through).fold(0, |all, one| all | one);
        if theirs != 0 {
            self.strewn = Some(self.strewn.unwrap_or(0) | theirs);
        }
        if self.twist == Some(Twist::Fore) && self.invulnerable <= 0.0 {
            self.meet_giants(events);
        }
    }

    fn meet_giants(&mut self, events: &mut Vec<Event>) {
        let mut b = self.car.body();
        let Some(ball) = giants(self.tick).find(|g| (g.s - b.s).abs() < 12.0) else { return };
        if b.y > 2.0 * GIANT {
            return;
        }
        // The place on the car that is nearest to the ball.
        let (sin, cos) = b.yaw.sine_cosine();
        let (dx, ds) = (ball.x - b.x, ball.s - b.s);
        let right = (dx * cos - ds * sin).clamp(-b.half_width, b.half_width);
        let ahead = (dx * sin + ds * cos).clamp(-b.half_length, b.half_length);
        let (nx, ns) = (b.x + right * cos + ahead * sin - ball.x, b.s - right * sin + ahead * cos - ball.s);
        let far = nx.long_side(ns);
        if far >= GIANT {
            return;
        }
        let n = if far > 0.05 { (nx / far, ns / far) } else { (1.0, 0.0) };
        // Out of it a little at a time, so that nothing jumps.
        let out = (GIANT - far).min(0.12);
        (b.x, b.s) = (b.x + n.0 * out, b.s + n.1 * out);
        let meeting = (ball.vx - b.vx) * n.0 + (ball.vs - b.vs) * n.1;
        if meeting > 0.0 {
            let push = meeting * 1.35;
            (b.vx, b.vs) = (b.vx + n.0 * push, b.vs + n.1 * push);
            b.spin += (right * n.1 - ahead * n.0) * push * 0.05;
            if self.touched <= 0.0 {
                events.push(Event::Bump(push.max(3.0)));
            }
        }
        self.car.take(&b);
        self.car.x = self.road.keep_in(self.car.x, self.car.s, b.half_width);
        self.miss_out();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without an engine nobody gets out of anywhere but down, so there must be a slope all the way.
    #[test]
    fn it_never_goes_up() {
        for s in -225..2955 {
            assert!(Road::Downhill.climb(s as f32) <= 0.0, "up at {s}");
        }
    }

    /// The time in the air counts for the car that was in it, not for the one that comes after the wreck.
    #[test]
    fn nobody_is_paid_for_a_flight_that_ended_in_a_wreck() {
        let mut w = World::with_mode(1, crate::SPACINGS[crate::NO_TRAFFIC as usize], Mode::Race).with_road(Road::Downhill);
        w.phase = Phase::Playing;
        (w.car.s, w.car.speed, w.car.fall.y) = (600.0, 20.0, Road::Downhill.floor(w.car.x, 600.0) + 40.0);
        (0..TICK_RATE / 4).for_each(|_| w.step(Input::default(), &mut Vec::new()));
        let mut events = Vec::new();
        w.crash(&mut events);
        (0..3 * TICK_RATE).for_each(|_| w.step(Input::default(), &mut events));
        assert!(w.crashed <= 0.0 && w.car.speed > 8.0 && !events.iter().any(|e| matches!(e, Event::Flew(..))), "{events:?}");
    }

    /// Whoever is stuck begins again, on their wheels and without a crash. Nobody does it on the way.
    #[test]
    fn stuck_cars_begin_again() {
        let mut w = World::with_mode(1, crate::SPACINGS[crate::NO_TRAFFIC as usize], Mode::Race).with_road(Road::Downhill);
        let door = Input { door: true, ..Input::default() };
        (0..20 * TICK_RATE).for_each(|_| w.step(crate::bot::drive(&w), &mut Vec::new()));
        let on_the_way = w.car.s;
        w.step(door, &mut Vec::new());
        assert!(w.car.speed > STUCK && w.car.s >= on_the_way);
        w.car.speed = 0.0;
        let mut events = Vec::new();
        w.step(door, &mut events);
        assert!((w.car.s - crate::GRID).abs() < 1.0 && w.crashed <= 0.0 && !events.contains(&Event::Crash), "at {}", w.car.s);
    }

    /// The hill, the wheel and the brakes, and nothing else: with full gas everybody is exactly where they are without,
    /// from the grid on, and whoever stands on the brake stays there, and doesn't back up.
    #[test]
    fn there_is_no_gas_and_no_reverse() {
        for kind in [CarKind::Coupe, CarKind::Bus, CarKind::Scooter] {
            let go = |input: Input, seconds: u32| {
                let mut w = World::with_mode(1, crate::SPACINGS[crate::NO_TRAFFIC as usize], Mode::Race).with_road(Road::Downhill).with_car(kind);
                w.phase = Phase::Playing;
                (0..seconds * TICK_RATE).for_each(|_| w.step(input, &mut Vec::new()));
                w.car.s
            };
            let none = Input::default();
            assert!(go(none, 8) > go(none, 0) + 40.0, "{kind:?} doesn't roll off");
            assert_eq!(go(Input { throttle: 1.0, ..none }, 8), go(none, 8), "{kind:?}");
            for held in [Input { brake: 1.0, ..none }, Input { brake: 1.0, shift_down: true, ..none }] {
                let crept = go(held, 4) - go(none, 0);
                assert!(crept.abs() < 0.3, "{kind:?} moves {crept} m on the brake");
            }
        }
    }

    /// Soda is for one good push, not for an engine: whoever never lets go of the button has none left soon.
    #[test]
    fn there_is_one_bottle() {
        let mut w = World::with_mode(1, crate::SPACINGS[crate::NO_TRAFFIC as usize], Mode::Race).with_road(Road::Downhill).with_twist(Some(Twist::FullTank));
        let mut open = 0;
        for _ in 0..40 * TICK_RATE {
            w.step(Input { boost: true, ..crate::bot::drive(&w) }, &mut Vec::new());
            open += u32::from(w.car.boosting);
        }
        assert!(w.car.s > 200.0 && open.abs_diff(5 * TICK_RATE) <= 2, "{open} steps, at {}", w.car.s);
    }
}
