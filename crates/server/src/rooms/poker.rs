//! The other table in the casino: shuffles, deals, keeps the time and plays for the computer. See `protocol::poker`.

use protocol::{
    cards::{Card, Settled, note},
    poker::{BIG, BRINGS, Choice, Did, SEATS, SMALL, Seat, Stage, TOP, Table, Wish, worth},
};

use super::{cards::pick, *};

const SECOND: u32 = TICK_RATE;
/// To think, for people.
const THINK: u32 = 15 * SECOND;
/// Until the next cards come, and to see who has won: with cards on the table, or because all others gave up.
const NEXT: u32 = 12 * SECOND / 10;
const SHOWN: u32 = 13 * SECOND / 2;
const GAVE_UP: u32 = 5 * SECOND / 2;
/// Whoever sleeps through so many turns gets up.
const ASLEEP: u8 = 2;
/// How many computer players there are to choose from. The game knows their names.
const BOTS: u8 = 3;
/// What the house keeps of a pot that was played for: a twentieth, and never more than this.
const RAKE: u32 = 25;

/// How a computer player plays: what it wants beyond fair odds, how much better than the others its hand has to be to
/// raise, and how often it bluffs.
const HABITS: [(f32, f32, f32); BOTS as usize] = [(0.04, 1.75, 0.05), (0.0, 1.6, 0.09), (-0.04, 1.45, 0.14)];

pub(super) struct Parlor {
    pub table: Table,
    deck: Vec<Card>,
    hands: [Option<[Card; 2]>; SEATS],
    /// Has had their say about the highest bet.
    acted: [bool; SEATS],
    slept: [u8; SEATS],
    /// They got up during the hand.
    gone: [bool; SEATS],
    /// What each of those has put in who is no longer here. `Table::dead` is the sum.
    dead: Vec<u32>,
}

impl Default for Parlor {
    fn default() -> Self {
        // As in `Pit`: the hands of the next match must not be those of this one.
        let table = Table { round: u32::from_le_bytes(random()) >> 1, ..Table::default() };
        Self { table, deck: Vec::new(), hands: [None; SEATS], acted: [false; SEATS], slept: [0; SEATS], gone: [false; SEATS], dead: Vec::new() }
    }
}

/// Good enough for guessing, and much faster than what shuffles.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }

    fn share(&mut self) -> f32 {
        self.below(1 << 20) as f32 / (1 << 20) as f32
    }
}

/// How often this hand wins against so many others with any cards.
fn chance(mine: [Card; 2], board: &[Card], others: usize, dice: &mut Dice) -> f32 {
    const TRIES: usize = 300;
    let mut left: Vec<Card> = (0..52).map(Card).filter(|c| !mine.contains(c) && !board.contains(c)).collect();
    let mut won = 0.0;
    for _ in 0..TRIES {
        let need = 5 - board.len() + 2 * others;
        for i in 0..need {
            let k = i + dice.below(left.len() - i);
            left.swap(i, k);
        }
        let (rest, theirs) = left[..need].split_at(5 - board.len());
        let hand = |two: &[Card]| worth(&[two, board, rest].concat());
        let me = hand(&mine);
        let best = theirs.chunks(2).map(hand).max().unwrap_or(0);
        won += if me > best { 1.0 } else if me == best { 0.5 } else { 0.0 };
    }
    won / TRIES as f32
}

impl Parlor {
    fn still_in(&self) -> impl Iterator<Item = usize> {
        (0..SEATS).filter(|at| self.table.is_in(*at))
    }

    /// What a player may see of their own cards.
    pub fn hole(&self, player: u8) -> Option<[Card; 2]> {
        self.table.seat_of(player).and_then(|at| self.hands[at])
    }

    /// Whether they may.
    pub fn wish(&mut self, player: u8, wish: Wish, now: u32) -> bool {
        let at = self.table.seat_of(player);
        match (wish, at) {
            (Wish::Sit(at, points), None) => {
                let at = usize::from(at);
                if at >= SEATS || points < BIG || !self.table.is_free(at) {
                    return false;
                }
                // What a computer player leaves in the pot stays there.
                let put = self.table.seats[at].map_or(0, |s| s.put);
                self.table.dead += put;
                self.dead.push(put);
                self.table.seats[at] = Some(Seat { player, stack: points.min(BRINGS), ..Seat::default() });
                (self.hands[at], self.slept[at], self.gone[at]) = (None, 0, false);
                if self.table.stage == Stage::Empty {
                    self.deal(now);
                }
                true
            }
            (Wish::Sit(..), _) | (_, None) => false,
            (Wish::Rise, Some(at)) => {
                // Whoever has put everything in has nothing left to decide, and may win without sitting there.
                if self.plays_on(at) && self.table.seats[at].is_some_and(|s| s.stack == 0) {
                    self.gone[at] = true;
                } else {
                    self.rise(player, now);
                }
                true
            }
            (Wish::Play(what, then), Some(at)) => {
                // Whoever chooses too late isn't asleep.
                self.slept[at] = 0;
                let can = self.table.moment(at) == Some(then) && self.table.costs(at, what).is_some();
                if can {
                    self.act(at, what, now);
                }
                can
            }
        }
    }

    /// Whether a seat can still win the hand that is on.
    fn plays_on(&self, at: usize) -> bool {
        matches!(self.table.stage, Stage::Bets { .. }) && self.table.is_in(at)
    }

    /// Whoever leaves the table with something to decide, or the meet. Nobody who isn't there wins anything.
    pub fn rise(&mut self, player: u8, now: u32) {
        let Some(at) = self.table.seat_of(player) else { return };
        if self.plays_on(at) {
            self.gone[at] = true;
            if self.table.turn() == Some(at) {
                self.act(at, Choice::Fold, now);
            } else {
                if let Some(seat) = &mut self.table.seats[at] {
                    seat.did = Did::Fold;
                }
                if self.still_in().count() < 2 {
                    self.finish(now);
                }
            }
        } else if matches!(self.table.stage, Stage::Bets { .. }) && self.table.seats[at].is_some_and(|s| s.put > 0) {
            self.gone[at] = true;
        } else {
            self.table.seats[at] = None;
            self.hands[at] = None;
        }
    }

    /// Whether they only have a seat until the hand is over, and no share in it.
    pub fn is_leaving(&self, player: u8) -> bool {
        self.table.seat_of(player).is_some_and(|at| self.gone[at] && !self.plays_on(at))
    }

    fn act(&mut self, at: usize, what: Choice, now: u32) {
        let cost = self.table.costs(at, what).unwrap_or(0);
        let highest = self.table.highest();
        let Some(seat) = &mut self.table.seats[at] else { return };
        seat.stack -= cost;
        seat.bet += cost;
        seat.put += cost;
        let raised = seat.bet > highest;
        seat.did = match what {
            Choice::Fold => Did::Fold,
            _ if cost > 0 && seat.stack == 0 => Did::AllIn,
            _ if raised => Did::Raise,
            _ if cost > 0 => Did::Call,
            _ => Did::Check,
        };
        if raised {
            self.table.step = self.table.step.max(seat.bet - highest);
            self.table.raises += 1;
            self.acted = [false; SEATS];
        }
        self.acted[at] = true;
        self.next(at, now);
    }

    /// Asks the next one after this seat, or goes on if everybody has had their say.
    fn next(&mut self, after: usize, now: u32) {
        if self.still_in().count() < 2 {
            return self.finish(now);
        }
        let has = |at: usize| self.table.seats[at].is_some_and(|s| s.stack > 0);
        // Nobody bets against people who have nothing left.
        let alone = self.still_in().filter(|at| has(*at)).count() < 2;
        let asks = |at: usize| self.table.is_in(at) && has(at) && (self.table.to_call(at) > 0 || !self.acted[at] && !alone);
        let turn = (1..=SEATS).map(|k| (after + k) % SEATS).find(|at| asks(*at));
        self.table.until = now + match turn.and_then(|at| self.table.seats[at]) {
            Some(seat) if seat.bot => 8 * SECOND / 10 + pick(8 * SECOND as usize / 10) as u32,
            Some(_) => THINK,
            None => NEXT,
        };
        self.table.stage = Stage::Bets { turn: turn.map(|at| at as u8) };
    }

    fn deal(&mut self, now: u32) {
        let table = &mut self.table;
        for at in 0..SEATS {
            if table.seats[at].is_none() {
                let free = (0..BOTS).cycle().skip(pick(BOTS.into())).take(BOTS.into()).find(|b| !table.seats.iter().flatten().any(|s| s.bot && s.player == *b));
                let Some(player) = free else { continue };
                table.seats[at] = Some(Seat { player, bot: true, stack: BRINGS, ..Seat::default() });
            }
        }
        self.deck = (0..52).map(Card).collect();
        for i in (1..self.deck.len()).rev() {
            self.deck.swap(i, pick(i + 1));
        }
        self.hands = [None; SEATS];
        for at in 0..SEATS {
            let Some(seat) = &mut table.seats[at] else { continue };
            *seat = Seat { player: seat.player, bot: seat.bot, stack: seat.stack, plays: true, ..Seat::default() };
            self.hands[at] = self.deck.pop().zip(self.deck.pop()).map(|(a, b)| [a, b]);
        }
        table.board.clear();
        (table.dead, table.raises, table.step) = (0, 0, BIG);
        self.dead.clear();
        // It goes round.
        let after = |from: usize| (1..=SEATS).map(|k| (from + k) % SEATS).find(|at| table.seats[*at].is_some()).unwrap_or(from);
        let button = after(table.button.into());
        let (small, big) = (after(button), after(after(button)));
        table.button = button as u8;
        for (at, points) in [(small, SMALL), (big, BIG)] {
            if let Some(seat) = &mut table.seats[at] {
                let points = points.min(seat.stack);
                (seat.stack, seat.bet, seat.put) = (seat.stack - points, points, points);
            }
        }
        self.acted = [false; SEATS];
        self.next(big, now);
        // The cards have to get there first.
        self.table.until += SECOND;
    }

    fn more_cards(&mut self, now: u32) {
        let count = match self.table.board.len() {
            0 => 3,
            1..5 => 1,
            _ => return self.finish(now),
        };
        for _ in 0..count {
            self.table.board.extend(self.deck.pop());
        }
        for seat in self.table.seats.iter_mut().flatten() {
            seat.bet = 0;
            if !matches!(seat.did, Did::Fold | Did::AllIn) {
                seat.did = Did::Nothing;
            }
        }
        (self.table.raises, self.table.step, self.acted) = (0, BIG, [false; SEATS]);
        self.next(self.table.button.into(), now);
    }

    fn finish(&mut self, now: u32) {
        let left: Vec<usize> = self.still_in().collect();
        let shows = left.len() > 1;
        self.pay(&left, self.hands);
        for at in left {
            let Some(seat) = &mut self.table.seats[at] else { continue };
            seat.shown = self.hands[at].filter(|_| shows);
        }
        self.table.until = now + if shows { SHOWN } else { GAVE_UP };
    }

    fn pay(&mut self, left: &[usize], hands: [Option<[Card; 2]>; SEATS]) {
        let won = share(&self.table, &self.dead, &hands, left);
        for (seat, won) in self.table.seats.iter_mut().zip(won).filter_map(|(s, w)| Some((s.as_mut()?, w))) {
            seat.stack = (seat.stack + won).min(TOP);
            seat.paid = won as i32 - seat.put as i32;
        }
        for seat in self.table.seats.iter().flatten().filter(|s| s.plays && !s.bot) {
            note(&mut self.table.last, seat.player, Settled { round: self.table.round, paid: seat.paid });
        }
        self.table.stage = Stage::Over;
    }

    /// The host closes the meet, and nobody can play on. That counts as folding for the host. Between all others it is a
    /// tie: they get back what they bet, and share what those left there who folded. The cards decide nothing, as nobody
    /// had the chance to do something about them, and the house keeps nothing.
    pub fn cut_short(&mut self, host: u8) {
        if !matches!(self.table.stage, Stage::Bets { .. }) {
            return;
        }
        for seat in self.table.seats.iter_mut().flatten().filter(|s| !s.bot && s.player == host) {
            seat.did = Did::Fold;
        }
        let left: Vec<usize> = self.still_in().collect();
        self.pay(&left, [None; SEATS]);
    }

    /// Goes on when time is up. Whether anything changed.
    pub fn step(&mut self, now: u32) -> bool {
        if self.table.stage == Stage::Empty || now < self.table.until {
            return false;
        }
        match self.table.stage {
            Stage::Bets { turn: Some(at) } => {
                let at = usize::from(at);
                let what = if self.table.seats[at].is_some_and(|s| s.bot) {
                    self.decide(at)
                } else {
                    self.slept[at] += 1;
                    if self.table.to_call(at) == 0 { Choice::Call } else { Choice::Fold }
                };
                self.act(at, what, now);
            }
            Stage::Bets { turn: None } => self.more_cards(now),
            _ => {
                for at in 0..SEATS {
                    let Some(seat) = self.table.seats[at] else { continue };
                    let stays = if seat.bot { (BRINGS / 2..BRINGS * 3).contains(&seat.stack) } else { seat.stack >= BIG && !self.gone[at] && self.slept[at] < ASLEEP };
                    if !stays {
                        self.table.seats[at] = None;
                    }
                }
                self.gone = [false; SEATS];
                self.table.round += 1;
                if self.table.seats.iter().flatten().any(|s| !s.bot) {
                    self.deal(now);
                } else {
                    self.table = Table { round: self.table.round, button: self.table.button, last: std::mem::take(&mut self.table.last), ..Table::default() };
                    self.hands = [None; SEATS];
                }
            }
        }
        true
    }

    /// What a computer player does. It knows its own cards and what everybody can see.
    fn decide(&self, at: usize) -> Choice {
        let (Some(seat), Some(mine)) = (self.table.seats[at], self.hands[at]) else { return Choice::Fold };
        let mut dice = Dice(u64::from_le_bytes(random()) | 1);
        let (wants, raises, bluffs) = HABITS[usize::from(seat.player) % HABITS.len()];
        let table = &self.table;
        // Before the first cards in the middle, only those who have shown interest count.
        let early = table.board.is_empty();
        let others = self.still_in().filter(|o| *o != at && (!early || table.seats[*o].is_some_and(|s| s.bet > 0))).count().max(1);
        let chance = chance(mine, &table.board, others, &mut dice);
        let call = table.to_call(at) as f32;
        // Whoever puts everything in has something, most of the time.
        let fear = if call > table.pot() as f32 * 0.6 { 0.05 } else { 0.0 };
        let odds = call / (table.pot() as f32 + call).max(1.0);
        let better = chance * (others + 1) as f32;
        let bluff = dice.share() < bluffs && table.raises == 0;
        let first = |all: &[Choice]| all.iter().copied().find(|w| table.costs(at, *w).is_some()).unwrap_or(Choice::Call);
        if better > raises + 0.35 && dice.share() < 0.7 {
            let sure = chance > 0.86 && dice.share() < 0.35;
            return first(if sure { &[Choice::AllIn, Choice::Pot, Choice::Half] } else { &[Choice::Pot, Choice::Half, Choice::AllIn] });
        }
        if better > raises && dice.share() < 0.6 || bluff {
            return first(&[Choice::Half]);
        }
        if call == 0.0 || chance > odds + wants + fear - if early { 0.05 } else { 0.0 } { Choice::Call } else { Choice::Fold }
    }
}

/// Who gets how much. Nobody wins more from anybody than they have put in themselves.
/// `dead` is what those had put in who are no longer here. Without hands it is a tie, and the house keeps nothing.
fn share(table: &Table, dead: &[u32], hands: &[Option<[Card; 2]>; SEATS], left: &[usize]) -> [u32; SEATS] {
    let put = table.seats.map(|s| s.map_or(0, |s| s.put));
    let mut won = [0; SEATS];
    if let [one] = left {
        won[*one] = table.pot();
        return won;
    }
    let value = |at: usize| hands[at].map_or(0, |two| worth(&[&two[..], &table.board].concat()));
    let mut steps: Vec<u32> = left.iter().map(|at| put[*at]).collect();
    steps.sort_unstable();
    steps.dedup();
    let (mut below, mut raked) = (0, hands.iter().all(Option::is_none));
    for (i, step) in steps.iter().enumerate() {
        let last = i + 1 == steps.len();
        let from = |p: u32| if last { p.saturating_sub(below) } else { p.min(*step).saturating_sub(below) };
        let mut pot: u32 = put.iter().chain(dead).map(|p| from(*p)).sum();
        let play: Vec<usize> = left.iter().copied().filter(|at| put[*at] >= *step).collect();
        if !raked && play.len() > 1 {
            pot -= (pot / 20).min(RAKE);
            raked = true;
        }
        let best = play.iter().map(|at| value(*at)).max().unwrap_or(0);
        let winners: Vec<usize> = play.into_iter().filter(|at| value(*at) == best).collect();
        for (k, at) in winners.iter().enumerate() {
            won[*at] += pot / winners.len() as u32 + u32::from(k < pot as usize % winners.len());
        }
        below = *step;
    }
    won
}

impl Party {
    pub(super) fn at_poker(&mut self, player: u8, wish: Wish) -> Option<Notice> {
        let (Some(now), true) = (self.step_now(), self.setup.has_table()) else { return Some(Notice::NotNow) };
        let plays = self.seats.iter().any(|s| s.id == player && s.playing);
        // Nobody sits in two places.
        let elsewhere = self.pit.as_ref().is_some_and(|p| p.table.chair_of(player).is_some()) || self.bunker.plays.iter().any(|p| p.player == player);
        let parlor = self.parlor.get_or_insert_default();
        (!plays || elsewhere || !parlor.wish(player, wish, now)).then_some(Notice::NotNow)
    }

    /// Whether anything happened there.
    pub(super) fn keep_poker(&mut self) -> bool {
        let now = self.step_now();
        let Some(parlor) = &mut self.parlor else { return false };
        let Some(now) = now else {
            self.parlor = None;
            return true;
        };
        // As at the other table.
        parlor.table.last.retain(|l| self.seats.iter().any(|s| s.id == l.0 && !s.gone));
        let mut changed = false;
        for seat in parlor.table.seats.into_iter().flatten().filter(|s| !s.bot) {
            let here = self.seats.iter().any(|s| s.id == seat.player && s.playing && !s.gone);
            if !here && !parlor.is_leaving(seat.player) {
                parlor.rise(seat.player, now);
                changed = true;
            }
        }
        parlor.step(now) | changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the last hand of somebody brought or took.
    fn settled(p: &Parlor, player: u8) -> Option<Settled> {
        p.table.last.iter().rev().find(|l| l.0 == player).map(|l| l.1)
    }

    #[test]
    fn whoever_has_less_wins_less() {
        let mut table = Table { board: [12, 24, 36, 5, 20].map(Card).to_vec(), ..Table::default() };
        let seat = |put: u32| Some(Seat { put, plays: true, ..Seat::default() });
        // Kings, queens and jacks lie there. Aces win, but only from what they had, and then threes against nothing.
        table.seats = [seat(100), seat(400), seat(1000), seat(250)];
        let hands = [Some([0, 13].map(Card)), Some([2, 15].map(Card)), Some([1, 16].map(Card)), None];
        // 400 less 20 for the house, then 300 + 300 + 150, and nobody has called the last 600.
        assert_eq!(share(&table, &[], &hands, &[0, 1, 2]), [380, 750, 600, 0]);
        // Everybody else gave up.
        assert_eq!(share(&table, &[], &hands, &[2]), [0, 0, 1750, 0]);
        // Of what somebody left there who is gone, whoever has put in 100 wins 100 as well: 300 less 15, and then 300 + 300.
        (table.seats, table.dead) = ([seat(100), seat(400), None, None], 400);
        assert_eq!(share(&table, &[400], &hands, &[0, 1]), [285, 600, 0, 0]);
        assert_eq!(share(&table, &[400], &hands, &[1]), [0, 900, 0, 0]);
    }

    #[test]
    fn a_hand_that_is_cut_short_costs_nobody_but_the_host_and_whoever_folded() {
        let seat = |player: u8, put: u32, did: Did| Some(Seat { player, put, plays: true, did, ..Seat::default() });
        let ends = |seats: [Option<Seat>; SEATS], dead: &[u32]| {
            let table = Table { stage: Stage::Bets { turn: Some(1) }, seats, dead: dead.iter().sum(), ..Table::default() };
            let mut p = Parlor { table, dead: dead.to_vec(), hands: [Some([0, 13].map(Card)); SEATS], ..Parlor::default() };
            let all = p.table.pot();
            p.cut_short(1);
            let paid = p.table.seats.map(|s| s.map_or(0, |s| s.paid));
            assert_eq!(paid.iter().sum::<i32>() + p.table.seats.iter().flatten().map(|s| s.put as i32).sum::<i32>(), all as i32);
            assert_eq!(settled(&p, 1).map(|s| s.paid), Some(-(p.table.seats[0].unwrap().put as i32)));
            p.cut_short(1);
            assert_eq!(p.table.seats.map(|s| s.map_or(0, |s| s.paid)), paid, "only once");
            paid
        };
        use Did::{Fold, Nothing};
        // The host has put everything in. Whoever has put in less has a share in less of it.
        assert_eq!(ends([seat(1, 1000, Nothing), seat(2, 100, Nothing), seat(3, 400, Nothing), seat(4, 50, Fold)], &[]), [-1000, 75, 975, -50]);
        // Of what doesn't come out even the first one gets more, and somebody who left has their share in it as well.
        assert_eq!(ends([seat(1, 25, Fold), seat(2, 50, Nothing), None, seat(3, 50, Nothing)], &[50]), [-25, 38, 0, 37]);
        // It is the turn of somebody who hasn't put anything in yet.
        assert_eq!(ends([seat(1, 50, Nothing), seat(2, 0, Nothing), seat(3, 0, Nothing), seat(4, 25, Fold)], &[]), [-50, 38, 37, -25]);
        // Only one is left.
        assert_eq!(ends([seat(1, 300, Nothing), seat(2, 100, Fold), seat(3, 200, Nothing), None], &[]), [-300, -100, 400, 0]);
    }

    #[test]
    fn a_computer_player_only_gets_up_when_it_is_out_of_the_hand() {
        let mut p = Parlor::default();
        assert!(p.wish(7, Wish::Sit(1, BRINGS), 1));
        for at in [0, 2, 3] {
            assert!(!p.table.is_free(at) && !p.wish(8, Wish::Sit(at as u8, BRINGS), 2));
        }
        let pot = p.table.pot();
        let seat = p.table.seats[2].as_mut().unwrap();
        let put = seat.put;
        (seat.did, seat.put) = (Did::Fold, put + 100);
        assert!(p.wish(8, Wish::Sit(2, BRINGS), 2) && p.table.seat_of(8) == Some(2));
        // Nobody loses anything by that, neither cards nor chips.
        assert!(p.table.pot() == pot + 100 && p.dead == [put + 100] && p.still_in().count() == 3);
        assert!(matches!(p.table.stage, Stage::Bets { .. }));
        assert!(p.wish(8, Wish::Rise, 3) && p.table.pot() == pot + 100);
        // Once it is over they get up for anybody.
        p.table.stage = Stage::Over;
        assert!(p.wish(8, Wish::Sit(3, BRINGS), 4));
    }

    #[test]
    fn whoever_gets_up_folds_unless_everything_is_in() {
        // Aces against threes, for somebody with so many chips left, who may also leave the meet after that.
        let ends = |left: u32, leaves: bool| {
            let seat = |player: u8, stack: u32| Some(Seat { player, stack, put: 500, plays: true, ..Seat::default() });
            let table = Table { round: 9, stage: Stage::Bets { turn: None }, until: 1, board: [12, 24, 36, 5, 20].map(Card).to_vec(), seats: [seat(1, left), seat(2, 0), None, None], ..Table::default() };
            let hands = [Some([0, 13].map(Card)), Some([2, 15].map(Card)), None, None];
            let mut p = Parlor { table, hands, ..Parlor::default() };
            assert!(p.wish(1, Wish::Rise, 1));
            if leaves && !p.is_leaving(1) {
                p.rise(1, 1);
            }
            if p.table.stage != Stage::Over {
                assert!(p.step(1));
            }
            let paid = settled(&p, 1).map(|s| (s.round, s.paid));
            // They are not dealt in again, and it is still known how it ended.
            let now = p.table.until;
            assert!(p.step(now) && p.table.seat_of(1).is_none() && p.table.last.iter().any(|l| l.0 == 1));
            paid
        };
        assert_eq!((ends(0, false), ends(100, false), ends(0, true)), (Some((9, 475)), Some((9, -500)), Some((9, -500))));
    }

    /// Plays many hands by one rule. Returns what a hand brings on average.
    fn evening(hands: u32, mut plays: impl FnMut(&Parlor) -> Choice) -> f32 {
        let (mut p, mut now, mut sum, mut round) = (Parlor::default(), 1, 0i64, None);
        let mut done = 0;
        while done < hands {
            if p.table.seat_of(7).is_none() {
                assert!(p.wish(7, Wish::Sit(1, BRINGS), now));
            }
            let at = p.table.seat_of(7).unwrap();
            let all: u32 = p.table.seats.iter().flatten().map(|s| s.stack).sum::<u32>() + p.table.pot();
            match p.table.stage {
                Stage::Bets { turn: Some(t) } if usize::from(t) == at => {
                    let (what, then) = (plays(&p), p.table.moment(at).unwrap());
                    assert!(p.wish(7, Wish::Play(what, then), now) || p.wish(7, Wish::Play(Choice::Call, then), now));
                }
                _ => {
                    now = p.table.until;
                    p.step(now);
                }
            }
            if p.table.stage == Stage::Over && round != Some(p.table.round) {
                let left: u32 = p.table.seats.iter().flatten().map(|s| s.stack).sum();
                // Nothing appears or gets lost, but for what the house keeps.
                assert!(left <= all && left + RAKE >= all, "{all} {left} {:?}", p.table);
                assert!(p.table.board.len() == 5 || p.table.seats.iter().flatten().all(|s| s.shown.is_none()));
                round = Some(p.table.round);
                sum += i64::from(p.table.seats[at].unwrap().paid);
                done += 1;
            }
        }
        sum as f32 / hands as f32
    }

    #[test]
    fn nobody_beats_them_without_looking_at_the_cards() {
        let calls = evening(4000, |_| Choice::Call);
        let shoves = evening(4000, |_| Choice::AllIn);
        let folds = evening(1000, |_| Choice::Fold);
        println!("a hand brings {calls} to whoever calls, {shoves} to whoever goes all in and {folds} to whoever folds");
        // In the long run it is 60 less for whoever goes all in, but with luck so few hands bring some more than that.
        assert!(calls < 0.0 && shoves < 40.0 && folds < 0.0, "{calls} {shoves} {folds}");
    }
}
