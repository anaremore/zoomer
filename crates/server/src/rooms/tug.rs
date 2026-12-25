//! Tug of War. The ball rolls in the world of `Traffic`, which also counts the goals. This is about who is on which side,
//! who may push it, who hears of it, and what comes of it.

use super::*;

/// How long everybody gets to see how it ended.
const AFTERWARDS: u32 = 5 * TICK_RATE;

impl Party {
    /// A player says how hard they push, at the step of what they just said about their car.
    pub(super) fn heave(&mut self, id: u8, effort: &Effort) {
        let road = sim::Road::from_index(self.setup.road);
        let Some(seat) = self.seats.iter().find(|s| s.id == id && s.playing && !s.gone) else { return };
        let at = seat.last.tick;
        let flags = if let Body::Driving(car) = seat.last.body { car.flags } else { CRASHED };
        let drives = flags & CRASHED == 0 && seat.result.is_none();
        let car = seat.body(road, at).filter(|_| drives).map(|body| (seat.driving, body, flags & BOOSTING != 0));
        if let Some(traffic) = &mut self.traffic {
            traffic.heave(seat.slot, effort.at(at), car);
        }
    }

    /// Everybody's place on the grid, which says their team. Bots fill it up, so two people play against each other, each
    /// with a bot. Four have somebody else with them in every match.
    pub(super) fn sides(&self) -> Vec<u8> {
        let ids = |bot: bool| self.seats.iter().filter(move |s| s.playing && s.bot.is_some() == bot).map(|s| s.id);
        let mut people: Vec<u8> = ids(false).collect();
        if people.len() > 2 {
            let rest = people.len() - 1;
            people[1..].rotate_left(self.matches as usize % rest);
        }
        people.extend(ids(true));
        people
    }

    /// Who is still there, for the referee.
    pub(super) fn count_sides(&mut self) {
        if !self.setup.is_tug() {
            return;
        }
        let of = |team: usize, gone: bool| self.seats.iter().filter(|s| s.playing && s.gone == gone && sim::tug::team(s.slot.into()) == team).count();
        let (play, left) = ([of(0, false), of(1, false)], [of(0, true), of(1, true)]);
        if let Some(traffic) = &mut self.traffic {
            traffic.teams(play, left);
        }
    }

    /// Ends the match some time after the last goal. Returns whether anything changed.
    pub(super) fn keep_tugging(&mut self, tick: u32) -> bool {
        let Some(game) = self.tug_so_far().map(|t| t.stand().game) else { return false };
        let Some(over) = game.over else { return false };
        let since = *self.tugged.get_or_insert(tick);
        if tick < since + AFTERWARDS {
            return false;
        }
        let finish = Finish { ticks: since.saturating_sub(GO_TICK), strokes: 0, style_strokes: 0, helped: false };
        for seat in self.seats.iter_mut().filter(|s| s.playing && !s.gone) {
            let team = sim::tug::team(seat.slot.into());
            let holed = over == sim::tug::Ending::Won(team as u8);
            seat.result = Some(Score { finish, holed, won: None, points: game.goals[team].into() });
        }
        self.end_if_done();
        true
    }

    /// Goals of a seat's team.
    pub(super) fn goals_of(&self, seat: &Seat) -> u32 {
        self.tug_so_far().map_or(0, |t| t.goals[sim::tug::team(seat.slot.into())].into())
    }

    /// Tells everybody where that got it.
    pub(super) fn tell_tug(&self) {
        if let Some(tug) = self.tug_so_far() {
            self.audience().for_each(|s| s.outbox.tug(tug));
        }
    }

    pub(super) fn tug_so_far(&self) -> Option<protocol::Tug> {
        self.traffic.as_ref()?.tug()
    }
}
