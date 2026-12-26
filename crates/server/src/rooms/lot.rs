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
            // Each place comes with a car, and somebody else may be driving that one still. If it is the last one, both have
            // it, or whoever came in would wait for as long as the other one likes. It is one car again when one gets out.
            let free = |slot: &u8| self.seats.iter().all(|s| !s.playing || s.slot != *slot);
            let driven = |slot: &u8| self.seats.iter().any(|s| s.playing && s.sits() && s.ride == traffic.own((*slot).into()));
            let Some(slot) = (0..sim::PLAYERS as u8).filter(free).min_by_key(driven) else { break };
            let seat = &mut self.seats[at];
            traffic.set_player(slot.into(), seat.car, seat.color.into());
            let ride = traffic.own(slot.into());
            // Whoever had this place before may have left a car somewhere.
            let news = traffic.drive_off(ride);
            let (x, s) = sim::meet::grid(slot.into());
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
            (seat.claimed, seat.last.damage) = Default::default();
        }
        // It is as good as new, also where nobody sits in it.
        if let Some(news) = traffic.mend(own, sim::Damage::default()) {
            self.tell(&[news]);
        }
    }

    /// The host sends everybody back to the lobby. The hands and bonuses that are on are played to their end before
    /// that, so that it neither costs nor saves anybody anything.
    pub(super) fn close_meet(&mut self) -> Option<Notice> {
        if !self.setup.is_meet() || !matches!(self.phase, Phase::Playing { .. }) {
            return Some(Notice::NotNow);
        }
        self.closing = true;
        self.shut();
        None
    }

    /// While the host closes the meet: a table is gone once its hand is over, and with the last one everybody goes to the
    /// lobby. This has to come before the tables go on, or they would deal again. Whether anything changed.
    pub(super) fn shut(&mut self) -> bool {
        let Some(now) = self.step_now().filter(|_| self.closing) else { return false };
        let pit = self.pit.take_if(|p| !p.is_on(now)).map(|p| p.table.last);
        let parlor = self.parlor.take_if(|p| !p.is_on(now)).map(|p| p.table.last);
        let lasts = [pit, parlor];
        for seat in &mut self.seats {
            // Also hands that had ended before, and of whoever has no seat there any more: with the line gone they may not know.
            seat.settled.extend(lasts.iter().flatten().flatten().filter(|l| l.0 == seat.id).map(|l| l.1));
            let old = seat.settled.len().saturating_sub(protocol::cards::SETTLED);
            seat.settled.drain(..old);
        }
        // A bonus stands still while the line is lost, so nobody waits for that.
        let bonus = self.bunker.plays.iter().any(|p| p.bonus().is_some() && self.seats.iter().any(|s| s.id == p.player && s.lost.is_none()));
        if self.pit.is_none() && self.parlor.is_none() && !bonus {
            self.lobby();
            return true;
        }
        lasts.iter().any(Option::is_some)
    }
}
