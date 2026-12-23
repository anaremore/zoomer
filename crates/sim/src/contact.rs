//! The cars of other players as something solid.
//!
//! Every player's game drives its own car and only guesses where the others are, so two games
//! never see quite the same. Contact is made of two things that can live with that:
//!
//! - A hit: they meet faster than `HIT`. Both cars bounce at once, ours for real and the other
//!   one as a guess. The server is told and settles it: see `World::shoved_by`.
//! - Leaning: they press on each other. Whatever overlaps is pushed out gently and whatever
//!   still closes in is braked, each game doing its own car's share. Both of them see the same
//!   overlap, so nothing has to be sent, and nothing can add up.
//!
//! None of it breaks anything, and nobody is thrown out by it. Only whoever rides a bike falls off
//! when a car hits them for real, which is up to their own game like everything about their fall.

use crate::*;

/// Meeting faster than this is a hit, in m/s. Slower is leaning.
const HIT: f32 = 1.5;
/// Those who touched each other this many steps ago are still at it, and it takes this to be a
/// hit. Otherwise leaning on each other would be one little hit after the other.
const STILL: u32 = 7 * TICK_RATE / 10;
const HIT_AGAIN: f32 = 4.0;
/// The most that one hit changes the speed of the lighter car, in m/s: 36 km/h.
pub const HARDEST_SHOVE: f32 = 10.0;
/// And how fast it can set a car spinning, in rad/s.
const TWIST: f32 = 0.8;
/// Whether being knocked so hard by somebody throws the rider off. Only a car can do that.
fn topples(kind: CarKind, by: (f32, f32)) -> bool {
    kind.spec().cycle.is_some_and(|c| by.0.long_side(by.1) > c.clings + 0.5)
}
/// Steps before the same two cars can hit each other again. Until then they only lean.
pub const SHOVE_REST: u32 = TICK_RATE / 2;
/// Two games see the same hit less than this many steps apart. Has to stay at or below half of
/// `SHOVE_REST`, or the next hit could be taken for the last one.
pub const SAME_SHOVE: u32 = SHOVE_REST / 2;
/// How fast leaning cars lose the speed they press on each other with, per second, and the
/// hardest that can push, in m/s^2. Both cars together have to be weaker than that, or they
/// would steer right through each other.
const PRESS: f32 = 60.0;
const HARDEST_PRESS: f32 = 60.0;
/// How fast an overlap goes away, per second, and at most, in m/s.
const PART: f32 = 8.0;
const FASTEST_PART: f32 = 4.0;
/// Both are gentler the older the news: whoever answers a push that quickly to somebody who is
/// seen that late starts to tremble. These are divided by the seconds.
const PRESS_LATE: f32 = 4.0;
const PART_LATE: f32 = 0.8;
/// How quickly a car takes in a hit that only the other one noticed, per second.
const TAKE_IN: f32 = 20.0;
/// How fast wrong guesses about the other car fade, per second. As in the game's `Track`, so
/// that the two cancel out when the news arrives.
const FADE: f32 = 9.0;
/// Seconds after a push during which nothing kills the driver.
pub const SHELTER: f32 = 1.5;

/// Another player's car as we last saw it.
#[derive(Clone, Copy, Debug)]
pub struct Rival {
    pub id: u8,
    pub body: Body,
    /// What they drive, and how far it leans to the right if that is a bike.
    pub kind: CarKind,
    pub lean: f32,
    /// Seconds since we know that they were somewhere.
    pub late: f32,
    pub solid: bool,
}

/// Our own car hit somebody: what the server needs to know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knock {
    pub tick: u32,
    pub on: u8,
    /// What the other car got, to the right and down the road, in tonnes times m/s.
    pub push: (f32, f32),
}

#[derive(Clone, Copy, Debug)]
struct Other {
    seen: Rival,
    /// They have been clear of each other since they became solid. Nobody appears inside
    /// somebody else.
    met: bool,
    /// The last step at which they touched, and at which they hit each other, whoever noticed.
    touched: u32,
    last: Option<u32>,
    /// What we felt then, until the server's version of it comes.
    felt: Option<(u32, (f32, f32))>,
    /// Our guess of what the hit did to them, until they show it themselves: the change of
    /// speed, how much of it is still missing, how fast they were, and seconds left.
    change: (f32, f32),
    missing: f32,
    before: (f32, f32),
    left: f32,
    /// How far that has moved them.
    off: (f32, f32),
}

impl Other {
    fn new(seen: Rival) -> Self {
        Self {
            seen,
            met: false,
            touched: 0,
            last: None,
            felt: None,
            change: (0.0, 0.0),
            missing: 0.0,
            before: (0.0, 0.0),
            left: 0.0,
            off: (0.0, 0.0),
        }
    }

    /// Whether the news shows the hit by now.
    fn look(&mut self) {
        let (c, b) = (self.change, &self.seen.body);
        let size = c.0 * c.0 + c.1 * c.1;
        if self.missing > 0.0 && size > 0.0 {
            let shown = ((b.vx - self.before.0) * c.0 + (b.vs - self.before.1) * c.1) / size;
            self.missing = if shown > 0.6 { 0.0 } else { self.missing.min(1.0 - shown.max(0.0)) };
        }
    }

    fn body(&self, seconds: f32) -> Body {
        let b = &self.seen.body;
        Body {
            x: b.x + b.vx * seconds + self.off.0,
            s: b.s + b.vs * seconds + self.off.1,
            vx: b.vx + self.change.0 * self.missing,
            vs: b.vs + self.change.1 * self.missing,
            ..*b
        }
    }

    fn step(&mut self) {
        self.left -= DT;
        if self.left <= 0.0 {
            self.missing *= 1.0 - FADE * DT;
        }
        let (keep, go) = (1.0 - FADE * DT * (1.0 - self.missing), self.missing * DT);
        self.off = (self.off.0 * keep + self.change.0 * go, self.off.1 * keep + self.change.1 * go);
    }
}

/// All of them, and what they did to us.
#[derive(Clone, Debug, Default)]
pub struct Rivals {
    others: Vec<Other>,
    /// The step at which they were where we saw them.
    at: f64,
    /// Change of speed that our car still has to take in.
    owed: (f32, f32),
    shelter: f32,
    /// How hard a hit was that we only heard of, until somebody has been told.
    surprise: f32,
    /// Our own hits. Whoever passes them on empties this.
    pub knocks: Vec<Knock>,
}

impl World {
    /// Where the other players' cars are at step `at`, and which of them we can touch.
    pub fn see_rivals(&mut self, at: f64, rivals: &[Rival]) {
        let r = &mut self.rivals;
        r.at = at;
        r.others.retain(|o| rivals.iter().any(|new| new.id == o.seen.id));
        for new in rivals {
            match r.others.iter_mut().find(|o| o.seen.id == new.id) {
                Some(o) => {
                    o.seen = *new;
                    o.look();
                }
                None => r.others.push(Other::new(*new)),
            }
        }
    }

    /// The solid cars around us, as they are now.
    pub fn solid_rivals(&self) -> impl Iterator<Item = Body> + '_ {
        let seconds = self.rival_seconds();
        self.rivals.others.iter().filter(|o| o.met).map(move |o| o.body(seconds))
    }

    /// All cars around us that we heard of a moment ago, also those that nobody can touch just now.
    pub(crate) fn seen_rivals(&self) -> impl Iterator<Item = Body> + '_ {
        let seconds = self.rival_seconds();
        self.rivals.others.iter().filter(|o| o.seen.late < 1.0).map(move |o| o.body(seconds))
    }

    /// How far our own guess has moved this car from where the news puts it, for drawing. None
    /// if it can't be touched.
    pub fn rival_offset(&self, id: u8) -> Option<(f32, f32)> {
        self.rivals.others.iter().find(|o| o.seen.id == id && o.met).map(|o| o.off)
    }

    /// Whether our car was just pressed against another player's. How it speeds up and turns
    /// says little about the next moment then.
    pub fn is_leaning(&self) -> bool {
        let just = |o: &Other| o.met && o.touched > 0 && self.tick.saturating_sub(o.touched) < STILL / 2;
        self.rivals.others.iter().any(just)
    }

    fn rival_seconds(&self) -> f32 {
        ((self.tick as f64 - self.rivals.at) as f32 * DT).clamp(-0.25, 0.25)
    }

    /// Whether somebody just pushed our car, so that what it runs into now isn't all our fault.
    pub(crate) fn is_sheltered(&self) -> bool {
        self.rivals.shelter > 0.0
    }

    /// The server says that this player hit us at this step, and how. It only counts for what
    /// we haven't felt ourselves.
    pub fn shoved_by(&mut self, id: u8, tick: u32, push: (f32, f32)) {
        let mut rest = push;
        let mut noticed = false;
        if let Some(o) = self.rivals.others.iter_mut().find(|o| o.seen.id == id) {
            if let Some((_, felt)) = o.felt.filter(|f| f.0.abs_diff(tick) < SAME_SHOVE) {
                (rest, noticed) = ((push.0 - felt.0, push.1 - felt.1), true);
                o.felt = None;
            }
            o.last = Some(o.last.map_or(tick, |t| t.max(tick)));
        }
        // Nobody wants to be shoved by what was long ago.
        if !self.can_be_touched() || self.tick.saturating_sub(tick) > TICK_RATE {
            return;
        }
        let mass = self.car.body().mass;
        let change = (rest.0 / mass, rest.1 / mass);
        let size = change.0.long_side(change.1);
        if size < 0.3 {
            return;
        }
        let owed = &mut self.rivals.owed;
        *owed = (owed.0 + change.0, owed.1 + change.1);
        let much = (HARDEST_SHOVE / owed.0.long_side(owed.1).max(0.01)).min(1.0);
        *owed = (owed.0 * much, owed.1 * much);
        self.rivals.shelter = SHELTER;
        if !noticed {
            self.rivals.surprise = size;
        }
    }

    /// Nobody touches a wreck, somebody on foot, or whoever has just come back.
    fn can_be_touched(&self) -> bool {
        self.role == Role::Guided
            && self.phase == Phase::Playing
            && self.foot.is_none()
            && self.crashed <= 0.0
            && self.invulnerable <= 0.0
            // The putting course goes down below level, and that is no hole.
            && (self.putt.is_some() || !self.car.fall.caught())
    }

    /// Our own share of all contact with other players during one step.
    pub(crate) fn against_rivals(&mut self, events: &mut Vec<Event>) {
        let able = self.can_be_touched();
        let seconds = self.rival_seconds();
        let mut all = std::mem::take(&mut self.rivals);
        all.shelter = (all.shelter - DT).max(0.0);
        if !able {
            all.owed = (0.0, 0.0);
        }
        let surprise = std::mem::take(&mut all.surprise);
        if surprise > 0.0 && able {
            events.push(Event::Shoved(surprise));
        }
        let mut mine = self.car.body();
        let (kind, lean) = (self.car.kind, self.car.balance().lean);
        let mut knocked = (0.0, 0.0);
        let before = mine;
        let some = TAKE_IN * DT;
        if all.owed != (0.0, 0.0) {
            if topples(kind, all.owed) {
                knocked = std::mem::take(&mut all.owed);
            }
            (mine.vx, mine.vs) = (mine.vx + all.owed.0 * some, mine.vs + all.owed.1 * some);
            all.owed = (all.owed.0 * (1.0 - some), all.owed.1 * (1.0 - some));
            if all.owed.0.long_side(all.owed.1) < 0.02 {
                all.owed = (0.0, 0.0);
            }
        }
        for o in &mut all.others {
            o.step();
            if !(able && o.seen.solid) {
                o.met = false;
                continue;
            }
            let mut theirs = o.body(seconds);
            if self.putt.is_some() {
                theirs.y = self.ground_of(&theirs);
            }
            let solid = Solid::of(o.seen.kind, &theirs, o.seen.lean, true);
            let Some(contact) = Solid::of(kind, &mine, lean, true).meets(&solid) else {
                o.met = true;
                continue;
            };
            if !o.met {
                continue;
            }
            let n = contact.normal;
            let closing = (mine.vx - theirs.vx) * n.0 + (mine.vs - theirs.vs) * n.1;
            let still = self.tick - std::mem::replace(&mut o.touched, self.tick) < STILL;
            let rested = o.last.is_none_or(|t| self.tick >= t.saturating_add(SHOVE_REST));
            if closing > if still { HIT_AGAIN } else { HIT } && rested {
                let (mut a, mut b) = (mine, theirs);
                let push = a.collide(&mut b, contact);
                let much = (HARDEST_SHOVE * mine.mass.min(theirs.mass) / push.max(0.001)).min(1.0);
                let of = |a: &Body, b: &Body| ((a.vx - b.vx) * much, (a.vs - b.vs) * much);
                let (me, them) = (of(&a, &mine), of(&b, &theirs));
                (mine.vx, mine.vs) = (mine.vx + me.0, mine.vs + me.1);
                mine.spin += ((a.spin - mine.spin) * much).clamp(-TWIST, TWIST);
                o.last = Some(self.tick);
                o.felt = Some((self.tick, (me.0 * mine.mass, me.1 * mine.mass)));
                o.before = (o.seen.body.vx, o.seen.body.vs);
                // Whatever they haven't shown of the hit before counts as over.
                (o.change, o.missing) = (them, 1.0);
                o.left = (self.patience as f32 * DT).min(0.7);
                let push = (them.0 * theirs.mass, them.1 * theirs.mass);
                all.knocks.push(Knock { tick: self.tick, on: o.seen.id, push });
                all.shelter = SHELTER;
                events.push(Event::Shoved(me.0.long_side(me.1)));
                if topples(kind, me) {
                    knocked = me;
                }
                // Too much for one hit: rather through each other than on and on.
                let left = closing + (me.0 - them.0) * n.0 + (me.1 - them.1) * n.1;
                o.met = much >= 1.0 || left < 2.0 * HIT;
                continue;
            }
            let share = theirs.mass / (mine.mass + theirs.mass);
            let late = o.seen.late.max(0.001);
            let (press, part) = (PRESS.min(PRESS_LATE / late), PART.min(PART_LATE / late));
            let press = (press * closing.max(0.0)).min(HARDEST_PRESS) * share * DT;
            let part = (part * contact.depth).min(FASTEST_PART) * share * DT;
            (mine.vx, mine.vs) = (mine.vx - n.0 * press, mine.vs - n.1 * press);
            (mine.x, mine.s) = (mine.x - n.0 * part, mine.s - n.1 * part);
            all.shelter = SHELTER;
            let along = (mine.vx - theirs.vx) * n.1 - (mine.vs - theirs.vs) * n.0;
            events.push(Event::Rub(along.abs()));
        }
        self.rivals = all;
        if (mine.x, mine.s, mine.vx, mine.vs) == (before.x, before.s, before.vx, before.vs) {
            return;
        }
        // Nobody is pushed beyond what their car can do. The server wouldn't believe it either.
        let most = self.weather.on(self.car.kind.spec()).boost_top_speed.max(before.vx.long_side(before.vs));
        let pace = mine.vx.long_side(mine.vs);
        if pace > most {
            (mine.vx, mine.vs) = (mine.vx * most / pace, mine.vs * most / pace);
        }
        // `take` only keeps part of the spin, which is meant for harder hits.
        self.car.take(&mine);
        let hard = knocked.0.long_side(knocked.1);
        if hard > 0.0 && self.putt.is_none() {
            let (sin, cos) = mine.yaw.sine_cosine();
            let from = (-(knocked.0 * cos - knocked.1 * sin) / hard, -(knocked.0 * sin + knocked.1 * cos) / hard);
            // Along with the bike, which has the push already: whoever is hit from behind flies on.
            self.throw_off(Blow { lost: hard * 0.5, at: from, from: (-from.0, -from.1) }, events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two worlds that know everything about each other at once.
    fn pair(a: (f32, f32), b: (f32, f32), kinds: (CarKind, CarKind)) -> [World; 2] {
        [(a, kinds.0), (b, kinds.1)].map(|((x, speed), kind)| {
            let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_car(kind);
            w.guide(&[]);
            while w.phase != Phase::Playing {
                w.step(Input::default(), &mut Vec::new());
            }
            (w.invulnerable, w.car.x, w.car.speed) = (0.0, x, speed);
            w
        })
    }

    fn run(w: &mut [World; 2], inputs: [Input; 2], seconds: f32, mut each: impl FnMut(&[World; 2])) -> usize {
        let mut hits = 0;
        for _ in 0..(seconds / DT) as usize {
            let bodies = [0, 1].map(|i| w[i].car.body());
            let (kinds, leans) = ([0, 1].map(|i| w[i].car.kind), [0, 1].map(|i| w[i].car.balance().lean));
            for i in 0..2 {
                let tick = w[i].tick as f64;
                w[i].see_rivals(tick, &[Rival { id: 1 - i as u8, body: bodies[1 - i], kind: kinds[1 - i], lean: leans[1 - i], late: 0.0, solid: true }]);
                let mut events = Vec::new();
                w[i].step(inputs[i], &mut events);
                hits += events.iter().filter(|e| matches!(e, Event::Shoved(_))).count();
            }
            each(w);
        }
        hits
    }

    #[test]
    fn a_push_moves_a_car_by_its_weight_and_is_never_too_much() {
        let coast = Input::default();
        let gas = Input { throttle: 1.0, ..coast };
        let same = (CarKind::Coupe, CarKind::Coupe);
        // From behind, at 30 and at 200 km/h.
        for speed in [8.0, 55.0] {
            for kinds in [same, (CarKind::GolfCart, CarKind::Police)] {
                let mut w = pair((4.0, speed + 4.0), (4.0, speed), kinds);
                w[1].car.s = w[0].car.s + 8.0;
                let length = w[0].car.kind.spec().half_length + w[1].car.kind.spec().half_length;
                let mut deepest: f32 = 0.0;
                run(&mut w, [gas, coast], 4.0, |w| deepest = deepest.max(length - (w[1].car.s - w[0].car.s)));
                let [a, b] = w.map(|w| w.car.speed);
                assert!(deepest > 0.0 && deepest < 0.3 && (a - b).abs() < 1.5, "{speed} {kinds:?}: {a} {b} {deepest}");
            }
        }
        // Steering into the side of somebody nudges them wide.
        for speed in [8.0, 30.0, 55.0] {
            let mut w = pair((0.0, speed), (2.4, speed), same);
            w[1].car.s = w[0].car.s;
            let gas = Input { throttle: 0.5, ..coast };
            let hits = run(&mut w, [Input { steer: 0.25, ..gas }, gas], 2.0, |_| {});
            let wide = w[1].car.x - 2.4;
            assert!((2.0..9.0).contains(&wide) && hits <= 6, "{speed}: {wide} {hits}");
        }
        // Head on they lose no more than one hit may take, and end up behind each other.
        let mut w = pair((4.0, 60.0), (4.0, -60.0), same);
        w[1].car.s = w[0].car.s + 30.0;
        assert_eq!(run(&mut w, [coast, coast], 1.0, |_| {}), 2);
        let [a, b] = &w;
        assert!(a.car.s > b.car.s && a.car.speed > 45.0 && a.crashes == 0 && a.car.damage.is_whole(), "{}", a.car.speed);
    }

    #[test]
    fn whoever_felt_a_hit_does_not_get_it_twice() {
        let after = |feels: bool| {
            let mut w = pair((4.0, 30.0), (4.0, 20.0), (CarKind::Coupe, CarKind::Coupe));
            w[1].car.s = w[0].car.s + 4.5;
            let [a, b] = &mut w;
            let mut events = Vec::new();
            while a.rivals.knocks.is_empty() {
                let bodies = [a.car.body(), b.car.body()];
                a.see_rivals(a.tick.into(), &[Rival { id: 1, body: bodies[1], kind: CarKind::Coupe, lean: 0.0, late: 0.0, solid: true }]);
                b.see_rivals(b.tick.into(), &[Rival { id: 0, body: bodies[0], kind: CarKind::Coupe, lean: 0.0, late: 0.0, solid: feels }]);
                a.step(Input::default(), &mut events);
                b.step(Input::default(), &mut events);
            }
            let knock = a.rivals.knocks[0];
            for i in 0..90 {
                if i == 30 {
                    b.shoved_by(0, knock.tick, knock.push);
                }
                let far = Body { s: -100.0, ..a.car.body() };
                b.see_rivals(b.tick.into(), &[Rival { id: 0, body: far, kind: CarKind::Coupe, lean: 0.0, late: 0.0, solid: false }]);
                b.step(Input::default(), &mut events);
            }
            b.car.speed
        };
        let (felt, missed) = (after(true), after(false));
        assert!((felt - missed).abs() < 0.3 && felt > 24.0, "{felt} {missed}");
    }

    /// Whoever rides falls when they meet for real, whoever ran into whom, and the car goes on.
    /// Pressing on each other only moves them apart.
    #[test]
    fn a_bike_is_light_and_both_games_agree_who_fell_off_it() {
        let (car, bike) = (CarKind::Coupe, CarKind::Scooter);
        let gas = Input { throttle: 0.5, ..Input::default() };
        for (a, b, kinds, ahead, steer, falls) in [
            ((4.0, 50.0), (4.0, 30.0), (car, bike), 8.0, 0.0, [false, true]),
            ((4.0, 50.0), (4.9, 30.0), (car, bike), 8.0, 0.0, [false, true]),
            ((4.0, 33.0), (4.0, 30.0), (car, bike), 8.0, 0.0, [false, false]),
            ((4.0, 50.0), (4.8, 30.0), (bike, car), 8.0, 0.0, [true, false]),
            ((2.0, 30.0), (4.2, 30.0), (car, bike), 0.0, 0.3, [false, false]),
            ((2.0, 30.0), (4.4, 30.0), (bike, car), 0.0, 0.3, [false, false]),
            ((2.0, 30.0), (3.4, 30.0), (bike, bike), 0.0, 0.3, [false, false]),
        ] {
            let mut w = pair(a, b, kinds);
            w[1].car.s = w[0].car.s + ahead;
            let (mut deepest, mut fell, before) = (0.0_f32, [false; 2], w[1].car.x);
            run(&mut w, [Input { steer, ..gas }, gas], 1.5, |w| {
                fell = [0, 1].map(|i| fell[i] || w[i].foot.is_some());
                let [a, b] = w.each_ref().map(|w| Solid::of(w.car.kind, &w.car.body(), w.car.balance().lean, true));
                if fell == [false; 2] {
                    deepest = deepest.max(a.meets(&b).map_or(0.0, |c| c.depth));
                }
            });
            assert!(fell == falls && deepest < 0.15, "{kinds:?} {a:?} {b:?}: {fell:?} {deepest}");
            assert!(steer == 0.0 || w[1].car.x > before + 0.2, "{kinds:?} went through each other");
        }
    }
}
