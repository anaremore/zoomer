//! How a bot plays Putt Palace. It picks a shot (`shot`), finds a way for the car to stand behind the ball
//! (`way`), tries the hit in its head with the rules themselves, waits for the right moment and goes.
//! It only ever presses pedals and turns the wheel.
//!
//! All of the thinking is done a little in every step, as the server has no time for more.

mod dice;
mod lay;
mod shot;
mod way;

use protocol::Skill;
use sim::{BALL_RADIUS, Ball, Body, CarKind, DT, Input, TICK_RATE, Vec3, World, putt::{HOLES, Spot}, wrap};

use super::THINK;
use dice::Dice;
use lay::{Lay, lay};
use shot::{Clutter, Eye, Planner, Roll, Shot};
use way::{Goal, Mark, Search, Shape, climb, follow, pace, pedals, steer};

/// Of thinking in one step: steps of a ball for planning, places to look at for a way, and steps of the ball
/// that is rolling.
const STEPS: u32 = 250;
const PLACES: usize = 40;
const ROLLS: u32 = 40;
/// A ball this far from where it was expected needs a new plan.
const ELSEWHERE: f32 = 0.12;
/// The same in water, which moves it back and forth all the time.
const DRIFTS: f32 = 4.0;
/// Steps after which it plays the best shot it has thought of so far.
const LONG: u32 = 3 * TICK_RATE;
/// The moments to hit that are compared where something moves: every so many steps, and how many.
const MOMENT: u32 = 24;
const MOMENTS: u32 = 90;
/// If it isn't behind its ball by then, it has its car put there.
const TOO_LONG: u32 = 25 * TICK_RATE;
/// How often it lets other cars go first for one stroke.
const POLITE: u32 = 2;
/// How long it waits for somebody who stands where it has to.
const PATIENCE: u32 = 8 * TICK_RATE;

#[derive(Clone, Copy)]
struct Traits {
    eye: Eye,
    /// Each stroke on a hole is off by this share of the one before.
    learns: f32,
    /// How fast it drives about, m/s.
    cruise: f32,
    /// Seconds it takes over the ball, the least and the most.
    pause: (f32, f32),
    /// How far off it is when it waits for something that moves, in seconds.
    timing: f32,
    /// How far off the line it still goes for it, in radians.
    fussy: f32,
    /// How likely it is to go for somebody else's ball where that costs little.
    cheeky: f32,
}

/// Found by trying, see `nine_holes`.
fn traits(skill: Skill) -> Traits {
    match skill {
        Skill::Easy => Traits { eye: Eye { aim: 0.15, force: 0.14, sees: 0, blur: 0.4 }, learns: 0.75, cruise: 10.0, pause: (0.5, 1.4), timing: 0.22, fussy: 0.06, cheeky: 0.0 },
        Skill::Normal => Traits { eye: Eye { aim: 0.12, force: 0.1, sees: 1, blur: 0.6 }, learns: 0.75, cruise: 13.0, pause: (0.3, 0.8), timing: 0.1, fussy: 0.03, cheeky: 0.0 },
        Skill::Hard => Traits { eye: Eye { aim: 0.09, force: 0.08, sees: 1, blur: 0.4 }, learns: 0.75, cruise: 16.0, pause: (0.1, 0.3), timing: 0.03, fussy: 0.012, cheeky: 0.07 },
    }
}

/// The ball, rolled ahead to where it will lie.
struct Ahead {
    ball: Ball,
    ticks: u32,
    /// Steps for which it hasn't moved. On a slope it may only be turning round.
    rests: u32,
    still: bool,
}

/// The hit itself: towards the ball along a line, with a speed at the end.
#[derive(Clone, Copy)]
struct Swing {
    shot: Shot,
    speed: f32,
}

enum Doing {
    /// Comes to a stop and thinks: where the ball will be, how to hit it, how to get there.
    Think,
    Drive { way: Vec<Mark>, at: usize },
    /// Stands behind the ball.
    Line { swing: Swing, tried: u32, plan: Option<Moment> },
    /// Backs up for more room to get straight.
    Back { swing: Swing, tried: u32, to: f32 },
    Run { swing: Swing, since: u32 },
    /// Holds the button that puts the car behind the ball.
    Ask { until: u32 },
    /// Pushes itself free: which way and until when.
    Shake { speed: f32, steer: f32, until: u32 },
}

/// Waiting for the best moment to go.
struct Moment {
    /// The step it was tried in, how long it takes to the ball, and the ball after that.
    began: u32,
    takes: u32,
    ball: Ball,
    looked: u32,
    /// Goes this many steps too early or late where something moves.
    late: f32,
    /// The best so far: strokes left, and when to go.
    best: (f32, u32),
}

pub struct Putter {
    traits: Traits,
    dice: Dice,
    /// The step in which the hole began, to notice the next.
    hole: Option<(usize, u32)>,
    strokes: u32,
    /// Where the ball last lay, and since when it has been lying.
    lay: Vec3,
    lies: Option<u32>,
    /// When it last asked for help.
    asked: u32,
    ahead: Option<Ahead>,
    planner: Option<Planner>,
    /// The shots still worth trying, the best first.
    shots: Vec<Shot>,
    search: Option<(Search, Spot)>,
    doing: Doing,
    /// Since when it has been thinking.
    thinks: u32,
    /// Where the car was when it last got anywhere, and when.
    mark: (Spot, u32),
    /// How often it has given up on something since the last hit.
    fails: u32,
    /// Where it strolls to when it is done, and until when it stays there.
    stroll: (Spot, u32),
    /// The speed that what is in the way leaves, and until when that holds.
    held: (f32, u32),
    /// Since when somebody has been in the way.
    blocked: Option<u32>,
    /// How often it let another car go first before this stroke.
    polite: u32,
    /// People wait for it.
    pub hurry: bool,
    /// Goes for somebody else's ball, for once.
    pub joke: bool,
    #[cfg(test)]
    pub log: Vec<String>,
}

impl Putter {
    /// Works out what it has to know about the course and its car, which takes a moment for the first one.
    pub fn new(skill: Skill, kind: CarKind, seed: u32) -> Self {
        Shape::of(kind);
        (0..HOLES).for_each(|hole| _ = lay::lay(hole));
        #[allow(unused_mut)]
        let mut traits = traits(skill);
        #[cfg(test)]
        for (name, v) in [("AIM", &mut traits.eye.aim), ("FORCE", &mut traits.eye.force), ("BLUR", &mut traits.eye.blur), ("LEARN", &mut traits.learns)] {
            if let Some(n) = std::env::var(name).ok().and_then(|n| n.parse().ok()) {
                *v = n;
            }
        }
        #[cfg(test)]
        if let Some(n) = std::env::var("SEES").ok().and_then(|n| n.parse().ok()) {
            traits.eye.sees = n;
        }
        Self {
            traits,
            dice: Dice::new(seed),
            hole: None,
            strokes: 0,
            lay: Vec3::default(),
            lies: None,
            asked: 0,
            ahead: None,
            planner: None,
            shots: Vec::new(),
            search: None,
            doing: Doing::Think,
            thinks: 0,
            mark: ((0.0, 0.0), 0),
            fails: 0,
            stroll: ((0.0, 0.0), 0),
            held: (f32::MAX, 0),
            blocked: None,
            polite: 0,
            hurry: false,
            joke: false,
            #[cfg(test)]
            log: Vec::new(),
        }
    }

    fn cruise(&self) -> f32 {
        if self.hurry { self.traits.cruise.max(16.0) } else { self.traits.cruise }
    }

    /// Notes for whoever looks at why it did something.
    fn note(&mut self, _w: &World, _what: impl FnOnce() -> String) {
        #[cfg(test)]
        self.log.push(format!("{:6.1} s ({:.1}, {:.1}) {}", _w.clock, _w.car.x, _w.car.s, _what()));
    }

    #[cfg(test)]
    fn doing(&self) -> &'static str {
        match &self.doing {
            Doing::Think if self.ahead.as_ref().is_none_or(|a| !a.still) => "rolling",
            Doing::Think if self.shots.is_empty() => "choosing a shot",
            Doing::Think if self.search.is_none() => "beginning to search",
            Doing::Think => "searching",
            Doing::Drive { .. } => "driving",
            Doing::Line { plan: None, .. } => "rehearsing",
            Doing::Line { .. } => "waiting",
            _ => "hitting",
        }
    }

    fn think_again(&mut self, w: &World) {
        (self.ahead, self.planner, self.search) = (None, None, None);
        self.shots.clear();
        (self.doing, self.thinks) = (Doing::Think, w.tick);
        self.mark = ((w.car.x, w.car.s), w.tick);
        self.blocked = None;
    }

    /// Whether somebody has kept it from getting on for a while.
    pub fn is_blocked(&self, w: &World) -> bool {
        self.blocked.is_some_and(|since| w.tick > since + TICK_RATE)
    }

    /// For the next step. `people` are those on foot who still play, and `every` is how sparing it has to be with
    /// thinking, as for `Hands`.
    pub fn press(&mut self, w: &World, people: &[Body], every: u32) -> Input {
        let input = self.wish(w, people, every);
        // It knows when left is right.
        let mirrored = w.twist == Some(sim::Twist::Mirror) && w.foot.is_none();
        if mirrored { Input { steer: -input.steer, ..input } } else { input }
    }

    fn wish(&mut self, w: &World, people: &[Body], every: u32) -> Input {
        let Some(round) = &w.putt else { return Input::default() };
        if w.phase != sim::Phase::Playing || w.crashed > 0.0 {
            self.hole = None;
            return Input::default();
        }
        if self.hole != Some((round.hole, round.since)) {
            self.hole = Some((round.hole, round.since));
            self.strokes = 0;
            (self.fails, self.polite) = (0, 0);
            self.think_again(w);
        }
        if round.done {
            return if w.foot.is_some() { self.stroll(w) } else { pedals(&w.car, 0.0, 0.0, 0.0) };
        }
        // Repairs the car as on any other course, once it is worth it.
        if w.foot.is_some() || w.disabled() || w.car.damage.broken() > 1 && round.left(w.tick) > 50.0 {
            if !matches!(self.doing, Doing::Think) || self.search.is_some() {
                self.think_again(w);
            }
            self.mark.1 = w.tick;
            let stands = w.car.speed.abs() < 1.0;
            return if w.foot.is_some() { sim::bot::drive(w) } else { Input { door: stands, ..pedals(&w.car, 0.0, 0.0, 0.0) } };
        }
        let lay = lay(round.hole);
        let shape = Shape::of(w.car.kind);
        if self.strokes != round.card[round.hole] {
            self.strokes = round.card[round.hole];
            (self.fails, self.polite) = (0, 0);
            self.note(w, || format!("stroke {}: ball {:?} going {:?}", round.card[round.hole], w.ball.pos, w.ball.vel));
            self.think_again(w);
        }
        let lies = w.ball.vel.x.hypot(w.ball.vel.s) < 0.05;
        if lies {
            self.lay = w.ball.pos;
        }
        self.lies = if lies { self.lies.or(Some(w.tick)) } else { None };
        if let Some(a) = &self.ahead
            && a.still
            && (lies || round.ticks(w.tick) > a.ticks + 60)
            && (a.ball.pos.x - w.ball.pos.x).hypot(a.ball.pos.s - w.ball.pos.s) > if drifts(w) { DRIFTS } else { ELSEWHERE }
        {
            // It came to lie somewhere else, or somebody knocked it away.
            self.note(w, || format!("ball at {:?} instead", w.ball.pos));
            self.think_again(w);
        }
        // Whatever it is that takes so long.
        if self.lies.is_some_and(|since| w.tick > since.max(self.asked) + TOO_LONG) && matches!(self.doing, Doing::Think | Doing::Drive { .. }) {
            self.note(w, || "asks for help".into());
            self.think_again(w);
            self.asked = w.tick;
            self.doing = Doing::Ask { until: w.tick + TICK_RATE };
        }
        // Standing about without a reason.
        let here = (w.car.x, w.car.s);
        if (here.0 - self.mark.0.0).hypot(here.1 - self.mark.0.1) > 0.7 {
            self.mark = (here, w.tick);
        }
        let waits = matches!(self.doing, Doing::Shake { .. } | Doing::Ask { .. } | Doing::Line { .. });
        if waits {
            self.mark.1 = w.tick;
        } else if w.tick > self.mark.1 + if matches!(self.doing, Doing::Think) { 5 } else { 2 } * TICK_RATE {
            self.shake(w);
        }
        let input = self.act(w, people, lay, &shape, every);
        if about_to_hit(w, people, &shape) { pedals(&w.car, 0.0, input.steer, 0.0) } else { input }
    }

    /// On foot near the cup until the others are done: walks a few steps, stops and looks at whoever still plays.
    fn stroll(&mut self, w: &World) -> Input {
        let (Some(me), Some(round)) = (&w.foot, &w.putt) else { return Input::default() };
        if w.tick >= self.stroll.1 {
            let (turn, far) = (self.dice.share() * std::f32::consts::TAU, 3.5 + 4.0 * self.dice.share());
            let to = (round.map().cup.0 + turn.sin() * far, round.map().cup.1 + turn.cos() * far);
            // Another place next time if there is something in the way of this one.
            if round.map().is_clear((me.x, me.s), to) && lay(round.hole).room(to.0, to.1) > 0.8 {
                self.stroll = (to, w.tick + ((3.0 + 5.0 * self.dice.share()) * TICK_RATE as f32) as u32);
            }
        }
        let (x, s) = (self.stroll.0.0 - me.x, self.stroll.0.1 - me.s);
        let far = x.hypot(s);
        if self.stroll.1 <= w.tick {
            return Input::default();
        }
        if far > 0.5 && far < 30.0 {
            return Input { walk: (x / far * 0.6, s / far * 0.6), ..Input::default() };
        }
        // There: hops about for joy now and then, or turns to whoever is playing.
        let (left, now) = (self.stroll.1 - w.tick, w.tick % TICK_RATE);
        if self.stroll.1 % 4 == 0 && round.sunk {
            let turn = w.clock * 5.0;
            return Input { walk: (turn.sin() * 0.3, turn.cos() * 0.3), jump: now % (TICK_RATE / 2) == 0, ..Input::default() };
        }
        let away = |c: &&Body| (c.x - me.x).hypot(c.s - me.s);
        let who = w.cars.iter().min_by(|a, b| away(a).total_cmp(&away(b)));
        match who.map(|c| ((c.x - me.x).atan2(c.s - me.s), left)) {
            Some((to, _)) if wrap(to - me.yaw).abs() > 0.3 => Input { walk: (to.sin() * 0.12, to.cos() * 0.12), ..Input::default() },
            _ => Input::default(),
        }
    }

    /// Gets out of wherever it is caught.
    fn shake(&mut self, w: &World) {
        self.fails += 1;
        self.note(w, || "stuck".into());
        let back = self.dice.share() < 0.5;
        let steer = self.dice.share() * 2.0 - 1.0;
        self.think_again(w);
        if self.fails > 2 {
            // Then it asks for the car to be put behind the ball, as anybody can.
            self.doing = Doing::Ask { until: w.tick + TICK_RATE };
            return;
        }
        self.doing = Doing::Shake { speed: if back { -4.0 } else { 4.0 }, steer, until: w.tick + TICK_RATE * 3 / 4 };
    }

    fn act(&mut self, w: &World, people: &[Body], lay: &'static Lay, shape: &Shape, every: u32) -> Input {
        let (car, cruise) = (&w.car, self.cruise());
        match &mut self.doing {
            Doing::Think => {
                self.think(w, people, lay, shape, every);
                pedals(car, 0.0, 0.0, 0.0)
            }
            Doing::Ask { until } => {
                if w.tick >= *until {
                    self.think_again(w);
                    self.fails = 1;
                }
                Input { fix: true, ..pedals(car, 0.0, 0.0, 0.0) }
            }
            Doing::Shake { speed, steer, until } => {
                let input = pedals(car, *speed, *steer, climb(w, shape));
                if w.tick >= *until {
                    self.think_again(w);
                }
                input
            }
            Doing::Drive { way, at } => {
                if w.tick >= self.held.1 {
                    self.held = (room_to_go(w, people, shape, way, *at, cruise), w.tick + 12);
                    if self.held.0 < 0.1 {
                        self.mark.1 = self.mark.1.max(w.tick.saturating_sub(TICK_RATE));
                        let since = *self.blocked.get_or_insert(w.tick);
                        if w.tick > since + TICK_RATE * 3 / 2 && w.car.speed.abs() < 0.5 {
                            // It won't go away, so round it. If that doesn't help either, it asks for help.
                            self.blocked = Some(w.tick);
                            self.fails += 1;
                            if self.fails > 3 {
                                self.shake(w);
                            } else {
                                self.find_way(w);
                            }
                            return pedals(car, 0.0, 0.0, 0.0);
                        }
                    } else {
                        self.blocked = None;
                    }
                }
                let far = way.get(*at).map_or(0.0, |m| (m.x - car.x).hypot(m.s - car.s));
                if far > 2.5 {
                    self.note(w, || "lost its way".into());
                    self.find_way(w);
                    return pedals(car, 0.0, 0.0, 0.0);
                }
                match follow(way, at, car, shape, self.held.0, w) {
                    Some(input) => input,
                    None => {
                        let shot = self.shots[0];
                        self.doing = Doing::Line { swing: Swing { shot, speed: shot.speed }, tried: 0, plan: None };
                        pedals(car, 0.0, 0.0, 0.0)
                    }
                }
            }
            Doing::Back { swing, tried, to } => {
                let (swing, tried) = (*swing, *tried);
                let (before, aside) = swing.off_line(w, shape);
                if before >= *to || w.tick > self.mark.1 + TICK_RATE {
                    self.doing = Doing::Line { swing, tried, plan: None };
                    return pedals(car, 0.0, 0.0, 0.0);
                }
                let off = wrap(car.heading() - swing.shot.heading);
                pedals(car, -3.0, steer(car, shape, off * 0.9 - aside * 0.3, w.weather), climb(w, shape))
            }
            Doing::Line { .. } => self.line_up(w, people, lay, shape),
            Doing::Run { swing, .. } if swing.hits_anybody(w, people, shape, 0.6, self.polite < POLITE) => {
                // Back to where it came from, and then once more.
                let swing = *swing;
                self.note(w, || "somebody in the way".into());
                self.mark.1 = w.tick;
                self.polite += 1;
                self.doing = Doing::Back { swing, tried: 0, to: swing.shot.run_up(shape).max(swing.off_line(w, shape).0) };
                Input { brake: 1.0, ..pedals(car, 0.0, 0.0, 0.0) }
            }
            Doing::Run { swing, since } => {
                let (swing, late) = (*swing, w.tick > *since + 7 * TICK_RATE);
                let (before, _) = swing.off_line(w, shape);
                if before < -1.0 || late {
                    self.fails += 1;
                    self.note(w, || "missed the ball".into());
                    self.think_again(w);
                }
                swing.input(w, shape)
            }
        }
    }

    /// A little of whatever has to be known next.
    fn think(&mut self, w: &World, people: &[Body], lay: &'static Lay, shape: &Shape, every: u32) {
        let Some(round) = &w.putt else { return };
        let ticks = round.ticks(w.tick);
        // Also where it would roll on by itself: a car or another ball may be holding it.
        let still = self.lies.is_some_and(|since| w.tick > since + TICK_RATE / 2);
        let ahead = self.ahead.get_or_insert(Ahead { ball: w.ball, ticks, rests: 0, still });
        if !ahead.still {
            for _ in 0..ROLLS {
                let event = lay.hole.roll(&mut ahead.ball, Some(ahead.ticks), DT);
                ahead.ticks += 1;
                let moves = ahead.ball.vel.x.abs() + ahead.ball.vel.s.abs() > 0.01;
                ahead.rests = if moves { 0 } else { ahead.rests + 1 };
                if event == sim::BallEvent::Lost {
                    // Out of a pit it goes back to where it was hit from.
                    ahead.ball = Ball { pos: self.lay, ..Ball::default() };
                    ahead.still = true;
                    break;
                }
                if ahead.rests > 24 || event == sim::BallEvent::Holed || ahead.ticks > ticks + 25 * TICK_RATE {
                    ahead.still = true;
                    break;
                }
            }
            return;
        }
        if self.shots.is_empty() {
            // Who has tried a few times knows better how it goes.
            let (mut eye, learnt) = (self.traits.eye, self.traits.learns.powi(self.strokes as i32));
            (eye.aim, eye.force) = (eye.aim * learnt, eye.force * learnt);
            let (ball, dice) = (ahead.ball.pos, &mut self.dice);
            let planner = self.planner.get_or_insert_with(|| {
                dice.share();
                Planner::new(lay, w, ball, eye, clutter(w, people), *dice)
            });
            if !planner.think(STEPS * THINK[0] / every.max(THINK[0])) && w.tick < self.thinks + LONG {
                return;
            }
            let best = planner.best();
            self.planner = None;
            if best.is_empty() {
                self.note(w, || format!("no way to hit it at {ball:?}"));
                self.shake(w);
                return;
            }
            let (aim, force) = (self.dice.around() * eye.aim, 1.0 + self.dice.around() * eye.force);
            self.shots = best.iter().map(|s| s.off(aim, force)).collect();
            self.note(w, || format!("wants {:?}", best[0]));
            self.joke = false;
            if self.dice.share() < self.traits.cheeky
                && let Some(shot) = joke(w, lay, ball)
            {
                self.note(w, || format!("goes for somebody's ball: {shot:?}"));
                self.shots.insert(0, shot);
                self.joke = true;
            }
        }
        if self.search.is_none() {
            // Not before the car stands, or it wouldn't start from there.
            if w.car.speed.abs() > 0.8 {
                return;
            }
            let goal = self.shots[0].goal(lay, shape, &clutter(w, people).bodies);
            // Whoever stands there is probably about to play as well.
            if bodies(w, people).any(|b| goal.is_taken(shape, &b)) && w.tick < *self.blocked.get_or_insert(w.tick) + PATIENCE {
                self.mark.1 = w.tick;
                return;
            }
            self.blocked = None;
            self.search = Some((search(w, people, lay, goal, self.ahead.as_ref().map(|a| a.ball.pos)), (w.car.x, w.car.s)));
        }
        let Some((search, _)) = &mut self.search else { return };
        match search.go_on((PLACES * THINK[0] as usize / every.max(THINK[0]) as usize).max(8)) {
            None => {}
            Some(Some(mut way)) => {
                pace(&mut way, shape, self.cruise());
                self.search = None;
                self.held.1 = 0;
                self.doing = Doing::Drive { way, at: 0 };
                self.mark = ((w.car.x, w.car.s), w.tick);
            }
            Some(None) => {
                self.search = None;
                self.joke = false;
                let shot = self.shots.remove(0);
                self.note(w, || format!("no way there: {shot:?}"));
                if self.shots.is_empty() {
                    self.shake(w);
                }
            }
        }
    }

    /// Looks for another way to the same place.
    fn find_way(&mut self, w: &World) {
        self.search = None;
        (self.doing, self.thinks) = (Doing::Think, w.tick);
        self.mark = ((w.car.x, w.car.s), w.tick);
    }

    /// Behind the ball: tries the hit in its head, and goes when the time is right.
    fn line_up(&mut self, w: &World, people: &[Body], lay: &'static Lay, shape: &Shape) -> Input {
        let wait = pedals(&w.car, 0.0, 0.0, 0.0);
        let Some(round) = &w.putt else { return wait };
        let ball_lies = w.ball.vel.x.hypot(w.ball.vel.s) < 0.01;
        if w.car.speed.abs() > 0.2 || !ball_lies {
            return wait;
        }
        let (ticks, traits) = (round.ticks(w.tick), self.traits);
        let hurry = self.hurry || round.left(w.tick) < 25.0;
        let Doing::Line { swing, tried, plan } = &mut self.doing else { return wait };
        let (then, now, cup) = (swing.shot.ball, (w.ball.pos.x, w.ball.pos.s), lay.hole.cup);
        if (now.0 - then.0).hypot(now.1 - then.1) > ELSEWHERE / 2.0 && drifts(w) {
            // The same shot from where it is now.
            let way = |p: Spot| (cup.0 - p.0).atan2(cup.1 - p.1);
            (swing.shot.ball, swing.shot.heading) = (now, wrap(swing.shot.heading + way(now) - way(then)));
            *plan = None;
        }
        if let Some(plan) = plan {
            let waits = !lay.hole.movers.is_empty();
            if plan.looked < MOMENTS && waits {
                let wait = plan.looked * MOMENT;
                let mut steps = u32::MAX;
                let mut ball = Roll::new(plan.ball, Some(plan.began + plan.takes + wait), None);
                let left = ball.go_on(lay, shape, &Clutter::default(), &mut steps).unwrap_or(9.0);
                let worth = left + wait as f32 * DT * 0.03;
                plan.looked += 1;
                if worth + 0.05 < plan.best.0 {
                    plan.best = (worth, plan.began + wait);
                }
                return pedals(&w.car, 0.0, 0.0, 0.0);
            }
            let late = if waits { plan.late } else { 0.0 };
            if ticks as f32 >= plan.best.1 as f32 + late {
                if swing.hits_anybody(w, people, shape, (plan.takes as f32 * DT).min(1.5), self.polite < POLITE) {
                    // They may be gone in a moment. If not, it plays round them.
                    if w.tick > *self.blocked.get_or_insert(w.tick) + 7 * TICK_RATE {
                        self.polite += 1;
                        self.think_again(w);
                    }
                    return wait;
                }
                self.blocked = None;
                self.doing = Doing::Run { swing: *swing, since: w.tick };
                self.mark = ((w.car.x, w.car.s), w.tick);
            }
            return wait;
        }
        // The speed of the hit is right after a try or two. Being off the line takes moving the car.
        let (tried_now, mut swing) = (*tried, *swing);
        let mut found = None;
        let wanted = shot::struck(w.car.kind, swing.shot.speed, swing.shot.offset);
        for _ in 0..2 {
            let Some((takes, ball)) = swing.rehearse(w, shape) else { break };
            let (fast, want) = (ball.vel.x.hypot(ball.vel.s), wanted.0.hypot(wanted.1));
            let off = wrap(ball.vel.x.atan2(ball.vel.s) - swing.shot.heading - wanted.0.atan2(wanted.1));
            found = Some((takes, ball, off));
            if (fast / want - 1.0).abs() < 0.02 {
                break;
            }
            swing.speed *= (want / fast.max(0.1)).clamp(0.6, 1.6);
        }
        let good = found.is_some_and(|f| f.2.abs() < traits.fussy);
        if !good && tried_now < 2 && !hurry {
            let (before, _) = swing.off_line(w, shape);
            let to = before + 3.0;
            let (x, s) = swing.shot.stand(shape, to + 0.5);
            if shape.spare(lay, x, s, swing.shot.heading) > 0.0 {
                self.doing = Doing::Back { swing, tried: tried_now + 1, to };
                self.mark.1 = w.tick;
                return wait;
            }
        }
        let Some((takes, ball, off)) = found else {
            if !swing.shot.boost && w.boost > 0.1 {
                // Uphill it takes more than it thought.
                swing.shot.boost = true;
                self.doing = Doing::Line { swing, tried: tried_now, plan: None };
                return wait;
            }
            self.fails += 1;
            self.note(w, || "can't hit it from here".into());
            self.think_again(w);
            return wait;
        };
        self.note(w, || format!("ready, {:.1} degrees off", off.to_degrees()));
        let pause = traits.pause.0 + (traits.pause.1 - traits.pause.0) * self.dice.share();
        let pause = if hurry { 0.0 } else { pause };
        let late = self.dice.around() * traits.timing * TICK_RATE as f32;
        let began = ticks + (pause.max(0.0) * TICK_RATE as f32) as u32;
        let plan = Moment { began, takes, ball, looked: 0, late, best: (f32::MAX, began) };
        self.doing = Doing::Line { swing, tried: tried_now, plan: Some(plan) };
        wait
    }
}

impl Swing {
    /// How far it still is to the ball along the line, and how far right of the line the car is.
    fn off_line(&self, w: &World, shape: &Shape) -> (f32, f32) {
        let (x, s) = self.shot.stand(shape, 0.0);
        let (sin, cos) = self.shot.heading.sin_cos();
        let (dx, ds) = (w.car.x - x, w.car.s - s);
        (-(dx * sin + ds * cos), dx * cos - ds * sin)
    }

    fn input(&self, w: &World, shape: &Shape) -> Input {
        let (before, aside) = self.off_line(w, shape);
        let off = wrap(w.car.heading() - self.shot.heading);
        // Faster on the way there if there is time to slow down again.
        let speed = (self.speed * self.speed + 2.0 * 3.0 * (before - 2.0).max(0.0)).sqrt().min(self.speed.max(5.0));
        let input = pedals(&w.car, speed, steer(&w.car, shape, -aside * 0.3 - off * 0.95, w.weather), climb(w, shape));
        Input { boost: self.shot.boost && input.throttle > 0.5, ..input }
    }

    /// Whether it would run into somebody within these seconds, on its way to the ball or a bit beyond. `polite` if
    /// it also minds those who sit in cars, who only get a push, and those behind the ball.
    fn hits_anybody(&self, w: &World, people: &[Body], shape: &Shape, seconds: f32, polite: bool) -> bool {
        let (before, _) = self.off_line(w, shape);
        let (sin, cos) = self.shot.heading.sin_cos();
        // Nobody on foot should get the ball in the face either, unless they won't go away.
        let beyond = if polite { 6.0 } else { 0.5 };
        let near = |b: &Body| {
            let (dx, ds) = (b.x + b.vx * 0.5 - w.car.x, b.s + b.vs * 0.5 - w.car.s);
            let (ahead, aside) = (dx * sin + ds * cos, dx * cos - ds * sin);
            (0.0..shape.half_length + before.max(0.0) + beyond).contains(&ahead) && aside.abs() < shape.half_width + 1.0
        };
        let cars = w.solid_rivals().filter(|_| polite).chain(w.loose.iter().map(|l| l.body));
        people.iter().any(near)
            || cars.into_iter().any(|b| {
                (0..=8).map(|i| i as f32 / 8.0).any(|part| {
                    let (time, far) = (seconds * part, (before * part * part + w.car.speed * seconds * part).min(before));
                    let there = Body { x: b.x + b.vx * time, s: b.s + b.vs * time, ..b };
                    shape.from_car(w.car.x + sin * far, w.car.s + cos * far, self.shot.heading, &there) < -0.05
                })
            })
    }

    /// What will come of it: steps until it touches the ball, and the ball after that.
    fn rehearse(&self, w: &World, shape: &Shape) -> Option<(u32, Ball)> {
        // It looks ahead with its hands the right way round.
        let mut w = w.clone().with_twist(None);
        w.cars.clear();
        w.guests.clear();
        w.see_rivals(w.tick.into(), &[]);
        let (strokes, mut events) = (w.strokes, Vec::new());
        for ticks in 1..6 * TICK_RATE {
            let input = self.input(&w, shape);
            w.step(input, &mut events);
            if w.strokes > strokes {
                return Some((ticks, w.ball));
            }
        }
        None
    }
}

/// Whether the ball lies in water.
fn drifts(w: &World) -> bool {
    let ball = w.ball.pos;
    w.putt.as_ref().is_some_and(|round| round.map().water.is_some_and(|water| water.high > ball.y - BALL_RADIUS))
}

/// What lies and stands about on the course for longer. Whoever drives will be gone by the time of the hit.
fn clutter(w: &World, people: &[Body]) -> Clutter {
    let balls = w.guests.iter().filter(|g| !g.ball.teed && !g.holed && !g.watching).map(|g| (g.ball.pos.x, g.ball.pos.s)).collect();
    Clutter { balls, bodies: w.loose.iter().map(|l| l.body).chain(people.iter().copied()).filter(is_still).collect() }
}

/// The nearest ball of somebody else that it could knock away, on the way to the cup.
fn joke(w: &World, lay: &Lay, from: Vec3) -> Option<Shot> {
    let (to_go, far) = (lay.to_go(from.x, from.s), |b: &Ball| (b.pos.x - from.x).hypot(b.pos.s - from.s));
    let there = w.guests.iter().filter(|g| g.hits && !g.ball.teed && !g.holed && !g.watching && g.ball.vel.x.hypot(g.ball.vel.s) < 0.05);
    let there = there.map(|g| &g.ball).filter(|b| (3.0..18.0).contains(&far(b)) && lay.to_go(b.pos.x, b.pos.s) < to_go);
    let ball = there.filter(|b| lay.sees((from.x, from.s), (b.pos.x, b.pos.s))).min_by(|a, b| far(a).total_cmp(&far(b)))?;
    let heading = (ball.pos.x - from.x).atan2(ball.pos.s - from.s);
    Some(Shot { ball: (from.x, from.s), heading, speed: 3.0 + far(ball) * 0.15, offset: 0.0, boost: false, worth: 0.0 })
}

/// The cars of others if they are solid, those that nobody sits in, and people.
fn bodies(w: &World, people: &[Body]) -> impl Iterator<Item = Body> {
    w.solid_rivals().chain(w.loose.iter().map(|l| l.body)).chain(people.iter().copied())
}

fn standing(w: &World, people: &[Body]) -> Vec<Body> {
    bodies(w, people).filter(is_still).collect()
}

fn is_still(b: &Body) -> bool {
    b.vx.hypot(b.vs) < 1.0
}

fn search(w: &World, people: &[Body], lay: &'static Lay, goal: Goal, ball: Option<Vec3>) -> Search {
    let mut balls = vec![ball.map_or((w.ball.pos.x, w.ball.pos.s), |b| (b.x, b.s))];
    balls.extend(clutter(w, people).balls);
    Search::new(lay, &w.car, goal, balls, standing(w, people))
}

/// Whether somebody on foot is right in front of the car, or behind it if it backs up.
fn about_to_hit(w: &World, people: &[Body], shape: &Shape) -> bool {
    let (car, speed) = (&w.car, w.car.speed);
    let (sin, cos) = car.heading().sin_cos();
    speed.abs() > 0.8
        && people.iter().any(|p| {
            let gap = |time: f32| {
                let there = Body { x: p.x + p.vx * time, s: p.s + p.vs * time, ..*p };
                shape.from_car(car.x + sin * speed * time, car.s + cos * speed * time, car.heading(), &there)
            };
            // Unless it only gets further away.
            [0.2, 0.4, 0.6, 0.2 + speed.abs() / 12.0].iter().any(|t| gap(*t) < 0.3) && gap(0.2) < gap(0.0) + 0.01
        })
}

/// How fast it can go along its way with all that moves about: what is as good as `cruise`, or slowly, or
/// not at all, whichever takes longest until something hits it.
fn room_to_go(w: &World, people: &[Body], shape: &Shape, way: &[Mark], at: usize, cruise: f32) -> f32 {
    let Some(round) = &w.putt else { return cruise };
    let (hole, ticks) = (round.map(), round.ticks(w.tick));
    let ball = w.ball;
    let rolls = ball.vel.x.hypot(ball.vel.s) > 0.3;
    let around: Vec<Body> = bodies(w, people).collect();
    if way.is_empty() || hole.movers.is_empty() && around.is_empty() && !rolls {
        return cruise;
    }
    let hit = |x: f32, s: f32, heading: f32, time: f32| {
        let y = hole.floor(x, s);
        let ((sin, cos), end) = (heading.sin_cos(), shape.half_length - shape.half_width);
        let movers = hole.movers.iter().any(|m| {
            let pose = m.pose(ticks + (time * TICK_RATE as f32) as u32);
            [-1.0, 0.0, 1.0].iter().any(|e| {
                let p = pose.local(Vec3 { x: x + sin * end * e, y: y + shape.height * 0.6, s: s + cos * end * e });
                let gap = ((p.x.abs() - m.half.x).max(0.0), (p.y.abs() - m.half.y - shape.height * 0.4).max(0.0), (p.s.abs() - m.half.s).max(0.0));
                gap.1 <= 0.0 && gap.0.hypot(gap.2) < shape.half_width + 0.35
            })
        });
        let cars = around.iter().any(|c| {
            let there = Body { x: c.x + c.vx * time, s: c.s + c.vs * time, ..*c };
            // Its way already leads round those that stand.
            let room = if c.vx.hypot(c.vs) > 1.0 { 0.3 } else { 0.0 };
            time < 1.5 && shape.from_car(x, s, heading, &there) < room
        });
        let own = rolls && time < 1.2 && shape.from_ball(x, s, heading, (ball.pos.x + ball.vel.x * time, ball.pos.s + ball.vel.s * time)) < 1.1;
        movers || cars || own
    };
    let mut best = (0.0, cruise);
    for speed in [cruise, 2.5, 0.0] {
        let (mut i, mut far, mut time) = (at as f32, w.car.speed.abs(), 0.0);
        while time < 2.6 {
            // It takes a while to get faster or slower.
            far += (speed.min(cruise) - far).clamp(-1.0, 0.7);
            let m = way[(i as usize).min(way.len() - 1)];
            if hit(m.x, m.s, m.heading, time) {
                break;
            }
            i += far * 0.15 / 0.5;
            time += 0.15;
        }
        if time > best.0 + 0.1 {
            best = (time, speed);
        }
    }
    best.1
}

#[cfg(test)]
mod tests;
