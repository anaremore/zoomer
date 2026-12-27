//! Hard Drive: over the green board of an old computer, onto its spinning disk, and off that towards the fan.
//!
//! The disk is a floor that moves. Whatever is on it rides along, and whoever leaves it at its end keeps the speed. It
//! depends on nothing but the place, see `Road::carry`, and so it is the same for everybody and needs no clock.

use crate::{studio::Ramp, *};

/// Half as wide as the middle of the road that is kept clear of traffic.
const MIDDLE: f32 = 3.7;

/// One turns half round on the disk. Behind it the road is straight to the end, or a bend would eat up what the disk gives.
pub(crate) const BENDS: [(f32, f32, f32); 4] =
    [(150.0, 340.0, 220.0), (640.0, 800.0, -130.0), (1120.0, 1290.0, 150.0), (1390.0, 2060.0, -200.0)];
/// Up a hill, from which the whole disk can be seen, and down to it.
pub(crate) const CLIMBS: [(f32, f32, f32); 3] = [(830.0, 1130.0, 34.0), (1180.0, 1395.0, -26.0), (2085.0, 2330.0, -8.0)];

pub const RAMPS: [Ramp; 2] =
    [Ramp { lip: 440.0, long: 28.0, kick: 0.10, back: 9.0 }, Ramp { lip: 2400.0, long: 28.0, kick: 0.10, back: 9.0 }];
/// Loose stuff behind the first ramp. Whoever takes that fast enough flies over it.
pub const CRUMBS: (f32, f32) = (452.0, 492.0);
/// What stands across the road behind the second one.
pub const BUG: Deck = Deck { from: 2425.0, to: 2467.0, under: 9.5, top: 24.0 };
pub(crate) const DECKS: [Deck; 1] = [BUG];

// --------------------------------------------------------------------- Disk

/// The middle of the disk is `HUB.0` to the left of the road at `HUB.1`.
pub const HUB: (f32, f32) = (200.0, 1725.0);
pub const RADIUS: f32 = 203.7;
/// It turns once in so many steps.
pub const TURN: u32 = 48 * TICK_RATE;
/// How fast that is under the middle of the road (m/s).
pub const SPEED: f32 = 26.18;
/// Where it begins to take along what drives onto it, where it does so for good, where it begins to let go, and its end.
pub const ON: (f32, f32) = (1376.0, 1436.0);
pub const OFF: (f32, f32) = (2034.0, 2074.0);
/// Its edge, across the road: up to the first it carries for good, and behind the second not at all.
pub const RIM: (f32, f32) = (2.6, 4.1);
/// It never carries less than this share, or a ball that lies still would never get to the end.
const LEAST: f32 = 0.3;
/// Up to here an engine doesn't mind that the car is faster than it should be in this gear.
const GETS_USED: f32 = 90.0;

/// How well it carries at `s`, 0..1.
fn along(s: f32) -> f32 {
    if s <= ON.0 || s >= OFF.1 {
        return 0.0;
    }
    let share = ((s - ON.0) / (ON.1 - ON.0)).min((OFF.1 - s) / (OFF.1 - OFF.0)).min(1.0);
    LEAST + (1.0 - LEAST) * share * share * (3.0 - 2.0 * share)
}

fn rim(x: f32) -> f32 {
    ((RIM.1 - x) / (RIM.1 - RIM.0)).clamp(0.0, 1.0)
}

/// See `Road::carry`.
pub(crate) fn carry(x: f32, s: f32) -> Option<f32> {
    (s > ON.0 && s < OFF.1 && x < RIM.1).then(|| SPEED * along(s) * rim(x))
}

/// The disk lets go of something that rode from one place to another, both along the road. What it no longer carries
/// is now its own speed `vs`, unless that is more than `most`. Tells how much.
pub(crate) fn sling(x: f32, (from, to): (f32, f32), vs: f32, most: f32) -> Option<f32> {
    if to <= OFF.0 || from >= OFF.1 || to <= from || x >= RIM.1 {
        return None;
    }
    let lost = SPEED * rim(x) * (along(from.max(OFF.0)) - along(to));
    let more = lost.min(most - vs);
    (more > 0.0).then_some(more)
}

/// Whether a car is being thrown here, or just was. Then it goes faster than its gear can.
pub(crate) fn throws(road: Road, s: f32) -> bool {
    road == Road::HardDrive && s > OFF.0 && s < OFF.1 + GETS_USED
}

/// Balls slower than this stay on the disk (m/s).
pub(crate) const SLOW: f32 = 10.0;

// -------------------------------------------------------------------- Ports

/// Nobody drives against the turn of the disk. Traffic the other way goes into a port behind its end and comes out of
/// another before its beginning, as if it was sent through a cable below: where it goes in, and where it comes out.
/// In between it keeps to its rails, and is nowhere on the road.
pub const PORTS: (f32, f32) = (2095.0, 1355.0);
/// Whoever drives towards the first one still sees what stands this close behind it, and those in the cable see
/// what stands this close before the second.
const IN_SIGHT: f32 = 6.0;

/// Whether something that drives the other way is in the cable: `s` is its middle. As long as any of it shows at
/// either end, all of it is on the road.
pub fn in_cable(s: f32, half_length: f32) -> bool {
    s + half_length < PORTS.0 && s - half_length > PORTS.1
}

/// Whether a driver has to mind something at `at`, which is in the cable or not. Those in the cable see each other and
/// what is in the way where they come out. All others see nobody in there, and those who drive towards the
/// port they go into don't mind what is on the disk behind it, as they never get there.
pub(crate) fn minds(road: Road, (sent, towards): (bool, bool), (at, in_it): (f32, bool)) -> bool {
    if road != Road::HardDrive {
        true
    } else if sent {
        in_it || at < PORTS.1 + IN_SIGHT
    } else if towards {
        in_it || at > PORTS.0 - IN_SIGHT
    } else {
        !in_it
    }
}

// ------------------------------------------------------------------- Blocks

/// Blocks of data stand on the disk and go round with it, in rows across the road: one place in each of the two lanes
/// on the left, and two in the middle, which is twice as wide. None stands over the rim.
pub const PLACES: [f32; 4] = [-9.25, -5.55, -1.85, 1.6];
/// The rows around the disk, with a bit for every place that has a block. Each leaves a way through, and whoever
/// came through one finds a way through the next that is at most one place to the side.
pub const ROWS: [u8; 16] = [
    0b0011, 0b1001, 0b1100, 0b1000, 0b1001, 0b0011, 0b0001, 0b1001,
    0b1100, 0b1001, 0b0011, 0b0001, 0b1001, 0b1100, 0b1000, 0b1001,
];
/// Half as wide and half as long as one is, and how high: a van, that a coupe can see over.
pub const BLOCK: (f32, f32) = (1.0, 1.0);
pub const BLOCK_HIGH: f32 = 1.8;
/// They are written where the disk has taken hold of everything, and read again where it begins to let go. Before
/// and behind that they lie flat in it. Standing up and lying down takes so many meters of the way.
pub const STAND: (f32, f32) = (1416.0, 2047.0);
pub const RISES: f32 = 13.0;
/// Where a row is at the step at which the disk begins a turn, if it is the first one. The road is in the middle of
/// its way round.
const FROM: f32 = 1096.0;
/// What one takes of the speed of a ball, as plywood and suitcases do.
const TAKES: f32 = 0.35;
/// Slower than this, nothing loses any speed to one (m/s).
const GENTLY: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    /// Its bit in `World::strewn`.
    pub number: u32,
    pub x: f32,
    pub s: f32,
    /// How far it has stood up, 0..1.
    pub up: f32,
}

impl Block {
    /// Up far enough to be in the way.
    pub fn stands(&self) -> bool {
        self.up > 0.5
    }

    /// Whether something low enough touches it: `size` is half as wide and half as long.
    fn meets(&self, (x, s): (f32, f32), size: (f32, f32)) -> bool {
        self.stands() && (x - self.x).abs() < BLOCK.0 + size.0 && (s - self.s).abs() < BLOCK.1 + size.1
    }
}

/// All of them at this step of `World::beat`, wherever they are on their way round.
pub fn blocks(tick: u32) -> impl Iterator<Item = Block> {
    let each = TURN / ROWS.len() as u32;
    let mut number = 0;
    (0..ROWS.len()).flat_map(move |row| {
        let s = FROM + ((tick % TURN + row as u32 * each) % TURN) as f32 * (SPEED / TICK_RATE as f32);
        let up = ((s - STAND.0).min(STAND.1 - s) / RISES).clamp(0.0, 1.0);
        (0..PLACES.len()).filter(move |place| ROWS[row] & 1 << place != 0).map(move |place| (PLACES[place], s, up))
    })
    .map(move |(x, s, up)| {
        number += 1;
        Block { number: number - 1, x, s, up }
    })
}

/// What the bot should keep clear of on its way from `s`: those that stand, and those that will by the time it is
/// there. `gone` are the ones that somebody has burst.
pub(crate) fn in_way(s: f32, way: f32, tick: u32, gone: u32) -> impl Iterator<Item = studio::Block> {
    let near = move |b: &Block| (-40.0..260.0).contains(&((b.s - s) * way));
    let there = move |b: &Block| gone & 1 << b.number == 0 && b.s > STAND.0 - 60.0 && b.s < STAND.1 - RISES;
    blocks(tick).filter(there).filter(near).map(|b| (b.x, b.s, BLOCK.0, BLOCK.1))
}

// --------------------------------------------------------------------- Road

pub(crate) fn ground(x: f32, s: f32) -> Ground {
    if x.abs() > ROUGH || x.abs() < MIDDLE && s > CRUMBS.0 && s < CRUMBS.1 { Ground::Gravel } else { Ground::Road }
}

impl Car {
    /// Takes the car along after a step that began at `from`, and throws it at the end.
    pub(crate) fn ride_disk(&mut self, road: Road, from: f32, dt: f32) {
        if let Some(c) = road.carry(self.x, self.s) {
            self.s += c * dt;
        }
        let mut b = self.body();
        if let Some(more) = sling(b.x, (from, b.s), b.vs, self.kind.spec().boost_top_speed) {
            b.vs += more;
            self.take(&b);
        }
    }
}

/// How wide the part in the middle is that traffic keeps out of, to each side. Nothing on any other road.
pub(crate) fn middle(road: Road) -> f32 {
    if road == Road::HardDrive { MIDDLE } else { 0.0 }
}

impl World {
    /// Takes the traffic out of the middle of the road.
    pub(crate) fn open_harddrive(&mut self) {
        self.keep_traffic(|v| v.x.abs() > MIDDLE);
        self.traffic.invite(Road::HardDrive);
        self.quarry = Some(quarry::Flight::default());
        self.hold_traffic(GRID + 30.0, GRID - ROW - 14.0);
        self.refresh_ahead();
    }

    /// How fast the ground under a vehicle moves. Those who drive in the traffic are on rails, also across the disk.
    pub(crate) fn carried(&self, index: usize, b: &Body) -> Option<f32> {
        let c = self.road.carry(b.x, b.s)?;
        let rides = self.loose_at(index).is_some_and(|l| l.wrecked.is_some() || l.empty.is_some());
        rides.then_some(c)
    }

    /// Whether a vehicle with this body is in the cable. Its driver may have braked for something in there, but whatever
    /// is a wreck, has nobody in it, or was pushed out of its lanes, is on the disk like anything else.
    pub(crate) fn is_sent(&self, index: usize, b: &Body) -> bool {
        self.road == Road::HardDrive
            && self.traffic.vehicles[index].speed < 0.0
            && in_cable(b.s, b.half_length)
            && self.loose_at(index).is_none_or(|l| l.wrecked.is_none() && l.empty.is_none() && b.x < -MIDDLE)
    }

    /// The same for one that is on the rails at `s`.
    pub(crate) fn is_railed_sent(&self, index: usize, s: f32) -> bool {
        let v = &self.traffic.vehicles[index];
        self.road == Road::HardDrive && v.speed < 0.0 && in_cable(s, v.kind.size().2)
    }

    /// Where a vehicle is that is in the cable right now, for whoever wants to show that it is coming.
    pub fn sent(&self, index: usize) -> Option<Body> {
        if self.road != Road::HardDrive || self.traffic.vehicles.get(index).is_none_or(|v| v.speed >= 0.0) {
            return None;
        }
        let body = match self.loose_at(index) {
            Some(l) => l.body,
            None => self.traffic.body(index, self.time),
        };
        self.is_sent(index, &body).then_some(body)
    }

    /// What comes out of the port beside the car was never ahead of it, so nobody has passed it.
    pub(crate) fn watch_port(&mut self) {
        if self.road != Road::HardDrive || (self.car.s - PORTS.1).abs() > 60.0 {
            return;
        }
        for i in 0..self.ahead.len() {
            if let Some(b) = self.sent(i).filter(|b| b.s < PORTS.1 + 30.0) {
                self.ahead[i] = b.s > self.car.s;
            }
        }
    }

    /// Whether a block is burst, until it is written again.
    pub fn is_burst(&self, block: &Block) -> bool {
        self.strewn.is_some_and(|all| all & 1 << block.number != 0)
    }

    /// The blocks on the disk among everything that can run into them. They give way like straw.
    pub(crate) fn mind_blocks(&mut self, events: &mut Vec<Event>) {
        if self.road != Road::HardDrive {
            return;
        }
        let was = self.strewn.unwrap_or(0);
        let mut gone = was;
        let mut standing = Vec::new();
        for b in blocks(self.beat(self.tick)) {
            if b.up <= 0.0 {
                // It is written anew before it comes round.
                gone &= !(1 << b.number);
            } else if b.stands() && gone & 1 << b.number == 0 {
                standing.push(b);
            }
        }
        if standing.is_empty() {
            self.strewn = (gone != 0).then_some(gone);
            return;
        }
        let road = self.road;
        let low = |y: f32, x: f32, s: f32| (-0.1..BLOCK_HIGH).contains(&(y - road.floor(x, s)));
        let through = |b: &Body| standing.iter().filter(|block| low(b.y, b.x, b.s) && block.meets((b.x, b.s), b.span())).fold(0, |all, block| all | 1 << block.number);
        // Whoever comes behind somebody else finds the way clear, and what slides about on the disk clears it too.
        let cars = self.seen_rivals().map(|b| through(&b)).fold(0, |all, one| all | one);
        let loose = self.loose.iter().filter(|l| !l.is_gone() && !self.is_sent(l.vehicle as usize, &l.body));
        gone |= cars | loose.map(|l| through(&l.body)).fold(0, |all, one| all | one);
        let car = self.car;
        let size = car.extent(&car.kind.spec());
        let met = standing.iter().find(|b| gone & 1 << b.number == 0 && b.meets((car.x, car.s), size));
        if self.foot.is_none() && low(car.fall.y, car.x, car.s) && let Some(block) = met {
            gone |= 1 << block.number;
            // As seen from the block, which rides along too.
            let on = car.velocity_s() + self.road.carry(car.x, car.s).unwrap_or(0.0) - SPEED;
            if on > GENTLY && self.crashed <= 0.0 {
                self.plough(block.x - car.x, BLOCK.0, events);
            } else {
                events.push(Event::Bump(1.0));
            }
        }
        let balls = std::iter::once(&mut self.ball).chain(self.guests.iter_mut().map(|g| &mut g.ball));
        for ball in balls.filter(|ball| !ball.teed && ball.pos.y - BALL_RADIUS < BLOCK_HIGH) {
            let half = BALL_RADIUS * 0.5;
            let Some(block) = standing.iter().find(|b| gone & 1 << b.number == 0 && b.meets((ball.pos.x, ball.pos.s), (half, half))) else { continue };
            gone |= 1 << block.number;
            if ball.vel.s.abs() > GENTLY {
                ball.vel.s *= 1.0 - TAKES;
            }
        }
        self.strewn = (gone != 0).then_some(gone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alone(car: CarKind, x: f32, s: f32) -> World {
        let mut w = World::new(1, 50.0).with_car(car).with_road(Road::HardDrive);
        w.traffic.vehicles.iter().for_each(|v| assert!(v.x.abs() > MIDDLE || matches!(v.kind, Kind::Own(_))));
        (w.car.x, w.car.s) = (x, s);
        w
    }

    fn step(car: &mut Car, input: Input) {
        car.step(input, false, Road::HardDrive, Harm::Off, Weather::Clear, DT);
    }

    #[test]
    fn whatever_stands_on_the_disk_is_taken_along_and_thrown() {
        for kind in [CarKind::Coupe, CarKind::Bus, CarKind::GolfCart, CarKind::Rocket] {
            for x in [-5.0, 0.0, 2.0] {
                let mut car = alone(kind, x, 1450.0).car;
                let mut steps = 0;
                while car.s < OFF.0 {
                    step(&mut car, Input::default());
                    steps += 1;
                    assert!(car.speed.abs() < 0.5, "{kind:?} rolls at {} at {}", car.speed, car.s);
                    assert!(steps < 30 * TICK_RATE);
                }
                while car.s < OFF.1 {
                    step(&mut car, Input::default());
                }
                assert!((22.0..27.0).contains(&car.speed), "{kind:?} at {x} leaves with {}", car.speed);
                assert!(car.heading().abs() < 0.1, "{kind:?} at {x} leaves at an angle of {}", car.heading());
            }
        }
    }

    #[test]
    fn nobody_is_thrown_faster_than_with_a_boost() {
        let top = CarKind::Coupe.spec().boost_top_speed;
        let mut car = alone(CarKind::Coupe, 0.0, 2030.0).car;
        car.speed = top - 5.0;
        while car.s < OFF.1 + 1.0 {
            step(&mut car, Input { throttle: 1.0, ..Input::default() });
            assert!(car.speed <= top + 0.3, "{} at {}", car.speed, car.s);
        }
        assert!(car.speed > top - 1.0, "{}", car.speed);
    }

    #[test]
    fn every_ball_gets_off_the_disk() {
        for s in (1380..2070).step_by(20) {
            for x in [-9.0, 0.0, 3.4, 6.0, GUTTER] {
                let mut ball = Ball { teed: false, ..Ball::resting_at(x, s as f32) };
                for _ in 0..40 * TICK_RATE {
                    ball.step(Road::HardDrive, DT);
                }
                let there = (ball.pos.x, ball.pos.s);
                assert!(Road::HardDrive.carry(there.0, there.1).is_none(), "from {x}, {s} it is still at {there:?}");
                assert!(ball.vel.s.abs() < 0.2, "from {x}, {s} it still rolls at {} at {there:?}", ball.vel.s);
            }
        }
    }

    /// Whoever stands in a lane of the traffic that comes the other way, all the way over the disk, meets none of it.
    #[test]
    fn nothing_comes_the_other_way_on_the_disk() {
        let mut w = World::with_mode(3, SPACINGS[2], Mode::Race).with_road(Road::HardDrive);
        while w.phase != Phase::Playing {
            w.step(Input::default(), &mut Vec::new());
        }
        (w.car.x, w.car.s, w.invulnerable) = (lane_x(1), STAND.0 - 5.0, 0.0);
        let mut events = Vec::new();
        let (mut sent, mut out) = (vec![false; w.traffic.vehicles.len()], 0);
        while w.car.s < OFF.0 {
            w.step(Input::default(), &mut events);
            for i in 0..sent.len() {
                let (there, hidden) = (w.vehicle(i), w.sent(i));
                assert!(there.is_none() || hidden.is_none(), "{i} is in two places");
                if let Some(b) = there.filter(|_| w.traffic.vehicles[i].speed < 0.0 && w.loose_at(i).is_none()) {
                    assert!(!in_cable(b.s, b.half_length), "{i} drives over the disk at {}", b.s);
                    // It comes out of the port with its nose first, and nowhere else.
                    assert!(!sent[i] || (b.s - b.half_length - PORTS.1).abs() < 0.2, "{i} came out at {}", b.s);
                    out += usize::from(sent[i]);
                }
                sent[i] = hidden.is_some();
            }
            assert!(w.near.iter().all(|&i| w.sent(i as usize).is_none()), "{:?}", w.near);
        }
        assert!(out > 5 && sent.iter().filter(|s| **s).count() > 5, "{out} came out");
        assert!(events.iter().all(|e| !matches!(e, Event::NearMiss(..) | Event::CutUp(..) | Event::Crash | Event::Rammed(_) | Event::Scrape)), "{events:?}");
        // A ball in their lane is left alone too.
        let mut ball = Ball { teed: false, ..Ball::resting_at(lane_x(0), 1700.0) };
        let all: Vec<u32> = (0..sent.len() as u32).collect();
        assert_eq!(w.roll(&mut ball, &all, 0).1, 0.0);
    }

    #[test]
    fn every_row_of_blocks_leaves_a_way_that_is_one_place_from_the_last() {
        let free = |row: usize| (0..PLACES.len()).filter(move |p| ROWS[row % ROWS.len()] & 1 << p == 0);
        for row in 0..ROWS.len() {
            assert!(ROWS[row] < 1 << PLACES.len() && free(row).count() > 0, "row {row} is a wall");
            for place in free(row) {
                assert!(free(row + 1).any(|next| next.abs_diff(place) <= 1), "from place {place} of row {row} there is no way on");
            }
        }
        // Too close together for a car to get between two, though a golf cart does. Never over the rim, and a bit for each.
        let wide = 2.0 * CarKind::Coupe.spec().half_width;
        assert!(PLACES.windows(2).all(|p| p[1] - p[0] - 2.0 * BLOCK.0 < wide) && PLACES[3] + BLOCK.0 < RIM.0 + 1e-3);
        assert!(blocks(0).count() <= 32 && blocks(0).enumerate().all(|(i, b)| b.number == i as u32));
        let apart = (TURN / ROWS.len() as u32) as f32 * SPEED / TICK_RATE as f32;
        assert!((65.0..80.0).contains(&apart), "{apart}");
        // Each stands still on the disk: after a turn it is where it was, and in between it goes as fast as the disk.
        for tick in [0, 77, TURN - 1, 5 * TURN + 300] {
            assert!(blocks(tick).zip(blocks(tick + TURN)).all(|(a, b)| a == b));
            for (a, b) in blocks(tick).zip(blocks(tick + 1)).filter(|(a, b)| a.s < b.s) {
                assert!((b.s - a.s - SPEED * DT).abs() < 1e-3 && a.x == b.x, "{a:?} {b:?}");
            }
        }
    }

    /// Bursting costs some speed and never all of it, and whatever was burst is back when it comes round.
    #[test]
    fn two_worlds_with_the_same_steps_agree_about_the_blocks() {
        let drive = |steps: u32| {
            let mut w = World::with_mode(5, SPACINGS[1], Mode::Race).with_road(Road::HardDrive);
            while w.phase != Phase::Playing {
                w.step(Input::default(), &mut Vec::new());
            }
            (w.car.x, w.car.s, w.car.speed, w.invulnerable) = (PLACES[3], STAND.0, 50.0, 0.0);
            let (mut bumps, mut burst, mut slowest) = (0, 0, f32::MAX);
            for _ in 0..steps {
                let mut events = Vec::new();
                // Straight down a lane of the disk, whatever stands in it, and to a stop in the middle behind it.
                let (car, on) = (w.car, w.car.s < OFF.1);
                let across = ((if on { PLACES[3] } else { 0.0 } - car.x) * 1.1 - car.velocity_x()) * 3.5;
                let steer = car.steer_for(across.clamp(-7.0, 7.0) / car.speed.max(3.0) + Road::HardDrive.curvature(car.s) * car.speed, Weather::Clear);
                w.step(Input { throttle: f32::from(on), brake: f32::from(!on), steer, ..Input::default() }, &mut events);
                bumps += events.iter().filter(|e| matches!(e, Event::Bump(_))).count();
                burst = burst.max(w.strewn.unwrap_or(0).count_ones());
                if w.car.s < OFF.0 {
                    slowest = slowest.min(w.car.speed);
                }
            }
            (format!("{w:?}"), bumps, burst, slowest)
        };
        let (one, two) = (drive(40 * TICK_RATE), drive(40 * TICK_RATE));
        assert_eq!(one, two);
        assert!(one.1 >= 3 && one.2 >= 1 && one.3 > 25.0, "{} bumps, {} burst at once, down to {} m/s", one.1, one.2, one.3);
        // By now the car is far down the road, and the disk has written every one of them again.
        assert!(one.0.contains("strewn: None"), "some are still gone");
    }

    #[test]
    fn a_truck_in_the_next_lane_hardly_moves_as_seen_from_the_disk() {
        let mut w = alone(CarKind::Coupe, 0.0, 1700.0);
        w.phase = Phase::Playing;
        let trucks = |w: &World| -> Vec<(usize, f32)> {
            let near = (0..w.traffic.vehicles.len()).filter_map(|i| Some((i, w.vehicle(i)?)));
            near.filter(|(_, b)| b.x > 0.0 && b.x < 13.0 && b.vs > 0.0 && (b.s - w.car.s).abs() < 60.0).map(|(i, b)| (i, b.s - w.car.s)).collect()
        };
        let before = trucks(&w);
        let mut events = Vec::new();
        for _ in 0..3 * TICK_RATE {
            w.step(Input::default(), &mut events);
        }
        assert!(events.iter().all(|e| !matches!(e, Event::NearMiss(..) | Event::Crash)), "{events:?}");
        let after = trucks(&w);
        for (i, gap) in before {
            if let Some(now) = after.iter().find(|a| a.0 == i) {
                assert!((now.1 - gap).abs() < 45.0, "vehicle {i} went from {gap} to {}", now.1);
            }
        }
    }
}
