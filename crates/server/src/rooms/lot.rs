//! Car Meet: a lobby in front of the mall. Nobody wins, it has no end of its own, and people come and go
//! while it lasts. It is over when the host says so, or when nobody is left.

use super::*;

impl Party {
    /// How many it takes to begin. The first one at a meet can wait there for the others.
    pub(super) fn fewest(&self) -> usize {
        if self.setup.is_meet() { 1 } else { 2 }
    }

    /// Gives a place to everybody who came in since. Returns whether there was anybody.
    pub(super) fn let_in(&mut self, now: u64) -> bool {
        let Phase::Playing { start, .. } = self.phase else { return false };
        if !self.setup.is_meet() {
            return false;
        }
        let tick = tick_at(start, now);
        let mut changed = false;
        while let Some(at) = self.seats.iter().position(|s| !s.playing && s.is_there() && s.bot.is_none()) {
            let taken = |slot: u8| self.seats.iter().any(|s| s.playing && s.slot == slot);
            let Some(slot) = (0..sim::PLAYERS as u8).find(|slot| !taken(*slot)) else { break };
            let Some(traffic) = &mut self.traffic else { break };
            let seat = &mut self.seats[at];
            traffic.set_player(slot.into(), seat.car, seat.color.into());
            let ride = traffic.own(slot.into());
            // Whoever had this place before may have left a car somewhere.
            let news = traffic.drive_off(ride);
            let (x, s) = sim::grid(slot.into());
            let mut car = sim::Car::new(seat.car);
            (car.x, car.s) = (x, s);
            (seat.playing, seat.watching, seat.reading) = (true, false, false);
            (seat.slot, seat.ride, seat.driving, seat.playing_in) = (slot, ride, seat.car, seat.car);
            (seat.wants, seat.lead, seat.strikes, seat.work, seat.fell) = (None, 0, 0, 0, 0);
            seat.claimed = protocol::Damage::default();
            (seat.lives, seat.result, seat.downhill) = (Lives::default(), None, false);
            (seat.idle, seat.pushed) = (tick, tick);
            seat.last = State { tick, ride, body: Body::Driving(Car::of(&car, 0.0, 0.0)), ..State::default() };
            let id = seat.id;
            self.tell(&[news]);
            self.catch_up(id);
            changed = true;
        }
        changed
    }

    /// The host sends everybody back to the lobby.
    pub(super) fn close_meet(&mut self) -> Option<Notice> {
        if !self.setup.is_meet() || !matches!(self.phase, Phase::Playing { .. }) {
            return Some(Notice::NotNow);
        }
        self.lobby();
        None
    }
}
