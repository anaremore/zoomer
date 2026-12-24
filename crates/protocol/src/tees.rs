//! Golf balls from the roof of The Loft. Whoever hits one only says how. Everybody works out for themselves where it
//! flies, which is the same everywhere, and nothing depends on it.

use serde::{Deserialize, Serialize};

/// Steps of the match from one ball to the next of the same player.
pub const REST: u32 = sim::TICK_RATE;
/// Where one can stand. See `sim::rooftop::MATS`.
pub const MATS: u8 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drive {
    pub mat: u8,
    /// To the right, in 127ths of what is possible.
    pub aim: i8,
    pub power: u8,
}

/// The last ball of somebody.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shot {
    /// `Player::id`.
    pub player: u8,
    /// Counts up with every ball.
    pub count: u32,
    pub drive: Drive,
}
