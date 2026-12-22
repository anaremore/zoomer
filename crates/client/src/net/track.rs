//! Another player's car, drawn where it is now rather than where it was.
//!
//! What we hear is always a little old. Instead of showing the past, the last
//! thing we heard is played forward to the present: a car turns and speeds up
//! only so fast, so for a tenth of a second that is a good guess. When the next
//! message shows that the guess was off, the difference is blended away.

use protocol::{BOOSTING, Body, CRASHED, Car, Foot, HORN, Haunt, Pose, SIREN, State, Wreck};
use sim::{CarKind, GO_TICK, Life, Road, TICK_RATE, Vec3};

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
            Body::OnFoot(foot) | Body::Dying(foot, _) | Body::Ghost(Haunt { foot, .. }) => {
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
        let damage = protocol::Damage(w.car.damage);
        let state = |body| State { tick: w.tick, ride: w.ride as u16, damage, deaths: w.deaths, body };
        if let Some(walker) = &w.foot {
            let foot = Foot::of(walker);
            return state(match w.life {
                Life::Alive => Body::OnFoot(foot),
                Life::Dying(_) => {
                    let wreck = w.vehicle(w.ride as usize).map_or(Wreck::default(), |b| Wreck::of(&b));
                    Body::Dying(foot, wreck)
                }
                Life::Ghost { since, on } => Body::Ghost(Haunt { foot, since, on: on.map(|v| v as u16) }),
            });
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
        state(Body::Driving(car))
    }
}
