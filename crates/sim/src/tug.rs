//! Tug of War: a golf ball as high as a bus lies in the middle of the road, and two teams push it, each its own way.
//!
//! Online the server alone owns the ball. But it only guesses where a late car is, and a push is made of
//! centimeters. So every game measures what its own car does to the ball, feels it at once, and reports the
//! sum. The server adds the sums up, and says where that got the ball. What nobody has heard of yet is guessed
//! from what the engines want: passing on the push itself would make all cars bounce off the ball in turn. And whoever
//! leans on it is part of its weight, pushing less as soon as it gives way.

use crate::*;

pub const RADIUS: f32 = 2.8;
/// Tonnes. So light that those who come back to it can turn it round: with 8 whoever pushed first went on pushing. But
/// with less, four cars on slow lines make it rattle.
const MASS: f32 = 4.0;
/// Where it lies at first.
pub const MIDDLE: f32 = 1500.0;
/// How far from it everybody starts.
pub const APART: f32 = 60.0;
/// How far the goals are from the middle, and the ends of the road behind them. As the ball is hard fought for, it takes
/// half a minute that far: with 320 m hardly anybody ever scored.
pub const GOAL: f32 = 120.0;
pub const END: f32 = GOAL + 60.0;
/// So many goals win at once. After so many steps whoever has more does.
pub const ENOUGH: u8 = 3;
pub const LASTS: u32 = 240 * TICK_RATE;
/// The next ball falls so many steps after a goal: time for everybody to drive back. And it is played for so long at least.
pub const NEXT: u32 = 7 * TICK_RATE;
const AT_LEAST: u32 = 20 * TICK_RATE;
/// With as many goals it goes by whose half the ball lies in, if it is so many meters from the middle.
const YARD: f32 = 5.0;
/// The next ball falls in the half of whoever leads, so many meters from the middle for every goal between them.
const LEAD: f32 = 30.0;
/// A ball that is held from both sides slips out to the side: how fast, and after so many steps.
const SLIPS: (f32, u32) = (5.0, 3 * TICK_RATE);
/// Whoever is alone against two gives the ball so many tenths of what they push. With 15 they won one match in five.
const ALONE: u8 = 20;
/// How high the next ball hangs, and how long it falls.
const HIGH: f32 = 45.0;
pub const FALLS: f32 = 1.6;
/// What rolling costs it: kN, and kN for every m/s.
pub const ROLLING: (f32, f32) = (2.0, 4.0);
/// The road is hollow for it, so it comes back to the middle: this much at the wall, and less on the way there (m/s²).
const HOLLOW: f32 = 4.0;
/// The last meters before the wall are a bank: how wide, and how much it adds. Nobody can run it along there.
const BANK: (f32, f32) = (2.5, 4.0);
/// What is left of its speed across the road when it hits the wall, and what it loses of that all the time, per second.
const BOUNCE: f32 = 0.45;
const SETTLES: f32 = 0.1;
const EDGE: f32 = HALF_ROAD - RADIUS;
/// How stiff a push is (per second), and how much of the bounce is gone.
const STIFF: f32 = 20.0;
const DAMPED: f32 = 0.8;
/// The fastest that it lets go of a car that is in it too deep, in m/s. On a slow line a correction puts it there, and
/// whoever were thrown out would come back too late: the ball would rattle between the teams.
const OUT: f32 = 1.5;
/// Whoever leans on it gives it what the engine has, and only this much of how the car itself is slowed down or carried
/// along: on a slow line that comes too late, and four cars weigh more than the ball. But all of it at first, if the car
/// came faster than so many m/s: that is a ram. It fades within so much of a second.
const INERT: f32 = 0.3;
const RAMS: (f32, f32) = (4.0, 0.17);
/// Tires that would spin from a standstill dig in against it: so much more push, and with boost, up to what the engine
/// has. Otherwise all cars would push alike, and none of them much. Bikes dig in more, as they would only rear up.
const DIGS_IN: (f32, f32) = (2.4, 3.0);
const BIKES: f32 = 1.3;
/// How much of an off-center push turns the car.
const TURNS: f32 = 0.3;
/// What an engine wants is counted before there is word of what it did. But not on slow lines: less from the first of these on, one way in seconds, and none from the second on.
const SLOW: (f32, f32) = (0.11, 0.16);
/// Steps for which it is counted. Whoever says nothing for longer has stopped pushing.
const COUNTS_ON: u32 = TICK_RATE * 2 / 5;
/// Steps after the last touch in which the engine still wants something of the ball.
const HOLDS: u32 = TICK_RATE * 3 / 20;
/// Steps of our own pushes that we remember.
const KEPT: usize = 480;
/// How fast corrections go away on the screen, per second, and from how far on it jumps. Like a spring that never swings
/// past, so that neither the ball nor its speed jumps: when they only faded, it trembled three times as much.
const SOFT: f32 = 10.0;
const FAR: f32 = 8.0;
/// The server believes what the car can do, saved up for so many seconds at most, as pushes tremble.
const SAVED: f32 = 0.1;
/// And from ramming it, this much of what it takes to stop the car, if it came faster than so many m/s.
const RAM: (f32, f32) = (1.3, 1.0);
/// The most that driven tires pull for longer, as a share of what they hold standing still: the car leans back on them.
const PULLS: f32 = 1.3;
/// Seconds of boost there are, what comes back, and a little more, as their tank isn't known exactly.
const TANK: (f32, f32, f32) = (0.22, REFILL_TUG, 1.2);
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

/// The team of a place on the grid: 0 pushes down the road.
pub fn team(slot: usize) -> usize {
    slot % 2
}

/// What a car weighs here, in tonnes. With their real weights trucks would decide every match.
pub fn weight(kind: CarKind) -> f32 {
    1.4 * (kind.spec().mass / 1.4).cube_root()
}

/// The most its engine gives, in m/s², and how much more than that tires dig in.
fn strength(kind: CarKind, boosting: bool) -> (f32, f32) {
    let (push, more) = (kind.spec().push, if kind.is_bike() { BIKES } else { 1.0 });
    if boosting { (push * 1.45, DIGS_IN.1 * more) } else { (push, DIGS_IN.0 * more) }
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
    /// One step, in which it is given a push in t·m/s, and `hands` lean on it.
    fn step(&mut self, road: Road, push: Pair, hands: &mut Hands) {
        let bank = (self.x.abs() - (EDGE - BANK.0)).max(0.0) / BANK.0;
        let back = (HOLLOW * self.x / EDGE + (BANK.1 * bank).signed_like(self.x)) * MASS * DT;
        self.give((push.0 - back, push.1), DT, hands);
        self.vx *= 1.0 - SETTLES * DT;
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
                self.vx *= -BOUNCE;
            }
        }
    }

    /// Speeds it up together with whoever leans on it, for so many seconds of leaning and rolling. Those who can't keep up
    /// stay behind.
    fn give(&mut self, push: Pair, seconds: f32, hands: &mut Hands) {
        let mut on = hands.0.map(|h| h.lean != (0.0, 0.0));
        let ns = hands.0.map(|h| {
            let size = h.lean.0.long_side(h.lean.1).max(0.0001);
            (h.lean.0 / size, h.lean.1 / size)
        });
        loop {
            let (mut all, mut mass) = (push, (MASS, MASS));
            for i in (0..PLAYERS).filter(|&i| on[i]) {
                let (hand, n, much) = (&hands.0[i], ns[i], hands.2[i]);
                all = plus(all, hand.lean, seconds * much);
                mass = (mass.0 + hand.weight * much * n.0.squared(), mass.1 + hand.weight * much * n.1.squared());
            }
            let (vx, vs) = (self.vx + all.0 / mass.0, self.vs + all.1 / mass.1);
            let speed = vx.long_side(vs);
            let left = 1.0 - ((ROLLING.0 + ROLLING.1 * speed) / mass.1 * seconds / speed.max(0.0001)).min(1.0);
            let more = (vx * left - self.vx, vs * left - self.vs);
            let does = |i: usize| hands.0[i].lean.0.long_side(hands.0[i].lean.1) * seconds - hands.0[i].weight * dot(more, ns[i]);
            if let Some(slow) = (0..PLAYERS).find(|&i| on[i] && does(i) < 0.0) {
                on[slow] = false;
                continue;
            }
            for i in (0..PLAYERS).filter(|&i| on[i]) {
                hands.1[i] = plus(hands.1[i], ns[i], does(i));
            }
            (self.vx, self.vs) = plus((self.vx, self.vs), more, 1.0);
            return;
        }
    }

    /// A push that it got some time ago: it is on its way already.
    fn catch_up(&mut self, push: Pair, late: f32, hands: &mut Hands) {
        let before = (self.vx, self.vs);
        self.give(push, 0.0, hands);
        let more = plus((self.vx, self.vs), before, -1.0);
        (self.x, self.s) = plus((self.x, self.s), more, late.clamp(0.0, 0.15) / 2.0);
        self.mind_walls();
    }
}

/// Those who lean on it, what each of them gives it while it moves, and how much of that it gets.
struct Hands([Hand; PLAYERS], [Pair; PLAYERS], [f32; PLAYERS]);

impl Hands {
    fn of(all: &[Hand; PLAYERS], game: &Game, leans: impl Fn(usize) -> bool) -> Self {
        let hand = |i: usize| if leans(i) { all[i] } else { Hand::default() };
        Self(std::array::from_fn(hand), [(0.0, 0.0); PLAYERS], std::array::from_fn(|i| game.help_for(i)))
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
    /// What goes on being added in the meantime, in kN, as long as the ball doesn't speed up, and the weight that has to
    /// keep up with it if it does.
    pub lean: Pair,
    pub weight: f32,
}

/// How a match ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Won(u8),
    Draw,
}

/// How the match stands, by team.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Game {
    pub goals: [u8; 2],
    /// The step at which the ball comes down. Before that nobody can touch it.
    pub drops: u32,
    /// How many tenths of what they push the ball gets.
    pub help: [u8; 2],
    pub over: Option<Ending>,
}

impl Default for Game {
    fn default() -> Self {
        Self { goals: [0; 2], drops: 0, help: [10; 2], over: None }
    }
}

impl Game {
    fn help_for(&self, slot: usize) -> f32 {
        f32::from(self.help[team(slot)]) / 10.0
    }

    /// Whether the ball is out of everybody's reach.
    pub fn is_up(&self, tick: u32) -> bool {
        tick < self.drops
    }

    /// Whoever would win if it were over now.
    fn leads(&self, ball: &Giant) -> Ending {
        let far = ball.s - MIDDLE;
        match self.goals[0].cmp(&self.goals[1]) {
            std::cmp::Ordering::Greater => Ending::Won(0),
            std::cmp::Ordering::Less => Ending::Won(1),
            _ if far.abs() > YARD => Ending::Won(u8::from(far < 0.0)),
            _ => Ending::Draw,
        }
    }
}

/// How the server says it stands at one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stand {
    pub tick: u32,
    pub ball: Giant,
    pub hands: [Hand; PLAYERS],
    pub kickoff: u8,
    pub game: Game,
}

/// What only the server knows about a player.
#[derive(Clone, Copy, Debug, Default)]
struct Books {
    /// Their last word.
    last: Effort,
    /// How long it takes to get here on average, in seconds.
    late: f32,
    /// How much more they may have pushed by now, in t·m/s, and what of that is for how fast they came at it.
    room: f32,
    ram: f32,
    /// How much boost they have used.
    spent: f32,
    /// The step of their last push.
    pushed: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Tug {
    pub ball: Giant,
    pub kickoff: u8,
    pub game: Game,
    /// The team that scored last, as far as we have seen it.
    pub lately: Option<u8>,
    pub hands: [Hand; PLAYERS],
    books: [Books; PLAYERS],
    /// The step of the server's last word.
    heard: Option<u32>,
    /// What our own car has given it, now and at some steps before.
    sum: Pair,
    given: Vec<(u32, Pair)>,
    /// On the server: for how many steps it has been stuck between the teams.
    stuck: u32,
    /// And what of everybody's sums was in it at some steps before.
    guessed: Vec<[Pair; PLAYERS]>,
    /// How our car sped up by itself in this step (m/s²), and what that is for the ball over a moment (kN).
    engine: Pair,
    lean: Pair,
    /// How much of a ram there is left in our push.
    rams: f32,
    /// The last step of a touch.
    touched: Option<u32>,
    /// What is left of corrections, and how fast that changes.
    nudge: Pair,
    drift: Pair,
}

impl Tug {
    /// The ball on the screen. It is also the one that our car touches: a correction must not be a kick.
    pub fn shown(&self) -> Giant {
        Giant { x: self.ball.x + self.nudge.0, s: self.ball.s + self.nudge.1, ..self.ball }
    }

    /// How far it still has to fall, in meters.
    pub fn height(&self, tick: f32) -> f32 {
        let left = (self.game.drops as f32 - tick) / TICK_RATE as f32;
        // Faster and faster, like anything that falls.
        let gone = (1.0 - left / FALLS).clamp(0.0, 1.0);
        if left > 0.0 { HIGH * (1.0 - gone * gone) } else { 0.0 }
    }

    /// Seconds left to play, below 0 if this is the last ball. `go` is the step at which play began.
    pub fn left(&self, tick: u32, go: u32) -> f32 {
        ((go + LASTS) as f32 - tick as f32) / TICK_RATE as f32
    }

    /// What of it is in the way of somebody who turns round.
    pub(crate) fn body(&self) -> Body {
        let b = self.shown();
        Body { x: b.x, y: 0.0, s: b.s, yaw: 0.0, vx: b.vx, vs: b.vs, spin: 0.0, half_width: 2.3, half_length: 2.3, mass: MASS }
    }

    /// The step of the server's last word on it.
    pub fn heard(&self) -> Option<u32> {
        self.heard
    }

    /// What we had given it by then. If that is forgotten, the server knows about it.
    fn given_by(&self, tick: u32) -> Option<Pair> {
        self.given.get(tick as usize % KEPT).filter(|g| g.0 == tick).map(|g| g.1)
    }

    /// It is through a goal. The next one hangs over the middle.
    fn score(&mut self, tick: u32) {
        let by = usize::from(self.ball.s < MIDDLE);
        let mut game = Game { drops: tick + NEXT, ..self.game };
        game.goals[by] += 1;
        if game.goals[by] >= ENOUGH {
            // This one stays where it is.
            self.game = Game { over: Some(Ending::Won(by as u8)), drops: self.game.drops, ..game };
            return;
        }
        // As `hear_of_tug` fills it.
        let books = std::array::from_fn(|i| Books { spent: if team(i) == by { self.books[i].spent } else { 0.0 }, ..Books::default() });
        // The next ball falls in the half of whoever leads.
        let s = MIDDLE - LEAD * (f32::from(game.goals[0]) - f32::from(game.goals[1]));
        let ball = Giant { s, ..Giant::default() };
        *self = Self { ball, kickoff: self.kickoff.wrapping_add(1), game, books, ..Self::default() };
    }

    /// A ball that is held from both sides and doesn't move slips out to the side. Two equal cars would stand there for all
    /// of the match, and this favors neither.
    fn slip(&mut self, tick: u32) {
        let pushes = |of: usize| (0..PLAYERS).any(|i| team(i) == of && self.books[i].pushed + TICK_RATE / 2 > tick);
        let held = self.ball.vs.abs() < 0.6 && self.ball.vx.abs() < 1.0 && pushes(0) && pushes(1);
        self.stuck = if held { self.stuck + 1 } else { 0 };
        if self.stuck > SLIPS.1 {
            // Where it is off the middle already, or else to one side after the other.
            let side = if self.ball.x.abs() > 0.5 { self.ball.x } else if tick / TICK_RATE % 2 == 0 { 1.0 } else { -1.0 };
            self.ball.vx += SLIPS.0.signed_like(side);
            self.stuck = 0;
        }
    }

    /// What they are guessed to have done counts as said already.
    fn credit(&mut self, hands: &Hands) {
        self.hands.iter_mut().zip(&hands.1).for_each(|(h, more)| h.applied = plus(h.applied, *more, 1.0));
    }

    /// How our own car's engine and tires changed its speed.
    pub(crate) fn feel(&mut self, before: &Body, after: &Body) {
        self.engine = ((after.vx - before.vx) / DT, (after.vs - before.vs) / DT);
    }

    /// Whether our car was at it just now.
    pub fn is_pushed(&self, tick: u32, within: u32) -> bool {
        self.touched.is_some_and(|t| tick.saturating_sub(t) < within)
    }

    /// The others, who are guessed to go on leaning on it so many steps after the last word.
    fn others(&self, me: usize, since: u32) -> Hands {
        Hands::of(&self.hands, &self.game, |i| i != me && since <= COUNTS_ON)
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
    pub(crate) fn push_giant(&mut self, events: &mut Vec<Event>) {
        let Some(mut tug) = self.tug.take() else { return };
        let engine = std::mem::take(&mut tug.engine);
        let (mut push, mut wish) = ((0.0, 0.0), (0.0, 0.0));
        let up = tug.game.is_up(self.tick) || tug.game.over.is_some();
        if self.can_be_touched() && !up {
            let (kind, mut mine) = (self.car.kind, self.car.body());
            let (spec, weight) = (kind.spec(), weight(kind));
            let touch = Touch::of(&mine, spec.height, &tug.shown());
            let n = touch.n;
            let (has, digs) = strength(kind, self.car.boosting);
            let pull = dot(engine, n).max(0.0);
            // Tires that spin hold less, but dig in just as well. Or the strongest cars would push the least.
            let grips = pull * (1.0 + self.car.wheelspin * (1.0 / spec.hold - 1.0));
            let want = (grips * digs).min(has).max(pull);
            if touch.depth > 0.0 {
                tug.touched = Some(self.tick);
                let closing = dot((mine.vx - tug.ball.vx, mine.vs - tug.ball.vs), n);
                let both = weight * MASS / (weight + MASS);
                let force = (both * 2.0 * DAMPED * STIFF * (closing + (touch.depth * STIFF / (2.0 * DAMPED)).min(OUT))).max(0.0);
                if closing > RAMS.0 {
                    tug.rams = 1.0;
                }
                let own = INERT + (1.0 - INERT) * tug.rams;
                tug.rams = (tug.rams - DT / RAMS.1).max(0.0);
                let gives = if force > 0.0 { (want * weight + own * (force - want * weight)).max(0.0) } else { 0.0 };
                push = (n.0 * gives * DT, n.1 * gives * DT);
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
                let want = (want * weight).min(strength(kind, true).0 * weight);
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
        let mut others = tug.others(self.me.into(), tug.heard.map_or(u32::MAX, |at| self.tick.saturating_sub(at)));
        if !up {
            let much = tug.game.help_for(self.me.into());
            tug.ball.step(self.road, (push.0 * much, push.1 * much), &mut others);
        }
        let back = |n: f32, v: f32| v - (SOFT.squared() * n + 2.0 * SOFT * v) * DT;
        tug.drift = (back(tug.nudge.0, tug.drift.0), back(tug.nudge.1, tug.drift.1));
        tug.nudge = plus(tug.nudge, tug.drift, DT);
        self.tug = Some(tug);
        self.mind_ends((MIDDLE - END, MIDDLE + END), events);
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
        let back = tug.heard.is_none() && tug.sum == (0.0, 0.0);
        if tug.kickoff != now.kickoff || back {
            let by = (0..2).find(|&i| tug.heard.is_some() && now.game.goals[i] > tug.game.goals[i]);
            if by.is_some_and(|by| by != team(me)) {
                // Whoever let it in has a full tank again.
                self.boost = 1.0;
            }
            // Another ball, to which nobody has done anything. Or back in the middle of a match: what we did before counts.
            *tug = Tug { ball: now.ball, kickoff: now.kickoff, engine: tug.engine, sum: applied, lately: by.map(|b| b as u8), ..Tug::default() };
        }
        tug.game = now.game;
        (tug.heard, tug.hands) = (Some(now.tick), now.hands);
        let (before, drift) = (tug.shown(), tug.drift);
        let mut ball = now.ball;
        let mut was = tug.given_by(now.tick).unwrap_or(applied);
        let late = tick.saturating_sub(now.tick);
        // What we gave it and nobody there had heard of.
        let much = tug.game.help_for(me);
        let mine = |to: Pair, from: Pair| ((to.0 - from.0) * much, (to.1 - from.1) * much);
        ball.catch_up(mine(was, applied), late as f32 * DT, &mut tug.others(me, 0));
        for at in now.tick + 1..=now.tick + late.min(KEPT as u32) {
            let sum = tug.given_by(at).unwrap_or(was);
            if !tug.game.is_up(at) && tug.game.over.is_none() {
                ball.step(road, mine(sum, was), &mut tug.others(me, at - now.tick));
            }
            was = sum;
        }
        tug.ball = ball;
        let off = (before.x - ball.x, before.s - ball.s);
        let near = off.0.long_side(off.1) < FAR;
        tug.nudge = if near { off } else { (0.0, 0.0) };
        tug.drift = if near { (before.vx + drift.0 - ball.vx, before.vs + drift.1 - ball.vs) } else { (0.0, 0.0) };
    }

    // ------------------------------------------------------------- On the server

    /// The ball rolls on, pushed by those of whom there was word lately, and the referee has a look.
    pub(crate) fn roll_giant(&mut self) {
        let (tick, road, go) = (self.tick, self.road, self.go);
        let Some(tug) = self.tug.as_mut().filter(|t| t.game.over.is_none() && !t.game.is_up(tick)) else { return };
        for (hand, books) in tug.hands.iter_mut().zip(&tug.books) {
            if tick.saturating_sub(books.last.tick) > COUNTS_ON {
                hand.lean = (0.0, 0.0);
            }
        }
        let mut hands = Hands::of(&tug.hands, &tug.game, |_| true);
        tug.ball.step(road, (0.0, 0.0), &mut hands);
        tug.credit(&hands);
        tug.slip(tick);
        // To know later what was guessed for this step.
        tug.guessed.resize(KEPT, [(0.0, 0.0); PLAYERS]);
        tug.guessed[tick as usize % KEPT] = tug.hands.map(|h| h.applied);
        if (tug.ball.s - MIDDLE).abs() >= GOAL {
            tug.score(tick);
        }
        if tick >= (go + LASTS).max(tug.game.drops + AT_LEAST) {
            tug.game.over = tug.game.over.or(Some(tug.game.leads(&tug.ball)));
        }
    }

    /// Says how many of each team play, and how many it has lost for good. Whoever is alone against two gets help, and
    /// against nobody there is no match.
    pub fn teams_of_tug(&mut self, play: [usize; 2], left: [usize; 2]) {
        let Some(game) = self.tug.as_mut().map(|t| &mut t.game).filter(|g| g.over.is_none()) else { return };
        game.help = [0, 1].map(|i| if play[i] == 1 && play[1 - i] == 2 { ALONE } else { 10 });
        if let Some(gone) = (0..2).find(|&i| play[i] == 0 && left[i] > 0) {
            game.over = Some(Ending::Won(1 - gone as u8));
        }
    }

    /// Takes in what a player says. `car` is theirs at that step as far as we know, if they sit in it and it
    /// drives. What can't be true counts as done, but does nothing: so their own game is put right too, and an
    /// honest player on a bad line isn't blamed.
    pub fn hear_effort(&mut self, slot: usize, effort: Effort, car: Option<(CarKind, Body, bool)>) {
        let now = self.tick;
        let Some(tug) = self.tug.as_mut().filter(|t| t.kickoff == effort.kickoff && slot < PLAYERS && t.game.over.is_none() && !t.game.is_up(effort.tick)) else { return };
        let (books, hand, ball) = (&mut tug.books[slot], tug.hands[slot], tug.ball);
        if effort.tick <= books.last.tick {
            return;
        }
        let late = (now as f32 - effort.tick as f32) * DT;
        books.late = if books.last.tick == 0 { late } else { books.late + (late - books.late) * 0.03 };
        let steps = (effort.tick - books.last.tick).min(TICK_RATE);
        let new = plus(effort.sum, books.last.sum, -1.0);
        let boosts = car.is_some_and(|c| c.2) && books.spent < TANK.2;
        books.spent = (books.spent + (if boosts { TANK.0 } else { 0.0 } - TANK.1) * steps as f32 * DT).max(0.0);
        let there = car.and_then(|(kind, body, _)| {
            // Where the ball was at that step.
            let then = Giant { x: ball.x - ball.vx * late, s: ball.s - ball.vs * late, ..ball };
            let touch = Touch::of(&body, kind.spec().height, &then);
            let closing = (body.vx - ball.vx).long_side(body.vs - ball.vs) + 5.0 * late.abs();
            let reach = (NEAR.0 + closing * (late.abs() + steps as f32 * DT)).min(NEAR.1);
            let (spec, weight, n) = (kind.spec(), weight(kind), touch.n);
            // What its tires can do in that direction.
            let ((has, digs), (sin, cos)) = (strength(kind, boosts), body.yaw.sine_cosine());
            let pulls = spec.grip * (1.0 - spec.front) * spec.balance * PULLS * (n.0 * sin + n.1 * cos).abs();
            let strength = (pulls * digs).min(has) * weight;
            // A ram counts once, and then again when the car has been thrown back.
            let comes = dot((body.vx - ball.vx, body.vs - ball.vs), n);
            let ram = if comes > RAM.1 { weight * MASS / (weight + MASS) * comes * RAM.0 } else { 0.0 };
            if comes < 0.0 {
                books.ram = 0.0;
            }
            books.room = (books.room + strength * steps as f32 * DT).min(strength * SAVED + books.ram) + (ram - books.ram).max(0.0);
            books.ram = books.ram.max(ram);
            (touch.depth > -reach).then_some((strength, weight, n))
        });
        let (mut fine, mut lean, mut heavy) = ((0.0, 0.0), (0.0, 0.0), 0.0);
        if let Some((strength, weight, n)) = there {
            if dot(new, n) > 0.0 {
                books.pushed = now;
                let size = new.0.long_side(new.1);
                let most = size.min(books.room);
                books.room -= most;
                fine = (new.0 * most / size, new.1 * most / size);
            }
            if dot(effort.lean, n) > 0.0 {
                let much = ((SLOW.1 - books.late) / (SLOW.1 - SLOW.0)).clamp(0.0, 1.0);
                let size = effort.lean.0.long_side(effort.lean.1);
                let much = much * (strength / size).min(1.0);
                (lean, heavy) = ((effort.lean.0 * much, effort.lean.1 * much), weight * much);
            }
        }
        books.last = effort;
        // How wrong the guess for that step was, and what leaning otherwise has made of it since then.
        let ago = now.saturating_sub(effort.tick).min(KEPT as u32 - 1);
        let guess = if ago > 0 && !tug.guessed.is_empty() { tug.guessed[(now - ago) as usize % KEPT][slot] } else { hand.applied };
        let guess = plus(guess, hand.lean, (-late).max(0.0));
        let (wrong, other) = (plus(effort.sum, guess, -1.0), plus(lean, hand.lean, -1.0));
        let since = late.clamp(-0.05, COUNTS_ON as f32 * DT);
        for at in now - ago..=now {
            if let Some(g) = tug.guessed.get_mut(at as usize % KEPT) {
                g[slot] = plus(plus(g[slot], wrong, 1.0), other, (at - (now - ago)) as f32 * DT);
            }
        }
        let applied = plus(plus(hand.applied, wrong, 1.0), other, since);
        let refused = plus(new, fine, -1.0);
        let push = plus(plus(applied, hand.applied, -1.0), refused, -1.0);
        tug.hands[slot] = Hand { applied, lean, weight: heavy * INERT };
        // The others take part in that.
        let mut hands = Hands::of(&tug.hands, &tug.game, |i| i != slot);
        let much = tug.game.help_for(slot);
        tug.ball.catch_up((push.0 * much, push.1 * much), late, &mut hands);
        tug.credit(&hands);
    }

    /// How it stands, for everybody.
    pub fn tug_stand(&self) -> Option<Stand> {
        self.tug.as_ref().map(|t| Stand { tick: self.tick, ball: t.ball, hands: t.hands, kickoff: t.kickoff, game: t.game })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The server's world, and how it stands after so many steps with the ball put somewhere first.
    fn after(w: &mut World, steps: u32, s: f32) -> Game {
        w.tug.as_mut().unwrap().ball.s = s;
        (0..steps).for_each(|_| w.step_traffic(&mut Vec::new()));
        w.tug.as_ref().unwrap().game
    }

    #[test]
    fn goals_count_the_next_ball_falls_later_and_the_last_one_decides() {
        let host = || {
            let mut w = World::host(1, SPACINGS[NO_TRAFFIC as usize], Road::LongDrive, Mode::Race).with_tug();
            w.tick = w.go;
            w
        };
        let mut w = host();
        let game = after(&mut w, 1, MIDDLE + GOAL + 0.1);
        assert_eq!((game.goals, game.drops, game.over), ([1, 0], w.tick + NEXT, None));
        let tug = w.tug.clone().unwrap();
        assert_eq!((tug.ball, tug.kickoff), (Giant { s: MIDDLE - LEAD, ..Giant::default() }, 1));
        // Nobody can push one that is up, nor with what they did to the last one.
        let body = Body { x: 0.0, y: 0.0, s: MIDDLE - 4.0, yaw: 0.0, vx: 0.0, vs: 5.0, spin: 0.0, half_width: 1.0, half_length: 2.2, mass: 1.4 };
        let push = |w: &mut World, kickoff: u8| {
            let effort = Effort { tick: w.tick, sum: (0.0, 5.0), lean: (0.0, 20.0), kickoff };
            w.hear_effort(0, effort, Some((CarKind::Coupe, body, false)));
            w.tug.as_ref().unwrap().ball.vs
        };
        assert_eq!((push(&mut w, 1), push(&mut w, 0)), (0.0, 0.0));
        after(&mut w, NEXT, MIDDLE);
        assert!(push(&mut w, 0) == 0.0 && push(&mut w, 1) > 0.0);
        let game = after(&mut w, 1, MIDDLE - GOAL - 0.1);
        assert_eq!(game.goals, [1, 1]);
        for _ in 0..2 {
            after(&mut w, NEXT, MIDDLE);
            after(&mut w, 1, MIDDLE - GOAL - 0.1);
        }
        assert_eq!(w.tug.as_ref().unwrap().game.over, Some(Ending::Won(1)));

        // When time is up: more goals, or whose half it lies in.
        for (goals, s, over) in [([1, 0], -100.0, Ending::Won(0)), ([1, 1], -100.0, Ending::Won(1)), ([0, 0], 6.0, Ending::Won(0)), ([2, 2], 4.0, Ending::Draw)] {
            let mut w = host();
            w.tug.as_mut().unwrap().game.goals = goals;
            assert_eq!(after(&mut w, LASTS - 1, MIDDLE).over, None);
            assert_eq!(after(&mut w, 1, MIDDLE + s).over, Some(over));
        }
        // But a ball that has just come down is played for a while.
        let mut w = host();
        after(&mut w, LASTS - TICK_RATE, MIDDLE);
        after(&mut w, 1, MIDDLE + GOAL + 0.1);
        assert_eq!(after(&mut w, NEXT + AT_LEAST - 1, MIDDLE).over, None);
        assert_eq!(after(&mut w, 1, MIDDLE).over, Some(Ending::Won(0)));

        // One that both teams hold slips out from between them, but not if only one team is there.
        for teams in [1, 2] {
            let mut w = host();
            for _ in 0..=SLIPS.1 + 1 {
                let now = w.tick;
                w.tug.as_mut().unwrap().books[..teams].iter_mut().for_each(|b| b.pushed = now);
                w.step_traffic(&mut Vec::new());
            }
            assert_eq!(w.tug.as_ref().unwrap().ball.vx.abs() > 4.0, teams == 2);
        }

        // One against two gets help, and against nobody has won, but only if somebody was there.
        let mut w = host();
        w.teams_of_tug([1, 2], [1, 0]);
        assert_eq!(w.tug.as_ref().unwrap().game.help, [ALONE, 10]);
        w.teams_of_tug([1, 0], [0, 0]);
        assert_eq!((w.tug.as_ref().unwrap().game.help, w.tug.as_ref().unwrap().game.over), ([10; 2], None));
        w.teams_of_tug([1, 0], [0, 1]);
        assert_eq!(w.tug.as_ref().unwrap().game.over, Some(Ending::Won(0)));
    }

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
            println!("{:10} {:.2} t, at most {:.0} kN of {:.0}; m, m/s, kN:{line}", kind.spec().name, weight(kind), wish, strength(kind, true).0 * weight(kind));
        }
    }
}
