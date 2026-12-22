//! Throws out records of impossible rounds with a little arithmetic, in a fraction of a
//! millisecond, before anybody plays them again.
//!
//! These limits are generous on purpose: a round that could happen is never refused,
//! while playing it again finds out everything else.

use crate::{exact::Exact, *};

/// No strokes are counted closer together than this, in steps. A little less than
/// `STROKE_EVERY`, as that is counted down in fractions.
const STROKE_TICKS: u32 = 239;
/// Seconds before a wreck can be back on the road, which it is at `RESPAWN_SPEED`.
const FIRST_WRECK: f32 = CRASH_SECONDS;
/// Room for being shoved about, and for getting out at the front of a long car (m).
const SLACK: f32 = 15.0;
/// Shoves can also add a little to the speed for a moment.
const SHOVES: f32 = 1.03;
/// Cars really get this much faster than their top speed with boost, given time.
const TOP: f32 = 1.05;

/// The quickest any car could be, if it had boost for ever and never had to turn.
struct Best {
    /// It may have started in another car than it ends in.
    cars: Vec<CarSpec>,
    speed: f32,
    time: f32,
}

impl Best {
    fn new(cars: Vec<CarSpec>) -> Self {
        Self { cars, speed: 0.0, time: 0.0 }
    }

    /// Acceleration at full power, going by `Car::step`.
    fn pull(spec: &CarSpec, speed: f32) -> f32 {
        let power = spec.push * spec.top_speed * 0.27 * 1.45;
        let drive = car::GEARS
            .iter()
            .map(|share| {
                let reach = share * spec.top_speed;
                let revs = speed / reach;
                if revs < 1.5 { power / reach * (1.5 - 0.5 * revs) } else { 0.0 }
            })
            .fold(0.0, f32::max);
        let grip = spec.grip * (1.0 + 0.25 * (speed / 80.0).squared()) * 0.72 * 1.17 * 1.5;
        drive.min(grip) - power * 0.93 / spec.boost_top_speed.cubed() * speed * speed
    }

    /// Speed after another `dt` seconds. Going downhill adds `help` (m/s²), but only up to
    /// the top speed.
    fn on(&mut self, dt: f32, help: f32) -> f32 {
        self.time += dt;
        let top = self.cars.iter().map(|c| c.boost_top_speed).fold(0.0, f32::max);
        let help = if self.speed < top { help } else { 0.0 };
        let pull = self.cars.iter().map(|c| Self::pull(c, self.speed)).fold(0.0, f32::max);
        self.speed += (pull + help) * dt;
        if self.time >= FIRST_WRECK {
            self.speed = self.speed.max(RESPAWN_SPEED);
        }
        self.speed * SHOVES
    }
}

/// How much shorter the way can be than the middle of the road, on the inside of a bend.
fn shortcut(road: Road, s: f32) -> f32 {
    1.0 - road.curvature(s).abs() * HALF_ROAD
}

/// Fewest steps in which a round can be over, and in which a ball can be hit.
fn quickest(setup: &Setup, changes_cars: bool) -> (u32, u32) {
    const DT: f32 = 1.0 / 60.0;
    let mut cars = vec![setup.car.spec()];
    if changes_cars {
        cars.extend([CarKind::Sedan, CarKind::Van, CarKind::Truck, CarKind::Taxi].map(CarKind::spec));
        cars.extend(setup.road.legend().map(CarKind::spec));
    }
    let most = |f: fn(&CarSpec) -> f32| cars.iter().map(f).fold(0.0, f32::max);
    let (top, power, long) = (most(|c| c.boost_top_speed), most(|c| c.power), most(|c| c.half_length));
    let mut best = Best::new(cars.clone());
    let goal = if setup.mode == Mode::Golf { -long - BALL_RADIUS } else { COURSE_LENGTH };
    let mut s = GRID + SLACK;
    let steps = |time: f32| (time * TICK_RATE as f32) as u32;
    while s < goal {
        s += best.on(DT, (-GRAVITY * setup.road.climb(s)).max(0.0)) * DT / shortcut(setup.road, s);
    }
    // One of these steps may have been too many.
    let there = steps((best.time - DT).max(0.0));
    if setup.mode == Mode::Race {
        return (there, 0);
    }
    // From there on the ball flies as if hit at top speed all the way. A ball that comes
    // towards the car is hit harder, but nothing sends one back faster than traffic does.
    let ball = 1.5 * power * top * TOP * SHOVES + 0.7 * 31.0;
    // Rolling downhill can only add what the height is worth.
    let (mut s, mut time, mut highest) = (0.0, 0.0, 0.0_f32);
    while s < COURSE_LENGTH - HOLE_HALF_SIZE {
        let height = setup.road.elevation(s);
        highest = highest.max(height);
        let ball = (ball.squared() + 2.0 * GRAVITY * (highest - height)).sqrt();
        time += 4.0 * shortcut(setup.road, s).min(shortcut(setup.road, s + 4.0)) / ball;
        s += 4.0;
    }
    (there + steps(time), there)
}

impl Recording {
    /// Whether the round is possible at all, by its length, time and strokes. Tells
    /// nothing about whether it happened: that takes a `replay`.
    pub fn check(&self) -> Result<(), Refused> {
        if self.rules != RULES {
            return Err(Refused::Rules);
        }
        if !self.is_sound() {
            return Err(Refused::Garbage);
        }
        let Outcome { ticks, strokes, style_strokes } = self.claim;
        let fine = match self.setup.mode {
            Mode::Race => strokes == 0 && style_strokes == 0,
            Mode::Golf => strokes > 0 && u32::from(style_strokes) <= MAX_STYLE_STROKES,
        };
        if !fine {
            return Err(Refused::Strokes);
        }
        let (soonest, first_hit) = quickest(&self.setup, self.changes.iter().any(|c| c.to.door()));
        if ticks < soonest {
            return Err(Refused::TooFast);
        }
        if u32::from(strokes) > 1 + (ticks - first_hit.min(ticks)) / STROKE_TICKS {
            return Err(Refused::Strokes);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::tests::{Dice, play, setup};

    fn claiming(setup: Setup, ticks: u32, strokes: u16, style_strokes: u8) -> Recording {
        let claim = Outcome { ticks, strokes, style_strokes };
        Recording { rules: RULES, setup, go: GO_TICK, helped: false, claim, changes: Vec::new() }
    }

    fn all() -> impl Iterator<Item = Setup> {
        Road::ALL.into_iter().flat_map(|road| {
            [Mode::Golf, Mode::Race].into_iter().flat_map(move |mode| {
                CarKind::GARAGE.into_iter().map(move |car| setup(road, mode, 1, car, 1))
            })
        })
    }

    #[test]
    fn limits_depend_on_the_car_and_the_course() {
        for s in all() {
            let (soonest, _) = quickest(&s, false);
            let golf = s.mode == Mode::Golf;
            println!("{:?} {:?} {:?}: at least {:.1} s", s.road, s.mode, s.car, soonest as f32 / TICK_RATE as f32);
            assert!(soonest > if golf { 15 } else { 28 } * TICK_RATE, "{s:?} {soonest}");
            let strokes = u16::from(golf);
            assert_eq!(claiming(s, soonest, strokes, 0).check(), Ok(()));
            assert_eq!(claiming(s, soonest - 1, strokes, 0).check(), Err(Refused::TooFast));
            assert_eq!(claiming(s, soonest, 1 - strokes, 0).check(), Err(Refused::Strokes));
            assert_eq!(claiming(s, 90 * TICK_RATE, 95, 0).check(), Err(Refused::Strokes));
            assert_eq!(claiming(s, 90 * TICK_RATE, strokes, 4).check(), Err(Refused::Strokes));
            assert_eq!(claiming(s, MOST_TICKS, strokes, 0).check(), Err(Refused::Garbage));
        }
        let quick = |car| quickest(&setup(Road::LongDrive, Mode::Race, 1, car, 1), false).0;
        assert!(quick(CarKind::Muscle) < quick(CarKind::Bus));
    }

    /// Flat out on an empty road with boost that never ends, starting from a perfect
    /// launch, in the most favorable line: nobody gets closer to the limit.
    #[test]
    fn the_quickest_drive_is_within_the_limits() {
        for s in all().filter(|s| s.mode == Mode::Race) {
            let (soonest, _) = quickest(&s, false);
            let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(s.road).with_car(s.car);
            let mut top = 0.0_f32;
            while w.phase != Phase::Done && w.clock < 200.0 {
                w.boost = 1.0;
                let ready = matches!(w.phase, Phase::Ready(_));
                let mut input = bot::drive(&w);
                if ready || s.road == Road::LongDrive {
                    input = Input { throttle: 1.0, handbrake: ready, boost: !ready, ..Input::default() };
                }
                w.step(input, &mut Vec::new());
                top = top.max(w.car.speed);
            }
            let share = soonest as f32 / w.played as f32;
            println!("{:?} {:?}: {:.1} s, limit {:.0}% of that, {top:.1} m/s", s.road, s.car, w.clock, share * 100.0);
            assert!(w.phase == Phase::Done && share < 1.0, "{s:?} {share}");
            assert!(s.road != Road::LongDrive || share > 0.8, "{s:?} is only held to {share}");
            assert!(top < s.car.spec().boost_top_speed * TOP * SHOVES, "{:?} does {top}", s.car);
        }
    }

    /// Wild driving, to look for a way to be faster than the limits think.
    #[test]
    fn nothing_moves_faster_than_the_limits_say() {
        let runs: Vec<u64> = (0..48).collect();
        let worst = bot::in_parallel(&runs, |&seed| {
            let mut dice = Dice(seed);
            let s = setup(Road::ALL[seed as usize % Road::ALL.len()], Mode::Golf, (seed % 3) as u8, CarKind::GARAGE[seed as usize % CarKind::GARAGE.len()], seed);
            let mut w = s.world();
            let (mut input, mut events) = (Input::default(), Vec::new());
            let (mut car, mut ball) = (0.0_f32, 0.0_f32);
            for i in 0..60 * TICK_RATE {
                w.boost = 1.0;
                if i % 8 == 0 {
                    input = bot::drive(&w);
                    input.boost = true;
                    if dice.roll() % 5 == 0 {
                        input.steer = dice.spread();
                    }
                }
                w.step(input, &mut events);
                events.clear();
                let spec = w.car.kind.spec();
                car = car.max(w.car.speed / spec.boost_top_speed);
                ball = ball.max(w.ball.vel.s / (1.5 * spec.power * spec.boost_top_speed * TOP * SHOVES + 0.7 * 31.0));
            }
            (car, ball)
        });
        let most = worst.iter().fold((0.0_f32, 0.0_f32), |m, w| (m.0.max(w.0), m.1.max(w.1)));
        println!("cars reach {:.3} of their top speed, balls {:.3} of the limit", most.0, most.1);
        assert!(most.0 < TOP * SHOVES && most.1 < 1.0, "{most:?}");
    }

    #[test]
    fn real_rounds_pass_and_checks_are_quick() {
        let runs: Vec<_> = all().enumerate().map(|(i, s)| Setup { seed: i as u64, density: (i % 2) as u8, ..s }).collect();
        let rounds = bot::in_parallel(&runs, |s| play(*s, 60, None).0);
        let rounds: Vec<_> = rounds.into_iter().flatten().collect();
        assert!(rounds.len() > runs.len() * 9 / 10, "{} rounds", rounds.len());
        let start = std::time::Instant::now();
        for r in &rounds {
            assert_eq!(r.check(), Ok(()), "{:?} {:?}", r.setup, r.claim);
        }
        println!("{:.0} us each", start.elapsed().as_secs_f64() / rounds.len() as f64 * 1e6);
    }
}
