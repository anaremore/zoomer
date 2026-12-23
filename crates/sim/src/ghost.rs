//! Crashes that throw the driver out for good, and what comes after. Alone they are back
//! at the start a moment later. In a match they are a ghost for a while first, which runs
//! about, rides along with anybody and touches nothing.
//!
//! A ghost is a player on foot, so everything that is off outside the car stays off.

use crate::{exact::Exact, foot::GIRTH, *};

/// Losing more speed than this in one hit throws the driver out, whatever they drive:
/// heavy cars lose less of it in the same crash. In m/s.
pub const DEADLY: f32 = 50.0;
/// Neither does anyone stay in their seat who was faster than the first of these and is
/// slower by the second all at once: head-on into any car, a wall, or one that stands still.
const FAST: f32 = 40.0;
const SUDDEN: f32 = 36.0;
/// Someone on foot doesn't get up from a hit faster than this.
pub const DEADLY_ON_FOOT: f32 = 22.0;
/// Steps from the crash until its replay is over, and until it can be skipped.
pub const AFTERMATH: u32 = 7 * TICK_RATE;
pub const SKIP_AFTER: u32 = 3 * TICK_RATE / 2;
/// Steps as a ghost.
pub const HAUNT: u32 = 10 * TICK_RATE;
/// The last of these is the end of the match for somebody.
pub const LIVES: u8 = 3;
/// How far a ghost can jump to get on something (m), however fast that goes.
pub const HOP: f32 = 6.0;
/// Seconds in which nothing touches a car that has just come back.
const UNTOUCHABLE: f32 = 3.0;
/// Nobody comes back nearer to the finish than this.
pub const SHORT_OF_FINISH: f32 = 45.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Life {
    #[default]
    Alive,
    /// Flying out of the crash, since this step.
    Dying(u32),
    /// Since this step, and the vehicle they ride on.
    Ghost { since: u32, on: Option<u32> },
}

/// A vehicle that another player drives, which is nowhere among the traffic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Driven {
    pub vehicle: u32,
    /// The driver's place on the grid.
    pub slot: u8,
    pub body: Body,
}

impl World {
    pub fn is_ghost(&self) -> bool {
        matches!(self.life, Life::Ghost { .. })
    }

    /// No more lives in this match.
    pub fn is_out(&self) -> bool {
        self.role == Role::Guided && self.deaths >= LIVES
    }

    /// Seconds until a ghost is back in a car.
    pub fn haunting_left(&self) -> Option<f32> {
        match self.life {
            Life::Ghost { since, .. } if !self.is_out() => {
                Some((since + HAUNT).saturating_sub(self.tick) as f32 / TICK_RATE as f32)
            }
            _ => None,
        }
    }

    /// Where nothing breaks, nobody dies either.
    pub(crate) fn is_deadly(&self, lost: f32, limit: f32) -> bool {
        // On the putting course nobody is fast enough for that, and no hole should end that way.
        self.harm != Harm::Off && self.putt.is_none() && lost > limit
    }

    /// Whether the driver is thrown out of a car that went this fast before a hit that cost
    /// it `lost`, both to the right and down the road.
    pub(crate) fn throws_out(&self, before: (f32, f32), lost: f32) -> bool {
        if self.is_sheltered() {
            return false;
        }
        let now = self.car.body();
        let pace = before.0.long_side(before.1);
        // Being shoved on, or aside, is not being stopped.
        let left = (before.0 * now.vx + before.1 * now.vs) / pace.max(1.0);
        let sudden = pace > FAST && pace - left > SUDDEN;
        self.is_deadly(if sudden { DEADLY + 1.0 } else { lost }, DEADLY)
    }

    pub(crate) fn die(&mut self, events: &mut Vec<Event>) {
        self.life = Life::Dying(self.tick);
        self.deaths = self.deaths.saturating_add(1);
        events.push(Event::Died);
    }

    /// The server says that it was worse than we thought, or that there were more.
    pub fn be_dead(&mut self, deaths: u8, events: &mut Vec<Event>) {
        if self.phase != Phase::Playing || self.deaths >= deaths || self.putt.is_some() {
            return;
        }
        if self.life == Life::Alive {
            if self.foot.is_none() {
                self.fly_out(Blow::default(), events);
            } else {
                self.die(events);
            }
        }
        self.deaths = deaths;
    }

    /// Out over the bonnet, in a high bow.
    pub(crate) fn fly_out(&mut self, blow: Blow, events: &mut Vec<Event>) {
        let body = self.car.body();
        let (sin, cos) = body.yaw.sine_cosine();
        // The car lost its speed, but not whoever was sitting in it.
        let (x, s) = blow.from;
        let vx = body.vx + (x * cos + s * sin) * blow.lost;
        let vs = body.vs + (s * cos - x * sin) * blow.lost;
        let pace = vx.long_side(vs).max(1.0);
        let share = 0.45_f32.min(26.0 / pace);
        let mut walker = Walker::at(body.x, body.s, wrap(vx.angle_over(vs)));
        walker.y = 1.2;
        let up = if self.road.ceiling(body.s).is_some() { 5.0 } else { 10.5 };
        walker.knock(vx * share, vs * share, up);
        walker.safe = 0.8;
        self.crashes += 1;
        self.boost *= 0.5;
        self.crashed = 0.0;
        self.step_out(walker);
        events.push(Event::Crash);
        self.die(events);
    }

    /// Lies there until the replay is over.
    pub(crate) fn lie(&mut self, since: u32, input: Input, events: &mut Vec<Event>) {
        self.on_foot(Input::default(), events);
        let age = self.tick.saturating_sub(since);
        if age < SKIP_AFTER || age < AFTERMATH && !input.jump {
            return;
        }
        if self.role != Role::Guided {
            self.come_back(grid(self.me as usize).1, events);
        } else if let Some(w) = self.foot {
            self.life = Life::Ghost { since: self.tick, on: None };
            self.foot = Some(Walker::at(w.x, w.s, w.yaw));
        }
    }

    /// Where a vehicle is, whoever drives it.
    pub fn anywhere(&self, vehicle: u32) -> Option<Body> {
        let driven = self.driven.iter().find(|d| d.vehicle == vehicle).map(|d| d.body);
        driven.or_else(|| self.vehicle(vehicle as usize))
    }

    /// What a ghost could get on from here.
    pub fn passing(&self) -> Option<u32> {
        let w = self.foot.as_ref().filter(|_| self.is_ghost())?;
        let driven = self.driven.iter().map(|d| (d.vehicle, d.body));
        let traffic = self.near.iter().filter_map(|&i| Some((i, self.vehicle(i as usize)?)));
        driven
            .chain(traffic)
            .map(|(i, b)| (i, w.gap(&b)))
            .filter(|(_, gap)| *gap < HOP)
            .min_by(|a, b| a.1.order(&b.1))
            .map(|(i, _)| i)
    }

    /// One step as a ghost.
    pub(crate) fn haunt(&mut self, since: u32, mut on: Option<u32>, input: Input, events: &mut Vec<Event>) {
        let Some(mut w) = self.foot else { return };
        if input.door {
            on = if on.is_some() { None } else { self.passing() };
            if on.is_none() {
                (w.vx, w.vs) = (0.0, 0.0);
            }
            events.push(Event::Hopped(on.is_some()));
        }
        // Not to the other end of the world, when it goes round.
        let ride = on.and_then(|v| self.anywhere(v)).filter(|b| {
            (b.s - w.s).abs() < 60.0 && (ROAD_START..COURSE_LENGTH + 100.0).contains(&b.s)
        });
        if let Some(b) = ride {
            (w.x, w.y, w.s, w.yaw) = (b.x, b.y.max(0.0), b.s, wrap(b.yaw));
            (w.vx, w.vy, w.vs) = (b.vx, 0.0, b.vs);
        } else {
            if on.take().is_some() {
                (w.vx, w.vs) = (0.0, 0.0);
            }
            w.stride(input, 0.0);
            if input.jump && w.y <= 0.0 {
                w.jump();
                events.push(Event::Jumped);
            }
            w.go(self.road, false);
        }
        self.life = Life::Ghost { since, on };
        self.foot = Some(w);
        self.follow(&w);
        if self.haunting_left() == Some(0.0) {
            self.come_back(w.s, events);
        }
    }

    /// The car to come back in: their own. If somebody drives that one, then that
    /// player's, and so on. One is always left.
    fn free_car(&self) -> u32 {
        let mut car = self.own(self.me as usize);
        for _ in 0..PLAYERS {
            let Some(d) = self.driven.iter().find(|d| d.vehicle == car) else { break };
            car = self.own(d.slot as usize);
        }
        car
    }

    /// Back in a car at `s` or a little before it, standing still.
    fn come_back(&mut self, s: f32, events: &mut Vec<Event>) {
        let car = self.free_car();
        self.drive_off(car);
        let kind = self.traffic.vehicles[car as usize].kind.car();
        let (x, s) = self.free_spot(s.min(COURSE_LENGTH - SHORT_OF_FINISH), &kind.spec());
        self.ride = car;
        self.foot = None;
        self.life = Life::Alive;
        self.car = Car { x, s, ..Car::new(kind) };
        (self.fixing, self.mending) = (0.0, None);
        self.invulnerable = UNTOUCHABLE;
        self.refresh_ahead();
        events.push(Event::CameBack);
    }

    /// The nearest place behind `from` with nothing in it, nor about to drive into it.
    fn free_spot(&self, from: f32, spec: &CarSpec) -> (f32, f32) {
        let first = from.max(ROAD_START + 10.0);
        let all = (0..self.traffic.vehicles.len()).filter_map(|i| self.vehicle(i));
        let near: Vec<Body> = all
            .chain(self.driven.iter().map(|d| d.body))
            .filter(|b| (-400.0..120.0).contains(&(b.s - first)))
            .collect();
        let clear = |x: f32, s: f32, seconds: f32| {
            near.iter().all(|b| {
                let gap = (b.s - s).abs() - b.half_length.max(b.half_width) - spec.half_length;
                // Only those that come this way need more room.
                let closing = (b.vs * (s - b.s).sign()).max(0.0);
                (b.x - x).abs() > b.half_width + spec.half_width + 0.4 || gap > 2.0 + closing * seconds
            })
        };
        let lanes = || (LANES / 2..LANES).map(lane_x);
        let steps = || (0..70).map(|n| first - 3.0 * n as f32).take_while(|s| *s > ROAD_START + 5.0);
        [1.5, 0.0]
            .into_iter()
            .find_map(|seconds| steps().find_map(|s| lanes().find(|x| clear(*x, s, seconds)).map(|x| (x, s))))
            .unwrap_or((HALF_ROAD - GIRTH - spec.half_width, first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_out(role: Role) -> (World, Vec<Event>) {
        let mut w = World::with_mode(3, 50.0, Mode::Golf);
        w.guide(&[]);
        w.role = role;
        w.phase = Phase::Playing;
        w.invulnerable = 0.0;
        (w.car.x, w.car.s, w.car.speed) = (lane_x(3), 1000.0, 80.0);
        let mut events = Vec::new();
        w.fly_out(Blow { lost: 60.0, at: (0.0, 1.0), from: (0.0, 1.0) }, &mut events);
        (w, events)
    }

    #[test]
    fn alone_a_deadly_crash_costs_the_way_from_the_start() {
        let (mut w, mut events) = flat_out(Role::Solo);
        while w.life != Life::Alive {
            assert!(w.tick <= AFTERMATH);
            w.step(Input { throttle: 1.0, walk: (1.0, 1.0), door: true, ..Input::default() }, &mut events);
        }
        assert!(w.foot.is_none() && w.car.s <= GRID && w.car.damage.is_whole(), "{:?}", w.car);
        assert!(w.phase == Phase::Playing && w.played == w.tick);
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Died)).count(), 1);
    }

    /// Nothing a ghost does counts, and it is back behind where it was, in nobody's way.
    #[test]
    fn a_ghost_rides_along_and_comes_back_before_the_finish_until_the_third_time() {
        let (mut w, mut events) = flat_out(Role::Guided);
        while !w.is_ghost() {
            w.step(Input { jump: true, ..Input::default() }, &mut events);
        }
        let theirs = Driven { vehicle: w.own(1), slot: 1, body: Body { x: 3.0, s: w.car.s, vs: 90.0, ..w.car.body() } };
        w.driven.push(theirs);
        w.step(Input { door: true, ..Input::default() }, &mut events);
        while w.life != Life::Alive {
            w.driven[0].body.s += 0.375;
            if w.driven[0].body.s > COURSE_LENGTH + 5.0 {
                w.driven[0].body.s = COURSE_LENGTH + 5.0;
            }
            w.ball.pos = Vec3 { x: w.car.x, y: BALL_RADIUS, s: w.car.s };
            let ball = w.ball;
            w.step(Input::default(), &mut events);
            assert!(w.strokes == 0 && w.phase == Phase::Playing && w.ball.vel.s <= ball.vel.s);
            if w.tick > 60 * TICK_RATE {
                panic!("{:?}", w.life);
            }
        }
        let b = w.car.body();
        assert!(w.car.s > 1200.0 && w.car.s <= COURSE_LENGTH - SHORT_OF_FINISH && w.car.speed == 0.0, "{b:?}");
        assert!((0..w.traffic.vehicles.len()).filter_map(|i| w.vehicle(i)).all(|v| b.touches(&v).is_none()));

        // Somebody has taken their car in the meantime.
        w.be_dead(LIVES, &mut events);
        w.driven[0].vehicle = w.own(0);
        assert_eq!(w.free_car(), w.own(1));
        for _ in 0..AFTERMATH + 2 * HAUNT {
            w.step(Input::default(), &mut events);
        }
        assert!(w.is_ghost() && w.is_out() && w.haunting_left().is_none());
    }
}
