//! The machines in the casino. Each is played by one person at a time. The server says where the reels stop, and is told
//! to everybody, so that whoever stands behind it sees the same. Each game pays and takes its own player's points.

use serde::{Deserialize, Serialize};

/// What every pull costs.
pub const STAKE: u32 = 25;
/// Steps of the match from one pull to the next. The reels have stopped a little earlier.
pub const TURN: u32 = 5 * sim::TICK_RATE / 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Symbol {
    Albatross,
    Seven,
    Cup,
    Tire,
    Flag,
    Tee,
}

use Symbol::*;

/// All three reels are the same.
pub const REEL: [Symbol; 20] =
    [Albatross, Tee, Flag, Tire, Cup, Tee, Flag, Seven, Tire, Flag, Tee, Cup, Tire, Flag, Seven, Tee, Tire, Cup, Flag, Tee];

/// Three of a kind, by how many stakes they bring.
pub const THREE: [(Symbol, u32); 6] = [(Albatross, 220), (Seven, 70), (Cup, 30), (Tire, 15), (Flag, 8), (Tee, 5)];

/// How many stakes these stops bring.
pub fn pays(stops: [u8; 3]) -> u32 {
    let shown = stops.map(|s| REEL[usize::from(s) % REEL.len()]);
    let count = |what: Symbol| shown.iter().filter(|s| **s == what).count();
    if let Some((_, times)) = THREE.into_iter().find(|(what, _)| count(*what) == 3) {
        return times;
    }
    match (count(Albatross), count(Seven)) {
        (2, _) => 10,
        (1, _) => 2,
        (_, 2) => 3,
        _ => 0,
    }
}

/// Somebody at a machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Play {
    /// `Player::id`.
    pub player: u8,
    /// See `sim::casino::machines`.
    pub machine: u8,
    /// Counts up, so that nothing is paid twice.
    pub pull: u32,
    /// Where the reels stop, or have stopped.
    pub stops: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    Sit(u8),
    Pull,
    Rise,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_house_keeps_six_of_a_hundred() {
        let all = (0..8000u32).map(|i| pays([i % 20, i / 20 % 20, i / 400].map(|s| s as u8)));
        assert_eq!(all.sum::<u32>(), 7523);
    }
}
