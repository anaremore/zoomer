//! Odd jobs: Phil Lott, who minds the lot of the mall, has one for everybody each day, and pays for it in style points.
//!
//! What it is follows from the date alone, and it changes at midnight where the player lives. It is the same for everybody,
//! but each does their own, so neither the server nor the others at the meet hear of it. Whoever misses a day misses
//! nothing but that: nothing is counted up. A new kind is a place in `Kind`, what `Run::step` makes of it, what `card`
//! says, and what Phil says about it in `lines.txt`.

mod card;
mod stage;

use bevy::prelude::*;
use sim::{Event, Phase, Road, TICK_RATE, meet};

use crate::{
    Game,
    audio::{GameEvent, UiSound},
    binds::{Action, Names},
    callouts::{Callout, Kind as Tone},
    input::Controls,
    menu::Menu,
    people::barks::{Barks, Moment, Who},
    settings::Settings,
};

pub use stage::PHIL;
#[cfg(test)]
pub use stage::desk;

/// What he pays, about half of what a good round earns.
pub const PAY: u32 = 1000;
/// How close somebody has to be to talk with him.
const EARSHOT: f32 = 4.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One long drift.
    Drift,
    /// From the truck to three places while it is hot.
    Pizza,
    /// In between two cars without touching them.
    Park,
    /// By all six lamps against the clock.
    Lamps,
}

/// One of them, and which version of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    pub kind: Kind,
    way: usize,
}

/// Where pizza goes: what it is called, and where.
type Place = (&'static str, f32, f32);
const TRUCK: (f32, f32) = (meet::TRUCK.x, meet::TRUCK.s - 5.2);
const ORDERS: [[Place; 3]; 3] = [
    [("the gas station", 42.8, -153.0), ("the way out", 0.0, -247.0), ("lamp B", -24.0, -176.0)],
    [("the way out", 0.0, -247.0), ("lamp F", 42.0, -176.0), ("DJ Mulligan", 16.0, -112.0)],
    [("lamp C", -12.0, -226.0), ("lamp E", 12.0, -226.0), ("the gas station", 42.8, -153.0)],
];
/// Free spaces: on which side, how far along, and whether it has to be backwards.
const SPACES: [(f32, f32, bool); 3] = [(-1.0, -176.0, false), (1.0, -228.0, true), (-1.0, -212.0, true)];
/// Seconds for each version.
const DRIFTS: [f32; 3] = [10.0, 12.0, 15.0];
const HOT: [f32; 3] = [50.0, 50.0, 40.0];
const ROUNDS: [f32; 3] = [32.0, 30.0, 28.0];

/// How near one has to come to a place, and to a lamp.
const REACH: f32 = 4.0;
const LIGHT: f32 = 6.5;
/// The tail of a drift may slip for so long.
const SLIP: f32 = 0.6;
/// How long a car has to stand still in its space.
const STANDS: f32 = 0.8;

impl Job {
    /// That of a day, counted from any day at all.
    pub fn of(day: u32) -> Self {
        let kinds = [Kind::Drift, Kind::Pizza, Kind::Park, Kind::Lamps];
        Self { kind: kinds[day as usize % 4], way: day as usize / 4 % 3 }
    }

    /// Where pizza is fetched, and then where it goes.
    fn stops(self) -> [(f32, f32); 4] {
        let [a, b, c] = ORDERS[self.way].map(|o| (o.1, o.2));
        [TRUCK, a, b, c]
    }
}

/// What a job sees of the player in one frame.
#[derive(Clone, Copy, Default)]
struct Sight {
    dt: f32,
    /// In their car or any other.
    drives: bool,
    x: f32,
    s: f32,
    yaw: f32,
    speed: f32,
    /// Half as wide and half as long as the car.
    half: (f32, f32),
    drifts: bool,
    /// How hard they hit something, in m/s, and whether they touched anything at all.
    hit: f32,
    touched: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum News {
    /// One of several things is done.
    Next,
    /// Out of time.
    Late,
    /// The pizza took a hit.
    Spilt,
    /// So did one of the cars beside the space.
    Scratched,
    Done,
}

/// How far somebody is with one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    job: Job,
    /// How many places have had their turn, or which lamps, one bit each.
    stop: usize,
    lamps: u8,
    /// Seconds of the drift, or in the space.
    held: f32,
    /// Since the tail last hung out.
    slip: f32,
    /// Seconds left, once they count.
    left: Option<f32>,
    /// Something was touched, and they have to leave the space first.
    spoilt: bool,
}

impl Run {
    fn new(job: Job) -> Self {
        Self { job, stop: 0, lamps: 0, held: 0.0, slip: 0.0, left: None, spoilt: false }
    }

    fn step(&mut self, at: &Sight) -> Option<News> {
        if let Some(left) = &mut self.left {
            *left -= at.dt;
            if *left <= 0.0 {
                *self = Self::new(self.job);
                return Some(News::Late);
            }
        }
        if !at.drives {
            self.held = 0.0;
            return None;
        }
        let way = self.job.way;
        match self.job.kind {
            Kind::Drift => {
                self.slip = if at.drifts { 0.0 } else { self.slip + at.dt };
                if self.slip > SLIP || at.hit > 2.0 {
                    self.held = 0.0;
                } else if at.drifts {
                    self.held += at.dt;
                }
                (self.held >= DRIFTS[way]).then_some(News::Done)
            }
            Kind::Pizza => {
                if self.stop > 0 && at.hit > 4.0 {
                    *self = Self::new(self.job);
                    return Some(News::Spilt);
                }
                let (x, s) = self.job.stops()[self.stop];
                if (at.x - x).hypot(at.s - s) > REACH || at.speed.abs() > 3.0 {
                    return None;
                }
                self.stop += 1;
                self.left = self.left.or(Some(HOT[way]));
                Some(if self.stop > 3 { News::Done } else { News::Next })
            }
            Kind::Park => {
                let (side, s, backwards) = SPACES[way];
                let near = (at.x - side * meet::ROW).hypot(at.s - s);
                if near > 10.0 {
                    self.spoilt = false;
                } else if at.touched && !self.spoilt {
                    (self.spoilt, self.held) = (true, 0.0);
                    return Some(News::Scratched);
                }
                self.held = if self.is_in(at) && !self.spoilt && at.speed.abs() < 0.3 && (!backwards || at.yaw.sin() * side < 0.0) { self.held + at.dt } else { 0.0 };
                (self.held > STANDS).then_some(News::Done)
            }
            Kind::Lamps => {
                let lamp = meet::LAMPS.iter().position(|l| (at.x - l.x).hypot(at.s - l.s) < LIGHT)?;
                if self.lamps & 1 << lamp != 0 {
                    return None;
                }
                self.lamps |= 1 << lamp;
                self.left = self.left.or(Some(ROUNDS[way]));
                Some(if self.lamps.count_ones() == 6 { News::Done } else { News::Next })
            }
        }
    }

    /// Whether the car stands within the lines, with one end at the wall.
    fn is_in(&self, at: &Sight) -> bool {
        let (side, s, _) = SPACES[self.job.way];
        let (across, along) = (at.yaw.sin().abs(), at.yaw.cos().abs());
        let (wide, long) = (at.half.0 * across + at.half.1 * along, at.half.0 * along + at.half.1 * across);
        (at.s - s).abs() + wide < meet::SPACE / 2.0 + 0.1 && at.x * side + long > meet::HALF - 3.0
    }
}

#[derive(Resource, Default)]
pub struct Jobs {
    run: Option<Run>,
    /// The day it is for, or today.
    day: u32,
    tick: u32,
    /// Hits since the last frame that counted.
    hit: f32,
    touched: bool,
    /// Phil's hand is up, for so long.
    nods: f32,
}

impl Jobs {
    /// Whether he has something for the player that they have not been told yet.
    fn offers(&self, settings: &Settings) -> bool {
        self.run.is_none() && settings.odd_job != self.day
    }

    /// What Phil says about the one that is on.
    pub fn told(&self) -> Option<Moment> {
        Some(match self.run?.job.kind {
            Kind::Drift => Moment::Slide,
            Kind::Pizza => Moment::Errand,
            Kind::Park => Moment::Parking,
            Kind::Lamps => Moment::Rounds,
        })
    }

    /// For a picture of the job of some day, so many places on. The first day is 1.
    pub fn show(&mut self, day: u32, on: usize) {
        self.day = day + 1;
        let Some(day) = day.checked_sub(1) else {
            self.run = None;
            return;
        };
        let mut run = Run::new(Job::of(day));
        (run.stop, run.lamps, run.held) = (on.min(3), (1 << on.min(6)) - 1, on as f32 * 1.7);
        run.left = (on > 0 && matches!(run.job.kind, Kind::Pizza | Kind::Lamps)).then_some(21.4);
        self.run = Some(run);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Jobs>().add_plugins((card::plugin, stage::plugin));
}

/// The player is on the lot and it is really them.
fn is_there(game: &Game) -> bool {
    let w = &game.world;
    w.road == Road::CarMeet && w.phase == Phase::Playing && !game.backdrop && !game.onlooker && !game.is_watching()
}

/// On foot and close enough to him.
fn meets_phil(game: &Game) -> bool {
    let near = |f: &sim::Walker| f.act == sim::Act::Free && (f.x - PHIL.0).hypot(f.s - PHIL.1) < EARSHOT;
    is_there(game) && game.world.foot.as_ref().is_some_and(near)
}

pub fn prompt(game: &Game, names: Names) -> Option<String> {
    meets_phil(game).then(|| format!("{} Talk to Phil", names.hint(Action::Door)))
}

/// Runs between the controls and the rules, and takes the press from whatever else it would do.
pub fn talk(
    game: Res<Game>,
    settings: Res<Settings>,
    menu: Res<Menu>,
    mut jobs: ResMut<Jobs>,
    mut c: ResMut<Controls>,
    mut barks: ResMut<Barks>,
    mut sounds: MessageWriter<UiSound>,
) {
    if menu.open || game.paused || game.hands_off || !c.newly(Action::Door) || !meets_phil(&game) {
        return;
    }
    c.drive.door = false;
    sounds.write(UiSound::Confirm);
    jobs.nods = 1.6;
    if jobs.run.is_none() {
        jobs.day = wheel::day_here();
        if settings.odd_job == jobs.day {
            barks.say(Who::Phil, Moment::Tomorrow);
            return;
        }
        jobs.run = Some(Run::new(Job::of(jobs.day)));
    }
    if let Some(moment) = jobs.told() {
        barks.say(Who::Phil, moment);
    }
}

/// Watches the player at it. After the rules, once a frame.
fn work(
    mut game: ResMut<Game>,
    mut settings: ResMut<Settings>,
    mut jobs: ResMut<Jobs>,
    mut events: MessageReader<GameEvent>,
    mut barks: ResMut<Barks>,
    mut sounds: MessageWriter<UiSound>,
) {
    for GameEvent(event) in events.read() {
        let hit = match event {
            Event::Bump(lost) | Event::Rammed(lost) | Event::Shoved(lost) => *lost,
            Event::Crash | Event::Died => 99.0,
            Event::Scrape => 0.0,
            _ => continue,
        };
        (jobs.hit, jobs.touched) = (jobs.hit.max(hit), true);
    }
    if !is_there(&game) {
        *jobs = Jobs { day: jobs.day, ..default() };
        return;
    }
    if jobs.day == 0 {
        jobs.day = wheel::day_here();
    }
    let w = &game.world;
    // Nobody works while the world stands still or has just begun anew.
    let ticks = w.tick.saturating_sub(std::mem::replace(&mut jobs.tick, w.tick)).min(TICK_RATE / 4);
    if ticks == 0 {
        return;
    }
    let dt = ticks as f32 / TICK_RATE as f32;
    jobs.nods = (jobs.nods - dt).max(0.0);
    let (hit, touched) = (std::mem::take(&mut jobs.hit), std::mem::take(&mut jobs.touched));
    let spec = w.car.kind.spec();
    let sight = Sight {
        dt,
        drives: w.foot.is_none() && w.crashed <= 0.0,
        x: w.car.x,
        s: w.car.s,
        yaw: w.car.yaw,
        speed: w.car.speed,
        half: (spec.half_width, spec.half_length),
        drifts: w.car.is_drifting(),
        hit,
        touched,
    };
    let Some(news) = jobs.run.as_mut().and_then(|r| r.step(&sight)) else { return };
    let moment = match news {
        News::Next => {
            sounds.write(UiSound::Confirm);
            return;
        }
        News::Late => Moment::Late,
        News::Spilt => Moment::Spilt,
        News::Scratched => Moment::Scratched,
        News::Done => {
            jobs.run = None;
            settings.odd_job = jobs.day;
            settings.style_points = settings.style_points.saturating_add(PAY);
            game.callouts.push(Callout::new(Tone::Stunt, "Job done", 4.0).worth(PAY as f32));
            Moment::Paid
        }
    };
    if news != News::Done {
        sounds.write(UiSound::Back);
    }
    barks.say(Who::Phil, moment);
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn car(x: f32, s: f32, yaw: f32, speed: f32) -> Sight {
        Sight { dt: DT, drives: true, x, s, yaw, speed, half: (0.95, 2.2), ..default() }
    }

    fn after(run: &mut Run, seconds: f32, at: Sight) -> Option<News> {
        (0..(seconds / DT) as usize).find_map(|_| run.step(&at))
    }

    fn all(kind: Kind) -> impl Iterator<Item = Run> {
        (0..12).map(Job::of).filter(move |j| j.kind == kind).map(Run::new)
    }

    #[test]
    fn no_job_leads_into_something_solid() {
        // Twice as wide as any car, and nothing within the free spaces.
        let free = |x: f32, s: f32, room: f32| !meet::solids(Road::CarMeet).any(|b| (b.x - x).abs() < b.half_width + room && (b.s - s).abs() < b.half_length + room);
        for run in all(Kind::Pizza) {
            for (x, s) in run.job.stops() {
                assert!(free(x, s, 2.0), "{x} {s}");
            }
        }
        for (side, s, _) in SPACES {
            for x in [44.0, 48.0, 52.0] {
                assert!(free(side * x, s, 1.5), "{side} {s}");
            }
            // It lies between two of the painted lines.
            assert_eq!((s - (meet::FROM + 8.0)) % meet::SPACE, 0.0);
        }
        assert!(meet::PARKED.iter().all(|(_, side, s)| SPACES.iter().all(|f| (f.0, f.1) != (*side, *s))));
    }

    #[test]
    fn a_drift_may_slip_but_not_end() {
        let (slides, grips) = (Sight { drifts: true, ..car(0.0, -140.0, 0.0, 12.0) }, car(0.0, -140.0, 0.0, 12.0));
        for mut run in all(Kind::Drift) {
            let goal = DRIFTS[run.job.way];
            assert_eq!(after(&mut run, goal - 1.0, slides), None);
            assert_eq!(after(&mut run, 0.4, grips), None);
            assert_eq!(after(&mut run, 1.1, slides), Some(News::Done));
            let mut run = Run::new(run.job);
            after(&mut run, goal - 1.0, slides);
            after(&mut run, 0.8, grips);
            assert_eq!(after(&mut run, goal - 1.0, slides), None);
        }
    }

    #[test]
    fn pizza_gets_cold_and_breaks() {
        for mut run in all(Kind::Pizza) {
            let [truck, a, b, c] = run.job.stops().map(|(x, s)| car(x, s, 0.0, 1.0));
            // Nothing counts down before it is in the car, and nobody throws it out of the window.
            assert_eq!(after(&mut run, 99.0, car(0.0, -180.0, 0.0, 0.0)), None);
            assert_eq!(run.step(&Sight { speed: 20.0, ..truck }), None);
            assert_eq!([truck, a, b, c].map(|at| run.step(&at)), [News::Next, News::Next, News::Next, News::Done].map(Some));
            let mut run = Run::new(run.job);
            run.step(&truck);
            assert_eq!(after(&mut run, 60.0, car(0.0, -180.0, 0.0, 0.0)), Some(News::Late));
            run.step(&truck);
            assert_eq!(run.step(&Sight { hit: 9.0, ..a }), Some(News::Spilt));
            assert_eq!(run, Run::new(run.job));
        }
    }

    #[test]
    fn a_car_is_parked_within_the_lines_the_right_way_round() {
        for mut run in all(Kind::Park) {
            let (side, s, backwards) = SPACES[run.job.way];
            // Its nose to the wall.
            let (nose, tail) = (side * std::f32::consts::FRAC_PI_2, -side * std::f32::consts::FRAC_PI_2);
            let there = |yaw: f32| car(side * meet::ROW, s, yaw, 0.0);
            assert_eq!(after(&mut run, 2.0, there(nose)).is_some(), !backwards);
            let mut run = Run::new(run.job);
            for wrong in [Sight { s: s + 1.4, ..there(tail) }, Sight { x: side * 47.0, ..there(tail) }, there(tail + 0.7), Sight { speed: 2.0, ..there(tail) }] {
                assert_eq!(after(&mut run, 2.0, wrong), None);
            }
            // Whoever touches something has to go out and come in again.
            assert_eq!(run.step(&Sight { touched: true, ..there(tail) }), Some(News::Scratched));
            assert_eq!(after(&mut run, 3.0, there(tail)), None);
            run.step(&car(side * 38.0, s, tail, 5.0));
            assert_eq!(after(&mut run, 2.0, there(tail)), Some(News::Done));
        }
    }

    #[test]
    fn every_lamp_counts_once() {
        for mut run in all(Kind::Lamps) {
            let lamp = |i: usize| car(meet::LAMPS[i].x + 3.0, meet::LAMPS[i].s, 0.0, 20.0);
            assert_eq!([0, 0, 2, 1, 4, 3].map(|i| run.step(&lamp(i)).is_some()), [true, false, true, true, true, true]);
            assert_eq!(run.step(&lamp(5)), Some(News::Done));
            let mut run = Run::new(run.job);
            run.step(&lamp(3));
            assert_eq!(after(&mut run, 40.0, car(0.0, -200.0, 0.0, 5.0)), Some(News::Late));
        }
    }
}
