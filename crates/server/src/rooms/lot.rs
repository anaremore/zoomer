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
            let Some(traffic) = &mut self.traffic else { break };
            // Each place comes with a car, and somebody else may be driving that one still.
            let taken = |slot: u8| self.seats.iter().any(|s| s.playing && (s.slot == slot || s.sits() && s.ride == traffic.own(slot.into())));
            let Some(slot) = (0..sim::PLAYERS as u8).find(|slot| !taken(*slot)) else { break };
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
            (seat.idle, seat.pushed, seat.punched) = (tick, tick, 0);
            seat.last = State { tick, ride, body: Body::Driving(Car::of(&car, 0.0, 0.0)), ..State::default() };
            let id = seat.id;
            self.tell(&[news]);
            self.catch_up(id);
            changed = true;
        }
        changed
    }

    /// Whoever is there can have another car at any time, and the others see it change.
    pub(super) fn swap_car(&mut self, player: u8) {
        if !self.setup.is_meet() || !matches!(self.phase, Phase::Playing { .. }) {
            return;
        }
        let (Some(seat), Some(traffic)) = (self.seats.iter_mut().find(|s| s.id == player && s.playing), &mut self.traffic) else { return };
        let own = traffic.own(seat.slot.into());
        traffic.set_player(seat.slot.into(), seat.car, seat.color.into());
        seat.playing_in = seat.car;
        if seat.ride == own {
            seat.driving = seat.car;
        }
    }

    /// Nobody else loses anything because the host closes the meet, and the host doesn't get out of a hand that way.
    fn end_hands(&mut self) {
        let host = self.host;
        self.pit.iter_mut().for_each(|p| p.cut_short(host));
        self.parlor.iter_mut().for_each(|p| p.cut_short(host));
        for seat in &mut self.seats {
            // Also hands that had ended before, and of whoever has no seat there any more: with the line gone they may not know.
            let tables = [self.pit.as_ref().map(|p| &p.table.last), self.parlor.as_ref().map(|p| &p.table.last)];
            seat.settled.extend(tables.into_iter().flatten().flatten().filter(|l| l.0 == seat.id).map(|l| l.1));
            let old = seat.settled.len().saturating_sub(protocol::cards::SETTLED);
            seat.settled.drain(..old);
        }
        (self.pit, self.parlor) = (None, None);
        // The next meet has a clock of its own.
        self.bunker = slots::Bunker::default();
    }

    /// The host sends everybody back to the lobby.
    pub(super) fn close_meet(&mut self) -> Option<Notice> {
        if !self.setup.is_meet() || !matches!(self.phase, Phase::Playing { .. }) {
            return Some(Notice::NotNow);
        }
        self.end_hands();
        self.lobby();
        None
    }
}
