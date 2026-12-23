//! Which cars of players can touch each other right now, and what becomes of their hits.
//!
//! Every game guesses where the others are, and the later their news comes the worse the
//! guess. So two cars are only solid for each other while the news of both of them is quick
//! and steady. That changes only while they are well apart: nobody finds themselves inside
//! another car. Others' balls on the putting course ask for the same quick news of both players.

use protocol::Bump;
use sim::{Body, GO_TICK, HARDEST_SHOVE, SAME_SHOVE, SHOVE_REST, TICK_RATE};

/// A player's news counts as quick once it takes no longer than this, in ms, for this many
/// steps, and until it takes longer than that. It is the time from their car to the server,
/// about half of their ping, with twice what it usually varies by on top. To the other player
/// it takes about as long again, so at the worst a car is guessed a quarter of a second ahead:
/// that is 30 cm off if somebody brakes hard.
const QUICK: f32 = 90.0;
const SLOW: f32 = 130.0;
const STEADY: u32 = 3 * TICK_RATE;
/// Nothing heard for this long is slow at once.
const SILENT: u32 = 2 * TICK_RATE / 5;
/// How long nobody can touch somebody who has crashed, got in, or come back from the dead. The
/// same goes for everybody after the start. A little more than `sim::World::invulnerable`.
const PROTECTED: u32 = 13 * TICK_RATE / 4;
const AFTER_START: u32 = GO_TICK + 17 * TICK_RATE / 4;
/// Steps between two looks at who is near whom.
const LOOK_EVERY: u32 = TICK_RATE / 10;
/// Room between two cars that are well apart, along the road and across, in meters, and seconds
/// that they must not need to meet.
const APART: (f32, f32) = (4.0, 1.2);
const AHEAD: f32 = 0.6;
/// Cars this close may be pushing each other, in meters.
const BESIDE: f32 = 1.0;
/// Hits older than this are left out.
const LATE: u32 = TICK_RATE;

/// How long news takes to get here from one player.
#[derive(Clone, Copy, Debug, Default)]
pub struct Delay {
    mean: f32,
    spread: f32,
    /// The step since which it is quick.
    since: Option<u32>,
    quick: bool,
}

impl Delay {
    /// News about step `about` came at step `now`.
    pub fn hear(&mut self, about: u32, now: u32) {
        let late = now.saturating_sub(about) as f32 * 1000.0 / TICK_RATE as f32;
        self.mean += (late - self.mean) / 16.0;
        self.spread += ((late - self.mean).abs() - self.spread) / 16.0;
        self.judge(now, self.mean + 2.0 * self.spread);
    }

    fn judge(&mut self, now: u32, ms: f32) {
        if ms > QUICK {
            self.since = None;
        } else {
            let since = *self.since.get_or_insert(now);
            self.quick |= now.saturating_sub(since) >= STEADY;
        }
        self.quick &= ms <= SLOW;
    }

    /// The last we heard is about step `last`.
    fn is_quick(&mut self, last: u32, now: u32) -> bool {
        if now.saturating_sub(last) > SILENT {
            self.judge(now, f32::MAX);
        }
        self.quick
    }
}

/// One player, as far as contact goes.
pub struct Party<'a> {
    pub id: u8,
    pub slot: u8,
    /// Where they are now, if they sit in a car that anybody could touch.
    pub body: Option<Body>,
    /// The step of the last news, and since when they have been driving normally.
    pub last: u32,
    pub whole: u32,
    pub delay: &'a mut Delay,
}

/// What one player has to know about the others: a bit for each place on the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Told {
    pub id: u8,
    /// Whose cars are solid.
    pub solid: u8,
    /// Whose news is quick, as is their own.
    pub quick: u8,
    /// They are right beside a solid car.
    pub beside: bool,
}

#[derive(Clone, Copy, Debug)]
struct Pair {
    ids: (u8, u8),
    solid: bool,
    /// The last step at which the news of both was quick.
    quick: Option<u32>,
    /// The last step at which they were.
    until: u32,
    /// The last hit: its step, who told us first, and whether the other one did as well.
    hit: Option<(u32, u8, bool)>,
}

impl Pair {
    fn is_of(&self, a: u8, b: u8) -> bool {
        self.ids == (a, b) || self.ids == (b, a)
    }
}

/// What to do about a hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ruling {
    /// The other player has to hear of it.
    Counts,
    /// They told us about the same one, or it is too late, or can't quite be.
    Nothing,
    /// No car could do that.
    Impossible,
}

#[derive(Default)]
pub struct Contact {
    pairs: Vec<Pair>,
    looked: u32,
}

/// Free space between two cars across and along the road, below zero if there is none.
fn gap(a: &Body, b: &Body) -> (f32, f32) {
    let half = |c: &Body| {
        let (sin, cos) = (c.yaw.sin().abs(), c.yaw.cos().abs());
        (cos * c.half_width + sin * c.half_length, sin * c.half_width + cos * c.half_length)
    };
    let (p, q) = (half(a), half(b));
    ((a.x - b.x).abs() - p.0 - q.0, (a.s - b.s).abs() - p.1 - q.1)
}

fn are_apart(a: &Body, b: &Body) -> bool {
    let gap = gap(a, b);
    let closing = |to: f32, speed: f32| (-to.signum() * speed).max(0.0) * AHEAD;
    gap.0 > APART.1 + closing(b.x - a.x, b.vx - a.vx) || gap.1 > APART.0 + closing(b.s - a.s, b.vs - a.vs)
}

impl Contact {
    /// Looks at everybody again, if it is time. Without `cars`, no car is ever solid.
    pub fn look(&mut self, tick: u32, cars: bool, all: &mut [Party]) -> Option<Vec<Told>> {
        if tick < self.looked + LOOK_EVERY && tick >= self.looked {
            return None;
        }
        self.looked = tick;
        let quick: Vec<bool> = all.iter_mut().map(|p| p.delay.is_quick(p.last, tick)).collect();
        let mut told: Vec<_> = all.iter().map(|p| Told { id: p.id, ..Told::default() }).collect();
        for i in 0..all.len() {
            for j in 0..i {
                let (a, b) = (&all[i], &all[j]);
                let at = self.pairs.iter().position(|p| p.is_of(a.id, b.id)).unwrap_or_else(|| {
                    self.pairs.push(Pair { ids: (a.id, b.id), solid: false, quick: None, until: 0, hit: None });
                    self.pairs.len() - 1
                });
                let pair = &mut self.pairs[at];
                if quick[i] && quick[j] {
                    pair.quick = Some(tick);
                    told[i].quick |= 1 << b.slot;
                    told[j].quick |= 1 << a.slot;
                }
                let whole = |p: &Party| p.body.filter(|_| cars && tick >= AFTER_START && tick >= p.whole.saturating_add(PROTECTED));
                let (Some(mine), Some(theirs)) = (whole(a), whole(b)) else {
                    pair.solid = false;
                    continue;
                };
                if are_apart(&mine, &theirs) {
                    pair.solid = quick[i] && quick[j];
                }
                if pair.solid {
                    pair.until = tick;
                    told[i].solid |= 1 << b.slot;
                    told[j].solid |= 1 << a.slot;
                    let gap = gap(&mine, &theirs);
                    let beside = gap.0.max(gap.1) < BESIDE;
                    told[i].beside |= beside;
                    told[j].beside |= beside;
                }
            }
        }
        Some(told)
    }

    /// Whether the news of these two was quick a moment ago.
    pub fn were_quick(&self, a: u8, b: u8, now: u32) -> bool {
        self.pairs.iter().any(|p| p.is_of(a, b) && p.quick.is_some_and(|at| at + LATE >= now))
    }

    /// `from` says that they hit somebody. Both cars are as they were just before that, as far
    /// as we know, at the step of the hit. Whoever tells us first decides how it was.
    pub fn hit(&mut self, from: u8, bump: &Bump, now: u32, me: &Body, them: &Body) -> Ruling {
        let push = (bump.push.0 as f32 / 100.0, bump.push.1 as f32 / 100.0);
        let size = push.0.hypot(push.1);
        if size > HARDEST_SHOVE * me.mass.min(them.mass) * 1.05 + 0.05 {
            return Ruling::Impossible;
        }
        let Some(pair) = self.pairs.iter_mut().find(|p| p.is_of(from, bump.with)) else { return Ruling::Nothing };
        let on_time = bump.tick <= now + TICK_RATE / 4 && bump.tick + LATE >= now;
        if !on_time || !(pair.solid || pair.until + LATE >= now) {
            return Ruling::Nothing;
        }
        if let Some((tick, first, answered)) = &mut pair.hit {
            if *first != from && !*answered && tick.abs_diff(bump.tick) < SAME_SHOVE {
                *answered = true;
                return Ruling::Nothing;
            }
            if bump.tick < tick.saturating_add(SHOVE_REST) {
                return Ruling::Nothing;
            }
        }
        // It takes that much speed towards them to push them like that.
        let way = (push.0 / size.max(0.01), push.1 / size.max(0.01));
        let closing = (me.vx - them.vx) * way.0 + (me.vs - them.vs) * way.1;
        let changed = size / me.mass + size / them.mass;
        let (gap, pace) = (gap(me, them), (me.vx - them.vx).hypot(me.vs - them.vs));
        if changed > 1.3 * closing.max(0.0) + 5.0 || gap.0.max(gap.1) > 2.0 + 0.1 * pace {
            return Ruling::Nothing;
        }
        pair.hit = Some((bump.tick, from, false));
        Ruling::Counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(x: f32, s: f32, vs: f32) -> Body {
        Body { x, y: 0.0, s, yaw: 0.0, vx: 0.0, vs, spin: 0.0, half_width: 0.95, half_length: 2.2, mass: 2.0 }
    }

    /// Two players at a distance, and `ms` of delay for the second, looked at for some seconds.
    fn drive(contact: &mut Contact, delays: &mut [Delay; 2], tick: &mut u32, away: f32, ms: u32, seconds: u32) -> bool {
        let mut solid = 0;
        for _ in 0..seconds * 60 {
            *tick += 4;
            delays[0].hear(*tick - 10, *tick);
            delays[1].hear(*tick - ms * TICK_RATE / 1000, *tick);
            let [a, b] = &mut *delays;
            let party = |id: u8, s: f32, delay| Party { id, slot: id, body: Some(car(0.0, s, 30.0)), last: *tick - 10, whole: 0, delay };
            if let Some(told) = contact.look(*tick, true, &mut [party(0, 0.0, a), party(1, away, b)]) {
                assert_eq!(told[0].solid != 0, told[1].solid != 0);
                solid = told[0].solid;
            }
        }
        solid == 0b10
    }

    #[test]
    fn cars_are_only_solid_with_quick_news_and_change_when_they_are_apart() {
        let (mut c, mut d, mut tick) = (Contact::default(), [Delay::default(); 2], AFTER_START);
        assert!(!drive(&mut c, &mut d, &mut tick, 3.0, 50, 6), "never while inside each other");
        assert!(drive(&mut c, &mut d, &mut tick, 30.0, 50, 1));
        assert!(drive(&mut c, &mut d, &mut tick, 5.0, 300, 3), "not in the middle of leaning");
        assert!(!drive(&mut c, &mut d, &mut tick, 30.0, 300, 1));
        // Good is better than not bad, and for a while.
        assert!(!drive(&mut c, &mut d, &mut tick, 30.0, 110, 6));
        assert!(!drive(&mut c, &mut d, &mut tick, 30.0, 50, 2));
        assert!(drive(&mut c, &mut d, &mut tick, 30.0, 50, 3) && drive(&mut c, &mut d, &mut tick, 30.0, 100, 6));
    }

    #[test]
    fn a_hit_counts_once_and_only_if_it_can_be() {
        let (mut c, mut d, mut tick) = (Contact::default(), [Delay::default(); 2], AFTER_START);
        let (behind, front) = (car(0.0, 0.0, 40.0), car(0.0, 4.3, 30.0));
        let bump = |tick: u32, with: u8, speed: i16| Bump { tick, with, push: (0, speed * 200) };
        assert_eq!(c.hit(0, &bump(tick, 1, 5), tick, &behind, &front), Ruling::Nothing, "nobody is solid yet");
        assert!(drive(&mut c, &mut d, &mut tick, 30.0, 50, 6));
        let mut hit = |from: u8, at: u32, speed: i16, me: &Body, them: &Body| c.hit(from, &bump(at, 1 - from, speed), tick, me, them);
        assert_eq!(hit(0, tick, 30, &behind, &front), Ruling::Impossible);
        assert_eq!(hit(0, tick, 9, &front, &behind), Ruling::Nothing, "away from each other");
        assert_eq!(hit(0, tick, 5, &behind, &car(0.0, 60.0, 30.0)), Ruling::Nothing, "too far away");
        assert_eq!(hit(0, tick - 2 * TICK_RATE, 5, &behind, &front), Ruling::Nothing, "long ago");
        assert_eq!(hit(0, tick, 5, &behind, &front), Ruling::Counts);
        // The other one's word for the same hit, and too many of them.
        assert_eq!(hit(1, tick + 8, -5, &front, &behind), Ruling::Nothing);
        assert_eq!(hit(1, tick + 20, -5, &front, &behind), Ruling::Nothing);
        assert_eq!(hit(0, tick + 30, 5, &behind, &front), Ruling::Nothing);
    }
}
