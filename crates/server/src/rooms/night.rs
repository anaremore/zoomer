//! Party Night: five short events in a row, with points after each. Whoever is last picks one of three
//! silly rules for the next one. Nobody but the server decides what is played, what it is worth, who
//! picks and from what.

use std::cmp::Ordering;

use protocol::{EVENTS, Evening, Night, OFFERS, Rule, Silly, Stage, points, standing, total};

use super::*;

/// Time to read the standings, unless everybody wants to go on.
const STANDINGS: u64 = 9_000_000;
/// Time to pick a rule, and how long bots pretend to think about it.
const PICKING: u64 = 12_000_000;
const BOT_PICKS: u64 = 3_000_000;
/// Whoever has to pick because somebody else left has at least this long.
const TAKES_OVER: u64 = 6_000_000;
/// Time to read what was picked.
const REVEAL: u64 = 4_500_000;
/// An event is over after this long at the latest, in a race and in golf. Whoever is still on the way
/// then is placed by how far they got.
const LONGEST: [u32; 2] = [150 * TICK_RATE, 210 * TICK_RATE];
/// The same once somebody has finished.
const LAST_CALL: [u32; 2] = [30 * TICK_RATE, 45 * TICK_RATE];

/// On the putting course: the longest that a hole goes on, and once somebody is done with it.
const HOLE: u32 = 80 * TICK_RATE;
const HOLE_CALL: u32 = 40 * TICK_RATE;

/// How an evening is going.
pub(super) struct Tonight {
    /// What the lobby goes back to afterwards.
    base: Setup,
    plan: [Setup; EVENTS],
    event: usize,
    stage: Stage,
    /// Rules that have had their turn.
    used: Vec<Rule>,
    /// The points of those who left, for when they come back.
    purses: Vec<(Who, [u8; EVENTS])>,
}

/// Whichever is more, for each event: somebody who comes back has points from before, or from since.
fn merged(a: [u8; EVENTS], b: [u8; EVENTS]) -> [u8; EVENTS] {
    std::array::from_fn(|i| a[i].max(b[i]))
}

fn shuffle<T>(all: &mut [T]) {
    for i in (1..all.len()).rev() {
        all.swap(i, usize::from(u16::from_le_bytes(random())) % (i + 1));
    }
}

/// Five events that differ as much as what may be played allows: races at both ends, and in between
/// a round of golf, some holes on the putting course and a run on the highway.
fn plan(base: &Setup, house: &House) -> [Setup; EVENTS] {
    let (palace, highway) = (sim::Road::PuttPalace.index(), sim::Road::CutUp.index());
    let kind = |e: &Event| match e {
        e if e.road == palace => 1,
        e if e.road == highway => 2,
        e if e.mode == Mode::Golf => 3,
        _ => 0,
    };
    let mut kinds = [0, 1, 2, 3, 0];
    shuffle(&mut kinds[1..4]);
    let mut all = house.events();
    shuffle(&mut all);
    let mut played: Vec<Event> = Vec::new();
    kinds.map(|wanted| {
        let new = |e: &&Event| !played.contains(e);
        let elsewhere = |e: &&Event| played.iter().all(|p| p.road != e.road);
        let fits = || all.iter().filter(|e| kind(e) == wanted);
        let found = fits().find(|e| elsewhere(e)).or(fits().find(new)).or(all.iter().find(elsewhere)).or(all.iter().find(new));
        // With very little to choose from, some of it comes again.
        let event = found.or(all.get(played.len() % all.len().max(1))).copied().unwrap_or(Event { mode: Mode::Golf, road: 0 });
        played.push(event);
        let setup = Setup { mode: event.mode, road: event.road, seed: new_seed(), carts: false, evening: Evening::Part, silly: None, ..*base }.tidy();
        // Carts only where they have to be, so that there is something to pick.
        if house.allows(&setup) { setup } else { Setup { carts: true, ..setup } }
    })
}

/// Up to three for this event, and at most one of them against the leader.
fn offers(setup: &Setup, house: &House, used: &[Rule]) -> [Option<Rule>; OFFERS] {
    let mut all = Rule::ALL.to_vec();
    shuffle(&mut all);
    // Those that had their turn only if there is nothing else.
    all.sort_by_key(|r| used.contains(r));
    let mut found = [None; OFFERS];
    let mut mean = false;
    let fits = all.into_iter().filter(|r| r.suits(setup) && house.allows(&r.bend(*setup, NOBODY)));
    let fair = fits.filter(|r| !r.is_for_leader() || !std::mem::replace(&mut mean, true));
    found.iter_mut().zip(fair).for_each(|(place, rule)| *place = Some(rule));
    found
}

fn any_of(offers: &[Option<Rule>; OFFERS]) -> Option<Rule> {
    let all: Vec<Rule> = offers.iter().flatten().copied().collect();
    all.get(usize::from(random::<1>()[0]) % all.len().max(1)).copied()
}

impl Tonight {
    pub fn view(&self) -> Night {
        Night { event: self.event as u8, plan: self.plan.map(|s| s.event()), stage: self.stage }
    }
}

impl Party {
    /// A match is on, or the next event of an evening is about to be.
    pub(super) fn is_busy(&self) -> bool {
        matches!(self.phase, Phase::Playing { .. } | Phase::Between)
    }

    /// Lays out the evening, if that is what the lobby is set up for.
    pub(super) fn open_evening(&mut self) {
        if !self.setup.is_party() {
            return;
        }
        let plan = plan(&self.setup, &self.house);
        self.tonight = Some(Tonight { base: self.setup, plan, event: 0, stage: Stage::Playing, used: Vec::new(), purses: Vec::new() });
        self.setup = plan[0];
        self.seats.iter_mut().for_each(|s| s.points = [0; EVENTS]);
    }

    /// The longest that this match can go on, and how much longer once somebody has finished, in steps.
    pub(super) fn time_limits(&self, config: &Config) -> (u32, u32) {
        let steps = |d| (micros(d) * u64::from(TICK_RATE) / 1_000_000) as u32;
        let (longest, last_call) = (steps(config.match_limit), steps(config.finish_limit));
        if self.tonight.is_none() {
            return (longest, last_call);
        }
        let golf = usize::from(self.setup.mode == Mode::Golf);
        (longest.min(LONGEST[golf]), last_call.min(LAST_CALL[golf]))
    }

    /// When a hole that began at this step is over for everybody, if somebody was done with it at that one.
    pub(super) fn last_putt(&self, since: u32, done: Option<u32>) -> u32 {
        if self.tonight.is_none() {
            return u32::MAX;
        }
        done.map_or(u32::MAX, |at| at.saturating_add(HOLE_CALL)).min(since.saturating_add(HOLE))
    }

    /// Those who left an earlier event and are back get what they had.
    pub(super) fn give_back(&mut self, id: u8, who: Who) {
        let Some(tonight) = &mut self.tonight else { return };
        let kept = tonight.purses.iter().position(|p| p.0 == who).map(|i| tonight.purses.swap_remove(i).1);
        if let (Some(kept), Some(seat)) = (kept, self.seats.iter_mut().find(|s| s.id == id)) {
            seat.points = merged(seat.points, kept);
        }
    }

    /// Somebody goes for good, with these points.
    pub(super) fn keep_points(&mut self, who: Option<Who>, points: [u8; EVENTS]) {
        let (Some(tonight), Some(who)) = (&mut self.tonight, who) else { return };
        if total(&points) == 0 {
            return;
        }
        if let Some(back) = self.seats.iter_mut().find(|s| !s.gone && s.friend == Some(who)) {
            back.points = merged(back.points, points);
        } else {
            if tonight.purses.len() >= MOST_WINS {
                tonight.purses.remove(0);
            }
            tonight.purses.push((who, points));
        }
    }

    /// Who did better in the event that is over. Whoever didn't get to the end is placed by how far
    /// they came.
    fn better(&self, a: &Seat, b: &Seat) -> Ordering {
        let (mode, road) = (self.setup.mode, sim::Road::from_index(self.setup.road));
        let golf = mode == Mode::Golf;
        let far = |s: &Seat| match () {
            _ if self.setup.is_putt() => i64::from(s.round.card.holes),
            _ if self.setup.is_cut_up() => 0,
            _ if golf => s.ball.ball.s.into(),
            _ => s.position(),
        };
        match (a.result.filter(|r| r.holed), b.result.filter(|r| r.holed)) {
            (Some(a), Some(b)) => a.order(&b, mode, road),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => a.gone.cmp(&b.gone).then(far(b).cmp(&far(a))),
        }
    }

    /// An event is over: points for everybody who is still here, and then the next one or the end.
    pub(super) fn event_over(&mut self) {
        let Some(event) = self.tonight.as_ref().map(|t| t.event) else { return };
        let earned: Vec<(u8, usize)> = self
            .seats
            .iter()
            .filter(|s| s.playing && !(s.gone && s.result.is_none_or(|r| !r.holed)))
            .map(|s| (s.id, self.seats.iter().filter(|o| o.playing && self.better(o, s) == Ordering::Less).count()))
            .collect();
        for (id, place) in earned {
            if let Some(seat) = self.seat(id) {
                seat.points[event] = points(event, place);
            }
        }
        if event + 1 >= EVENTS {
            return self.end_evening();
        }
        // Whoever has left is on no card any more, but may come back.
        let left: Vec<_> = self.seats.iter().filter(|s| s.gone).map(|s| (s.friend, s.points)).collect();
        self.seats.retain(|s| !s.gone);
        left.into_iter().for_each(|(who, points)| self.keep_points(who, points));
        for seat in &mut self.seats {
            (seat.ready, seat.watching, seat.showing) = (false, false, false);
        }
        self.phase = Phase::Between;
        (self.traffic, self.green, self.starts) = (None, None, None);
        if let Some(tonight) = &mut self.tonight {
            tonight.event = event + 1;
            tonight.stage = Stage::Standings { until: self.now + STANDINGS };
        }
    }

    /// Everybody gets the final card, and the lobby is as it was.
    fn end_evening(&mut self) {
        let Some(tonight) = &mut self.tonight else { return };
        (tonight.stage, tonight.event) = (Stage::Over, EVENTS);
        let base = tonight.base;
        self.phase = Phase::Results;
        let best = self.seats.iter().map(|s| s.points).min_by(standing);
        if self.seats.len() >= 2
            && let Some(best) = best.filter(|b| total(b) > 0)
        {
            self.count_wins(|s| standing(&s.points, &best).is_eq());
        }
        self.show_card(|_| true);
        self.tonight = None;
        self.setup = Setup { seed: new_seed(), ..base };
        self.seats.iter_mut().for_each(|s| s.points = [0; EVENTS]);
        self.lobby();
    }

    /// Everybody who is here by how they stand, the leader first. Chance decides between those who are
    /// level in every event.
    fn ranked(&self) -> Vec<u8> {
        let mut all: Vec<&Seat> = self.seats.iter().filter(|s| !s.gone).collect();
        shuffle(&mut all);
        all.sort_by(|a, b| standing(&a.points, &b.points));
        all.iter().map(|s| s.id).collect()
    }

    /// Whoever is last of those who can pick.
    fn last_one(&self) -> u8 {
        let here = |id: &u8| self.seats.iter().any(|s| s.id == *id && s.is_there());
        self.ranked().into_iter().rfind(here).unwrap_or(NOBODY)
    }

    /// Runs what is between two events. Returns whether anything changed.
    pub(super) fn keep_evening(&mut self, now: u64) -> bool {
        if self.phase != Phase::Between {
            return false;
        }
        if self.seats.len() < 2 {
            // Nobody left to play with.
            self.end_evening();
            return true;
        }
        let Some(tonight) = &self.tonight else { return false };
        let next = tonight.plan[tonight.event];
        match tonight.stage {
            Stage::Standings { until } => {
                let mut people = self.seats.iter().filter(|s| s.is_there() && s.bot.is_none()).peekable();
                let all_done = people.peek().is_some() && people.all(|s| s.ready);
                if now < until && !all_done {
                    return false;
                }
                let offers = offers(&next, &self.house, &tonight.used);
                self.set_stage(Stage::Picking { until: now + PICKING, picker: self.last_one(), offers });
            }
            Stage::Picking { until, picker, offers } => {
                let Some(seat) = self.seats.iter().find(|s| s.id == picker && s.is_there()) else {
                    let last = self.last_one();
                    if last == NOBODY {
                        self.reveal(any_of(&offers), NOBODY, now);
                    } else {
                        self.set_stage(Stage::Picking { until: until.max(now + TAKES_OVER), picker: last, offers });
                    }
                    return true;
                };
                let bot = seat.bot.is_some();
                if now >= until {
                    self.reveal(any_of(&offers), NOBODY, now);
                } else if bot && now + PICKING >= until + BOT_PICKS {
                    self.reveal(any_of(&offers), picker, now);
                } else {
                    return false;
                }
            }
            Stage::Reveal { until, silly, .. } => {
                if now < until {
                    return false;
                }
                if self.seats.iter().filter(|s| !s.away).count() < 2 {
                    self.end_evening();
                    return true;
                }
                self.setup = silly.rule.bend(next, silly.leader);
                self.set_stage(Stage::Playing);
                self.begin_match(now);
            }
            Stage::Playing | Stage::Over => return false,
        }
        true
    }

    fn set_stage(&mut self, stage: Stage) {
        self.seats.iter_mut().for_each(|s| s.ready = false);
        if let Some(tonight) = &mut self.tonight {
            tonight.stage = stage;
        }
    }

    fn reveal(&mut self, rule: Option<Rule>, by: u8, now: u64) {
        // There always is one: this is possible everywhere.
        let rule = rule.unwrap_or(Rule::Mirror);
        let leader = self.ranked().into_iter().find(|id| *id != by).unwrap_or(NOBODY);
        if let Some(tonight) = &mut self.tonight {
            tonight.used.push(rule);
        }
        self.set_stage(Stage::Reveal { until: now + REVEAL, silly: Silly { rule, leader }, by });
    }

    /// Somebody picks. Only whoever is asked can, and only what is on offer.
    pub(super) fn pick_rule(&mut self, id: u8, which: u8, now: u64) -> Option<Notice> {
        let stage = self.tonight.as_ref().map(|t| t.stage).filter(|_| self.phase == Phase::Between);
        let Some(Stage::Picking { picker, offers, .. }) = stage else { return Some(Notice::NotNow) };
        let rule = offers.get(usize::from(which)).copied().flatten();
        if picker != id || rule.is_none() {
            return Some(Notice::NotNow);
        }
        self.reveal(rule, id, now);
        None
    }

    /// Wants to see no more of the standings.
    pub(super) fn has_seen(&mut self, id: u8, ready: bool, now: u64) {
        if matches!(self.tonight.as_ref().map(|t| t.stage), Some(Stage::Standings { .. }))
            && let Some(seat) = self.seat(id)
        {
            seat.ready = ready;
            self.keep_evening(now);
        }
    }
}
