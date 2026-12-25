//! The machines in the casino: who sits at which, and where the reels stop. See `protocol::slots`.

use protocol::slots::{Bunker as Sand, ENTRY, Find, Play, REEL, TURN, Wish, opens};
use sim::casino::{MACHINES, TAKEN};

use super::*;

/// To pick a trap, and to see what was in all of them.
const PICK: u32 = 12 * TICK_RATE;
const LOOK: u32 = 3 * TICK_RATE;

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
                    self.plays.push(Play { player, machine, pull, stops: [(); 3].map(|()| cards::pick(REEL.len()) as u8), bunker: None, last: None });
                    return true;
                }
                false
            }
            (Wish::Rise, Some(at)) => {
                self.plays.remove(at);
                true
            }
            (Wish::Pull, Some(at)) if self.plays[at].bunker.is_none() => {
                // Getting up and sitting down again doesn't make a machine any faster.
                let slot = self.ready.iter().position(|r| r.0 == player && r.1 > 0).or_else(|| self.ready.iter().position(|r| r.1 <= now));
                let Some(ready) = slot.map(|i| &mut self.ready[i]).filter(|r| r.1 <= now) else { return false };
                *ready = (player, now + TURN);
                let play = &mut self.plays[at];
                play.pull = play.pull.wrapping_add(1);
                play.stops = [(); 3].map(|()| cards::pick(REEL.len()) as u8);
                play.bunker = opens(play.stops).then_some(Sand { dig: 0, won: ENTRY, picked: None, until: now + TURN + PICK });
                true
            }
            (Wish::Dig(trap), Some(at)) => self.dig(at, trap, now),
            _ => false,
        }
    }

    fn dig(&mut self, at: usize, trap: u8, now: u32) -> bool {
        let Some(sand) = self.plays[at].bunker.as_mut().filter(|b| b.picked.is_none() && trap < 3) else { return false };
        let mut finds = Find::ALL;
        for i in [2, 1] {
            finds.swap(i, cards::pick(i + 1));
        }
        sand.won += finds[usize::from(trap)].brings(sand.dig);
        (sand.picked, sand.until) = (Some((trap, finds)), now + LOOK);
        true
    }

    /// Whether anything happened by itself.
    fn step(&mut self, now: u32) -> bool {
        let mut changed = false;
        for at in 0..self.plays.len() {
            let Some(sand) = self.plays[at].bunker.filter(|b| b.until <= now) else { continue };
            changed = true;
            match sand.picked {
                // Whoever can't decide gets the one in the middle.
                None => _ = self.dig(at, 1, now),
                Some((trap, finds)) => {
                    let again = finds[usize::from(trap)] == Find::Ball && sand.dig < 2;
                    let play = &mut self.plays[at];
                    play.bunker = again.then_some(Sand { dig: sand.dig + 1, picked: None, until: now + PICK, ..sand });
                    if !again {
                        play.last = Some((play.pull, sand.won));
                    }
                }
            }
        }
        changed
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
        let stepped = self.step_now().is_some_and(|now| self.bunker.step(now));
        stepped || self.bunker.plays.len() != count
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

    #[test]
    fn the_bunker_is_dug_up_once_or_goes_on() {
        let mut won = Vec::new();
        for _ in 0..200 {
            let mut b = Bunker::default();
            assert!(b.wish(0, Wish::Sit(3), 1) && !b.wish(0, Wish::Dig(0), 2));
            b.plays[0].bunker = Some(Sand { dig: 0, won: ENTRY, picked: None, until: 100 });
            assert!(!b.wish(0, Wish::Pull, 3) && !b.wish(0, Wish::Dig(3), 3));
            let mut now = 3;
            while let Some(sand) = b.plays[0].bunker {
                if sand.picked.is_none() && sand.dig == 0 {
                    assert!(b.wish(0, Wish::Dig(2), now) && !b.wish(0, Wish::Dig(1), now));
                } else {
                    // The rest goes on by itself.
                    now = sand.until;
                    assert!(!b.step(now - 1) && b.step(now));
                }
                let play = b.plays[0];
                assert_eq!(play.last, play.bunker.is_none().then_some((play.pull, sand.won)));
                won.extend(play.last.map(|l| l.1));
            }
        }
        assert!(won.len() == 200 && won.iter().all(|w| [2, 6, 8, 14, 16, 26, 36].contains(w)));
    }
}
