//! The table in the casino: shuffles, deals and keeps the time. See `protocol::cards` for the rules.

use protocol::cards::{CHAIRS, Card, Chair, Choice, Hand, Settled, Stage, Table, Wish, natural, note, outcome, total};

use super::*;

const SECOND: u32 = TICK_RATE;
/// For bets, once somebody has made one.
const BETS: u32 = 10 * SECOND;
/// For the first cards to land.
const DEAL: u32 = 2 * SECOND;
/// To think about a hand.
const THINK: u32 = 12 * SECOND;
/// Between two cards of the dealer.
const DRAW: u32 = 8 * SECOND / 10;
/// To see who won.
const LOOK: u32 = 4 * SECOND;
/// Six packs, and the round after this many are left is dealt from fresh ones.
const PACKS: usize = 6;
const LEFT: usize = 78;
/// Whoever sleeps through so many turns or bets gets up.
const ASLEEP: u8 = 2;

pub(super) struct Pit {
    pub table: Table,
    shoe: Vec<Card>,
    /// Face down until it is the dealer's turn.
    hole: Option<Card>,
    /// How often each has let the time run out.
    slept: [u8; CHAIRS],
    /// They got up during the hand, which is played to its end without them.
    gone: [bool; CHAIRS],
}

impl Default for Pit {
    fn default() -> Self {
        // Each game pays every round once, by its number. So those of the next match must not be those of this one.
        let table = Table { round: u32::from_le_bytes(random()) >> 1, ..Table::default() };
        Self { table, shoe: Vec::new(), hole: None, slept: [0; CHAIRS], gone: [false; CHAIRS] }
    }
}

/// From 0 to `below`, each as likely as the others.
pub(super) fn pick(below: usize) -> usize {
    // Of so many that what doesn't come out even is one in millions.
    (u64::from_le_bytes(random()) % below as u64) as usize
}

impl Pit {
    fn shuffle(&mut self) {
        self.shoe = (0..PACKS).flat_map(|_| (0..52).map(Card)).collect();
        for i in (1..self.shoe.len()).rev() {
            self.shoe.swap(i, pick(i + 1));
        }
    }

    fn draw(&mut self) -> Card {
        if self.shoe.is_empty() {
            self.shuffle();
        }
        self.shoe.pop().expect("just shuffled")
    }

    fn at(&mut self, stage: Stage, until: u32) {
        (self.table.stage, self.table.until) = (stage, until);
    }

    /// What somebody at the table asks for. Whether they may.
    pub fn wish(&mut self, player: u8, wish: Wish, now: u32) -> bool {
        let at = self.table.chair_of(player);
        // Whoever chooses too late isn't asleep.
        if let (Wish::Play(..), Some(at)) = (wish, at) {
            self.slept[at] = 0;
        }
        if !self.table.allows(player, wish) {
            return false;
        }
        if let Some(at) = at {
            self.slept[at] = 0;
        }
        match (wish, at) {
            (Wish::Sit(chair), _) => {
                let chair = usize::from(chair);
                self.table.chairs[chair] = Some(Chair { player, ..Chair::default() });
                (self.slept[chair], self.gone[chair]) = (0, false);
            }
            (Wish::Rise, _) => self.rise(player, now),
            (Wish::Bet(points), Some(at)) => {
                if let Some(chair) = &mut self.table.chairs[at] {
                    chair.bet = points;
                }
                if self.table.until == 0 {
                    self.table.until = now + BETS;
                }
                self.close_bets(now);
            }
            (Wish::Play(what, _), Some(at)) => self.play(at, what, now),
            _ => return false,
        }
        true
    }

    /// Whoever leaves the table, the meet or the connection.
    pub fn rise(&mut self, player: u8, now: u32) {
        let Some(at) = self.table.chair_of(player) else { return };
        let plays = self.table.chairs[at].as_ref().is_some_and(|c| !c.hands.is_empty());
        if plays && self.table.stage != Stage::Paid {
            self.gone[at] = true;
            for hand in self.table.chairs[at].iter_mut().flat_map(|c| &mut c.hands) {
                hand.done = true;
            }
            if matches!(self.table.stage, Stage::Turn { chair, .. } if usize::from(chair) == at) {
                self.next(now);
            }
            return;
        }
        self.table.chairs[at] = None;
        if self.table.stage == Stage::Bets {
            self.close_bets(now);
        }
    }

    /// Deals as soon as everybody has said how much.
    fn close_bets(&mut self, now: u32) {
        let mut sitting = self.table.chairs.iter().flatten().peekable();
        if sitting.peek().is_none() {
            self.at(Stage::Bets, 0);
        } else if sitting.all(|c| c.bet > 0) {
            self.deal(now);
        }
    }

    fn deal(&mut self, now: u32) {
        if self.shoe.len() < LEFT {
            self.shuffle();
        }
        let mut first: Vec<Card> = (0..2 * (CHAIRS + 1)).map(|_| self.draw()).collect();
        for chair in self.table.chairs.iter_mut().flatten().filter(|c| c.bet > 0) {
            let cards: Vec<Card> = first.drain(..2).collect();
            let done = total(&cards).0 == 21;
            chair.hands = vec![Hand { cards, stake: chair.bet, done }];
        }
        self.table.dealer = vec![first[0]];
        (self.hole, self.table.hidden) = (Some(first[1]), true);
        self.at(Stage::Deal, now + DEAL);
    }

    /// The next hand that somebody has to decide about, or the dealer.
    fn next(&mut self, now: u32) {
        let mut open = self.table.chairs.iter().enumerate().flat_map(|(i, c)| {
            c.iter().flat_map(|c| &c.hands).enumerate().filter(|(_, h)| !h.done).map(move |(k, _)| (i as u8, k as u8))
        });
        match open.next() {
            Some((chair, hand)) => self.at(Stage::Turn { chair, hand }, now + THINK),
            None => {
                self.table.dealer.extend(self.hole.take());
                self.table.hidden = false;
                self.at(Stage::Dealer, now + DRAW);
            }
        }
    }

    fn play(&mut self, at: usize, what: Choice, now: u32) {
        let Stage::Turn { hand, .. } = self.table.stage else { return };
        let hand = usize::from(hand);
        let (one, two) = (self.draw(), if what == Choice::Split { Some(self.draw()) } else { None });
        let Some(chair) = &mut self.table.chairs[at] else { return };
        match what {
            Choice::Stand => {
                chair.hands[hand].done = true;
                self.shoe.push(one);
            }
            Choice::Split => {
                let it = &mut chair.hands[0];
                let Some(other) = it.cards.pop() else { return };
                // Two aces get one card each, and that is it.
                let aces = other.rank() == 0;
                it.cards.push(one);
                it.done = aces || it.total() == 21;
                let mut second = Hand { cards: vec![other, two.unwrap_or(one)], stake: it.stake, done: false };
                second.done = aces || second.total() == 21;
                chair.hands.push(second);
            }
            _ => {
                let it = &mut chair.hands[hand];
                it.cards.push(one);
                if what == Choice::Double {
                    it.stake *= 2;
                }
                it.done = what == Choice::Double || it.total() >= 21;
            }
        }
        if self.table.chairs[at].as_ref().is_some_and(|c| c.hands[hand].done) {
            self.next(now);
        } else {
            self.table.until = now + THINK;
        }
    }

    /// Whether anybody still has something to win by what the dealer draws.
    fn matters(&self) -> bool {
        self.table.chairs.iter().flatten().any(|c| c.hands.iter().any(|h| !h.is_bust() && !(c.hands.len() == 1 && natural(&h.cards))))
    }

    /// Goes on when time is up. Whether anything changed.
    pub fn step(&mut self, now: u32) -> bool {
        if self.table.until == 0 || now < self.table.until {
            return false;
        }
        match self.table.stage {
            Stage::Bets => {
                for at in 0..CHAIRS {
                    if self.table.chairs[at].as_ref().is_some_and(|c| c.bet == 0) {
                        self.doze(at);
                    }
                }
                if self.table.chairs.iter().flatten().any(|c| c.bet > 0) { self.deal(now) } else { self.at(Stage::Bets, 0) }
            }
            Stage::Deal if self.hole.is_some_and(|hole| natural(&[self.table.dealer[0], hole])) => {
                // It is over before anybody can put more on it.
                self.table.chairs.iter_mut().flatten().flat_map(|c| &mut c.hands).for_each(|h| h.done = true);
                self.next(now);
            }
            Stage::Deal => self.next(now),
            Stage::Turn { chair, hand } => {
                let at = usize::from(chair);
                if let Some(it) = self.table.chairs[at].as_mut().and_then(|c| c.hands.get_mut(usize::from(hand))) {
                    it.done = true;
                }
                self.slept[at] += 1;
                self.next(now);
            }
            Stage::Dealer if self.matters() && total(&self.table.dealer).0 < 17 => {
                let card = self.draw();
                self.table.dealer.push(card);
                self.table.until = now + DRAW;
            }
            Stage::Dealer => {
                self.pay();
                self.at(Stage::Paid, now + LOOK);
            }
            Stage::Paid => {
                for at in 0..CHAIRS {
                    if self.gone[at] || self.slept[at] >= ASLEEP {
                        self.table.chairs[at] = None;
                    }
                    (self.gone[at], self.slept[at]) = (false, if self.table.chairs[at].is_some() { self.slept[at] } else { 0 });
                    if let Some(chair) = &mut self.table.chairs[at] {
                        *chair = Chair { player: chair.player, ..Chair::default() };
                    }
                }
                self.table.dealer.clear();
                self.table.round += 1;
                self.at(Stage::Bets, 0);
            }
        }
        true
    }

    /// Hands that nobody has to decide about any more.
    fn pay(&mut self) {
        let dealer = &self.table.dealer;
        for chair in self.table.chairs.iter_mut().flatten() {
            let split = chair.hands.len() > 1;
            chair.paid = chair.hands.iter().filter(|h| h.done).map(|h| outcome(h, split, dealer)).sum();
            if !chair.hands.is_empty() {
                note(&mut self.table.last, chair.player, Settled { round: self.table.round, paid: chair.paid.into() });
            }
        }
    }

    /// The host closes the meet, and there is no time left. The dealer draws at once. Whoever still had something to say
    /// about a hand gets back what they bet on it. Only the host stands on theirs, as if they had got up.
    pub fn cut_short(&mut self, host: u8) {
        if matches!(self.table.stage, Stage::Bets | Stage::Paid) {
            return;
        }
        let host = self.table.chairs.iter_mut().flatten().filter(|c| c.player == host);
        host.flat_map(|c| &mut c.hands).for_each(|h| h.done = true);
        self.table.dealer.extend(self.hole.take());
        while self.matters() && total(&self.table.dealer).0 < 17 {
            let card = self.draw();
            self.table.dealer.push(card);
        }
        self.pay();
        self.table.stage = Stage::Paid;
    }

    fn doze(&mut self, at: usize) {
        self.slept[at] += 1;
        if self.slept[at] >= ASLEEP {
            self.table.chairs[at] = None;
            self.slept[at] = 0;
        }
    }
}

impl Party {
    /// The step that a match is at, while there is one.
    pub(super) fn step_now(&self) -> Option<u32> {
        let Phase::Playing { start, .. } = self.phase else { return None };
        Some(tick_at(start, self.now))
    }

    pub(super) fn at_the_table(&mut self, player: u8, wish: Wish) -> Option<Notice> {
        let (Some(now), true) = (self.step_now(), self.setup.has_table()) else { return Some(Notice::NotNow) };
        let plays = self.seats.iter().any(|s| s.id == player && s.playing);
        // Nobody sits in two places.
        let elsewhere = self.parlor.as_ref().is_some_and(|p| p.table.seat_of(player).is_some()) || self.bunker.plays.iter().any(|p| p.player == player);
        let pit = self.pit.get_or_insert_default();
        (!plays || elsewhere || !pit.wish(player, wish, now)).then_some(Notice::NotNow)
    }

    /// Whether anything happened at the table.
    pub(super) fn keep_table(&mut self) -> bool {
        let now = self.step_now();
        let Some(pit) = &mut self.pit else { return false };
        let Some(now) = now else {
            self.pit = None;
            return true;
        };
        // Whoever has left hears nothing more, and somebody else may get their number.
        pit.table.last.retain(|l| self.seats.iter().any(|s| s.id == l.0 && !s.gone));
        let sitting: Vec<u8> = pit.table.chairs.iter().flatten().map(|c| c.player).collect();
        let mut changed = false;
        for player in sitting {
            let here = self.seats.iter().any(|s| s.id == player && s.playing && !s.gone);
            let known = pit.table.chair_of(player).is_some_and(|c| pit.gone[c]);
            if !here && !known {
                pit.rise(player, now);
                changed = true;
            }
        }
        pit.step(now) | changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the last hand of somebody brought or took.
    fn settled(p: &Pit, player: u8) -> Option<Settled> {
        p.table.last.iter().rev().find(|l| l.0 == player).map(|l| l.1)
    }

    /// A table with these cards on top of the shoe, the first one first.
    fn pit(ranks: &[u8]) -> Pit {
        let mut pit = Pit::default();
        pit.shoe = vec![Card(8); 200];
        pit.shoe.extend(ranks.iter().rev().map(|r| Card(r - 1)));
        pit
    }

    /// Chooses something about the hand as it is now.
    fn does(pit: &mut Pit, player: u8, what: Choice, now: u32) -> bool {
        pit.table.moment(player).is_some_and(|then| pit.wish(player, Wish::Play(what, then), now))
    }

    /// Lets the time run out until this is on.
    fn until(pit: &mut Pit, now: &mut u32, stage: Stage) {
        for _ in 0..40 {
            if pit.table.stage == stage {
                return;
            }
            *now = pit.table.until;
            assert!(pit.step(*now), "{:?}", pit.table);
        }
        panic!("never got to {stage:?}: {:?}", pit.table);
    }

    #[test]
    fn a_round_goes_on_without_whoever_leaves_or_sleeps() {
        // Two for each chair in turn, then the dealer. Everything after that is a nine.
        let mut pit = pit(&[8, 8, 10, 5, 10, 7]);
        let mut now = 1000;
        assert!(pit.wish(1, Wish::Sit(0), now) && pit.wish(2, Wish::Sit(3), now) && !pit.wish(2, Wish::Sit(1), now));
        assert!(!pit.wish(1, Wish::Bet(75), now) && !pit.wish(1, Wish::Bet(550), now));
        assert!(pit.wish(1, Wish::Bet(100), now) && pit.table.stage == Stage::Bets);
        assert!(pit.wish(2, Wish::Bet(50), now) && pit.table.stage == Stage::Deal);
        // Nobody can know what lies face down.
        assert!(pit.table.dealer.len() == 1 && pit.table.hidden);
        until(&mut pit, &mut now, Stage::Turn { chair: 0, hand: 0 });
        assert!(!does(&mut pit, 2, Choice::Hit, now) && does(&mut pit, 1, Choice::Split, now));
        assert!(does(&mut pit, 1, Choice::Double, now), "{:?}", pit.table);
        assert_eq!(pit.table.stage, Stage::Turn { chair: 0, hand: 1 });
        // Gone with a hand on the table, and the other one falls asleep.
        pit.rise(1, now);
        assert_eq!(pit.table.stage, Stage::Turn { chair: 3, hand: 0 });
        until(&mut pit, &mut now, Stage::Paid);
        let paid = |pit: &Pit, at: usize| pit.table.chairs[at].as_ref().map(|c| c.paid);
        // 8 and 9 and 9 is too much, 17 against 17 is nobody's, and 15 loses.
        assert_eq!((paid(&pit, 0), paid(&pit, 3)), (Some(-200), Some(-50)), "{:?}", pit.table);
        until(&mut pit, &mut now, Stage::Bets);
        assert!(pit.table.chairs[0].is_none() && pit.table.chairs[3].is_some());
        // Whoever couldn't see it still finds out.
        let hand = |paid: i32| Settled { round: pit.table.round.wrapping_sub(1), paid };
        assert_eq!(pit.table.last, [(1, hand(-200)), (2, hand(-50))]);
    }

    #[test]
    fn a_choice_is_only_about_the_hand_it_was_made_for() {
        let mut pit = pit(&[8, 8, 10, 7]);
        let mut now = 1000;
        assert!(pit.wish(1, Wish::Sit(0), now) && pit.wish(1, Wish::Bet(100), now));
        until(&mut pit, &mut now, Stage::Turn { chair: 0, hand: 0 });
        let pair = pit.table.moment(1).unwrap();
        assert!(pit.wish(1, Wish::Play(Choice::Split, pair), now) && !pit.wish(1, Wish::Play(Choice::Hit, pair), now));
        // The time for the first hand runs out while they still think about it.
        let first = pit.table.moment(1).unwrap();
        until(&mut pit, &mut now, Stage::Turn { chair: 0, hand: 1 });
        for what in [Choice::Hit, Choice::Double, Choice::Stand] {
            assert!(!pit.wish(1, Wish::Play(what, first), now));
        }
        // But they are awake, and keep their stool.
        assert_eq!(pit.slept[0], 0);
        assert!(pit.table.chairs[0].as_ref().is_some_and(|c| c.hands.iter().all(|h| h.cards.len() == 2)));
        assert!(does(&mut pit, 1, Choice::Hit, now));
    }

    #[test]
    fn whoever_still_had_to_decide_gets_the_bet_back() {
        // Sixteen for the host, fifteen for another, a blackjack, and seventeen for the dealer.
        let mut pit = pit(&[10, 6, 9, 6, 1, 10, 10, 7]);
        for player in 1..4 {
            assert!(pit.wish(player, Wish::Sit(player - 1), 1) && settled(&pit, player).is_none());
        }
        (1..4).for_each(|player| assert!(pit.wish(player, Wish::Bet(100), 1)));
        assert_eq!(pit.table.stage, Stage::Deal);
        pit.cut_short(1);
        let paid = |pit: &Pit| [1, 2, 3].map(|player| settled(pit, player).unwrap().paid);
        assert_eq!((paid(&pit), pit.table.dealer.len()), ([-100, 0, 150], 2));
    }

    /// What the house keeps, if everybody plays like the dealer and doubles on eleven.
    #[test]
    fn nobody_gets_rich_here() {
        let (mut pit, mut won, rounds) = (Pit::default(), 0i64, 60_000);
        let mut now = 1;
        pit.wish(1, Wish::Sit(0), now);
        for _ in 0..rounds {
            pit.wish(1, Wish::Bet(100), now);
            while pit.table.stage != Stage::Paid {
                match pit.table.asks(1).map(|h| (h.total(), h.cards.len())) {
                    Some((11, 2)) => assert!(does(&mut pit, 1, Choice::Double, now)),
                    Some((total, _)) => assert!(does(&mut pit, 1, if total < 17 { Choice::Hit } else { Choice::Stand }, now)),
                    None => {
                        now = pit.table.until;
                        pit.step(now);
                    }
                }
            }
            won += i64::from(pit.table.chairs[0].as_ref().unwrap().paid);
            now = pit.table.until;
            pit.step(now);
        }
        let share = won as f64 / (f64::from(rounds) * 100.0);
        assert!((-0.08..-0.01).contains(&share), "{share}");
    }
}
