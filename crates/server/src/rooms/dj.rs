//! What DJ Mulligan plays at the mall. See `protocol::dj`.

use protocol::dj::{Favor, Show, Wish};

use super::*;

fn dice() -> u32 {
    u32::from_le_bytes(random())
}

impl Party {
    fn has_dj(&self) -> bool {
        self.setup.is_meet() && self.setup.road == sim::Road::CarMeet.index()
    }

    pub(super) fn ask_dj(&mut self, player: u8, song: u8) -> Option<Notice> {
        let plays = self.seats.iter().any(|s| s.id == player && s.playing);
        let taken = plays && !self.closing && self.dj.as_mut().is_some_and(|dj| dj.ask(Wish { song, player }));
        (!taken).then_some(Notice::NotNow)
    }

    /// Whoever gives it pays once they see it in `Show::tip`, so a refusal costs nothing.
    pub(super) fn tip_dj(&mut self, player: u8, favor: Favor) -> Option<Notice> {
        let now = self.step_now().filter(|_| !self.closing && self.seats.iter().any(|s| s.id == player && s.playing));
        let taken = now.is_some_and(|now| self.dj.as_mut().is_some_and(|dj| dj.take(now, player, favor)));
        (!taken).then_some(Notice::NoTip)
    }

    /// Begins, goes on to the next song and ends with the meet. Whether anything changed.
    pub(super) fn keep_dj(&mut self) -> bool {
        let Some(now) = self.step_now().filter(|_| self.has_dj()) else { return self.dj.take().is_some() };
        let Some(dj) = &mut self.dj else {
            self.dj = Some(Show::new(now, dice()));
            return true;
        };
        let count = dj.next.len();
        // Whoever has left won't hear it.
        dj.next.retain(|w| self.seats.iter().any(|s| s.id == w.player && s.playing && !s.gone));
        let fewer = dj.next.len() != count;
        dj.step(now, dice()) | fewer
    }
}
