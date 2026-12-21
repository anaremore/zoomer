//! Smooth motion for one other player, from updates that arrive unevenly.

use std::collections::VecDeque;

use protocol::{BOOSTING, Body, CRASHED, Car, HORN, Hit, SIREN, State};
use sim::{CarKind, TICK_RATE, Vec3};

use super::Remote;

const RATE: f64 = TICK_RATE as f64;
/// We draw others this far behind the updates we get, to ride out jitter...
const MARGIN: f64 = 0.06 * RATE;
/// ...and the total stays between these.
const DELAY: (f64, f64) = (0.1 * RATE, 0.5 * RATE);
/// How far to guess ahead when updates are late.
const MAX_GUESS: f64 = 0.2 * RATE;
/// Forget players who stopped sending.
const STALE: f64 = 3.0 * RATE;

#[derive(Clone, Copy)]
struct Key {
    tick: f64,
    at: Vec3,
    velocity: Vec3,
}

#[derive(Default)]
struct Path {
    keys: VecDeque<Key>,
    /// Error left over from a wrong guess, blended away.
    correction: Vec3,
    guessed: bool,
    shown: Option<Vec3>,
}

fn add(a: Vec3, b: Vec3, scale: f32) -> Vec3 {
    Vec3 { x: a.x + b.x * scale, y: a.y + b.y * scale, s: a.s + b.s * scale }
}

impl Path {
    fn push(&mut self, key: Key) {
        let after = self.keys.iter().rposition(|k| k.tick <= key.tick).map_or(0, |i| i + 1);
        self.keys.insert(after, key);
        if self.keys.len() > 40 {
            self.keys.pop_front();
        }
    }

    /// `jump` is the furthest anything moves by itself in one second.
    fn at(&mut self, tick: f64, dt: f32, jump: f32) -> Option<Vec3> {
        // Keep one key from before `tick`.
        while self.keys.len() > 1 && self.keys[1].tick <= tick {
            self.keys.pop_front();
        }
        let a = *self.keys.front()?;
        let since = ((tick - a.tick).max(0.0) / RATE) as f32;
        let (raw, velocity, guessing) = match self.keys.get(1) {
            Some(b) => {
                let span = ((b.tick - a.tick) / RATE) as f32;
                let step = add(b.at, a.at, -1.0);
                let moved = (step.x * step.x + step.y * step.y + step.s * step.s).sqrt();
                if moved > jump * span + 4.0 || (step.x.abs() > 3.0 && jump < 150.0 && span < 0.2) {
                    // Put somewhere else, by a respawn or a dropped ball. Don't slide there.
                    (add(a.at, a.velocity, since.min(span)), a.velocity, false)
                } else {
                    (add(a.at, step, since / span.max(1e-4)), a.velocity, false)
                }
            }
            None => {
                let guess = since.min((MAX_GUESS / RATE) as f32);
                (add(a.at, a.velocity, guess), a.velocity, true)
            }
        };
        if let (true, false, Some(shown)) = (self.guessed, guessing, self.shown) {
            let off = add(add(shown, velocity, dt), raw, -1.0);
            let small = off.x.abs() < 4.0 && off.y.abs() < 10.0 && off.s.abs() < 40.0;
            self.correction = if small { off } else { Vec3::default() };
        }
        self.guessed = guessing;
        let keep = (-9.0 * dt).exp();
        self.correction = add(Vec3::default(), self.correction, keep);
        let shown = add(raw, self.correction, 1.0);
        self.shown = Some(shown);
        Some(shown)
    }
}

#[derive(Default)]
pub struct Track {
    cars: VecDeque<(u32, Car)>,
    car: Path,
    ball: Path,
    newest: f64,
    /// How late recent updates were.
    lateness: VecDeque<f64>,
    delay: f64,
}

impl Track {
    /// `now` is the current step of the match.
    pub fn push(&mut self, state: State, now: f64) {
        let tick = state.tick as f64;
        if tick <= self.newest && !self.cars.is_empty() {
            return;
        }
        self.newest = tick;
        self.lateness.push_back(now - tick);
        if self.lateness.len() > 50 {
            self.lateness.pop_front();
        }
        let Body::Driving(car) = state.body;
        let (speed, yaw) = (car.speed(), car.yaw());
        let velocity = Vec3 { x: speed * yaw.sin(), y: 0.0, s: speed * yaw.cos() };
        self.car.push(Key { tick, at: car.position(), velocity });
        if let Some(b) = state.ball {
            self.ball.push(Key { tick, at: b.position(), velocity: b.velocity() });
        }
        self.cars.push_back((state.tick, car));
        if self.cars.len() > 40 {
            self.cars.pop_front();
        }
    }

    pub fn hit(&mut self, hit: Hit) {
        let ball = hit.ball;
        self.ball.push(Key { tick: hit.tick as f64, at: ball.position(), velocity: ball.velocity() });
    }

    fn wanted_delay(&self) -> f64 {
        // One very late update in the last two seconds is not worth waiting for.
        let mut worst = (0.0, 0.0);
        for &late in &self.lateness {
            if late > worst.0 {
                worst = (late, worst.0);
            } else if late > worst.1 {
                worst.1 = late;
            }
        }
        (worst.1 + MARGIN).clamp(DELAY.0, DELAY.1)
    }

    /// None when there is nothing recent to show. `finished` players stay.
    pub fn at(&mut self, (id, kind): (u8, CarKind), now: f64, dt: f32, finished: bool) -> Option<Remote> {
        let want = self.wanted_delay();
        if self.delay == 0.0 {
            self.delay = want;
        }
        // Change gradually, so others seem at most a tenth faster or slower.
        let most = dt as f64 * RATE * 0.1;
        self.delay += (want - self.delay).clamp(-most, most);
        let tick = now - self.delay;
        if tick - self.newest > STALE && !finished {
            return None;
        }
        while self.cars.len() > 1 && self.cars[1].0 as f64 <= tick {
            self.cars.pop_front();
        }
        let (at, a) = *self.cars.front()?;
        let (next, b) = self.cars.get(1).copied().unwrap_or((at, a));
        let mix = ((tick - at as f64) / (next - at).max(1) as f64).clamp(0.0, 1.0) as f32;
        let car = self.car.at(tick, dt, 100.0)?;
        let ball = self.ball.at(tick, dt, 230.0).unwrap_or_default();
        let velocity = self.ball.keys.front().map_or(Vec3::default(), |k| k.velocity);
        Some(Remote {
            id,
            kind,
            car,
            car_speed: a.speed() + (b.speed() - a.speed()) * mix,
            yaw: a.yaw() + (b.yaw() - a.yaw()) * mix,
            boosting: a.flags & BOOSTING != 0,
            horn: a.flags & HORN != 0,
            siren: a.flags & SIREN != 0,
            crashed: a.flags & CRASHED != 0,
            ball: Vec3 { y: ball.y.max(sim::BALL_RADIUS), ..ball },
            ball_speed: velocity.s.hypot(velocity.y),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Input, World, bot};

    /// Plays a round through a jittery line with stalls, and checks that what
    /// the other side sees never jerks.
    #[test]
    fn others_move_smoothly_through_jitter_and_stalls() {
        let mut w = World::new(5, 80.0);
        let mut track = Track::default();
        let mut line: VecDeque<(u32, Option<State>, Option<Hit>)> = VecDeque::new();
        let mut input = Input::default();
        let mut noise = 7u32;
        let mut last: Option<Remote> = None;
        let mut truth = vec![(0.0, 0.0); 60_000];
        let (mut frames, mut jerks, mut errors) = (0, 0, Vec::new());
        while w.phase != sim::Phase::Done && w.tick < 50_000 {
            let mut events = Vec::new();
            if w.tick % 8 == 0 {
                input = bot::drive(&w);
            }
            w.step(input, &mut events);
            truth[w.tick as usize] = (w.car.s, w.car.x);
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            // 100 ms, up to 30 ms of jitter, and a 0.4 s stall every 10 s.
            let mut due = w.tick + 24 + (noise >> 16) % 7;
            if w.tick % 2400 < 96 {
                due = due.max(w.tick - w.tick % 2400 + 96 + 24);
            }
            due = due.max(line.back().map_or(0, |l| l.0));
            if events.iter().any(|e| matches!(e, sim::Event::Hit(_))) {
                let ball = protocol::Ball::of(&w.ball);
                line.push_back((due, None, Some(Hit { tick: w.tick, strokes: 1, ball })));
            }
            if w.tick % 10 == 0 {
                line.push_back((due, Some(State::of(&w)), None));
            }
            while line.front().is_some_and(|l| l.0 <= w.tick) {
                let (_, state, hit) = line.pop_front().unwrap();
                state.map(|s| track.push(s, w.tick as f64));
                hit.map(|h| track.hit(h));
            }
            // Drawn at 120 fps.
            if w.tick % 2 == 0 {
                let Some(r) = track.at((1, CarKind::Coupe), w.tick as f64, 1.0 / 120.0, false) else { continue };
                if let Some(last) = last.filter(|l| !l.crashed && !r.crashed) {
                    frames += 1;
                    let step = r.car.s - last.car.s;
                    // At most 100 m/s, plus the blend after a stall.
                    if !(-0.05..2.2).contains(&step) {
                        jerks += 1;
                    }
                }
                let then = (w.tick as f64 - track.delay).max(0.0);
                let (a, b) = (truth[then as usize], truth[then as usize + 1]);
                let part = then.fract() as f32;
                let (s, x) = (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part);
                errors.push((r.car.s - s).abs().max((r.car.x - x).abs()));
                last = Some(r);
            }
        }
        errors.sort_by(f32::total_cmp);
        let at = |q: f32| errors[(errors.len() as f32 * q) as usize];
        println!("{frames} frames, {jerks} jerks, error median {:.3} 95% {:.3} m", at(0.5), at(0.95));
        assert!(frames > 4000);
        assert!(jerks * 500 < frames, "{jerks} jerks");
        assert!(at(0.5) < 0.05 && at(0.95) < 1.0);
    }
}
