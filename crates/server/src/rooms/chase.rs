//! Getaway: a round for everybody, in which they are the robber and all the others the police.
//!
//! The referee is `sim::chase::Case`. It gets to see where everybody is, as far as we believe them,
//! and nobody ever tells us that they were busted or got away.

use std::cmp::Reverse;

use protocol::{Heist, Pursuit};
use sim::chase::{Case, Someone};

use super::*;

/// Steps between two looks.
const LOOK: u32 = TICK_RATE / 20;
/// Steps without a word after which the robber counts as caught in a corner.
const SILENT: u32 = 3 * TICK_RATE;
/// How long everybody gets to see how a round ended.
const AFTERWARDS: u32 = 5 * TICK_RATE;
/// Rounds in a match, even if people come and go.
const MOST: u8 = 6;

/// The match so far.
#[derive(Default)]
pub(super) struct Robbery {
    pub heist: Heist,
    /// Those who have been the robber.
    been: Vec<u8>,
    case: Option<Case>,
    looked: u32,
    /// What everybody was told last.
    told: Pursuit,
    /// The step at which the round ended.
    ended: Option<u32>,
}

impl Party {
    /// Whether there have been as many rounds as there can be.
    pub(super) fn had_all_rounds(&self) -> bool {
        self.robbery.as_ref().is_some_and(|r| r.been.len() >= MOST.into())
    }

    /// Decides who is next, and gives everybody their place and car. False if everybody has been.
    pub(super) fn next_robber(&mut self) -> bool {
        let Some(robbery) = &mut self.robbery else { return true };
        let fresh = |s: &&Seat| s.playing && !s.gone && !robbery.been.contains(&s.id);
        // People first, as they may not stay until the end.
        let next = self.seats.iter().filter(fresh).min_by_key(|s| s.bot.is_some()).map(|s| s.id);
        let left = self.seats.iter().filter(fresh).count() as u8;
        let round = robbery.been.len() as u8;
        let Some(robber) = next else { return false };
        robbery.been.push(robber);
        robbery.heist = Heist { round, of: (round + left).min(MOST), robber };
        robbery.case = Some(Case::new((self.setup.seed as u32).wrapping_mul(31) ^ u32::from(round)));
        (robbery.looked, robbery.ended) = (0, None);
        robbery.told = Pursuit::of(&sim::chase::Chase::default());
        true
    }

    /// Everybody's place on the grid: the robber's comes first. On a road the last of four has further to go, so chance
    /// decides who that is at first, and then whoever came last starts in front and the winner at the back.
    pub(super) fn order(&self) -> Vec<u8> {
        let mut ids: Vec<u8> = self.seats.iter().filter(|s| s.playing).map(|s| s.id).collect();
        if let Some(robbery) = &self.robbery {
            ids.sort_by_key(|id| *id != robbery.heist.robber);
        } else if !self.setup.is_meet() && !self.setup.is_putt() {
            // Tests have to know who stands where.
            if !cfg!(test) {
                super::night::shuffle(&mut ids);
            }
            // Behind them whoever is new, so that nobody gets to the front by leaving and coming back.
            ids.sort_by_key(|id| Reverse(self.ranked.iter().position(|r| r == id).map_or(-1, |at| at as i32)));
        }
        ids
    }

    /// What they get to drive there.
    pub(super) fn car_for(&self, seat: &Seat) -> CarKind {
        match &self.robbery {
            Some(robbery) if robbery.heist.robber != seat.id => CarKind::Police,
            _ if let Some(car) = self.setup.hands_out() => car,
            _ if self.setup.is_downhill() => self.setup.silly.and_then(|s| s.car(seat.id)).or(seat.drawn).unwrap_or(seat.car),
            _ => self.setup.silly.and_then(|s| s.car(seat.id)).unwrap_or(seat.car),
        }
    }

    /// Lets the referee have a look, and tells everybody what is new.
    pub(super) fn referee(&mut self, tick: u32) {
        let road = sim::Road::from_index(self.setup.road);
        let Some(robbery) = &mut self.robbery else { return };
        if tick < robbery.looked + LOOK || tick < GO_TICK {
            return;
        }
        robbery.looked = tick;
        let Some(case) = &mut robbery.case else { return };
        let someone = |s: &Seat| {
            Some(Someone {
                slot: s.slot,
                body: s.body(road, tick)?,
                on_foot: !s.sits(),
                ride: s.ride.into(),
                crashed: matches!(s.last.body, Body::Driving(c) if c.flags & CRASHED != 0),
                silent: tick > s.last.tick.max(GO_TICK) + SILENT,
            })
        };
        let there = || self.seats.iter().filter(|s| s.playing && !s.gone);
        let robber = there().find(|s| s.id == robbery.heist.robber).and_then(someone);
        let police: Vec<Someone> = there().filter(|s| s.id != robbery.heist.robber && s.lost.is_none()).filter_map(someone).collect();
        case.look(tick, robber, &police);
        if case.chase.ending.is_some() && robbery.ended.is_none() {
            robbery.ended = Some(tick);
        }
        self.tell_chase();
    }

    fn tell_chase(&mut self) {
        let Some(robbery) = &mut self.robbery else { return };
        let Some(case) = &robbery.case else { return };
        let mut now = Pursuit::of(&case.chase);
        // The police get points for being near, which would show them where the robber hides. They hear of those later.
        if !now.in_sight && now.ending.is_none() {
            let robber = now.points[sim::chase::ROBBER];
            now.points = robbery.told.points;
            now.points[sim::chase::ROBBER] = robber;
        }
        if now != std::mem::replace(&mut robbery.told, now) {
            self.audience().for_each(|s| s.outbox.pursuit(now));
        }
    }

    /// For somebody who comes back.
    pub(super) fn chase_so_far(&self) -> Option<Pursuit> {
        self.robbery.as_ref().map(|r| r.told)
    }

    /// One of the police and the robber ran into each other, which `push` did.
    pub(super) fn knocked(&mut self, id: u8, bump: &Bump) {
        let Some(robbery) = &mut self.robbery else { return };
        let robber = robbery.heist.robber;
        let by = if bump.with == robber { id } else { bump.with };
        if id != robber && bump.with != robber {
            return;
        }
        let find = |id: u8| self.seats.iter().find(|s| s.id == id);
        let (Some(me), Some(them), Some(case)) = (find(robber), find(by), &mut robbery.case) else { return };
        let push = bump.push();
        // It is as hard on both, whoever tells us.
        let hard = (push.0 * push.0 + push.1 * push.1).sqrt() / me.driving.spec().mass;
        case.knocked(bump.tick, them.slot, hard);
    }

    /// Somebody of the police wants spikes on the road. False if there are none for them.
    pub(super) fn wants_spikes(&mut self, id: u8, tick: u32) -> bool {
        let sits = self.seats.iter().any(|s| s.id == id && s.playing && s.sits());
        let Some(robbery) = &mut self.robbery else { return false };
        let done = sits && robbery.heist.robber != id && robbery.case.as_mut().is_some_and(|c| c.spike(tick));
        self.tell_chase();
        done
    }

    /// Goes on to the next round, or ends the match. Returns whether anything changed.
    pub(super) fn keep_chasing(&mut self, tick: u32, now: u64) -> bool {
        let alone = self.seats.iter().filter(|s| s.playing && !s.gone).count() < 2;
        let Some(robbery) = &mut self.robbery else { return false };
        if !alone && robbery.ended.is_none_or(|at| tick < at + AFTERWARDS) {
            return false;
        }
        let points = robbery.case.as_ref().map_or([0; sim::PLAYERS], Case::points);
        robbery.case = None;
        for seat in self.seats.iter_mut().filter(|s| s.playing) {
            seat.loot += points[usize::from(seat.slot) % sim::PLAYERS];
        }
        if !alone {
            // Whoever left has left, and whoever came is in.
            self.seats.retain(|s| !s.gone);
            self.setup.seed = 1 + (self.setup.seed.wrapping_mul(31) + 7) % 9999;
            if self.set_off(now) {
                return true;
            }
        }
        for seat in self.seats.iter_mut().filter(|s| s.playing) {
            seat.give_up(tick);
        }
        self.end_if_done();
        true
    }

    /// How it stands now, and the step.
    #[cfg(test)]
    pub(super) fn watch(&self) -> Option<(sim::chase::Chase, u32)> {
        let robbery = self.robbery.as_ref()?;
        Some((robbery.case.as_ref()?.chase, robbery.looked))
    }

    /// Who is the robber, if anybody is, and how it ended for them.
    #[cfg(test)]
    pub(super) fn verdict(&self) -> Option<(Heist, sim::chase::Ending, sim::chase::Chase)> {
        let robbery = self.robbery.as_ref()?;
        let chase = robbery.case.as_ref()?.chase;
        Some((robbery.heist, chase.ending?, chase))
    }
}
