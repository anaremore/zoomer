//! The machines in the casino: who sits at which, and where the reels stop. See `protocol::slots`.

use protocol::slots::{Play, REEL, TURN, Wish};
use sim::casino::{MACHINES, TAKEN};

use super::*;

#[derive(Default)]
pub(super) struct Bunker {
    pub plays: Vec<Play>,
    /// When each player may pull again.
    ready: [(u8, u32); protocol::MAX_PLAYERS],
}

impl Bunker {
    /// Whether they may.
    pub fn wish(&mut self, player: u8, wish: Wish, now: u32) -> bool {
        let at = self.plays.iter().position(|p| p.player == player);
        match (wish, at) {
            (Wish::Sit(machine), None) => {
                let free = usize::from(machine) < MACHINES && !TAKEN.contains(&usize::from(machine)) && self.plays.iter().all(|p| p.machine != machine);
                if free && self.plays.len() < protocol::MAX_PLAYERS {
                    // Each game pays every pull once, by its number.
                    let pull = u32::from_le_bytes(random()) >> 1;
                    self.plays.push(Play { player, machine, pull, stops: [(); 3].map(|()| cards::pick(REEL.len()) as u8) });
                    return true;
                }
                false
            }
            (Wish::Rise, Some(at)) => {
                self.plays.remove(at);
                true
            }
            (Wish::Pull, Some(at)) => {
                // Getting up and sitting down again doesn't make a machine any faster.
                let slot = self.ready.iter().position(|r| r.0 == player && r.1 > 0).or_else(|| self.ready.iter().position(|r| r.1 <= now));
                let Some(ready) = slot.map(|i| &mut self.ready[i]).filter(|r| r.1 <= now) else { return false };
                *ready = (player, now + TURN);
                let play = &mut self.plays[at];
                play.pull = play.pull.wrapping_add(1);
                play.stops = [(); 3].map(|()| cards::pick(REEL.len()) as u8);
                true
            }
            _ => false,
        }
    }
}

impl Party {
    pub(super) fn at_the_slots(&mut self, player: u8, wish: Wish) -> Option<Notice> {
        let (Some(now), true) = (self.step_now(), self.setup.has_table()) else { return Some(Notice::NotNow) };
        let plays = self.seats.iter().any(|s| s.id == player && s.playing);
        (!plays || self.has_cards(player) || !self.bunker.wish(player, wish, now)).then_some(Notice::NotNow)
    }

    /// Whether they sit at one of the tables.
    pub(super) fn has_cards(&self, player: u8) -> bool {
        self.pit.as_ref().is_some_and(|p| p.table.chair_of(player).is_some()) || self.parlor.as_ref().is_some_and(|p| p.table.seat_of(player).is_some())
    }

    /// Whoever has left gives up the machine. Whether anybody did.
    pub(super) fn keep_slots(&mut self) -> bool {
        let count = self.bunker.plays.len();
        if self.step_now().is_none() {
            self.bunker = Bunker::default();
        }
        let seats = &self.seats;
        self.bunker.plays.retain(|p| seats.iter().any(|s| s.id == p.player && s.playing && !s.gone));
        self.bunker.plays.len() != count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_is_for_one_and_takes_its_time() {
        let mut b = Bunker::default();
        assert!(b.wish(0, Wish::Sit(3), 10) && !b.wish(1, Wish::Sit(3), 10) && !b.wish(1, Wish::Sit(TAKEN[0] as u8), 10));
        assert!(b.wish(1, Wish::Sit(4), 10) && !b.wish(1, Wish::Sit(6), 10));
        assert!(b.wish(0, Wish::Pull, 10) && b.wish(1, Wish::Pull, 11) && !b.wish(0, Wish::Pull, 12));
        assert!(b.wish(0, Wish::Rise, 13) && b.wish(0, Wish::Sit(7), 14) && !b.wish(0, Wish::Pull, 15));
        assert!(b.wish(0, Wish::Pull, 10 + TURN) && !b.wish(2, Wish::Pull, 5000));
    }
}
