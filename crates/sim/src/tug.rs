//! Tug of War: a golf ball as high as a bus lies in the middle of the road, and two teams push it, each its own way.
//!
//! Online the server alone owns the ball. But it only guesses where a late car is, and a push is made of
//! centimeters. So every game measures what its own car does to the ball, feels it at once, and reports the
//! sum. The server adds the sums up, and says where that got the ball. What nobody has heard of yet is guessed
//! from what the engines want: passing on the push itself would make all cars bounce off the ball in turn.

use crate::*;

pub const RADIUS: f32 = 2.8;
/// Tonnes.
const MASS: f32 = 8.0;
/// Where it lies at first.
pub const MIDDLE: f32 = 1500.0;
/// How far from it everybody starts.
const APART: f32 = 60.0;
/// What rolling costs it: kN, and kN for every m/s.
const ROLLING: (f32, f32) = (2.0, 1.8);
/// The road is a little hollow for it: from so far off the middle it is pulled back, at the wall by so much (m/s²).
/// Otherwise equal teams would end up along the wall.
const HOLLOW: (f32, f32) = (4.0, 1.5);
const EDGE: f32 = HALF_ROAD - RADIUS;
/// How stiff a push is (per second), and how much of the bounce is gone.
const STIFF: f32 = 20.0;
const DAMPED: f32 = 0.8;
/// No deeper than this counts, for whoever wakes up inside it.
const DEEPEST: f32 = 1.2;
/// The most that the ball notices of a push, in kN, so that ramming is a nudge.
const HARDEST: f32 = 150.0;
/// Tires that would spin from a standstill dig in against it: so much more push, and with boost, up to what the engine
/// has. Otherwise all cars would push alike, and none of them much.
const DIGS_IN: (f32, f32) = (2.4, 3.0);
/// How much of an off-center push turns the car.
const TURNS: f32 = 0.3;
/// Share of what an engine wants that is counted before there is word of what it did. With all of it the ball swings.
const SHARE: f32 = 0.5;
/// Nothing of that on slow lines: less from the first of these on, one way in seconds, and none from the second on.
const SLOW: (f32, f32) = (0.09, 0.13);
/// Steps for which it is counted. Whoever says nothing for longer has stopped pushing.
const COUNTS_ON: u32 = TICK_RATE / 4;
/// Steps after the last touch in which the engine still wants something of the ball.
const HOLDS: u32 = TICK_RATE * 3 / 20;
/// Steps of our own pushes that we remember.
const KEPT: usize = 480;
/// How fast corrections fade on the screen, per second, and from how far on it jumps.
const FADE: f32 = 8.0;
const FAR: f32 = 8.0;
/// What the server believes: this much more than the engine can do, and one ram (t·m/s) every so many steps, if
/// the car comes at it this fast (m/s).
const MARGIN: f32 = 1.2;
const RAM: (f32, u32, f32) = (15.0, TICK_RATE / 2, 2.0);
/// And from this far away, in meters: a little, and at most, after a pause at high speed.
const NEAR: (f32, f32) = (1.5, 12.0);

type Pair = (f32, f32);

fn plus(a: Pair, b: Pair, much: f32) -> Pair {
    (a.0 + b.0 * much, a.1 + b.1 * much)
}

fn dot(a: Pair, b: Pair) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

/// Everybody's place on the grid. Those with even numbers push down the road.
pub fn grid(slot: usize) -> Pair {
    let x = if slot / 2 % 2 == 0 { 1.85 } else { -1.85 };
    (x * way(slot), MIDDLE - APART * way(slot))
}

/// Which way a place on the grid pushes.
pub fn way(slot: usize) -> f32 {
    if slot % 2 == 0 { 1.0 } else { -1.0 }
}

/// What a car weighs here, in tonnes. With their real weights trucks would decide every match.
pub fn weight(kind: CarKind) -> f32 {
    1.4 * (kind.spec().mass / 1.4).cube_root()
}

/// The most its engine gives, in kN.
fn strength(kind: CarKind) -> f32 {
    weight(kind) * kind.spec().push * 1.45
}

/// The ball. It only rolls: it is never above the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Giant {
    pub x: f32,
    pub s: f32,
    pub vx: f32,
    pub vs: f32,
}

impl Default for Giant {
    fn default() -> Self {
        Self { x: 0.0, s: MIDDLE, vx: 0.0, vs: 0.0 }
    }
}

impl Giant {
    /// One step, in which it is given a push in t·m/s.
    fn step(&mut self, road: Road, push: Pair) {
        (self.vx, self.vs) = plus((self.vx, self.vs), push, 1.0 / MASS);
        let speed = self.vx.long_side(self.vs);
        let left = 1.0 - ((ROLLING.0 + ROLLING.1 * speed) / MASS * DT / speed.max(0.0001)).min(1.0);
        (self.vx, self.vs) = (self.vx * left, self.vs * left);
        let up = (self.x.abs() - HOLLOW.0).max(0.0) / (EDGE - HOLLOW.0);
        self.vx -= HOLLOW.1 * up * self.x.sign() * DT;
        // As for any ball: a bending road turns away underneath it.
        let bend = road.curvature(self.s);
        let along = self.vs / (1.0 - bend * self.x);
        let (x, s) = (self.vx, self.vs);
        self.vx -= bend * s * along * DT;
        self.vs += bend * x * along * DT;
        self.x += self.vx * DT;
        self.s += along * DT;
        self.mind_walls();
    }

    fn mind_walls(&mut self) {
        if self.x.abs() > EDGE {
            self.x = EDGE.signed_like(self.x);
            if self.vx * self.x > 0.0 {
                self.vx *= -0.45;
            }
        }
    }

    /// A push that it got some time ago: it is on its way already.
    fn catch_up(&mut self, push: Pair, late: f32) {
        (self.vx, self.vs) = plus((self.vx, self.vs), push, 1.0 / MASS);
        (self.x, self.s) = plus((self.x, self.s), push, late.clamp(0.0, 0.15) / 2.0 / MASS);
        self.mind_walls();
    }
}

/// Where a car touches the ball.
struct Touch {
    /// From the car to the ball.
    n: Pair,
    /// On the car, to the right and ahead of its middle.
    at: Pair,
    /// How far it is from the ball's side, below 0 if it doesn't touch.
    depth: f32,
}

impl Touch {
    fn of(car: &Body, height: f32, ball: &Giant) -> Self {
        let (sin, cos) = car.yaw.sine_cosine();
        let (dx, ds) = (ball.x - car.x, ball.s - car.s);
        let right = (dx * cos - ds * sin).clamp(-car.half_width, car.half_width);
        let ahead = (dx * sin + ds * cos).clamp(-car.half_length, car.half_length);
        let to = (dx - right * cos - ahead * sin, ds + right * sin - ahead * cos);
        let far = to.0.long_side(to.1);
        let n = if far > 0.05 { (to.0 / far, to.1 / far) } else { (0.0, ds.sign()) };
        // It is round, so whoever is low gets further under it.
        let under = RADIUS - (0.65 * height).min(RADIUS);
        Self { n, at: (right, ahead), depth: (RADIUS.squared() - under.squared()).sqrt() - far }
    }
}

/// What a player has to say about their own car and the ball, at one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Effort {
    pub tick: u32,
    /// Everything it was given since the kick-off, in t·m/s. As a sum, so nothing gets lost with a message.
    pub sum: Pair,
    /// What the engine wants to give it right now, in kN.
    pub lean: Pair,
    pub kickoff: u8,
}

/// What everybody knows about the pushes of one player.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// Of the sum they told, and will tell, this much is in the ball already.
    pub applied: Pair,
    /// What goes on being added in the meantime, in kN.
    pub lean: Pair,
}

/// How the server says it stands at one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stand {
    pub tick: u32,
    pub ball: Giant,
    pub hands: [Hand; PLAYERS],
    pub kickoff: u8,
}

/// What only the server knows about a player.
#[derive(Clone, Copy, Debug, Default)]
struct Books {
    /// Their last word.
    last: Effort,
    /// How long it takes to get here on average, in seconds.
    late: f32,
    /// How much of a ram they may still have made.
    ram: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Tug {
    pub ball: Giant,
    pub kickoff: u8,
    pub hands: [Hand; PLAYERS],
    books: [Books; PLAYERS],
    /// The step of the server's last word.
    heard: Option<u32>,
    /// What our own car has given it, now and at some steps before.
    sum: Pair,
    given: Vec<(u32, Pair)>,
    /// How our car sped up by itself in this step (m/s²), and what that is for the ball over a moment (kN).
    engine: Pair,
    lean: Pair,
    /// The last step of a touch.
    touched: Option<u32>,
    /// What is left to fade of corrections.
    nudge: Pair,
}

impl Tug {
    /// The ball on the screen. It is also the one that our car touches: a correction must not be a kick.
    pub fn shown(&self) -> Giant {
        Giant { x: self.ball.x + self.nudge.0, s: self.ball.s + self.nudge.1, ..self.ball }
    }

    /// The step of the server's last word on it.
    pub fn heard(&self) -> Option<u32> {
        self.heard
    }

    /// What we had given it by then. If that is forgotten, the server knows about it.
    fn given_by(&self, tick: u32) -> Option<Pair> {
        self.given.get(tick as usize % KEPT).filter(|g| g.0 == tick).map(|g| g.1)
    }

    /// How our own car's engine and tires changed its speed.
    pub(crate) fn feel(&mut self, before: &Body, after: &Body) {
        self.engine = ((after.vx - before.vx) / DT, (after.vs - before.vs) / DT);
    }

    /// Whether our car was at it just now.
    pub fn is_pushed(&self, tick: u32, within: u32) -> bool {
        self.touched.is_some_and(|t| tick.saturating_sub(t) < within)
    }

    /// What the others are guessed to give it in a step, so many steps after the last word.
    fn others(&self, me: Option<usize>, since: u32) -> Pair {
        let all = self.hands.iter().enumerate().filter(|(i, _)| Some(*i) != me && since <= COUNTS_ON);
        all.fold((0.0, 0.0), |sum, (_, hand)| plus(sum, hand.lean, DT))
    }
}

impl World {
    /// Makes this a round of it, before play starts. The places on the grid come after it.
    pub fn with_tug(mut self) -> Self {
        self.tug = Some(Tug::default());
        // Nobody may drive through the ball at the start.
        self.invulnerable = 0.0;
        self
    }

    /// Our own car against the ball, and then the ball rolls.
    pub(crate) fn push_giant(&mut self) {
        let Some(mut tug) = self.tug.take() else { return };
        let engine = std::mem::take(&mut tug.engine);
        let (mut push, mut wish) = ((0.0, 0.0), (0.0, 0.0));
        if self.can_be_touched() {
            let (kind, mut mine) = (self.car.kind, self.car.body());
            let (spec, weight) = (kind.spec(), weight(kind));
            let touch = Touch::of(&mine, spec.height, &tug.shown());
            let n = touch.n;
            let (digs, has) = if self.car.boosting { (DIGS_IN.1, spec.push * 1.45) } else { (DIGS_IN.0, spec.push) };
            let pull = dot(engine, n).max(0.0);
            let want = (pull * digs).min(has).max(pull);
            if touch.depth > 0.0 {
                tug.touched = Some(self.tick);
                let closing = dot((mine.vx - tug.ball.vx, mine.vs - tug.ball.vs), n);
                let both = weight * MASS / (weight + MASS);
                let force = (both * (STIFF.squared() * touch.depth.min(DEEPEST) + 2.0 * DAMPED * STIFF * closing)).max(0.0);
                push = (n.0 * force.min(HARDEST) * DT, n.1 * force.min(HARDEST) * DT);
                let before = mine.vx.long_side(mine.vs);
                // What it has by now, and what is still to come.
                let more = want - pull;
                (mine.vx, mine.vs) = plus((mine.vx, mine.vs), n, (more - force / weight) * DT);
                let (sin, cos) = mine.yaw.sine_cosine();
                let side = n.0 * cos - n.1 * sin;
                let along = n.0 * sin + n.1 * cos;
                let turn = (touch.at.0 * along - touch.at.1 * side) * force / weight * 3.0;
                mine.spin += turn / (mine.half_width.squared() + mine.half_length.squared()) * TURNS * DT;
                // Nobody is thrown faster than their car can go. The server wouldn't believe it.
                let most = self.weather.on(spec).boost_top_speed.max(before);
                let pace = mine.vx.long_side(mine.vs);
                if pace > most {
                    (mine.vx, mine.vs) = (mine.vx * most / pace, mine.vs * most / pace);
                }
                self.car.take(&mine);
            }
            if tug.is_pushed(self.tick, HOLDS) {
                let want = (want * weight).min(strength(kind));
                wish = (n.0 * want, n.1 * want);
            }
        }
        // Over about a twentieth of a second, and gone at once with the touch.
        let gone = wish == (0.0, 0.0) && !tug.is_pushed(self.tick, HOLDS);
        tug.lean = if gone { wish } else { plus(tug.lean, plus(wish, tug.lean, -1.0), DT * 20.0) };
        tug.sum = plus(tug.sum, push, 1.0);
        if tug.given.is_empty() {
            tug.given.resize(KEPT, (u32::MAX, (0.0, 0.0)));
        }
        tug.given[self.tick as usize % KEPT] = (self.tick, tug.sum);
        let others = tug.heard.map_or((0.0, 0.0), |at| tug.others(Some(self.me.into()), self.tick.saturating_sub(at)));
        tug.ball.step(self.road, plus(push, others, 1.0));
        let keep = 1.0 - FADE * DT;
        tug.nudge = (tug.nudge.0 * keep, tug.nudge.1 * keep);
        self.tug = Some(tug);
    }

    /// What to tell the server about it.
    pub fn effort(&self) -> Option<Effort> {
        let tug = self.tug.as_ref().filter(|_| self.phase == Phase::Playing)?;
        Some(Effort { tick: self.tick, sum: tug.sum, lean: tug.lean, kickoff: tug.kickoff })
    }

    /// Takes in what the server says about a step that is over.
    pub fn hear_of_tug(&mut self, now: &Stand) {
        let (me, tick, road) = (usize::from(self.me) % PLAYERS, self.tick, self.road);
        let Some(tug) = self.tug.as_mut().filter(|t| t.heard.is_none_or(|at| now.tick > at)) else { return };
        let applied = now.hands[me].applied;
        if tug.kickoff != now.kickoff {
            // Another ball, to which nobody has done anything.
            *tug = Tug { ball: now.ball, kickoff: now.kickoff, engine: tug.engine, ..Tug::default() };
        } else if tug.heard.is_none() && tug.sum == (0.0, 0.0) {
            // Back in the middle of a match: what we did before counts.
            tug.sum = applied;
            tug.given.clear();
        }
        (tug.heard, tug.hands) = (Some(now.tick), now.hands);
        let before = tug.shown();
        let mut ball = now.ball;
        let mut was = tug.given_by(now.tick).unwrap_or(applied);
        let late = tick.saturating_sub(now.tick);
        // What we gave it and nobody there had heard of.
        ball.catch_up(plus(was, applied, -1.0), late as f32 * DT);
        for at in now.tick + 1..=now.tick + late.min(KEPT as u32) {
            let sum = tug.given_by(at).unwrap_or(was);
            ball.step(road, plus(plus(sum, was, -1.0), tug.others(Some(me), at - now.tick), 1.0));
            was = sum;
        }
        tug.ball = ball;
        let off = (before.x - ball.x, before.s - ball.s);
        tug.nudge = if off.0.long_side(off.1) < FAR { off } else { (0.0, 0.0) };
    }

    // ------------------------------------------------------------- On the server

    /// The ball rolls on, pushed by those of whom there was word lately.
    pub(crate) fn roll_giant(&mut self) {
        let (tick, road) = (self.tick, self.road);
        let Some(tug) = &mut self.tug else { return };
        let mut push = (0.0, 0.0);
        for (hand, books) in tug.hands.iter_mut().zip(&tug.books) {
            if tick.saturating_sub(books.last.tick) > COUNTS_ON {
                hand.lean = (0.0, 0.0);
            }
            push = plus(push, hand.lean, DT);
            hand.applied = plus(hand.applied, hand.lean, DT);
        }
        tug.ball.step(road, push);
    }

    /// Takes in what a player says. `car` is theirs at that step as far as we know, if they sit in it and it
    /// drives. What can't be true counts as done, but does nothing: so their own game is put right too, and an
    /// honest player on a bad line isn't blamed.
    pub fn hear_effort(&mut self, slot: usize, effort: Effort, car: Option<(CarKind, Body)>) {
        let now = self.tick;
        let Some(tug) = self.tug.as_mut().filter(|t| t.kickoff == effort.kickoff && slot < PLAYERS) else { return };
        let (books, hand, ball) = (&mut tug.books[slot], &mut tug.hands[slot], &mut tug.ball);
        if effort.tick <= books.last.tick {
            return;
        }
        let late = (now as f32 - effort.tick as f32) * DT;
        books.late = if books.last.tick == 0 { late } else { books.late + (late - books.late) * 0.03 };
        let steps = (effort.tick - books.last.tick).min(TICK_RATE);
        let new = plus(effort.sum, books.last.sum, -1.0);
        if books.last.tick == 0 {
            books.ram = RAM.0;
        }
        let there = car.and_then(|(kind, body)| {
            // Where the ball was at that step.
            let then = Giant { x: ball.x - ball.vx * late, s: ball.s - ball.vs * late, ..*ball };
            let touch = Touch::of(&body, kind.spec().height, &then);
            let closing = (body.vx - ball.vx).long_side(body.vs - ball.vs) + 5.0 * late.abs();
            let reach = (NEAR.0 + closing * (late.abs() + steps as f32 * DT)).min(NEAR.1);
            if dot((body.vx - ball.vx, body.vs - ball.vs), touch.n) > RAM.2 {
                books.ram = (books.ram + RAM.0 * steps as f32 / RAM.1 as f32).min(RAM.0);
            }
            (touch.depth > -reach).then_some((strength(kind) * MARGIN, touch.n))
        });
        let (mut fine, mut lean) = ((0.0, 0.0), (0.0, 0.0));
        if let Some((strength, n)) = there {
            if dot(new, n) > 0.0 {
                let (size, usual) = (new.0.long_side(new.1), strength * steps as f32 * DT);
                let most = size.min(usual + books.ram);
                books.ram -= (most - usual).max(0.0);
                fine = (new.0 * most / size, new.1 * most / size);
            }
            if dot(effort.lean, n) > 0.0 {
                let much = SHARE * ((SLOW.1 - books.late) / (SLOW.1 - SLOW.0)).clamp(0.0, 1.0);
                let size = effort.lean.0.long_side(effort.lean.1);
                let much = much * (strength / size).min(1.0);
                lean = (effort.lean.0 * much, effort.lean.1 * much);
            }
        }
        // They go on pushing while their word is on its way.
        let applied = plus(effort.sum, lean, late.clamp(-0.05, COUNTS_ON as f32 * DT));
        let refused = plus(new, fine, -1.0);
        let push = plus(plus(applied, hand.applied, -1.0), refused, -1.0);
        *hand = Hand { applied, lean };
        books.last = effort;
        ball.catch_up(push, late);
    }

    /// How it stands, for everybody.
    pub fn tug_stand(&self) -> Option<Stand> {
        self.tug.as_ref().map(|t| Stand { tick: self.tick, ball: t.ball, hands: t.hands, kickoff: t.kickoff })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What each car can do with it alone. For reading.
    #[test]
    #[ignore = "for reading"]
    fn alone() {
        for kind in [CarKind::GolfCart, CarKind::Coupe, CarKind::Pickup, CarKind::Bus, CarKind::Truck] {
            let mut w = World::with_mode(1, SPACINGS[NO_TRAFFIC as usize], Mode::Race).with_tug().with_car(kind).with_slot(0);
            w.guide(&[]);
            let (mut line, mut wish) = (String::new(), 0.0_f32);
            for i in 1..=20 * TICK_RATE + COUNTDOWN_TICKS {
                w.step(crate::bot::drive(&w), &mut Vec::new());
                let tug = w.tug.as_ref().unwrap();
                wish = wish.max(tug.lean.1);
                if i % (2 * TICK_RATE) == 0 {
                    line += &format!(" {:.0}/{:.1}/{:.0}", tug.ball.s - MIDDLE, tug.ball.vs, tug.lean.1);
                }
            }
            println!("{:10} {:.2} t, at most {:.0} kN of {:.0}; m, m/s, kN:{line}", kind.spec().name, weight(kind), wish, strength(kind));
        }
    }
}
