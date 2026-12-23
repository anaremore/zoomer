//! What makes a bot drive like somebody at the wheel. `sim::bot` decides what to do, and
//! this is how well it gets done: later, less exactly, more carefully, and now and then
//! not at all. It only ever presses pedals, so a bot can do nothing that a player can't.

use protocol::Skill;
use sim::{Input, TICK_RATE, World};

#[derive(Clone, Copy)]
struct Traits {
    /// Steps from seeing something to doing something about it.
    reaction: u32,
    /// How fast the wheel turns, from one side to the other in a second being 2.
    wrists: f32,
    /// How far the wheel strays.
    wander: f32,
    /// Share of the grip it dares to use in bends, and of the top speed.
    daring: f32,
    pace: f32,
    /// Share of the time in which it thinks of boosting.
    boost: f32,
    /// Seconds from one moment of not paying attention to the next, on average, and how
    /// long they last.
    lapse_every: f32,
    lapse: f32,
    /// How much it lets up when it is far ahead of all people, as a share of its pace.
    mercy: f32,
}

impl Traits {
    /// A bike leans before it turns. With hands as late as in a car it swings from side to side
    /// and misses every ball, so riders are only slower and more careful, not clumsier.
    fn riding(self) -> Self {
        Self { reaction: 0, wrists: self.wrists * 10.0, wander: self.wander * 0.3, lapse: self.lapse * 0.3, ..self }
    }
}

/// Found by trying, see `times_and_costs`. Only at its very best is it any good at golf.
fn traits(skill: Skill, golf: bool) -> Traits {
    match skill {
        Skill::Easy => Traits { reaction: 30, wrists: 4.0, wander: 0.03, daring: 0.5, pace: 0.52, boost: 0.0, lapse_every: 12.0, lapse: 0.5, mercy: 0.08 },
        Skill::Normal => Traits { reaction: 24, wrists: 5.0, wander: 0.02, daring: 0.65, pace: 0.76, boost: 0.2, lapse_every: 20.0, lapse: 0.4, mercy: 0.05 },
        Skill::Hard => Traits { reaction: 0, wrists: 40.0, wander: 0.0, daring: if golf { 1.0 } else { 0.85 }, pace: 1.0, boost: 1.0, lapse_every: 60.0, lapse: 0.2, mercy: 0.0 },
    }
}

pub struct Hands {
    traits: Traits,
    dice: u32,
    next: u32,
    /// Decided, but not done yet, and from which step on.
    coming: Option<(u32, Input)>,
    now: Input,
    steer: f32,
    /// Where the wheel strays to, and until when.
    stray: (f32, u32),
    lapse: (u32, u32),
    boosts: (bool, u32),
}

impl Hands {
    /// The same `seed` makes the same mistakes. `offset` keeps bots from all thinking in
    /// the same step.
    pub fn new(skill: Skill, golf: bool, seed: u32, offset: u32) -> Self {
        Self {
            traits: traits(skill, golf),
            dice: seed | 1,
            next: offset,
            coming: None,
            now: Input::default(),
            steer: 0.0,
            stray: (0.0, 0),
            lapse: (sim::GO_TICK + 4 * TICK_RATE, sim::GO_TICK + 4 * TICK_RATE),
            boosts: (false, 0),
        }
    }

    /// 0..1.
    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1 << 24) as f32
    }

    /// For the next step. It thinks again after `every` steps. `lead` is how far it is
    /// ahead of the best person, in meters. Also returns whether it had to think.
    pub fn press(&mut self, w: &World, every: u32, lead: Option<f32>) -> (Input, bool) {
        let t = if w.car.kind.is_bike() { self.traits.riding() } else { self.traits };
        let tick = w.tick;
        if tick < sim::GO_TICK {
            return (Input::default(), false);
        }
        let car = &w.car;
        // Everything but driving down the road is hard enough as it is.
        let (heading, chase) = (sim::wrap(car.yaw + car.drift).abs(), w.chase.is_some());
        let back = chase && heading > 2.0;
        let straight = heading < 0.6 || chase && heading > std::f32::consts::PI - 0.6;
        let flowing = w.foot.is_none() && w.crashed <= 0.0 && car.speed > 9.0 && straight;
        let thinks = tick >= self.next;
        if thinks {
            self.next = tick + every;
            let input = sim::bot::drive(w);
            if flowing {
                // What was still on its way is done now.
                if let Some((_, before)) = self.coming.replace((tick + t.reaction.min(every), input)) {
                    self.now = before;
                }
            } else {
                (self.now, self.coming) = (input, None);
            }
        }
        if let Some((_, input)) = self.coming.take_if(|c| tick >= c.0) {
            self.now = input;
        }
        if !flowing {
            self.steer = self.now.steer;
            let input = self.now;
            // Doors and gears are asked for once.
            (self.now.door, self.now.jump) = (false, false);
            return (input, thinks);
        }

        if tick >= self.stray.1 {
            self.stray = ((self.roll() * 2.0 - 1.0) * t.wander, tick + 60 + (self.roll() * 120.0) as u32);
        }
        if tick >= self.boosts.1 {
            // Down the hill it is all there is to push with.
            let share = if w.is_downhill() { t.pace } else { t.boost };
            self.boosts = (self.roll() < share, tick + 3 * TICK_RATE);
        }
        if tick >= self.lapse.1 {
            let wait = t.lapse_every * (0.4 + 1.2 * self.roll());
            let from = tick + (wait * TICK_RATE as f32) as u32;
            self.lapse = (from, from + (t.lapse * (0.5 + self.roll()) * TICK_RATE as f32) as u32);
        }
        let dreams = (self.lapse.0..self.lapse.1).contains(&tick);

        let mut input = self.now;
        let step = t.wrists * sim::DT;
        // Looks away: the wheel stays where it is.
        // And with everything the wrong way round it now and then mixes up left and right, like anybody.
        let mixed = if w.twist == Some(sim::Twist::Mirror) { -0.35 } else { 1.0 };
        let aim = if dreams { self.steer * mixed } else { input.steer + self.stray.0 };
        self.steer += (aim - self.steer).clamp(-step, step);
        input.steer = self.steer.clamp(-1.0, 1.0);

        input.boost &= self.boosts.0 && !dreams;
        let spec = car.kind.spec();
        let mercy = lead.map_or(0.0, |m| ((m - 40.0) / 300.0).clamp(0.0, 1.0) * t.mercy);
        let top = if input.boost { spec.boost_top_speed } else { spec.top_speed };
        let mut most = top * (t.pace - mercy);
        if w.is_downhill() {
            // There everything goes as fast as the hill lets it, and nobody makes up what they brake away.
            let top = if input.boost { 80.0 } else { 56.0 };
            most = top * (0.45 + 0.55 * t.pace - mercy);
        }
        if t.daring < 1.0 {
            for i in 0..12 {
                let ahead = i as f32 * 14.0;
                let bend = w.road.curvature(if back { car.s - ahead } else { car.s + ahead }).abs();
                if bend > 0.0 {
                    most = most.min((t.daring * 0.8 * spec.grip / bend + 2.0 * 7.0 * ahead).sqrt());
                }
            }
        }
        if car.speed > most {
            input.throttle = input.throttle.min(0.25);
            input.boost = false;
            if car.speed > most + 3.0 {
                (input.throttle, input.brake) = (0.0, input.brake.max(0.5));
            }
        }
        if dreams {
            input.throttle = input.throttle.min(0.5);
        }
        (input, thinks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Harm, Mode, Phase, Road};

    /// How long bots take, and what they cost. Run it alone after changing one:
    /// `cargo test --release -p server --lib times_and_costs -- --ignored --nocapture`,
    /// with `EVERY=48` for bots that think less often, `DENSITY` 0 to 3 for the traffic and
    /// `KIND=16` to put all of them into the car with that number.
    #[test]
    #[ignore]
    fn times_and_costs() {
        let every = std::env::var("EVERY").map_or(24, |e| e.parse().unwrap());
        let density: usize = std::env::var("DENSITY").map_or(1, |e| e.parse().unwrap());
        let seeds = std::env::var("SEEDS").map_or(4, |e| e.parse().unwrap());
        let kind = std::env::var("KIND").ok().map(|k| k.parse().unwrap());
        let threads = std::env::var("THREADS").map_or(8, |e| e.parse().unwrap());
        for mode in [Mode::Race, Mode::Golf] {
            for road in Road::ALL {
                for skill in Skill::ALL {
                    let runs: Vec<(u64, usize)> = (0..seeds).flat_map(|s| (0..super::super::CAST.len()).map(move |a| (s * 31 + 5, a))).collect();
                    let next = std::sync::atomic::AtomicUsize::new(0);
                    let done = std::sync::Mutex::new(Vec::new());
                    std::thread::scope(|scope| {
                        for _ in 0..threads {
                            scope.spawn(|| {
                                while let Some(&(seed, who)) = runs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                                    let car = kind.map_or(super::super::CAST[who].car, sim::CarKind::from_index);
                                    let mut w = World::with_mode(seed, protocol::SPACINGS[density], mode).with_road(road).with_harm(Harm::Normal).with_car(car);
                                    w.show_intro();
                                    let mut hands = Hands::new(skill, mode == Mode::Golf, seed as u32 * 77 + who as u32, 0);
                                    let (mut events, began, mut plan) = (Vec::new(), std::time::Instant::now(), 0.0);
                                    while w.phase != Phase::Done && w.clock < 590.0 && w.deaths < sim::LIVES {
                                        let at = (w.tick >= hands.next).then(std::time::Instant::now);
                                        let input = hands.press(&w, every, None).0;
                                        plan += at.map_or(0.0, |at| at.elapsed().as_secs_f64());
                                        w.step(input, &mut events);
                                        events.clear();
                                    }
                                    let all = began.elapsed().as_secs_f64();
                                    let holed = w.phase == Phase::Done;
                                    done.lock().unwrap().push((if holed { w.score() } else { f32::MAX }, w.strokes, (all - plan) / w.time as f64, plan / w.time as f64));
                                }
                            });
                        }
                    });
                    let mut d = done.into_inner().unwrap();
                    d.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let n = d.len();
                    let mean = |f: fn(&(f32, u32, f64, f64)) -> f64| 100.0 * d.iter().map(f).sum::<f64>() / n as f64;
                    println!(
                        "{:5} {:16} {:6} best {:4.0} middle {:4.0} worst {:4.0} not done {}/{n}, strokes {}, steps {:.2}% thinking {:.2}% of a core",
                        ["golf", "race"][usize::from(mode == Mode::Race)], road.name(), skill.name(), d[0].0, d[n / 2].0,
                        d.iter().rev().find(|x| x.0 < f32::MAX).map_or(0.0, |x| x.0),
                        d.iter().filter(|x| x.0 == f32::MAX).count(), d[n / 2].1, mean(|x| x.2), mean(|x| x.3)
                    );
                }
            }
        }
    }
}
