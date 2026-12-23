//! Walks along at Putt Palace and says what there is to hear, and where. It watches the balls, ours and those of the
//! others in the same way: a ball that suddenly rolls another way has met something, and what that was is where it lies.
//! So the rules needn't report anything, and what comes over the network sounds as what happens here.

use std::f32::consts::{PI, TAU};

use sim::{
    BALL_RADIUS, Ball, Event, Phase, TICK_RATE, Vec3, World,
    putt::{CUP_RADIUS, HOLES, Hole, Motion, Mover, Rise, Spot},
};

use super::{
    dsp::{Noise, finite, smoothstep},
    green::{BALLS, Green, Rolling, WORKS, Water, Work},
    putt::{self as sounds, Stuff},
    shots::Shot,
};
use crate::palace::{Marvel, Wonder};

/// Everything it needs to know of a frame.
pub struct Scene<'a> {
    pub world: &'a World,
    /// The cars of the others: which ball is theirs, and where they are.
    pub cars: &'a [(u8, Vec3)],
    /// Where we listen from, and which way is to the right.
    pub ear: Spot,
    pub right: Spot,
    /// How high the water stands on this hole, if any does.
    pub tide: Option<f32>,
    /// The scorecard is on the screen.
    pub card: bool,
    /// The match is over, and whether we won it.
    pub won: Option<bool>,
    pub dt: f32,
}

/// Our own ball.
const OURS: u8 = u8::MAX;
/// A sudden change of speed that felt and slopes don't make, in m/s.
const SUDDEN: f32 = 0.8;
/// Seconds until the same ball may knock again, and until anything of a kind may be heard again.
const BALL_REST: f32 = 0.07;
const KNOCK_REST: f32 = 0.05;
const CUP_REST: f32 = 0.028;
/// Seconds until the tune, at the latest, if a ball won't lie still in the cup.
const PATIENCE: f32 = 1.2;

/// How glad the guests are about a ball that is in, 0..1. Counts holes from 0. They show it too, see `palace/crowd.rs`.
pub fn gladness(hole: u8, strokes: u32) -> f32 {
    let par = sim::putt::holes()[usize::from(hole) % HOLES].par;
    let cheer = match strokes {
        1 => 1.0,
        n if n < par => 0.42 + 0.12 * (par - n) as f32,
        n if n == par => 0.20,
        _ => 0.07,
    };
    if usize::from(hole) + 1 == HOLES { cheer.max(0.6) } else { cheer }
}
const WONDER_REST: f32 = 2.5;
/// Seconds from one line on the scorecard to the next.
const SCRIBBLE: f32 = 0.11;

/// What it remembers of a ball.
#[derive(Clone, Copy)]
struct Watched {
    id: u8,
    ball: Ball,
    rest: f32,
    /// Seconds in the air, and the fastest it came down meanwhile.
    air: f32,
    fall: f32,
    /// On its way into a pit, from here.
    falling: Option<Spot>,
    holed: bool,
    under: bool,
    /// Seconds along the rim of the cup, and whether it has gone down into it.
    rim: f32,
    inside: bool,
    /// It has been on the bottom of it.
    landed: bool,
    /// Which side of the cup it knocked against last.
    high: bool,
}

/// The slot machine while its reels turn.
struct Slot {
    at: Spot,
    turning: u8,
    /// Seconds until the next click, and since they began.
    click: f32,
    since: f32,
}

/// What a ball is worth, once it lies still.
struct Reward {
    shots: Vec<Shot>,
    cheer: f32,
    /// Seconds until then, at the least, and those since it dropped.
    least: f32,
    since: f32,
}

/// The water that comes and goes.
#[derive(Clone, Copy)]
struct Tide {
    level: f32,
    /// The lowest and the highest that it was seen, and how fast it changes, in m/s.
    low: f32,
    high: f32,
    flow: f32,
}

#[derive(Default)]
pub struct Caddie {
    balls: Vec<Watched>,
    /// Which hole that was, and how many steps into it.
    hole: Option<usize>,
    ticks: u32,
    /// The step of the world, to notice a new round.
    tick: u32,
    knocks: f32,
    clacks: f32,
    sighs: f32,
    /// What of the scenery was heard a moment ago, and for how long it has to be quiet.
    wonders: Vec<(Marvel, f32)>,
    slot: Option<Slot>,
    tide: Option<Tide>,
    /// Who is in the water, as `OURS` or their number and whether it is their car, and seconds until it splashes again.
    wet: Vec<(u8, bool, f32)>,
    /// Seconds until a gull has something to say.
    gull: f32,
    cheer: f32,
    reward: Option<Reward>,
    /// Our car is on its way down.
    sinking: bool,
    /// Whose cars stand on their noses in the cup.
    stuck: Vec<u8>,
    hurry: u32,
    card: bool,
    won: Option<bool>,
    /// Sounds that come later, and in how many seconds.
    later: Vec<(f32, Shot)>,
}

/// How a place sounds from where we are: to which side it is, and how much is left of it when half of it is gone after so
/// many meters.
fn place(scene: &Scene, x: f32, s: f32, half: f32) -> (f32, f32) {
    let (dx, ds) = (finite(x - scene.ear.0), finite(s - scene.ear.1));
    let away = dx.hypot(ds);
    // Never on one side alone, or it would be in the ear and not in the park.
    let side = (dx * scene.right.0 + ds * scene.right.1) / (away + 5.0) * 0.8;
    (side.clamp(-0.8, 0.8), 1.0 / (1.0 + away / half))
}

fn speed(b: &Ball) -> f32 {
    b.vel.x.hypot(b.vel.s)
}

fn far(a: Vec3, b: Vec3) -> f32 {
    (a.x - b.x).hypot(a.s - b.s)
}

/// How far a place is from a line, across the ground.
fn off(a: Spot, b: Spot, p: Vec3) -> f32 {
    let (dx, ds) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.x - a.0) * dx + (p.s - a.1) * ds) / (dx * dx + ds * ds)).clamp(0.0, 1.0);
    (p.x - a.0 - dx * t).hypot(p.s - a.1 - ds * t)
}

fn off_mover(m: &Mover, ticks: u32, p: Vec3) -> f32 {
    let p = m.pose(ticks).local(p);
    let out = |a: f32, half: f32| (a.abs() - half).max(0.0);
    out(p.x, m.half.x).hypot(out(p.y, m.half.y)).hypot(out(p.s, m.half.s))
}

/// What a ball just knocked against, if there is anything as near as that.
fn met(hole: &Hole, ticks: u32, p: Vec3) -> Option<Stuff> {
    let movers = hole.movers.iter().filter(|m| off_mover(m, ticks, p) < BALL_RADIUS + 0.5).map(|m| match m.motion {
        Motion::Mill { .. } => Stuff::Blade,
        Motion::Slide { .. } => Stuff::Die,
        Motion::Lift { .. } => Stuff::Gate,
        Motion::Sweep { .. } => Stuff::Pencil,
    });
    let inside = hole.roofs.iter().any(|r| r.area.has(p.x, p.s) && p.y < r.under);
    let walls = hole.walls.iter().map(|w| (w.a, w.b, if inside { Stuff::Tunnel } else if w.height > 3.0 { Stuff::Brick } else { Stuff::Board }));
    let cliffs = hole.cliffs.iter().map(|c| (c.a, c.b, Stuff::Brick));
    let near = walls.chain(cliffs).map(|(a, b, stuff)| (off(a, b, p), stuff)).filter(|(away, _)| *away < BALL_RADIUS + 0.75);
    movers.into_iter().next().or(near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, stuff)| stuff))
}

impl Caddie {
    /// Nothing is played, or nobody is there to hear it.
    pub fn rest(&mut self) {
        if self.hole.is_some() {
            *self = Self::default();
        }
    }

    /// Looks at one frame. Says what goes on for longer, and puts what is over quickly into `out`.
    pub fn listen(&mut self, scene: &Scene, events: &[Event], wonders: &[Wonder], rng: &mut Noise, out: &mut Vec<Shot>) -> Green {
        let w = scene.world;
        let Some(round) = &w.putt else {
            self.rest();
            return Green::default();
        };
        if w.tick < self.tick {
            *self = Self::default();
        }
        self.tick = w.tick;
        let (hole, ticks, dt) = (round.map(), round.ticks(w.tick), scene.dt);
        let fresh = self.hole != Some(round.hole);
        if fresh {
            if self.hole.is_none() {
                self.gull = 4.0;
            }
            (self.hole, self.ticks, self.sinking, self.hurry) = (Some(round.hole), ticks, false, 0);
            self.balls.clear();
            self.stuck.clear();
            self.wet.clear();
            self.tide = None;
            self.reward = None;
        }
        for rest in [&mut self.knocks, &mut self.clacks, &mut self.sighs] {
            *rest -= dt;
        }
        self.wonders.iter_mut().for_each(|w| w.1 -= dt);
        self.wonders.retain(|w| w.1 > 0.0);
        self.cheer *= (-dt / 1.5).exp();
        let mut i = 0;
        while i < self.later.len() {
            self.later[i].0 -= dt;
            if self.later[i].0 <= 0.0 { out.push(self.later.swap_remove(i).1) } else { i += 1 }
        }

        self.tell(events, rng, out);
        let mut green = Green { balls: self.watch(scene, hole, ticks, events, rng, out), ..Green::default() };
        green.works = self.machines(scene, hole, ticks, rng, out);
        green.water = self.water(scene, hole, rng, out);
        self.pay(dt, out);
        self.car(scene, hole, events, rng, out);
        self.clock(scene, out);
        self.paper(scene, out);
        for wonder in wonders {
            self.wonder(scene, wonder, rng, out);
        }
        if let Some(work) = green.works.last_mut() {
            self.reels(scene, work, rng, out);
        }

        // The hours of `palace::look`: the gulls go to sleep, and the crickets wake up.
        let hour = round.hole as f32 / (HOLES - 1) as f32;
        green.crickets = smoothstep(0.42, 0.80, hour);
        let sea = place(scene, scene.ear.0 - 60.0, scene.ear.1, 60.0).0;
        green.sea = -sea / 0.8;
        self.gull -= dt;
        if self.gull <= 0.0 {
            self.gull = rng.range(9.0, 21.0);
            let near = rng.range(0.35, 1.0) * (1.0 - smoothstep(0.5, 0.85, hour));
            if near > 0.05 {
                out.extend(sounds::gull(rng).map(|s| s.vary(rng, 0.0).placed((sea + rng.tick() * 0.25).clamp(-0.85, 0.85), near * 0.62)));
            }
        }
        // Most of the guests stand around the cup.
        green.murmur = 0.30 + 0.70 * place(scene, hole.cup.0, hole.cup.1, 22.0).1;
        green.cheer = self.cheer;
        self.ticks = ticks;
        green
    }

    /// What the rules have to say.
    fn tell(&mut self, events: &[Event], rng: &mut Noise, out: &mut Vec<Shot>) {
        for event in events {
            match *event {
                Event::Hit(speed) => out.push(sounds::stroke(speed).vary(rng, 0.04)),
                Event::HitOther(speed) => out.push(sounds::stroke(speed).vary(rng, 0.05).placed(0.0, 0.9)),
                Event::Sunk(hole, strokes) => {
                    let par = sim::putt::holes()[usize::from(hole) % HOLES].par;
                    let shots = match strokes {
                        1 => sounds::ace().into(),
                        n if n < par => sounds::under(par - n).into(),
                        n if n == par => vec![sounds::par()],
                        _ => vec![sounds::over()],
                    };
                    let cheer = gladness(hole, strokes);
                    self.reward = Some(Reward { shots, cheer, least: 0.25, since: 0.0 });
                }
                Event::GaveUp(_) => out.extend(sounds::sad()),
                Event::NextHole(_) => out.push(sounds::bell().vary(rng, 0.0)),
                Event::TooFast => {
                    out.extend([sounds::lip(9.0).vary(rng, 0.05), sounds::lip(6.0).vary(rng, 0.05).later(0.075)]);
                    self.so_close(rng, out);
                }
                _ => {}
            }
        }
    }

    fn so_close(&mut self, rng: &mut Noise, out: &mut Vec<Shot>) {
        if self.sighs <= 0.0 {
            self.sighs = 1.5;
            out.push(sounds::so_close().vary(rng, 0.05));
        }
    }

    /// The tune for a ball that is in, as soon as it lies still. Nothing talks over the cup.
    fn pay(&mut self, dt: f32, out: &mut Vec<Shot>) {
        let Some(reward) = &mut self.reward else { return };
        reward.since += dt;
        let still = self.balls.iter().find(|b| b.id == OURS).is_none_or(|b| speed(&b.ball).hypot(b.ball.vel.y) < 0.5);
        if reward.since >= reward.least && still || reward.since > PATIENCE {
            out.append(&mut reward.shots);
            self.cheer = reward.cheer;
            self.reward = None;
        }
    }

    /// A ball in the cup, or on the rim of it. Says whether it is, and how much of it is on the rim.
    fn cup(&mut self, scene: &Scene, hole: &Hole, i: usize, was: &Ball, (pan, gain): (f32, f32), rng: &mut Noise, out: &mut Vec<Shot>) -> Option<f32> {
        let b = &mut self.balls[i];
        let ball = b.ball;
        let away = (ball.pos.x - hole.cup.0).hypot(ball.pos.s - hole.cup.1);
        // The rules may have a hole in the floor there, so this is how high it is beside it.
        let edge = hole.floor(hole.cup.0 + CUP_RADIUS + 0.3, hole.cup.1);
        let over = away < CUP_RADIUS + 0.1;
        let ours = b.id == OURS;
        let mut play = |shot: Shot| {
            let shot = shot.vary(rng, 0.04).placed(pan, gain);
            out.push(if ours { shot } else { shot.aside() });
        };
        if over && ball.pos.y < edge {
            let across = (ball.vel.x - was.vel.x).hypot(ball.vel.s - was.vel.s);
            let up = ball.vel.y - was.vel.y;
            if !b.inside {
                (b.inside, b.landed) = (true, false);
                if b.rim <= 0.0 {
                    play(sounds::lip(speed(was).max(2.0)));
                }
            }
            b.rim = 0.0;
            if up > 0.5 && was.vel.y < -0.3 {
                play(sounds::bottom(up / 1.3));
                if !b.landed {
                    // The cup is loose in the lawn, so it rattles a little however the ball came in.
                    for (hard, wait) in [(1.5, 0.088), (0.9, 0.162), (0.5, 0.222), (0.25, 0.270)] {
                        play(sounds::side(hard, b.high).later(wait));
                        b.high = !b.high;
                    }
                }
                (b.landed, b.rest) = (true, CUP_REST);
            } else if across > 0.3 && b.rest <= 0.0 {
                play(sounds::side(across / 1.6, b.high));
                (b.high, b.rest) = (!b.high, CUP_REST);
            }
            return Some(0.0);
        }
        b.inside = false;
        // As it leans over the edge, its middle is lower than on the felt.
        if over && ball.pos.y < edge + BALL_RADIUS - 0.04 {
            if b.rim <= 0.0 {
                play(sounds::lip(speed(&ball)));
            }
            b.rim += scene.dt;
            return Some(1.0);
        }
        let rode = std::mem::take(&mut b.rim);
        if ours && rode > 0.05 {
            self.so_close(rng, out);
        }
        None
    }

    /// All the balls.
    fn watch(&mut self, scene: &Scene, hole: &Hole, ticks: u32, events: &[Event], rng: &mut Noise, out: &mut Vec<Shot>) -> [Rolling; BALLS] {
        let w = scene.world;
        let done = w.putt.is_some_and(|r| r.done);
        let ours = std::iter::once((OURS, w.ball, done && w.putt.is_some_and(|r| r.sunk)));
        let all: Vec<(u8, Ball, bool)> = ours.chain(w.guests.iter().map(|g| (g.id, g.ball, g.holed))).take(BALLS).collect();
        self.balls.retain(|b| all.iter().any(|a| a.0 == b.id));
        // The car has met our ball, and that has been heard.
        let struck = events.iter().any(|e| matches!(e, Event::Hit(_)));
        let mut rolling = [Rolling::default(); BALLS];
        for (k, &(id, ball, holed)) in all.iter().enumerate() {
            let floor = hole.floor(ball.pos.x, ball.pos.s);
            let under = hole.roofs.iter().any(|r| r.area.has(ball.pos.x, ball.pos.s) && ball.pos.y < r.under);
            let now = Watched { id, ball, rest: 0.0, air: 0.0, fall: 0.0, falling: None, holed, under, rim: 0.0, inside: false, landed: false, high: false };
            let Some(i) = self.balls.iter().position(|b| b.id == id) else {
                self.balls.push(now);
                continue;
            };
            let b = &mut self.balls[i];
            let was = std::mem::replace(&mut b.ball, ball);
            b.rest -= scene.dt;
            // Others are further away than they are, so that ours is always the one in front.
            let (pan, gain) = place(scene, ball.pos.x, ball.pos.s, if id == OURS { 42.0 } else { 24.0 });
            let gain = gain * if id == OURS { 1.0 } else { 0.55 };
            // Rules that only say that it is in put it there at once, or leave it where it was.
            let still = speed(&ball).hypot(ball.vel.y) < 0.1;
            if holed && !b.holed {
                if !b.inside && (still || id != OURS && ball.pos.y > floor + 0.5) {
                    let shots = sounds::cup(rng).map(|s| s.placed(pan, if id == OURS { 1.0 } else { gain * 1.1 }));
                    out.extend(shots.map(|s| if id == OURS { s } else { s.aside() }));
                    if let Some(reward) = self.reward.as_mut().filter(|_| id == OURS) {
                        reward.least = sounds::AFTER;
                    }
                    b.inside = true;
                }
                if id != OURS {
                    self.cheer = self.cheer.max(0.16 * gain);
                }
                b.holed = true;
                continue;
            }
            b.holed = holed;
            if !ball.teed && !(holed && still) && let Some(rim) = self.cup(scene, hole, i, &was, (pan, gain), rng, out) {
                rolling[k] = Rolling { speed: speed(&ball) * rim, rim, pan, gain, ..Rolling::default() };
                let b = &mut self.balls[i];
                (b.air, b.fall, b.falling, b.under) = (0.0, 0.0, None, false);
                continue;
            }
            let b = &mut self.balls[i];
            if holed || ball.teed {
                (b.air, b.fall, b.falling, b.under) = (0.0, 0.0, None, false);
                continue;
            }

            // Into a pit, and out of it again by magic.
            let pit = hole.pits.iter().any(|p| p.has(ball.pos.x, ball.pos.s)) && ball.pos.y < BALL_RADIUS - 0.15 && ball.vel.y < 0.0;
            if pit && b.falling.is_none() {
                out.push(sounds::falling(false).vary(rng, 0.06).placed(pan, gain));
            }
            if pit {
                b.falling = Some((ball.pos.x, ball.pos.s));
                (b.air, b.fall) = (0.0, 0.0);
                continue;
            }
            if let Some((x, s)) = b.falling.take() {
                let (side, near) = place(scene, x, s, 42.0);
                out.push(sounds::splash(false).vary(rng, 0.08).placed(side, near * gain.max(0.5)));
                if id == OURS {
                    self.later.push((0.55, sounds::back_again().vary(rng, 0.03).placed(pan, gain)));
                }
                continue;
            }
            // Moved by the server, and not by anything here.
            let moved = far(was.pos, ball.pos);
            if moved > 3.0 + speed(&was).max(speed(&ball)) * 2.0 * scene.dt {
                (b.air, b.fall) = (0.0, 0.0);
                continue;
            }

            let up = ball.pos.y - BALL_RADIUS - floor;
            let top = hole.roofs.iter().any(|r| r.area.has(ball.pos.x, ball.pos.s) && (ball.pos.y - BALL_RADIUS - r.top).abs() < 0.08);
            let grounded = up < 0.06 || top;
            if grounded {
                if b.air > 0.07 && b.fall < -1.4 && b.rest <= 0.0 {
                    out.push(sounds::land(-b.fall).vary(rng, 0.07).placed(pan, gain));
                    b.rest = BALL_REST;
                }
                (b.air, b.fall) = (0.0, 0.0);
            } else {
                let before = b.air;
                b.air += scene.dt;
                b.fall = b.fall.min(ball.vel.y).min(was.vel.y);
                if before < 0.09 && b.air >= 0.09 && speed(&ball) > 3.0 && !struck {
                    out.push(sounds::launch(speed(&ball)).vary(rng, 0.08).placed(pan, gain));
                }
            }

            let change = (ball.vel.x - was.vel.x).hypot(ball.vel.s - was.vel.s);
            if change > SUDDEN + 14.0 * 0.45 * scene.dt && b.rest <= 0.0 && !(struck && id == OURS) {
                // What it met it at, more or less: it bounces back with most of that.
                let hard = change / 1.7;
                let other = all.iter().any(|o| o.0 != id && !o.2 && far(o.1.pos, ball.pos) < 2.0 * BALL_RADIUS + 0.5);
                let owner = scene.cars.iter().any(|c| c.0 == id && far(c.1, ball.pos) < 4.5);
                let quicker = speed(&ball) > speed(&was) + SUDDEN;
                b.rest = BALL_REST;
                if other && !was.teed {
                    if self.clacks <= 0.0 {
                        self.clacks = 0.12;
                        out.push(sounds::clack(hard * 1.7).vary(rng, 0.05).placed(pan, gain));
                    }
                } else if id != OURS && quicker && (owner || was.teed) {
                    // The ball gets away with about 2.5 times what the car had.
                    out.push(sounds::stroke(change / 2.2).vary(rng, 0.06).placed(pan, gain).aside());
                } else if self.knocks <= 0.0 {
                    let stuff = met(hole, ticks, ball.pos).unwrap_or(Stuff::Car);
                    self.knocks = KNOCK_REST;
                    out.push(sounds::knock(stuff, hard).vary(rng, 0.07).placed(pan, gain));
                }
            }

            let bowl = hole.rises.iter().any(|r| match *r {
                Rise::Cone { middle, outer, height, .. } => height < -1.0 && (ball.pos.x - middle.0).hypot(ball.pos.s - middle.1) < outer,
                Rise::Slab { .. } => false,
            });
            if b.under && !under && id == OURS && speed(&ball) > 1.0 {
                out.push(sounds::burp(rng).placed(pan, gain));
            }
            b.under = under;
            rolling[k] = Rolling {
                speed: if grounded { speed(&ball) } else { 0.0 }, hollow: f32::from(under), bowl: f32::from(bowl), rim: 0.0, pan, gain,
            };
        }
        rolling
    }

    /// What moves on this hole. The loudest moment is always the one to wait for.
    fn machines(&self, scene: &Scene, hole: &Hole, ticks: u32, rng: &mut Noise, out: &mut Vec<Shot>) -> [Work; WORKS] {
        let mut works = [Work::default(); WORKS];
        let mut free = works.iter_mut();
        let turn = |m: &Mover, ticks: u32| ((ticks % m.period) as f32 / m.period as f32 + m.phase).fract();
        // Whether a moment of its turn has just gone by.
        let passed = |m: &Mover, at: f32| {
            let (a, b) = ((turn(m, self.ticks) - at).rem_euclid(1.0), (turn(m, ticks) - at).rem_euclid(1.0));
            ticks > self.ticks && ticks - self.ticks < TICK_RATE / 4 && b < a
        };
        let mills: Vec<&Mover> = hole.movers.iter().filter(|m| matches!(m.motion, Motion::Mill { .. })).collect();
        if let Some(Mover { motion: Motion::Mill { hub, .. }, .. }) = mills.first()
            && let Some(work) = free.next()
        {
            // How near the next blade is to the door.
            let gap = mills.iter().map(|m| ((turn(m, ticks) - 0.5).abs() * TAU).min(PI)).fold(PI, f32::min);
            let near = (-(gap / 0.36).powi(2)).exp();
            let (pan, gain) = place(scene, hub.x, hub.s, 20.0);
            *work = Work { whoosh: 0.10 + 0.72 * near, color: 270.0 + 330.0 * near, pan, gain, ..Work::default() };
            // It creaks when the way is free, and not every time.
            if mills.iter().any(|m| passed(m, 0.375)) && rng.range(0.0, 1.0) < 0.7 {
                out.push(sounds::creak(rng).placed(pan, gain * rng.range(0.6, 1.0)));
            }
        }
        for m in &hole.movers {
            if matches!(m.motion, Motion::Mill { .. }) {
                continue;
            }
            let (at, t) = (m.pose(ticks).at, turn(m, ticks));
            let (pan, gain) = place(scene, at.x, at.s, 18.0);
            let Some(work) = free.next() else { break };
            let mut play = |shot: Shot| out.push(shot.vary(rng, 0.05).placed(pan, gain));
            *work = match m.motion {
                Motion::Slide { .. } => {
                    if passed(m, 0.0) || passed(m, 0.5) {
                        play(sounds::tock());
                    }
                    let fast = (t * TAU).sin().abs();
                    Work { rumble: 0.80 * fast, whoosh: 0.10 * fast, color: 300.0 + 120.0 * fast, pan, gain, ..Work::default() }
                }
                Motion::Lift { .. } => {
                    // See `Mover::pose`: up in one sixth of its turn and down in another.
                    let (up, down) = ((1.0 / 6.0..1.0 / 3.0).contains(&t), (2.0 / 3.0..5.0 / 6.0).contains(&t));
                    let second = TICK_RATE as f32 / m.period as f32;
                    if [0.75, 0.40].iter().any(|early| passed(m, 2.0 / 3.0 - early * second)) {
                        play(sounds::warn());
                    }
                    if (0..9).any(|k| passed(m, 1.0 / 6.0 + (k as f32 + 0.5) / 54.0)) {
                        play(sounds::ratchet());
                    }
                    if passed(m, 1.0 / 3.0) || passed(m, 5.0 / 6.0) {
                        play(sounds::latch(!(0.3..0.5).contains(&t)));
                    }
                    let whoosh = if down { 0.45 } else { 0.0 };
                    Work { rumble: if up || down { 0.35 } else { 0.0 }, whoosh, color: 900.0, pan, gain, ..Work::default() }
                }
                Motion::Sweep { hub, .. } => {
                    // It bars the way when it points to one side, and is out of it along the course.
                    let across = (t * TAU).sin().abs().powi(4);
                    let (_, gain) = place(scene, hub.x, hub.s, 18.0);
                    Work { hum: 0.55, whoosh: 0.12 + 0.62 * across, color: 330.0 + 260.0 * across, pan, gain, ..Work::default() }
                }
                Motion::Mill { .. } => Work::default(),
            };
        }
        // A cup on a mountain, and what is under it.
        let peak = hole.rises.iter().find_map(|r| match *r {
            Rise::Cone { middle, height, .. } if height > 1.0 => Some(middle),
            _ => None,
        });
        if let Some((x, s)) = peak
            && let Some(work) = free.next()
        {
            let clock = ticks as f32 / TICK_RATE as f32;
            let (pan, gain) = place(scene, x, s, 30.0);
            *work = Work { rumble: 0.55 + 0.25 * (clock * 0.9).sin() + 0.15 * (clock * 2.3).sin(), pan, gain, ..Work::default() };
        }
        works
    }

    /// Water that rises and runs off again through the cup, and whoever goes through it.
    fn water(&mut self, scene: &Scene, hole: &Hole, rng: &mut Noise, out: &mut Vec<Shot>) -> Water {
        let Some(level) = scene.tide.map(finite) else { return Water::default() };
        let t = self.tide.get_or_insert(Tide { level, low: level, high: level, flow: 0.0 });
        let flow = (level - t.level) / scene.dt.max(1e-3);
        *t = Tide { level, low: t.low.min(level), high: t.high.max(level), flow: t.flow + (flow - t.flow) * 0.15 };
        // The first time round nobody knows yet how high it comes.
        let full = ((level - t.low) / (t.high - t.low).max(0.15)).clamp(0.0, 1.0);
        let (pan, gain) = place(scene, hole.cup.0, hole.cup.1, 22.0);
        // It gurgles most just before it is gone.
        let runs = smoothstep(0.02, 0.35, -t.flow);
        let water = Water { lap: full.sqrt() * (0.6 + 0.4 * smoothstep(0.0, 0.3, t.flow)), drain: runs * (1.0 - 0.6 * full), pan, gain };

        let w = scene.world;
        let car = w.foot.is_none().then_some((OURS, true, Vec3 { x: w.car.x, y: w.car.fall.y, s: w.car.s }, w.car.speed.abs()));
        // How fast the others drive isn't known here. As fast as one does on a green.
        let others = scene.cars.iter().map(|c| (c.0, true, c.1, 4.0));
        let balls = self.balls.iter().filter(|b| !b.inside && !b.holed).map(|b| {
            (b.id, false, Vec3 { y: b.ball.pos.y - BALL_RADIUS, ..b.ball.pos }, speed(&b.ball))
        });
        let mut wet = Vec::new();
        for (id, is_car, at, fast) in car.into_iter().chain(others).chain(balls) {
            if at.y > level - 0.05 || full < 0.05 {
                continue;
            }
            let before = self.wet.iter().find(|w| w.0 == id && w.1 == is_car).map(|w| w.2 - scene.dt);
            let mut rest = before.unwrap_or(0.0);
            // Others who only stand in it would splash all the time.
            if rest <= 0.0 && fast > 1.0 && (before.is_none() || id == OURS) {
                let (pan, gain) = if is_car && id == OURS { (0.0, 1.0) } else { place(scene, at.x, at.s, 24.0) };
                // The first is the loudest, and after that it only wades.
                let much = gain * if before.is_none() { 1.0 } else { 0.42 } * if id == OURS { 1.0 } else { 0.6 };
                out.push(sounds::plash(is_car, fast).vary(rng, 0.10).placed(pan, much));
                rest = rng.range(0.22, 0.38);
            }
            wet.push((id, is_car, rest));
        }
        self.wet = wet;
        water
    }

    /// Our own car over a pit, and in it, and anybody's in the cup.
    fn car(&mut self, scene: &Scene, hole: &Hole, events: &[Event], rng: &mut Noise, out: &mut Vec<Shot>) {
        let w = scene.world;
        let (x, y, s) = (w.car.x, w.car.fall.y, w.car.s);
        let over = w.foot.is_none() && hole.pits.iter().any(|p| p.has(x, s));
        if over && y < -0.1 && !self.sinking {
            self.sinking = true;
            out.push(sounds::falling(true));
        }
        self.sinking &= over;
        if over && events.contains(&Event::FellIn) {
            out.push(sounds::splash(true));
        }
        // As good as on the bottom of the cup, whatever fits in there.
        let edge = hole.floor(hole.cup.0 + CUP_RADIUS + 0.3, hole.cup.1);
        let deep = |p: Vec3| p.y < edge - 0.85 && (p.x - hole.cup.0).hypot(p.s - hole.cup.1) < CUP_RADIUS + 1.6;
        let own = w.foot.is_none().then_some((OURS, Vec3 { x, y, s }));
        let mut now = Vec::new();
        for &(id, at) in own.iter().chain(scene.cars) {
            let (pan, gain) = if id == OURS { (0.0, 1.0) } else { place(scene, at.x, at.s, 24.0) };
            let quiet = |s: Shot| if id == OURS { s } else { s.placed(pan, gain * 0.7).aside() };
            let before = self.stuck.contains(&id);
            let is = deep(at);
            if is && !before {
                let hard = if id == OURS { w.car.fall.rise.abs().hypot(w.car.speed) } else { 5.0 };
                out.extend(sounds::stuck(hard).map(|s| quiet(s.vary(rng, 0.03))));
            } else if before && !is {
                out.extend(sounds::lifted(rng).map(quiet));
            }
            if is {
                now.push(id);
            }
        }
        self.stuck = now;
    }

    /// The last ten seconds on a hole.
    fn clock(&mut self, scene: &Scene, out: &mut Vec<Shot>) {
        let w = scene.world;
        let Some(round) = w.putt.as_ref().filter(|r| !r.done && w.phase == Phase::Playing) else { return };
        let left = round.left(w.tick).ceil() as u32;
        if left != self.hurry && (1..=10).contains(&left) {
            out.push(sounds::hurry(left));
        }
        self.hurry = left;
    }

    /// The scorecard, and the winner.
    fn paper(&mut self, scene: &Scene, out: &mut Vec<Shot>) {
        let Some(round) = &scene.world.putt else { return };
        if scene.card && !self.card {
            out.push(sounds::paper());
            let over = scene.world.phase == Phase::Done;
            // Somebody who only has a look knows it already.
            if round.done && (round.next.is_some() || over) {
                let written = if over { HOLES } else { round.hole + 1 };
                self.later.extend((0..written).map(|k| (0.30 + k as f32 * SCRIBBLE, sounds::scribble(k))));
                if over && !scene.world.is_guided() {
                    self.finish(true, 0.45 + written as f32 * SCRIBBLE);
                }
            }
        } else if !scene.card && self.card {
            self.later.clear();
        }
        self.card = scene.card;
        if scene.won != self.won {
            self.won = scene.won;
            if let Some(won) = scene.won {
                self.later.clear();
                self.finish(won, 0.5);
            }
        }
    }

    fn finish(&mut self, won: bool, wait: f32) {
        if won {
            self.later.extend(sounds::winner().map(|s| (wait, s)));
            self.cheer = self.cheer.max(0.55);
        } else {
            self.later.push((wait, sounds::well_played()));
            self.cheer = self.cheer.max(0.25);
        }
    }

    /// The surprises of the scenery, which has noticed somebody.
    fn wonder(&mut self, scene: &Scene, wonder: &Wonder, rng: &mut Noise, out: &mut Vec<Shot>) {
        let (kind, (x, s)) = (wonder.kind, wonder.at);
        if self.wonders.iter().any(|w| w.0 == kind) {
            return;
        }
        let rest = match kind {
            Marvel::Rocket => rng.range(0.35, 0.8),
            Marvel::Stop(_) => 0.2,
            _ => WONDER_REST,
        };
        self.wonders.push((kind, rest));
        let (pan, gain) = place(scene, x, s, 26.0);
        let mut play = |shot: Shot, much: f32| out.push(shot.vary(rng, 0.05).placed(pan, gain * much));
        match kind {
            Marvel::Coin => play(sounds::coin(), 0.9),
            Marvel::Mouse => play(sounds::mouse(), 0.9),
            Marvel::Judges => play(sounds::judges(), 0.9),
            Marvel::Brows => play(sounds::brows(), 0.8),
            Marvel::Drums => out.push(sounds::drums(rng).placed(pan, gain * 0.9)),
            Marvel::Reels => sounds::reels().into_iter().for_each(|s| play(s, 0.9)),
            Marvel::Duck => out.push(sounds::duck(rng).placed(pan, gain)),
            Marvel::Lances => play(sounds::lances(), 0.8),
            Marvel::Eruption => play(sounds::eruption(), 0.75),
            Marvel::Rocket => {
                let far = rng.range(0.16, 0.30);
                out.push(sounds::rocket(rng).placed(pan, far));
            }
            Marvel::Lever => play(sounds::lever(), 1.0),
            Marvel::Spin => self.slot = Some(Slot { at: (x, s), turning: 3, click: 0.0, since: 0.0 }),
            Marvel::Stop(k) => {
                play(sounds::stop(k.into()), 1.0);
                if let Some(slot) = &mut self.slot {
                    slot.turning = 2u8.saturating_sub(k);
                }
            }
            Marvel::NearMiss => play(sounds::near_miss(), 1.0),
            Marvel::Win => {
                out.extend(sounds::jackpot(rng).map(|s| s.placed(pan, gain)));
                self.cheer = self.cheer.max(0.40);
            }
        }
    }

    /// The whir and the clicking of the reels, less with each that stops.
    fn reels(&mut self, scene: &Scene, work: &mut Work, rng: &mut Noise, out: &mut Vec<Shot>) {
        let Some(slot) = self.slot.as_mut().filter(|slot| slot.turning > 0 && slot.since < 9.0) else {
            self.slot = None;
            return;
        };
        let (pan, gain) = place(scene, slot.at.0, slot.at.1, 26.0);
        let much = f32::from(slot.turning) / 3.0;
        slot.since += scene.dt;
        slot.click -= scene.dt;
        if slot.click <= 0.0 {
            slot.click = 0.05 + 0.03 * (1.0 - much);
            out.push(sounds::ratchet().vary(rng, 0.10).placed(pan, gain * (0.35 + 0.35 * much)));
        }
        *work = Work { hum: 0.7 * much, whoosh: 0.35 * much, color: 1250.0 + 350.0 * much, pan, gain, ..Work::default() };
    }
}

/// Whether the caddie looks after an event of the rules, so that nobody else has to.
pub fn takes(event: &Event) -> bool {
    use Event::*;
    matches!(event, Hit(_) | HitOther(_) | TooFast | BallTraffic(_) | BallBarrier | Sunk(..) | GaveUp(_) | NextHole(_) | BallLost | RoundOver | FellIn)
}
