//! Mini golf: which hole is on, who is done with it, and when all go on to the next one.
//!
//! Every game counts its own strokes, and says once what a hole took. What it has told us about its
//! ball until then has to fit that. Whoever says nothing in time gets the most there is.

use protocol::{Card, Green, Putted};
use sim::putt::{self, HOLES, Hole, MOST_STROKES};

use super::*;

/// Whoever is done with a hole is out of their car after this long, with some time for the news of it.
const ASIDE: u32 = putt::ASIDE + TICK_RATE;
/// Everybody sees the last ball drop and then looks at the card, for this long together. See also `putt::encore`.
const LOOK: u32 = 73 * TICK_RATE / 10;
/// Steps to see the last ball of all drop before the results are up.
const FAREWELL: u32 = 5 * TICK_RATE;
/// Once somebody is done, bots and those who seem to be away have this long.
const PATIENCE: u32 = 45 * TICK_RATE;
/// And this long, once all who are done want to go on.
const SOON: u32 = 10 * TICK_RATE;
/// Without a stroke, a ball never gets faster than this at once, in cm/s: moving walls push it a
/// little, and it rolls downhill.
const NUDGE: i64 = 22_00;
/// No ball is faster here, in cm/s, however hard it is hit.
const FASTEST: i64 = 70_00;
/// For this long after a stroke the car may still be pushing it.
const PUSHING: u32 = TICK_RATE;
/// How far off a cup may be from where the last news of a ball puts it, in cm.
const SPARE: i64 = 20_00;

/// How somebody is getting on, on this course.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Round {
    pub card: Card,
    /// The hole that what we know about their car and ball is about.
    pub hole: u8,
    /// The step at which they said that they are done with it.
    done: Option<u32>,
    /// The step at which they wanted to go on.
    eager: u32,
    /// The step of their last stroke, and the last one at which they sat in a car.
    struck: u32,
    sat: u32,
    /// They let the time of the last hole run out without touching their ball.
    away: bool,
    helped: bool,
    /// Everybody's places on the tees.
    row: putt::Row,
}

fn map(hole: u8) -> &'static Hole {
    &putt::holes()[usize::from(hole).min(HOLES - 1)]
}

/// Steps there are for it.
fn limit(hole: u8) -> u32 {
    map(hole).limit()
}

fn speed(b: &protocol::Ball) -> i64 {
    (f64::from(b.vx).hypot(b.vs.into())) as i64
}

/// On the felt of this hole.
pub(super) fn is_on(hole: u8, s: i32) -> bool {
    let (map, s) = (map(hole), s as f32 / 100.0);
    (map.from - 1.0..=map.to + 1.0).contains(&s)
}

impl Party {
    pub(super) fn is_putt(&self) -> bool {
        self.setup.is_putt()
    }

    /// Everybody is behind the first tee.
    pub(super) fn first_tee(&mut self) {
        self.signed = None;
        let first = self.setup.holes().0 as u8;
        self.green = self.is_putt().then(|| Green { hole: first, since: GO_TICK, until: GO_TICK + limit(first) });
        let row = self.setup.row(self.seats.iter().filter(|s| s.playing).count());
        for seat in self.seats.iter_mut().filter(|s| s.playing) {
            // A part of the course: what comes before counts for nothing.
            seat.round = Round { row, hole: first, card: Card { holes: first, ..Card::default() }, ..Round::default() };
            if self.green.is_some() {
                (seat.ball.tick, seat.ball.ball) = (GO_TICK, seat.teed(first));
                seat.last.body = Body::Driving(seat.parked(first));
            }
        }
        if let Some(traffic) = &mut self.traffic {
            traffic.line_up(row, first.into());
        }
    }

    /// Before anything is made of what a player says about step `tick`. False if it is about a hole
    /// that is over.
    pub(super) fn catches_up(&mut self, id: u8, tick: u32) -> bool {
        let Some(green) = self.green else { return true };
        let behind = self.seats.iter().any(|s| s.id == id && s.round.hole < green.hole);
        if tick < green.since {
            return behind || usize::from(green.hole) == self.setup.holes().0;
        }
        if behind {
            self.go_on(id, green);
        }
        true
    }

    /// Puts a player's car and ball on the tee of the hole that is on.
    fn go_on(&mut self, id: u8, green: Green) {
        let Some(traffic) = &mut self.traffic else { return };
        let Some(seat) = self.seats.iter_mut().find(|s| s.id == id) else { return };
        let own = traffic.own(seat.slot.into());
        if seat.ride != own {
            seat.last.damage = protocol::Damage(traffic.damage(own).unwrap_or_default());
        }
        // Their first word about the hole is of this step.
        seat.last = State { tick: green.since - 1, ride: own, body: Body::Driving(seat.parked(green.hole)), ..seat.last };
        (seat.ride, seat.driving, seat.wants, seat.lead) = (own, seat.playing_in, None, 0);
        (seat.claimed, seat.work) = (seat.last.damage, 0);
        // What others did to the ball on the last hole still counts as heard.
        let ball = seat.teed(green.hole);
        seat.ball = Report { tick: green.since, number: seat.ball.number, strokes: seat.round.card.total(), ball };
        seat.hit_by = None;
        seat.trail.clear();
        let round = &mut seat.round;
        (round.hole, round.done, round.struck, round.sat) = (green.hole, None, green.since, green.since);
        let news = traffic.drive_off(own);
        self.tell(&[news]);
    }

    /// Runs the round. Returns whether anything changed.
    pub(super) fn keep_round(&mut self, tick: u32) -> bool {
        let Some(green) = self.green else { return false };
        // As in `hurry`: nobody waits for bots that have nobody left to play with.
        if self.seats.iter().all(|s| !s.playing || s.gone || s.bot.is_some()) {
            self.seats.iter_mut().filter(|s| s.playing).for_each(|s| s.give_up(tick));
            self.end_if_done();
            return true;
        }
        if tick < green.since {
            return false;
        }
        if let Some(at) = self.signed {
            let over = tick >= at + FAREWELL;
            if over {
                self.end_if_done();
            }
            return over;
        }
        if let Some(traffic) = &mut self.traffic {
            traffic.go_to_hole(green.hole, green.since);
        }
        let late: Vec<u8> = self.seats.iter().filter(|s| s.playing && s.round.hole < green.hole).map(|s| s.id).collect();
        late.into_iter().for_each(|id| self.go_on(id, green));

        let is_out = |s: &&mut Seat| s.playing && s.result.is_none() && s.round.card.holes <= green.hole;
        // Nobody waits for long for those who aren't there. If nobody is, there is no hurry either.
        let people = || self.seats.iter().filter(|s| s.playing && s.bot.is_none() && !s.gone && s.round.done.is_some());
        let done = people().filter_map(|s| s.round.done).max();
        let first = people().filter_map(|s| s.round.done).min();
        let last = green.since.saturating_add(limit(green.hole)).min(self.last_putt(green.since, first));
        let eager = people().filter(|s| s.lost.is_none()).all(|s| s.round.card.eager).then(|| people().filter(|s| s.round.card.eager).map(|s| s.round.eager).max()).flatten();
        let ends = done.map(|at| at.saturating_add(PATIENCE).min(eager.map_or(u32::MAX, |at| at.saturating_add(SOON))));
        let hurry = ends.filter(|_| self.seats.iter_mut().filter(is_out).all(|s| s.bot.is_some() || s.is_away()));
        let until = hurry.map_or(last, |at| at.min(last));
        let mut changed = until != green.until;
        self.green = Some(Green { until, ..green });
        // The last news of those who play to the end may still be on its way.
        if tick >= last.saturating_add(GRACE_TICKS) || hurry.is_some_and(|at| tick >= at) {
            for seat in self.seats.iter_mut().filter(is_out) {
                seat.round.away = seat.is_away() || seat.ball.strokes <= seat.round.card.total();
                let spent = tick.min(last) - green.since;
                seat.round.card.write(MOST_STROKES as u8, false, spent);
                changed = true;
            }
        }
        if self.seats.iter_mut().filter(is_out).next().is_some() {
            return changed;
        }
        let next = green.hole + 1;
        if usize::from(next) < self.setup.holes().1 {
            let since = tick + LOOK + putt::encore(green.hole.into());
            self.green = Some(Green { hole: next, since, until: since + limit(next) });
        } else {
            self.sign_cards();
            self.signed = Some(tick);
        }
        true
    }

    /// Whoever has played all of them has a result.
    fn sign_cards(&mut self) {
        let all = self.setup.holes().1;
        for seat in self.seats.iter_mut().filter(|s| s.playing && usize::from(s.round.card.holes) == all) {
            let (card, helped) = (seat.round.card, seat.round.helped);
            let finish = Finish { ticks: card.spent, strokes: card.total(), style_strokes: 0, helped };
            seat.result.get_or_insert(Score { finish, holed: true, won: None, points: 0 });
        }
    }

    /// Somebody who is done doesn't want to wait for bots. Off the putting course `hurry` sees to it.
    pub(super) fn wants_on(&mut self, id: u8, hole: u8, now: u32) {
        let Some(green) = self.green else {
            self.seat(id).filter(|s| s.playing && s.result.is_some()).into_iter().for_each(|s| s.round.card.eager = true);
            return;
        };
        let on = Some(green.hole);
        if let Some(seat) = self.seat(id)
            && on == Some(hole) && seat.is_watching() && !seat.round.card.eager
        {
            (seat.round.card.eager, seat.round.eager) = (true, now);
            self.keep_round(now);
        }
    }

    /// Somebody says that they are done with a hole.
    pub(super) fn putted(&mut self, id: u8, p: Putted, now: u32) -> Result<(), Refusal> {
        let Some(green) = self.green else { return Ok(()) };
        // About one that is over, or again.
        if p.hole != green.hole || !self.catches_up(id, p.tick) {
            return Ok(());
        }
        let Some(seat) = self.seat(id).filter(|s| s.playing && s.result.is_none() && s.round.card.holes == p.hole) else {
            return Ok(());
        };
        let known = seat.ball.strokes.saturating_sub(seat.round.card.total());
        let spent = p.tick.saturating_sub(green.since);
        // We may hear of it again after a lost connection. The ball has rattled on in the cup since, but nobody has hit it.
        let (ball, cup) = (&seat.ball.ball, map(green.hole).cup);
        let lies = (f32::from(ball.x) / 100.0 - cup.0).hypot(ball.s as f32 / 100.0 - cup.1) < putt::CUP_RADIUS;
        let again = !p.sunk || lies && p.tick.saturating_add(EARLY_TICKS) >= seat.round.struck;
        let on_time = p.tick >= green.since
            && p.tick <= now.saturating_add(EARLY_TICKS)
            && spent <= limit(green.hole) + TICK_RATE / 10
            && (again || p.tick.saturating_add(EARLY_TICKS) >= seat.ball.tick);
        // Somebody else may have knocked it in before they ever hit it. That counts as one.
        let least = u16::from(seat.ball.ball.teed || known > 0);
        let counted = (least..=MOST_STROKES as u16).contains(&p.strokes.into()) && u16::from(p.strokes) >= known;
        if !on_time || p.sunk && !(counted && seat.can_sink(green, p.tick, p.strokes.into(), known)) {
            return Err(Refusal::Kicked);
        }
        // Giving up is always worth the same.
        let strokes = if p.sunk { p.strokes.max(1) } else { MOST_STROKES as u8 };
        let round = &mut seat.round;
        round.card.write(strokes, p.sunk, spent.min(limit(green.hole)));
        round.done = Some(p.tick);
        round.away = known == 0 && !p.sunk;
        round.helped |= p.helped;
        // Their car is gone until the next one, unless somebody else is in it.
        let (ride, sits) = (seat.ride, seat.sits());
        if !sits && !self.is_driven(id, ride)
            && let Some(traffic) = &mut self.traffic
        {
            let news = traffic.drive_off(ride);
            self.tell(&[news]);
        }
        self.keep_round(now);
        Ok(())
    }
}

impl Seat {
    /// Their ball on the tee of a hole.
    pub(super) fn teed(&self, hole: u8) -> protocol::Ball {
        protocol::Ball::of(&self.round.row.ball(hole.into(), self.slot.into()))
    }

    /// Their car behind it.
    pub(super) fn parked(&self, hole: u8) -> Car {
        let mut car = sim::Car::new(self.playing_in);
        (car.x, car.s) = self.round.row.car(hole.into(), self.slot.into());
        Car::of(&car, 0.0, 0.0)
    }

    /// Whether they are done with their hole, and so on foot and in nobody's way until the next one.
    pub(super) fn is_watching(&self) -> bool {
        self.round.card.holes > self.round.hole
    }

    /// The same, and they have had the time to get out.
    pub(super) fn is_aside(&self, tick: u32) -> bool {
        self.is_watching() && self.round.done.is_some_and(|at| tick > at + ASIDE)
    }

    /// Whether a report of their own ball is one that can be. The usual limits are for a whole road.
    pub(super) fn may_putt(&self, new: &Report) -> bool {
        let (old, round) = (&self.ball, &self.round);
        let total = round.card.total();
        let more = new.strokes > old.strokes;
        // Only from a car. What they did just before getting out may be news.
        let sat = self.sits() || new.tick < round.sat.saturating_add(TOO_LATE);
        let tee = self.teed(round.hole);
        let leant_on = speed(&new.ball) <= NUDGE && new.ball.s.abs_diff(tee.s).max(new.ball.x.abs_diff(tee.x).into()) < 5_00;
        let free = more || new.number != old.number || new.tick < round.struck.saturating_add(PUSHING);
        is_on(round.hole, new.ball.s)
            && new.strokes <= total + if self.is_watching() { 0 } else { MOST_STROKES as u16 }
            // Nobody else can hit it on its tee. Without a stroke it only rolls away if a car leans on it.
            && (new.ball.teed || new.strokes > total || self.is_watching() || !old.ball.teed || leant_on)
            && (!more || sat)
            && speed(&new.ball) <= FASTEST
            && (free || speed(&new.ball) <= speed(&old.ball) + NUDGE)
    }

    /// Whether the game has just put them somewhere else: behind their ball when they asked for that, or back on
    /// their place at the tee, out of a pit, or beside the cup, out of that.
    pub(super) fn is_put_back(&mut self, new: &State, now: u32) -> bool {
        let (x, s, pace): (i32, i32, i64) = match new.body {
            Body::Driving(c) => (c.x.into(), c.s, i64::from(c.speed).abs()),
            Body::OnFoot(f) => (f.x.into(), f.s, f.pace()),
            _ => return false,
        };
        let near = |to: (f32, f32), far: f32| (x as f32 / 100.0 - to.0).hypot(s as f32 / 100.0 - to.1) < far;
        let (ball, place) = (&self.ball.ball, self.round.row.car(self.round.hole.into(), self.slot.into()));
        let ball = (f32::from(ball.x) / 100.0, ball.s as f32 / 100.0);
        let cup = map(self.round.hole).cup;
        // Only a car that sat in the cup is put beside it.
        let fell = match self.last.body {
            Body::Driving(c) => (f32::from(c.x) / 100.0 - cup.0).hypot(c.s as f32 / 100.0 - cup.1) < putt::CUP_RADIUS + 1.0,
            _ => false,
        };
        let there = near(ball, 18.0) || near(place, 5.0) || fell && near(cup, 7.0);
        let on_time = new.tick > self.last.tick && new.tick <= now.saturating_add(EARLY_TICKS);
        let is = there && on_time && pace < 3_00;
        if is {
            self.lead = 0;
        }
        is
    }

    /// Nobody seems to be playing here.
    fn is_away(&self) -> bool {
        self.round.away && self.ball.strokes <= self.round.card.total()
    }

    /// Whether their ball can have been in the cup by then, for all we know about it.
    fn can_sink(&self, green: Green, tick: u32, strokes: u16, known: u16) -> bool {
        let (ball, cup) = (&self.ball.ball, map(green.hole).cup);
        let away = ((cup.0 * 100.0 - f32::from(ball.x)) as f64).hypot((cup.1 * 100.0 - ball.s as f32) as f64) as i64;
        let steps = i64::from(tick.saturating_sub(self.ball.tick));
        // A stroke that we haven't heard of yet may have sent it off faster.
        let fastest = if strokes > known { FASTEST } else { speed(ball) + NUDGE };
        away <= fastest * steps / TICK_RATE as i64 + SPARE
    }

    /// Notes what we have to remember of their last news.
    pub(super) fn note_putt(&mut self, struck: bool) {
        if struck {
            self.round.struck = self.ball.tick;
        }
        if self.sits() {
            self.round.sat = self.last.tick;
        }
    }
}

/// Whether somebody's ball can be where another player says they hit it: it rolls on, and for them something else may
/// just have pushed it. Everybody's news is quick here.
pub(super) fn rolls_to(ball: &Report, hit: &Report) -> bool {
    let steps = i64::from(hit.tick.abs_diff(ball.tick));
    let away = i64::from(hit.ball.s.abs_diff(ball.ball.s).max(hit.ball.x.abs_diff(ball.ball.x).into()));
    away <= (speed(&ball.ball) * steps + NUDGE * steps.min(TICK_RATE.into())) / TICK_RATE as i64 + SPARE
}

/// Whether a hit on somebody's ball can be: from a car, or from a ball of their own, that is close.
pub(super) fn reaches(seat: &Seat, hit: &Report) -> bool {
    let steps = i64::from(hit.tick.abs_diff(seat.ball.tick));
    let away = i64::from(hit.ball.s.abs_diff(seat.ball.ball.s).max(hit.ball.x.abs_diff(seat.ball.ball.x).into()));
    let rolls = !seat.ball.ball.teed && away <= (speed(&seat.ball.ball) + NUDGE) * steps / TICK_RATE as i64 + SPARE;
    rolls || seat.sat(hit.tick) && seat.near(sim::Road::PuttPalace, hit.ball.s, hit.tick)
}
