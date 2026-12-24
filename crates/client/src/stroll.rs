//! A bot that shows off what can be done on foot, for pictures and checks. It drives,
//! gets out, stands in the way, steals a car, bails out at speed and repairs its own.
//! `--stroll` with `--screenshots <dir>` or `--net-shots <dir>` lets it play. `--doom` as
//! well makes it drive into the oncoming traffic instead, until it has no lives left.

use bevy::{
    prelude::*,
    render::view::screenshot::save_to_disk,
};
use sim::{Act, Input, Life, Part, Phase, World, bot, lane_x};

use crate::Game;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Drive,
    Stop,
    Walk,
    /// Stands in a lane until traffic has piled up.
    Block,
    Steal,
    /// With the driver, who wants their car back.
    Brawl,
    Joyride,
    Bail,
    Wreck,
    Repair,
    /// Down the wrong side of the road.
    Doom,
    Done,
}

pub struct Actor {
    stage: Stage,
    /// Steps spent in this stage.
    since: u32,
    /// Waits a little longer than others, so two of them don't do the same thing.
    pub late: u32,
    /// Pictures to take, by name.
    wanted: Vec<String>,
    taken: Vec<String>,
    /// Which way the camera should look, if anybody asks.
    pub orbit: Vec2,
    pub log: Vec<String>,
}

impl Default for Actor {
    fn default() -> Self {
        Self {
            stage: Stage::Drive,
            since: 0,
            late: 0,
            wanted: Vec::new(),
            taken: Vec::new(),
            orbit: Vec2::new(0.0, -0.15),
            log: Vec::new(),
        }
    }
}

impl Actor {
    pub fn doomed() -> Self {
        Self { stage: Stage::Doom, ..default() }
    }

    /// Drives into somebody, flies, haunts and comes back.
    fn meet_doom(&mut self, w: &mut World) -> Input {
        let idle = Input::default();
        self.since += 1;
        let t = self.since as f32 * sim::DT;
        let age = |since: u32| w.tick.saturating_sub(since) as f32 * sim::DT;
        let deaths = w.deaths;
        match w.life {
            Life::Alive if w.foot.is_some() => idle,
            Life::Alive => {
                if deaths > 0 && t > 0.15 {
                    self.picture(&format!("{deaths}-color"));
                }
                if deaths > 0 && t > 1.6 {
                    self.picture(&format!("{deaths}-back"));
                }
                if deaths > 0 && !w.is_guided() && t > 2.0 {
                    self.next(w, Stage::Done);
                }
                if t < 3.0 {
                    return Input { throttle: 0.3, ..idle };
                }
                let left = lane_x(1) - w.car.x;
                w.car.x += left.clamp(-0.02, 0.02);
                w.car.speed = (w.car.speed + 0.15).min(75.0);
                (w.car.yaw, w.car.drift, w.car.spin) = (0.0, 0.0, 0.0);
                Input { throttle: 1.0, ..idle }
            }
            Life::Dying(since) => {
                let t = age(since);
                self.since = 0;
                self.orbit = Vec2::new(0.0, -0.15);
                let begins = crate::film::BEGINS;
                for (n, at) in [0.3, 0.8, 1.6].into_iter().enumerate() {
                    if t > at {
                        self.picture(&format!("{deaths}-fly-{n}"));
                    }
                }
                for (n, at) in [0.8, 1.35, 1.9, 2.5, 3.3, 4.3].into_iter().enumerate() {
                    if t > begins + at {
                        self.picture(&format!("{deaths}-replay-{n}"));
                    }
                }
                idle
            }
            Life::Ghost { since, on } => {
                let t = age(since);
                self.since = 0;
                self.orbit = Vec2::new(0.0, -0.12);
                for (n, at) in [0.4, 1.5].into_iter().enumerate() {
                    if t > at {
                        self.picture(&format!("{deaths}-ghost-{n}"));
                    }
                }
                if on.is_some() && t > 5.0 {
                    self.picture(&format!("{deaths}-ride"));
                }
                if on.is_some() && t > 8.0 {
                    self.picture(&format!("{deaths}-ride-on"));
                }
                if w.is_out() && t > 12.0 {
                    self.next(w, Stage::Done);
                }
                let ahead = w.passing().and_then(|v| w.anywhere(v)).is_some_and(|b| b.vs > 0.0);
                // Over to those who go the right way.
                let aside = w.foot.map_or(0.0, |f| (lane_x(3) - f.x).clamp(-1.0, 1.0));
                Input { walk: (aside, 0.3), run: true, door: on.is_none() && t > 2.0 && ahead, ..idle }
            }
        }
    }

    fn picture(&mut self, name: &str) {
        if !self.taken.iter().any(|t| t == name) {
            self.taken.push(name.into());
            self.wanted.push(name.into());
        }
    }

    fn next(&mut self, w: &World, stage: Stage) {
        self.log.push(format!("stroll: {stage:?} at {:.1} s, {:.0} m", w.clock, w.car.s));
        (self.stage, self.since) = (stage, 0);
    }

    pub fn done(&self) -> bool {
        self.stage == Stage::Done && self.since > 480
    }

    pub fn drive(&mut self, w: &mut World) -> Input {
        if self.stage == Stage::Bail && w.foot.is_none() {
            // Something to repair afterwards.
            for (part, level) in [(Part::Engine, 100), (Part::FrontLeft, 85), (Part::Nose, 60), (Part::Right, 90)] {
                w.car.damage.set(part, level);
            }
        }
        if self.stage == Stage::Doom && w.phase == Phase::Playing {
            return self.meet_doom(w);
        }
        if self.stage == Stage::Brawl
            && self.since > 12 * sim::TICK_RATE
            && let (Some(me), Some(foe)) = (&mut w.foot, w.foes.first())
            && (me.act, foe.walker.act) == (Act::Free, Act::Free)
            && (me.x - foe.walker.x).hypot(me.s - foe.walker.s) > 6.0
        {
            // Not round every car in between.
            (me.x, me.s) = (foe.walker.x - 2.5, foe.walker.s);
        }
        self.act(w)
    }

    fn act(&mut self, w: &World) -> Input {
        if w.phase != Phase::Playing {
            return Input::default();
        }
        self.since += 1;
        let t = self.since as f32 * sim::DT;
        let idle = Input::default();
        let walk = |x: f32, s: f32| {
            let long = x.hypot(s);
            if long < 0.25 { (0.0, 0.0) } else { (x / long, s / long) }
        };
        let brake = Input { brake: f32::from(w.car.speed > 0.5), handbrake: w.car.speed < 3.0, ..idle };
        if let Some(me) = &w.foot {
            match me.act {
                Act::Tumbling(t) if t > 0.25 && self.stage == Stage::Bail => self.picture("bail"),
                Act::Tumbling(t) if t > 0.25 => self.picture("tumble"),
                Act::Rising(t) if t > 0.4 => self.picture("rise"),
                Act::Entering(_, t) if t > 0.62 => self.picture("steal"),
                Act::Entering(_, t) if t > 0.2 => self.picture("door"),
                _ => {}
            }
        }
        match self.stage {
            Stage::Drive => {
                if t > 7.0 + self.late as f32 && w.crashed <= 0.0 {
                    self.next(w, Stage::Stop);
                }
                bot::drive(w)
            }
            Stage::Stop => {
                if w.foot.is_some() {
                    self.next(w, Stage::Walk);
                    return idle;
                }
                Input { door: w.car.speed.abs() < 0.5, ..brake }
            }
            Stage::Walk => {
                let Some(me) = &w.foot else { return idle };
                self.orbit = Vec2::new(0.5, -0.15);
                if t > 0.2 {
                    self.picture("out");
                }
                if t > 1.7 {
                    self.picture("walk");
                }
                if t > 2.6 {
                    self.picture("run");
                }
                if me.y > 0.5 {
                    self.picture("jump");
                }
                if t > 4.0 {
                    self.next(w, Stage::Block);
                }
                Input { walk: walk(0.2, -1.0), run: t > 2.0, jump: (3.0..3.02).contains(&t), ..idle }
            }
            Stage::Block => {
                let Some(me) = &w.foot else {
                    self.next(w, Stage::Joyride);
                    return idle;
                };
                self.orbit = Vec2::new(std::f32::consts::PI - 0.35, -0.2);
                let held = (0..w.traffic.vehicles.len())
                    .filter(|&i| w.loose_at(i).is_some_and(|l| l.wrecked.is_none()))
                    .filter_map(|i| w.vehicle(i))
                    .filter(|b| b.vs.abs() < 2.0 && (-90.0..0.0).contains(&(b.s - me.s)))
                    .count();
                if held >= 1 {
                    self.picture("stopped");
                }
                if held >= 3 {
                    self.picture("queue");
                }
                if held >= 4 && t > 6.0 || t > 45.0 {
                    self.log.push(format!("stroll: {held} vehicles held up"));
                    self.next(w, Stage::Steal);
                }
                Input { walk: walk(lane_x(3 + usize::from(self.late > 0)) - me.x, 0.0), ..idle }
            }
            Stage::Steal => {
                let Some(me) = &w.foot else {
                    self.next(w, Stage::Brawl);
                    return idle;
                };
                if me.act != Act::Free {
                    return idle;
                }
                // The nearest one with somebody in it.
                let nearest = (0..w.traffic.vehicles.len())
                    .filter(|&i| w.loose_at(i).is_none_or(|l| l.empty.is_none()) && !sim::Foe::runs(i as u32))
                    .filter_map(|i| Some((i as u32, w.vehicle(i)?)))
                    .filter(|(_, b)| b.vx.hypot(b.vs) < 5.0)
                    .min_by(|a, b| me.gap(&a.1).total_cmp(&me.gap(&b.1)));
                let Some((which, b)) = nearest else {
                    return Input { walk: walk(lane_x(3 + usize::from(self.late > 0)) - me.x, 0.0), ..idle };
                };
                self.orbit = Vec2::new((b.x - me.x).atan2(b.s - me.s), -0.2);
                let (x, s) = sim::door(w.traffic.vehicles[which as usize].kind, &b, 1.0);
                // Round the corner rather than through the bonnet.
                let to = if (me.x - b.x) < b.half_width + 0.2 && me.s > b.s + b.half_length - 0.3 {
                    (b.x + b.half_width + 0.9 - me.x, 0.0)
                } else {
                    (x - me.x, s - me.s)
                };
                let there = (x - me.x).hypot(s - me.s) < 0.6;
                Input { walk: walk(to.0, to.1), run: me.gap(&b) > 4.0, door: there && w.at_hand() == Some(which), ..idle }
            }
            Stage::Brawl => {
                let foe = w.foes.first().copied();
                if self.since % 240 == 1 && let Some(f) = foe {
                    self.log.push(format!("stroll: {t:.0} s, {:?} {:?} {:.1} m away, down {:?}", f.mood, f.walker.act, (f.walker.x - w.car.x).hypot(f.walker.s - w.car.s), w.foot.map(|m| m.act)));
                }
                let Some(me) = w.foot else {
                    // Looks back, and waits to be pulled out.
                    self.orbit.x = foe.map_or(0.0, |f| (f.walker.x - w.car.x).atan2(f.walker.s - w.car.s));
                    if foe.is_some_and(|f| f.pulls > 0.5) {
                        self.picture("door");
                    }
                    if t > 14.0 {
                        self.next(w, Stage::Joyride);
                    }
                    return Input { handbrake: true, ..idle };
                };
                let Some(foe) = foe.filter(|_| t < 40.0) else {
                    self.next(w, Stage::Joyride);
                    return idle;
                };
                let (dx, ds) = (foe.walker.x - me.x, foe.walker.s - me.s);
                self.orbit = Vec2::new(dx.atan2(ds) + 1.1, -0.12);
                match me.act {
                    Act::Tumbling(t) if t > 0.15 => self.picture("pulled"),
                    Act::Punching(t) if t > 0.12 => self.picture("punch"),
                    _ => {}
                }
                if matches!(foe.walker.act, Act::Tumbling(t) if t > 0.25) {
                    self.picture("floored");
                }
                if foe.mood == sim::Mood::Angry && matches!(foe.walker.act, Act::Punching(t) if t > 0.12) {
                    self.picture("punched");
                }
                if foe.mood == sim::Mood::Scared && foe.walker.act == Act::Free && me.act == Act::Free {
                    self.picture("scared");
                    if let Some(b) = w.vehicle(w.ride as usize) {
                        if w.at_hand() == Some(w.ride) {
                            return Input { door: true, ..idle };
                        }
                        return Input { walk: walk(b.x - me.x, b.s - me.s), ..idle };
                    }
                }
                let near = dx.hypot(ds) < 1.1;
                let stands = foe.walker.act == Act::Free;
                Input { walk: if near { (0.0, 0.0) } else { walk(dx, ds) }, punch: near && stands && me.act == Act::Free, ..idle }
            }
            Stage::Joyride => {
                if t > 2.4 {
                    self.picture("fist");
                }
                if t > 5.0 {
                    self.picture("stolen");
                }
                if t > 7.0 && w.car.speed > 20.0 || t > 25.0 {
                    self.next(w, Stage::Bail);
                }
                // Looks back at who is left behind.
                self.orbit.x = if t < 2.6 { std::f32::consts::PI } else { 0.0 };
                if t < 2.6 { Input { handbrake: true, ..idle } } else { bot::drive(w) }
            }
            Stage::Bail => {
                self.orbit = Vec2::new(0.4, -0.2);
                if w.foot.is_some_and(|f| f.act == Act::Free) || t > 12.0 {
                    self.next(w, Stage::Wreck);
                }
                Input { door: w.foot.is_none(), ..idle }
            }
            Stage::Wreck => {
                let Some(me) = &w.foot else {
                    self.next(w, Stage::Done);
                    return idle;
                };
                // Back to what it jumped out of, which had a rough landing.
                let Some(b) = w.vehicle(w.ride as usize) else {
                    self.next(w, Stage::Done);
                    return idle;
                };
                if me.gap(&b) < 1.0 || t > 40.0 {
                    self.next(w, Stage::Repair);
                }
                self.orbit.x = (b.x - me.x).atan2(b.s - me.s);
                Input { walk: walk(b.x - me.x, b.s - me.s), run: true, ..idle }
            }
            Stage::Repair => {
                if w.fixing > 0.4 && w.mending == Some(Part::Engine) {
                    self.picture("repair");
                }
                if w.fixing > 0.4 && w.mending == Some(Part::FrontLeft) {
                    self.picture("tire");
                }
                let broken = w.car.damage.needs_mechanic();
                if !broken && t > 1.0 || t > 25.0 {
                    self.next(w, Stage::Done);
                }
                // It knows its way round a car, and gets in when it is done.
                Input { door: false, ..bot::drive(w) }
            }
            Stage::Doom => idle,
            Stage::Done => {
                if t > 0.5 {
                    self.picture("end");
                }
                idle
            }
        }
    }
}

/// Where pictures of a stroll go.
#[derive(Resource, Default)]
pub struct Album(pub Option<String>);

/// Saves the pictures it asks for, and leaves when it is done.
pub fn pictures(
    mut commands: Commands,
    album: Res<Album>,
    canvas: Res<crate::offscreen::Canvas>,
    mut game: ResMut<Game>,
    mut controls: ResMut<crate::input::Controls>,
    mut exit: MessageWriter<AppExit>,
) {
    if game.actor.is_none() {
        return;
    }
    let actor = game.bypass_change_detection().actor.as_mut().unwrap();
    controls.orbit = actor.orbit;
    // From the car it only looks back.
    controls.glance.x = if actor.stage == Stage::Joyride { actor.orbit.x * 0.93 } else { 0.0 };
    for line in actor.log.drain(..) {
        println!("{line}");
    }
    for name in std::mem::take(&mut actor.wanted) {
        let Some(dir) = &album.0 else { continue };
        println!("stroll: picture {name}");
        commands.spawn(canvas.shot()).observe(save_to_disk(format!("{dir}/{name}.png")));
    }
    if actor.done() && album.0.is_some() {
        exit.write(AppExit::Success);
    }
}
