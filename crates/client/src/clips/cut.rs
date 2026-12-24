//! What is worth seeing in the last seconds, and from where. A clip follows the car, and goes
//! around whatever happened in slow motion.

use std::{collections::VecDeque, sync::Arc};

use bevy::prelude::*;
use sim::{Event, Road, TICK_RATE, World, chase::Ending};

use super::Kept;
use crate::{
    card,
    courses::by_hole,
    film::{self, Shot, Stand, blend},
    net::Room,
    settings::Units,
};

/// Seconds of the world in a clip, and how many of them come after the key was pressed.
pub const LENGTH: f64 = 10.0;
pub const AFTER: f64 = 1.5;
/// Everything finds its place in these before the first picture.
pub const RUN_UP: f64 = 0.7;
/// Around the moment, and how fast that goes by.
const SLOW: (f64, f64) = (-0.35, 0.95);
const PACE: f64 = 0.35;
/// The same for a ball that drops, which is over as soon as it is in.
const DROP: (f64, f64) = (-1.1, 0.35);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum About {
    /// Us, in a car or not.
    Car,
    /// The ball going into the hole.
    Cup,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub at: f64,
    pub score: f32,
    pub about: About,
    pub what: String,
}

/// How much this is worth, and what to say about it. `before` is what the world was like a moment ago.
pub fn judge(event: &Event, w: &World, speed: f32, hit_from: Option<(f32, f32)>, units: Units) -> Option<(f32, About, String)> {
    let fast = |what: &str| if speed > 5.0 { format!("{what} at {}", units.speed(speed)) } else { what.into() };
    let car = |score: f32, what: String| Some((score, About::Car, what));
    match *event {
        Event::Died => car(95.0, fast("Thrown out")),
        Event::Thrown(v) if v > 6.0 => car(75.0, "Should have looked both ways".into()),
        Event::Floored => car(70.0, "Knocked down".into()),
        Event::Crash => car(88.0, fast("Crashed")),
        Event::Holed => {
            let meters = hit_from.map(|(x, s)| x.hypot(sim::COURSE_LENGTH - s));
            let what = match meters {
                Some(m) if w.strokes == 1 => format!("Hole in one from {}", units.distance(m)),
                Some(m) => format!("Holed from {}", units.distance(m)),
                None => "In the hole".into(),
            };
            Some((100.0, About::Cup, what))
        }
        Event::Sunk(hole, strokes) => {
            let par = sim::putt::holes()[usize::from(hole)].par;
            // Shouted on the screen, and said here.
            let called = card::called(strokes, par).trim_end_matches('!').to_lowercase();
            let mut letters = called.chars();
            let called: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
            let what = if called.chars().count() > 12 { called } else { format!("{called} on hole {}", hole + 1) };
            Some((if strokes == 1 { 110.0 } else { 80.0 }, About::Cup, what))
        }
        Event::Finished => car(60.0, format!("Finished in {:.1} s", w.clock)),
        Event::FellIn if w.putt.is_some() => car(70.0, "The car went in too".into()),
        Event::FellIn => car(92.0, "Hole in one car".into()),
        Event::BallLost => car(40.0, "Ball overboard".into()),
        Event::TooFast => Some((45.0, About::Cup, "Too fast for the hole".into())),
        Event::GotOut(true) => car(65.0, fast("Bailed out")),
        Event::Evicted(_) => car(50.0, "Just borrowed".into()),
        Event::Disabled => car(55.0, "Broken down".into()),
        Event::Rammed(v) if v > 8.0 => car(42.0 + v.min(20.0), "Coming through".into()),
        Event::Pileup(_, force) if force > 14.0 => car(35.0, "Not my fault".into()),
        Event::HitOther(v) if v > 25.0 => car(36.0, "Not your ball".into()),
        Event::Hit(v) if v > 30.0 => car(20.0 + v * 0.15, format!("Hit at {}", units.speed(v))),
        Event::Threaded(_) => car(34.0, "Threaded it".into()),
        Event::CutUp(_, true, _) => car(33.0, "Threaded it".into()),
        Event::CutUp(left, ..) if left < 0.4 => car(28.0, "Last second".into()),
        Event::NearMiss(gap, _) if gap < 0.35 => car(30.0 - gap * 10.0, format!("Missed by {}", tiny(gap, units))),
        Event::WallPass(gap, points) if points > 40.0 => car(27.0, format!("{} from the wall", tiny(gap, units))),
        Event::Flew(seconds, ..) if seconds > 1.2 => car(30.0 + seconds * 8.0, format!("Airborne for {seconds:.1} s")),
        Event::Trick(sim::Move::Wheelie, seconds, points) if points > 60.0 => car(29.0, format!("Wheelie for {seconds:.1} s")),
        Event::Trick(sim::Move::Endo, seconds, points) if points > 60.0 => car(29.0, format!("Endo for {seconds:.1} s")),
        Event::Trick(sim::Move::Backflip, times, _) => car(37.0 + times * 3.0, if times > 1.0 { "Double backflip" } else { "Backflip" }.into()),
        Event::Trick(sim::Move::Frontflip, times, _) => car(37.0 + times * 3.0, if times > 1.0 { "Double front flip" } else { "Front flip" }.into()),
        Event::Drift(seconds, points) if points > 60.0 => car(29.0, format!("Drifted for {seconds:.1} s")),
        _ => None,
    }
}

/// How a getaway went, for whichever side of it this is.
pub fn ending(how: Ending) -> &'static str {
    match how {
        Ending::Busted => "Busted",
        Ending::Away => "Got away",
        Ending::Outlasted => "Nobody was caught",
        Ending::Gone => "The robber went home",
    }
}

fn tiny(meters: f32, units: Units) -> String {
    match units {
        Units::Standard => format!("{:.0} in", (meters * 39.37).max(1.0)),
        Units::Metric => format!("{:.0} cm", (meters * 100.0).max(1.0)),
    }
}

/// Part of what was kept, ready to be drawn.
#[derive(Clone)]
pub struct Cut {
    pub frames: Vec<Arc<Kept>>,
    pub from: f64,
    pub to: f64,
    pub moment: Option<Moment>,
    /// Who was there, for the paint of their cars.
    pub room: Option<Room>,
}

impl Cut {
    /// The last seconds up to `to`. None if there is next to nothing.
    pub fn new(ring: &VecDeque<Arc<Kept>>, moments: &VecDeque<Moment>, to: f64, room: Option<&Room>) -> Option<Self> {
        let first = ring.front()?.at + RUN_UP;
        let to = to.min(ring.back()?.at);
        let from = (to - LENGTH).max(first);
        if to - from < 1.0 {
            return None;
        }
        let frames = ring.iter().filter(|f| (from - RUN_UP - 0.05..=to + 0.05).contains(&f.at)).cloned().collect();
        let seen = moments.iter().filter(|m| (from + 0.3..=to).contains(&m.at));
        let moment = seen.max_by(|a, b| a.score.total_cmp(&b.score)).cloned();
        Some(Self { frames, from, to, moment, room: room.cloned() })
    }

    /// The part in slow motion.
    fn slow(&self) -> Option<(f64, f64)> {
        let m = self.moment.as_ref()?;
        let around = if m.about == About::Cup { DROP } else { SLOW };
        Some(((m.at + around.0).max(self.from), (m.at + around.1).min(self.to)))
    }

    /// Seconds of video.
    pub fn length(&self) -> f64 {
        self.to - self.from + self.slow().map_or(0.0, |(a, b)| (b - a) * (1.0 / PACE - 1.0))
    }

    /// Which moment is shown `t` seconds into the video. Before it begins, that of the run-up.
    pub fn at(&self, t: f64) -> f64 {
        let Some((a, b)) = self.slow() else { return self.from + t };
        let (before, within) = (a - self.from, (b - a) / PACE);
        if t < before {
            self.from + t
        } else if t < before + within {
            a + (t - before) * PACE
        } else {
            b + (t - before - within)
        }
    }

    /// The other way round.
    pub fn when(&self, at: f64) -> f64 {
        let Some((a, b)) = self.slow() else { return at - self.from };
        at - self.from + (at.clamp(a, b) - a) * (1.0 / PACE - 1.0)
    }

    pub fn is_slow(&self, at: f64) -> bool {
        self.slow().is_some_and(|(a, b)| (a..b).contains(&at))
    }

    /// The last frame at this moment or before it.
    pub fn frame(&self, at: f64) -> usize {
        self.frames.partition_point(|f| f.at <= at).saturating_sub(1)
    }

    pub fn scene(&self, at: f64) -> film::Frame {
        let i = self.frame(at);
        let a = &self.frames[i];
        let next = self.frames.get(i + 1).filter(|b| b.goes_on(a));
        let Some(b) = next else { return a.scene.clone() };
        blend(&a.scene, &b.scene, (((at - a.at) / (b.at - a.at)) as f32).clamp(0.0, 1.0))
    }

    /// Where to stand in slow motion. None leaves the camera behind the car.
    pub fn stand(&self, calm: bool) -> Option<Place> {
        let m = self.moment.as_ref()?;
        let w = &self.frames[self.frame(m.at)].scene.world;
        if w.road == Road::PuttPalace {
            // Walls and mills are everywhere, and the usual camera looks into the cup by itself.
            return None;
        }
        if m.about == About::Cup {
            return Some(Place::Cup);
        }
        let near = |f: &&Arc<Kept>| (f.at - m.at) as f32 > film::FROM && ((f.at - m.at) as f32) < film::TO;
        let near: Vec<&Arc<Kept>> = self.frames.iter().filter(near).collect();
        let one_piece = near.windows(2).all(|p| p[1].goes_on(p[0]) && p[1].scene.world.cut.map(|c| c.laps) == p[0].scene.world.cut.map(|c| c.laps));
        if near.len() < 20 || !one_piece {
            return None;
        }
        let frames: VecDeque<film::Frame> = near.iter().map(|f| f.scene.clone()).collect();
        let end = &frames[frames.len() - 1].world;
        let drives_on = end.foot.is_none() && (end.car.s - w.car.s).abs() > 45.0;
        let stand = match drives_on {
            // It would move a lot.
            true if calm => return None,
            true => Stand::along(&frames, w.tick)?,
            false => Stand::choose(&frames, w.tick, calm, None),
        };
        Some(Place::Road(Box::new(stand), m.at))
    }
}

pub enum Place {
    Road(Box<Stand>, f64),
    Cup,
}

impl Place {
    pub fn shot(&self, w: &World, at: f64) -> Shot {
        match self {
            Place::Road(stand, moment) => stand.shot(w, (at - moment) as f32),
            Place::Cup => {
                let ball = crate::track::at(w.road, w.ball.pos.x, w.ball.pos.y.max(0.0), w.ball.pos.s);
                let hole = by_hole(w, 0.0, 0.3, 0.0);
                let eye = by_hole(w, 5.2, 1.7, 5.5);
                // Follows the ball in from where it comes.
                let aim = hole.lerp(ball, (8.0 / ball.distance(hole).max(8.0)) * 0.6);
                (eye, aim, 44.0)
            }
        }
    }
}

impl Kept {
    /// Whether this follows the other one without a break.
    pub fn goes_on(&self, before: &Kept) -> bool {
        let (a, b) = (&before.scene.world, &self.scene.world);
        b.tick > a.tick && b.tick - a.tick < TICK_RATE / 2 && a.car.kind == b.car.kind && a.traffic.vehicles.len() == b.traffic.vehicles.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_motion_can_be_reckoned_both_ways() {
        let moment = |at, about| Some(Moment { at, score: 1.0, about, what: String::new() });
        for moment in [None, moment(7.0, About::Car), moment(3.2, About::Cup), moment(12.9, About::Car)] {
            let cut = Cut { frames: vec![], from: 3.0, to: 13.0, moment, room: None };
            for i in 0..=100 {
                let t = cut.length() * f64::from(i) / 100.0;
                assert!((cut.when(cut.at(t)) - t).abs() < 1e-6, "{t} {:?}", cut.moment);
            }
            assert!((cut.at(cut.length()) - cut.to).abs() < 1e-6);
        }
    }
}
