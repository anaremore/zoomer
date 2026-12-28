//! Players out of their cars, as sent many times per second. See `sim::Walker`.

use serde::{Deserialize, Serialize};

use crate::{cm, mrad};

/// Centimeters, cm/s and thousandths of a radian, like everything that moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Foot {
    pub x: i16,
    pub y: i16,
    pub s: i32,
    pub yaw: i16,
    pub vx: i16,
    pub vy: i16,
    pub vs: i16,
    pub act: Act,
    /// How long they have been doing that, in twentieths of a second.
    pub since: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act {
    #[default]
    Free,
    Fixing,
    Tumbling,
    Rising,
    Leaving,
    /// Wants to get into this vehicle. The server answers by making them its keeper.
    Entering(u16),
    Punching,
    /// Sits beside the player who drives this vehicle. `News::seats` says who has a place.
    Riding(u16),
}

/// Someone who has died and isn't back yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Haunt {
    pub foot: Foot,
    /// The step at which it began.
    pub since: u32,
    /// The vehicle they ride on.
    pub on: Option<u16>,
}

/// What a car does after throwing its driver out. In a crash nobody can guess that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wreck {
    pub x: i16,
    pub s: i32,
    pub yaw: i16,
    pub vx: i16,
    pub vs: i16,
    pub spin: i16,
    /// On a hilly road, if it isn't flat on the ground.
    pub air: Option<crate::Air>,
}

impl Wreck {
    pub fn of(b: &sim::Body) -> Self {
        Self {
            x: cm(b.x) as i16,
            s: cm(b.s) as i32,
            yaw: mrad(sim::wrap(b.yaw)),
            vx: cm(b.vx) as i16,
            vs: cm(b.vs) as i16,
            spin: mrad(b.spin),
            air: None,
        }
    }

    /// `like` has the size and weight.
    pub fn body(&self, like: sim::Body) -> sim::Body {
        let m = |cm: i16| cm as f32 / 100.0;
        sim::Body {
            x: m(self.x),
            s: self.s as f32 / 100.0,
            yaw: self.yaw as f32 / 1000.0,
            vx: m(self.vx),
            vs: m(self.vs),
            spin: self.spin as f32 / 1000.0,
            ..like
        }
    }
}

impl Foot {
    pub fn of(w: &sim::Walker) -> Self {
        let (act, since) = match w.act {
            sim::Act::Free if w.fixing => (Act::Fixing, 0.0),
            sim::Act::Free => (Act::Free, 0.0),
            sim::Act::Tumbling(t) => (Act::Tumbling, t),
            sim::Act::Rising(t) => (Act::Rising, t),
            sim::Act::Leaving(t) => (Act::Leaving, t),
            sim::Act::Entering(vehicle, t) => (Act::Entering(vehicle as u16), t),
            sim::Act::Punching(t) => (Act::Punching, t),
            sim::Act::Riding(vehicle) => (Act::Riding(vehicle as u16), 0.0),
        };
        Self {
            x: cm(w.x) as i16,
            y: cm(w.y) as i16,
            s: cm(w.s) as i32,
            yaw: mrad(sim::wrap(w.yaw)),
            vx: cm(w.vx) as i16,
            vy: cm(w.vy) as i16,
            vs: cm(w.vs) as i16,
            act,
            since: (since * 20.0).round() as u8,
        }
    }

    pub fn walker(&self) -> sim::Walker {
        let m = |cm: i16| cm as f32 / 100.0;
        let since = self.since as f32 / 20.0;
        sim::Walker {
            y: m(self.y),
            vx: m(self.vx),
            vy: m(self.vy),
            vs: m(self.vs),
            act: match self.act {
                Act::Free | Act::Fixing => sim::Act::Free,
                Act::Tumbling => sim::Act::Tumbling(since),
                Act::Rising => sim::Act::Rising(since),
                Act::Leaving => sim::Act::Leaving(since),
                Act::Entering(vehicle) => sim::Act::Entering(vehicle as u32, since),
                Act::Punching => sim::Act::Punching(since),
                Act::Riding(vehicle) => sim::Act::Riding(vehicle as u32),
            },
            fixing: self.act == Act::Fixing,
            ..sim::Walker::at(m(self.x), self.s as f32 / 100.0, self.yaw as f32 / 1000.0)
        }
    }

    /// Where they are some time later if they keep going.
    pub fn ahead(&self, road: sim::Road, seconds: f32) -> sim::Walker {
        let mut w = self.walker();
        // People turn on the spot, so guess less far than for cars.
        let t = seconds.clamp(0.0, 0.35);
        w.s += w.vs * road.gain(w.x, w.s) * t;
        w.x = road.keep_in(w.x + w.vx * t, w.s, 0.0);
        w.y = (w.y + w.vy * t - 7.0 * t * t).max(0.0);
        let on = |a: f32| a + t;
        w.act = match w.act {
            sim::Act::Free => sim::Act::Free,
            sim::Act::Tumbling(a) => sim::Act::Tumbling(on(a)),
            sim::Act::Rising(a) => sim::Act::Rising(on(a)),
            sim::Act::Leaving(a) => sim::Act::Leaving(on(a)),
            sim::Act::Entering(v, a) => sim::Act::Entering(v, on(a)),
            sim::Act::Punching(a) => sim::Act::Punching(on(a)),
            sim::Act::Riding(v) => sim::Act::Riding(v),
        };
        w
    }

    /// Fastest that anyone can move while doing this, in cm/s. `before` is how fast
    /// they went when it began.
    pub fn limit(&self, before: i64) -> i64 {
        match self.act {
            Act::Free | Act::Fixing | Act::Rising | Act::Punching => 11_00,
            Act::Leaving => 15_00,
            Act::Entering(_) => 25_00,
            Act::Tumbling => before.max(38_00) + 2_00,
            // As fast as the car. The server compares them with that one.
            Act::Riding(_) => i16::MAX.into(),
        }
    }

    /// The vehicle that somebody else drives them in.
    pub fn rides(&self) -> Option<u16> {
        if let Act::Riding(vehicle) = self.act { Some(vehicle) } else { None }
    }

    pub fn pace(&self) -> i64 {
        (self.vx as f32).hypot(self.vs as f32) as i64
    }
}
