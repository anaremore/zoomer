//! Divot Downs: a dirt oval, driven three times round to the left.
//!
//! It is as long as every other course, only that its bends come round again: `s` goes on through all the laps, and the
//! same place a lap later is a different `s`. Whatever minds who is close by has to ask `Road::near`.
//!
//! Many wheels have packed a dark line into the clay. Beside it the dirt is loose. The line stays where it is, as
//! ground that changes would have to be the same for everybody.

use crate::{Ground, World, exact::Exact};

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

/// How far to the right the middle of the packed line is, for a bend as sharp as that.
fn line(curvature: f32) -> f32 {
    STRAIGHT + (LOW - STRAIGHT) * (curvature.abs() * RADIUS).min(1.0)
}

/// Both edges of the packed line there.
pub fn packed(s: f32) -> (f32, f32) {
    let middle = line(crate::Road::DivotDowns.curvature(s));
    (middle - WIDE, middle + WIDE)
}

pub(crate) fn ground(x: f32, s: f32) -> Ground {
    let (from, to) = packed(s);
    if x > from && x < to { Ground::Packed } else { Ground::Loose }
}

/// Which time round this is, from 1, and how many there are.
pub fn lap(s: f32) -> (u32, u32) {
    const LAPS: u32 = (crate::COURSE_LENGTH / LAP) as u32;
    (((s.max(0.0) / LAP) as u32 + 1).min(LAPS), LAPS)
}

impl World {
    /// Nobody else drives here.
    pub(crate) fn open_dirt(&mut self) {
        self.keep_traffic(|_| false);
        (self.car.x, self.car.s) = self.road.grid(self.me.into());
        self.refresh_ahead();
    }
}

/// `s` moved by whole laps, to where it is closest to `to`.
pub(crate) fn near(s: f32, to: f32) -> f32 {
    to + (s - to + LAP / 2.0).wrapped(LAP) - LAP / 2.0
}
