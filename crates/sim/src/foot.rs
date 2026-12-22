//! Players out of their cars: walking, getting out and in, being knocked over, and
//! repairs. A player is a person who may be in a car. Every vehicle has a number,
//! the players' own cars too, and getting in only changes which one they drive.
//!
//! On foot `World::car` stands for where the player is, so everything that looks
//! along the road from there works without knowing the difference.

use crate::*;

/// How fast people go, in m/s.
pub const JOG: f32 = 4.4;
pub const RUN: f32 = 7.6;
const JUMP: f32 = 5.2;
/// Any vehicle slower than this can be entered, and left without falling over.
pub const SLOW_ENOUGH: f32 = 7.0;
/// Reach of an arm, from the bodywork.
pub const REACH: f32 = 1.9;
/// How long it takes to get in, and to throw somebody out first.
pub const ENTER_SECONDS: f32 = 0.7;
const THROW_OUT_SECONDS: f32 = 1.3;
const LEAVE_SECONDS: f32 = 0.45;
/// How long to stand at the door waiting for the server's word.
const PATIENCE: f32 = 2.5;
const RISE_SECONDS: f32 = 0.9;
/// Holding the key this long repairs a car that won't go any more.
pub const FIX_SECONDS: f32 = 5.0;
/// The same for a car with hardly a scratch.
const PATCH_SECONDS: f32 = 1.5;
/// People as round posts: radius in meters, weight in tonnes.
const GIRTH: f32 = 0.35;
const WEIGHT: f32 = 0.08;
/// Bodywork that comes at someone faster than this sends them flying.
const KNOCK: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Walks, runs, stands or jumps.
    Free,
    /// Flying or rolling along, seconds so far.
    Tumbling(f32),
    /// Getting back up, seconds so far.
    Rising(f32),
    /// Getting out, seconds so far.
    Leaving(f32),
    /// Getting into a vehicle, seconds so far.
    Entering(u32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker {
    /// The feet.
    pub x: f32,
    pub y: f32,
    pub s: f32,
    pub vx: f32,
    pub vy: f32,
    pub vs: f32,
    /// Which way they face. 0 is down the road.
    pub yaw: f32,
    pub act: Act,
    /// Seconds in which nothing can knock them over again.
    pub safe: f32,
    /// Busy with a repair.
    pub fixing: bool,
    /// Somebody has to come out of the vehicle before they can get in.
    pub robbing: bool,
}

impl Walker {
    pub fn at(x: f32, s: f32, yaw: f32) -> Self {
        Self {
            x,
            y: 0.0,
            s,
            vx: 0.0,
            vy: 0.0,
            vs: 0.0,
            yaw,
            act: Act::Free,
            safe: 0.0,
            fixing: false,
            robbing: false,
        }
    }

    /// As traffic sees them.
    pub fn body(&self) -> Body {
        Body {
            x: self.x,
            y: self.y.min(0.0),
            s: self.s,
            yaw: 0.0,
            vx: self.vx,
            vs: self.vs,
            spin: 0.0,
            half_width: GIRTH,
            half_length: GIRTH,
            mass: WEIGHT,
        }
    }

    pub fn pace(&self) -> f32 {
        self.vx.long_side(self.vs)
    }

    /// Moves for one step and lands on the road.
    fn go(&mut self, road: Road, hole: bool) {
        self.vy -= GRAVITY * DT;
        self.x += self.vx * DT;
        self.y += self.vy * DT;
        self.s += self.vs / (1.0 - road.curvature(self.s) * self.x) * DT;
        let floor = if hole && (over_hole(self.x, self.s) || self.y < -LIP) { -HOLE_DEPTH } else { 0.0 };
        if self.y <= floor {
            self.y = floor;
            let bounces = matches!(self.act, Act::Tumbling(_)) && self.vy < -3.0;
            self.vy = if bounces { -self.vy * 0.4 } else { 0.0 };
        }
        if self.y < -LIP {
            let mut b = self.body();
            b.off_pit_walls();
            (self.x, self.s, self.vx, self.vs) = (b.x, b.s, b.vx, b.vs);
            if !matches!(self.act, Act::Tumbling(_) | Act::Rising(_)) {
                self.act = Act::Tumbling(0.0);
                self.fixing = false;
            }
        }
        let edge = HALF_ROAD - GIRTH;
        if self.x.abs() > edge {
            self.x = self.x.clamp(-edge, edge);
            self.vx *= -0.3;
        }
        self.s = self.s.clamp(ROAD_START, COURSE_LENGTH + 500.0);
    }

    /// Goes flying.
    fn knock(&mut self, vx: f32, vs: f32, up: f32) {
        (self.vx, self.vs, self.vy) = (vx, vs, up);
        self.act = Act::Tumbling(0.0);
        self.fixing = false;
    }

    /// Where `(x, s)` is from a vehicle's middle, to its right and to its front.
    fn from(&self, b: &Body) -> (f32, f32) {
        let ((sin, cos), dx, ds) = (b.yaw.sine_cosine(), self.x - b.x, self.s - b.s);
        (dx * cos - ds * sin, dx * sin + ds * cos)
    }

    /// Meters between them and the bodywork.
    pub fn gap(&self, b: &Body) -> f32 {
        let (right, forward) = self.from(b);
        (right.abs() - b.half_width).max(0.0).long_side((forward.abs() - b.half_length).max(0.0))
    }

    /// Keeps bodywork out of people. Returns how fast it came at them if that was
    /// enough to knock them over.
    fn meet(&mut self, b: &Body, height: f32) -> Option<f32> {
        if self.y > b.y + height || b.y > 1.6 {
            return None;
        }
        let (right, forward) = self.from(b);
        let over = (b.half_width + GIRTH - right.abs(), b.half_length + GIRTH - forward.abs());
        if over.0 <= 0.0 || over.1 <= 0.0 {
            return None;
        }
        let (sin, cos) = b.yaw.sine_cosine();
        // Out by the shortest way, but whoever is in front of it stays in front.
        let ahead = b.vx * sin + b.vs * cos;
        let side = over.0 < over.1 && !(ahead.abs() > KNOCK && forward * ahead > 0.0 && over.1 < 1.5);
        let (n, depth) = if side {
            let way = right.sign();
            ((cos * way, -sin * way), over.0)
        } else {
            let way = forward.sign();
            ((sin * way, cos * way), over.1)
        };
        self.x += n.0 * depth;
        self.s += n.1 * depth;
        let closing = (b.vx - self.vx) * n.0 + (b.vs - self.vs) * n.1;
        // Running into something is the runner's own problem, and only stops them.
        let hit = b.vx * n.0 + b.vs * n.1;
        if closing > 0.0 {
            self.vx += n.0 * closing;
            self.vs += n.1 * closing;
        }
        (hit > KNOCK && closing > KNOCK).then(|| {
            let pace = (0.62 * hit).min(24.0);
            let up = (3.2 + hit * 0.14).min(8.5);
            let across = if n.1.abs() > 0.7 { self.x.sign() * 2.5 } else { 0.0 };
            self.knock(n.0 * pace + across + b.vx * 0.3, n.1 * pace, up);
            hit
        })
    }
}

/// How long a repair takes: the worse the damage, the longer.
pub fn fix_seconds(damage: f32) -> f32 {
    PATCH_SECONDS + (FIX_SECONDS - PATCH_SECONDS) * damage.clamp(0.0, 1.0)
}

/// Beside the driver's door: `side` is -1 for the left. Returns `(x, s)`.
pub fn door(kind: Kind, b: &Body, side: f32) -> (f32, f32) {
    let front = match kind {
        Kind::Truck | Kind::Own(CarKind::Truck) => 0.8,
        Kind::Van | Kind::Own(CarKind::Bus | CarKind::IceCream | CarKind::Van) => 0.45,
        _ => 0.05,
    };
    let (right, forward) = (side * (b.half_width + 0.5), b.half_length * front);
    let (sin, cos) = b.yaw.sine_cosine();
    (b.x + right * cos + forward * sin, b.s - right * sin + forward * cos)
}

impl World {
    /// Too badly damaged to go anywhere.
    pub fn disabled(&self) -> bool {
        self.damage >= 1.0
    }

    /// Whether the player sits in this vehicle now.
    pub(crate) fn drives(&self, vehicle: u32) -> bool {
        self.foot.is_none() && self.ride == vehicle && self.role != Role::Host
    }

    /// The special car that the player took from the road and is driving.
    pub fn earned(&self) -> Option<CarKind> {
        let kind = self.car.kind;
        let stolen = self.ride != self.own(self.me as usize);
        (self.foot.is_none() && stolen && kind.spec().special).then_some(kind)
    }

    /// The car takes damage from a hit that cost it this much speed.
    pub(crate) fn wear(&mut self, lost: f32, events: &mut Vec<Event>) {
        if lost < 3.0 {
            return;
        }
        let share = lost / self.car.kind.spec().crash_speed;
        let before = self.disabled();
        self.damage = (self.damage + 0.13 * (share * share.sqrt()).min(1.7)).min(1.0);
        if self.damage > 0.97 {
            self.damage = 1.0;
        }
        if self.disabled() && !before {
            self.fixing = 0.0;
            events.push(Event::Disabled);
        }
    }

    // ------------------------------------------------- Vehicles and players

    /// Leaves a vehicle on the road with nobody in it.
    pub fn abandon(&mut self, vehicle: u32, mut body: Body, damage: f32) {
        let index = vehicle as usize;
        let Some(v) = self.traffic.vehicles.get(index).copied() else { return };
        body.mass = v.kind.mass();
        self.taken[index] = false;
        let state = Loose {
            vehicle,
            body,
            rise: 0.0,
            roll: 0.0,
            roll_speed: 0.0,
            wrecked: Some(0.0),
            accel: 0.0,
            aim: v.x,
            empty: Some(Empty { damage, keeper: None }),
        };
        let slot = self.wake(index);
        self.loose[slot] = state;
        if let Some(sure) = self.confirmed.get_mut(index) {
            *sure = true;
        }
    }

    /// Takes a vehicle off the road, because somebody drives it from now on.
    pub fn drive_off(&mut self, vehicle: u32) {
        let index = vehicle as usize;
        if index >= self.traffic.vehicles.len() || self.drives(vehicle) {
            return;
        }
        self.taken[index] = true;
        self.loose.retain(|l| l.vehicle != vehicle);
        self.renumber();
    }

    /// Whether someone standing at `(x, s)` can get into it at all.
    fn enterable(&self, vehicle: u32, walker: &Walker) -> bool {
        let index = vehicle as usize;
        let upright = self.loose_at(index).is_none_or(|l| {
            l.body.y.abs() < 0.3 && l.roll.wrapped(std::f32::consts::TAU).sine().abs() < 0.3 && l.roll.cosine() > 0.0
        });
        upright
            && self.vehicle(index).is_some_and(|b| b.vx.long_side(b.vs) < SLOW_ENOUGH && walker.gap(&b) < REACH)
    }

    /// Lets a player get into a vehicle, throwing out whoever drives it. The first
    /// to ask gets it: false if it is somebody else's or out of reach.
    pub fn grab(&mut self, vehicle: u32, who: u8, walker: &Walker) -> bool {
        let index = vehicle as usize;
        if !self.enterable(vehicle, walker) {
            return false;
        }
        let empty = self.loose_at(index).and_then(|l| l.empty);
        if empty.is_some_and(|e| e.keeper.is_some_and(|k| k != who)) {
            return false;
        }
        let slot = self.wake(index);
        let l = &mut self.loose[slot];
        if empty.is_none() {
            // Wrecks still go, for a while.
            let damage = if l.wrecked.is_some() { 0.7 } else { 0.0 };
            l.empty = Some(Empty { damage, keeper: None });
            self.evicted.push(vehicle);
        }
        l.wrecked = Some(0.0);
        l.accel = 0.0;
        if let Some(e) = &mut l.empty {
            e.keeper = Some(who);
        }
        true
    }

    /// The player didn't get in after all.
    pub fn let_be(&mut self, vehicle: u32, who: u8) {
        let index = vehicle as usize;
        let slot = self.slots.get(index).copied().unwrap_or(0) as usize;
        if let Some(e) = slot.checked_sub(1).and_then(|s| self.loose[s].empty.as_mut())
            && e.keeper == Some(who)
        {
            e.keeper = None;
        }
    }

    /// Whether somebody would have to be thrown out of it first.
    pub fn has_driver(&self, vehicle: u32) -> bool {
        let index = vehicle as usize;
        !self.is_absent(index) && self.loose_at(index).is_none_or(|l| l.empty.is_none())
    }

    pub fn keeper(&self, vehicle: u32) -> Option<u8> {
        self.loose_at(vehicle as usize)?.empty?.keeper
    }

    /// Changes what is known about the damage of a car nobody sits in.
    pub fn mend(&mut self, vehicle: u32, damage: f32) {
        let slot = self.slots.get(vehicle as usize).copied().unwrap_or(0) as usize;
        if let Some(e) = slot.checked_sub(1).and_then(|s| self.loose[s].empty.as_mut()) {
            e.damage = damage;
        }
    }

    // --------------------------------------------------------- The player

    /// Out of the car: with a step at walking pace, head over heels at speed.
    pub(crate) fn get_out(&mut self, events: &mut Vec<Event>) {
        let kind = self.traffic.vehicles.get(self.ride as usize).map_or(Kind::Car, |v| v.kind);
        let body = self.car.body();
        self.drop_drift();
        self.end_combo();
        // By the driver's door, unless there is a wall.
        let fits = |side: f32| door(kind, &body, side).0.abs() < HALF_ROAD - GIRTH;
        let side = if fits(-1.0) { -1.0 } else { 1.0 };
        let (x, s) = door(kind, &body, side);
        let (sin, cos) = body.yaw.sine_cosine();
        let mut walker = Walker::at(x, s, wrap(body.yaw));
        let fast = self.car.speed.abs() > SLOW_ENOUGH;
        if fast {
            let out = side * 3.0;
            walker.knock(body.vx * 0.75 + out * cos, body.vs * 0.75 - out * sin, 2.8);
        } else {
            (walker.vx, walker.vs) = (body.vx * 0.5, body.vs * 0.5);
            walker.act = Act::Leaving(0.0);
        }
        walker.safe = 0.8;
        self.fixing = 0.0;
        self.boost_off();
        self.foot = Some(walker);
        self.abandon(self.ride, body, self.damage);
        self.near.push(self.ride);
        self.follow(&walker);
        events.push(Event::GotOut(fast));
    }

    fn boost_off(&mut self) {
        self.car = Car { boosting: false, ..Car::new(self.car.kind) };
    }

    /// `car` goes where the player goes.
    fn follow(&mut self, w: &Walker) {
        (self.car.x, self.car.s, self.car.yaw) = (w.x, w.s, w.yaw);
        (self.car.speed, self.car.drift, self.car.spin) = (0.0, 0.0, 0.0);
    }

    fn sit(&mut self, vehicle: u32, events: &mut Vec<Event>) {
        let Some(l) = self.loose_at(vehicle as usize).copied() else { return };
        let kind = self.traffic.vehicles[vehicle as usize].kind.car();
        let (b, (sin, cos)) = (l.body, l.body.yaw.sine_cosine());
        self.drive_off(vehicle);
        self.car = Car {
            x: b.x,
            s: b.s,
            yaw: wrap(b.yaw),
            speed: (b.vx * sin + b.vs * cos).max(0.0),
            ..Car::new(kind)
        };
        self.damage = l.empty.map_or(0.0, |e| e.damage);
        self.ride = vehicle;
        self.foot = None;
        self.fixing = 0.0;
        self.invulnerable = self.invulnerable.max(0.5);
        self.refresh_ahead();
        events.push(Event::GotIn);
    }

    /// The vehicle the player could get into from here.
    pub fn at_hand(&self) -> Option<u32> {
        let w = self.foot.as_ref().filter(|w| w.act == Act::Free && w.y < 0.2)?;
        self.near
            .iter()
            .copied()
            .filter(|&i| self.enterable(i, w) && self.keeper(i).is_none_or(|k| k == self.me))
            .min_by(|&a, &b| {
                let gap = |i: u32| self.vehicle(i as usize).map_or(f32::MAX, |b| w.gap(&b));
                gap(a).order(&gap(b))
            })
    }

    /// Whether the player's last car is right here and needs work.
    pub fn can_fix(&self) -> bool {
        let Some(w) = self.foot.as_ref().filter(|w| w.act == Act::Free && w.y < 0.2) else { return false };
        self.damage > 0.05
            && self.loose_at(self.ride as usize).is_some_and(|l| {
                l.empty.is_some_and(|e| e.keeper.is_none())
                    && w.gap(&l.body) < REACH
                    && l.body.vx.long_side(l.body.vs) < 1.0
            })
    }

    pub(crate) fn on_foot(&mut self, input: Input, events: &mut Vec<Event>) {
        let Some(mut w) = self.foot else { return };
        w.safe = (w.safe - DT).max(0.0);
        w.fixing = input.fix && self.can_fix();
        self.fixing = if w.fixing { self.fixing + DT / fix_seconds(self.damage) } else { (self.fixing - DT).max(0.0) };
        if self.fixing >= 1.0 {
            (self.damage, self.fixing) = (0.0, 0.0);
            self.mend(self.ride, 0.0);
            events.push(Event::Repaired);
        }
        let mut entered = None;
        match w.act {
            Act::Free => {
                let (mut x, mut s) = if w.fixing { (0.0, 0.0) } else { input.walk };
                if !(x.is_finite() && s.is_finite()) {
                    (x, s) = (0.0, 0.0);
                }
                let long = x.long_side(s).max(1.0);
                let pace = if input.run { RUN } else { JOG } / long;
                let grip = if w.y > 0.0 { 5.0 } else { 32.0 } * DT;
                let (dx, ds) = (x * pace - w.vx, s * pace - w.vs);
                let change = dx.long_side(ds);
                let share = if change > grip { grip / change } else { 1.0 };
                (w.vx, w.vs) = (w.vx + dx * share, w.vs + ds * share);
                if x.long_side(s) > 0.1 {
                    w.yaw = wrap(w.yaw + wrap(x.angle_over(s) - w.yaw) * (12.0 * DT).min(1.0));
                } else if w.fixing && let Some(b) = self.vehicle(self.ride as usize) {
                    w.yaw = (b.x - w.x).angle_over(b.s - w.s);
                }
                if input.jump && w.y <= 0.0 && !w.fixing {
                    w.vy = JUMP;
                    events.push(Event::Jumped);
                }
                if input.door && let Some(vehicle) = self.at_hand() {
                    w.robbing = self.has_driver(vehicle);
                    w.act = Act::Entering(vehicle, 0.0);
                    w.fixing = false;
                    if self.role == Role::Solo {
                        self.grab(vehicle, self.me, &w);
                    }
                }
            }
            Act::Tumbling(t) => {
                w.act = Act::Tumbling(t + DT);
                if w.y <= 0.0 && (w.y > -LIP || w.y <= -HOLE_DEPTH) {
                    let pace = w.pace();
                    let keep = (1.0 - (9.0 / pace.max(0.1) + 0.7) * DT).max(0.0);
                    (w.vx, w.vs) = (w.vx * keep, w.vs * keep);
                    if pace < 1.5 && w.vy.abs() < 0.5 && t > 0.7 {
                        (w.vx, w.vs) = (0.0, 0.0);
                        if w.y < -LIP {
                            // Climbs out, on the side that is nearer.
                            (w.x, w.y) = ((HOLE_HALF_SIZE + 1.0).signed_like(w.x), 0.0);
                        }
                        w.act = Act::Rising(0.0);
                    }
                }
            }
            Act::Rising(t) => {
                w.safe = w.safe.max(1.2);
                w.act = if t + DT < RISE_SECONDS { Act::Rising(t + DT) } else { Act::Free };
            }
            Act::Leaving(t) => {
                let keep = 1.0 - 6.0 * DT;
                (w.vx, w.vs) = (w.vx * keep, w.vs * keep);
                w.act = if t + DT < LEAVE_SECONDS { Act::Leaving(t + DT) } else { Act::Free };
            }
            Act::Entering(vehicle, t) => {
                w.act = Act::Entering(vehicle, t + DT);
                entered = self.enter(vehicle, t, &mut w, events);
            }
        }
        w.go(self.road, self.traffic.hole);
        self.dodge(&mut w, events);
        self.foot = Some(w);
        self.follow(&w);
        if let Some(vehicle) = entered {
            self.sit(vehicle, events);
        }
    }

    /// Holds on to the door while getting in. Returns the vehicle once that is done.
    fn enter(&mut self, vehicle: u32, t: f32, w: &mut Walker, events: &mut Vec<Event>) -> Option<u32> {
        let index = vehicle as usize;
        let keeper = self.keeper(vehicle);
        let there = self.vehicle(index).filter(|b| b.vx.long_side(b.vs) < SLOW_ENOUGH * 1.6 && w.gap(b) < REACH * 2.0);
        let lost = keeper.is_some_and(|k| k != self.me);
        let Some(b) = there.filter(|_| !lost && t < THROW_OUT_SECONDS + PATIENCE) else {
            self.let_be(vehicle, self.me);
            w.act = Act::Free;
            events.push(Event::Refused);
            return None;
        };
        let kind = self.traffic.vehicles[index].kind;
        // Not by a door that is up against the wall: then it's over the bonnet.
        let edge = HALF_ROAD - GIRTH;
        let far = |p: (f32, f32)| (p.0 - w.x).long_side(p.1 - w.s);
        let cost = |p: (f32, f32)| far(p) + if p.0.abs() > edge { 20.0 } else { 0.0 };
        let (left, right) = (door(kind, &b, -1.0), door(kind, &b, 1.0));
        let to = if cost(left) < cost(right) { left } else { right };
        let to = (to.0.clamp(-edge, edge), to.1);
        // Runs along with it. A vehicle never drags anyone faster than they can run.
        let pull = (far(to) * 9.0).min(RUN);
        let size = far(to).max(0.01);
        w.vx = b.vx + (to.0 - w.x) / size * pull;
        w.vs = b.vs + (to.1 - w.s) / size * pull;
        w.yaw = (b.x - w.x).angle_over(b.s - w.s) * 0.3 + w.yaw * 0.7;
        w.safe = w.safe.max(0.1);
        let needed = if w.robbing { THROW_OUT_SECONDS } else { ENTER_SECONDS };
        (t >= needed && keeper == Some(self.me) && far(to) < 0.8).then_some(vehicle)
    }

    /// Everything on wheels near the player, against the player.
    fn dodge(&mut self, w: &mut Walker, events: &mut Vec<Event>) {
        if matches!(w.act, Act::Entering(..)) {
            return;
        }
        let vehicles = self.near.iter().filter_map(|&i| {
            let height = self.traffic.vehicles[i as usize].kind.size().1;
            Some((self.vehicle(i as usize)?, height))
        });
        // Other players' cars, which are nowhere among the traffic.
        let others = self.cars.iter().filter(|c| c.mass > 2.0 * WEIGHT).map(|c| (*c, 1.4));
        let all: Vec<(Body, f32)> =
            vehicles.chain(others).filter(|(b, _)| (b.s - w.s).abs() < b.half_length + b.half_width + 2.0).collect();
        for (body, height) in all {
            let down = matches!(w.act, Act::Tumbling(_) | Act::Rising(_));
            if down && w.safe > 0.0 {
                continue;
            }
            let mut after = *w;
            let hit = after.meet(&body, height);
            if hit.is_some() && w.safe > 0.0 {
                continue;
            }
            *w = after;
            if let Some(hit) = hit {
                w.safe = 0.6;
                events.push(Event::Thrown(hit));
            }
        }
    }

    // ------------------------------------------------------------- Drivers

    /// Drivers who are held up lean on the horn now and then. Everyone works this
    /// out alike, so nothing has to be sent.
    pub(crate) fn honk(&mut self, events: &mut Vec<Event>) {
        if self.role == Role::Host || self.phase != Phase::Playing || self.clock < 6.0 {
            return;
        }
        for l in &self.loose {
            let b = &l.body;
            if l.wrecked.is_some() || (b.s - self.car.s).abs() > 110.0 {
                continue;
            }
            let pace = b.vx.long_side(b.vs);
            let near = self.foot.as_ref().is_some_and(|w| w.gap(b) < 14.0);
            let cross = (pace < 1.5 && l.accel <= 0.0) || l.accel < -5.0;
            let often = if near || l.accel < -5.0 { 14 } else { 45 };
            let mixed = (self.tick / 24).wrapping_mul(0x9e37_79b9) ^ l.vehicle.wrapping_mul(0x85eb_ca6b);
            let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2c1b_3c6d);
            if cross && (mixed >> 12) % often == 0 {
                events.push(Event::Honk(l.vehicle));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A road with nobody on it but the player, at rest.
    fn quiet(kind: CarKind) -> World {
        let mut w = World::with_mode(3, 50.0, Mode::Race).with_car(kind);
        w.phase = Phase::Playing;
        w.invulnerable = 0.0;
        w.loose.clear();
        w.slots.fill(0);
        let traffic = w.traffic.vehicles.len() - PLAYERS;
        w.taken[..traffic].fill(true);
        (w.car.x, w.car.s) = (lane_x(4), 1000.0);
        w
    }

    /// Brings one vehicle back, `behind` meters before 1000 and in a lane.
    fn oncoming(w: &mut World, kind: Kind, lane: usize, behind: f32) -> usize {
        let i = (0..w.traffic.vehicles.len())
            .find(|&i| w.taken[i] && w.traffic.vehicles[i].x == lane_x(lane))
            .unwrap();
        w.taken[i] = false;
        w.traffic.vehicles[i].kind = kind;
        w.traffic.vehicles[i].start = Traffic::start_for(w.traffic.vehicles[i].speed, 1000.0 - behind, w.time);
        i
    }

    fn run(w: &mut World, seconds: f32, input: Input) -> Vec<Event> {
        let mut events = Vec::new();
        for i in 0..(seconds / DT) as usize {
            // Buttons count once.
            let input = if i == 0 { input } else { Input { door: false, jump: false, ..input } };
            w.step(input, &mut events);
        }
        events
    }

    const DOOR: Input = Input {
        steer: 0.0,
        throttle: 0.0,
        brake: 0.0,
        boost: false,
        lob: false,
        handbrake: false,
        shift_up: false,
        shift_down: false,
        manual: false,
        raw_steering: false,
        door: true,
        walk: (0.0, 0.0),
        run: false,
        jump: false,
        fix: false,
    };

    fn go(x: f32, s: f32) -> Input {
        Input { walk: (x, s), door: false, ..DOOR }
    }

    #[test]
    fn gets_out_walks_runs_jumps_and_gets_back_in() {
        let mut w = quiet(CarKind::Coupe);
        let own = w.ride;
        let e = run(&mut w, 0.6, DOOR);
        assert_eq!(e, [Event::GotOut(false)]);
        let left = *w.loose_at(own as usize).expect("the car is still there");
        assert!((left.body.s - 1000.0).abs() < 0.1 && left.empty.is_some());
        assert!(w.foot.unwrap().gap(&left.body) > 0.0, "not inside it");

        run(&mut w, 1.0, go(0.0, 1.0));
        let jog = w.foot.unwrap().vs;
        run(&mut w, 1.0, Input { run: true, ..go(0.0, 1.0) });
        assert!((jog - JOG).abs() < 0.1 && (w.foot.unwrap().vs - RUN).abs() < 0.1);
        let before = w.foot.unwrap().s;
        let e = run(&mut w, 0.35, Input { jump: true, ..go(0.0, 1.0) });
        assert!(e.contains(&Event::Jumped) && w.foot.unwrap().y > 0.7, "{:?}", w.foot);
        assert!(w.foot.unwrap().s > before && w.car.s == w.foot.unwrap().s);
        // Too far away to get in.
        run(&mut w, 1.5, DOOR);
        assert!(w.foot.is_some());
        // Walls and cars are solid.
        run(&mut w, 4.0, go(1.0, 0.0));
        assert!((w.foot.unwrap().x - (HALF_ROAD - GIRTH)).abs() < 0.01);
        while w.foot.unwrap().s > 1000.0 {
            w.step(go(0.0, -1.0), &mut Vec::new());
        }
        run(&mut w, 3.0, go(-1.0, 0.0));
        let f = w.foot.unwrap();
        assert!(f.x > left.body.x + 0.9 && f.gap(&left.body) < 0.5, "{f:?}");

        let e = run(&mut w, 1.5, DOOR);
        assert!(e.contains(&Event::GotIn) && w.foot.is_none() && w.ride == own, "{e:?}");
        assert!(w.loose_at(own as usize).is_none() && w.vehicle(own as usize).is_none());
        run(&mut w, 3.0, Input { throttle: 1.0, ..go(0.0, 0.0) });
        assert!(w.car.speed > 20.0, "it drives again");
    }

    #[test]
    fn bailing_out_at_speed_costs_a_few_seconds_and_the_car_rolls_on() {
        let mut w = quiet(CarKind::Muscle);
        w.car.speed = 45.0;
        let own = w.ride as usize;
        let e = run(&mut w, 0.2, DOOR);
        assert_eq!(e, [Event::GotOut(true)]);
        assert!(matches!(w.foot.unwrap().act, Act::Tumbling(_)) && w.foot.unwrap().y > 0.0);
        let mut down = 0.2;
        while w.foot.unwrap().act != Act::Free {
            run(&mut w, 0.1, go(0.0, 1.0));
            down += 0.1;
        }
        assert!((1.5..5.0).contains(&down), "{down} s");
        run(&mut w, 8.0, go(0.0, 0.0));
        let left = w.loose_at(own).unwrap().body;
        assert!(left.vs.abs() < 0.1 && left.s > 1080.0, "{left:?}");
    }

    #[test]
    fn drivers_stop_for_someone_they_can_see_and_go_on_when_they_leave() {
        let mut w = quiet(CarKind::Coupe);
        w.car.x = 11.5;
        run(&mut w, 0.6, DOOR);
        w.foot = Some(Walker::at(lane_x(3), 1000.0, 0.0));
        // Narrow the way round, so that stopping is all there is.
        let i = oncoming(&mut w, Kind::Truck, 3, 200.0);
        let e = run(&mut w, 12.0, go(0.0, 0.0));
        let b = w.vehicle(i).unwrap();
        assert!(!e.iter().any(|e| matches!(e, Event::Thrown(_))), "{e:?}");
        assert!(b.vs < 0.5 && b.s < 1000.0 && b.s > 970.0, "waits in front of them: {b:?}");
        assert!(e.contains(&Event::Honk(i as u32)), "and says so");
        w.foot = Some(Walker::at(11.5, 990.0, 0.0));
        run(&mut w, 8.0, go(0.0, 0.0));
        assert!(w.vehicle(i).unwrap().vs > 15.0, "{:?}", w.vehicle(i));
    }

    #[test]
    fn a_car_goes_round_someone_when_there_is_room() {
        let mut w = quiet(CarKind::Coupe);
        w.car.x = 11.5;
        run(&mut w, 0.6, DOOR);
        w.foot = Some(Walker::at(lane_x(4), 1000.0, 0.0));
        let i = oncoming(&mut w, Kind::Car, 4, 180.0);
        let e = run(&mut w, 25.0, go(0.0, 0.0));
        assert!(!e.iter().any(|e| matches!(e, Event::Thrown(_))), "{e:?}");
        let b = w.vehicle(i).unwrap();
        assert!(b.s > 1050.0 && (b.x - lane_x(4)).abs() < 0.3, "past them and back in lane: {b:?}");
    }

    /// Stepping out right in front of somebody. They brake as hard as tires can.
    #[test]
    fn whoever_comes_too_fast_cannot_stop_and_the_walker_gets_up_again() {
        for (gap, thrown) in [(22.0, true), (30.0, true), (110.0, false)] {
            let mut w = quiet(CarKind::Coupe);
            w.car.x = 11.5;
            run(&mut w, 1.5, DOOR);
            let i = oncoming(&mut w, Kind::Car, 3, gap);
            w.foot = Some(Walker::at(lane_x(3), 1000.0, 0.0));
            let mut events = Vec::new();
            let mut hardest: f32 = 0.0;
            let mut speed = w.vehicle(i).unwrap().vs;
            for _ in 0..(6.0 / DT) as usize {
                w.step(go(0.0, 0.0), &mut events);
                let now = w.vehicle(i).map_or(0.0, |b| b.vs);
                hardest = hardest.max((speed - now) / DT);
                speed = now;
            }
            let hit: Vec<f32> =
                events.iter().filter_map(|e| if let Event::Thrown(v) = e { Some(*v) } else { None }).collect();
            println!("{gap} m: hit at {hit:?} m/s, hardest braking {hardest:.1} m/s2");
            assert_eq!(!hit.is_empty(), thrown, "{gap} m: {events:?}");
            assert!(hardest < 9.0, "nobody stops harder than tires allow: {hardest}");
            assert!(hit.len() <= 2);
            run(&mut w, 2.0, go(0.0, 0.0));
            assert_eq!(w.foot.unwrap().act, Act::Free, "up and about again");
        }
    }

    #[test]
    fn a_car_left_in_the_road_jams_traffic_until_it_is_moved() {
        let mut w = World::with_mode(3, 50.0, Mode::Race);
        w.phase = Phase::Playing;
        w.invulnerable = 0.0;
        w.loose.clear();
        w.slots.fill(0);
        (w.car.x, w.car.s) = (lane_x(3), 1400.0);
        // Nobody right behind.
        for i in 0..w.traffic.vehicles.len() - PLAYERS {
            let s = w.traffic.position(i, 0.0);
            w.taken[i] = w.traffic.vehicles[i].x == lane_x(3) && (1300.0..1440.0).contains(&s);
        }
        let own = w.ride as usize;
        run(&mut w, 0.5, DOOR);
        w.foot = Some(Walker::at(HALF_ROAD - GIRTH, 1405.0, 0.0));
        let mut most = 0;
        let waiting = |w: &World| {
            w.loose.iter().filter(|l| l.wrecked.is_none() && l.body.vs > -1.0 && l.body.vs < 6.0).count()
        };
        for _ in 0..30 {
            run(&mut w, 1.0, go(0.0, 0.0));
            most = most.max(waiting(&w));
        }
        println!("{most} vehicles held up at once");
        assert!(most >= 4, "only {most}");
        assert!(w.loose_at(own).unwrap().body.vs.abs() < 0.1, "and nobody shoved it away");
        w.drive_off(own as u32);
        run(&mut w, 25.0, go(0.0, 0.0));
        assert!(waiting(&w) <= 1, "{} still waiting", waiting(&w));
    }

    /// How many get by in each lane, every ten seconds.
    #[test]
    fn traffic_always_finds_a_way_past_abandoned_cars() {
        for left in [&[][..], &[(3, 1060.0, 0.0)], &[(3, 1060.0, 0.0), (3, 1156.0, 0.6)], &[(3, 1060.0, 0.0), (4, 1156.0, 0.6)]] {
            for spacing in [50.0, 80.0] {
                let mut w = World::with_mode(2, spacing, Mode::Race);
                w.phase = Phase::Playing;
                w.loose.clear();
                w.slots.fill(0);
                (w.car.x, w.car.s, w.invulnerable) = (HALF_ROAD - 1.0, 1100.0, 0.0);
                run(&mut w, 0.5, DOOR);
                w.foot = Some(Walker::at(HALF_ROAD - GIRTH, 1100.0, 0.0));
                w.drive_off(w.own(0));
                let own = w.own(0) as usize;
                w.taken[own] = true;
                for (i, &(lane, s, yaw)) in left.iter().enumerate() {
                    let body = Body { x: lane_x(lane), s, yaw, vx: 0.0, vs: 0.0, ..w.car.body() };
                    w.abandon(w.own(i + 1), body, 0.0);
                }
                let mut before: Vec<Option<f32>> = vec![None; w.traffic.vehicles.len()];
                let mut flow = Vec::new();
                for _ in 0..12 {
                    let mut lanes = [0; 3];
                    for _ in 0..100 {
                        run(&mut w, 0.1, go(0.0, 0.0));
                        for i in 0..before.len() {
                            let now = w.vehicle(i).map(|b| (b.x, b.s));
                            if let (Some(a), Some((x, s))) = (before[i], now)
                                && a < 1290.0 && (1290.0..1400.0).contains(&s) && x > 0.0
                            {
                                lanes[(x / LANE_WIDTH) as usize % 3] += 1;
                            }
                            before[i] = now.map(|n| n.1);
                        }
                    }
                    flow.push(lanes);
                }
                println!("{left:?} spacing {spacing}: {flow:?}, {} loose", w.loose.len());
                let late: i32 = flow[6..].iter().flatten().sum();
                assert!(late >= 6, "the road is shut for good: {flow:?}");
            }
        }
    }

    #[test]
    fn steals_a_stopped_car_and_throws_the_driver_out() {
        for (kind, car) in [
            (Kind::Car, CarKind::Sedan),
            (Kind::Van, CarKind::Van),
            (Kind::Truck, CarKind::Truck),
            (Kind::Taxi, CarKind::Taxi),
            (Kind::Legend(CarKind::Dogleg), CarKind::Dogleg),
        ] {
            let mut w = quiet(CarKind::Coupe);
            w.car.x = 11.5;
            run(&mut w, 0.6, DOOR);
            let i = oncoming(&mut w, kind, 3, 60.0);
            // Going too fast to be taken.
            w.foot = Some(Walker::at(lane_x(3) - 1.8, 1000.0, 0.0));
            assert!(!w.grab(i as u32, 0, &Walker::at(lane_x(3) - 1.5, w.traffic.position(i, w.time), 0.0)));
            let slot = w.wake(i);
            w.loose[slot].body.vs = 1.0;
            let b = w.vehicle(i).unwrap();
            w.foot = Some(Walker::at(door(kind, &b, -1.0).0 - 0.4, door(kind, &b, -1.0).1, 0.0));
            w.near = vec![i as u32];
            w.car.s = b.s;
            let e = run(&mut w, 2.0, DOOR);
            assert!(e.contains(&Event::Evicted(i as u32)) && e.contains(&Event::GotIn), "{kind:?}: {e:?}");
            assert!(w.foot.is_none() && w.car.kind == car && w.ride == i as u32);
            assert_eq!(w.earned(), car.spec().special.then_some(car));
            assert!(w.vehicle(i).is_none(), "it is no longer traffic");
            let own = w.own(0) as usize;
            assert!(w.vehicle(own).is_some(), "the old one stays behind");
            run(&mut w, 6.0, Input { throttle: 1.0, ..go(0.0, 0.0) });
            assert!(w.car.speed > 20.0, "{kind:?} does {}", w.car.speed);
        }
    }

    #[test]
    fn only_the_first_to_grab_a_vehicle_gets_it() {
        let mut w = quiet(CarKind::Coupe);
        w.role = Role::Host;
        let i = oncoming(&mut w, Kind::Car, 3, 0.0) as u32;
        let slot = w.wake(i as usize);
        w.loose[slot].body.vs = 0.0;
        let b = w.vehicle(i as usize).unwrap();
        let (one, two) = (Walker::at(b.x - 1.4, b.s, 0.0), Walker::at(b.x + 1.4, b.s, 0.0));
        let far = Walker::at(b.x - 1.4, b.s + 20.0, 0.0);
        assert!(!w.grab(i, 2, &far));
        assert!(w.grab(i, 0, &one) && !w.grab(i, 1, &two) && w.grab(i, 0, &one));
        assert_eq!(w.keeper(i), Some(0));
        w.let_be(i, 1);
        assert_eq!(w.keeper(i), Some(0), "only the one who has it can let go");
        w.let_be(i, 0);
        assert!(w.grab(i, 1, &two));
        w.drive_off(i);
        assert!(!w.grab(i, 0, &one), "nobody is thrown out by another player");
    }

    #[test]
    fn a_broken_car_goes_again_after_a_repair_on_foot() {
        let mut w = quiet(CarKind::Coupe);
        let mut events = Vec::new();
        while !w.disabled() {
            w.wear(25.0, &mut events);
        }
        assert!(events.contains(&Event::Disabled));
        run(&mut w, 2.0, Input { throttle: 1.0, boost: true, ..go(0.0, 0.0) });
        assert!(w.car.speed.abs() < 0.5, "{}", w.car.speed);
        run(&mut w, 0.6, DOOR);
        assert!(w.can_fix());
        let fix = Input { fix: true, ..go(0.0, 0.0) };
        let e = run(&mut w, FIX_SECONDS * 0.8, fix);
        assert!(!e.contains(&Event::Repaired) && w.foot.unwrap().fixing);
        let e = run(&mut w, FIX_SECONDS * 0.3, fix);
        assert!(e.contains(&Event::Repaired) && w.damage == 0.0);
        run(&mut w, 1.5, DOOR);
        run(&mut w, 2.0, Input { throttle: 1.0, ..go(0.0, 0.0) });
        assert!(w.car.speed > 15.0);
    }

    #[test]
    fn a_scratch_is_mended_sooner_than_a_wreck() {
        for (damage, most) in [(0.1, 2.0), (0.5, 3.4), (1.0, 5.1)] {
            let mut w = quiet(CarKind::Coupe);
            w.damage = damage;
            run(&mut w, 0.6, DOOR);
            let fix = Input { fix: true, ..go(0.0, 0.0) };
            assert!(!run(&mut w, most - 0.7, fix).contains(&Event::Repaired), "{damage}");
            assert!(run(&mut w, 0.7, fix).contains(&Event::Repaired), "{damage}");
        }
    }

    /// Someone stands in front of a car that blocks the lane. Drivers get angry at the
    /// car, but nobody runs them over, and nobody disappears in front of them.
    #[test]
    fn angry_drivers_shove_cars_and_never_people() {
        let mut w = quiet(CarKind::Coupe);
        (w.car.x, w.car.s) = (lane_x(3), 1000.0);
        run(&mut w, 0.6, DOOR);
        let own = w.ride as usize;
        let i = oncoming(&mut w, Kind::Car, 3, 90.0);
        // No way round.
        for (n, x) in [(1, lane_x(4)), (2, lane_x(5))] {
            let body = Body { x, s: 1000.0, vx: 0.0, vs: 0.0, yaw: 0.0, ..w.vehicle(own).unwrap() };
            w.abandon(w.own(n), body, 0.0);
        }
        let from = w.vehicle(own).unwrap().s;
        let stand = |w: &mut World, x: f32, seconds: f32| {
            let mut events = Vec::new();
            for _ in 0..(seconds / DT) as usize {
                w.foot = Some(Walker { x, s: 993.0, vx: 0.0, vs: 0.0, ..w.foot.unwrap() });
                w.step(go(0.0, 0.0), &mut events);
                assert!(w.vehicle(i).is_some());
            }
            assert!(!events.iter().any(|e| matches!(e, Event::Thrown(_))), "{events:?}");
        };
        stand(&mut w, lane_x(3), 40.0);
        assert!((w.vehicle(own).unwrap().s - from).abs() < 0.5, "they are in the way");
        stand(&mut w, HALF_ROAD - GIRTH, 40.0);
        assert!(w.vehicle(own).unwrap().s > from + 2.0, "{:?} {:?}", w.vehicle(own), w.vehicle(i));
    }

    #[test]
    fn every_course_has_one_taxi() {
        for seed in 0..50 {
            for spacing in [50.0, 80.0, 130.0] {
                let t = Traffic::new(seed, spacing);
                let taxis: Vec<usize> = (0..t.vehicles.len()).filter(|&i| t.vehicles[i].kind == Kind::Taxi).collect();
                assert_eq!(taxis.len(), 1);
                assert!((300.0..2000.0).contains(&t.position(taxis[0], 10.0)), "{}", t.position(taxis[0], 10.0));
            }
        }
    }

    #[test]
    fn legends_come_on_some_nights_and_stay_on_their_own_road() {
        for road in Road::ALL {
            let seen: Vec<f32> = (0..200)
                .filter_map(|seed| {
                    let w = World::new(seed, [50.0, 80.0, 130.0][seed as usize % 3]).with_road(road).with_road(road);
                    let t = &w.traffic;
                    let all: Vec<usize> = (0..t.vehicles.len()).filter(|&i| matches!(t.vehicles[i].kind, Kind::Legend(_))).collect();
                    assert!(all.len() <= 1 && t.vehicles.iter().filter(|v| v.kind == Kind::Taxi).count() == 1);
                    let i = *all.first()?;
                    assert_eq!(Some(t.vehicles[i].kind.car()), road.legend());
                    assert!(t.vehicles[i].speed > 0.0);
                    Some(t.position(i, 0.0))
                })
                .collect();
            if road.legend().is_none() {
                assert!(seen.is_empty());
                continue;
            }
            assert!((100..170).contains(&seen.len()), "{} of 200", seen.len());
            let (low, high) = seen.iter().fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(*s), b.max(*s)));
            assert!(low > 0.0 && high < COURSE_LENGTH - 600.0 && high - low > 1000.0, "{low} to {high}");
        }
    }

    #[test]
    fn a_car_against_the_wall_can_still_be_entered() {
        use std::f32::consts::PI;
        for (yaw, side) in [(0.0, 1.0), (PI, 1.0), (0.0, -1.0), (PI, -1.0), (0.4, 1.0)] {
            for from in [-1.0, 1.0] {
                let mut w = World::with_mode(1, 100_000.0, Mode::Race);
                w.phase = Phase::Playing;
                let mut events = Vec::new();
                let mut b = Car::new(CarKind::Coupe).body();
                (b.x, b.s, b.yaw) = (side * (HALF_ROAD - 1.0), 500.0, yaw);
                w.abandon(w.ride, b, 0.0);
                // Beside it, or squeezed in between it and the wall.
                let x = (b.x + from * 1.4).clamp(GIRTH - HALF_ROAD, HALF_ROAD - GIRTH);
                w.foot = Some(Walker::at(x, 500.5, 0.0));
                w.car.s = 500.0;
                w.step(Input::default(), &mut events);
                for _ in 0..(3.0 / DT) as usize {
                    let door = w.foot.is_some_and(|f| f.act == Act::Free);
                    w.step(Input { door: door && w.foot.is_some(), ..Input::default() }, &mut events);
                    if w.foot.is_none() {
                        break;
                    }
                }
                assert!(w.foot.is_none(), "yaw {yaw}, wall {side}, from {from}: {:?}", w.foot);
            }
        }
    }
}
