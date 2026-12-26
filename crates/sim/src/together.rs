//! Friends in Cut Up who go through the same gap: whoever passes a vehicle closely that a friend has just passed
//! as closely, or passes a moment later, gets something for it. So both do.
//!
//! Everybody has the same traffic there, under the same numbers, so each game finds out by itself.

use crate::*;

/// Seconds from one to the other.
const WITHIN: f32 = 4.0;
/// A friend's car isn't exactly where we see it, so it counts from a little further away than our own.
const REACH: f32 = 1.5;
/// Looks at the friends once in so many steps, and that far around them (m).
const LOOKS: u32 = 8;
const AROUND: f32 = 12.0;

#[derive(Clone, Debug, Default)]
pub(crate) struct Together {
    /// Which vehicles we have passed closely, and when.
    mine: Vec<(u16, f32)>,
    /// The same for the friends.
    theirs: Vec<(u8, u16, f32)>,
    /// Who was right ahead of which friend at the last look.
    ahead: Vec<(u8, u16)>,
}

impl World {
    /// Our car has just passed this one closely.
    pub(crate) fn squeezed_by(&mut self, index: usize) {
        if self.rivals.is_empty() || !self.is_cut_up() {
            return;
        }
        let (tag, now) = (self.tag(index), self.time);
        let mine = &mut self.rivals.together.mine;
        mine.retain(|m| m.0 != tag);
        mine.push((tag, now));
    }

    /// Watches what the friends pass, and pays for what we did together.
    pub(crate) fn mind_friends(&mut self, events: &mut Vec<Event>) {
        if self.rivals.is_empty() || !self.is_cut_up() || !self.tick.is_multiple_of(LOOKS) {
            return;
        }
        let now = self.time;
        let mut all = std::mem::take(&mut self.rivals.together);
        all.mine.retain(|m| now - m.1 < WITHIN);
        all.theirs.retain(|t| now - t.2 < WITHIN);
        let was = std::mem::take(&mut all.ahead);
        let places = self.traffic.vehicles.len() - PLAYERS;
        for (id, friend) in self.friends() {
            for i in 0..places {
                let Some(b) = self.vehicle(i).filter(|b| (b.s - friend.s).abs() < AROUND) else { continue };
                let tag = self.tag(i);
                if b.s > friend.s {
                    all.ahead.push((id, tag));
                } else if was.contains(&(id, tag)) && (b.x - friend.x).abs() - b.half_width - friend.half_width < REACH {
                    all.theirs.push((id, tag, now));
                }
            }
        }
        let both = |t: &(u8, u16, f32)| all.mine.iter().any(|m| m.0 == t.1);
        let same = all.theirs.iter().filter(|t| both(t)).count();
        all.theirs.retain(|t| !both(t));
        self.rivals.together = all;
        if self.crashed > 0.0 || self.phase != Phase::Playing {
            return;
        }
        for _ in 0..same {
            self.combo_left = self.combo_left.max(COMBO_SECONDS * 0.6);
            let points = (cutup::TOGETHER * self.streak()).round();
            events.push(Event::Together(points));
            self.earn(points, events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How often it pays if a friend passes the same car so many seconds after us, that far to the side of us.
    fn pays(after: f32, aside: f32) -> usize {
        let mut w = World::with_mode(3, 130.0, Mode::Race).with_road(Road::CutUp);
        w.start_together();
        (w.phase, w.car.speed) = (Phase::Playing, 0.0);
        let place = (0..w.traffic.vehicles.len() - PLAYERS).max_by(|a, b| w.vehicle(*a).unwrap().s.total_cmp(&w.vehicle(*b).unwrap().s)).unwrap();
        let mut found = Vec::new();
        let begins = w.tick;
        w.see_rivals(w.tick.into(), &[Rival { id: 2, body: w.car.body(), kind: CarKind::Coupe, lean: 0.0, late: 0.0, solid: false }]);
        w.squeezed_by(place);
        for _ in 0..8 * TICK_RATE {
            (w.tick, w.time) = (w.tick + 1, w.time + DT);
            let theirs = w.vehicle(place).unwrap();
            let past = ((w.tick - begins) as f32 * DT - after) * 20.0;
            let body = Body { x: theirs.x + aside, s: theirs.s + past, vs: theirs.vs + 20.0, ..w.car.body() };
            w.see_rivals(w.tick.into(), &[Rival { id: 2, body, kind: CarKind::Coupe, lean: 0.0, late: 0.0, solid: false }]);
            w.mind_friends(&mut found);
        }
        found.iter().filter(|e| matches!(e, Event::Together(_))).count()
    }

    #[test]
    fn a_friend_in_the_same_gap_pays_once() {
        assert_eq!((pays(1.0, 2.6), pays(3.0, -2.6)), (1, 1));
        assert_eq!((pays(6.0, 2.6), pays(1.0, 6.0)), (0, 0));
    }
}
