//! What a match needs on top of a round alone: other players' balls, traffic that
//! somebody else decides about, and corrections that nobody sees happen.
//!
//! Every machine runs its own `World` and guesses ahead. When the truth arrives
//! it is a little old, so it is played forward to the present, and the gap to
//! what was on screen is blended away. Only drawing uses the blend: collisions
//! always use the real positions.

use crate::*;

/// Who decides what traffic does once it has been disturbed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    /// This world does.
    #[default]
    Solo,
    /// The server does. Contact is still worked out here, so that our own hits
    /// show at once, but drivers only brake and recover when told to.
    Guided,
    /// This is the server: traffic without a car or ball of its own.
    Host,
}

/// Another player's ball, played forward here so that it can be hit.
#[derive(Clone, Copy, Debug)]
pub struct Guest {
    pub id: u8,
    /// Their place on the grid, as far as that matters: see `World::line_up`.
    pub(crate) slot: u8,
    pub ball: Ball,
    /// In the hole, as far as we can tell. It waits there for its owner's word.
    pub holed: bool,
    /// On the putting course: done with this hole, on foot until the next one and with no car on the course. See
    /// `World::guest_done`, and `putt::Round::watching` for ourselves.
    pub watching: bool,
    /// Whether our car and ball touch it, now and as soon as they are clear of it: see `World::set_hits`.
    pub hits: bool,
    pub(crate) wants_hits: bool,
    /// Our ball has been clear of it, and bumps into it from now on.
    pub(crate) solid: bool,
    nudge: Vec3,
}

impl Guest {
    /// On its tee.
    pub fn new(id: u8) -> Self {
        Self { id, slot: 0, ball: Ball::resting_at(TEE_X, 0.0), holed: false, watching: false, hits: true, wants_hits: true, solid: false, nudge: Vec3::default() }
    }

    /// The same player at the next hole.
    pub(crate) fn on_next_tee(&self) -> Self {
        Self { slot: self.slot, hits: self.hits, wants_hits: self.wants_hits, ..Self::new(self.id) }
    }

    /// Where to draw it.
    pub fn shown(&self) -> Vec3 {
        plus(self.ball.pos, self.nudge, 1.0)
    }
}

/// Offset between where a vehicle is and where it was last drawn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Nudge {
    pub(crate) vehicle: u32,
    x: f32,
    s: f32,
    yaw: f32,
}

/// How fast offsets fade, per second.
const FADE: f32 = 7.0;
/// Anything further off than this is moved at once, since sliding would look worse.
const FAR: f32 = 30.0;

fn plus(a: Vec3, b: Vec3, scale: f32) -> Vec3 {
    Vec3 { x: a.x + b.x * scale, y: a.y + b.y * scale, s: a.s + b.s * scale }
}

fn gap(before: Vec3, after: Vec3) -> Vec3 {
    let d = plus(before, after, -1.0);
    if d.x.abs().max(d.y.abs()).max(d.s.abs()) < FAR { d } else { Vec3::default() }
}

impl Traffic {
    pub(crate) fn start_of(&self, speed: f32, s: f32, time: f32) -> i64 {
        self.stream.as_ref().map_or_else(|| Self::start_for(speed, s, time), |stream| stream.start_for(speed, s, time))
    }

    /// The `start` of a vehicle that is at `s` now.
    pub(crate) fn start_for(speed: f32, s: f32, time: f32) -> i64 {
        let time = (time as f64 * UNITS as f64).round();
        let here = ((s - LOOP_START) as f64 * UNITS as f64).round() as i64;
        (here - (speed as f64 * time).round() as i64).rem_euclid(LOOP_LENGTH as i64 * UNITS)
    }
}

impl World {
    /// The server's world: only traffic, watching out for `cars`.
    pub fn host(seed: u64, spacing: f32, road: Road, mode: Mode) -> Self {
        Self::with_mode(seed, spacing, mode).with_road(road).hosting()
    }

    /// Makes it the server's.
    pub fn hosting(self) -> Self {
        let mut world = self;
        world.role = Role::Host;
        world.show_intro();
        world.start_together();
        world
    }

    /// One step of the server's world.
    pub fn step_traffic(&mut self, events: &mut Vec<Event>) {
        self.tick += 1;
        self.time = self.tick as f32 / TICK_RATE as f32;
        if self.tick >= self.go {
            if self.phase != Phase::Playing && let Some(round) = &mut self.putt {
                round.since = self.tick;
            }
            self.phase = Phase::Playing;
            self.keep_round(events);
            self.flow();
            self.move_the_rest(events);
        }
    }

    /// Leaves decisions about traffic to a server from now on. `others` are the
    /// players whose balls are on the course too.
    pub fn guide(&mut self, others: &[u8]) {
        self.role = Role::Guided;
        self.guests = others.iter().map(|&id| Guest::new(id)).collect();
        for guest in &mut self.guests {
            guest.ball.moon = self.ball.moon;
        }
        self.tee_guests();
        self.start_together();
        // The queue behind the grid is the same everywhere.
        self.confirmed = self.slots.iter().map(|s| *s > 0).collect();
    }

    /// The server may have changed its mind about any vehicle since we last heard
    /// from it. Those it doesn't mention soon go back on the rails.
    pub fn doubt(&mut self) {
        self.confirmed.fill(false);
        for l in &self.loose {
            self.woken[l.vehicle as usize] = self.tick;
        }
    }

    /// Puts vehicles back that only we believe to be off the rails.
    fn drop_guesses(&mut self) {
        let wrong = |l: &&Loose| {
            let i = l.vehicle as usize;
            !self.confirmed[i] && self.tick - self.woken[i] > self.patience
        };
        for vehicle in self.loose.iter().filter(|l| l.empty.is_none_or(|e| e.keeper.is_none())).filter(wrong).map(|l| l.vehicle).collect::<Vec<_>>() {
            self.rail(vehicle, self.traffic.vehicles[vehicle as usize].start);
        }
    }

    /// Everything that isn't our own car and ball.
    pub(crate) fn move_the_rest(&mut self, events: &mut Vec<Event>) {
        if self.tick % 24 == 1 {
            if self.role == Role::Guided {
                self.drop_guesses();
            }
            self.watch_the_road();
            self.honk(events);
        }
        self.move_vehicles(events);
        for vehicle in std::mem::take(&mut self.evicted) {
            if self.keeper(vehicle) == Some(self.me) && self.role != Role::Host {
                self.enrage(vehicle);
            }
            events.push(Event::Evicted(vehicle));
        }
        if self.role != Role::Guided {
            return;
        }
        let keep = 1.0 - FADE * DT;
        for n in &mut self.nudges {
            (n.x, n.s, n.yaw) = (n.x * keep, n.s * keep, n.yaw * keep);
        }
        self.nudges.retain(|n| n.x.abs() + n.s.abs() + n.yaw.abs() > 0.004);
        self.ball_nudge = plus(Vec3::default(), self.ball_nudge, keep);
        for i in 0..self.guests.len() {
            let mut guest = self.guests[i];
            // On the putting course it rattles on in the cup.
            if !guest.holed || self.putt.is_some() {
                guest.holed |= self.roll(&mut guest.ball, &self.near, 0).0 == BallEvent::Holed;
            }
            guest.nudge = plus(Vec3::default(), guest.nudge, keep);
            self.guests[i] = guest;
        }
    }

    // ------------------------------------------------------------- Traffic

    /// Part of a match, by the server's clock.
    pub fn is_guided(&self) -> bool {
        self.role == Role::Guided
    }

    /// Where to draw a vehicle.
    pub fn shown(&self, index: usize) -> Option<Body> {
        let mut body = self.vehicle(index)?;
        if let Some(n) = self.nudges.iter().find(|n| n.vehicle as usize == index) {
            (body.x, body.s, body.yaw) = (body.x + n.x, body.s + n.s, body.yaw + n.yaw);
        }
        Some(body)
    }

    fn blend(&mut self, index: usize, before: Option<Body>) {
        self.nudges.retain(|n| n.vehicle as usize != index);
        let (Some(a), Some(b)) = (before, self.vehicle(index)) else { return };
        let (x, s) = (a.x - b.x, a.s - b.s);
        if self.role == Role::Guided && x.abs() < FAR && s.abs() < FAR {
            self.nudges.push(Nudge { vehicle: index as u32, x, s, yaw: wrap(a.yaw - b.yaw) });
        }
    }

    /// Takes in how a loose vehicle was some steps ago.
    pub fn settle(&mut self, mut state: Loose, steps_ago: u32) {
        let index = state.vehicle as usize;
        let Some(vehicle) = self.traffic.vehicles.get(index).copied() else { return };
        if self.drives(state.vehicle) {
            // Nobody knows better where our own car is.
            return;
        }
        if state.empty.is_some() && self.vehicle(index).is_some() && self.loose_at(index).is_none_or(|l| l.empty.is_none()) {
            self.evicted.push(state.vehicle);
        }
        if state.vehicle == self.ride && self.foot.is_some() && let Some(e) = &mut state.empty {
            // The car we left. The server may not have heard of our last repair yet, but
            // after that it knows best.
            if self.mended > 0 && self.tick - self.mended < self.patience {
                e.damage = self.car.damage;
            } else {
                self.car.damage = e.damage;
            }
        }
        self.taken[index] = false;
        let before = self.shown(index);
        for _ in 0..steps_ago {
            if !state.is_gone() {
                state.step(&vehicle, self.road, self.traffic.hole, DT);
            }
        }
        self.put(state);
        if self.role == Role::Guided {
            self.confirmed[index] = true;
        }
        self.blend(index, before);
    }

    /// Puts a vehicle back on the rails, from `start`.
    pub fn rail(&mut self, vehicle: u32, start: i64) {
        let index = vehicle as usize;
        if index >= self.traffic.vehicles.len() || self.drives(vehicle) {
            return;
        }
        self.taken[index] = false;
        let before = self.shown(index);
        let start = if self.is_cut_up() { start } else { start.rem_euclid(LOOP_LENGTH as i64 * UNITS) };
        self.traffic.change(index).start = start;
        self.loose.retain(|l| l.vehicle != vehicle);
        if self.role == Role::Guided {
            self.confirmed[index] = false;
        }
        self.renumber();
        self.blend(index, before);
    }

    // --------------------------------------------------------------- Balls

    /// Moves a ball one step. `ago` tells how many steps in the past that is.
    /// Returns what happened and how hard traffic hit it.
    pub(crate) fn roll(&self, ball: &mut Ball, near: &[u32], ago: u32) -> (BallEvent, f32) {
        if let Some(round) = &self.putt {
            if !ball.teed {
                self.off_empty(ball);
            }
            self.off_sitter(ball);
            return (round.map().roll(ball, Some(round.ticks(self.tick - ago)), DT), 0.0);
        }
        let mut force = 0.0;
        // Traffic leaves the ball alone until the first shot.
        let near = if ball.teed { &[] } else { near };
        let back = ago as f32 * DT;
        for &i in near {
            let i = i as usize;
            let v = match self.loose_at(i) {
                Some(l) if l.is_gone() => continue,
                Some(l) => Body { x: l.body.x - l.body.vx * back, s: l.body.s - l.body.vs * back, ..l.body },
                None => self.traffic.body(i, (self.tick - ago) as f32 / TICK_RATE as f32),
            };
            if (v.s - ball.pos.s).abs() < 10.0 && v.y > -LIP && !self.is_sent(i, &v) {
                // As seen from the ball, if the ground moves under either.
                let past = match (self.carried(i, &v), self.road.carry(ball.pos.x, ball.pos.s)) {
                    (None, None) => v.vs,
                    (theirs, its) => v.vs + theirs.unwrap_or(0.0) - its.unwrap_or(0.0),
                };
                force = ball.collide(v.x, v.s, past, self.traffic.vehicles[i].kind).max(force);
            }
        }
        if matches!(self.road, Road::MovieStudio | Road::FinalApproach) {
            let (before, tick) = (ball.pos, self.tick - ago);
            let event = ball.step(self.road, DT);
            let struck = if self.road == Road::MovieStudio { studio::strike(ball, before, tick) } else { airport::strike(ball, before, self.beat(tick)) };
            return (if event == BallEvent::None && struck > 2.0 { BallEvent::Barrier } else { event }, force);
        }
        if self.road == Road::QuarryDrop {
            self.blow_up(ball, self.tick - ago);
        }
        (ball.step(self.road, DT), force)
    }

    /// Plays a ball forward from some steps ago. Stops in the hole.
    fn catch_up(&self, ball: &mut Ball, steps_ago: u32) -> bool {
        let steps = steps_ago.min(self.tick);
        let reach = 30.0 + 100.0 * steps as f32 * DT;
        let near: Vec<u32> = (0..self.traffic.vehicles.len())
            .filter(|&i| self.vehicle(i).is_some_and(|v| (v.s - ball.pos.s).abs() < reach))
            .map(|i| i as u32)
            .collect();
        if self.putt.is_some() {
            return (0..steps).rev().fold(false, |holed, ago| holed | (self.roll(ball, &near, ago).0 == BallEvent::Holed));
        }
        (0..steps).rev().any(|ago| self.roll(ball, &near, ago).0 == BallEvent::Holed)
    }

    /// Takes in how our own ball was some steps ago, after somebody else hit it.
    pub fn settle_ball(&mut self, mut ball: Ball, steps_ago: u32) {
        if self.phase == Phase::Done {
            return;
        }
        let before = self.ball_shown();
        ball.moon = self.ball.moon;
        // If this ends in the hole, the next step will notice.
        self.catch_up(&mut ball, steps_ago);
        self.ball = ball;
        if let Some(round) = &mut self.putt {
            // It may be out of the pit. If it isn't, the next step will notice.
            round.lost = None;
        }
        self.ball_nudge = gap(before, ball.pos);
    }

    /// Where to draw our own ball.
    pub fn ball_shown(&self) -> Vec3 {
        plus(self.ball.pos, self.ball_nudge, 1.0)
    }

    /// Takes in how another player's ball was some steps ago.
    pub fn settle_guest(&mut self, id: u8, mut ball: Ball, steps_ago: u32) {
        ball.moon = self.ball.moon;
        let holed = self.catch_up(&mut ball, steps_ago);
        if let Some(guest) = self.guests.iter_mut().find(|g| g.id == id) {
            let nudge = gap(guest.shown(), ball.pos);
            *guest = Guest { ball, holed, nudge, ..*guest };
        }
    }

    /// Our car against the others' balls. A ball on its tee waits for its owner,
    /// or the first car away would scatter everyone's.
    pub(crate) fn strike_guests(&mut self, lob: bool, events: &mut Vec<Event>) {
        for i in 0..self.guests.len() {
            let guest = &mut self.guests[i];
            if guest.ball.teed || guest.holed || guest.watching || !guest.hits {
                continue;
            }
            let Some((after, meeting)) = hit(&self.car, &guest.ball, self.road, lob) else { continue };
            guest.ball = after;
            if !self.struck.contains(&guest.id) {
                self.struck.push(guest.id);
            }
            if meeting > 2.5 && self.guest_cooldown <= 0.0 {
                self.guest_cooldown = 0.15;
                events.push(Event::HitOther(meeting));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(slot: usize) -> World {
        let mut w = World::new(5, 50.0).with_slot(slot);
        w.show_intro();
        w.guide(&[7]);
        w
    }

    #[test]
    fn four_players_wait_in_four_places_and_no_traffic_touches_them() {
        let mut server = World::host(5, 50.0, Road::default(), Mode::Golf);
        let mut players: Vec<World> = (0..4).map(player).collect();
        for tick in 1..=GO_TICK {
            server.step_traffic(&mut Vec::new());
            for w in &mut players {
                w.step(Input { steer: 0.5, throttle: 1.0, handbrake: true, ..Input::default() }, &mut Vec::new());
            }
            if tick % 60 != 0 {
                continue;
            }
            let cars: Vec<Body> = players.iter().map(|w| w.car.body()).collect();
            for (i, a) in cars.iter().enumerate() {
                assert_eq!((a.x, a.s), grid(i));
                assert!(cars[..i].iter().all(|b| a.touches(b).is_none()));
            }
            for i in 0..server.traffic.vehicles.len() {
                let v = server.vehicle(i);
                assert!(players.iter().all(|w| w.vehicle(i) == v), "vehicle {i} at step {tick}");
                assert!(cars.iter().all(|c| v.is_none_or(|v| c.touches(&v).is_none())));
            }
        }
        assert!(players.iter().all(|w| w.phase == Phase::Playing));
        assert!(players[0].car.steered > 0.0);
    }
}
