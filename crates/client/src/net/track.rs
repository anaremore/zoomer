//! Another player's car, drawn where it is now rather than where it was.
//!
//! What we hear is always a little old. Instead of showing the past, the last
//! thing we heard is played forward to the present: a car turns and speeds up
//! only so fast, so for a tenth of a second that is a good guess. When the next
//! message shows that the guess was off, the difference is blended away.

use protocol::{BOOSTING, Body, CRASHED, Car, Foot, HORN, Pose, SIREN, State};
use sim::{CarKind, GO_TICK, Road, TICK_RATE, Vec3};

use super::Remote;

const RATE: f64 = TICK_RATE as f64;
/// Forget players who stopped sending.
const STALE: f64 = 3.0 * RATE;
/// How fast wrong guesses fade, per second.
const FADE: f32 = 9.0;
/// Further off than this, across and along, it was put somewhere else.
const JUMP: (f32, f32) = (6.0, 25.0);

pub struct Track {
    state: State,
    /// Where it was drawn, compared to the best guess.
    off: Pose,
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
    }
}

impl Track {
    /// Waiting in its place on the grid.
    pub fn waiting(kind: CarKind, slot: usize) -> Self {
        let mut car = sim::Car::new(kind);
        (car.x, car.s) = sim::grid(slot);
        let body = Body::Driving(Car::of(&car, 0.0, 0.0));
        let state = State { body, ..State::default() };
        Self { state, off: Pose::default() }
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
            Body::OnFoot(foot) => {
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
        self.state = state;
        self.off = less(before, self.guess(now, road));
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
        for part in [&mut o.x, &mut o.s, &mut o.heading, &mut o.steered] {
            *part *= keep;
        }
        let p = self.shown(now, road);
        let (flags, foot) = match self.state.body {
            Body::Driving(car) => (car.flags, None),
            Body::OnFoot(foot) => {
                let w = foot.ahead(road, self.late(now));
                (0, Some(sim::Walker { x: p.x, s: p.s, yaw: p.heading, ..w }))
            }
        };
        Some(Remote {
            car: Vec3 { x: p.x, y: foot.map_or(0.0, |w| w.y), s: p.s },
            car_speed: p.speed.abs(),
            yaw: p.yaw,
            drift: sim::wrap(p.heading - p.yaw),
            steered: p.steered,
            boosting: flags & BOOSTING != 0,
            horn: flags & HORN != 0,
            siren: flags & SIREN != 0,
            crashed: flags & CRASHED != 0,
            foot,
            ride: self.state.ride as u32,
            disabled: self.state.damage >= 100,
            ..Remote::default()
        })
    }
}

/// Measures how our own car is moving, for others to guess with.
#[derive(Default)]
pub struct Motion {
    last: Option<(f32, f32)>,
    turn: f32,
    accel: f32,
}

impl Motion {
    /// Call after every step.
    pub fn step(&mut self, car: &sim::Car, road: Road) {
        // Counted forwards, also for a car that slides backwards.
        let way = car.speed.signum();
        let toward = if way < 0.0 { car.yaw + std::f32::consts::PI } else { car.yaw };
        let Some((speed, before)) = self.last.replace((car.speed.abs(), toward)) else { return };
        let bend = road.curvature(car.s);
        let along = car.velocity_s() / (1.0 - bend * car.x);
        let accel = (car.speed.abs() - speed) * way / sim::DT;
        let turn = sim::wrap(toward - before) / sim::DT + bend * along;
        if accel.abs() > 60.0 || turn.abs() > 8.0 {
            // A collision or a fresh start is over at once.
            (self.turn, self.accel) = (0.0, 0.0);
            return;
        }
        // Over about a twentieth of a second.
        let share = sim::DT * 20.0;
        self.accel += (accel - self.accel) * share;
        self.turn += (turn - self.turn) * share;
    }

    pub fn state(&self, w: &sim::World, signals: u8) -> State {
        let damage = protocol::hundredths(w.damage);
        if let Some(walker) = &w.foot {
            let body = Body::OnFoot(Foot::of(walker));
            return State { tick: w.tick, ride: w.ride as u16, damage, body };
        }
        // A finished player's world stands still.
        let done = w.phase == sim::Phase::Done;
        let mut car = Car::of(&w.car, self.turn, self.accel);
        if done {
            (car.speed, car.turn, car.spin, car.accel, car.flags) = (0, 0, 0, 0, 0);
        }
        if w.crashed > 0.0 {
            car.flags |= CRASHED;
        }
        car.flags |= signals;
        State { tick: w.tick, ride: w.ride as u16, damage, body: Body::Driving(car) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Input, World, bot};
    use std::collections::VecDeque;

    /// Drives a race through a jittery line with stalls, and checks that what the
    /// other side sees is close to where the car really is, and never jerks.
    #[test]
    fn others_are_drawn_where_they_are_and_move_smoothly() {
        for road in Road::ALL {
            let mut w = World::with_mode(5, 80.0, sim::Mode::Race).with_road(road);
            let mut track = Track::waiting(CarKind::Coupe, 0);
            let mut motion = Motion::default();
            let mut line: VecDeque<(u32, State)> = VecDeque::new();
            let mut input = Input::default();
            let mut noise = 7u32;
            let mut last: Option<Remote> = None;
            let (mut frames, mut jerks, mut errors) = (0, 0, Vec::new());
            while w.phase != sim::Phase::Done && w.tick < 50_000 {
                if w.tick.is_multiple_of(8) {
                    input = bot::drive(&w);
                }
                w.step(input, &mut Vec::new());
                motion.step(&w.car, road);
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                if w.tick.is_multiple_of(4) {
                    // 100 ms, up to 30 ms of jitter, and a 0.4 s stall every 10 s.
                    let mut due = w.tick + 24 + (noise >> 16) % 7;
                    if w.tick % 2400 < 96 {
                        due = due.max(w.tick - w.tick % 2400 + 96 + 24);
                    }
                    due = due.max(line.back().map_or(0, |l| l.0));
                    line.push_back((due, motion.state(&w, 0)));
                }
                while line.front().is_some_and(|l| l.0 <= w.tick) {
                    track.push(line.pop_front().unwrap().1, w.tick as f64, road);
                }
                // Drawn at 120 fps.
                if w.tick.is_multiple_of(2) {
                    let r = track.at(w.tick as f64, 1.0 / 120.0, road, false).unwrap();
                    if let Some(last) = last.filter(|l| !l.crashed && !r.crashed && w.crashed <= 0.0) {
                        frames += 1;
                        // Anything beyond its own speed is a correction.
                        let extra = r.car.s - last.car.s - r.car_speed / 120.0;
                        jerks += u32::from(extra.abs() > 0.4);
                    }
                    if w.clock > 0.0 {
                        errors.push((r.car.s - w.car.s).hypot(r.car.x - w.car.x));
                    }
                    last = Some(r);
                }
            }
            errors.sort_by(f32::total_cmp);
            let at = |q: f32| errors[(errors.len() as f32 * q) as usize];
            println!(
                "{road:?}: {frames} frames, {jerks} jerks, off by {:.2} m median, {:.2} m 95%, {:.2} m 99%",
                at(0.5),
                at(0.95),
                at(0.99)
            );
            assert!(frames > 4000);
            assert!(jerks * 100 < frames, "{jerks} jerks");
            assert!(at(0.5) < 0.3 && at(0.95) < 2.0);
        }
    }

    /// Spun all the way round, a car must be seen turning evenly, without lagging.
    #[test]
    fn a_spin_looks_like_a_spin() {
        let road = Road::LongDrive;
        for steer in [-1.0, 1.0] {
            let mut w = World::with_mode(5, 100_000.0, sim::Mode::Race).with_road(road);
            let mut track = Track::waiting(CarKind::Coupe, 0);
            let mut motion = Motion::default();
            let mut line: VecDeque<State> = VecDeque::new();
            let (mut last, mut turned) = (None, 0.0);
            let (mut worst, mut step) = (0f32, 0f32);
            let mut since = 0;
            while since < 3 * TICK_RATE {
                since += u32::from(since > 0 || w.car.speed > 22.0);
                let input = if since > 0 {
                    Input { steer, handbrake: true, ..Input::default() }
                } else {
                    Input { throttle: 1.0, ..Input::default() }
                };
                w.step(input, &mut Vec::new());
                motion.step(&w.car, road);
                if w.tick.is_multiple_of(4) {
                    line.push_back(motion.state(&w, 0));
                }
                // 100 ms late.
                while line.front().is_some_and(|l| l.tick + 24 <= w.tick) {
                    track.push(line.pop_front().unwrap(), w.tick as f64, road);
                }
                let r = track.at(w.tick as f64, sim::DT, road, false).unwrap();
                let heading = r.yaw + r.drift;
                if since > 0 {
                    worst = worst.max(sim::wrap(heading - w.car.heading()).abs());
                    let moved = sim::wrap(heading - last.unwrap_or(heading));
                    turned += moved;
                    step = step.max(moved.abs());
                }
                last = Some(heading);
            }
            println!("turned {turned:.1}, at most {step:.3} a step, off by up to {worst:.2}");
            assert!(turned.abs() > 6.0, "only turned {turned}");
            assert!(step < 0.06, "jumped by {step}");
            assert!(worst < 0.5, "off by {worst}");
        }
    }
}
