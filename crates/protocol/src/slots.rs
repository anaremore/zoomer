//! The machines in the casino. Each is played by one person at a time. The server says where the reels stop, and is told
//! to everybody, so that whoever stands behind it sees the same. Each game pays and takes its own player's points.

use serde::{Deserialize, Serialize};

/// What every pull costs.
pub const STAKE: u32 = 25;
/// Steps of the match from one pull to the next. The reels have stopped a little earlier.
pub const TURN: u32 = 5 * sim::TICK_RATE / 2;

/// Three flags open the bunker: three little sand traps, one of which is dug up. For that alone there are so many stakes.
pub const ENTRY: u32 = 2;
/// What points and the golden ball bring in each dig. The third thing down there is an old boot, and only after a
/// golden ball there is another dig. On average that is eight stakes, see the test.
pub const FINDS: [[u32; 2]; 3] = [[4, 6], [6, 8], [10, 20]];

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

/// Three of a kind, by how many stakes they bring. Three flags do so on average, in the bunker.
pub const THREE: [(Symbol, u32); 6] = [(Albatross, 220), (Seven, 70), (Cup, 30), (Tire, 15), (Flag, 8), (Tee, 5)];

/// Whether these stops open the bunker.
pub fn opens(stops: [u8; 3]) -> bool {
    stops.iter().all(|s| REEL[usize::from(*s) % REEL.len()] == Flag)
}

/// How many stakes these stops bring at once.
pub fn pays(stops: [u8; 3]) -> u32 {
    let shown = stops.map(|s| REEL[usize::from(s) % REEL.len()]);
    let count = |what: Symbol| shown.iter().filter(|s| **s == what).count();
    if opens(stops) {
        return 0;
    }
    if let Some((_, times)) = THREE.into_iter().find(|(what, _)| count(*what) == 3) {
        return times;
    }
    match (count(Albatross), count(Seven)) {
        (2, _) => 10,
        (_, 2) => 3,
        (1, _) => 2,
        _ => 0,
    }
}

/// What lies in the sand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Find {
    Boot,
    Points,
    Ball,
}

impl Find {
    pub const ALL: [Self; 3] = [Self::Boot, Self::Points, Self::Ball];

    /// How many stakes it brings.
    pub fn brings(self, dig: u8) -> u32 {
        let [points, ball] = FINDS[usize::from(dig) % FINDS.len()];
        match self {
            Self::Boot => 0,
            Self::Points => points,
            Self::Ball => ball,
        }
    }
}

/// How a visit to the bunker stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bunker {
    /// 0 to 2.
    pub dig: u8,
    /// In stakes, with what has just been found.
    pub won: u32,
    /// The trap that was dug up, and what lies in all three. Nobody is told before.
    pub picked: Option<(u8, [Find; 3])>,
    /// The step of the match at which it goes on by itself.
    pub until: u32,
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
    pub bunker: Option<Bunker>,
    /// The last visit to the bunker that is over: of which pull it was, and how many stakes it brought. For whoever didn't
    /// see it end.
    pub last: Option<(u32, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    Sit(u8),
    Pull,
    /// This one of the three traps.
    Dig(u8),
    Rise,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_house_keeps_six_of_a_hundred() {
        let all = (0..8000u32).map(|i| pays([i % 20, i / 20 % 20, i / 400].map(|s| s as u8)));
        // Each find is as likely as the others.
        let bunker = FINDS.into_iter().rev().fold(0, |rest, [points, ball]| (points + ball + rest) / 3) + ENTRY;
        let flags = (0..8000u32).filter(|i| opens([i % 20, i / 20 % 20, i / 400].map(|s| s as u8))).count() as u32;
        assert_eq!((bunker, flags, all.sum::<u32>() + flags * bunker), (8, 125, 7535));
    }
}
