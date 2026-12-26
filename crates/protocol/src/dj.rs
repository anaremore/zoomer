//! DJ Mulligan at the mall. Everybody there hears the same song at the same moment, and can ask for one: one at a time for
//! each of them. A song is never cut off. The server keeps the list, or the game itself for whoever is there alone.

use serde::{Deserialize, Serialize};
use sim::TICK_RATE;

use crate::{MAX_PLAYERS, NOBODY};

pub struct Song {
    pub name: &'static str,
    pub kind: &'static str,
    pub seconds: f32,
}

const fn song(name: &'static str, kind: &'static str, seconds: f32) -> Song {
    Song { name, kind, seconds }
}

/// Song `i` is `music/mall/mall{i + 1}.ogg`, and lasts exactly as long as that.
pub const SONGS: [Song; 10] = [
    song("Night Shift", "boom bap", 112.64),
    song("Low and Slow", "g-funk", 154.32),
    song("Sideways", "drift phonk", 100.88),
    song("Redline", "drum and bass", 130.24),
    song("Lot Party", "cumbia", 164.6),
    song("Pop the Trunk", "electro funk", 71.52),
    song("Top Deck", "city pop", 164.28),
    song("Last Elevator", "french house", 154.4),
    song("Monster Matinee", "surf rock", 136.0),
    song("Two Straws", "slow dance", 165.0),
];

impl Song {
    /// How long it plays, in steps of the match.
    pub fn steps(&self) -> u32 {
        (self.seconds * TICK_RATE as f32) as u32
    }
}

/// Somebody wants to hear that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wish {
    pub song: u8,
    pub player: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Show {
    /// What plays, and who has asked for it, or `NOBODY`.
    pub now: Wish,
    /// Step of the match at which it began.
    pub since: u32,
    /// What comes after it, the next one first.
    pub next: Vec<Wish>,
}

impl Show {
    pub fn new(step: u32, dice: u32) -> Self {
        Self { now: Wish { song: (dice % SONGS.len() as u32) as u8, player: NOBODY }, since: step, next: Vec::new() }
    }

    fn song(&self) -> &'static Song {
        &SONGS[usize::from(self.now.song) % SONGS.len()]
    }

    /// Step at which it is over.
    pub fn ends(&self) -> u32 {
        self.since.saturating_add(self.song().steps())
    }

    /// Whether somebody can ask for this one: not while it plays, or if another has done so already.
    pub fn may(&self, wish: Wish) -> bool {
        usize::from(wish.song) < SONGS.len() && self.now.song != wish.song && self.next.iter().all(|w| w.song != wish.song)
    }

    /// Takes it, at the end of the line. Whoever has asked before only changes their mind, and keeps their place.
    pub fn ask(&mut self, wish: Wish) -> bool {
        if !self.may(wish) {
            return false;
        }
        if let Some(old) = self.next.iter_mut().find(|w| w.player == wish.player) {
            *old = wish;
            return true;
        }
        let fits = self.next.len() < MAX_PLAYERS;
        if fits {
            self.next.push(wish);
        }
        fits
    }

    /// Goes on to the next song once this one is over. Whether it did.
    pub fn step(&mut self, step: u32, dice: u32) -> bool {
        if step < self.ends() {
            return false;
        }
        let since = self.ends();
        // Any but this one.
        let other = (u32::from(self.now.song) + 1 + dice % (SONGS.len() as u32 - 1)) % SONGS.len() as u32;
        self.now = if self.next.is_empty() { Wish { song: other as u8, player: NOBODY } } else { self.next.remove(0) };
        // Without a gap, unless nobody has looked for a while.
        self.since = if step - since < TICK_RATE { since } else { step };
        true
    }

    pub(crate) fn is_sane(&self) -> bool {
        usize::from(self.now.song) < SONGS.len() && self.next.len() <= MAX_PLAYERS && self.next.iter().all(|w| usize::from(w.song) < SONGS.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_gets_a_turn_and_no_song_is_cut_off() {
        let wish = |song: u8, player: u8| Wish { song, player };
        let mut show = Show::new(100, 3);
        assert_eq!((show.now, show.since), (wish(3, NOBODY), 100));
        assert!(!show.ask(wish(3, 0)), "it plays already");
        assert!(show.ask(wish(5, 0)) && show.ask(wish(1, 1)));
        assert!(!show.ask(wish(5, 1)), "somebody else has asked for it");
        // Another wish takes the place of the first one.
        assert!(show.ask(wish(7, 0)));
        assert_eq!(show.next, [wish(7, 0), wish(1, 1)]);
        assert!(!show.ask(wish(200, 2)));
        let end = show.ends();
        assert!(!show.step(end - 1, 9));
        assert!(show.step(end + 3, 9));
        assert_eq!((show.now, show.since), (wish(7, 0), end));
        show.step(show.ends(), 9);
        for dice in 0..40 {
            let before = show.now.song;
            show.step(show.ends(), dice);
            assert!(show.now.song != before && show.now.player == NOBODY && show.is_sane());
        }
    }
}
