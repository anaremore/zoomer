//! Style points for what a mode is about, on top of those that the rules give for driving well (`World::style`).
//! They are only money for the garage: they take no strokes off and decide no match, so the rules and the server
//! know nothing of them.

use sim::{Event, PLAYERS, Phase, World, chase::Ending, downhill};

/// For getting to the end of anything, and for every minute it took. A bad round is still worth something.
const DONE: (f32, f32) = (150.0, 60.0);
/// No round pays for more minutes than this.
const MINUTES: f32 = 6.0;
/// For winning against anybody. Style has to pay more than the result does.
pub const WON: u32 = 300;

const ACE: f32 = 1500.0;
/// For every stroke under par, and for par itself.
const UNDER: (f32, f32) = (400.0, 100.0);
const OFF_THE_WALL: f32 = 250.0;
/// For hitting somebody else's ball, and how often that pays on one hole.
const SENT_AWAY: (f32, u8) = (150.0, 2);

/// In Getaway: a swap that nobody saw, getting out of sight, and out of an arrest that was this far.
const SWAPPED: f32 = 400.0;
const LOST_THEM: f32 = 150.0;
const SLIPPED: (f32, f32) = (400.0, 0.4);
const AWAY: f32 = 600.0;
const OUTLASTED: f32 = 400.0;
const BAG: f32 = 80.0;
/// The police: for being there at an arrest, with somebody else on another side, and for loot that falls out near them.
const ARREST: f32 = 700.0;
const BOXED: f32 = 300.0;
const LOOT: f32 = 120.0;
const NEAR: f32 = 40.0;
/// Somebody who goes in and out of sight all the time is paid for it once in so many steps.
const PATIENCE: u32 = 12 * sim::TICK_RATE;

/// Down the hill: a second in the slipstream, a giant ball that went by this close, and nothing touched all the way.
const LEE: f32 = 70.0;
const DODGED: (f32, f32) = (250.0, 1.6);
const CLEAN: f32 = 700.0;

/// What there is to say about it, and for how many seconds.
pub type Said = Option<(String, f32)>;

#[derive(Clone, Debug, Default)]
pub struct Purse {
    /// What earned how much.
    items: Vec<(&'static str, f32)>,
    /// It has been paid out.
    pub paid: bool,
    /// Something was touched on the way down.
    bumped: bool,
    /// The ball has been off a wall since it was hit, and how many others it sent away on this hole.
    walls: bool,
    sent: u8,
    /// How the chase was a moment ago, how far the arrest was, and when getting out of sight last paid.
    chase: Option<sim::chase::Chase>,
    peak: f32,
    unseen: u32,
    /// Seconds in the slipstream, and whether each giant was still behind.
    lee: f32,
    giants: Vec<(i32, bool)>,
}

impl Purse {
    pub fn total(&self) -> f32 {
        self.items.iter().map(|i| i.1).sum()
    }

    pub fn items(&self) -> &[(&'static str, f32)] {
        &self.items
    }

    fn add(&mut self, what: &'static str, points: f32) {
        match self.items.iter_mut().find(|i| i.0 == what) {
            Some(item) => item.1 += points,
            None => self.items.push((what, points)),
        }
    }

    /// The first finish of today's drive.
    pub fn today(&mut self) {
        self.add("today's drive", crate::daily::BONUS);
    }

    fn pays(&mut self, what: &'static str, points: f32) -> Said {
        self.add(what, points);
        Some((format!("{}  +{points:.0}", what.to_uppercase()), 1.2))
    }

    /// Whoever got to the end is paid for the time it took.
    fn done(&mut self, w: &World) {
        self.add("finished", (DONE.0 + DONE.1 * (w.clock / 60.0).min(MINUTES)).round());
    }

    /// Something has just happened in this world.
    pub fn hears(&mut self, w: &World, event: &Event) -> Said {
        match *event {
            Event::Hit(_) => self.walls = false,
            Event::BallBarrier => self.walls = true,
            Event::NextHole(_) => (self.walls, self.sent) = (false, 0),
            Event::HitOther(_) if w.putt.is_some() && self.sent < SENT_AWAY.1 => {
                self.sent += 1;
                // The game has something to say about that already.
                self.add("sent away", SENT_AWAY.0);
            }
            Event::Sunk(hole, strokes) => {
                let par = sim::putt::holes()[usize::from(hole)].par;
                if strokes == 1 {
                    self.add("holes in one", ACE);
                } else if strokes < par {
                    self.add("under par", UNDER.0 * (par - strokes) as f32);
                } else if strokes == par {
                    self.add("par", UNDER.1);
                }
                if std::mem::take(&mut self.walls) {
                    self.add("off the wall", OFF_THE_WALL);
                }
            }
            Event::Bump(_) | Event::Crash | Event::Shoved(_) => self.bumped = true,
            Event::Holed | Event::RoundOver | Event::Finished => {
                if w.is_downhill() && !self.bumped && w.crashes == 0 {
                    self.add("clean run", CLEAN);
                }
                self.done(w);
            }
            _ => {}
        }
        None
    }

    /// Looks at the world once per picture, `dt` seconds after the last time.
    pub fn sees(&mut self, w: &World, dt: f32) -> Said {
        if self.paid || w.phase != Phase::Playing {
            return None;
        }
        if w.is_downhill() { self.down(w, dt) } else { self.chased(w) }
    }

    fn down(&mut self, w: &World, dt: f32) -> Said {
        if w.in_lee() {
            self.lee += dt;
        } else if self.lee > 0.0 {
            let seconds = std::mem::take(&mut self.lee);
            if seconds > 1.0 {
                return self.pays("slipstream", (seconds.min(12.0) * LEE).round());
            }
        }
        if w.twist != Some(sim::Twist::Fore) {
            return None;
        }
        let spec = w.car.kind.spec();
        let (car, room) = (&w.car, downhill::GIANT + spec.half_width + DODGED.1);
        let near: Vec<(i32, bool, bool)> =
            downhill::giants(w.tick).filter(|g| (g.s - car.s).abs() < 40.0).map(|g| (g.number, g.s < car.s, (g.x - car.x).abs() < room)).collect();
        let dodged = near.iter().any(|n| !n.1 && n.2 && self.giants.contains(&(n.0, true)));
        self.giants = near.into_iter().map(|n| (n.0, n.1)).collect();
        if dodged && w.crashed <= 0.0 && w.invulnerable <= 0.0 { self.pays("dodged", DODGED.0) } else { None }
    }

    fn chased(&mut self, w: &World) -> Said {
        let now = w.chase?;
        let Some(was) = self.chase.replace(now) else { return None };
        let here = w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s));
        let near = |b: sim::Body, far: f32| (b.x - here.0).abs().hypot(b.s - here.1) < far;
        self.peak = self.peak.max(now.bar);
        if now.ending.is_some() && was.ending.is_none() {
            return self.ends(w, now, near);
        }
        if now.robber == w.me {
            if now.unknown > was.unknown {
                return self.pays("swapped cars", SWAPPED);
            }
            if self.peak > SLIPPED.1 && now.bar < 0.02 {
                let peak = std::mem::take(&mut self.peak);
                return self.pays("slipped away", (SLIPPED.0 * peak).round());
            }
            if was.in_sight && !now.in_sight && w.tick > self.unseen {
                self.unseen = w.tick + PATIENCE;
                return self.pays("lost them", LOST_THEM);
            }
        // Being paid would show that the robber who hides is right here.
        } else if now.in_sight && now.bags < was.bags && w.rival(now.robber).is_some_and(|b| near(b, NEAR)) {
            return self.pays("loot", LOOT * f32::from(was.bags - now.bags));
        }
        None
    }

    /// The board says how it went, so nothing is said here.
    fn ends(&mut self, w: &World, now: sim::chase::Chase, near: impl Fn(sim::Body, f32) -> bool) -> Said {
        let ending = now.ending?;
        if ending == Ending::Gone {
            return None;
        }
        if now.robber == w.me {
            match ending {
                Ending::Away => self.add("got away", AWAY + BAG * f32::from(now.bags)),
                Ending::Outlasted => self.add("still free", OUTLASTED + BAG * f32::from(now.bags)),
                _ => {}
            }
        } else if ending == Ending::Busted && let Some(robber) = w.rival(now.robber) && near(robber, NEAR) {
            self.add("arrest", ARREST);
            let mates = (0..PLAYERS as u8).filter(|id| *id != w.me && *id != now.robber).filter_map(|id| w.rival(id));
            if mates.into_iter().any(|b| (b.x - robber.x).hypot(b.s - robber.s) < sim::chase::NEAR) {
                self.add("boxed in", BOXED);
            }
        }
        self.done(w);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bank shot counts for the stroke that goes in, and not for one before it.
    #[test]
    fn only_the_last_stroke_goes_off_the_wall() {
        let w = World::with_mode(1, sim::SPACINGS[0], sim::Mode::Golf).with_road(sim::Road::PuttPalace);
        let earns = |events: &[Event]| {
            let mut purse = Purse::default();
            events.iter().for_each(|e| _ = purse.hears(&w, e));
            purse.total()
        };
        let par = sim::putt::holes()[0].par;
        let banked = earns(&[Event::Hit(5.0), Event::BallBarrier, Event::Sunk(0, par)]);
        let straight = earns(&[Event::Hit(5.0), Event::BallBarrier, Event::Hit(5.0), Event::Sunk(0, par)]);
        assert_eq!((banked, straight), (UNDER.1 + OFF_THE_WALL, UNDER.1));
    }
}
