//! Who has died how often, and when they may drive again. Only the server counts, by the
//! steps of the match: players can't come back early, or be alive without having waited.

use protocol::{Act, Body, CRASHED, Car, State};
use sim::{AFTERMATH, COURSE_LENGTH, DEADLY, GO_TICK, HAUNT, LIVES, SKIP_AFTER, TICK_RATE};

/// How long somebody may take to hear that they have died, in steps.
const UNHEARD: u32 = 3 * TICK_RATE;
/// A crash is spread over a few updates, and some of it can be brakes. So only what is
/// this much worse than deadly is held against someone who didn't mention it.
const MARGIN: f32 = 1.3;
/// The same for people on foot: nobody is sent flying this fast and gets up, in cm/s.
const FLUNG: i64 = 18_00;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Life {
    #[default]
    Alive,
    /// They were last seen alive at this step.
    Dying(u32),
    /// Since this step.
    Ghost(u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lives {
    pub deaths: u8,
    pub life: Life,
}

impl Lives {
    pub fn is_alive(&self) -> bool {
        self.life == Life::Alive
    }

    pub fn is_out(&self) -> bool {
        self.deaths >= LIVES
    }

    /// The first step at which they can be alive. None once they are out.
    pub fn back_at(&self) -> Option<u32> {
        match self.life {
            Life::Alive => Some(0),
            _ if self.is_out() => None,
            Life::Dying(at) => Some(at.saturating_add(SKIP_AFTER + HAUNT)),
            Life::Ghost(since) => Some(since.saturating_add(HAUNT)),
        }
    }

    /// Whether they can have driven or finished at this step.
    pub fn may_play(&self, tick: u32) -> bool {
        self.back_at().is_some_and(|t| tick >= t)
    }

    /// Out, and long enough for the replay to be over.
    pub fn is_over(&self, tick: u32) -> bool {
        self.is_out() && matches!(self.life, Life::Dying(at) if tick > at.saturating_add(AFTERMATH + UNHEARD))
    }

    pub fn die(&mut self, tick: u32) {
        *self = Self { deaths: self.deaths.saturating_add(1), life: Life::Dying(tick) };
    }

    /// They may not know yet that we think they have died.
    pub fn is_unheard(&self, new: &State) -> bool {
        new.deaths < self.deaths && matches!(self.life, Life::Dying(at) if new.tick < at.saturating_add(UNHEARD))
    }

    /// What it means that they are doing this now, after we last heard from them at step
    /// `last`, and whether they have come back since. None if that can't be.
    pub fn after(&self, last: u32, new: &State) -> Option<(Self, bool)> {
        let mut now = *self;
        if new.deaths > self.deaths {
            // It happened since then, and once at most. Nobody dies before the start.
            let from = last.max(self.back_at()?).max(GO_TICK);
            if new.deaths - self.deaths > 1 || from > new.tick {
                return None;
            }
            now.die(from);
        } else if new.deaths < self.deaths {
            return None;
        }
        let back = match (now.life, new.body) {
            (Life::Alive, Body::Driving(_) | Body::OnFoot(_)) | (Life::Dying(_), Body::Dying(..)) => false,
            (Life::Ghost(since), Body::Ghost(g)) if g.since == since => false,
            (Life::Dying(at), Body::Ghost(g)) if g.since >= at.saturating_add(SKIP_AFTER) && g.since <= new.tick => {
                now.life = Life::Ghost(g.since);
                false
            }
            (Life::Dying(_) | Life::Ghost(_), Body::Driving(_) | Body::OnFoot(_)) if now.may_play(new.tick) => {
                now.life = Life::Alive;
                true
            }
            _ => return None,
        };
        Some((now, back))
    }
}

/// Whether they went through something that nobody survives.
pub fn is_deadly(last: &State, new: &State) -> bool {
    match (last.body, new.body) {
        (Body::Driving(a), Body::Driving(b)) => {
            let velocity = |c: Car| {
                let (sin, cos) = (c.yaw as f32 / 1000.0).sin_cos();
                (c.speed as f32 / 100.0 * sin, c.speed as f32 / 100.0 * cos)
            };
            let (a_x, a_s) = velocity(a);
            let (b_x, b_s) = velocity(b);
            let lost = (a_x - b_x).hypot(a_s - b_s);
            let seconds = new.tick.saturating_sub(last.tick) as f32 / TICK_RATE as f32;
            // Wrecks come back at speed, and the walls of the hole stop anything.
            let hole = (b.s as f32 / 100.0 - COURSE_LENGTH).abs() < 50.0;
            a.flags & CRASHED == 0 && !hole && lost > MARGIN * DEADLY + 45.0 * seconds
        }
        (Body::OnFoot(a), Body::OnFoot(b)) => {
            matches!(a.act, Act::Free | Act::Fixing | Act::Rising) && b.act == Act::Tumbling && b.pace() > FLUNG
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The wheel of a jet takes along whoever does at least 8 m/s, up to its own 70, within one step.
    #[test]
    fn nobody_dies_of_a_push_by_a_jet() {
        let at = |tick: u32, speed: i16| State { tick, body: Body::Driving(Car { s: 2400_00, speed, ..Default::default() }), ..Default::default() };
        assert!(!is_deadly(&at(1000, 8_00), &at(1004, 70_00)));
        assert!(is_deadly(&at(1000, 70_00), &at(1004, 0)));
    }
}
