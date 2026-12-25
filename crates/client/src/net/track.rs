//! Another player's car, drawn where it is now rather than where it was.
//!
//! What we hear is always a little old. Instead of showing the past, the last
//! thing we heard is played forward to the present: a car turns and speeds up
//! only so fast, so for a tenth of a second that is a good guess. When the next
//! message shows that the guess was off, the difference is blended away.

use protocol::{Act, BOOSTING, Body, CRASHED, Car, HORN, Haunt, Pose, SIREN, State};
use sim::{CarKind, GO_TICK, Life, Part, Road, TICK_RATE, Vec3};

use super::Remote;

const RATE: f64 = TICK_RATE as f64;
/// Forget players who stopped sending.
const STALE: f64 = 3.0 * RATE;
/// How fast wrong guesses fade, per second.
const FADE: f32 = 9.0;
/// Further off than this, across and along, it was put somewhere else.
const JUMP: (f32, f32) = (6.0, 25.0);
/// Steps until a wreck of Cut Up is gone, and how far one slides at most, in cm.
const CLEARED: u32 = 4 * TICK_RATE;
const MOVED: u32 = 120_00;

pub struct Track {
    state: State,
    /// Where it was drawn, compared to the best guess.
    off: Pose,
    /// In Cut Up, since when and where there is a wreck, in cm.
    wreck: Option<(u32, i32)>,
    /// The step of their last bad crash.
    crash: u32,
}

/// The speed and direction of travel both flip once a car has spun past sideways,
/// so those are not blended.
fn less(a: Pose, b: Pose) -> Pose {
    Pose {
        x: a.x - b.x,
        s: a.s - b.s,
        speed: 0.0,
        yaw: 0.0,
        heading: sim::wrap(a.heading - b.heading),
        steered: a.steered - b.steered,
        lean: sim::wrap(a.lean - b.lean),
        pitch: sim::wrap(a.pitch - b.pitch),
        y: a.y - b.y,
        lies: false,
        flies: false,
    }
}

/// Whether somebody was thrown off, wrecked or left with a broken car between these two, which is more than a bump.
fn is_bad_crash(old: &State, new: &State, road: Road) -> bool {
    // After a gap it may have been long ago.
    if old.tick == 0 || new.tick - old.tick > TICK_RATE {
        return false;
    }
    match (old.body, new.body) {
        (Body::Driving(_) | Body::OnFoot(_), Body::Dying(..)) => true,
        // Not by a fist, which only knocks down those on foot.
        (Body::Driving(_), Body::OnFoot(foot)) => foot.act == Act::Tumbling,
        (Body::Driving(was), Body::Driving(is)) => {
            let (before, now) = (old.damage.0, new.damage.0);
            // An engine that gives up by itself takes nothing else with it.
            let hit = || Part::ALL.iter().any(|p| *p != Part::Engine && now.level(*p) > before.level(*p));
            // On the putting course that is only how a car falls into a hole.
            let crashed = is.flags & !was.flags & CRASHED != 0 && road != Road::PuttPalace;
            crashed || old.ride == new.ride && now.is_stuck() && !before.is_stuck() && hit()
        }
        _ => false,
    }
}

impl Track {
    /// Waiting in its place on the grid.
    pub fn waiting(kind: CarKind, (x, s): (f32, f32)) -> Self {
        let mut car = sim::Car::new(kind);
        (car.x, car.s) = (x, s);
        let body = Body::Driving(Car::of(&car, 0.0, 0.0));
        Self::new(State { body, ..State::default() })
    }

    /// Rolling up to the start of the endless highway.
    pub fn rolling(kind: CarKind, slot: usize) -> Self {
        let mut car = sim::Car::new(kind);
        (car.x, car.s) = sim::cutup::rolls_up(slot, 0);
        car.speed = sim::cutup::START_SPEED;
        let body = Body::Driving(Car::of(&car, 0.0, 0.0));
        Self::new(State { body, ..State::default() })
    }

    fn new(state: State) -> Self {
        Self { state, off: Pose::default(), wreck: None, crash: 0 }
    }

    /// How their run of Cut Up goes: its points, and whether it is still on.
    pub fn run(&self) -> (u32, bool) {
        (self.state.run.points, self.wreck.is_none())
    }

    /// Their wreck is off the road, and they may be watching somebody else by now.
    pub fn is_cleared(&self, now: f64) -> bool {
        self.wreck.is_some_and(|(tick, s)| {
            now > f64::from(tick + CLEARED) || matches!(self.state.body, Body::Driving(car) if car.s.abs_diff(s) > MOVED)
        })
    }

    /// The vehicle they drive. None on foot, or before anything was heard.
    pub fn ride(&self) -> Option<u16> {
        (self.state.tick > 0).then_some(self.state.ride)
    }

    /// Seconds from the last thing we heard to step `now`.
    fn late(&self, now: f64) -> f32 {
        ((now - self.state.tick as f64) / RATE) as f32
    }

    /// The best guess for step `now`.
    fn guess(&self, now: f64, road: Road) -> Pose {
        match self.state.body {
            Body::Driving(car) => car.ahead(road, self.late(now)),
            Body::OnFoot(foot) | Body::Dying(foot, _) | Body::Ghost(Haunt { foot, .. }) => {
                let w = foot.ahead(road, self.late(now));
                Pose { x: w.x, s: w.s, yaw: w.yaw, heading: w.yaw, ..Pose::default() }
            }
        }
    }

    fn shown(&self, now: f64, road: Road) -> Pose {
        let (p, off) = (self.guess(now, road), self.off);
        Pose {
            x: p.x + off.x,
            s: p.s + off.s,
            speed: p.speed,
            yaw: p.yaw,
            heading: p.heading + off.heading,
            steered: p.steered + off.steered,
            lean: p.lean + off.lean,
            pitch: sim::wrap(p.pitch + off.pitch),
            y: p.y + off.y,
            lies: p.lies,
            flies: p.flies,
        }
    }

    /// `now` is the current step of the match.
    pub fn push(&mut self, state: State, now: f64, road: Road) {
        if state.tick <= self.state.tick {
            return;
        }
        let before = self.shown(now, road);
        // Out of a car or into one is a step to the side that needs no blending.
        let same = std::mem::discriminant(&self.state.body) == std::mem::discriminant(&state.body);
        let same_run = self.state.run.number == state.run.number;
        if is_bad_crash(&self.state, &state, road) {
            self.crash = state.tick;
        }
        self.state = state;
        if road == Road::CutUp {
            let old = self.wreck.filter(|_| same_run);
            self.wreck = match state.body {
                Body::Driving(car) if car.flags & CRASHED != 0 => old.or(Some((state.tick, car.s))),
                _ => None,
            };
        }
        self.off = less(before, self.guess(now, road));
        if (self.off.heading.abs() > 1.6 || self.off.lean.abs() > 1.6) && matches!(state.body, Body::Driving(car) if car.tilt.is_some()) {
            // Over its nose, from where on the same is told the other way round.
            (self.off.heading, self.off.lean, self.off.pitch) = (0.0, 0.0, 0.0);
        }
        if !same || self.off.x.abs() > JUMP.0 || self.off.s.abs() > JUMP.1 {
            self.off = Pose::default();
        }
    }

    /// Steps since what we show was true.
    pub fn age(&self, now: f64) -> f64 {
        (now - self.state.tick as f64).max(0.0)
    }

    /// None when there is nothing recent to show. `finished` players stay.
    pub fn at(&mut self, now: f64, dt: f32, road: Road, finished: bool) -> Option<Remote> {
        if now - (self.state.tick.max(GO_TICK) as f64) > STALE && !finished {
            return None;
        }
        let keep = (-FADE * dt).exp();
        let o = &mut self.off;
        for part in [&mut o.x, &mut o.s, &mut o.heading, &mut o.steered, &mut o.lean, &mut o.pitch, &mut o.y] {
            *part *= keep;
        }
        let p = self.shown(now, road);
        let (flags, foot) = match self.state.body {
            Body::Driving(car) => (car.flags, None),
            Body::OnFoot(foot) | Body::Dying(foot, _) | Body::Ghost(Haunt { foot, .. }) => {
                let w = foot.ahead(road, self.late(now));
                (0, Some(sim::Walker { x: p.x, s: p.s, yaw: p.heading, ..w }))
            }
        };
        Some(Remote {
            car: Vec3 { x: p.x, y: foot.map_or(0.0, |w| w.y), s: p.s },
            car_speed: p.speed.abs(),
            // With its sign, as the speed is negative for whoever rolls backwards after a spin.
            velocity: foot.map_or((p.speed * p.yaw.sin(), p.speed * p.yaw.cos()), |w| (w.vx, w.vs)),
            yaw: p.yaw,
            drift: sim::wrap(p.heading - p.yaw),
            steered: p.steered,
            lean: p.lean,
            pitch: p.pitch,
            up: p.y,
            lies: p.lies,
            flies: p.flies,
            boosting: flags & BOOSTING != 0,
            horn: flags & HORN != 0,
            siren: flags & SIREN != 0,
            crashed: flags & CRASHED != 0,
            crash: self.crash,
            foot,
            life: match self.state.body {
                Body::Dying(..) => Life::Dying(self.state.tick),
                Body::Ghost(g) => Life::Ghost { since: g.since, on: g.on.map(u32::from) },
                _ => Life::Alive,
            },
            ride: self.state.ride as u32,
            damage: self.state.damage.0,
            ..Remote::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bump_is_no_bad_crash() {
        let state = |tick: u32, flags: u8, broken: &[(Part, u8)]| {
            let mut damage = sim::Damage::default();
            broken.iter().for_each(|(part, level)| damage.set(*part, *level));
            State { tick, damage: protocol::Damage(damage), body: Body::Driving(Car { flags, ..Car::default() }), ..State::default() }
        };
        let on_foot = |act: Act| State { body: Body::OnFoot(protocol::Foot { act, ..Default::default() }), ..state(110, 0, &[]) };
        let bad = |old: &State, new: &State| is_bad_crash(old, new, Road::LongDrive);
        let fine = state(100, 0, &[]);
        assert!(!bad(&fine, &state(110, 0, &[(Part::Nose, 2)])), "a bump");
        assert!(!bad(&fine, &state(110, 0, &[(Part::Engine, sim::WORST)])), "too many revs");
        assert!(bad(&fine, &state(110, 0, &[(Part::Engine, sim::WORST), (Part::Nose, 2)])));
        assert!(bad(&fine, &state(110, CRASHED, &[])) && !bad(&state(100, CRASHED, &[]), &state(110, CRASHED, &[])));
        assert!(!is_bad_crash(&fine, &state(110, CRASHED, &[]), Road::PuttPalace), "into a hole");
        assert!(bad(&fine, &on_foot(Act::Tumbling)) && !bad(&fine, &on_foot(Act::Leaving)));
        assert!(!bad(&State { tick: 100, ..on_foot(Act::Free) }, &on_foot(Act::Tumbling)), "a fist");
        assert!(!bad(&fine, &state(5000, CRASHED, &[])), "long ago");
    }

    #[test]
    fn whoever_comes_towards_us_does() {
        for (speed, yaw) in [(30_00, 3142), (-30_00, 0)] {
            let mut track = Track::waiting(CarKind::Coupe, (0.0, 0.0));
            let car = Car { s: 500_00, speed, yaw, ..Car::default() };
            track.push(State { tick: GO_TICK + 100, body: Body::Driving(car), ..State::default() }, f64::from(GO_TICK) + 100.0, Road::LongDrive);
            let them = track.at(f64::from(GO_TICK) + 101.0, 0.0, Road::LongDrive, false).unwrap();
            assert!((them.velocity.1 + 30.0).abs() < 0.5 && them.car_speed > 29.0, "{:?}", them.velocity);
        }
    }
}
