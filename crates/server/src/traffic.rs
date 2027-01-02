//! The traffic of one match. Undisturbed vehicles follow the clock, so players
//! know where they are. This decides about the others, and works out what has to
//! be said about them: only what players could not have guessed themselves.

use std::collections::BTreeMap;

use protocol::{Loose, Now, Setup, Shove};
use sim::{Body, CarKind, DT, Part, TICK_RATE, Walker, World};

/// Guesses further off than this are corrected.
const OFF: f32 = 0.15;
const OFF_ANGLE: f32 = 0.06;
const OFF_SPEED: f32 = 0.7;
/// Steps after which a vehicle is mentioned again anyway, while it moves and once
/// it has stopped. This puts right what players guessed wrong about their own crashes.
const REPEAT: (u32, u32) = (2 * TICK_RATE, 5 * TICK_RATE);
/// A shoved vehicle can be this far from where we have it, in meters.
const REACH: f32 = 40.0;
const MAX_SPEED: f32 = 140.0;
/// Shoves older than this are ignored, in steps.
const TOO_LATE: u32 = 3 * TICK_RATE;
/// Players' clocks may be this far ahead of ours, in steps.
const TOO_EARLY: u32 = TICK_RATE / 2;

/// A car that a meet lends is put back after this many steps with nobody this close to it, in meters.
const UNUSED: u32 = 60 * TICK_RATE;
const ALONE: f32 = 35.0;

/// Vehicle, step and what it was doing then.
pub type News = (u16, u32, Now);

/// What players believe about a vehicle, played forward like they do.
#[derive(Clone)]
struct Told {
    state: sim::Loose,
    at: u32,
}

#[derive(Clone)]
pub struct Traffic {
    world: World,
    /// By their tags, as in all that goes out. Only on the endless highway these aren't their places.
    told: BTreeMap<u16, Told>,
    /// Where everyone would be on the rails if nothing had happened.
    original: Vec<i64>,
    /// The last step at which each car that a meet lends was where it belongs, or somebody was near.
    minded: Vec<u32>,
}

impl Traffic {
    pub fn new(setup: &Setup) -> Self {
        let (road, world) = (sim::Road::from_index(setup.road), World::with_mode(setup.seed, setup.spacing(), setup.mode.into()));
        let world = if setup.is_getaway() { world.with_chase_on(road, protocol::NOBODY) } else { world.with_road(road) };
        let world = world
            .hosting()
            .with_harm(sim::Harm::from_index(setup.damage))
            .with_weather(setup.sky());
        // Everyone's world starts with the same queue behind the grid.
        let told = world.loose.iter().map(|&l| (l.vehicle as u16, Told { state: l, at: 0 })).collect();
        let original = world.traffic.vehicles.iter().map(|v| v.start).collect();
        let minded = vec![0; sim::meet::lent(road).len()];
        Self { world, told, original, minded }
    }

    pub fn road(&self) -> sim::Road {
        self.world.road
    }

    fn tell(&mut self, state: &sim::Loose) -> News {
        let ((vehicle, wire), tick) = (Loose::told(state, &self.world), self.world.tick);
        if let Some(state) = wire.heard(vehicle, &self.world) {
            self.told.insert(vehicle, Told { state, at: tick });
        }
        (vehicle, tick, Now::Loose(wire))
    }

    fn rails(&self, index: usize) -> News {
        let start = self.world.traffic.vehicles[index].start + i64::from(self.world.base()) * sim::UNITS;
        (self.world.tag(index), self.world.tick, Now::Rails(start))
    }

    /// On the endless highway: which part of it this is about, by where a player is from its very start.
    pub fn follow(&mut self, s: f32) {
        self.world.car.s = s - self.world.base() as f32;
    }

    #[cfg(test)]
    pub fn base(&self) -> f32 {
        self.world.base() as f32
    }

    /// Those that a player went by, between two places at two steps: how fast each of them went, and
    /// how much room there was at most, if the player was at `x`.
    pub fn passed(&self, from: (f32, u32), to: (f32, u32), x: f32) -> Vec<(f32, f32)> {
        let base = self.world.base() as f32;
        let ahead = |v: &Body, (s, tick): (f32, u32)| v.s - v.vs * (self.world.tick as f32 - tick as f32) * DT > s - base;
        let all = (0..self.world.traffic.vehicles.len()).filter_map(|i| self.world.vehicle(i));
        all.filter(|v| ahead(v, from) != ahead(v, to)).map(|v| (v.vs, (v.x - x).abs() - v.half_width)).collect()
    }

    /// Whose car is what. The slot is the place on the grid.
    pub fn with_player(mut self, slot: usize, car: CarKind, paint: u32) -> Self {
        self.world = self.world.with_player(slot, car, paint);
        self
    }

    /// The same once it has begun, for whoever comes in later.
    pub fn set_player(&mut self, slot: usize, car: CarKind, paint: u32) {
        self.world.set_player(slot, car, paint);
    }

    /// The places on the tees of the putting course.
    pub fn line_up(&mut self, row: sim::putt::Row, first: usize) {
        self.world.line_up(row, first, &[]);
    }

    /// The number of a player's own car.
    pub fn own(&self, slot: usize) -> u16 {
        self.world.own(slot) as u16
    }

    /// What a vehicle drives like.
    pub fn kind(&self, vehicle: u16) -> Option<CarKind> {
        Some(self.world.traffic.vehicles.get(vehicle as usize)?.kind.car())
    }

    /// What whoever finishes in a vehicle may keep.
    pub fn prize(&self, vehicle: u16) -> Option<CarKind> {
        self.world.prize(vehicle as u32)
    }

    /// Where a vehicle is that no player drives.
    pub fn place(&self, vehicle: u16) -> Option<Body> {
        self.world.vehicle(vehicle as usize)
    }

    /// Everything that nobody drives, where it is now.
    pub fn bodies(&self) -> impl Iterator<Item = Body> + '_ {
        (0..self.world.traffic.vehicles.len()).filter_map(|i| self.world.vehicle(i))
    }

    /// The next hole of the putting course, where nothing is left standing about.
    pub fn go_to_hole(&mut self, hole: u8, since: u32) {
        self.world.go_to_hole(hole.into(), since);
    }

    /// Whoever is getting into a vehicle.
    pub fn keeper(&self, vehicle: u16) -> Option<u8> {
        self.world.keeper(vehicle as u32)
    }

    /// Someone on foot wants to get in. The first one to ask becomes its keeper and
    /// everyone hears about it. Otherwise returns how it really is.
    pub fn grab(&mut self, vehicle: u16, who: u8, walker: &Walker) -> (bool, Option<News>) {
        if (vehicle as usize) >= self.original.len() {
            return (false, None);
        }
        if !self.world.grab(vehicle as u32, who, walker) {
            return (false, self.about(vehicle));
        }
        (true, self.world.loose_at(vehicle as usize).copied().map(|l| self.tell(&l)))
    }

    /// They didn't get in after all.
    pub fn let_be(&mut self, vehicle: u16, who: u8) {
        self.world.let_be(vehicle as u32, who);
    }

    /// Its keeper drives off in it.
    pub fn drive_off(&mut self, vehicle: u16) -> News {
        self.world.drive_off(vehicle as u32);
        self.told.remove(&vehicle);
        (vehicle, self.world.tick, Now::Driven)
    }

    /// A player got out and left it there.
    pub fn abandon(&mut self, vehicle: u16, body: Body, damage: sim::Damage) -> Option<News> {
        self.world.abandon(vehicle as u32, body, damage);
        self.world.loose_at(vehicle as usize).copied().map(|l| self.tell(&l))
    }

    /// Leaves it lying as it is: on its side, or still in the air.
    pub fn leave_tumbling(&mut self, vehicle: u16, y: f32, rise: f32, tilt: sim::Tilt) -> Option<News> {
        self.world.leave_tumbling(vehicle as u32, y, rise, tilt);
        self.world.loose_at(vehicle as usize).copied().map(|l| self.tell(&l))
    }

    /// The same for a bike, which falls over by itself from there.
    pub fn leave_leaning(&mut self, vehicle: u16, (y, rise, lean): (f32, f32, f32)) -> Option<News> {
        self.world.leave_leaning(vehicle as u32, y, rise, lean);
        self.world.loose_at(vehicle as usize).copied().map(|l| self.tell(&l))
    }

    /// Whether somebody has to turn it over before anything else.
    pub fn is_overturned(&self, vehicle: u16) -> bool {
        self.world.is_overturned(vehicle as u32)
    }

    /// Whoever is busy with their hands, and may be turning a car over.
    pub fn busy(&mut self, people: impl Iterator<Item = Walker>) {
        self.world.heavers.clear();
        self.world.heavers.extend(people);
    }

    /// What is broken on a vehicle that nobody sits in.
    pub fn damage(&self, vehicle: u16) -> Option<sim::Damage> {
        Some(self.world.loose_at(vehicle as usize)?.empty?.damage)
    }

    /// Meters from someone to a part of a vehicle, compared to how far they can reach.
    pub fn beyond_reach(&self, vehicle: u16, part: Part, walker: &Walker) -> Option<f32> {
        let body = &self.world.loose_at(vehicle as usize)?.body;
        Some(part.distance(body, walker) - Part::reach(body))
    }

    /// Settles what is broken on it, and says so to everyone.
    pub fn mend(&mut self, vehicle: u16, damage: sim::Damage) -> Option<News> {
        self.world.mend(vehicle as u32, damage);
        self.world.loose_at(vehicle as usize).copied().map(|l| self.tell(&l))
    }

    /// Moves everything up to a step. `cars` are the players', who get braked for.
    pub fn advance(&mut self, tick: u32, cars: Vec<Body>) -> Vec<News> {
        self.world.cars = cars;
        let base = self.world.base() as f32;
        self.world.cars.iter_mut().for_each(|c| c.s -= base);
        let mut news = Vec::new();
        let mut events = Vec::new();
        while self.world.tick < tick {
            let base = self.world.base();
            self.world.step_traffic(&mut events);
            events.clear();
            let back = (base - self.world.base()) as f32;
            if self.world.tick >= sim::GO_TICK {
                self.told.retain(|&vehicle, told| {
                    // Left behind for good on the endless highway.
                    let Some(index) = self.world.tagged(vehicle) else { return false };
                    told.state.body.s += back;
                    if !told.state.is_gone() {
                        let v = self.world.traffic.vehicles[index];
                        told.state.step(&v, self.world.road, self.world.traffic.hole, DT);
                    }
                    true
                });
            }
            for vehicle in std::mem::take(&mut self.world.railed) {
                self.told.remove(&self.world.tag(vehicle as usize));
                news.push(self.rails(vehicle as usize));
            }
        }
        let surprises: Vec<sim::Loose> =
            self.world.loose.iter().filter(|l| self.is_news(l)).copied().collect();
        news.extend(surprises.iter().map(|l| self.tell(l)));
        self.tidy(&mut news);
        news
    }

    /// Cars that a meet lends go back to where they belong and are repaired, once nobody has been near for a while.
    fn tidy(&mut self, news: &mut Vec<News>) {
        for i in 0..self.minded.len() {
            let Some(home) = sim::meet::home(self.world.road, i) else { continue };
            let apart = |a: &Body, b: &Body| (a.x - b.x).hypot(a.s - b.s);
            let strayed = self.world.loose_at(i).filter(|l| l.empty.is_some_and(|e| e.keeper.is_none())).is_some_and(|l| {
                let left = apart(&l.body, &home) > 1.0 || l.empty.is_some_and(|e| !e.damage.is_whole());
                left && self.world.cars.iter().all(|c| apart(c, &l.body).min(apart(c, &home)) > ALONE)
            });
            // Somebody may have left another car there.
            let clear = |v: Body| (v.x - home.x).abs() > v.half_width + home.half_width || (v.s - home.s).abs() > v.half_length + home.half_length;
            let free = || (0..self.original.len()).filter(|&v| v != i).filter_map(|v| self.world.vehicle(v)).all(clear);
            if !strayed || !free() {
                self.minded[i] = self.world.tick;
            } else if self.world.tick - self.minded[i] > UNUSED {
                self.world.park(i);
                news.extend(self.world.loose_at(i).copied().map(|l| self.tell(&l)));
            }
        }
    }

    fn is_news(&self, now: &sim::Loose) -> bool {
        let Some(Told { state: old, at }) = self.told.get(&self.world.tag(now.vehicle as usize)) else { return true };
        if now.is_gone() || old.is_gone() {
            return now.is_gone() != old.is_gone() && now.wrecked.is_none();
        }
        let (a, b) = (&now.body, &old.body);
        let off = (a.x - b.x).abs().max((a.s - b.s).abs()).max((a.y - b.y).abs() * 0.5);
        let speed = (a.vx - b.vx).abs().max((a.vs - b.vs).abs());
        let repeat = if self.world.tick < sim::GO_TICK {
            u32::MAX
        } else if a.vs.abs() + a.vx.abs() > 0.1 {
            REPEAT.0
        } else {
            REPEAT.1
        };
        off > OFF
            || speed > OFF_SPEED
            || sim::wrap(a.yaw - b.yaw).abs() > OFF_ANGLE
            || now.wrecked.is_some() != old.wrecked.is_some()
            || now.empty != old.empty
            || self.world.road.tumbles() && now.empty.is_some() && sim::wrap(now.roll - old.roll).abs() > OFF_ANGLE
            || (now.aim - old.aim).abs() > 0.4
            || self.world.tick - at > repeat
    }

    /// Takes in a player's collision, if it can be true. Either way returns what
    /// the vehicle is doing now, for whoever needs to know.
    pub fn shove(&mut self, shove: &Shove) -> (bool, Option<News>) {
        let Some(state) = shove.loose.heard(shove.vehicle, &self.world) else {
            return (false, None);
        };
        let (index, tick) = (state.vehicle as usize, self.world.tick);
        // Players' clocks may be a little ahead of ours.
        let ago = tick.saturating_sub(shove.tick);
        let since = (tick as f32 - shove.tick as f32) * DT;
        let b = &state.body;
        let near = self.world.vehicle(index).is_some_and(|v| {
            (v.s - v.vs * since - b.s).abs() < REACH && (v.x - v.vx * since - b.x).abs() < REACH / 2.0
        });
        let sane = self.world.road.keep_in(b.x, b.s, 0.0) == b.x
            && (-sim::HOLE_DEPTH - 0.1..30.0).contains(&b.y)
            && b.vx.abs().max(b.vs.abs()) < MAX_SPEED
            && state.rise.abs() < 30.0
            && b.spin.abs().max(state.roll_speed.abs()) < 32.0;
        if tick < sim::GO_TICK || ago > TOO_LATE || shove.tick > tick.saturating_add(TOO_EARLY) || !near || !sane {
            return (false, self.about(shove.vehicle));
        }
        let mut state = state;
        if since < 0.0 {
            // Back to where it is by our clock. That has to be near as well.
            state.body.s += state.body.vs * since;
            state.body.x = self.world.road.keep_in(state.body.x, state.body.s, 0.0);
            if self.world.vehicle(index).is_none_or(|v| (v.s - state.body.s).abs() >= REACH) {
                return (false, self.about(shove.vehicle));
            }
        }
        if let Some(l) = self.world.loose_at(index) {
            // Who sits in it is not for them to say.
            (state.empty, state.aim) = (l.empty, l.aim);
        } else {
            (state.empty, state.aim) = (None, self.world.traffic.line(index, b.s).0);
        }
        if state.empty.is_some() {
            state.wrecked = Some(0.0);
        }
        self.world.settle(state, ago);
        let now = self.world.loose_at(index).copied();
        (true, now.map(|l| self.tell(&l)))
    }

    /// What one vehicle is doing.
    fn about(&self, vehicle: u16) -> Option<News> {
        let index = self.world.tagged(vehicle)?;
        Some(match self.world.loose_at(index) {
            Some(l) => (vehicle, self.world.tick, Now::Loose(Loose::told(l, &self.world).1)),
            None if self.world.is_absent(index) => (vehicle, self.world.tick, Now::Driven),
            None => self.rails(index),
        })
    }

    /// Everything that is not where the clock alone would have it, for someone who
    /// has missed a part.
    pub fn all(&self) -> Vec<News> {
        let moved = |&i: &usize| {
            self.world.loose_at(i).is_some() || self.world.is_absent(i) || self.world.traffic.vehicles[i].start != self.world.first_start(i).unwrap_or(self.original[i])
        };
        (0..self.original.len()).filter(moved).filter_map(|i| self.about(self.world.tag(i))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::Mode;

    fn setup() -> Setup {
        Setup { mode: Mode::Race, road: 1, seed: 4, density: 2, damage: 1, weather: 0, contact: false, balls: true, carts: true, evening: Default::default(), silly: None, begins: 0, aim_line: true }
    }

    /// Follows the news like a player who doesn't touch anything.
    fn follow(world: &mut World, news: &[News]) {
        for &(vehicle, tick, now) in news {
            match now {
                Now::Loose(l) => {
                    let state = l.on(&world.traffic, vehicle).unwrap();
                    world.settle(state, world.tick - tick);
                }
                Now::Rails(start) => world.rail(vehicle as u32, start as i64),
                Now::Driven => world.drive_off(vehicle as u32),
            }
        }
    }

    /// Somebody leaves a borrowed car across the lot, broken. It is back once nobody has been near for a minute, and not before.
    #[test]
    fn a_borrowed_car_finds_its_way_back() {
        let road = sim::Road::CarMeet;
        let mut server = Traffic::new(&Setup { road: road.index(), ..setup() });
        let home = sim::meet::home(road, 0).unwrap();
        let near = |b: Body| (b.x - home.x).abs().max((b.s - home.s).abs()) < 0.1;
        let run = |server: &mut Traffic, seconds: u32, car: Body| -> Vec<News> {
            (0..seconds * 60).flat_map(|_| server.advance(server.world.tick + 4, vec![car])).collect()
        };
        let far = Body { s: home.s + 110.0, ..home };
        run(&mut server, 70, far);
        assert!(near(server.place(0).unwrap()));
        server.drive_off(0);
        let left = Body { x: 0.0, s: home.s + 50.0, ..home };
        server.abandon(0, left, sim::Damage::wreck(1));
        run(&mut server, 70, Body { x: 5.0, ..left });
        assert!(!near(server.place(0).unwrap()), "somebody was with it");
        let news = run(&mut server, 70, far);
        assert!(near(server.place(0).unwrap()) && server.damage(0).unwrap().is_whole());
        assert!(news.iter().any(|n| n.0 == 0 && matches!(n.2, Now::Loose(_))));
        // Whoever comes later hears of every one of them.
        assert!((0..sim::meet::lent(road).len()).all(|i| server.all().iter().any(|n| n.0 == i as u16)));
    }

    /// A stopped car makes a jam. Someone who only hears the news 25 steps late
    /// must see nearly the same as the server, and someone who comes back later too.
    #[test]
    fn news_is_enough_to_see_the_same_pile_up() {
        let mut server = Traffic::new(&setup());
        let spacing = protocol::SPACINGS[2];
        let guided = || {
            let mut w = World::with_mode(4, spacing, sim::Mode::Race).with_road(server.road());
            w.guide(&[]);
            w.show_intro();
            // Out of the way.
            w.car.s = 4000.0;
            w
        };
        let (mut player, mut late) = (guided(), guided());
        let index = (0..server.original.len())
            .find(|&i| {
                let v = server.world.traffic.vehicles[i];
                v.speed > 0.0 && (900.0..1100.0).contains(&server.world.traffic.position(i, 11.0))
            })
            .unwrap();
        let mut line: Vec<(u32, Vec<News>)> = Vec::new();
        let mut count = 0;
        let mut worst: f32 = 0.0;
        let mut busy = std::time::Duration::ZERO;
        while server.world.tick < sim::GO_TICK + 30 * TICK_RATE {
            // Someone parked next to the wreck.
            let v = server.world.vehicle(index);
            let car = v.map(|v| Body { x: 12.0, s: v.s - 30.0, vs: 0.0, vx: 0.0, ..v });
            let began = std::time::Instant::now();
            let mut news = server.advance(server.world.tick + 4, car.into_iter().collect());
            busy += began.elapsed();
            if server.world.tick == 11 * TICK_RATE {
                let b = server.world.vehicle(index).unwrap();
                let state = sim::Loose {
                    vehicle: index as u32,
                    body: Body { vx: 6.0, vs: -10.0, spin: 3.0, ..b },
                    rise: 0.0,
                    roll: 0.0,
                    roll_speed: 0.0,
                    wrecked: Some(0.0),
                    accel: 0.0,
                    aim: 0.0,
                    empty: None,
                };
                let tick = server.world.tick;
                let (vehicle, loose) = (index as u16, Loose::of(&state));
                let (taken, told) = server.shove(&Shove { mark: 1, tick, vehicle, loose });
                assert!(taken);
                news.extend(told);
                let far = Loose { s: loose.s + 900_00, ..loose };
                assert!(!server.shove(&Shove { mark: 1, tick, vehicle, loose: far }).0);
                assert!(!server.shove(&Shove { mark: 1, tick: 0, vehicle, loose }).0);
                // Where it would be ten seconds from now, at the 10 m/s that it goes backwards.
                let ahead = Loose { s: loose.s - 100_00, ..loose };
                assert!(!server.shove(&Shove { mark: 1, tick: tick + 10 * TICK_RATE, vehicle, loose: ahead }).0);
                assert_eq!(server.shove(&Shove { mark: 1, tick, vehicle: 9999, loose }), (false, None));
            }
            count += news.len();
            line.push((server.world.tick + 25, news));
            while player.tick < server.world.tick {
                player.step(sim::Input::default(), &mut Vec::new());
            }
            while line.first().is_some_and(|l| l.0 <= player.tick) {
                follow(&mut player, &line.remove(0).1);
            }
            if server.world.tick % 240 == 0 {
                for i in 0..server.original.len() {
                    let (Some(a), Some(b)) = (server.world.vehicle(i), player.vehicle(i)) else { continue };
                    let d = (a.s - b.s).abs().min(5400.0 - (a.s - b.s).abs());
                    worst = worst.max(d);
                }
            }
        }
        println!("{:.2}% of a processor core", busy.as_secs_f64() / 40.0 * 100.0);
        println!("{count} pieces of news in 30 s, worst difference {worst:.2} m, {} loose", server.world.loose.len());
        assert!(worst < 3.0, "{worst}");
        while late.tick < server.world.tick {
            late.step(sim::Input::default(), &mut Vec::new());
        }
        // Whoever the server doesn't mention is back on the rails.
        let all = server.all();
        for l in late.loose.clone() {
            if !all.iter().any(|n| n.0 as u32 == l.vehicle) {
                late.rail(l.vehicle, server.original[l.vehicle as usize]);
            }
        }
        follow(&mut late, &all);
        for i in 0..server.original.len() {
            let (Some(a), Some(b)) = (server.world.vehicle(i), late.vehicle(i)) else { continue };
            assert!((a.s - b.s).abs() < 0.02, "vehicle {i}: {} and {}", a.s, b.s);
        }
    }
}
