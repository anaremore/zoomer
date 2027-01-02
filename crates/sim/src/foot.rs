//! Players out of their cars: walking, getting out and in, being knocked over, and
//! repairs. A player is a person who may be in a car. Every vehicle has a number,
//! the players' own cars too, and getting in only changes which one they drive.
//!
//! On foot `World::car` stands for where the player is, so everything that looks
//! along the road from there works without knowing the difference.

use crate::{ghost::DEADLY_ON_FOOT, *};

/// How fast people go, in m/s.
pub const JOG: f32 = 5.0;
pub const RUN: f32 = 8.6;
/// Running takes this much of the boost a second. Whoever doesn't gets their breath back, up to a part of it.
const SPRINT: f32 = 0.11;
const BREATHE: f32 = 0.05;
const BREATH: f32 = 0.33;
const JUMP: f32 = 5.2;
/// Any vehicle slower than this can be entered, and left without falling over.
pub const SLOW_ENOUGH: f32 = 7.0;
/// A bike that is no faster than this stops when its rider gets off, m/s.
const PARKS: f32 = 2.5;
/// Reach of an arm, from the bodywork.
pub const REACH: f32 = 1.9;
/// How long it takes to get in, and to throw somebody out first.
pub const ENTER_SECONDS: f32 = 0.7;
const THROW_OUT_SECONDS: f32 = 1.3;
const LEAVE_SECONDS: f32 = 0.45;
/// How long to stand at the door waiting for the server's word.
const PATIENCE: f32 = 2.5;
pub const RISE_SECONDS: f32 = 0.9;
/// People as round posts: radius in meters, weight in tonnes.
pub(crate) const GIRTH: f32 = 0.35;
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
    /// Throwing a punch, seconds so far.
    Punching(f32),
    /// Sits beside another player, who drives this vehicle.
    Riding(u32),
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

/// The fastest that somebody who was thrown off goes after landing against something, m/s. A
/// server believes no more than 38.
const LANDS: f32 = 30.0;
/// The same for whoever came off a bike, and how fast they roll aside then.
const ROLLS: (f32, f32) = (7.0, 5.0);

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
    pub(crate) fn go(&mut self, road: Road, hole: bool) {
        let was = (self.x, self.s);
        self.vy -= GRAVITY * DT;
        self.x += self.vx * DT;
        self.y += self.vy * DT;
        self.s += self.vs / (1.0 - road.curvature(self.s) * self.x) * DT;
        if road.floor(self.x, self.s) > self.y + quarry::STEP {
            // The face of a ledge.
            (self.x, self.s, self.vx, self.vs) = (was.0, was.1, 0.0, 0.0);
        }
        let floor = if hole && (over_hole(self.x, self.s) || self.y < -LIP) { -HOLE_DEPTH } else { road.floor(self.x, self.s) };
        if self.y <= floor {
            self.y = floor;
            let bounces = matches!(self.act, Act::Tumbling(_)) && self.vy < -3.0;
            self.vy = if bounces {
                -self.vy * 0.4
            } else if road.is_dirt() {
                // Down a hill or a bank they stay on the ground, or nothing would slow them down.
                let (dx, ds) = road.slope(self.x, self.s);
                (dx * self.vx + ds * self.vs).min(0.0)
            } else {
                0.0
            };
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
        let inside = road.keep_in(self.x, self.s, GIRTH);
        if self.x != inside {
            self.x = inside;
            self.vx *= -0.3;
        }
        self.s = road.hold(self.s);
        (self.s, self.vs) = meet::off_street(road, (self.s, self.vs), GIRTH);
    }

    /// Walks, runs or stops the way the player wants to.
    pub(crate) fn stride(&mut self, input: Input, ground: f32) {
        let (mut x, mut s) = if self.fixing { (0.0, 0.0) } else { input.walk };
        if !(x.is_finite() && s.is_finite()) {
            (x, s) = (0.0, 0.0);
        }
        let long = x.long_side(s).max(1.0);
        let pace = if input.run { RUN } else { JOG } / long;
        let grip = if self.y > ground { 5.0 } else { 32.0 } * DT;
        let (dx, ds) = (x * pace - self.vx, s * pace - self.vs);
        let change = dx.long_side(ds);
        let share = if change > grip { grip / change } else { 1.0 };
        (self.vx, self.vs) = (self.vx + dx * share, self.vs + ds * share);
        if x.long_side(s) > 0.1 {
            self.yaw = wrap(self.yaw + wrap(x.angle_over(s) - self.yaw) * (12.0 * DT).min(1.0));
        }
    }

    /// One step of lying about, until they come to rest and get up.
    pub(crate) fn roll_on(&mut self, ground: f32, gets_up: bool) {
        let Act::Tumbling(t) = self.act else { return };
        self.act = Act::Tumbling(t + DT);
        if self.y <= ground && (self.y - ground > -LIP || self.y <= -HOLE_DEPTH) {
            let pace = self.pace();
            let keep = (1.0 - (9.0 / pace.max(0.1) + 0.7) * DT).max(0.0);
            (self.vx, self.vs) = (self.vx * keep, self.vs * keep);
            if pace < 1.5 && self.vy.abs() < 0.5 && t > 0.7 && gets_up {
                (self.vx, self.vs) = (0.0, 0.0);
                if self.y - ground < -LIP {
                    // Climbs out, on the side that is nearer.
                    (self.x, self.y) = ((HOLE_HALF_SIZE + 1.0).signed_like(self.x), 0.0);
                }
                self.act = Act::Rising(0.0);
            }
        }
    }

    pub(crate) fn jump(&mut self) {
        self.vy = JUMP;
    }

    /// Goes flying.
    pub(crate) fn knock(&mut self, vx: f32, vs: f32, up: f32) {
        (self.vx, self.vs, self.vy) = (vx, vs, up);
        self.act = Act::Tumbling(0.0);
        self.fixing = false;
    }

    /// Where `(x, s)` is from a vehicle's middle, to its right and to its front.
    pub(crate) fn from(&self, b: &Body) -> (f32, f32) {
        let ((sin, cos), dx, ds) = (b.yaw.sine_cosine(), self.x - b.x, self.s - b.s);
        (dx * cos - ds * sin, dx * sin + ds * cos)
    }

    /// Meters between them and the bodywork.
    pub fn gap(&self, b: &Body) -> f32 {
        let (right, forward) = self.from(b);
        (right.abs() - b.half_width).max(0.0).long_side((forward.abs() - b.half_length).max(0.0))
    }

    /// Somebody who was just thrown off lands against something instead of flying through it, and
    /// isn't hurt any more by that.
    fn stop_at(&mut self, b: &Body, height: f32) {
        let mut out = *self;
        out.meet(b, height);
        let (x, s) = (out.x - self.x, out.s - self.s);
        let far = x.long_side(s);
        if far > 0.0 {
            let n = (x / far, s / far);
            // Something too fast from behind goes past them, or it would push them along at its speed.
            if b.vx * n.0 + b.vs * n.1 > LANDS {
                return;
            }
            let closing = ((b.vx - self.vx) * n.0 + (b.vs - self.vs) * n.1).max(0.0);
            (self.x, self.s) = (out.x, out.s);
            (self.vx, self.vs) = (self.vx + n.0 * closing, self.vs + n.1 * closing);
            let slower = (LANDS / self.vx.long_side(self.vs).max(0.1)).min(1.0);
            (self.vx, self.vs) = (self.vx * slower, self.vs * slower);
        }
    }

    /// Whoever came off a bike gets out of the way of what hit them, to the side, or it would take them far from the bike.
    fn roll_aside(&mut self, b: &Body) {
        let (sin, cos) = b.yaw.sine_cosine();
        let side = self.from(b).0.sign();
        let slower = (ROLLS.0 / self.pace().max(0.1)).min(1.0);
        (self.vx, self.vs) = (self.vx * slower, self.vs * slower);
        let more = (ROLLS.1 - (self.vx * cos - self.vs * sin) * side).max(0.0) * side;
        (self.vx, self.vs) = (self.vx + more * cos, self.vs - more * sin);
    }

    /// Keeps bodywork out of people. Returns how fast it came at them if that was
    /// enough to knock them over.
    pub(crate) fn meet(&mut self, b: &Body, height: f32) -> Option<f32> {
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
    /// Whether the player sits in this vehicle now.
    pub(crate) fn drives(&self, vehicle: u32) -> bool {
        self.foot.is_none() && self.ride == vehicle && self.role != Role::Host
    }

    /// What there is to win by finishing in this vehicle. Not somebody else's own car,
    /// however special it is.
    pub fn prize(&self, vehicle: u32) -> Option<CarKind> {
        let kind = self.traffic.vehicles.get(vehicle as usize)?.kind;
        kind.is_legend().then(|| kind.car())
    }

    /// The special car that the player took from the road and is driving. It counts as
    /// long as it goes, whatever it looks like.
    pub fn earned(&self) -> Option<CarKind> {
        let prize = self.prize(self.ride)?;
        (self.foot.is_none() && !self.disabled()).then_some(prize)
    }

    // ------------------------------------------------- Vehicles and players

    /// Leaves a vehicle on the road with nobody in it.
    pub fn abandon(&mut self, vehicle: u32, mut body: Body, damage: Damage) {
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

    /// How a bike goes on by itself that is this high and leans that far to the right: over to the side that it leans to.
    pub fn leave_leaning(&mut self, vehicle: u32, y: f32, rise: f32, lean: f32) {
        let slot = self.slots.get(vehicle as usize).copied().unwrap_or(0) as usize;
        if let Some(l) = slot.checked_sub(1).and_then(|s| self.loose.get_mut(s)) {
            l.body.y = y;
            (l.roll, l.rise) = (lean, rise);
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

    pub fn is_bike(&self, vehicle: u32) -> bool {
        self.traffic.vehicles.get(vehicle as usize).is_some_and(|v| v.kind.car().is_bike())
    }

    /// Whether someone standing at `(x, s)` can get into it at all.
    fn enterable(&self, vehicle: u32, walker: &Walker) -> bool {
        let index = vehicle as usize;
        // Nobody climbs up there.
        if self.traffic.vehicles.get(index).is_some_and(|v| v.kind == Kind::Dumper) {
            return false;
        }
        let upright = self.loose_at(index).is_none_or(|l| {
            let stands = l.roll.wrapped(std::f32::consts::TAU).sine().abs() < 0.3 && l.roll.cosine() > 0.0;
            // Anybody can pick up a bike.
            (l.body.y - self.ground(l.body.x, l.body.s)).abs() < 0.3 && (stands || self.is_bike(vehicle))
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
        let two_wheels = self.is_bike(vehicle);
        let slot = self.wake(index);
        let l = &mut self.loose[slot];
        if empty.is_none() {
            // Wrecks still go, for a while.
            let damage = if l.wrecked.is_some() && self.harm != Harm::Off { Damage::wreck(vehicle) } else { Damage::default() };
            let damage = if two_wheels { damage.on_two_wheels() } else { damage };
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
    pub fn mend(&mut self, vehicle: u32, damage: Damage) {
        let two_wheels = self.is_bike(vehicle);
        let slot = self.slots.get(vehicle as usize).copied().unwrap_or(0) as usize;
        if let Some(e) = slot.checked_sub(1).and_then(|s| self.loose[s].empty.as_mut()) {
            let better = Part::ALL.into_iter().any(|p| damage.level(p) < e.damage.level(p));
            e.damage = damage;
            // Nobody repairs a bike that lies on the road: they have stood it on its wheels.
            if better && two_wheels {
                self.loose[slot - 1].roll = 0.0;
            }
        }
    }

    // --------------------------------------------------------- The player

    /// Out of the car: with a step at walking pace, head over heels at speed.
    pub(crate) fn get_out(&mut self, events: &mut Vec<Event>) {
        let kind = self.traffic.vehicles.get(self.ride as usize).map_or(Kind::Car, |v| v.kind);
        let body = self.car.body();
        // By the driver's door, unless there is a wall.
        let fits = |side: f32| {
            let (x, s) = door(kind, &body, side);
            self.can_stand(x, s)
        };
        // On its side only the door on top opens.
        let top = self.car.tumble.map_or(0.0, |t| t.tilt.roll.sine());
        let own = if self.car.is_overturned() && top < -0.5 { 1.0 } else { -1.0 };
        let side = if fits(own) { own } else { -own };
        let (x, s) = door(kind, &body, side);
        let (sin, cos) = body.yaw.sine_cosine();
        let mut walker = Walker { y: self.ground(x, s), ..Walker::at(x, s, wrap(body.yaw)) };
        let fast = self.car.speed.abs() > SLOW_ENOUGH;
        if fast {
            let (out, flings) = (side * 3.0, self.car.flings());
            walker.knock(body.vx * 0.75 + out * cos + flings.0, body.vs * 0.75 - out * sin + flings.1, 2.8 + flings.2);
        } else {
            (walker.vx, walker.vs) = (body.vx * 0.5, body.vs * 0.5);
            if self.car.kind.is_bike() && self.car.speed.abs() < PARKS {
                // They put its foot down first.
                (self.car.speed, self.car.drift, self.car.spin) = (0.0, 0.0, 0.0);
                self.car.bike = self.car.bike.map(|b| crate::Balance { lean: 0.0, ..b });
            }
            walker.act = Act::Leaving(0.0);
        }
        walker.safe = 0.8;
        self.step_out(walker);
        events.push(Event::GotOut(fast));
    }

    /// Leaves the car where it is, and goes on as `walker`.
    pub(crate) fn step_out(&mut self, walker: Walker) {
        self.drop_drift();
        self.end_combo();
        (self.fixing, self.mending) = (0.0, None);
        let (body, damage) = (self.car.body(), self.car.damage);
        let (tumbling, fall, lean) = (self.car.tumble, self.car.fall, self.car.balance().lean);
        self.car = Car { damage, ..Car::new(self.car.kind) };
        self.foot = Some(walker);
        self.abandon(self.ride, body, damage);
        if self.car.kind.is_bike() {
            self.leave_leaning(self.ride, body.y, fall.rise, lean);
        }
        if let Some(t) = tumbling.filter(|t| !t.is_calm()) {
            self.leave_tumbling(self.ride, fall.y, fall.rise, t.tilt);
        }
        self.near.push(self.ride);
        self.follow(&walker);
    }

    /// `car` goes where the player goes.
    pub(crate) fn follow(&mut self, w: &Walker) {
        (self.car.x, self.car.s, self.car.yaw) = (w.x, w.s, w.yaw);
        (self.car.speed, self.car.drift, self.car.spin) = (0.0, 0.0, 0.0);
        if self.putt.is_some() || self.quarry.is_some() {
            self.car.fall = Fall { y: w.y, rise: 0.0 };
        }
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
            damage: l.empty.map_or(Damage::default(), |e| e.damage),
            ..Car::new(kind)
        };
        if self.putt.is_some() || self.quarry.is_some() {
            self.car.fall.y = b.y;
        }
        self.ride = vehicle;
        self.foot = None;
        self.fixing = 0.0;
        self.invulnerable = self.invulnerable.max(0.5);
        self.refresh_ahead();
        events.push(Event::GotIn);
    }

    /// The vehicle the player could get into from here.
    pub fn at_hand(&self) -> Option<u32> {
        let w = self.foot.as_ref().filter(|w| w.act == Act::Free && w.y - self.ground(w.x, w.s) < 0.2)?;
        self.near
            .iter()
            .copied()
            .filter(|&i| self.enterable(i, w) && self.keeper(i).is_none_or(|k| k == self.me))
            .min_by(|&a, &b| {
                let gap = |i: u32| self.vehicle(i as usize).map_or(f32::MAX, |b| w.gap(&b));
                gap(a).order(&gap(b))
            })
    }

    /// Whether they can run now, which takes boost: what is left of it goes along into the next car.
    fn sprint(&mut self, input: Input, fixing: bool) -> bool {
        if self.putt.is_some() {
            // Every hole starts with the same boost, and that is for the ball.
            return input.run;
        }
        if !input.run {
            // Only once they let go, or they would run in tiny steps.
            if self.boost < BREATH {
                self.boost = (self.boost + BREATHE * DT).min(BREATH);
            }
            return false;
        }
        let runs = self.boost > 0.0;
        if input.walk.0.long_side(input.walk.1) > 0.1 && !fixing {
            self.boost = (self.boost - SPRINT * DT).max(0.0);
        }
        runs
    }

    pub(crate) fn on_foot(&mut self, input: Input, events: &mut Vec<Event>) {
        let Some(mut w) = self.foot else { return };
        if let Act::Riding(vehicle) = w.act {
            return self.ride_along(vehicle, w, input, events);
        }
        // How high they are above it is what matters below.
        let ground = self.ground(w.x, w.s);
        w.safe = (w.safe - DT).max(0.0);
        w.fixing = self.repair(input.fix, events) || input.fix && self.to_heave(&w).is_some();
        let mut entered = None;
        match w.act {
            Act::Free => {
                let run = self.sprint(input, w.fixing);
                w.stride(Input { run, ..input }, ground);
                let at = self.to_heave(&w).unwrap_or(self.ride);
                if w.fixing && let Some(b) = self.vehicle(at as usize) {
                    w.yaw = (b.x - w.x).angle_over(b.s - w.s);
                }
                if input.jump && w.y <= ground && !w.fixing {
                    w.jump();
                    events.push(Event::Jumped);
                }
                if input.punch && !w.fixing && self.has_fists() {
                    w.act = Act::Punching(0.0);
                } else if input.door && let Some(vehicle) = self.lift_at_hand() {
                    w.act = Act::Riding(vehicle);
                    w.fixing = false;
                    self.foot = Some(w);
                    events.push(Event::Hopped(true));
                    return self.ride_along(vehicle, w, Input::default(), events);
                } else if input.door && let Some(vehicle) = self.at_hand() {
                    w.robbing = self.has_driver(vehicle);
                    w.act = Act::Entering(vehicle, 0.0);
                    w.fixing = false;
                    if self.role == Role::Solo {
                        self.grab(vehicle, self.me, &w);
                    }
                }
            }
            Act::Tumbling(_) => w.roll_on(ground, self.life == Life::Alive),
            Act::Punching(t) => {
                w.stride(Input { run: false, ..input }, ground);
                self.punch(t, &mut w, events);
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
            Act::Riding(_) => {}
        }
        let holds = if let Act::Entering(vehicle, _) = w.act { Some(vehicle) } else { None };
        if self.putt.is_some() {
            self.walk_on_felt(&mut w, events);
        } else {
            w.go(self.road, self.traffic.hole);
        }
        self.keep_clear(&mut w);
        // Whoever is done with a hole is in nobody's way.
        if !self.putt.is_some_and(|round| round.watching) {
            self.dodge(&mut w, events);
        }
        if let Some(vehicle) = holds.filter(|_| !matches!(w.act, Act::Entering(..))) {
            // Whoever falls into the hole lets go of the door.
            self.let_be(vehicle, self.me);
        }
        self.foot = Some(w);
        self.follow(&w);
        if let Some(vehicle) = entered {
            self.sit(vehicle, events);
        }
    }

    /// The car of another player that has a seat for this one, as long as it stands. One that is free and nearer comes first.
    pub fn lift_at_hand(&self) -> Option<u32> {
        let w = self.foot.as_ref().filter(|w| self.is_meet() && w.act == Act::Free && w.y - self.ground(w.x, w.s) < 0.2)?;
        let stands = |b: &Body| b.vx.long_side(b.vs) < SLOW_ENOUGH && w.gap(b) < REACH;
        let lifts = self.driven.iter().filter(|d| d.seat && stands(&d.body));
        let lift = lifts.min_by(|a, b| w.gap(&a.body).order(&w.gap(&b.body)))?;
        let nearer = self.at_hand().and_then(|i| self.vehicle(i as usize)).is_some_and(|b| w.gap(&b) < w.gap(&lift.body));
        (!nearer).then_some(lift.vehicle)
    }

    /// What the player sits in or on without driving it.
    pub fn rides_on(&self) -> Option<u32> {
        self.life.rides_on(self.foot)
    }

    /// Whether whoever rides along could get out now.
    pub fn may_get_out(&self) -> bool {
        self.rides_on().and_then(|v| self.anywhere(v)).is_some_and(|b| b.vx.long_side(b.vs) < SLOW_ENOUGH)
    }

    /// One step beside another player. It ends when that one leaves or wants nobody there, or the player gets out.
    fn ride_along(&mut self, vehicle: u32, mut w: Walker, input: Input, events: &mut Vec<Event>) {
        let there = self.anywhere(vehicle).filter(|b| (b.s - w.s).abs() < 60.0);
        let welcome = self.driven.iter().any(|d| d.vehicle == vehicle && d.seat);
        if let Some(b) = there {
            (w.x, w.y, w.s, w.yaw) = (b.x, b.y.max(0.0), b.s, wrap(b.yaw));
            (w.vx, w.vy, w.vs) = (b.vx, 0.0, b.vs);
        }
        if there.is_none() || !welcome || input.door && self.may_get_out() {
            let kind = self.traffic.vehicles.get(vehicle as usize).map_or(Kind::Car, |v| v.kind);
            // By the other door than the driver, unless there is a wall.
            let out = there.map(|b| [1.0, -1.0].map(|side| door(kind, &b, side)));
            let out = out.and_then(|doors| doors.into_iter().find(|d| self.can_stand(d.0, d.1)));
            (w.x, w.s) = out.unwrap_or((w.x, w.s));
            w = Walker { y: self.ground(w.x, w.s), safe: 1.2, ..Walker::at(w.x, w.s, w.yaw) };
            events.push(Event::Hopped(false));
        }
        self.foot = Some(w);
        self.follow(&w);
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
            // Whoever held on to something that got too fast is no faster than anybody else without it.
            let share = (RUN / w.vx.long_side(w.vs).max(RUN)).min(1.0);
            (w.vx, w.vs) = (w.vx * share, w.vs * share);
            events.push(Event::Refused);
            return None;
        };
        let kind = self.traffic.vehicles[index].kind;
        // Not by a door that is up against the wall: then it's over the bonnet.
        let road = self.road;
        let inside = |p: (f32, f32)| (road.keep_in(p.0, p.1, GIRTH), p.1);
        let far = |p: (f32, f32)| (p.0 - w.x).long_side(p.1 - w.s);
        // Nor by one that is in the rock beside a ledge.
        let rock = |p: (f32, f32)| self.road.hilly() && self.road.floor(p.0, p.1) > w.y + quarry::STEP;
        let cost = |p: (f32, f32)| far(p) + if inside(p) != p || rock(p) { 20.0 } else { 0.0 };
        let (left, right) = (door(kind, &b, -1.0), door(kind, &b, 1.0));
        let to = if cost(left) < cost(right) { left } else { right };
        let to = inside(to);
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

    /// Keeps somebody out of what stands or moves on this course by itself.
    pub fn keep_clear(&self, w: &mut Walker) {
        if self.road == Road::MovieStudio || self.road.is_meet() {
            studio::keep_off_boards(w, self.road, self.tick);
        } else if self.road == Road::FinalApproach {
            airport::keep_aside(w, self.beat(self.tick));
        }
    }

    /// Everything on wheels near the player, against the player.
    fn dodge(&mut self, w: &mut Walker, events: &mut Vec<Event>) {
        if matches!(w.act, Act::Entering(..)) {
            return;
        }
        let vehicles = self.near.iter().filter_map(|&i| {
            let height = self.traffic.vehicles[i as usize].kind.size().1;
            Some((self.vehicle(i as usize)?, height, i == self.ride))
        });
        // Other players' cars, which are nowhere among the traffic.
        let others = self.cars.iter().filter(|c| c.mass > 2.0 * WEIGHT).map(|c| (*c, 1.4, false));
        let all: Vec<(Body, f32, bool)> =
            vehicles.chain(others).filter(|(b, ..)| (b.s - w.s).abs() < b.half_length + b.half_width + 2.0).collect();
        for (body, height, own) in all {
            let down = matches!(w.act, Act::Tumbling(_) | Act::Rising(_));
            if down && w.safe > 0.0 {
                if !own && matches!(w.act, Act::Tumbling(_)) {
                    // Heights count from the ground there, or on a hill nothing would be low enough to hit.
                    let ground = self.ground(w.x, w.s);
                    let mut after = Walker { y: w.y - ground, ..*w };
                    let was = (after.x, after.s);
                    after.stop_at(&Body { y: body.y - ground, ..body }, height);
                    if (after.x, after.s) != was && self.car.kind.is_bike() {
                        after.roll_aside(&body);
                    }
                    *w = Walker { y: w.y, ..after };
                }
                continue;
            }
            let ground = self.ground(w.x, w.s);
            let mut after = Walker { y: w.y - ground, ..*w };
            let hit = after.meet(&Body { y: body.y - ground, ..body }, height);
            after.y = w.y;
            if hit.is_some() && w.safe > 0.0 {
                continue;
            }
            *w = after;
            if let Some(hit) = hit {
                w.safe = 0.6;
                events.push(Event::Thrown(hit));
                if self.is_deadly(hit, DEADLY_ON_FOOT) && self.life == Life::Alive {
                    self.die(events);
                }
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
            let near = self.foot.as_ref().is_some_and(|w| !self.is_ghost() && w.gap(b) < 14.0);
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

    #[test]
    fn whoever_falls_into_the_hole_lets_go_of_the_door() {
        let mut w = World::new(3, 100_000.0);
        w.phase = Phase::Playing;
        w.car.s = COURSE_LENGTH - 3.0;
        w.get_out(&mut Vec::new());
        let (car, mut me) = (w.ride, Walker::at(w.car.x, w.car.s, 0.0));
        assert!(w.grab(car, w.me, &me));
        (me.x, me.y, me.s, me.act) = (0.0, -1.0, COURSE_LENGTH, Act::Entering(car, 0.0));
        w.foot = Some(me);
        w.step(Input::default(), &mut Vec::new());
        assert!(matches!(w.foot, Some(Walker { act: Act::Tumbling(_), .. })));
        assert_eq!(w.keeper(car), None);
    }
}
