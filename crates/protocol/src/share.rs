//! What a player's world in a match and the server tell each other. The game uses this, and
//! so do the bots of the server: nobody can tell them apart by how they talk.

use std::collections::HashMap;

use sim::{Event, Life, Mode, Road, TICK_RATE, World};

use crate::{
    Ball, Body, Bump, CRASHED, Car, Damage, Foot, Haunt, Hit, Loose, News, Now, Phase, Play, Putted, Report, Room, Run, Shove, State, Wreck,
};

/// Steps between updates: 60 per second, and fewer while waiting on the grid.
const SEND_EVERY: u32 = TICK_RATE / 60;
const SEND_WAITING: u32 = TICK_RATE / 15;
/// Our ball flies by itself, so others need to hear about it less often.
const BALL_EVERY: u32 = TICK_RATE / 10;
/// In m/s. No shot is as fast, but a ball that is caught between a car and the wall springs from one to the other and gets
/// faster each time, until no server believes it.
const FASTEST_BALL: f32 = 225.0;
/// Give up on an answer after this long, on top of the round trip.
const NO_ANSWER: u32 = 2 * TICK_RATE;

/// Something of the server's that our own car touched.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Touched {
    Vehicle(u16),
    Ball(u8),
}

/// Lasts for one match.
#[derive(Default)]
pub struct Share {
    pub motion: Motion,
    last_sent: u32,
    /// Our ball as last sent, and whether to mention it soon.
    ball: Report,
    pub ball_news: bool,
    /// Hits by others on our ball that are in our world.
    taken: u16,
    /// Strokes and hits on the others' balls that are in our world.
    known: HashMap<u8, (u16, u16)>,
    /// What we touched and the server hasn't answered yet: mark and step. Until
    /// then, what it says about these is out of date.
    unanswered: HashMap<Touched, (u16, u32)>,
    /// Whose cars are solid for us, a bit for each place on the grid.
    solid: u8,
    /// The same for those whose connection is good enough to hit their ball in mini golf.
    quick: u8,
    /// The same for those who have a seat for us in their car.
    seats: u8,
    /// The last hole we said we are done with.
    putted: Option<Putted>,
}

impl Share {
    /// After a lost connection, when the server says anew how everything is.
    pub fn start_over(&mut self) {
        self.unanswered.clear();
        // What we said last about our ball may have been lost, also if it lies still since.
        (self.ball, self.ball_news) = (Report::default(), true);
        (self.solid, self.quick, self.seats) = (0, 0, 0);
    }

    /// Whether our car and ball can touch the ball of the player in this place on the grid, on the
    /// putting course.
    pub fn is_quick(&self, slot: u8) -> bool {
        self.quick.checked_shr(slot.into()).is_some_and(|b| b & 1 == 1)
    }

    /// Puts everybody's ball and car in their places on the tees of mini golf, once the world knows of the others.
    pub fn line_up(room: &Room, you: u8, world: &mut World) {
        // Whoever leaves stays in the list, so this never changes.
        let playing: Vec<_> = room.players.iter().filter(|p| p.playing).map(|p| (p.id, p.slot)).collect();
        let others: Vec<_> = playing.iter().copied().filter(|p| p.0 != you).collect();
        world.line_up(room.setup.row(playing.len()), room.setup.holes().0, &others);
    }

    /// What the room says about the match. In mini golf the server says when the next hole begins, and
    /// has the last word on the card. Call it before every step, or whenever anything changes.
    pub fn follow(&self, room: &Room, you: u8, world: &mut World) {
        if world.is_cut_up() {
            // `play` ends it at the very step. This is for whoever comes back when it is over.
            let Phase::Playing { deadline: Some(end), .. } = room.phase else { return };
            if world.tick >= end && world.phase == sim::Phase::Playing {
                world.phase = sim::Phase::Done;
            }
            return;
        }
        let putt = world.putt.is_some();
        for p in room.players.iter().filter(|p| p.playing && p.id != you) {
            world.set_hits(p.id, room.setup.balls && (!putt || self.is_quick(p.slot)));
        }
        let (Some(green), Some(round)) = (room.green, &mut world.putt) else { return };
        round.id = you;
        let hole = round.hole;
        world.go_to_hole(green.hole.into(), green.since);
        for p in room.players.iter().filter(|p| p.playing && p.id != you && usize::from(p.card.holes) > hole) {
            if world.guests.iter().any(|g| g.id == p.id && !g.watching) {
                world.guest_done(p.id, world.own(p.slot.into()));
            }
        }
        let card = room.players.iter().find(|p| p.id == you).map(|p| p.card);
        let (Some(round), Some(card)) = (&mut world.putt, card) else { return };
        let over = round.hole + usize::from(round.done);
        for hole in 0..over.min(card.holes.into()) {
            round.card[hole] = card.strokes[hole].into();
        }
        world.strokes = round.total();
    }

    /// What the server has to know when we are done with a hole.
    pub fn putted(&mut self, world: &World, events: &[Event], helped: bool) -> Option<Putted> {
        let done = events.iter().find_map(|e| match *e {
            Event::Sunk(hole, strokes) => Some((hole, strokes, true)),
            Event::GaveUp(hole) => Some((hole, sim::putt::MOST_STROKES, false)),
            _ => None,
        });
        let (hole, strokes, sunk) = done?;
        self.putted = Some(Putted { hole, strokes: strokes.min(255) as u8, tick: world.tick, sunk, helped });
        self.putted
    }

    /// The same again, if the server hasn't heard it.
    pub fn unheard(&self, room: &Room, you: u8) -> Option<Putted> {
        let holes = room.players.iter().find(|p| p.id == you)?.card.holes;
        self.putted.filter(|p| room.green.is_some_and(|g| g.hole == p.hole) && holes <= p.hole)
    }

    /// Whether our car can touch the one of the player in this place on the grid.
    pub fn is_solid(&self, slot: u8) -> bool {
        self.solid.checked_shr(slot.into()).is_some_and(|b| b & 1 == 1)
    }

    /// Whether we can sit in the car of the player in this place on the grid.
    pub fn has_seat(&self, slot: u8) -> bool {
        self.seats.checked_shr(slot.into()).is_some_and(|b| b & 1 == 1)
    }

    /// Whether to believe news about something we may have touched since.
    fn believes(&self, about: Touched) -> bool {
        !self.unanswered.contains_key(&about)
    }

    /// Whether we heard about a car recently enough to run into it, so many steps ago.
    pub fn is_certain(late: f64) -> bool {
        late < (TICK_RATE * 7 / 20) as f64
    }

    /// Changes our world to match. False if it is about a step we haven't reached.
    pub fn settle(&mut self, news: &News, you: u8, world: &mut World) -> bool {
        let latest = news.balls.iter().map(|b| b.1.tick).max().unwrap_or(0).max(news.tick);
        if latest > world.tick && latest - world.tick < TICK_RATE {
            return false;
        }
        (self.solid, self.quick, self.seats) = (news.solid, news.quick, news.seats);
        for bump in &news.bumps {
            world.shoved_by(bump.with, bump.tick, bump.push());
        }
        if let (Some(pursuit), Some(chase)) = (&news.pursuit, &world.chase) {
            world.hear_of_chase(pursuit.chase(chase.robber));
        }
        let ago = |tick: u32| world.tick.saturating_sub(tick);
        let (now, tick) = (ago(news.tick), world.tick);
        self.unanswered.retain(|_, (mark, at)| {
            (mark.wrapping_sub(news.heard) as i16) > 0 && tick - *at < NO_ANSWER + world.patience
        });
        for m in &news.moves {
            if !self.believes(Touched::Vehicle(m.vehicle)) {
                continue;
            }
            match m.now {
                Now::Loose(loose) => {
                    if let Some(state) = loose.heard(m.vehicle, world) {
                        world.settle(state, now.saturating_add(m.ago));
                    }
                }
                Now::Rails(start) => {
                    if let Some(index) = world.tagged(m.vehicle) {
                        world.rail(index as u32, start.saturating_sub(i64::from(world.base()) * sim::UNITS));
                    }
                }
                Now::Driven => world.drive_off(m.vehicle as u32),
            }
        }
        // Nothing about a hole that is over.
        let since = world.putt.filter(|r| r.hole > 0).map_or(0, |r| r.since);
        for &(owner, report) in news.balls.iter().filter(|b| b.1.tick >= since) {
            let steps = world.tick.saturating_sub(report.tick);
            if owner == you {
                if (report.number.wrapping_sub(self.taken) as i16) > 0 {
                    self.taken = report.number;
                    self.ball_news = true;
                    world.settle_ball(report.ball.into(), steps);
                }
            } else if self.believes(Touched::Ball(owner)) {
                self.known.insert(owner, (report.number, report.strokes));
                world.settle_guest(owner, report.ball.into(), steps);
            }
        }
        true
    }

    /// Whether this is the step at which time is up in Cut Up. The server has to hear of it, or the
    /// points since the news before are lost.
    pub fn is_last(world: &World, end: Option<u32>) -> bool {
        world.is_cut_up() && end == Some(world.tick)
    }

    /// Our own news, if it is time for some.
    /// `mark` counts our shoves and hits, over all matches. `end` is when time is up.
    pub fn play(&mut self, world: &mut World, mark: &mut u16, signals: u8, hit: bool, end: Option<u32>) -> Option<Play> {
        let v = &mut world.ball.vel;
        let share = FASTEST_BALL / (v.x * v.x + v.y * v.y + v.s * v.s).sqrt().max(FASTEST_BALL);
        if share < 1.0 {
            (v.x, v.y, v.s) = (v.x * share, v.y * share, v.s * share);
        }
        let last = Self::is_last(world, end);
        let every = if world.tick < sim::GO_TICK { SEND_WAITING } else { SEND_EVERY };
        // The first touch goes out at once.
        let fresh = |t: Touched| self.unanswered.get(&t).is_none_or(|u| world.tick - u.1 > TICK_RATE / 10);
        let urgent = hit
            || last
            || !world.rivals.knocks.is_empty()
            || world.shoved.iter().any(|&v| fresh(Touched::Vehicle(world.tag(v as usize))))
            || world.struck.iter().any(|&id| fresh(Touched::Ball(id)));
        if world.tick - self.last_sent < every && !urgent {
            return None;
        }
        self.last_sent = world.tick;
        let tick = world.tick;
        let mut touch = |about: Touched| {
            *mark = mark.wrapping_add(1);
            self.unanswered.insert(about, (*mark, tick));
            *mark
        };
        let mut shoves = Vec::new();
        for v in std::mem::take(&mut world.shoved) {
            if let Some(l) = world.loose_at(v as usize) {
                let (vehicle, loose) = Loose::told(l, world);
                let mark = touch(Touched::Vehicle(vehicle));
                shoves.push(Shove { mark, tick, vehicle, loose });
            }
        }
        let mut hits = Vec::new();
        for owner in std::mem::take(&mut world.struck) {
            if let Some(guest) = world.guests.iter().find(|g| g.id == owner) {
                let (number, strokes) = self.known.get(&owner).copied().unwrap_or_default();
                let report = Report { tick, number, strokes, ball: Ball::of(&guest.ball) };
                hits.push(Hit { mark: touch(Touched::Ball(owner)), owner, report });
            }
        }
        let bumps = std::mem::take(&mut world.rivals.knocks);
        let bumps = bumps.iter().map(|knock| {
            *mark = mark.wrapping_add(1);
            (*mark, Bump::of(knock))
        });
        let bumps = bumps.collect();
        let report = Report {
            tick,
            number: self.taken,
            strokes: world.strokes.min(u16::MAX as u32) as u16,
            ball: Ball::of(&world.ball),
        };
        let due = self.ball_news || hit || tick - self.ball.tick >= BALL_EVERY;
        let new = (report.ball, report.number, report.strokes)
            != (self.ball.ball, self.ball.number, self.ball.strokes);
        let ball = (world.mode == Mode::Golf && !report.ball.teed && due && new).then_some(report);
        if let Some(ball) = ball {
            (self.ball, self.ball_news) = (ball, false);
        }
        let state = Some(self.motion.state(world, signals));
        if last {
            // A run that is still going counts as it is, and not a meter more: frames go on for some steps.
            world.phase = sim::Phase::Done;
        }
        Some(Play { seen: 0, state, ball, shoves, hits, bumps })
    }
}

/// Measures how our own car is moving, for others to guess with.
#[derive(Default)]
pub struct Motion {
    last: Option<(f32, f32)>,
    turn: f32,
    accel: f32,
    /// Where our player looks. Bots look ahead.
    pub gaze: crate::Gaze,
}

impl Motion {
    /// Call after every step.
    pub fn step(&mut self, car: &sim::Car, road: Road) {
        // Counted forwards, also for a car that slides backwards.
        let way = car.speed.signum();
        let toward = if way < 0.0 { car.yaw + std::f32::consts::PI } else { car.yaw };
        let Some((speed, before)) = self.last.replace((car.speed.abs(), toward)) else { return };
        let bend = road.curvature(car.s);
        let along = car.velocity_s() / (1.0 - bend * car.x);
        let accel = (car.speed.abs() - speed) * way / sim::DT;
        let turn = sim::wrap(toward - before) / sim::DT + bend * along;
        if accel.abs() > 60.0 || turn.abs() > 8.0 {
            // A collision or a fresh start is over at once.
            (self.turn, self.accel) = (0.0, 0.0);
            return;
        }
        // Over about a twentieth of a second.
        let share = sim::DT * 20.0;
        self.accel += (accel - self.accel) * share;
        self.turn += (turn - self.turn) * share;
    }

    pub fn state(&self, w: &sim::World, signals: u8) -> State {
        let damage = Damage(w.car.damage);
        let run = w.cut.map_or(Run::default(), |run| Run { number: run.number, points: w.points() });
        let state = |body| State { tick: w.tick, ride: w.ride as u16, damage, deaths: w.deaths, run, gaze: self.gaze, body };
        if let Some(walker) = &w.foot {
            // A car that comes by may have pushed them into the barrier, which only the next step puts right.
            let foot = Foot::of(&sim::Walker { x: w.road.keep_in(walker.x, walker.s, 0.0), ..*walker });
            return state(match w.life {
                Life::Alive => Body::OnFoot(foot),
                Life::Dying(_) => {
                    let wreck = w.vehicle(w.ride as usize).map_or(Wreck::default(), |b| Wreck::of(&b));
                    let loose = w.loose_at(w.ride as usize).filter(|_| w.road.tumbles());
                    let wreck = Wreck { air: loose.and_then(|l| Loose::of(l).air), ..wreck };
                    Body::Dying(foot, wreck)
                }
                Life::Ghost { since, on } => Body::Ghost(Haunt { foot, since, on: on.map(|v| v as u16) }),
            });
        }
        // A finished player's world stands still.
        let done = w.phase == sim::Phase::Done;
        let (mut turn, mut accel) = (self.turn, self.accel);
        let leaning = w.is_leaning();
        if leaning {
            // Straight on along the road. If both games guessed ahead how the other one gives way,
            // each would give way to that in turn, and the cars would tremble.
            let bend = w.road.curvature(w.car.s);
            turn = bend * w.car.velocity_s() / (1.0 - bend * w.car.x);
            accel = 0.0;
        }
        let mut car = Car::of(&w.car, turn, accel);
        car.s += w.base() * 100;
        if leaning {
            car.spin = car.turn;
        }
        if done {
            (car.speed, car.turn, car.spin, car.accel, car.flags) = (0, 0, 0, 0, 0);
        }
        if w.crashed > 0.0 || done && w.is_cut_up() {
            car.flags |= CRASHED;
        }
        car.flags |= signals;
        state(Body::Driving(car))
    }
}
