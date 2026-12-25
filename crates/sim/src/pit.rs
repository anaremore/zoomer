//! The hole at the end of a golf course, for everything that isn't a ball. Cars that
//! don't go round it drop in. Traffic knows it is there and bends its lanes around
//! it, apart from the odd driver who is looking at their phone.

use crate::*;

/// Gone this far below the road, there is no way out any more. Anything faster than
/// about 80 mph is across before that.
pub const LIP: f32 = 0.27;
/// Lanes bend around the hole over this distance.
const APPROACH: f32 = 60.0;
/// And are out of the way this far before its edge.
const CLEAR: f32 = 9.0;
/// How long somebody lies in the hole before the tow truck has been.
const TOWED: f32 = 7.0;

/// Whether this spot is over the hole.
pub fn over_hole(x: f32, s: f32) -> bool {
    x.abs() < HOLE_HALF_SIZE && (s - COURSE_LENGTH).abs() < HOLE_HALF_SIZE
}

/// How high something is that may be on its way into the hole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fall {
    pub y: f32,
    pub rise: f32,
}

impl Fall {
    /// Too far down to get out.
    pub fn caught(&self) -> bool {
        self.y < -LIP
    }

    /// Falls for one step while over the hole, and otherwise bumps back onto the road.
    pub fn step(&mut self, over: bool, dt: f32) {
        if !over && !self.caught() {
            *self = Self::default();
            return;
        }
        self.rise -= GRAVITY * dt;
        self.y += self.rise * dt;
        if self.y < -HOLE_DEPTH {
            self.y = -HOLE_DEPTH;
            self.rise = if self.rise < -2.0 { self.rise * -0.25 } else { 0.0 };
        }
    }
}

impl Body {
    /// Whether it is short enough to fall in. Buses and trucks reach across.
    pub fn fits_hole(&self) -> bool {
        self.half_length < HOLE_HALF_SIZE
    }

    /// Bounces off the walls down there.
    pub(crate) fn off_pit_walls(&mut self) {
        let room = |reach: f32| (HOLE_HALF_SIZE - reach).max(0.0);
        let (x, s) = (room(self.reach((1.0, 0.0))), room(self.reach((0.0, 1.0))));
        for (at, speed, middle, room) in
            [(&mut self.x, &mut self.vx, 0.0, x), (&mut self.s, &mut self.vs, COURSE_LENGTH, s)]
        {
            let off = *at - middle;
            if off.abs() > room {
                *at = middle + room.signed_like(off);
                if off * *speed > 0.0 {
                    *speed *= -0.2;
                    self.spin *= 0.5;
                }
            }
        }
    }
}

impl Traffic {
    /// Where a driver steers at a place along the road: their lane, or round the hole.
    /// Also how much that line slants there.
    pub fn line(&self, index: usize, s: f32) -> (f32, f32) {
        let v = &self.vehicles[index];
        let from = s - COURSE_LENGTH;
        let start = HOLE_HALF_SIZE + CLEAR;
        if !self.hole || from.abs() > start + APPROACH || v.x.abs() > HALF_ROAD || self.is_distracted(index) {
            return (v.x, 0.0);
        }
        let out = match (v.x.abs() / LANE_WIDTH) as usize {
            0 => 2.95,
            1 => 1.8,
            _ => 0.85,
        } * v.x.sign();
        let t = ((start + APPROACH - from.abs()) / APPROACH).clamp(0.0, 1.0);
        let slant = -6.0 * t * (1.0 - t) / APPROACH * from.sign();
        (v.x + out * t * t * (3.0 - 2.0 * t), out * slant)
    }

    /// Doesn't see the hole coming.
    pub fn is_distracted(&self, index: usize) -> bool {
        let v = &self.vehicles[index];
        self.hole && v.x.abs() < LANE_WIDTH && matches!(v.kind, Kind::Car | Kind::Van) && v.color / 10 % 10 == 3
    }

    /// Seconds since a vehicle on the rails went over the edge.
    fn fell(&self, index: usize, s: f32) -> Option<f32> {
        if !self.is_distracted(index) {
            return None;
        }
        let speed = self.vehicles[index].speed;
        let past = (s - COURSE_LENGTH) * speed.sign() + HOLE_HALF_SIZE;
        (past > 0.0).then(|| past / speed.abs())
    }

    /// On the rails, but in the hole or already towed out of it.
    pub(crate) fn is_down(&self, index: usize, time: f32) -> bool {
        // Hardly anybody can fall, and only for those it matters where they are.
        self.is_distracted(index) && self.fell(index, self.position(index, time)).is_some()
    }

    /// Nowhere, until it comes round again.
    pub(crate) fn is_towed(&self, index: usize, time: f32) -> bool {
        self.is_distracted(index) && self.fell(index, self.position(index, time)).is_some_and(|t| t > TOWED)
    }

    /// Puts a body where a distracted driver ends up.
    pub(crate) fn drop_in(&self, index: usize, body: &mut Body) {
        let Some(t) = self.fell(index, body.s) else { return };
        body.y = (-0.5 * GRAVITY * t * t).max(-HOLE_DEPTH);
        let end = HOLE_HALF_SIZE - body.half_length;
        let way = body.vs.sign();
        if (body.s - COURSE_LENGTH) * way > end {
            body.s = COURSE_LENGTH + end * way;
            body.vs = 0.0;
        }
    }
}

impl World {
    /// The player's car over the hole.
    pub(crate) fn fall_in(&mut self, events: &mut Vec<Event>) {
        if !self.traffic.hole {
            return;
        }
        let mut body = self.car.body();
        if (self.quarry.is_some() || !self.car.kind.is_bike()) && self.car.fall.y >= 0.0 && (self.car.fall.y > 0.1 || !over_hole(body.x, body.s)) {
            // Up on a ledge, or flying over it.
            return;
        }
        let before = self.car.fall.caught();
        self.car.fall.step(over_hole(body.x, body.s) && body.fits_hole(), DT);
        if self.car.fall.y < 0.0 {
            // The hole has its own way of holding a car.
            self.car.tumble = None;
        }
        if !self.car.fall.caught() {
            return;
        }
        body.off_pit_walls();
        self.car.take(&body);
        if !before && self.phase == Phase::Playing {
            self.drop_drift();
            self.end_combo();
            if self.crashed <= 0.0 {
                self.crash(events);
            }
            self.crashed = CRASH_SECONDS;
            events.push(Event::FellIn);
        }
    }
}
