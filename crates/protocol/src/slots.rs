//! The machines in the casino. Each is played by one person at a time. The server says where the reels stop, and is told
//! to everybody, so that whoever stands behind it sees the same. Each game pays and takes its own player's points.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use sim::casino::{DOLLAH, MACHINES};

/// What every pull costs.
pub const STAKE: u32 = 25;
/// Steps of the match from one pull to the next. The reels have stopped a little earlier.
pub const TURN: u32 = 5 * sim::TICK_RATE / 2;

/// Three flags open the bunker: three little sand traps, one of which is dug up. For that alone there are so many stakes.
pub const ENTRY: u32 = 2;
/// What points and the golden ball bring in each dig. The third thing down there is an old boot, and only after a
/// golden ball there is another dig. On average that is eight stakes, see the test.
pub const FINDS: [[u32; 2]; 3] = [[4, 6], [6, 8], [10, 20]];
/// More than that nobody brings home from there, in stakes.
pub const MOST: u32 = ENTRY + 6 + 8 + 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Symbol {
    Albatross,
    Seven,
    Cup,
    Tire,
    Flag,
    Tee,
    // Those of Top Dollah.
    Dollah,
    Fins,
    Dice,
    Bag,
    Key,
    Lemon,
}

impl Symbol {
    pub const ALL: [Self; 12] = [Albatross, Seven, Cup, Tire, Flag, Tee, Dollah, Fins, Dice, Bag, Key, Lemon];
}

use Symbol::*;

/// All three reels are the same, but not those of Top Dollah.
pub const REEL: [Symbol; 20] =
    [Albatross, Tee, Flag, Tire, Cup, Tee, Flag, Seven, Tire, Flag, Tee, Cup, Tire, Flag, Seven, Tee, Tire, Cup, Flag, Tee];

/// Three of a kind, by how many stakes they bring. Three flags do so on average, in the bunker.
pub const THREE: [(Symbol, u32); 6] = [(Albatross, 220), (Seven, 70), (Cup, 30), (Tire, 15), (Flag, 8), (Tee, 5)];

/// The reels of Top Dollah.
pub const LOT: [[Symbol; 20]; 3] = [
    [Dollah, Lemon, Key, Bag, Lemon, Dice, Key, Fins, Lemon, Bag, Key, Dice, Lemon, Bag, Key, Fins, Dice, Lemon, Key, Bag],
    [Dollah, Key, Lemon, Dice, Key, Bag, Lemon, Fins, Key, Lemon, Bag, Dice, Key, Lemon, Bag, Fins, Key, Dice, Bag, Lemon],
    [Dollah, Key, Lemon, Bag, Key, Dice, Lemon, Key, Fins, Lemon, Key, Bag, Dice, Lemon, Key, Fins, Bag, Key, Dice, Lemon],
];
/// What three of a kind bring there, and two. Three keys lead to the driveway, and two lemons only give back the stake.
pub const THREE_THERE: [(Symbol, u32); 5] = [(Dollah, 200), (Fins, 40), (Dice, 20), (Bag, 10), (Lemon, 4)];
pub const TWO_THERE: [(Symbol, u32); 2] = [(Dollah, 5), (Lemon, 1)];

/// The driveway of Dollah, from the street to his garage: what each place brings, in stakes, and where he may begin.
pub const SPOTS: [u32; 10] = [4, 12, 18, 22, 28, 32, 38, 40, 46, 80];
pub const BEGINS: Range<usize> = 2..6;
/// How far a putt and a drive send him, and how often he is hit.
pub const PUTT: usize = 1;
pub const DRIVE: usize = 2;
pub const HITS: u8 = 2;
/// Steps of the match for which he rolls.
pub const ROLLS: u32 = 3 * sim::TICK_RATE / 2;

/// Where he stops when he is hit so far. The road ends on both sides.
pub fn rolls(at: usize, far: usize, up: bool) -> usize {
    if up { (at + far).min(SPOTS.len() - 1) } else { at.saturating_sub(far) }
}

/// One of the three reels of a machine.
pub fn reel(machine: usize, i: usize) -> &'static [Symbol; 20] {
    if machine == DOLLAH { &LOT[i % 3] } else { &REEL }
}

/// What a machine shows on its line.
pub fn shown(machine: usize, stops: [u8; 3]) -> [Symbol; 3] {
    std::array::from_fn(|i| reel(machine, i)[usize::from(stops[i]) % 20])
}

/// Whether these stops open the bunker.
pub fn opens(machine: usize, stops: [u8; 3]) -> bool {
    shown(machine, stops) == [Flag; 3]
}

/// Whether Dollah rolls up at the foot of his driveway.
pub fn starts(machine: usize, stops: [u8; 3]) -> bool {
    shown(machine, stops) == [Key; 3]
}

/// How many stakes these stops bring at once.
pub fn pays(machine: usize, stops: [u8; 3]) -> u32 {
    let shown = shown(machine, stops);
    let count = |what: Symbol| shown.iter().filter(|s| **s == what).count();
    if machine == DOLLAH {
        let brings = |all: &[(Symbol, u32)], of: usize| all.iter().find(|(what, _)| count(*what) == of).map(|(_, times)| *times);
        return brings(&THREE_THERE, 3).or_else(|| brings(&TWO_THERE, 2)).unwrap_or(0);
    }
    if opens(machine, stops) {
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

/// Dollah on his driveway.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roll {
    /// How often he has been hit. After `HITS` it is over.
    pub hits: u8,
    /// Which of `SPOTS`. What comes next nobody knows, not even the server.
    pub at: u8,
    /// Where he was before the last hit, and whether that was a drive. So everybody sees the same, whenever they come.
    pub from: u8,
    pub hard: bool,
    /// The step of the match at which it goes on by itself.
    pub until: u32,
}

impl Roll {
    /// How many stakes the place where he lies brings.
    pub fn brings(&self) -> u32 {
        SPOTS[usize::from(self.at) % SPOTS.len()]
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
    pub bunker: Option<Bunker>,
    /// The last visit to the bunker or the driveway that is over: of which pull it was, and how many stakes it brought. For
    /// whoever didn't see it end.
    pub last: Option<(u32, u32)>,
    pub roll: Option<Roll>,
}

impl Play {
    pub fn is_sane(&self) -> bool {
        usize::from(self.machine) < MACHINES
            && self.bunker.is_none_or(|b| usize::from(b.dig) < FINDS.len() && b.won <= MOST && b.picked.is_none_or(|(trap, _)| trap < 3))
            && self.roll.is_none_or(|r| r.hits <= HITS && [r.at, r.from].iter().all(|s| usize::from(*s) < SPOTS.len()))
            && self.last.is_none_or(|(_, stakes)| stakes <= SPOTS[SPOTS.len() - 1])
    }

    /// How many stakes the open bunker or driveway would bring if it ended now.
    pub fn bonus(&self) -> Option<u32> {
        self.bunker.map(|b| b.won).or(self.roll.map(|r| r.brings()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    Sit(u8),
    Pull,
    /// This one of the three traps.
    Dig(u8),
    Rise,
    /// Dollah is hit, softly or hard. The number is `Roll::hits`, so that a second click is not a second hit.
    Putt(u8),
    Drive(u8),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stops(i: u32) -> [u8; 3] {
        [i % 20, i / 20 % 20, i / 400].map(|s| s as u8)
    }

    #[test]
    fn the_house_keeps_six_of_a_hundred() {
        let all = (0..8000).map(|i| pays(0, stops(i)));
        // Each find is as likely as the others.
        let bunker = FINDS.into_iter().rev().fold(0, |rest, [points, ball]| (points + ball + rest) / 3) + ENTRY;
        let flags = (0..8000).filter(|i| opens(0, stops(*i))).count() as u32;
        assert_eq!((bunker, flags, all.sum::<u32>() + flags * bunker), (8, 125, 7535));
    }

    #[test]
    fn dollah_keeps_five_of_a_hundred() {
        let lines: u32 = (0..8000).map(|i| pays(DOLLAH, stops(i))).sum();
        let deals = (0..8000).filter(|i| starts(DOLLAH, stops(*i))).count() as u32;
        assert!((0..8000).all(|i| !opens(DOLLAH, stops(i)) && !starts(0, stops(i)) && !(starts(DOLLAH, stops(i)) && pays(DOLLAH, stops(i)) > 0)));
        // Four places to begin and two coins: everything is counted sixteen times, so that nothing is lost.
        let both = |f: &dyn Fn(usize) -> u32, at: usize, far: usize| f(rolls(at, far, false)) + f(rolls(at, far, true));
        let spot = |i: usize| SPOTS[i];
        let always = |far: usize| BEGINS.map(|i| both(&|k| both(&spot, k, far), i, far)).sum::<u32>();
        let last = |i: usize| both(&spot, i, PUTT).max(both(&spot, i, DRIVE)).max(2 * spot(i));
        // Getting up is a way to play as well: he stays where he is.
        let best: u32 = BEGINS.map(|i| both(&last, i, PUTT).max(both(&last, i, DRIVE)).max(4 * spot(i))).sum();
        assert_eq!((lines, deals, always(PUTT), always(DRIVE), best), (3450, 150, 394, 428, 440));
        // Of 128,000: 89.3, 93.3 and 94.7 of a hundred.
        assert_eq!([always(PUTT), always(DRIVE), best].map(|b| lines * 16 + deals * b), [114_300, 119_400, 121_200]);
    }
}
