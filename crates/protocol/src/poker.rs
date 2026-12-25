//! Texas hold'em in the casino, at the other table: no limit, blinds of 25 and 50, for up to four. Computer players take the
//! seats that nobody has. As with blackjack the server deals and decides, and `Table::last` is what each game pays or takes.
//!
//! Cards that only one player may see are not in `Table`: they are in `Room::hole`, which everybody gets their own of.

use serde::{Deserialize, Serialize};

use crate::cards::{self, Card, Moment, Settled};

pub const SEATS: usize = 4;
pub const SMALL: u32 = 25;
pub const BIG: u32 = 50;
/// The most to sit down with. Whoever has less brings that. The server takes the player's word for it: each player's points are
/// in a file of their own and count for nothing against others. If they ever do, the server has to keep them.
pub const BRINGS: u32 = 1_000;
/// Nobody can have more in front of them than this.
pub const TOP: u32 = 1_000_000;
/// How often the bet can go up before the next cards.
pub const RAISES: u8 = 3;

/// What somebody did last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Did {
    #[default]
    Nothing,
    Check,
    Call,
    Raise,
    Fold,
    AllIn,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    /// `Player::id`, or for one of the computer's which of them it is.
    pub player: u8,
    pub bot: bool,
    /// What they have left in front of them.
    pub stack: u32,
    /// In this round of betting, and in the whole hand.
    pub bet: u32,
    pub put: u32,
    /// Has cards. Whoever sat down in the middle of a hand has none.
    pub plays: bool,
    pub did: Did,
    /// Turned over at the end.
    pub shown: Option<[Card; 2]>,
    /// What the hand brought or took, once it is over.
    pub paid: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// Nobody is here.
    #[default]
    Empty,
    /// How many cards lie in the middle says which round of betting it is. `turn` is whose turn, if anybody's.
    Bets { turn: Option<u8> },
    /// Who has won.
    Over,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Table {
    /// Counts up, so that nothing is paid twice.
    pub round: u32,
    pub stage: Stage,
    /// The step of the match at which the next thing happens by itself.
    pub until: u32,
    pub board: Vec<Card>,
    /// Left in the middle by somebody who is no longer here.
    pub dead: u32,
    /// Who has the button.
    pub button: u8,
    /// How often the bet went up since the last cards, and by how much last.
    pub raises: u8,
    pub step: u32,
    pub seats: [Option<Seat>; SEATS],
    /// How the last hands ended, as at the other table. Only for people.
    pub last: Vec<(u8, Settled)>,
}

/// What a player wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    /// On that seat with so many points, which is what they can lose. A computer player there gets up, see `Table::is_free`.
    Sit(u8, u32),
    /// Whoever can still decide something folds with that.
    Rise,
    /// About the hand, as it was then.
    Play(Choice, Moment),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Fold,
    /// Or check, if there is nothing to call.
    Call,
    /// By half of the pot, or by all of it.
    Half,
    Pot,
    AllIn,
}

impl Table {
    pub(crate) fn is_sane(&self) -> bool {
        let fair = |s: &Seat| s.stack <= TOP && s.put <= TOP && s.bet <= TOP && s.paid.unsigned_abs() <= TOP * 4;
        self.board.len() <= 5 && cards::are_sane(&self.last) && self.seats.iter().flatten().all(fair)
    }

    /// Where somebody sits.
    pub fn seat_of(&self, player: u8) -> Option<usize> {
        self.seats.iter().position(|s| s.is_some_and(|s| !s.bot && s.player == player))
    }

    /// Whether a seat still plays for the pot.
    pub fn is_in(&self, at: usize) -> bool {
        self.seats[at].is_some_and(|s| s.plays && s.did != Did::Fold)
    }

    /// Whether somebody can sit down there now. Computer players get up for people, but not in the middle of a hand that
    /// they can still win: that would decide it for everybody else.
    pub fn is_free(&self, at: usize) -> bool {
        let bets = matches!(self.stage, Stage::Bets { .. });
        self.seats[at].is_none_or(|s| s.bot && !(bets && self.is_in(at)))
    }

    /// What is in the middle and in front of everybody.
    pub fn pot(&self) -> u32 {
        self.dead + self.seats.iter().flatten().map(|s| s.put).sum::<u32>()
    }

    pub fn highest(&self) -> u32 {
        self.seats.iter().flatten().map(|s| s.bet).max().unwrap_or(0)
    }

    /// What it costs a seat to stay in, at most everything.
    pub fn to_call(&self, at: usize) -> u32 {
        self.seats[at].map_or(0, |s| (self.highest() - s.bet).min(s.stack))
    }

    /// Whose turn it is.
    pub fn turn(&self) -> Option<usize> {
        if let Stage::Bets { turn } = self.stage { turn.map(usize::from) } else { None }
    }

    /// How it stands for this seat, if it has to decide now.
    pub fn moment(&self, at: usize) -> Option<Moment> {
        (self.turn() == Some(at)).then(|| Moment { round: self.round, part: self.raises, cards: self.board.len() as u8 })
    }

    /// How much a choice puts in from this seat. `None` if the rules don't allow it now.
    pub fn costs(&self, at: usize, choice: Choice) -> Option<u32> {
        let seat = self.seats[at].filter(|_| self.turn() == Some(at))?;
        let call = self.to_call(at);
        let raise = |by: u32| {
            let cost = call + by.max(self.step).max(BIG).next_multiple_of(SMALL);
            (self.raises < RAISES && cost < seat.stack).then_some(cost)
        };
        match choice {
            Choice::Fold => (call > 0).then_some(0),
            Choice::Call => Some(call),
            Choice::Half => raise((self.pot() + call) / 2),
            Choice::Pot => raise(self.pot() + call),
            // Whoever can only just call does that.
            Choice::AllIn => (seat.stack > call && (self.raises < RAISES || seat.stack < call + BIG)).then_some(seat.stack),
        }
    }
}

/// How good the best five of up to seven cards are. More is better, and the same is a tie.
pub fn worth(cards: &[Card]) -> u32 {
    // The ace is the highest, at 12.
    let rank = |c: &Card| (c.rank() + 12) % 13;
    let (mut ranks, mut suits) = ([0u8; 13], [0u16; 4]);
    for c in cards {
        ranks[rank(c)] += 1;
        suits[c.suit()] |= 1 << rank(c);
    }
    let all = ranks.iter().enumerate().fold(0u16, |all, (r, n)| if *n > 0 { all | 1 << r } else { all });
    let flush = suits.into_iter().find(|s| s.count_ones() >= 5);
    let straight = |bits: u16| {
        // Below the two the ace counts once more.
        let bits = u32::from(bits) << 1 | u32::from(bits >> 12 & 1);
        (0..10).rev().find(|low| bits >> low & 31 == 31)
    };
    // The highest ranks that occur exactly so often, then what is left.
    let of = |n: u8| (0..13u32).rev().filter(move |r| ranks[*r as usize] == n);
    let pack = |class: u32, ranks: [Option<u32>; 5]| ranks.iter().fold(class, |sum, r| sum << 4 | r.map_or(0, |r| r + 1));
    let best = |n: usize, but: [Option<u32>; 2]| {
        let mut left = (0..13u32).rev().filter(move |r| ranks[*r as usize] > 0 && !but.contains(&Some(*r)));
        std::array::from_fn::<_, 5, _>(|i| if i < n { left.next() } else { None })
    };
    let high = |bits: u16| {
        let mut left = (0..13u32).rev().filter(move |r| bits >> r & 1 == 1);
        std::array::from_fn::<_, 5, _>(|_| left.next())
    };
    if let Some(low) = flush.and_then(straight) {
        return pack(8, [Some(low), None, None, None, None]);
    }
    if let Some(four) = of(4).next() {
        return pack(7, [Some(four), best(1, [Some(four), None])[0], None, None, None]);
    }
    let three = of(3).next();
    let pair = of(3).nth(1).max(of(2).next());
    if let (Some(three), Some(pair)) = (three, pair) {
        return pack(6, [Some(three), Some(pair), None, None, None]);
    }
    if let Some(suit) = flush {
        return pack(5, high(suit));
    }
    if let Some(low) = straight(all) {
        return pack(4, [Some(low), None, None, None, None]);
    }
    if let Some(three) = three {
        let [a, b, ..] = best(2, [Some(three), None]);
        return pack(3, [Some(three), a, b, None, None]);
    }
    match (of(2).next(), of(2).nth(1)) {
        (Some(one), Some(two)) => pack(2, [Some(one), Some(two), best(1, [Some(one), Some(two)])[0], None, None]),
        (Some(one), None) => {
            let [a, b, c, ..] = best(3, [Some(one), None]);
            pack(1, [Some(one), a, b, c, None])
        }
        _ => pack(0, high(all)),
    }
}

/// What such a hand is called.
pub fn name(worth: u32) -> &'static str {
    ["High card", "Pair", "Two pair", "Three of a kind", "Straight", "Flush", "Full house", "Four of a kind", "Straight flush"][(worth >> 20) as usize % 9]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(text: &str) -> Vec<Card> {
        text.split(' ')
            .map(|c| {
                let (rank, suit) = c.split_at(c.len() - 1);
                let rank = (0..13).find(|r| Card(*r).name() == rank).unwrap();
                Card(rank + 13 * "shcd".find(suit).unwrap() as u8)
            })
            .collect()
    }

    #[test]
    fn better_hands_are_worth_more() {
        // Each beats the one after it.
        let order = [
            ("As Ks Qs Js 10s 2h 3h", "Straight flush"),
            ("5s 4s 3s 2s As Kh Kd", "Straight flush"),
            ("9s 9h 9c 9d Kh 2s 3s", "Four of a kind"),
            ("9s 9h 9c 9d Qh Qs 3s", "Four of a kind"),
            ("Ks Kh Kc 2d 2h 2s 9s", "Full house"),
            ("Qs Qh Qc Ad Ah 2s 9s", "Full house"),
            ("As 9s 7s 4s 2s Kh Kd", "Flush"),
            ("Ks Qs Js 9s 2s Ah 10d", "Flush"),
            ("As Kh Qs Jd 10s 10h 10c", "Straight"),
            ("5s 4h 3s 2d As Kh Kd", "Straight"),
            ("7s 7h 7c Ad Ks 2h 3d", "Three of a kind"),
            ("As Ah 2c 2d Ks Qh Jd", "Two pair"),
            ("Ks Kh Qc Qd 2s 2h Ad", "Two pair"),
            ("Ks Kh Qc Qd 2s 2h Jd", "Two pair"),
            ("As Ah Kc Qd 9s 3h 2d", "Pair"),
            ("As Ah Kc Jd 9s 3h 2d", "Pair"),
            ("As Kh Jc 9d 7s 3h 2d", "High card"),
        ];
        for pair in order.windows(2) {
            assert!(worth(&cards(pair[0].0)) > worth(&cards(pair[1].0)), "{pair:?}");
        }
        for (hand, called) in order {
            assert_eq!(name(worth(&cards(hand))), called, "{hand}");
        }
        // What lies in the middle is as good for both, and the last cards don't count.
        assert_eq!(worth(&cards("As Kh Qs Jd 10s 2h 3c")), worth(&cards("As Kh Qs Jd 10s 9h 4c")));
    }
}
