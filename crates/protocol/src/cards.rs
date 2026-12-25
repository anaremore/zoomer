//! Blackjack in the casino, one table for everybody at a meet. It is part of the room, which is always sent whole, so
//! whoever comes late or back knows how it stands. The server shuffles, deals and decides. The card that lies face down
//! is not in here until it is turned over, or a changed game could look at it.
//!
//! Only style points are played for. Each game keeps its own, and pays or takes what `Table::last` says.

use serde::{Deserialize, Serialize};

use crate::{MAX_PLAYERS, poker};

pub const CHAIRS: usize = 4;
/// The least and the most for a hand, and what lies between two bets. So three for two is never half a point.
pub const LEAST: u16 = 50;
pub const MOST: u16 = 500;
pub const STEP: u16 = 50;
/// No hand can have more without being worth more than 21 long before.
const MOST_CARDS: usize = 22;

/// 0 to 51: four suits of thirteen, each from the ace to the king.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card(pub u8);

impl Card {
    /// 0 is the ace and 12 the king.
    pub fn rank(self) -> usize {
        usize::from(self.0 % 13)
    }

    /// Spades, hearts, clubs, diamonds.
    pub fn suit(self) -> usize {
        usize::from(self.0 / 13 % 4)
    }

    pub fn name(self) -> &'static str {
        ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"][self.rank()]
    }

    /// What it counts, with an ace as one.
    fn worth(self) -> u8 {
        (self.rank() as u8 + 1).min(10)
    }
}

/// What these cards are worth, and whether an ace in them still counts as eleven.
pub fn total(cards: &[Card]) -> (u8, bool) {
    let low = cards.iter().fold(0u8, |sum, c| sum.saturating_add(c.worth()));
    let soft = low <= 11 && cards.iter().any(|c| c.rank() == 0);
    (if soft { low + 10 } else { low }, soft)
}

/// Twenty-one with the first two. Only counts as such in a hand that wasn't split.
pub fn natural(cards: &[Card]) -> bool {
    cards.len() == 2 && total(cards).0 == 21
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hand {
    pub cards: Vec<Card>,
    pub stake: u16,
    /// Nothing more is coming to it.
    pub done: bool,
}

impl Hand {
    pub fn total(&self) -> u8 {
        total(&self.cards).0
    }

    pub fn is_bust(&self) -> bool {
        self.total() > 21
    }
}

/// Somebody at the table.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chair {
    /// `Player::id`.
    pub player: u8,
    /// For the next hand, or the one that is on. 0 before they have said.
    pub bet: u16,
    /// None for whoever watches this round. Two after a split.
    pub hands: Vec<Hand>,
    /// What the round brought or took, once it is over.
    pub paid: i16,
}

impl Chair {
    /// What is on the table for them.
    pub fn stake(&self) -> u16 {
        self.hands.iter().map(|h| h.stake).sum()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// Waits for bets. Without a limit until somebody makes the first one.
    #[default]
    Bets,
    /// The first cards go round.
    Deal,
    /// This chair has to say something about this hand.
    Turn { chair: u8, hand: u8 },
    /// The dealer turns over and draws.
    Dealer,
    /// Who has won what.
    Paid,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Table {
    /// Counts up, so that nothing is paid twice.
    pub round: u32,
    pub stage: Stage,
    /// The step of the match at which the stage is over by itself. 0 if it isn't.
    pub until: u32,
    /// Face up.
    pub dealer: Vec<Card>,
    /// There is one more, face down.
    pub hidden: bool,
    pub chairs: [Option<Chair>; CHAIRS],
    /// How the last hands ended, and for which `Player::id`, see `note`. Each game pays from this alone.
    pub last: Vec<(u8, Settled)>,
}

/// How a hand ended for somebody, at either table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settled {
    /// `round` of that table, so that nothing is paid twice.
    pub round: u32,
    pub paid: i32,
}

/// How many hands of each player a table remembers.
const KEPT: usize = 3;
/// And how many of theirs `Room::settled` holds: those of both tables.
pub const SETTLED: usize = 2 * KEPT;

/// Writes down how a hand ended for somebody. Whoever loses the line for a moment may miss more than one.
pub fn note(last: &mut Vec<(u8, Settled)>, player: u8, hand: Settled) {
    if last.iter().filter(|l| l.0 == player).count() >= KEPT && let Some(oldest) = last.iter().position(|l| l.0 == player) {
        last.remove(oldest);
    }
    last.push((player, hand));
}

pub(crate) fn are_sane(last: &[(u8, Settled)]) -> bool {
    last.len() <= KEPT * MAX_PLAYERS && last.iter().all(|l| l.1.is_sane())
}

impl Settled {
    pub(crate) fn is_sane(&self) -> bool {
        self.paid.unsigned_abs() <= poker::TOP * 4
    }
}

/// What a table looked like to somebody who chose something, at either one. If it has changed, they meant something else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    pub round: u32,
    /// Which of their hands it is about. At poker, how often the bet went up since the last cards.
    pub part: u8,
    /// How many cards they have in all hands. At poker, how many lie in the middle.
    pub cards: u8,
}

/// What a player wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    Sit(u8),
    /// Whoever leaves during a hand stands on what they have.
    Rise,
    /// Also locks it.
    Bet(u16),
    /// About a hand, as it was then.
    Play(Choice, Moment),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Hit,
    Stand,
    /// One more card for twice the stake, and no other.
    Double,
    /// Two of the same make two hands.
    Split,
}

impl Table {
    pub(crate) fn is_sane(&self) -> bool {
        let fair = |c: &Chair| c.hands.len() <= 2 && c.paid.unsigned_abs() <= 4 * MOST && c.hands.iter().all(|h| h.cards.len() <= MOST_CARDS);
        self.dealer.len() <= MOST_CARDS && are_sane(&self.last) && self.chairs.iter().flatten().all(fair)
    }

    /// Where somebody sits.
    pub fn chair_of(&self, player: u8) -> Option<usize> {
        self.chairs.iter().position(|c| c.as_ref().is_some_and(|c| c.player == player))
    }

    /// The hand that somebody has to decide about now.
    pub fn asks(&self, player: u8) -> Option<&Hand> {
        let Stage::Turn { chair, hand } = self.stage else { return None };
        let it = self.chairs.get(usize::from(chair))?.as_ref()?;
        it.hands.get(usize::from(hand)).filter(|_| it.player == player)
    }

    /// How it stands for somebody who has to decide now.
    pub fn moment(&self, player: u8) -> Option<Moment> {
        self.asks(player)?;
        let Stage::Turn { chair, hand } = self.stage else { return None };
        let hands = &self.chairs[usize::from(chair)].as_ref()?.hands;
        Some(Moment { round: self.round, part: hand, cards: hands.iter().map(|h| h.cards.len() as u8).sum() })
    }

    /// Whether the rules allow that now.
    pub fn allows(&self, player: u8, wish: Wish) -> bool {
        let at = self.chair_of(player);
        match wish {
            Wish::Sit(chair) => at.is_none() && self.chairs.get(usize::from(chair)).is_some_and(Option::is_none),
            Wish::Rise => at.is_some(),
            Wish::Bet(points) => {
                let fits = (LEAST..=MOST).contains(&points) && points.is_multiple_of(STEP);
                fits && self.stage == Stage::Bets && at.and_then(|i| self.chairs[i].as_ref()).is_some_and(|c| c.bet == 0)
            }
            Wish::Play(_, then) if self.moment(player) != Some(then) => false,
            Wish::Play(Choice::Hit | Choice::Stand, _) => true,
            Wish::Play(Choice::Double, _) => self.asks(player).is_some_and(|h| h.cards.len() == 2),
            Wish::Play(Choice::Split, _) => {
                let one = at.and_then(|i| self.chairs[i].as_ref()).is_some_and(|c| c.hands.len() == 1);
                one && self.asks(player).is_some_and(|h| matches!(h.cards[..], [a, b] if a.rank() == b.rank()))
            }
        }
    }
}

/// What a hand brings on top of its stake, or takes, against the dealer's cards. `split`: twenty-one is only that.
pub fn outcome(hand: &Hand, split: bool, dealer: &[Card]) -> i16 {
    let stake = hand.stake as i16;
    let (mine, theirs) = (hand.total(), total(dealer).0);
    match (natural(&hand.cards) && !split, natural(dealer)) {
        _ if mine > 21 => -stake,
        (true, true) => 0,
        (true, false) => stake * 3 / 2,
        (false, true) => -stake,
        _ if theirs > 21 || mine > theirs => stake,
        _ if mine == theirs => 0,
        _ => -stake,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(ranks: &[u8]) -> Hand {
        Hand { cards: ranks.iter().map(|r| Card(r - 1)).collect(), stake: 50, done: true }
    }

    #[test]
    fn hands_pay_what_the_sign_says() {
        let dealer = |ranks: &[u8]| hand(ranks).cards;
        for (mine, split, theirs, pays) in [
            (&[1u8, 13][..], false, &[10u8, 10][..], 75),
            (&[1, 13], true, &[10, 10], 50),
            (&[1, 13], false, &[1, 12], 0),
            (&[7, 7, 7], false, &[1, 12], -50),
            // The house wins if both have too much.
            (&[10, 6, 9], false, &[10, 6, 10], -50),
            (&[10, 2], false, &[10, 6, 10], 50),
            (&[1, 1, 9], false, &[10, 10], 50),
            (&[1, 6, 10], false, &[10, 7], 0),
            (&[10, 8], false, &[10, 9], -50),
        ] {
            assert_eq!(outcome(&hand(mine), split, &dealer(theirs)), pays, "{mine:?} against {theirs:?}");
        }
        assert_eq!((total(&dealer(&[1, 6])), total(&dealer(&[1, 6, 10]))), ((17, true), (17, false)));
    }
}
