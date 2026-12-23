//! A round of mini golf over nine holes. Everybody plays the same hole at the same time, and the
//! server says which one and since when. That is part of the room, which is always sent whole: so
//! nothing depends on any one message, and whoever comes back knows how it stands.

use serde::{Deserialize, Serialize};
use sim::putt::{HOLES, MOST_STROKES};

/// The hole that everybody plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Green {
    /// From 0.
    pub hole: u8,
    /// The step at which it begins. Until then everybody looks at the card.
    pub since: u32,
    /// The step at which it is over for whoever is still playing. Sooner if only bots are, or nobody
    /// who is there.
    pub until: u32,
}

/// The holes that somebody is done with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    /// How many. They are played in order.
    pub holes: u8,
    pub strokes: [u8; HOLES],
    /// The ball dropped on the last one of them. If not, they ran out of strokes or time.
    pub sunk: bool,
    /// Steps spent on them, which break a tie.
    pub spent: u32,
    /// Done with the last one, and in no mood to wait for bots.
    pub eager: bool,
}

impl Card {
    pub fn total(&self) -> u16 {
        self.strokes.iter().map(|s| u16::from(*s)).sum()
    }

    pub fn write(&mut self, strokes: u8, sunk: bool, spent: u32) {
        if let Some(on) = self.strokes.get_mut(usize::from(self.holes)) {
            *on = strokes;
            self.holes += 1;
            (self.sunk, self.eager) = (sunk, false);
            self.spent = self.spent.saturating_add(spent);
        }
    }

    pub(crate) fn is_sane(&self) -> bool {
        usize::from(self.holes) <= HOLES && self.strokes.iter().all(|s| u32::from(*s) <= MOST_STROKES)
    }
}

/// A player is done with a hole. Said again after a lost connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Putted {
    pub hole: u8,
    pub strokes: u8,
    /// The step at which the ball dropped, or at which they had enough of it.
    pub tick: u32,
    pub sunk: bool,
    /// The computer drove for some of the time.
    pub helped: bool,
}

/// What ranks a round of mini golf: strokes, and then time. Fits any that is possible.
pub fn putt_score(strokes: u16, ticks: u32) -> u32 {
    const STROKE: u32 = 1_000_000;
    u32::from(strokes) * STROKE + ticks.min(STROKE - 1)
}
