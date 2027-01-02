//! Cars as solid bodies: contact between two boxes, and the traffic that has been
//! disturbed. Undisturbed traffic runs on rails (see `Traffic`). A vehicle comes
//! off them when it is hit, or when its driver has to brake for something.

use crate::*;
use std::f32::consts::{PI, TAU};

/// A box on the road. `yaw` is 0 facing down the road and positive to the right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub x: f32,
    pub y: f32,
    pub s: f32,
    pub yaw: f32,
    pub vx: f32,
    pub vs: f32,
    /// rad/s, positive to the right.
    pub spin: f32,
    pub half_width: f32,
    pub half_length: f32,
    /// Tonnes.
    pub mass: f32,
}

/// Bounce and grip of metal on metal.
const BOUNCE: f32 = 0.15;
const RUB: f32 = 0.35;
/// Overlapping less than this sideways is a glancing blow.
const GLANCE: f32 = 0.8;

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    /// From the first body to the second.
    pub(crate) normal: (f32, f32),
    pub(crate) depth: f32,
    pub(crate) at: (f32, f32),
}

impl Contact {
    /// The same, but undone only so far at once.
    pub(crate) fn eased(self, most: f32) -> Self {
        Self { depth: self.depth.min(most), ..self }
    }
}

impl Body {
    fn axes(&self) -> [((f32, f32), f32); 2] {
        let (sin, cos) = self.yaw.sine_cosine();
        [((cos, -sin), self.half_width), ((sin, cos), self.half_length)]
    }

    fn corners(&self) -> [(f32, f32); 4] {
        let [(r, w), (f, l)] = self.axes();
        [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(a, b)| {
            (self.x + r.0 * w * a + f.0 * l * b, self.s + r.1 * w * a + f.1 * l * b)
        })
    }

    fn contains(&self, p: (f32, f32)) -> bool {
        let d = (p.0 - self.x, p.1 - self.s);
        self.axes().iter().all(|(a, half)| (d.0 * a.0 + d.1 * a.1).abs() <= half + 0.01)
    }

    /// How far it reaches along a direction.
    pub(crate) fn reach(&self, n: (f32, f32)) -> f32 {
        self.axes().iter().map(|(a, half)| (a.0 * n.0 + a.1 * n.1).abs() * half).sum()
    }

    /// Its reach across and along the road.
    pub(crate) fn span(&self) -> (f32, f32) {
        let [(r, w), (f, l)] = self.axes();
        (r.0.abs() * w + f.0.abs() * l, r.1.abs() * w + f.1.abs() * l)
    }

    pub fn touches(&self, other: &Body) -> Option<Contact> {
        // Clipping a corner slides past instead of stopping dead.
        self.touches_by(other, Self::glance)
    }

    pub(crate) fn glance(long: bool, _: (f32, f32), depth: f32) -> f32 {
        if !long && depth < GLANCE { depth - 10.0 } else { depth }
    }

    /// The way out is the one that costs the least: `cost` is asked whether it is along one of
    /// the two, which way it is and how far.
    pub(crate) fn touches_by(&self, other: &Body, cost: impl Fn(bool, (f32, f32), f32) -> f32) -> Option<Contact> {
        let d = (other.x - self.x, other.s - self.s);
        let most = self.half_length + self.half_width + other.half_length + other.half_width;
        if d.0.abs() > most || d.1.abs() > most || (self.y - other.y).abs() > 1.4 {
            return None;
        }
        let mut best: Option<((f32, f32), f32, f32)> = None;
        for body in [self, other] {
            for (i, (axis, _)) in body.axes().into_iter().enumerate() {
                let apart = d.0 * axis.0 + d.1 * axis.1;
                let depth = self.reach(axis) + other.reach(axis) - apart.abs();
                if depth <= 0.0 {
                    return None;
                }
                let side = if apart < 0.0 { -1.0 } else { 1.0 };
                let cost = cost(i == 1, (axis.0 * side, axis.1 * side), depth);
                if best.is_none_or(|b| cost < b.2) {
                    best = Some(((axis.0 * side, axis.1 * side), depth, cost));
                }
            }
        }
        let (normal, depth, _) = best?;
        let (mut sum, mut count) = ((0.0, 0.0), 0.0);
        let inside = self.corners().into_iter().filter(|&p| other.contains(p));
        for p in inside.chain(other.corners().into_iter().filter(|&p| self.contains(p))) {
            sum = (sum.0 + p.0, sum.1 + p.1);
            count += 1.0;
        }
        let at = if count > 0.0 {
            (sum.0 / count, sum.1 / count)
        } else {
            let r = self.reach(normal);
            (self.x + normal.0 * r, self.s + normal.1 * r)
        };
        Some(Contact { normal, depth, at })
    }

    /// Speed of the bodywork at a point.
    fn speed_at(&self, p: (f32, f32)) -> (f32, f32) {
        (self.vx + self.spin * (p.1 - self.s), self.vs - self.spin * (p.0 - self.x))
    }

    fn inertia(&self) -> f32 {
        self.mass * (self.half_width.squared() + self.half_length.squared()) / 3.0
    }

    /// How easily a push along `n` at `p` moves that point.
    fn give(&self, p: (f32, f32), n: (f32, f32)) -> f32 {
        let arm = (p.1 - self.s) * n.0 - (p.0 - self.x) * n.1;
        1.0 / self.mass + arm * arm / self.inertia()
    }

    fn push(&mut self, p: (f32, f32), j: (f32, f32)) {
        self.vx += j.0 / self.mass;
        self.vs += j.1 / self.mass;
        self.spin += ((p.1 - self.s) * j.0 - (p.0 - self.x) * j.1) / self.inertia();
    }

    /// Bounces two bodies apart. Returns the size of the push between them, so
    /// dividing by a mass gives how much speed that body gained or lost.
    pub fn collide(&mut self, other: &mut Body, c: Contact) -> f32 {
        let total = self.mass + other.mass;
        let (mine, theirs) = (c.depth * other.mass / total, c.depth * self.mass / total);
        self.x -= c.normal.0 * mine;
        self.s -= c.normal.1 * mine;
        other.x += c.normal.0 * theirs;
        other.s += c.normal.1 * theirs;

        let (a, b) = (self.speed_at(c.at), other.speed_at(c.at));
        let v = (b.0 - a.0, b.1 - a.1);
        let n = c.normal;
        let meeting = -(v.0 * n.0 + v.1 * n.1);
        if meeting <= 0.0 {
            return 0.0;
        }
        let j = (1.0 + BOUNCE) * meeting / (self.give(c.at, n) + other.give(c.at, n));
        let t = (-n.1, n.0);
        let across = v.0 * t.0 + v.1 * t.1;
        let rub = (-across / (self.give(c.at, t) + other.give(c.at, t))).clamp(-RUB * j, RUB * j);
        let j = (n.0 * j + t.0 * rub, n.1 * j + t.1 * rub);
        other.push(c.at, j);
        self.push(c.at, (-j.0, -j.1));
        j.0.long_side(j.1)
    }

    /// Bounces off the barriers, turning as real bodywork would. Returns how much
    /// speed it took and where, or `None` if it isn't touching one.
    pub(crate) fn off_walls(&mut self, road: Road) -> Option<(f32, (f32, f32))> {
        let (x, s) = road.settle(self.x, self.s, 0.0);
        let side = road.side(x, s);
        let (edge, way) = road.wall(side, s);
        // Out through the barrier, and along it.
        let (sin, cos) = way.sine_cosine();
        let (n, t) = ((side * cos, -side * sin), (sin, cos));
        let over = (x * side - edge) * cos + self.reach(n);
        (over > 0.0).then(|| self.off_plane(n, t, over))
    }

    /// Bounces off something straight that it is in this deep. `n` points into that, and `t` along it.
    pub(crate) fn off_plane(&mut self, n: (f32, f32), t: (f32, f32), over: f32) -> (f32, (f32, f32)) {
        self.x -= n.0 * over;
        self.s -= n.1 * over;
        let at = self
            .corners()
            .into_iter()
            .max_by(|a, b| (a.0 * n.0 + a.1 * n.1).order(&(b.0 * n.0 + b.1 * n.1)))
            .unwrap_or((self.x, self.s));
        let v = self.speed_at(at);
        let meeting = v.0 * n.0 + v.1 * n.1;
        if meeting <= 0.0 {
            return (0.0, at);
        }
        let j = (1.0 + BOUNCE) * meeting / self.give(at, n);
        let rub = (-(v.0 * t.0 + v.1 * t.1) / self.give(at, t)).clamp(-RUB * j, RUB * j);
        self.push(at, (t.0 * rub - n.0 * j, t.1 * rub - n.1 * j));
        (j.long_side(rub) / self.mass, at)
    }
}

/// A vehicle that has left the rails.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loose {
    /// Index into the traffic list.
    pub vehicle: u32,
    pub body: Body,
    pub rise: f32,
    /// Tipping over sideways, radians and rad/s.
    pub roll: f32,
    pub roll_speed: f32,
    /// Nobody is driving it any more; seconds since then.
    pub wrecked: Option<f32>,
    /// What the driver is doing, m/s^2.
    pub accel: f32,
    /// Where across the road the driver wants to be: in their lane, or beside
    /// whatever is in the way.
    pub aim: f32,
    /// Left behind, and free to take. It stays until then.
    pub empty: Option<Empty>,
}

/// A vehicle without its driver.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Empty {
    pub damage: Damage,
    /// The player who is about to get in.
    pub keeper: Option<u8>,
}

/// Something a driver has to stop for.
#[derive(Clone, Copy, Debug)]
struct Obstacle {
    x: f32,
    s: f32,
    /// Half of its size, across and along.
    size: (f32, f32),
    /// Along the road.
    speed: f32,
    /// How much room to leave when it stands still.
    room: f32,
    person: bool,
}

/// A stopped vehicle that isn't simply waiting in line. This much room is enough to
/// steer round it.
const ROOM: f32 = 8.0;
/// Anything lighter is a person, in tonnes.
const PERSON: f32 = 0.2;

impl Obstacle {
    fn of(b: &Body, line: bool) -> Self {
        let mut size = b.span();
        let person = b.mass < PERSON;
        if person {
            // They may well take another step.
            size.0 += 0.5 + b.vx.abs().min(8.0) * 0.5;
        }
        let stuck = !line && b.vs.abs() < 1.5;
        Self { x: b.x, s: b.s, size, speed: b.vs, room: if stuck && !person { ROOM } else { 4.0 }, person }
    }
}

/// Hardest a driver brakes, m/s^2.
const BRAKES: f32 = 8.0;
/// A driver on the rails notices trouble this far ahead.
const SIGHT: f32 = 150.0;
/// Whoever has stood between two lanes, or first in line behind something that nobody
/// will move, for this many looks, ten a second, gives up and is cleared away like a wreck.
/// Without that, one driver who can't get round something holds up every lane for good.
const GIVES_UP: u32 = 150;
/// Nobody should see a car vanish, so with a player this close they lose their temper
/// instead, and shove whatever it is out of the way for this many looks.
const IN_VIEW: f32 = 300.0;
const SHOVING: u32 = 60;

/// How fast legendary cars flee, in m/s: too fast for traffic, and slow enough for
/// anything on wheels to stay with them.
pub(crate) const FLIGHT: f32 = 42.0;
/// Seconds their drivers keep that up. A car on their bumper wears them down faster.
pub(crate) const NERVE: f32 = 12.0;
/// Then they stand beside the road for this long, and that is the time to take it.
const CALMS_DOWN: f32 = 8.0;
/// They notice whoever comes up behind them this close.
const NOTICES: f32 = 70.0;

/// Everything drivers going one way have to mind, in order along the road, so that each
/// only looks at what is near.
struct Seen {
    slow: Vec<Obstacle>,
    /// Too fast to leave out because it is still far away.
    fast: Vec<Obstacle>,
}

/// Nothing slower than `FAST` matters from further off than this.
const NEARBY: f32 = 175.0;
const FAST: f32 = 40.0;

impl Seen {
    fn new(all: impl Iterator<Item = Obstacle>) -> Self {
        let (fast, mut slow): (Vec<_>, Vec<_>) = all.partition(|o| o.speed.abs() > FAST);
        slow.sort_by(|a, b| a.s.order(&b.s));
        Self { slow, fast }
    }

    fn near(&self, s: f32) -> impl Iterator<Item = &Obstacle> {
        let from = self.slow.partition_point(|o| o.s < s - NEARBY);
        self.slow[from..].iter().take_while(move |o| o.s <= s + NEARBY).chain(&self.fast)
    }
}

/// A vehicle on the rails, as others see it.
struct Railed {
    s: f32,
    x: f32,
    size: (f32, f32),
    speed: f32,
}

/// The space along and across the road that a vehicle takes up. Nearly all pairs are
/// clear of each other, and this tells much quicker than `Body::touches`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Room {
    x: f32,
    s: f32,
    wide: f32,
    /// Below zero for a vehicle that isn't there, which nothing touches.
    long: f32,
}

impl Room {
    fn of(body: Option<Body>) -> Self {
        match body {
            Some(b) => {
                let (wide, long) = b.span();
                Self { x: b.x, s: b.s, wide, long }
            }
            None => Self { long: f32::NEG_INFINITY, ..Self::default() },
        }
    }

    /// Certainly not touching: there is a little to spare, whatever the rounding.
    fn clear_of(&self, other: &Self) -> bool {
        (self.s - other.s).abs() > self.long + other.long + 0.02
            || (self.x - other.x).abs() > self.wide + other.wide + 0.02
    }
}

impl Loose {
    /// Wrecks are cleared away after this long.
    pub const CLEARED: f32 = 9.0;

    pub fn is_gone(&self) -> bool {
        self.wrecked.is_some_and(|t| t > Self::CLEARED)
    }

    /// Takes a hit that changed its speed by `change` m/s.
    pub(crate) fn hurt(&mut self, change: f32) {
        if change > 5.0 && self.wrecked.is_none() {
            self.wrecked = Some(0.0);
        }
        if change > 11.0 && self.body.y <= 0.0 {
            // Trucks hardly leave the ground.
            let light = (2.0 / self.body.mass).min(1.0);
            self.rise = change * 0.13 * light;
            self.roll_speed = -(change * 0.16 * light) * self.body.spin.sign();
        }
    }

    /// `hole` tells whether there is one to fall into.
    pub fn step(&mut self, vehicle: &Vehicle, road: Road, hole: bool, dt: f32) {
        if road == Road::PuttPalace {
            return felt::rest(self, putt::hole_at(self.body.s), dt);
        }
        let b = &mut self.body;
        let lost = self.empty.is_some() && vehicle.kind.car().is_bike() && b.vx.long_side(b.vs) < 0.5;
        if lost && b.y <= -HOLE_DEPTH {
            // Down there nobody could reach it. Their riders climb out, and take it with them.
            (b.x, b.y) = ((HOLE_HALF_SIZE + 1.5).signed_like(b.x), 0.0);
            (b.vx, b.vs, self.rise) = (0.0, 0.0, 0.0);
        }
        let down = b.y < -LIP;
        let floor = if down || (hole && over_hole(b.x, b.s) && b.fits_hole()) { -HOLE_DEPTH } else { road.floor(b.x, b.s) };
        if down && self.wrecked.is_none() {
            self.wrecked = Some(0.0);
        }
        // Nobody tows away what everyone is after, unless it is down in the hole.
        let kept = self.empty.is_some() || (matches!(vehicle.kind, Kind::Legend(_)) && !down);
        if let Some(t) = self.wrecked.as_mut().filter(|_| !kept) {
            *t += dt;
        }
        let bend = road.curvature(b.s);
        let along = b.vs / (1.0 - bend * b.x);
        if self.wrecked.is_some() {
            // It carries straight on while the road turns away.
            let (x, s) = (b.vx, b.vs);
            b.vx -= bend * s * along * dt;
            b.vs += bend * x * along * dt;
            b.yaw -= bend * along * dt;
        }
        let was = (b.x, b.s);
        // A bike without its rider stands on its foot if it stands still. Any other goes over, also in the air.
        let riderless = self.empty.is_some() && vehicle.kind.car().is_bike();
        if riderless {
            let over = wrap(self.roll);
            if over.abs() > bike::TIPS {
                self.roll = bike::topple(over, dt);
            } else if b.y > floor + 0.1 || b.vx.long_side(b.vs) > bike::ROLLS_ON {
                let side = if b.spin.abs() > 0.05 { b.spin } else { b.x + 0.01 };
                self.roll = (bike::TIPS * 1.5).signed_like(side);
            }
        }
        b.y += self.rise * dt;
        self.rise -= GRAVITY * dt;
        self.roll += self.roll_speed * dt;
        if b.y <= floor {
            b.y = floor;
            self.rise = if riderless {
                // Down a hill it stays on the ground. On its side no lip throws it far, and it digs in where it comes down.
                let (dx, ds) = road.slope(b.x, b.s);
                let climb = dx * b.vx + ds * along;
                let hit = climb - self.rise;
                let lies = wrap(self.roll).abs() > 0.8;
                if lies && hit > bike::DIGS.0 {
                    let left = 1.0 - ((hit - bike::DIGS.0) * bike::DIGS.1).min(0.5);
                    (b.vx, b.vs) = (b.vx * left, b.vs * left);
                }
                let throws = if lies { climb.min(climb * 0.3) } else { climb };
                throws + if hit > 4.0 { hit * 0.15 } else { 0.0 }
            } else if self.rise < -3.0 {
                -self.rise * 0.3
            } else {
                0.0
            };
            // Without a driver it stays on whatever side it comes down on, on a road where it can be turned over again.
            let out = self.empty.is_some() || self.wrecked.is_some() && !kept;
            let tumbles = out && !vehicle.kind.car().is_bike();
            if tumbles {
                tumble::rock(&mut self.roll, &mut self.roll_speed, dt);
            } else {
                self.roll_speed = 0.0;
            }
            // Comes to rest on its wheels or its roof.
            let half = if kept { TAU } else { PI };
            let rest = (self.roll / half).round() * half;
            // A bike that has gone over lies on its side.
            let over = wrap(self.roll);
            let bike = vehicle.kind.car().is_bike();
            // One that nobody holds up goes over from the least lean.
            let lies = bike && over.abs() > if self.empty.is_some() { bike::TIPS } else { 0.5 };
            let rest = if lies { bike::LYING.signed_like(over) } else { rest };
            let rest = if tumbles { self.roll } else { rest };
            if !(lies && riderless) {
                self.roll += (rest - self.roll) * (7.0 * dt).min(1.0);
            }

            let (sin, cos) = b.yaw.sine_cosine();
            let mut forward = b.vx * sin + b.vs * cos;
            let mut side = b.vx * cos - b.vs * sin;
            let on_roof = if tumbles { rest.cosine() < 0.6 } else { rest.wrapped(TAU) > 1.0 };
            side -= side.clamp(-9.0 * dt, 9.0 * dt);
            if self.wrecked.is_some() {
                let drag = if lies {
                    // On its handlebars and pedals, so that it doesn't get far without its rider. They dig in when it is fast.
                    let soft = matches!(road.ground(b.x, b.s), Ground::Loose | Ground::Sand | Ground::Gravel | Ground::Snow);
                    (if soft { 16.0 } else { 11.0 }) + 0.5 * (forward.abs() - 10.0).max(0.0)
                } else if on_roof {
                    5.0
                } else if self.empty.is_some() && forward.abs() < 3.0 {
                    // Whole, and out of gear: it can be pushed.
                    1.5
                } else {
                    6.5
                };
                forward -= forward.clamp(-drag * dt, drag * dt);
                b.spin -= b.spin.clamp(-3.5 * dt, 3.5 * dt);
            } else {
                forward = (forward + self.accel * dt).clamp(0.0, vehicle.kind.fastest(vehicle.speed));
                // Hold the lane, and get back into it after a nudge.
                let way = if vehicle.speed < 0.0 { PI } else { 0.0 };
                let dir = vehicle.speed.sign();
                // Slow cars turn as sharply as it takes to get round something.
                let sharp = 0.12 + 0.43 * ((16.0 - forward) / 10.0).clamp(0.0, 1.0);
                let want = way + ((self.aim - b.x) * sharp * dir).clamp(-sharp, sharp);
                let off = wrap(want - b.yaw);
                let most = (forward * if forward < 16.0 { 0.25 } else { 0.12 }).min(1.2);
                b.spin += ((off * 4.0).clamp(-most, most) - b.spin) * (8.0 * dt).min(1.0);
                if off.abs() > 0.8 {
                    self.wrecked = Some(0.0);
                }
            }
            b.vx = forward * sin + side * cos;
            b.vs = forward * cos - side * sin;
        }
        b.yaw = wrap(b.yaw + b.spin * dt);
        b.x += b.vx * dt;
        b.s += b.vs / (1.0 - bend * b.x) * dt;
        if down {
            b.off_pit_walls();
        } else {
            if road.floor(b.x, b.s) > b.y + quarry::STEP {
                // Against the face of a ledge.
                (b.x, b.s, b.vx, b.vs) = (was.0, was.1, b.vx * -0.3, b.vs * -0.3);
            }
            b.off_walls(road);
            (b.x, b.s) = road.settle(b.x, b.s, dirt::STAYS);
        }
    }
}

/// How hard a driver at `(x, s)` moving at `speed` has to brake for what is ahead
/// in the way. Negative means carry on.
fn braking<'a>(
    x: f32,
    aim: f32,
    s: f32,
    speed: f32,
    size: (f32, f32),
    obstacles: impl IntoIterator<Item = &'a Obstacle>,
) -> f32 {
    let way = speed_sign(speed);
    let mut need = -1.0_f32;
    for o in obstacles {
        let ov = o.speed;
        let gap = (o.s - s) * way - o.size.1 - size.1;
        // Where we will be by the time we get there.
        let x = x + (aim - x) * (gap / 9.0).clamp(0.0, 1.0);
        if gap < -1.0 || gap > SIGHT || (o.x - x).abs() > o.size.0 + size.0 + 0.25 {
            continue;
        }
        let closing = speed.abs() - ov * way;
        if gap < o.room && closing > -2.0 {
            need = need.max(BRAKES);
        } else if closing > 0.0 {
            let room = (gap - o.room + 1.0).max(0.5);
            need = need.max(closing * closing / (2.0 * room));
            if closing > 1.5 {
                // Whoever is slowing down ahead may well stop dead.
                let theirs = (ov * way).max(0.0).squared() / (2.0 * BRAKES);
                need = need.max(0.9 * speed * speed / (2.0 * (room + theirs)));
            }
        } else if gap < speed.abs() * 0.6 {
            // Following too closely: just roll.
            need = need.max(0.3);
        }
    }
    need
}

fn speed_sign(speed: f32) -> f32 {
    if speed.is_sign_negative() { -1.0 } else { 1.0 }
}

impl Traffic {
    /// A vehicle on the rails, as a body.
    pub fn body(&self, index: usize, time: f32) -> Body {
        let v = &self.vehicles[index];
        let (half_width, _, half_length) = v.kind.size();
        let s = self.position(index, time);
        let (x, slant) = self.line(index, s);
        let mut body = Body {
            x,
            y: 0.0,
            s,
            yaw: slant.arctangent() + if v.speed < 0.0 { PI } else { 0.0 },
            vx: slant * v.speed,
            vs: v.speed,
            spin: 0.0,
            half_width,
            half_length,
            mass: v.kind.mass(),
        };
        self.drop_in(index, &mut body);
        body
    }
}

impl World {
    /// Traffic waits behind the grid, bumper to bumper, until the start. Nobody may
    /// drive through the cars lined up there. Whoever would be short of `from` joins the queue at `line`.
    pub(crate) fn hold_traffic(&mut self, from: f32, line: f32) {
        for lane in if self.is_one_way() { 0 } else { LANES / 2 }..LANES {
            let mut waiting: Vec<(f32, usize)> = (0..self.traffic.vehicles.len())
                .filter(|&i| self.traffic.vehicles[i].x == lane_x(lane))
                .map(|i| (self.traffic.position(i, self.time), i))
                .filter(|v| v.0 < from)
                .collect();
            waiting.sort_by(|a, b| b.0.order(&a.0));
            let mut line = line;
            for (_, i) in waiting {
                let slot = self.wake(i);
                let body = &mut self.loose[slot].body;
                body.vs = 0.0;
                body.s = line - body.half_length;
                line = body.s - body.half_length - 3.0;
            }
        }
    }

    /// Whether everybody goes the same way, on all lanes.
    pub fn is_one_way(&self) -> bool {
        self.road == Road::CutUp
    }

    /// Any vehicle that is still around, wherever it is.
    pub fn vehicle(&self, index: usize) -> Option<Body> {
        match self.loose_at(index) {
            Some(l) if l.is_gone() => None,
            Some(l) => Some(l.body),
            None if self.is_absent(index) || self.traffic.is_towed(index, self.time) => None,
            None => Some(self.traffic.body(index, self.time)),
        }
    }

    /// Some player drives it.
    pub fn is_absent(&self, index: usize) -> bool {
        let own = |v: &Vehicle| matches!(v.kind, Kind::Own(_));
        index >= self.traffic.vehicles.len()
            || self.slots.get(index) == Some(&0) && self.traffic.vehicles.get(index).is_none_or(own)
            || self.taken.get(index) == Some(&true)
    }

    /// A vehicle as what other things run into.
    pub(crate) fn solid(&self, index: usize, body: &Body) -> Solid {
        let kind = self.traffic.vehicles[index].kind.car();
        Solid::of(kind, body, self.loose_at(index).map_or(0.0, |l| l.roll), false)
    }

    pub fn loose_at(&self, index: usize) -> Option<&Loose> {
        let slot = *self.slots.get(index)?;
        self.loose.get(slot.checked_sub(1)? as usize)
    }

    /// Takes a vehicle off the rails, and says where it is in `loose`.
    pub(crate) fn wake(&mut self, index: usize) -> usize {
        if self.slots[index] == 0 {
            self.loose.push(Loose {
                vehicle: index as u32,
                body: self.traffic.body(index, self.time),
                rise: 0.0,
                roll: 0.0,
                roll_speed: 0.0,
                wrecked: None,
                accel: 0.0,
                aim: self.traffic.line(index, self.traffic.position(index, self.time)).0,
                empty: None,
            });
            self.slots[index] = self.loose.len() as u32;
            self.woken[index] = self.tick;
        }
        self.slots[index] as usize - 1
    }

    /// Overwrites a vehicle with what another machine says about it.
    pub fn put(&mut self, state: Loose) {
        let index = state.vehicle as usize;
        if index < self.slots.len() {
            let slot = self.wake(index);
            self.loose[slot] = state;
        }
    }

    /// Lets go of everyone who needs no more looking after: drivers who are back in
    /// lane at full speed carry on from where they are, and wrecks that were cleared
    /// away turn up again far from here. Whoever is `held` up would only have to
    /// brake again at once.
    fn back_on_the_rails(&mut self, far: f32, held: &[u32]) {
        let time = self.time;
        let here = self.places();
        let away = |s: f32| here.iter().fold(f32::MAX, |m, h| m.min((s - h).abs()));
        self.railed.clear();
        let before = self.loose.len();
        let mut loose = std::mem::take(&mut self.loose);
        loose.retain(|l| {
            let index = l.vehicle as usize;
            let v = self.traffic.vehicles[index];
            let b = l.body;
            let (x, slant) = self.traffic.line(index, b.s);
            let way = slant.arctangent() + if v.speed < 0.0 { PI } else { 0.0 };
            let distant = away(b.s) > far;
            if matches!(v.kind, Kind::Own(_)) {
                return true;
            }
            let cruising = l.wrecked.is_none()
                && l.accel >= 0.0
                && (b.vs - v.speed).abs() < 0.4
                && (b.x - x).abs() < 0.12
                && wrap(b.yaw - way).abs() < 0.02;
            let flowing = b.vs / v.speed > 0.6;
            let free = !held.contains(&l.vehicle);
            if free && (cruising || (distant && flowing && l.wrecked.is_none())) {
                let start = self.traffic.start_of(v.speed, b.s, time);
                self.traffic.change(index).start = start;
                self.railed.push(l.vehicle);
                return false;
            }
            // On the endless road they are left behind, and somebody else takes their place.
            if self.traffic.stream.is_none() && (l.is_gone() || (distant && l.wrecked.is_some())) {
                let s = self.traffic.position(index, time);
                let free = (0..self.traffic.vehicles.len()).all(|i| {
                    i == index
                        || self.traffic.vehicles[i].x != v.x
                        || (self.traffic.position(i, time) - s).abs() > 24.0
                });
                let back = away(s) > far && free;
                if back {
                    self.railed.push(l.vehicle);
                }
                return !back;
            }
            true
        });
        self.loose = loose;
        if self.loose.len() != before {
            self.renumber();
        }
    }

    pub(crate) fn renumber(&mut self) {
        self.slots.fill(0);
        for (i, l) in self.loose.iter().enumerate() {
            self.slots[l.vehicle as usize] = i as u32 + 1;
        }
    }

    /// Where the players are, along the road.
    fn places(&self) -> Vec<f32> {
        match self.role {
            Role::Host => self.cars.iter().map(|c| c.s).collect(),
            _ => vec![self.car.s],
        }
    }

    /// Ten times a second: who is close enough to matter, who needs to brake, and
    /// who can go back on the rails.
    pub(crate) fn watch_the_road(&mut self) {
        // In a match the server decides what drivers do.
        if self.role != Role::Guided {
            self.mind_the_traffic();
        }
        self.look_around();
    }

    fn mind_the_traffic(&mut self) {
        let time = self.time;
        let players: Vec<Obstacle> = if self.role == Role::Host {
            self.cars.iter().filter(|c| !self.in_hole(c)).map(|c| Obstacle::of(c, false)).collect()
        } else if let (Some(walker), Phase::Playing) = (&self.foot, self.phase) {
            // Nobody brakes for a ghost.
            if self.is_ghost() { Vec::new() } else { vec![Obstacle::of(&walker.body(), false)] }
        } else if self.phase == Phase::Playing && !self.in_hole(&self.car.body()) {
            let size = self.car.extent(&self.car.kind.spec());
            vec![Obstacle { size, ..Obstacle::of(&self.car.body(), false) }]
        } else {
            Vec::new()
        };
        let hunted = self.hunt(&players);
        let gave_up = hunted.filter(|_| self.nerve < 0.0);
        let obstacles: Vec<Obstacle> = self
            .loose
            .iter()
            .filter(|l| !l.is_gone() && !self.in_hole(&l.body))
            .map(|l| Obstacle::of(&l.body, l.wrecked.is_none() && gave_up != Some(l.vehicle)))
            .collect();
        // Meeting someone who drives at you on the wrong side is a game of chicken:
        // nobody brakes unless that player has all but stopped.
        let facing = |way: f32| {
            let brave = players.iter().filter(|p| p.speed * way >= -12.0);
            Seen::new(obstacles.iter().chain(brave).copied())
        };
        let (forward, back) = (facing(1.0), facing(-1.0));
        let seen = |speed: f32| if speed_sign(speed) < 0.0 { &back } else { &forward };

        let here = self.places();
        // Only made for the first one who needs it. Nobody may be woken up before the end of
        // this loop, or it would no longer be the same for everyone.
        let mut railed = None;
        let mut others: Vec<Obstacle> = Vec::new();
        let mut held = Vec::new();
        for i in 0..self.loose.len() {
            let l = self.loose[i];
            if l.wrecked.is_some() || l.body.y < 0.0 {
                continue;
            }
            let b = l.body;
            let top = self.traffic.vehicles[l.vehicle as usize].speed;
            let speed = (b.vx * b.yaw.sine() + b.vs * b.yaw.cosine()).max(0.0).signed_like(top);
            // Leave itself out.
            others.clear();
            others.extend(seen(speed).near(b.s).filter(|o| (o.x, o.s) != (b.x, b.s)));
            let size = (b.half_width, b.half_length);
            if hunted == Some(l.vehicle) {
                held.push(l.vehicle);
                let (aim, accel) = self.flee(&l, &others, &mut railed, &players);
                (self.loose[i].aim, self.loose[i].accel) = (aim, accel);
                continue;
            }
            let legend = matches!(self.traffic.vehicles[l.vehicle as usize].kind, Kind::Legend(_));
            let home = self.home(l.vehicle as usize, &b);
            let aim = self.way_round(l.vehicle as usize, &b, speed, l.aim, &others, &mut railed);
            self.loose[i].aim = aim;
            let first = others.iter().any(|o| {
                let gap = (o.s - b.s) * speed_sign(top) - o.size.1 - size.1;
                o.room == ROOM && (-1.0..12.0).contains(&gap) && (o.x - b.x).abs() < o.size.0 + size.0 + 0.25
            });
            let astride = (b.x - home).abs() > 0.8;
            let stuck = &mut self.stuck[l.vehicle as usize];
            *stuck = if *stuck > GIVES_UP || speed.abs() < 0.3 && (first || astride) { *stuck + 1 } else { 0 };
            if *stuck > GIVES_UP && here.iter().all(|h| (h - b.s).abs() > IN_VIEW) {
                *stuck = 0;
                self.loose[i].wrecked = Some(0.0);
                continue;
            }
            if *stuck > GIVES_UP + SHOVING {
                // A short breather.
                *stuck = GIVES_UP - 30;
            }
            if *stuck > GIVES_UP {
                held.push(l.vehicle);
                let need = braking(b.x, aim, b.s, speed, size, others.iter().filter(|o| o.person));
                self.loose[i].accel = if need > 0.2 { -BRAKES } else if speed.abs() < 3.0 { 5.0 } else { -1.0 };
                continue;
            }
            let need = braking(b.x, aim, b.s, speed, size, &others);
            // Creeping past something is done slowly.
            let need = if (aim - b.x).abs() > 0.8 && speed.abs() > 9.0 && !legend { need.max(3.0) } else { need };
            if braking(b.x, aim, b.s, top, size, &others) > 1.0 || aim != home {
                held.push(l.vehicle);
            }
            self.loose[i].accel = if need < 0.2 && legend {
                // Back to the pace of the lane, from either side.
                let off = top.abs() - speed.abs();
                if off.abs() < 0.35 { 0.0 } else { (off * 3.0).clamp(-3.0, 3.0) }
            } else if need < 0.2 {
                3.0
            } else if need < 1.5 {
                0.0
            } else {
                -(need * 1.15).min(BRAKES)
            };
        }

        self.back_on_the_rails(900.0, &held);

        let mut waking = Vec::new();
        for i in 0..self.traffic.vehicles.len() {
            let v = self.traffic.vehicles[i];
            if self.slots[i] == 0 && !self.is_absent(i) && !self.traffic.is_down(i, time) {
                let s = self.traffic.position(i, time);
                let (w, _, l) = v.kind.size();
                let x = self.traffic.line(i, s).0;
                if braking(x, x, s, v.speed, (w, l), seen(v.speed).near(s)) > 2.5 {
                    waking.push(i);
                }
            }
        }
        for i in waking {
            let slot = self.wake(i);
            self.loose[slot].accel = -2.5;
        }
    }

    /// The legendary car, if its driver has better things to do than to stay in lane:
    /// a player is after them, or has worn them out.
    fn hunt(&mut self, players: &[Obstacle]) -> Option<u32> {
        let look = 24.0 * DT;
        let index = self.traffic.vehicles.iter().position(|v| matches!(v.kind, Kind::Legend(_)))?;
        let b = self.vehicle(index)?;
        let out = self.loose_at(index).is_some_and(|l| l.wrecked.is_some());
        // Near the hole it is just another car.
        if out || self.phase != Phase::Playing || b.y < 0.0 || !(-100.0..COURSE_LENGTH - 260.0).contains(&b.s) {
            return None;
        }
        let behind = |p: &Obstacle| b.s - p.s;
        if self.nerve < 0.0 {
            // Nobody drives off while someone stands at the door.
            let watched = players.iter().any(|p| p.person && behind(p).abs() < 12.0);
            if !watched {
                self.nerve += look;
            }
            if self.nerve >= 0.0 {
                self.nerve = NERVE * 0.6;
                return None;
            }
            return Some(index as u32);
        }
        // Whoever stands or crawls in front of them is an obstacle, not a hunter.
        let after = |p: &&Obstacle| !p.person && p.speed > 15.0 && (-12.0..NOTICES).contains(&behind(p));
        let Some(near) = players.iter().filter(after).map(|p| behind(p).abs()).min_by(f32::order) else {
            self.nerve = (self.nerve + look * 0.5).min(NERVE);
            return None;
        };
        self.nerve -= look * if near < 14.0 { 2.5 } else { 1.0 };
        if self.nerve < 0.0 {
            self.nerve = -CALMS_DOWN;
        }
        self.wake(index);
        Some(index as u32)
    }

    /// What the driver of the legendary car does about it: where across the road they
    /// go, and how hard on which pedal.
    fn flee(&self, l: &Loose, others: &[Obstacle], railed: &mut Option<Vec<Railed>>, players: &[Obstacle]) -> (f32, f32) {
        let b = l.body;
        let size = (b.half_width, b.half_length);
        let railed = railed.get_or_insert_with(|| self.on_the_rails());
        let from = railed.partition_point(|r| r.s <= b.s - 40.0);
        let near = railed[from..].iter().take_while(|r| r.s < b.s + SIGHT);
        let mut all = others.to_vec();
        all.extend(near.map(|r| Obstacle { x: r.x, s: r.s, size: r.size, speed: r.speed, room: 4.0, person: false }));
        let need = |x: f32| braking(b.x, x, b.s, b.vs.max(0.0), size, &all).max(braking(x, x, b.s, b.vs.max(0.0), size, &all));
        if self.nerve < 0.0 {
            return (l.aim, -(if b.vs > 0.2 { 5.0_f32.max(need(l.aim)) } else { 5.0 }).min(BRAKES));
        }
        let beside = |x: f32| {
            all.iter().any(|o| {
                let room = o.size.1 + size.1 + 3.0;
                (o.x - x).abs() < o.size.0 + size.0 + 0.3 && (o.s - b.s).abs() < room
            })
        };
        let edge = HALF_ROAD - size.0 - 0.3;
        let home = self.home(l.vehicle as usize, &b);
        let cost = |x: f32| {
            // Never where the hunter is coming from.
            let hunted = players.iter().any(|p| (p.x - x).abs() < 2.0 && (-10.0..45.0).contains(&(b.s - p.s)));
            need(x).max(0.0) * 2.0 + (x - b.x).abs() * 0.35 + (x - l.aim).abs() * 0.3 + if hunted { 3.0 } else { 0.0 }
        };
        let aim = [0.0, 1.0, -1.0, 2.0, -2.0]
            .into_iter()
            .map(|lanes| home + lanes * LANE_WIDTH)
            .filter(|x| *x > size.0 + 0.2 && *x < edge && ((x - b.x).abs() < 1.5 || !beside(*x)))
            .min_by(|a, b| cost(*a).order(&cost(*b)))
            .unwrap_or(b.x);
        let need = need(aim);
        (aim, if need < 0.6 { 7.0 } else { -(need * 1.15).min(BRAKES) })
    }

    /// Everyone who is still on the rails, in order along the road.
    fn on_the_rails(&self) -> Vec<Railed> {
        let mut all: Vec<Railed> = (0..self.traffic.vehicles.len())
            .filter(|&i| self.slots[i] == 0 && !self.is_absent(i) && !self.traffic.is_down(i, self.time))
            .map(|i| {
                let (v, s) = (self.traffic.vehicles[i], self.traffic.position(i, self.time));
                let (w, _, l) = v.kind.size();
                Railed { s, x: self.traffic.line(i, s).0, size: (w, l), speed: v.speed }
            })
            .collect();
        all.sort_by(|a, b| a.s.order(&b.s));
        all
    }

    /// Where across the road a driver should go to get past what is in the way. That
    /// is their own lane, unless something stands in it and there is room beside it.
    fn way_round(
        &self,
        index: usize,
        b: &Body,
        speed: f32,
        now: f32,
        others: &[Obstacle],
        railed: &mut Option<Vec<Railed>>,
    ) -> f32 {
        let v = self.traffic.vehicles[index];
        let v = Vehicle { x: self.home(index, b), ..v };
        let way = speed_sign(v.speed);
        // The line round the hole moves on under us.
        let near = self.traffic.hole && (b.s - COURSE_LENGTH).abs() < 90.0;
        let now = if near && (now - v.x).abs() < 1.0 { v.x } else { now };
        let size = (b.half_width, b.half_length);
        // Nobody swerves at speed, and trucks never do.
        if matches!(v.kind, Kind::Truck | Kind::Dumper) || (now == v.x && speed.abs() > 15.0) {
            return v.x;
        }
        let blocked = |x: f32| braking(x, x, b.s, 10.0 * way, size, others) > 0.35;
        if now == v.x && !blocked(v.x) {
            return now;
        }
        // Everything near enough to be hit on the way over, moving or not.
        let mut close: Vec<(f32, f32, f32, f32, f32)> =
            others.iter().map(|o| (o.x, o.s, o.size.0, o.size.1, o.speed)).collect();
        let railed = railed.get_or_insert_with(|| self.on_the_rails());
        let from = railed.partition_point(|r| r.s <= b.s - 90.0);
        let near = railed[from..].iter().take_while(|r| r.s < b.s + 90.0);
        close.extend(near.map(|r| (r.x, r.s, r.size.0, r.size.1, r.speed)));
        let free = |x: f32| {
            close.iter().all(|&(ox, os, w, l, v)| {
                let (ahead, closing) = ((os - b.s) * way, v * way - speed.abs());
                let long = l + size.1;
                (ox - x).abs() > w + size.0 + 0.3
                    || ahead < -(long + 2.0 + closing.max(0.0) * 2.5)
                    || ahead > long + if v.abs() < 1.5 { 25.0 } else { 6.0 }
            })
        };
        // The way back needs only be clear beside us and just ahead.
        let edge = HALF_ROAD - size.0 - 0.3;
        let one_way = self.is_one_way();
        [0.0, 2.3, -2.3, LANE_WIDTH, -LANE_WIDTH]
            .into_iter()
            .map(|d| v.x + d)
            .filter(|x| (one_way || x * way > size.0 + 0.2) && x.abs() < edge && !blocked(*x) && free(*x))
            .min_by(|a, c| {
                let cost = |x: f32| (x - v.x).abs() + 0.5 * (x - now).abs();
                cost(*a).order(&cost(*c))
            })
            // No room: wait, without cutting back into what we are passing.
            .unwrap_or(if now == v.x { v.x } else { b.x })
    }

    /// Where a driver belongs across the road, a moment ahead of where they are.
    fn home(&self, index: usize, b: &Body) -> f32 {
        self.traffic.line(index, b.s + b.vs * 0.5).0
    }

    /// Out of everyone's way.
    fn in_hole(&self, b: &Body) -> bool {
        self.traffic.hole && over_hole(b.x, b.s)
    }

    fn look_around(&mut self) {
        let car = self.car;
        // Who could touch whom before the next look, in order along the road.
        let mut all: Vec<(f32, u32)> = (0..self.traffic.vehicles.len())
            .filter_map(|i| Some((self.vehicle(i)?.s, i as u32)))
            .collect();
        all.sort_by(|a, b| a.0.order(&b.0));
        self.near.clear();
        self.pairs.clear();
        for (k, &(s, i)) in all.iter().enumerate() {
            if (s - car.s).abs() < 45.0 || (s - self.ball.pos.s).abs() < 30.0
                || self.guests.iter().any(|g| (s - g.ball.pos.s).abs() < 30.0)
            {
                self.near.push(i);
            }
            if (s - car.s).abs() > 30.0 {
                self.ahead[i as usize] = s > car.s;
            }
            for &(other, j) in all[k + 1..].iter().take_while(|o| o.0 - s < 28.0) {
                if self.slots[i as usize] + self.slots[j as usize] > 0 && other >= s {
                    self.pairs.push((i, j));
                }
            }
        }
        self.paired.clear();
        self.paired.extend(self.pairs.iter().flat_map(|p| [p.0, p.1]));
        self.paired.sort_unstable();
        self.paired.dedup();
    }

    /// Moves everything that is off the rails, and lets it all hit each other.
    pub(crate) fn move_vehicles(&mut self, events: &mut Vec<Event>) {
        self.heave();
        for i in 0..self.loose.len() {
            if !self.loose[i].is_gone() {
                let vehicle = self.traffic.vehicles[self.loose[i].vehicle as usize];
                let (roll, speed) = (self.loose[i].roll, self.loose[i].roll_speed);
                self.loose[i].step(&vehicle, self.road, self.traffic.hole, DT);
                if speed.abs() > 0.1 {
                    self.mind_heave(i, roll, events);
                }
            }
        }
        self.shove_empty();
        self.keep_empty_off_boards();
        self.keep_loose_aside();
        let mut rooms = std::mem::take(&mut self.rooms);
        rooms.resize(self.traffic.vehicles.len(), Room::default());
        for &i in &self.paired {
            rooms[i as usize] = Room::of(self.vehicle(i as usize));
        }
        for k in 0..self.pairs.len() {
            let (first, second) = (self.pairs[k].0 as usize, self.pairs[k].1 as usize);
            if rooms[first].clear_of(&rooms[second]) {
                continue;
            }
            let wrecked = |i| self.loose_at(i).is_some_and(|l| l.wrecked.is_some());
            if self.role == Role::Guided && !wrecked(first) && !wrecked(second) {
                // Drivers in a jam get close, and we see them a little off. Only
                // the server knows whether they really touch.
                continue;
            }
            let (Some(mut one), Some(mut two)) = (self.vehicle(first), self.vehicle(second)) else {
                continue;
            };
            let Some(contact) = self.solid(first, &one).meets(&self.solid(second, &two)) else { continue };
            let (a, b) = (self.wake(first), self.wake(second));
            let push = one.collide(&mut two, contact);
            self.kick_aside(first, &mut one, &two);
            self.kick_aside(second, &mut two, &one);
            (self.loose[a].body, self.loose[b].body) = (one, two);
            self.loose[a].hurt(push / one.mass);
            self.loose[b].hurt(push / two.mass);
            (rooms[first], rooms[second]) = (Room::of(Some(one)), Room::of(Some(two)));
            let hit = push / one.mass.min(two.mass);
            if hit > 5.0 {
                events.push(Event::Pileup(second as u32, hit));
            }
        }
        self.rooms = rooms;
    }
}
