//! Punches, and drivers who mind that their car was taken. Whoever is hit falls over and gets up
//! again, and that is all it does.
//!
//! In a match everybody has their own angry drivers, as those only go after whoever robbed them.
//! Other players hear of a punch the way they hear of a shove, see `World::shoved_by`.

use crate::*;

/// How long a punch takes, when it lands, and how far away (m), from middle to middle.
pub const PUNCH_SECONDS: f32 = 0.42;
const LANDS_AT: f32 = 0.13;
const ARM: f32 = 1.35;
/// Share of it that has to be straight ahead.
const AIM: f32 = 0.35;
/// How fast it sends somebody off, away and up, in m/s.
const SENDS: (f32, f32) = (4.2, 2.7);
/// The same for the ball. Far less than any car does.
const SENDS_BALL: (f32, f32) = (11.0, 3.5);
/// What a punch tells other games, in tonnes times m/s.
const FORCE: f32 = 0.4;
/// Nobody is further away than this when they are hit, as a server sees it with some delay, and nobody hits more often.
pub const PUNCH_REACH: f32 = 4.0;
pub const PUNCH_EVERY: u32 = (PUNCH_SECONDS * 0.8 * TICK_RATE as f32) as u32;

/// Seconds until a driver who was thrown out is back on their feet.
const DAZED: f32 = 3.6;
/// They get tired of it after this long, or this far away.
const TEMPER: f32 = 16.0;
const FAR: f32 = 55.0;
/// How fast they come, as a share of running: quicker than a jog, slower than a sprint.
const HASTE: f32 = 0.78;
/// They stay where they are for this long, and aren't kept for longer.
const LEAVES: f32 = 40.0;
/// Seconds at the door of a car that stands until they have pulled the thief out.
const PULLS: f32 = 1.1;
/// Never more of them than this.
const MOST: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// Wants no trouble.
    Scared,
    /// Wants their car back, or at least to hit somebody.
    Angry,
    /// Has had enough.
    Done,
}

/// A driver whose car the player took.
#[derive(Clone, Copy, Debug)]
pub struct Foe {
    pub vehicle: u32,
    pub walker: Walker,
    pub mood: Mood,
    /// Seconds since they were thrown out.
    pub since: f32,
    /// Seconds that they have had hold of the player's door.
    pub pulls: f32,
    /// How often they were knocked down.
    downs: u8,
    /// Until the next punch.
    rest: f32,
}

impl Foe {
    /// Whether the driver of this one gets away on their feet and wants no trouble. Everybody
    /// has to say the same.
    pub fn runs(vehicle: u32) -> bool {
        (vehicle.wrapping_mul(0x2c1b_3c6d) >> 13) % 5 < 2
    }

    /// Whether they are on their feet by now. Until then it is only for show where they are.
    pub fn is_up(&self) -> bool {
        self.since >= if Self::runs(self.vehicle) { 1.6 } else { DAZED }
    }
}

impl Walker {
    /// Somebody hits them from `(x, s)`.
    pub(crate) fn floor(&mut self, x: f32, s: f32) {
        let (dx, ds) = (self.x - x, self.s - s);
        let far = dx.long_side(ds);
        let n = if far > 0.05 { (dx / far, ds / far) } else { (self.yaw.sine(), self.yaw.cosine()) };
        self.knock(n.0 * SENDS.0, n.1 * SENDS.0, SENDS.1);
    }

    /// Whether a punch lands on something there.
    fn hits(&self, x: f32, y: f32, s: f32, room: f32) -> bool {
        let (dx, ds) = (x - self.x, s - self.s);
        let far = dx.long_side(ds);
        let ahead = dx * self.yaw.sine() + ds * self.yaw.cosine();
        far < ARM + room && (y - self.y).abs() < 1.3 && ahead > far * AIM - 0.1
    }
}

impl World {
    /// Whether fists do anything here. The putting course is for putting, and a meet for talking.
    pub fn has_fists(&self) -> bool {
        self.putt.is_none() && !self.is_downhill() && !self.is_cut_up() && !self.is_meet()
    }

    /// Carries on with a punch, `t` seconds after it began.
    pub(crate) fn punch(&mut self, t: f32, w: &mut Walker, events: &mut Vec<Event>) {
        w.act = if t + DT < PUNCH_SECONDS { Act::Punching(t + DT) } else { Act::Free };
        if t >= LANDS_AT || t + DT < LANDS_AT {
            return;
        }
        let mut landed = false;
        for foe in self.foes.iter_mut().filter(|f| f.is_up() && matches!(f.walker.act, Act::Free | Act::Punching(_))) {
            if !landed && w.hits(foe.walker.x, foe.walker.y, foe.walker.s, 0.0) {
                foe.walker.floor(w.x, w.s);
                foe.downs += 1;
                // Once makes anybody angry, and twice nobody any more.
                foe.mood = if foe.downs > 1 { Mood::Scared } else { Mood::Angry };
                (foe.since, foe.pulls) = (DAZED, 0.0);
                landed = true;
            }
        }
        for (id, them) in &self.people {
            let stands = !matches!(them.act, Act::Tumbling(_) | Act::Rising(_));
            if !landed && stands && w.hits(them.x, them.y, them.s, 0.3) {
                let (dx, ds) = (them.x - w.x, them.s - w.s);
                let far = dx.long_side(ds).max(0.1);
                self.rivals.knocks.push(Knock { tick: self.tick, on: *id, push: (dx / far * FORCE, ds / far * FORCE) });
                landed = true;
            }
        }
        if !landed && self.mode == Mode::Golf && self.phase == Phase::Playing {
            let ball = self.ball.pos;
            if w.hits(ball.x, ball.y, ball.s, 0.4) && self.stroke_cooldown <= 0.0 {
                // The way they face, so that one can aim.
                let (sin, cos) = w.yaw.sine_cosine();
                self.ball.vel = Vec3 { x: sin * SENDS_BALL.0, y: SENDS_BALL.1, s: cos * SENDS_BALL.0 };
                (self.ball.curl, self.ball.teed) = (0.0, false);
                self.strokes += 1;
                self.stroke_cooldown = STROKE_EVERY;
                events.push(Event::Hit(SENDS_BALL.0));
                landed = true;
            }
        }
        events.push(Event::Punched(landed));
    }

    /// The player on foot gets one from somebody at `(x, s)`.
    pub(crate) fn take_punch(&mut self, x: f32, s: f32, events: &mut Vec<Event>) {
        let Some(mut w) = self.foot.filter(|w| self.life == Life::Alive && w.safe <= 0.0) else { return };
        if matches!(w.act, Act::Tumbling(_) | Act::Rising(_)) || !self.has_fists() {
            return;
        }
        if let Act::Entering(vehicle, _) = w.act {
            self.let_be(vehicle, self.me);
        }
        w.floor(x, s);
        (w.safe, w.robbing) = (0.6, false);
        self.foot = Some(w);
        events.push(Event::Floored);
    }

    /// The player just threw this one's driver out.
    pub(crate) fn enrage(&mut self, vehicle: u32) {
        let (Some(b), Some(me)) = (self.vehicle(vehicle as usize), self.foot) else { return };
        if !self.has_fists() {
            return;
        }
        let side = if me.from(&b).0 < 0.0 { -1.0 } else { 1.0 };
        let (x, s) = door(self.traffic.vehicles[vehicle as usize].kind, &b, side);
        let x = self.road.keep_in(x + side * 1.6, s, 0.4);
        self.foes.retain(|f| f.vehicle != vehicle);
        if self.foes.len() >= MOST {
            self.foes.remove(0);
        }
        let mood = if Foe::runs(vehicle) { Mood::Scared } else { Mood::Angry };
        let walker = Walker { y: self.ground(x, s), ..Walker::at(x, s, 0.0) };
        self.foes.push(Foe { vehicle, walker, mood, since: 0.0, pulls: 0.0, downs: 0, rest: 0.0 });
    }

    /// One step of everybody who was robbed.
    pub(crate) fn mind_foes(&mut self, events: &mut Vec<Event>) {
        if self.foes.is_empty() {
            return;
        }
        let mut all = std::mem::take(&mut self.foes);
        for foe in &mut all {
            self.mind_foe(foe, events);
        }
        all.retain(|f| f.since < LEAVES && (f.walker.s - self.car.s).abs() < 300.0);
        self.foes = all;
    }

    fn mind_foe(&mut self, foe: &mut Foe, events: &mut Vec<Event>) {
        foe.since += DT;
        foe.rest = (foe.rest - DT).max(0.0);
        let w = &mut foe.walker;
        w.safe = (w.safe - DT).max(0.0);
        if foe.since < DAZED && !(Foe::runs(foe.vehicle) && foe.since > 1.6) {
            return;
        }
        let ground = self.ground(w.x, w.s);
        // Where the player is, and whether they sit behind a wheel.
        let (x, s) = (self.car.x, self.car.s);
        let (dx, ds) = (x - w.x, s - w.s);
        let far = dx.long_side(ds).max(0.01);
        let alive = self.life == Life::Alive && self.phase == Phase::Playing && self.crashed <= 0.0;
        if foe.mood == Mood::Angry && (foe.since > DAZED + TEMPER || far > FAR || !alive) {
            foe.mood = Mood::Done;
        }
        let slow = self.car.speed.abs() < SLOW_ENOUGH * 0.6;
        let body = self.car.body();
        match w.act {
            Act::Free => {
                let edge = (HALF_ROAD - 0.7).signed_like(w.x);
                let (walk, near) = match foe.mood {
                    Mood::Angry if self.foot.is_some() => ((dx / far * HASTE, ds / far * HASTE), far < 1.0),
                    Mood::Angry => ((dx / far * HASTE, ds / far * HASTE), w.gap(&body) < 0.7),
                    Mood::Scared if (edge - w.x).abs() > 0.4 => (((edge - w.x).clamp(-0.4, 0.4), -0.35), false),
                    Mood::Done if (edge - w.x).abs() > 0.4 => (((edge - w.x).clamp(-0.2, 0.2), 0.05), false),
                    Mood::Scared | Mood::Done => ((0.0, 0.0), false),
                };
                let walk = if near { (0.0, 0.0) } else { walk };
                w.stride(Input { walk, run: true, ..Input::default() }, ground);
                if near {
                    w.yaw = dx.angle_over(ds);
                }
                let sits = self.foot.is_none();
                foe.pulls = if near && sits && slow { foe.pulls + DT } else { 0.0 };
                let up = self.foot.is_some_and(|p| p.safe <= 0.0 && !matches!(p.act, Act::Tumbling(_) | Act::Rising(_)));
                if near && !sits && up && foe.rest <= 0.0 {
                    w.act = Act::Punching(0.0);
                    foe.rest = 1.4;
                } else if foe.pulls > PULLS && self.invulnerable <= 0.0 {
                    foe.mood = Mood::Done;
                    self.get_out(events);
                    let from = (w.x, w.s);
                    if let Some(p) = &mut self.foot {
                        p.safe = 0.0;
                    }
                    self.take_punch(from.0, from.1, events);
                }
            }
            Act::Punching(t) => {
                w.act = if t + DT < PUNCH_SECONDS { Act::Punching(t + DT) } else { Act::Free };
                w.stride(Input::default(), ground);
                if t < LANDS_AT && t + DT >= LANDS_AT {
                    let hit = self.foot.is_some_and(|p| w.hits(p.x, p.y, p.s, 0.0));
                    let from = (w.x, w.s);
                    events.push(Event::Punched(hit));
                    if hit {
                        // That was for the car.
                        foe.mood = Mood::Done;
                        self.take_punch(from.0, from.1, events);
                    }
                }
            }
            Act::Tumbling(_) => w.roll_on(ground, true),
            Act::Rising(t) => w.act = if t + DT < foot::RISE_SECONDS { Act::Rising(t + DT) } else { Act::Free },
            Act::Leaving(_) | Act::Entering(..) => w.act = Act::Free,
        }
        w.go(self.road, self.traffic.hole);
        // Whatever comes along.
        let ground = self.ground(w.x, w.s);
        let mine = self.foot.is_none().then_some((body, 1.4));
        let near = self.near.iter().filter_map(|&i| Some((self.vehicle(i as usize)?, self.traffic.vehicles[i as usize].kind.size().1)));
        for (b, height) in near.chain(mine) {
            if (b.s - w.s).abs() > b.half_length + 2.0 || matches!(w.act, Act::Tumbling(_) | Act::Rising(_)) {
                continue;
            }
            let mut after = Walker { y: w.y - ground, ..*w };
            after.meet(&Body { y: b.y - ground, ..b }, height);
            *w = Walker { y: w.y, ..after };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody on foot in the middle of an empty road.
    fn walker(mode: Mode) -> World {
        out_of(World::with_mode(1, 100_000.0, mode))
    }

    /// The same world, once its player has tried to get out.
    fn out_of(mut w: World) -> World {
        while w.phase != Phase::Playing {
            w.step(Input::default(), &mut Vec::new());
        }
        w.invulnerable = 0.0;
        w.step(Input { door: true, ..Input::default() }, &mut Vec::new());
        for _ in 0..2 * TICK_RATE {
            w.step(Input::default(), &mut Vec::new());
        }
        w
    }

    #[test]
    fn whoever_is_robbed_comes_after_the_thief_until_they_are_down_twice() {
        let mut w = walker(Mode::Race);
        let me = w.foot.unwrap();
        let angry = (0..).find(|v| !Foe::runs(*v)).unwrap();
        let there = Walker::at(me.x, me.s + 12.0, 0.0);
        w.foes.push(Foe { vehicle: angry, walker: there, mood: Mood::Angry, since: DAZED, pulls: 0.0, downs: 0, rest: 0.0 });
        let mut events = Vec::new();
        for _ in 0..5 * TICK_RATE {
            w.step(Input::default(), &mut events);
        }
        assert!(events.contains(&Event::Floored), "they never got there");
        // They have had their way. Whoever hits back starts it all over.
        for down in 1..=2 {
            for _ in 0..3 * TICK_RATE {
                w.step(Input::default(), &mut Vec::new());
            }
            while w.foot.unwrap().act != Act::Free {
                w.step(Input::default(), &mut Vec::new());
            }
            let me = w.foot.unwrap();
            w.foes[0].walker = Walker::at(me.x + me.yaw.sine(), me.s + me.yaw.cosine(), 0.0);
            w.step(Input { punch: true, ..Input::default() }, &mut Vec::new());
            for _ in 0..TICK_RATE / 4 {
                w.step(Input::default(), &mut Vec::new());
            }
            assert!(matches!(w.foes[0].walker.act, Act::Tumbling(_)), "{:?}", w.foes[0]);
            assert_eq!(w.foes[0].mood, if down == 1 { Mood::Angry } else { Mood::Scared });
        }
    }

    #[test]
    fn a_press_is_one_punch_and_nobody_stops_walking_for_it() {
        let mut w = walker(Mode::Race);
        let mut input = Input { punch: true, walk: (0.0, 1.0), ..Input::default() };
        let (mut events, begins) = (Vec::new(), w.foot.unwrap().s);
        for _ in 0..2 * TICK_RATE {
            w.step(input, &mut events);
            input = input.spent();
        }
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Punched(_))).count(), 1);
        assert!(w.foot.unwrap().s - begins > 4.0, "{:?}", w.foot);
    }

    #[test]
    fn every_course_lets_people_out_and_use_their_fists_or_does_not() {
        for road in Road::ALL.into_iter().chain([Road::PuttPalace, Road::CutUp, Road::Downhill, Road::CarMeet, Road::Casino, Road::DriveIn, Road::Rooftop, Road::FinalApproach]) {
            for (mode, chase) in [(Mode::Golf, false), (Mode::Race, false), (Mode::Race, true)] {
                let (walks, fights) = match road {
                    Road::CutUp | Road::Downhill if mode == Mode::Race && !chase => (false, false),
                    Road::PuttPalace if mode == Mode::Golf => (true, false),
                    Road::CarMeet | Road::Casino | Road::DriveIn | Road::Rooftop if mode == Mode::Race && !chase => (true, false),
                    // There is no such round.
                    Road::CutUp | Road::Downhill | Road::PuttPalace | Road::CarMeet | Road::Casino | Road::DriveIn | Road::Rooftop => continue,
                    _ => (true, true),
                };
                let w = World::with_mode(1, 100_000.0, mode).with_road(road);
                let mut w = out_of(if chase { w.with_chase(0) } else { w });
                assert_eq!(w.foot.is_some(), walks, "{road:?} {mode:?} {chase}");
                let mut events = Vec::new();
                w.step(Input { punch: true, ..Input::default() }, &mut events);
                for _ in 0..TICK_RATE / 2 {
                    w.step(Input::default(), &mut events);
                }
                assert_eq!(events.iter().any(|e| matches!(e, Event::Punched(_))), fights, "{road:?} {mode:?} {chase}");
            }
        }
    }

    #[test]
    fn a_punched_ball_costs_a_stroke() {
        let mut w = walker(Mode::Golf);
        let me = w.foot.unwrap();
        w.ball.pos = Vec3 { x: me.x + me.yaw.sine(), y: w.ball.pos.y, s: me.s + me.yaw.cosine() };
        let (before, from) = (w.strokes, w.ball.pos.s);
        w.step(Input { punch: true, ..Input::default() }, &mut Vec::new());
        for _ in 0..TICK_RATE {
            w.step(Input::default(), &mut Vec::new());
        }
        assert_eq!(w.strokes, before + 1);
        assert!((w.ball.pos.s - from).abs() > 5.0);
    }
}
