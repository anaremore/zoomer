//! DJ Mulligan at the mall. Everybody there hears the same song at the same moment, and can ask for one: one at a time for
//! each of them. That is free, and cuts no song off. A tip does: he plays something at once for it, or nothing at all for a
//! while. The server keeps the list, or the game itself for whoever is there alone.
//!
//! The server knows nobody's points. It only says which tip he has taken, and then the game of whoever gave it pays.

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

/// What a tip costs in style points. A song at once is about half of what a plain round brings, and quiet, which takes
/// the music from everybody, as much as Phil pays for his job of the day.
pub const AT_ONCE: u32 = 250;
pub const SILENCE: u32 = 1_000;
/// Steps that he is quiet for, and from one tip to the next, whoever gives it.
pub const QUIET: u32 = 120 * TICK_RATE;
pub const REST: u32 = 20 * TICK_RATE;
/// And after a quiet he plays for at least this long, so nobody can keep the music from the others for good.
pub const PLAYS: u32 = 120 * TICK_RATE;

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

/// What somebody tips him for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Favor {
    /// This one of `SONGS`, at once.
    Play(u8),
    Stop,
}

impl Favor {
    pub fn price(self) -> u32 {
        match self {
            Favor::Play(_) => AT_ONCE,
            Favor::Stop => SILENCE,
        }
    }
}

/// One that he has taken, and at which step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tip {
    pub player: u8,
    pub favor: Favor,
    pub at: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Show {
    /// What plays, and who has asked for it, or `NOBODY`. While he is quiet it is what was on before.
    pub now: Wish,
    pub quiet: bool,
    /// Step of the match at which it began, or the quiet.
    pub since: u32,
    /// The last one that he took.
    pub tip: Option<Tip>,
    /// When the last quiet was over.
    pub woke: Option<u32>,
    /// What comes after it, the next one first.
    pub next: Vec<Wish>,
}

impl Show {
    pub fn new(step: u32, dice: u32) -> Self {
        Self { now: Wish { song: (dice % SONGS.len() as u32) as u8, player: NOBODY }, quiet: false, since: step, tip: None, woke: None, next: Vec::new() }
    }

    fn song(&self) -> &'static Song {
        &SONGS[usize::from(self.now.song) % SONGS.len()]
    }

    /// Step at which it is over.
    pub fn ends(&self) -> u32 {
        self.since.saturating_add(if self.quiet { QUIET } else { self.song().steps() })
    }

    /// Whether this one is on.
    pub fn plays(&self, song: u8) -> bool {
        !self.quiet && self.now.song == song
    }

    /// The tip for what is on now, if there was one.
    pub fn tipped(&self) -> Option<Tip> {
        self.tip.filter(|t| t.at == self.since)
    }

    /// Steps until he takes a tip for that.
    pub fn rests(&self, step: u32, favor: Favor) -> u32 {
        let left = |from: Option<u32>, rest: u32| from.map_or(0, |at| at.saturating_add(rest).saturating_sub(step));
        left(self.tip.map(|t| t.at), REST).max(left(self.woke.filter(|_| favor == Favor::Stop), PLAYS))
    }

    /// Whether a tip could change anything: not for what is so already.
    pub fn could(&self, favor: Favor) -> bool {
        match favor {
            Favor::Play(song) => usize::from(song) < SONGS.len() && !self.plays(song),
            Favor::Stop => !self.quiet,
        }
    }

    /// Takes it and does it at once, or leaves everything as it was. The line only loses the song that is on now.
    pub fn take(&mut self, step: u32, player: u8, favor: Favor) -> bool {
        if !self.could(favor) || self.rests(step, favor) > 0 {
            return false;
        }
        if let Favor::Play(song) = favor {
            self.now = Wish { song, player };
            self.next.retain(|w| w.song != song);
            self.woke = if self.quiet { Some(step) } else { self.woke };
        }
        (self.quiet, self.since) = (favor == Favor::Stop, step);
        self.tip = Some(Tip { player, favor, at: step });
        true
    }

    /// Whether somebody can ask for this one: not while it plays, or if another has done so already.
    pub fn may(&self, wish: Wish) -> bool {
        usize::from(wish.song) < SONGS.len() && !self.plays(wish.song) && self.next.iter().all(|w| w.song != wish.song)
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

    /// Goes on to the next song once this one is over, or the quiet. Whether it did.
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
        self.woke = if self.quiet { Some(self.since) } else { self.woke };
        self.quiet = false;
        true
    }

    pub(crate) fn is_sane(&self) -> bool {
        let known = |tip: Tip| !matches!(tip.favor, Favor::Play(song) if usize::from(song) >= SONGS.len());
        usize::from(self.now.song) < SONGS.len() && self.tip.is_none_or(known) && self.next.len() <= MAX_PLAYERS && self.next.iter().all(|w| usize::from(w.song) < SONGS.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_gets_a_turn_and_no_wish_cuts_a_song_off() {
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

    #[test]
    fn a_tip_cuts_in_or_stops_him_and_the_line_waits() {
        let wish = |song: u8, player: u8| Wish { song, player };
        let mut show = Show::new(0, 3);
        assert!(show.ask(wish(5, 0)) && show.ask(wish(1, 1)) && show.ask(wish(7, 2)));
        // Nothing happens for what is on already, or for a song that there isn't, and nobody has to rest for that.
        assert!(!show.take(900, 3, Favor::Play(3)) && !show.take(900, 3, Favor::Play(10)) && show.tip.is_none());
        // One that waits in the line can be had at once, and only that one leaves it.
        assert!(show.take(1000, 3, Favor::Play(1)));
        assert_eq!((show.now, show.since, &show.next[..]), (wish(1, 3), 1000, &[wish(5, 0), wish(7, 2)][..]));
        // Two at once: the second one changes nothing, so it costs nothing.
        let before = show.clone();
        assert!(!show.take(1000, 0, Favor::Play(8)) && !show.take(1000 + REST - 1, 0, Favor::Stop) && show == before);
        assert_eq!(show.rests(1000 + REST - 1, Favor::Stop), 1);
        let quiet = 1000 + REST;
        assert!(show.take(quiet, 0, Favor::Stop) && !show.take(quiet + REST, 1, Favor::Stop));
        // A free wish waits for the end of it, also for the song that was cut off, and then the line goes on.
        assert!(show.ask(wish(1, 1)) && show.quiet);
        assert!(!show.step(quiet + QUIET - 1, 9) && show.step(quiet + QUIET, 9));
        assert_eq!((show.quiet, show.now, show.since, show.tipped()), (false, wish(5, 0), quiet + QUIET, None));
        // Not quiet again right away, whoever pays for it. A song is fine.
        let woke = show.since;
        assert!(!show.take(woke + PLAYS - 1, 2, Favor::Stop) && show.rests(woke + 9, Favor::Play(4)) == 0);
        // Another tip wakes him, and then he plays for as long.
        assert!(show.take(woke + PLAYS, 2, Favor::Stop) && show.take(show.since + REST, 1, Favor::Play(4)));
        assert_eq!(show.rests(show.since, Favor::Stop), PLAYS);
        assert_eq!((show.quiet, show.now, &show.next[..]), (false, wish(4, 1), &[wish(7, 2), wish(1, 1)][..]));
        assert!(show.is_sane() && show.tipped().is_some());
        show.tip = Some(Tip { player: 0, favor: Favor::Play(10), at: 0 });
        assert!(!show.is_sane());
    }
}
