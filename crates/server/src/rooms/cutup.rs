//! Cut Up in a match: everybody has the same highway and the same traffic, and as many runs as fit
//! into the time. Whoever has the best single run wins.
//!
//! Friends may end up kilometers apart, so everybody has a window of their own on that traffic, which
//! goes along with them. Whoever hits something hits it in every window that shows it.
//!
//! Every game counts its own points. They can't be more than what the way it went is worth: how far,
//! and past how many others how fast.

use sim::cutup;

use super::*;

/// Wrecks are off the road after this long.
const CLEARED: u32 = 4 * TICK_RATE;
/// Nobody goes again sooner than this.
const BREATH: u32 = TICK_RATE / 4;
/// Whoever goes again is this close to a friend, or to their last wreck, in cm. With some room for
/// news that takes a while.
const CLOSE: i64 = 160_00;
/// Further away than this, they have come to other traffic, in cm.
const ELSEWHERE: i64 = 80_00;
/// A wreck doesn't get this far between two messages, in cm.
const WATCHES: i64 = 12_00;
/// Whoever leaves more room than this passes somebody for nothing, and a near miss needs less than
/// that, both from the middle of the car. A lot more than in the game, as cars move between two messages.
const BESIDE: f32 = 5.0;
const NEAR: f32 = 3.2;

/// How somebody is getting on.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Run {
    /// As they count them, and the step at which it began.
    number: u8,
    since: u32,
    points: u32,
    /// The best of those before.
    best: u32,
    /// The most that it can be worth by now, and the combo they can have.
    most: f32,
    combo: u32,
    /// Seconds since anything could have added to that.
    quiet: f32,
    /// The step of the crash that ended it.
    over: Option<u32>,
}

impl Run {
    /// With the one that is still going.
    pub fn best(&self) -> u32 {
        self.best.max(self.points)
    }

    /// Only those that are over.
    pub fn finished(&self) -> u32 {
        if self.over.is_some() { self.best() } else { self.best }
    }

    pub fn is_over(&self) -> bool {
        self.over.is_some()
    }

    /// Nobody can run into the wreck any more.
    pub fn is_cleared(&self, tick: u32) -> bool {
        self.over.is_some_and(|at| tick > at + CLEARED)
    }

    /// What they can have made of this stretch at most. `passed`: see `Traffic::passed`.
    /// `friends` may have gone through the same gaps, and `bike` if they can do it on one wheel.
    fn earn(&mut self, car: &Car, along: f32, seconds: f32, passed: &[(f32, f32)], friends: usize, bike: bool) {
        let moved = along.max(0.0);
        // No faster than they really got along, or a little, and nobody slides further round than sideways.
        let most = 1.25 * along.abs() / seconds.max(sim::DT) + 10.0;
        let speed = (f32::from(car.speed) / 100.0).clamp(-most, most);
        let slide = (f32::from(car.drift).abs() / 1000.0).min(1.6);
        self.quiet += seconds;
        if self.quiet > sim::COMBO_SECONDS + 1.0 {
            // From here on a combo is lost bit by bit in the game as well.
            self.combo = self.combo.min(cutup::MOST_TIMES * cutup::STEP).saturating_sub(cutup::STEP);
            self.quiet -= 0.8;
        }
        for (theirs, room) in passed.iter().filter(|p| p.1 < BESIDE) {
            self.quiet = 0.0;
            // One can be a near miss, a cut and the second half of a thread at once.
            let close = *room < NEAR;
            self.combo += if close { 3 } else { 1 };
            let fast = ((speed - theirs).abs() * 1.15 / 40.0).min(2.6);
            let near = if close { 150.0 * (1.0 + slide) + 120.0 } else { 0.0 };
            let points = (near + 80.0 * 1.4 * 1.5 + 25.0 * fast) * if bike { sim::ONE_WHEEL } else { 1.0 };
            let together = if close { cutup::TOGETHER * friends as f32 } else { 0.0 };
            // A friend may come through later, when there is more of a combo.
            self.most += points * fast * cutup::Run::times(self.combo) as f32 + together * cutup::MOST_TIMES as f32;
        }
        // Ten for every twenty meters, and what slides along walls are worth.
        let sliding = if slide > 0.03 { 320.0 * 4.2 * 3.0 * slide * speed.abs() / 45.0 } else { 0.0 };
        self.most += moved * 0.55 + sliding * sim::Road::CutUp.drift_style().0 * seconds;
    }

    fn says(&mut self, points: u32, tick: u32) {
        if self.over.is_none() {
            // Far more than anybody earns in that time. See `sim::possible`.
            let most = (self.most as u32).min(5_000 + 40 * tick.saturating_sub(self.since));
            self.points = self.points.max(points.min(most));
        }
    }
}

impl Seat {
    /// To other traffic.
    fn move_in(&mut self, around: Option<Box<Traffic>>) {
        if let Some(around) = around {
            self.outbox.moves(&around.all());
            self.around = Some(around);
        }
    }
}

impl Party {
    /// Everybody rolls up to the start side by side, and it is clear when it ends.
    pub(super) fn first_run(&mut self) {
        if !self.setup.is_cut_up() {
            return;
        }
        if let Phase::Playing { deadline, .. } = &mut self.phase {
            *deadline = Some(GO_TICK + self.setup.cut_up());
        }
        for seat in self.seats.iter_mut().filter(|s| s.playing) {
            seat.last.body = Body::Driving(rolling(seat.slot, 0));
            // Something to begin with, for whatever is lost in rounding.
            seat.run = Run { most: 600.0, since: GO_TICK, ..Run::default() };
            seat.around = self.traffic.clone().map(Box::new);
        }
    }

    /// Traffic around each of them, and to each only what is new about theirs.
    pub(super) fn drive_highway(&mut self, tick: u32) {
        let road = sim::Road::CutUp;
        let cars: Vec<sim::Body> = self.seats.iter().filter_map(|s| s.obstacle(road, tick)).collect();
        // Whoever only watches may look at any of them, so they get the news of all.
        let watchers: Vec<_> = self.seats.iter().filter(|s| s.watching && !s.gone && s.lost.is_none()).map(|s| s.outbox.clone()).collect();
        for seat in self.seats.iter_mut().filter(|s| s.playing && !s.gone) {
            let place = seat.body(road, tick).map_or(0.0, |b| b.s);
            let Some(around) = &mut seat.around else { continue };
            around.follow(place);
            let news = around.advance(tick, cars.clone());
            watchers.iter().for_each(|w| w.moves(&news));
            if seat.lost.is_none() {
                seat.outbox.moves(&news);
            }
        }
    }

    /// Somebody's car hit something, which everybody has to see who is anywhere near.
    pub(super) fn shove_on_highway(&mut self, id: u8, shove: &protocol::Shove, tick: u32) {
        let now = self.now;
        let Some(seat) = self.seats.iter_mut().find(|s| s.id == id && s.playing) else { return };
        let road = sim::Road::CutUp;
        // What the crash itself did still counts.
        let over = seat.run.over.is_some_and(|at| shove.tick > at + TICK_RATE / 2);
        let able = seat.result.is_none() && !over && seat.near(road, shove.loose.s, shove.tick) && seat.may_shove(shove, tick, now);
        let far = protocol::Shove { tick: 0, ..*shove };
        let Some(around) = &mut seat.around else { return };
        let (taken, news) = around.shove(if able { shove } else { &far });
        seat.outbox.moves(news.as_slice());
        if !taken {
            return;
        }
        seat.note_shove(shove, tick);
        self.seats.iter().filter(|s| s.watching && !s.gone && s.lost.is_none()).for_each(|s| s.outbox.moves(news.as_slice()));
        for seat in self.seats.iter_mut().filter(|s| s.id != id && s.playing && !s.gone) {
            let Some((true, Some(news))) = seat.around.as_mut().map(|a| a.shove(shove)) else { continue };
            if seat.lost.is_none() {
                seat.outbox.moves(&[news]);
            }
        }
    }

    /// A player says where they are, and how their run goes.
    pub(super) fn run(&mut self, id: u8, mut state: State, now: u32) -> Result<(), Refusal> {
        let road = sim::Road::CutUp;
        let Phase::Playing { deadline: Some(end), .. } = self.phase else { return Ok(()) };
        let Some(at) = self.seats.iter().position(|s| s.id == id && s.playing && s.result.is_none()) else { return Ok(()) };
        let others = self.seats.iter().filter(|s| s.id != id && s.playing && !s.gone && s.result.is_none()).count();
        let seat = &self.seats[at];
        let Body::Driving(mut car) = state.body else { return self.seats[at].strike() };
        if state.tick <= seat.last.tick || state.tick > end {
            return Ok(());
        }
        let top = seat.top_speed();
        let sane = state.tick <= now.saturating_add(EARLY_TICKS)
            && state.ride == seat.ride
            && on_course(road, car.x, car.s)
            && car.s >= -100_00
            && i64::from(car.speed).abs() <= top;
        if !sane {
            return self.seats[at].strike();
        }
        if state.tick >= GO_TICK && self.seats[at].last.tick < GO_TICK {
            // Whatever we heard of it, they rolled up to here.
            let seat = &mut self.seats[at];
            (seat.last.tick, seat.last.body) = (GO_TICK, Body::Driving(rolling(seat.slot, GO_TICK)));
        }
        let seat = &self.seats[at];
        car.flags &= BOOSTING | CRASHED | HORN | SIREN;
        if seat.driving != CarKind::Police {
            car.flags &= !SIREN;
        }
        (state.damage, state.deaths) = Default::default();
        let steps = i64::from(state.tick - seat.last.tick);
        let moved = i64::from(car.s) - seat.position();
        let mut changed = false;
        let mut lead = 0;
        let friends = self.seats.iter().filter(|s| s.id != id && s.playing && !s.gone && s.result.is_none());
        let near = friends
            .filter_map(|s| Some((s.id, ((s.body(road, state.tick)?.s * 100.0) as i64 - i64::from(car.s)).abs())))
            .filter(|f| f.1 < CLOSE)
            .min_by_key(|f| f.1);
        // Whoever comes to a friend from far away is among the same traffic, with all that has happened to it.
        let around = near.filter(|_| moved.abs() > ELSEWHERE).and_then(|n| self.seats.iter().find(|s| s.id == n.0)?.around.clone());

        if state.tick < GO_TICK {
            let due = rolling(seat.slot, state.tick);
            if (car.x - due.x).abs() > 10 || (car.s - due.s).abs() > 50 || state.run != protocol::Run::default() {
                return self.seats[at].strike();
            }
        } else if state.run.number == seat.run.number && seat.run.is_over() && near.is_some() {
            // Whoever is out may go along with anybody, to watch. Then there is no wreck any more.
            let seat = &mut self.seats[at];
            if moved.abs() > WATCHES {
                seat.run.over = Some(0);
            }
            seat.move_in(around);
        } else if state.run.number == seat.run.number {
            let along = gained(top, &seat.last, &state, road);
            lead = (seat.lead + moved.abs() - along * steps / i64::from(TICK_RATE)).max(0);
            if lead > 12_00 {
                return self.seats[at].strike();
            }
            let seat = &mut self.seats[at];
            // Whoever is only just past the start got there by rolling up.
            let from = (seat.position() as f32 / 100.0, seat.last.tick);
            let passed = seat.around.as_ref().map_or(Vec::new(), |a| a.passed(from, (car.s as f32 / 100.0, state.tick), f32::from(car.x) / 100.0));
            seat.run.earn(&car, moved as f32 / 100.0, steps as f32 * sim::DT, &passed, others, seat.driving.is_bike());
            seat.run.says(state.run.points, state.tick);
            if car.flags & CRASHED != 0 && seat.run.over.is_none() {
                seat.run.over = Some(state.tick);
                changed = true;
            }
        } else {
            // News of the ones in between can be lost. But an old one never comes back.
            if state.run.number.wrapping_sub(seat.run.number) > 100 || state.tick < seat.run.since + BREATH {
                return Ok(());
            }
            // The last one may have gone on for a while since we heard of it.
            if near.is_none() && moved.abs() > CLOSE + top * steps / i64::from(TICK_RATE) {
                return self.seats[at].strike();
            }
            let seat = &mut self.seats[at];
            seat.move_in(around);
            let old = seat.run;
            seat.run = Run { number: state.run.number, since: state.tick, best: old.best(), most: 600.0, ..Run::default() };
            seat.run.says(state.run.points, state.tick);
            changed = true;
        }

        let seat = &mut self.seats[at];
        seat.lead = lead;
        state.run.points = seat.run.points;
        state.body = Body::Driving(car);
        seat.leaves_trail(&state);
        seat.last = state;
        seat.delay.hear(state.tick, now);
        if car.flags & CRASHED != 0 {
            seat.idle = state.tick;
        }
        self.audience().filter(|s| s.id != id).for_each(|s| s.outbox.state(id, state));
        if changed {
            self.announce();
        }
        Ok(())
    }
}

/// Where the player in this place on the grid is before play begins.
fn rolling(slot: u8, tick: u32) -> Car {
    let (x, s) = cutup::rolls_up(slot.into(), tick);
    let mut car = sim::Car::new(CarKind::default());
    (car.x, car.s, car.speed) = (x, s, cutup::START_SPEED);
    Car::of(&car, 0.0, 0.0)
}
