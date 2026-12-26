//! The machines in the casino: who sits at which, and where the reels stop. See `protocol::slots`.

use protocol::slots::{BEGINS, Bunker as Sand, DRIVE, ENTRY, Find, HITS, PUTT, Play, REEL, ROLLS, Roll, TURN, Wish, opens, rolls, starts};
use sim::casino::{DOLLAH, MACHINES, TAKEN};

use super::*;

/// To pick a trap or a club, and to see how it ended.
const PICK: u32 = 12 * TICK_RATE;
const LOOK: u32 = 3 * TICK_RATE;
/// Top Dollah is there only once, so whoever pulls nothing for so long gives him up.
const IDLE: u32 = 90 * TICK_RATE;

#[derive(Default)]
pub(super) struct Bunker {
    pub plays: Vec<Play>,
    /// When each player may pull again.
    ready: [(u8, u32); protocol::MAX_PLAYERS],
    /// When anybody last did something at Top Dollah.
    used: u32,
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
                    if usize::from(machine) == DOLLAH {
                        self.used = now;
                    }
                    self.plays.push(Play { player, machine, pull, stops: [(); 3].map(|()| cards::pick(REEL.len()) as u8), ..Play::default() });
                    return true;
                }
                false
            }
            (Wish::Rise, Some(at)) => {
                self.plays.remove(at);
                true
            }
            (Wish::Pull, Some(at)) if self.plays[at].bonus().is_none() => {
                // Getting up and sitting down again doesn't make a machine any faster.
                let slot = self.ready.iter().position(|r| r.0 == player && r.1 > 0).or_else(|| self.ready.iter().position(|r| r.1 <= now));
                let Some(ready) = slot.map(|i| &mut self.ready[i]).filter(|r| r.1 <= now) else { return false };
                *ready = (player, now + TURN);
                let play = &mut self.plays[at];
                if usize::from(play.machine) == DOLLAH {
                    self.used = now;
                }
                play.pull = play.pull.wrapping_add(1);
                play.stops = [(); 3].map(|()| cards::pick(REEL.len()) as u8);
                let until = now + TURN + PICK;
                play.bunker = opens(play.machine.into(), play.stops).then_some(Sand { dig: 0, won: ENTRY, picked: None, until });
                play.roll = starts(play.machine.into(), play.stops).then(|| (BEGINS.start + cards::pick(BEGINS.len())) as u8).map(|at| Roll { hits: 0, at, from: at, hard: false, until });
                true
            }
            (Wish::Dig(trap), Some(at)) => self.dig(at, trap, now),
            (Wish::Putt(hits), Some(at)) => self.hit(at, hits, PUTT, now),
            (Wish::Drive(hits), Some(at)) => self.hit(at, hits, DRIVE, now),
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

    /// The coin is thrown here and not a moment earlier, so that nobody can be told too soon.
    fn hit(&mut self, at: usize, hits: u8, far: usize, now: u32) -> bool {
        let Some(roll) = self.plays[at].roll.as_mut().filter(|r| r.hits == hits && hits < HITS) else { return false };
        (roll.from, roll.hard) = (roll.at, far == DRIVE);
        roll.at = rolls(roll.at.into(), far, cards::pick(2) == 1) as u8;
        roll.hits += 1;
        roll.until = now + ROLLS + if roll.hits < HITS { PICK } else { LOOK };
        true
    }

    /// Whoever has the line back sees what they missed, and has the whole time to decide.
    pub fn back(&mut self, player: u8, now: u32) {
        let Some(play) = self.plays.iter_mut().find(|p| p.player == player) else { return };
        let until = |decides: bool| now + TURN + if decides { PICK } else { LOOK };
        if let Some(sand) = &mut play.bunker {
            sand.until = sand.until.max(until(sand.picked.is_none()));
        }
        if let Some(roll) = &mut play.roll {
            roll.until = roll.until.max(until(roll.hits < HITS));
        }
    }

    /// Whether anything happened by itself. Nobody plays on for those who have lost the line: they may come back.
    fn step(&mut self, now: u32, lost: &[u8]) -> bool {
        let count = self.plays.len();
        if self.plays.iter().any(|p| usize::from(p.machine) == DOLLAH && p.bonus().is_some()) {
            self.used = now;
        }
        let idle = now >= self.used.saturating_add(IDLE);
        self.plays.retain(|p| !idle || usize::from(p.machine) != DOLLAH);
        let mut changed = self.plays.len() != count;
        for at in 0..self.plays.len() {
            if lost.contains(&self.plays[at].player) {
                continue;
            }
            if let Some(roll) = self.plays[at].roll.filter(|r| r.until <= now) {
                changed = true;
                if !self.hit(at, roll.hits, PUTT, now) {
                    let play = &mut self.plays[at];
                    (play.roll, play.last) = (None, Some((play.pull, roll.brings())));
                }
            }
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
        // As at the tables: everybody waits for the bonus that is on, so no pull may bring another one.
        if self.closing && matches!(wish, Wish::Sit(_) | Wish::Pull) {
            return Some(Notice::NotNow);
        }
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
        let lost: Vec<u8> = self.seats.iter().filter(|s| s.lost.is_some()).map(|s| s.id).collect();
        let stepped = self.step_now().is_some_and(|now| self.bunker.step(now, &lost));
        stepped || self.bunker.plays.len() != count
    }
}

#[cfg(test)]
mod tests {
    use protocol::slots::SPOTS;
    use super::*;

    #[test]
    fn a_machine_is_for_one_and_takes_its_time() {
        let mut b = Bunker::default();
        assert!(b.wish(0, Wish::Sit(3), 10) && !b.wish(1, Wish::Sit(3), 10) && !b.wish(1, Wish::Sit(TAKEN[0] as u8), 10));
        assert!(!b.wish(2, Wish::Sit(MACHINES as u8), 10) && b.wish(2, Wish::Sit(DOLLAH as u8), 10) && b.wish(2, Wish::Rise, 10));
        assert!(b.wish(1, Wish::Sit(4), 10) && !b.wish(1, Wish::Sit(6), 10));
        assert!(b.wish(0, Wish::Pull, 10) && b.wish(1, Wish::Pull, 11) && !b.wish(0, Wish::Pull, 12));
        assert!(b.wish(0, Wish::Rise, 13) && b.wish(0, Wish::Sit(7), 14) && !b.wish(0, Wish::Pull, 15));
        assert!(b.wish(0, Wish::Pull, 10 + TURN) && !b.wish(2, Wish::Pull, 5000));
    }

    #[test]
    fn dollah_is_hit_twice_and_nobody_knows_before_where_he_goes() {
        let mut first = Bunker::default();
        assert!(first.wish(0, Wish::Sit(DOLLAH as u8), 1) && !first.wish(0, Wish::Putt(0), 2) && !first.wish(0, Wish::Drive(0), 2));
        let roll = Roll { hits: 0, at: 1, from: 1, hard: false, until: 500 };
        first.plays[0].roll = Some(roll);
        for wish in [Wish::Pull, Wish::Dig(1), Wish::Putt(1), Wish::Drive(1), Wish::Drive(2)] {
            assert!(!first.wish(0, wish, 3) && first.plays[0].roll == Some(roll), "{wish:?}");
        }
        let mut seen = [false; SPOTS.len()];
        for from in 0..SPOTS.len() {
            for (wish, far) in [(Wish::Putt(0), 1), (Wish::Drive(0), 2)] {
                // All that anybody was told is the same each time, and still he goes both ways.
                let mut ends = [0; 2];
                for _ in 0..200 {
                    let mut b = Bunker { plays: vec![Play { roll: Some(Roll { at: from as u8, ..roll }), ..first.plays[0] }], ..Bunker::default() };
                    assert!(b.wish(0, wish, 10) && !b.wish(0, wish, 11));
                    let now = b.plays[0].roll.unwrap();
                    assert!((now.hits, now.until, usize::from(now.from), now.hard) == (1, 10 + ROLLS + PICK, from, far == DRIVE));
                    let up = usize::from(now.at) == rolls(from, far, true);
                    assert!(up || usize::from(now.at) == rolls(from, far, false));
                    ends[usize::from(up)] += 1;
                    seen[usize::from(now.at)] = true;
                }
                assert!(ends.iter().all(|n| *n > 50), "{from} {ends:?}");
            }
        }
        assert_eq!(seen, [true; SPOTS.len()]);
    }
}
